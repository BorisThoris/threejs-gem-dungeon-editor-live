//! The two-legged rig everyone shares, and its moves. A pose says where hands, feet and head go; a body turns that into
//! joints; whoever wears it hangs their clothes on the joints.

use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Zone};
use std::f32::consts::{PI, TAU};

/// Lengths of one body. Everything a pose says is in units of `size`.
#[derive(Clone, Copy)]
pub struct Body { pub size: f32, pub hip: f32, pub torso: f32, pub neck: f32, pub hips: f32, pub shoulders: f32, pub arm: f32, pub stoop: f32 }
pub const DELVER: Body = Body { size: 1., hip: 0.40, torso: 0.40, neck: 0.32, hips: 0.12, shoulders: 0.25, arm: 0.27, stoop: 0. };

/// Index 0 is left, 1 is right.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    /// Whole-body shift, hips included; z squashes the legs.
    pub root: V,
    /// Forward and rightward lean of the spine; chest turned to the right.
    pub lean: (f32, f32), pub twist: f32,
    /// Nod, turn, tilt.
    pub head: (f32, f32, f32),
    /// Where each foot is, from its place under the hip.
    pub foot: [V; 2],
    /// Where each hand is, from its shoulder, in the chest's frame.
    pub hand: [V; 2],
    /// Which way the weapon points and which way its edge faces, in the body's frame.
    pub aim: V, pub edge: V,
    /// Hem drift, forward and right, and how far the cycle has gone.
    pub sway: (f32, f32), pub t: f32,
    /// Toppled over backwards by this angle.
    pub fall: f32,
}
#[derive(Clone, Copy)]
pub(crate) struct KickingLeg { pub hip: V, pub knee: V, pub ankle: V, pub boot: V, pub turn: R }

pub struct Joints {
    pub hips: V, pub spine: R, pub chest: V, pub shoulder: [V; 2], pub foot: [V; 2], pub hand: [V; 2],
    pub head: V, pub look: R, pub grip: R,
    pub(crate) kicking: Option<KickingLeg>,
    pub(crate) lantern: Option<V>,
    /// Where an elbow is that the close view has put there, whatever the length of the arm.
    pub(crate) elbow: [Option<V>; 2],
}
impl Body {
    pub fn joints(&self, p: &Pose) -> Joints {
        let s = self.size;
        let hips = p.root * s + v(0., 0., self.hip * s);
        let spine = yaw(p.twist).then(pitch(p.lean.0 + self.stoop)).then(roll(p.lean.1));
        let chest = hips + spine.go(v(0., 0., self.torso * s));
        let look = yaw(p.head.1 + p.twist * 0.35).then(pitch(p.head.0)).then(roll(p.head.2 + p.lean.1 * 0.5));
        let head = chest + spine.go(v(0.02 * s, 0., self.neck * 0.35 * s)) + look.go(v(0.02 * s, 0., self.neck * 0.65 * s));
        let side = |i: usize| if i == 0 { -1. } else { 1. };
        let shoulder = [0, 1].map(|i| chest + spine.go(v(0., side(i) * self.shoulders * s, -0.02 * s)));
        let hand = [0, 1].map(|i| shoulder[i] + spine.go(p.hand[i] * s));
        let foot = [0, 1].map(|i| v(p.foot[i].0 * s, (p.foot[i].1 + side(i) * self.hips) * s, (p.foot[i].2 + 0.07) * s));
        Joints { hips, spine, chest, shoulder, foot, hand, head, look, kicking: None, lantern: None, elbow: [None; 2], grip: aim(p.aim + v(0., 0., 1e-4), p.edge + v(1e-4, 0., 0.)) }
    }
}

fn hands(l: V, r: V) -> [V; 2] { [l, r] }
/// Lantern hand out front and low; the other loose at the side.
const REST: [V; 2] = [v(0.26, -0.20, -0.10), v(0.05, 0.10, -0.36)];
pub const FWD: V = v(1., 0., 0.);
fn dir(turn: f32, rise: f32) -> V { v(turn.cosine() * rise.cosine(), turn.sine() * rise.cosine(), rise.sine()) }

