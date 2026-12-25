//! Stone that falls upwards, and what keeps it here. As in `props`: x is right, y towards the viewer, z up.

use crate::same::Same;
use crate::palette::*;
use crate::sdf::*;
use crate::{Figure, GRAIN};
use std::f32::consts::{FRAC_PI_2, TAU};

/// How long a chain is from the ground to what it holds.
pub const CHAIN: f32 = 1.2;
/// Of so many links, and each of so many parts, from the ground up; the bolt comes last.
pub const LINKS: usize = 7;
pub const LINK_PARTS: usize = 4;
/// Where the staples sit in the boulder that chains are made fast to: a place on its face each side, with 0 at the foot of it.
pub const STAPLES: [V; 2] = [v(-0.68, 0., 0.22), v(0.68, 0., 0.22)];

fn chalky(p: V) -> f32 { let h = hash2((p.0 * 12. + p.2 * 5.).floor() as i32, (p.1 * 12. + p.2 * 9.).floor() as i32, 31); if h > 0.94 { 1.2 } else if ((p.2 * 5. + p.0 * 2. + p.1).fract() + 1.).fract() < 0.18 { -0.9 } else { h * 0.7 - 0.35 } }
fn rough(p: V) -> f32 { let h = hash2((p.0 * 11. + p.2 * 3.).floor() as i32, (p.1 * 11. + p.2 * 7.).floor() as i32, 23); if h > 0.92 { -1. } else { h * 0.8 - 0.4 } }

