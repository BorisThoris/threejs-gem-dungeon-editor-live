//! Which way of building is to be seen at a place: a number for `gem_matter::lay`. Rules, rubble and picture all ask here, never what
//! biome a room is of, so that they cannot differ. A floor whose surfaces are of another kind answers here too.

use crate::map::{Biome, Floor};
use gem_matter::{GRAIN, Stuff};
use crate::building::SIDES;
use gem_matter::lay::{self, Side};

/// A free-standing structure has its own material even where the room changes under it.
pub fn built_of(stuff: Stuff) -> Biome {
    match stuff {
        Stuff::Wood => Biome::Timber, Stuff::Brick | Stuff::Clay | Stuff::Lime => Biome::Cistern,
        Stuff::Bone => Biome::Bone, Stuff::Iron => Biome::Ember, _ => Biome::Stone,
    }
}

impl Floor {
    /// Of paving or of a ceiling, at a point in the world. What hangs over a place is as what is laid there.
    pub fn look_at(&self, _side: Side, x: f32, y: f32) -> usize { self.lining_at(self.idx(x, y)).map_or_else(|| self.laid_at(x, y) as usize, lay::look_for) }
    /// At which sides of its tile a wall had a face while it was whole, a bit for each of `SIDES`. None where there never was a wall.
    pub fn dressed(&self, x: i32, y: i32) -> u8 {
        let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < self.w && y < self.h;
        let stood = |x: i32, y: i32| !on(x, y) || !self.tiles[(y * self.w + x) as usize].open() || self.walls.at(x, y).is_some();
        if !stood(x, y) { return 0; }
        SIDES.iter().enumerate().fold(0, |all, (k, s)| all | (!stood(x + s.0, y + s.1) as u8) << k)
    }
    /// How many grains a place lies in from the nearest of those faces, and a whole tile where there is none.
    pub fn grains_in(&self, x: f32, y: f32) -> i32 {
        let (p, had) = ([x.rem_euclid(1.), y.rem_euclid(1.)], self.dressed(x.floor() as i32, y.floor() as i32));
        [1. - p[0], 1. - p[1], p[0], p[1]].iter().enumerate().filter(|(k, _)| had >> k & 1 == 1).map(|(_, far)| (far / GRAIN) as i32).min().unwrap_or((1. / GRAIN) as i32)
    }
    /// Of a wall, at a point on its face, `z` high in the world. `out` is the way it faces, one step along x or y. A wall goes by the ground
    /// before it, so the two sides of one need not be alike.
    pub fn look_of(&self, x: f32, y: f32, z: f32, out: (i32, i32)) -> usize { self.lining_behind(x, y, out).map_or_else(|| self.faced_at(x, y, z, out) as usize, lay::look_for) }
    /// What a wall is of at that point of its face: the grain a blow would hit there.
    pub fn shows_at(&self, x: f32, y: f32, z: f32, out: (i32, i32)) -> Stuff {
        if let Some(s) = self.lining_behind(x, y, out) { return s; }
        if let Some(s) = self.rock_behind(x, y, z, out) { return s; }
        let look = self.look_of(x, y, z, out);
        // Where the wall is broken, it is what lies so far in: the very grain that is drawn there.
        let (sx, sy) = (x - out.0 as f32 * 0.1, y - out.1 as f32 * 0.1);
        let (tx, ty) = (sx.floor() as i32, sy.floor() as i32);
        let side = SIDES.iter().position(|s| *s == out).unwrap_or(0);
        if self.walls.at(tx, ty).is_some() && ((x.floor() as i32, y.floor() as i32) == (tx, ty) || self.dressed(tx, ty) >> side & 1 == 0) { return lay::wall(look, lay::along(out, x, y), z, self.grains_in(sx, sy).max(1)).stuff(); }
        lay::wall(look, lay::along(out, x, y), z, 0).stuff()
    }
    fn lining_behind(&self, x: f32, y: f32, out: (i32, i32)) -> Option<Stuff> {
        let (x, y) = (x - out.0 as f32 * BEHIND, y - out.1 as f32 * BEHIND);
        self.inside(x.floor() as i32, y.floor() as i32).then(|| self.lining_at(self.idx(x, y))).flatten()
    }
    /// Rock left open by the first excavation or by a later break in the wall.
    pub(crate) fn rock_wall(&self, i: usize) -> bool {
        self.lining_at(i).is_none() && (self.walls.plots.get(i).is_some_and(|p| (crate::bond::ROCK..=crate::bond::ROCK + 1).contains(&p.way)) || self.bare(i))
    }
    /// Exposed geology beside the open ground of a cave.
    pub(crate) fn cave_rock_face(&self, x: i32, y: i32, out: (i32, i32)) -> bool {
        self.foothill_face(x, y).is_some_and(|face| face.0 == out)
            || self.inside(x, y) && self.wild(x + out.0, y + out.1) && self.rock_wall((y * self.w + x) as usize)
    }

