//! The five who go down.

use crate::same::Same;
use crate::palette::*;
use crate::rig::*;
use crate::sdf::*;
use crate::moves::Grip;
use crate::{Act, Figure, Zone};

const RAG: Mat = mat(DRAB).up(-0.4);
const HOOD: Mat = mat(RUST).up(-0.6);
const COAT: Mat = mat(VIOLET);
const TUNIC: Mat = mat(BLUE).up(0.2);
const ROBE: Mat = mat(LINEN);
const SMOCK: Mat = mat(MOSS);
const DARK: Mat = mat(BLACK).flat(0.2);

/// Everybody's own build.
pub(crate) fn body(who: Figure) -> Body {
    match who {
        Figure::Ratcatcher => Body { stoop: 0.38, shoulders: 0.27, torso: 0.36, ..DELVER },
        Figure::Courier => Body { hip: 0.47, shoulders: 0.21, torso: 0.36, hips: 0.10, ..DELVER },
        Figure::Robber => Body { shoulders: 0.26, ..DELVER },
        _ => DELVER,
    }
}
/// Who stoops looks up from under it.
pub(crate) fn held_up(who: Figure, mut p: Pose) -> Pose { if who == Figure::Ratcatcher { p.head.0 -= 0.1; } p }
/// How somebody lies who has gone over backwards: a little off the floor, for there is a body under the bones.
pub(crate) fn toppled(p: &Pose) -> (V, R) { (v(-p.fall * 0.35, 0., 0.17 * (p.fall / 1.5).abs()), pitch(p.fall)) }

pub fn build(m: &mut Model, who: Figure, act: Act, t: f32) {
    // The lantern goes its own way at the end, and lies beside them.
    let (act, lost) = if act == Act::Dead { (act, smooth(0.45, 0.75, t)) } else { (Act::Idle, 0.) };
    wear(m, who, delver(act, t), lost);
}
/// One of them in any pose, and where their hands are. `lost`: how far the lantern has gone out of the left one.
pub(crate) fn wear(m: &mut Model, who: Figure, p: Pose, lost: f32) -> [Grip; 2] {
    wear_in(m, who, p, lost, false)
}

pub(crate) fn wear_in(m: &mut Model, who: Figure, p: Pose, lost: f32, right: bool) -> [Grip; 2] {
    wear_at(m, who, p, lost, right, |_| {})
}

/// Put on the same clothes with a limb set by the near view.
pub(crate) fn wear_at(m: &mut Model, who: Figure, p: Pose, lost: f32, right: bool, adjust: impl FnOnce(&mut Joints)) -> [Grip; 2] {
    let p = held_up(who, p);
    let b = body(who);
    let mut j = b.joints(&p);
    adjust(&mut j);
    let (at, turn) = toppled(&p);
    m.within(at, turn, |m| match who {
        Figure::Vagrant => vagrant(m, &b, &j, &p),
        Figure::Robber => robber(m, &b, &j, &p),
        Figure::Ratcatcher => ratcatcher(m, &b, &j, &p),
        Figure::Courier => courier(m, &b, &j, &p),
        _ => pilgrim(m, &b, &j, &p),
    });
    let hand = j.hand.map(|h| turn.go(h) + at);
    let lamp = j.lantern.map_or(hand[right as usize], |p| turn.go(p) + at);
    m.within(lamp.lerp(v(-0.1, if right { 0.60 } else { -0.60 }, 0.10), lost), roll(1.5 * lost), |m| lantern(m, V::default(), (p.sway.0 * 1.4 * (1. - lost), p.sway.1 * 2. * (1. - lost))));
    [Grip { at: hand[0], turn }, Grip { at: hand[1], turn: turn.then(j.grip) }]
}

/// Two dark pixels, and a glint if the head is up.
fn eyes(m: &mut Model, j: &Joints, fwd: f32, up: f32, gap: f32, rgb: u32, glow: f32) {
    m.within(j.head, j.look, |m| for s in [-1., 1.] { m.dot(v(fwd, gap * s, up), v(1., 0.3 * s, 0.2), rgb, glow); });
}

