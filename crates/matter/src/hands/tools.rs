//! The same tools on the floor and in a hand. Everything stands along z from the grip. A bow bends from the grip
//! to either tip, and a flail swings from one link to the next.

use crate::same::Alike;
use crate::same::Same;
use super::*;
use crate::{Figure::*, Stuff};

const OAK: Mat = mat(WOOD).up(0.35).pat(grain);
const IRON_FACE: Mat = STEEL.up(-0.45).pat(nicked);

fn pole(m: &mut Model, butt: f32, end: f32, width: f32) {
    m.limb(OAK, v(0., 0., butt), v(0., 0., end), width, width * 0.9);
    for z in [butt, end - 0.06] { m.put(BRASS.up(-0.6), Shape::Cyl(width + 0.009, 0.021, 0.004), v(0., 0., z)); }
    for i in 0..6 { m.turn(GRIP.up(0.6), Shape::Ring(width, 0.009), v(0., 0., -0.10 + i as f32 * 0.04), pitch(0.32)); }
}

fn blade(m: &mut Model, long: bool) {
    let (a, b, wide, thick, guard) = if long { (-0.42, 1.53, 0.078, 0.019, 0.28) } else { (-0.14, 0.64, 0.043, 0.012, 0.11) };
    m.limb(GRIP, v(0., 0., a), v(0., 0., 0.15), 0.033, 0.033);
    for i in 0..5 { m.turn(HIDE.up(0.3), Shape::Ring(0.034, 0.008), v(0., 0., a + (0.13 - a) * (i as f32 + 0.5) / 5.), pitch(0.22)); }
    m.put(BRASS.up(-0.6), Shape::Crystal(0.063, 0.045, 0.064, 6.), v(0., 0., a));
    for d in [-1., 1.] {
        m.limb(PLATE.up(0.5), v(0., 0., 0.15), v(d * guard, 0., 0.20), 0.037, 0.020);
        m.put(BRASS, orb(0.029), v(d * guard, 0., 0.20));
    }
    // A hollow down the flat, and clean steel at both edges.
    let steel = STEEL.pat(|p| nicked(p) + if p.0.abs() < 0.011 { -1.5 } else if p.0.abs() > 0.055 { 1.1 } else { 0.1 });
    m.put(steel, block(wide, thick, (b - 0.14) * 0.5, 0.008), v(0., 0., (b + 0.14) * 0.5));
    for d in [-1., 1.] { m.cut_turn(STEEL.up(1.), block(0.1, 0.10, 0.38, 0.), v(0.097 * d, 0., b), pitch(-d * if long { 0.22 } else { 0.3 })); }
    m.put(BRASS.up(-0.4), block(wide + 0.009, thick + 0.013, 0.033, 0.008), v(0., 0., 0.17));
    if long {
        for d in [-1., 1.] { m.limb(IRON_FACE, v(0.056 * d, 0., 0.41), v(0.142 * d, 0., 0.52), 0.030, 0.008); }
    }
}

fn maul(m: &mut Model) {
    pole(m, -0.49, 0.96, 0.045);
    // Square striking faces. The skirt projects below the face on one side, to prise with.
    m.put(PLATE.up(0.3).pat(nicked), block(0.245, 0.095, 0.106, 0.022), v(0., 0., 0.87));
    for d in [-1., 1.] {
        m.put(IRON_FACE, block(0.041, 0.112, 0.120, 0.016), v(d * 0.241, 0., 0.87));
        m.put(BRASS.up(-0.8), block(0.016, 0.099, 0.113, 0.008), v(d * 0.167, 0., 0.87));
        m.turn(BRASS.up(-0.4), Shape::Cyl(0.033, 0.011, 0.006), v(0., 0.096 * d, 0.87), roll(FRAC_PI_2));
    }
    m.turn(STEEL.up(-0.3), block(0.084, 0.078, 0.023, 0.009), v(0.26, 0., 0.75), pitch(0.19));
    m.put(PLATE, Shape::Cone(0.047, 0.068, 0.09), v(0., 0., 0.70));
}

