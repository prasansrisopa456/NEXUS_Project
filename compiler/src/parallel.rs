//! Work that is done on several processors at once.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// How many things are done at once: one for each processor, or what
/// `NEXUS_JOBS` says.
fn jobs() -> usize {
    let asked = std::env::var("NEXUS_JOBS").ok().and_then(|jobs| jobs.parse::<usize>().ok()).filter(|jobs| *jobs > 0);
    asked.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |count| count.get()))
}

/// Does `work` for each item, several at once. The results are in the
/// order of the items, whichever was done first.
pub fn at_once<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..jobs().min(items.len()) {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(at) else { break };
                let result = work(item);
                done.lock().unwrap().push((at, result));
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}
