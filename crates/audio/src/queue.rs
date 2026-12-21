//! One writer, one reader, no locks and no allocation after birth: how the game talks to the audio callback.
//! Where there is only one thread (the web) it is simply a ring.

use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::*};

struct Ring<T> { slots: Box<[UnsafeCell<MaybeUninit<T>>]>, /// Next to read, next to write; both only ever count up.
    head: AtomicUsize, tail: AtomicUsize }
// Safety: a slot is written only by the one `Tx` before `tail` passes it, and read only by the one `Rx` after.
unsafe impl<T: Send> Sync for Ring<T> {}
unsafe impl<T: Send> Send for Ring<T> {}

pub struct Tx<T>(Arc<Ring<T>>);
pub struct Rx<T>(Arc<Ring<T>>);

/// `size` must be a power of two. `Copy` keeps it honest: nothing in the ring ever needs dropping.
pub fn queue<T: Copy>(size: usize) -> (Tx<T>, Rx<T>) {
    assert!(size.is_power_of_two());
    let ring = Arc::new(Ring { slots: (0..size).map(|_| UnsafeCell::new(MaybeUninit::uninit())).collect(), head: AtomicUsize::new(0), tail: AtomicUsize::new(0) });
    (Tx(ring.clone()), Rx(ring))
}
impl<T: Copy> Tx<T> {
    /// False when full: the reader has stalled, and a late sound is worth less than no sound.
    pub fn push(&mut self, v: T) -> bool {
        let r = &*self.0;
        let tail = r.tail.load(Relaxed);
        if tail.wrapping_sub(r.head.load(Acquire)) >= r.slots.len() { return false; }
        unsafe { (*r.slots[tail & (r.slots.len() - 1)].get()).write(v); }
        r.tail.store(tail.wrapping_add(1), Release);
        true
    }
}
impl<T: Copy> Rx<T> {
    pub fn pop(&mut self) -> Option<T> {
        let r = &*self.0;
        let head = r.head.load(Relaxed);
        if head == r.tail.load(Acquire) { return None; }
        let v = unsafe { (*r.slots[head & (r.slots.len() - 1)].get()).assume_init() };
        r.head.store(head.wrapping_add(1), Release);
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn everything_arrives_once_and_in_order() {
        let (mut tx, mut rx) = super::queue::<u32>(64);
        let reader = std::thread::spawn(move || { let mut want = 0; while want < 100_000 { if let Some(v) = rx.pop() { assert_eq!(v, want); want += 1; } } });
        for i in 0..100_000 { while !tx.push(i) { std::thread::yield_now(); } }
        reader.join().unwrap();
    }
    #[test]
    fn a_full_queue_refuses() {
        let (mut tx, mut rx) = super::queue::<u8>(4);
        for i in 0..4 { assert!(tx.push(i)); }
        assert!(!tx.push(9));
        assert_eq!(rx.pop(), Some(0));
        assert!(tx.push(9));
    }
}
