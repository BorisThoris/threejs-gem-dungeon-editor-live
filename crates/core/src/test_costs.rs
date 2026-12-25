//! Opt-in counters for an isolated test process. No counters in ordinary game or test builds.
//! Each libtest/worker thread reports once, after its last step. No atomic updates in the loop.
use std::cell::Cell;
use std::io::Write;

#[derive(Default)]
struct Counts { worlds: Cell<u64>, floors: Cell<u64>, steps: Cell<u64> }
thread_local! { static COUNTS: Counts = Counts::default(); }

impl Drop for Counts {
    fn drop(&mut self) {
        let _ = writeln!(std::io::stderr().lock(), "[ether-cost] {} {} {}", self.worlds.get(), self.floors.get(), self.steps.get());
    }
}

pub fn world() { COUNTS.with(|c| c.worlds.set(c.worlds.get() + 1)); }
pub fn floor() { COUNTS.with(|c| c.floors.set(c.floors.get() + 1)); }
pub fn step() { COUNTS.with(|c| c.steps.set(c.steps.get() + 1)); }
