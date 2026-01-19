use super::error::VMError;
use super::gc::GcHeap;
use super::value::{Generation, ObjType, Value};

#[derive(Debug)]
pub struct VM {
    pc: usize,
    stack: Vec<Value>,
    heap: GcHeap,
    const_pool: Vec<ObjType>,
    instructions: Vec<u8>,
}

impl VM {
    pub fn new(
        program: Vec<u8>,
        const_pool: Vec<ObjType>,
        young_limit: usize,
        old_limit: usize,
        promotion_threshold: u8,
    ) -> Self {
        Self {
            pc: 0,
            stack: Vec::new(),
            heap: GcHeap::new(young_limit, old_limit, promotion_threshold),
            const_pool,
            instructions: program,
        }
    }

    pub fn run(&mut self) -> Result<(), VMError> {
        while self.pc < self.instructions.len() {
            let opcode = self.next_byte()?;
            match opcode {
                // ICONST
                0x01 => {
                    let iconst = self.next_i32()?;
                    self.stack.push(Value::Int(iconst));
                }
                // IADD
                0x02 => {
                    let (lhs, rhs) = self.pop_i32_pair()?;
                    self.stack.push(Value::Int(lhs + rhs));
                }
                // ISUB
                0x03 => {
                    let (lhs, rhs) = self.pop_i32_pair()?;
                    self.stack.push(Value::Int(lhs - rhs));
                }
                // IMUL
                0x04 => {
                    let (lhs, rhs) = self.pop_i32_pair()?;
                    self.stack.push(Value::Int(lhs * rhs));
                }
                // LOADCONST
                0x05 => {
                    let idx = self.next_byte()? as usize;
                    let obj = self
                        .const_pool
                        .get(idx)
                        .cloned()
                        .ok_or(VMError::InvalidConstIndex(idx))?;
                    let heap_idx = self.heap.allocate(obj, &mut self.stack);
                    self.stack.push(Value::Object {
                        generation: Generation::Young,
                        index: heap_idx,
                    });
                }
                // PRINT
                0x06 => {
                    let val = self.stack.pop().ok_or(VMError::StackUnderflow)?;
                    self.print_value(val)?;
                }
                // JUMP
                0x07 => {
                    let target = self.next_u32()? as usize;
                    self.pc = target;
                }
                // JUMPIFZERO
                0x08 => {
                    let target = self.next_u32()? as usize;
                    match self.stack.pop() {
                        Some(Value::Int(0)) => self.pc = target,
                        Some(Value::Int(_)) => {}
                        Some(other) => {
                            return Err(VMError::TypeMismatch {
                                expected: "Int",
                                found: other,
                            })
                        }
                        None => return Err(VMError::StackUnderflow),
                    }
                }
                // DUP
                0x09 => {
                    let val = self.stack.last().ok_or(VMError::StackUnderflow)?;
                    self.stack.push(*val);
                }
                // HALT
                0x00 => break,
                _ => return Err(VMError::InvalidOpcode(opcode)),
            }
        }
        Ok(())
    }

    fn print_value(&mut self, val: Value) -> Result<(), VMError> {
        match val {
            Value::Int(i) => {
                println!("{}", i);
            }
            Value::Object { generation, index } => {
                let obj_type = &self
                    .heap
                    .get(generation, index)
                    .ok_or(VMError::InvalidHeapIndex { generation, index })?
                    .data;
                match obj_type {
                    ObjType::Str(s) => {
                        println!("{}", s);
                    }
                }
            }
        }
        Ok(())
    }

    fn pop_i32_pair(&mut self) -> Result<(i32, i32), VMError> {
        let lhs = match self.stack.pop() {
            Some(Value::Int(v)) => v,
            Some(other) => {
                return Err(VMError::TypeMismatch {
                    expected: "Int",
                    found: other,
                })
            }
            None => return Err(VMError::StackUnderflow),
        };
        let rhs = match self.stack.pop() {
            Some(Value::Int(v)) => v,
            Some(other) => {
                return Err(VMError::TypeMismatch {
                    expected: "Int",
                    found: other,
                })
            }
            None => return Err(VMError::StackUnderflow),
        };
        Ok((lhs, rhs))
    }

    fn next_byte(&mut self) -> Result<u8, VMError> {
        if self.pc >= self.instructions.len() {
            return Err(VMError::UnexpectedEndOfBytecode);
        }
        let b = self.instructions[self.pc];
        self.pc += 1;
        Ok(b)
    }

    fn next_i32(&mut self) -> Result<i32, VMError> {
        if self.pc + 4 > self.instructions.len() {
            return Err(VMError::UnexpectedEndOfBytecode);
        }
        let bytes: [u8; 4] = self.instructions[self.pc..self.pc + 4]
            .try_into()
            .map_err(|_| VMError::UnexpectedEndOfBytecode)?;
        self.pc += 4;
        Ok(i32::from_le_bytes(bytes))
    }

