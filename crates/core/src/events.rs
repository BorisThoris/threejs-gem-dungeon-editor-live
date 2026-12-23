//! Things that get out of hand. Nothing here makes them happen: fires go through doors, water finds the low ground and roofs
//! come down by the rules those have. This notices when one of them is no longer the business of one room, says so to whoever
//! can still do something about it, and wakes who would not sleep through it.

use crate::state::*;
use crate::tuning::events::*;

/// Rooms that burn, and rooms under water, as they were when last looked at.
#[derive(Clone, Default)]
pub struct Rife { burns: Vec<usize>, /// Rooms under what has been let out. `None` until something is: what lay there before that is no flood.
    wet: Option<Vec<usize>>, /// Doors that have been alight.
    doors: Vec<usize>, lit: usize, said: f32 }
crate::pack::pack!(Rife { burns, wet, doors, lit, said });

impl Rife { pub(crate) fn sane(&self, rooms: usize, doors: usize) -> bool { self.burns.iter().chain(self.wet.iter().flatten()).all(|r| *r < rooms) && self.doors.iter().all(|d| *d < doors) } }
impl World {
    pub(crate) fn events_step(&mut self) {
        if !self.sim.beat.is_multiple_of(LOOKS) || self.sim.lab && self.fires.is_empty() && self.stores.is_empty() { return; }
        let rooms = self.floor.rooms.len();
        let (mut fires, mut wet) = (vec![0u32; rooms], vec![0f32; rooms]);
        for f in self.fires.iter().filter(|f| f.heat > 0.35) { if let Ok(r) = usize::try_from(self.floor.room_of(f.x as f32 + 0.5, f.y as f32 + 0.5)) { fires[r] += 1; } }
        let out = self.stores.iter().any(|s| s.from.is_some());
        if out { for c in self.pools.cells.iter().filter(|c| self.stores.iter().any(|s| s.from.is_some() && s.stuff == c.stuff)) { let (x, y) = self.pools.spot(c.at); if let Ok(r) = usize::try_from(self.floor.room_of(x, y)) { wet[r] += c.deep; } } }
        let burns: Vec<usize> = (0..rooms).filter(|r| fires[*r] >= BLAZE || fires[*r] > 0 && self.sim.rife.burns.contains(r)).collect();
        let floods: Vec<usize> = (0..rooms).filter(|r| wet[*r] > FLOODED).collect();
        // A door stops nothing for long once it burns.
        for f in self.fires.iter().filter(|f| f.heat > 0.35) {
            let d = self.floor.door_at[self.floor.idx(f.x as f32 + 0.5, f.y as f32 + 0.5)];
            if let Ok(d) = usize::try_from(d) && !self.sim.rife.doors.contains(&d) { self.sim.rife.doors.push(d); }
        }
        let alight = self.sim.rife.doors.len() > self.sim.rife.lit;
        self.sim.rife.lit = self.sim.rife.doors.len();
        // From one room into the next, and not two fires that have nothing to do with each other.
        let near = |r: usize| self.sim.rife.doors.iter().any(|d| self.floor.doors[*d].room == r);
        let spread = burns.iter().find(|r| !self.sim.rife.burns.contains(r) && near(**r) && !self.sim.rife.burns.is_empty() && self.fires.iter().any(|f| { let at = (f.x as f32 + 0.5, f.y as f32 + 0.5); self.floor.room_of(at.0, at.1) == **r as i32 && self.news(at.0, at.1) })).copied();
        for r in &burns { if !self.sim.rife.burns.contains(r) && let Some(f) = self.fires.iter().find(|f| self.floor.room_of(f.x as f32 + 0.5, f.y as f32 + 0.5) == *r as i32) { let (x, y) = (f.x as f32 + 0.5, f.y as f32 + 0.5); self.noise(x, y, WAKES, false); } }
        if let Some(r) = spread.filter(|_| self.time > self.sim.rife.said) { self.sim.rife.said = self.time + AGAIN; let room = &self.floor.rooms[r]; let line = format!("The fire is through to {}.", room.name.replacen("The ", "the ", 1)); self.say(line); }
        if alight && self.time > self.sim.rife.said && let Some(d) = self.sim.rife.doors.last().map(|d| self.floor.doors[*d].center()) && self.news(d.0, d.1) { self.sim.rife.said = self.time + AGAIN; self.say("The door is alight. It will not hold the fire for long."); }
        if let Some(r) = floods.iter().find(|r| self.sim.rife.wet.as_ref().is_some_and(|w| !w.contains(r)) && self.stores.iter().all(|s| self.floor.things.get(s.gate).is_none_or(|t| t.room != **r))
            && self.pools.cells.iter().any(|c| { let at = self.pools.spot(c.at); self.floor.room_of(at.0, at.1) == **r as i32 && self.news(at.0, at.1) && self.stores.iter().any(|s| s.from.is_some() && s.stuff == c.stuff) })).filter(|_| self.time > self.sim.rife.said) { self.sim.rife.said = self.time + AGAIN; let what = self.pools.cells.iter().find(|c| { let at = self.pools.spot(c.at); self.floor.room_of(at.0, at.1) == *r as i32 && self.stores.iter().any(|s| s.from.is_some() && s.stuff == c.stuff) }).map_or("water", |c| c.stuff.row().name);
            let line = format!("The {what} has got as far as {}.", self.floor.rooms[*r].name.replacen("The ", "the ", 1)); self.say(line); }
        (self.sim.rife.burns, self.sim.rife.wet) = (burns, out.then_some(floods));
    }
}
