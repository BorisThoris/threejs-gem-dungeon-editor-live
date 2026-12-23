//! The ways between the place above and what is under it. Each comes out somewhere of its own, so which one somebody takes is a
//! choice of how to begin; and a stair one came down by is there to be gone up again.
//!
//! Only a run that began above has an above to go back to (`Ways::above`): in any other there are no stairs up, and every floor is
//! what its seed always made of it.

use crate::land::{self, START, Spot, WAYS};
use crate::map::*;
use crate::state::*;
use crate::data::Delver;

/// Added to `Thing::n` of a stair that goes up; the rest of it is which of `land::WAYS` it comes out at.
pub const UP: i32 = 8;
/// How deep each way down leads: through the gate, by the cave, and down the shaft under the old cellar.
pub const DEEP: [u32; 3] = [1, 1, 2];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ways {
    /// There is an above.
    pub above: bool,
    /// The way last gone by, up or down; and how often somebody went down.
    pub by: u8, pub dives: u32,
    /// By bits: the cracked wall, the crates and the statue are out of the way, and stay out of it.
    pub open: u8,
}
impl Ways {
    pub(crate) fn to_text(self) -> String { if self.above { format!(" ways={},{},{}", self.by, self.dives, self.open) } else { String::new() } }
    pub(crate) fn from_text(s: Option<&str>) -> Ways {
        let v: Vec<u32> = s.unwrap_or("").split(',').filter_map(|n| n.parse().ok()).collect();
        match v[..] { [by, dives, open] if (by as usize) < WAYS.len() => Ways { above: true, by: by as u8, dives, open: open as u8 & 7 }, _ => Ways::default() }
    }
}

/// The tiles that shut each way out of the yard.
fn shut() -> [[(i32, i32); 2]; 3] { let t = |p: (f32, f32)| (p.0 as i32, p.1 as i32); [land::CRACKED, land::STACKED.map(t), [t(land::STATUE); 2]] }

impl Floor {
    /// A bare stretch of wall on the north side of a room, and the place in front of it: as far from the start as the room allows
    /// if `far`, else as near.
    fn bare_wall(&self, room: usize, far: bool) -> Option<(f32, f32)> {
        let from = self.steps(self.start);
        let clear = |x: i32, y: i32| { let i = (y * self.w + x) as usize; self.room_at[i] == room as i16 && self.tiles[i] == Tile::Floor && self.flags[i] & SOLID == 0 };
        let r = &self.rooms[room];
        let mut best: Option<(i32, f32, f32)> = None;
        for y in r.y.max(1)..r.y + r.h - 1 { for x in r.x.max(2)..(r.x + r.w).min(self.w - 2) {
            let walled = (-1..=1).all(|d| self.tiles[((y - 1) * self.w + x + d) as usize] == Tile::Wall && clear(x + d, y));
            if !walled || !clear(x, y + 1) { continue; }
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            if self.things.iter().any(|t| !t.gone && (t.x - cx).hypot(t.y - cy) < 1.7) { continue; }
            if self.doors.iter().any(|d| d.tiles().iter().any(|t| (t.0 as f32 + 0.5 - cx).hypot(t.1 as f32 + 0.5 - cy) < 2.6)) { continue; }
            let d = from[(y * self.w + x) as usize];
            if d == u16::MAX { continue; }
            let d = if far { -(d as i32) } else { d as i32 };
            if best.is_none_or(|b| d < b.0) { best = Some((d, cx, y as f32)); }
        } }
        best.map(|b| (b.1, b.2))
    }
    /// The room somebody comes into who did not come by the front: an ordinary one, well away from the start and from whatever
    /// waits on this floor, with a wall to come out of.
    fn back_room(&self) -> Option<(f32, f32, usize)> {
        let from = self.steps(self.start);
        let near = |x: f32, y: f32| self.spawns.iter().map(|s| (s.x - x).hypot(s.y - y)).fold(f32::MAX, f32::min);
        let warden = self.spawns.iter().find(|s| s.kind == MobKind::Warden).map(|s| (s.x, s.y));
        self.rooms.iter().filter(|r| r.kind == RoomKind::Normal).filter_map(|r| {
            let (x, y) = self.bare_wall(r.id, true)?;
            let off = warden.map_or(20., |w| (w.0 - x).hypot(w.1 - y).min(20.));
            let score = from[self.idx(x, y + 0.5)].min(60) as f32 + 2. * off + 3. * near(x, y).min(6.);
            Some((score, x, y, r.id))
        }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.3.cmp(&a.3))).map(|b| (b.1, b.2, b.3))
    }
}

