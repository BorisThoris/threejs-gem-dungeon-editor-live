//! Iron and shroud: the Keeper on the stair, the Reaper, the Crown Warden.

use crate::same::Same;
use crate::foes::{HOT, SHADE, still};
use crate::palette::*;
use crate::rig::*;
use crate::sdf::*;
use crate::{Act, Zone};
use std::f32::consts::TAU;

const KNIGHT: Body = Body { size: 1.55, hip: 0.40, torso: 0.40, neck: 0.26, hips: 0.13, shoulders: 0.32, arm: 0.30, stoop: 0.02 };
pub fn keeper(m: &mut Model, act: Act, t: f32) {
    let guard = Pose { hand: [v(0.14, 0.0, -0.40), v(0.20, 0.16, -0.16)], aim: v(0.02, 0.05, 1.), edge: FWD, ..still(t) };
    let p = match act {
        Act::Attack => { let mut q = overhead(t, 6); q.root = q.root * 0.8; q }
        Act::Stagger => { let k = sway(t); Pose { root: v(-0.08, 0., -0.04 - 0.02 * k), lean: (-0.22 + 0.14 * k, 0.10 - 0.16 * k), head: (-0.25 + 0.3 * k, 0.25, 0.2 - 0.3 * k), foot: [v(0.12, -0.04, 0.), v(-0.14, 0.04, 0.)], hand: [v(0.20, -0.30, 0.04), v(0.14, 0.20, -0.10)], aim: v(-0.25, 0.25, 0.9), sway: (0.10, 0.04), ..guard } }
        Act::Kneel => { let k = sway(t); Pose { root: v(0., 0., -0.19 - 0.01 * k), lean: (0.32, 0.), head: (0.45 + 0.05 * k, 0., 0.), foot: [v(0.16, -0.02, 0.), v(-0.24, 0.02, 0.)], hand: [v(0.30, 0.04, -0.20), v(0.30, 0.02, -0.02)], ..guard } }
        _ => guard,
    };
    let (b, s) = (&KNIGHT, KNIGHT.size);
    let j = b.joints(&p);
    let (iron, dull) = (mt(IRON, -0.9).spec(1.6), mt(IRON, -1.5));
    legs(m, b, &j, dull, iron, 0.085);
    m.on(Zone::Loose).turn(mt(RED, -1.), Shape::Cloth(Cloth { h: 0.50 * s, top: 0.17 * s, hem: 0.27 * s, flat: 0.75, folds: 6., deep: 0.04, rag: 0.18, sway: (p.sway.0 * s - 0.12, p.sway.1 * s), phase: 0. }), j.hips + v(-0.05, 0., 0.24), j.spine);
    m.on(Zone::Torso).turn(iron, ball(0.34, 0.43, 0.42), j.chest + j.spine.go(v(0.02, 0., -0.14)), j.spine).join_turn(0.02, iron, block(0.05, 0.04, 0.26, 0.03), j.chest + j.spine.go(v(0.33, 0., -0.12)), j.spine);
    m.turn(dull, Shape::Cone(0.38, 0.28, 0.13), j.hips + j.spine.go(v(0., 0., 0.05)), j.spine).join_turn(0., BRASS.up(-1.4), Shape::Cyl(0.30, 0.04, 0.02), j.hips + j.spine.go(v(0., 0., 0.19)), j.spine);
    m.turn(mt(RED, -0.8).pat(|p| if p.1.abs() > 0.13 { -1. } else { 0. }), block(0.03, 0.17, 0.34, 0.02), j.hips + v(0.30 + p.sway.0 * 0.5, 0., -0.12), pitch(-0.08 - p.sway.0)).dot(j.hips + v(0.36, 0., 0.02), FWD, 0xa5682c, 0.).dot(j.hips + v(0.36, 0., -0.05), FWD, 0xa5682c, 0.).dot(j.hips + v(0.36, -0.05, 0.02), FWD, 0xa5682c, 0.).dot(j.hips + v(0.36, 0.05, 0.02), FWD, 0xa5682c, 0.);
    for (i, y) in [(0, -1.), (1, 1.)] {
        for k in [0., 1.] { m.turn(iron.up(-0.3 * k), ball(0.23 - 0.03 * k, 0.22, 0.16), j.shoulder[i] + j.spine.go(v(0., (0.03 + 0.06 * k) * y, 0.05 - 0.12 * k)), j.spine.then(roll(0.3 * y))); }
        arm(m, b, &j, i, [dull, iron], iron, 0.08);
    }
    m.on(Zone::Head).within(j.head + v(0., 0., 0.02), j.look, |m| {
        m.put(iron, Shape::Cyl(0.225, 0.25, 0.09), v(0., 0., 0.02)).join(0.05, iron, block(0.12, 0.05, 0.24, 0.03), v(0.17, 0., 0.0)).join(0.02, iron, ball(0.21, 0.21, 0.13), v(0., 0., 0.25))
            .join(0., SHADE, block(0.10, 0.19, 0.024, 0.01), v(0.17, 0., 0.06));
        for y in [-0.10, 0.10] { m.dot(v(0.245, y, 0.06), v(1., 0.2 * y, 0.), 0xc9361f, 0.9); }
        let (plume, a) = (mt(RED, -0.6), v(-0.26 + p.sway.0 * 0.5, 0., 0.42));
        m.limb(plume, v(-0.02, 0., 0.36), a, 0.07, 0.09).join_limb(0.03, plume, a, v(-0.42 + p.sway.0, 0., 0.10), 0.09, 0.03);
    });
    m.on(Zone::Held).within(j.hand[1], j.grip, |m| {
        m.limb(mt(WOOD, -0.3).thin(), v(0., 0., -1.0), v(0., 0., 1.15), 0.04, 0.04);
        m.put(STEEL.up(-0.3), Shape::Crystal(0.09, 0.42, 0.12, 4.), v(0., 0., 1.25));
        m.put(STEEL.up(-0.3).pat(|p| if p.0 > 0.08 { 1.3 } else { 0. }), block(0.15, 0.03, 0.17, 0.02), v(0.17, 0., 1.02)).cut(STEEL, ball(0.10, 0.2, 0.10), v(0.14, 0., 1.22)).cut(STEEL, ball(0.10, 0.2, 0.10), v(0.14, 0., 0.82));
        m.limb(STEEL.up(-0.5).thin(), v(-0.03, 0., 1.02), v(-0.24, 0., 0.94), 0.05, 0.012);
    });
}

