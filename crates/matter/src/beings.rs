//! Three that were never alive: a golem of granite about an ether core, a guard that goes by clockwork and oil, and what is
//! left of everybody who fell into the wrong pool. What each of them can do and cannot is said in `anatomy` and in the bank.

use crate::same::Same;
use crate::same::Alike;
use crate::foes::{BONES, DULL, HOT, RIM, SHADE, still};
use crate::palette::*;
use crate::rig::*;
use crate::sdf::*;
use crate::{Act, Stuff, Zone};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ------------------------------------------------------------ the golem
/// Wide, with next to no legs, and arms that reach the floor.
const BOULDERS: Body = Body { size: 1.55, hip: 0.36, torso: 0.38, neck: 0.12, hips: 0.19, shoulders: 0.40, arm: 0.36, stoop: 0.24 };
/// Granite: flecked, and lighter than the walls it came out of.
const GRANITE: Mat = mat(STONE).up(0.55).pat(flecks);
fn flecks(p: V) -> f32 { let n = hash2((p.0 * 26.).floor() as i32 + 57 * (p.2 * 26.).floor() as i32, (p.1 * 26.).floor() as i32, 11); if n > 0.9 { 0.8 } else if n < 0.12 { -0.8 } else { 0. } }
/// It has lain in the wet for a long time.
const MOSSED: Mat = mt(MOSS, -0.1).of(Stuff::Stone).pat(flecks);
const CORE: Mat = mat(ETHER).glow(1.);

