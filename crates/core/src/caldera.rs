//! Slag behind rock, and vents that breathe for it. The room has one pressure. It rises all the time, and each vent in its turn
//! lets some of it out: the harder it presses the more goes, so with all of them open it settles well short of what the rock can
//! bear. Whatever stops a vent up, or a few good blows on the rock, tips that over. Then the rock goes, the slag behind it runs
//! out over `reach` and goes hard there, and nothing in the room breathes any more.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::craft::Edge;
use crate::ether::{Cut, Mind};
use crate::gear::turns;
use crate::map::*;
use crate::nav;
use crate::state::*;
use crate::tuning::caldera::*;
use crate::tuning::craft::EDGE_TAKES;
use crate::tuning::{DT, PLAYER_R};
use std::f32::consts::PI;
use gem_matter::{Meet, Stuff, meet};

#[derive(Clone, Default)]
pub struct Rock {
    /// Which room it is, and what stands there, by place in `floor.things`.
    pub room: Option<usize>, pub bulge: usize, pub vents: Vec<usize>,
    /// 0 to 1: what the rock can bear.
    pub press: f32,
    /// Whose turn it is to breathe, and how long it has been.
    turn: usize, clock: f32,
    /// When it goes, once that is settled.
    due: Option<f32>,
    /// It has gone. Slag that is still to come, in full cells; and all of it is hard.
    pub open: bool, left: f32, cold: bool,
    /// Cells of its slag that water has set, and the glass that made.
    set: u32, glass: u32,
}
crate::pack::pack!(Rock { room, bulge, vents, press, turn, clock, due, open, left, cold, set, glass });
impl Rock {
    pub(crate) fn sane(&self, f: &Floor) -> bool {
        let Some(room) = self.room else { return self.vents.is_empty() };
        let here = |i, kind| f.things.get(i).is_some_and(|t: &Thing| t.kind == kind && t.room == room);
        room < f.rooms.len() && here(self.bulge, ThingKind::Bulge) && self.turn < self.vents.len()
            && self.vents.len() == VENTS && self.vents.iter().all(|&i| here(i, ThingKind::Vent))
            && (0. ..=2.).contains(&self.press) && (0. ..=RESTS + WARNS + BLOWS).contains(&self.clock)
            && self.due.is_none_or(f32::is_finite) && (0. ..=RUNS * f.things[self.bulge].n as f32).contains(&self.left)
            && (self.glass as usize) <= GLASS_AT.len()
    }
    pub(crate) fn told(&self) -> [f32; 9] {
        [self.press, self.turn as f32, self.clock, self.due.unwrap_or(-1.), self.open as u8 as f32, self.left, self.cold as u8 as f32, self.set as f32, self.glass as f32]
    }
}

/// Every tile that the slag behind a bulge at `at`, which looks out along `d`, may get to when it runs `long` tiles.
pub fn reach(at: (i32, i32), d: (i32, i32), long: i32) -> impl Iterator<Item = (i32, i32)> {
    (0..=long).flat_map(move |out| (-1..=1).map(move |side| (at.0 + d.0 * out + d.1 * side, at.1 + d.1 * out + d.0 * side)))
}
/// The same for one that stands there.
pub fn reach_of(t: &Thing) -> impl Iterator<Item = (i32, i32)> { let o = t.out(); reach((t.x as i32, t.y as i32), (o.0 as i32, o.1 as i32), t.n) }

