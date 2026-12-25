//! What grows hot by itself where it is wetted, as quicklime does. It takes a second or two over it: first it steams, which is
//! the warning, then it is as good as open fire to what is beside it and to whoever stands in it, and then it is done and lies
//! there as something else. Which stuffs do so, with what, and what they leave, is in the bank (`Meet::Slake`).

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::blame::Spark;
use crate::flow::Why;
use crate::state::*;
use crate::tuning::slake::*;
use crate::tuning::wet::CELLS;
use gem_matter::bank::meet;
use gem_matter::{Meet, Stuff};

/// What the first turns into where the second wets it.
fn slaked(s: Stuff, by: Stuff) -> Option<Stuff> { match meet(s, by) { Some((Meet::Slake(into), true)) => Some(into), _ => None } }
/// Whether anything at all does that to it.
pub(crate) fn slakes(s: Stuff) -> bool { gem_matter::trial::meetings().iter().any(|m| m.0 == s && matches!(m.2, Meet::Slake(_))) }

impl World {
    /// Whether what lies at a point is just now as hot as a fire, because something has wetted it.
    pub fn slaking(&self, x: f32, y: f32) -> bool { self.pools.at(x, y).is_some() && self.pools.warmth(x, y).is_some_and(|w| w > GLOWS) && self.pools.at(x, y).is_some_and(|p| slakes(p.0)) }

    /// What there is about a cell that wets what lies in it, and where that is to be had from, if it is used up.
    fn slaker(&self, at: u32, s: Stuff) -> Option<(Stuff, Option<u32>)> {
        let does = |o: Stuff| slaked(s, o).is_some();
        // Water that was poured on it is between its own grains.
        if does(Stuff::Water) && self.pools.place(at).is_some_and(|i| self.pools.cells[i].wet > 0.) { return Some((Stuff::Water, None)); }
        if let Some((o, n)) = self.heap_wet(at, REACH, does) { return Some((o, Some(n))); }
        let (x, y) = self.pools.spot(at);
        if !does(Stuff::Water) { return None; }
        // Whoever comes to it out of the water has it on their feet.
        let treads = || self.mobs.iter().any(|m| !m.gone && m.h < 0.2 && (m.x - x).hypotenuse(m.y - y) < TREADS && m.body.dampness()[0] > FEET);
        (self.rains_on(x, y) > 0.1 || treads()).then_some((Stuff::Water, None))
    }

    pub(crate) fn slakes(&mut self, i: usize, secs: f32) {
        let c = self.pools.cells[i];
        if !slakes(c.stuff) { return; }
        let Some((by, from)) = self.slaker(c.at, c.stuff) else {
            self.pools.cells[i].warm += (gem_matter::bank::AIR - c.warm) * (COOLS * secs).smaller(1.);
            return;
        };
        let (x, y) = self.pools.spot(c.at);
        let warm = c.warm + HEATS * secs;
        self.pools.cells[i].warm = warm;
        if warm < STEAMS { return; }
        if c.warm < STEAMS { self.came(c.stuff, by, x, y); }
        self.steam(x, y);
        self.gas_steam(x, y, DRINKS * c.deep * HEATS * secs / (DONE - STEAMS));
        if warm < GLOWS { return; }
        let near = 1. / CELLS as f32;
        for (dx, dy) in [(0., 0.), (near, 0.), (-near, 0.), (0., near), (0., -near)] { self.ignite_by(x + dx, y + dy, 0., Spark::Lime); }
        if warm < DONE { return; }
        // What wetted it has gone up in steam, as far as there was any to be had.
        if let Some(j) = from.and_then(|n| self.pools.place(n)) && self.pools.cells[j].stuff == by {
            let (at, much) = (self.pools.cells[j].at, self.pools.cells[j].deep.smaller(DRINKS * c.deep));
            self.pools.draw(at, false, much);
            self.pools.run.went(by, much, Why::Used);
        }
        let into = slaked(c.stuff, by).expect("it was just asked");
        let Some(i) = self.pools.place(c.at) else { return };
        self.pools.turned(i, into, c.deep * SINKS, LEAVES);
    }
}