pub fn reaper(m: &mut Model, act: Act, t: f32) {
    let b = Body { size: 1.12, hip: 0.44, torso: 0.40, neck: 0.30, hips: 0.1, shoulders: 0.27, arm: 0.34, stoop: 0.22 };
    let (bob, c) = (t * TAU).sine_cosine();
    let p = if act == Act::Attack { let mut q = delver(act, t); q.root.2 += 0.10; q } else {
        Pose { root: v(0., 0., 0.06 + 0.03 * bob), hand: [v(0.24, 0.02, -0.14), v(0.16, 0.16, -0.20)], aim: v(0.12, 0.35, 0.92), edge: v(0.9, -0.3, 0.), sway: (-0.16 + 0.04 * (t * TAU + 1.).cosine(), 0.05 * c), ..still(t) }
    };
    let j = b.joints(&p);
    let shroud = mt(LINEN, -2.1);
    let drape = |h, top, hem, rag, sway, phase| Shape::Cloth(Cloth { h, top, hem, flat: 0.85, folds: 5., deep: 0.05, rag, sway, phase });
    m.turn(shroud, drape(0.92, 0.17, 0.26, 0.36, (p.sway.0 - 0.14, p.sway.1), t * TAU), j.chest + v(0., 0., 0.13), j.spine);
    m.turn(shroud.up(0.7), drape(0.42, 0.17, 0.36, 0.16, (p.sway.0 * 0.4, 0.), 1. - t * TAU), j.chest + v(0., 0., 0.20), j.spine);
    for i in 0..2 {
        m.on(Zone::Loose);
        arm(m, &b, &j, i, [shroud.up(0.4), shroud.up(0.8)], mt(BONE, -0.4), 0.085);
        m.put(shroud.up(0.8), drape(0.30, 0.07, 0.14, 0.12, (-0.1, 0.), t * TAU), j.hand[i].lerp(j.shoulder[i], 0.3) + v(0., 0., 0.05));
    }
    m.on(Zone::Head).within(j.head, j.look, |m| {
        m.put(shroud.up(0.9), ball(0.25, 0.235, 0.27), v(-0.02, 0., 0.03)).join_limb(0.10, shroud.up(0.9), v(-0.08, 0., 0.14), v(-0.38, 0.03 * bob, 0.16), 0.13, 0.02).cut(SHADE, ball(0.20, 0.165, 0.20), v(0.17, 0., -0.03));
        m.put(SHADE, orb(0.13), v(0.06, 0., -0.02));
        for y in [-0.075, 0.075] { m.dot(v(0.17, y, 0.01), v(1., 0., 0.2), 0xc4e2d9, 1.); }
    });
    m.on(Zone::Held).within(j.hand[1], j.grip, |m| {
        m.limb(mt(WOOD, -0.6).thin(), v(0., 0., -0.55), v(0.04, 0., 0.98), 0.032, 0.032);
        let blade = STEEL.up(0.9).thin();
        let at = [v(0.02, 0., 0.96), v(0.30, 0., 1.00), v(0.55, 0., 0.86), v(0.70, 0., 0.62)];
        m.limb(blade, at[0], at[1], 0.06, 0.055).join_limb(0.02, blade, at[1], at[2], 0.055, 0.04).join_limb(0.02, blade, at[2], at[3], 0.04, 0.008);
    });
}

