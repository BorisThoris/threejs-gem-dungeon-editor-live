//! What fills a doorway, seen face-on: x runs right, y out towards the viewer, z up from the sill, the wall's face at y = 0.

use crate::same::Same;
use crate::Figure;
use crate::foes::BONES;
use crate::palette::*;
use crate::sdf::*;
use std::f32::consts::TAU;

/// A doorway: what fills it is exactly this big, whatever sticks out of the model.
pub const DOOR_W: f32 = 2.;
pub const DOOR_H: f32 = 2.6;
const OUT: V = v(0., 1., 0.);
const FLAT: R = R(v(1., 0., 0.), v(0., 0., -1.), v(0., 1., 0.));
/// Blocks laid in courses, for flat faces in the shape's own space.
fn courses(p: V) -> f32 {
    let row = (p.2 * 3.33 + 40.).floor();
    let along = p.0 + p.1 + row * 0.37;
    if (p.2 * 3.33 + 40.).fract() < 0.10 || (along * 2.2 + 40.).fract() < 0.07 { -1.2 } else { hash2(row as i32, (along * 2.2 + 40.).floor() as i32, 6) * 0.8 - 0.4 + pits(p) }
}
fn pits(p: V) -> f32 { let h = hash2((p.0 * 16.).floor() as i32, (p.2 * 16.).floor() as i32, 21); if h > 0.95 { -0.8 } else if h < 0.04 { 0.5 } else { 0. } }
/// Upright boards, three and a half to the unit, with grain and a knot here and there.
fn boards(p: V) -> f32 {
    let k = p.0 * 3.5 + 40.;
    let (i, u) = (k.floor() as i32, k.fract());
    if !(0.07..0.93).contains(&u) { return -1.7; }
    let g = hash2(i * 9 + (u * 5.) as i32, (p.2 * 1.6 + hash(i as u32) * 9.).floor() as i32, 5);
    let knot = (u - 0.5).hypotenuse((p.2 * 1.1 + hash(i as u32 + 7) * 3.).rem_euclid(2.2) - 1.1);
    hash(i as u32 * 3) * 0.7 - 0.35 + if g > 0.72 { -0.6 } else { 0. } + if (0.10..0.17).contains(&knot) || knot < 0.05 { -0.9 } else { 0. }
}

/// The slab every door starts from.
fn slab(m: &mut Model, mat: Mat) { m.put(mat, block(DOOR_W / 2. + 0.05, 0.10, DOOR_H / 2. + 0.05, 0.), v(0., 0., DOOR_H / 2.)); }
/// A strap across it, studded.
fn strap(m: &mut Model, iron: Mat, z: f32, h: f32, studs: i32) {
    m.put(iron, block(1.1, 0.03, h, 0.012), v(0., 0.12, z));
    for i in 0..studs { let x = (i as f32 + 0.5) / studs as f32 * 2. - 1.; m.put(iron.up(0.8), ball(0.045, 0.04, 0.045), v(x, 0.15, z)); }
}
fn ring(m: &mut Model, x: f32, z: f32) {
    m.put(PLATE.up(0.2), Shape::Block(v(0.09, 0.03, 0.12), 0.02), v(x, 0.13, z + 0.06));
    m.turn(BRASS, Shape::Ring(0.11, 0.026), v(x, 0.20, z - 0.03), FLAT);
}

