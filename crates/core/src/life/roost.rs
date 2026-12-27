//! A roost: six bats, each of them somebody. One of them is heard for all; the others go up after it, each at its own time and
//! its own way.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::{Floor, MobKind, SOLID};
use gem_matter::GRAIN;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{DT, noise, roost::*};
use std::f32::consts::PI;

/// Its own share, 0 to 1, of whatever they do not all do alike; the first of them has none.
fn own(m: &Mob) -> f32 { if m.flag { (m.id as f32 * 0.618).fract() } else { 0. } }
// The body and folded wings. One step of flight is shorter than its radius.
const RADIUS: f32 = 0.14;
const HIGH: f32 = 0.5;
fn hangs(f: &Floor, m: &Mob) -> f32 {
    let high = HANGS + if m.flag { (own(m) - 0.5) * 0.4 } else { 0. };
    high.smaller(f.roof_over(m.x, m.y, m.z) - m.z - HIGH).larger(0.)
}

impl World {
    /// At most four tiles. Only a wall that has actually been touched needs its remaining stones checked.
    fn bat_fits(&self, x: f32, y: f32, z: f32) -> bool {
        let f = &self.floor;
        if x < 0.5 || y < 0.5 || x > f.w as f32 - 0.5 || y > f.h as f32 - 0.5 { return false; }
        for ty in (y - RADIUS).floor() as i32..=(y + RADIUS).floor() as i32 {
            for tx in (x - RADIUS).floor() as i32..=(x + RADIUS).floor() as i32 {
                let i = (ty * f.w + tx) as usize;
                let (u, v) = (x.clamp(tx as f32, tx as f32 + 0.999), y.clamp(ty as f32, ty as f32 + 0.999));
                let ground = f.ground_at(u, v);
                if z < ground || z + HIGH > f.ceil[i] { return false; }
                if let Some(k) = f.deck_over(i) {
                    let (under, top) = f.deck_faces(k);
                    if z < top && z + HIGH > under { return false; }
                }
                let open = f.tiles[i].open();
                if open && self.shut(u, v, z - ground) { return false; }
                let Some(w) = f.walls.at(tx, ty) else { if !open { return false; } continue };
                if !open && (f.walls.may.get(i).copied().flatten().is_none() || z < w.lo || z + HIGH > w.hi) { return false; }
                let lo = [x - RADIUS, y - RADIUS, z];
                let hi = [x + RADIUS, y + RADIUS, z + HIGH];
                if w.into.iter().any(|b| (0..3).all(|k| b.from[k] as f32 * GRAIN < hi[k] && b.to[k] as f32 * GRAIN > lo[k]) && f.walls.stands(b)) { return false; }
            }
        }
        true
    }

    /// Company for every bat that was put down. Dice of its own, and after everybody else.
    pub(crate) fn roosts_fill(&mut self) {
        let dice = self.sim.rng.clone();
        let mut rng = Rng::named(self.seed, &format!("roost{}:{}", self.depth, self.cycle));
        let first: Vec<(f32, f32)> = self.mobs.iter().filter(|m| m.kind == MobKind::Bats).map(|m| (m.x, m.y)).collect();
        for (x, y) in first { for _ in 1..IN_ONE {
            let (a, far) = (rng.between(-PI, PI), rng.between(0.2, SPREAD));
            let at = (x + a.cosine() * far, y + a.sine() * far);
            let f = &self.floor;
            let z = f.ground_at(at.0, at.1);
            let high = (z + HANGS).smaller(f.roof_over(at.0, at.1, z) - HIGH);
            let (x, y) = if f.flags[f.idx(at.0, at.1)] & SOLID == 0 && self.bat_fits(at.0, at.1, high) { at } else { (x, y) };
            self.spawn(MobKind::Bats, x, y).flag = true;
        } }
        for m in self.mobs.iter_mut().filter(|m| m.kind == MobKind::Bats) { m.h = hangs(&self.floor, m); }
        self.sim.rng = dice;
    }
    /// It has been woken, by a light or a noise. `flag`: another one is heard for it.
    pub(crate) fn bat_stirs(&mut self, m: &mut Mob) { m.v = 0.01; if !m.flag { self.emit(Ev::BatsStir, m.x, m.y, 0.); } }
    pub(crate) fn bats(&mut self, m: &mut Mob) {
        let own = own(m);
        if m.v < 1. {
            m.h = hangs(&self.floor, m);
            if m.v == 0. { let (d, _) = self.to_player(m); if d < 2.2 && self.player.lamp_up { self.bat_stirs(m); } return; }
            m.v = (m.v + DT / (STIRS * (1. + own * 0.6))).smaller(1.);
            if m.v < 1. { return; }
            m.set(Mode::Flee);
            if m.flag { m.face = (own * 2. - 1.) * PI; return; }
            self.emit(Ev::BatsBurst, m.x, m.y, 0.);
            self.noise(m.x, m.y, noise::BATS, false);
            m.face = self.rng().between(-PI, PI);
            return;
        }
        let (x, y, z) = (m.x + m.face.cosine() * FLIES * DT, m.y + m.face.sine() * FLIES * DT, m.z + m.h);
        // Turn off a face without losing the motion along it. A low roof stops the climb, not the flight.
        if self.bat_fits(x, m.y, z) { m.x = x; } else { m.face = PI - m.face; }
        if self.bat_fits(m.x, y, z) { m.y = y; } else { m.face = -m.face; }
        if self.bat_fits(m.x, m.y, z + DT * 0.8) { m.h += DT * 0.8; }
        m.face += (self.time * 7. + own * 6.).sine() * 0.06;
        if m.t > 3.5 { (m.gone, m.mode) = (true, Mode::Dead); }
    }
}
