//! What anybody may expect of a fight: that a blow from where they do not look is heard coming, that nobody stands in their
//! face, that who is new to all this is struck by one at a time, and that the man with the counter has his shop to himself.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::nav;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::fair::*;
use crate::tuning::{DT, EYE_H, PLAYER_R};
use gem_matter::plan;
use std::f32::consts::PI;

impl World {
    /// Whether a creature is near enough to strike and stands where the player is not looking.
    pub fn looms(&self, m: &Mob) -> bool {
        let (d, dir) = self.to_player(m);
        !m.gone && d < LOOMS && angle_gap(dir + PI, self.player.face) > SEEN
    }
    /// It draws back. From where nobody looks that makes a sound, and on the first floor it takes its time over it.
    pub(crate) fn drawn_back(&mut self, m: &mut Mob) {
        m.wits.grace = 0.;
        if self.looms(m) {
            self.events.push(Event { kind: Ev::Looms, x: m.x, y: m.y, h: 1.2, cells: m.id as u64, mob: Some(m.kind), ..Default::default() });
            if self.first_steps() { m.wits.grace = GRACE; }
        }
        self.sim.turn_at = self.time + m.tell() + TURNS;
    }
    /// It has struck home. Somebody new who has one life left gets the time to run, or to strike back.
    pub(crate) fn struck_home(&mut self) {
        if !self.first_steps() || self.phase != Phase::Play || self.player.lives != 1 { return; }
        self.sim.turn_at = self.time + SPARES;
        self.say("They stand and look at you. Strike now, or run.");
    }
    /// On the first floor they come one after another. Whoever has to wait stands and looks.
    pub(crate) fn waits_its_turn(&self) -> bool { self.first_steps() && self.time < self.sim.turn_at }

    /// Nobody follows a customer over that threshold. The Warden goes where it likes.
    pub(crate) fn stops_at_the_shop(&self, m: &mut Mob) {
        if !matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack) || !(crate::beings::made(m.kind) || matches!(m.kind, MobKind::Bonehand | MobKind::Husk)) { return; }
        let shop = |x: f32, y: f32| { let r = self.floor.room_of(x, y); r >= 0 && self.floor.rooms[r as usize].kind == RoomKind::Shop };
        if shop(m.x, m.y) && !shop(m.px, m.py) { (m.x, m.y) = (m.px, m.py); }
    }

    /// Whoever is as tall as the player's eyes keeps out of them. It gives way itself, and where it cannot, the player does.
    pub(crate) fn keeps_apart(&mut self, m: &mut Mob) {
        if !m.fightable() || matches!(m.mode, Mode::Sleep | Mode::Down) || m.h > 0.4 || m.kind == MobKind::Crown { return; }
        // What throws itself at somebody means to arrive.
        if m.mode == Mode::Attack && m.wits.by.reach().dash > 0. { return; }
        let tall = plan(m.figure()).size.1;
        let want = APART * (tall / EYE_H).smaller(APART_MOST);
        let (dx, dy) = (m.x - self.player.x, m.y - self.player.y);
        let d = dx.hypotenuse(dy);
        if tall < EYE_H * 0.75 || d >= want || d < 1e-4 || self.mob_above(m).abs() > 1. { return; }
        let step = (want - d) * (GIVES_WAY * DT).smaller(1.);
        let (ux, uy, was) = (dx / d, dy / d, (m.x, m.y));
        self.mob_slides(m, ux * step, uy * step, 0.3, true);
        let left = step - ((m.x - was.0) * ux + (m.y - was.1) * uy);
        if left > 1e-4 { let p = &mut self.player; (p.x, p.y, _) = nav::slide_at(&self.floor, (p.x, p.y, p.z), -ux * left, -uy * left, PLAYER_R, crate::heights::HEAD, &self.sim.walk, false); }
    }
}