fn bill(m: &mut Model) {
    pole(m, -0.62, 1.03, 0.034);
    m.put(IRON_FACE, Shape::Cone(0.052, 0.035, 0.12), v(0., 0., 1.04));
    m.put(STEEL, block(0.060, 0.018, 0.25, 0.010), v(0., 0., 1.32));
    for d in [-1., 1.] { m.cut_turn(STEEL.up(0.9), block(0.10, 0.1, 0.33, 0.), v(0.097 * d, 0., 1.57), pitch(-d * 0.29)); }
    m.put(IRON_FACE, block(0.130, 0.024, 0.13, 0.016), v(0.15, 0., 1.12))
        .cut(PLATE, ball(0.095, 0.12, 0.14), v(0.15, 0., 1.00))
        .join_limb(0.009, STEEL, v(0.26, 0., 1.10), v(0.23, 0., 0.89), 0.027, 0.005);
    m.limb(PLATE, v(0., 0., 1.18), v(-0.12, 0., 1.24), 0.04, 0.006);
}

pub const STAFF_GRIP: f32 = 0.74;
fn staff(m: &mut Model) {
    pole(m, -0.70, 0.86, 0.039);
    m.put(PLATE, Shape::Cone(0.061, 0.041, 0.064), v(0., 0., 0.765));
    m.put(BRASS, Shape::Ring(0.049, 0.012), v(0., 0., 0.736));
}
fn crook(m: &mut Model) {
    let at = |a: f32| v(0.126 - 0.126 * a.cosine(), 0., 0.86 + 0.126 * a.sine());
    for i in 0..9 {
        let a = i as f32 * 0.42;
        m.limb(if i == 0 || i == 8 { BRASS } else { OAK }, at(a), at(a + 0.42), 0.036, 0.035);
    }
    m.limb(BRASS, at(1.57), v(0.126, 0., 0.925), 0.013, 0.012);
    m.put(mat(GEM).up(0.75).spec(2.), Shape::Crystal(0.056, 0.080, 0.105, 5.), v(0.126, 0., 0.858));
}

fn flail(m: &mut Model, act: Act, t: f32) {
    pole(m, -0.19, 0.51, 0.035);
    let mut at = v(0., 0., 0.51);
    // The links furthest from the hand are the last to swing out and the last to return.
    for i in 0..7 {
        let u = (t - i as f32 * 0.016).clamp(0., 1.);
        let pull = if matches!(act, Act::Attack | Act::Open | Act::Charge | Act::Reap | Act::Fell) { smooth(0.15, 0.40, u) * (1. - smooth(0.50, 0.86, u)) } else { 0. };
        let a = 1.18 + i as f32 * 0.20 - 1.65 * pull;
        let d = v(a.sine(), 0., a.cosine());
        m.turn(STEEL.up(-0.8).thin(), Shape::Ring(0.031, 0.010), at + d * 0.024, pitch(a).then(yaw(i as f32 * FRAC_PI_2)).then(roll(FRAC_PI_2)));
        at = at + d * 0.048;
    }
    let head = at + v(0.07, 0., -0.03);
    m.put(IRON_FACE, orb(0.113), head);
    for k in 0..6 { let a = k as f32 * TAU / 6.; m.put(PLATE.up(0.6), orb(0.028), head + v(a.sine(), a.cosine(), 0.) * 0.103); }
}

/// What the two ends of the string meet, and where the hand nocks the shaft.
fn nock(draw: f32) -> V { v(-0.24 - draw * 0.41, 0.054 + draw * 0.18, 0.13) }
fn bow(m: &mut Model, draw: f32) {
    m.limb(OAK, v(0., 0., -0.18), v(0., 0., 0.18), 0.038, 0.038);
    for i in 0..7 { m.turn(GRIP.up(0.6), Shape::Ring(0.037, 0.008), v(0., 0., i as f32 * 0.036 - 0.112), pitch(-0.23)); }
    for d in [-1., 1.] {
        let mut a = v(0., 0., 0.16 * d);
        for i in 1..=5 {
            let k = i as f32 / 5.;
            let b = v(-(0.24 + draw * 0.20) * k * k, 0., d * (0.16 + (0.70 - 0.12 * draw) * k));
            m.limb(if i == 1 || i == 5 { BRASS.up(-0.6) } else { OAK }, a, b, 0.036 - 0.021 * k, 0.033 - 0.022 * k);
            a = b;
        }
        m.limb(mat(LINEN).of(Stuff::Cloth).thin(), a, nock(draw), 0.009, 0.009);
    }
}

pub(super) fn bow_in_hand(m: &mut Model, act: Act, t: f32) {
    if act == Act::Attack { released(m, 1., t); }
    else {
        let draw = if act == Act::Cast { t } else { 0. };
        bow_hands(m, draw, draw, 0., (V::default(), V::default()));
    }
}

