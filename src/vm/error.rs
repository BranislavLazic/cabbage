use std::fmt;

use super::value::{Generation, Value};

#[derive(Debug)]
pub enum VMError {
    StackUnderflow,
    InvalidOpcode(u8),
    InvalidConstIndex(usize),
    InvalidHeapIndex { generation: Generation, index: usize },
    TypeMismatch { expected: &'static str, found: Value },
    UnexpectedEndOfBytecode,
}

impl fmt::Display for VMError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StackUnderflow => write!(f, "stack underflow"),
            Self::InvalidOpcode(op) => write!(f, "unknown opcode: 0x{:02X}", op),
            Self::InvalidConstIndex(idx) => write!(f, "invalid constant pool index: {}", idx),
            Self::InvalidHeapIndex { generation, index } => {
                write!(f, "invalid {:?} heap index: {}", generation, index)
            }
            Self::TypeMismatch { expected, found } => {
                write!(f, "type mismatch: expected {}, found {:?}", expected, found)
            }
            Self::UnexpectedEndOfBytecode => write!(f, "unexpected end of bytecode"),
        }
    }
}

impl std::error::Error for VMError {}
