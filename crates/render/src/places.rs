//! A few places for many who could have one: lights, shadows. Whoever matters most has them. One that loses its place fades out in
//! it before anybody else comes in, so there are never more than there may be and nothing appears or goes at once.

/// Whoever has a place is worth so much more than one who wants it, or two alike would take turns.
const KEEPS: f32 = 1.35;
/// Seconds to come in, and to go.
const COMES: f32 = 0.22;
const GOES: f32 = 0.3;

/// Somebody who would have a place: a number of its own, what it is worth, and what is to be put there.
#[derive(Clone, Copy, Debug)]
pub struct Want<T> { pub key: u64, pub worth: f32, pub what: T }
#[derive(Clone, Copy, Debug)]
pub struct Held<T> { key: u64, /// How far in it is, 0 to 1.
    pub k: f32, stays: bool, pub what: T }
#[derive(Debug)]
pub struct Places<T, const N: usize> { pub held: Vec<Held<T>>, begun: bool }
impl<T, const N: usize> Default for Places<T, N> { fn default() -> Self { Places { held: Vec::with_capacity(N), begun: false } } }

impl<T: Copy, const N: usize> Places<T, N> {
    pub fn forget(&mut self) { self.held.clear(); self.begun = false; }
    /// One more frame. `eases` brings what is there to what it is now. The order of `wants` makes no difference; they are used up.
    pub fn settle(&mut self, wants: &mut Vec<Want<T>>, dt: f32, eases: impl Fn(&mut T, &T)) {
        wants.retain(|w| w.worth > 0.);
        for w in wants.iter_mut() { if self.held.iter().any(|h| h.key == w.key) { w.worth *= KEEPS; } }
        wants.sort_unstable_by(|a, b| b.worth.total_cmp(&a.worth).then(a.key.cmp(&b.key)));
        wants.truncate(N);
        for h in &mut self.held {
            let w = wants.iter().find(|w| w.key == h.key);
            h.stays = w.is_some();
            if let Some(w) = w { eases(&mut h.what, &w.what); }
            h.k = if h.stays { (h.k + dt / COMES).min(1.) } else { h.k - dt / GOES };
        }
        self.held.retain(|h| h.k > 0.);
        // The first time anybody looks, they are simply there.
        let from = if self.begun { (dt / COMES).clamp(0.01, 1.) } else { 1. };
        self.begun = true;
        for w in wants.drain(..) {
            if self.held.len() == N { break; }
            if self.held.iter().all(|h| h.key != w.key) { self.held.push(Held { key: w.key, k: from, stays: true, what: w.what }); }
        }
    }
    #[cfg(test)]
    pub fn keys(&self) -> Vec<u64> { let mut k: Vec<u64> = self.held.iter().filter(|h| h.stays).map(|h| h.key).collect(); k.sort_unstable(); k }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;
    fn want(key: u64, worth: f32) -> Want<f32> { Want { key, worth, what: worth } }

    #[test]
    fn the_order_they_ask_in_makes_no_difference() {
        let all: Vec<_> = (0..40u64).map(|k| want(k, ((k * 7) % 11) as f32 + 1.)).collect();
        let picked = |v: Vec<Want<f32>>| { let mut p = Places::<f32, 8>::default(); for _ in 0..5 { p.settle(&mut v.clone(), DT, |a, b| *a = *b); } p.keys() };
        let first = picked(all.clone());
        assert_eq!(first.len(), 8);
        let mut back = all.clone();
        back.reverse();
        assert_eq!(first, picked(back));
        let mut round = all.clone();
        for _ in 0..40 { round.rotate_left(3); assert_eq!(first, picked(round.clone())); }
    }

    #[test]
    fn nothing_comes_or_goes_at_once_and_there_are_never_too_many() {
        let mut p = Places::<f32, 3>::default();
        p.settle(&mut (0..3).map(|k| want(k, 1.)).collect(), DT, |_, _| {});
        assert!(p.held.iter().all(|h| h.k == 1.));
        let mut was: Vec<(u64, f32)> = p.held.iter().map(|h| (h.key, h.k)).collect();
        // Two others are worth far more all of a sudden; one hardly more, and gets nothing for it.
        for n in 0..60 {
            p.settle(&mut vec![want(0, 1.), want(1, 1.), want(2, 1.), want(3, 9.), want(4, 9.), want(5, 1.2)], DT, |_, _| {});
            assert!(p.held.len() <= 3);
            for h in &p.held { let before = was.iter().find(|w| w.0 == h.key).map_or(0., |w| w.1); assert!((h.k - before).abs() < 0.1, "{n}: {} from {before} to {}", h.key, h.k); }
            for w in &was { if p.held.iter().all(|h| h.key != w.0) { assert!(w.1 < 0.1, "{n}: {} went at {}", w.0, w.1); } }
            was = p.held.iter().map(|h| (h.key, h.k)).collect();
        }
        assert_eq!(p.keys(), [0, 3, 4]);
        assert!(p.held.iter().all(|h| h.k == 1.));
        for _ in 0..60 { p.settle(&mut vec![], DT, |_, _| {}); }
        assert!(p.held.is_empty());
    }
}
