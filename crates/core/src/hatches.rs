//! A hatch: a lid of planks over a place where there is no ground but only a hollow of the floor below. It bears whoever walks over it
//! until a lever somewhere in the room, a hand at its ring or a blade lets it go; then there is what was always there, thin ground that
//! gives (`ground`), and whoever and whatever is on it goes down.
//!
//! Of a tile of hatch: `n` is the patch it belongs to, which goes all at once. The one a chain comes to faces that.

use crate::building::SIDES;
use crate::map::*;
use crate::state::*;
use crate::tuning::{ground::WARNS, hatches::*, noise};

pub(crate) const OPEN: &str = "Pull the hatch open";

impl World {
    /// Lids over some of the thin places, instead of a slab that cracks: where nothing lies on one, and where there is a wall for a lever.
    pub(crate) fn hatches_lay(&mut self) {
        let mut dice = crate::rng::Rng::named(self.floor.seed, &format!("hatches{}", self.floor.depth));
        let mut all: Vec<i32> = self.floor.things.iter().filter(|t| t.kind == ThingKind::Slab && !t.gone && !crate::ground::dug(t)).map(|t| t.n).collect();
        all.dedup();
        for n in all { if dice.chance(SHARE) { self.hatch_for(n); } }
    }
    /// Turns a patch of thin ground into a hatch with a lever. Says whether there is a place for that.
    pub fn hatch_for(&mut self, patch: i32) -> bool {
        let f = &self.floor;
        let of: Vec<usize> = f.things.iter().filter(|t| t.kind == ThingKind::Slab && !t.gone && t.n == patch && t.state == 0).map(|t| t.id).collect();
        let tiles: Vec<usize> = of.iter().map(|i| f.idx(f.things[*i].x, f.things[*i].y)).collect();
        if of.is_empty() || f.things.iter().any(|t| !t.gone && t.kind != ThingKind::Slab && tiles.contains(&f.idx(t.x, t.y))) { return false; }
        for i in &of { let t = &mut self.floor.things[*i]; (t.kind, t.t) = (ThingKind::Hatch, 0.); }
        // Out of any side of it a chain may go.
        for &i in &of {
            for (s, o) in SIDES.iter().enumerate() {
                let f = &self.floor;
                let k = f.idx(f.things[i].x + o.0 as f32, f.things[i].y + o.1 as f32);
                if tiles.contains(&k) || f.tiles[k] != Tile::Floor { continue; }
                self.floor.things[i].face = s as f32 * std::f32::consts::FRAC_PI_2;
                if self.lever_by(i) { return true; }
            }
            self.floor.things[i].face = 0.;
        }
        for i in of { self.floor.things[i].kind = ThingKind::Slab; }
        false
    }
    pub(crate) fn hatch_step(&mut self, i: usize) { if self.latch_pulled(i).is_some() { self.hatch_opens(i); } }
    /// All of it falls in.
    pub(crate) fn hatch_opens(&mut self, i: usize) {
        let (n, x, y) = { let t = &self.floor.things[i]; (t.n, t.x, t.y) };
        for k in 0..self.floor.things.len() {
            let t = &mut self.floor.things[k];
            if t.kind != ThingKind::Hatch || t.n != n || t.gone && k != i { continue; }
            let (x, y, room) = (t.x, t.y, t.room);
            if !std::mem::replace(&mut t.gone, true) { self.falls_apart(k, None); }
            let t = self.floor.add_thing(ThingKind::Slab, x, y, room);
            t.n = n;
            let slab = t.id;
            // It goes as any thin ground does, only at once.
            self.ground_dug(slab, 1.);
            self.floor.things[slab].t = 1. + WARNS;
        }
        self.sim.dirty = true;
        self.emit(Ev::GrateLift, x, y, 0.);
        self.noise(x, y, noise::GRATE, true);
    }
}
