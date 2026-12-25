//! A crate, until it is not: boards over something soft, a lid full of teeth, and four legs that fold up inside. Shut, it is
//! drawn as `props` draws a crate, but it breathes, and now and then it looks out.

use crate::same::Same;
use crate::same::Alike;
use crate::foes::BONES;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Stuff, Zone};
use std::f32::consts::{PI, TAU};

/// Half a crate.
const HALF: f32 = 0.36;
/// How high the lower box is, and how far its floor is off the ground when it stands.
const RIM: f32 = 0.50;
const STANDS: f32 = 0.26;
const MEAT: Mat = mt(RED, -0.6).of(Stuff::Flesh).spec(0.8);
const LEG: Mat = mt(LEATHER, -0.4).of(Stuff::Flesh);
const BATTEN: Mat = mt(WOOD, 0.7);
fn boards(p: V) -> f32 { let k = (p.2 * 7. + 0.4).floor(); if (p.2 * 7. + 0.4).fract() < 0.16 { -1.6 } else { hash2(k as i32, (p.0 * 2.5 + p.1 * 2.5).floor() as i32, 5) * 1.2 - 0.9 } }
fn planks(p: V) -> f32 { if p.2 > 0.06 { if (p.0 * 5.5 + 0.5).rem_euclid(1.) < 0.17 { -1.7 } else { -0.1 } } else { boards(p) } }

/// How far off the ground it is, how far its jaws are open, how far it leans forward, and how far out the tongue is.
fn holds_itself(act: Act, t: f32) -> (f32, f32, f32, f32) {
    let s = (t * TAU).sine();
    match act {
        // A breath, and once in a while a look about.
        Act::Sleep => (0., 0.025 + 0.02 * s + 0.17 * track(&[0., 0., 0., 0., 0., 0.4, 1., 1., 0.3, 0., 0.], t), 0., 0.),
        Act::Rise => (track(&[0., 0.02, 0.6, 1.1, 1.], t), track(&[0.1, 0.9, 0.8, 0.4, 0.35], t), track(&[0., -0.1, 0.1, 0.], t), 0.),
        Act::Walk => (1. + 0.12 * (t * TAU * 2.).sine().abs(), 0.32 + 0.16 * s.abs(), 0.10, 0.15),
        // It sits back with its mouth wide, and shuts it on whoever is there.
        Act::Attack => (track(&[1., 0.75, 0.6, 1.3, 1.05, 1.], t), track(&[0.35, 0.95, 1.25, 0.06, 0.05, 0.35], t), track(&[0., -0.28, -0.42, 0.42, 0.2, 0.], t), track(&[0.1, 0.4, 0.9, 0., 0., 0.1], t)),
        Act::Stagger => (0.8, 0.6 + 0.2 * s, -0.2 + 0.1 * s, 0.5),
        // Down with its face in what it is eating.
        Act::Kneel => (0.45, 0.45 + 0.4 * (t * TAU * 3.).sine().abs(), 0.34, 0.),
        Act::Dead => (1. - t.smaller(1.), 0.35 + 0.8 * t, 0., 0.6 * t),
        _ => (1., 0.36 + 0.05 * s, 0., 0.1),
    }
}