pub fn golem(m: &mut Model, act: Act, t: f32) {
    let both = |x: f32, y: f32, z: f32| [v(x, -y, z), v(x, y, z)];
    let up = Pose { hand: both(0.16, 0.13, -0.60), foot: [v(0.03, -0.02, 0.), v(-0.02, 0.02, 0.)], ..still(t) };
    // Folded up on itself, it is a boulder like another, but for what shines out of the joints.
    let boulder = Pose { root: v(-0.02, 0., -0.20), lean: (0.62, 0.05), head: (0.5, 0.15, 0.1), hand: both(0.30, -0.02, -0.34), foot: [v(0.12, 0., 0.), v(0.08, 0., 0.)], ..still(0.) };
    let (s, c) = (t * TAU).sine_cosine();
    let p = match act {
        Act::Walk => { let g = gait(t, 0.15, 0.09, 0.03, 0.08); Pose { lean: (0.10, 0.09 * s), twist: 0.20 * c, head: (0.05, -0.14 * c, 0.), hand: [v(0.18 - 0.20 * c, -0.13, -0.58 + 0.08 * s.larger(0.)), v(0.18 + 0.20 * c, 0.13, -0.58 + 0.08 * (-s).larger(0.))], ..g } }
        Act::Attack => {
            // Both fists at once, from as high as they go, and into the floor.
            let mut p = overhead(t, 6);
            let h = p.hand[1];
            let k = smooth(0., 0.14, t) * (1. - smooth(0.86, 1., t));
            p.hand = [0, 1].map(|i| up.hand[i].lerp(v(h.0 * 1.35 + 0.05, (0.15 + h.2.larger(0.) * 0.25) * if i == 0 { -1. } else { 1. }, h.2 * 1.5 - 0.06), k));
            (p.twist, p.head.1) = (0., 0.);
            p
        }
        Act::Stagger => { let k = sway(t); Pose { root: v(-0.06, 0., -0.05), lean: (-0.22 + 0.14 * k, 0.12 - 0.24 * k), head: (-0.2, 0.3, 0.3 - 0.6 * k), hand: [v(0.14, -0.26, -0.44), v(0.06, 0.26, -0.50)], ..up } }
        Act::Kneel => Pose { root: v(0.03, 0., -0.14), lean: (0.72 + 0.03 * s, 0.), head: (0.3, 0., 0.), hand: both(0.52 + 0.03 * c, 0.02, -0.26 + 0.03 * s), foot: [v(0.14, 0., 0.), v(-0.12, 0., 0.)], ..up },
        Act::Sleep => boulder,
        Act::Rise => boulder.mix(&up, track(&[0., 0.05, 0.3, 0.8, 1.05, 1.], t)),
        Act::Dead => Pose { lean: (-0.2, 0.2), head: (-0.4, 0.2, 0.4), ..up }.mix(&boulder, smooth(0.1, 0.8, t)),
        _ => up,
    };
    let b = &BOULDERS;
    let j = b.joints(&p);
    let size = b.size;
    let rock = |m: &mut Model, mat: Mat, r: V, seed: u32, at: V, turn: R| { m.turn(mat, Shape::Rock(r, seed), at, turn); };
    for (i, y) in [(0, -1.), (1, 1.)] {
        // Two stones to a leg, and what holds them together showing at the knee.
        let hip = j.hips + v(0., y * b.hips * 0.8 * size, 0.);
        m.on([Zone::LegL, Zone::LegR][i]);
        let bone = b.hip * 0.5 * size;
        let (knee, foot) = joint(hip, j.foot[i], (bone, bone), v(1., 0.3 * y, 0.));
        m.put(CORE.up(-0.8), orb(0.085), knee);
        rock(m, GRANITE.up(-0.7), v(0.20, 0.19, 0.22), 21 + i as u32, hip.lerp(knee, 0.45), aim(hip - knee, FWD));
        rock(m, GRANITE.up(-0.3), v(0.23, 0.20, 0.17), 31 + i as u32, foot + v(0.05, 0.02 * y, 0.04), yaw(0.15 * y));
        // An arm grows heavier all the way down.
        m.on([Zone::ArmL, Zone::ArmR][i]);
        let bone = b.arm * size;
        let (elbow, hand) = joint(j.shoulder[i], j.hand[i], (bone, bone * 0.82), j.spine.go(v(-0.8, 0.7 * y, -0.2)));
        m.put(CORE.up(-0.6), orb(0.11), elbow).join_limb(0.02, CORE.up(-1.2), j.shoulder[i], hand, 0.05, 0.05);
        rock(m, GRANITE.up(-0.5), v(0.17, 0.17, 0.25), 41 + i as u32, j.shoulder[i].lerp(elbow, 0.55), aim(j.shoulder[i] - elbow, FWD));
        let way = aim(elbow - hand, FWD);
        rock(m, GRANITE.up(0.1), v(0.23, 0.22, 0.27), 51 + i as u32, elbow.lerp(hand, 0.48), way);
        // Knuckles.
        m.turn(GRANITE.up(0.3), block(0.17, 0.19, 0.14, 0.05), hand - way.2 * 0.05, way).cut_line(SHADE, hand + way.go(v(0.18, -0.06, -0.20)), hand + way.go(v(0.18, -0.06, 0.02)), 0.018).cut_line(SHADE, hand + way.go(v(0.18, 0.06, -0.20)), hand + way.go(v(0.18, 0.06, 0.02)), 0.018);
    }
    m.on(Zone::Torso);
    rock(m, GRANITE.up(-0.6), v(0.33, 0.37, 0.25), 7, j.hips + j.spine.go(v(0., 0., 0.10)), j.spine);
    m.within(j.chest + j.spine.go(v(0., 0., -0.14)), j.spine, |m| {
        // The chest is one stone, and it has split over what is in it.
        m.put(GRANITE, Shape::Rock(v(0.47, 0.60, 0.43), 3), V::default()).cut(SHADE, ball(0.22, 0.15, 0.17), v(0.44, 0.02, 0.));
        for (a, b, r) in [(v(0.47, 0.10, 0.12), v(0.36, 0.26, 0.34), 0.024), (v(0.47, -0.10, 0.08), v(0.38, -0.36, 0.16), 0.022), (v(0.46, 0.06, -0.14), v(0.34, 0.16, -0.36), 0.024), (v(0.46, -0.08, -0.12), v(0.40, -0.24, -0.20), 0.018)] { m.cut_line(CORE.up(-0.7), a, b, r); }
        m.on(Zone::Heart).put(CORE.up(0.3), Shape::Crystal(0.15, 0.20, 0.20, 6.), v(0.27, 0.02, 0.)).on(Zone::Torso);
        // A hump behind, grown over.
        m.put(MOSSED, Shape::Rock(v(0.34, 0.42, 0.22), 9), v(-0.17, 0.02, 0.26));
    });
    for (i, y) in [(0, -1.), (1, 1.)] {
        // One shoulder has been out in the weather longer than the other.
        let mat = if i == 0 { MOSSED.up(0.3) } else { GRANITE.up(0.5) };
        m.on([Zone::ArmL, Zone::ArmR][i]);
        rock(m, mat, v(0.31, 0.27, 0.25), 61 + i as u32, j.shoulder[i] + j.spine.go(v(0., 0.04 * y, 0.07)), j.spine.then(roll(0.3 * y)));
    }
    // No neck: a stone set down between the shoulders, and one long slit under the brow.
    m.on(Zone::Head).within(j.head + v(0.16, 0., 0.10), j.look, |m| {
        m.put(GRANITE.up(0.3), block(0.19, 0.20, 0.17, 0.06), V::default()).join_turn(0.02, GRANITE.up(0.7), block(0.09, 0.225, 0.055, 0.03), v(0.15, 0., 0.10), pitch(0.12)).join(0.03, GRANITE.up(-0.1), block(0.12, 0.14, 0.06, 0.03), v(0.10, 0., -0.16))
            .cut(SHADE, block(0.10, 0.17, 0.042, 0.), v(0.23, 0., 0.015));
        for y in [-0.10, 0.10] { m.dot(v(0.14, y, 0.015), FWD, 0xeafff2, 1.).wide(3); }
        m.dot(v(0.14, 0., 0.015), FWD, 0x2cc3cc, 1.).wide(2);
    });
}

