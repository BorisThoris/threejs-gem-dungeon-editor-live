//! What the player sees of themselves. The eye is at the origin: x ahead, y right, z up. A hand is about 0.24 across and
//! two units away.
//!
//! Weapons stand up z from the middle of the grip with the edge towards x. Guns point their barrel up z, with the
//! underside towards x.
//!
//! Over the gloves and sleeves goes a dead man's iron. It is `worn`: whoever draws a hand leaves out what the player has not got on.

use crate::same::Same;
use crate::same::Alike;
mod tools;
mod crossbow;
pub(crate) use crossbow::bolt;
pub use crossbow::{bolt_in_rail, crossbow_fingers, crossbow_frame, crossbow_grips, shaft_length};
pub use tools::{SHAFT, STAFF_GRIP, arrow, bow_nocking, bow_release, fitting, loose, nocked};
pub(crate) use tools::in_hand;

use crate::foes::{DULL, RIM, SHADE};
use crate::guns::{blunderbuss, grain, pistol};
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Zone};
use std::f32::consts::{FRAC_PI_2, TAU};

const GLOVE: Mat = mat(LEATHER).up(-1.2).pat(worn);
const GUARD: Mat = STEEL.up(-1.5);
const TIP: Mat = mat(SKIN).up(-0.7);
const SLEEVE: Mat = mat(DRAB).up(-1.5).pat(weave);
const GRIP: Mat = mat(LEATHER).up(-1.1);
fn cell(p: V, k: f32, s: u32) -> f32 { hash2((p.0 * k).floor() as i32 + (p.1 * k).floor() as i32 * 57, (p.2 * k).floor() as i32, s) }
fn worn(p: V) -> f32 { let h = cell(p, 60., 3); if h > 0.93 { 0.6 } else if h < 0.06 { -0.6 } else { 0. } }
fn weave(p: V) -> f32 { let h = cell(p, 46., 4); (if h > 0.86 { 0.45 } else if h < 0.12 { -0.45 } else { 0. }) + 0.35 * (p.2 * 26. + (p.1.arctangent2(p.0) * 2.).sine() * 1.6).sine() }
fn nicked(p: V) -> f32 { let h = hash2((p.0 * 70.).floor() as i32, (p.2 * 26.).floor() as i32, 12); if h > 0.94 { -0.9 } else if h < 0.05 { 0.6 } else { 0. } }

/// Where the cord lies across the fingers, and where a bolt sits between the thumb and forefinger.
pub const STRING_HOOK: V = v(0.037, -0.021, 0.052);
pub const BOLT_PINCH: V = v(0.047, -0.021, 0.053);

/// Where a fist is, which way what it holds points and which way that faces, how far round the grip the hand sits, and
/// where the elbow is.
#[derive(Clone, Copy)]
struct Hold { at: V, dir: V, edge: V, round: f32, elbow: V }
const fn hold(at: V, dir: V, edge: V, round: f32, elbow: V) -> Hold { Hold { at, dir, edge, round, elbow } }
impl Hold {
    fn blend(self, next: Hold, weight: f32) -> Self {
        if weight == 1. { return next; }
        let axes = aim(self.dir, self.edge).blend(aim(next.dir, next.edge), weight);
        hold(self.at.lerp(next.at, weight), axes.2, axes.0, lerp(self.round, next.round, weight), self.elbow.lerp(next.elbow, weight))
    }
}

/// A closed fist round z, thumb side up, knuckles towards x. `s` is 1 for a right hand. `trigger` straightens the forefinger along a trigger.
fn fist(m: &mut Model, s: f32, r: f32, trigger: bool) {
    let side = usize::from(s >= 0.);
    m.view_grips[side][0] = Some(m.prims.len());
    m.on([Zone::ArmL, Zone::ArmR][side]);
    let p = |x: f32, y: f32, z: f32| v(x, y * s, z);
    m.put(GLOVE, block(0.078, 0.042, 0.105, 0.035), p(-0.012, r + 0.045, 0.)).join_limb(0.05, GLOVE, p(-0.05, r + 0.045, -0.02), p(-0.12, r + 0.04, -0.03), 0.075, 0.066);
    // A plate over the back of the hand, riveted at the corners.
    m.put(GUARD, block(0.062, 0.016, 0.080, 0.014), p(-0.012, r + 0.086, 0.)).join(0., GUARD.up(0.5), block(0.012, 0.014, 0.078, 0.008), p(0.045, r + 0.088, 0.));
    for (x, z) in [(-0.055, 0.06), (-0.055, -0.06)] { m.put(BRASS, orb(0.013), p(x, r + 0.102, z)); }
    for i in 0..4 {
        let z = 0.082 - 0.053 * i as f32;
        let k = [1., 1.04, 1., 0.88][i];
        let (a, b, c, d) = (p(0.055, r + 0.055, z), p(r + 0.062 * k, r * 0.4 + 0.012, z - 0.004), p(r + 0.030, -r - 0.026, z - 0.008), p(-0.018, -r - 0.030, z - 0.010));
        if i == 0 && trigger { m.limb(GLOVE, a, p(r + 0.085, r + 0.02, z + 0.02), 0.030, 0.028).join_limb(0.01, TIP, p(r + 0.085, r + 0.02, z + 0.02), p(r + 0.13, -0.005, z + 0.03), 0.025, 0.021); continue; }
        m.join_limb(0.012, GLOVE.up(0.25), a, b, 0.031, 0.029).join(0., GUARD.up(0.3), block(0.020, 0.020, 0.021, 0.008), a.lerp(b, 0.25) + p(0.014, 0.012, 0.));
        // The glove stops short of the fingertips; what comes out of it is a person.
        m.join_limb(0.010, GLOVE.up(0.1), b, c, 0.029, 0.027).join_limb(0.010, GLOVE.up(0.1), c, c.lerp(d, 0.5), 0.027, 0.026).join_limb(0.004, TIP, c.lerp(d, 0.5), d, 0.023, 0.018);
    }
    // Iron over all of that: a plate for the hand, and one lapped over it for the knuckles.
    m.wear(|m| {
        m.put(DULL, block(0.080, 0.018, 0.098, 0.016), p(-0.022, r + 0.116, 0.)).join(0., RIM, block(0.010, 0.022, 0.098, 0.006), p(-0.098, r + 0.114, 0.));
        m.put(DULL.up(0.4), block(0.034, 0.018, 0.106, 0.014), p(0.062, r + 0.122, 0.)).join(0., RIM, block(0.008, 0.021, 0.106, 0.006), p(0.094, r + 0.118, 0.));
    });
    let (a, b, c) = (p(-0.060, r + 0.010, 0.050), p(-r - 0.040, -0.012, 0.098), p(-0.002, -r - 0.030, 0.112));
    m.limb(GLOVE.up(0.1), a, b, 0.040, 0.032).join_limb(0.015, GLOVE.up(0.1), b, b.lerp(c, 0.55), 0.031, 0.029).join_limb(0.005, TIP.up(0.2), b.lerp(c, 0.55), c, 0.025, 0.019);
}

/// Palm and cuff parts carried along by each grip motion, even while the weapon itself is bent.
pub fn limb_anchors(f: Figure) -> [Option<(usize, usize)>; 2] {
    use std::sync::{LazyLock, OnceLock};
    type Anchors = [Option<(usize, usize)>; 2];
    static ALL: LazyLock<Vec<OnceLock<Anchors>>> = LazyLock::new(|| Figure::ALL.iter().map(|_| OnceLock::new()).collect());
    if !matches!(f, Figure::ArmLantern | Figure::ArmSword | Figure::ArmSpear | Figure::ArmAxe | Figure::ArmPistol
        | Figure::ArmBlunderbuss | Figure::ArmShield | Figure::ArmMaul | Figure::ArmGreatsword | Figure::ArmBill
        | Figure::ArmKnife | Figure::ArmPick | Figure::ArmStaff | Figure::ArmFlail | Figure::ArmBow | Figure::ArmBailiff
        | Figure::ArmSurveyor | Figure::ArmRam | Figure::ArmCaster | Figure::ArmCrossbow | Figure::ArmSatchelLeft | Figure::ArmSatchelRight) {
        return [None; 2];
    }
    *ALL[f as usize].get_or_init(|| {
        let mut m = Model::default();
        crate::figure(&mut m, f, Act::Idle, 0.);
        let first = |at| m.prims[..at].iter().map(|p| crate::grain::parts_of(&p.shape)).sum();
        m.view_grips.map(|[palm, cuff]| Some((first(palm?), first(cuff?))))
    })
}

