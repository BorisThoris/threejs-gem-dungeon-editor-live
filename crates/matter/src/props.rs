//! Furniture, hazards, loot and what hangs on walls. In here x is right, y towards the viewer, z up, and wall pieces have
//! the wall's face at y = 0; `crate::figure` turns them so that they face x.

use crate::same::Same;
use crate::foes::{BONES, HOT, SHADE};
use crate::palette::*;
use crate::rig::{axe, spear, sword};
use crate::sdf::*;
use crate::{Act, Figure, Stuff, Zone};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How high the top of a ledge is.
pub const LEDGE: f32 = 1.3;
const SOUTH: V = v(0., 1., 0.);
const UP: V = v(0., 0., 1.);
const FLAME: Mat = mat(FIRE).glow(1.);
/// Things set into the floor sit at floor brightness, so they read as part of it.
const SLAB: Mat = mat(STONE).up(-1.2);
fn polar(a: f32, r: f32, z: f32) -> V { v(a.cosine() * r, a.sine() * r, z) }
/// Straight planks running along x: grain, gaps every `1 / n`.
fn grain(p: V) -> f32 { let k = (p.2 * 7.).floor(); if (p.2 * 7.).fract() < 0.16 { -1.6 } else { hash2(k as i32, (p.0 * 2.5 + p.1 * 2.5).floor() as i32, 5) * 1.2 - 0.6 } }
fn staves(p: V) -> f32 { let a = p.1.arctangent2(p.0) * 14. / TAU; if (a - a.round()).abs() > 0.40 { -1. } else { hash2(a.round() as i32, 0, 9) * 0.6 - 0.3 } }
/// Pits and speckle for dressed stone.
fn pitted(p: V) -> f32 { let q = p * 11.; let h = hash2((q.0 + q.2 * 3.).floor() as i32, (q.1 + q.2 * 7.).floor() as i32, 21); if h > 0.93 { -1. } else if h < 0.05 { 0.7 } else { 0. } }

/// What was turned on a wheel: rings that the fingers left, and a darker foot that the glaze did not run down to.
fn thrown(p: V) -> f32 { let h = hash2((p.1.arctangent2(p.0) * 6.).floor() as i32, (p.2 * 40.).floor() as i32, 13); (p.2 * 95.).sine() * 0.25 + if p.2 < -0.10 + 0.02 * (p.1.arctangent2(p.0) * 3.).sine() { -1.1 } else { 0. } + if h > 0.9 { -0.5 } else { 0. } }
/// Leather that has been carried for years: creased, rubbed pale here and there, and no two hands' breadths of it alike.
fn worn(p: V) -> f32 {
    let (x, y) = (p.0 + p.2 * 0.7, p.1 - p.2 * 0.6);
    let crease = ((x * 13. + (y * 7.).sine() * 1.7).sine() * (y * 11. + (x * 5.).sine() * 2.).sine()).abs();
    let h = hash2((p.0 * 23.).floor() as i32 + (p.2 * 23.).floor() as i32 * 31, (p.1 * 23.).floor() as i32, 17);
    (if crease < 0.05 { -0.8 } else { 0. }) + h * 0.7 - 0.35
}
/// A thread that goes in and out along a hem.
fn sewn(p: V) -> bool { (p.2 * 15.).rem_euclid(1.) < 0.42 && p.0 > 0.012 && p.1.abs() < 0.017 }
static THREAD: Seam = Seam { runs: sewn, rgb: [0x9c, 0x7c, 0x58], stuff: Stuff::Cloth, glow: 0 };
/// What a satchel holds, and the satchel: one looks at them from as near as at one's own hands.
pub(crate) fn carried(f: Figure) -> bool { use Figure::*; matches!(f, Satchel | Potion0 | Potion1 | Potion2 | Potion3 | Scroll | Ward | Bomb | Rattle | Snare) }
/// The leather folds shut when it is on a back. Local x is towards the wearer.
pub(crate) fn worn_satchel(m: &mut Model) {
    let hide = HIDE.up(-1.7).pat(worn);
    let straps = HIDE.up(-2.2).pat(worn);
    m.put(hide, block(0.135, 0.305, 0.31, 0.075), v(0., 0., -0.02));
    m.put(hide.up(0.30).seam(&THREAD), block(0.055, 0.294, 0.165, 0.035), v(-0.115, 0., 0.13));
    for side in [-1., 1.] {
        let y = side * 0.163;
        // A loop round each shoulder, and two cinches over the flap.
        let points = [v(-0.05, y, 0.29), v(0.20, y, 0.40), v(0.39, y, 0.32), v(0.43, y, 0.18), v(0.40, y, -0.14), v(0.12, y, -0.27)];
        for p in points.windows(2) { m.limb(straps, p[0], p[1], 0.028, 0.028); }
        m.put(straps, block(0.013, 0.031, 0.13, 0.005), v(-0.172, y, 0.06));
        m.put(BRASS.up(-1.2), block(0.019, 0.040, 0.023, 0.006), v(-0.178, y, -0.028));
    }
}

