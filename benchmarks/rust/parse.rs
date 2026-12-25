// Parsing: builds a text of 2,000,000 numbers, then reads it five times
// byte by byte.
use std::fmt::Write;

fn main() {
    let mut text = String::new();
    let mut x: i64 = 42;
    for _ in 0..2000000 {
        x = (x * 1103515245 + 12345) % 2147483648;
        write!(text, "{}", x % 1000000).unwrap();
        text.push(' ');
    }
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut sum: i64 = 0;
    let mut count = 0;
    for _ in 0..5 {
        let mut value: i64 = 0;
        let mut at = 0;
        while at < n {
            let c = bytes[at];
            if c == b' ' {
                sum += value;
                value = 0;
                count += 1;
            } else {
                value = value * 10 + (c - b'0') as i64;
            }
            at += 1;
        }
    }
    println!("{sum}");
    println!("{count}");
}