    /// What a wall that nobody laid is of there: the bed it is in.
    pub(crate) fn rock_behind(&self, x: f32, y: f32, z: f32, out: (i32, i32)) -> Option<Stuff> {
        let (x, y) = (x - out.0 as f32 * BEHIND, y - out.1 as f32 * BEHIND);
        if x < 0. || y < 0. || x >= self.w as f32 || y >= self.h as f32 { return None; }
        let i = self.idx(x, y);
        let foothill = self.foothill_face(x.floor() as i32, y.floor() as i32).is_some_and(|face| face.0 == out);
        (!self.tiles[i].open() && (self.rock_wall(i) || foothill)).then(|| self.rock_at(x, y, z))
    }
}
/// So far behind the point where something met a face it is asked what is there, in tiles.
const BEHIND: f32 = 0.15;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_looks_like_the_room_before_it() {
        let w = crate::World::lab(5);
        let f = &w.floor;
        let mut n = 0;
        for y in 1..f.h - 1 { for x in 1..f.w - 1 { for out in crate::building::SIDES {
            let i = |x: i32, y: i32| (y * f.w + x) as usize;
            if f.tiles[i(x, y)].open() || !f.tiles[i(x + out.0, y + out.1)].open() { continue; }
            n += 1;
            let at = |k: i32, o: i32, along: f32| if o == 0 { k as f32 + along } else { k as f32 + 0.5 + o as f32 * 0.5 };
            for along in [0.02, 0.5, 0.98] { assert_eq!(f.look_of(at(x, out.0, along), at(y, out.1, along), 1., out), f.lining_at(i(x, y)).map_or_else(|| f.built_at(i(x + out.0, y + out.1)) as usize, lay::look_for), "{x} {y} {out:?}"); }
        } } }
        assert!(n > 20);
    }
    #[test]
    fn touching_each_finish_finds_the_grain_that_is_shown() {
        let out = (-1, 0);
        let mut seen = [false; Biome::ALL.len()];
        for biome in crate::map::Biome::ALL {
            let w = crate::World::lab_walls(5, biome, 1);
            let f = &w.floor;
            for k in 0..24 { for j in 0..48 {
                let (x, y, z) = (6.95, 8. + (k as f32 + 0.5) * GRAIN, (j as f32 + 0.5) * GRAIN);
                let look = f.look_of(x, y, z, out);
                seen[look] = true;
                assert_eq!(f.shows_at(x, y, z, out), lay::wall(look, lay::along(out, x, y), z, 0).stuff(), "{biome:?} {k} {j}");
            } }
        }
        assert!(seen.into_iter().all(|s| s), "{seen:?}");
    }
    #[test]
    fn a_broken_wall_shows_what_lies_so_far_in() {
        let mut w = crate::World::lab_walls(5, crate::map::Biome::Stone, 1);
        let whole = w.floor.shows_at(6.95, 8.5, 1.2, (-1, 0));
        let both = SIDES.iter().enumerate().fold(0, |a, (k, s)| a | ((s.0 != 0) as u8) << k);
        assert_eq!(w.floor.dressed(7, 8), both, "a wall one tile thick, with a room on either side");
        w.lab_blocks_out(7, 8, 0.9, 1.6);
        for _ in 0..40 { w.step(&Default::default()); }
        let f = &w.floor;
        assert_eq!((f.dressed(7, 8), f.shows_at(6.95, 8.5, 1.2, (-1, 0))), (both, whole), "the hole is not a room, and what is before it is as it was");
        let at = |k: i32| 7. + (k as f32 + 0.5) * GRAIN;
        let bands: Vec<_> = (0..24).map(|k| lay::Deep::at(f.grains_in(at(k), 7.98))).collect();
        assert!(bands[0] == lay::Deep::Face && bands[23] == lay::Deep::Face && bands[3] == lay::Deep::Body && bands[12] == lay::Deep::Core, "{bands:?}");
        // The end of the next tile, seen from within the hole: at each grain of it what the page for that depth has.
        for k in 1..23 { let x = at(k); assert_eq!(f.shows_at(x, 8.05, 1.2, (0, 1)), lay::wall(f.look_of(x, 8.05, 1.2, (0, 1)), lay::along((0, 1), x, 8.05), 1.2, f.grains_in(x, 7.95)).stuff(), "{k}"); }
    }
}
