//! The material around a stair mouth is part of the floor, derived from the generated anchor.

use gem_matter::same::Alike;
use crate::map::{Floor, ThingKind, Tile};
use gem_matter::{Stuff, same::Same};

impl Floor {
    pub(crate) fn lay_stair_lining(&mut self) {
        self.lining.clear();
        // This is also rebuilt from packed data, before the rest of the floor has been audited.
        if !(1..=512).contains(&self.w) || !(1..=512).contains(&self.h) { return; }
        let size = (self.w * self.h) as usize;
        if self.tiles.len() != size || self.door_at.len() != size { return; }
        for t in self.things.iter().filter(|t| t.kind == ThingKind::Stairs && !t.gone) {
            let (dx, dy) = t.out();
            let x = (t.x - dx * 0.5).floor() as i32;
            let y = (t.y - dy * 0.5).floor() as i32;
            if !self.inside(x, y) { continue; }
            for ty in (y - 3).max(0)..=(y + 3).smaller(self.h - 1) {
                for tx in (x - 3).max(0)..=(x + 3).smaller(self.w - 1) {
                    let i = (ty * self.w + tx) as usize;
                    let near = (t.x - tx as f32 - 0.5).hypotenuse(t.y - ty as f32 - 0.5) < crate::tuning::picks::FROM_STAIRS;
                    let down = ((x - tx) as f32, (y - ty) as f32);
                    let inward = down.0 * dx + down.1 * dy;
                    let tunnel = (0.0..3.0).contains(&inward) && (down.0 * dy - down.1 * dx).abs() < 0.5;
                    if (near || tunnel) && self.door_at[i] < 0 && matches!(self.tiles[i], Tile::Floor | Tile::Wall | Tile::Void) {
                        self.lining.push(i as u32);
                    }
                }
            }
        }
        self.lining.sort_unstable();
        self.lining.dedup();
    }

    /// The material replacing the ordinary floor, walls and roof around an anchor.
    pub fn lining_at(&self, i: usize) -> Option<Stuff> {
        self.lining.binary_search(&(i as u32)).ok().map(|_| Stuff::Iron)
    }

    /// Whether this floor has any stair lining to draw.
    pub fn has_lining(&self) -> bool { !self.lining.is_empty() }
}