pub fn build(m: &mut Model, act: Act, t: f32) {
    let (up, open, lean, tongue) = holds_itself(act, t);
    let (s, c) = (t * TAU).sine_cosine();
    let go = if act == Act::Walk { 1. } else { 0. };
    let lunge = if act == Act::Attack { track(&[0., -0.05, -0.10, 0.26, 0.12, 0.], t) } else { 0. };
    let floor = v(lunge, 0., STANDS * up);
    let turn = pitch(lean * 0.6).then(roll(0.07 * s * go));
    // Two pairs of legs, out at the corners; shut, they are folded into the box.
    for (z, y) in [(Zone::LegL, -1.), (Zone::LegR, 1.)] {
        m.on(z);
        for (x, k) in [(0.23, y), (-0.23, -y)] {
            let out = up.clamp(0., 1.);
            let hip = floor + turn.go(v(x, 0.22 * y, 0.10));
            let step = v(0.12 * c * k * go, 0., 0.08 * (s * k).larger(0.) * go);
            let foot = v(x * (0.7 + 0.5 * out) + lunge, y * (0.18 + 0.17 * out), 0.05 + 0.06 * (1. - out)) + step;
            let knee = hip.lerp(foot, 0.5) + v(0.05 * x.signum(), 0.10 * y, 0.05) * out;
            m.limb(LEG, hip, knee, 0.065, 0.055).join_limb(0.02, LEG.up(0.4), knee, foot, 0.055, 0.045);
            m.put(BONES.up(-0.6), Shape::Limb(0.07, 0.03, 0.012), foot + v(0.02, 0., -0.01));
        }
    }
    m.within(floor, turn, |m| {
        // What it is, inside.
        m.on(Zone::Torso).put(MEAT, ball(0.29, 0.29, 0.20), v(-0.02, 0., 0.24));
        m.on(Zone::Heart).put(MEAT.up(1.4), orb(0.10), v(-0.02, 0., 0.24)).on(Zone::Torso);
        // And what it goes about in.
        {
            let mid = v(0., 0., RIM * 0.5 + 0.005);
            m.put(mat(WOOD).pat(boards), block(HALF, HALF, RIM * 0.5, 0.01), mid).cut(MEAT.up(-1.4), block(HALF - 0.05, HALF - 0.05, RIM * 0.5, 0.01), mid + v(0., 0., 0.06));
            for (a, b) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] { m.put(mt(WOOD, 0.6), block(0.055, 0.055, RIM * 0.5, 0.015), v(0.35 * a, 0.35 * b, RIM * 0.5 + 0.004)); }
            for k in [-1., 1.] { m.put(BATTEN, block(0.38, 0.045, 0.055, 0.015), v(0., 0.36 * k, 0.06)).join(0., BATTEN, block(0.045, 0.38, 0.055, 0.015), v(0.36 * k, 0., 0.06)); }
            m.limb(mt(WOOD, 0.5), v(-0.30, 0.38, 0.12), v(0.22, 0.38, 0.46), 0.045, 0.045);
        }
        for y in [-0.27, -0.16, -0.05, 0.06, 0.17, 0.28] { m.limb(BONES, v(0.31, y, RIM - 0.03), v(0.33, y, RIM + 0.05), 0.026, 0.008); }
        // The tongue lies in the bottom of it, and comes out over the edge.
        let tip = v(0.16 + 0.42 * tongue, 0.05 * s, RIM - 0.10 + 0.10 * (tongue * PI).sine());
        m.limb(mt(RED, 0.5).of(Stuff::Flesh).spec(1.), v(-0.10, 0., RIM - 0.16), tip, 0.07, 0.05);
        // The lid hangs at the back. All that sees and bites is on it.
        m.on(Zone::Head).within(v(-HALF, 0., RIM), pitch(-open), |m| {
            m.put(mat(WOOD).pat(planks), block(HALF, HALF, 0.115, 0.01), v(HALF, 0., 0.115));
            for (a, b) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] { m.put(mt(WOOD, 0.6), block(0.055, 0.055, 0.11, 0.015), v(HALF + 0.35 * a, 0.35 * b, 0.112)); }
            for k in [-1., 1.] { m.put(BATTEN, block(0.38, 0.045, 0.055, 0.015), v(HALF, 0.36 * k, 0.18)).join(0., BATTEN, block(0.045, 0.38, 0.055, 0.015), v(HALF + 0.36 * k, 0., 0.18)); }
            m.put(MEAT.up(-0.6), ball(0.28, 0.28, 0.07), v(HALF, 0., 0.0));
            for y in [-0.22, -0.11, 0., 0.11, 0.22] { m.limb(BONES, v(HALF + 0.32, y, 0.03), v(HALF + 0.31, y, -0.07), 0.03, 0.008); }
            for y in [-0.14, 0.13] { m.put(mt(GOLD, 0.6).glow(0.9).of(Stuff::Flesh), orb(0.055), v(HALF + 0.20, y, -0.03)).dot(v(HALF + 0.255, y, -0.035), v(1., 0., -0.2), 0x15121b, 0.).wide(2); }
        });
    });
}

#[cfg(test)]
mod tests {
    use crate::same::Alike;
    use crate::*;

    /// Shut, it takes up the room of a crate and shows nothing but boards from the side.
    #[test]
    fn shut_it_is_a_crate_and_open_it_is_not() {
        let reach = |f: Figure, act: Act| { let mut p = vec![]; pose(f, act, 0.1, &mut p); plan(f).slots.iter().map(|s| p[s.part as usize].put(s.at)).fold((0f32, 0f32), |a, q| (a.0.larger(q.0.abs().larger(q.1.abs())), a.1.larger(q.2))) };
        let (c, m, up) = (reach(Figure::Crate, Act::Idle), reach(Figure::Mimic, Act::Sleep), reach(Figure::Mimic, Act::Idle));
        assert!((c.0 - m.0).abs() < 0.05 && (c.1 - m.1).abs() < 0.07, "{c:?} {m:?}");
        assert!(up.1 > c.1 + 0.2, "{up:?}");
        let part = |s: Stuff| { let p = plan(Figure::Mimic); p.slots.iter().filter(|k| k.stuff == s).count() as f32 / p.slots.len() as f32 };
        println!("{} grains, wood {}, flesh {}", plan(Figure::Mimic).slots.len(), part(Stuff::Wood), part(Stuff::Flesh));
        assert!(part(Stuff::Wood) > 0.5 && part(Stuff::Flesh) > 0.12);
    }
}
