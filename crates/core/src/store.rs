//! What is held back. Behind a gate in a wall there is more of a stuff than belongs in a room, and it weeps, so that anyone
//! can see what it is. The wheel opens it, and so does breaking it, by hand, by blast or, if it is wood, by fire. Then all of
//! it comes, at the rate the gate lets it, and goes where the floor goes (`flow`): it is never shut again. The gate is a thing
//! on a wall that stays a wall, so nothing that is let out ever opens a way or closes one for good.

use gem_matter::same::Alike;
use crate::map::*;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::store::*;
use gem_matter::{Figure, Stuff, bank::sears};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Store { /// The gate, among the floor's things.
    pub gate: usize, pub stuff: Stuff, /// In full cells.
    pub left: f32, /// When it comes, once the gate is open.
    pub from: Option<f32> }
crate::pack::pack!(Store { gate, stuff, left, from });

/// What is behind a gate: `n` says, as an index into the stuffs.
pub fn behind(t: &Thing) -> Option<Stuff> { (t.kind == ThingKind::Sluice).then(|| Stuff::ALL.get(t.n as usize).copied().unwrap_or(Stuff::Water)) }
fn holds(s: Stuff) -> f32 { if sears(s) { HOLDS_SLAG } else { HOLDS } }

impl World {
    pub(crate) fn stores_fill(&mut self) { self.stores = self.floor.things.iter().filter(|t| !t.gone).filter_map(|t| behind(t).map(|stuff| Store { gate: t.id, stuff, left: holds(stuff), from: None })).collect(); }
    /// What the wheel offers.
    pub(crate) fn store_line(&self, t: &Thing) -> Option<(String, bool)> {
        let s = behind(t).filter(|_| !t.on)?;
        Some((if sears(s) { "Open the tap. It is hot to the hand".into() } else { "Turn the wheel. It is wet behind there".into() }, true))
    }
    /// The gate is open, however that came about. It says so first.
    pub(crate) fn store_opens(&mut self, i: usize, broken: bool) {
        let Some(k) = self.stores.iter().position(|s| s.gate == i && s.from.is_none()) else { return };
        let s = self.stores[k].stuff;
        self.stores[k].from = Some(self.time + COMES);
        self.floor.things[i].on = true;
        self.props.retain(|p| p.thing != i);
        let (x, y, room) = { let t = &self.floor.things[i]; (t.x, t.y, t.room) };
        if broken { self.flies_off(Stuff::Wood, crate::flakes::colour(Stuff::Wood), 200, (x, y, 0.6), None, 2.4, 1.4); self.events.push(Event { kind: Ev::Smash, x, y, cells: Figure::Sluice as u64 + 1, ..Default::default() }); }
        self.emit(Ev::Flood, x, y, s as usize as f32);
        self.noise(x, y, HEARD, true);
        self.flow_frees(room);
        if self.news(x, y) { self.say(if sears(s) { "It is coming, and it is white hot. Get off the low ground." } else { "The wall shudders. All of it is coming, and it will find the low ground." }); }
    }
    pub(crate) fn stores_step(&mut self) {
        for k in 0..self.stores.len() {
            let s = self.stores[k];
            if s.left <= 0. || self.floor.things.get(s.gate).is_none_or(|t| t.kind != ThingKind::Sluice) { continue; }
            let (x, y, on, gone, room) = { let t = &self.floor.things[s.gate]; let o = t.out(); (t.x + o.0 * 0.3, t.y + o.1 * 0.3, t.on, t.gone, t.room) };
            // Burnt away, it is as open as it can be. The frame is stone, and stays.
            if gone || on && s.from.is_none() { self.floor.things[s.gate].gone = false; self.store_opens(s.gate, gone); continue; }
            let beat = self.sim.beat.wrapping_add(s.gate as u32);
            let Some(from) = s.from else {
                // It weeps, for whoever is there to see it.
                if beat.is_multiple_of(WEEPS) && !sears(s.stuff) && self.floor.rooms[room].visited && self.pools.on(x as i32, y as i32, |o| o == s.stuff) < WEPT { self.pour(s.stuff, x, y, crate::tuning::wet::DROP); }
                continue;
            };
            if self.time < from || !beat.is_multiple_of(LETS) { continue; }
            let much = (RUNS * LETS as f32 * DT).smaller(s.left);
            // What there is no room for stays where it is until there is.
            let left = self.flow_lay(s.stuff, x, y, much, f32::MAX);
            self.pools.run.came(s.stuff, much - left);
            self.stores[k].left -= much - left;
        }
    }
}