/// Cuff, straps and sleeve, from the wrist towards an elbow somewhere off the screen.
fn forearm(m: &mut Model, wrist: V, elbow: V) {
    if matches!(m.zone, Zone::ArmL | Zone::ArmR) {
        m.view_grips[usize::from(m.zone == Zone::ArmR)][1] = Some(m.prims.len());
    }
    let (d, len) = (elbow - wrist, 0.95);
    m.within(wrist, aim(d, v(0., 0., 1.)), |m| {
        m.put(GLOVE.up(-0.2), Shape::Cone(0.066, 0.112, 0.085), v(0., 0., 0.085)).join(0.01, GLOVE.up(0.6), Shape::Ring(0.108, 0.013), v(0., 0., 0.168)).cut(SHADE, Shape::Cone(0.05, 0.10, 0.05), v(0., 0., 0.20));
        // Splints down the cuff and a strap round it.
        for i in 0..7 { let a = i as f32 * TAU / 7.; let q = |r: f32, z: f32| v(a.cosine() * r, a.sine() * r, z); m.limb(GUARD.up(0.1), q(0.076, 0.030), q(0.104, 0.145), 0.015, 0.018); }
        m.put(mat(LEATHER).up(-1.2), Shape::Cyl(0.096, 0.015, 0.006), v(0., 0., 0.090));
        for i in 0..3 { let a = i as f32 * TAU / 3. + 0.35; m.put(BRASS, orb(0.021), v(a.cosine() * 0.098, a.sine() * 0.098, 0.090)); }
        m.limb(SLEEVE, v(0., 0., 0.13), v(0., 0., len), 0.084, 0.135);
        // Cloth pushed up into rolls.
        for i in 0..7 { let z = 0.185 + 0.075 * i as f32; { let w = hash(i + 5) - 0.5; m.join_turn(0.045, SLEEVE.up(0.2), Shape::Ring(0.080 + 0.010 * i as f32, 0.026), v(0.012 * w, 0., z), pitch(0.55 * w).then(roll(0.5 * (hash(i + 9) - 0.5)))); } }
        // Three hoops of iron, each lapped over the one before it and standing off the cloth.
        m.wear(|m| for i in 0..3 {
            let (z, a) = (0.20 + 0.205 * i as f32, 0.138 + 0.020 * i as f32);
            m.put(DULL.up(0.15 * i as f32), Shape::Cone(a, a + 0.028, 0.11), v(0., 0., z + 0.11)).join(0., RIM, Shape::Ring(a + 0.004, 0.012), v(0., 0., z + 0.008)).join(0., RIM, Shape::Ring(a + 0.026, 0.010), v(0., 0., z + 0.212));
            for k in 0..3 { let t = k as f32 * TAU / 3. + 0.4 * i as f32; m.put(BRASS, orb(0.013), v(t.cosine() * (a + 0.012), t.sine() * (a + 0.012), z + 0.045)); }
        });
    });
}

/// A glove around the rolled hem of the satchel. The origin is at the grip.
pub(crate) fn satchel(m: &mut Model, side: f32) {
    fist(m, side, 0.036, false);
    let wrist = v(-0.105, (0.036 + 0.042) * side, -0.028);
    forearm(m, wrist, wrist + v(-1., 0., 0.));
}

/// A fist holding something: `thing` is drawn in the grip's own frame.
fn wield(m: &mut Model, h: &Hold, s: f32, r: f32, trigger: bool, thing: impl FnOnce(&mut Model)) {
    let g = aim(h.dir, h.edge);
    m.on(Zone::Held).within(h.at, g, thing);
    grasp(m, h.at, g.then(yaw(h.round * s)), h.elbow, s, r, trigger);
}

fn grasp(m: &mut Model, at: V, turn: R, elbow: V, side: f32, radius: f32, trigger: bool) {
    m.within(at, turn, |m| fist(m, side, radius, trigger));
    forearm(m, at + turn.go(v(-0.105, (radius + 0.042) * side, -0.028)), elbow);
}

/// The support glove keeps hold of the weapon as its weight travels.
fn support_grip(m: &mut Model, at: V, grip: R, width: f32, elbow: V) {
    m.on(Zone::ArmL).within(at, grip, |m| fist(m, -1., width, false));
    forearm(m, at + grip.go(v(-0.105, -width - 0.042, -0.028)), elbow);
    m.on(Zone::Heart);
}

// ------------------------------------------------------------------ blades
fn sword(m: &mut Model) {
    m.limb(GRIP, v(0., 0., -0.15), v(0., 0., 0.14), 0.031, 0.034);
    for i in 0..9 { m.join_turn(0.004, GRIP.up(0.6), Shape::Ring(0.032, 0.007), v(0., 0., -0.13 + 0.032 * i as f32), pitch(0.35)); }
    m.turn(BRASS.up(-0.5), Shape::Cyl(0.058, 0.026, 0.012), v(0., 0., -0.20), roll(FRAC_PI_2)).join_turn(0., mat(RED).up(0.4).spec(2.), Shape::Cyl(0.030, 0.032, 0.01), v(0., 0., -0.20), roll(FRAC_PI_2));
    m.limb(BRASS.up(-0.4), v(-0.20, 0., 0.185), v(0.20, 0., 0.185), 0.030, 0.030).join(0.02, BRASS.up(-0.4), block(0.060, 0.042, 0.040, 0.015), v(0., 0., 0.175)).join(0.01, BRASS, orb(0.036), v(0.20, 0., 0.180)).join(0.01, BRASS, orb(0.036), v(-0.20, 0., 0.180));
    // Two bevels and a fuller; nicks along the edge.
    let steel = STEEL.up(0.1).pat(|p| nicked(p) + if p.0.abs() > 0.042 { 1.1 } else if p.0.abs() < 0.011 && p.2 < 0.22 { -1.5 } else if p.0 > 0. { 0.35 } else { -0.45 });
    m.put(steel, block(0.058, 0.014, 0.50, 0.010), v(0., 0., 0.68));
    for k in [-1., 1.] { m.cut_turn(STEEL.up(0.9), block(0.1, 0.1, 0.3, 0.), v(0.123 * k, 0., 1.108), pitch(-0.28 * k)); }
    for (z, y) in [(0.44, 1.), (0.62, 1.), (0.83, -1.)] { m.cut(STEEL, orb(0.018), v(0.066 * y, 0., z)); }
}
fn spear(m: &mut Model) {
    m.limb(mat(WOOD).up(0.3).pat(grain), v(0., 0., -0.85), v(0., 0., 1.02), 0.030, 0.028);
    for i in 0..5 { m.put(GRIP.up(0.4), Shape::Ring(0.029, 0.009), v(0., 0., -0.16 + 0.075 * i as f32)); }
    m.put(PLATE.up(0.3), Shape::Cone(0.044, 0.034, 0.075), v(0., 0., 1.06)).join(0., BRASS.up(-0.3), Shape::Ring(0.042, 0.012), v(0., 0., 0.99));
    // A red rag knotted under the head.
    m.limb(mat(RED).up(-0.4), v(0.02, 0., 0.96), v(0.10, 0.02, 0.80), 0.034, 0.024).join(0.02, mat(RED), Shape::Ring(0.035, 0.018), v(0., 0., 0.95)).join_limb(0.02, mat(RED).up(-0.8), v(0.01, 0.02, 0.95), v(0.03, 0.05, 0.74), 0.030, 0.018);
    let steel = STEEL.up(0.2).pat(|p| nicked(p) + if p.0.abs() < 0.010 { 1. } else if p.0 > 0. { 0.4 } else { -0.6 });
    m.put(steel, block(0.080, 0.018, 0.22, 0.010), v(0., 0., 1.32));
    for k in [-1., 1.] { m.cut_turn(STEEL.up(0.9), block(0.1, 0.1, 0.4, 0.), v(0.138 * k, 0., 1.42), pitch(-0.27 * k)).cut_turn(STEEL.up(0.2), block(0.1, 0.1, 0.2, 0.), v(0.150 * k, 0., 1.06), pitch(0.6 * k)); }
}
fn axe(m: &mut Model) {
    m.limb(mat(WOOD).up(0.2).pat(grain), v(-0.01, 0., -0.24), v(0., 0., 0.30), 0.036, 0.031).join_limb(0.02, mat(WOOD).up(0.2).pat(grain), v(0., 0., 0.30), v(-0.015, 0., 0.86), 0.031, 0.030).join(0.01, PLATE.up(0.3), orb(0.047), v(-0.01, 0., -0.26));
    for i in 0..6 { m.put(GRIP.up(0.5), Shape::Ring(0.034, 0.009), v(0., 0., -0.10 + 0.034 * i as f32)); }
    m.limb(PLATE.up(0.2), v(0.034, 0., 0.42), v(0.034, 0., 0.60), 0.014, 0.014);
    let steel = STEEL.up(-0.5).pat(|p| nicked(p) + if (p.2 * 21.).sine() > 0.86 && p.0 < 0.02 { -0.8 } else { 0. });
    m.put(steel, block(0.17, 0.026, 0.19, 0.012), v(0.17, 0., 0.73)).cut(STEEL.up(-0.8), Shape::Ball(v(0.19, 0.2, 0.15)), v(0.10, 0., 0.96)).cut(STEEL.up(-0.8), Shape::Ball(v(0.17, 0.2, 0.13)), v(0.10, 0., 0.50))
        .join(0.01, STEEL.up(0.9).pat(nicked), block(0.034, 0.014, 0.225, 0.012), v(0.335, 0., 0.73)).join(0.01, PLATE.up(0.4), block(0.060, 0.046, 0.075, 0.015), v(0.0, 0., 0.73));
    m.limb(STEEL.up(-0.4), v(-0.05, 0., 0.73), v(-0.17, 0., 0.71), 0.045, 0.012);
    m.put(BRASS, orb(0.017), v(0.015, -0.046, 0.76)).put(BRASS, orb(0.017), v(0.015, 0.046, 0.76)).put(BRASS, orb(0.017), v(0.015, -0.046, 0.70)).put(BRASS, orb(0.017), v(0.015, 0.046, 0.70));
}