/// The string comes forward before the fingers, then the hand returns below the bow.
fn released(m: &mut Model, draw: f32, t: f32) {
    let tense = draw * (1. - smooth(0., 0.13, t));
    let fingers = draw * (1. - smooth(0.20, 0.75, t));
    let recoil = draw * smooth(0., 0.19, t) * (1. - smooth(0.30, 0.95, t));
    bow_hands(m, fingers, tense, recoil, (V::default(), V::default()));
}

/// The parts of the bow and both arms after the arrow has left the string.
pub fn bow_release(draw: f32, t: f32, out: &mut Vec<crate::Part>) {
    let f = ArmBow;
    crate::grain::pose_by(crate::made(f), crate::scale(f), |m| {
        m.within(place(f), R::ID, |m| released(m, draw, t));
    }, out);
}

/// Take the next shaft from below the eye and carry its nock back to the string.
pub fn bow_nocking(t: f32, out: &mut Vec<crate::Part>) -> (Option<crate::Part>, f32) {
    let pick = 0.42;
    let there = smooth(0., pick, t);
    let home = smooth(pick, 1., t);
    let reach = v(-0.40, 0.44, -0.48) * (there - home)
        + v(0.11, 0.10, 0.26) * (4. * home * (1. - home));
    let up = v(0.06, 0.07, 0.39) * smooth(0., 0.39, t) * (1. - smooth(0.68, 1., t));
    let f = ArmBow;
    crate::grain::pose_by(crate::made(f), crate::scale(f), |m| {
        m.within(place(f), R::ID, |m| bow_hands(m, 0., 0., 0., (reach, up)));
    }, out);
    let (at, turn) = nocked(Act::Idle, 0.);
    let shaft = (t >= pick).then(|| crate::Part {
        at: at + (reach + up) * crate::scale(f),
        turn: turn.then(pitch(0.75 * (1. - home))),
    });
    let open = if t < pick { smooth(0., 0.20, t) * (1. - smooth(0.27, pick, t)) } else { 0. };
    (shaft, open)
}

fn bow_hands(m: &mut Model, fingers: f32, draw: f32, recoil: f32, (reach, up): (V, V)) {
    let (at, turn) = archery(fingers);
    let at = at + up;
    m.on(Zone::Held).within(at, turn, |m| bow(m, draw));
    m.within(at, turn, |m| fist(m, -1., 0.038, false));
    forearm(m, at + turn.go(v(-0.105, -0.080, -0.028)), v(0.88, -0.66, -0.90));
    let hold = aim(v(0.06, -0.35 + recoil * 0.2, 0.93), v(0.8, -0.15, 0.1));
    let right = at + turn.go(nock(fingers)) - hold.go(STRING_HOOK) + v(-0.09, 0.26, 0.07) * recoil + reach;
    m.within(right, hold, |m| fist(m, 1., 0.01, false));
    forearm(m, right + hold.go(v(-0.105, 0.05, -0.028)), v(0.38, 0.55, -0.73));
}

fn archery(draw: f32) -> (V, R) {
    // Lift to the edge of the sight and settle as the stave takes its weight.
    let lift = smooth(0., 0.68, draw);
    (v(1.23 + 0.16 * lift, -0.66 + 0.20 * lift, -0.43 + 0.28 * lift),
        roll(0.52 - 0.37 * lift).then(pitch(-0.12 + 0.06 * lift)))
}

pub fn nocked(act: Act, t: f32) -> (V, R) {
    let draw = if act == Act::Cast { t } else { 0. };
    let (at, turn) = archery(draw);
    let tail = nock(draw);
    let along = v(0.30, 0.078, 0.13) - tail;
    (place(ArmBow) + at + turn.go(tail), aim(turn.go(along), turn.2))
}

pub(super) fn steel(m: &mut Model, f: Figure, act: Act, t: f32) {
    match f {
        WMaul | ArmMaul => maul(m),
        WGreatsword | ArmGreatsword => blade(m, true),
        WBill | ArmBill => bill(m),
        WKnife | ArmKnife => blade(m, false),
        WPick | ArmPick => crate::foes::pick(m),
        WStaff | ArmStaff => staff(m),
        WFlail | ArmFlail => flail(m, act, t),
        WBow => bow(m, 0.),
        _ => unreachable!(),
    }
}

