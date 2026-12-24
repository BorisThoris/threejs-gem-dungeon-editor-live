//! Long work that can stop part-way: a function written as if it ran in one go, with a `breath` wherever it may be put
//! down. Whoever drives it either runs it to its end (`now`) or takes it a breath at a time (`Slow::step`). What comes out is
//! the same.

use std::pin::Pin;
use std::task::{Context, Poll, Waker};

/// Work that has been begun.
pub struct Slow<T>(Pin<Box<dyn Future<Output = T> + Send>>);
impl<T> Slow<T> {
    pub fn new(work: impl Future<Output = T> + Send + 'static) -> Slow<T> { Slow(Box::pin(work)) }
    /// On to the next breath. What it was all for, once; do not ask again after that.
    pub fn step(&mut self) -> Option<T> { poll(self.0.as_mut()) }
    /// The rest of it in one go.
    pub fn finish(mut self) -> T { loop { if let Some(t) = self.step() { return t; } } }
}
/// All of it at once.
pub fn now<T>(work: impl Future<Output = T>) -> T {
    let mut work = std::pin::pin!(work);
    loop { if let Some(t) = poll(work.as_mut()) { return t; } }
}
/// One step of work that is kept by somebody else.
pub fn poll<T, F: Future<Output = T> + ?Sized>(work: Pin<&mut F>) -> Option<T> {
    match work.poll(&mut Context::from_waker(Waker::noop())) { Poll::Ready(t) => Some(t), Poll::Pending => None }
}
/// A place to stop.
pub async fn breath() {
    let mut taken = false;
    std::future::poll_fn(|_| if std::mem::replace(&mut taken, true) { Poll::Ready(()) } else { Poll::Pending }).await
}