// ------------------------------------------------------------ the clockwork guard
const WORKS: Body = Body { size: 1.42, hip: 0.46, torso: 0.38, neck: 0.31, hips: 0.12, shoulders: 0.33, arm: 0.31, stoop: 0.02 };
/// Yellow, and iron all the same: what eats iron eats it.
const WHEEL: Mat = mat(GOLD).up(-1.5).spec(1.).of(Stuff::Iron);
const ROD: Mat = STEEL.up(-0.9).thin();
/// Black with what it runs on, and that burns.
const GREASE: Mat = mt(BLACK, 1.3).spec(1.5).of(Stuff::Oil);
/// It does nothing smoothly: `n` jerks to the turn, and a rest after each.
fn tick(t: f32, n: f32) -> f32 { let x = t * n; (x.floor() + smooth(0.45, 0.95, x.fract())) / n }
/// A toothed wheel that faces x, `turned` so many teeth on.
fn wheel(m: &mut Model, mat: Mat, r: f32, n: usize, at: V, turned: f32) {
    m.within(at, roll(turned * TAU / n as f32).then(pitch(FRAC_PI_2)), |m| {
        m.put(mat, Shape::Cyl(r, 0.028, 0.008), V::default());
        for k in 0..n { let (s, c) = (k as f32 * TAU / n as f32).sine_cosine(); m.join_turn(0., mat, block(0.045, 0.030, 0.028, 0.), v(c * r, s * r, 0.), yaw(k as f32 * TAU / n as f32)); }
        for k in 0..4 { let (s, c) = (k as f32 * FRAC_PI_2 + 0.785).sine_cosine(); m.cut(SHADE, Shape::Cyl(r * 0.22, 0.1, 0.), v(c * r * 0.55, s * r * 0.55, 0.)); }
    });
}