fn vagrant(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    legs(m, b, j, mt(DRAB, -1.), HIDE.up(-0.6), 0.075);
    m.turn(RAG, Shape::Cloth(Cloth { h: 0.68, top: 0.17, hem: 0.37, flat: 0.86, folds: 6., deep: 0.035, rag: 0.13, sway: p.sway, phase: p.t * 1.5 }), j.chest + v(-0.02, 0., 0.13), j.spine);
    m.turn(HOOD, Shape::Cloth(Cloth { h: 0.30, top: 0.16, hem: 0.33, flat: 0.85, folds: 5., deep: 0.02, rag: 0.08, sway: (p.sway.0 * 0.4, p.sway.1 * 0.4), phase: 1. }), j.chest + v(-0.01, 0., 0.19), j.spine);
    for i in 0..2 { arm(m, b, j, i, [RAG, mt(DRAB, 0.)], FLESH, 0.078); }
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(HOOD, ball(0.27, 0.26, 0.27), v(-0.02, 0., 0.02)).join_limb(0.12, HOOD, v(-0.10, 0., 0.12), v(-0.36 + p.sway.0 * 0.3, p.sway.1, 0.02), 0.14, 0.03).cut(DARK, ball(0.25, 0.205, 0.215), v(0.21, 0., -0.02));
        m.put(FLESH, ball(0.17, 0.175, 0.17), v(0.07, 0., -0.03)).join(0., HOOD.up(-0.8), ball(0.16, 0.18, 0.10), v(0.07, 0., -0.15));
    });
    eyes(m, j, 0.235, 0.0, 0.08, INK, 0.);
}

fn robber(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    legs(m, b, j, mt(VIOLET, -1.), mt(BLACK, 1.), 0.078);
    m.turn(COAT, Shape::Cloth(Cloth { h: 0.62, top: 0.20, hem: 0.34, flat: 0.82, folds: 4., deep: 0.03, rag: 0.02, sway: p.sway, phase: 0.8 }), j.chest + v(0., 0., 0.12), j.spine);
    m.turn(HIDE, Shape::Ring(0.24, 0.035), j.hips + v(0., 0., 0.12), j.spine).join_turn(0., BRASS, block(0.03, 0.05, 0.045, 0.01), j.hips + j.spine.go(v(0.25, 0., 0.12)), j.spine);
    for i in 0..2 { arm(m, b, j, i, [COAT.up(0.3), COAT.up(0.3)], mt(BLACK, 1.5), 0.08); }
    // The scarf, one end loose behind.
    let teal = mt(TEAL, 0.).up(1.);
    m.turn(teal, Shape::Ring(0.155, 0.07), j.chest + j.spine.go(v(0.02, 0., 0.12)), j.spine);
    let tail = j.chest + v(-0.16, 0.08, 0.14);
    m.limb(teal, tail, tail + v(-0.20 + p.sway.0, 0.06 + p.sway.1, -0.10 - p.sway.0 * 0.4), 0.06, 0.055).join_limb(0.02, teal, tail + v(-0.20 + p.sway.0, 0.06 + p.sway.1, -0.10 - p.sway.0 * 0.4), tail + v(-0.30 + p.sway.0 * 2.2, 0.05 + p.sway.1 * 2.5, -0.28 - p.sway.0 * 0.9), 0.055, 0.045);
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(FLESH, ball(0.18, 0.175, 0.18), v(0.02, 0., -0.02));
        m.join(0.02, teal.up(-0.6), ball(0.17, 0.18, 0.09), v(0.035, 0., -0.135));
        let hat = mt(VIOLET, 0.2);
        m.within(v(-0.03, 0., 0.135), pitch(-0.10), |m| {
            m.put(hat, Shape::Ball(v(0.40, 0.43, 0.05)), V::default()).join(0.03, hat, Shape::Cone(0.20, 0.13, 0.12), v(0., 0., 0.12)).join(0.03, hat, ball(0.14, 0.13, 0.06), v(-0.01, 0., 0.23)).join(0., mt(GOLD, -0.5), Shape::Cyl(0.205, 0.028, 0.01), v(0., 0., 0.055));
        });
    });
    eyes(m, j, 0.20, 0.0, 0.075, INK, 0.);
}

