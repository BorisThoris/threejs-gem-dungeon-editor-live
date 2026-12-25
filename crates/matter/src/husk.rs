//! What stands up out of other creatures' leavings.

use crate::same::Same;
use crate::foes::{ARMOR, BONES, DULL, RIM, SHADE, deadman};
use crate::palette::*;
use crate::rig::*;
use crate::sdf::*;
use crate::vermin::wing;
use crate::{Act, Zone};
use std::f32::consts::TAU;

const SEAM: Mat = mat(&[0x2cc3cc, 0x78f0dc, 0x78f0dc, 0x78f0dc, 0xeafff2]).glow(1.);
fn seam(m: &mut Model, at: &[V], r: f32) { for p in at.windows(2) { m.limb(SEAM.thin(), p[0], p[1], r, r); } }


const PATCHED: Body = Body { size: 1.30, hip: 0.42, torso: 0.38, neck: 0.25, hips: 0.13, shoulders: 0.27, arm: 0.31, stoop: 0.30 };
/// Nobody's body. Its left side was a miner's, its right a gaoler's; one arm was a wing and the face never quite met.
pub fn husk(m: &mut Model, act: Act, t: f32) {
    let (mut p, heap) = deadman(act, t);
    // One leg is longer than the other, and the head is too heavy.
    let (s, c) = (t * TAU).sine_cosine();
    p.head.2 += 0.24;
    p.lean.1 += 0.10 + if act == Act::Walk { 0.12 * s } else { 0. };
    if act == Act::Walk { p.root.2 -= 0.035 * (1. + c); }
    let b = &PATCHED;
    let j = b.joints(&p);
    let (dim, thin) = (BONES.up(-0.8).thin(), BONES.up(-0.4).thin());
    m.on(Zone::LegL);
    // A bone leg, and an iron one that was made for somebody bigger.
    m.bend([dim, thin], j.hips + v(0., -0.12, 0.), j.foot[0], (0.28, 0.28), v(1., -0.2, 0.), [0.05, 0.06, 0.042]);
    m.join(0.02, thin, ball(0.13, 0.07, 0.05), j.foot[0] + v(0.05, 0., -0.03)).put(SEAM, orb(0.035), j.hips + v(0.08, -0.14, -0.05));
    m.on(Zone::LegR).bend([mt(DRAB, -1.2), ARMOR.up(0.2)], j.hips + v(0., 0.13, 0.), j.foot[1], (0.28, 0.28), v(1., 0.25, 0.), [0.11, 0.105, 0.125]);
    m.join(0.03, ARMOR.up(0.2), ball(0.18, 0.12, 0.09), j.foot[1] + v(0.05, 0., 0.));
    m.on(Zone::Loose);
    // A thief's skirt on one side, a knight's red on the other.
    let drape = |h, top, hem, side| Shape::Cloth(Cloth { h, top, hem, flat: 0.7, folds: 4., deep: 0.03, rag: 0.18, sway: (p.sway.0, p.sway.1 + side), phase: p.t * 2. });
    m.turn(mt(TEAL, -1.), drape(0.42, 0.13, 0.19, -0.05), j.hips + v(-0.02, -0.07, 0.10), j.spine).turn(mt(RED, -0.9), drape(0.52, 0.11, 0.15, 0.05), j.hips + v(0.01, 0.10, 0.10), j.spine);
    m.on(Zone::Torso).within(j.chest, j.spine, |m| {
        // Ribs with nothing behind them.
        m.on(Zone::Heart).put(SHADE, ball(0.14, 0.17, 0.23), v(0., -0.07, -0.16)).on(Zone::Torso);
        for k in 0..4 { let w = k as f32; m.turn(BONES.thin(), Shape::Ring(0.165 + 0.018 * w, 0.028), v(0.01, -0.07, -0.34 + 0.11 * w), pitch(0.18).then(roll(-0.14))); }
        // The gaoler's breastplate, still warm behind one bar of its grate.
        m.put(ARMOR.up(0.3), ball(0.22, 0.20, 0.29), v(0.03, 0.15, -0.14)).cut(SHADE, block(0.10, 0.05, 0.09, 0.02), v(0.24, 0.16, -0.12)).put(mat(FIRE).up(-0.4).glow(0.8), block(0.02, 0.05, 0.08, 0.01), v(0.17, 0.16, -0.12)).limb(ARMOR.thin(), v(0.24, 0.16, -0.22), v(0.24, 0.16, -0.02), 0.016, 0.016);
        // Somebody's sack, stitched over a gap in the back.
        m.put(mt(LEATHER, 0.1), ball(0.15, 0.20, 0.18), v(-0.17, 0.02, -0.12));
        seam(m, &[v(0.19, 0.02, 0.08), v(0.26, -0.02, -0.03), v(0.25, 0.03, -0.14), v(0.25, -0.03, -0.25), v(0.19, 0.01, -0.36)], 0.022);
        seam(m, &[v(-0.30, -0.10, 0.02), v(-0.33, 0.04, -0.06), v(-0.31, 0.16, -0.02)], 0.020);
    });
    m.on(Zone::ArmR);
    // The good arm: iron to the elbow, a gaoler's fist, and what was left of the cleaver.
    m.turn(ARMOR.up(0.4), ball(0.19, 0.18, 0.15), j.shoulder[1] + v(0., 0.02, 0.05), j.spine.then(roll(0.3)));
    m.limb(STEEL.thin(), j.shoulder[1] + v(0., 0.08, 0.14), j.shoulder[1] + v(-0.02, 0.18, 0.30), 0.05, 0.012);
    arm(m, b, &j, 1, [mt(DARK_IRON, -1.), ARMOR.up(0.2)], mt(LEATHER, -0.3), 0.085);
    seam(m, &[j.shoulder[1] + v(0.12, -0.10, 0.07), j.shoulder[1] + v(0.15, -0.02, -0.07), j.shoulder[1] + v(0.12, 0.09, -0.10)], 0.022);
    m.on(Zone::Held).within(j.hand[1], j.grip, |m| {
        m.limb(mt(LEATHER, -0.6), v(0., 0., -0.20), v(0., 0., 0.16), 0.042, 0.042);
        let blade = STEEL.up(-0.5).pat(|p| if p.0 > 0.10 { 1.5 } else { 0. });
        m.put(blade, block(0.15, 0.032, 0.25, 0.02), v(0.06, 0., 0.40)).cut_turn(STEEL.up(0.6), block(0.3, 0.1, 0.12, 0.), v(0.08, 0., 0.72), pitch(-0.7)).cut(STEEL, orb(0.05), v(0.22, 0., 0.34));
    });
    // The other arm was a wing. It still tries.
    let (up, sweep) = match act {
        Act::Attack => (track(&[0.0, 0.5, 0.9, -0.5, -0.8, -0.8], t), 0.1),
        Act::Stagger => (0.5, 0.2),
        Act::Dead => (0.8, 0.),
        Act::Rise => (-0.6 - 0.32 * smooth(0.6, 1., t), 0.2),
        _ => (-0.92 + 0.07 * s, 0.12),
    };
    m.on(Zone::ArmL);
    m.within(j.shoulder[0], R::ID, |m| wing(m, [mt(DRAB, -0.3).thin(), mt(VIOLET, -0.5).thin()], -1., 0.80, up, sweep, 6));
    m.put(SEAM, orb(0.055), j.shoulder[0]).join(0., SEAM, orb(0.04), j.shoulder[0] + v(0.05, 0.05, 0.06));
    m.on(Zone::Torso);
    seam(m, &[j.chest + j.spine.go(v(0.08, -0.10, 0.08)), j.chest + j.spine.go(v(0.11, 0., 0.10)), j.chest + j.spine.go(v(0.08, 0.10, 0.09))], 0.024);
    m.on(Zone::Head).whole(|m| { m.within(j.head, j.look, |m| { face(m); cap(m); }); });
    plates(m, &j);
    m.heap(heap);
}
/// What it can put on, if there is iron lying about: it stands up without. Each is a shell of its own and hangs by its straps.
fn plates(m: &mut Model, j: &Joints) {
    m.wear(|m| {
        m.within(j.chest + j.spine.go(v(0.01, 0., -0.13)), j.spine, |m| {
            for (x, y) in [(1., 0.02), (-1., -0.02)] {
                m.put(DULL, ball(0.315, 0.385, 0.30), v(0., y, 0.)).join(0.02, RIM, ball(0.325, 0.018, 0.305), v(0., -0.08, 0.))
                    .cut(VOID, ball(0.275, 0.345, 0.265), v(0., y, 0.)).cut(VOID, block(0.4, 0.6, 0.6, 0.), v(-0.32 * x, 0., 0.)).cut(VOID, block(0.6, 0.6, 0.2, 0.), v(0., 0., 0.39)).cut(VOID, block(0.6, 0.6, 0.12, 0.), v(0., 0., -0.32));
            }
        });
        for (i, y) in [(0, -1.), (1, 1.)] {
            m.within(j.shoulder[i] + j.spine.go(v(0., 0.05 * y, 0.05)), j.spine.then(roll(0.45 * y)), |m| {
                m.put(DULL.up(0.3), ball(0.24, 0.22, 0.19), V::default()).join(0., RIM, Shape::Ring(0.215, 0.022), v(0., 0., -0.02)).cut(VOID, ball(0.205, 0.185, 0.155), v(0., 0., -0.01)).cut(VOID, block(0.4, 0.4, 0.2, 0.), v(0., 0., -0.24));
            });
        }
        // Down the shin of the bone leg; the other is iron already.
        let up = j.hips + v(0., -0.12, 0.) - j.foot[0];
        m.within(j.foot[0], aim(up, FWD), |m| { m.put(DULL, Shape::Cone(0.10, 0.115, 0.11), v(0.01, 0., 0.17)).cut(VOID, Shape::Cone(0.075, 0.09, 0.13), v(0.01, 0., 0.17)).cut(VOID, block(0.1, 0.2, 0.4, 0.), v(-0.13, 0., 0.17)); });
    });
}
/// A bowl of a helmet, over both halves of the head.
fn cap(m: &mut Model) {
    m.wear(|m| { m.put(DULL.up(0.2), ball(0.285, 0.29, 0.25), v(-0.01, 0.01, 0.07)).join(0., RIM, Shape::Ring(0.28, 0.022), v(-0.01, 0.01, 0.09)).cut(VOID, ball(0.25, 0.255, 0.215), v(-0.01, 0.01, 0.065)).cut(VOID, block(0.5, 0.5, 0.3, 0.), v(0., 0., -0.225)); });
}
/// Half a skull and half an iron hood, pushed together out of true. One eye is a miner's lamp-orange, the other a hole
/// with light in it that runs down the cheek; the jaw belongs to neither.
fn face(m: &mut Model) {
    m.put(BONES.up(0.2), ball(0.20, 0.13, 0.20), v(0., -0.08, 0.05)).join(0.03, BONES, block(0.07, 0.07, 0.06, 0.03), v(0.11, -0.08, -0.09));
    m.put(ARMOR.up(0.5), ball(0.22, 0.14, 0.23), v(-0.01, 0.09, 0.01)).join_limb(0.08, ARMOR.up(0.5), v(-0.03, 0.09, 0.14), v(-0.11, 0.13, 0.34), 0.10, 0.025);
    m.cut(SHADE, orb(0.062), v(0.18, -0.09, 0.05)).cut(SHADE, ball(0.10, 0.065, 0.10), v(0.20, 0.09, -0.03));
    // The jaw hangs open, off to one side.
    m.put(BONES.up(-0.5), block(0.075, 0.095, 0.035, 0.02), v(0.10, 0.03, -0.27)).put(SHADE, ball(0.08, 0.09, 0.06), v(0.07, 0., -0.19));
    for k in -2..=1 { m.limb(BONES.up(0.5).thin(), v(0.165, 0.04 * k as f32 + 0.04, -0.25), v(0.165, 0.04 * k as f32 + 0.04, -0.205), 0.013, 0.010); }
    seam(m, &[v(0.03, 0.01, 0.25), v(0.16, -0.01, 0.18), v(0.21, 0.025, 0.08), v(0.20, -0.005, -0.02), v(0.17, 0.02, -0.12)], 0.019);
    m.dot(v(0.18, -0.09, 0.05), v(1., 0., 0.1), 0xffae3b, 1.);
    for (z, r) in [(0.00, 2), (-0.06, 2), (-0.12, 1), (-0.18, 1)] { m.dot(v(0.19, 0.095, z), v(1., 0., 0.1), if z > -0.05 { 0xeafff2 } else { 0x78f0dc }, 1.).wide(r); }
}
