//! A man's height of slag that has got up: a thin crust, dark, in plates that do not meet, and the light of what runs under it in
//! all the gaps. All of it is slag, the crust too: what sets and what runs is told by the rules, not by the colour.

use crate::same::Same;
use crate::foes::still;
use crate::palette::*;
use crate::rig::*;
use crate::sdf::*;
use crate::{Act, Stuff, Zone};
use std::f32::consts::{PI, TAU};

/// Heavy about the shoulders and hands, where it has run down and gathered.
const HEAP: Body = Body { size: 1.5, hip: 0.37, torso: 0.36, neck: 0.15, hips: 0.15, shoulders: 0.29, arm: 0.33, stoop: 0.20 };
const MELT: Mat = mat(FIRE).up(-1.1).glow(0.9).of(Stuff::Slag).pat(|p| ((p.0 * 13. + p.2 * 17.).sine() + (p.1 * 15. - p.2 * 9.).sine()) * 0.6);
const WHITE: Mat = mat(FIRE).up(0.6).glow(1.).of(Stuff::Slag);
/// Black as clinker, and rust where it has only just gone over.
const CRUST: Mat = mat(DARK_IRON).up(-1.2).of(Stuff::Slag).pat(|p| { let n = hash2((p.0 * 22.).floor() as i32 + 57 * (p.2 * 22.).floor() as i32, (p.1 * 22.).floor() as i32, 23); if n > 0.86 { 0.9 } else if n < 0.2 { -0.7 } else { 0. } });
const SCALE: Mat = mat(RUST).up(-1.6).of(Stuff::Slag);

/// Plates down a limb from `a` to `b`, `r` thick at each end, with gaps between them: turned a little further round each time.
fn plates(m: &mut Model, a: V, b: V, ra: f32, rb: f32, n: usize, seed: u32) {
    let way = aim(b - a, FWD);
    let long = (b - a).len();
    for k in 0..n {
        let u = (k as f32 + 0.5) / n as f32;
        let r = lerp(ra, rb, u);
        let round = seed as f32 * 0.9 + k as f32 * 1.1;
        for side in 0..3 {
            let a2 = round + side as f32 * TAU / 3.;
            let (s, c) = a2.sine_cosine();
            let mat = if (k + side + seed as usize) % 4 == 0 { SCALE } else { CRUST };
            m.turn(mat, Shape::Rock(v(r * 0.42, r * 0.92, long / n as f32 * 0.52), seed * 7 + (k * 3 + side) as u32), a.lerp(b, u) + way.go(v(c * r * 0.82, s * r * 0.82, 0.)), way.then(yaw(a2)));
        }
    }
}

