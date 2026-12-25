//! What runs through the rock and comes to its face. Like a `Vein` each hangs on its wall: x is right, y out of it, z up.

use crate::same::Same;
use crate::palette::*;
use crate::sdf::*;
use crate::Figure;

fn pitted(p: V) -> f32 { hash2((p.0 * 13.).floor() as i32, (p.2 * 13.).floor() as i32, 5) * 1.6 - 0.9 }
fn banded(p: V) -> f32 { if ((p.2 * 9. + p.0 * 4.).fract() + 1.).fract() < 0.3 { -1.4 } else { hash2((p.0 * 17.).floor() as i32, (p.2 * 17.).floor() as i32, 6) * 1.4 - 0.5 } }

pub fn build(m: &mut Model, f: Figure) {
    // A slanting run of lumps, thick in the middle: the way it lay when it was poured.
    const RUN: [(f32, f32, f32); 6] = [(-0.36, 0.86, 0.09), (-0.22, 1.02, 0.13), (-0.03, 1.14, 0.17), (0.15, 1.30, 0.14), (0.29, 1.44, 0.10), (0.38, 1.60, 0.07)];
    match f {
        // Red with rust, and a thread of gold in it.
        Figure::OreIron => {
            for (i, (x, z, r)) in RUN.into_iter().enumerate() { m.put(mt(RUST, 0.2).pat(banded), Shape::Rock(v(r * 1.25, r * 0.62, r), i as u32 + 3), v(x, 0., z)); }
            for (i, (x, z)) in [(-0.27, 1.05), (-0.09, 1.09), (0.03, 1.20), (0.13, 1.33), (0.27, 1.43)].into_iter().enumerate() { m.put(mt(GOLD, 0.2).spec(1.4), Shape::Rock(v(0.050, 0.045, 0.034), i as u32), v(x, 0.10 - 0.012 * (i as f32 - 2.).abs(), z)); }
        }
        Figure::OreGold => {
            for (i, (x, z, r)) in RUN.into_iter().enumerate() {
                if i % 2 == 0 { m.put(mt(STONE, -0.8).pat(pitted), Shape::Rock(v(r * 1.2, r * 0.55, r), i as u32 + 9), v(x, 0., z)); }
                m.put(mt(GOLD, 0.).spec(1.8).pat(pitted), Shape::Rock(v(r * 0.95, r * 0.6, r * 0.62), i as u32 + 1), v(x + 0.03, 0.035, z + 0.02));
            }
        }
        // One stone the size of a head, held by iron to the face of the wall: a ring, and four claws bent over it.
        Figure::Glim => {
            m.put(mt(STONE, -0.6).pat(pitted), Shape::Block(v(0.27, 0.05, 0.27), 0.03), v(0., -0.01, 1.62));
            m.turn(mt(IRON, 0.2), Shape::Ring(0.215, 0.032), v(0., 0.06, 1.62), roll(std::f32::consts::FRAC_PI_2).then(pitch(0.)));
            // Cut to a face in front: facets round a flat table, each one tone, or its own light makes one blot of it.
            let cut = mat(GEM).glow(0.5).flat(0.6).pat(|p| {
                let k = (p.2.arctangent2(p.0) / std::f32::consts::TAU * 8.).floor().rem_euclid(8.) as usize;
                if p.0.hypotenuse(p.2) < 0.065 { 1.6 } else { [-0.2, 0.9, 0.3, 1.1, -0.6, -1.7, -1.1, -1.9][k] }
            });
            m.put(cut, Shape::Crystal(0.14, 0.17, 0.17, 8.), v(0., 0.09, 1.62));
            for (x, z) in [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)] { m.limb(mt(IRON, 0.4), v(x * 0.17, 0.06, 1.62 + z * 0.17), v(x * 0.095, 0.14, 1.62 + z * 0.12), 0.024, 0.014); }
        }
        // It grew where water stood: a crust, and small points out of it.
        _ => {
            m.put(mt(STONE, -1.1).pat(pitted), Shape::Rock(v(0.36, 0.09, 0.26), 7), v(0., 0., 0.92));
            for (i, (x, z, r, a)) in [(-0.20, 0.84, 0.060, -0.7), (-0.10, 1.00, 0.070, -0.3), (0.02, 0.86, 0.080, 0.1), (0.12, 1.02, 0.065, 0.4), (0.22, 0.88, 0.055, 0.8), (0.03, 1.10, 0.045, 0.)].into_iter().enumerate() {
                m.within(v(x, 0.075, z), pitch(a).then(roll(0.8 + 0.1 * (i % 3) as f32)), |m| crate::props::gem_stone(m, r));
            }
        }
    }
}
