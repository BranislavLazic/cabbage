use std::collections::HashMap;

use super::value::{Generation, Obj, ObjType, Value};

/// Generational mark and sweep GC
#[derive(Debug)]
pub struct GcHeap {
    young_gen: Vec<Option<Obj>>,
    old_gen: Vec<Option<Obj>>,
    young_limit: usize,
    old_limit: usize,
    promotion_threshold: u8,
}

impl GcHeap {
    pub fn new(young_limit: usize, old_limit: usize, promotion_threshold: u8) -> Self {
        Self {
            young_gen: Vec::new(),
            old_gen: Vec::new(),
            young_limit,
            old_limit,
            promotion_threshold,
        }
    }

    pub fn allocate(&mut self, obj_data: ObjType, stack: &mut [Value]) -> usize {
        if self.young_gen.len() >= self.young_limit {
            self.minor_gc(stack);

            if self.old_gen.len() >= self.old_limit {
                self.major_gc(stack);
            }
        }

        let obj = Obj::new(obj_data);
        self.young_gen.push(Some(obj));
        self.young_gen.len() - 1
    }

    pub fn get(&self, generation: Generation, index: usize) -> Option<&Obj> {
        let heap = match generation {
            Generation::Young => &self.young_gen,
            Generation::Old => &self.old_gen,
        };
        heap.get(index).and_then(|slot| slot.as_ref())
    }

