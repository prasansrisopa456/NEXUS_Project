// Allocation: 200 rounds, each makes 20,000 short strings in a list and
// releases them all. 4,000,000 strings in total.
use std::fmt::Write;

fn main() {
    let mut total: i64 = 0;
    for round in 0..200 {
        let mut words = Vec::new();
        for i in 0..20000 {
            let mut word = String::new();
            write!(word, "{}", (i * 7 + round) as i64).unwrap();
            word.push_str("-item");
            words.push(word);
        }
        for i in 0..20000 {
            total += words[i].len() as i64;
        }
    }
    println!("{total}");
}
