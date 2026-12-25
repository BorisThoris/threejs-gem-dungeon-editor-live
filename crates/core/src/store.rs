//! What is held back. Behind a gate in a wall there is more of a stuff than belongs in a room, and it weeps, so that anyone
//! can see what it is. Its wheel winds it up for as long as somebody stands there and turns, and a catch holds it where it is; let go, it
//! falls shut. A lever holds it up by a chain (`machines`) for as long as that is whole. What is behind it comes at the rate the gate is up,
//! and goes where the floor goes (`flow`). Broken, by hand, by blast or, if it is wood, by fire, it is open for good. The gate is a thing on a
//! wall that stays a wall, so nothing that is let out ever opens a way or closes one for good.
//!
//! Of a gate: `t` is how far it is up, `v` the tooth that its catch is in, `state` as below, and `on` whether it is up at all.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::state::*;
use crate::traps::DEAD;
use crate::tuning::DT;
use crate::tuning::store::*;
use gem_matter::{Figure, Stuff, bank::sears};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Store { /// The gate, among the floor's things.
    pub gate: usize, pub stuff: Stuff, /// In full cells.
    pub left: f32, /// When it comes, once the gate is open.
    pub from: Option<f32> }
crate::pack::pack!(Store { gate, stuff, left, from });

/// `state` of a gate while somebody winds it up. `traps::DEAD` is 3: broken.
const WINDS: u8 = 1;

/// What is behind a gate: `n` says, as an index into the stuffs.
pub fn behind(t: &Thing) -> Option<Stuff> { (t.kind == ThingKind::Sluice).then(|| Stuff::ALL.get(t.n as usize).copied().unwrap_or(Stuff::Water)) }
fn holds(s: Stuff) -> f32 { if sears(s) { HOLDS_SLAG } else { HOLDS } }