pub fn build(m: &mut Model, act: Act, t: f32) {
    let both = |x: f32, y: f32, z: f32| [v(x, -y, z), v(x, y, z)];
    let (s, c) = (t * TAU).sine_cosine();
    let up = Pose { hand: [v(0.14, -0.10, -0.50 + 0.012 * s), v(0.18, 0.12, -0.46 - 0.012 * s)], foot: [v(0.04, -0.03, 0.), v(-0.03, 0.03, 0.)], head: (0.10 + 0.03 * s, 0., 0.), ..still(t) };
    let down = Pose { root: v(0.02, 0., -0.26), lean: (0.75, 0.10), head: (0.7, 0.1, 0.2), hand: both(0.30, 0.12, -0.30), foot: [v(0.16, -0.06, 0.), v(-0.14, 0.06, 0.)], ..up };
    let p = match act {
        // It wades more than it walks: the feet hardly leave the floor, and the rest is thrown after them.
        Act::Walk => { let g = gait(t, 0.17, 0.05, 0.025, 0.12); Pose { lean: (0.14, 0.11 * s), twist: 0.24 * c, head: (0.08, -0.16 * c, 0.10 * s), hand: [v(0.16 - 0.16 * c, -0.12, -0.48), v(0.16 + 0.16 * c, 0.12, -0.48)], ..g } }
        // The one arm goes up and back with all the weight in the end of it, and comes over.
        Act::Attack => {
            let mut p = overhead(t, 6);
            let k = smooth(0., 0.14, t) * (1. - smooth(0.86, 1., t));
            p.hand = [up.hand[0].lerp(v(0.10, -0.26, -0.40), k), up.hand[1].lerp(v(p.hand[1].0 * 1.25, p.hand[1].1 * 0.9, p.hand[1].2 * 1.45), k)];
            p
        }
        Act::Stagger => { let k = sway(t); Pose { root: v(-0.06, 0., -0.05), lean: (-0.20 + 0.14 * k, 0.14 - 0.28 * k), head: (-0.2, 0.3, 0.3 - 0.6 * k), hand: [v(0.14, -0.30, -0.34), v(0.06, 0.30, -0.40)], ..up } }
        Act::Kneel | Act::Sleep => down,
        Act::Rise => down.mix(&up, smooth(0., 0.9, t)),
        Act::Dead => up.mix(&down, smooth(0., 0.8, t)),
        _ => up,
    };
    let b = &HEAP;
    let j = b.joints(&p);
    let size = b.size;
    for (i, y) in [(0, -1.), (1, 1.)] {
        let hip = j.hips + v(0., y * b.hips * 0.8 * size, 0.);
        let bone = b.hip * 0.51 * size;
        let (knee, foot) = joint(hip, j.foot[i], (bone, bone), v(1., 0.2 * y, 0.));
        m.on([Zone::LegL, Zone::LegR][i]);
        // What runs down it stands round its feet.
        m.limb(MELT, hip, knee, 0.115, 0.095).join_limb(0.04, MELT, knee, foot, 0.095, 0.13).join(0.06, MELT.up(-0.5), ball(0.19, 0.17, 0.075), foot + v(0.04, 0.01 * y, -0.05));
        plates(m, hip, knee, 0.145, 0.125, 2, 3 + i as u32);
        plates(m, knee, foot + v(0., 0., 0.02), 0.125, 0.155, 2, 5 + i as u32);
        // The arms grow thicker all the way down, and end in what has gathered there.
        let bone = b.arm * size;
        let (elbow, hand) = joint(j.shoulder[i], j.hand[i], (bone, bone * 0.9), j.spine.go(v(-0.8, 0.7 * y, -0.3)));
        let way = aim(hand - elbow, FWD);
        m.on([Zone::ArmL, Zone::ArmR][i]);
        m.limb(MELT, j.shoulder[i], elbow, 0.105, 0.085).join_limb(0.04, MELT, elbow, hand, 0.085, 0.125).join(0.05, MELT.up(0.5), orb(0.145), hand).join_limb(0.03, WHITE, hand, hand + way.go(v(0.03, 0., 0.20)), 0.075, 0.03).join_limb(0.03, MELT, hand, hand + way.go(v(-0.07, 0.05 * y, 0.17)), 0.06, 0.022);
        plates(m, j.shoulder[i], elbow, 0.135, 0.115, 2, 9 + i as u32);
        plates(m, elbow, hand, 0.115, 0.165, 3, 11 + i as u32);
    }
    m.on(Zone::Torso);
    m.limb(MELT, j.hips - v(0., 0., 0.04), j.chest + j.spine.go(v(0., 0., -0.10)), 0.20, 0.27).join_limb(0.08, MELT, j.shoulder[0], j.shoulder[1], 0.15, 0.15);
    m.within(j.chest + j.spine.go(v(0., 0., -0.16)), j.spine, |m| {
        m.on(Zone::Heart).put(WHITE, ball(0.17, 0.15, 0.17), v(0.16, 0., -0.02)).on(Zone::Torso);
        // The chest has burst over it, and the plates stand round the hole.
        for (k, (y, z, ry, rz, tilt)) in [(-0.19, 0.12, 0.17, 0.12, 0.3f32), (0.20, 0.09, 0.15, 0.14, -0.2), (-0.21, -0.14, 0.13, 0.13, -0.3), (0.19, -0.18, 0.15, 0.11, 0.35), (0.0, -0.29, 0.13, 0.09, 0.1)].into_iter().enumerate() {
            m.turn(if k == 3 { SCALE } else { CRUST }, Shape::Rock(v(0.075, ry, rz), 41 + k as u32), v(0.235 - 0.35 * f32::abs(y), y * 1.05, z), yaw(y * 2.6).then(roll(tilt)));
        }
        for (k, (y, z, ry, rz)) in [(-0.15, 0.14, 0.18, 0.15), (0.17, 0.10, 0.16, 0.17), (-0.13, -0.18, 0.16, 0.14), (0.15, -0.22, 0.15, 0.13)].into_iter().enumerate() { m.turn(CRUST.up(-0.2), Shape::Rock(v(0.085, ry, rz), 51 + k as u32), v(-0.24, y, z), yaw(PI - y * 2.)); }
        for y in [-1., 1.] { m.turn(CRUST, Shape::Rock(v(0.14, 0.07, 0.15), 61), v(0., 0.27 * y, -0.12), roll(0.2 * y)); }
    });
    m.limb(MELT, j.hips - v(0., 0., 0.10), j.hips + v(0., 0., 0.02), 0.17, 0.20);
    for (k, a) in [0.5f32, 1.75, 3.0, 4.25, 5.5].into_iter().enumerate() { m.turn(if k == 1 { SCALE } else { CRUST }, Shape::Rock(v(0.065, 0.125, 0.10), 71 + k as u32), j.hips + v(a.cosine() * 0.185, a.sine() * 0.19, 0.02), yaw(a)); }
    for (i, y) in [(0, -1.), (1, 1.)] {
        // One shoulder has heaped up higher than the other, and cooled there.
        m.on([Zone::ArmL, Zone::ArmR][i]);
        let r = if i == 0 { v(0.21, 0.18, 0.17) } else { v(0.17, 0.15, 0.13) };
        m.turn(CRUST.up(0.4), Shape::Rock(r, 81 + i as u32), j.shoulder[i] + j.spine.go(v(-0.02, 0.05 * y, 0.08)), j.spine.then(roll(0.35 * y)));
    }
    // Sunk between the shoulders: a lump with a hood of crust, two holes and a mouth that runs over.
    m.on(Zone::Head).limb(MELT, j.chest, j.head, 0.13, 0.11).within(j.head + v(0.05, 0., 0.02), j.look, |m| {
        m.put(MELT.up(0.3), ball(0.145, 0.135, 0.16), V::default());
        m.turn(CRUST.up(0.3), Shape::Rock(v(0.17, 0.175, 0.105), 91), v(-0.02, 0., 0.105), pitch(0.12));
        for y in [-1., 1.] { m.turn(CRUST, Shape::Rock(v(0.12, 0.055, 0.13), 93), v(-0.01, 0.135 * y, -0.02), roll(0.1 * y)); }
        m.turn(CRUST, Shape::Rock(v(0.05, 0.036, 0.065), 95), v(0.145, 0., 0.02), R::ID).turn(CRUST.up(-0.3), Shape::Rock(v(0.055, 0.11, 0.04), 97), v(0.115, 0., -0.135), R::ID);
        for y in [-0.075, 0.075] { m.dot(v(0.145, y, 0.03), FWD, 0xffe9a0, 0.9).wide(2); }
        m.join_limb(0.02, WHITE, v(0.145, 0.03, -0.075), v(0.165, 0.035, -0.20), 0.030, 0.014);
    });
}