impl World {
    /// In the yard, about to begin.
    pub fn above(seed: u32, delver: Delver) -> World {
        let mut w = World::arriving(seed, delver, Floor::land(land::LAND));
        w.depth = 0;
        w.ways.above = true;
        let f = std::mem::replace(&mut w.floor, blank(0, 0, 1, 1, vec![]));
        w.open(f);
        w
    }
    /// A floor as it is for somebody who comes by the way they came.
    pub(crate) fn cut_ways(&self, mut f: Floor) -> Floor {
        let Ways { above, by, open, dives } = self.ways;
        if !above { return f; }
        let by = by as usize;
        if self.depth == 0 {
            for (k, tiles) in shut().iter().enumerate().filter(|(k, _)| open >> k & 1 == 1) { for &(x, y) in tiles {
                let i = (y * f.w + x) as usize;
                f.things.iter_mut().filter(|t| (t.x as i32, t.y as i32) == (x, y)).for_each(|t| t.gone = true);
                f.flags[i] = 0;
                if k == 0 { (f.tiles[i], f.room_at[i], f.ceil[i], f.ground[i]) = (Tile::Floor, Spot::Yard as i16, land::SKY, land::YARD_H); }
            } }
            f.start = if dives == 0 { START } else { WAYS[by] };
            return f;
        }
        if DEEP[by] != self.depth { return f; }
        let at = if by == 0 { f.bare_wall(f.room_of(f.start.0, f.start.1).max(0) as usize, false).map(|p| (p.0, p.1, f.room_of(f.start.0, f.start.1) as usize)) } else { f.back_room() };
        if let Some((x, y, room)) = at {
            f.add_thing(ThingKind::Stairs, x, y + 0.02, room).n = UP + by as i32;
            if by > 0 { f.start = (x, y + 1.5); }
        }
        f
    }
    /// Which ways out of the yard have been opened, to be open from now on.
    fn note_open(&mut self) {
        for (k, tiles) in shut().iter().enumerate() {
            if tiles.iter().any(|&(x, y)| { let i = (y * self.floor.w + x) as usize; self.floor.tiles[i].open() && self.floor.flags[i] & SOLID == 0 }) { self.ways.open |= 1 << k; }
        }
    }
    /// Down from above. The first time it is the run that was begun; after that, another one, from the beginning.
    pub(crate) fn go_under(&mut self, by: usize) {
        self.note_open();
        let by = by.min(WAYS.len() - 1);
        if self.ways.dives > 0 {
            let seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223 + self.ways.dives);
            let fresh = World::arriving(seed, self.delver, blank(0, 0, 1, 1, vec![]));
            (self.seed, self.cycle, self.stats, self.player, self.lore) = (seed, 0, fresh.stats, fresh.player, fresh.lore);
            self.sim.lore_seed = seed;
        }
        (self.ways.by, self.ways.dives) = (by as u8, self.ways.dives + 1);
        self.emit(Ev::Descend, self.player.x, self.player.y, 0.);
        self.enter(DEEP[by]);
        (self.phase, self.phase_t) = (Phase::Descend, 0.);
    }
    /// Up into the open, by the stair with this number.
    pub(crate) fn go_up(&mut self, n: i32) {
        self.ways.by = (n - UP).clamp(0, WAYS.len() as i32 - 1) as u8;
        self.emit(Ev::Descend, self.player.x, self.player.y, self.depth as f32);
        self.enter(0);
        (self.phase, self.phase_t) = (Phase::Descend, 0.);
    }
}