impl World {
    /// Every gate is down at first, whatever number it was drawn with.
    pub(crate) fn stores_fill(&mut self) {
        for t in self.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Sluice) { t.v = 0; }
        self.stores = self.floor.things.iter().filter(|t| !t.gone).filter_map(|t| behind(t).map(|stuff| Store { gate: t.id, stuff, left: holds(stuff), from: None })).collect();
    }
    /// What the wheel offers.
    pub(crate) fn store_line(&self, t: &Thing) -> Option<(String, bool)> {
        let s = behind(t).filter(|_| t.state != DEAD && self.has_arm(t.id))?;
        Some((if t.state == WINDS { "Leave the wheel at that" } else if t.v > 0 { "Let the gate fall shut" } else if sears(s) { "Turn the wheel. It is hot to the hand" } else { "Turn the wheel. It is wet behind there" }.into(), true))
    }
    pub(crate) fn wheel_used(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        let (x, y) = (t.x, t.y);
        if t.state == WINDS { t.state = 0; return; }
        if t.v > 0 { t.v = 0; return self.emit(Ev::BowDraws, x, y, 4.); }
        t.state = WINDS;
        self.emit(Ev::BowDraws, x, y, 4.);
        self.gate_lets(i);
    }
    /// How far it is up: a hand winds it, a chain holds it, its catch keeps it where it is, and by itself it goes down.
    pub(crate) fn gate_step(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y, was) = (t.x, t.y, t.t);
        if t.state == DEAD || t.state == 0 && t.v == 0 && was == 0. && self.lever_pulls(i).is_none() { return; }
        if self.sim.beat.wrapping_add(i as u32).is_multiple_of(crate::tuning::machines::LOOKS) && !self.has_arm(i) { let t = &mut self.floor.things[i]; (t.state, t.v) = (0, 0); }
        if self.floor.things[i].state == WINDS {
            let near = (self.player.x - x).hypotenuse(self.player.y - y) < AT_WHEEL;
            let t = &mut self.floor.things[i];
            if near { t.t = (was + DT / WOUND_IN).smaller(1.); t.v = t.v.larger((t.t * TEETH) as u8); }
            if !near || t.t >= 1. { t.state = 0; }
        } else {
            let to = if self.lever_pulls(i).is_some() { 1. } else { self.floor.things[i].v as f32 / TEETH };
            self.floor.things[i].t = if was < to { (was + DT / LIFTED_IN).smaller(to) } else { (was - DT / FALLS_IN).larger(to) };
        }
        let t = &mut self.floor.things[i];
        let now = t.t;
        t.on = now > 0. || t.state == WINDS;
        if was == 0. && now > 0. { self.gate_lets(i); }
        if was > 0. && now == 0. { self.emit(Ev::PanMoves, x, y, 0.); self.noise(x, y, HEARD, true); }
    }
    /// The gate is open and stays so: broken, or wound all the way up.
    pub(crate) fn store_opens(&mut self, i: usize, broken: bool) {
        let t = &mut self.floor.things[i];
        if t.state == DEAD { return; }
        (t.on, t.t, t.v, t.state) = (true, 1., TEETH as u8, if broken { DEAD } else { 0 });
        let (x, y) = (t.x, t.y);
        if broken {
            self.props.retain(|p| p.thing != i);
            self.flies_off(Stuff::Wood, crate::flakes::colour(Stuff::Wood), 200, (x, y, 0.6), None, 2.4, 1.4);
            self.events.push(Event { kind: Ev::Smash, x, y, cells: Figure::Sluice as u64 + 1, ..Default::default() });
        }
        self.gate_lets(i);
    }
    /// The first time that it is up at all, however that came about. It says so before anything comes.
    fn gate_lets(&mut self, i: usize) {
        self.floor.things[i].on = true;
        let Some(k) = self.stores.iter().position(|s| s.gate == i && s.from.is_none()) else { return };
        let s = self.stores[k].stuff;
        self.stores[k].from = Some(self.time + COMES);
        let (x, y, room) = { let t = &self.floor.things[i]; (t.x, t.y, t.room) };
        self.emit(Ev::Flood, x, y, s as usize as f32);
        self.noise(x, y, HEARD, true);
        self.flow_frees(room);
        if self.news(x, y) { self.say(if sears(s) { "It is coming, and it is white hot. Get off the low ground." } else { "The wall shudders. It is coming, and it will find the low ground." }); }
    }
    pub(crate) fn stores_step(&mut self) {
        for k in 0..self.stores.len() {
            let s = self.stores[k];
            if self.floor.things.get(s.gate).is_none_or(|t| t.kind != ThingKind::Sluice) { continue; }
            // Burnt away, it is as open as it can be. The frame is stone, and stays.
            if self.floor.things[s.gate].gone { self.floor.things[s.gate].gone = false; self.store_opens(s.gate, true); continue; }
            if s.left <= 0. { continue; }
            let (x, y, up, room) = { let t = &self.floor.things[s.gate]; let o = t.out(); (t.x + o.0 * 0.3, t.y + o.1 * 0.3, t.t, t.room) };
            let beat = self.sim.beat.wrapping_add(s.gate as u32);
            let Some(from) = s.from.filter(|_| up > 0.) else {
                // It weeps, for whoever is there to see it.
                if beat.is_multiple_of(WEEPS) && !sears(s.stuff) && self.floor.rooms[room].visited && self.pools.on(x as i32, y as i32, |o| o == s.stuff) < WEPT { self.pour(s.stuff, x, y, crate::tuning::wet::DROP); }
                continue;
            };
            if self.time < from || !beat.is_multiple_of(LETS) { continue; }
            let much = (RUNS * up * LETS as f32 * DT).smaller(s.left);
            // What there is no room for stays where it is until there is.
            let left = self.flow_lay(s.stuff, x, y, much, f32::MAX);
            self.pools.run.came(s.stuff, much - left);
            self.stores[k].left -= much - left;
        }
    }
}
