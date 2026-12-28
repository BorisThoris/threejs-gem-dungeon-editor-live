//! What a creature makes of what lies about: a weapon somebody has dropped, a leg off a table. It goes into the hand grain by
//! grain, into the places its own blueprint has for such a thing, so it is as good a weapon as there is of it, and it burns, is
//! cut and is struck out of the hand as any other.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Skin;
use crate::map::*;
use crate::nav::clear;
use crate::props::{stance, stand};
use crate::state::*;
use crate::tuning::BONE_CLAWS;
use crate::tuning::ether::{FETCHES, PICKS_UP, STOOPS};
use crate::tuning::minds::*;
use gem_matter::{Can, Figure, Stuff, Zone, plan};
use std::f32::consts::PI;

/// The parts of a piece of furniture that would do for a club: wood, as long as an arm and thin enough to hold.
pub fn clubs(f: Figure) -> Vec<u16> {
    let p = plan(f);
    (0..p.parts as u16).filter(|k| {
        let (mut a, mut b, mut n) = ([f32::MAX; 3], [f32::MIN; 3], 0);
        for s in p.slots.iter().filter(|s| s.part == *k) {
            if s.stuff != Stuff::Wood { return false; }
            for (i, v) in [s.at.0, s.at.1, s.at.2].into_iter().enumerate() { a[i] = a[i].smaller(v); b[i] = b[i].larger(v); }
            n += 1;
        }
        let mut w = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        w.sort_by(Same::against);
        n > 60 && w[1] < 0.12 && (0.4..0.9).contains(&w[2])
    }).collect()
}

