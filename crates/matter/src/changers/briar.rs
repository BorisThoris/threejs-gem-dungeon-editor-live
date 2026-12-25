//! A knot of old wood that has never let go of the floor: a stump twisted out of three stems, with a red bud alight in the
//! split of it, something like a head on a crooked neck, and two long stems of thorns that are never quite still.

use crate::same::Same;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Stuff, Zone};
use std::f32::consts::TAU;

/// Grey-brown, and furrowed along the grain.
const BARK: Mat = mt(WOOD, -1.3).of(Stuff::Wood).pat(|p| { let a = p.1.arctangent2(p.0); 0.7 * (a * 5. + 2. * (p.2 * 7.).sine()).sine() - 0.2 });
const PALE: Mat = mt(WOOD, 0.3).of(Stuff::Wood);
const DEEP: Mat = mat(BLACK).of(Stuff::Wood);
/// Live stems: green, and lighter at the thorns.
const STEM: Mat = mt(MOSS, -1.1).of(Stuff::Creeper).pat(|p| 0.35 * (p.2 * 26.).sine());
const LEAF: Mat = mt(MOSS, -0.6).of(Stuff::Creeper);
const THORN: Mat = mt(BONE, -0.9).of(Stuff::Wood);
/// What shines in it.
const BUD: Mat = mat(RED).up(0.6).glow(1.).of(Stuff::Flesh);

/// How a stem goes: how high each piece of it points, in radians, and how far round. 0 is straight ahead.
type Bend = ([f32; PIECES], f32);
const PIECES: usize = 6;
const LONG: f32 = 0.33;
/// Up, over, and down till the tip hangs before it.
const HANGS: Bend = ([1.25, 0.75, -0.10, -0.85, -1.20, -0.55], 0.75);
/// Thrown right back over its head.
const BACK: Bend = ([1.75, 1.95, 2.35, 2.55, 2.20, 1.70], 0.40);
const LASHES: Bend = ([0.25, 0.02, -0.12, -0.20, -0.16, -0.05], 0.12);
const FALLEN: Bend = ([0.10, -0.70, -1.25, -0.30, 0.05, 0.05], 0.90);
/// Wound about itself.
const CURLED: Bend = ([1.0, 0.1, -0.9, -1.9, -2.9, -3.8], 1.1);
fn between(a: &Bend, b: &Bend, k: f32) -> Bend { (std::array::from_fn(|i| a.0[i] + (b.0[i] - a.0[i]) * k), a.1 + (b.1 - a.1) * k) }

