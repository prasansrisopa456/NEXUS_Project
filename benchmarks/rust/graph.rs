// Handles: 1,000,000 nodes in a vector, each with a link to another
// node, held as an index. The links are followed 20,000,000 times, and
// every node visited is changed.

struct Node {
    value: i64,
    next: Option<usize>,
}

fn main() {
    let n = 1000000;
    let mut nodes = Vec::new();
    for i in 0..n {
        nodes.push(Node { value: i as i64, next: None });
    }
    let mut x: i64 = 42;
    for i in 0..n {
        x = (x * 1103515245 + 12345) % 2147483648;
        nodes[i].next = Some((x % n as i64) as usize);
    }
    let mut at = 0;
    let mut sum: i64 = 0;
    for _ in 0..20000000 {
        sum += nodes[at].value;
        nodes[at].value += 1;
        if let Some(next) = nodes[at].next {
            at = next;
        }
    }
    println!("{sum}");
    println!("{}", nodes[at].value);
}