pub(crate) fn lay(w: &mut World) {
    let Some(room) = w.floor.made.iter().find(|m| m.what == crate::made::Made::Caldera).map(|m| m.room) else { return };
    let all = |k: ThingKind| w.floor.things.iter().enumerate().filter(move |(_, t)| t.room == room && t.kind == k && !t.gone).map(|t| t.0);
    let Some(bulge) = all(ThingKind::Bulge).next() else { return };
    w.caldera = Rock { room: Some(room), bulge, vents: all(ThingKind::Vent).collect(), press: BEGINS, ..Rock::default() };
    // It has run here before, and worn itself a bed: whichever way the floor goes beside that, it stays in it.
    let f = &w.floor;
    let bed: Vec<usize> = reach_of(&f.things[w.caldera.bulge]).map(|p| (p.1 * f.w + p.0) as usize).filter(|i| f.room_at[*i] == room as i16).collect();
    w.pools.run.still.extend(bed);
    w.pools.run.still.sort_unstable();
    w.pools.run.still.dedup();
}
pub(crate) fn step(w: &mut World) {
    let Some(room) = w.caldera.room else { return };
    if w.caldera.glass > 0 { w.each(|w| w.caldera_picks()); }
    if w.caldera.open { return w.caldera_runs(); }
    let t = &w.floor.things[w.caldera.bulge];
    let gone = t.gone;
    if !gone && (!w.floor.rooms[room].visited || !w.everybody().any(|(_, p)| p.stands() && (p.room == room as i32 || (t.x - p.x).hypotenuse(t.y - p.y) <= HEARD))) { return; }
    w.caldera_breathes();
    w.caldera_holds(gone);
}
pub(crate) fn struck(w: &mut World, i: usize, damage: i32, _: f32) { let r = &mut w.caldera; if r.room.is_some() && i == r.bulge { r.press = (r.press + STRAINS * damage as f32).smaller(2.); } }
pub(crate) fn air(w: &World, x: f32, y: f32) -> f32 {
    let r = &w.caldera;
    if r.room.is_none() || r.open { return 0.; }
    let t = &w.floor.things[r.bulge];
    WARMS * r.press * (1. - (t.x - x).hypotenuse(t.y - y) / WARMS_FAR).larger(0.)
}

