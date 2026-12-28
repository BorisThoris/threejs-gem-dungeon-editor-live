//! What is already down there on two legs: the Warden, the dead, the thief and the trader.

use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::rig::*;
use crate::sdf::*;
use crate::{Act, Zone};
use std::f32::consts::TAU;

pub const SHADE: Mat = mat(BLACK).flat(0.2);
pub const BONES: Mat = mat(BONE);
pub const HOT: u32 = 0xfffbe0;

/// Breathing.
pub fn still(t: f32) -> Pose {
    let b = (t * TAU).cosine();
    Pose { root: v(0., 0., -0.02 - 0.014 * b), head: (0.03 + 0.03 * (t * TAU - 0.9).cosine(), 0., 0.), hand: [REST_POSE.hand[0] + v(0., 0., 0.012 * b), REST_POSE.hand[1] + v(0., 0., 0.012 * b)], sway: (0., 0.02 * (t * TAU).sine()), t, ..REST_POSE }
}

// ------------------------------------------------------------ the Warden
/// Blacker than anything else's.
pub const ARMOR: Mat = PLATE.up(-0.35);
const GAOLER: Body = Body { size: 1.55, hip: 0.43, torso: 0.45, neck: 0.23, hips: 0.15, shoulders: 0.37, arm: 0.34, stoop: 0.20 };
pub fn warden(m: &mut Model, act: Act, t: f32) {
    let low = Pose { aim: v(0.55, 0.25, -0.62), edge: v(0.75, 0., 0.65), hand: [v(0.18, -0.12, -0.36), v(0.10, 0.14, -0.38)], ..still(t) };
    let p = match act {
        Act::Walk => {
            let (s, c) = (t * TAU).sine_cosine();
            Pose { head: (0.06, -0.15 * c, 0.), hand: [v(0.16 - 0.10 * c, -0.14, -0.34), v(0.08 + 0.10 * c, 0.16, -0.36)], lean: (0.10, 0.05 * s), aim: low.aim, edge: low.edge, ..gait(t, 0.21, 0.11, 0.035, 0.10) }
        }
        Act::Attack => overhead(t, 7),
        Act::Stagger => { let k = sway(t); Pose { root: v(-0.08, 0., -0.06 - 0.03 * k), lean: (-0.24 + 0.16 * k, 0.14 - 0.24 * k), head: (-0.3 + 0.35 * k, 0.2, 0.25 - 0.4 * k), hand: [v(0.24, -0.26, -0.06), v(0.02, 0.24, -0.30)], sway: (0.08, 0.05), foot: [v(0.12, -0.04, 0.), v(-0.14, 0.04, 0.)], ..low } }
        Act::Dead => {
            let down = Pose { root: v(0.10, 0., -0.30), lean: (0.55, 0.1), head: (0.5, 0., 0.2), hand: [v(0.24, -0.16, -0.30), v(0.2, 0.2, -0.30)], foot: [v(0.10, -0.04, 0.), v(-0.22, 0.05, 0.)], sway: (-0.12, 0.04), aim: v(0.6, 0.6, -0.1), ..low };
            keys(t, 6, 9, |f| match f {
                0 => Pose { root: v(-0.10, 0., 0.0), lean: (-0.34, 0.), head: (-0.5, 0., 0.), hand: [v(0.2, -0.30, 0.10), v(0.0, 0.32, 0.06)], aim: v(0.1, 0.5, 0.8), sway: (0.12, 0.), ..low },
                1 => low.mix(&down, 0.7),
                2 => down,
                3 => Pose { root: v(0.18, 0., -0.33), lean: (0.95, 0.12), head: (0.6, 0., 0.3), ..down },
                4 => Pose { root: v(0.22, 0., -0.37), lean: (1.42, 0.15), head: (0.5, 0., 0.3), hand: [v(0.10, -0.24, -0.16), v(0.05, 0.26, -0.16)], ..down },
                _ => Pose { root: v(0.22, 0., -0.35), lean: (1.25, 0.15), head: (0.7, 0., 0.4), hand: [v(0.10, -0.22, -0.20), v(0.05, 0.24, -0.20)], ..down },
            })
        }
        _ => low,
    };
    let (b, s, lit) = (&GAOLER, GAOLER.size, m.lit);
    let j = b.joints(&p);
    legs(m, b, &j, mt(DARK_IRON, -1.2), ARMOR.up(-0.4), 0.075);
    m.on(Zone::Loose).turn(mt(DARK_IRON, -1.1), Shape::Cloth(Cloth { h: 0.64 * s, top: 0.20 * s, hem: 0.33 * s, flat: 0.86, folds: 7., deep: 0.05, rag: 0.26, sway: (p.sway.0 * s, p.sway.1 * s), phase: p.t * 2. }), j.hips + j.spine.go(v(0., 0., 0.24 * s)), j.spine);
    m.turn(mt(LEATHER, -1.), block(0.05, 0.20, 0.36, 0.04), j.hips + v(0.30 + p.sway.0 * 0.4, p.sway.1 * 0.5, -0.08), pitch(-0.10 - p.sway.0)).join_turn(0., ARMOR, block(0.07, 0.24, 0.05, 0.03), j.hips + v(0.31, 0., 0.22), pitch(-0.1));
    m.on(Zone::Torso);
    // What is under the plates: a black cage from the hips to the shoulders, open in front, and a banked fire in it.
    let cage = mt(DARK_IRON, -1.5);
    m.turn(cage, Shape::Cone(0.27, 0.25, 0.24), j.hips + j.spine.go(v(0.02, 0., 0.20)), j.spine);
    m.within(j.chest + j.spine.go(v(0.02, 0., -0.12)), j.spine, |m| {
        m.put(cage, ball(0.345, 0.465, 0.365), V::default()).cut(SHADE, block(0.20, 0.23, 0.21, 0.06), v(0.36, 0., 0.02));
        for z in [-0.17, 0.17] { m.put(ARMOR.up(0.4), Shape::Ring(0.335, 0.022), v(0., 0., z)); }
    });
    // Barrel chest, in two halves, with a grate in the front one.
    m.wear(|m| { m.within(j.chest + j.spine.go(v(0.02, 0., -0.12)), j.spine, |m| for x in [1., -1.] {
        m.put(ARMOR, ball(0.40, 0.52, 0.42), V::default()).cut(ARMOR, ball(0.35, 0.47, 0.37), V::default()).cut(ARMOR, block(0.4, 0.7, 0.7, 0.), v(-0.41 * x, 0., 0.));
        if x > 0. { m.cut(SHADE, block(0.16, 0.19, 0.17, 0.06), v(0.40, 0., 0.02)); }
    }); });
    m.within(j.chest + j.spine.go(v(0., 0., -0.12)), j.spine, |m| {
        m.on(Zone::Heart).put(if lit { mat(FIRE).up(0.2).glow(1.).pat(|p| -p.2 * 7.) } else { mat(BLACK) }, ball(0.10, 0.19, 0.17), v(0.24, 0., -0.02)).on(Zone::Torso);
        m.wear(|m| {
        for y in [-0.12, -0.04, 0.04, 0.12] { m.limb(ARMOR.up(-0.4).thin(), v(0.41, y, -0.17), v(0.41, y, 0.20), 0.020, 0.020); }
        m.put(ARMOR.up(0.5), Shape::Ring(0.43, 0.030), v(0.02, 0., -0.20));
        for y in [-0.27, 0.27] { for z in [-0.12, 0.12] { m.dot(v(0.38, y, z), v(1., y, 0.2), 0xb09a83, 0.).wide(1); } }
        });
    });
    // Three lapped bands where a belly would be.
    m.wear(|m| for k in 0..3 { let w = k as f32; let at = j.hips + j.spine.go(v(0.02, 0., 0.30 - 0.12 * w)); m.turn(ARMOR.up(0.25 - 0.2 * w), Shape::Cone(0.37 - 0.02 * w, 0.33 - 0.02 * w, 0.075), at, j.spine).cut_turn(ARMOR, Shape::Cone(0.285, 0.265, 0.1), at, j.spine); });
    for (i, y) in [(0, -1.), (1, 1.)] {
        // Pauldrons like cage lids, and spikes on them.
        m.put(cage, ball(0.17, 0.17, 0.15), j.shoulder[i]);
        m.wear(|m| { m.within(j.shoulder[i] + j.spine.go(v(0., 0.05 * y, 0.08)), j.spine.then(roll(0.35 * y)), |m| {
            m.put(ARMOR.up(0.2), ball(0.29, 0.28, 0.23), V::default()).cut(ARMOR, ball(0.245, 0.235, 0.185), v(0., 0., -0.01)).cut(ARMOR, block(0.5, 0.5, 0.3, 0.), v(0., 0., -0.36));
            m.put(ARMOR.up(-0.6), Shape::Ring(0.26, 0.045), v(0., 0., -0.06));
            for a in [-0.5f32, 0.5] { m.limb(STEEL.thin(), v(a * 0.24, 0.13 * y, 0.15), v(a * 0.42, 0.26 * y, 0.36), 0.065, 0.012); }
        }); });
        arm(m, b, &j, i, [mt(DARK_IRON, -1.2), ARMOR], mt(LEATHER, -0.4), 0.095);
        m.turn(STEEL.up(-1.), Shape::Cyl(0.16, 0.07, 0.03), j.hand[i].lerp(j.shoulder[i], 0.30), aim(j.hand[i] - j.shoulder[i], FWD));
    }
    // The hood: a peaked iron cowl, and behind its bars a furnace.
    m.on(Zone::Head);
    m.within(j.head + v(0.05, 0., 0.03), j.look, |m| {
        m.put(ARMOR.up(0.1), ball(0.33, 0.31, 0.37), v(-0.02, 0., 0.)).join_limb(0.14, ARMOR.up(0.1), v(-0.05, 0., 0.22), v(-0.17, 0., 0.52), 0.15, 0.03)
            .cut(SHADE, ball(0.24, 0.20, 0.27), v(0.27, 0., -0.05));
        m.put(if lit { mat(FIRE).glow(1.).pat(|p| if p.2 > 0.09 { -2.4 } else if p.2 < -0.11 { 0. } else { -1.2 }) } else { mat(BLACK) }, ball(0.20, 0.185, 0.24), v(0.07, 0., -0.05));
        for y in [-0.11, 0., 0.11] { m.limb(SHADE.thin(), v(0.27 - y * y * 4., y, -0.27), v(0.27 - y * y * 4., y, 0.0), 0.022, 0.022); }
        if lit { for y in [-1., 1.] { for (a, z) in [(0.05, 0.03), (0.10, 0.03), (0.10, 0.09), (0.15, 0.09)] { m.dot(v(0.265 - a * 0.3, y * a, z), v(1., 0., 0.2), HOT, 1.).wide(1); } } }
        m.limb(ARMOR.up(-0.3), v(0.22, -0.18, -0.24), v(0.22, 0.18, -0.24), 0.06, 0.06);
    });
    m.on(Zone::Loose);
    // Chains: across the chest, trailing from the wrist, and the keys.
    let ch = STEEL.up(-0.6).thin();
    m.chain(ch, j.chest + j.spine.go(v(0.34, -0.38, 0.16)), j.hips + j.spine.go(v(0.40, 0.32, 0.16)), 0.05, 8, 0.05);
    let wrist = j.hand[0];
    let end = v(wrist.0 - 0.05 + p.sway.0 * 1.4, wrist.1 - 0.05 + p.sway.1 * 2.5, (wrist.2 - 0.60).larger(0.08));
    m.chain(ch, wrist, end, -0.03, 6, 0.05);
    m.turn(STEEL, Shape::Ring(0.09, 0.028), end, pitch(1.3));
    let belt = j.hips + v(0.18, 0.44, 0.10);
    m.turn(BRASS, Shape::Ring(0.10, 0.022), belt - v(0., 0., 0.06), roll(1.4));
    for (k, a) in [-0.4f32, 0.05, 0.5].into_iter().enumerate() { m.turn(BRASS.thin(), block(0.02, 0.028, 0.10, 0.01), belt + v(0.02, a * 0.16, -0.26 + 0.03 * k as f32), roll(a + p.sway.1)); }
    m.on(Zone::Held).within(j.hand[1], j.grip, cleaver);
}
fn cleaver(m: &mut Model) {
    m.limb(mt(LEATHER, -0.6), v(0., 0., -0.26), v(0., 0., 0.26), 0.05, 0.05).join(0., ARMOR, Shape::Ring(0.08, 0.03), v(0., 0., -0.32));
    let blade = STEEL.up(-0.3).pat(|p| if p.0 > 0.13 { 1.6 } else if (p.2 * 7.).sine() * (p.0 * 23.).cosine() > 0.75 { -1. } else { 0. });
    m.put(blade, block(0.23, 0.038, 0.42, 0.02), v(0.10, 0., 0.68)).cut(STEEL.up(-1.), Shape::Cyl(0.055, 0.2, 0.), v(-0.02, 0., 0.94))
        .cut_turn(STEEL, block(0.2, 0.1, 0.2, 0.), v(-0.14, 0., 1.22), pitch(0.6)).cut(STEEL, ball(0.05, 0.2, 0.06), v(0.34, 0., 0.52));
}

