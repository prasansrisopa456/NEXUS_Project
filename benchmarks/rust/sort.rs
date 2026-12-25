// Collections: sorts a list of 2,000,000 numbers with a quicksort
// written in the program.

fn sort(xs: &mut Vec<i64>, low: i32, high: i32) {
    if low >= high {
        return;
    }
    let pivot = xs[(low + (high - low) / 2) as usize];
    let mut i = low;
    let mut j = high;
    while i <= j {
        while xs[i as usize] < pivot {
            i += 1;
        }
        while xs[j as usize] > pivot {
            j -= 1;
        }
        if i <= j {
            xs.swap(i as usize, j as usize);
            i += 1;
            j -= 1;
        }
    }
    sort(xs, low, j);
    sort(xs, i, high);
}

fn main() {
    let n: i32 = 2000000;
    let mut xs = Vec::new();
    let mut x: i64 = 42;
    for _ in 0..n {
        x = (x * 1103515245 + 12345) % 2147483648;
        xs.push(x);
    }
    sort(&mut xs, 0, n - 1);
    let mut sum: i64 = 0;
    for i in 0..n {
        sum += xs[i as usize] % 1000 * (i % 7) as i64;
    }
    println!("{}", xs[0]);
    println!("{}", xs[(n - 1) as usize]);
    println!("{sum}");
}