pub fn build(m: &mut Model, act: Act, t: f32) {
    let (s, c) = (t * TAU).sine_cosine();
    // How each stem lies, how the trunk leans (forward, and to the side), and how far the neck is up.
    let still = |i: usize| { let u = t * TAU + i as f32 * 2.1; let mut b = HANGS; for (k, a) in b.0.iter_mut().enumerate() { *a += (0.05 + 0.05 * k as f32) * (u - 0.7 * k as f32).sine(); } b.1 += 0.14 * (u * 1. + 0.8).cosine(); b };
    let (stems, lean, side, up): ([Bend; 2], f32, f32, f32) = match act {
        Act::Attack => {
            // Slowly back, and held there; then all of it at once.
            let (back, out, home) = (smooth(0., 0.36, t), smooth(0.42, 0.5, t).raised(2), smooth(0.66, 1., t));
            let of = |i: usize| { let b = between(&HANGS, &BACK, back); let b = between(&b, &LASHES, out); between(&b, &still(i), home) };
            ([of(0), of(1)], (-0.22 * back + 0.52 * out) * (1. - home), 0., 1.)
        }
        Act::Stagger => { let k = 0.35 * s; let of = |d: f32| { let mut b = between(&HANGS, &BACK, 0.35); for a in &mut b.0 { *a += d; } b.1 += 0.4; b }; ([of(k), of(-k)], -0.20 + 0.06 * c, 0.12 * s, 0.9) }
        Act::Dead => { let k = smooth(0., 0.8, t); ([between(&HANGS, &FALLEN, k); 2], 0.55 * k, 0.15 * k, 1. - 0.7 * k) }
        Act::Sleep => ([CURLED; 2], 0.12, 0., 0.45),
        Act::Rise => { let k = smooth(0., 1., t); ([between(&CURLED, &HANGS, k); 2], 0.12 * (1. - k), 0., 0.45 + 0.55 * k) }
        _ => ([still(0), still(1)], 0.03 * s, 0.04 * c, 1. + 0.03 * s),
    };
    m.on(Zone::Torso);
    // Roots over the floor, each its own way.
    for (k, (a, far, r)) in [(0.35f32, 0.66, 0.115), (1.35, 0.60, 0.10), (2.30, 0.68, 0.12), (3.25, 0.58, 0.10), (4.20, 0.70, 0.11), (5.35, 0.62, 0.105)].into_iter().enumerate() {
        let (sn, cs) = a.sine_cosine();
        let bow = if k % 2 == 0 { 0.10 } else { -0.10 };
        let knee = v(cs * far * 0.55 - sn * bow, sn * far * 0.55 + cs * bow, 0.10);
        m.limb(BARK.up(-0.4), v(cs * 0.12, sn * 0.12, 0.26), knee, 0.13, r).join_limb(0.03, BARK.up(-0.6), knee, v(cs * far, sn * far, 0.02), r, 0.035);
    }
    m.put(BARK.up(-0.2), ball(0.30, 0.31, 0.26), v(-0.02, 0., 0.24));
    m.join(0.05, LEAF, ball(0.13, 0.12, 0.05), v(0.10, 0.20, 0.42)).join(0.04, LEAF.up(-0.5), ball(0.11, 0.14, 0.05), v(-0.17, -0.12, 0.44));
    m.within(v(0., 0., 0.30), pitch(lean).then(roll(side)), |m| {
        // Three stems grown round each other, and the split between them.
        for (k, a) in [0.95f32, 3.1, 5.33].into_iter().enumerate() {
            let at = |u: f32| { let b = a + 1.1 * u; v(b.cosine() * (0.17 - 0.05 * u) - 0.02, b.sine() * (0.19 - 0.04 * u), 0.02 + 0.62 * u) };
            m.limb(BARK.up([0.2, -0.3, 0.][k]), at(0.), at(0.5), 0.135, 0.115).join_limb(0.03, BARK.up([0.4, -0.1, 0.2][k]), at(0.5), at(1.), 0.115, 0.095);
        }
        m.on(Zone::Heart).put(BUD, Shape::Crystal(0.10, 0.17, 0.14, 5.), v(0.13, 0., 0.27)).put(DEEP, ball(0.11, 0.12, 0.20), v(0.01, 0., 0.27)).on(Zone::Torso);
        // Where the stems come out of it.
        m.put(BARK.up(0.2), ball(0.17, 0.27, 0.13), v(-0.03, 0., 0.62));
        for (i, y) in [(0, -1.), (1, 1.)] {
            m.on([Zone::ArmL, Zone::ArmR][i]);
            let (of, turn) = stems[i];
            let mut p = v(0., 0.22 * y, 0.62);
            m.put(BARK.up(0.5), orb(0.10), p);
            for (k, a) in of.iter().enumerate() {
                // It winds a little on its way.
                let round = y * turn * (1. - 0.12 * k as f32) + 0.10 * ((k * 2 + i) as f32).sine();
                let way = v(round.cosine() * a.cosine(), round.sine() * a.cosine(), a.sine());
                let q = p + way * LONG;
                let r = 0.070 - 0.008 * k as f32;
                m.limb(STEM.up(0.12 * k as f32), p, q, r, r - 0.008);
                let across = way.cross(v(0.3 * y, 1., 0.2)).norm();
                for (u, d) in [(0.35, 1.), (0.80, -1.)] { let at = p.lerp(q, u); m.join_limb(0., THORN, at + across * (d * r * 0.4), at + across * (d * (r + 0.13)) + way * 0.05, 0.020, 0.005); }
                p = q;
            }
            m.on(Zone::Torso);
        }
        // A crooked neck, and a burr on it that has a mouth of splinters and two places it might look out of.
        let head = v(0.17, 0.02, 0.62 + 0.36 * up);
        m.on(Zone::Head).limb(BARK, v(-0.04, 0.03, 0.62), v(0.03, 0.05, 0.62 + 0.24 * up), 0.085, 0.075).join_limb(0.03, BARK.up(0.1), v(0.03, 0.05, 0.62 + 0.24 * up), head, 0.075, 0.09);
        m.within(head, yaw(0.18 * c * up).then(pitch(0.22 - 0.9 * lean + 0.5 * (1. - up))).then(roll(0.16)), |m| {
            // Snapped off, longer than it is wide, and hollow.
            m.put(BARK.up(0.3), Shape::Rock(v(0.17, 0.15, 0.23), 5), v(0.01, 0., 0.06)).join(0.03, BARK.up(0.8), ball(0.08, 0.14, 0.04), v(0.12, 0.01, 0.15))
                .cut(DEEP, Shape::Block(v(0.09, 0.085, 0.022), 0.01), v(0.16, 0.01, -0.055));
            for y in [-0.055, 0., 0.06] { m.join_limb(0., THORN, v(0.145, y, -0.025), v(0.16, y, -0.085), 0.014, 0.005); }
            // Three slits, and no two of them level.
            for (y, z, w) in [(-0.075, 0.075, 0.05f32), (0.062, 0.035, 0.035), (0.085, 0.12, 0.022)] {
                m.cut(DEEP, ball(0.05, w, 0.024), v(0.155, y, z)).dot(v(0.145, y, z), v(1., 0., 0.), 0xf2543c, 1.).wide(1);
                if w > 0.03 { m.dot(v(0.145, y + 0.024, z), v(1., 0., 0.), 0xf2543c, 1.).wide(1); }
            }
            // What is left standing where it broke, and one dead bough.
            for (x, y, long, a, b) in [(0.05, -0.08, 0.20, 0.03, -0.05), (-0.04, -0.04, 0.34, -0.06, -0.02), (0.02, 0.05, 0.15, 0.03, 0.05), (-0.10, 0.06, 0.25, -0.09, 0.04), (0.09, 0.0, 0.11, 0.05, 0.)] {
                m.join_limb(0.02, PALE.up(-0.6 + 0.8 * long), v(x, y, 0.20), v(x + a, y + b, 0.20 + long), 0.042, 0.008);
            }
            let (a, b) = (v(-0.05, 0.10, 0.14), v(-0.10, 0.31, 0.25));
            m.join_limb(0.02, PALE.up(-0.9), a, b, 0.034, 0.022).join_limb(0., PALE.up(-0.7), b, b + v(-0.05, 0.07, 0.17), 0.022, 0.007).join_limb(0., PALE.up(-0.7), b, b + v(0.07, 0.15, 0.03), 0.018, 0.006);
        });
    });
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// Its stems go as far as the rules say it strikes, and at rest they are never still.
    #[test]
    fn it_reaches_as_far_as_it_strikes_and_stirs_at_rest() {
        let p = plan(Figure::Briar);
        let mut out = vec![];
        let mut far = |act: Act, t: f32| { pose(Figure::Briar, act, t, &mut out); p.slots.iter().filter(|s| s.zone == Zone::ArmR).map(|s| out[s.part as usize].put(s.at)).fold(V(-9., 0., 0.), |a, b| if b.0 > a.0 { b } else { a }) };
        let (rest, back, hit) = (far(Act::Idle, 0.), far(Act::Attack, 0.4), far(Act::Attack, strike(Figure::Briar)));
        println!("{} grains in {} parts, {:?}; rest {rest:?} back {back:?} hit {hit:?}", p.slots.len(), p.parts, p.size);
        assert!(hit.0 > 1.6 && back.0 < 0.6 && rest.0 < 1.3, "{} {} {}", rest.0, back.0, hit.0);
        assert!((far(Act::Idle, 0.) - far(Act::Idle, 0.5)).len() > 0.05);
        let part = |s: Stuff| p.slots.iter().filter(|k| k.stuff == s).count() as f32 / p.slots.len() as f32;
        assert!(part(Stuff::Wood) > 0.4 && part(Stuff::Creeper) > 0.15, "{} {}", part(Stuff::Wood), part(Stuff::Creeper));
    }
}