pub fn build(m: &mut Model, f: Figure) {
    let (light, rock) = (mat(PALE).up(-0.4).pat(chalky), mat(STONE).pat(rough));
    match f {
        // A lump of it, with the rock it was torn out of still hanging on to its foot, and turf on its head.
        Figure::Boulder => {
            // Not one round lump: it broke along its own planes, and each of them catches the light by itself.
            const LUMPS: [(V, V); 6] = [
                (v(0.46, 0.42, 0.42), v(0., 0., 0.50)), (v(0.32, 0.27, 0.30), v(0.30, 0.10, 0.60)), (v(0.30, 0.32, 0.27), v(-0.26, 0.18, 0.44)),
                (v(0.27, 0.30, 0.31), v(-0.16, -0.27, 0.62)), (v(0.33, 0.25, 0.24), v(0.22, -0.26, 0.38)), (v(0.26, 0.24, 0.22), v(-0.02, 0.24, 0.76))];
            for (i, (s, at)) in LUMPS.into_iter().enumerate() { m.put(light.up(-0.5 + 0.25 * (i % 3) as f32), Shape::Rock(s, i as u32 * 7 + 4), at); }
            // It shows only in the gaps between what is left of the hill.
            const LEFT: [(f32, f32, f32, V); 11] = [
                (0.2, 0.49, 0.20, v(0.22, 0.20, 0.17)), (1.5, 0.43, 0.15, v(0.20, 0.18, 0.14)), (2.8, 0.50, 0.22, v(0.23, 0.19, 0.18)), (4.0, 0.46, 0.16, v(0.20, 0.19, 0.15)), (5.2, 0.48, 0.21, v(0.21, 0.20, 0.17)),
                (0.9, 0.49, 0.58, v(0.19, 0.17, 0.19)), (2.4, 0.47, 0.66, v(0.18, 0.20, 0.16)), (3.6, 0.51, 0.55, v(0.18, 0.17, 0.20)), (5.8, 0.49, 0.64, v(0.20, 0.16, 0.17)),
                (1.2, 0.16, 0.89, v(0.22, 0.18, 0.10)), (4.6, 0.23, 0.85, v(0.20, 0.16, 0.10))];
            for (i, (a, r, z, s)) in LEFT.into_iter().enumerate() { m.put(rock.up(-0.3 + 0.25 * (i % 3) as f32), Shape::Rock(s, i as u32 + 11), v(a.cosine() * r, a.sine() * r, z)); }
            for (x, y, z, r) in [(0.10, 0.12, 0.985, 0.17), (-0.05, -0.16, 0.95, 0.14), (-0.22, 0.20, 0.90, 0.11)] { m.put(mt(MOSS, -0.4).pat(rough).of(crate::Stuff::Creeper), Shape::Rock(v(r, r * 0.8, 0.035), 9), v(x, y, z)); }
            for s in STAPLES { m.turn(PLATE.up(-0.6), Shape::Ring(0.085, 0.028), v(s.0, s.1, s.2), roll(FRAC_PI_2)).put(PLATE.up(-1.), Shape::Ball(v(0.09, 0.07, 0.07)), v(s.0 * 0.86, 0., s.2)); }
        }
        // Links, each through the next and a quarter turned against it, from a bolt in the ground.
        Figure::Mooring => {
            let long = CHAIN / LINKS as f32;
            for k in 0..LINKS {
                let (z, turn) = ((k as f32 + 0.5) * long, k as f32 * FRAC_PI_2);
                // Two bars and two bows, and near enough to the next that the grains hold together.
                for s in [-1., 1.] { let o = v(turn.cosine() * 0.062 * s, turn.sine() * 0.062 * s, 0.); m.limb(PLATE.up(-1. + 0.5 * (k % 2) as f32), v(o.0, o.1, z - long * 0.5), v(o.0, o.1, z + long * 0.5), 0.021, 0.021); }
                for e in [-0.5, 0.5] { let o = v(turn.cosine() * 0.062, turn.sine() * 0.062, 0.); m.limb(PLATE.up(-0.7), v(-o.0, -o.1, z + long * e), v(o.0, o.1, z + long * e), 0.021, 0.021); }
            }
            m.put(PLATE, Shape::Cyl(0.10, GRAIN, 0.005), v(0., 0., GRAIN));
        }
        // What was a star: a burnt crust of stone with iron all through it, and a bright thing or two inside.
        Figure::Fallen => {
            m.put(mat(STONE).up(-1.6).pat(rough), Shape::Rock(v(0.23, 0.20, 0.17), 5), v(0., 0., 0.17));
            for (i, (a, r, z, s)) in [(0.4, 0.15, 0.12, 0.10), (2.2, 0.16, 0.14, 0.11), (3.6, 0.13, 0.25, 0.09), (5.2, 0.17, 0.10, 0.09)].into_iter().enumerate() {
                m.put(PLATE.up(-1.).pat(rough), Shape::Rock(v(s, s, s * 0.8), i as u32 + 40), v(Same::cosine(a) * r, Same::sine(a) * r, z));
            }
            for (x, y, z) in [(0.10, -0.12, 0.27), (-0.13, 0.10, 0.25), (0.02, 0.17, 0.20)] { m.within(v(x, y, z), roll(x * 5.), |m| crate::props::gem_stone(m, 0.05)); }
        }
        // Pale lumps in the rock, and under the roof above it what has come loose already.
        _ => {
            const RUN: [(f32, f32, f32); 6] = [(-0.34, 1.52, 0.10), (-0.20, 1.36, 0.14), (0.00, 1.24, 0.17), (0.17, 1.06, 0.14), (0.28, 0.90, 0.11), (0.38, 0.76, 0.07)];
            for (i, (x, z, r)) in RUN.into_iter().enumerate() {
                if i % 2 == 1 { m.put(rock.up(-0.8), Shape::Rock(v(r * 1.3, r * 0.5, r * 1.1), i as u32 + 17), v(x, 0., z)); }
                m.put(light, Shape::Rock(v(r, r * 0.66, r * 0.85), i as u32 + 2), v(x + 0.02, 0.03, z));
            }
            for i in 0..5 { let a = i as f32 * TAU / 5.; m.put(light.up(0.3), Shape::Rock(v(0.03, 0.03, 0.03), i), v(a.cosine() * 0.3, 0.02, 1.62 + 0.06 * a.sine())); }
        }
    }
}
