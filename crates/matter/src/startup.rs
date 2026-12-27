//! Optional scope notifications for the browser diagnostics receiver.

use std::cell::Cell;

type Begin = fn() -> f64;
type End = fn(&'static str, f64);
thread_local! { static RECEIVER: Cell<Option<(Begin, End)>> = const { Cell::new(None) }; }

pub fn listen(begin: Begin, end: End) { RECEIVER.set(Some((begin, end))); }
pub fn stop() { RECEIVER.set(None); }

pub struct Span(Option<(&'static str, f64, End)>);

pub fn span(work: &'static str) -> Span {
    Span(RECEIVER.get().map(|(begin, end)| (work, begin(), end)))
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some((work, start, end)) = self.0 { end(work, start); }
    }
}