fn door(m: &mut Model, look: Figure) {
    match look {
        Figure::DoorTimber => {
            slab(m, mt(WOOD, 0.1).pat(boards));
            for z in [0.42, 2.12] { strap(m, PLATE.up(0.2), z, 0.10, 7); }
            // The brace, and hinges curling off the straps.
            m.limb(mt(WOOD, 0.7), v(-0.86, 0.12, 0.62), v(0.86, 0.12, 1.92), 0.075, 0.075);
            ring(m, 0.66, 1.16);
        }
        Figure::DoorStone => {
            slab(m, mt(LEATHER, -0.5).pat(boards));
            // An iron cage over dark boards.
            for z in [0.10, 0.70, 1.30, 1.90, 2.50] { m.put(PLATE.up(0.2), block(1.1, 0.03, 0.055, 0.01), v(0., 0.12, z)); }
            for x in [-0.93, -0.465, 0., 0.465, 0.93] { m.put(PLATE.up(0.3), block(0.055, 0.035, 1.35, 0.01), v(x, 0.125, 1.3)); for z in [0.10, 0.70, 1.30, 1.90, 2.50] { m.put(STEEL.up(-0.6), Shape::Crystal(0.075, 0.07, 0.07, 4.), v(x, 0.15, z)); } }
            ring(m, 0.68, 1.02);
        }
        Figure::DoorMoss => {
            slab(m, mt(WOOD, -0.6).pat(boards));
            m.cut(mt(BLACK, 0.), block(0.09, 0.3, 0.20, 0.03), v(-0.43, 0., 2.42)).cut(mt(BLACK, 0.), block(0.07, 0.3, 0.13, 0.03), v(0.42, 0., 0.05));
            for z in [0.55, 1.98] { strap(m, mt(RUST, -0.6), z, 0.08, 5); }
            for i in 0..26u32 {
                let (x, z) = (hash(i) * 2. - 1., hash(i + 60).raised(2));
                let (z, r) = (if i % 3 == 0 { 2.6 - z * 0.45 } else { z * 0.75 }, 0.07 + 0.10 * hash(i + 90));
                m.put(mt(MOSS, 0.2 + hash(i + 30)), Shape::Rock(v(r * 1.5, 0.06, r), i), v(x, 0.11, z));
            }
            for i in 0..4 { let x = -0.8 + 0.5 * i as f32; m.limb(mt(MOSS, 0.4).thin(), v(x, 0.14, 2.6), v(x + 0.06, 0.14, 2.6 - 0.4 - 0.5 * hash(i + 3)), 0.03, 0.012); }
            ring(m, 0.66, 1.2);
        }
        Figure::DoorCistern => {
            // A sluice gate: green bronze, ribs, a round light with bars in it.
            let bronze = mt(TEAL, 0.1).spec(0.8).pat(|p| { let h = hash2((p.0 * 7.).floor() as i32, (p.2 * 2.2).floor() as i32, 8); pits(p) + if h > 0.82 { -0.9 } else if h < 0.12 { 0.7 } else { 0. } });
            slab(m, bronze);
            m.put(bronze.up(0.5), block(1.1, 0.05, 0.12, 0.03), v(0., 0.12, 0.12)).join(0., bronze.up(0.5), block(1.1, 0.05, 0.12, 0.03), v(0., 0.12, 2.48));
            for x in [-0.88, 0.88] { m.put(bronze.up(0.5), block(0.11, 0.05, 1.35, 0.03), v(x, 0.12, 1.3)); }
            for z in [0.52, 0.80, 1.08] { m.limb(bronze.up(0.3), v(-0.72, 0.12, z), v(0.72, 0.12, z), 0.05, 0.05); }
            m.turn(mt(GOLD, -1.1).spec(0.8), Shape::Ring(0.40, 0.075), v(0., 0.13, 1.76), FLAT);
            m.turn(mat(BLACK), Shape::Cyl(0.37, 0.02, 0.), v(0., 0.10, 1.76), FLAT);
            for x in [-0.18, 0., 0.18] { m.limb(PLATE.up(0.6), v(x, 0.13, 1.42), v(x, 0.13, 2.10), 0.03, 0.03); }
            for i in 0..8 { let a = i as f32 * TAU / 8. + 0.39; m.put(mt(GOLD, 0.), ball(0.04, 0.05, 0.04), v(a.cosine() * 0.40, 0.20, 1.76 + a.sine() * 0.40)); }
            for z in [0.12, 0.7, 1.3, 1.9, 2.48] { for x in [-0.88, 0.88] { m.put(mt(GOLD, -0.4), ball(0.04, 0.05, 0.04), v(x, 0.17, z)); } }
        }
        Figure::DoorEmber => {
            // A furnace door: the fire shows through its teeth.
            slab(m, PLATE.up(-0.5).pat(pits));
            for (x, z) in [(-0.5, 0.45), (0.5, 0.45)] { m.put(PLATE.up(0.1), block(0.40, 0.04, 0.33, 0.04), v(x, 0.12, z)).cut(PLATE.up(-0.9), block(0.29, 0.04, 0.22, 0.03), v(x, 0.17, z)); }
            m.put(PLATE.up(0.2), block(0.80, 0.06, 0.52, 0.10), v(0., 0.12, 1.62)).cut(mat(FIRE).up(-1.).glow(0.9), block(0.62, 0.08, 0.32, 0.08), v(0., 0.17, 1.62));
            m.put(mat(FIRE).up(-0.2).glow(1.).pat(|p| -(p.2 + 0.1) * 5. + hash2((p.0 * 14.).floor() as i32, (p.2 * 10.).floor() as i32, 4) - 0.6), block(0.60, 0.01, 0.30, 0.), v(0., 0.07, 1.62));
            for i in 0..7 { let x = -0.54 + 0.18 * i as f32; m.limb(PLATE.up(-0.2), v(x, 0.17, 1.27), v(x, 0.17, if i % 2 == 0 { 1.72 } else { 1.58 }), 0.036, 0.012).limb(PLATE.up(-0.2), v(x + 0.09, 0.17, 1.97), v(x + 0.09, 0.17, 1.72), 0.036, 0.012); }
            for z in [0.95, 2.34] { strap(m, PLATE.up(0.3), z, 0.09, 8); }
            m.limb(STEEL.up(-0.6), v(-0.35, 0.22, 0.95), v(0.35, 0.22, 0.95), 0.045, 0.045);
        }
        _ => {
            // Pale slabs, a long skull in relief, ribs folded round it.
            let pale = mt(LINEN, -1.1).pat(pits);
            slab(m, pale);
            m.put(pale.up(0.6), block(0.94, 0.05, 1.24, 0.03), v(0., 0.10, 1.3)).cut(pale.up(-0.3), block(0.82, 0.05, 1.12, 0.03), v(0., 0.15, 1.3));
            for i in 0..5 { for k in [-1., 1.] { let z = 0.42 + 0.17 * i as f32; m.limb(BONES.up(-0.9), v(0.05 * k, 0.16, z), v(0.46 * k, 0.17, z + 0.12), 0.05, 0.05).join_limb(0.03, BONES.up(-0.9), v(0.46 * k, 0.17, z + 0.12), v(0.60 * k, 0.12, z - 0.06), 0.05, 0.02); } }
            for i in 0..8 { m.put(BONES.up(-0.6), ball(0.07, 0.07, 0.05), v(0., 0.17, 0.32 + 0.12 * i as f32)); }
            m.put(BONES.up(-0.2), ball(0.36, 0.16, 0.36), v(0., 0.12, 1.86)).join(0.10, BONES.up(-0.2), block(0.20, 0.12, 0.20, 0.06), v(0., 0.15, 1.50));
            for k in [-1., 1.] { m.cut(mat(BLACK), ball(0.115, 0.12, 0.10), v(0.15 * k, 0.27, 1.80)); m.dot(v(0.15 * k, 0.20, 1.79), OUT, 0x2cc3cc, 0.8); }
            m.cut(mat(BLACK), ball(0.045, 0.08, 0.08), v(0., 0.27, 1.63));
            for i in -2..=2 { m.cut_line(BONES.up(-2.5), v(0.065 * i as f32, 0.27, 1.32), v(0.065 * i as f32, 0.27, 1.46), 0.014); }
            for (x, z) in [(-0.88, 0.12), (0.88, 0.12), (-0.88, 2.48), (0.88, 2.48)] { m.put(BRASS.up(-0.8), ball(0.06, 0.05, 0.06), v(x, 0.14, z)); }
        }
    }
}