/// On the floor with nothing of the wearer left on it.
pub fn loose(m: &mut Model, f: Figure) {
    if f == WCrossbow {
        m.within(v(-0.15, 0., 0.10), aim(v(1., 0., 0.04), v(0., 0., -1.)), |m| super::crossbow::stock(m, 0.));
    } else if matches!(f, WBailiff | WSurveyor | WRam | WCaster) {
        m.within(v(-0.20, 0., 0.36), aim(v(1., 0., 0.35), v(0., 0., -1.)), |m| gun_body(m, f));
    } else if f == WStaff {
        m.within(v(0., 0., STAFF_GRIP), R::ID, staff);
    } else {
        let bottom = match f { WGreatsword => 0.42, WBill => 0.62, WMaul => 0.49, WBow => 0.86, _ => 0.19 };
        m.within(v(-0.2, 0., bottom * 0.6 + 0.115), aim(v(0.8, 0., 0.60), v(0.6, 0., -0.8)), |m| steel(m, f, Act::Idle, 0.));
    }
}

/// The same in the hand of somebody else.
pub(crate) fn in_hand(m: &mut Model, f: Figure, act: Act, u: f32) {
    match f {
        WBailiff | WSurveyor | WRam | WCaster => gun_body(m, f),
        WCrossbow => super::crossbow::stock(m, super::crossbow::hands_pull(act, u)),
        WStaff => staff(m),
        _ => steel(m, f, act, u),
    }
}

/// The first two places on the Bailiff are the brass pins above the loaded chambers.
/// The stone and the bulb likewise come first so the hand can show an empty gun.
pub(super) fn gun_body(m: &mut Model, f: Figure) {
    match f {
        ArmBailiff | WBailiff => {
            for y in [-0.052, 0.052] { m.put(BRASS.up(0.9), Shape::Cyl(0.023, 0.025, 0.004), v(-0.141, y, 0.048)); }
            m.limb(OAK, v(0.21, 0., -0.15), v(0.012, 0., 0.045), 0.052, 0.061);
            m.put(HIDE, block(0.055, 0.078, 0.21, 0.026), v(0., 0., 0.20));
            for y in [-0.052, 0.052] {
                m.limb(PLATE.up(0.65), v(-0.064, y, 0.012), v(-0.064, y, 0.53), 0.058, 0.044)
                    .join(0., BRASS.up(-0.6), Shape::Ring(0.043, 0.009), v(-0.064, y, 0.53))
                    .cut(SHADE, Shape::Cyl(0.033, 0.08, 0.), v(-0.064, y, 0.56));
                m.put(STEEL, block(0.044, 0.021, 0.040, 0.006), v(-0.10, y, 0.048));
            }
            m.turn(BRASS, Shape::Ring(0.045, 0.01), v(0.088, 0., 0.076), roll(FRAC_PI_2));
        }
        ArmSurveyor | WSurveyor => {
            pistol(m, 1.);
            m.limb(PLATE.up(0.3), v(-0.045, 0., 0.62), v(-0.045, 0., 1.24), 0.036, 0.031);
            m.limb(OAK, v(0.03, 0., 0.38), v(0.014, 0., 1.11), 0.039, 0.031);
            m.limb(OAK, v(0.16, 0., -0.11), v(0.24, 0., -0.59), 0.050, 0.096);
            for z in [0.20, 1.10] {
                m.put(BRASS.up(-0.45), block(0.054, 0.014, 0.015, 0.006), v(-0.12, 0., z));
                m.put(BRASS, Shape::Ring(0.033, 0.009), v(-0.188, 0., z));
            }
            m.put(STEEL, Shape::Ring(0.032, 0.009), v(-0.045, 0., 1.23));
        }
        ArmRam | WRam => {
            m.put(ROCK.up(0.55).pat(nicked), orb(0.132), v(-0.05, 0., 0.665));
            blunderbuss(m, 1.);
            m.put(PLATE.up(0.3), Shape::Cone(0.11, 0.153, 0.21), v(-0.05, 0., 0.43))
                .cut(SHADE, Shape::Cyl(0.119, 0.17, 0.), v(-0.05, 0., 0.58));
            for i in 0..4 { m.put(IRON_FACE, Shape::Ring(0.115 + i as f32 * 0.012, 0.014), v(-0.05, 0., 0.30 + i as f32 * 0.11)); }
            for d in [-1., 1.] { m.limb(OAK, v(0.046, 0.104 * d, 0.09), v(0.046, 0.145 * d, 0.64), 0.030, 0.022); }
        }
        ArmCaster | WCaster => {
            m.put(mat(BLUE).of(Stuff::Water).up(0.5).spec(1.7), orb(0.083), v(-0.168, 0., 0.29));
            pistol(m, 1.);
            for d in [-1., 1.] {
                m.limb(BRASS, v(-0.053, 0.043 * d, 0.13), v(-0.176, 0.079 * d, 0.27), 0.026, 0.016)
                    .join_limb(0.01, BRASS, v(-0.176, 0.079 * d, 0.27), v(-0.09, 0.038 * d, 0.57), 0.016, 0.023);
            }
            m.put(STEEL.up(0.5), Shape::Ring(0.087, 0.014), v(-0.168, 0., 0.29));
            m.put(BRASS.up(-0.5), Shape::Ring(0.062, 0.017), v(-0.131, 0., 0.47));
        }
        _ => unreachable!(),
    }
}

