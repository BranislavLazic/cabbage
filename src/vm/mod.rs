pub mod error;
pub mod gc;
pub mod opcode;
pub mod value;
pub mod vm;

pub use error::VMError;
pub use opcode::OpCode;
pub use value::{Generation, Obj, ObjType, Value};
pub use vm::VM;
