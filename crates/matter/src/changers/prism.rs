//! Crystal that has got up: dark glass on four points, lean as a heron, with a light in its breast, and over it as many bright
//! plates as it has had the ether for. Six there is room for, far enough apart to be counted from across a room, each with an
//! outline of its own: they grow in the order they are put here.

use crate::same::Same;
use crate::foes::still;
use crate::palette::*;
use crate::rig::*;
use crate::sdf::*;
use crate::{Act, Stuff, Zone};
use std::f32::consts::TAU;

const BONES: Body = Body { size: 1.26, hip: 0.47, torso: 0.40, neck: 0.31, hips: 0.11, shoulders: 0.23, arm: 0.31, stoop: 0.05 };
/// Every face of a stone catches the light by itself, all of it at once.
fn cut_in(p: V, sides: f32) -> f32 { let k = (p.1.arctangent2(p.0) * sides / TAU).round().rem_euclid(sides); hash2(k as i32, (p.2 > 0.) as i32, 23) * 2.2 - 1.1 }
/// What it is under the plates is soft: ether that has set, and no harder than flesh.
const DARK: Mat = mat(BLUE).up(-0.35).spec(1.5).of(Stuff::Ether).pat(|p| cut_in(p, 5.));
const LIGHT: Mat = mat(ETHER).glow(1.);
/// The plates: what gems are, a little of their light with it.
const PANE: Mat = Mat { glow: 0.05, ..mat(GEM).up(0.1).spec(1.2).pat(|p| cut_in(p, 6.)) };

