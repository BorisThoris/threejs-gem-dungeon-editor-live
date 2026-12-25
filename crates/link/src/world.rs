//! One dungeon with everybody in it, as the session asks for it.

use crate::SEATS;
use crate::party::Party;
use gem_core::tape::Between;
use gem_core::*;

/// Steps between two sums of all of it.
const MARKS: u32 = 600;

pub struct Together { /// Not here while it is lent.
    w: Option<World>, at: u32, /// The sum of all of it at every so many steps, for whoever wants to hold two of them against each other.
    pub marks: Vec<(u32, u64)> }
impl Together {
    /// With somebody at the first seat.
    pub fn new(seed: u32, delver: Delver) -> Together {
        Together { w: Some(World::party(seed, &[delver])), at: 0, marks: vec![] }
    }
    /// Between two steps, with the first one seated.
    pub fn world(&self) -> &World { self.w.as_ref().expect("the world is lent") }
    fn w(&mut self) -> &mut World { self.w.as_mut().expect("the world is lent") }
    /// For a test that wants two to part.
    pub fn world_mut(&mut self) -> &mut World { self.w() }
    /// The world as somebody has it, for as long as it is only looked at. It has to be back before the next step.
    pub fn lend(&mut self, seat: usize) -> Option<World> {
        if seat >= self.w.as_ref()?.seats() { return None; }
        let mut w = self.w.take()?;
        w.sit(seat);
        Some(w)
    }
    pub fn back(&mut self, mut w: World) { w.sit(0); self.w = Some(w); }
}
impl Party for Together {
    fn step(&mut self, given: &[Input; SEATS]) {
        let w = self.w.as_mut().expect("the world is lent");
        let given = &given[..w.seats()];
        w.step_party(given);
        self.at += 1;
        if self.at.is_multiple_of(MARKS) { let all = self.sums().iter().fold(0u64, |h, s| (h.rotate_left(17) ^ s.1).wrapping_mul(0x9e37_79b9_7f4a_7c15)); self.marks.push((self.at, all)); if self.marks.len() > 64 { self.marks.remove(0); } }
    }
    fn does(&mut self, seat: usize, what: &Between) { self.w().by(seat, |w| what.on(w)); }
    fn comes(&mut self, seat: usize, delver: Delver) { self.w().joins_at(seat, delver); }
    fn goes(&mut self, seat: usize) { self.w().quits(seat); }
    fn sums(&self) -> Vec<(&'static str, u64)> { tape::sums(self.world()) }
    fn save(&self) -> Option<String> { Some(format!("{} {}", self.at, self.world().party_whole())) }
    fn read(text: &str) -> Option<Together> {
        let (at, all) = text.split_once(' ')?;
        Some(Together { at: at.parse().ok()?, w: Some(World::party_again(all)?), marks: vec![] })
    }
    fn landing(&self) -> bool { let w = self.world(); w.phase == Phase::Descend || w.dwell < 3. }
    /// What is one's own, and what all may hear.
    fn heard(&mut self, seat: usize, into: &mut Vec<Event>) {
        self.w().hears(seat);
        into.append(&mut self.w().events);
    }
}