// ------------------------------------------------------------------- moving
const RIGHT: V = v(0.55, 0.62, -0.80);
/// At rest, two of drawing back, the blow, and three of coming back to rest.
const SWORD: [Hold; 7] = [
    hold(v(1.30, 0.44, -0.42), v(0.55, -0.34, 0.76), v(0.45, 0.85, 0.), 1.1, RIGHT),
    hold(v(1.28, 0.54, -0.30), v(0.30, 0.10, 0.94), v(0.6, 0.8, 0.), 0.9, RIGHT),
    hold(v(1.24, 0.60, -0.16), v(0.02, 0.42, 0.88), v(0.7, 0.7, 0.), 0.7, v(0.6, 0.85, -0.70)),
    hold(v(1.45, 0.06, -0.20), v(0.62, -0.74, 0.20), v(0.4, -0.2, -0.9), 0.5, v(0.85, 0.55, -0.80)),
    hold(v(1.34, -0.16, -0.36), v(0.50, -0.82, -0.16), v(0., -0.2, -1.), 0.4, v(0.85, 0.35, -0.80)),
    hold(v(1.28, 0.14, -0.46), v(0.60, -0.55, 0.45), v(0.4, 0.5, -0.5), 0.8, v(0.55, 0.45, -0.85)),
    hold(v(1.30, 0.38, -0.47), v(0.56, -0.42, 0.68), v(0.45, 0.8, 0.), 1.1, RIGHT),
];
const SPEAR: [Hold; 7] = [
    hold(v(1.22, 0.42, -0.36), v(0.80, -0.30, 0.50), v(0.3, 0.9, 0.), 1.2, RIGHT),
    hold(v(1.08, 0.48, -0.32), v(0.88, -0.30, 0.36), v(0.3, 0.9, 0.), 1.2, RIGHT),
    hold(v(0.96, 0.52, -0.28), v(0.93, -0.30, 0.22), v(0.3, 0.9, 0.), 1.2, v(0.40, 0.70, -0.70)),
    hold(v(1.75, 0.22, -0.26), v(0.97, -0.13, 0.12), v(0.3, 0.9, 0.), 1.2, v(0.65, 0.55, -0.65)),
    hold(v(1.66, 0.24, -0.28), v(0.96, -0.15, 0.14), v(0.3, 0.9, 0.), 1.2, v(0.62, 0.56, -0.68)),
    hold(v(1.38, 0.34, -0.34), v(0.90, -0.24, 0.32), v(0.3, 0.9, 0.), 1.2, RIGHT),
    hold(v(1.24, 0.41, -0.37), v(0.83, -0.29, 0.45), v(0.3, 0.9, 0.), 1.2, RIGHT),
];
/// At extension the weapon reaches back towards the line the player is looking along.
const THRUST: [Hold; 7] = [
    SPEAR[0], SPEAR[1], SPEAR[2],
    hold(v(1.75, -0.20, -0.26), v(0.97, -0.20, 0.12), v(0.3, 0.9, 0.), 1.2, v(0.65, 0.55, -0.65)),
    hold(v(1.66, -0.12, -0.28), v(0.96, -0.19, 0.14), v(0.3, 0.9, 0.), 1.2, v(0.62, 0.56, -0.68)),
    SPEAR[5], SPEAR[6],
];
const AXE: [Hold; 7] = [
    hold(v(1.30, 0.42, -0.36), v(0.40, -0.26, 0.86), v(0.55, -0.80, 0.), -0.5, RIGHT),
    hold(v(1.26, 0.50, -0.14), v(0.05, 0.10, 0.99), v(0.75, -0.65, 0.), -0.4, RIGHT),
    hold(v(1.18, 0.50, 0.04), v(-0.50, 0.30, 0.80), v(0.85, -0.45, 0.4), -0.3, v(0.60, 0.80, -0.60)),
    hold(v(1.52, 0.10, -0.12), v(0.72, -0.52, 0.30), v(0.35, -0.35, -0.85), -0.2, v(0.85, 0.55, -0.80)),
    hold(v(1.42, -0.06, -0.40), v(0.66, -0.62, -0.28), v(-0.2, -0.3, -0.9), -0.2, v(0.85, 0.40, -0.85)),
    hold(v(1.28, 0.16, -0.48), v(0.62, -0.45, 0.40), v(0.3, -0.7, -0.5), -0.4, v(0.55, 0.50, -0.90)),
    hold(v(1.30, 0.37, -0.42), v(0.45, -0.32, 0.78), v(0.5, -0.8, 0.), -0.5, RIGHT),
];
/// On its way to the other side a weapon dips before the hips with its head down ahead, and so goes under whoever one looks at.
const LOW_DRAW: Hold = hold(v(0.90, -0.22, -0.62), v(0.80, 0.45, -0.40), v(0.2, 0.3, -0.9), 0.65, RIGHT);
/// A low return cut that draws across the body and carries out past the right shoulder.
const CHARGED_CUT: [Hold; 7] = [
    SWORD[0], LOW_DRAW,
    hold(v(1.08, -0.42, -0.39), v(0.08, -0.99, 0.10), v(0., 0.1, -1.), 0.45, v(0.42, 0.28, -0.84)),
    hold(v(1.57, -0.14, -0.23), v(0.95, 0.30, 0.08), v(0.05, 0.1, -1.), 0.42, v(0.82, 0.32, -0.69)),
    hold(v(1.47, 0.41, -0.29), v(0.44, 0.89, -0.12), v(0., 0., -1.), 0.62, v(0.68, 0.75, -0.70)),
    hold(v(1.28, 0.58, -0.38), v(0.30, 0.80, 0.52), v(0.2, 0.4, -0.8), 0.88, RIGHT),
    SWORD[6],
];
/// The full cut the other way: laid back past the right shoulder, level across the belt and out on the left.
const REAP: [Hold; 7] = [
    SWORD[0], SWORD[1],
    hold(v(1.12, 0.50, -0.34), v(0.45, 0.86, 0.20), v(0.80, -0.35, -0.45), 0.7, v(0.6, 0.85, -0.70)),
    hold(v(1.55, -0.04, -0.22), v(0.84, -0.53, 0.08), v(-0.10, -0.70, -0.70), 0.5, v(0.85, 0.55, -0.80)),
    hold(v(1.42, -0.44, -0.28), v(0.27, -0.95, -0.10), v(-0.45, -0.15, -0.88), 0.4, v(0.85, 0.35, -0.80)),
    SWORD[5], SWORD[6],
];
/// A thrust led by the point, well back before the wrist follows it all the way out.
const CHARGED_POINT: [Hold; 7] = [
    THRUST[0],
    hold(v(1.04, 0.43, -0.41), v(0.91, -0.30, 0.24), v(0.3, 0.9, 0.), 1.15, RIGHT),
    hold(v(0.82, 0.47, -0.46), v(0.95, -0.29, 0.16), v(0.3, 0.9, 0.), 1.12, v(0.35, 0.66, -0.78)),
    hold(v(1.89, -0.22, -0.26), v(0.97, -0.21, 0.13), v(0.3, 0.9, 0.), 1.15, v(0.75, 0.49, -0.62)),
    hold(v(1.79, -0.17, -0.28), v(0.97, -0.20, 0.12), v(0.3, 0.9, 0.), 1.14, v(0.70, 0.53, -0.65)),
    THRUST[5], THRUST[6],
];
/// Only a sword and a maul are swung from more than one side when they are held back. Everything else has its one charged blow.
fn sided(f: Figure, act: Act) -> Act {
    if matches!(act, Act::Reap | Act::Fell) && !matches!(f, Figure::ArmSword | Figure::ArmMaul) { Act::Charge } else { act }
}
fn charged(f: Figure, act: Act, t: f32) -> Hold {
    let point = matches!(f, Figure::ArmSpear | Figure::ArmGreatsword | Figure::ArmKnife);
    let mut keys = match act { Act::Reap => REAP, Act::Fell => tools::FELL, _ if point => CHARGED_POINT, _ => CHARGED_CUT };
    keys[0] = match f {
        Figure::ArmAxe | Figure::ArmMaul | Figure::ArmFlail => AXE[0],
        Figure::ArmBill | Figure::ArmStaff => SPEAR[0],
        Figure::ArmPick => tools::DROP[0],
        Figure::ArmSword => SWORD[0],
        _ => keys[0],
    };
    keys[6] = keys[0];
    if f == Figure::ArmPick {
        // The narrow head still drops through what it catches, from the opposite shoulder.
        keys[2].at.2 += 0.44;
        keys[2].dir.2 += 0.48;
        keys[4].at.2 -= 0.20;
        keys[4].dir.2 -= 0.32;
    }
    let mut h = swing(&keys, Act::Attack, t);
    if f == Figure::ArmKnife { h.at.1 -= 0.22 * smooth(0.29, 0.43, t) * (1. - smooth(0.5, 0.79, t)); }
    h
}
fn edge_swing(f: Figure, act: Act, t: f32) -> Hold {
    let act = sided(f, act);
    if matches!(act, Act::Charge | Act::Reap | Act::Fell) { return charged(f, act, t); }
    let keys = match f {
        Figure::ArmSpear => &THRUST,
        Figure::ArmAxe if act == Act::Open => &tools::DROP,
        Figure::ArmAxe => &AXE,
        Figure::ArmSword if act == Act::Open => &THRUST,
        _ => &SWORD,
    };
    let mut h = swing(keys, act, t);
    if f == Figure::ArmSpear && act == Act::Stir {
        let turn = yaw(2. * FRAC_PI_2 * smooth(0.08, 0.27, t) * (1. - smooth(0.62, 0.95, t)));
        h.dir = turn.go(h.dir);
        h.edge = turn.go(h.edge);
    }
    h
}