/// Open, with its mouth to the viewer: soft walls that sag between the corners, and the flap thrown back over the far one.
/// Its inside is as wide as `tuning::bags` says, three places deep and four across.
fn satchel(m: &mut Model) {
    let hide = HIDE.up(-1.7).pat(worn);
    m.put(hide, block(0.67, 0.52, 0.085, 0.07), v(0., 0., 0.085)).cut(HIDE.up(-2.4).pat(worn), block(0.622, 0.468, 0.12, 0.035), v(0., 0., 0.165));
    // The hem of the mouth: it stands at the corners and hangs between them, a little otherwise on every side.
    let hem = HIDE.up(-1.1).pat(worn).seam(&THREAD);
    let c = [v(-0.635, 0.485, 0.215), v(0.635, 0.485, 0.205), v(0.635, -0.485, 0.225), v(-0.635, -0.485, 0.22)];
    for (i, (sag, out)) in [(0.055, 0.03), (0.06, 0.02), (0.03, 0.0), (0.05, 0.035)].into_iter().enumerate() {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        let way = v(a.0 + b.0, a.1 + b.1, 0.).norm();
        let at = |t: f32| { let k = 4. * t * (1. - t); let p = a * (1. - t) + b * t; p + way * (out * k) + v(0., 0., -sag * k) };
        for n in 0..5 { let (p, q) = (at(n as f32 / 5.), at((n + 1) as f32 / 5.)); m.limb(hem, p, q, 0.032, 0.032); let low = |p: V| v(p.0, p.1, 0.10); m.limb(hide, low(p), low(q), 0.05, 0.05); }
    }
    // The flap: over the far hem, down to the floor, and out over it, its soft side up. Its end curls.
    let suede = HIDE.up(-0.9).pat(worn);
    let flap: [(f32, f32, f32); 5] = [(-0.50, 0.205, 0.60), (-0.62, 0.135, 0.60), (-0.76, 0.045, 0.59), (-0.92, 0.030, 0.54), (-1.02, 0.055, 0.44)];
    for w in flap.windows(2) {
        let ((y0, z0, a), (y1, z1, b)) = (w[0], w[1]);
        let lean = (z1 - z0).arctangent2(y0 - y1);
        m.turn(suede, block((a + b) * 0.5, (y0 - y1).hypotenuse(z1 - z0) * 0.5 + 0.02, 0.018, 0.012), v(0., (y0 + y1) * 0.5, (z0 + z1) * 0.5), roll(lean));
        // Two straps are sewn along it, and hang over its end.
        for x in [-0.30, 0.30] { m.turn(HIDE.up(-1.9).pat(worn), block(0.045, (y0 - y1).hypotenuse(z1 - z0) * 0.5 + 0.02, 0.014, 0.008), v(x, (y0 + y1) * 0.5, (z0 + z1) * 0.5 + 0.024), roll(lean)); }
    }
    for x in [-0.30, 0.30] {
        // The buckle that belongs to each, on the near side: a frame and its tongue.
        m.put(HIDE.up(-2.).pat(worn), block(0.045, 0.012, 0.06, 0.005), v(x, 0.545, 0.095));
        let b = BRASS.up(-1.7).thin();
        for (p, q) in [((-0.06, 0.055), (0.06, 0.055)), ((0.06, 0.055), (0.06, 0.125)), ((0.06, 0.125), (-0.06, 0.125)), ((-0.06, 0.125), (-0.06, 0.055)), ((0., 0.055), (0., 0.13))] { m.limb(b, v(x + p.0, 0.565, p.1), v(x + q.0, 0.565, q.1), 0.012, 0.012); }
    }
    // The strap it is carried by lies as it fell, from one side round to the other corner.
    let strap = HIDE.up(-1.5).pat(worn);
    let way = [v(0.66, -0.30, 0.15), v(0.75, -0.22, 0.04), v(0.86, 0.00, 0.025), v(0.84, 0.24, 0.025), v(0.76, 0.46, 0.025), v(0.62, 0.64, 0.025), v(0.40, 0.70, 0.025), v(0.20, 0.66, 0.025)];
    for w in way.windows(2) { m.limb(strap, w[0], w[1], 0.026, 0.026); }
}

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    use Figure::*;
    let stone = ROCK.pat(pitted);
    // Things that open, or go down under a foot.
    let open = if act == Act::Open { smooth(0., 1., t) } else { 0. };
    let look = |first: Figure| f as u32 - first as u32;
    match f {
        // ------------------------------------------------------ furniture
        Pillar => {
            m.put(stone.up(-0.3), block(0.42, 0.42, 0.10, 0.03), v(0., 0., 0.10)).join(0., stone, block(0.36, 0.36, 0.06, 0.03), v(0., 0., 0.25));
            m.put(stone, Shape::Cyl(0.27, 0.66, 0.02), v(0., 0., 0.95));
            for i in 0..8 { m.cut(stone.up(-1.), Shape::Cyl(0.045, 1., 0.), polar(i as f32 * TAU / 8. + 0.2, 0.29, 0.95)); }
            m.put(stone.up(-0.5), Shape::Ring(0.27, 0.05), v(0., 0., 1.55)).join(0., stone, block(0.36, 0.36, 0.07, 0.03), v(0., 0., 1.64)).join(0., stone.up(0.2), block(0.40, 0.36, 0.07, 0.03), v(0., 0., 1.76)).cut(stone.up(-1.), block(0.30, 0.26, 0.02, 0.), v(0., 0., 1.84)).join(0., stone.up(0.1), block(0.26, 0.22, 0.05, 0.02), v(0., 0., 1.80));
        }
        Barrel => {
            let wood = mat(WOOD).up(0.2).pat(staves);
            m.put(wood, Shape::Cone(0.28, 0.35, 0.20), v(0., 0., 0.20)).join(0.05, wood, Shape::Cone(0.35, 0.28, 0.20), v(0., 0., 0.60));
            m.put(mt(WOOD, 0.1).pat(|p| if (p.0 * 7.).fract().abs() < 0.2 { -1.4 } else { 0. }), Shape::Cyl(0.245, 0.02, 0.), v(0., 0., 0.795));
            for (z, r) in [(0.14, 0.32), (0.62, 0.335)] { m.put(PLATE.up(0.3), Shape::Cyl(r, 0.035, 0.01), v(0., 0., z)); }
        }
        Crate => {
            let wood = mat(WOOD).pat(|p| if p.2 > 0.32 { if (p.0 * 5.5 + 0.5).rem_euclid(1.) < 0.17 { -1.4 } else { 0.2 } } else { grain(p) });
            m.put(wood.up(-0.3), block(0.36, 0.36, 0.36, 0.01), v(0., 0., 0.37));
            for (a, b) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] { m.put(mt(WOOD, 0.6), block(0.055, 0.055, 0.36, 0.015), v(0.35 * a, 0.35 * b, 0.36)); }
            for z in [0.06, 0.68] { for k in [-1., 1.] { m.put(mt(WOOD, 0.8), block(0.38, 0.045, 0.055, 0.015), v(0., 0.36 * k, z)).join(0., mt(WOOD, 0.8), block(0.045, 0.38, 0.055, 0.015), v(0.36 * k, 0., z)); } }
            m.limb(mt(WOOD, 0.5), v(-0.30, 0.38, 0.12), v(0.30, 0.38, 0.62), 0.045, 0.045);
        }
        Urn => {
            let clay = mat(RUST).up(-0.2).pat(|p| if (0.02..0.10).contains(&p.2) || (p.2 + 0.05).abs() < 0.03 && (p.1.arctangent2(p.0) * 5.).sine() > 0. { 1.3 } else { 0. });
            m.put(clay, ball(0.27, 0.27, 0.27), v(0., 0., 0.33)).join(0.06, clay, Shape::Cone(0.17, 0.13, 0.05), v(0., 0., 0.05)).join(0.06, clay, Shape::Cone(0.13, 0.15, 0.07), v(0., 0., 0.62)).join(0.02, clay.up(0.5), Shape::Ring(0.15, 0.035), v(0., 0., 0.70)).cut(SHADE, Shape::Cyl(0.11, 0.1, 0.), v(0., 0., 0.74));
            for k in [-1., 1.] { m.turn(clay, Shape::Ring(0.09, 0.028), v(0.24 * k, 0., 0.50), roll(FRAC_PI_2)); }
        }
        Statue => {
            // A foreman nobody remembers, both hands on his hammer.
            m.put(stone.up(-0.5), block(0.38, 0.36, 0.13, 0.02), v(0., 0., 0.13)).join(0., stone.up(0.1), block(0.33, 0.31, 0.04, 0.01), v(0., 0., 0.29));
            m.put(stone, Shape::Cloth(Cloth { h: 0.80, top: 0.16, hem: 0.26, folds: 6., deep: 0.045, ..Cloth::PLAIN }), v(0., 0., 1.12));
            m.put(stone.up(0.2), Shape::Cloth(Cloth { h: 0.34, top: 0.15, hem: 0.31, folds: 4., deep: 0.02, ..Cloth::PLAIN }), v(0., 0., 1.17));
            m.put(stone.up(0.4), ball(0.22, 0.21, 0.22), v(0., 0., 1.36)).join_limb(0.08, stone.up(0.4), v(0., -0.08, 1.46), v(0., -0.20, 1.58), 0.11, 0.03).cut(stone.up(-2.2), ball(0.14, 0.14, 0.14), v(0., 0.20, 1.33));
            m.put(stone.up(0.2), ball(0.10, 0.09, 0.11), v(0., 0.09, 1.31));
            for k in [-1., 1.] { m.limb(stone.up(0.4), v(0.25 * k, 0.02, 1.02), v(0.05 * k, 0.29, 0.90), 0.085, 0.07); }
            m.limb(stone.up(0.1), v(0., 0.30, 0.36), v(0., 0.30, 0.90), 0.04, 0.04).join(0., stone.up(0.5), block(0.17, 0.09, 0.09, 0.02), v(0., 0.30, 0.42));
        }
        Table => {
            for (a, b) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] { m.put(mt(WOOD, -0.6), block(0.05, 0.05, 0.24, 0.01), v(0.38 * a, 0.28 * b, 0.24)); }
            m.put(mt(WOOD, 0.1).pat(|p| if (p.1 * 7. + 0.5).fract().abs() < 0.17 { -1.5 } else { hash2((p.1 * 7. + 0.5).floor() as i32, (p.0 * 3.).floor() as i32, 2) * 1.2 - 0.8 }), block(0.47, 0.36, 0.045, 0.015), v(0., 0., 0.52));
            m.put(mt(BONE, 0.3), block(0.13, 0.09, 0.012, 0.), v(0.12, 0.10, 0.575)).dot(v(0.08, 0.08, 0.59), UP, 0x5f4c48, 0.).dot(v(0.16, 0.12, 0.59), UP, 0x5f4c48, 0.);
            m.put(PLATE, Shape::Cyl(0.075, 0.07, 0.01), v(-0.28, 0.14, 0.63)).cut(SHADE, Shape::Cyl(0.05, 0.05, 0.), v(-0.28, 0.14, 0.70));
            m.put(mt(LINEN, 0.6), Shape::Cyl(0.04, 0.08, 0.01), v(-0.10, -0.18, 0.64)).join(0., FLAME.up(1.), ball(0.028, 0.028, 0.05), v(-0.10, -0.18, 0.76));
        }
        Stand => {
            m.put(mt(WOOD, -0.4), Shape::Cone(0.30, 0.22, 0.07), v(0., 0., 0.07)).join(0., mt(WOOD, -0.2), Shape::Cyl(0.10, 0.28, 0.01), v(0., 0., 0.35)).join(0., mt(WOOD, 0.3), Shape::Cyl(0.32, 0.04, 0.02), v(0., 0., 0.66));
            m.put(mt(RED, -1.4), Shape::Cloth(Cloth { h: 0.30, top: 0.33, hem: 0.36, flat: 1., folds: 8., deep: 0.03, rag: 0., ..Cloth::PLAIN }), v(0., 0., 0.74));
            m.put(BRASS, Shape::Ring(0.345, 0.018), v(0., 0., 0.73));
        }
        Plinth => {
            m.put(stone.up(-0.4), block(0.40, 0.40, 0.08, 0.02), v(0., 0., 0.08)).join(0., stone, block(0.31, 0.31, 0.26, 0.02), v(0., 0., 0.42)).join(0., stone, block(0.38, 0.38, 0.07, 0.02), v(0., 0., 0.74));
            m.cut(stone.up(-1.5), block(0.20, 0.06, 0.15, 0.01), v(0., 0.36, 0.42)).join(0., mat(GEM).up(-1.).glow(0.5), Shape::Crystal(0.055, 0.09, 0.09, 4.), v(0., 0.31, 0.42));
            m.put(BRASS.up(-0.8), Shape::Ring(0.25, 0.025), v(0., 0., 0.81));
        }
        Lectern => {
            m.put(mt(WOOD, -0.4), block(0.26, 0.20, 0.05, 0.02), v(0., 0., 0.05)).join(0., mt(WOOD, -0.1), block(0.08, 0.08, 0.36, 0.02), v(0., 0., 0.42));
            m.within(v(0., 0.02, 0.86), roll(0.55), |m| {
                m.put(mt(WOOD, 0.3), block(0.32, 0.22, 0.035, 0.01), V::default());
                for k in [-1., 1.] { m.turn(mt(BONE, 0.4).pat(|p| if (p.1 * 22.).fract().abs() < 0.32 && p.0.abs() < 0.10 { -1.3 } else { 0. }), block(0.135, 0.17, 0.025, 0.01), v(0.14 * k, 0., 0.06), pitch(-0.16 * k)); }
                m.put(mt(RED, 0.), block(0.018, 0.21, 0.012, 0.), v(0.03, 0.05, 0.10));
            });
        }
        Nest => {
            for i in 0..34u32 {
                let (a, r) = (i as f32 * 2.4, 0.30 + 0.13 * hash(i));
                let p = polar(a, r, 0.05 + 0.13 * hash(i + 50));
                let d = polar(a + FRAC_PI_2 + hash(i + 9) - 0.5, 0.19, 0.12 * hash(i + 77) - 0.05);
                let tone = if i % 7 == 0 { mt(BONE, -0.3) } else if i % 5 == 0 { mt(DRAB, 0.) } else { mt(WOOD, hash(i + 3) * 1.6 - 0.8) };
                m.limb(tone.thin(), p - d, p + d, 0.035, 0.025);
            }
            m.put(mt(DRAB, -1.), Shape::Cyl(0.32, 0.03, 0.02), v(0., 0., 0.03));
        }
        // The basket is one that nobody has put coals in.
        Brazier | Basket => {
            for i in 0..3 { let a = i as f32 * TAU / 3. + 0.5; m.limb(PLATE.up(-0.2), polar(a, 0.12, 0.55), polar(a, 0.33, 0.03), 0.045, 0.035); }
            m.put(PLATE.up(-0.3), Shape::Ring(0.22, 0.022), v(0., 0., 0.26));
            m.put(PLATE.up(0.2), Shape::Cone(0.17, 0.35, 0.13), v(0., 0., 0.62)).join(0., PLATE.up(0.7), Shape::Ring(0.34, 0.038), v(0., 0., 0.75)).cut(SHADE, Shape::Cone(0.10, 0.31, 0.10), v(0., 0., 0.74));
            for i in 0..if f == Basket { 0 } else { 9u32 } { let a = i as f32 * 2.4; m.put(if m.lit && i % 3 != 0 { mat(FIRE).up(-0.6).glow(0.9) } else { mt(BLACK, 1.5) }, Shape::Rock(v(0.09, 0.09, 0.08), i), polar(a, 0.05 + 0.024 * i as f32, 0.74)); }
            if m.flames && m.lit { flame(m, v(0., 0., 0.76), 1., t); }
        }
        Font => {
            m.put(stone.up(-0.4), Shape::Cyl(0.30, 0.07, 0.02), v(0., 0., 0.07)).join(0.04, stone, Shape::Cyl(0.13, 0.22, 0.02), v(0., 0., 0.30));
            m.put(stone.up(0.2), Shape::Cone(0.20, 0.42, 0.14), v(0., 0., 0.60)).join(0., stone.up(0.5), Shape::Cyl(0.43, 0.045, 0.02), v(0., 0., 0.76)).cut(stone.up(-1.6), Shape::Cyl(0.34, 0.10, 0.01), v(0., 0., 0.84));
            let water = |up: f32| if m.lit { mt(TEAL, up).glow(0.35) } else { stone.up(-1.8) };
            let (deep, ring) = (water(0.7), water(1.5));
            m.put(deep, Shape::Cyl(0.345, 0.02, 0.), v(0., 0., 0.755)).put(ring, Shape::Ring(0.11, 0.012), v(0., 0., 0.778)).put(ring, Shape::Ring(0.25, 0.012), v(0., 0., 0.778));
        }
        Chest => {
            let wood = mat(WOOD).up(0.3).pat(grain);
            m.put(wood, block(0.40, 0.27, 0.19, 0.02), v(0., 0., 0.20));
            m.cut(SHADE, block(0.34, 0.21, 0.16, 0.), v(0., 0., 0.38));
            for i in 0..9u32 { m.put(BRASS, Shape::Cyl(0.06, 0.018, 0.), v(hash(i) * 0.5 - 0.25, hash(i + 20) * 0.28 - 0.14, 0.25 + 0.03 * hash(i + 4))); }
            m.dot(v(0.1, 0., 0.30), UP, HOT, 0.8);
            for x in [-0.36, 0., 0.36] { m.put(PLATE.up(0.5), block(0.045, 0.285, 0.20, 0.01), v(x, 0., 0.20)).cut(SHADE, block(0.46, 0.21, 0.2, 0.), v(0., 0., 0.42)); }
            m.within(v(0., -0.27, 0.39), roll(1.75 * open), |m| {
                m.turn(wood, Shape::Cyl(0.27, 0.40, 0.02), v(0., 0.27, 0.), pitch(FRAC_PI_2)).cut(wood.up(-1.6), block(0.6, 0.6, 0.30, 0.), v(0., 0.27, -0.30));
                for x in [-0.36, 0., 0.36] { m.turn(PLATE.up(0.5), Shape::Cyl(0.285, 0.045, 0.01), v(x, 0.27, 0.), pitch(FRAC_PI_2)).cut(PLATE, block(0.6, 0.6, 0.30, 0.), v(0., 0.27, -0.30)); }
                m.put(BRASS, block(0.075, 0.035, 0.09, 0.02), v(0., 0.56, -0.03)).dot(v(0., 0.60, -0.04), SOUTH, INK, 0.);
            });
        }
        Bones0 | Bones1 | Bones2 | Bones3 => {
            let kind = look(Bones0);
            let b = |i: u32| hash(i + kind * 91 + 7);
            for i in 0..4 + kind % 3 { let (c, a) = (v(b(i) * 0.6 - 0.3, b(i + 10) * 0.5 - 0.25, 0.04), b(i + 20) * PI); let d = v(a.cosine(), a.sine(), 0.) * 0.13; let k = BONES.up(-0.8 + 0.6 * b(i + 30)).thin(); m.limb(k, c - d, c + d, 0.032, 0.032).join(0., k, orb(0.05), c - d).join(0., k, orb(0.05), c + d); }
            if kind % 2 == 0 { m.within(v(0.12 - 0.2 * b(3), 0.05, 0.13), yaw(1.2 + b(5)), |m| { m.put(BONES, ball(0.16, 0.14, 0.14), V::default()).join(0.03, BONES, block(0.07, 0.08, 0.05, 0.02), v(0.10, 0., -0.08)); for y in [-0.06, 0.06] { m.join(0., SHADE, orb(0.045), v(0.13, y, 0.0)); } }); }
            else { for i in 0..3 { m.turn(BONES.up(-0.5).thin(), Shape::Ring(0.12, 0.025), v(-0.14 + 0.09 * i as f32, 0.02, 0.05), pitch(1.2)); } }
        }
        Rubble0 | Rubble1 | Rubble2 | Rubble3 => { let kind = look(Rubble0); for i in 0..5 + kind { let h = |k: u32| hash(i * 13 + kind * 57 + k); let r = 0.09 + 0.15 * h(1) * h(2); let a = h(3) * TAU; m.put(stone.up(h(9) - 0.7), Shape::Rock(v(r * 1.25, r * 1.1, r), i * 7 + kind), polar(a, 0.34 * h(4), r * 0.55)); } }
        Mushroom0 | Mushroom1 | Mushroom2 | Mushroom3 => {
            let kind = look(Mushroom0);
            let (cap, glow): (Ramp, f32) = [(TEAL, 0.55), (RED, 0.), (VIOLET, 0.35), (DRAB, 0.)][kind as usize];
            for i in 0..3 + kind % 3 {
                let h = |k: u32| hash(i * 17 + kind * 41 + k);
                let (p, z, r) = (v(0.5 * h(1) - 0.25, 0.4 * h(2) - 0.2, 0.), 0.12 + 0.22 * h(3), 0.07 + 0.09 * h(4));
                m.limb(mt(BONE, -0.6), p, p + v(0.03, 0., z), 0.035, 0.028);
                m.put(Mat { glow, ..mt(cap, 0.7) }, ball(r, r, r * 0.65), p + v(0.03, 0., z)).cut(mt(BONE, -1.5), block(0.3, 0.3, 0.2, 0.), p + v(0., 0., z - 0.215));
                if kind != 3 { m.dot(p + v(0.02, 0.03, z + r * 0.6), UP, 0xf8f0d2, glow).dot(p + v(0.03 + r * 0.6, 0.02, z + r * 0.4), v(0.5, 0., 1.), 0xf8f0d2, glow); }
            }
        }
        // -------------------------------------------- hazards, set into the floor
        Spikes => {
            // A plate flush with the floor, and the spears that come up through it.
            m.put(PLATE.up(-1.3).pat(|p| if p.0.abs() > 0.43 || p.1.abs() > 0.42 { 0.9 } else { 0. }), block(0.48, 0.47, 0.10, 0.015), v(0., 0., -0.08));
            let hole = |i: i32| v(-0.315 + 0.21 * (i % 4) as f32, -0.27 + 0.27 * (i / 4) as f32, 0.);
            for i in 0..12 { m.cut(PIT, Shape::Cyl(0.062, 0.3, 0.), hole(i)); }
            for (x, y) in [(-0.44, -0.43), (0.44, -0.43), (-0.44, 0.43), (0.44, 0.43)] { m.dot(v(x, y, 0.02), UP, 0xb09a83, 0.); }
            m.on(Zone::Held);
            for i in 0..12 {
                let long = 0.80 * (0.9 + 0.2 * hash(i as u32));
                let h = hole(i) - v(0., 0., (long + 0.02) * (1. - open));
                m.limb(STEEL.up(0.2), h, h + v(0., 0., long - 0.22), 0.042, 0.042).join_limb(0., STEEL.up(1.), h + v(0., 0., long - 0.24), h + v(0., 0., long), 0.055, 0.008);
                if hash(i as u32 + 40) > 0.6 { m.join(0., mt(RED, -0.6), Shape::Cyl(0.045, 0.05, 0.), h + v(0., 0., long - 0.2)); }
            }
        }
        DartPlate => {
            let z = 0.045 - 0.075 * open;
            m.put(SLAB.up(-0.8), block(0.44, 0.42, 0.10, 0.01), v(0., 0., -0.09)).cut(SHADE, block(0.32, 0.30, 0.1, 0.), v(0., 0., 0.02));
            m.put(SLAB.up(0.5).pat(pitted), block(0.29, 0.27, 0.08, 0.02), v(0., 0., z - 0.08)).cut(SLAB.up(-1.2), Shape::Cyl(0.085, 0.02, 0.), v(0., 0., z)).cut(SLAB.up(-1.2), block(0.17, 0.018, 0.02, 0.), v(0., 0., z)).cut(SLAB.up(-1.2), block(0.018, 0.15, 0.02, 0.), v(0., 0., z));
        }
        PlateFace => crate::plates::face(m, (act == Act::Open).then_some(t)),
        Plate | PuzzlePlate => {
            let z = if f == Plate { 0.05 - 0.085 * open } else { crate::plates::height(open) };
            m.put(SLAB.up(-0.9), block(0.47, 0.46, 0.10, 0.02), v(0., 0., -0.09)).cut(SHADE, block(0.41, 0.40, 0.12, 0.02), v(0., 0., 0.05));
            m.put(mt(IRON, -1.4).pat(|p| if p.0.abs() > 0.29 || p.1.abs() > 0.28 { 0.8 } else { 0. }), block(0.38, 0.37, 0.10, 0.03), v(0., 0., z - 0.1));
            if f == PuzzlePlate { crate::plates::groove(m, z); }
        }
        Web => {
            let silk = mt(LINEN, -0.4).flat(0.3).thin();
            let arm = |i: i32| i as f32 * TAU / 6. + 0.26;
            let far = |i: i32| [0.52, 0.44, 0.50, 0.47, 0.53, 0.43][i.rem_euclid(6) as usize];
            for i in 0..6 { m.limb(silk, v(0., 0., 0.03), polar(arm(i), far(i), 0.03), 0.008, 0.008); }
            for (k, r) in [0.42, 0.88].into_iter().enumerate() { for i in 0..6 { if (i + 2 * k as i32) % 5 != 3 {
                let (a, b) = (polar(arm(i), far(i) * r, 0.03), polar(arm(i + 1), far(i + 1) * r, 0.03));
                let sag = a.lerp(b, 0.5) * 0.86;
                m.limb(silk.up(-0.9), a, sag, 0.007, 0.007).join_limb(0., silk.up(-0.9), sag, b, 0.007, 0.007);
            } } }
        }
        // ------------------------------------------------------ devices and loot
        Snare => {
            for (r, z) in [(0.30, 0.02), (0.23, 0.035), (0.17, 0.05)] { m.put(STEEL.up(-1.).thin(), Shape::Ring(r, 0.016), v(0., 0., z)); }
            for i in 0..8 { let a = i as f32 * TAU / 8.; m.limb(STEEL.thin(), polar(a, 0.28, 0.03), polar(a + 0.2, 0.33, 0.12), 0.02, 0.006); }
            m.limb(mt(WOOD, 0.4), v(0.28, 0.10, 0.), v(0.32, 0.12, 0.20), 0.035, 0.035);
        }
        Rattle => {
            let bag = mat(LEATHER).up(-0.2).pat(worn);
            m.put(bag, ball(0.19, 0.18, 0.17), v(0., 0., 0.16)).join_limb(0.05, bag, v(0., 0., 0.28), v(0.02, 0., 0.40), 0.05, 0.09).join(0., mt(BONE, 0.), Shape::Ring(0.06, 0.025), v(0., 0., 0.32));
            for i in 0..4 { let a = i as f32 * 1.2 - 0.2; m.limb(PLATE.up(0.8).thin(), polar(a, 0.15, 0.24), polar(a, 0.25, 0.06), 0.03, 0.035); }
        }
        Bomb => {
            m.put(mt(DARK_IRON, -1.5).spec(3.5), orb(0.22), v(0., 0., 0.22)).join(0., mt(DARK_IRON, 0.6), Shape::Cyl(0.075, 0.04, 0.01), v(0., 0., 0.44));
            let tip = v(0.10, 0., 0.64);
            m.limb(mt(DRAB, 0.8).thin(), v(0., 0., 0.46), tip, 0.024, 0.02);
            if m.flames && m.lit {
                let k = 1. + 0.2 * (t * TAU).sine();
                m.put(FLAME.up(1.5), orb(0.065 * k), tip);
                for i in 0..5 { let a = i as f32 * TAU / 5. + t * 4.; m.limb(FLAME, tip, tip + v(a.cosine() * 0.17 * k, 0.03, a.sine() * 0.17 * k), 0.018, 0.012); }
            }
        }
        Ward => {
            m.put(mat(STONE).up(0.2).pat(pitted), block(0.17, 0.10, 0.27, 0.05), v(0., 0., 0.26)).join(0.03, stone.up(-0.3), Shape::Rock(v(0.26, 0.20, 0.09), 3), v(0., 0., 0.04));
            // The rune is ether let into the stone: it stands a hair out of it, and has light and dark like all else.
            let rune = mat(ETHER).up(-0.3).pat(|p| hash2((p.2 * 38.).floor() as i32, (p.0 * 38.).floor() as i32, 3) * 1.4 - 0.7).glow(0.4);
            for (a, b) in [((0., 0.18), (0., 0.45)), ((0., 0.45), (-0.11, 0.31)), ((0., 0.45), (0.11, 0.31)), ((-0.06, 0.20), (0.06, 0.20))] { m.limb(rune, v(a.0, 0.096, a.1), v(b.0, 0.096, b.1), 0.026, 0.022); }
        }
        Gem => { m.within(v(0., 0., 0.38), yaw(t * TAU), |m| gem_stone(m, 0.25)); }
        Key => { m.within(v(0., 0., 0.30), yaw(t * TAU), |m| {
            let b = BRASS.up(0.4).thin();
            m.turn(b, Shape::Ring(0.12, 0.034), v(0., 0., 0.17), roll(FRAC_PI_2)).join_limb(0., b, v(0., 0., 0.06), v(0., 0., -0.26), 0.035, 0.035).join(0., b, block(0.055, 0.025, 0.028, 0.), v(0.07, 0., -0.23)).join(0., b, block(0.045, 0.025, 0.025, 0.), v(0.06, 0., -0.14)).join(0., b, Shape::Ring(0.05, 0.02), v(0., 0., 0.05));
        }); }
        Oil => {
            let tin = PLATE.up(0.8);
            m.put(tin, Shape::Cyl(0.17, 0.15, 0.03), v(0., 0., 0.16)).join(0.03, tin, Shape::Cone(0.16, 0.05, 0.05), v(0., 0., 0.35)).join_limb(0.02, tin, v(0.05, 0., 0.33), v(0.24, 0., 0.50), 0.035, 0.022);
            m.turn(tin.thin(), Shape::Ring(0.10, 0.022), v(-0.19, 0., 0.20), roll(FRAC_PI_2)).put(mt(GOLD, 0.), Shape::Cyl(0.178, 0.045, 0.), v(0., 0., 0.16)).dot(v(0., 0.18, 0.17), SOUTH, 0xf0701f, 0.5);
        }
        Potion0 | Potion1 | Potion2 | Potion3 => {
            let kind = look(Potion0);
            // Fired clay whatever its colour, which is another on every run and says nothing about what a flask weighs.
            let ink = [mt(LINEN, -0.5), mt(GOLD, 0.2), mt(VIOLET, 0.), mt(MOSS, 0.9)][kind as usize].of(Stuff::Brick).pat(thrown);
            m.put(ink, orb(0.17), v(0., 0., 0.17)).join(0., mt(IRON, 1.), Shape::Cyl(0.065, 0.07, 0.01), v(0., 0., 0.37)).join(0., mt(IRON, 1.), Shape::Ring(0.07, 0.022), v(0., 0., 0.42));
            m.put(mt(DRAB, 0.6), Shape::Cyl(0.05, 0.05, 0.01), v(0., 0., 0.48));
        }
        Scroll => {
            let e = 0.24;
            // Paper, in layers, and brown at the edges.
            m.limb(mt(BONE, -0.1).pat(|p| { let n = (p.1.arctangent2(p.0) * 2.5 + p.2 * 3.).floor() as i32; hash2(n, (p.2 * 14.).floor() as i32, 5) * 0.9 - 0.5 - if (p.2 * 31.).fract() < 0.12 { 0.5 } else { 0. } }), v(-e, 0.02, 0.09), v(e, -0.03, 0.09), 0.085, 0.085);
            for k in [-1., 1.] { m.limb(mt(WOOD, 0.4), v(e * k, 0.02 - 0.025 * (k + 1.), 0.09), v((e + 0.09) * k, 0.02 - 0.03 * (k + 1.), 0.09), 0.04, 0.045); }
            m.turn(mt(RED, 0.3), Shape::Cyl(0.095, 0.035, 0.), v(0., 0., 0.09), pitch(FRAC_PI_2));
            // A drop of wax on the band.
            m.put(mt(RED, 0.9), ball(0.045, 0.022, 0.04), v(0., 0.09, 0.115));
        }
        WSword => { m.within(v(-0.24, 0.05, 0.22), aim(v(0.8, 0., 0.42), v(0.4, 0., -0.8)), |m| sword(m, 0.9)); }
        Charges => {
            // Powder in a cow's horn, stopped with brass, and four balls that got away.
            let horn = mt(BONE, -0.5);
            let at = [v(-0.24, 0., 0.14), v(-0.05, 0., 0.12), v(0.13, 0., 0.19), v(0.24, 0., 0.33)];
            m.limb(horn.up(-0.9), at[0], at[1], 0.135, 0.12).join_limb(0.02, horn, at[1], at[2], 0.12, 0.075).join_limb(0.02, horn.up(0.4), at[2], at[3], 0.075, 0.04).join_turn(0., BRASS, Shape::Cyl(0.14, 0.03, 0.01), at[0], pitch(1.5)).join(0., BRASS, orb(0.05), at[3]);
            m.limb(mt(LEATHER, 0.4).thin(), v(-0.18, 0.04, 0.25), v(0.18, 0.04, 0.26), 0.02, 0.02);
            for (x, y) in [(0.10, 0.22), (0.24, 0.16), (-0.08, 0.27), (0.17, 0.32)] { m.put(STEEL.up(-0.6), orb(0.062), v(x, y, 0.06)); }
        }
        WPistol => { m.within(v(-0.24, 0.05, 0.17), aim(v(0.9, 0., 0.28), v(0.3, 0., -0.9)), |m| crate::guns::pistol(m, 1.2)); }
        WBlunderbuss => { m.within(v(-0.26, 0.05, 0.17), aim(v(0.9, 0., 0.34), v(0.3, 0., -0.9)), |m| crate::guns::blunderbuss(m, 1.05)); }
        WSpear => { m.within(v(-0.16, 0.05, 0.26), aim(v(0.8, 0., 0.42), SOUTH), spear); }
        Satchel => satchel(m),
        WPick => { m.within(v(-0.14, 0.05, 0.10), aim(v(0.62, 0., 0.7), v(0.7, 0., -0.6)), crate::foes::pick); }
        WAxe => { m.within(v(-0.20, 0.05, 0.10), aim(v(0.62, 0., 0.7), v(0.7, 0., -0.6)), axe); }
        // Relics: an assayer's token, a gleaner's hook, a drowned man's boot, a flint pommel, a folded letter, a company seal.
        RChit => { m.turn(BRASS, Shape::Cyl(0.21, 0.035, 0.015), v(0., 0., 0.23), roll(0.9)).join_turn(0., BRASS.up(-1.4), Shape::Ring(0.15, 0.022), v(0., 0.035, 0.255), roll(0.9)).cut_turn(SHADE, block(0.05, 0.05, 0.2, 0.), v(0., 0., 0.23), roll(0.9)); }
        RHook => {
            // Straw caught on the point of it.
            let (b, at) = (STEEL.up(0.5).thin(), |a: f32| v(a.cosine() * 0.15, 0., 0.37 + a.sine() * 0.15));
            m.limb(mt(WOOD, 0.6), v(0.03, 0., 0.02), v(0.02, 0., 0.20), 0.045, 0.036).put(BRASS.up(0.2), Shape::Cyl(0.05, 0.02, 0.005), v(0.02, 0., 0.20));
            for k in 0..9 { m.limb(b, at(-1.5 + k as f32 * 0.5), at(-1. + k as f32 * 0.5), 0.034 - k as f32 * 0.003, 0.031 - k as f32 * 0.003); }
            for (x, z) in [(-0.22, 0.16), (-0.13, 0.12), (-0.18, 0.10)] { m.limb(mt(GOLD, 0.6).thin(), at(3.), v(x, 0.03, z), 0.012, 0.010); }
        }
        RGlove => {
            // One boot, stiff with ice, and still wet. The toes point to the right.
            let c = mt(LEATHER, -0.6).pat(|p| if (p.2 * 9. + p.0 * 4.).sine() > 0.8 { 0.9 } else { 0. });
            let ice = mt(GEM, 0.2).glow(0.1);
            m.put(c.up(-0.6), block(0.20, 0.075, 0.022, 0.015), v(0.045, 0., 0.03)).join(0., c.up(-0.6), block(0.055, 0.070, 0.030, 0.012), v(-0.10, 0., 0.025));
            m.join(0.03, c, block(0.105, 0.068, 0.060, 0.050), v(0.055, 0., 0.10)).join(0.04, c, ball(0.095, 0.075, 0.062), v(0.170, 0., 0.095)).join_limb(0.05, c, v(-0.070, 0., 0.13), v(-0.085, 0., 0.44), 0.082, 0.105);
            m.join(0.01, c.up(0.7), Shape::Ring(0.102, 0.024), v(-0.085, 0., 0.44)).join(0., BRASS, block(0.028, 0.012, 0.024, 0.006), v(0.02, 0.075, 0.145));
            for (x, z, long) in [(-0.17, 0.43, 0.12), (-0.10, 0.42, 0.17), (-0.02, 0.43, 0.10), (0.15, 0.08, 0.06), (0.22, 0.09, 0.07)] { m.limb(ice.thin(), v(x, 0.09, z), v(x, 0.10, z - long), 0.026, 0.008); }
            for (x, z) in [(-0.13, 0.33), (-0.05, 0.24), (0.06, 0.15), (0.19, 0.14), (0.10, 0.05)] { m.dot(v(x, 0.085, z), SOUTH, 0x9cc4d6, 0.); }
        }
        RFlint => {
            // The end of a sword with the sword taken out of it: a black stone in claws.
            m.limb(mat(LEATHER).up(0.4).pat(|p| if (p.2 * 22. + p.0 * 6.).fract().abs() < 0.3 { -1.4 } else { 0. }), v(0., 0., 0.01), v(0., 0., 0.20), 0.058, 0.052).put(BRASS.up(0.3), Shape::Cyl(0.085, 0.022, 0.008), v(0., 0., 0.215));
            m.put(mt(DARK_IRON, -0.6).spec(3.), Shape::Rock(v(0.135, 0.12, 0.13), 7), v(0., 0., 0.35));
            for k in 0..4 { let a = k as f32 * TAU / 4. + 0.8; m.limb(BRASS.thin(), polar(a, 0.08, 0.22), polar(a, 0.145, 0.35), 0.024, 0.014); }
            for (x, z, c) in [(0.15, 0.47, 0xffe9a0), (0.21, 0.52, 0xffb040), (0.19, 0.43, 0xf0701f), (0.11, 0.54, 0xffb040)] { m.limb(FLAME.up(1.), v(x, 0.02, z), v(x + 0.015, 0.02, z + 0.02), 0.014, 0.008).dot(v(x, 0.04, z), SOUTH, c, 1.); }
        }
        RCant => { m.turn(mt(BONE, 0.5).pat(|p| if (p.1 * 18.).fract().abs() < 0.35 && p.0.abs() < 0.13 && p.1 < 0.08 { -1.8 } else { 0. }), block(0.20, 0.23, 0.02, 0.01), v(0., 0., 0.23), roll(0.8)).join(0., mt(RED, 0.4), orb(0.055), v(0.08, 0.13, 0.13)); }
        RCut => { m.limb(mt(WOOD, 0.6), v(0., 0., 0.20), v(0., -0.05, 0.50), 0.055, 0.075); m.put(mt(RED, 0.2), Shape::Cyl(0.17, 0.05, 0.02), v(0., 0., 0.10)).join(0., mt(RED, 1.2), Shape::Ring(0.11, 0.02), v(0., 0., 0.15)).join(0., mt(RED, 1.4), block(0.05, 0.05, 0.02, 0.), v(0., 0., 0.15)); }
        DartBolt => { m.limb(mt(WOOD, 0.8).thin(), v(-0.26, 0., 0.02), v(0.20, 0., 0.02), 0.022, 0.022).put(STEEL.up(0.6).thin(), Shape::Ball(v(0.12, 0.035, 0.035)), v(0.26, 0., 0.02)); for y in [-1., 1.] { m.limb(mt(RED, 0.5).thin(), v(-0.16, 0., 0.02), v(-0.30, 0.09 * y, 0.03), 0.02, 0.02); } }
        ArenaArm => {
            m.limb(PLATE.up(0.3), v(-0.5, 0., 0.42), v(0.5, 0., 0.42), 0.085, 0.085).join_turn(0., PLATE.up(-0.6), Shape::Cyl(0.125, 0.06, 0.02), v(0.02, 0., 0.42), pitch(FRAC_PI_2));
            for i in 0..4 { let x = -0.36 + 0.25 * i as f32; for (y, z) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] { m.limb(STEEL.up(0.3).thin(), v(x, y * 0.07, 0.42 + z * 0.07), v(x, y * 0.27, 0.42 + z * 0.27), 0.045, 0.008); } }
        }
        // -------------------------------------------------------- hung on a wall
        Torch => {
            m.put(PLATE, block(0.07, 0.03, 0.14, 0.02), v(0., 0.03, 1.22)).join_limb(0., PLATE, v(0., 0.04, 1.18), v(0., 0.17, 1.26), 0.035, 0.035);
            m.limb(mt(WOOD, 0.3), v(0., 0.12, 1.08), v(0., 0.20, 1.46), 0.04, 0.05).join(0., PLATE, Shape::Cone(0.06, 0.105, 0.06), v(0., 0.20, 1.47));
            m.put(if m.lit { mat(FIRE).up(-0.4).glow(0.9) } else { mt(BLACK, 1.4) }, Shape::Rock(v(0.085, 0.085, 0.07), 4), v(0., 0.20, 1.54));
            if m.flames && m.lit { flame(m, v(0., 0.20, 1.50), 0.62, t); }
        }
        Banner => {
            m.limb(mt(WOOD, 0.3), v(-0.40, 0.09, 2.02), v(0.40, 0.09, 2.02), 0.035, 0.035).join(0., BRASS, orb(0.055), v(-0.42, 0.09, 2.02)).join(0., BRASS, orb(0.055), v(0.42, 0.09, 2.02));
            // Strips, each a little behind the last in the draught.
            for i in 0..7 {
                let x = -0.30 + 0.10 * i as f32;
                let w = |z: f32| 0.05 + 0.045 * (t * TAU - x * 5. - z * 2.5).sine() * z;
                // Old wine: in the light of a lamp a purer red is louder than what burns.
                let tone = mt(RED, if i == 0 || i == 6 { -2.1 } else { -1.4 });
                let long = 1.05 - if i % 2 == 1 { 0.12 } else { 0. } - 0.10 * (3i32 - i).abs() as f32 * 0.5;
                let q = |u: f32| v(x, 0.05 + w(u), 1.99 - long * u);
                m.limb(tone, q(0.), q(0.5), 0.056, 0.056).join_limb(0., tone, q(0.5), q(1.), 0.056, 0.05);
            }
            // The company's mark: a key over a gem.
            for (x, z) in [(0., 1.76), (-0.05, 1.70), (0.05, 1.70), (0., 1.64), (0., 1.57), (0., 1.50), (0., 1.43), (0.05, 1.43), (0., 1.36), (0.05, 1.36)] { m.dot(v(x, 0.16, z), SOUTH, 0xf5cf66, 0.); }
        }
        Ledge => {
            m.put(mt(WOOD, 0.3).pat(grain), block(0.46, 0.11, 0.022, 0.008), v(0., 0.11, LEDGE - 0.022));
            for k in [-0.34, 0.34] { m.limb(mt(WOOD, -0.6), v(k, 0.02, LEDGE - 0.19), v(k, 0.17, LEDGE - 0.05), 0.026, 0.026); }
        }
        // A sack of straw on the floor, two tiles long, with a blanket turned back and something for the head.
        Bed => {
            m.put(mt(LINEN, -0.9), block(0.38, 0.86, 0.075, 0.06), v(0., 0., 0.08));
            m.put(mt(RED, -0.9).pat(|p| if (p.1 * 4.).fract().abs() < 0.2 { 1.2 } else { 0. }), block(0.41, 0.56, 0.085, 0.05), v(0., 0.29, 0.10)).join(0., mt(LINEN, 0.4), block(0.41, 0.07, 0.09, 0.05), v(0., -0.27, 0.115));
            m.put(mt(LINEN, 0.7), block(0.26, 0.14, 0.05, 0.045), v(0.02, -0.62, 0.20));
        }
        Shelf => {
            for z in [0.88, 1.40] { m.put(mt(WOOD, 0.2), block(0.44, 0.11, 0.035, 0.01), v(0., 0.11, z)); for k in [-0.34, 0.34] { m.limb(mt(WOOD, -0.6), v(k, 0.02, z - 0.18), v(k, 0.18, z - 0.03), 0.03, 0.03); } }
            for i in 0..12u32 {
                let (x, z) = (-0.36 + 0.13 * (i % 6) as f32, if i < 6 { 0.915 } else { 1.435 });
                let h = |k: u32| hash(i * 5 + k);
                match i { 2 | 9 => { m.put(mt(GOLD, -0.4).glow(0.15), orb(0.06), v(x, 0.12, z + 0.06)).join(0., mt(IRON, 0.), Shape::Cyl(0.025, 0.05, 0.), v(x, 0.12, z + 0.14)); } 7 => { m.put(BONES, orb(0.085), v(x, 0.12, z + 0.08)).dot(v(x - 0.03, 0.2, z + 0.08), SOUTH, INK, 0.).dot(v(x + 0.03, 0.2, z + 0.08), SOUTH, INK, 0.); } 4 => {} _ => { m.turn([mt(RED, -0.6), mt(BLUE, -0.4), mt(MOSS, -0.4), mt(DRAB, 0.)][(h(1) * 3.99) as usize], block(0.05, 0.08, 0.11 + 0.05 * h(2), 0.01), v(x, 0.10, z + 0.11 + 0.05 * h(2)), pitch(0.25 * (h(3) - 0.5))); } }
            }
        }
        Vein => {
            m.put(mt(STONE, -1.3).pat(pitted), Shape::Rock(v(0.40, 0.10, 0.34), 12), v(0., 0., 1.22)).join(0.04, mt(STONE, -1.3), Shape::Rock(v(0.20, 0.09, 0.22), 5), v(0.26, 0., 0.84));
            for (x, z, r, a) in [(0., 1.24, 0.12, 0.), (-0.17, 1.14, 0.085, -0.7), (0.15, 1.36, 0.08, 0.5), (0.18, 1.05, 0.075, 0.9), (-0.08, 1.42, 0.06, -0.4), (0.27, 0.84, 0.07, 0.5), (-0.27, 1.30, 0.05, -0.9)] {
                m.within(v(x, 0.06, z), pitch(a).then(roll(0.9)), |m| gem_stone(m, r));
            }
        }
        TorchStub => fallen(m),
        Sentry => {
            m.put(stone.up(-0.3), block(0.34, 0.34, 0.10, 0.03), v(0., 0., 0.10)).join(0.03, stone, Shape::Cone(0.25, 0.17, 0.60), v(0., 0., 0.75));
            for z in [0.45, 0.95] { m.put(PLATE, Shape::Ring(0.235 - 0.055 * z, 0.032), v(0., 0., z)); }
            m.put(stone.up(0.1), Shape::Cyl(0.27, 0.06, 0.02), v(0., 0., 1.38));
            for i in 0..4 { let a = i as f32 * FRAC_PI_2 + 0.785; m.limb(PLATE.up(0.2), polar(a, 0.23, 1.42), polar(a, 0.27, 1.70), 0.05, 0.045).join_limb(0.02, PLATE.up(0.2), polar(a, 0.27, 1.70), polar(a, 0.08, 1.98), 0.045, 0.02); }
            m.put(mat(FIRE).up(0.6).glow(1.), orb(0.165), v(0., 0., 1.68)).dot(v(0., 0.15, 1.70), SOUTH, INK, 0.).dot(v(0., 0.15, 1.64), SOUTH, INK, 0.).dot(v(0., 0.15, 1.76), SOUTH, INK, 0.);
        }
        other => unreachable!("no model for {other:?}"),
    }
}