/// From the nock at zero to the head, by the length of the wood.
pub const SHAFT: f32 = 0.84;
pub fn arrow(m: &mut Model, f: Figure) {
    m.limb(OAK.thin(), v(0., 0., 0.015), v(0., 0., SHAFT - 0.055), 0.014, 0.017);
    for a in [0., TAU / 3., 2. * TAU / 3.] {
        m.turn(mat(LINEN).of(Stuff::Cloth).thin(), block(0.022, 0.005, 0.076, 0.003), v(0.025 * a.cosine(), 0.025 * a.sine(), 0.097), yaw(a).then(pitch(-0.12)));
    }
    let z = SHAFT - 0.06;
    let at = v(0., 0., z);
    m.put(HIDE, Shape::Cyl(0.023, 0.036, 0.004), v(0., 0., z - 0.046));
    match f {
        Bodkin => { m.put(STEEL.thin(), Shape::Crystal(0.032, 0.106, 0.03, 4.), v(0., 0., z - 0.046)); }
        Blunt => { m.put(OAK, Shape::Cyl(0.055, 0.05, 0.012), at); }
        TowArrow => { m.put(mat(LEATHER).of(Stuff::Cloth), ball(0.043, 0.043, 0.062), at); }
        RattleArrow => { m.put(BRASS, Shape::Cone(0.061, 0.026, 0.05), at).join(0., PLATE, orb(0.029), at); }
        LineArrow => {
            for k in [-1., 1.] { m.limb(STEEL, at + v(0., 0., 0.045), at + v(k * 0.062, 0., -0.072), 0.023, 0.009); }
        }
        WaterArrow | BileArrow | BalmArrow => {
            let wet = match f { WaterArrow => mat(BLUE).of(Stuff::Water), BileArrow => mat(MOSS).of(Stuff::Bile), _ => mat(TEAL).of(Stuff::Balm) };
            m.put(wet.up(0.48).spec(1.7), orb(0.061), at);
            m.put(BRASS, Shape::Ring(0.037, 0.012), at + v(0., 0., -0.043));
        }
        _ => { m.put(STEEL, Shape::Crystal(0.046, 0.086, 0.038, 4.), at - v(0., 0., 0.026)); }
    }
}

/// Where the heavy head is before and after the instant it lands. The wrists stop before the head does.
pub(super) const DROP: [Hold; 7] = [
    hold(v(1.24, 0.30, -0.36), v(0.61, -0.26, 0.73), v(0.4, -0.6, -0.7), -0.4, RIGHT),
    hold(v(1.12, 0.26, -0.16), v(0.23, -0.08, 0.97), v(0.87, -0.3, -0.20), 0.03, RIGHT),
    hold(v(1.11, 0.10, 0.23), v(-0.54, -0.08, 0.84), v(0.83, -0.2, 0.53), 0.2, v(0.4, 0.7, -0.36)),
    hold(v(1.47, -0.34, -0.08), v(0.91, -0.13, 0.26), v(0.25, 0., -0.95), 0.15, v(0.70, 0.45, -0.6)),
    hold(v(1.43, -0.32, -0.31), v(0.96, -0.13, -0.20), v(-0.2, 0., -1.), 0.12, v(0.67, 0.41, -0.79)),
    hold(v(1.32, -0.16, -0.37), v(0.94, -0.03, -0.03), v(-0.1, -0.5, -0.85), 0., RIGHT),
    hold(v(1.25, 0.24, -0.42), v(0.77, -0.17, 0.46), v(0.3, -0.65, -0.65), -0.3, RIGHT),
];

/// The same drop with its landing brought in from the right, on to whoever one looks at.
pub(super) const FELL: [Hold; 7] = [
    DROP[0], DROP[1], DROP[2],
    hold(v(1.47, -0.34, -0.08), v(0.91, -0.31, 0.26), v(0.25, 0., -0.95), 0.15, v(0.70, 0.45, -0.6)),
    hold(v(1.43, -0.32, -0.31), v(0.96, -0.31, -0.20), v(-0.2, 0., -1.), 0.12, v(0.67, 0.41, -0.79)),
    DROP[5], DROP[6],
];