/// The part of the long-weapon finisher that makes a complete turn.
pub const TURN_SPAN: (f32, f32) = (0.25, 0.87);

/// Between which parts of a stroke its edge can touch somebody: from where it is drawn back to until it is through.
pub const LIVE_SPAN: (f32, f32) = (2. / 7., 4. / 7.);
/// The same for any stroke. The long turn touches all the way round.
pub fn live_span(act: Act) -> (f32, f32) { if act == Act::Dive { TURN_SPAN } else { LIVE_SPAN } }

pub fn turn_angle(t: f32) -> f32 { 1.12 - TAU * smooth(TURN_SPAN.0, TURN_SPAN.1, t) }

/// The contact key of a stroke and the fraction of the windup spent drawing the weapon.
pub const BLOW_LANDS: f32 = 3. / 7.;
pub const DRAWN: f32 = 0.62;

/// Between which of `last` + 1 key poses `t` is, and how far. The move into the one that `lands` comes late and fast.
fn beat(t: f32, last: usize, lands: usize) -> (usize, f32) {
    let x = (t * last as f32 + 1e-4).clamp(0., last as f32);
    let (i, u) = ((x as usize).smaller(last - 1), x - (x as usize).smaller(last - 1) as f32);
    (i, if i + 1 == lands { u.raised(4) } else if i == lands { 1. - (1. - u) * (1. - u) } else { smooth(0., 1., u) })
}
fn guarding(home: Hold, t: f32, long: bool) -> Hold {
    // Keep the glove on its own side while the edge cuts visibly across the view.
    let cross = hold(v(1.04, if long { -0.02 } else { -0.10 }, -0.16),
        v(0.19, -0.97, 0.16), v(0.28, 0.32, -0.90), 0.5, v(0.65, 0.76, -0.66));
    hold(home.at.lerp(cross.at, t), home.dir.lerp(cross.dir, t), home.edge.lerp(cross.edge, t),
        lerp(home.round, cross.round, t), home.elbow.lerp(cross.elbow, t))
}
fn swing(keys: &[Hold; 7], act: Act, t: f32) -> Hold {
    if act == Act::Carry { return guarding(keys[0], t, false); }
    // A return cut starts across the body and opens to the right.
    if act == Act::Stir {
        let home = keys[0];
        let back = [home, LOW_DRAW,
            hold(v(1.20, -0.52, -0.27), v(0.12, -0.96, 0.16), v(0., 0., -1.), 0.4, RIGHT),
            hold(v(1.56, -0.25, -0.18), v(0.93, -0.32, 0.15), v(0., 0., -1.), 0.5, v(0.79, 0.33, -0.64)),
            hold(v(1.44, 0.37, -0.19), v(0.44, 0.87, 0.18), v(0., 0., -1.), 0.6, RIGHT),
            hold(v(1.29, 0.58, -0.28), v(0.34, 0.68, 0.66), v(0.5, 0.5, -0.6), 0.8, RIGHT),
            home];
        return swing(&back, Act::Attack, t);
    }
    if act == Act::Kneel { return tools::DROP[4]; }
    if act == Act::Rise {
        let start = tools::DROP[4];
        let lift = hold(v(1.40, -0.23, 0.10), v(0.52, -0.14, 0.86), v(0.76, 0., -0.59), 0.08, RIGHT);
        let (a, b, u) = if t < 0.4 { (start, lift, smooth(0., 0.4, t)) } else { (lift, keys[0], smooth(0.4, 1., t)) };
        return hold(a.at.lerp(b.at, u), a.dir.lerp(b.dir, u), a.edge.lerp(b.edge, u), lerp(a.round, b.round, u), a.elbow.lerp(b.elbow, u));
    }
    if !matches!(act, Act::Attack | Act::Open) { return keys[0]; }
    let (i, u) = beat(t, 7, 3);
    let (a, b) = (keys[i], keys[(i + 1) % 7]);
    hold(a.at.lerp(b.at, u), a.dir.lerp(b.dir, u), a.edge.lerp(b.edge, u), lerp(a.round, b.round, u), a.elbow.lerp(b.elbow, u))
}

/// The grip sections on the Maul's long haft and the Greatsword's wrapped hilt.
pub fn long_grips(f: Figure) -> [f32; 2] {
    match f {
        Figure::ArmMaul | Figure::WMaul => [-0.36, 0.10],
        Figure::ArmGreatsword | Figure::WGreatsword => [-0.245, 0.],
        _ => [0., 0.],
    }
}

/// The second socket follows the weapon axis. The Greatsword keeps its lower hand above the pommel.
pub fn long_support(f: Figure, at: V, turn: R, side: f32) -> (V, R) {
    let [back, _] = long_grips(f);
    let angle = match f {
        Figure::ArmMaul | Figure::WMaul => 0.28,
        Figure::ArmGreatsword | Figure::WGreatsword => 0.40,
        _ => 0.,
    };
    (at + turn.2 * back, turn.then(yaw(angle * side)))
}

