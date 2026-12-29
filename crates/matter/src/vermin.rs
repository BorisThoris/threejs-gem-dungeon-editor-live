//! Small lives: rats, toads, and everything that flies. Flyers are posed about a quarter unit off the ground; the
//! game adds the rest of their height.

use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::rig::FWD;
use crate::sdf::*;
use crate::{Act, Zone};
use std::f32::consts::TAU;

pub fn rat(m: &mut Model, act: Act, t: f32) {
    let w = if act == Act::Walk { 1. } else { 0. };
    let (s, c) = (t * TAU).sine_cosine();
    let (fur, pink) = (mt(DRAB, -0.7), mt(SKIN, -0.6));
    m.turn(fur, ball(0.20, 0.12, 0.12), v(-0.04, 0., 0.14 + 0.02 * s.abs() * w), pitch(0.12 * c * w)).join(0.05, fur, ball(0.10, 0.08, 0.08), v(0.16, 0., 0.15)).join_limb(0.03, fur, v(0.20, 0., 0.14), v(0.30, 0., 0.11), 0.05, 0.025);
    for y in [-1., 1.] { m.put(pink, orb(0.042), v(0.13, 0.075 * y, 0.23)).dot(v(0.23, 0.05 * y, 0.17), v(0.5, y, 0.6), 0xe07148, 0.9); }
    for (x, y, k) in [(0.10, -1., 1.), (0.10, 1., -1.), (-0.14, -1., -1.), (-0.14, 1., 1.)] { m.limb(pink, v(x, 0.08 * y, 0.09), v(x + 0.09 * c * k * w + 0.03, 0.10 * y, 0.03 + 0.04 * (s * k).larger(0.) * w), 0.035, 0.03); }
    let bend = v(-0.38, 0.06 * s, 0.09);
    m.limb(pink.thin(), v(-0.22, 0., 0.13), bend, 0.028, 0.02).join_limb(0.01, pink.thin(), bend, v(-0.52, -0.05 * s, 0.13), 0.02, 0.012);
}

/// A woodlouse the size of a cat: plates over plates, and under the last of them whatever it has eaten.
pub fn louse(m: &mut Model, act: Act, t: f32) {
    let w = if act == Act::Walk { 1. } else { 0. };
    let shell = |k: f32| mt(STONE, k).spec(1.3).of(crate::Stuff::Bone);
    m.put(shell(-0.6), ball(0.24, 0.15, 0.10), v(-0.02, 0., 0.10));
    for i in 0..5 { let u = i as f32 - 2.; m.join(0.01, shell(if i % 2 == 0 { 0.5 } else { -0.1 }), ball(0.075, 0.17 - 0.022 * u.abs(), 0.115 - 0.014 * u.abs()), v(-0.02 + 0.095 * u, 0., 0.115)); }
    m.join(0.02, shell(0.2), ball(0.07, 0.09, 0.06), v(0.24, 0., 0.10));
    // And what it has made of that, behind the last plate.
    m.put(mt(VIOLET, 0.8).spec(1.).of(crate::Stuff::Venom), orb(0.075), v(-0.30, 0., 0.10));
    // Seams that what is inside shows through.
    for i in 0..4 { m.dot(v(-0.165 + 0.095 * i as f32, 0., 0.225), v(0., 0., 1.), 0x9a4ed0, 0.45); }
    for y in [-1., 1.] {
        m.limb(mt(DRAB, 0.6).thin(), v(0.27, 0.04 * y, 0.12), v(0.40, 0.11 * y, 0.15 + 0.02 * (t * TAU).sine()), 0.02, 0.012);
        for i in 0..4 { let s = (t * TAU + i as f32 * 1.6 + y).sine() * w; let x = -0.16 + 0.11 * i as f32; m.limb(mt(DRAB, 0.2).thin(), v(x, 0.12 * y, 0.08), v(x + 0.04 * s, 0.22 * y, 0.02), 0.022, 0.018); }
    }
}

/// White, long and low, and never quite straight.
pub fn stoat(m: &mut Model, act: Act, t: f32) {
    let w = if act == Act::Walk { 1. } else { 0. };
    let (s, c) = (t * TAU).sine_cosine();
    let (fur, dark) = (mt(LINEN, 0.6).of(crate::Stuff::Flesh), mt(DRAB, -1.2).of(crate::Stuff::Flesh));
    let arch = 0.07 * c * w;
    m.put(fur, ball(0.17, 0.10, 0.11), v(-0.20, 0., 0.20 - arch)).join_limb(0.05, fur, v(-0.18, 0., 0.20 - arch), v(0.14, 0., 0.21 + arch), 0.10, 0.09);
    m.join_limb(0.04, fur, v(0.14, 0., 0.21 + arch), v(0.32, 0.02 * s, 0.32), 0.075, 0.06).join(0.03, fur, ball(0.10, 0.065, 0.06), v(0.38, 0.02 * s, 0.33)).join_limb(0.02, mt(SKIN, -0.4), v(0.42, 0.02 * s, 0.32), v(0.49, 0.02 * s, 0.305), 0.035, 0.018);
    for y in [-1., 1.] { m.join(0.01, fur, orb(0.032), v(0.33, 0.05 * y + 0.02 * s, 0.39)); m.dot(v(0.43, 0.04 * y + 0.02 * s, 0.35), v(0.6, y, 0.4), 0xe8402c, 0.9); }
    for (x, y, k) in [(0.14, -1., 1.), (0.14, 1., 0.7), (-0.20, -1., -1.), (-0.20, 1., -0.7)] { m.limb(fur.up(-0.8), v(x, 0.07 * y, 0.15), v(x + 0.10 * c * k * w + 0.02, 0.08 * y, 0.03 + 0.04 * (s * k).larger(0.) * w), 0.04, 0.03); }
    let bend = v(-0.46, 0.05 * s, 0.17);
    m.limb(fur, v(-0.32, 0., 0.20 - arch), bend, 0.04, 0.035).join_limb(0.01, dark, bend, v(-0.62, -0.04 * s, 0.22), 0.04, 0.02);
}

