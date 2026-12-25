//! One budget for a test program. An ordinary cargo run does its work on the calling thread.
//! The suite can lend a single case more workers by running it alone in its program.

/// Apply a check to each input once and collect results in input order. Pass seeds(n) for a
/// sampled law, or a range for fixed regressions and full-population measurements.
pub fn map<T: Send>(items: impl IntoIterator<Item = u32>, check: impl Fn(u32) -> T + Sync) -> Vec<T> {
    let workers = std::env::var("GEM_TEST_WORKERS").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    ordered(items.into_iter().collect(), workers, check)
}

fn ordered<T: Send>(items: Vec<u32>, workers: usize, check: impl Fn(u32) -> T + Sync) -> Vec<T> {
    let workers = workers.clamp(1, 4).min(items.len());
    if workers < 2 { return items.into_iter().map(check).collect(); }
    let check = &check;
    std::thread::scope(|s| {
        let jobs: Vec<_> = items.chunks(items.len().div_ceil(workers)).map(|chunk| {
            s.spawn(move || chunk.iter().copied().map(check).collect::<Vec<_>>())
        }).collect();
        jobs.into_iter().flat_map(|job| job.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::ordered;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    #[test]
    fn every_input_once_in_order_under_the_limit() {
        for workers in [0, 1, 2, 3, 4, 99] {
            let (busy, most, count) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
            let input = vec![71, 0, 4, 71, 35, 29, 1];
            let out = ordered(input.clone(), workers, |x| {
                most.fetch_max(busy.fetch_add(1, SeqCst) + 1, SeqCst);
                count.fetch_add(1, SeqCst);
                busy.fetch_sub(1, SeqCst);
                x
            });
            assert_eq!(out, input);
            assert_eq!(count.load(SeqCst), input.len());
            assert!(most.load(SeqCst) <= workers.clamp(1, 4));
            assert!(ordered(vec![], workers, |x| x).is_empty());
        }
    }

    #[test]
    #[should_panic(expected = "seed 7")]
    fn a_worker_failure_fails_the_test() {
        ordered(vec![5, 7], 2, |seed| assert!(seed != 7, "seed {seed}"));
    }
}

/// Check immutable fixtures in one pass. Each independent law keeps its first error.
/// Drop the fixture before generating the next one, even for the full population.
pub fn inspect<T, const N: usize>(items: impl IntoIterator<Item = T>, laws: [fn(&T) -> Result<(), String>; N]) -> [Result<(), String>; N] {
    let mut answers = std::array::from_fn(|_| Ok(()));
    for item in items {
        for (answer, law) in answers.iter_mut().zip(laws) {
            if answer.is_ok() { *answer = law(&item); }
        }
        if answers.iter().all(Result::is_err) { break; }
    }
    answers
}

#[test]
fn one_failure_does_not_hide_another() {
    let answers = inspect(1u32..=4, [
        |n| if *n > 1 { Err(n.to_string()) } else { Ok(()) },
        |n| if *n == 4 { Err("late".into()) } else { Ok(()) },
        |_| Ok(()),
    ]);
    assert_eq!(answers, [Err("2".into()), Err("late".into()), Ok(())]);
}