/// A figure that uses the other hand to support the weapon or draw its bowstring.
pub fn two_handed(f: Figure) -> bool {
    matches!(f, Figure::ArmMaul | Figure::ArmGreatsword | Figure::ArmBow | Figure::ArmBlunderbuss | Figure::ArmSurveyor | Figure::ArmRam | Figure::ArmCaster | Figure::ArmCrossbow)
}

/// How a figure is moved so that a hand keeps to its corner of the screen, there to be seen from two units off.
pub fn place(f: Figure) -> V { v(0.70, match f { Figure::ArmLantern => -0.52, Figure::LegKick => 0.04, Figure::ArmShield => -0.40, Figure::ArmPistol | Figure::ArmBlunderbuss | Figure::ArmBailiff | Figure::ArmSurveyor | Figure::ArmRam | Figure::ArmCaster | Figure::ArmCrossbow => 0.15, Figure::ArmBow => 0., _ => 0.52 }, -0.29) }

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    build_with_hold(m, f, act, t, None);
}

fn build_with_hold(m: &mut Model, f: Figure, act: Act, t: f32, shared: Option<Hold>) {
    let step = if act == Act::Walk { let (s, c) = (t * TAU).sine_cosine(); v(0., 0.014 * s, 0.010 * c * c) } else { V::default() };
    let grasp = || shared.unwrap_or_else(|| weapon_hold(f, act, t, None));
    m.within(step, R::ID, |m| match f {
        Figure::ArmSword => wield(m, &grasp(), 1., 0.032, false, sword),
        Figure::ArmSpear => wield(m, &grasp(), 1., 0.030, false, spear),
        Figure::ArmAxe => wield(m, &grasp(), 1., 0.036, false, axe),
        Figure::ArmPistol | Figure::ArmBlunderbuss | Figure::ArmBailiff | Figure::ArmSurveyor | Figure::ArmRam | Figure::ArmCaster => gun(m, f, act, t, (1., 1.)),
        Figure::ArmCrossbow => crossbow::held(m, act, t),
        Figure::ArmBow => tools::bow_in_hand(m, act, t),
        Figure::ArmMaul | Figure::ArmGreatsword | Figure::ArmBill | Figure::ArmKnife | Figure::ArmPick | Figure::ArmStaff | Figure::ArmFlail => tools::blow(m, f, act, t, grasp()),
        Figure::LegKick => kick(m, act, t),
        _ => lantern(m, if act == Act::Cast { 0. } else { t }, if act == Act::Cast { smooth(0., 1., t) } else { 1. }),
    });
}

pub fn muzzle(big: bool) -> V { v(-0.05, 0., if big { 0.72 } else { 0.70 }) }
/// Where a gun rests, where its barrel points, and how its underside faces.
type GunPose = (V, V, V);
fn gun_ready(f: Figure) -> GunPose {
    let (at, dir) = match f {
        Figure::ArmBlunderbuss => (v(1.05, 0.24, -0.44), v(1., -0.15, 0.14)),
        Figure::ArmBailiff => (v(0.96, 0.37, -0.31), v(1., -0.15, 0.09)),
        Figure::ArmSurveyor => (v(1.13, 0.26, -0.43), v(1., -0.13, 0.11)),
        Figure::ArmRam => (v(0.99, 0.29, -0.48), v(1., -0.15, 0.02)),
        Figure::ArmCaster => (v(1.10, 0.31, -0.36), v(1., -0.17, 0.10)),
        _ => (v(1.03, 0.45, -0.37), v(1., -0.15, 0.11)),
    };
    (at, dir, v(0.10, 0.12, -1.))
}
const BRACED: GunPose = (v(1.22, 0.08, -0.24), v(1., -0.075, 0.04), v(0.10, 0.04, -1.));

/// The throw along the forearm, rise of the muzzle and twist at the wrist are keyed to the weight in hand.
fn gun_kick(f: Figure, t: f32, braced: bool) -> (V, R) {
    let (at, dir, edge) = if braced { BRACED } else { gun_ready(f) };
    let (back, rise, twist) = if braced { (0.13, 0.13, 0.03) } else { match f {
        Figure::ArmBlunderbuss => (0.34, 0.43, 0.19),
        Figure::ArmBailiff => (0.13, 0.25, 0.16),
        Figure::ArmSurveyor => (0.25, 0.32, 0.10),
        Figure::ArmRam => (0.39, 0.19, 0.12),
        Figure::ArmCaster => (0.10, 0.15, 0.08),
        _ => (0.20, 0.46, 0.23),
    } };
    let (i, u) = beat(t, 3, 0);
    let load = [0.24, 1., -0.13, 0.];
    let (bearing, turn) = (lerp(load[i], load[i + 1], u), if f == Figure::ArmRam { -0.08 } else { 0.045 });
    (at + v(-back, turn, rise * 0.13) * bearing,
        aim(dir + v(0., -twist * 0.33, rise) * bearing, edge + v(rise * 0.5, twist, 0.) * bearing))
}

/// Loading a powder arm has the same stages. Its own ready frame stands at both ends.
const LOADING: [GunPose; 6] = [
    (v(1.14, 0.30, -0.40), v(0.70, -0.22, 0.60), v(0.6, 0.4, -0.7)),
    (v(1.20, 0.17, -0.50), v(0.42, -0.18, 0.88), v(0.8, 0.5, -0.2)),
    (v(1.20, 0.17, -0.50), v(0.42, -0.18, 0.88), v(0.8, 0.5, -0.2)),
    (v(1.20, 0.17, -0.53), v(0.42, -0.18, 0.88), v(0.8, 0.5, -0.2)),
    (v(1.20, 0.17, -0.50), v(0.42, -0.18, 0.88), v(0.8, 0.5, -0.2)),
    (v(1.08, 0.38, -0.39), v(0.88, -0.18, 0.36), v(0.35, 0.2, -0.9)),
];
fn barrel(f: Figure, act: Act, t: f32) -> (V, R) {
    let ready = gun_ready(f);
    let (a, b, u) = match act {
        Act::Attack | Act::Kneel => return gun_kick(f, t, f == Figure::ArmSurveyor && act == Act::Kneel),
        Act::Carry => (ready, BRACED, smooth(0., 1., t)),
        Act::Rise => (BRACED, ready, smooth(0., 1., t)),
        Act::Cast => { let h = swing(&SPEAR, Act::Attack, t); return (h.at, aim(h.dir, h.edge)); }
        Act::Open => {
            let (i, u) = beat(t, 7, 9);
            let key = |n: usize| if n == 0 || n == 7 { ready } else { LOADING[n - 1] };
            (key(i), key(i + 1), u)
        }
        _ => (ready, ready, 0.),
    };
    (a.0.lerp(b.0, u), aim(a.1.lerp(b.1, u), a.2.lerp(b.2, u)))
}

/// Where the shot leaves this model, in the same frame as the stock and its sights.
pub fn mouth(f: Figure) -> V {
    match f {
        Figure::ArmBlunderbuss => v(-0.058, 0., 0.70),
        Figure::ArmBailiff => v(-0.064, 0., 0.55),
        Figure::ArmSurveyor => v(-0.045, 0., 1.24),
        Figure::ArmRam => v(-0.05, 0., 0.74),
        Figure::ArmCaster => v(-0.045, 0., 0.68),
        _ => muzzle(false),
    }
}
/// The Bailiff spends its last loaded chamber first.
pub fn chamber_mouth(f: Figure, remaining: u8) -> V {
    let at = mouth(f);
    if f == Figure::ArmBailiff { at + v(0., if remaining == 0 { -0.052 } else { 0.052 }, 0.) } else { at }
}

/// The frame of what the right arm holds, for something else to be put there: its place, and its flat, its thickness and its length.
pub fn grip(f: Figure, act: Act, t: f32) -> (V, R) {
    match f {
        Figure::ArmPistol | Figure::ArmBlunderbuss | Figure::ArmBailiff | Figure::ArmSurveyor | Figure::ArmRam | Figure::ArmCaster => { let (at, turn) = barrel(f, act, t); (place(f) + at, turn) }
        Figure::ArmCrossbow => { let (at, turn) = crossbow::frame(act, t); (place(f) + at, turn) }
        Figure::ArmBow => { let (at, turn) = tools::nocked(act, t); (at, R(turn.2, -turn.1, turn.0)) }
        _ => melee_grip(f, act, t, None),
    }
}

