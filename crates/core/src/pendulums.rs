//! A blade on a beam. It is drawn up to one side under the roof and held there by a rope (`ropes`), and all its force is its own height:
//! when the rope goes, whoever or whatever did that, it swings through the lowest point and back, a little less far each time, and then
//! hangs still. What stands or lies heavy in its way stops it.
//!
//! Of a blade: `face` is the way it is drawn up, `state` as below, `t` the seconds since it was let go.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::nav;
use crate::state::*;
use crate::tuning::{DT, blades::*, noise, support::ROPE};
use gem_matter::pendulum::{LONG, MOST, PIVOT};

pub const UP: u8 = 0;
pub const SWINGS: u8 = 1;
pub const STILL: u8 = 2;

/// How far from the upright it is, in radians, and how fast that changes.
pub fn angle(t: &Thing) -> (f32, f32) {
    if t.state == UP { return (MOST, 0.); }
    let (w, far) = ((9.8 / LONG).sqrt(), MOST * (-t.t * SLOWS).exponential());
    if t.state == STILL && far < HANGS { return (0., 0.); }
    let (s, c) = (w * t.t).sine_cosine();
    (far * c, -far * (w * s + SLOWS * c))
}
/// The same as a share of all the way from one side to the other, for whoever poses it.
pub fn share(t: &Thing) -> f32 { angle(t).0 / MOST * 0.5 + 0.5 }
/// Where its edge is: on the floor plan, and how high over the ground.
pub fn edge(t: &Thing) -> (f32, f32, f32) { let (s, c) = angle(t).0.sine_cosine(); (t.x + t.face.cosine() * LONG * s, t.y + t.face.sine() * LONG * s, PIVOT - LONG * c) }

/// Its rope is gone: it swings, unless it does already or has done.
pub(crate) fn let_go(t: &mut Thing) { if t.state != SWINGS && t.state != STILL { (t.state, t.t) = (SWINGS, 0.); } }