/// One foot through a stride: planted and sliding back for half of it, then lifted through.
pub fn stride(p: f32, s: f32, lift: f32) -> V {
    let p = p.rem_euclid(1.);
    if p < 0.5 { v(s * (1. - 4. * p), 0., 0.) } else { let u = (p - 0.5) * 2.; v(s * (2. * smooth(0., 1., u) - 1.), 0., lift * (u * PI).sine()) }
}
/// Through `n` key poses, the `i`th reached at t = i / n. The move into the one that `lands` comes late and fast.
pub fn keys(t: f32, n: usize, lands: usize, key: impl Fn(usize) -> Pose) -> Pose {
    let x = (t * n as f32 + 1e-4).clamp(0., n as f32 - 1.);
    let (i, u) = (x as usize, x.fract());
    if i + 1 >= n { return key(n - 1); }
    key(i).mix(&key(i + 1), if i + 1 == lands { u.raised(4) } else if i == lands { 1. - (1. - u) * (1. - u) } else { smooth(0., 1., u) })
}
/// Walking and running differ only in how much of everything there is.
pub fn gait(t: f32, s: f32, lift: f32, bob: f32, lean: f32) -> Pose {
    let w = (t * TAU).cosine();
    Pose {
        root: v(0., 0.015 * (t * TAU).sine(), bob * (0.4 - (2. * TAU * (t - 0.07)).cosine())),
        lean: (lean, 0.), twist: 0.22 * w,
        head: (-lean * 0.6 + 0.05 * (2. * TAU * (t - 0.2)).cosine(), -0.10 * w, 0.),
        foot: [stride(t, s, lift), stride(t + 0.5, s, lift)],
        hand: hands(v(0.26 - 0.05 * w, -0.20, -0.10 + 0.02 * w), v(0.05 + s * 0.9 * w, 0.08, -0.33 + 0.08 * w.larger(0.))),
        aim: dir(0., -0.5), edge: v(0., 0., -1.),
        sway: (-lean * 0.7 - s * 0.35, 0.05 * (t * TAU + 0.8).sine()), t,
        ..Pose::default()
    }
}

