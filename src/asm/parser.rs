use crate::vm::OpCode;
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Parse error at line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug)]
pub struct ParseResult {
    pub bytecode: Vec<u8>,
    pub constants: Vec<String>,
}

#[derive(Debug)]
enum Instruction {
    Simple(OpCode),
    WithI32(OpCode, i32),
    WithU8(OpCode, u8),
    WithLabel(OpCode, String),
}

pub struct Parser {
    line_number: usize,
}

impl Parser {
    pub fn new() -> Self {
        Self { line_number: 0 }
    }

    pub fn parse(&mut self, source: &str) -> Result<ParseResult, ParseError> {
        let mut constants = Vec::new();
        let mut labels: HashMap<String, u32> = HashMap::new();
        let mut instructions: Vec<(usize, Instruction)> = Vec::new();

        // First pass: collect labels and parse instructions
        let mut current_offset: u32 = 0;
        for (idx, line) in source.lines().enumerate() {
            self.line_number = idx + 1;
            let line = self.strip_comment(line).trim();

            if line.is_empty() {
                continue;
            }

            // Check for label definition
            if let Some(label) = line.strip_suffix(':') {
                let label = label.trim();
                if label.is_empty() {
                    return Err(self.error("Empty label name".to_string()));
                }
                if labels.contains_key(label) {
                    return Err(self.error(format!("Duplicate label: {}", label)));
                }
                labels.insert(label.to_string(), current_offset);
                continue;
            }

            let (instr, size) = self.parse_instruction(line, &mut constants)?;
            instructions.push((self.line_number, instr));
            current_offset += size;
        }

        // Second pass: generate bytecode with resolved labels
        let mut bytecode = Vec::new();
        for (line_num, instr) in instructions {
            self.line_number = line_num;
            match instr {
                Instruction::Simple(op) => {
                    bytecode.push(op as u8);
                }
                Instruction::WithI32(op, val) => {
                    bytecode.push(op as u8);
                    bytecode.extend_from_slice(&val.to_le_bytes());
                }
                Instruction::WithU8(op, val) => {
                    bytecode.push(op as u8);
                    bytecode.push(val);
                }
                Instruction::WithLabel(op, label) => {
                    let addr = labels
                        .get(&label)
                        .ok_or_else(|| self.error(format!("Undefined label: {}", label)))?;
                    bytecode.push(op as u8);
                    bytecode.extend_from_slice(&addr.to_le_bytes());
                }
            }
        }

        Ok(ParseResult {
            bytecode,
            constants,
        })
    }