// Drive the narrow side of the pick into the target with the haft held upright.
const SPIKE: [Hold; 7] = [
    DROP[0], DROP[1],
    hold(v(1.02, 0.15, -0.37), v(0.14, 0.10, 0.98), v(0.96, -0.24, -0.11), 0.15, RIGHT),
    hold(v(1.55, 0.02, -0.38), v(0.09, -0.12, 0.99), v(0.98, -0.14, -0.10), 0.18, RIGHT),
    hold(v(1.48, 0.03, -0.42), v(0.14, -0.10, 0.98), v(0.98, -0.12, -0.14), 0.18, RIGHT),
    DROP[5], DROP[0],
];

// Each heavy weapon has its own ready pose, with room between its head and the sightline.
const GREATSWORD_READY: Hold = hold(v(1.34, 0.12, -0.36), v(0.76, 0.14, 0.63), v(-0.23, 0.95, 0.), -1.32, RIGHT);
const LONG_READY: Hold = hold(v(1.28, 0.14, -0.26), v(0.66, 0.52, 0.48), v(0.42, 0.12, -0.90), -0.54, RIGHT);

pub(super) fn held(f: Figure, act: Act, t: f32) -> Hold {
    let act = sided(f, act);
    let long = matches!(f, ArmMaul | ArmGreatsword);
    let ready = if f == ArmGreatsword { GREATSWORD_READY } else { LONG_READY };
    if long && act == Act::Carry { return guarding(ready, t, true); }
    if long && act == Act::Dive {
        // Haul the head round at waist height. The grip and both elbows travel with the turn.
        let k = smooth(0., 0.24, t) * (1. - smooth(0.73, 1., t));
        let home = ready;
        let a = turn_angle(t);
        let (s, c) = a.sine_cosine();
        let lift = if f == ArmMaul { -0.41 } else { -0.26 };
        let hand = v(1.12 + 0.38*c, -0.28 + 0.72*s, lift + 0.09*c);
        return hold(home.at.lerp(hand, k), home.dir.lerp(v(c, s, 0.10), k),
            home.edge.lerp(v(0., 0., -1.), k), lerp(home.round, 0.42, k),
            home.elbow.lerp(v(0.56, 0.22 + 0.54*s, -0.78), k));
    }
    let heavy = act == Act::Open;
    let keys = match (f, heavy) {
        (ArmGreatsword, true) => &SWORD,
        (ArmPick, false) if act == Act::Attack => &SPIKE,
        (ArmMaul | ArmPick, true) | (ArmPick, false) => &DROP,
        (ArmMaul | ArmFlail, _) | (ArmBill | ArmStaff, true) => &AXE,
        (ArmKnife, true) => &SWORD,
        (ArmGreatsword | ArmKnife, false) => &THRUST,
        _ => &SPEAR,
    };
    let mut h = match act {
        Act::Charge if long && t < BLOW_LANDS => {
            // Both blows leave the same draw. The heavier stroke then takes its own path.
            let draw = DRAWN * BLOW_LANDS;
            let from = swing(keys, Act::Attack, t.smaller(draw));
            let to = charged(f, act, t);
            let k = smooth(draw, BLOW_LANDS, t);
            hold(from.at.lerp(to.at, k), from.dir.lerp(to.dir, k), from.edge.lerp(to.edge, k),
                lerp(from.round, to.round, k), from.elbow.lerp(to.elbow, k))
        }
        Act::Charge | Act::Reap | Act::Fell => charged(f, act, t),
        Act::Open => swing(keys, Act::Attack, t),
        Act::Cast if f == ArmStaff => swing(&SPEAR, Act::Attack, t),
        _ => swing(keys, act, t),
    };
    if f == ArmKnife && act == Act::Attack {
        // The short blade has less length to lead the hand back towards the aim.
        h.at.1 -= 0.22 * smooth(0.29, 0.43, t) * (1. - smooth(0.5, 0.79, t));
    }
    if long {
        // With the face of the hammer low in the stone, both hands stay round the haft.
        if act == Act::Kneel { return DROP[4]; }
        if matches!(act, Act::Idle | Act::Walk) { return ready; }
        let k = if act == Act::Rise { 1. - smooth(0.40, 1., t) }
            else { smooth(0., 0.22, t) * (1. - smooth(0.81, 1., t)) };
        let r = ready;
        h = hold(r.at.lerp(h.at, k), r.dir.lerp(h.dir, k), r.edge.lerp(h.edge, k),
            lerp(r.round, h.round, k), r.elbow.lerp(h.elbow, k));
    }
    h
}
/// Keep the seam of the wrist aimed back along the forearm, with a limited roll around the handle.
fn wrist_roll(grip: R, at: V, elbow: V, radius: f32, side: f32, home: f32) -> f32 {
    let toward = grip.back(elbow - at);
    let seam = yaw(home).go(v(-0.105, (radius + 0.042) * side, 0.));
    let cross = seam.0 * toward.1 - seam.1 * toward.0;
    let length = seam.len() * toward.0.hypotenuse(toward.1);
    home + 0.72 * cross / length.larger(0.012)
}

