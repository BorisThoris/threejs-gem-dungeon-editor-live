//! A wall bow can hold one heavy load in place of its rack of darts. The plate, chain, latch and draw weight work as ever.
//! The bow keeps the count of darts in v. Above a full rack the same byte says which single load is there.

use gem_matter::same::Same;
use crate::data::Item;
use crate::map::{Thing, ThingKind};
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{traps::*, wet::BARREL_HOLDS, BOMB_FUSE};
use gem_matter::{Figure, Stuff, V};

pub const POWDER: u8 = QUIVER + 1;
pub const BILE: u8 = QUIVER + 2;
pub const STONE: u8 = QUIVER + 3;

/// What lies in front of the string, if it is not a dart.
pub fn load(t: &Thing) -> Option<Figure> {
    if t.kind != ThingKind::Wallbow { return None; }
    match t.v { POWDER => Some(Figure::Bomb), BILE => Some(Figure::Sac), STONE => Some(Figure::Roundstone), _ => None }
}
pub(crate) fn offer(t: &Thing) -> Option<&'static str> {
    match t.v { POWDER => Some("Take the bomb out of the bow"), BILE => Some("Drain the bile onto the floor"), STONE => Some("Lower the boulder to the floor"), _ => None }
}

impl World {
    /// Only once the bows are all hung. Two chains to one bow still get just one load.
    pub(crate) fn load_bows(&mut self) {
        if self.floor.depth < 2 { return; }
        let mut dice = Rng::named(self.floor.seed, "wall bow loads");
        let start = self.floor.start;
        for t in &mut self.floor.things {
            if t.kind != ThingKind::Wallbow || t.gone || t.v != QUIVER || (t.x - start.0).hypotenuse(t.y - start.1) < ROW { continue; }
            if dice.chance(HEAVY_LOAD) { t.v = *dice.pick(&[POWDER, BILE, STONE]); }
        }
    }

    /// The one that was in the bow comes out. By hand the bomb is cold and the stone has no push.
    pub(crate) fn unload(&mut self, i: usize, fire: bool) {
        let t = &mut self.floor.things[i];
        let (x, y, room, face, (a, b), what) = (t.x, t.y, t.room, t.face, t.out(), std::mem::take(&mut t.v));
        let (x, y) = (x.floor() + 0.5, y.floor() + 0.5);
        match what {
            STONE => {
                let v = if fire { V(a, b, 0.) * ROLL } else { V::default() };
                let at = V(x + a * STAND_OFF, y + b * STAND_OFF, if fire { RELEASE } else { 0. });
                self.block_falls(Figure::Roundstone, at, face, Stuff::Stone, |_| true, v, V(-v.1, v.0, 0.) * TURNS);
                self.emit(Ev::BowDraws, x, y, 3.);
                self.noise(x, y, crate::tuning::noise::DART, false);
            }
            POWDER if !fire => self.floor.add_thing(ThingKind::Drop, x, y, room).n = Item::Bomb as i32,
            BILE if !fire => self.bile_runs(x, y),
            _ => self.bow_shoots((x, y), face, false, what),
        }
    }
    /// For testing: such a stone, at rest where somebody says.
    pub fn lab_stone(&mut self, x: f32, y: f32) { self.block_falls(Figure::Roundstone, V(x, y, 0.), 0., Stuff::Stone, |_| true, V::default(), V::default()); }
    fn bile_runs(&mut self, x: f32, y: f32) {
        self.spilt(Stuff::Bile, x, y, BARREL_HOLDS);
    }
    pub(crate) fn load_lands(&mut self, what: u8, x: f32, y: f32, burning: bool) {
        match what {
            POWDER => {
                let room = self.floor.room_of(x, y).max(0) as usize;
                let t = self.floor.add_thing(ThingKind::Bomb, x, y, room);
                (t.on, t.t, t.n) = (true, if burning { HOT_FUSE } else { BOMB_FUSE }, 1);
                self.emit(Ev::BombLit, x, y, 0.);
            }
            BILE => { self.bile_runs(x, y); self.sac_bursts(x, y); }
            _ => {}
        }
    }
}