pub fn build(m: &mut Model, act: Act, t: f32) {
    let both = |x: f32, y: f32, z: f32| [v(x, -y, z), v(x, y, z)];
    let up = Pose { hand: both(0.13, 0.13, -0.42), foot: [v(0.06, -0.03, 0.), v(-0.05, 0.03, 0.)], ..still(t) };
    let (s, c) = (t * TAU).sine_cosine();
    let p = match act {
        // On its points, high and quick, the blades held clear of its knees.
        Act::Walk => { let g = gait(t, 0.24, 0.15, 0.025, 0.12); Pose { twist: 0.16 * c, head: (-0.06, -0.12 * c, 0.), hand: [v(0.20 - 0.12 * c, -0.17, -0.34 + 0.05 * s), v(0.20 + 0.12 * c, 0.17, -0.34 - 0.05 * s)], ..g } }
        Act::Attack => { let mut p = overhead(t, 6); let k = smooth(0., 0.12, t) * (1. - smooth(0.88, 1., t)); p.hand[0] = up.hand[0].lerp(v(0.02, -0.34, -0.10), k); p.hand[1] = up.hand[1].lerp(p.hand[1] * 1.25, k); p }
        // It rings with it, from head to foot.
        Act::Stagger => { let k = (t * TAU * 3.).sine(); Pose { root: v(-0.07, 0.015 * k, -0.06), lean: (-0.24 + 0.05 * k, 0.10 * k), head: (-0.25, 0.12 * k, 0.16 * k), hand: [v(0.12, -0.34, -0.20 + 0.03 * k), v(0.08, 0.34, -0.20 - 0.03 * k)], ..up } }
        Act::Dead => up.mix(&Pose { root: v(0.04, 0., -0.30), lean: (0.7, 0.15), head: (0.6, 0., 0.3), hand: both(0.30, 0.10, -0.34), foot: [v(0.16, -0.04, 0.), v(-0.18, 0.04, 0.)], ..up }, smooth(0., 0.8, t)),
        _ => Pose { head: (0.02, 0.16 * s, 0.), ..up },
    };
    let b = &BONES;
    let j = b.joints(&p);
    let size = b.size;
    let shard = |m: &mut Model, mat: Mat, r: f32, over: f32, under: f32, at: V, way: V| { m.turn(mat, Shape::Crystal(r, over, under, 5.), at, aim(way, FWD)); };
    let mut knees = [(V::default(), V::default()); 2];
    for (i, y) in [(0, -1.), (1, 1.)] {
        m.on([Zone::LegL, Zone::LegR][i]);
        let hip = j.hips + v(0., y * b.hips * size, 0.);
        let bone = b.hip * 0.53 * size;
        let (knee, foot) = joint(hip, j.foot[i], (bone, bone), v(1., 0.25 * y, 0.));
        knees[i] = (knee, foot);
        shard(m, DARK.up(-0.3), 0.082, 0.10, bone * 0.86, hip.lerp(knee, 0.14), hip - knee);
        // It stands on the points of them.
        shard(m, DARK, 0.064, 0.12, bone * 0.98 + 0.03, knee.lerp(foot, 0.14), knee - foot);
        m.on([Zone::ArmL, Zone::ArmR][i]);
        let bone = b.arm * size;
        let (elbow, hand) = joint(j.shoulder[i], j.hand[i], (bone, bone), j.spine.go(v(-0.8, 0.7 * y, 0.1)));
        shard(m, DARK.up(-0.2), 0.066, 0.09, bone * 0.9, j.shoulder[i].lerp(elbow, 0.12), j.shoulder[i] - elbow);
        // From the elbow down it is a blade.
        m.turn(mat(BLUE).up(0.5).spec(1.5).of(Stuff::Ether), Shape::Crystal(0.078, 0.13, bone * 1.22, 4.), elbow.lerp(hand, 0.18), aim(elbow - hand, FWD));
    }
    m.on(Zone::Torso);
    shard(m, DARK.up(-0.4), 0.12, 0.13, 0.15, j.hips, j.spine.2);
    m.within(j.chest, j.spine, |m| {
        m.put(DARK, Shape::Crystal(0.19, 0.16, 0.46, 6.), v(0., 0., -0.07));
        for y in [-1., 1.] { m.turn(DARK.up(-0.1), Shape::Crystal(0.075, 0.10, 0.20, 5.), v(0., 0.15 * y, -0.02), roll(-1.1 * y)); }
        // It stands out of the breast, and shines through whatever is over it.
        m.on(Zone::Heart).put(LIGHT, Shape::Crystal(0.10, 0.15, 0.20, 5.), v(0.125, 0., -0.11)).on(Zone::Torso);
    });
    m.on(Zone::Head).limb(DARK.up(-0.6), j.chest, j.head, 0.05, 0.045).within(j.head, j.look.then(pitch(-0.35)), |m| {
        m.put(DARK.up(0.3), Shape::Crystal(0.115, 0.27, 0.19, 6.), v(0.02, 0., 0.02));
        m.dot(v(0.14, 0., 0.06), FWD, 0xeafff2, 1.).wide(3).dot(v(0.14, 0., -0.01), FWD, 0x78f0dc, 1.).wide(2);
    });
    m.wear(|m| {
        // The breast: a shield with a slit down it for the light.
        m.within(j.chest, j.spine, |m| {
            m.put(PANE, Shape::Crystal(0.33, 0.21, 0.42, 6.), v(0., 0., -0.08));
            for y in [-1., 1.] { m.join_turn(0., PANE.up(0.3), Shape::Crystal(0.075, 0.25, 0.12, 6.), v(0.17, 0.17 * y, 0.02), roll(0.45 * y)); }
            m.cut(VOID, Shape::Crystal(0.275, 0.175, 0.36, 6.), v(0., 0., -0.08)).cut(VOID, block(0.4, 0.6, 0.8, 0.), v(-0.34, 0., 0.)).cut(VOID, block(0.2, 0.055, 0.20, 0.), v(0.34, 0., -0.11));
        });
        // A shoulder goes up in a horn, further than the head.
        for (i, y) in [(1, 1.), (0, -1.)] {
            m.within(j.shoulder[i] + j.spine.go(v(0., 0.06 * y, 0.04)), j.spine.then(roll(0.55 * y)), |m| { m.put(PANE.up(0.2), Shape::Crystal(0.15, 0.44, 0.17, 6.), V::default()).join_turn(0., PANE.up(-0.3), Shape::Crystal(0.09, 0.27, 0.10, 6.), v(-0.03, 0.09 * y, -0.02), roll(0.65 * y)); });
        }
        m.within(j.head, j.look.then(pitch(-0.35)), |m| {
            m.put(PANE.up(0.3), Shape::Crystal(0.155, 0.40, 0.05, 6.), v(0., 0., 0.13));
            for y in [-1., 1.] { m.join_turn(0., PANE, Shape::Crystal(0.055, 0.30, 0.06, 6.), v(-0.01, 0.10 * y, 0.14), roll(0.6 * y)); }
        });
        for i in [1, 0] {
            let (knee, foot) = knees[i];
            m.within(foot, aim(knee - foot, FWD), |m| { m.put(PANE.up(0.1), Shape::Crystal(0.115, 0.34, 0.18, 6.), v(0.02, 0., 0.17)); });
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::same::Same;
    use crate::*;

    /// Six plates, none hanging by another, and a whole body under them that is no harder than flesh.
    #[test]
    fn a_prism_can_do_without_any_of_its_plates() {
        let p = plan(Figure::Prism);
        let flood = |from: Vec<usize>, seen: &mut Vec<bool>, worn: bool| {
            let (mut todo, mut n) = (from, 0);
            for i in &todo { seen[*i] = true; }
            while let Some(i) = todo.pop() { n += 1; for &j in p.near[i].iter().filter(|j| **j != NONE && p.slots[**j as usize].worn == worn) { if !std::mem::replace(&mut seen[j as usize], true) { todo.push(j as usize); } } }
            n
        };
        let mut seen = vec![false; p.slots.len()];
        let bare = p.slots.iter().filter(|s| !s.worn).count();
        let left = flood((0..p.slots.len()).filter(|i| p.slots[*i].zone == Zone::Heart).collect(), &mut seen, false);
        let mut plates = vec![];
        for i in 0..p.slots.len() { if p.slots[i].worn && !seen[i] { plates.push(flood(vec![i], &mut seen, true)); } }
        println!("{left} of {bare} hang together bare; plates of {plates:?}; {:?}", p.size);
        for z in Zone::ALL { println!("{z:?} {}", p.slots.iter().filter(|s| s.zone == z && !s.worn).count()); }
        assert!(left as f32 > bare as f32 * 0.97);
        assert!(plates.len() == 6 && plates.iter().all(|n| *n > 90), "{plates:?}");
        assert!(p.slots.iter().all(|s| if s.worn { s.stuff == Stuff::Gem } else { s.stuff.row().edge == 1. }));
    }
    #[test]
    fn a_blade_for_an_arm_falls_as_one_and_never_jumps() {
        let f = Figure::Prism;
        let of = plan(f).slots.iter().filter(|s| s.zone == Zone::ArmR).max_by(|a, b| a.part.cmp(&b.part).then(b.at.2.against(&a.at.2))).unwrap();
        let mut out = vec![];
        let mut at = |t: f32| { pose(f, Act::Attack, t, &mut out); out[of.part as usize].put(of.at) };
        let hit = strike(f);
        assert!((at(hit) - at(hit - 0.04)).len() > (at(hit - 0.14) - at(hit - 0.18)).len(), "it strikes softly");
        for i in 0..200 { let (a, b) = (at(i as f32 / 200.), at((i + 1) as f32 / 200.)); assert!((a - b).len() < 0.3, "it jumps {} at {i}", (a - b).len()); }
    }
}
