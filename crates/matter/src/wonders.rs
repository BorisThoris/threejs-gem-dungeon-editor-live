//! What there is one of. As in `props`: x is right, y towards the viewer, z up.

use crate::foes::SHADE;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Old iron, gone over by hand, and streaked where the wet runs down it.
fn cast(p: V) -> f32 { let a = p.1.atan2(p.0); hash2((a * 9.).floor() as i32, 0, 41) * 0.9 - 0.5 + if (p.2 * 5.).fract() < 0.1 { 0.5 } else { 0. } }
fn dry(p: V) -> f32 { let q = p * 7.; hash2((q.0 + q.1 * 3.).floor() as i32, (q.2 * 0.6).floor() as i32, 43) * 1.1 - 0.7 }

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    use Figure::*;
    match f {
        // Taller than whoever stands before it, a hand's breadth off the floor. With `Open` it swings, from one side at 0 to the other at 1.
        Bell => {
            let iron = PLATE.up(0.2).pat(cast);
            let swing = if act == Act::Open { (t - 0.5) * 0.36 } else { 0. };
            m.within(v(0., 0., 2.75), roll(swing), |m| {
                m.put(iron, Shape::Cone(0.66, 0.44, 0.62), v(0., 0., -1.75)).join(0.05, iron.up(0.6), Shape::Cone(0.80, 0.66, 0.13), v(0., 0., -2.46)).join(0.08, iron, Shape::Cyl(0.40, 0.10, 0.06), v(0., 0., -1.08));
                m.cut(SHADE, Shape::Cone(0.70, 0.38, 0.75), v(0., 0., -1.95));
                for (r, z) in [(0.70, -2.26), (0.52, -1.50), (0.48, -1.34)] { m.put(PLATE.up(1.2), Shape::Ring(r, 0.022), v(0., 0., z)); }
                // Cannons, and the bar they hang on.
                for k in [-0.16, 0.16] { m.limb(PLATE.up(0.5), v(k, 0., -1.05), v(k, 0., -0.68), 0.05, 0.05); }
                m.limb(PLATE.up(0.1), v(-0.30, 0., -0.66), v(0.30, 0., -0.66), 0.07, 0.07).limb(PLATE.up(0.3), v(0., 0., -0.66), v(0., 0., 2.2), 0.045, 0.045);
                m.limb(PLATE.up(-0.2), v(0., 0., -1.10), v(0., 0., -2.44), 0.035, 0.05).join(0.02, PLATE.up(0.6), orb(0.13), v(0., 0., -2.46));
            });
        }
        // Somebody's, lying on the jaw. The eyes are as high as a man's.
        Skull => {
            let bone = mat(BONE).up(-0.9).pat(dry);
            m.put(bone, ball(0.62, 0.74, 0.60), v(0., -0.12, 1.02)).join(0.12, bone, block(0.40, 0.34, 0.36, 0.10), v(0., 0.40, 0.56));
            for x in [-0.27, 0.27] { m.cut(SHADE, ball(0.17, 0.24, 0.16), v(x, 0.58, 1.00)); m.put(bone.up(0.5), Shape::Rock(v(0.16, 0.10, 0.09), 3), v(x * 1.5, 0.44, 0.76)); }
            m.cut(SHADE, ball(0.09, 0.2, 0.13), v(0., 0.74, 0.70));
            for i in 0..7 { m.put(bone.up(0.9), block(0.045, 0.05, 0.085, 0.015), v(-0.33 + 0.11 * i as f32, 0.72, 0.30)); }
            m.put(bone.up(-0.3), block(0.38, 0.36, 0.11, 0.05), v(0., 0.34, 0.12));
        }
        // One rib of the same, standing in the floor and leaning in over whoever walks between it and its fellow.
        Rib => {
            let bone = mat(BONE).up(-0.8).pat(dry);
            let at = |k: f32| v(0., 1.95 * (1. - (k * FRAC_PI_2).cos()) - 0.12 * (k * TAU * 0.5).sin(), 2.9 * (k * FRAC_PI_2).sin());
            for i in 0..9 { let (a, b) = (i as f32 / 9., (i + 1) as f32 / 9.); let r = |k: f32| 0.15 - 0.075 * k; m.limb(bone.up(0.4 * a), at(a), at(b), r(a), r(b)); }
            for i in 0..4u32 { m.put(mt(STONE, -0.3), Shape::Rock(v(0.12, 0.10, 0.07), i + 5), v(-0.21 + 0.14 * i as f32, 0.12 * ((i % 2) as f32 - 0.5), 0.04)); }
        }
        // Crystal in a crack of the roof, seen from below; it hangs down from 0. It is only bright when nothing else is.
        Stars => {
            let star = |up: f32| if m.lit { mt(GEM, up).glow(1.) } else { mt(GEM, -1.4) };
            let (big, small) = (star(1.6), star(0.8));
            for i in 0..5u32 {
                let a = i as f32 * TAU / 5. + hash(i + 60);
                let mut from = v(0., 0., -0.03);
                for k in 0..4u32 {
                    let (h, r) = (hash(i * 7 + k + 61), 0.40 * (k + 1) as f32);
                    let to = v((a + (h - 0.5) * 0.9).cos() * r, (a + (h - 0.5) * 0.9).sin() * r, -0.03);
                    m.limb(mt(STONE, -1.4), from, to, 0.024, 0.02).put(if h > 0.6 { big } else { small }, Shape::Rock(v(0.05, 0.05, 0.05) * (0.7 + h), i * 4 + k), to);
                    from = to;
                }
            }
        }
        other => unreachable!("no model for {other:?}"),
    }
}