/// How the king holds himself. `arms`: how high each hand is, 0 at rest to 1; `wide`: how far out; `reach`: how far forward.
struct Reign { lean: f32, tilt: f32, turn: f32, arms: [f32; 2], wide: f32, reach: f32, heat: f32, fall: f32 }
/// A fire in a cage, plates on straps over the cage, and all of it grown out of a broken pillar. What it wears comes off in
/// five pieces: each shoulder with the arm that hangs from it, the breast, the back, and the crown.
pub fn crown(m: &mut Model, act: Act, t: f32) {
    let s = (t * TAU).sine();
    let k = sway(t);
    let rest = Reign { lean: 0.03 + 0.03 * s, tilt: 0.02 * s, turn: 0., arms: [0.10 + 0.03 * s; 2], wide: 0., reach: 0., heat: 0.9, fall: 0. };
    // Every blow lands at half: drawn back until then, and spent after.
    let r = match act {
        // Both fists up, and down.
        Act::Attack => Reign { lean: track(&[0., -0.12, -0.22, -0.24, 0.42, 0.34, 0.12], t), arms: [track(&[0.1, 0.7, 1.15, 1.2, -0.25, -0.2, 0.05], t); 2], reach: track(&[0., 0., 0.1, 0.1, 0.45, 0.35, 0.], t), heat: 1., ..rest },
        // Wound up to one side with both arms out, and round.
        Act::Cast => Reign { lean: 0.10, turn: track(&[0., 0.5, 0.9, 1., -0.9, -0.7, -0.1], t), arms: [track(&[0.1, 0.4, 0.55, 0.55, 0.4, 0.3, 0.1], t); 2], wide: track(&[0., 0.7, 1., 1., 1., 0.7, 0.1], t), heat: 1., ..rest },
        // Head down, with all of it.
        Act::Dive => Reign { lean: track(&[0., -0.16, -0.26, -0.2, 0.62, 0.62, 0.55], t), arms: [0.; 2], heat: 1., ..rest },
        Act::Stagger => Reign { lean: 0.18 - 0.3 * k, tilt: 0.16 - 0.3 * k, arms: [0.25, 0.05], heat: 0.6, ..rest },
        Act::Dead => { let a = track(&[0.8, 0.4, 0.15, 0.05, 0., 0.], t); Reign { lean: track(&[-0.2, 0.1, 0.3, 0.4, 0.5, 0.5], t), tilt: track(&[0.1, -0.06, 0.08, 0.14, 0.2, 0.22], t), arms: [a; 2], heat: track(&[1., 0.8, 0.5, 0.25, 0.1, 0.], t), fall: track(&[0., 0.08, 0.22, 0.45, 0.62, 0.68], t), ..rest } }
        _ => rest,
    };
    let (iron, cage, stone, gilt) = (PLATE.up(-0.4), mt(DARK_IRON, -1.5), ROCK.up(0.2), BRASS.up(-0.3));
    let lit = m.lit;
    let warm = |up: f32| if lit { mat(FIRE).up(up - (1. - r.heat) * 1.6).glow(r.heat) } else { mt(BLACK, 1.) };
    // The pillar he grew out of: a broken drum, and roots of iron over it.
    m.on(Zone::LegL).put(stone, Shape::Cyl(0.74, 0.16, 0.05), v(0., 0., 0.16)).join(0.06, stone.up(0.3), Shape::Cyl(0.58, 0.30, 0.06), v(0., 0., 0.50));
    for i in 0..9 { let (q, c) = (i as f32 * 0.698).sine_cosine(); m.cut(stone.up(-1.4), Shape::Cyl(0.055, 0.5, 0.), v(c * 0.60, q * 0.60, 0.62)); }
    m.on(Zone::LegR);
    for i in 0..7 {
        let (q, c) = (i as f32 * 0.9 + 0.3).sine_cosine();
        let (a, b) = (v(c * 0.74, q * 0.74, 0.42), iron.up(-0.7));
        m.limb(b, v(c * 0.40, q * 0.40, 0.98), a, 0.12, 0.075).join_limb(0.05, b, a, v(c * 1.08, q * 1.08, 0.03), 0.075, 0.03);
    }
    m.within(v(0.02, 0., 0.86), yaw(r.turn).then(pitch(r.lean + r.fall)).then(roll(r.tilt)), |m| {
        // Under the plates: ribs of black iron, open in front, and what burns in there.
        m.on(Zone::Torso).put(cage, Shape::Cone(0.38, 0.34, 0.26), v(0., 0., 0.12));
        m.put(cage, ball(0.37, 0.50, 0.42), v(0., 0., 0.60)).cut(SHADE, block(0.24, 0.32, 0.30, 0.08), v(0.34, 0., 0.58));
        for y in [-0.21, 0., 0.21] { m.limb(cage.up(0.9).thin(), v(0.34 - y * y * 1.2, y, 0.26), v(0.34 - y * y * 1.2, y, 0.92), 0.026, 0.026); }
        for z in [0.42, 0.78] { m.put(cage.up(0.6), Shape::Ring(0.36, 0.026), v(0., 0., z)); }
        // What it burns on, and what holds the skull up.
        for y in [-0.16, 0., 0.16] { m.limb(cage.up(0.6), v(0.10, y, 0.40), v(-0.02, y * 1.6, 0.14), 0.05, 0.05); m.limb(cage.up(0.6), v(0.02, y, 0.62), v(-0.10, y * 1.2, 0.99), 0.05, 0.05); }
        m.limb(cage, v(0., 0., 0.90), v(0.08, 0., 1.16), 0.10, 0.09).limb(cage, v(0., 0., 0.10), v(0., 0., -0.22), 0.30, 0.34);
        m.on(Zone::Heart).put(warm(0.4), ball(0.27, 0.33, 0.31), v(0.06, 0., 0.57));
        // The breast: half a barrel with a grate low in it, bound with gilt.
        m.wear(|m| {
            m.put(iron, ball(0.46, 0.62, 0.50), v(0.02, 0., 0.60)).cut(iron, ball(0.41, 0.57, 0.45), v(0.02, 0., 0.60)).cut(iron, block(0.5, 0.8, 0.8, 0.), v(-0.48, 0., 0.60)).cut(SHADE, block(0.2, 0.17, 0.15, 0.05), v(0.44, 0., 0.48));
            for y in [-0.10, 0., 0.10] { m.limb(iron.up(-0.8).thin(), v(0.47, y, 0.31), v(0.47, y, 0.66), 0.022, 0.022); }
            m.put(gilt, block(0.03, 0.045, 0.17, 0.02), v(0.46, 0., 0.86)).join(0., gilt, block(0.03, 0.16, 0.04, 0.02), v(0.455, 0., 0.90));
            for y in [-0.34, 0.34] { for z in [0.36, 0.60, 0.82] { m.dot(v(0.38, y, z), v(1., y, 0.1), 0xb09a83, 0.); } }
        });
        // The back, and the bands it is belted with.
        m.on(Zone::Torso).wear(|m| {
            m.put(iron.up(-0.3), ball(0.46, 0.62, 0.50), v(-0.02, 0., 0.60)).cut(iron, ball(0.41, 0.57, 0.45), v(-0.02, 0., 0.60)).cut(iron, block(0.5, 0.8, 0.8, 0.), v(0.48, 0., 0.60));
            for (z, a) in [(0.16, 0.47), (0.02, 0.45)] { m.put(iron.up(0.2), Shape::Cone(a, a - 0.03, 0.07), v(0., 0., z)).cut(iron, Shape::Cyl(a - 0.06, 0.12, 0.), v(0., 0., z)); }
            m.put(gilt, Shape::Ring(0.45, 0.035), v(0., 0., 0.09));
        });
        for (i, y) in [(0, -1.), (1, 1.)] {
            let z = if i == 0 { Zone::ArmL } else { Zone::ArmR };
            let sh = v(0., 0.60 * y, 0.88);
            let up = r.arms[i];
            m.on(z).put(cage, orb(0.17), sh);
            // Great hands: low and open at rest, over the head or out to the side to strike.
            let hand = sh + v(0.42 - 0.15 * up + 0.5 * r.reach - 0.2 * r.wide, (0.22 + 0.18 * up + 0.42 * r.wide) * y, -0.74 + 1.4 * up - 0.12 * r.wide);
            m.bend([cage, iron.up(-0.3)], sh, hand, (0.50, 0.52), v(-0.4, y, -0.3), [0.14, 0.13, 0.13]);
            m.join(0.04, iron.up(0.3), orb(0.19), hand);
            for k in [-1., 0., 1.] { let q = hand + v(0.08, 0.10 * k, 0.05); m.join_limb(0.02, iron.up(0.3), q, q + v(0.16, 0.05 * k, -0.16).lerp(v(0.02, 0.05 * k, 0.24), smooth(0.2, 0.8, up)), 0.065, 0.045); }
            // The shoulder: a lid of iron with broken pillars for horns.
            m.wear(|m| { m.within(sh + v(0., 0.03 * y, 0.02), roll(0.3 * y), |m| {
                m.put(iron.up(0.3), ball(0.38, 0.34, 0.30), v(0., 0., 0.)).cut(iron, ball(0.33, 0.29, 0.25), v(0., 0., -0.01)).cut(iron, block(0.6, 0.6, 0.3, 0.), v(0., 0., -0.40));
                m.put(gilt, Shape::Ring(0.345, 0.045), v(0., 0., -0.08));
                for a in [-0.8, 0., 0.8] { m.limb(iron.up(-0.5), v(a * 0.24, 0.10 * y, 0.18), v(a * 0.42, 0.22 * y, 0.50), 0.095, 0.015); }
            }); });
            m.on(Zone::Loose).chain(STEEL.up(-0.8).thin(), hand - v(0., 0., 0.10), hand + v(0.10, 0.12 * y, -0.52), 0.05, 6, 0.055);
        }
        m.on(Zone::Head).within(v(0.10, 0., 1.18), pitch(0.10 + r.fall * 0.5 - r.lean * 0.4 + 0.03 * s), |m| {
            // A skull with no eyes in it: they are in what sits on it.
            m.put(cage.up(0.5), ball(0.235, 0.215, 0.265), v(-0.01, 0., 0.0)).join(0.03, cage.up(0.5), block(0.10, 0.12, 0.09, 0.04), v(0.13, 0., -0.21)).cut(SHADE, block(0.10, 0.030, 0.11, 0.01), v(0.24, 0., -0.17)).cut(SHADE, block(0.08, 0.10, 0.08, 0.03), v(0.23, 0., 0.02));
            m.put(warm(-0.2), ball(0.12, 0.13, 0.12), v(0.03, 0., 0.0));
            m.wear(|m| {
                m.put(iron.up(0.3), ball(0.31, 0.29, 0.34), v(0., 0., 0.03)).cut(iron, ball(0.265, 0.245, 0.295), v(0., 0., 0.03)).cut(iron, block(0.5, 0.5, 0.3, 0.), v(0., 0., -0.36)).cut(SHADE, block(0.12, 0.20, 0.045, 0.02), v(0.28, 0., 0.03));
                for y in [-0.10, 0.10] { m.limb(iron.up(0.1), v(0.27, y, -0.02), v(0.25, y * 1.1, -0.26), 0.05, 0.02); }
                if r.heat > 0.2 { for y in [-0.10, 0.10] { m.dot(v(0.29, y, 0.03), FWD, HOT, 1.).dot(v(0.29, y * 1.5, 0.04), FWD, 0xffe38a, 1.); } }
                m.put(BRASS, Shape::Cyl(0.325, 0.065, 0.02), v(0., 0., 0.22)).cut(SHADE, Shape::Cyl(0.27, 0.2, 0.), v(0., 0., 0.30));
                for k in 0..7 { let (q, c) = (k as f32 * TAU / 7.).sine_cosine(); m.limb(BRASS.up(0.2), v(c * 0.30, q * 0.30, 0.25), v(c * 0.38, q * 0.38, if k % 2 == 0 { 0.64 } else { 0.50 }), 0.06, 0.012); }
                m.dot(v(0.335, 0., 0.22), FWD, 0xe07148, 0.);
            });
        });
    });
}