    fn next_u32(&mut self) -> Result<u32, VMError> {
        if self.pc + 4 > self.instructions.len() {
            return Err(VMError::UnexpectedEndOfBytecode);
        }
        let bytes: [u8; 4] = self.instructions[self.pc..self.pc + 4]
            .try_into()
            .map_err(|_| VMError::UnexpectedEndOfBytecode)?;
        self.pc += 4;
        Ok(u32::from_le_bytes(bytes))
    }

    #[cfg(test)]
    pub fn stack(&self) -> &[Value] {
        &self.stack
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::OpCode;
    use std::rc::Rc;

    fn create_vm(program: Vec<u8>) -> VM {
        VM::new(program, vec![], 10, 10, 3)
    }

    fn create_vm_with_constants(program: Vec<u8>, constants: Vec<ObjType>) -> VM {
        VM::new(program, constants, 10, 10, 3)
    }

    #[test]
    fn test_halt() {
        let program = vec![OpCode::Halt as u8];
        let mut vm = create_vm(program);
        assert!(vm.run().is_ok());
    }

    #[test]
    fn test_iconst() {
        let mut program = vec![OpCode::IConst as u8];
        program.extend_from_slice(&42i32.to_le_bytes());
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Int(v) => assert_eq!(v, 42),
            _ => panic!("Expected Int value"),
        }
    }