// --------------------------------------------------------------- the dead
const MINER: Body = Body { size: 1.22, hip: 0.43, torso: 0.37, neck: 0.29, hips: 0.10, shoulders: 0.24, arm: 0.28, stoop: 0.20 };
/// How the dead hold themselves, the Husk included, and how much of them is only a heap.
pub fn deadman(act: Act, t: f32) -> (Pose, f32) {
    let up = Pose { aim: v(0.35, 0.2, 0.9), edge: v(0.9, 0., -0.3), hand: [v(0.10, -0.12, -0.32), v(0.20, 0.10, -0.24)], ..still(t) };
    let crouch = Pose { root: v(0.02, 0., -0.30), lean: (0.9, 0.2), head: (0.4, 0.3, 0.5), foot: [v(0.16, -0.06, 0.), v(-0.18, 0.08, 0.)], hand: [v(0.2, -0.2, -0.16), v(0.24, 0.2, -0.12)], aim: v(0.9, 0.5, 0.05), ..up };
    let pose = match act {
        Act::Sleep => return (Pose { sway: (0., 0.), ..crouch }, 1.),
        Act::Rise => return (crouch.mix(&up, track(&[0., 0., 0.35, 1.10, 1.], t)), 1. - smooth(0.02, 0.62, t)),
        Act::Dead => {
            let reel = Pose { lean: (-0.4, 0.2), head: (-0.6, 0.3, 0.5), root: v(-0.08, 0., 0.), hand: [v(0.1, -0.34, 0.1), v(0.1, 0.34, 0.14)], ..up };
            return (reel.mix(&crouch, smooth(0.12, 0.45, t)), smooth(0.10, 0.75, t));
        }
        Act::Walk => { let (s, c) = (t * TAU).sine_cosine(); let g = gait(t, 0.19, 0.13, 0.03, 0.08); Pose { head: (0.05, 0.12 * s, 0.14 * c), aim: up.aim, edge: up.edge, hand: [g.hand[0] - v(0.12, -0.04, 0.16), v(0.22 + 0.05 * c, 0.10, -0.22)], ..g } }
        Act::Attack => overhead(t, 6),
        Act::Stagger => { let k = sway(t); Pose { root: v(-0.08, 0., -0.05), lean: (-0.3 + 0.25 * k, 0.2 - 0.4 * k), head: (-0.4 + 0.5 * k, 0.4, 0.4 - 0.8 * k), hand: [v(0.16, -0.30, 0.02), v(0.1, 0.30, -0.06)], ..up } }
        _ => up,
    };
    (pose, 0.)
}
pub fn bonehand(m: &mut Model, act: Act, t: f32) {
    let (p, heap) = deadman(act, t);
    bones(m, &p, &MINER.joints(&p), &[skull, miners_hat], pick);
    m.heap(heap);
}
/// Plain iron, gone dull and pitted. Not the Warden's: his is brown and black, and this is the grey of a blade.
pub(crate) const DULL: Mat = STEEL.up(-1.1).pat(pits);
/// Its rims, bands and folded edges, where hands and doorposts have kept it bright.
pub(crate) const RIM: Mat = STEEL.up(-0.1);
/// The lantern makes fire of any rust there is: little of it, and dark.
const SCALE: Mat = mt(RUST, -1.5);
fn pits(p: V) -> f32 { let a = (p.1 * 31. + p.2 * 17.).sine() * (p.2 * 37. - p.0 * 23.).sine(); if a > 0.86 { -0.8 } else if a < -0.93 { 0.5 } else { 0. } }
/// What goes under iron: quilted, and gone the brown of old leather. The stitches run up and down and round.
const PADDING: Mat = mt(LEATHER, -0.2).pat(quilt);
fn quilt(p: V) -> f32 { if (p.2 * 52.).sine() > 0.72 || (p.1.arctangent2(p.0) * 7.).sine() > 0.86 { -1.1 } else { 0. } }
/// The same bones in the armour of a gaoler's man. It was made for somebody with flesh on him, so it stands off them, and
/// hangs on them by next to nothing. Every plate is a shell of its own, with his padding to be seen between them, and bone
/// where there never was any.
pub fn ironhand(m: &mut Model, act: Act, t: f32) {
    let (p, heap) = deadman(act, t);
    in_iron(m, &p, &MINER);
    m.heap(heap);
}
/// The same on a body of any build.
pub(crate) fn in_iron(m: &mut Model, p: &Pose, b: &Body) {
    let j = b.joints(p);
    bones(m, p, &j, &[skull, helmet], falchion);
    let band = DULL.up(-0.5);
    padding(m, &j);
    m.wear(|m| {
        // Breast and back, open down the sides where the straps were.
        m.within(j.chest + j.spine.go(v(0.01, 0., -0.13)), j.spine, |m| {
            m.put(DULL, ball(0.265, 0.275, 0.285), v(0.02, 0., 0.)).join(0.03, RIM, ball(0.276, 0.016, 0.288), v(0.02, 0., 0.)).join(0., RIM, Shape::Ring(0.215, 0.022), v(0.01, 0., 0.155)).join_limb(0., SCALE, v(0.19, 0.13, -0.19), v(0.16, 0.19, -0.16), 0.03, 0.02)
                .cut(VOID, ball(0.225, 0.235, 0.25), v(0., 0., 0.)).cut(VOID, block(0.3, 0.4, 0.4, 0.), v(-0.25, 0., 0.)).cut(VOID, block(0.5, 0.5, 0.2, 0.), v(0., 0., 0.375)).cut(VOID, block(0.5, 0.5, 0.1, 0.), v(0., 0., -0.29));
            for y in [-0.18, 0.18] { m.dot(v(0.18, y, 0.09), v(1., y * 2., 0.4), 0x40212a, 0.).wide(1).dot(v(0.2, y, -0.12), v(1., y * 2., -0.2), 0x211521, 0.).wide(1); }
            m.put(DULL.up(-0.2), ball(0.255, 0.27, 0.285), v(-0.03, 0., 0.)).join_limb(0., SCALE, v(-0.24, -0.10, 0.09), v(-0.25, -0.06, 0.02), 0.03, 0.02).join(0., RIM, Shape::Ring(0.215, 0.022), v(0.01, 0., 0.155))
                .cut(VOID, ball(0.225, 0.235, 0.25), v(0., 0., 0.)).cut(VOID, block(0.3, 0.4, 0.4, 0.), v(0.22, 0., 0.)).cut(VOID, block(0.5, 0.5, 0.2, 0.), v(0., 0., 0.375)).cut(VOID, block(0.5, 0.5, 0.1, 0.), v(0., 0., -0.29));
        });
        // Two lapped hoops below, the lower one wider.
        for (z, a, b, mat) in [(-0.36, 0.235, 0.215, DULL), (-0.45, 0.27, 0.25, band)] { m.turn(mat, Shape::Cone(a, b, 0.045), j.chest + j.spine.go(v(0.01, 0., z)), j.spine).cut(VOID, Shape::Cone(a - 0.05, b - 0.05, 0.06), V::default()); }
        for (i, y) in [(0, -1.), (1, 1.)] {
            // A cop on each shoulder and a narrower plate under it.
            m.within(j.shoulder[i] + j.spine.go(v(0., 0.045 * y, 0.02)), j.spine.then(roll(0.45 * y)), |m| {
                m.put(DULL.up(0.3), ball(0.165, 0.15, 0.13), V::default()).join(0., RIM, Shape::Ring(0.145, 0.02), v(0., 0., -0.025)).join(0., SCALE, orb(0.035), v(-0.05 * y, 0.10 * y, 0.065)).cut(VOID, block(0.3, 0.3, 0.2, 0.), v(0., 0., -0.245));
                m.put(band, Shape::Cone(0.125, 0.135, 0.045), v(0., 0.02 * y, -0.105)).cut(VOID, Shape::Cone(0.10, 0.11, 0.06), v(0., 0.02 * y, -0.105));
            });
            // Greaves: a cop on the knee and a plate down the shin, open behind.
            let (knee, foot) = joint(j.hips + v(0., y * 0.09, 0.), j.foot[i], LEG, v(1., 0.2 * y, 0.));
            m.within(foot, aim(knee - foot, FWD), |m| {
                m.put(DULL, Shape::Cone(0.075, 0.09, 0.085), v(0.005, 0., 0.13)).join(0., RIM, ball(0.075, 0.085, 0.065), v(0.03, 0., 0.265)).join(0., SCALE, orb(0.025), v(0.075, 0.03 * y, 0.17)).cut(VOID, block(0.1, 0.2, 0.4, 0.), v(-0.13, 0., 0.13));
            });
        }
    });
}
/// A coat without a front to it under the breast and back, a sleeve to each elbow and a roll of it round each thigh. Every piece
/// is tied on by itself, and stays where it is when the iron over it goes.
fn padding(m: &mut Model, j: &Joints) {
    m.wear(|m| {
        m.within(j.chest + j.spine.go(v(0.01, 0., -0.13)), j.spine, |m| {
            m.put(PADDING, ball(0.222, 0.232, 0.262), v(0., 0., -0.01)).cut(VOID, block(0.5, 0.5, 0.2, 0.), v(0., 0., 0.34)).cut(VOID, block(0.5, 0.5, 0.1, 0.), v(0., 0., -0.32));
        });
        for (i, y) in [(0, -1.), (1, 1.)] {
            let (elbow, _) = joint(j.shoulder[i], j.hand[i], (0.335, 0.335), v(-0.7, 0.8 * y, -0.4));
            m.limb(PADDING.thin(), j.shoulder[i].lerp(elbow, 0.3), j.shoulder[i].lerp(elbow, 0.92), 0.075, 0.068);
            let hip = j.hips + v(0., y * 0.09, 0.);
            let (knee, _) = joint(hip, j.foot[i], LEG, v(1., 0.2 * y, 0.));
            m.limb(PADDING.thin(), hip.lerp(knee, 0.35), hip.lerp(knee, 0.8), 0.075, 0.07);
        }
    });
}
/// Low in the crown, long in the neck, with a brow over the slit and a jaw under it. The slit goes in as far as the bone: his
/// own eyes look out of the dark.
fn helmet(m: &mut Model) {
    m.wear(|m| {
        m.put(DULL.up(0.2), ball(0.268, 0.258, 0.20), v(0., 0., 0.055)).join(0., DULL, Shape::Cone(0.215, 0.262, 0.115), v(0., 0., -0.07))
            // Jaw: two plates that meet in an edge, under a slit that goes round to the temples.
            .join_turn(0.01, DULL, block(0.02, 0.12, 0.07, 0.01), v(0.215, -0.08, -0.13), yaw(-0.5).then(pitch(0.22))).join_turn(0.01, DULL, block(0.02, 0.12, 0.07, 0.01), v(0.215, 0.08, -0.13), yaw(0.5).then(pitch(0.22)))
            .cut(SHADE, block(0.2, 0.3, 0.055, 0.), v(0.424, 0., 0.004)).cut_turn(SHADE, block(0.2, 0.1, 0.055, 0.), v(0.363, 0.248, 0.004), yaw(0.6)).cut_turn(SHADE, block(0.2, 0.1, 0.055, 0.), v(0.363, -0.248, 0.004), yaw(-0.6))
            // Brow and comb.
            .join_turn(0., RIM, block(0.03, 0.115, 0.022, 0.01), v(0.245, -0.09, 0.082), yaw(-0.38)).join_turn(0., RIM, block(0.03, 0.115, 0.022, 0.01), v(0.245, 0.09, 0.082), yaw(0.38))
            .join(0., RIM, ball(0.275, 0.016, 0.215), v(-0.01, 0., 0.065))
            .join(0., SCALE, orb(0.045), v(-0.10, 0.20, 0.10)).join(0., SCALE, orb(0.035), v(-0.02, -0.235, -0.02));
    });
}
const LEG: (f32, f32) = (0.265, 0.265);
fn bones(m: &mut Model, p: &Pose, j: &Joints, head: &[fn(&mut Model)], tool: fn(&mut Model)) {
    let (dim, thin) = (BONES.up(-0.9).thin(), BONES.up(-0.5).thin());
    for (i, y) in [(0, -1.), (1, 1.)] {
        m.on([Zone::LegL, Zone::LegR][i]).bend([dim, thin], j.hips + v(0., y * 0.09, 0.), j.foot[i], LEG, v(1., 0.2 * y, 0.), [0.045, 0.055, 0.038]);
        m.join(0.02, thin, ball(0.12, 0.06, 0.045), j.foot[i] + v(0.05, 0., -0.03));
        m.on([Zone::ArmL, Zone::ArmR][i]).bend([dim, thin], j.shoulder[i], j.hand[i], (0.335, 0.335), v(-0.7, 0.8 * y, -0.4), [0.048, 0.04, 0.036]);
        m.join(0., BONES, orb(0.075), j.hand[i]).join(0.02, BONES, orb(0.065), j.shoulder[i]);
    }
    m.on(Zone::Torso).turn(dim, block(0.09, 0.13, 0.06, 0.05), j.hips, j.spine).join_limb(0.02, dim, j.hips, j.chest, 0.05, 0.05);
    m.on(Zone::Heart).turn(SHADE, ball(0.13, 0.15, 0.22), j.chest + j.spine.go(v(0.01, 0., -0.15)), j.spine).on(Zone::Torso);
    for k in 0..4 { let w = k as f32; m.turn(BONES.thin(), Shape::Ring(0.145 + 0.018 * w, 0.026), j.chest + j.spine.go(v(0.02, 0., -0.31 + 0.105 * w)), j.spine.then(pitch(0.18))); }
    m.limb(BONES, j.shoulder[0], j.shoulder[1], 0.045, 0.045);
    m.limb(dim, j.chest - j.spine.2 * 0.1, j.head, 0.055, 0.055);
    // What is left of his shift clothes.
    m.on(Zone::Loose).turn(mt(DRAB, -1.), Shape::Cloth(Cloth { h: 0.38, top: 0.14, hem: 0.21, flat: 0.8, folds: 4., deep: 0.02, rag: 0.16, sway: p.sway, phase: 0. }), j.hips + v(0., 0., 0.08), j.spine);
    m.on(Zone::Head).whole(|m| { m.within(j.head, j.look, |m| for f in head { f(m); }); });
    m.on(Zone::Held).whole(|m| { m.within(j.hand[1], j.grip, tool); });
}
fn skull(m: &mut Model) {
    m.put(BONES.up(0.2), ball(0.21, 0.195, 0.19), v(-0.01, 0., 0.03)).join(0.04, BONES, block(0.085, 0.10, 0.075, 0.03), v(0.11, 0., -0.12));
    for y in [-0.08, 0.08] { m.join(0., SHADE, orb(0.062), v(0.165, y, 0.005)).dot(v(0.22, y, 0.005), v(1., 0.2 * y, 0.1), 0xffae3b, 1.); }
    for y in [-0.05, 0.0, 0.05] { m.dot(v(0.20, y, -0.13), FWD, 0x3b2a30, 0.); }
}
/// A miner's helmet with a dead lamp.
fn miners_hat(m: &mut Model) {
    m.put(mt(RUST, -0.4).spec(1.), ball(0.22, 0.21, 0.15), v(-0.04, 0., 0.13)).cut(SHADE, block(0.4, 0.4, 0.2, 0.), v(0., 0., -0.09))
        .join_turn(0., mt(RUST, -0.7), Shape::Cyl(0.25, 0.018, 0.01), v(0., 0., 0.115), pitch(-0.05)).join_turn(0., STEEL.up(-0.6), Shape::Cyl(0.06, 0.05, 0.02), v(0.19, 0., 0.20), pitch(1.2));
}
/// One end of its head is a point, and the other a blade that lies across.
pub(crate) fn pick(m: &mut Model) {
    m.limb(mt(WOOD, 0.4).thin(), v(0., 0., -0.36), v(0., 0., 0.62), 0.032, 0.032);
    let steel = STEEL.thin();
    m.limb(steel, v(0., 0., 0.60), v(0.20, 0., 0.57), 0.05, 0.04).join_limb(0.02, steel.up(0.8), v(0.20, 0., 0.57), v(0.36, 0., 0.46), 0.04, 0.01)
        .join_limb(0.02, steel, v(0., 0., 0.60), v(-0.20, 0., 0.57), 0.05, 0.04).join_turn(0.02, steel.up(0.5), block(0.075, 0.05, 0.014, 0.006), v(-0.26, 0., 0.53), pitch(-0.5));
}
/// Short, broad and badly kept.
fn falchion(m: &mut Model) {
    m.limb(mt(LEATHER, -0.5), v(0., 0., -0.14), v(0., 0., 0.08), 0.034, 0.034).join(0., STEEL, block(0.10, 0.045, 0.025, 0.012), v(0.01, 0., 0.10));
    m.put(STEEL.thin().pat(|p| if p.0 > 0.045 { 1.2 } else { -0.4 }), block(0.075, 0.024, 0.27, 0.012), v(0.03, 0., 0.38)).cut_turn(STEEL.up(0.8), block(0.2, 0.1, 0.08, 0.), v(0.01, 0., 0.70), pitch(0.75)).cut(STEEL, orb(0.028), v(0.105, 0., 0.30));
}
// ---------------------------------------------------------- the thief, the trader
const SMALL: Body = Body { size: 0.62, hip: 0.36, torso: 0.40, neck: 0.42, hips: 0.14, shoulders: 0.26, arm: 0.32, stoop: 0.34 };
pub fn cutpurse(m: &mut Model, act: Act, t: f32) {
    let quick = (t * TAU * 2.).sine();
    let p = match act {
        Act::Walk => Pose { hand: [v(0.26, 0.10, -0.20), v(0.26, -0.10, -0.20)], ..gait(t, 0.30, 0.24, 0.05, 0.22) },
        Act::Carry => Pose { hand: [v(0.24, 0.08, 0.50), v(0.24, -0.08, 0.50)], head: (0.1, 0., 0.), ..gait(t, 0.30, 0.24, 0.05, -0.18) },
        Act::Stagger => { let k = sway(t); Pose { root: v(-0.1, 0., -0.12), lean: (-0.6 + 0.3 * k, 0.2), head: (-0.4, 0.3, 0.4 - 0.7 * k), hand: [v(0.2, -0.4, 0.2), v(0.2, 0.4, 0.1)], foot: [v(0.25, -0.05, 0.08), v(-0.1, 0.05, 0.)], ..still(t) } }
        // It lies on the floor where it stood. A hand that reached into the floor would lift all of it off.
        Act::Down => Pose { root: v(-0.25, 0., -0.17), lean: (1.45, 0.25), hand: [v(0., 0.35, 0.25), v(0., 0., 0.3)], foot: [v(-0.15, 0.05, 0.05), v(-0.25, 0.05, 0.05)], ..still(t) },
        Act::Dead => { let i = Pose { sway: (0., 0.), ..still(0.) }; keys(t, 4, 9, |f| match f {
            0 => Pose { root: v(-0.12, 0., 0.05), lean: (-0.7, 0.2), head: (-0.6, 0.3, 0.4), hand: [v(0.1, -0.5, 0.2), v(0.1, 0.5, 0.2)], foot: [v(0.25, -0.05, 0.12), v(0.05, 0.05, 0.05)], sway: (0.15, 0.), ..i },
            1 => Pose { root: v(-0.05, 0., -0.18), lean: (0.5, 0.2), head: (0.5, 0., 0.3), hand: [v(0.2, -0.3, -0.2), v(0.3, 0.2, -0.2)], ..i },
            2 => Pose { root: v(0.05, 0., -0.28), lean: (1.1, 0.2), head: (0.5, 0.3, 0.4), hand: [v(0.2, -0.3, 0.1), v(0.4, 0.1, 0.1)], foot: [v(-0.1, -0.05, 0.), v(-0.25, 0.05, 0.)], ..i },
            _ => Pose { root: v(0.08, 0., -0.30), lean: (1.35, 0.25), head: (0.3, 0.3, 0.5), hand: [v(0.15, -0.35, 0.25), v(0.45, 0.1, 0.2)], foot: [v(-0.15, -0.05, 0.), v(-0.3, 0.05, 0.)], ..i },
        }) }
        _ => Pose { hand: [v(0.28, 0.08, -0.20 + 0.03 * quick), v(0.28, -0.08, -0.20 - 0.03 * quick)], head: (0., 0.5 * (t * TAU).sine(), 0.), ..still(t) },
    };
    let j = SMALL.joints(&p);
    let cloth = mt(TEAL, -0.9);
    legs(m, &SMALL, &j, mt(DRAB, -1.2), mt(LEATHER, -0.6), 0.10);
    m.on(Zone::Loose);
    // The sack is half the size of the thief.
    let sack = mt(LEATHER, 0.4);
    let back = j.chest + j.spine.go(v(-0.23, 0., -0.02 + 0.03 * quick));
    m.turn(sack, ball(0.24, 0.27, 0.27), back, j.spine).join_limb(0.06, sack, back + v(0.03, 0., 0.20), back + v(0.08, 0.02, 0.36), 0.08, 0.10).join_turn(0., mt(RED, 0.), Shape::Ring(0.075, 0.03), back + v(0.05, 0., 0.27), j.spine)
        .join_turn(0., mt(DRAB, 0.3), block(0.03, 0.09, 0.08, 0.01), back + v(-0.21, 0.10, 0.02), yaw(-0.4)).dot(back + v(-0.10, -0.12, 0.24), v(-0.5, -0.5, 0.8), 0x2cc3cc, 0.9);
    m.on(Zone::Torso).turn(cloth, Shape::Cloth(Cloth { h: 0.36, top: 0.12, hem: 0.22, flat: 0.9, folds: 5., deep: 0.02, rag: 0.09, sway: (p.sway.0 * 0.5, p.sway.1 * 0.5), phase: 0. }), j.chest + v(0., 0., 0.06), j.spine);
    for i in 0..2 { arm(m, &SMALL, &j, i, [cloth, cloth.up(0.5)], mt(MOSS, 1.), 0.095); }
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(cloth.up(0.7), ball(0.20, 0.20, 0.20), v(-0.02, 0., 0.03)).join_limb(0.07, cloth.up(0.7), v(-0.10, 0., 0.10), v(-0.36, 0.03, 0.12 + p.sway.0 * 0.4), 0.10, 0.025).cut(SHADE, ball(0.15, 0.145, 0.13), v(0.14, 0., -0.02));
        m.limb(mt(MOSS, 1.), v(0.08, 0., -0.06), v(0.25, 0., -0.09), 0.055, 0.03);
        for y in [-0.07, 0.07] { m.dot(v(0.13, y, 0.0), v(1., 0., 0.4), 0xffe38a, 1.); }
    });
}

