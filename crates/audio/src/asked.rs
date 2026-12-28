//! What every room answers by itself, kept: they are asked one after another, a few tiles at each look, so that no single look goes over the
//! whole floor. What a door or a wall changes is asked at once.

use crate::answers::{Lain, Sum, counts, rooms_with, tuned, within};
use crate::scene::Room;
use gem_core::map::Floor;
use gem_core::places::Which;

/// In so many looks each room has had its turn, for what has been carried about, burnt or broken: about three seconds.
const ROUND: usize = 30;
/// Going through what stands in a room counts for one tile to so many things on the floor.
const THINGS: usize = 16;

#[derive(Default)]
pub struct Asked { /// As long as the floor has rooms.
    says: Vec<Room>, floor: Option<Which>, opened: usize, /// Where one could not see through, at the last look.
    deaf: Vec<bool>, /// The tiles of each room one after another, in their order, and where those of each begin.
    tiles: Vec<u32>, from: Vec<usize>, /// Whose turn it is, how many of its tiles are in the sum, and that.
    room: usize, at: usize, sum: Sum }

impl Asked {
    pub fn says(&self) -> &[Room] { &self.says }
    /// Another look at the floor. Says how many tiles were gone through for it.
    pub fn look(&mut self, f: &Floor, deaf: &[bool], lain: &Lain) -> usize {
        if self.floor != Some(f.which()) || self.says.len() != f.rooms.len() || self.deaf.len() != deaf.len() {
            self.says = rooms_with(f, lain).iter().map(tuned).collect();
            (self.floor, self.opened, self.room) = (Some(f.which()), f.opened.len(), 0);
            self.deaf = deaf.to_vec();
            self.lay(f);
            self.begin(0);
            return self.tiles.len();
        }
        let mut went = 0;
        if self.opened != f.opened.len() {
            // One in the middle of its turn begins again if it has other tiles now, and only then.
            let was = self.of(self.room).to_vec();
            self.opened = f.opened.len();
            self.lay(f);
            if was != self.of(self.room) { self.begin(self.room); }
        }
        if self.deaf != deaf {
            let w = f.w as usize;
            let mut now: Vec<usize> = within(f).filter(|i| self.deaf[*i] != deaf[*i]).flat_map(|i| [i, i - 1, i + 1, i - w, i + w]).filter_map(|i| counts(f, i)).collect();
            now.sort_unstable();
            now.dedup();
            self.deaf.copy_from_slice(deaf);
            for r in now {
                let mut sum = Sum::default();
                for i in self.of(r) { sum.tile(f, lain, *i as usize); }
                went += self.of(r).len();
                self.done(f, r, sum);
                // What was added up of it before is of no use any more.
                if r == self.room { self.begin(r); }
            }
        }
        let mut left = (self.tiles.len() + self.says.len() * (1 + f.things.len() / THINGS)).div_ceil(ROUND);
        while left > 0 && !self.says.is_empty() {
            let own = &self.tiles[self.from[self.room]..self.from[self.room + 1]];
            let to = (self.at + left).min(own.len());
            for i in &own[self.at..to] { self.sum.tile(f, lain, *i as usize); }
            let n = to - self.at;
            (went, left, self.at) = (went + n, left - n, to);
            if to < own.len() || left == 0 { break; }
            self.done(f, self.room, self.sum);
            left = left.saturating_sub(1 + f.things.len() / THINGS);
            self.begin((self.room + 1) % self.says.len());
        }
        went
    }
    fn of(&self, r: usize) -> &[u32] { match self.from.get(r + 1) { Some(to) => &self.tiles[self.from[r]..*to], None => &[] } }
    fn begin(&mut self, r: usize) { (self.room, self.at, self.sum) = (r, 0, Sum::default()); }
    /// All its tiles are in the sum: now what stands there, and that is its answer.
    fn done(&mut self, f: &Floor, r: usize, mut sum: Sum) {
        for t in f.things.iter().filter(|t| !t.gone && counts(f, f.idx(t.x, t.y)) == Some(r)) { sum.thing(t); }
        self.says[r] = tuned(&sum.answer());
    }
    fn lay(&mut self, f: &Floor) {
        self.from.clear();
        self.from.resize(f.rooms.len() + 1, 0);
        for i in within(f) { if let Some(r) = counts(f, i) { self.from[r + 1] += 1; } }
        for r in 0..f.rooms.len() { self.from[r + 1] += self.from[r]; }
        let mut next = self.from.clone();
        self.tiles.clear();
        self.tiles.resize(self.from[f.rooms.len()], 0);
        for i in within(f) { if let Some(r) = counts(f, i) { self.tiles[next[r]] = i as u32; next[r] += 1; } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answers::rooms;
    use gem_core::{Input, World, data::Delver, map::{Biome, OPAQUE}};

    fn deaf(f: &Floor) -> Vec<bool> { f.flags.iter().map(|g| g & OPAQUE != 0).collect() }
    fn bits(r: &Room) -> [u32; 4] { [r.t60, r.damp, r.wet, r.low].map(f32::to_bits) }
    /// Which rooms are kept otherwise than asking the whole floor now says.
    fn off(a: &Asked, f: &Floor) -> Vec<usize> { let now = rooms(f); assert_eq!(now.len(), a.says().len()); (0..now.len()).filter(|r| bits(&tuned(&now[*r])) != bits(&a.says()[*r])).collect() }

    /// Room by room it comes to the same as all of them at once, to the bit, and no look takes long.
    #[test]
    fn a_round_of_looks_asks_every_room() {
        for mut w in [World::new(7, Delver::ALL[0]), World::above(7, Delver::ALL[0])] {
            let (mut a, d) = (Asked::default(), deaf(&w.floor));
            let all = a.look(&w.floor, &d, &Lain::default());
            assert!(off(&a, &w.floor).is_empty() && all > 100);
            // All that stands about is gone, and no wall or door says so.
            let mut stood = vec![];
            for t in &mut w.floor.things { if !t.gone { stood.push((t.x, t.y)); } t.gone = true; }
            let changed = off(&a, &w.floor);
            assert!(!changed.is_empty(), "{} things", stood.len());
            let mut before = changed.len();
            for _ in 0..ROUND { let n = a.look(&w.floor, &d, &Lain::default()); assert!(n <= all / ROUND + w.floor.rooms.len() + w.floor.things.len(), "{n} of {all}"); let now = off(&a, &w.floor).len(); assert!(now <= before); before = now; }
            assert_eq!(off(&a, &w.floor), [0usize; 0]);
        }
    }
    /// One opens and another shuts between two looks: as many are shut as before, and all four rooms say so at once.
    #[test]
    fn doors_are_heard_at_the_next_look() {
        let mut w = World::new(7, Delver::ALL[0]);
        let f = &mut w.floor;
        let on = |f: &Floor, d: usize| -> Vec<usize> { f.doors[d].tiles().map(|(x, y)| (y * f.w + x) as usize).collect() };
        let shut: Vec<Vec<usize>> = (0..f.doors.len()).map(|d| on(f, d)).filter(|t| t.iter().all(|i| f.flags[*i] & OPAQUE != 0)).collect();
        let one = &shut[0];
        let two = shut.iter().rev().find(|t| t.len() == one.len() && *t != one).expect("another as wide");
        for i in one { f.flags[*i] &= !OPAQUE; }
        let mut a = Asked::default();
        a.look(f, &deaf(f), &Lain::default());
        for _ in 0..7 { a.look(f, &deaf(f), &Lain::default()); }
        for i in one { f.flags[*i] |= OPAQUE; }
        for i in two { f.flags[*i] &= !OPAQUE; }
        assert!(off(&a, f).len() >= 2, "both are heard: {:?}", off(&a, f));
        a.look(f, &deaf(f), &Lain::default());
        assert_eq!(off(&a, f), [0usize; 0]);
    }
    /// A wall comes down while its room is half added up, and something in that room is gone.
    #[test]
    fn a_wall_that_falls_is_heard_at_the_next_look() {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        let mut a = Asked::default();
        a.look(&w.floor, &deaf(&w.floor), &Lain::default());
        for _ in 0..ROUND / 2 { a.look(&w.floor, &deaf(&w.floor), &Lain::default()); }
        assert!(a.at > 0, "in the middle of one");
        let had = w.floor.opened.len();
        w.lab_blocks_out(7, 8, 0., 1.6);
        for _ in 0..120 { w.player.lives = 9; w.step(&Input::default()); }
        assert!(w.floor.opened.len() > had && !off(&a, &w.floor).is_empty());
        a.look(&w.floor, &deaf(&w.floor), &Lain::default());
        assert_eq!(off(&a, &w.floor), [0usize; 0]);
        for _ in 0..ROUND { a.look(&w.floor, &deaf(&w.floor), &Lain::default()); assert_eq!(off(&a, &w.floor), [0usize; 0]); }
    }
}