pub fn toad(m: &mut Model, act: Act, t: f32) {
    let skin = mt(MOSS, 0.).pat(|p| if hash2((p.0 * 14.).floor() as i32, (p.1 * 14.).floor() as i32, 3) > 0.8 { -1. } else { 0. });
    let puff = 0.06 * sway(t);
    // In the water it is two eyes and a brow.
    m.within(v(0., 0., if act == Act::Under { -0.21 + 0.02 * sway(t) } else { 0. }), R::ID, |m| {
        m.put(skin, ball(0.22, 0.22 + puff * 0.5, 0.15 + puff * 0.4), v(-0.02, 0., 0.14)).join(0.05, skin, ball(0.14, 0.17, 0.09), v(0.14, 0., 0.17));
        m.put(mt(BONE, -0.4), ball(0.12 + puff, 0.14 + puff, 0.08 + puff), v(0.15, 0., 0.08));
        for y in [-1., 1.] {
            m.put(mt(MOSS, 0.8), orb(0.065), v(0.13, 0.11 * y, 0.27)).dot(v(0.19, 0.12 * y, 0.28), v(1., 0.3 * y, 0.4), 0xf5cf66, 0.7);
            m.put(skin, ball(0.13, 0.08, 0.09), v(-0.10, 0.20 * y, 0.08)).join(0.02, mt(MOSS, 0.5), ball(0.07, 0.05, 0.03), v(0.18, 0.17 * y, 0.03));
        }
    });
}

/// One wing from the shoulder: feathers or ribs trailing from an arm. `up` is the angle of the beat.
pub fn wing(m: &mut Model, mats: [Mat; 2], y: f32, len: f32, up: f32, sweep: f32, blades: usize) {
    let el = v(0.10 * len - sweep * 0.3, y * len * 0.46 * up.cosine().larger(0.35), len * 0.46 * up.sine() + 0.02);
    let tip = el + v(-0.18 * len - sweep, y * len * 0.54 * (up * 1.4).cosine().larger(0.25), len * 0.54 * (up * 1.4 - 0.25).sine());
    for k in 0..blades {
        let u = k as f32 / (blades - 1) as f32;
        let a = V::default().lerp(el, u.smaller(0.5) * 2.).lerp(tip, (u - 0.5).larger(0.) * 2.);
        let b = a + v(-0.40 * len * (1. - 0.45 * u), y * 0.10 * len * u, -0.07 * len);
        if k == 0 { m.limb(mats[1], a, b, 0.055, 0.022); } else { m.join_limb(0.02, mats[1].up(if k % 2 == 0 { 0. } else { 0.5 }), a, b, 0.055, 0.022); }
    }
    m.limb(mats[0], V::default(), el, 0.07, 0.05).join_limb(0.02, mats[0], el, tip, 0.05, 0.02);
}