impl World {
    /// With nothing in its hand and a hand to use, it goes for its own weapon, or a dead one's, or breaks something up for one.
    /// Says whether it is about that.
    pub(crate) fn arms_itself(&mut self, m: &mut Mob, d: f32, speed: f32) -> bool {
        let made_to = gem_matter::wields(m.figure());
        if !made_to || m.ground_support() < crate::tuning::minds::CRAWLS || !m.disarmed() || m.can(Can::Grip) <= 0. || d <= BONE_CLAWS + 0.3 || self.untold(m.x, m.y) { return false; }
        let feels = if m.blind() { 1.2 } else { FETCHES };
        if let Some((i, far)) = self.mislaid(m).filter(|(_, far)| *far < feels) {
            let to = (self.lost[i].at.0, self.lost[i].at.1);
            if far < PICKS_UP {
                if self.turn_toward(m, (to.1 - m.y).arctangent2(to.0 - m.x)) { m.wits.wants = None; m.set(Mode::Kneel); }
                return true;
            }
            if crate::mobs::open_line(&self.floor, (m.x, m.y, m.z), to, 0.3, &self.sim.walk) { self.go(m, to, speed, 0.3); return true; }
        }
        if m.blind() { return false; }
        // It looks round for furniture now and then, not all the time, and does not go on for ever about any of it.
        if self.time >= m.wits.looks_at {
            m.wits.looks_at = self.time + if m.wits.wants.is_some() { CLUB_AGAIN } else { 0.5 };
            m.wits.wants = if m.wits.wants.is_some() { None } else { self.club_near(m, d) };
            if m.wits.wants.is_some() { m.wits.looks_at = self.time + CLUB_TRIES; }
        }
        let Some(i) = m.wits.wants else { return false };
        let t = &self.floor.things[i];
        if t.gone { m.wits.wants = None; return false; }
        let to = (t.x, t.y);
        if (to.0 - m.x).hypotenuse(to.1 - m.y) < CLUB_REACH {
            if self.turn_toward(m, (to.1 - m.y).arctangent2(to.0 - m.x)) { m.set(Mode::Kneel); self.emit(Ev::Gather, m.x, m.y, 0.); }
            return true;
        }
        self.go(m, to, speed, 0.3);
        true
    }
    fn club_near(&self, m: &Mob, d: f32) -> Option<usize> {
        let far = |t: &Thing| (t.x - m.x).hypotenuse(t.y - m.y);
        let good = |t: &Thing| !t.gone && far(t) < CLUB_SEEN && far(t) < d + 1. && !self.dreads(m, t.x, t.y) && stance(t).is_some_and(|(f, _)| !clubs(f).is_empty()) && clear(&self.floor, m.x, m.y, t.x, t.y, false);
        self.floor.things.iter().enumerate().filter(|(_, t)| good(t)).min_by(|a, b| far(a.1).against(&far(b.1))).map(|(i, _)| i)
    }
    /// Down for it, and up again with it, unless somebody has it off the floor first.
    pub(crate) fn stoops(&mut self, m: &mut Mob) {
        if m.ground_support() < crate::tuning::minds::CRAWLS { m.wits.wants = None; m.set(Mode::Chase); return; }
        if m.t <= if m.wits.wants.is_some() { WRENCHES } else { STOOPS } { return; }
        // One who has a weapon came for a shield, and somebody may have been quicker.
        if self.takes_shield(m) || m.wits.wants.is_none() && !m.disarmed() { m.set(Mode::Chase); m.timer = 6.; return; }
        match m.wits.wants.take() {
            Some(i) => { m.wits.looks_at = self.time + CLUB_AGAIN; self.wrench(m, i); }
            None => if let Some((i, _)) = self.mislaid(m).filter(|(_, far)| *far < PICKS_UP + 0.3) { self.rearm(m, i); },
        }
        m.set(Mode::Chase);
        m.timer = 6.;
    }
    /// A leg comes off a table, with as much of the rest as hangs on it, and the table is short of a leg.
    fn wrench(&mut self, m: &mut Mob, i: usize) {
        let t = self.floor.things[i].clone();
        let Some((f, _)) = stance(&t).filter(|_| !t.gone && (t.x - m.x).hypotenuse(t.y - m.y) < CLUB_REACH + 0.3) else { return };
        let mut prop = self.unprop(i);
        let mut pose = std::mem::take(&mut self.sim.pose);
        stand(&t, prop.sunk, &mut pose);
        let p = plan(f);
        let of = |k: u16| (0..p.slots.len()).filter(move |i| p.slots[*i].part == k);
        let whole = |k: u16| { let (n, all) = of(k).fold((0, 0), |a, i| (a.0 + prop.body.skin[i].held as u32, a.1 + 1)); n * 10 > all * 8 };
        let near = |k: u16| { let q = &pose[k as usize]; (q.at.0 - m.x).hypotenuse(q.at.1 - m.y) };
        if let Some(k) = clubs(f).into_iter().filter(|k| whole(*k)).min_by(|a, b| near(*a).against(&near(*b))) {
            let mut take: Vec<usize> = of(k).filter(|i| prop.body.skin[*i].held).collect();
            // And on into what it was joined to, for a splintered end.
            let mut seen = vec![false; p.slots.len()];
            for i in &take { seen[*i] = true; }
            let mut at = 0;
            while at < take.len() && take.len() < CLUB_GRAINS { for n in p.near[take[at]] { if let Some(s) = seen.get_mut(n as usize) { if !*s && prop.body.skin[n as usize].held { *s = true; take.push(n as usize); } } } at += 1; }
            let club: Vec<Skin> = take.iter().map(|i| prop.body.drop(&p.slots[*i], *i)).collect();
            let within = self.within(t.x, t.y);
            self.come_down(f, &mut prop.body, &pose, within);
            prop.settle(f, &pose);
            self.events.push(Event { kind: Ev::Chip, x: t.x, y: t.y, h: 0.4, n: f as usize as f32, cells: club.len() as u64, mob: None });
            let (of, x, y) = (crate::groan::mostly(f), t.x, t.y);
            self.noise(x, y, crate::tuning::noise::HIT, false);
            self.flies_off(of, crate::flakes::colour(of), 12, (x, y, 0.4), None, 1., 0.8);
            self.grasp(m, club);
        }
        self.sim.pose = pose;
        let falls = !self.stands_up(f, &prop.body);
        self.props.push(prop);
        if falls { self.smash(i); }
    }
    /// Into its hand, and what there is no room for on the floor.
    pub(crate) fn grasp(&mut self, m: &mut Mob, of: Vec<Skin>) {
        let n = of.len();
        let over = m.body.graft(plan(m.figure()), Zone::Held, of);
        let at = self.within(m.x, m.y);
        for (k, s) in over.iter().enumerate() { let a = k as f32 * PI * 0.76; self.free(s.loose(at.0, at.1, 0.7, (a.cosine() * 0.5, a.sine() * 0.5, 0.5), false)); }
        self.events.push(Event { kind: Ev::Rearm, x: m.x, y: m.y, h: m.h + 0.8, n: 1., cells: (n - over.len()) as u64, mob: Some(m.kind) });
    }
    /// Whether the player, near and looking, has it. The same as for a grain.
    pub(crate) fn gathers(&self, x: f32, y: f32) -> bool {
        let p = &self.player;
        let (dx, dy) = (x - p.x, y - p.y);
        let d = dx.hypotenuse(dy);
        d < crate::tuning::ether::UNRAVEL_REACH && (d < 0.8 || crate::sim::angle_gap(dy.arctangent2(dx), p.face) < 1.05) && clear(&self.floor, p.x, p.y, x, y, false)
    }
}