impl World {
    // ------------------------------------------------------------ the vents
    fn caldera_breathes(&mut self) {
        let mut r = std::mem::take(&mut self.caldera);
        if self.sim.beat.is_multiple_of(LOOKS) { for &i in &r.vents { self.caldera_looks(i, r.bulge); } }
        let shut = |w: &World, i: usize| w.floor.things[i].state == 3;
        let stopped = r.vents.iter().filter(|i| shut(self, **i)).count();
        for &i in &r.vents { if shut(self, i) { self.floor.things[i].t += DT; } }
        r.press = (r.press + RISES * (1. + CHOKES * stopped as f32) * DT).smaller(2.);
        if stopped < r.vents.len() {
            // One at a time, always in the same order, and always as long.
            while shut(self, r.vents[r.turn]) { (r.turn, r.clock) = ((r.turn + 1) % r.vents.len(), 0.); }
            let i = r.vents[r.turn];
            r.clock += DT;
            let (x, y, state) = { let t = &self.floor.things[i]; (t.x, t.y, t.state) };
            let hard = r.press > HARD;
            let now = if r.clock < RESTS { 0 } else if r.clock < RESTS + WARNS { 1 } else { 2 };
            if now != state {
                self.floor.things[i].state = now;
                if now == 1 { self.emit(Ev::Rumble, x, y, WARNS); }
                if now == 2 { r.press *= 1. - LETS; self.emit(Ev::Jet, x, y, 0.); self.caldera_lifts(x, y); }
            }
            if now == 2 {
                self.caldera_blows(x, y, if hard { WIDER } else { WIDE }, (r.clock - RESTS - WARNS) % BITES < DT);
                if r.clock > RESTS + WARNS + BLOWS { self.floor.things[i].state = 0; (r.turn, r.clock) = ((r.turn + 1) % r.vents.len(), 0.); }
            }
        }
        self.caldera = r;
    }
    /// Whoever stands on a vent that blows is thrown off it, and `bites`: scalded. Iron is no help against steam.
    fn caldera_blows(&mut self, x: f32, y: f32, r: f32, bites: bool) {
        let on = |bx: f32, by: f32| (bx - x).abs() < r && (by - y).abs() < r;
        // Straight off it; or, from the very middle, back where they came from. Not against whatever stands beside it.
        let clear: Vec<bool> = (0..8).map(|k| { let a = k as f32 * PI / 4.; self.floor.flags[self.floor.idx(x + a.cosine().round(), y + a.sine().round())] & SOLID == 0 }).collect();
        let off = |bx: f32, by: f32, face: f32| {
            let a = if (bx - x).hypotenuse(by - y) > 0.08 { (by - y).arctangent2(bx - x) } else { face + PI };
            [0., 1., -1., 2., -2., 3., -3., 4.].into_iter().map(|k| a + k * PI / 4.).find(|a| clear[(a / (PI / 4.)).round().rem_euclid(8.) as usize]).unwrap_or(a)
        };
        self.each(|w| {
            let p = &w.player;
            if !on(p.x, p.y) { return; }
            let a = off(p.x, p.y, p.face);
            w.sear("a vent, and standing on it", x, y);
            let p = &mut w.player;
            (p.x, p.y, _) = nav::slide(&w.floor, p.x, p.y, a.cosine() * THROWS * DT, a.sine() * THROWS * DT, PLAYER_R, &w.sim.walk);
        });
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.fightable() && m.h < 1. && on(m.x, m.y)) {
            let a = off(m.x, m.y, m.face);
            if bites { self.wound(m, 1, a, 0., Cut::None); }
            if m.mode != Mode::Dead { self.mob_slides(m, a.cosine() * THROWS * DT, a.sine() * THROWS * DT, 0.3, false); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// What is light and lies on it goes up.
    fn caldera_lifts(&mut self, x: f32, y: f32) {
        for k in 0..self.grains.len() {
            let g = &self.grains[k];
            if g.mind != Mind::Lie || turns(g.stuff) || (g.x - x).hypotenuse(g.y - y) > WIDE { continue; }
            self.lift(k);
            let (g, u) = (&mut self.grains[k], k as f32 * 2.4);
            (g.mind, g.t, g.vx, g.vy, g.vh) = (Mind::Fly, 0., u.cosine(), u.sine(), LIFTS + u.sine());
        }
    }
    /// Is anything in the way of this one now? Whatever sets slag sets what is in its throat; and what is too heavy to be blown
    /// off it holds it shut: furniture, plates, enough of anything as hard as iron.
    fn caldera_looks(&mut self, i: usize, bulge: usize) {
        let (x, y, was) = { let t = &self.floor.things[i]; (t.x, t.y, t.state) };
        let (tx, ty) = (x as i32, y as i32);
        let sets = |s: Stuff| matches!(meet(Stuff::Slag, s), Some((Meet::Set(_), true)));
        if self.pools.on(tx, ty, sets) > SOAKS {
            let by = self.pools.at(x, y).map_or(Stuff::Water, |p| p.0);
            self.pools.drain(tx, ty, f32::MAX, sets);
            for k in 0..9 { let at = self.pools.cell(x + (k % 3 - 1) as f32 * 0.25, y + (k / 3 - 1) as f32 * 0.25); self.pools.lay(at, Stuff::Clinker, CRUST, Stuff::Clinker.row().warmth.comes); }
            self.came(Stuff::Slag, if sets(by) { by } else { Stuff::Water }, x, y);
            self.steam(x, y);
        }
        let here = |bx: f32, by: f32| (bx as i32, by as i32) == (tx, ty);
        let shut = self.pools.on(tx, ty, |s| s == Stuff::Clinker) > PLUGS
            || self.floor.things.iter().any(|t| t.solid && !t.gone && here(t.x, t.y))
            || self.lost.iter().any(|l| l.rests && here(l.at.0, l.at.1) && l.body.left > HOLDS)
            || self.grains.iter().filter(|g| g.mind == Mind::Lie && here(g.x, g.y) && turns(g.stuff)).count() > HOLDS as usize;
        if shut == (was == 3) { return; }
        let t = &mut self.floor.things[i];
        (t.state, t.t) = (if shut { 3 } else { 0 }, 0.);
        if !shut { return; }
        let (bx, by) = { let b = &self.floor.things[bulge]; (b.x, b.y) };
        self.emit(Ev::Rumble, bx, by, 0.);
        self.say("The vent is stopped. What came out of it has to go somewhere.");
    }

    // ------------------------------------------------------------ the rock
    /// It swells, and then it goes. `gone`: it has been broken, and what was behind it is on its way.
    fn caldera_holds(&mut self, gone: bool) {
        let time = self.time;
        let r = &mut self.caldera;
        let (i, press) = (r.bulge, r.press);
        let (x, y) = { let t = &mut self.floor.things[i]; t.state = if r.due.is_some() { 3 } else { ((press * 4.) as u8).min(3) }; (t.x, t.y) };
        match r.due {
            None if gone || press >= 1. => {
                let warns = if gone { SUDDEN } else { GIVES };
                r.due = Some(time + warns);
                self.emit(Ev::Rumble, x, y, warns);
                self.say(if gone { "Something moves behind the broken rock." } else { "The rock is going. Get out from in front of it." });
            }
            Some(at) if time >= at => { self.smash(i); self.caldera_opens(i); }
            _ => {}
        }
    }
    fn caldera_opens(&mut self, i: usize) {
        let (x, y, o, long) = { let t = &self.floor.things[i]; (t.x, t.y, t.out(), t.n) };
        for v in self.caldera.vents.clone() { let t = &mut self.floor.things[v]; (t.state, t.on) = (0, false); }
        let r = &mut self.caldera;
        (r.open, r.press, r.left) = (true, 0., RUNS * long as f32);
        self.emit(Ev::Breach, x + o.0 * 0.4, y + o.1 * 0.4, long as f32);
        self.noise(x, y, crate::tuning::building::FALL_HEARD, false);
        self.rain(x + o.0 * 0.5, y + o.1 * 0.5, 0.7, 1.4, CRUMBS);
        self.say("The rock is open, and the floor has stopped breathing.");
    }
    /// What was behind it comes, further out as it goes on, and goes hard where it stops.
    fn caldera_runs(&mut self) {
        if self.caldera.cold || !self.sim.beat.is_multiple_of(FLOWS_EVERY) { return; }
        let (i, left) = (self.caldera.bulge, self.caldera.left);
        let (x, y, o, long) = { let t = &self.floor.things[i]; (t.x, t.y, t.out(), t.n as f32) };
        if left > 0. {
            let (all, k) = (RUNS * long, 1. + (1. - left / (RUNS * long)) * (long - 1.7));
            let n = (all / RUNS_FOR * DT * FLOWS_EVERY as f32).smaller(left);
            // In three streams. Where there is no more room it does not go looking for any: it stays within `reach`.
            let side = [0., STREAMS, -STREAMS][(left / n) as usize % 3];
            let (px, py) = (x + o.0 * k + o.1 * side, y + o.1 * k + o.0 * side);
            if self.floor.room_of(px, py) == self.floor.things[i].room as i32 && self.pools.on(px as i32, py as i32, |_| true) < FULL {
                self.pour(Stuff::Slag, px, py, n);
            }
            self.caldera.left = left - n;
            return;
        }
        let room = self.floor.things[i].room as i32;
        let slag: Vec<(u32, f32)> = self.pools.cells.iter().filter(|c| c.stuff == Stuff::Slag).filter(|c| { let p = self.pools.spot(c.at); self.floor.room_of(p.0, p.1) == room }).map(|c| (c.at, c.deep)).collect();
        self.caldera.cold = slag.is_empty();
        for (at, deep) in slag { if deep < SETS { self.pools.lay(at, Stuff::Clinker, deep.larger(CRUST), Stuff::Clinker.row().warmth.comes); } }
    }

    // ------------------------------------------------------------ water on it
    /// Slag has met something wet in a cell, which is empty now. From `World::set_hard`.
    pub(crate) fn caldera_sets(&mut self, at: u32) {
        let (x, y) = self.pools.spot(at);
        let r = &mut self.caldera;
        if r.room.is_none_or(|k| k as i32 != self.floor.room_of(x, y)) { return; }
        r.set += 1;
        let made = r.set >= GLASS_AT[r.glass as usize % GLASS_AT.len()] && (r.glass as usize) < GLASS_AT.len();
        r.glass += made as u32;
        let (room, bulge) = (r.room, r.bulge);
        // What it wept out of is under a crust as well.
        for m in self.floor.made.iter_mut().filter(|m| Some(m.room) == room) { for l in m.lies.iter_mut().filter(|l| l.from == Some(bulge)) { l.from = None; } }
        if made { self.floor.add_thing(ThingKind::Shard, x, y, room.unwrap_or(0)); }
    }

    // ------------------------------------------------------------ and what that leaves
    /// Fireglass is walked over, and is so much of an edge. A blade with nothing on it has it at once; else it is kept.
    fn caldera_picks(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        let Some(i) = self.floor.things.iter().position(|t| t.kind == ThingKind::Shard && !t.gone && (t.x - px).hypotenuse(t.y - py) < PICKS) else { return };
        let p = &mut self.player;
        if p.craft.store.room(Stuff::Fireglass) < EDGE_TAKES { return; }
        p.craft.store.add(Stuff::Fireglass, EDGE_TAKES);
        self.floor.things[i].gone = true;
        let w = p.weapon;
        let bare = w.info().balls == 0 && p.gear.bound.edges[w as usize].is_none() && p.craft.store.spend(Stuff::Fireglass, EDGE_TAKES);
        if bare { p.gear.bound.edges[w as usize] = Some(Edge { stuff: Stuff::Fireglass, left: EDGE_TAKES }); }
        self.events.push(Event { kind: Ev::Bound, x: px, y: py, h: 1., n: Stuff::Fireglass as usize as f32, ..Default::default() });
        self.say(if bare { "Fireglass, along the edge. It goes deeper than iron, and will not do so for long." } else { "Fireglass, enough for an edge." });
    }
}
