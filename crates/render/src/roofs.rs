//! Snow on roofs, for the card: `gem_core::roofs`. It lies beside the heights, in the two pictures nothing else is in: two texels to a
//! tile, half a byte to a cell for how deep it is. `roof_snow` in common.wgsl reads it.

use crate::level::MAP;
use gem_core::{World, places::Which, roofs::Roof, tuning::snow::FULL};

#[derive(Default)]
pub struct Roofs { card: Vec<[u8; 4]>, rev: Option<(Which, u32)>, wait: f32 }

/// The two texels of a tile.
fn texel(r: &Roof) -> [[u8; 4]; 2] {
    let mut to = [[0; 4]; 2];
    for (k, f) in r.on.iter().enumerate() { to[k / 8][k % 8 / 2] |= ((f.deep as f32 / FULL * 15.).ceil().min(15.) as u8) << (k % 2 * 4); }
    to
}
impl Roofs {
    /// What has to be sent, if anything has. It goes slowly, so once in a while will do.
    pub fn follow(&mut self, world: Option<&World>, dt: f32) -> Option<&[[u8; 4]]> {
        self.wait -= dt;
        let rev = world.filter(|w| !w.snow.roofs.all.is_empty()).map(|w| (w.floor.which(), w.snow.roofs.rev));
        if rev == self.rev || self.wait > 0. && rev.is_some() && self.rev.is_some() { return None; }
        (self.rev, self.wait) = (rev, 0.5);
        self.card.clear();
        self.card.resize(2 * MAP * MAP, [0; 4]);
        for r in world.iter().flat_map(|w| w.snow.roofs.all.iter().map(|r| (r, w.floor.w as usize))) {
            let (x, y) = (r.0.tile as usize % r.1, r.0.tile as usize / r.1);
            if x >= MAP || y >= MAP { continue; }
            for (k, t) in texel(r.0).into_iter().enumerate() { self.card[y * 2 * MAP + k * MAP + x] = t; }
        }
        Some(&self.card)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_is_sent_when_it_is_seen_to_change_and_taken_off_when_it_has_gone() {
        let mut w = World::lab_glade(3, gem_core::sky::Weather { warm: -5., ..Default::default() });
        let mut r = Roofs::default();
        assert!(r.follow(Some(&w), 1.).is_none());
        w.lab_snow(0., 1., 1.);
        let i = w.floor.idx(gem_core::glade::SHED.0, gem_core::glade::SHED.1);
        let at = i / w.floor.w as usize * 2 * MAP + i % w.floor.w as usize;
        let card = r.follow(Some(&w), 1.).expect("the first of it");
        for k in [at, at + MAP] { assert!(card[k].iter().all(|b| b & 15 > 8 && b >> 4 > 8), "{:?}", card[k]); }
        assert!(r.follow(Some(&w), 1.).is_none());
        w.lab_snow(0., 0., 0.);
        assert!(r.follow(Some(&w), 0.).expect("the last of it").iter().all(|t| *t == [0; 4]));
        assert!(r.follow(Some(&w), 1.).is_none() && r.follow(None, 1.).is_none());
    }
}