pub fn shopkeeper(m: &mut Model, attention: f32) {
    let b = Body { size: 1.05, stoop: 0.22, shoulders: 0.28, ..DELVER };
    let s = attention.clamp(0., 1.);
    let p = Pose { hand: [v(0.30 + 0.04 * s, 0.06, -0.16 + 0.02 * s), v(0.30, -0.06, -0.16)], head: (0.05 + 0.08 * s, 0., 0.), ..still(0.) };
    let j = b.joints(&p);
    let robe = mt(VIOLET, -0.4);
    m.turn(robe, Shape::Cloth(Cloth { h: 0.88, top: 0.22, hem: 0.46, flat: 0.9, folds: 7., deep: 0.03, rag: 0., sway: p.sway, phase: 0.5 }), j.chest + v(0., 0., 0.13), j.spine);
    m.turn(mt(RED, 0.), Shape::Ring(0.27, 0.055), j.hips + v(0.02, 0., 0.12), pitch(0.1));
    // A pack hung with wares.
    m.turn(HIDE, block(0.18, 0.30, 0.34, 0.08), j.chest + v(-0.32, 0., -0.02), pitch(0.1)).join_limb(0., mt(RED, 0.4), j.chest + v(-0.32, -0.31, 0.38), j.chest + v(-0.32, 0.31, 0.38), 0.10, 0.10);
    m.limb(mt(WOOD, 0.5).thin(), j.chest + v(-0.30, 0.34, -0.2), j.chest + v(-0.28, 0.44, 0.80), 0.03, 0.03);
    lantern(m, j.chest + v(-0.26, 0.47, 0.78), (0., 0.06 * s));
    for i in 0..2 { arm(m, &b, &j, i, [robe.up(0.4), robe.up(0.7)], mt(LINEN, 0.), 0.10); }
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(robe.up(0.6), ball(0.28, 0.27, 0.28), v(-0.02, 0., 0.03)).join_limb(0.1, robe.up(0.6), v(-0.08, 0., 0.16), v(-0.30, 0.06, 0.26), 0.13, 0.05).cut(SHADE, ball(0.21, 0.19, 0.19), v(0.18, 0., -0.02));
        // A mask with a long smile.
        m.put(mt(BONE, 0.3), ball(0.13, 0.15, 0.17), v(0.12, 0., -0.03));
        for y in [-0.075, 0.075] { m.dot(v(0.24, y, 0.02), FWD, INK, 0.).dot(v(0.24, y * 0.8, -0.07), FWD, 0x7f2431, 0.); }
        m.dot(v(0.25, 0., -0.10), FWD, 0x7f2431, 0.);
    });
}