/// What a delver can be seen doing, and the axe swing the Reaper borrows.
pub fn delver(act: Act, t: f32) -> Pose {
    let idle = |t: f32| Pose {
        root: v(0., 0., -0.02 - 0.018 * (t * TAU).cosine()), lean: (0.05, 0.), head: (0.02 + 0.03 * (t * TAU - 0.8).cosine(), 0., 0.),
        foot: [v(0.05, -0.02, 0.), v(-0.03, 0.03, 0.)], hand: [REST[0] + v(0., 0., 0.015 * (t * TAU).sine()), REST[1] + v(0., 0., 0.015 * (t * TAU).sine())],
        aim: dir(0.2, -0.6), edge: v(0., 0., -1.), sway: (0., 0.02 * (t * TAU).sine()), t, ..Pose::default()
    };
    let i = idle(0.);
    match act {
        Act::Dead => keys(t, 4, 9, |f| match f {
            0 => Pose { root: v(-0.06, 0., -0.05), lean: (-0.45, 0.1), twist: 0.3, head: (-0.5, 0., 0.3), hand: hands(v(0.2, -0.3, 0.1), v(0.1, 0.34, 0.1)), sway: (0.14, 0.), ..i },
            1 => Pose { root: v(-0.05, 0., -0.21), lean: (0.35, 0.1), head: (0.5, 0., 0.2), foot: [v(0.12, -0.04, 0.), v(-0.18, 0.04, 0.)], hand: hands(v(0.1, -0.16, -0.32), v(0.14, 0.1, -0.33)), sway: (-0.1, 0.), ..i },
            2 => Pose { root: v(0.05, 0., -0.12), lean: (0.3, 0.), head: (0.4, 0., 0.3), fall: -0.85, foot: [v(-0.05, -0.04, 0.03), v(0.02, 0.05, 0.)], hand: hands(v(0.16, -0.24, 0.1), v(0.16, 0.24, 0.12)), sway: (-0.2, 0.), ..i },
            _ => Pose { root: v(0.02, 0., -0.06), lean: (0.06, 0.05), head: (0.1, 0.2, 0.35), fall: -1.5, foot: [v(0.03, -0.08, 0.02), v(-0.02, 0.06, -0.02)], hand: hands(v(-0.02, -0.26, 0.16), v(0.02, 0.24, -0.16)), sway: (-0.05, 0.08), ..i },
        }),
        Act::Attack => keys(t, 6, 3, |f| match f {
            0 => Pose { root: v(-0.03, 0., -0.08), lean: (0.12, 0.1), twist: 0.4, head: (0., -0.25, 0.), foot: [v(0.08, -0.03, 0.), v(-0.10, 0.05, 0.)], hand: hands(v(0.24, -0.06, -0.14), v(0.02, 0.24, -0.16)), aim: dir(1.6, 0.35), edge: FWD, ..i },
            1 => Pose { root: v(-0.08, 0.02, 0.01), lean: (-0.18, 0.10), twist: 0.75, head: (-0.05, -0.5, 0.), foot: [v(0.14, -0.03, 0.02), v(-0.12, 0.05, 0.)], hand: hands(v(0.28, -0.06, -0.04), v(-0.04, 0.20, 0.30)), aim: dir(2.4, 0.95), edge: v(0.6, 0., 0.8), sway: (0.06, 0.), ..i },
            2 => Pose { root: v(-0.11, 0.02, 0.02), lean: (-0.28, 0.14), twist: 0.95, head: (-0.05, -0.7, 0.), foot: [v(0.17, -0.03, 0.05), v(-0.13, 0.05, 0.)], hand: hands(v(0.30, -0.04, 0.02), v(-0.10, 0.20, 0.32)), aim: dir(2.7, 0.70), edge: v(0.3, 0., 1.), sway: (0.08, -0.03), ..i },
            3 => Pose { root: v(0.16, 0., -0.12), lean: (0.45, -0.08), twist: -0.35, head: (-0.1, 0.2, 0.), foot: [v(0.32, -0.03, 0.), v(-0.20, 0.05, 0.02)], hand: hands(v(-0.12, -0.28, 0.02), v(0.38, 0.02, -0.06)), aim: dir(-0.45, -0.22), edge: v(0., -1., -0.4), sway: (-0.2, 0.1), ..i },
            4 => Pose { root: v(0.17, 0., -0.17), lean: (0.52, -0.12), twist: -0.7, head: (0., 0.4, 0.), foot: [v(0.32, -0.03, 0.), v(-0.20, 0.05, 0.)], hand: hands(v(-0.14, -0.24, -0.06), v(0.30, -0.12, -0.20)), aim: dir(-1.35, -0.28), edge: v(-1., 0., -0.5), sway: (-0.04, 0.14), ..i },
            _ => Pose { root: v(0.08, 0., -0.09), lean: (0.26, 0.), twist: -0.3, head: (0., 0.15, 0.), foot: [v(0.18, -0.03, 0.), v(-0.10, 0.05, 0.)], hand: hands(v(0.08, -0.18, -0.18), v(0.26, 0.02, -0.26)), aim: dir(-0.7, -0.42), edge: v(0., -1., -1.), sway: (0.04, -0.04), ..i },
        }),
        // The knee comes up, the hips go in behind the boot, and everything else leans away from it. It lands halfway.
        Act::Kick => keys(t, 6, 3, |f| match f {
            0 => Pose { root: v(-0.05, -0.03, -0.05), lean: (0.12, -0.04), twist: 0.25, foot: [v(0.10, 0.03, 0.), v(-0.14, 0.02, 0.04)], hand: hands(v(0.20, -0.14, -0.10), v(0.06, 0.18, -0.24)), ..i },
            1 => Pose { root: v(-0.05, -0.06, 0.01), lean: (-0.10, -0.08), twist: 0.15, head: (0.08, 0., 0.), foot: [v(0.04, 0.05, 0.), v(0.16, -0.03, 0.30)], hand: hands(v(0.16, -0.26, 0.), v(-0.02, 0.26, -0.12)), sway: (-0.05, 0.), ..i },
            2 => Pose { root: v(-0.07, -0.06, 0.), lean: (-0.24, -0.10), twist: 0.10, head: (0.18, 0., 0.), foot: [v(0.02, 0.05, 0.), v(0.17, -0.04, 0.36)], hand: hands(v(0.10, -0.30, 0.04), v(-0.08, 0.30, -0.06)), sway: (-0.08, 0.), ..i },
            3 => Pose { root: v(0.09, -0.05, 0.), lean: (-0.52, -0.06), twist: -0.30, head: (0.40, 0.1, 0.), foot: [v(-0.06, 0.05, 0.), v(0.55, -0.08, 0.46)], hand: hands(v(0.02, -0.34, 0.08), v(-0.20, 0.28, 0.02)), sway: (0.16, 0.), ..i },
            4 => Pose { root: v(0.09, -0.05, -0.01), lean: (-0.44, -0.06), twist: -0.26, head: (0.34, 0.1, 0.), foot: [v(-0.06, 0.05, 0.), v(0.52, -0.08, 0.40)], hand: hands(v(0.06, -0.32, 0.04), v(-0.16, 0.28, -0.04)), sway: (0.10, 0.), ..i },
            _ => Pose { root: v(0.05, -0.02, -0.07), lean: (0.16, 0.), twist: -0.10, foot: [v(-0.12, 0.03, 0.), v(0.26, -0.02, 0.04)], hand: hands(v(0.16, -0.18, -0.14), v(0.08, 0.16, -0.26)), sway: (-0.06, 0.), ..i },
        }),
        _ => idle(t),
    }
}