pub fn harrier(m: &mut Model, act: Act, t: f32) {
    let feather = mt(VIOLET, -0.8);
    let mats = [mt(DRAB, -0.4).thin(), feather.thin()];
    // Wing beat, sweep, nose down, height.
    let walking = act == Act::Walk;
    let (up, sweep, nose, z, over) = match act {
        Act::Dive => (0.92 + 0.08 * (t * TAU).cosine(), 0.45, 0.75, 0.38, 0.),
        Act::Down => (0.06 - 0.19 * (t * TAU).cosine(), 0.10, 0.1, 0.17, 0.),
        Act::Walk => (0.06 - 0.19 * (t * TAU).cosine(), 0.1, 0.12, 0.25, 0.13 * (t * TAU).sine()),
        Act::Dead => (track(&[0.7, 0.2, -0.05, -0.1], t), 0.15, track(&[-0.3, 0.3, 0.2, 0.1], t), track(&[0.4, 0.22, 0.13, 0.11], t), 0.75 * smooth(0., 0.75, t)),
        _ => (0.10 + 0.65 * (t * TAU).cosine(), 0.05 - 0.05 * (t * TAU).sine(), 0.05, 0.27 + 0.05 * (t * TAU).sine(), 0.),
    };
    m.within(v(0., 0., z), pitch(nose).then(roll(over)), |m| {
        for k in [-1., 0., 1.] { m.limb(feather.thin(), v(-0.24, 0.04 * k, 0.), v(-0.56, 0.12 * k, -0.02), 0.06, 0.03); }
        for y in [-1., 1.] { m.on(if y < 0. { Zone::ArmL } else { Zone::ArmR }).within(v(0.06, 0.10 * y, 0.05), R::ID, |m| wing(m, mats, y, 0.95, up, sweep, 7)); }
        m.on(Zone::Torso);
        m.put(feather.up(0.3), ball(0.27, 0.14, 0.13), v(-0.04, 0., 0.)).join_limb(0.06, mt(DRAB, 0.), v(0.12, 0., 0.05), v(0.30, 0., 0.10), 0.09, 0.06);
        m.put(mt(LINEN, -0.6), Shape::Ring(0.09, 0.045), v(0.18, 0., 0.05));
        // What it is full of hangs under the root of its tail.
        m.put(mt(MOSS, 1.2).spec(1.).of(crate::Stuff::Bile), orb(0.09), v(-0.30, 0., -0.09));
        m.on(Zone::Head).put(mt(RED, -0.5), orb(0.095), v(0.34, 0., 0.12)).join_limb(0.02, mt(BONE, 0.), v(0.40, 0., 0.11), v(0.55, 0., 0.03), 0.045, 0.012);
        for y in [-1., 1.] { m.dot(v(0.39, 0.07 * y, 0.15), v(0.4, y, 0.5), 0xffe38a, 1.); }
        let reach = if act == Act::Dive { 0.27 } else { 0.10 };
        for (i, y) in [-1., 1.].into_iter().enumerate() {
            let p = if walking { crate::rig::stride(t + i as f32 * 0.5, 0.10, 0.08) } else { V::default() };
            m.on(if y < 0. { Zone::LegL } else { Zone::LegR }).limb(mt(GOLD, -0.8).thin(), v(0.02, 0.07 * y, -0.10), v(reach, 0.08 * y, -0.22) + p, 0.03, 0.02);
        }
    });
}

pub fn bat(m: &mut Model, act: Act, t: f32) {
    let (skin, fur) = (mt(VIOLET, -0.8).thin(), mt(DRAB, -1.));
    let (up, wide) = match act { Act::Idle => (-0.9, 0.30), Act::Stir => (-0.25 + 0.45 * (t * TAU).cosine(), 0.36), _ => (0.15 + 0.75 * (t * TAU).cosine(), 0.52) };
    m.within(v(0., 0., if act == Act::Fly { 0.25 + 0.04 * (t * TAU).cosine() } else { 0.22 }), R::ID, |m| {
        for y in [-1., 1.] { wing(m, [skin, skin], y, wide, up, 0., 4); }
        m.put(fur, ball(0.09, 0.08, 0.11), V::default()).join(0.03, fur, orb(0.075), v(0.06, 0., 0.10));
        for y in [-1., 1.] { m.join_limb(0.01, fur, v(0.05, 0.05 * y, 0.14), v(0.04, 0.09 * y, 0.24), 0.035, 0.01); m.dot(v(0.13, 0.035 * y, 0.11), FWD, 0xe07148, 0.9); }
    });
}

pub fn moth(m: &mut Model, t: f32) {
    let up = 0.15 + 0.65 * (t * TAU).cosine();
    let pale = mat(BONE).glow(0.45).thin();
    m.within(v(0., 0., 0.30), R::ID, |m| {
        for y in [-1., 1.] {
            m.turn(pale, ball(0.12, 0.14, 0.02), v(0.04, 0.14 * y * up.cosine(), 0.14 * up.sine()), roll(-up * y)).join_turn(0.02, pale.up(-0.8), ball(0.08, 0.10, 0.02), v(-0.09, 0.10 * y * up.cosine(), 0.10 * up.sine()), roll(-up * y));
        }
        m.put(mt(LEATHER, 0.), ball(0.12, 0.04, 0.045), v(0., 0., 0.02));
    });
}

pub fn wisp(m: &mut Model, t: f32) {
    // A small bright drop with one wagging tail and two motes going round it.
    let c = v(0., 0., 0.50 + 0.04 * (t * TAU).sine());
    let g = mat(GEM).glow(1.).flat(0.4);
    let lean = 0.10 * (t * TAU).cosine();
    m.put(g.up(-0.6), orb(0.17), c).join_limb(0.05, g.up(-0.9), c + v(0., 0., 0.10), c + v(lean, 0., 0.30), 0.10, 0.04).join_limb(0.02, g.up(-1.4), c + v(lean, 0., 0.30), c + v(-lean, 0., 0.44), 0.04, 0.02);
    m.put(g.up(2.), orb(0.09), c + v(0., 0.13, 0.03));
    for k in [0., 0.5] { let a = (t + k) * TAU; m.put(g.up(-0.3), orb(0.038), c + v(a.cosine() * 0.30, a.sine() * 0.30, 0.05 * a.sine())); }
}
