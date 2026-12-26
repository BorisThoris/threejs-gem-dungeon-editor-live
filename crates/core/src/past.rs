//! The last few seconds, for the lab: a copy of the whole world every so often, and the way back to one of them. The rules
//! are the same every time, so what follows from there is what followed before, until somebody does something else.

use gem_matter::same::Alike;
use crate::state::World;
use std::collections::VecDeque;

/// Seconds between copies, how many there are, and how far one press goes back at least.
pub const EVERY: f32 = 0.5;
pub const KEEPS: usize = 16;
pub const BACK: f32 = 0.75;

#[derive(Default)]
pub struct Past { kept: VecDeque<World> }
impl Past {
    pub fn forget(&mut self) { self.kept.clear(); }
    /// After every step, or before something is done to the world. Copies only when it is time.
    pub fn keep(&mut self, w: &World) {
        if self.kept.back().is_some_and(|k| w.time - k.time < EVERY - 1e-3) { return; }
        if self.kept.len() == KEEPS { self.kept.pop_front(); }
        self.kept.push_back(w.clone());
    }
    /// How far back it goes, in seconds.
    pub fn reach(&self, w: &World) -> f32 { self.kept.front().map_or(0., |k| w.time - k.time) }
    /// The world as it was a moment ago, and further with every call. False when that is all there is.
    pub fn back(&mut self, w: &mut World) -> bool {
        while self.kept.len() > 1 && self.kept.back().is_some_and(|k| k.time > w.time - BACK) { self.kept.pop_back(); }
        let Some(k) = self.kept.back().filter(|k| k.time < w.time) else { return false };
        let seen = seen(w);
        *w = k.clone();
        takes_over(w, seen);
        true
    }
}

/// The numbers whoever draws a world has seen of its pools, its growth, its walls, its smoke, its floors, its
/// grass, its snow, the ice of its lake, what lies on that, its leaves, the blocks of its walls, what runs, and what lies on its walls.
pub(crate) fn seen(w: &World) -> [u32; 15] { [w.pools.rev, w.growth.rev, w.building.rev, w.smoke.rev, w.traces.rev, w.green.rev, w.snow.rev, w.snow.roofs.rev, w.lake.rev, w.litter.rev, w.leaves.rev, w.floor.walls.rev, w.floor.walls.wears, w.streams.rev, w.traces.faces.rev] }
/// What is done to a world, copied or read, that is put where there was another, of which `seen` was seen.
pub(crate) fn takes_over(w: &mut World, seen: [u32; 15]) {
    // It has only the room it needs, and growing it later would show.
    w.grains.reserve(crate::tuning::ether::GRAINS_MAX.saturating_sub(w.grains.len()));
    goes_on(w, seen);
    w.events.clear();
}
/// Whoever drew what was there before draws this too.
pub(crate) fn goes_on(w: &mut World, seen: [u32; 15]) {
    // Whoever draws these goes by their number, and has seen higher ones. Bodies go with the clock: it has turned back.
    for (rev, seen) in [&mut w.pools.rev, &mut w.growth.rev, &mut w.building.rev, &mut w.smoke.rev, &mut w.traces.rev, &mut w.green.rev, &mut w.snow.rev, &mut w.snow.roofs.rev, &mut w.lake.rev, &mut w.litter.rev, &mut w.leaves.rev, &mut w.floor.walls.rev, &mut w.floor.walls.wears, &mut w.streams.rev, &mut w.traces.faces.rev].into_iter().zip(seen) { *rev = seen.larger(*rev).wrapping_add(1); }
    w.traces.faces.anew();
}
