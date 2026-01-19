use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Generation {
    Young,
    Old,
}

#[derive(Clone, Copy, Debug)]
pub enum Value {
    Int(i32),
    Object { generation: Generation, index: usize },
}

#[derive(Clone, Debug)]
pub enum ObjType {
    Str(Rc<String>),
}

#[derive(Debug)]
pub struct Obj {
    pub is_marked: bool,
    pub age: u8,
    pub data: ObjType,
}

impl Obj {
    pub fn new(data: ObjType) -> Self {
        Self {
            is_marked: false,
            age: 0,
            data,
        }
    }
}
