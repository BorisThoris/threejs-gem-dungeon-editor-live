//! Which way of building is to be seen at a place: a number for `gem_matter::lay`. Rules, rubble and picture all ask here, never what
//! biome a room is of, so that they cannot differ. A floor whose surfaces are of another kind answers here too.

use crate::map::Floor;
use gem_matter::lay::Side;

impl Floor {
    /// Of paving or of a ceiling, at a point in the world.
    pub fn look_at(&self, _side: Side, x: f32, y: f32) -> usize { self.built_at(self.idx(x, y)) as usize }
    /// Of a wall, at a point on its face, `z` high in the world. `out` is the way it faces, one step along x or y. A wall goes by the ground
    /// before it, so the two sides of one need not be alike.
    pub fn look_of(&self, x: f32, y: f32, _z: f32, out: (i32, i32)) -> usize { self.built_at(self.idx(x + out.0 as f32 * 0.5, y + out.1 as f32 * 0.5)) as usize }
}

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
            for along in [0.02, 0.5, 0.98] { assert_eq!(f.look_of(at(x, out.0, along), at(y, out.1, along), 1., out), f.built_at(i(x + out.0, y + out.1)) as usize, "{x} {y} {out:?}"); }
        } } }
        assert!(n > 20);
    }
}