pub fn clockwork(m: &mut Model, act: Act, t: f32) {
    let up = Pose { hand: [v(0.10, -0.12, -0.42), v(0.26, 0.10, -0.24)], aim: v(0.10, 0.05, 1.), edge: FWD, head: (0., 0., 0.), foot: [v(0., -0.02, 0.), v(0., 0.02, 0.)], root: V::default(), lean: (0., 0.), sway: (0., 0.), ..REST_POSE };
    let low = Pose { root: v(-0.02, 0., -0.24), lean: (0.55, 0.), head: (0.6, 0., 0.), hand: [v(0.16, -0.08, -0.46), v(0.30, 0.10, -0.32)], foot: [v(0.12, -0.02, 0.), v(-0.12, 0.02, 0.)], ..up };
    let jerk = tick(t, 4.);
    let p = match act {
        Act::Walk => { let k = tick(t, 6.); let c = (k * TAU).cosine(); let g = gait(k, 0.20, 0.15, 0.015, 0.02); Pose { twist: 0.14 * c, head: (0., -0.12 * c, 0.), hand: [v(0.04 - 0.16 * c, -0.10, -0.38), v(0.28, 0.10, -0.22)], aim: up.aim, edge: up.edge, sway: (0., 0.), ..g } }
        // Up a notch at a time, and then the catch lets go.
        Act::Attack => overhead(if t < 0.4 { tick(t / 0.4, 4.) * 0.4 } else { t }, 6),
        Act::Stagger => { let k = tick(sway(t), 3.); Pose { root: v(-0.06, 0., -0.03), lean: (-0.18 + 0.12 * k, 0.16 - 0.3 * k), head: (0., 0.8 - 1.4 * k, 0.2), hand: [v(0.16, -0.30, -0.20), v(0.10, 0.24, -0.20)], aim: v(0.3, 0.5, 0.9), ..up } }
        Act::Kneel => Pose { hand: [v(0.36, -0.05, -0.44), v(0.40, 0.06, -0.44)], ..low },
        Act::Sleep => low,
        Act::Rise => low.mix(&up, tick(t, 5.)),
        Act::Dead => up.mix(&low, tick(t, 5.)),
        // It looks to one side, and then to the other.
        _ => Pose { head: (0., 0.45 * (jerk * TAU).sine(), 0.), ..up },
    };
    let b = &WORKS;
    let j = b.joints(&p);
    let s = b.size;
    let run = t * if act == Act::Attack { 3. } else { 2. };
    for (i, y) in [(0, -1.), (1, 1.)] {
        let hip = j.hips + v(0., y * b.hips * 0.8 * s, 0.);
        let bone = b.hip * 0.52 * s;
        m.on([Zone::LegL, Zone::LegR][i]);
        let (knee, foot) = joint(hip, j.foot[i], (bone, bone), v(1., 0.1 * y, 0.));
        // Two rods to the thigh and one to the shin.
        m.limb(ROD, hip + v(0., 0.045, 0.), knee + v(0., 0.045, 0.), 0.028, 0.028).join_limb(0., ROD, hip - v(0., 0.045, 0.), knee - v(0., 0.045, 0.), 0.028, 0.028);
        m.limb(ROD.up(-0.4), knee, foot, 0.05, 0.04);
        m.put(GREASE, orb(0.085), knee).put(GREASE, orb(0.065), foot + v(0., 0., 0.03)).put(GREASE, orb(0.085), hip);
        m.put(DULL.up(-0.3), block(0.15, 0.085, 0.045, 0.025), foot + v(0.06, 0., -0.04));
        m.on([Zone::ArmL, Zone::ArmR][i]);
        let bone = b.arm * s;
        let (elbow, hand) = joint(j.shoulder[i], j.hand[i], (bone, bone), j.spine.go(v(-0.7, 0.8 * y, -0.4)));
        m.limb(ROD, j.shoulder[i], elbow, 0.045, 0.040).limb(ROD.up(-0.3), elbow, hand, 0.048, 0.038);
        m.put(GREASE, orb(0.085), j.shoulder[i]).put(GREASE, orb(0.07), elbow);
        m.put(DULL.up(-0.1), orb(0.085), hand).join(0., RIM, block(0.05, 0.075, 0.03, 0.01), hand + v(0.05, 0., 0.));
    }
    m.on(Zone::Torso).limb(ROD.up(-0.4), j.chest, j.head + j.look.go(v(0., 0., -0.08)), 0.06, 0.06).turn(ROD, block(0.10, 0.16, 0.07, 0.03), j.hips, j.spine).join_limb(0., ROD, j.hips, j.chest, 0.055, 0.055).join_limb(0., ROD, j.shoulder[0], j.shoulder[1], 0.05, 0.05);
    m.within(j.chest + j.spine.go(v(0., 0., -0.19)), j.spine, |m| {
        // The spring, the train of wheels in front of it, and the sump they run in.
        m.on(Zone::Heart).turn(WHEEL.up(-0.8), Shape::Cyl(0.16, 0.10, 0.03), v(-0.02, 0., 0.), pitch(FRAC_PI_2)).on(Zone::Torso);
        // Dark behind them, or they are only a shine.
        m.turn(SHADE, Shape::Cyl(0.24, 0.02, 0.), v(0.10, 0., 0.02), pitch(FRAC_PI_2));
        wheel(m, WHEEL.up(0.5), 0.135, 8, v(0.19, -0.05, 0.05), run);
        wheel(m, RIM.up(-0.6), 0.075, 6, v(0.215, 0.115, -0.075), -run);
        m.put(GREASE, ball(0.17, 0.20, 0.10), v(0., 0., -0.23));
    });
    m.wear(|m| {
        m.within(j.chest + j.spine.go(v(0., 0., -0.17)), j.spine, |m| {
            // A barrel of a breastplate with a round window in it; the glass went long ago.
            let shell = |m: &mut Model, x: f32| {
                m.put(DULL.up(0.2), ball(0.34, 0.37, 0.40), V::default()).join(0., RIM, Shape::Ring(0.325, 0.024), v(0., 0., -0.17)).cut(VOID, ball(0.295, 0.325, 0.355), V::default()).cut(VOID, block(0.4, 0.6, 0.6, 0.), v(-0.41 * x, 0., 0.)).cut(VOID, block(0.6, 0.6, 0.2, 0.), v(0., 0., 0.50)).cut(VOID, block(0.6, 0.6, 0.2, 0.), v(0., 0., -0.48));
            };
            shell(m, 1.);
            m.cut_turn(VOID, Shape::Cyl(0.215, 0.3, 0.), v(0.40, 0., 0.02), pitch(FRAC_PI_2));
            m.turn(RIM.up(0.4), Shape::Ring(0.225, 0.028), v(0.265, 0., 0.02), pitch(FRAC_PI_2));
            shell(m, -1.);
            for k in 0..8 { let (s, c) = (k as f32 * PI / 4. + 0.39).sine_cosine(); m.dot(v(0.29, 0.225 * c, 0.02 + 0.225 * s), FWD, 0x434a59, 0.).wide(1); }
        });
        // Tassets, and a bell of a cap on either shoulder.
        for y in [-1., 1.] { m.turn(DULL, block(0.12, 0.085, 0.13, 0.02), j.hips + v(0.06, 0.17 * y, -0.06), roll(-0.25 * y)).cut_turn(VOID, block(0.095, 0.06, 0.2, 0.), j.hips + v(0.045, 0.14 * y, -0.06), roll(-0.25 * y)); }
        for (i, y) in [(0, -1.), (1, 1.)] {
            m.within(j.shoulder[i] + j.spine.go(v(0., 0.05 * y, 0.03)), j.spine.then(roll(0.4 * y)), |m| { m.put(DULL.up(0.4), ball(0.19, 0.18, 0.18), V::default()).join(0., RIM, Shape::Ring(0.175, 0.022), v(0., 0., -0.03)).cut(VOID, ball(0.155, 0.145, 0.145), V::default()).cut(VOID, block(0.3, 0.3, 0.2, 0.), v(0., 0., -0.25)); });
            let hip = j.hips + v(0., y * b.hips * 0.8 * s, 0.);
            let bone = b.hip * 0.52 * s;
            let (knee, foot) = joint(hip, j.foot[i], (bone, bone), v(1., 0.1 * y, 0.));
            m.within(foot, aim(knee - foot, FWD), |m| { m.put(DULL.up(0.1), Shape::Cone(0.10, 0.085, 0.11), v(0., 0., 0.17)).join(0., RIM, Shape::Ring(0.10, 0.016), v(0., 0., 0.07)).cut(VOID, Shape::Cone(0.075, 0.06, 0.14), v(0., 0., 0.17)).cut(VOID, block(0.1, 0.2, 0.4, 0.), v(-0.13, 0., 0.17)); });
        }
    });
    m.on(Zone::Head).within(j.head, j.look, |m| {
        // A pot with one round eye in it, a grille to hear by, and the key that winds the whole of it.
        m.put(WHEEL.up(-1.2), Shape::Cyl(0.165, 0.17, 0.02), v(0., 0., 0.03)).put(mat(FIRE).up(-0.3).glow(1.), ball(0.05, 0.085, 0.085), v(0.155, 0., 0.05));
        for k in [-1., 0., 1.] { m.dot(v(0.21, 0.02 * k, 0.05), FWD, HOT, 1.).wide(1); }
        m.wear(|m| {
            m.put(DULL.up(0.3), Shape::Cyl(0.215, 0.20, 0.03), v(0., 0., 0.04)).join(0., RIM, Shape::Ring(0.215, 0.022), v(0., 0., -0.15)).join(0.02, DULL.up(0.5), Shape::Cone(0.215, 0.07, 0.05), v(0., 0., 0.28)).cut(VOID, Shape::Cyl(0.18, 0.18, 0.), v(0., 0., 0.02)).cut(VOID, block(0.3, 0.3, 0.05, 0.), v(0., 0., -0.21)).cut_turn(VOID, Shape::Cyl(0.105, 0.14, 0.), v(0.22, 0., 0.05), pitch(FRAC_PI_2));
            m.turn(RIM.up(0.5), Shape::Ring(0.112, 0.024), v(0.212, 0., 0.05), pitch(FRAC_PI_2));
            for k in 0..3 { m.dot(v(0.215, 0.05 * (k as f32 - 1.), -0.10), FWD, 0x15121b, 0.).wide(1); }
        });
        m.within(v(0., 0., 0.34), yaw(run * PI), |m| {
            m.limb(WHEEL, V::default() - v(0., 0., 0.10), v(0., 0., 0.10), 0.03, 0.03);
            m.turn(WHEEL.up(0.7), Shape::Ring(0.062, 0.024), v(0., -0.080, 0.15), pitch(FRAC_PI_2)).join_turn(0.01, WHEEL.up(0.7), Shape::Ring(0.062, 0.024), v(0., 0.080, 0.15), pitch(FRAC_PI_2));
        });
    });
    m.on(Zone::Held).whole(|m| { m.within(j.hand[1], j.grip, halberd); });
}
fn halberd(m: &mut Model) {
    m.limb(mt(WOOD, 0.2).thin(), v(0., 0., -0.58), v(0., 0., 0.86), 0.032, 0.032).join(0., STEEL.up(-0.5), orb(0.045), v(0., 0., -0.60));
    m.put(STEEL.up(0.4), block(0.13, 0.026, 0.17, 0.012), v(0.14, 0., 0.74)).cut(STEEL, ball(0.13, 0.2, 0.11), v(0.10, 0., 0.96)).cut(STEEL, ball(0.13, 0.2, 0.11), v(0.10, 0., 0.52)).join_limb(0., STEEL.thin(), v(-0.02, 0., 0.74), v(-0.19, 0., 0.69), 0.04, 0.012);
    m.put(STEEL.up(0.8).thin(), Shape::Crystal(0.055, 0.26, 0.09, 4.), v(0., 0., 0.92));
}