pub fn build(m: &mut Model, f: Figure) {
    let stone = ROCK.pat(courses);
    match f {
        Figure::DoorVault => {
            slab(m, PLATE.up(-0.4).pat(pits));
            for z in [0.13, 1.30, 2.47] { strap(m, PLATE.up(0.4), z, 0.12, 6); }
            for x in [-0.88, 0.88] { m.put(PLATE.up(0.5), block(0.12, 0.05, 1.4, 0.02), v(x, 0.13, 1.3)); for i in 0..8 { m.put(STEEL.up(-0.5), ball(0.035, 0.04, 0.035), v(x, 0.18, 0.13 + 0.334 * i as f32)); } }
            // Bolts thrown into the jambs, and the wheel that draws them.
            for z in [0.72, 1.88] { for k in [-1., 1.] { m.limb(STEEL.up(-0.3), v(0.36 * k, 0.17, z), v(1.05 * k, 0.17, z), 0.065, 0.065); m.put(PLATE.up(0.1), block(0.10, 0.09, 0.11, 0.02), v(0.52 * k, 0.17, z)); } }
            m.turn(PLATE.up(0.1), Shape::Cyl(0.52, 0.04, 0.02), v(0., 0.16, 1.30), FLAT).join_turn(0., PLATE.up(0.7), Shape::Ring(0.50, 0.05), v(0., 0.20, 1.30), FLAT);
            for i in 0..12 { let a = i as f32 * TAU / 12.; m.put(BRASS.up(-0.8), ball(0.03, 0.03, 0.03), v(a.cosine() * 0.44, 0.21, 1.30 + a.sine() * 0.44)); }
            m.turn(BRASS.up(-0.1), Shape::Ring(0.31, 0.05), v(0., 0.36, 1.30), FLAT);
            for i in 0..5 { let a = i as f32 * TAU / 5. + 0.3; m.limb(BRASS.up(-0.4), v(0., 0.33, 1.30), v(a.cosine() * 0.41, 0.36, 1.30 + a.sine() * 0.41), 0.04, 0.035).join(0., BRASS, ball(0.055, 0.055, 0.055), v(a.cosine() * 0.41, 0.36, 1.30 + a.sine() * 0.41)); }
            m.put(PLATE.up(0.8), ball(0.13, 0.10, 0.13), v(0., 0.38, 1.30)).cut(mat(BLACK), ball(0.035, 0.1, 0.035), v(0., 0.47, 1.32)).cut(mat(BLACK), block(0.016, 0.1, 0.05, 0.), v(0., 0.47, 1.27));
            for x in [-0.60, 0.60] { m.put(mat(FIRE).up(-1.).glow(0.8), ball(0.05, 0.05, 0.05), v(x, 0.12, 2.18)); }
        }
        Figure::Bars => for (i, (z, a)) in [(0.55, 0.06), (1.22, -0.09), (1.88, 0.05)].into_iter().enumerate() {
            let i = i as f32;
            m.within(v(0.03 * (i - 1.), 0.16 + 0.02 * i, z), pitch(a), |m| {
                m.put(mt(WOOD, 0.5 - 0.2 * i).pat(|p| { let r = p.2 + 0.03 * (p.0 * 5.).sine(); if (r * 13.).rem_euclid(1.) < 0.16 { -1.1 } else { hash2((p.0 * 3.).floor() as i32, (r * 13.).floor() as i32, 8) * 0.8 - 0.4 } }), block(1.14, 0.06, 0.16, 0.02), V::default()).cut_turn(mt(WOOD, 1.3), block(0.1, 0.2, 0.3, 0.), v(1.18, 0., 0.05), pitch(0.3));
                for x in [-1.02, 1.02] { for z in [-0.07, 0.07] { m.put(STEEL.up(-0.4), ball(0.03, 0.04, 0.03), v(x, 0.06, z)); } }
            });
        },
        Figure::Grate => {
            let (up, across) = (STEEL.up(-1.1), STEEL.up(-0.8));
            for z in [0.42, 0.98, 1.54, 2.10] { m.put(across, block(1.05, 0.03, 0.055, 0.01), v(0., 0., z)); }
            for i in 0..7 {
                let x = -0.87 + 0.29 * i as f32;
                m.limb(up, v(x, 0.07, 0.24), v(x, 0.07, 2.7), 0.052, 0.052).join_limb(0., up.up(0.6), v(x, 0.07, 0.28), v(x, 0.07, 0.02), 0.075, 0.012);
                for z in [0.42, 0.98, 1.54, 2.10] { m.put(PLATE.up(0.8), ball(0.05, 0.05, 0.05), v(x, 0.13, z)); }
            }
        }
        Figure::Frame => {
            // One block with the way through cut out of it, dressed stones up each side, a carved lintel.
            m.put(stone.up(-0.3), block(1.42, 0.10, 1.52, 0.02), v(0., 0., 1.50)).cut(VOID, block(DOOR_W / 2., 0.5, DOOR_H, 0.), v(0., 0., 0.));
            for k in [-1., 1.] {
                for i in 0..6 { let (z, w) = (0.215 + 0.43 * i as f32, if i % 2 == 0 { 0.19 } else { 0.155 }); m.put(stone.up(0.3 * hash(i + 3)), block(w, 0.09, 0.205, 0.03), v((1.005 + w) * k, 0.08, z)); }
                m.put(stone.up(0.4), block(0.24, 0.16, 0.10, 0.03), v(1.24 * k, 0.10, 0.10));
            }
            m.put(stone.up(0.2), block(1.46, 0.13, 0.17, 0.03), v(0., 0.10, 2.80)).cut(stone.up(-0.8), block(1.30, 0.05, 0.09, 0.01), v(0., 0.23, 2.80)).join(0., stone.up(0.6), block(1.50, 0.18, 0.05, 0.02), v(0., 0.12, 2.98));
            // The company's teeth-and-crown band, and a face that has seen everyone go by.
            for i in 0..12 { let x = -1.2 + 0.218 * i as f32; if x.abs() > 0.25 { m.put(stone.up(0.5), Shape::Crystal(0.06, 0.09, 0.09, 4.), v(x, 0.20, 2.80)); } }
            m.put(stone.up(0.8), ball(0.22, 0.16, 0.24), v(0., 0.18, 2.78)).join(0.04, stone.up(0.8), block(0.12, 0.10, 0.10, 0.04), v(0., 0.22, 2.60));
            for k in [-1., 1.] { m.cut(mat(BLACK), ball(0.065, 0.08, 0.05), v(0.09 * k, 0.33, 2.80)); }
            m.cut(mat(BLACK), block(0.08, 0.1, 0.02, 0.), v(0., 0.33, 2.60));
        }
        _ => door(m, f),
    }
}