    /// Minor GC:
    /// 1. Traverse stack to find indices of all reachable objects
    /// 2. Mark all objects in the young gen.
    /// 3. Traverse young gen. to find all marked objects
    /// 4. Unmark them and promote the "age"
    /// 5. If the object reaches the maturity, remove it from young gen and promote it to old gen.
    ///    Otherwise, keep it in young gen.
    /// 6. Create a map of old gen. "promotions" to traverse the stack again and
    ///    update generation to "Old" for all promoted objects
    pub fn minor_gc(&mut self, stack: &mut [Value]) {
        // Mark phase: mark all young objects reachable from stack
        for value in stack.iter() {
            if let Value::Object {
                generation: Generation::Young,
                index,
            } = value
            {
                if let Some(obj) = self.young_gen.get_mut(*index).and_then(|s| s.as_mut()) {
                    obj.is_marked = true;
                }
            }
        }

        // Sweep and promote phase
        let mut promotion_map = HashMap::new();

        for i in 0..self.young_gen.len() {
            if let Some(mut obj) = self.young_gen[i].take() {
                if obj.is_marked {
                    obj.is_marked = false;
                    obj.age += 1;

                    // Promote to old gen if mature enough
                    if obj.age >= self.promotion_threshold {
                        let new_idx = self.old_gen.len();
                        promotion_map.insert(i, new_idx);
                        self.old_gen.push(Some(obj));
                    } else {
                        // Keep in young gen
                        self.young_gen[i] = Some(obj);
                    }
                }
                // Unmarked objects are dropped (already taken)
            }
        }

        // Update stack references for promoted objects
        for val in stack.iter_mut() {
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

    /// Major GC:
    /// 1. Traverse stack to find all reachable objects
    /// 2. If the object is in either young or old gen., mark it
    /// 3. Sweep through both gens. and remove all unmarked objects
    pub fn major_gc(&mut self, stack: &[Value]) {
        // Mark phase: mark all objects reachable from stack
        for val in stack {
            if let Value::Object { generation, index } = val {
                let heap = match generation {
                    Generation::Young => &mut self.young_gen,
                    Generation::Old => &mut self.old_gen,
                };
                if let Some(obj) = heap.get_mut(*index).and_then(|s| s.as_mut()) {
                    obj.is_marked = true;
                }
            }
        }

        // Sweep phase: remove unmarked objects from both generations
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

    #[cfg(test)]
    pub fn young_gen_len(&self) -> usize {
        self.young_gen.iter().filter(|s| s.is_some()).count()
    }

    #[cfg(test)]
    pub fn old_gen_len(&self) -> usize {
        self.old_gen.iter().filter(|s| s.is_some()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn make_string_obj(s: &str) -> ObjType {
        ObjType::Str(Rc::new(s.to_string()))
    }

    #[test]
    fn test_allocate_returns_index() {
        let mut heap = GcHeap::new(10, 10, 3);
        let mut stack = vec![];

        let idx0 = heap.allocate(make_string_obj("first"), &mut stack);
        let idx1 = heap.allocate(make_string_obj("second"), &mut stack);

        assert_eq!(idx0, 0);
        assert_eq!(idx1, 1);
    }

    #[test]
    fn test_get_object() {
        let mut heap = GcHeap::new(10, 10, 3);
        let mut stack = vec![];

        let idx = heap.allocate(make_string_obj("hello"), &mut stack);
        let obj = heap.get(Generation::Young, idx);

        assert!(obj.is_some());
        match &obj.unwrap().data {
            ObjType::Str(s) => assert_eq!(s.as_str(), "hello"),
        }
    }

    #[test]
    fn test_get_invalid_index_returns_none() {
        let heap = GcHeap::new(10, 10, 3);
        assert!(heap.get(Generation::Young, 999).is_none());
        assert!(heap.get(Generation::Old, 999).is_none());
    }

    #[test]
    fn test_minor_gc_collects_unreachable() {
        let mut heap = GcHeap::new(10, 10, 3);
        let mut stack = vec![];

        // Allocate objects but don't keep references on stack
        heap.allocate(make_string_obj("garbage1"), &mut stack);
        heap.allocate(make_string_obj("garbage2"), &mut stack);

        assert_eq!(heap.young_gen_len(), 2);

        // Run minor GC with empty stack - all objects should be collected
        heap.minor_gc(&mut stack);

        assert_eq!(heap.young_gen_len(), 0);
    }

    #[test]
    fn test_minor_gc_preserves_reachable() {
        let mut heap = GcHeap::new(10, 10, 3);
        let mut stack = vec![];

        let idx = heap.allocate(make_string_obj("keep me"), &mut stack);
        stack.push(Value::Object {
            generation: Generation::Young,
            index: idx,
        });

        heap.minor_gc(&mut stack);

        assert_eq!(heap.young_gen_len(), 1);
        assert!(heap.get(Generation::Young, idx).is_some());
    }

    #[test]
    fn test_minor_gc_increments_age() {
        let mut heap = GcHeap::new(10, 10, 3);
        let mut stack = vec![];

        let idx = heap.allocate(make_string_obj("aging"), &mut stack);
        stack.push(Value::Object {
            generation: Generation::Young,
            index: idx,
        });

        assert_eq!(heap.get(Generation::Young, idx).unwrap().age, 0);

        heap.minor_gc(&mut stack);
        assert_eq!(heap.get(Generation::Young, idx).unwrap().age, 1);

        heap.minor_gc(&mut stack);
        assert_eq!(heap.get(Generation::Young, idx).unwrap().age, 2);
    }

    #[test]
    fn test_minor_gc_promotes_to_old_gen() {
        let mut heap = GcHeap::new(10, 10, 2); // promotion_threshold = 2
        let mut stack = vec![];

        let idx = heap.allocate(make_string_obj("promote me"), &mut stack);
        stack.push(Value::Object {
            generation: Generation::Young,
            index: idx,
        });

        // First GC: age becomes 1
        heap.minor_gc(&mut stack);
        assert_eq!(heap.young_gen_len(), 1);
        assert_eq!(heap.old_gen_len(), 0);

        // Second GC: age becomes 2, meets threshold, promoted
        heap.minor_gc(&mut stack);
        assert_eq!(heap.old_gen_len(), 1);

        // Stack reference should be updated
        match stack[0] {
            Value::Object { generation, index } => {
                assert_eq!(generation, Generation::Old);
                assert_eq!(index, 0);
            }
            _ => panic!("Expected Object"),
        }

        // Object should be retrievable from old gen
        assert!(heap.get(Generation::Old, 0).is_some());
    }

    #[test]
    fn test_major_gc_collects_from_both_gens() {
        let mut heap = GcHeap::new(10, 10, 1); // immediate promotion
        let mut stack = vec![];

        // Allocate and promote an object
        let idx = heap.allocate(make_string_obj("old garbage"), &mut stack);
        stack.push(Value::Object {
            generation: Generation::Young,
            index: idx,
        });
        heap.minor_gc(&mut stack); // promotes to old gen

        // Allocate young gen object
        heap.allocate(make_string_obj("young garbage"), &mut stack);

        // Clear stack (no references)
        stack.clear();

        assert_eq!(heap.old_gen_len(), 1);
        assert!(heap.young_gen_len() >= 1);

        // Major GC should collect both
        heap.major_gc(&stack);

        assert_eq!(heap.young_gen_len(), 0);
        assert_eq!(heap.old_gen_len(), 0);
    }

    #[test]
    fn test_major_gc_preserves_reachable_in_both_gens() {
        let mut heap = GcHeap::new(10, 10, 1);
        let mut stack = vec![];

        // Create and promote object to old gen
        let idx = heap.allocate(make_string_obj("old survivor"), &mut stack);
        stack.push(Value::Object {
            generation: Generation::Young,
            index: idx,
        });
        heap.minor_gc(&mut stack);

        // Create young gen object
        let young_idx = heap.allocate(make_string_obj("young survivor"), &mut stack);
        stack.push(Value::Object {
            generation: Generation::Young,
            index: young_idx,
        });

        heap.major_gc(&stack);

        assert_eq!(heap.young_gen_len(), 1);
        assert_eq!(heap.old_gen_len(), 1);
    }

    #[test]
    fn test_allocation_triggers_minor_gc() {
        let mut heap = GcHeap::new(2, 10, 3); // young_limit = 2
        let mut stack = vec![];

        // Fill young gen
        heap.allocate(make_string_obj("obj1"), &mut stack);
        heap.allocate(make_string_obj("obj2"), &mut stack);

        assert_eq!(heap.young_gen_len(), 2);

        // Next allocation should trigger minor GC
        // Since nothing is on stack, previous objects get collected
        heap.allocate(make_string_obj("obj3"), &mut stack);

        // Only obj3 should remain
        assert_eq!(heap.young_gen_len(), 1);
    }

    #[test]
    fn test_mixed_stack_values() {
        let mut heap = GcHeap::new(10, 10, 3);
        let mut stack: Vec<Value> = vec![];

        // Mix integers and objects on stack
        stack.push(Value::Int(42));
        let idx = heap.allocate(make_string_obj("object"), &mut stack);
        stack.push(Value::Object {
            generation: Generation::Young,
            index: idx,
        });
        stack.push(Value::Int(100));

        heap.minor_gc(&mut stack);

        // Object should survive, integers unchanged
        assert_eq!(heap.young_gen_len(), 1);
        assert!(matches!(stack[0], Value::Int(42)));
        assert!(matches!(stack[2], Value::Int(100)));
    }
}