// ------------------------------------------------------------ the slime
/// What it was before it had eaten anything else. The rules give it other colours, by what it is made of.
/// Dark where it is deep and light where the lamp comes through the top of it.
const JELLY: Mat = mt(TEAL, -0.5).spec(1.2).of(Stuff::Water).pat(|p| { let deep = p.2 * 3.4 - 1.3; deep + if ((p.0 * 9. + p.1 * 7.).sine() + (p.1 * 11. - p.2 * 8.).sine()) > 1.5 { -0.8 } else { 0. } });
/// How high it stands and how wide it lies, how far forward it leans and how far up it is.
fn wobble(act: Act, t: f32) -> (f32, f32, f32, f32) {
    let s = (t * TAU).sine();
    match act {
        Act::Walk => (1. + 0.17 * s, 1. - 0.09 * s, 0.07 * s, 0.05 * s.larger(0.)),
        // Down and back, as flat as it goes, and then all of it at once.
        Act::Attack => (track(&[1., 0.72, 0.56, 1.42, 0.9, 1.], t), track(&[1., 1.14, 1.24, 0.80, 1.10, 1.], t), track(&[0., -0.09, -0.16, 0.24, 0.10, 0.], t), 0.),
        Act::Stagger => (0.86 + 0.16 * s, 1.08 - 0.10 * s, -0.06, 0.),
        Act::Sleep | Act::Under => (0.34, 1.26, 0., 0.),
        Act::Rise => (track(&[0.34, 0.5, 1.2, 0.95, 1.], t), track(&[1.26, 1.15, 0.9, 1.03, 1.], t), 0., 0.),
        Act::Dead => (1. - 0.78 * t, 1. + 0.32 * t, 0., 0.),
        _ => (1. + 0.05 * s, 1. - 0.025 * s, 0., 0.),
    }
}
pub fn slime(m: &mut Model, act: Act, t: f32) {
    let (h, w, x, z) = wobble(act, t);
    m.within(v(0., 0., z), R::ID, |m| {
        // Lumps, and each is a part that can go a way of its own: one in the middle, five that stand about it, one on top and four that it lies on.
        m.put(JELLY, ball(0.20 * w, 0.215 * w, 0.25 * h), v(x, 0., 0.36 * h));
        for k in 0..5 { let (s, c) = (k as f32 * TAU / 5. + 0.63).sine_cosine(); m.join(0.21, JELLY, ball(0.264 * w, 0.285 * w, 0.42 * h), v(x + c * 0.25 * w, s * 0.27 * w, 0.39 * h)); }
        m.join(0.10, JELLY.up(0.3), ball(0.24 * w, 0.27 * w, 0.22 * h), v(x * 1.6 - 0.12, 0.14, 0.76 * h));
        for (a, b) in [(1., 1.), (1., -1.), (-1., -1.), (-1., 1.)] { m.join(0.148, JELLY.up(-0.5), ball(0.36 * w, 0.38 * w, 0.17), v(a * 0.197 * w, b * 0.214 * w, 0.12)); }
        // Lobes that go out in front and draw the rest after them.
        for (a, r) in [(0.5f32, 0.19), (-0.65, 0.17), (2.3, 0.18), (-2.5, 0.16)] { m.join(0.09, JELLY.up(-0.3), ball(r, r, 0.10), v(a.cosine() * 0.58 * w + x * 0.5, a.sine() * 0.62 * w, 0.09)); }
        // Bubbles on their way up.
        for (a, k, r) in [(1.1f32, 0.62, 0.055), (-1.0, 0.72, 0.045), (2.6, 0.50, 0.06), (0.2, 0.86, 0.04)] { let (s, c) = a.sine_cosine(); m.join(0.015, JELLY.up(1.1), orb(r), v(x + c * 0.47 * w, s * 0.51 * w, k * h)); }
        // It looks out of somebody's skull. He went in head first.
        m.on(Zone::Head).within(v(x * 1.3 + 0.40 * w, -0.03, 0.50 * h + 0.03), pitch(0.10 - x * 0.8).then(roll(0.20)), |m| {
            m.put(BONES, ball(0.20, 0.175, 0.175), v(-0.01, 0., 0.03)).join(0.04, BONES.up(-0.3), block(0.075, 0.09, 0.07, 0.03), v(0.10, 0., -0.12));
            for y in [-0.075, 0.075] { m.join(0., SHADE, orb(0.058), v(0.158, y, 0.01)).dot(v(0.205, y, 0.01), v(1., 0.2 * y, 0.1), 0x78f0dc, 1.); }
            for y in [-0.045, 0.0, 0.045] { m.dot(v(0.18, y, -0.13), FWD, 0x3b2a30, 0.); }
        });
        m.on(Zone::Loose);
        // The rest of him, and the sword that did not help.
        for k in 0..3 { let u = k as f32; m.limb(BONES.up(-0.6).thin(), v(x + 0.12 - 0.12 * u, 0.46 * w, 0.40 * h), v(x + 0.16 - 0.13 * u, 0.60 * w, 0.56 * h + 0.03 * u), 0.028, 0.018); }
        m.within(v(x * 1.5 - 0.22, -0.20, 0.80 * h), aim(v(-0.55, -0.35, 0.8), FWD), |m| { m.limb(STEEL.up(-1.2).thin(), v(0., 0., -0.16), v(0., 0., 0.06), 0.032, 0.032).put(STEEL.up(-0.8), block(0.12, 0.028, 0.026, 0.012), v(0., 0., 0.08)).limb(HIDE.up(-1.2), v(0., 0., 0.08), v(0., 0., 0.24), 0.028, 0.028).join(0., STEEL.up(-0.6), orb(0.040), v(0., 0., 0.26)); });
    });
}
/// Half of one. It has two bubbles to see by and is in a hurry.
pub fn gob(m: &mut Model, act: Act, t: f32) {
    let (h, w, x, z) = wobble(act, t);
    m.within(v(0., 0., z * 1.6), R::ID, |m| {
        // In lumps as the whole is, with one less about the middle.
        m.put(JELLY.up(0.2), ball(0.232 * w, 0.248 * w, 0.216 * h), v(x * 0.7, 0., 0.295 * h));
        for (a, b) in [(1., 1.), (1., -1.), (-1., -1.), (-1., 1.)] { m.join(0.10, JELLY.up(0.2), ball(0.177 * w, 0.189 * w, 0.189 * h), v(x * 0.7 + a * 0.06 * w, b * 0.064 * w, 0.246 * h)); }
        m.join(0.06, JELLY.up(0.5), ball(0.12 * w, 0.13 * w, 0.14 * h), v(x - 0.06, 0.05, 0.47 * h));
        for (a, b) in [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)] { m.join(0.09, JELLY.up(-0.4), ball(0.243 * w, 0.258 * w, 0.10), v(a * 0.10 * w, b * 0.106 * w, 0.075)); }
        for (y, r) in [(-0.10, 0.068), (0.10, 0.055)] { m.put(mt(BONE, 0.4).of(Stuff::Bone), orb(r), v(x * 0.9 + 0.225 * w, y, 0.33 * h)).dot(v(x * 0.9 + 0.225 * w + r, y, 0.33 * h), FWD, 0x15121b, 0.).wide(3); }
        m.limb(BONES.up(-0.4).thin(), v(x - 0.14, -0.12, 0.38 * h), v(x - 0.24, -0.22, 0.52 * h), 0.026, 0.034);
    });
}