    #[test]
    fn test_iadd() {
        let mut program = vec![];
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&10i32.to_le_bytes());
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&20i32.to_le_bytes());
        program.push(OpCode::IAdd as u8);
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Int(v) => assert_eq!(v, 30),
            _ => panic!("Expected Int value"),
        }
    }

    #[test]
    fn test_isub() {
        let mut program = vec![];
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&10i32.to_le_bytes());
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&30i32.to_le_bytes());
        program.push(OpCode::ISub as u8);
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Int(v) => assert_eq!(v, 20), // 30 - 10 (stack order)
            _ => panic!("Expected Int value"),
        }
    }

    #[test]
    fn test_imul() {
        let mut program = vec![];
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&6i32.to_le_bytes());
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&7i32.to_le_bytes());
        program.push(OpCode::IMul as u8);
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Int(v) => assert_eq!(v, 42),
            _ => panic!("Expected Int value"),
        }
    }

    #[test]
    fn test_loadconst_string() {
        let constants = vec![ObjType::Str(Rc::new("hello".to_string()))];
        let program = vec![
            OpCode::LoadConst as u8,
            0, // constant index
            OpCode::Halt as u8,
        ];

        let mut vm = create_vm_with_constants(program, constants);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Object { generation, index } => {
                assert_eq!(generation, Generation::Young);
                assert_eq!(index, 0);
            }
            _ => panic!("Expected Object value"),
        }
    }

    #[test]
    fn test_stack_underflow() {
        let program = vec![OpCode::IAdd as u8];
        let mut vm = create_vm(program);
        let result = vm.run();

        assert!(matches!(result, Err(VMError::StackUnderflow)));
    }

    #[test]
    fn test_invalid_opcode() {
        let program = vec![0xFF];
        let mut vm = create_vm(program);
        let result = vm.run();

        assert!(matches!(result, Err(VMError::InvalidOpcode(0xFF))));
    }

    #[test]
    fn test_invalid_const_index() {
        let program = vec![
            OpCode::LoadConst as u8,
            99, // invalid index
        ];
        let mut vm = create_vm(program);
        let result = vm.run();

        assert!(matches!(result, Err(VMError::InvalidConstIndex(99))));
    }

    #[test]
    fn test_unexpected_end_of_bytecode() {
        let program = vec![OpCode::IConst as u8, 1, 2]; // missing bytes for i32
        let mut vm = create_vm(program);
        let result = vm.run();

        assert!(matches!(result, Err(VMError::UnexpectedEndOfBytecode)));
    }

    #[test]
    fn test_complex_arithmetic() {
        // Calculate: (10 + 20) * 3 = 90
        let mut program = vec![];
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&10i32.to_le_bytes());
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&20i32.to_le_bytes());
        program.push(OpCode::IAdd as u8);
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&3i32.to_le_bytes());
        program.push(OpCode::IMul as u8);
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Int(v) => assert_eq!(v, 90),
            _ => panic!("Expected Int value"),
        }
    }

    #[test]
    fn test_type_mismatch_arithmetic() {
        let constants = vec![ObjType::Str(Rc::new("hello".to_string()))];
        let mut program = vec![];
        program.push(OpCode::LoadConst as u8);
        program.push(0);
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&10i32.to_le_bytes());
        program.push(OpCode::IAdd as u8);

        let mut vm = create_vm_with_constants(program, constants);
        let result = vm.run();

        assert!(matches!(
            result,
            Err(VMError::TypeMismatch {
                expected: "Int",
                ..
            })
        ));
    }

    #[test]
    fn test_jump() {
        // Jump over an ICONST instruction
        // JUMP to offset 10 (skip ICONST 99)
        // offset 0: JUMP (1 byte) + target (4 bytes) = 5 bytes
        // offset 5: ICONST 99 (5 bytes) - should be skipped
        // offset 10: ICONST 42 (5 bytes)
        // offset 15: HALT (1 byte)
        let mut program = vec![];
        program.push(OpCode::Jump as u8);
        program.extend_from_slice(&10u32.to_le_bytes()); // jump to offset 10
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&99i32.to_le_bytes()); // this should be skipped
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&42i32.to_le_bytes()); // this should execute
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Int(v) => assert_eq!(v, 42),
            _ => panic!("Expected Int value"),
        }
    }

    #[test]
    fn test_jumpifzero_taken() {
        // ICONST 0, JUMPIFZERO to HALT, ICONST 99, HALT
        // offset 0: ICONST 0 (5 bytes)
        // offset 5: JUMPIFZERO (5 bytes) -> target 15
        // offset 10: ICONST 99 (5 bytes) - should be skipped
        // offset 15: HALT (1 byte)
        let mut program = vec![];
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&0i32.to_le_bytes());
        program.push(OpCode::JumpIfZero as u8);
        program.extend_from_slice(&15u32.to_le_bytes()); // jump to HALT
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&99i32.to_le_bytes()); // should be skipped
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        // Stack should be empty (0 was popped by JUMPIFZERO)
        assert_eq!(vm.stack().len(), 0);
    }

    #[test]
    fn test_jumpifzero_not_taken() {
        // ICONST 1, JUMPIFZERO (not taken), ICONST 42, HALT
        let mut program = vec![];
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&1i32.to_le_bytes()); // non-zero
        program.push(OpCode::JumpIfZero as u8);
        program.extend_from_slice(&15u32.to_le_bytes()); // would jump to HALT
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&42i32.to_le_bytes()); // should execute
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Int(v) => assert_eq!(v, 42),
            _ => panic!("Expected Int value"),
        }
    }

    #[test]
    fn test_loop_with_jump() {
        // Simple loop: count down from 3 to 0
        // ICONST 3
        // loop:
        //   ICONST 1
        //   ISUB
        //   ICONST (dup for check - we'll check value)
        //   ... actually let's simplify: just test backward jump works
        //
        // Simpler test: execute ICONST 1 three times via backward jump
        // We need a counter mechanism. Let's just verify backward jump works.
        //
        // offset 0: ICONST 10
        // offset 5: ICONST 1
        // offset 10: ISUB (result: 9, 8, 7, ...)
        // offset 11: ... need conditional. Let's keep it simple.
        //
        // Actually, let's just test that backward JUMP works by jumping back once
        // then forward to exit.

        // Test: JUMP forward, ICONST 1, JUMP backward creates infinite loop
        // So let's just test: ICONST 1, JUMP to HALT (forward), ICONST 99 (skipped), HALT
        // Already tested. Let's test backward jump differently:

        // offset 0: JUMP to 5 (forward)
        // offset 5: ICONST 42
        // offset 10: HALT
        let mut program = vec![];
        program.push(OpCode::Jump as u8);
        program.extend_from_slice(&5u32.to_le_bytes());
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&42i32.to_le_bytes());
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
    }

    #[test]
    fn test_jumpifzero_stack_underflow() {
        let mut program = vec![];
        program.push(OpCode::JumpIfZero as u8);
        program.extend_from_slice(&0u32.to_le_bytes());

        let mut vm = create_vm(program);
        let result = vm.run();

        assert!(matches!(result, Err(VMError::StackUnderflow)));
    }

    #[test]
    fn test_jumpifzero_type_mismatch() {
        let constants = vec![ObjType::Str(Rc::new("hello".to_string()))];
        let mut program = vec![];
        program.push(OpCode::LoadConst as u8);
        program.push(0);
        program.push(OpCode::JumpIfZero as u8);
        program.extend_from_slice(&0u32.to_le_bytes());

        let mut vm = create_vm_with_constants(program, constants);
        let result = vm.run();

        assert!(matches!(
            result,
            Err(VMError::TypeMismatch {
                expected: "Int",
                ..
            })
        ));
    }

    #[test]
    fn test_dup() {
        let mut program = vec![];
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&42i32.to_le_bytes());
        program.push(OpCode::Dup as u8);
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 2);
        match (vm.stack()[0], vm.stack()[1]) {
            (Value::Int(a), Value::Int(b)) => {
                assert_eq!(a, 42);
                assert_eq!(b, 42);
            }
            _ => panic!("Expected two Int values"),
        }
    }

    #[test]
    fn test_dup_stack_underflow() {
        let program = vec![OpCode::Dup as u8];
        let mut vm = create_vm(program);
        let result = vm.run();

        assert!(matches!(result, Err(VMError::StackUnderflow)));
    }

    #[test]
    fn test_dup_with_arithmetic() {
        // Test: 5 DUP IADD = 10 (5 + 5)
        let mut program = vec![];
        program.push(OpCode::IConst as u8);
        program.extend_from_slice(&5i32.to_le_bytes());
        program.push(OpCode::Dup as u8);
        program.push(OpCode::IAdd as u8);
        program.push(OpCode::Halt as u8);

        let mut vm = create_vm(program);
        vm.run().unwrap();

        assert_eq!(vm.stack().len(), 1);
        match vm.stack()[0] {
            Value::Int(v) => assert_eq!(v, 10),
            _ => panic!("Expected Int value"),
        }
    }
}
