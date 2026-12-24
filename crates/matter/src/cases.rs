//! What somebody shuts something up in. As in `props`: x is right, y towards the viewer, z up; the lock is at the front, and is
//! a zone of its own (`Held`), so that whoever asks what is left of it can.

use crate::foes::SHADE;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Zone};
use std::f32::consts::FRAC_PI_2;

/// Boards that run the length of it, with the gaps between them.
fn planks(p: V) -> f32 { let k = (p.2 * 8.).floor(); if (p.2 * 8.).fract() < 0.14 { -1.6 } else { hash2(k as i32, (p.0 * 2.).floor() as i32, 31) * 1.0 - 0.5 } }
/// Hammered, and not polished since.
fn beaten(p: V) -> f32 { let q = p * 9.; hash2((q.0 + q.2 * 3.).floor() as i32, (q.1 + q.2 * 5.).floor() as i32, 33) * 0.7 - 0.35 }
fn worn(p: V) -> f32 { let q = p * 11.; let h = hash2((q.0 + q.2 * 3.).floor() as i32, (q.1 + q.2 * 7.).floor() as i32, 35); if h > 0.92 { -1. } else if h < 0.06 { 0.7 } else { 0. } }

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    use Figure::*;
    let open = if act == Act::Open { smooth(0., 1., t) } else { 0. };
    match f {
        // Oak boards, a flat lid, two straps and a hasp: what goes on a cart.
        Coffer => {
            let wood = mat(WOOD).up(-0.2).pat(planks);
            m.put(wood, block(0.42, 0.25, 0.17, 0.015), v(0., 0., 0.21)).cut(SHADE, block(0.37, 0.20, 0.16, 0.), v(0., 0., 0.27));
            for x in [-0.33, 0.33] { m.put(wood.up(-0.6), block(0.05, 0.25, 0.03, 0.01), v(x, 0., 0.03)); }
            for x in [-0.26, 0.26] { m.put(PLATE.up(0.4), block(0.035, 0.022, 0.17, 0.005), v(x, 0.25, 0.21)); }
            for k in [-1., 1.] { m.turn(mt(BONE, -1.1), Shape::Ring(0.075, 0.018), v(0.43 * k, 0., 0.24), pitch(FRAC_PI_2)); }
            m.within(v(0., -0.25, 0.39), roll(1.8 * open), |m| {
                m.put(wood.up(0.4), block(0.44, 0.27, 0.035, 0.012), v(0., 0.25, 0.03));
                for x in [-0.26, 0.26] { m.put(PLATE.up(0.6), block(0.038, 0.28, 0.012, 0.004), v(x, 0.25, 0.07)); }
            });
            m.on(Zone::Held);
            m.put(PLATE.up(1.1), block(0.085, 0.03, 0.095, 0.01), v(0., 0.265, 0.29)).cut(SHADE, block(0.014, 0.05, 0.03, 0.), v(0., 0.30, 0.27));
            m.on(Zone::Torso);
        }
        // Iron, riveted, and no taller than it must be: what is bolted to a floor and then is not.
        Strongbox => {
            let iron = PLATE.up(-0.1).pat(beaten);
            m.put(iron, block(0.37, 0.26, 0.19, 0.03), v(0., 0., 0.20)).cut(SHADE, block(0.31, 0.20, 0.17, 0.), v(0., 0., 0.28));
            for x in [-0.34, 0.34] { m.put(PLATE.up(0.8), block(0.035, 0.28, 0.20, 0.01), v(x, 0., 0.20)).cut(SHADE, block(0.31, 0.20, 0.17, 0.), v(0., 0., 0.28)); }
            for i in 0..6 { m.dot(v(-0.25 + 0.10 * i as f32, 0.265, 0.07), v(0., 1., 0.), 0x9aa8a9, 0.); }
            m.within(v(0., -0.26, 0.39), roll(1.7 * open), |m| {
                m.put(iron.up(0.3), block(0.385, 0.275, 0.045, 0.025), v(0., 0.26, 0.04));
                for x in [-0.34, 0., 0.34] { m.put(PLATE.up(0.9), block(0.035, 0.285, 0.015, 0.005), v(x, 0.26, 0.09)); }
            });
            m.on(Zone::Held);
            m.turn(PLATE.up(1.5), Shape::Cyl(0.105, 0.032, 0.01), v(0., 0.275, 0.24), roll(FRAC_PI_2)).cut(SHADE, block(0.015, 0.06, 0.035, 0.), v(0., 0.31, 0.23));
            m.on(Zone::Torso);
        }
        // A trough of stone and a slab over it, with somebody's sword cut in the top of that. It slides off to the back.
        Tomb => {
            let stone = mat(STONE).pat(worn);
            m.put(stone.up(-0.4), block(0.48, 0.34, 0.06, 0.015), v(0., 0., 0.06)).join(0., stone, block(0.44, 0.30, 0.19, 0.015), v(0., 0., 0.27)).cut(stone.up(-1.8), block(0.36, 0.22, 0.17, 0.), v(0., 0., 0.38));
            for x in [-0.28, 0., 0.28] { m.put(stone.up(0.5), block(0.035, 0.018, 0.14, 0.006), v(x, 0.305, 0.27)); }
            m.within(v(0., -0.34 * open, 0.52), roll(-0.5 * open), |m| {
                m.put(stone.up(0.5), block(0.485, 0.345, 0.055, 0.02), v(0., 0., 0.));
                m.put(stone.up(1.1), block(0.33, 0.028, 0.02, 0.006), v(0.03, 0., 0.06)).put(stone.up(1.1), block(0.022, 0.11, 0.02, 0.006), v(-0.17, 0., 0.06));
            });
        }
        other => unreachable!("no model for {other:?}"),
    }
}
