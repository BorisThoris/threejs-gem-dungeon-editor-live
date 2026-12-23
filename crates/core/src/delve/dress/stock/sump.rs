//! A low place full of bad air.

use super::*;
use crate::map::{STEP, is_alight, is_hung};
use crate::smoke::{comes_to, flame_lights};
use crate::tuning::gas as air;

impl Dresser<'_> {
    /// Bad air over the sleepers, in a hollow, and a flame far enough off that it takes somebody to bring the two
    /// together. What is worth having lies in the middle of it.
    pub(super) fn sump(&mut self, r: usize) -> Filled {
        if self.floor(r).len() < air::SUMP_ROOM { return None; }
        // In tiles, how far it lies from its middle: it fills them evenly from there.
        let wide = (air::SUMP / air::SUMP_EACH / PI).sqrt() + 0.7;
        let mut spots = self.spots(r, wide as i32 + 3, |s, x, y| -s.abed(r, x, y) * 1.5);
        // An arch out of the next room is a way in as well, and `spots` only knows of this room's own.
        // Once `furnish` counts an arch for both its rooms, this can go.
        let arches: Vec<At> = self.p.f.doors.iter().filter(|d| d.kind == DoorKind::Arch && d.other == r).flat_map(|d| d.tiles()).collect();
        spots.retain(|at| arches.iter().all(|a| apart(*a, *at) >= (wide as i32 + 3) as f32));
        // Nothing that a floor needs lies in the hollow: nobody has to go in.
        let needed: Vec<At> = self.p.f.things.iter().filter(|t| t.room == r && matches!(t.kind, Gem | Key | Chest | Vein | Stairs | Plinth | Nest)).map(|t| (t.x as i32, t.y as i32)).collect();
        spots.retain(|at| needed.iter().all(|n| Made::Sump.hollow(n.0 - at.0, n.1 - at.1) == 0));
        spots.into_iter().find_map(|at| self.attempt(|s| {
            // It lies in a hollow, which `relief` makes, and the flame stands on the level. No other of the room's own may stand in it, and one may not be far.
            let flames: Vec<(usize, f32, bool)> = s.p.f.things.iter().filter(|t| is_alight(t) || t.room == r && t.kind == Brazier).map(|t| (t.id, apart(at, (t.x as i32, t.y as i32)), t.kind == Brazier && t.room == r)).collect();
            for (id, far, mine) in &flames {
                if *far >= air::SUMP_FLAME.0 { continue; }
                if !*mine { return None; }
                s.p.f.things[*id].on = false;
            }
            let near = |far: f32| (air::SUMP_FLAME.0..air::SUMP_FLAME.1).contains(&far);
            for (id, ..) in flames.iter().filter(|f| f.2) { s.p.f.things[*id].on = false; }
            let fire = match flames.iter().find(|f| f.2 && near(f.1)) {
                Some(f) => f.0,
                None => { let mut to = s.spots(r, 2, |_, x, y| -(apart((x, y), at) - air::SUMP_FLAME.0 - 0.6).abs() * 3.); to.retain(|t| near(apart(*t, at))); s.stand_at(r, Brazier, to)?.0 }
            };
            s.p.f.things[fire].on = true;
            // Whatever the shape of the room, too little of it ever comes to the flame.
            let low: Vec<At> = s.p.f.things.iter().filter(|t| t.room == r && is_alight(t) && !is_hung(t.kind)).map(|t| (t.x as i32, t.y as i32)).collect();
            if low.into_iter().any(|to| flame_lights(Stuff::Damp, comes_to(&s.p.f, Stuff::Damp, at, air::SUMP, air::SUMP_EACH, to, |x, y| Made::Sump.hollow(x - at.0, y - at.1) as f32 * -STEP) * air::SUMP_SAFE)) { return None; }
            let loot = s.spots(r, 3, |_, x, y| -apart((x, y), at) * 2.);
            let (i, _) = s.stand_at(r, Charges, loot)?;
            s.p.f.things[i].n = 3;
            Some((vec![Lie { stuff: Stuff::Damp, x: at.0 as f32 + 0.5, y: at.1 as f32 + 0.5, much: air::SUMP, from: None }], None))
        }))
    }
}
