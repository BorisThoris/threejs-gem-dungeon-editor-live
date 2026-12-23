//! A low place full of bad air.

use super::*;
use crate::map::{is_alight, is_hung};
use crate::smoke::{comes_to, flame_lights};
use crate::tuning::gas as air;

impl Dresser<'_> {
    /// Bad air over the sleepers, as low as the room goes, and a flame far enough off that it takes somebody to bring the two
    /// together. What is worth having lies in the middle of it.
    pub(super) fn sump(&mut self, r: usize) -> Filled {
        if self.floor(r).len() < air::SUMP_ROOM { return None; }
        // In tiles, how far it lies from its middle: it fills them evenly from there.
        let wide = (air::SUMP / air::SUMP_EACH / PI).sqrt() + 0.7;
        let high = self.floor(r).into_iter().map(|(x, y)| self.p.f.ground[self.at(x, y)]).fold(f32::MIN, f32::max);
        let ground = |s: &Self, x: i32, y: i32| s.p.f.ground[s.at(x, y)];
        let spots = self.spots(r, wide as i32 + 1, |s, x, y| -s.abed(r, x, y) * 1.5 - ground(s, x, y) * 8.);
        spots.into_iter().find_map(|at| self.attempt(|s| {
            // It runs down, so the flame stands as high as the room goes. No other of the room's own may stand in it, and one may not be far.
            let flames: Vec<(usize, f32, bool)> = s.p.f.things.iter().filter(|t| is_alight(t) || t.room == r && t.kind == Brazier).map(|t| (t.id, apart(at, (t.x as i32, t.y as i32)), t.kind == Brazier && t.room == r)).collect();
            for (id, far, mine) in &flames {
                if *far >= air::SUMP_FLAME.0 { continue; }
                if !*mine { return None; }
                s.p.f.things[*id].on = false;
            }
            let near = |far: f32| (air::SUMP_FLAME.0..air::SUMP_FLAME.1).contains(&far);
            for (id, ..) in flames.iter().filter(|f| f.2) { s.p.f.things[*id].on = false; }
            let fire = match flames.iter().find(|f| f.2 && near(f.1) && { let t = &s.p.f.things[f.0]; ground(s, t.x as i32, t.y as i32) >= high }) {
                Some(f) => f.0,
                None => { let mut to = s.spots(r, 2, |_, x, y| -(apart((x, y), at) - air::SUMP_FLAME.0 - 0.6).abs() * 3.); to.retain(|t| near(apart(*t, at)) && ground(s, t.0, t.1) >= high); s.stand_at(r, Brazier, to)?.0 }
            };
            s.p.f.things[fire].on = true;
            // Whatever the shape of the room, too little of it ever comes to the flame.
            let low: Vec<At> = s.p.f.things.iter().filter(|t| t.room == r && is_alight(t) && !is_hung(t.kind)).map(|t| (t.x as i32, t.y as i32)).collect();
            if low.into_iter().any(|to| flame_lights(Stuff::Damp, comes_to(&s.p.f, Stuff::Damp, at, air::SUMP, air::SUMP_EACH, to) * air::SUMP_SAFE)) { return None; }
            let loot = s.spots(r, 3, |s, x, y| -apart((x, y), at) * 2. - ground(s, x, y) * 4.);
            let (i, _) = s.stand_at(r, Charges, loot)?;
            s.p.f.things[i].n = 3;
            Some((vec![Lie { stuff: Stuff::Damp, x: at.0 as f32 + 0.5, y: at.1 as f32 + 0.5, much: air::SUMP, from: None }], None))
        }))
    }
}
