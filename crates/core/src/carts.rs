//! A cart on a slope, with a wedge under its wheel. Once that is out, by hand or by a hard enough blow, nothing but the ground says what it
//! does: it gathers way as the ground falls, loses it where that is level, and is stopped by what it cannot push aside. Whoever is in its
//! way is run down. Where it comes to stand it is a cart in the way, and wood.
//!
//! Of a cart: `face` is the way it points, `state` as below, `t` how fast it goes, and `n` the beats until it can strike again.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::building::SIDES;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, carts::*, noise};

pub const WEDGED: u8 = 0;
pub const ROLLS: u8 = 1;
pub const STANDS: u8 = 2;
pub(crate) const KICK: &str = "Kick the wedge out";

/// How far round its wheels are, 0 to 1.
pub fn turned(t: &Thing) -> f32 { let (s, c) = t.face.sine_cosine(); ((t.x * c + t.y * s) / (gem_matter::machines::WHEEL * std::f32::consts::TAU)).rem_euclid(1.) }

impl World {
    /// How steeply the ground falls that way, in steps to a step.
    fn falls_that_way(&self, (x, y): (f32, f32), (a, b): (f32, f32)) -> f32 { let f = &self.floor; (f.ground_at(x - a * 0.4, y - b * 0.4) - f.ground_at(x + a * 0.4, y + b * 0.4)) / 0.8 }
    /// A way down from a place: how many tiles of it a cart would go before it stood, and how far they fall in all. No step on it is one a
    /// wheel would stop at.
    fn run_from(&self, at: (f32, f32), o: (f32, f32)) -> (i32, f32) {
        let f = &self.floor;
        let mut low = f.ground_at(at.0, at.1);
        let from = low;
        // How fast it goes by now, squared.
        let mut fast = PUSHED * PUSHED;
        for k in 1..=LONGEST {
            let p = (at.0 + o.0 * k as f32, at.1 + o.1 * k as f32);
            if p.0 < 1. || p.1 < 1. || p.0 > f.w as f32 - 1. || p.1 > f.h as f32 - 1. { return (k - 1, from - low); }
            let (i, g) = (f.idx(p.0, p.1), f.ground_at(p.0, p.1));
            if f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || f.door_at[i] >= 0 || g > low + 0.02 || low - g > WHEELS_OVER { return (k - 1, from - low); }
            fast += 2. * (9.8 * (low - g) - DRAGS);
            if fast < SLOWEST { return (k - 1, from - low); }
            low = g;
        }
        (LONGEST, from - low)
    }
    /// A cart at the top of the best slope in some of the rooms that have one.
    pub(crate) fn carts_lay(&mut self) {
        if self.floor.is_land() { return; }
        let mut dice = crate::rng::Rng::named(self.floor.seed, &format!("carts{}", self.floor.depth));
        for r in 0..self.floor.rooms.len() { if dice.chance(SHARE) { self.cart_for(r); } }
    }
    /// Puts a cart into a room. Says whether there is a slope for one there, and room to go past it.
    pub fn cart_for(&mut self, room: usize) -> bool {
        let f = &self.floor;
        let clear = |x: f32, y: f32| (-1..=1).all(|b| (-1..=1).all(|a| { let i = f.idx(x + a as f32, y + b as f32); f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 }));
        let mut best: Option<(f32, (f32, f32), usize)> = None;
        for i in (0..f.tiles.len()).filter(|&i| f.room_at[i] == room as i16) {
            let p = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            if !(2. ..f.w as f32 - 2.).contains(&p.0) || !(2. ..f.h as f32 - 2.).contains(&p.1) || !clear(p.0, p.1) || (p.0 - f.start.0).hypotenuse(p.1 - f.start.1) < FROM_START { continue; }
            if f.things.iter().any(|t| !t.gone && !is_hung(t.kind) && (t.x - p.0).hypotenuse(t.y - p.1) < 1.2) || self.mobs.iter().any(|m| (m.x - p.0).hypotenuse(m.y - p.1) < 1.2) { continue; }
            for (s, o) in SIDES.iter().enumerate() {
                let o = (o.0 as f32, o.1 as f32);
                let (n, down) = self.run_from(p, o);
                // And where it ends there is a way round it.
                if n < SHORTEST || down < FALLS || !clear(p.0 + o.0 * (n - 1) as f32, p.1 + o.1 * (n - 1) as f32) || best.is_some_and(|b| b.0 >= down) { continue; }
                best = Some((down, p, s));
            }
        }
        let Some((_, p, s)) = best else { return false };
        let t = self.floor.add_thing(ThingKind::Cart, p.0, p.1, room);
        (t.face, t.solid) = (s as f32 * std::f32::consts::FRAC_PI_2, true);
        self.solidify(p.0, p.1, true);
        self.sim.dirty = true;
        true
    }
    pub(crate) fn cart_goes(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        if t.state != WEDGED || t.gone { return; }
        (t.state, t.t, t.n, t.solid) = (ROLLS, PUSHED, 0, false);
        let (x, y) = (t.x, t.y);
        self.solidify(x, y, false);
        self.sim.dirty = true;
        self.emit(Ev::Creak, x, y, 0.5);
        self.noise(x, y, noise::HIT, true);
    }
    pub(crate) fn cart_step(&mut self, i: usize) {
        if self.floor.things[i].state != ROLLS { return; }
        let t = &self.floor.things[i];
        let (at, v, n, (s, c)) = ((t.x, t.y), t.t, t.n, t.face.sine_cosine());
        let v = v + (9.8 * self.falls_that_way(at, (c, s)) - DRAGS) * DT;
        let to = (at.0 + c * v * DT, at.1 + s * v * DT);
        // What its front comes to.
        let nose = (to.0 + c * HALF, to.1 + s * HALF);
        let f = &self.floor;
        let ahead = f.idx(nose.0, nose.1);
        let stopped = !f.tiles[ahead].open() || f.door_at[ahead] >= 0 || f.flags[ahead] & SOLID != 0 || f.ground_at(nose.0, nose.1) - f.ground_at(at.0, at.1) > WHEELS_OVER;
        if v <= 0. || stopped {
            if stopped && v > STRIKES {
                let hit = f.things.iter().position(|t| !t.gone && takes_blows(t.kind) && f.idx(t.x, t.y) == ahead);
                if let Some(k) = hit { self.chip(k, HURTS, s.arctangent2(c), crate::ether::Cut::Ball { eye: gem_matter::V(at.0, at.1, 0.5), dir: gem_matter::V(c, s, 0.) }); }
                self.emit(Ev::TrapJams, nose.0, nose.1, gem_matter::Figure::Cart as usize as f32);
                self.noise(nose.0, nose.1, noise::SMASH, false);
            }
            return self.cart_stands(i);
        }
        let t = &mut self.floor.things[i];
        (t.x, t.y, t.t, t.n) = (to.0, to.1, v.smaller(FASTEST), (n - 1).max(0));
        self.sim.dirty |= f_idx(self, at) != f_idx(self, to);
        if self.sim.beat.is_multiple_of(12) { self.noise(to.0, to.1, noise::HIT, false); }
        if v < STRIKES || n > 0 { return; }
        let near = |x: f32, y: f32| (x - to.0 - c * 0.2).hypotenuse(y - to.1 - s * 0.2) < WIDE;
        if near(self.player.x, self.player.y) && self.level_with(to.0, to.1) || self.mobs.iter().any(|m| !m.gone && m.mode != Mode::Dead && near(m.x, m.y)) {
            self.crushes(to.0 + c * 0.2, to.1 + s * 0.2, WIDE, HURTS, "a cart that ran away");
            let t = &mut self.floor.things[i];
            (t.n, t.t) = (AGAIN, v * KEEPS);
        }
    }
    /// It has come to rest. It is in the way only once nobody is in its own.
    fn cart_stands(&mut self, i: usize) {
        self.floor.things[i].t = 0.;
        let (x, y) = { let t = &self.floor.things[i]; (t.x, t.y) };
        let near = |a: f32, b: f32| (a - x).abs() < 0.95 && (b - y).abs() < 0.95;
        if near(self.player.x, self.player.y) || self.mobs.iter().any(|m| !m.gone && m.mode != Mode::Dead && near(m.x, m.y)) { return; }
        // Beside a doorway it does not stay in one piece: what bars a way is no cart, but planks.
        let (tx, ty) = (x.floor(), y.floor());
        if (-1..=1).any(|b| (-1..=1).any(|a| self.floor.door_at[self.floor.idx(tx + a as f32 + 0.5, ty + b as f32 + 0.5)] >= 0)) { return self.smash(i); }
        let t = &mut self.floor.things[i];
        // On the middle of its tile, as everything stands that is in the way.
        (t.state, t.solid, t.x, t.y) = (STANDS, true, x.floor() + 0.5, y.floor() + 0.5);
        self.solidify(x, y, true);
        self.sim.dirty = true;
    }
}
fn f_idx(w: &World, p: (f32, f32)) -> usize { w.floor.idx(p.0, p.1) }
