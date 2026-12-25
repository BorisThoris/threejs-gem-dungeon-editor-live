//! A cut in the land between the watch hill and the old tree's rise: two edges one can fall from, a floor to walk, and a way out at its
//! low end, so that nobody who falls in stays in. `country.rs` asks it how high the ground is, `land.rs` where edges are meant.

use gem_matter::same::Alike;
/// Its middle, from its shut end down to where it opens on the meadow, and how high its floor is at each.
pub const RUN: [(f32, f32); 5] = [(64., 15.5), (62.8, 19.), (61.9, 24.), (62.8, 29.), (62.2, 36.)];
const BED: [f32; 5] = [4., 3.8, 3.5, 3.3, 3.];
/// From here on south its sides come down to its floor by themselves.
const MOUTH: i32 = 33;
/// Level ground on both sides, where a bridge can rest: left, top, right, bottom, and how high.
pub const HEADS: ((f32, f32, f32, f32), f32) = ((59., 23.5, 66., 25.5), 6.1);

/// How high its floor is there, if it is part of it.
pub fn floor(x: i32, y: i32) -> Option<f32> {
    let at = (x as f32 + 0.5, y as f32 + 0.5);
    let (off, k) = crate::country::along(at, &RUN);
    let i = (k as usize).smaller(RUN.len() - 2);
    // Wider where it opens, and by the bridge as narrow as planks reach.
    let half = 1.35 + 0.9 * (k - 3.).clamp(0., 1.) + 0.5 * (1. - (at.1 - 19.).abs() / 3.).larger(0.);
    // What has come off its sides lies along their feet.
    (off < half).then(|| BED[i] + (BED[i + 1] - BED[i]) * (k - i as f32) + 0.3 * crate::land::smooth((off - half + 0.8) / 0.8))
}
/// Whether the ground is meant to break off between two tiles that lie side by side.
pub fn breaks(a: (i32, i32), b: (i32, i32)) -> bool { a.1.larger(b.1) < MOUTH && floor(a.0, a.1).is_some() != floor(b.0, b.1).is_some() }