/// A cut stone that gives off a little of its own light.
pub fn gem_stone(m: &mut Model, r: f32) {
    // Each facet is one flat tone, light and dark side by side, so it reads as cut.
    let cut = mat(GEM).glow(0.45).flat(0.6).pat(|p| {
        let k = (p.1.arctangent2(p.0) / TAU * 6.).round().rem_euclid(6.) as usize;
        if p.2 > 0. { [0.9, -0.3, 0.5, -0.6, 0.7, -0.1][k] } else { [-0.6, -1.5, -0.9, -1.7, -0.8, -1.3][k] }
    });
    m.put(cut, Shape::Crystal(r, r * 0.9, r * 1.5, 6.), V::default()).cut(mat(GEM).glow(0.45).flat(1.9), block(r, r, r, 0.), v(0., 0., r * 1.5));
}

/// Tongues that rise, lean and part, with sparks above. `t` runs 0..1 and loops.
fn flame(m: &mut Model, p: V, k: f32, t: f32) {
    let w = |a: f32, s: f32| (t * TAU * s + a).sine();
    m.put(FLAME.up(-1.4), ball(0.22 * k, 0.18 * k, 0.15 * k), p + v(0., 0., 0.10 * k));
    for (i, (x, h)) in [(-0.11, 0.42), (0.11, 0.50), (0., 0.72)].into_iter().enumerate() {
        let a = i as f32 * 2.1;
        let h = h * (1. + 0.22 * w(a, 1.));
        let mid = p + v(x + 0.03 * w(a, 1.), 0., h * 0.55) * k;
        m.join_limb(0.08 * k, FLAME.up(-1.4), p + v(x, 0., 0.12) * k, mid, 0.13 * k, 0.085 * k).join_limb(0.04 * k, FLAME.up(-2.2), mid, p + v(x * 0.6 + 0.09 * w(a + 1., 1.), 0., h) * k, 0.085 * k, 0.012);
    }
    m.join(0., FLAME.up(0.6), ball(0.15 * k, 0.10 * k, 0.15 * k), p + v(0.02 * w(0.5, 1.), 0.12 * k, 0.12 * k)).join(0., FLAME.up(2.), ball(0.085 * k, 0.08 * k, 0.09 * k), p + v(0., 0.17 * k, 0.08 * k));
    for i in 0..2 { let u = (t + i as f32 * 0.5).fract(); m.put(FLAME.up(-0.5).thin(), orb(0.028 * (1.2 - u)), p + v(0.13 * w(i as f32 * 3., 1.), 0., 0.55 + 0.55 * u) * k); }
}

/// A torch off its bracket, on the floor, head still red.
fn fallen(m: &mut Model) {
    m.limb(mt(WOOD, 0.3), v(-0.34, 0.05, 0.05), v(0.14, -0.02, 0.07), 0.042, 0.052).join_limb(0., PLATE, v(0.10, -0.01, 0.07), v(0.24, -0.03, 0.08), 0.070, 0.095);
    m.put(mt(BLACK, 1.4), Shape::Rock(v(0.11, 0.09, 0.085), 4), v(0.31, -0.04, 0.09));
    for (x, y, z, big) in [(0.33, 0.04, 0.12, true), (0.27, 0.04, 0.14, false), (0.38, 0.03, 0.07, false)] { m.dot(v(x, y, z), v(0., 1., 0.3), if big { 0xffae3b } else { 0xf0701f }, 1.).wide(1 + big as u8); }
}