fn weapon_hold(f: Figure, act: Act, t: f32, guard: Option<(f32, f32)>) -> Hold {
    let key = |act, t| match f {
        Figure::ArmMaul | Figure::ArmGreatsword | Figure::ArmKnife | Figure::ArmStaff | Figure::ArmPick | Figure::ArmBill | Figure::ArmFlail => tools::held(f, act, t),
        _ => edge_swing(f, act, t),
    };
    let stroke = key(act, t);
    if let Some((raise, share)) = guard { stroke.blend(key(Act::Carry, raise), share) } else { stroke }
}

/// The grip that leaves the crossed guard, with the elbows and weapon moving as one pose.
pub fn melee_grip(f: Figure, act: Act, t: f32, guard: Option<(f32, f32)>) -> (V, R) {
    let h = weapon_hold(f, act, t, guard);
    (place(f) + h.at, aim(h.dir, h.edge))
}

pub fn riposte(f: Figure, act: Act, t: f32, guard: (f32, f32), out: &mut Vec<crate::Part>) {
    pose_held(f, act, t, weapon_hold(f, act, t, Some(guard)), out);
}

/// Pose the hand around the moved weapon while the sleeve still comes from its own elbow.
pub fn regripped(f: Figure, act: Act, t: f32, grip: (V, R), out: &mut Vec<crate::Part>) {
    pose_held(f, act, t, gripped(f, weapon_hold(f, act, t, None), grip), out);
}

/// The same for a weapon that is on its way to `act`: its elbow and the turn of the wrist go along. `from`: the stroke it leaves and
/// that one's moment, how much of the way is behind it, and what it had not quite left when it set out.
pub fn recrossed(f: Figure, (from, share, before): ((Act, f32), f32, Option<(Act, f32)>), act: Act, t: f32, grip: (V, R), out: &mut Vec<crate::Part>) {
    let left = weapon_hold(f, from.0, from.1, None);
    let left = if let Some((act, share)) = before { weapon_hold(f, act, from.1, None).blend(left, share) } else { left };
    pose_held(f, act, t, gripped(f, left.blend(weapon_hold(f, act, t, None), share), grip), out);
}

fn gripped(f: Figure, held: Hold, (at, turn): (V, R)) -> Hold { Hold { at: at - place(f), dir: turn.2, edge: turn.0, ..held } }

fn pose_held(f: Figure, act: Act, t: f32, held: Hold, out: &mut Vec<crate::Part>) {
    crate::grain::pose_by(crate::made(f), crate::scale(f), |m| {
        m.within(place(f), R::ID, |m| build_with_hold(m, f, act, t, Some(held)));
    }, out);
}
/// The hands and loading tools follow a forged firearm's grip, stock and mouth.
pub fn shaped_gun(f: Figure, act: Act, t: f32, size: (f32, f32), out: &mut Vec<crate::Part>) {
    crate::grain::pose_by(crate::made(f), crate::scale(f), |m| {
        m.within(place(f), R::ID, |m| gun(m, f, act, t, size));
    }, out);
}

fn gun(m: &mut Model, f: Figure, act: Act, t: f32, (length, width): (f32, f32)) {
    let big = matches!(f, Figure::ArmBlunderbuss | Figure::ArmRam);
    let (at, g) = barrel(f, act, t);
    let at_gun = |V(x, y, z)| at + g.go(v(x * width, y * width, z * length));
    m.on(Zone::Held).within(at, g, |m| match f { Figure::ArmBlunderbuss => blunderbuss(m, 1.05), Figure::ArmPistol => pistol(m, 1.), _ => tools::gun_body(m, f) });
    // The hand goes round the grip, which slants away from the barrel.
    let grip = aim(g.go(if big { v(-0.55, 0., 0.84) } else { v(-0.74, 0., 0.67) }), g.go(v(0.4, 0., 1.)));
    let palm = at_gun(if big { v(0.075, 0., -0.12) } else { v(0.105, 0., -0.055) });
    m.within(palm, grip, |m| fist(m, 1., 0.048, true));
    forearm(m, palm + grip.go(v(-0.105, 0.09, -0.028)), v(0.50, 0.66, -0.80));
    // The left hand comes up from below: horn over the muzzle, rod down, rod home, then the cock drawn back.
    let (muzzle, low) = (at_gun(mouth(f)), v(1.05, -0.75, -1.35));
    let ((i, u), up) = (if act == Act::Open { beat(t, 7, 9) } else { (0, 0.) }, v(0., 0., 1.));
    let key = |k: usize| match k {
        2 => (muzzle + v(-0.02, -0.17, 0.10), aim(v(0.2, 0.9, 0.1), v(0.7, 0.7, 0.))),
        3 => (muzzle + v(0., -0.02, 0.24), aim(g.2, v(0.7, 0.7, 0.))),
        4 => (muzzle + v(0., -0.01, 0.07), aim(g.2, v(0.7, 0.7, 0.))),
        5 => (at_gun(v(-0.13, -0.10, 0.04)), aim(v(0.4, 0.2, 0.85), v(0.5, 0.8, 0.))),
        _ => (low, aim(v(0.2, 0.9, 0.1), v(0.7, 0.7, 0.))),
    };
    let next = (i + 1) % 7;
    let long = two_handed(f);
    let stock = match f {
        Figure::ArmSurveyor => v(0.035, -0.018, 0.66),
        Figure::ArmCaster => v(-0.010, -0.065, 0.24),
        _ => v(0.090, -0.012, 0.39),
    };
    let steady = (at_gun(stock), g.then(yaw(-0.82)));
    let hold = |n| if long && matches!(n, 0 | 6) { steady } else { key(n) };
    let (a, b) = (hold(i), hold(next));
    let (p, own) = (a.0.lerp(b.0, u), a.1.blend(b.1, u));
    // What it brings lies out of sight the rest of the time.
    let with = |k: usize| if i == k { 1. - u } else if next == k { u } else { 0. };
    let horn = low.lerp(muzzle + v(-0.02, -0.17, 0.10), with(2));
    m.on(Zone::Held).within(horn, aim(v(0.1, 0.80, -0.35), up), |m| { let horn = mat(BONE).up(-0.5).pat(worn); m.limb(horn.up(-0.6), v(0., 0., -0.20), v(0., 0., 0.02), 0.075, 0.062).join_limb(0.02, horn, v(0., 0., 0.02), v(-0.03, 0., 0.15), 0.062, 0.022).join(0., BRASS, Shape::Cyl(0.078, 0.014, 0.005), v(0., 0., -0.20)).join(0., BRASS, orb(0.026), v(-0.03, 0., 0.16)); });
    let (rod, way) = (low.lerp(p, (with(3) + with(4)).smaller(1.)), g.2);
    m.limb(mat(WOOD).up(0.9), rod - way * 0.36, rod + way * 0.16, 0.013, 0.013).join(0., BRASS, orb(0.022), rod + way * 0.17);
    let elbow = v(1.05, -0.62, -0.85) + (p - v(1.2, -0.05, 0.)) * 0.4;
    if long { support_grip(m, p, own, 0.030, elbow); }
    else {
        m.within(p, own, |m| fist(m, -1., 0.030, false));
        forearm(m, p + own.go(v(-0.105, -0.07, -0.028)), elbow);
    }
}

