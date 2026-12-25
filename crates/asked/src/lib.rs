//! How much a test asks. While somebody works a law is tried on a few seeds, spread over all it knows and the same ones every time;
//! before a release, with `GEM_FULL=1`, on every one. Only how many are asked goes by that, never what is asked of them:
//!
//! * A law that holds for each seed by itself (a run can be won, a floor is whole) goes over `seeds` or `among`.
//! * A mean or a share needs the numbers its bounds were set with. It begins `if !gem_asked::all("why") { return; }`.
//! * What measures time is asked in full and with nobody beside it: `if !gem_asked::clock() { return; }`.
//!
//! Whatever is not asked says so past the harness, which keeps to itself what a passing test prints. `scripts/suite.mjs` gathers it.

mod work;
pub use work::{inspect, map};

use std::io::Write;
use std::ops::Range;

/// One in so many is asked while working, and never fewer than `LEAST`.
const ONE_IN: u32 = 20;
const LEAST: u32 = 4;

fn on(name: &str) -> bool { std::env::var(name).is_ok_and(|v| v == "1") }
/// Whether everything is asked.
pub fn full() -> bool { on("GEM_FULL") }

/// `0..n`, or a few of them.
pub fn seeds(n: u32) -> impl Iterator<Item = u32> + Clone + Send { among(0..n) }
/// The same for seeds that do not begin at nought.
pub fn among(all: Range<u32>) -> impl Iterator<Item = u32> + Clone + Send { few(all, full()).into_iter() }
fn few(all: Range<u32>, full: bool) -> Vec<u32> {
    let n = all.len() as u32;
    let k = (n / ONE_IN).max(LEAST);
    if full || n <= k { return all.collect(); }
    // Round the start of each bucket up. For 41 seeds the second quarter starts at 11, not 10.
    // Cycle through residues mod six so that a depth or a delver chosen by threes or twos is represented.
    let edge = |i: u32| (u64::from(i) * u64::from(n)).div_ceil(u64::from(k)) as u32;
    (0..k).map(|i| {
        let a = edge(i);
        let width = edge(i + 1) - a;
        if width < 6 { return all.start + a + (i * 7 + 3) % width; }
        let first = a + (width - 6) / 2;
        all.start + first + (i % 6 + 6 - first % 6) % 6
    }).collect()
}

/// Whether to ask what only the whole number of seeds can answer. If not, that is said.
pub fn all(why: &str) -> bool { full() || not_asked(why) }
/// Whether to measure time. The suite asks for that by itself when all else is over, and says so with `GEM_CLOCK`.
pub fn clock() -> bool { full() && std::env::var("GEM_CLOCK").map_or(true, |v| v != "0") || on("GEM_CLOCK") || not_asked("it measures time") }
fn not_asked(why: &str) -> bool {
    let of = std::thread::current();
    let _ = writeln!(std::io::stderr(), "[asked] not asked: {}: {why} (GEM_FULL=1 asks it)", of.name().unwrap_or("a test"));
    false
}

#[cfg(test)]
mod tests {
    use super::few;

    #[test]
    fn a_few_are_spread_over_all_and_are_the_same_every_time() {
        assert_eq!(few(0..1_000_000, false).len(), 50_000);
        for n in 0..2000 {
            let (some, all) = (few(5..5 + n, false), few(5..5 + n, true));
            assert_eq!((all.len() as u32, &some), (n, &few(5..5 + n, false)));
            assert!(some.is_sorted_by(|a, b| a < b) && some.iter().all(|s| all.contains(s)), "{n}: {some:?}");
            assert_eq!(some.len() as u32, n.min((n / 20).max(4)));
            // Something of each quarter, and of whatever goes by threes and by fours.
            if n >= 40 { for q in 0..4 { assert!(some.iter().any(|s| (s - 5) * 4 / n == q), "{n}: {some:?}"); } }
        }
        for n in [40, 60, 120, 200, 300, 400, 1000] { for by in [2, 3] { for r in 0..by { assert!(few(0..n, false).iter().any(|s| s % by == r), "{n} by {by}: {:?}", few(0..n, false)); } } }
    }
}
