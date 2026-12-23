//! Smoke as the card sees it: how thick it hangs, in the red of every open tile of the level's own picture, where the shaders
//! that draw air and light find it (`smoke_at` in `common.wgsl`). A solid tile has over half its red there; smoke stays under.

use crate::level::{Level, MAP};
use gem_core::World;

/// The most an open tile's red says.
const MOST: f32 = 115.;

#[derive(Default)]
pub struct Haze { rev: u32, /// There is some, and it is worth looking for.
    pub any: bool }
impl Haze {
    /// Writes it into the tiles, which have been drawn afresh if `fresh`. Returns whether they have to be sent.
    pub fn follow(&mut self, w: Option<&World>, level: &mut Level, fresh: bool) -> bool {
        let Some(w) = w else { self.any = false; return false };
        if w.smoke.rev == self.rev && !fresh { return false; }
        let had = self.any;
        (self.rev, self.any) = (w.smoke.rev, w.smoke.any);
        if !had && !self.any { return false; }
        let mut moved = false;
        for y in 0..w.floor.h as usize { for x in 0..w.floor.w as usize {
            let t = &mut level.texels[y * MAP + x];
            if t[0] >= 128 { continue; }
            let now = (w.smoke.thick[y * w.floor.w as usize + x].clamp(0., 1.).sqrt() * MOST) as u8;
            moved |= now != t[0];
            t[0] = now;
        } }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_goes_up_and_comes_down_and_never_looks_like_a_wall() {
        let mut w = World::lab(5);
        let (mut l, mut h) = (Level::default(), Haze::default());
        l.build(&w.floor);
        l.update(&w.floor);
        let clean = l.texels.clone();
        assert!(!h.follow(Some(&w), &mut l, false));
        w.smoke.thick.fill(1.);
        (w.smoke.any, w.smoke.rev) = (true, w.smoke.rev + 1);
        assert!(h.follow(Some(&w), &mut l, false) && !h.follow(Some(&w), &mut l, false));
        assert!(l.texels.iter().zip(&clean).all(|(a, b)| (a[0] < 128) == (b[0] < 128) && a[1..] == b[1..]) && l.texels.iter().any(|t| t[0] == MOST as u8));
        w.smoke.thick.fill(0.);
        (w.smoke.any, w.smoke.rev) = (false, w.smoke.rev + 1);
        assert!(h.follow(Some(&w), &mut l, false) && l.texels == clean);
    }
}