const LEATHERS: Mat = mat(LEATHER).up(-1.0).pat(worn);
const SOLE: Mat = mat(BLACK).up(0.8);
/// The right leg, sole first: the knee comes up into sight, and the boot goes out from under it. It waits out of sight.
pub(crate) fn kicking(act: Act, t: f32) -> (V, V, V) {
    // The ankle, the knee, and which way the toes point.
    const LOW: (V, V, V) = (v(0.70, 0.34, -1.55), v(0.45, 0.34, -1.10), v(0.9, 0.1, 0.3));
    let keys = [
        LOW,
        (v(0.82, 0.32, -1.02), v(0.71, 0.46, -0.61), v(0.72, 0.25, 0.58)),
        (v(0.87, 0.25, -0.74), v(0.80, 0.37, -0.46), v(0.43, 0.32, 0.91)),
        (v(1.47, 0.02, -0.22), v(0.88, 0.30, -0.56), v(0.07, 0.23, 1.)),
        (v(1.38, 0.04, -0.27), v(0.86, 0.33, -0.53), v(0.18, 0.24, 1.)),
        (v(0.92, 0.22, -0.84), v(0.69, 0.43, -0.65), v(0.64, 0.27, 0.75)),
        LOW,
    ];
    let (i, u) = if act == Act::Attack { beat(t, 6, 3) } else { (0, 0.) };
    let (a, b) = (keys[i], keys[i + 1]);
    (a.0.lerp(b.0, u), a.1.lerp(b.1, u), a.2.lerp(b.2, u))
}

fn kick(m: &mut Model, act: Act, t: f32) {
    let (at, knee, toe) = kicking(act, t);
    m.on(Zone::LegR);
    // Toes up z, the sole ahead towards x.
    m.within(at, aim(toe, v(1., 0., -0.4)), |m| {
        m.put(LEATHERS, block(0.110, 0.142, 0.166, 0.075), v(0.045, 0., 0.112)).join_limb(0.05, LEATHERS, v(0.045, 0., 0.195), v(0.068, 0., 0.418), 0.138, 0.118).join(0.05, LEATHERS, orb(0.144), v(0.015, 0., -0.045));
        // Welt, sole and heel, with nails in both.
        m.put(SOLE.up(0.6), block(0.018, 0.168, 0.330, 0.060), v(0.147, 0., 0.173)).join(0., SOLE, block(0.021, 0.156, 0.315, 0.060), v(0.177, 0., 0.177)).join(0., SOLE.up(-0.5), block(0.045, 0.146, 0.105, 0.030), v(0.198, 0., -0.060));
        for (y, z) in [(-0.060, 0.150), (0.060, 0.150), (-0.068, 0.270), (0.068, 0.270), (0., 0.375), (-0.060, -0.075), (0.060, -0.075)] { m.put(GUARD.up(0.8), orb(0.019), v(if z < 0. { 0.243 } else { 0.198 }, y, z)); }
        // A cap of iron over the toes, and two straps over the instep.
        m.put(GUARD, ball(0.116, 0.146, 0.100), v(0.045, 0., 0.410));
        for z in [0.083, 0.203] { m.join(0., mat(LEATHER).up(0.5), block(0.122, 0.154, 0.021, 0.045), v(0.033, 0., z)).put(BRASS, block(0.018, 0.036, 0.030, 0.009), v(-0.087, 0.030, z)); }
        m.wear(|m| for i in 0..3 { let z = 0.045 + 0.112 * i as f32; m.turn(DULL.up(0.2 * i as f32), block(0.027, 0.111, 0.069, 0.021), v(-0.099 + 0.016 * i as f32, 0., z), pitch(0.12)).join_turn(0., RIM, block(0.030, 0.111, 0.011, 0.007), v(-0.105 + 0.016 * i as f32, 0., z + 0.060), pitch(0.12)); });
    });
    let (d, long) = (knee - at, (knee - at).len());
    m.within(at, aim(d, v(0., 0., 1.)), |m| {
        // The shaft of the boot, turned down at the top, and breeches out of it.
        m.limb(LEATHERS, v(0., 0., 0.), v(0., 0., long * 0.60), 0.120, 0.168).join(0.01, LEATHERS.up(0.7), Shape::Ring(0.168, 0.036), v(0., 0., long * 0.60));
        for k in 0..4 { let z = 0.090 + long * 0.13 * k as f32; m.join(0., mat(LEATHER).up(0.5), Shape::Ring(0.126 + 0.012 * k as f32, 0.015), v(0., 0., z)); }
        m.limb(SLEEVE, v(0., 0., long * 0.55), v(0., 0., long), 0.168, 0.203);
        for k in 0..3 { m.join_turn(0.04, SLEEVE.up(0.2), Shape::Ring(0.168 + 0.009 * k as f32, 0.033), v(0., 0., long * (0.68 + 0.13 * k as f32)), pitch(0.25 * (hash(k + 3) - 0.5))); }
        // A greave down the shin.
        m.wear(|m| { m.put(DULL, block(0.030, 0.144, long * 0.30, 0.028), v(0.232, 0., long * 0.36)).join(0., RIM, block(0.036, 0.150, 0.015, 0.009), v(0.234, 0., long * 0.66)).join(0., RIM, block(0.014, 0.018, long * 0.28, 0.009), v(0.266, 0., long * 0.36)); });
    });
    m.limb(SLEEVE, knee, v(0.10, 0.50, -1.15), 0.200, 0.250).join(0.05, SLEEVE.up(0.2), orb(0.205), knee);
    m.wear(|m| { m.put(DULL.up(0.4), ball(0.150, 0.160, 0.050), knee + v(0.050, 0., 0.255)); });
}

/// On the left arm, seen from behind: the bar in the fist, and boards and iron round it.
pub(crate) fn shield(m: &mut Model, act: Act, t: f32) {
    let up = if act == Act::Cast { smooth(0., 1., t) } else { 1. };
    let out = if act == Act::Attack { let (i, u) = beat(t, 6, 3); let k = [0., -0.25, -0.35, 1., 0.9, 0.3, 0.]; lerp(k[i], k[i + 1], u) } else { 0. };
    shield_pose(m, up, out, 0.);
}

/// The rebounding boards turn about the bar without leaving the fingers.
pub fn shield_deflect(up: f32, jolt: f32, parts: &mut Vec<crate::Part>) {
    let f = Figure::ArmShield;
    crate::grain::pose_by(crate::made(f), crate::scale(f), |m| {
        m.within(place(f), crate::R::ID, |m| shield_pose(m, smooth(0., 1., up), 0., jolt));
    }, parts);
}

fn shield_pose(m: &mut Model, up: f32, out: f32, jolt: f32) {
    use crate::shields::{GRIP_DEPTH, GRIP_HALF, NEAR, boards};
    let (at, ready) = crate::shields::raised(up, out);
    let pivot = v(0., 0., -GRIP_DEPTH);
    let bar = at + ready.go(pivot) + v(-0.12 * jolt, 0.02 * jolt, -0.06 * jolt);
    let g = pitch(-0.24 * jolt).then(roll(0.18 * jolt)).then(ready);
    m.on(Zone::Held).within(bar - g.go(pivot), g, |m| {
        boards(m, NEAR);
        m.limb(mat(LEATHER).up(-0.6), v(-GRIP_HALF, 0., -GRIP_DEPTH), v(GRIP_HALF, 0., -GRIP_DEPTH), 0.022, 0.022);
        for x in [-GRIP_HALF, GRIP_HALF] {
            m.limb(PLATE.up(0.2), v(x, 0., -0.02), v(x, 0., -GRIP_DEPTH), 0.020, 0.024);
        }
    });
    // Thumb up along the bar, knuckles to the boards.
    let own = aim(g.0, g.2);
    m.within(bar, own, |m| fist(m, -1., 0.022, false));
    forearm(m, bar + own.go(v(-0.105, -0.064, -0.028)), v(0.62, -0.86, -0.72 - 0.5 * (1. - up)));
}