pub(super) fn blow(m: &mut Model, f: Figure, act: Act, t: f32, mut h: Hold) {
    let long = matches!(f, ArmMaul | ArmGreatsword);
    let width = if f == ArmMaul { 0.045 } else { 0.034 };
    let g = aim(h.dir, h.edge);
    if long {
        let lead = h.at + g.2 * long_grips(f)[1];
        h.round = wrist_roll(g, lead, h.elbow, width, 1., h.round);
        m.on(Zone::Held).within(h.at, g, |m| steel(m, f, act, t));
        grasp(m, lead, g.then(yaw(h.round)), h.elbow, 1., width, false);
        let (at, turn) = long_support(f, h.at, g, -1.);
        let elbow = v(0.44, -0.82, -0.93) + (at - DROP[0].at) * 0.28;
        let roll = wrist_roll(turn, at, elbow, width, -1., 0.);
        support_grip(m, at, turn.then(yaw(roll)), width, elbow);
    } else {
        wield(m, &h, 1., width, false, |m| steel(m, f, act, t));
    }
}

#[cfg(test)]
mod tests {
    use crate::same::Alike;
    use super::*;
    use crate::{plan, pose};

    #[test]
    fn the_second_glove_stays_on_the_long_handle() {
        for f in [ArmGreatsword, ArmMaul] { for (act, t) in [(Act::Idle, 0.), (Act::Attack, 3. / 7.), (Act::Open, 3. / 7.), (Act::Carry, 1.)] {
            let (at, turn) = super::super::grip(f, act, t);
            let behind = at + turn.2 * long_grips(f)[0];
            let mut parts = vec![];
            pose(f, act, t, &mut parts);
            let grains = plan(f).slots.iter().filter(|s| s.zone == Zone::ArmL && (parts[s.part as usize].put(s.at) - behind).len() < 0.13).count();
            assert!(grains >= 8, "{f:?} {act:?} has {grains} grains at the second grip");
        } }
    }

    #[test]
    fn the_string_leaves_the_fingers_and_the_hand_returns() {
        let f = ArmBow;
        let mut drawn = vec![];
        let mut letting = vec![];
        let mut ready = vec![];
        pose(f, Act::Idle, 0., &mut ready);
        for draw in [0.35, 1.] {
            pose(f, Act::Cast, draw, &mut drawn);
            bow_release(draw, 0., &mut letting);
            assert_eq!(drawn, letting);
            bow_release(draw, 0.19, &mut letting);
            let across = |parts: &[crate::Part]| {
                plan(f).slots.iter().filter(|s| s.zone == Zone::ArmR)
                    .map(|s| parts[s.part as usize].put(s.at).1).sum::<f32>()
            };
            assert!(across(&letting) > across(&drawn), "the draw hand clears the string");
            let string = |parts: &[crate::Part]| {
                plan(f).slots.iter().filter(|s| s.zone == Zone::Held && s.stuff == Stuff::Cloth)
                    .map(|s| parts[s.part as usize].put(s.at).0).sum::<f32>()
            };
            assert!(string(&letting) > string(&drawn), "the centre of the string goes forward");
            bow_release(draw, 1., &mut letting);
            assert_eq!(ready, letting);
        }
    }

    #[test]
    fn the_string_follows_the_nock_and_the_bulbs_carry_their_fill() {
        let mut parts = vec![];
        let mut prev = f32::MAX;
        for t in [0., 0.25, 0.5, 0.75, 1.] {
            let (at, turn) = nocked(Act::Cast, t);
            pose(ArmBow, Act::Cast, t, &mut parts);
            let gap = plan(ArmBow).slots.iter().filter(|s| s.zone == Zone::Held && s.stuff == Stuff::Cloth)
                .map(|s| (parts[s.part as usize].put(s.at) - at).len()).fold(f32::MAX, Alike::smaller);
            assert!(at.0 < prev && turn.2.0 > 0.9 && gap < 0.06, "{t}: {at:?} {gap}");
            prev = at.0;
        }
        for (f, s) in [(WaterArrow, Stuff::Water), (BileArrow, Stuff::Bile), (BalmArrow, Stuff::Balm)] {
            assert!(plan(f).slots.iter().any(|k| k.stuff == s), "{f:?}");
        }
    }
}

