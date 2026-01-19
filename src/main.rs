use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug)]
#[repr(u8)]
enum OpCode {
    Halt = 0x00,
    IConst = 0x01,
    IAdd = 0x02,
    ISub = 0x03,
    IMul = 0x04,
    LoadConst = 0x05,
    PrintObject = 0x06,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Generation {
    Young,
    Old,
}

#[derive(Clone, Copy, Debug)]
enum Value {
    Int(i32),
    Object {
        generation: Generation,
        index: usize,
    },
}

#[derive(Clone, Debug)]
enum ObjType {
    Str(Rc<String>),
}

#[derive(Debug)]
struct Obj {
    is_marked: bool,
    age: u8,
    data: ObjType,
}

#[derive(Debug)]
struct VM {
    pc: usize,
    stack: Vec<Value>,
    young_gen: Vec<Option<Obj>>,
    old_gen: Vec<Option<Obj>>,
    const_pool: Vec<ObjType>,
    instructions: Vec<u8>,
    young_limit: usize,
    old_limit: usize,
    promotion_threshold: u8,
}

impl VM {
    fn new(
        program: Vec<u8>,
        const_pool: Vec<ObjType>,
        young_limit: usize,
        old_limit: usize,
    ) -> Self {
        Self {
            pc: 0,
            stack: Vec::new(),
            young_gen: Vec::new(),
            old_gen: Vec::new(),
            const_pool,
            instructions: program,
            young_limit,
            old_limit,
            promotion_threshold: 2,
        }
    }

    fn run(&mut self) {
        while self.pc < self.instructions.len() {
            let opcode = self.next_byte();
            match opcode {
                0x01 => {
                    let iconst = self.next_i32();
                    self.stack.push(Value::Int(iconst));
                }
                0x02 => {
                    let (lhs, rhs) = self.pop_int_pair();
                    self.stack.push(Value::Int(lhs + rhs));
                }
                0x03 => {
                    let (lhs, rhs) = self.pop_int_pair();
                    self.stack.push(Value::Int(lhs - rhs));
                }
                0x04 => {
                    let (lhs, rhs) = self.pop_int_pair();
                    self.stack.push(Value::Int(lhs * rhs));
                }
                0x05 => {
                    let idx = self.next_byte() as usize;
                    let obj = self.const_pool[idx].clone();
                    let heap_idx = self.allocate_object(obj);
                    self.stack.push(Value::Object {
                        generation: Generation::Young,
                        index: heap_idx,
                    });
                }
                0x06 => {
                    let val = self.stack.pop().unwrap();
                    let obj = self.get_obj(val).unwrap();
                    match &obj.data {
                        ObjType::Str(s) => println!("{}", s),
                    }
                }
                0x00 => break,
                _ => panic!("Unknown opcode: 0x{:02X}", opcode),
            }
        }
    }

    fn allocate_object(&mut self, obj_data: ObjType) -> usize {
        if self.young_gen.len() >= self.young_limit {
            self.minor_gc();

            if self.old_gen.len() >= self.old_limit {
                self.major_gc();
            }
        }

        let obj = Obj {
            is_marked: false,
            age: 0,
            data: obj_data,
        };
        self.young_gen.push(Some(obj));
        self.young_gen.len() - 1
    }

    // Minor GC:
    // 1. Traverse stack to find indices of all reachable objects
    // 2. Mark all objects in the young gen.
    // 3. Traverse young gen. to find all marked objects
    // 4. Unmark them and promote the "age"
    // 5. If the object reaches the maturity, remove it from young gen and promote it to old gen.
    //    Otherwise, keep it in young gen.
    // 6. Create a map of old gen. "promotions" to traverse the stack again and
    //    update generation to "Old" for all promoted objects
    fn minor_gc(&mut self) {
        for value in &mut self.stack {
            if let Value::Object {
                generation: Generation::Young,
                index,
            } = value
            {
                if let Some(obj) = self.young_gen[*index].as_mut() {
                    obj.is_marked = true;
                }
            }
        }

        let mut promotion_map = HashMap::new();

        for i in 0..self.young_gen.len() {
            if let Some(mut obj) = self.young_gen[i].take() {
                if obj.is_marked {
                    obj.is_marked = false;
                    obj.age += 1;

                    // promote to old gen.
                    if obj.age >= self.promotion_threshold {
                        let new_idx = self.old_gen.len();
                        promotion_map.insert(i, new_idx);
                        self.old_gen.push(Some(obj));
                    } else {
                        // or put back to young gen.
                        self.young_gen[i] = Some(obj);
                    }
                }
            }
        }

        for val in &mut self.stack {
            if let Value::Object {
                generation: Generation::Young,
                index,
            } = val
            {
                if let Some(&new_idx) = promotion_map.get(index) {
                    *val = Value::Object {
                        generation: Generation::Old,
                        index: new_idx,
                    };
                }
            }
        }
    }

    // Major GC:
    // 1. Traverse stack to find all reachable objects
    // 2. If the object is in either young or old gen., mark it
    // 3. Sweep through both gens. and remove all unmarked objects
    fn major_gc(&mut self) {
        for val in &self.stack {
            if let Value::Object { generation, index } = val {
                let heap = match generation {
                    Generation::Young => &mut self.young_gen,
                    Generation::Old => &mut self.old_gen,
                };
                if let Some(obj) = heap[*index].as_mut() {
                    obj.is_marked = true;
                }
            }
        }

        for slot in self.young_gen.iter_mut().chain(self.old_gen.iter_mut()) {
            if let Some(obj) = slot {
                if obj.is_marked {
                    obj.is_marked = false;
                } else {
                    *slot = None;
                }
            }
        }
    }

    fn get_obj(&self, value: Value) -> Option<&Obj> {
        if let Value::Object { generation, index } = value {
            let heap = match generation {
                Generation::Young => &self.young_gen,
                Generation::Old => &self.old_gen,
            };

            return heap.get(index).and_then(|slot| slot.as_ref());
        }
        None
    }

    fn pop_int_pair(&mut self) -> (i32, i32) {
        let Some(Value::Int(lhs)) = self.stack.pop() else {
            panic!("stack underflow")
        };
        let Some(Value::Int(rhs)) = self.stack.pop() else {
            panic!("stack underflow")
        };
        (lhs, rhs)
    }

    fn next_byte(&mut self) -> u8 {
        let b = self.instructions[self.pc];
        self.pc += 1;
        b
    }

    fn next_i32(&mut self) -> i32 {
        let bytes = self.instructions[self.pc..self.pc + 4].try_into().unwrap();
        self.pc += 4;
        i32::from_le_bytes(bytes)
    }
}

fn main() {
    let program_add = vec![
        0x01, 0x0A, 0x00, 0x00, 0x00, // IConst 10
        0x01, 0x14, 0x00, 0x00, 0x00, // IConst 20
        0x02, // IAdd
        0x00, // Halt
    ];

    let program_mul = vec![
        0x01, 0x0A, 0x00, 0x00, 0x00, // IConst 10
        0x01, 0x14, 0x00, 0x00, 0x00, // IConst 40
        0x04, // IMul
        0x00, // Halt
    ];

    let const_pool: Vec<ObjType> = vec![ObjType::Str(Rc::from(String::from("Hello world")))];
    let obj_program = vec![
        0x05, 0x00, // LoadConst 0x00
        0x06, // PrintObject
        0x00,
    ];
    let mut vm = VM::new(obj_program, const_pool, 1024, 4096);
    vm.run();

    println!("result: {:?}", vm);
}
