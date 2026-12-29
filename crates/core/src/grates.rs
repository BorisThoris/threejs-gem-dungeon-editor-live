//! A grate over a doorway. It hangs up in the wall on a rope that runs along under the roof to a cleat beside the door (`ropes`), and when
//! that goes, whoever or whatever did it, the grate comes down: on whoever stands in the doorway, and between those on this side of it and
//! on that. It does not come to rest on anybody, so nobody is ever held under it, and like every grate it goes up again by itself.
//!
//! Of a grate that hangs: `n` is its door, `state` 1 once it is let go, `t` the seconds since then, and `on` when it has struck.

use gem_matter::same::Alike;
use gem_matter::same::Same;
use crate::building::SIDES;
use crate::map::*;
use crate::state::*;
use crate::support::{Load, On, Rest};
use crate::tuning::{DT, GRATE_S, grates::*, noise};

pub(crate) const LET_DOWN: &str = "Let the grate down";

/// How high over the ground its foot is.
pub fn foot(t: &Thing) -> f32 { if t.state == 0 { UP } else { (UP - 4.9 * t.t * t.t).larger(CAUGHT) } }

impl World {
    /// A grate over some of the doors, where there is a wall beside one for its rope.
    pub(crate) fn grates_lay(&mut self) {
        let mut dice = crate::rng::Rng::named(self.floor.seed, &format!("grates{}", self.floor.depth));
        for d in 0..self.floor.doors.len() { if dice.chance(SHARE) { self.grate_for(d); } }
    }
    /// Hangs one over a door. Says whether there is a wall for it, and a use: not where somebody arrives, and not where a door is anything
    /// but a door.
    pub fn grate_for(&mut self, door: usize) -> bool {
        let f = &self.floor;
        let d = &f.doors[door];
        let (x, y) = d.center();
        if d.kind != DoorKind::Door || crate::gullet::living(f, d) || d.locked || d.barred || d.broken || (x - f.start.0).hypotenuse(y - f.start.1) < FROM_START { return false; }
        if f.things.iter().any(|t| !t.gone && t.kind == ThingKind::Grate && t.n == door as i32) { return false; }
        // On either side of it, and there to the left or the right.
        let along = if d.across { (1., 0.) } else { (0., 1.) };
        let mut best: Option<(i32, (f32, f32), (f32, f32), usize)> = None;
        for out in [1., -1.] {
            let Some(side) = SIDES.iter().position(|s| (s.0 as f32, s.1 as f32) == (along.0 * out, along.1 * out)) else { continue };
            // The first tile of the room before it.
            let Some(k) = (1..=DEEP).find(|k| { let i = f.idx(x + along.0 * out * *k as f32, y + along.1 * out * *k as f32); f.door_at[i] < 0 && f.room_at[i] >= 0 }) else { continue };
            let before = ((x + along.0 * out * k as f32).floor() + 0.5, (y + along.1 * out * k as f32).floor() + 0.5);
            for off in (-BESIDE..=BESIDE).filter(|o| o.abs() > 1) {
                let p = (before.0 + along.1 * off as f32, before.1 + along.0 * off as f32);
                let i = f.idx(p.0, p.1);
                if best.as_ref().is_some_and(|b| b.0 <= off.abs()) || f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || f.room_at[i] != f.room_at[f.idx(before.0, before.1)] || f.bare(i) || self.secrets.burnt(f.room_at[i] as i32) || !self.wall_bears(p, side) { continue; }
                best = Some((off.abs(), p, (x + along.0 * out * (k as f32 - 0.5 + 0.02), y + along.1 * out * (k as f32 - 0.5 + 0.02)), side));
            }
        }
        let Some((_, p, over, side)) = best else { return false };
        let (across, room) = (d.across, self.floor.room_of(p.0, p.1).max(0) as usize);
        let t = self.floor.add_thing(ThingKind::Grate, x - along.0 * 0.2, y - along.1 * 0.2, room);
        (t.n, t.face) = (door as i32, if across { 0. } else { std::f32::consts::FRAC_PI_2 });
        let grate = t.id;
        let o = SIDES[side];
        let t = self.floor.add_thing(ThingKind::Cleat, p.0 - o.0 as f32 * 0.48, p.1 - o.1 as f32 * 0.48, room);
        (t.n, t.face) = (grate as i32, side as f32 * std::f32::consts::FRAC_PI_2);
        let cleat = t.id;
        self.building.rests.push(Rest { load: Load::Hangs(grate), on: On::Thing(cleat) });
        self.rope_from(cleat, over);
        true
    }
    /// The door that a cleat holds a grate over.
    pub fn grate_at(&self, cleat: usize) -> Option<usize> { self.lamp_on(cleat).map(|i| &self.floor.things[i]).filter(|t| t.kind == ThingKind::Grate).map(|t| t.n as usize) }
    pub(crate) fn grate_goes(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        if std::mem::replace(&mut t.state, 1) != 0 { return; }
        t.t = 0.;
        self.sim.dirty = true;
    }
    pub(crate) fn grate_step(&mut self, i: usize) {
        if self.floor.things[i].state == 0 { return; }
        self.floor.things[i].t += DT;
        let t = &self.floor.things[i];
        if foot(t) > CAUGHT { return; }
        let (door, struck) = (t.n as usize, t.on);
        let (cx, cy) = self.floor.doors[door].center();
        if !struck {
            self.floor.things[i].on = true;
            // On whoever is in the doorway, from one side of it to the other.
            for (tx, ty) in self.floor.doors[door].tiles() { self.crushes(tx as f32 + 0.5, ty as f32 + 0.5, UNDER, crate::tuning::support::LAMP_HURTS, "a grate in a doorway"); }
            self.emit(Ev::GrateDrop, cx, cy, 0.);
            self.noise(cx, cy, noise::GRATE, false);
        }
        // Down on the ground once nobody is under it.
        let d = &self.floor.doors[door];
        let tiles: Vec<(i32, i32)> = d.tiles().collect();
        let under = |x: f32, y: f32| tiles.iter().any(|t| (x - t.0 as f32 - 0.5).abs() < 0.9 && (y - t.1 as f32 - 0.5).abs() < 0.9);
        if under(self.player.x, self.player.y) || self.mobs.iter().any(|m| !m.gone && m.mode != Mode::Dead && under(m.x, m.y)) { return; }
        let ways = |r: usize| self.floor.doors.iter().filter(|d| d.room == r || d.other == r).count();
        let secs = if ways(d.room).smaller(ways(d.other)) > 1 { GRATE_S } else { GRATE_S * 0.4 };
        let until = self.time + secs;
        let d = &mut self.floor.doors[door];
        (d.grate_until, d.hits) = (d.grate_until.larger(until), 0);
        self.floor.things[i].gone = true;
        self.sim.dirty = true;
    }
}