fn ratcatcher(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    legs(m, b, j, mt(MOSS, -0.6), HIDE.up(-1.), 0.085);
    m.turn(SMOCK, Shape::Cloth(Cloth { h: 0.56, top: 0.22, hem: 0.31, flat: 0.9, folds: 5., deep: 0.02, rag: 0.04, sway: p.sway, phase: 0.3 }), j.chest + v(0., 0., 0.10), j.spine);
    // Apron, strap, and a cage on the back with something in it.
    m.turn(HIDE.up(0.4), block(0.05, 0.17, 0.27, 0.04), j.hips + j.spine.go(v(0.25, 0., 0.05)), j.spine.then(pitch(-0.12)));
    m.within(j.chest + j.spine.go(v(-0.30, 0., -0.02)), j.spine, |m| {
        let bar = STEEL.up(-0.5).thin();
        m.put(mt(WOOD, 0.5), Shape::Cyl(0.19, 0.03, 0.01), v(0., 0., -0.17)).join(0., mt(WOOD, 0.5), Shape::Cyl(0.19, 0.03, 0.01), v(0., 0., 0.19));
        for i in 0..8 { let a = i as f32 * std::f32::consts::FRAC_PI_4; m.join_limb(0., bar, v(a.cosine() * 0.17, a.sine() * 0.17, -0.17), v(a.cosine() * 0.17, a.sine() * 0.17, 0.19), 0.016, 0.016); }
        m.put(DARK, Shape::Cyl(0.13, 0.17, 0.01), v(0., 0., 0.));
        m.dot(v(-0.16, 0.04, -0.02), v(-1., 0., 0.), 0xe07148, 0.6).dot(v(-0.16, -0.04, -0.02), v(-1., 0., 0.), 0xe07148, 0.6);
    });
    m.limb(BRASS, j.hips + v(0.05, 0.27, 0.02), j.hips + v(0.07, 0.29, -0.16), 0.035, 0.03);
    for i in 0..2 { arm(m, b, j, i, [SMOCK.up(0.4), mt(DRAB, 0.)], HIDE.up(0.6), 0.088); }
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(FLESH, ball(0.19, 0.19, 0.18), v(0.02, 0., -0.02)).join(0.03, FLESH.up(0.3), orb(0.055), v(0.22, 0., -0.05));
        m.join(0.02, mt(LINEN, 0.), ball(0.13, 0.17, 0.09), v(0.09, 0., -0.15));
        m.put(HIDE.up(0.2), ball(0.215, 0.215, 0.16), v(-0.02, 0., 0.09)).join(0.02, HIDE.up(-0.6), block(0.11, 0.17, 0.02, 0.02), v(0.17, 0., 0.115));
        for s in [-1., 1.] { m.turn(BRASS, Shape::Cyl(0.065, 0.03, 0.01), v(0.12, 0.085 * s, 0.19), pitch(0.9)).join_turn(0., mt(TEAL, 1.5), Shape::Cyl(0.042, 0.036, 0.01), v(0.12, 0.085 * s, 0.19), pitch(0.9)); }
    });
    eyes(m, j, 0.20, 0.0, 0.08, INK, 0.);
}