    fn strip_comment<'a>(&self, line: &'a str) -> &'a str {
        match line.find(';') {
            Some(idx) => &line[..idx],
            None => line,
        }
    }

    fn parse_instruction(
        &self,
        line: &str,
        constants: &mut Vec<String>,
    ) -> Result<(Instruction, u32), ParseError> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            return Err(self.error("Empty instruction".to_string()));
        }

        let instruction = parts[0].to_uppercase();
        match instruction.as_str() {
            "HALT" => {
                self.expect_no_operands(&parts)?;
                Ok((Instruction::Simple(OpCode::Halt), 1))
            }
            "ICONST" => {
                let value = self.expect_integer_operand(&parts)?;
                Ok((Instruction::WithI32(OpCode::IConst, value), 5))
            }
            "IADD" => {
                self.expect_no_operands(&parts)?;
                Ok((Instruction::Simple(OpCode::IAdd), 1))
            }
            "ISUB" => {
                self.expect_no_operands(&parts)?;
                Ok((Instruction::Simple(OpCode::ISub), 1))
            }
            "IMUL" => {
                self.expect_no_operands(&parts)?;
                Ok((Instruction::Simple(OpCode::IMul), 1))
            }
            "LOADCONST" => {
                let operand = self.expect_string_or_index(&parts, constants)?;
                if operand > u8::MAX as u32 {
                    return Err(self.error(format!(
                        "Constant index {} exceeds maximum of {}",
                        operand,
                        u8::MAX
                    )));
                }
                Ok((Instruction::WithU8(OpCode::LoadConst, operand as u8), 2))
            }
            "PRINT" => {
                self.expect_no_operands(&parts)?;
                Ok((Instruction::Simple(OpCode::Print), 1))
            }
            "JUMP" => {
                let label = self.expect_label_operand(&parts)?;
                Ok((Instruction::WithLabel(OpCode::Jump, label), 5))
            }
            "JUMPIFZERO" => {
                let label = self.expect_label_operand(&parts)?;
                Ok((Instruction::WithLabel(OpCode::JumpIfZero, label), 5))
            }
            "DUP" => {
                self.expect_no_operands(&parts)?;
                Ok((Instruction::Simple(OpCode::Dup), 1))
            }
            _ => Err(self.error(format!("Unknown instruction: {}", instruction))),
        }
    }

    fn expect_no_operands(&self, parts: &[&str]) -> Result<(), ParseError> {
        if parts.len() > 1 {
            return Err(self.error(format!(
                "{} takes no operands, but got {}",
                parts[0],
                parts.len() - 1
            )));
        }
        Ok(())
    }

    fn expect_integer_operand(&self, parts: &[&str]) -> Result<i32, ParseError> {
        if parts.len() != 2 {
            return Err(self.error(format!("{} requires exactly one integer operand", parts[0])));
        }
        parts[1]
            .parse::<i32>()
            .map_err(|_| self.error(format!("Invalid integer: {}", parts[1])))
    }

    fn expect_label_operand(&self, parts: &[&str]) -> Result<String, ParseError> {
        if parts.len() != 2 {
            return Err(self.error(format!("{} requires exactly one label operand", parts[0])));
        }
        Ok(parts[1].to_string())
    }

    fn expect_string_or_index(
        &self,
        parts: &[&str],
        constants: &mut Vec<String>,
    ) -> Result<u32, ParseError> {
        if parts.len() < 2 {
            return Err(self.error(format!(
                "{} requires a string literal or constant index",
                parts[0]
            )));
        }

        let operand = parts[1..].join(" ");

        // Check if it's a string literal (starts with ")
        if operand.starts_with('"') {
            let string_value = self.parse_string_literal(&operand)?;
            // Deduplicate constants - check if it exists already
            if let Some(index) = constants.iter().position(|s| s == &string_value) {
                Ok(index as u32)
            } else {
                let index = constants.len() as u32;
                constants.push(string_value);
                Ok(index)
            }
        } else {
            // Parse as index
            operand
                .parse::<u32>()
                .map_err(|_| self.error(format!("Invalid constant index: {}", operand)))
        }
    }

    fn parse_string_literal(&self, s: &str) -> Result<String, ParseError> {
        if !s.starts_with('"') || !s.ends_with('"') || s.len() < 2 {
            return Err(self.error("String literal must be enclosed in double quotes".to_string()));
        }
        Ok(s[1..s.len() - 1].to_string())
    }

    fn error(&self, message: String) -> ParseError {
        ParseError {
            line: self.line_number,
            message,
        }
    }
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_halt() {
        let mut parser = Parser::new();
        let result = parser.parse("HALT").unwrap();
        assert_eq!(result.bytecode, vec![OpCode::Halt as u8]);
    }

    #[test]
    fn test_parse_iconst() {
        let mut parser = Parser::new();
        let result = parser.parse("ICONST 42").unwrap();
        let expected: Vec<u8> = vec![OpCode::IConst as u8, 42, 0, 0, 0];
        assert_eq!(result.bytecode, expected);
    }

    #[test]
    fn test_parse_arithmetic() {
        let mut parser = Parser::new();
        let source = "ICONST 10\nICONST 20\nIADD";
        let result = parser.parse(source).unwrap();
        assert_eq!(result.bytecode[0], OpCode::IConst as u8);
        assert_eq!(result.bytecode[5], OpCode::IConst as u8);
        assert_eq!(result.bytecode[10], OpCode::IAdd as u8);
    }

    #[test]
    fn test_parse_with_comments() {
        let mut parser = Parser::new();
        let source = "; This is a comment\nHALT ; inline comment";
        let result = parser.parse(source).unwrap();
        assert_eq!(result.bytecode, vec![OpCode::Halt as u8]);
    }

    #[test]
    fn test_parse_loadconst_string() {
        let mut parser = Parser::new();
        let result = parser
            .parse("LOADCONST \"hello\"\nLOADCONST \"world\"")
            .unwrap();
        assert_eq!(result.bytecode[0], OpCode::LoadConst as u8);
        assert_eq!(result.bytecode[2], OpCode::LoadConst as u8);
        assert_eq!(
            result.constants,
            vec!["hello".to_string(), "world".to_string()]
        );
    }

    #[test]
    fn test_case_insensitive() {
        let mut parser = Parser::new();
        let result = parser.parse("halt\nHALT\nHalt").unwrap();
        assert_eq!(
            result.bytecode,
            vec![OpCode::Halt as u8, OpCode::Halt as u8, OpCode::Halt as u8]
        );
    }

    #[test]
    fn test_unknown_instruction() {
        let mut parser = Parser::new();
        let result = parser.parse("UNKNOWN");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_jump() {
        let mut parser = Parser::new();
        let source = "start:\n  ICONST 1\n  JUMP start";
        let result = parser.parse(source).unwrap();
        // ICONST 1 = [0x01, 1, 0, 0, 0] (5 bytes)
        // JUMP start = [0x07, 0, 0, 0, 0] (5 bytes, target = 0)
        assert_eq!(result.bytecode[0], OpCode::IConst as u8);
        assert_eq!(result.bytecode[5], OpCode::Jump as u8);
        // Target address should be 0 (start of bytecode)
        assert_eq!(&result.bytecode[6..10], &[0, 0, 0, 0]);
    }

    #[test]
    fn test_parse_jumpifzero() {
        let mut parser = Parser::new();
        let source = "ICONST 0\nJUMPIFZERO end\nICONST 1\nend:\nHALT";
        let result = parser.parse(source).unwrap();
        // ICONST 0 = 5 bytes (offset 0)
        // JUMPIFZERO end = 5 bytes (offset 5)
        // ICONST 1 = 5 bytes (offset 10)
        // end: (offset 15)
        // HALT = 1 byte (offset 15)
        assert_eq!(result.bytecode[5], OpCode::JumpIfZero as u8);
        // Target should be 15 (offset of HALT)
        let target = u32::from_le_bytes(result.bytecode[6..10].try_into().unwrap());
        assert_eq!(target, 15);
    }

    #[test]
    fn test_undefined_label() {
        let mut parser = Parser::new();
        let result = parser.parse("JUMP nonexistent");
        assert!(result.is_err());
        assert!(result.unwrap_err().message.contains("Undefined label"));
    }

    #[test]
    fn test_duplicate_label() {
        let mut parser = Parser::new();
        let result = parser.parse("start:\nHALT\nstart:\nHALT");
        assert!(result.is_err());
        assert!(result.unwrap_err().message.contains("Duplicate label"));
    }
}