/// Held up by its ring in the left hand, swinging a little.
fn lantern(m: &mut Model, t: f32, up: f32) {
    let (s, c) = (t * TAU).sine_cosine();
    let at = v(1.40, -0.60, 0.03 + 0.006 * c) + v(-0.10, -0.06, -0.62) * (1. - up);
    let own = aim(v(0.10, 0.95, 0.20), v(0.75, 0., -0.60));
    m.within(at, own, |m| fist(m, -1., 0.020, false));
    forearm(m, at + own.go(v(-0.105, -0.062, -0.028)), v(0.72, -0.95, -0.62 - 0.5 * (1. - up)));
    m.on(Zone::Held).within(at, roll(0.05 * s).then(pitch(0.03 * c)), |m| {
        let iron = PLATE.up(0.1).pat(worn);
        // Bail, cap with slits in it, four thin posts, tray.
        m.turn(STEEL.up(-0.9), Shape::Ring(0.080, 0.011), v(0., 0., -0.075), pitch(FRAC_PI_2));
        m.put(iron, Shape::Cone(0.158, 0.052, 0.045), v(0., 0., -0.185)).join(0.005, iron.up(0.5), Shape::Ring(0.156, 0.013), v(0., 0., -0.228)).join(0., iron.up(0.3), Shape::Cyl(0.052, 0.022, 0.008), v(0., 0., -0.132));
        for i in 0..9 { let a = i as f32 * TAU / 9. + 0.35; let q = |r: f32, z: f32| v(a.cosine() * r, a.sine() * r, z); m.limb(mat(FIRE).up(-0.9).glow(0.7), q(0.084, -0.170), q(0.120, -0.196), 0.007, 0.007); }
        m.put(iron, Shape::Cyl(0.150, 0.024, 0.010), v(0., 0., -0.612)).join(0., iron.up(0.4), Shape::Ring(0.150, 0.012), v(0., 0., -0.590));
        for i in 0..4 { let a = i as f32 * TAU / 4. + 0.62; let q = |z: f32| v(a.cosine() * 0.142, a.sine() * 0.142, z); m.limb(iron.up(0.3), q(-0.59), q(-0.23), 0.010, 0.010); }
        // The glass is the light: palest round the flame, which stands up in it as a white tongue.
        m.put(mat(FIRE).up(1.4).glow(1.).pat(|p| { let r = p.1.hypotenuse((p.2 + 0.03) * 0.62); if r < 0.040 { 1.0 } else if r < 0.068 { 0.2 } else if r < 0.100 { -0.8 } else { -1.6 } }), Shape::Cyl(0.128, 0.176, 0.02), v(0., 0., -0.410));
        let k = 1. + 0.12 * (t * TAU * 2.).sine();
        m.limb(mat(FIRE).up(3.).glow(1.), v(-0.128, 0.008 * s, -0.485), v(-0.130, 0.020 * c, -0.485 + 0.150 * k), 0.026, 0.006);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{plan, pose};

    const CUTS: [Act; 4] = [Act::Attack, Act::Open, Act::Charge, Act::Stir];
    /// Where a place off the haft and well up the weapon is through each of `CUTS` from the live beat on, the later the more it counts.
    const STRUCK: [(Figure, [V; 4]); 10] = [
        (Figure::ArmSword, [v(2.7142, 0.4121, -0.2968), v(3.0260, 0.8217, -0.2712), v(2.6221, 1.2420, -0.2886), v(2.6596, 1.1768, -0.1437)]),
        (Figure::ArmSpear, [v(3.0260, 0.8217, -0.2712), v(3.0260, 0.8217, -0.2712), v(3.0377, 0.8081, -0.2644), v(2.0379, 0.8822, -0.2502)]),
        (Figure::ArmAxe, [v(2.6127, 0.1758, -0.3208), v(2.8747, 0.2574, -0.5290), v(2.5513, 1.0125, -0.2607), v(2.5886, 0.9473, -0.1174)]),
        (Figure::ArmMaul, [v(2.7155, 0.3969, -0.3903), v(2.9139, 0.4962, -0.5515), v(2.6500, 1.2506, -0.3082), v(2.6923, 1.1590, -0.1978)]),
        (Figure::ArmGreatsword, [v(3.0042, 0.8649, -0.2275), v(2.7287, 0.4803, -0.3015), v(3.0204, 0.8527, -0.2218), v(2.7095, 1.2409, -0.2116)]),
        (Figure::ArmBill, [v(3.0248, 0.9164, -0.2714), v(2.6127, 0.1758, -0.3208), v(2.6908, 1.2621, -0.3972), v(2.7278, 1.1976, -0.2502)]),
        (Figure::ArmKnife, [v(3.0260, 0.7667, -0.2712), v(2.7142, 0.4121, -0.2968), v(3.0377, 0.7532, -0.2644), v(2.7278, 1.1976, -0.2502)]),
        (Figure::ArmPick, [v(2.7626, 0.3361, -0.1837), v(2.8747, 0.2574, -0.5290), v(2.6237, 0.9619, -0.4142), v(2.6719, 0.9155, -0.2175)]),
        (Figure::ArmStaff, [v(3.0248, 0.9164, -0.2714), v(2.6127, 0.1758, -0.3208), v(2.6908, 1.2621, -0.3972), v(2.7278, 1.1976, -0.2502)]),
        (Figure::ArmFlail, [v(2.6127, 0.1758, -0.3208), v(2.6127, 0.1758, -0.3208), v(2.5513, 1.0125, -0.2607), v(2.5886, 0.9473, -0.1174)]),
    ];

    /// What is held up before one's eyes looks as if it went through whoever stands there, and nothing can be struck before the live beat.
    #[test]
    fn a_weapon_drawn_back_keeps_out_of_the_middle_of_the_view() {
        // Half of the middle, across and up at one unit ahead: a body within reach, from its belt to its brow.
        const MIDDLE: (f32, f32) = (0.15, 0.22);
        // So much more of a weapon than at rest, or than where the blow begins, may brush past.
        const BRUSHES: f32 = 0.05;
        let mut parts = vec![];
        for (f, _) in STRUCK { for act in CUTS.into_iter().chain([Act::Reap, Act::Fell]) {
            // The pick is raised before the eyes, and its charged blow comes down from there.
            if f == Figure::ArmPick && sided(f, act) == Act::Charge { continue; }
            let mut covers = |t: f32| {
                pose(f, act, t, &mut parts);
                let (mut over, mut all) = (0, 0);
                for s in plan(f).slots.iter().filter(|s| s.zone == Zone::Held) {
                    let V(x, y, z) = parts[s.part as usize].put(s.at);
                    over += (x > 0.1 && (y / x).abs() < MIDDLE.0 && (z / x).abs() < MIDDLE.1) as usize;
                    all += 1;
                }
                over as f32 / all as f32
            };
            let from = live_span(act).0;
            let most = covers(0.).larger(covers(from)) + BRUSHES;
            for k in 1..24 {
                let share = covers(from * k as f32 / 24.);
                assert!(share <= most, "{f:?} {act:?}: {share:.2} of it is over the middle {k} parts of 24 into the draw, and {most:.2} may be");
            }
        } }
    }

    /// A sword goes from left to right in its charged cut and a maul in its return cut. What comes from the other side and from above is their own.
    #[test]
    fn each_side_goes_to_the_other_and_the_overhead_comes_down() {
        for (f, across) in [(Figure::ArmSword, Act::Charge), (Figure::ArmMaul, Act::Stir)] {
            // Where a place well up the weapon is seen, so far to the right and up at one unit ahead.
            let sees = |act, t| { let (at, turn) = grip(f, act, t); let V(x, y, z) = at + turn.go(v(0., 0., 1.)); (y / x, z / x) };
            let goes = |act| {
                let ((x, z), (to_x, to_z)) = (sees(act, live_span(act).0), sees(act, live_span(act).1));
                (to_x - x, to_z - z)
            };
            for (act, way) in [(across, 1.), (Act::Reap, -1.)] {
                let (aside, up) = goes(act);
                assert!(aside * way > 0.8 && up.abs() < aside.abs() * 0.3, "{f:?} {act:?} goes {aside:.2} across and {up:.2} up");
            }
            let (aside, up) = goes(Act::Fell);
            assert!(up < -0.7 && aside.abs() < -up * 0.7, "{f:?} comes down {up:.2} and goes {aside:.2} across");
            assert!(sees(Act::Fell, BLOW_LANDS).0.abs() < 0.1, "{f:?} comes down on whoever one looks at");
        }
    }

    /// The rules ask the same poses. However a weapon is drawn back, it strikes where it did.
    #[test]
    fn drawing_back_otherwise_moves_no_blow() {
        for (f, struck) in STRUCK { for (act, was) in CUTS.into_iter().zip(struck) {
            let from = live_span(act).0;
            let (sum, n) = (0..=24).fold((V::default(), 0.), |(sum, n), k| {
                let (at, turn) = grip(f, act, from + (1. - from) * k as f32 / 24.);
                let much = (k + 1) as f32;
                (sum + (at + turn.go(v(0.3, 0., 1.))) * much, n + much)
            });
            let is = sum * (1. / n);
            assert!((is - was).len() < 0.0005, "{f:?} {act:?} goes by {is:?} and not by {was:?}");
        } }
    }
}