fn courier(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    legs(m, b, j, mt(LINEN, -1.2), HIDE.up(0.2), 0.066);
    m.turn(TUNIC, Shape::Cloth(Cloth { h: 0.46, top: 0.16, hem: 0.25, flat: 0.8, folds: 5., deep: 0.02, rag: 0., sway: (p.sway.0 * 0.6, p.sway.1 * 0.6), phase: 0.3 }), j.chest + v(0., 0., 0.12), j.spine);
    // Sash from the left shoulder to the right hip, ends flying; satchel on the other side.
    let sash = mt(GOLD, 0.2);
    m.turn(sash, Shape::Ring(0.215, 0.05), j.chest.lerp(j.hips, 0.42), j.spine.then(roll(-0.62)));
    let knot = j.hips + v(-0.06, 0.20, 0.06);
    for (y, k) in [(0.03, 1.), (0.08, 0.75)] { m.limb(sash, knot, knot + v(-0.18 + p.sway.0 * 1.6, y + p.sway.1 * 2., -0.20 * k - p.sway.0 * 0.5), 0.045, 0.04); }
    m.turn(HIDE.up(0.5), block(0.13, 0.07, 0.11, 0.03), j.hips + v(-0.04 + p.sway.0 * 0.4, -0.27, 0.0), yaw(0.1)).join_turn(0., HIDE.up(-0.4), block(0.135, 0.08, 0.05, 0.02), j.hips + v(-0.04 + p.sway.0 * 0.4, -0.27, 0.07), yaw(0.1));
    for i in 0..2 { arm(m, b, j, i, [TUNIC.up(0.4), mt(LINEN, 0.)], FLESH, 0.066); }
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(FLESH, ball(0.185, 0.18, 0.185), v(0.02, 0., 0.));
        let hair = mt(RED, 0.3);
        m.put(hair, ball(0.215, 0.21, 0.19), v(-0.045, 0., 0.055)).join_limb(0.05, hair, v(-0.18, 0., 0.10), v(-0.34 + p.sway.0 * 0.8, p.sway.1 * 1.5, -0.04 - p.sway.0 * 0.4), 0.085, 0.045).join(0.04, hair, ball(0.09, 0.12, 0.06), v(0.11, -0.06, 0.19));
        m.turn(TUNIC.up(0.6), Shape::Ring(0.195, 0.032), v(0., 0., 0.12), pitch(-0.25));
    });
    eyes(m, j, 0.21, -0.02, 0.075, INK, 0.);
}

fn pilgrim(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    legs(m, b, j, ROBE.up(-1.), HIDE.up(-0.5), 0.07);
    m.turn(ROBE, Shape::Cloth(Cloth { h: 0.76, top: 0.17, hem: 0.36, flat: 0.88, folds: 7., deep: 0.03, rag: 0., sway: p.sway, phase: p.t }), j.chest + v(0., 0., 0.13), j.spine);
    // Stole with a gold hem, and beads.
    for s in [-1., 1.] { m.turn(mt(RED, -0.2), block(0.03, 0.05, 0.25, 0.02), j.chest + j.spine.go(v(0.21, 0.09 * s, -0.12)), j.spine.then(pitch(-0.22))).join_turn(0., BRASS, block(0.035, 0.055, 0.03, 0.01), j.chest + j.spine.go(v(0.265, 0.09 * s, -0.35)), j.spine.then(pitch(-0.22))); }
    for i in 0..2 { arm(m, b, j, i, [ROBE, ROBE.up(0.3)], FLESH, 0.085); }
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        // The halo stands behind the head, facing the way they face.
        m.turn(BRASS.up(0.6).glow(0.55), Shape::Ring(0.31, 0.034), v(-0.19, 0., 0.12), pitch(1.35));
        for a in 0..7 { let a = (a as f32 - 3.) * 0.5; m.join_turn(0., BRASS.up(0.6).glow(0.55), Shape::Limb(0.07, 0.034, 0.02), v(-0.19, a.sine() * 0.33, 0.12 + a.cosine() * 0.33), roll(a)); }
        m.put(ROBE.up(0.3), ball(0.245, 0.235, 0.26), v(-0.02, 0., 0.02)).cut(DARK, ball(0.19, 0.16, 0.19), v(0.16, 0., -0.03));
        m.put(FLESH.up(-0.2), ball(0.16, 0.155, 0.17), v(0.04, 0., -0.03));
        m.put(BRASS, block(0.03, 0.03, 0.045, 0.01), v(0.215, 0., 0.185));
    });
    eyes(m, j, 0.195, -0.02, 0.07, INK, 0.);
}

