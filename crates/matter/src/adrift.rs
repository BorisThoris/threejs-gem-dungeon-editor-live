//! A standing stone that leans the way down is, as if it were about to fall there and had been for ever.

use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Stuff};

/// Split along the way it leans, and worn in long runnels the same way.
fn grain(p: V) -> f32 { let r = (p.0 * 9. + p.2 * 0.8).rem_euclid(1.); (if r < 0.16 { -1.1 } else { 0. }) + hash2((p.0 * 9. + p.2 * 0.8).floor() as i32, (p.2 * 5.).floor() as i32, 3) * 0.8 - 0.4 }

pub fn build(m: &mut Model, f: Figure, _: Act, _: f32) {
    if f != Figure::Lode { return; }
    let stone = mat(VIOLET).up(-0.7).pat(grain).of(Stuff::Stone);
    let vein = if m.lit { mat(VIOLET).up(2.2).glow(1.).of(Stuff::Stone) } else { mt(VIOLET, -1.).of(Stuff::Stone) };
    // Its foot, heaved up behind and pressed in before.
    m.put(stone.up(-0.4), Shape::Rock(v(0.38, 0.42, 0.22), 11), v(0., -0.02, 0.10));
    m.put(stone.up(-0.2), Shape::Rock(v(0.31, 0.33, 0.27), 12), v(0., -0.10, 0.28));
    // The stone: thick below, narrow above, and its head thrust out like a prow.
    let lean = roll(0.45);
    m.within(v(0., -0.24, 0.12), lean, |m| {
        m.put(stone, block(0.23, 0.21, 0.62, 0.05), v(0., -0.03, 0.55)).join(0.06, stone.up(0.3), block(0.16, 0.13, 0.22, 0.05), v(0., 0.02, 1.22));
        // Struck off flat behind, so that it has a back.
        m.cut(stone.up(-1.), block(0.40, 0.10, 0.9, 0.), v(0., -0.32, 0.8));
        // Down the bright side three marks, one under the other, that all point where it does.
        for (k, z) in [0.40f32, 0.72, 1.04].into_iter().enumerate() {
            let w = 0.17 - 0.02 * k as f32;
            for s in [-1., 1.] { m.limb(vein, v(s * w, 0.13, z - 0.10), v(0., 0.19, z + 0.05), 0.026, 0.034); }
        }
        for s in [-1., 1.] { m.limb(vein.up(-0.6), v(s * 0.225, 0.02, 0.15), v(s * 0.15, 0.06, 1.25), 0.030, 0.034); }
        // And on each flank an arrow the same way, for whoever sees it from the side.
        for s in [-1., 1.] { for z in [0.45f32, 0.85] { m.limb(vein, v(s * 0.22, -0.12, z - 0.13), v(s * 0.235, 0.10, z), 0.024, 0.03).limb(vein, v(s * 0.22, -0.12, z + 0.13), v(s * 0.235, 0.10, z), 0.024, 0.03); } }
    });
    // The prow, and what has come off it and cannot make up its mind to fall.
    m.limb(stone.up(0.7), v(0., 0.30, 1.32), v(0., 0.66, 1.30), 0.13, 0.035);
    m.put(vein.up(0.4), orb(0.055), v(0., 0.66, 1.30));
    for (k, (x, y, z)) in [(0.30, 0.30, 0.26), (-0.27, 0.40, 0.20), (0.10, 0.50, 0.12)].into_iter().enumerate() { m.put(stone.up(0.2), Shape::Rock(v(0.09, 0.11, 0.07), 20 + k as u32), v(x, y, z * 0.6)); }
}
