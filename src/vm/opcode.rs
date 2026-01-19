#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OpCode {
    Halt = 0x00,
    IConst = 0x01,
    IAdd = 0x02,
    ISub = 0x03,
    IMul = 0x04,
    LoadConst = 0x05,
    Print = 0x06,
    Jump = 0x07,
    JumpIfZero = 0x08,
    Dup = 0x09,
}
