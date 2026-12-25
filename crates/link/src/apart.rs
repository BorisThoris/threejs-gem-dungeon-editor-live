//! A party in which everybody has a dungeon of their own: the same seed, no meeting. Every machine works all of them out, so
//! that a session has real worlds to keep in step before there is one for several.

use crate::SEATS;
use crate::party::Party;
use gem_core::tape::{Between, Entry, Recorder, Start, Tape};
use gem_core::*;

struct One { w: World, r: Recorder }
impl One {
    fn new(start: Start) -> Option<One> { let w = start.world()?; let r = Recorder::new(start, &w)?; Some(One { w, r }) }
    fn step(&mut self, i: &Input) { self.w.step(i); self.r.step(i, None, &self.w); }
    fn does(&mut self, b: &Between) { b.on(&mut self.w); self.r.between(b.clone(), &self.w); }
}

/// Steps of a tape that are played again, at most: half an hour.
const LONG: u32 = 30 * 60 * 60;
/// Between two tapes in a save.
const NEXT: char = '\u{1e}';

pub struct Apart { seed: u32, all: [Option<One>; SEATS], /// The tape of the world that is lent out, and whose that is.
    lent: Option<(usize, Recorder)> }
impl Apart {
    /// With somebody at the first seat.
    pub fn new(seed: u32, delver: Delver) -> Apart { let mut a = Apart { seed, all: [const { None }; SEATS], lent: None }; a.comes(0, delver); a }
    pub fn world(&self, seat: usize) -> Option<&World> { self.all.get(seat)?.as_ref().map(|o| &o.w) }
    /// Somebody's world, for as long as it is only looked at. It has to be back before the next step.
    pub fn lend(&mut self, seat: usize) -> Option<World> { let One { w, r } = self.all.get_mut(seat)?.take()?; self.lent = Some((seat, r)); Some(w) }
    pub fn back(&mut self, w: World) { if let Some((seat, r)) = self.lent.take() { self.all[seat] = Some(One { w, r }); } }
    /// For a test that wants two to part.
    pub fn world_mut(&mut self, seat: usize) -> Option<&mut World> { self.all.get_mut(seat)?.as_mut().map(|o| &mut o.w) }
}
impl Party for Apart {
    fn step(&mut self, given: &[Input; SEATS]) { for (o, i) in self.all.iter_mut().zip(given) { if let Some(o) = o { o.w.events.clear(); o.step(i); } } }
    fn heard(&mut self, seat: usize, into: &mut Vec<Event>) { for (k, o) in self.all.iter_mut().enumerate() { if let Some(o) = o { if k == seat { into.append(&mut o.w.events); } else { o.w.events.clear(); } } } }
    fn does(&mut self, seat: usize, what: &Between) { if let Some(o) = &mut self.all[seat] { o.does(what); } }
    fn comes(&mut self, seat: usize, delver: Delver) { self.all[seat] = One::new(Start::New { seed: self.seed, delver }); }
    fn goes(&mut self, seat: usize) { self.all[seat] = None; }
    fn sums(&self) -> Vec<(&'static str, u64)> {
        let mut o: Vec<(&'static str, u64)> = vec![];
        for (seat, of) in self.all.iter().enumerate() { for (k, (name, n)) in of.iter().flat_map(|of| tape::sums(&of.w)).enumerate() {
            if o.len() <= k { o.push((name, 0)); }
            o[k].1 = (o[k].1.rotate_left(17) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(seat as u64);
        } }
        o
    }
    /// What was done to them, which whoever reads it does again.
    fn save(&self) -> Option<String> { Some(self.all.iter().fold(format!("apart1 {}", self.seed), |s, o| s + &NEXT.to_string() + &o.as_ref().map_or(String::new(), |o| o.r.tape().to_text()))) }
    fn read(text: &str) -> Option<Apart> {
        let mut parts = text.split(NEXT);
        let mut a = Apart { seed: parts.next()?.strip_prefix("apart1 ")?.parse().ok()?, all: [const { None }; SEATS], lent: None };
        for o in &mut a.all {
            let text = parts.next()?;
            if text.is_empty() { continue; }
            let t = Tape::from_text(text).filter(|t| t.steps() <= LONG)?;
            let mut one = One::new(t.start.clone())?;
            for e in &t.entries { match e {
                Entry::Steps { n, given, .. } => for _ in 0..*n { one.w.events.clear(); one.step(&given.input()); },
                Entry::Between(b) => one.does(b),
                Entry::Mark(_) => {}
            } }
            *o = Some(one);
        }
        parts.next().is_none().then_some(a)
    }
    fn landing(&self) -> bool { self.all.iter().flatten().any(|o| o.w.phase == Phase::Descend || o.w.dwell < 3.) }
}
