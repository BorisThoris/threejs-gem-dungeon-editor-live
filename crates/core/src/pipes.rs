//! A pipe in a wall, with a valve on it and something behind it that runs. Its flap is held down by a spring and a chain lifts it
//! (`machines`), so it runs for as long as something pulls; the valve before that is turned by hand, and shut it lets nothing by. Broken,
//! it gives up at once all that is left.
//!
//! Of a pipe: `n` is what is in it, as an index into the stuffs, `t` how much of that is left, in full cells, `on` when its valve is shut,
//! `v` 1 when a hand has opened it all the way, and `state` 1 while it runs.

use gem_matter::same::Alike;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, noise, pipes::*};
use gem_matter::Stuff;

pub(crate) const OPEN: &str = "Open the valve";
pub(crate) const SHUT: &str = "Shut the valve";

pub fn holds(t: &Thing) -> Stuff { Stuff::ALL.get(t.n as usize).copied().unwrap_or(Stuff::Water) }

/// Fill a closed or chain-operated valve from the same finite reservoir.
pub(crate) fn fill(t: &mut Thing, of: Stuff, shut: bool) {
    (t.n, t.t, t.on) = (Stuff::ALL.iter().position(|s| *s == of).unwrap_or(0) as i32, HOLDS, shut);
}

impl World {
    /// Lets a pipe with this in it into the nearest wall that will take one, and chains the plate to its flap. Says whether there is one.
    pub fn pipe_for(&mut self, plate: usize, of: Stuff) -> bool {
        if !self.hangs_near(plate, ThingKind::Pipe, OFF) { return false; }
        let Some(p) = self.pull_ends(plate) else { return false };
        self.pipe_filled(p, of);
        true
    }
    pub(crate) fn pipe_filled(&mut self, i: usize, of: Stuff) { fill(&mut self.floor.things[i], of, false); }
    /// What the valve offers.
    pub(crate) fn pipe_line(&self, t: &Thing) -> Option<&'static str> { (t.t > 0. && self.has_arm(t.id)).then_some(if t.on { OPEN } else { SHUT }) }
    pub(crate) fn valve_turned(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        (t.on, t.v) = (!t.on, t.on as u8);
        let (x, y) = (t.x, t.y);
        self.emit(Ev::BowDraws, x, y, 4.);
        self.noise(x, y, noise::SWING, true);
    }
    pub(crate) fn pipe_step(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if t.t <= 0. && t.state == 0 { return; }
        let runs = t.t > 0. && !t.on && (t.v == 1 || self.latch_pulled(i).is_some());
        let (x, y, was, of) = { let o = t.out(); (t.x + o.0 * SPOUT, t.y + o.1 * SPOUT, t.state, holds(t)) };
        self.floor.things[i].state = runs as u8;
        if !runs { return; }
        if was == 0 { self.noise(x, y, noise::SPLASH, false); }
        let beat = self.sim.beat.wrapping_add(i as u32);
        if was == 0 || beat.is_multiple_of(SOUNDS) { self.events.push(Event { kind: Ev::Pour, x, y, h: 1., n: of as usize as f32, cells: (RUNS * SOUNDS as f32 * DT) as u64, mob: None }); }
        if !beat.is_multiple_of(LETS) { return; }
        let much = (RUNS * LETS as f32 * DT).smaller(self.floor.things[i].t);
        self.floor.things[i].t -= much;
        self.pour(of, x, y, much);
    }
    /// It is torn off its wall, and there is nothing to hold back what was behind it.
    pub(crate) fn pipe_bursts(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        let (much, of, o) = (std::mem::take(&mut t.t), holds(t), t.out());
        let (x, y) = (t.x + o.0 * SPOUT, t.y + o.1 * SPOUT);
        if much > 0. { self.pour(of, x, y, much); }
    }
}
