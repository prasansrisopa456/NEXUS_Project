// Collections: a hash map from number to number. 500,000 keys are put
// in, 1,000,000 are looked up, and half are taken out. The map is
// `std::collections::HashMap`.
use std::collections::HashMap;

fn main() {
    let n = 500000;
    let mut m: HashMap<i64, i64> = HashMap::new();
    let mut x: i64 = 42;
    for i in 0..n {
        x = (x * 1103515245 + 12345) % 2147483648;
        m.insert(x % 1000000, i as i64);
    }
    println!("{}", m.len());
    let mut found = 0;
    let mut sum: i64 = 0;
    for _ in 0..1000000 {
        x = (x * 1103515245 + 12345) % 2147483648;
        let key = x % 1000000;
        if let Some(value) = m.get(&key) {
            found += 1;
            sum += value;
        }
    }
    println!("{found}");
    println!("{sum}");
    let mut removed = 0;
    let mut key: i64 = 0;
    while key < 1000000 {
        if m.remove(&key).is_some() {
            removed += 1;
        }
        key += 2;
    }
    println!("{removed}");
    println!("{}", m.len());
}