/// All offsets are from the same grip as the tool, whether planted or carried.
pub fn fitting(m: &mut Model, f: Figure, act: Act) {
    match f {
        Clapper => {
            for y in [-0.12, 0.12] {
                m.limb(IRON_FACE, v(0., y, 0.91), v(0., y, 1.055), 0.026, 0.023);
            }
            m.limb(STEEL, v(0., -0.12, 1.055), v(0., 0.12, 1.055), 0.02, 0.02);
            m.put(STEEL.up(1.), orb(0.083), v(0., 0., 1.055));
        }
        IronShoe => {
            m.put(IRON_FACE, block(0.19, 0.15, 0.026, 0.013), v(0.19, 0., 0.734));
            m.turn(STEEL, block(0.068, 0.15, 0.016, 0.004), v(0.415, 0., 0.758), pitch(-0.3));
        }
        Shears => {
            m.turn(STEEL.up(1.), Shape::Cyl(0.054, 0.07, 0.008), v(0., 0., 0.18), roll(FRAC_PI_2));
            let jaw = pitch(if act == Act::Open { -0.65 } else { -0.07 });
            m.within(v(0., -0.047, 0.18), jaw, |m| {
                m.put(IRON_FACE, block(0.035, 0.013, 0.215, 0.007), v(0., 0., 0.215))
                    .cut(STEEL, ball(0.12, 0.1, 0.36), v(0.14, 0., 0.24));
                m.turn(STEEL, Shape::Ring(0.086, 0.014), v(-0.064, 0., -0.073), roll(FRAC_PI_2));
            });
        }
        Rail => {
            for y in [-0.06, 0.06] { m.limb(IRON_FACE, v(-0.08, y, -0.29), v(-0.08, y, 0.58), 0.017, 0.017); }
            let z = if act == Act::Open { -0.23 } else { 0.53 };
            m.put(STEEL.up(0.6).pat(nicked), block(0.079, 0.10, 0.062, 0.035), v(-0.081, 0., z));
            m.put(IRON_FACE, block(0.09, 0.11, 0.012, 0.008), v(-0.081, 0., z));
        }
        HollowShoe => {
            crook(m);
            m.put(BRASS, Shape::Cone(0.087, 0.05, 0.12), v(0., 0., -0.61))
                .cut(SHADE, Shape::Cyl(0.065, 0.065, 0.01), v(0., 0., -0.73));
            m.put(BRASS, Shape::Ring(0.064, 0.016), v(0., 0., 0.66));
        }
        CrystalSight => {
            m.turn(STEEL, Shape::Ring(0.098, 0.016), v(-0.105, 0., 0.71), roll(FRAC_PI_2));
            m.put(mat(GEM).up(1.1).spec(2.), Shape::Crystal(0.069, 0.097, 0.085, 6.), v(-0.105, 0., 0.71));
        }
        BellFoot => {
            m.put(IRON_FACE, Shape::Cone(0.143, 0.052, 0.114), v(0., 0., -0.60));
            m.put(STEEL, Shape::Ring(0.14, 0.016), v(0., 0., -0.714));
            for z in [0.55, 0.63] { m.put(STEEL, Shape::Ring(0.058, 0.022), v(0., 0., z)); }
        }
        EmptyCup | CoalCup => {
            m.put(IRON_FACE, Shape::Cone(0.062, 0.125, 0.09), v(0.125, 0., 0.72));
            if f == CoalCup { m.put(mat(FIRE).of(Stuff::Ember).up(0.8).glow(0.75), orb(0.091), v(0.125, 0., 0.82)); }
            for y in [-0.10, 0.10] { m.limb(IRON_FACE, v(0.125, y, 0.8), v(0.125, y, 1.12), 0.031, 0.01); }
        }
        RuleBrace => {
            for i in 0..10 { m.put(BRASS, block(0.047, 0.047, 0.009, 0.004), v(0., 0., 0.18 + i as f32 * 0.055)); }
            for d in [-1., 1.] { m.limb(OAK, v(0., 0., -0.28), v(d * 0.31, 0., -0.70), 0.047, 0.032); }
        }
        _ => unreachable!(),
    }
}