// ---------------------------------------------------------------- limbs, and things to hold
pub fn legs(m: &mut Model, b: &Body, j: &Joints, cloth: Mat, boot: Mat, r: f32) {
    let zone = m.zone;
    for i in 0..2 {
        m.zone = [Zone::LegL, Zone::LegR][i];
        let s = b.size;
        let side = if i == 0 { -1. } else { 1. };
        let hip = v(j.hips.0, j.hips.1 + side * b.hips * 0.8 * s, j.hips.2);
        let ankle = j.foot[i] + v(-0.01 * s, 0., 0.02 * s);
        let bone = b.hip * 0.52 * s;
        let (boot_at, boot_turn) = if let Some(k) = j.kicking.filter(|_| i == 1) {
            m.limb(cloth, k.hip, k.knee, r * 1.1 * s, r * s)
                .join_limb(0.03, boot, k.knee, k.ankle, r * s, r * 0.95 * s);
            (k.boot, k.turn)
        } else {
            m.bend([cloth, boot], hip, ankle, (bone, bone), v(1., side * 0.25, 0.), [r * 1.1 * s, r * s, r * 0.95 * s]);
            (j.foot[i] + v(0.05 * s, side * 0.01, -0.01), pitch(-j.foot[i].2 * 0.2 + 0.5 * smooth(0.07 * s, 0.12 * s, j.foot[i].2) * smooth(-0.05 * s, 0.03 * s, -j.foot[i].0)))
        };
        m.join_turn(0.03, boot, ball(r * 1.65 * s, r * 1.15 * s, r * 0.95 * s), boot_at, boot_turn);
    }
    m.zone = zone;
}
/// Upper sleeve, lower sleeve, hand.
pub fn arm(m: &mut Model, b: &Body, j: &Joints, i: usize, sleeve: [Mat; 2], hand: Mat, r: f32) {
    let s = b.size;
    let zone = std::mem::replace(&mut m.zone, if i == 0 { Zone::ArmL } else { Zone::ArmR });
    let [top, mid, end] = [r * s, r * 0.92 * s, r * 0.85 * s];
    if let Some(elbow) = j.elbow[i] {
        m.limb(sleeve[0], j.shoulder[i], elbow, top, mid).join_limb(0.03, sleeve[1], elbow, j.hand[i], mid, end);
    } else { m.bend(sleeve, j.shoulder[i], j.hand[i], (b.arm * s, b.arm * s), arm_pole(j, i), [top, mid, end]); }
    m.join(0., hand, orb(r * 1.2 * s), j.hand[i]);
    m.zone = zone;
}

pub(crate) fn arm_pole(j: &Joints, i: usize) -> V {
    let side = if i == 0 { -1. } else { 1. };
    j.spine.go(v(-0.7, side * 0.8, -0.5))
}

