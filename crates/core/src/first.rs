//! The first floor of a first descent, for somebody who has never been down. Most of what the matter of the place can do
//! turns up within a few rooms by itself; what does not is put there after the floor is drawn, by a dice of its own, so the
//! floor is the same floor with it or without. It lies loose: it blocks nothing, locks nothing and need not be taken.

use gem_matter::same::Same;
use crate::gear::Gear;
use crate::map::*;
use crate::nav;
use crate::rng::Rng;
use crate::state::World;
use crate::tuning::first::*;
use gem_matter::{Figure, plan};

impl World {
    /// Somebody went no further than this. What is left of his plates turns a blow, and says that plates can be worn: up here
    /// hardly anybody has any.
    pub(crate) fn first_settle(&mut self) {
        if self.depth != 1 || self.cycle != 0 { return; }
        let f = &self.floor;
        let near = |r: i32| r >= 0 && f.rooms[r as usize].dist <= DOORS;
        if self.mobs.iter().any(|m| m.clad && near(m.room)) { return; }
        let mut rng = Rng::named(self.seed, "first");
        let walk = f.steps(f.start);
        let solid: Vec<bool> = f.flags.iter().map(|f| f & SOLID != 0).collect();
        // The Warden keeps to its room at first: nobody new is to be drawn in there.
        let lair = f.spawns.iter().find(|s| s.kind == MobKind::Warden).map(|s| s.room);
        let mut best: Option<(f32, f32, f32)> = None;
        for r in f.rooms.iter().filter(|r| r.kind == RoomKind::Normal && (1..=DOORS).contains(&r.dist) && Some(r.id) != lair) {
            for y in r.y..r.y + r.h { for x in r.x..r.x + r.w {
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let i = f.idx(cx, cy);
                let far = |p: (f32, f32)| (p.0 - cx).hypotenuse(p.1 - cy);
                if f.room_at[i] != r.id as i16 || f.tiles[i] != Tile::Floor || walk[i] == u16::MAX || nav::bumps(f, cx, cy, 0.45, &solid) || self.pools.at(cx, cy).is_some() { continue; }
                // Clear of doors, of whoever sleeps there, and of anything else that wants to be used or is not to be stepped on.
                if f.doors.iter().any(|d| far(d.center()) < 1.8) || f.things.iter().any(|t| !t.gone && far((t.x, t.y)) < if t.solid { 0.9 } else { 1.6 }) || self.mobs.iter().any(|m| far((m.x, m.y)) < 2.) { continue; }
                let score = walk[i] as f32 + rng.unit() * STREWN;
                if best.is_none_or(|b| score < b.2) { best = Some((cx, cy, score)); }
            } }
        }
        let Some((x, y, _)) = best else { return };
        let f = Figure::Ironhand;
        let n = (plan(f).slots.iter().filter(|s| s.worn).count() as f32 * LEFT_OF_IT) as u32;
        let Some((f, body)) = Gear::from_text(None, Some(&format!("{f:?}:{n}")), None).plates else { return };
        self.lay_suit(f, body, (x, y), rng.unit() * std::f32::consts::TAU, 99.);
        if let Some(l) = self.lost.last_mut() { l.t = -WAITS; }
    }
}
