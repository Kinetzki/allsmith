//! Spreads work over several threads.

use std::{
    iter,
    num::NonZero,
    panic::resume_unwind,
    sync::{Mutex, PoisonError},
    thread,
};

/// The rest of the program needs some cores too.
const MOST_THREADS: usize = 12;

/// Does the work for every part. The results keep the order of the parts.
pub fn map<T: Send, R: Send>(parts: Vec<T>, work: impl Fn(T) -> R + Sync) -> Vec<R> {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    let helpers = cores.min(MOST_THREADS).min(parts.len()).saturating_sub(1);
    let queue = Mutex::new(parts.into_iter().enumerate());
    let run = || {
        let next = || queue.lock().unwrap_or_else(PoisonError::into_inner).next();
        iter::from_fn(next).map(|(place, part)| (place, work(part))).collect::<Vec<_>>()
    };
    let mut results = thread::scope(|scope| {
        // A thread that cannot be started does no harm, because the others do its share.
        let start = |_| thread::Builder::new().spawn_scoped(scope, run).ok();
        let helpers: Vec<_> = (0..helpers).filter_map(start).collect();
        let mut results = run();
        for helper in helpers {
            results.extend(helper.join().unwrap_or_else(|panic| resume_unwind(panic)));
        }
        results
    });
    results.sort_unstable_by_key(|(place, _)| *place);
    results.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn results_keep_the_order_of_the_parts() {
        for count in [0, 1, 2, 1000] {
            // The first parts take longest, so they are done last.
            let work = |part: u64| {
                thread::sleep(Duration::from_millis(5_u64.saturating_sub(part)));
                part * 2
            };
            assert_eq!(map((0..count).collect(), work), (0..count).map(|part| part * 2).collect::<Vec<_>>());
        }
    }
}