/// Hangs from the hand and lags behind it.
pub fn lantern(m: &mut Model, at: V, swing: (f32, f32)) {
    let zone = std::mem::replace(&mut m.zone, Zone::Held);
    let glass = if m.lit { m_glow(FIRE, 1.2).pat(|p| if p.2 < -0.035 { -1.3 } else if p.2 > 0.05 { -0.8 } else { 0.3 }) } else { mt(BLACK, 0.) };
    m.within(at, pitch(swing.0).then(roll(swing.1)), |m| {
        m.put(PLATE, Shape::Cone(0.11, 0.03, 0.045), v(0., 0., -0.12)).join(0., PLATE, Shape::Cyl(0.105, 0.025, 0.01), v(0., 0., -0.35));
        m.put(glass, Shape::Cyl(0.088, 0.085, 0.03), v(0., 0., -0.24));
        for i in 0..4 { let a = i as f32 * 1.571 + 0.785; m.join_limb(0., PLATE.thin(), v(a.cosine() * 0.09, a.sine() * 0.09, -0.34), v(a.cosine() * 0.09, a.sine() * 0.09, -0.15), 0.014, 0.014); }
    });
    m.zone = zone;
}

fn m_glow(r: Ramp, up: f32) -> Mat { mt(r, 0.).up(up).glow(1.) }

