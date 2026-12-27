use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Stuff};
use std::f32::consts::TAU;

/// Wet meat, veined; the pale strings that hold it; what is thin enough to be seen into.
const MEAT: Mat = mt(RED, -1.8).spec(1.5).pat(veins).of(Stuff::Flesh);
const SINEW: Mat = mt(LINEN, -1.).spec(0.6).of(Stuff::Flesh);
fn veins(p: V) -> f32 {
    let d = ((p.0 * 7. + (p.2 * 4.).sine()).sine() + (p.2 * 6. + (p.0 * 5.).cosine()).sine()).abs();
    if d < 0.16 { -1.3 } else { (hash2((p.0 * 9.).floor() as i32, (p.2 * 9.).floor() as i32, 13) - 0.5) * 0.7 }
}

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    use Figure::*;
    match f {
        // `t` is how far into a beat it is, and nothing but its size goes by it.
        Gland => {
            let k = 1. + 0.10 * t;
            let meat = MEAT.up(0.4).glow(0.10);
            // What it hangs in: ribs that come up round it.
            for i in 0..6 {
                let a = i as f32 * TAU / 6. + 0.35;
                let (foot, out, top) = (v(a.cosine() * 0.34, a.sine() * 0.34, 0.03), v(a.cosine() * 0.47, a.sine() * 0.47, 0.42), v(a.cosine() * 0.30, a.sine() * 0.30, 0.86));
                m.limb(mt(BONE, -0.8), foot, out, 0.065, 0.05).join_limb(0.02, mt(BONE, -0.5), out, top, 0.05, 0.022);
            }
            m.put(MEAT.up(-0.8), Shape::Cyl(0.44, 0.05, 0.03), v(0., 0., 0.05));
            // It sits on a root as thick as itself, and is meat to the very top.
            m.put(MEAT.up(-0.3), Shape::Cyl(0.30, 0.20, 0.06), v(0., 0., 0.18));
            m.put(meat, ball(0.37 * k, 0.34 * k, 0.44 * k), v(0., 0., 0.56)).join(0.08, meat.up(0.4), ball(0.27 * k, 0.26 * k, 0.32 * k), v(0.13, 0.06, 0.90)).join(0.08, meat.up(-0.2), ball(0.25 * k, 0.24 * k, 0.28 * k), v(-0.15, -0.04, 0.90));
            // The pipes it fills everything by: out at its shoulders and over.
            for (x, y, tx, ty, h, r) in [(0.16, 0.10, 0.44, 0.20, 1.10, 0.085), (-0.18, -0.02, -0.44, 0.10, 1.06, 0.075), (0., -0.14, 0.08, -0.42, 1.02, 0.06)] {
                m.limb(MEAT.up(0.9), v(x, y, 0.90), v(tx, ty, h), r, r * 0.85).cut(mat(BLACK), ball(r * 0.6, r * 0.6, 0.06), v(tx, ty, h + r * 0.8));
            }
            for i in 0..5 { let a = i as f32 * TAU / 5.; m.limb(SINEW, v(a.cosine() * 0.25, a.sine() * 0.23, 0.24), v((a + 0.5).cosine() * 0.31, (a + 0.5).sine() * 0.29, 0.66), 0.022, 0.012); }
        }
        // `t` is a breath; drawn up (`Open`) it stands further out and is hard and bright.
        Rind => {
            let up = act == Act::Open;
            let (k, meat) = if up { (0.08 + 0.05 * t, MEAT.up(0.8).glow(0.12)) } else { (0.04 * t, MEAT) };
            // Dead (`Stir`) it hangs: every fold has slid down on the next, and is thin.
            let (sinks, k) = if act == Act::Stir { (0.24 * t, -0.07 * t) } else { (0., k) };
            m.put(meat.up(-0.6), block(0.36, 0.05, 0.78, 0.05), v(0., 0.02, 1.04));
            // Folds of it, each hanging a little over the next, and no two as wide.
            for i in 0..6u32 {
                let (z, w) = (0.30 + 0.29 * i as f32, [0.36, 0.50, 0.43, 0.54, 0.47, 0.37][i as usize]);
                m.join(0.06, meat.up(0.25 * (i % 2) as f32), ball(w, 0.10 + k, 0.18), v([0.05, -0.04, 0.06, 0.01, -0.06, 0.03][i as usize], 0.08, z - sinks * (z / 1.75)));
            }
            // It creeps out over the stone wherever it can, and nowhere down to the floor: it hangs, and does not stand.
            for i in 0..9u32 {
                let a = i as f32 * TAU / 9. + 0.5 * hash(i + 4);
                m.join(0.05, meat.up(-0.4), ball(0.10 + 0.09 * hash(i + 40), 0.05, 0.10 + 0.10 * hash(i + 60)), v(a.cosine() * 0.45, 0.03, (1.04 + a.sine() * 0.86).larger(0.34)));
            }
            // Ribs under the skin, from a pale seam down the middle.
            for i in 0..5 { for s in [-1., 1.] { let z = 0.46 + 0.29 * i as f32; m.limb(SINEW.up(-0.5), v(0.04 * s, 0.15 + k, z + 0.05), v(0.43 * s, 0.07 + k * 0.5, z - 0.05), 0.030, 0.018); } }
            m.limb(SINEW, v(0.02, 0.15 + k, 0.30), v(-0.02, 0.15 + k, 1.80), 0.028, 0.022);
            // Where it has taken hold of the stone.
            for i in 0..12 {
                let a = i as f32 * TAU / 12. + 0.2;
                let (x, z) = (a.cosine() * 0.45, (1.04 + a.sine() * 0.88).larger(0.28));
                m.limb(SINEW.up(-0.3), v(x, 0.05, z), v(x + a.cosine() * (0.18 + 0.12 * hash(i)), 0.01, (z + a.sine() * (0.12 + 0.12 * hash(i + 20))).larger(0.16)), 0.035, 0.012);
            }
        }
        // Two lips, and `t` is how far they are drawn aside. The same from both sides.
        DoorFlesh => {
            let gone = if act == Act::Open { 0.94 * t } else { 0. };
            for s in [-1., 1.] {
                let at = |x: f32, y: f32, z: f32| v((x + gone) * s, y, z);
                m.put(MEAT.up(-0.4), block(0.53, 0.09, 1.35, 0.03), at(0.52, 0., 1.3));
                for y in [-1., 1.] {
                    // Swollen where they meet, and strung back to the jambs from there.
                    for i in 0..5 { m.put(MEAT.up(0.3 + 0.25 * (i % 2) as f32), ball(0.15, 0.09, 0.31), at(0.15, 0.08 * y, 0.26 + 0.52 * i as f32)); }
                    for i in 0..6 {
                        let z = 0.24 + 0.42 * i as f32;
                        m.limb(SINEW.up(-0.2), at(0.20, 0.13 * y, z), at(0.62, 0.12 * y, z + 0.09), 0.030, 0.034).join_limb(0.01, SINEW.up(-0.6), at(0.62, 0.12 * y, z + 0.09), at(1.02, 0.09 * y, z - 0.02), 0.034, 0.055);
                    }
                }
            }
        }
        _ => {}
    }
}
