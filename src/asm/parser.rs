use crate::vm::OpCode;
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

pub struct ParseResult {
    pub bytecode: Vec<u8>,
    pub constants: Vec<String>,
}

pub struct Parser {
    line_number: usize,
}

impl Parser {
    pub fn new() -> Self {
        Self { line_number: 0 }
    }

    pub fn parse(&mut self, source: &str) -> Result<ParseResult, ParseError> {
        let mut bytecode = Vec::new();
        let mut constants = Vec::new();

        for (idx, line) in source.lines().enumerate() {
            self.line_number = idx + 1;
            let line = self.strip_comment(line).trim();

            if line.is_empty() {
                continue;
            }

            self.parse_instruction(line, &mut bytecode, &mut constants)?;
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
        bytecode: &mut Vec<u8>,
        constants: &mut Vec<String>,
    ) -> Result<(), ParseError> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            return Ok(());
        }

        let instruction = parts[0].to_uppercase();
        match instruction.as_str() {
            "HALT" => {
                self.expect_no_operands(&parts)?;
                bytecode.push(OpCode::Halt as u8);
            }
            "ICONST" => {
                let value = self.expect_integer_operand(&parts)?;
                bytecode.push(OpCode::IConst as u8);
                bytecode.extend_from_slice(&value.to_le_bytes());
            }
            "IADD" => {
                self.expect_no_operands(&parts)?;
                bytecode.push(OpCode::IAdd as u8);
            }
            "ISUB" => {
                self.expect_no_operands(&parts)?;
                bytecode.push(OpCode::ISub as u8);
            }
            "IMUL" => {
                self.expect_no_operands(&parts)?;
                bytecode.push(OpCode::IMul as u8);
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
                bytecode.push(OpCode::LoadConst as u8);
                bytecode.push(operand as u8);
            }
            "PRINT" => {
                self.expect_no_operands(&parts)?;
                bytecode.push(OpCode::Print as u8);
            }
            _ => {
                return Err(self.error(format!("Unknown instruction: {}", instruction)));
            }
        }

        Ok(())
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
            return Err(self.error(format!(
                "{} requires exactly one integer operand",
                parts[0]
            )));
        }
        parts[1]
            .parse::<i32>()
            .map_err(|_| self.error(format!("Invalid integer: {}", parts[1])))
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
            let index = constants.len() as u32;
            constants.push(string_value);
            Ok(index)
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
        let result = parser.parse("LOADCONST \"hello\"\nLOADCONST \"world\"").unwrap();
        assert_eq!(result.bytecode[0], OpCode::LoadConst as u8);
        assert_eq!(result.bytecode[2], OpCode::LoadConst as u8);
        assert_eq!(result.constants, vec!["hello".to_string(), "world".to_string()]);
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
}