/// Weapons point up z from the grip, edge towards x.
pub fn sword(m: &mut Model, k: f32) {
    m.limb(HIDE, v(0., 0., -0.12), v(0., 0., 0.05), 0.032, 0.032).join(0., BRASS, orb(0.05), v(0., 0., -0.15));
    m.put(BRASS, block(0.13, 0.035, 0.03, 0.02), v(0., 0., 0.07));
    m.put(STEEL.up(1.).thin(), block(0.055, 0.022, 0.34 * k, 0.02), v(0., 0., 0.08 + 0.34 * k)).join(0., STEEL.up(1.).thin(), Shape::Crystal(0.058, 0.13, 0.05, 4.), v(0., 0., 0.08 + 0.68 * k));
}
pub fn spear(m: &mut Model) {
    m.limb(mt_wood(), v(0., 0., -0.62), v(0., 0., 0.92), 0.03, 0.03);
    m.put(m_red(), Shape::Cyl(0.05, 0.05, 0.02), v(0., 0., 0.88));
    m.put(STEEL.up(1.).thin(), Shape::Crystal(0.085, 0.30, 0.10, 4.), v(0., 0., 1.03));
}
fn mt_wood() -> Mat { mt(WOOD, 0.).up(0.8).thin() }
fn m_red() -> Mat { mt(RED, 0.).thin() }
pub fn axe(m: &mut Model) {
    m.limb(mt_wood(), v(0., 0., -0.22), v(0., 0., 0.70), 0.036, 0.036).join(0., PLATE, orb(0.05), v(0., 0., -0.24));
    m.put(STEEL.up(0.6), block(0.17, 0.035, 0.17, 0.02), v(0.16, 0., 0.58))
        .cut(STEEL, Shape::Ball(v(0.16, 0.2, 0.13)), v(0.10, 0., 0.80)).cut(STEEL, Shape::Ball(v(0.16, 0.2, 0.13)), v(0.10, 0., 0.36))
        .join(0., STEEL.up(1.4), block(0.03, 0.02, 0.21, 0.015), v(0.31, 0., 0.58)).join(0., PLATE, block(0.10, 0.05, 0.07, 0.02), v(-0.03, 0., 0.58));
}
impl Pose {
    /// Part of the way from this pose to another.
    pub fn mix(&self, o: &Pose, k: f32) -> Pose {
        let f = |a: f32, b: f32| lerp(a, b, k);
        Pose {
            root: self.root.lerp(o.root, k), lean: (f(self.lean.0, o.lean.0), f(self.lean.1, o.lean.1)), twist: f(self.twist, o.twist),
            head: (f(self.head.0, o.head.0), f(self.head.1, o.head.1), f(self.head.2, o.head.2)),
            foot: [0, 1].map(|i| self.foot[i].lerp(o.foot[i], k)), hand: [0, 1].map(|i| self.hand[i].lerp(o.hand[i], k)),
            aim: self.aim.lerp(o.aim, k), edge: self.edge.lerp(o.edge, k), sway: (f(self.sway.0, o.sway.0), f(self.sway.1, o.sway.1)), t: o.t, fall: f(self.fall, o.fall),
        }
    }
}
pub const REST_POSE: Pose = Pose {
    root: v(0., 0., -0.02), lean: (0.05, 0.), twist: 0., head: (0.02, 0., 0.), foot: [v(0.05, -0.02, 0.), v(-0.03, 0.03, 0.)], hand: [v(0.08, -0.10, -0.34), v(0.08, 0.10, -0.34)],
    aim: v(0.6, 0., -0.8), edge: v(0.8, 0., 0.6), sway: (0., 0.), t: 0., fall: 0.,
};
/// A blow from over the shoulder: raise, strain, fall, stick, recover. Lands on the third frame from the end; however
/// many come before it are the tell.
pub fn overhead(t: f32, n: usize) -> Pose { keys(t, n, n - 3, |f| over(f, n)) }
fn over(f: usize, n: usize) -> Pose {
    let i = REST_POSE;
    let key = f + 5 - n.smaller(f + 5);
    if f + 3 < n {
        // Up quickly, then hang there leaning further and further back.
        let u = f as f32 / (n - 4) as f32;
        let (low, high) = (blow(0), blow(1));
        let mut p = if f == 0 { i.mix(&low, 0.8) } else { low.mix(&high, 0.55 + 0.65 * u) };
        p.twist += 0.1 * u;
        return p;
    }
    blow(key.max(2))
}
fn blow(f: usize) -> Pose {
    let i = REST_POSE;
    match f {
        0 => Pose { root: v(-0.04, 0., -0.05), lean: (0.02, 0.06), twist: 0.4, head: (0., -0.25, 0.), foot: [v(0.12, -0.03, 0.), v(-0.12, 0.05, 0.)], hand: [v(0.24, -0.10, -0.10), v(0.06, 0.24, 0.10)], aim: dir(1.4, 1.0), edge: FWD, sway: (0.03, 0.), ..i },
        1 => Pose { root: v(-0.11, 0.02, 0.02), lean: (-0.24, 0.10), twist: 0.6, head: (0.02, -0.45, 0.), foot: [v(0.18, -0.03, 0.05), v(-0.14, 0.05, 0.)], hand: [v(0.32, -0.06, 0.05), v(-0.04, 0.14, 0.38)], aim: v(-0.62, 0.12, 0.78), edge: v(0.8, 0., 0.6), sway: (0.08, -0.03), ..i },
        2 => Pose { root: v(0.16, 0., -0.10), lean: (0.42, -0.04), twist: -0.25, head: (-0.2, 0.15, 0.), foot: [v(0.32, -0.03, 0.), v(-0.20, 0.05, 0.02)], hand: [v(-0.10, -0.26, 0.), v(0.40, -0.02, 0.0)], aim: v(0.85, -0.1, 0.05), edge: v(0., 0., -1.), sway: (-0.20, 0.05), ..i },
        3 => Pose { root: v(0.18, 0., -0.16), lean: (0.56, -0.06), twist: -0.4, head: (-0.25, 0.25, 0.), foot: [v(0.32, -0.03, 0.), v(-0.20, 0.05, 0.)], hand: [v(-0.12, -0.24, -0.06), v(0.36, -0.06, -0.22)], aim: v(0.85, -0.12, -0.42), edge: v(-0.42, 0.7, -0.85), sway: (-0.05, 0.05), ..i },
        _ => Pose { root: v(0.09, 0., -0.08), lean: (0.26, 0.), twist: -0.1, head: (-0.05, 0.05, 0.), foot: [v(0.18, -0.03, 0.), v(-0.10, 0.05, 0.)], hand: [v(0.10, -0.16, -0.24), v(0.24, 0.06, -0.26)], aim: v(0.75, 0., -0.55), edge: v(-0.5, 0., -0.8), sway: (0.05, 0.), ..i },
    }
}
