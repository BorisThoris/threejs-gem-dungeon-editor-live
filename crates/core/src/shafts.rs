//! A shaft takes the bulb, the fire and the paid stroke along with it. Once down it belongs to the floor.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::{ether::Cut, map::{takes_blows, is_alight, ThingKind}, nav};
use crate::tuning::{EYE_H, traps::{ROLL, RELEASE, TURNS}};
use gem_matter::arms::Force;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stop { Wall, Loose(usize), Thing(usize), Body(u32), Ground }

impl World {
    pub(crate) fn loose_shaft(&mut self, gun: bool) {
        let p = &mut self.player;
        let (draw, head) = (std::mem::take(&mut p.arms.draw), p.arms.head);
        if p.arms.shot.len() >= SHAFTS { return self.say("Too many shafts in the air."); }
        if !gun && p.arms.arrows == 0 { return self.say("No shafts. Cut more or take one up."); }
        if head == 4 && (!p.lamp_up || p.oil < TOW) { return self.say("Raise a burning lamp to light the tow."); }
        let bulb = p.arms.bulb();
        if (gun || matches!(head, 3 | 7 | 8)) && bulb.is_none() { return self.say("Fill that bulb first."); }
        let rune = match self.arm_shot() { Ok(r) => r, Err(e) => return self.say(e) };
        let p = &mut self.player;
        if head == 4 { p.oil -= TOW; }
        if gun { p.charges -= 1; } else { p.arms.arrows -= 1; }
        if let Some(i) = bulb {
            p.arms.bulbs[i] -= 1;
            if !gun && p.arms.bulbs[i] == 0 { p.arms.head = 0; }
        }
        if head == 4 && p.oil < TOW { p.arms.head = 0; }
        let (x, y, a, up) = (p.x, p.y, p.face, self.sim.pitch);
        let stats = p.handling();
        let a = if let Some(m) = p.loot.get(p.weapon) {
            let drift = crate::rng::Rng::named(m.seed() ^ self.sim.beat, "fletching").between(-1., 1.);
            a + drift * crate::tuning::loot::FLETCH * stats.spread * (1. - 0.6 * draw)
        } else { a };
        let speed = SHOT * stats.speed * if gun { 1. } else { 0.5 + 0.5 * draw } * if bulb.is_some() { 0.85 } else { 1. };
        let v = V(a.cosine() * up.cosine(), a.sine() * up.cosine(), up.sine()) * speed;
        let at = V(x, y, p.z + EYE_H - 0.1);
        let w = p.weapon;
        let damage = if bulb.is_some() { 1 } else { (1 + (draw * 2.).round() as i32 + stats.damage).max(1) };
        p.arms.shot.push(Shaft { at, v, head, damage, rune, left: w.info().reach * stats.reach });
        if gun { self.gun_fired(w); } else { self.emit(Ev::BowDraws, x, y, 2.); }
        self.noise(x, y, w.info().noise * stats.noise, true);
        if gun { self.player.kick(crate::tuning::loot::KICK); self.gas_muzzle(); }
    }
    pub(crate) fn shafts_step(&mut self) {
        if self.player.arms.shot.is_empty() { return; }
        let mut all = std::mem::take(&mut self.player.arms.shot);
        all.retain_mut(|q| self.shaft_step(q));
        self.player.arms.shot = all;
    }
    fn shaft_step(&mut self, q: &mut Shaft) -> bool {
        let mut a = q.v.1.arctangent2(q.v.0);
        let count = ((q.v.len() * DT / STEP).ceil() as usize).clamp(1, 16);
        let dt = DT / count as f32;
        for _ in 0..count {
            let from = q.at;
            let to = from + q.v * dt;
            let gravity = crate::adrift::weight_at(self, from.0, from.1);
            q.v.2 -= FALL * gravity.down * dt;
            q.left -= (to - from).len();
            let V(x, y, z) = to;
            let d = (x - from.0).hypotenuse(y - from.1);
            let slope = (z - from.2) / d.larger(0.001);
            let stop = if nav::flight(&self.floor, (from.0, from.1, from.2), a, slope, d) < d || crate::masonry::stops(&self.floor, from.0, from.1, from.2, slope, a, d).is_some() || !self.floor.tile(x, y).open() { Some(Stop::Wall) }
                else if let Some((k, _)) = self.piece_between(from, to, 0.) { Some(Stop::Loose(k)) }
                else if z < self.floor.ground_at(x, y) || z > self.floor.ceil_at(x, y) || q.left <= 0. { Some(Stop::Ground) }
                else {
                    let things = self.floor.things.iter().filter(|t| !t.gone && (takes_blows(t.kind) || is_alight(t) || t.kind == ThingKind::Line && q.head == 6) && (t.x - x).hypotenuse(t.y - y) < WIDE && (z - self.floor.foot_of(t)).abs() < LOFT).map(|t| Stop::Thing(t.id));
                    let mobs = self.mobs.iter().filter(|m| m.fightable() && (m.x - x).hypotenuse(m.y - y) < m.girth() && (0. ..LOFT).contains(&(z - m.z - m.h))).map(|m| Stop::Body(m.id));
                    things.chain(mobs).min()
                };
            if let Some(hit) = stop { self.struck_by_shaft(q, hit, a); return false; }
            if gravity != crate::adrift::Weight::PLAIN {
                q.v.0 += gravity.x * dt;
                q.v.1 += gravity.y * dt;
                a = q.v.1.arctangent2(q.v.0);
            }
            q.at = to;
        }
        true
    }
    fn struck_by_shaft(&mut self, q: &Shaft, hit: Stop, face: f32) {
        let V(x, y, z) = q.at;
        let h = z - self.floor.ground_at(x, y);
        let dir = q.v.norm();
        let cut = Cut::Ball { eye: V(x, y, h) - dir * WIDE, dir };
        let prev = self.sim.force.replace(if q.head == 2 { Force::BLUNT } else if q.head == 0 { Force::EDGE } else { Force::POINT });
        match hit {
            Stop::Loose(k) if q.head == 6 => {
                let l = &mut self.lost[k];
                if let Some(s) = &mut l.shard && !s.rooted && s.tie.is_none() && s.hinge_free() && s.moored == 0 {
                    l.v = (V(self.player.x - x, self.player.y - y, NEAR)).norm() * SWAT * (self.player.heft(self.delver) / s.mass.larger(1.)).smaller(1.);
                    l.rests = false; s.wakes();
                }
            }
            Stop::Loose(k) => self.shard_cut(k, q.damage, face, cut),
            Stop::Thing(i) => {
                let t = &self.floor.things[i];
                if q.head == 6 && t.kind == ThingKind::Line {
                    self.tug_chain(i);
                } else if takes_blows(t.kind) { self.chip(i, q.damage, face, cut); }
                else if q.head != 3 { self.spill(i, face); }
            }
            Stop::Body(id) => {
                let mut mobs = std::mem::take(&mut self.mobs);
                if let Some(m) = mobs.iter_mut().find(|m| m.id == id) { self.wound(m, q.damage, face, if q.head == 2 { BRACE } else { RECOVER }, cut); }
                mobs.append(&mut self.mobs); self.mobs = mobs;
            }
            _ => {}
        }
        self.sim.force = prev;
        match q.head {
            3 | 7 | 8 => {
                let s = match q.head { 3 => Stuff::Water, 7 => Stuff::Bile, _ => Stuff::Balm };
                self.pour(s, x, y, BULB);
            }
            4 if !self.doused_at(x, y) => { self.ignite_by(x, y, TOW, crate::blame::Spark::You); }
            _ => {}
        }
        if let Some(r) = q.rune { self.shot_rune(r, x, y); }
        self.noise(x, y, if q.head == 5 { SHOT } else { crate::tuning::noise::HIT }, true);
        let f = Figure::Arrow.look(q.head as usize);
        if !matches!(q.head, 3 | 7 | 8) { self.fall_bolt(f, V(x, y, h.larger(0.)), face, dir * -NEAR); }
    }
    pub(crate) fn drop_stone(&mut self, rolling: bool) -> bool {
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        if !self.player.arms.stone || nav::ray(&self.floor, x, y, a, NEAR) < NEAR { return false; }
        let (s, c) = a.sine_cosine();
        let v = if rolling { V(c, s, 0.) * (ROLL * self.player.handling().speed) } else { V::default() };
        let at = V(x + c * NEAR, y + s * NEAR, RELEASE);
        let Some(k) = self.block_falls(Figure::Roundstone, at, a, Stuff::Stone, |_| true, v, V(-v.1, v.0, 0.) * TURNS) else { return false };
        self.shard_theirs(k); self.player.arms.stone = false; true
    }
    pub(crate) fn send_stone(&mut self) {
        if !self.drop_stone(true) { return self.say("No room to roll it."); }
        self.player.charges -= 1;
        let (x, y) = (self.player.x, self.player.y);
        self.player.kick(crate::tuning::loot::KICK); self.gas_muzzle(); self.noise(x, y, self.player.working_arm().noise, true); self.gun_fired(Ram);
    }
    pub(super) fn gather_load(&mut self) {
        let p = &self.player;
        let eligible = |f| if f == Figure::Roundstone { !p.arms.stone } else { (Figure::Arrow as usize..=Figure::BalmArrow as usize).contains(&(f as usize)) && p.arms.arrows < u8::MAX };
        let Some(k) = self.lost.iter().position(|l| eligible(l.figure) && l.rests
            && l.shard.as_ref().is_none_or(|s| !s.rooted && s.tie.is_none() && s.hinge_free() && s.moored == 0)
            && l.body.left as usize == gem_matter::plan(l.figure).slots.len() && (l.at.0 - p.x).hypotenuse(l.at.1 - p.y) < POCKET && nav::clear(&self.floor, p.x, p.y, l.at.0, l.at.1, false)) else { return self.say("No whole shaft or stone in reach."); };
        let l = self.lost.swap_remove(k);
        if l.figure == Figure::Roundstone { self.player.arms.stone = true; } else { self.player.arms.arrows += 1; }
        self.emit(Ev::Rearm, l.at.0, l.at.1, 1.);
    }
}