/// Round the way in to a stair, one unit wide: iron plates up each side, wedges over it, and the one in the middle that holds them.
pub fn arch(m: &mut Model) {
    const HALF: f32 = 0.48;
    const SPRINGS: f32 = 1.52;
    let iron = mat(DARK_IRON).up(1.6);
    for k in [-1., 1.] {
        for i in 0..5u32 { let w = if i % 2 == 0 { 0.13 } else { 0.095 }; m.put(iron.up(0.4 * hash(i + 11)), block(w, 0.08, 0.145, 0.02), v((HALF + w) * k, 0.03, 0.155 + 0.305 * i as f32)); }
        m.put(iron.up(0.5), block(0.17, 0.11, 0.05, 0.02), v((HALF + 0.12) * k, 0.05, SPRINGS));
    }
    // Four wedges a side, and behind them what fills the corners.
    m.put(iron.up(-0.7), block(0.66, 0.05, 0.32, 0.01), v(0., 0.0, SPRINGS + 0.32)).cut_turn(VOID, Shape::Cyl(HALF, 0.5, 0.), v(0., 0., SPRINGS), FLAT);
    for i in 0..9 {
        let a = std::f32::consts::PI * (i as f32 + 0.5) / 9.;
        let key = i == 4;
        m.turn(if key { iron.up(0.9) } else { iron.up(0.35 * hash(i as u32 + 23)) }, block(if key { 0.16 } else { 0.115 }, if key { 0.12 } else { 0.08 }, 0.072, 0.015), v(a.cosine() * (HALF + 0.12), if key { 0.06 } else { 0.03 }, SPRINGS + a.sine() * (HALF + 0.12)), pitch(-a));
    }
}