#[cfg(test)]
mod tests {
    use crate::same::Same;
    use crate::same::Alike;
    use crate::*;

    /// All of it can set, some of it shines and some does not, and a blow of it can be read.
    #[test]
    fn a_cinder_is_slag_all_through() {
        let p = plan(Figure::Cinder);
        let part = |is: &dyn Fn(&Slot) -> bool| p.slots.iter().filter(|s| is(s)).count() as f32 / p.slots.len() as f32;
        println!("{} {:?} dark {}", p.slots.len(), p.size, part(&|s| s.glow == 0));
        assert!(part(&|s| bank::sears(s.stuff)) == 1.);
        assert!((0.35..0.85).contains(&part(&|s| s.glow == 0)), "a crust with cracks in it");
        assert!((1.4..2.1).contains(&p.size.1));
        let of = p.slots.iter().filter(|s| s.zone == Zone::ArmR).max_by(|a, b| a.at.len().against(&b.at.len()).then(b.part.cmp(&a.part))).unwrap();
        let mut out = vec![];
        let mut at = |t: f32| { pose(Figure::Cinder, Act::Attack, t, &mut out); out[of.part as usize].put(of.at) };
        // It comes down fast, but it is a swing: a quarter of the time is a quarter of the way.
        let most = |at: &mut dyn FnMut(f32) -> V, n: usize| (0..n).map(|i| (at((i + 1) as f32 / n as f32) - at(i as f32 / n as f32)).len()).fold(0., Alike::larger);
        let (long, short) = (most(&mut at, 200), most(&mut at, 800));
        assert!(long < 0.35 && short < long * 0.4, "it jumps: {long} {short}");
    }
}
