//! A roost: six bats, each of them somebody. One of them is heard for all; the others go up after it, each at its own time and
//! its own way.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::{MobKind, SOLID};
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{DT, noise, roost::*};
use std::f32::consts::PI;

/// Its own share, 0 to 1, of whatever they do not all do alike; the first of them has none.
fn own(m: &Mob) -> f32 { if m.flag { (m.id as f32 * 0.618).fract() } else { 0. } }
fn hangs(m: &Mob) -> f32 { HANGS + if m.flag { (own(m) - 0.5) * 0.4 } else { 0. } }

impl World {
    /// Company for every bat that was put down. Dice of its own, and after everybody else.
    pub(crate) fn roosts_fill(&mut self) {
        let dice = self.sim.rng.clone();
        let mut rng = Rng::named(self.seed, &format!("roost{}:{}", self.depth, self.cycle));
        let first: Vec<(f32, f32)> = self.mobs.iter().filter(|m| m.kind == MobKind::Bats).map(|m| (m.x, m.y)).collect();
        for (x, y) in first { for _ in 1..IN_ONE {
            let (a, far) = (rng.between(-PI, PI), rng.between(0.2, SPREAD));
            let at = (x + a.cosine() * far, y + a.sine() * far);
            let f = &self.floor;
            let (x, y) = if f.tile(at.0, at.1).open() && f.flags[f.idx(at.0, at.1)] & SOLID == 0 { at } else { (x, y) };
            self.spawn(MobKind::Bats, x, y).flag = true;
        } }
        for m in self.mobs.iter_mut().filter(|m| m.kind == MobKind::Bats) { m.h = hangs(m); }
        self.sim.rng = dice;
    }
    /// It has been woken, by a light or a noise. `flag`: another one is heard for it.
    pub(crate) fn bat_stirs(&mut self, m: &mut Mob) { m.v = 0.01; if !m.flag { self.emit(Ev::BatsStir, m.x, m.y, 0.); } }
    pub(crate) fn bats(&mut self, m: &mut Mob) {
        let own = own(m);
        if m.v < 1. {
            m.h = hangs(m);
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
        m.x += m.face.cosine() * FLIES * DT;
        m.y += m.face.sine() * FLIES * DT;
        // Walls do not stop them, but there is nothing past the rim: there they turn back, as light does off a mirror.
        let (w, h) = (self.floor.w as f32 - 0.5, self.floor.h as f32 - 0.5);
        if m.x < 0.5 && m.face.cosine() < 0. || m.x > w && m.face.cosine() > 0. { m.face = PI - m.face; }
        if m.y < 0.5 && m.face.sine() < 0. || m.y > h && m.face.sine() > 0. { m.face = -m.face; }
        (m.x, m.y) = (m.x.clamp(0.5, w), m.y.clamp(0.5, h));
        m.face += (self.time * 7. + own * 6.).sine() * 0.06;
        m.h += DT * 0.8;
        if m.t > 3.5 { (m.gone, m.mode) = (true, Mode::Dead); }
    }
}
