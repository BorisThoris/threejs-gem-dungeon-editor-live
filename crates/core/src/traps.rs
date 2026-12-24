//! What a trap is once somebody lays hands on it: iron and stone let into the floor, with a body in `World::props` like any
//! furniture from the first time it is touched. What is broken out of it stays out, what lies on it holds it down, what eats
//! iron eats it, and a dart is a thing that flies and stops in whatever is in its way. One that nobody has touched does what it
//! always did.
//!
//! `state` of the thing: `DEAD` for any of them once too little is left. `on`: it has been trodden on and something holds it,
//! or its teeth are out and in somebody.
//! `n` of a dart plate: 1 once the wire is out of it, and no mending puts it back.

use crate::blame::Spark;
use crate::ether::{Blow, Body, Cut};
use crate::map::*;
use crate::nav::clear;
use crate::props::stand as put_up;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::traps::*;
use crate::tuning::{DT, building::ROOF_HURTS, ether::CRUMBS, noise, wet::PROP_BURNS};
use gem_matter::{Act, Figure, Meet, Part, Stuff, V, Zone, bank::MEETINGS, meet, plan, pose};
use std::f32::consts::PI;

/// Too little is left of it to do anything. It lies there.
pub const DEAD: u8 = 3;

/// What it is made to. A false flag shows nothing of itself until it has fallen.
pub fn figure(t: &Thing) -> Option<Figure> { match t.kind { ThingKind::Dart => Some(Figure::DartPlate), ThingKind::Flag if t.state < 2 => None, k => is_trap(k).then_some(Figure::Spikes) } }
/// Whether a blueprint is let into the floor, and so has no feet to lose.
pub(crate) fn laid(f: Figure) -> bool { matches!(f, Figure::Spikes | Figure::DartPlate) }
/// Whether it can still do harm, and is to be walked round.
pub fn live(t: &Thing) -> bool { is_trap(t.kind) && t.state != DEAD }
/// Whether there is wire to be had out of it: it is dead or held, and nobody has had it.
pub fn spare(t: &Thing) -> bool { t.kind == ThingKind::Dart && t.n == 0 && (t.state == DEAD || t.state == 1 && t.on) }
/// How far out it is, 0 to 1. A dead one stays as it was, and `t` says how that is.
fn out(t: &Thing) -> f32 {
    match (t.kind, t.state) { (ThingKind::Flag, _) => 1., (ThingKind::Dart, 0) => 0., (ThingKind::Dart, _) => 1., (_, 0) => 0., (_, 1) => 0.16, (_, 2) => (t.t / 0.09).min(1.), _ => t.t.clamp(0., 1.) }
}
/// Poses it as it is now; says how far below the floor it lies. A false flag's teeth are at the bottom of a hole.
pub(crate) fn stand(t: &Thing, f: Figure, sunk: f32, parts: &mut Vec<Part>) -> f32 { pose(f, Act::Open, out(t), parts); sunk + if t.kind == ThingKind::Flag { 0.12 } else { 0. } }
/// Whether what is left of it is enough to go off with.
pub fn works(f: Figure, b: &Body) -> bool {
    if b.skin.is_empty() { return true; }
    let all = b.left as f32 / b.skin.len() as f32;
    if plan(f).slots.iter().any(|s| s.zone == Zone::Held) { b.share(Zone::Held) >= TEETH && all >= FRAME } else { all >= PLATE }
}
/// The same for a place every time.
fn whim(i: usize) -> f32 { ((i as u32).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. }
fn eats(s: Stuff) -> bool { MEETINGS.iter().any(|m| m.0 == s && m.2 == Meet::Eat) }

impl World {
    // ------------------------------------------------------------ the clock of it
    pub(crate) fn trap_step(&mut self, i: usize) {
        use ThingKind::{Dart, Flag, Spikes};
        self.trap_wears(i);
        let t = &self.floor.things[i];
        let (x, y, kind, state) = (t.x, t.y, t.kind, t.state);
        if state == DEAD { return self.trap_mended(i); }
        let on = |bx: f32, by: f32| (bx - x).abs() < 0.55 && (by - y).abs() < 0.55;
        let me = self.treads(t);
        let trod = me || self.mobs.iter().any(|m| m.grounded() && on(m.x, m.y) && self.mob_treads(m, x, y));
        let t = &mut self.floor.things[i];
        t.t += DT;
        match (kind, state) {
            (_, 0) if trod => { (t.state, t.t) = (1, 0.); if kind == Dart { self.sim.sprung.retain(|k| *k != i); if !me { self.sim.sprung.push(i); } } self.trap_arms(i); }
            (_, 1) if t.t > match kind { Dart => DART_ARMS, Flag => FLAG_ARMS, _ => SPIKES_ARM } => self.trap_springs(i),
            (Dart, 2) if t.t > DART_SETS => t.state = 0,
            // Teeth that have gone into somebody are held there: they do no more until they are out of them. Whoever steps off is
            // rid of them, and from under whoever stands still the spring works them loose in the end.
            (Spikes, 2) => {
                t.on &= trod;
                if t.t > if t.on { HOLDS } else { STAYS_UP } { (t.state, t.t, t.on) = (0, 0., false); }
                else if !t.on { let bit = self.trap_bites(i); self.floor.things[i].on = bit; }
            }
            // Nothing pushes these: they are there for the next to step in.
            (Flag, 2) if !trod && t.t > STAYS_UP => t.t = HOLDS,
            // Filled in, it is a rough bit of floor.
            (Flag, 2) if trod && t.t > HOLDS => {
                t.t = 0.;
                let told = t.n > 0;
                let held = self.trap_held(x, y);
                self.floor.things[i].n = held as i32;
                if !held { self.trap_bites(i); } else if !told { self.emit(Ev::TrapJams, x, y, Figure::Spikes as usize as f32); }
            }
            _ => {}
        }
    }
    /// What is heard before it goes off.
    fn trap_arms(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y, kind) = (t.x, t.y, t.kind);
        match kind { ThingKind::Flag => self.emit(Ev::FlagCrack, x, y, 0.), k => self.emit(Ev::SpikesArm, x, y, (k == ThingKind::Dart) as u8 as f32) }
    }
    /// It goes off, or strains at what holds it. Once that is gone it gives its warning over again.
    fn trap_springs(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        let (x, y, kind, was) = (t.x, t.y, t.kind, t.on);
        t.t -= DT;
        // Held, it only looks again now and then: that takes counting every grain.
        if was && self.sim.beat % 8 != 0 { return; }
        if self.trap_held(x, y) {
            self.floor.things[i].on = true;
            if !was { let f = if kind == ThingKind::Dart { Figure::DartPlate } else { Figure::Spikes }; self.emit(Ev::TrapJams, x, y, f as usize as f32); self.noise(x, y, noise::HIT, false); }
            return;
        }
        let t = &mut self.floor.things[i];
        if was { (t.on, t.t) = (false, 0.); return self.trap_arms(i); }
        t.t += DT;
        match kind {
            ThingKind::Dart => { t.state = 2; self.loose_dart(i); }
            ThingKind::Flag => self.flag_falls(i),
            _ => { (t.state, t.t) = (2, 0.); self.emit(Ev::SpikesUp, x, y, 0.); self.noise(x, y, noise::DART, false); let bit = self.trap_bites(i); self.floor.things[i].on = bit; }
        }
    }
    fn flag_falls(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        (t.state, t.t, t.on) = (2, 0., true);
        let (x, y) = (t.x, t.y);
        self.emit(Ev::FlagFall, x, y, 0.);
        self.noise(x, y, noise::DART, false);
        self.trap_bites(i);
    }
    /// Whether what lies on a tile is too much for a spring: rubble, ice, a suit of plates, or enough loose grains. What came off
    /// a creature and is still worth something to it does not count, for it does not lie still; nor does anybody alive.
    /// Things that are too light one by one do it together, once they weigh what somebody does who treads on it.
    fn trap_held(&self, x: f32, y: f32) -> bool { let on = |from| self.weight_lying(x.floor() as i32, y.floor() as i32, from, true); on(HEAVY) >= WEIGHT || on(0.) >= crate::tuning::cages::YOU }

    // ------------------------------------------------------------ what it does
    /// Whether the player's feet are on it. Whoever is on another level, or in the air over it, does not tread on it.
    fn treads(&self, t: &Thing) -> bool { self.player.vz == 0. && (self.player.x - t.x).abs() < 0.55 && (self.player.y - t.y).abs() < 0.55 && self.level_with(t.x, t.y) }
    /// The trap under the player's feet that is about to go off, or has. They cannot see it from there.
    pub fn trap_underfoot(&self) -> Option<&Thing> {
        self.floor.things.iter().find(|t| !t.gone && is_trap(t.kind) && (t.state == 1 && !t.on || t.state == 2 && t.kind != ThingKind::Dart) && self.treads(t))
    }
    /// Its teeth find anything with feet, if there are any left where the feet are. Says whether they are in somebody.
    fn trap_bites(&mut self, i: usize) -> bool {
        let (x, y) = { let t = &self.floor.things[i]; (t.x, t.y) };
        let mut teeth: Option<Vec<(f32, f32, bool)>> = None;
        if let Some(p) = self.props.iter().find(|p| p.thing == i && (p.body.left as usize) < p.body.skin.len()) {
            if let Some(f) = put_up(&self.floor.things[i], p.sunk, &mut self.sim.pose) {
                let at = |s: &gem_matter::Slot| self.sim.pose[s.part as usize].put(s.at);
                teeth = Some(plan(f).slots.iter().zip(&p.body.skin).filter(|(s, _)| s.zone == Zone::Held).map(|(s, k)| { let q = at(s); (q.0, q.1, k.held) }).collect());
            }
        }
        let find = |bx: f32, by: f32| teeth.as_ref().is_none_or(|v| {
            // Somebody at the edge of it stands on the outermost row.
            let (cx, cy) = (bx.clamp(x - 0.3, x + 0.3), by.clamp(y - 0.25, y + 0.25));
            let (n, all) = v.iter().filter(|t| (t.0 - cx).hypot(t.1 - cy) < FOOT).fold((0., 0.), |a, t| (a.0 + t.2 as u8 as f32, a.1 + 1.));
            n > all * FINDS
        });
        let (px, py) = (self.player.x, self.player.y);
        let mut bit = false;
        if (px - x).abs() < 0.55 && (py - y).abs() < 0.55 && self.level_with(x, y) && find(px, py) {
            // Whoever cannot be hurt just now has nothing in them yet, and is not let go for it.
            bit = self.time >= self.player.safe_until;
            let hurt = self.struck("the floor's own spikes", x, y, crate::wounds::Strike::of(gem_matter::arms::Force::POINT, gem_matter::Stuff::Iron, 0.1));
            if hurt && self.phase == Phase::Play && self.floor.things[i].kind == ThingKind::Spikes { self.say("Keep moving. They need a moment to come up."); }
        }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && (m.x - x).abs() < 0.6 && (m.y - y).abs() < 0.6 && find(m.x, m.y)) { if self.mob_treads(m, x, y) { bit |= m.grounded(); self.trap(m, true); } }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        bit
    }

    /// Where a dart for the plate at (x, y) starts, and which way it goes: out of the wall that is further, of those with nothing
    /// standing between. With something on either side it comes from beside that, so no plate is harmless as it was laid.
    fn dart_from(&self, x: f32, y: f32) -> (f32, f32) {
        let look = |d: f32| {
            let (mut far, mut open, mut free) = (0., 0., true);
            while far < ROW && x + d * (far + 1.) > 1. && x + d * (far + 1.) < self.floor.w as f32 - 1. && self.floor.tile(x + d * (far + 1.), y).open() {
                far += 1.;
                free &= self.floor.flags[self.floor.idx(x + d * far, y)] & (SOLID | OPAQUE) == 0;
                if free { open = far; }
            }
            (free, open)
        };
        let (l, r) = (look(-1.), look(1.));
        if l.0 && !r.0 || l.0 == r.0 && l.1 > r.1 { (x - l.1, 0.) } else { (x + r.1, PI) }
    }
    /// It crosses the plate's row and stops in the first thing that is in its way: somebody, a shut door, furniture, the far wall.
    /// Through a fire, it takes that along.
    fn loose_dart(&mut self, i: usize) {
        let (x, y) = { let t = &self.floor.things[i]; (t.x, t.y) };
        let (from, way) = self.dart_from(x, y);
        let d = way.cos().signum();
        let mut far = 0.;
        let shut = |w: &World, far: f32| w.floor.flags[w.floor.idx(from + d * far, y)] & (SOLID | OPAQUE) != 0;
        let mut stop = shut(self, 0.);
        while !stop && far < ROW * 2. && self.floor.tile(from + d * (far + 1.), y).open() { far += 1.; stop = shut(self, far); }
        // To the near side of what is in the way, or to the end of the last tile.
        let mut flown = if stop { (far - 0.45).max(0.) } else { far + 0.5 };
        let along = |bx: f32| (bx - from) * d;
        let mine = |a: f32, flown: f32| a > -0.5 && a < flown;
        let mut hit = None;
        for (k, m) in self.mobs.iter().enumerate().filter(|(_, m)| m.grounded() && (m.y - y).abs() < 0.55) { if mine(along(m.x), flown) { (flown, hit) = (along(m.x).max(0.), Some(k)); } }
        let me = (self.player.y - y).abs() < 0.5 && mine(along(self.player.x), flown);
        if me { flown = along(self.player.x).max(0.); }
        // A piece of something that lies in the row takes it for whoever is behind.
        let high = |x: f32| V(x, y, self.floor.ground_at(x, y) + DART_H);
        let piece = self.piece_between(high(from), high(from + d * flown), 0.);
        if let Some((_, k)) = piece { flown *= k; }
        let (me, hit) = (me && piece.is_none(), hit.filter(|_| piece.is_none()));
        let burns = self.fires.iter().filter(|f| f.heat > 0.35 && f.y == y.floor() as i32 && (0. ..=flown + 0.5).contains(&along(f.x as f32 + 0.5))).min_by(|a, b| along(b.x as f32).total_cmp(&along(a.x as f32))).map(|f| self.lit_by(f.x, f.y));
        self.events.push(Event { kind: Ev::Dart, x: from, y, n: way, h: DART_H, cells: (flown * 100.) as u64, mob: None });
        self.noise(x, y, noise::DART, false);
        let end = from + d * flown;
        if me { self.struck(if self.sim.sprung.contains(&i) { "a dart that something else set off" } else { "a dart out of the wall" }, from, y, crate::wounds::Strike::of(gem_matter::arms::Force::POINT, gem_matter::Stuff::Iron, 1.)); self.dart_lights(end, y, burns); }
        else if let Some(k) = hit {
            let mut mobs = std::mem::take(&mut self.mobs);
            if burns.is_some() { self.kindle(&mut mobs[k], DART_H); }
            self.trap(&mut mobs[k], false);
            mobs.append(&mut self.mobs);
            self.mobs = mobs;
            self.dart_lights(end, y, burns);
        } else if let Some((k, _)) = piece {
            self.dart_lights(end, y, burns);
            self.shard_cut(k, DART_CHIPS, way, Cut::Ball { eye: V(from, y, DART_H), dir: V(d, 0., 0.) });
        } else if stop {
            let at = from + d * far;
            self.dart_lights(at, y, burns);
            let there = self.floor.things.iter().position(|t| !t.gone && takes_blows(t.kind) && self.floor.idx(t.x, t.y) == self.floor.idx(at, y));
            if let Some(k) = there { self.chip(k, DART_CHIPS, way, Cut::Ball { eye: V(from, y, DART_H), dir: V(d, 0., 0.) }); }
        }
    }
    fn dart_lights(&mut self, x: f32, y: f32, by: Option<Spark>) { if let Some(by) = by { self.ignite_by(x, y, 0., by); } }

    // ------------------------------------------------------------ what is done to it
    /// A blade that has met nothing else reaches a trap that is out, or one the player looks down at. Says whether it did. Ice
    /// over it is in the way.
    pub(crate) fn trap_struck(&mut self, damage: i32, reach: f32, arc: f32, thrust: bool) -> bool {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let up = |t: &Thing| t.kind == ThingKind::Spikes && t.state == 2 && (t.x - x).hypot(t.y - y) - 0.3 < reach.min(2.) && angle_gap((t.y - y).atan2(t.x - x), face) < arc && clear(&self.floor, x, y, t.x, t.y, false);
        let near = |t: &&Thing| (t.x - x).hypot(t.y - y);
        let low = self.trap_below(reach);
        let Some(i) = low.or_else(|| self.floor.things.iter().filter(|t| !t.gone && up(t)).min_by(|a, b| near(a).total_cmp(&near(b))).map(|t| t.id)) else { return false };
        let t = &self.floor.things[i];
        let a = if near(&t) < 0.3 { face } else { (t.y - y).atan2(t.x - x) };
        let cut = self.aimed(a, thrust);
        self.chip(i, damage, a, cut);
        true
    }
    /// A ball that has met nobody goes where it was aimed.
    pub(crate) fn trap_shot(&mut self, damage: i32, a: f32, reach: f32) { if let Some(i) = self.trap_below(reach) { let cut = self.aimed(a, true); self.chip(i, damage, a, cut); } }
    /// The trap on the floor where the player looks down, if there is anything left of it and no ice over it.
    fn trap_below(&self, reach: f32) -> Option<usize> {
        let (fx, fy) = self.floor_ahead(reach)?;
        if self.pools.at(fx, fy).is_some_and(|(s, _)| s.row().warmth.melts.is_some()) { return None; }
        self.floor.things.iter().find(|t| !t.gone && is_trap(t.kind) && (t.x - fx).abs() < 0.5 && (t.y - fy).abs() < 0.5).map(|t| t.id).filter(|i| self.prop(*i).is_none_or(|p| p.body.left > 0))
    }
    /// A blow on it. The cover of a false flag goes first, and all at once.
    pub(crate) fn trap_chip(&mut self, i: usize, damage: f32, angle: f32, cut: Cut) {
        let t = &self.floor.things[i];
        let (x, y) = (t.x, t.y);
        if t.gone { return; }
        let Some(f) = figure(t) else { return self.flag_falls(i) };
        let mut p = self.unprop(i);
        put_up(&self.floor.things[i], p.sunk, &mut self.sim.pose);
        let share = (damage * TRAP_BITE * p.body.skin.len() as f32 / p.body.left.max(1) as f32).min(MOST);
        let blow = Blow { share, cut, push: (angle.cos(), angle.sin()), at: V(x, y, 0.), iron: false, built: true, apart: false, weight: damage as i32, who: None };
        self.carve(f, &mut p.body, &blow, |_| false);
        self.props.push(p);
        self.noise(x, y, noise::HIT, true);
        self.trap_sags(i);
    }
    /// A bomb goes off: what it does to a trap is less the further off that is.
    pub(crate) fn traps_blown(&mut self, x: f32, y: f32, r: f32) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            let (dx, dy) = (t.x - x, t.y - y);
            let d = dx.hypot(dy);
            if t.gone || !is_trap(t.kind) || d > r || !clear(&self.floor, x, y, t.x, t.y, true) { continue; }
            let dir = V(dx, dy, -0.3).norm();
            if figure(t).is_none() { self.flag_falls(i); }
            self.trap_chip(i, BLOWN * (1. - (1. - EDGE_OF_IT) * d / r), dy.atan2(dx), Cut::Ball { eye: V(x, y, 0.3), dir });
        }
    }
    /// So much of a roof has come down here.
    pub(crate) fn traps_crushed(&mut self, x: f32, y: f32, r: f32) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            let (tx, ty) = (t.x, t.y);
            if t.gone || !is_trap(t.kind) || (tx - x).hypot(ty - y) > r || !clear(&self.floor, x, y, tx, ty, false) { continue; }
            if figure(t).is_none() { self.flag_falls(i); }
            self.trap_chip(i, ROOF_HURTS as f32, (ty - y).atan2(tx - x), Cut::Ball { eye: V(tx, ty, 2.5), dir: V(0., 0., -1.) });
        }
    }
    /// What it lies in eats it or cools it, and what it stands in heats it: `scorch` does the rest once it has a body.
    fn trap_wears(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y, turn) = (t.x, t.y, self.sim.beat.wrapping_add(t.id as u32 * 5));
        let Some(f) = figure(t) else { return };
        if turn % PROP_BURNS == 0 {
            let warm = self.prop(i).map(|p| p.body.warm > 0);
            if warm.is_none() && self.fierce(x, y).is_some() { let p = self.unprop(i); self.props.push(p); }
            if warm == Some(true) && self.doused_at(x, y) { let mut p = self.unprop(i); self.quench(&mut p.body, x, y, 0.1); self.props.push(p); }
        }
        if turn % EATEN_EVERY != 0 || self.pools.on(x.floor() as i32, y.floor() as i32, eats) <= 0. { return; }
        let slots = &plan(f).slots;
        let n = slots.len();
        let mut parts = std::mem::take(&mut self.sim.pose);
        put_up(&self.floor.things[i], self.prop(i).map_or(0., |p| p.sunk), &mut parts);
        let place = |k: usize| parts[slots[k].part as usize].put(slots[k].at);
        let food = |k: usize| { let (q, s) = (place(k), self.prop(i).map_or(Some(slots[k].stuff), |p| p.body.skin[k].held.then_some(p.body.skin[k].stuff))?); let by = self.pools.at(q.0, q.1)?.0; (meet(by, s) == Some((Meet::Eat, true))).then_some((k, by, s)) };
        let start = turn as usize * 31;
        let eaten: Vec<(usize, Stuff, Stuff)> = (0..n.min(600)).filter_map(|k| food((start + k * 7919) % n)).take(EATS).collect();
        if let Some((_, by, s)) = eaten.first().copied() {
            let mut p = self.unprop(i);
            let to = self.within(x, y);
            for (k, _, _) in eaten {
                let (s, q) = (p.body.drop(&slots[k], k), place(k));
                if whim(k ^ 0x33) > CRUMBS { continue; }
                let (gx, gy) = self.home(q.0, q.1, q.2, to);
                self.free(s.loose(gx, gy, q.2.max(0.02), (0., 0., 0.), false));
            }
            self.come_down(f, &mut p.body, &parts, to);
            self.props.push(p);
            self.came(by, s, x, y);
        }
        self.sim.pose = parts;
        self.trap_sags(i);
    }
    /// It is dead, if too little is left.
    fn trap_sags(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let Some(f) = figure(t).filter(|f| t.state != DEAD && self.prop(i).is_some_and(|p| !works(*f, &p.body))) else { return };
        self.trap_dies(i, f);
    }
    fn trap_dies(&mut self, i: usize, f: Figure) {
        let t = &mut self.floor.things[i];
        let (x, y) = (t.x, t.y);
        (t.t, t.on) = (out(t), t.kind == ThingKind::Flag);
        t.state = DEAD;
        self.sim.dirty = true;
        self.emit(Ev::TrapBreaks, x, y, f as usize as f32);
    }
    /// Whoever makes a dead one whole has a trap again.
    fn trap_mended(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let wired = t.kind == ThingKind::Dart && t.n > 0;
        if wired || !figure(t).is_some_and(|f| self.prop(i).is_some_and(|p| works(f, &p.body))) { return; }
        let t = &mut self.floor.things[i];
        (t.state, t.t) = (if t.kind == ThingKind::Flag { 2 } else { 0 }, 0.);
        self.sim.dirty = true;
    }
    /// The wire comes out of a dart plate, and that is the end of it. Says whether there was any.
    pub(crate) fn unwire(&mut self, i: usize) -> bool {
        if !spare(&self.floor.things[i]) { return false; }
        self.floor.things[i].n = 1;
        if self.floor.things[i].state != DEAD { self.trap_dies(i, Figure::DartPlate); }
        true
    }
}