#[cfg(test)]
mod tests {
    use crate::same::Same;
    use crate::*;

    /// Fists fall as a weapon would, and nothing of any of them jumps on the way.
    #[test]
    fn a_blow_without_a_weapon_can_be_read_too() {
        for (f, far) in [(Figure::Golem, Zone::ArmR), (Figure::Slime, Zone::Head)] {
            let of = plan(f).slots.iter().filter(|s| s.zone == far).max_by(|a, b| a.at.len().against(&b.at.len()).then(b.part.cmp(&a.part))).unwrap();
            let mut out = vec![];
            let mut at = |t: f32| { pose(f, Act::Attack, t, &mut out); out[of.part as usize].put(of.at) };
            let hit = strike(f);
            assert!((at(hit) - at(hit - 0.04)).len() > (at(hit - 0.14) - at(hit - 0.18)).len(), "{f:?} strikes softly");
            for i in 0..200 { let (a, b) = (at(i as f32 / 200.), at((i + 1) as f32 / 200.)); assert!((a - b).len() < 0.3, "{f:?} jumps {} at {i}", (a - b).len()); }
        }
    }
    /// What they are made of is what the rules go by: enough of each.
    #[test]
    fn they_are_what_they_look_like() {
        let part = |f: Figure, s: Stuff| { let p = plan(f); p.slots.iter().filter(|k| k.stuff == s).count() as f32 / p.slots.len() as f32 };
        for f in [Figure::Golem, Figure::Clockwork, Figure::Slime, Figure::Gob] { println!("{f:?} {} {:?}", plan(f).slots.len(), plan(f).size); }
        assert!(part(Figure::Golem, Stuff::Stone) > 0.85 && part(Figure::Golem, Stuff::Ether) > 0.01);
        assert!(part(Figure::Clockwork, Stuff::Iron) > 0.7 && part(Figure::Clockwork, Stuff::Oil) > 0.04);
        assert!(part(Figure::Slime, Stuff::Water) > 0.7 && part(Figure::Gob, Stuff::Water) > 0.7);
        assert!(plan(Figure::Gob).slots.len() * 2 < plan(Figure::Slime).slots.len() * 11 / 10, "two halves are no more than the whole");
    }
    /// Lumps, none of which is most of it. A part of next to nothing goes along with one of them.
    #[test]
    fn a_slime_and_half_of_one_are_made_of_lumps() {
        for (f, lumps) in [(Figure::Slime, 11), (Figure::Gob, 10)] {
            let p = plan(f);
            let mut many = vec![0usize; p.parts];
            for s in p.slots.iter().filter(|s| s.stuff == Stuff::Water) { many[s.part as usize] += 1; }
            let share = |n: usize| n as f32 / p.slots.len() as f32;
            many.retain(|n| share(*n) > 0.025);
            assert_eq!(many.len(), lumps, "{f:?}: {many:?} of {}", p.slots.len());
            assert!(many.iter().all(|n| share(*n) < 0.3), "{f:?}: {many:?} of {}", p.slots.len());
        }
    }
}
