// Values that come and go: 200,000 values stay in a vector of slots
// while 5,000,000 times one of them is removed, another is read through
// its index, and a new one is added in the place that became free. The
// free slots form a list, as in an arena of NEXUS; an index is checked
// against the length and against the state of its slot, and has no
// generation.

struct Item {
    id: i64,
    weight: i64,
}

enum Slot {
    Full(Item),
    Free(Option<usize>),
}

struct Slab {
    slots: Vec<Slot>,
    free: Option<usize>,
    len: usize,
}

impl Slab {
    fn add(&mut self, item: Item) -> usize {
        self.len += 1;
        match self.free {
            Some(at) => {
                if let Slot::Free(next) = self.slots[at] {
                    self.free = next;
                }
                self.slots[at] = Slot::Full(item);
                at
            }
            None => {
                self.slots.push(Slot::Full(item));
                self.slots.len() - 1
            }
        }
    }

    fn remove(&mut self, at: usize) -> Item {
        match std::mem::replace(&mut self.slots[at], Slot::Free(self.free)) {
            Slot::Full(item) => {
                self.free = Some(at);
                self.len -= 1;
                item
            }
            Slot::Free(_) => panic!("the value of this index is not in the slab"),
        }
    }

    fn get(&self, at: usize) -> &Item {
        match &self.slots[at] {
            Slot::Full(item) => item,
            Slot::Free(_) => panic!("the value of this index is not in the slab"),
        }
    }
}

fn main() {
    let live = 200000;
    let mut items = Slab { slots: Vec::new(), free: None, len: 0 };
    let mut handles = Vec::new();
    for i in 0..live {
        handles.push(items.add(Item { id: i as i64, weight: (i % 7) as i64 }));
    }
    let mut x: i64 = 42;
    let mut sum: i64 = 0;
    for _ in 0..5000000 {
        x = (x * 1103515245 + 12345) % 2147483648;
        let at = (x % live as i64) as usize;
        let old = items.remove(handles[at]);
        sum += old.id;
        x = (x * 1103515245 + 12345) % 2147483648;
        let other = (x % live as i64) as usize;
        if other != at {
            sum += items.get(handles[other]).weight;
        }
        handles[at] = items.add(Item { id: old.id + 1, weight: old.weight });
    }
    println!("{sum}");
    println!("{}", items.len);
}