impl World {
    pub(crate) fn blade_goes(&mut self, i: usize) { let t = &mut self.floor.things[i]; (t.state, t.t) = (SWINGS, 0.); self.sim.dirty = true; }
    pub(crate) fn blade_step(&mut self, i: usize) {
        if self.floor.things[i].state != SWINGS { return; }
        let was = angle(&self.floor.things[i]).0;
        self.floor.things[i].t += DT;
        let t = &self.floor.things[i];
        let ((a, by), (x, y, h), face, spent) = (angle(t), edge(t), t.face, MOST * (-t.t * SLOWS).exponential() < HANGS);
        if was.signum() != a.signum() { let much = (by.abs() * LONG / 6.).smaller(1.); self.emit(Ev::BowDraws, x, y, 6. + 0.9 * much); self.noise(x, y, noise::DART, false); }
        if spent { self.floor.things[i].state = STILL; return; }
        // Something in its way, that it cannot push aside.
        let at = self.floor.idx(x, y);
        if h < STOPS_AT && (self.floor.flags[at] & SOLID != 0 || self.sim.beat.is_multiple_of(4) && self.lies_heavy(x, y)) {
            let hit = self.floor.things.iter().position(|t| !t.gone && takes_blows(t.kind) && self.floor.idx(t.x, t.y) == at);
            let way = if by > 0. { face } else { face + std::f32::consts::PI };
            if let Some(k) = hit { let (s, c) = way.sine_cosine(); self.chip(k, HURTS, way, crate::ether::Cut::Ball { eye: gem_matter::V(x - c, y - s, h + 0.1), dir: gem_matter::V(c, s, 0.) }); }
            self.floor.things[i].state = STILL;
            self.emit(Ev::TrapJams, x, y, gem_matter::Figure::Pendulum as usize as f32);
            return self.noise(x, y, noise::HIT, false);
        }
        // Slow, it is only something to be pushed by.
        if by.abs() * LONG < CUTS { return; }
        let (o, s) = ((face.cosine(), face.sine()), WIDE);
        let met = |bx: f32, by: f32, r: f32| { let (dx, dy) = (bx - x, by - y); (dx * o.0 + dy * o.1).abs() < s + r && (dx * o.1 - dy * o.0).abs() < THICK + r };
        if h < 1.3 && self.level_with(x, y) && met(self.player.x, self.player.y, crate::tuning::PLAYER_R * 0.6) {
            let from = if by > 0. { -1. } else { 1. };
            self.struck("a blade on a beam", x + o.0 * from, y + o.1 * from, crate::wounds::Strike::of(gem_matter::arms::Force::EDGE, gem_matter::Stuff::Iron, 1.));
        }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && m.z.abs() < 0.5) { if met(m.x, m.y, 0.15) { self.trap(m, false); } }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// Hangs a blade over a plate, where the roof and the room are right for one and there is a wall for its rope, and chains the plate to
    /// the cleat. Says whether there is.
    pub fn blade_for(&mut self, plate: usize) -> bool {
        let (x, y, room) = { let t = &self.floor.things[plate]; (t.x, t.y, t.room) };
        let f = &self.floor;
        let home = f.idx(x, y);
        let on = |x: f32, y: f32| x > 2. && y > 2. && x < f.w as f32 - 2. && y < f.h as f32 - 2.;
        let mut best: Option<(f32, usize, (f32, f32), usize)> = None;
        for (s, o) in crate::building::SIDES.iter().enumerate() {
            let o = (o.0 as f32, o.1 as f32);
            // All its way is free, and the roof over it neither too low nor so high that the beam would hang in the air.
            let free = (-SPANS..=SPANS).all(|k| {
                let p = (x + o.0 * k as f32, y + o.1 * k as f32);
                on(p.0, p.1) && { let i = f.idx(p.0, p.1); f.tiles[i] == Tile::Floor && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && f.room_at[i] == room as i16 && f.ground[i] == f.ground[home] && !f.bare(i) && ROOFS.contains(&(f.ceil[i] - f.ground[i])) }
            });
            if !free || f.things.iter().any(|t| !t.gone && matches!(t.kind, ThingKind::Lamp | ThingKind::Rope | ThingKind::Pendulum) && (t.x - x).hypotenuse(t.y - y) < SPANS as f32 + 1.) { continue; }
            let up = (x + o.0 * LONG * MOST.sine(), y + o.1 * LONG * MOST.sine());
            for b in -ROPE..=ROPE { for a in -ROPE..=ROPE { for side in 0..4 {
                let p = (up.0.floor() + 0.5 + a as f32, up.1.floor() + 0.5 + b as f32);
                let far = (p.0 - up.0).hypotenuse(p.1 - up.1);
                if !on(p.0, p.1) || best.is_some_and(|b| b.0 <= far) { continue; }
                let i = f.idx(p.0, p.1);
                if f.tiles[i] == Tile::Floor && f.room_at[i] == room as i16 && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 && !f.bare(i) && self.wall_bears(p, side) && nav::clear(f, up.0, up.1, p.0, p.1, true) { best = Some((far, s, p, side)); }
            } } }
        }
        let Some((_, s, p, side)) = best else { return false };
        let from = self.floor.things.len();
        let face = s as f32 * std::f32::consts::FRAC_PI_2;
        let t = self.floor.add_thing(ThingKind::Pendulum, x, y, room);
        t.face = face;
        let blade = t.id;
        let o = crate::building::SIDES[side];
        let t = self.floor.add_thing(ThingKind::Cleat, p.0 - o.0 as f32 * 0.48, p.1 - o.1 as f32 * 0.48, room);
        (t.n, t.face) = (blade as i32, (o.1 as f32).arctangent2(o.0 as f32));
        let cleat = t.id;
        if !self.chain_to(plate, cleat) { self.floor.things.truncate(from); self.floor.things[plate].n = 0; return false; }
        self.building.rests.push(crate::support::Rest { load: crate::support::Load::Hangs(blade), on: crate::support::On::Thing(cleat) });
        self.ropes_lay();
        true
    }
}
