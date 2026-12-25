//! Roots and vines. A run of one is a chain of short lengths, straight at rest, that is laid along any path (`lay`): over a
//! wall, round a corner, down out of a roof. Bark outside, pale wood within. It hangs on its foot (`Zone::Heart`) like any
//! plant, so whatever is cut off from that is loose.

use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::sdf::{Model, orb};
use crate::space::*;
use crate::{Act, Figure, Part, Stuff, Zone, plan, pose};

/// A run is so many lengths, each so long.
pub const LENGTHS: usize = 8;
pub const LONG: f32 = 0.16;
/// How high over its own floor a run is built, so that there is a back to it.
const UP: f32 = 0.5;

/// Its grains are finer than those of furniture: the thinnest root is no wider than one of those.
pub const FINE: f32 = 0.62;

pub const BARK: Ramp = &[0x0f0a11, 0x1c1217, 0x2d1c1b, 0x422a22, 0x5a3b2a, 0x785338];
const LEAF: Ramp = &[0x16231d, 0x22402a, 0x35602f, 0x568337, 0x86a845, 0xc4d272];

/// A point on the way of something long, and how thick it is there.
#[derive(Clone, Copy, Debug)]
pub struct Knot { pub at: V, pub r: f32 }
/// A point on the path of a run: where its middle is, which way is away from what it lies on, and how much of its own
/// thickness it has there.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bead { pub at: V, pub out: V, pub thick: f32 }

/// What a run is made of on the outside.
pub fn skin(f: Figure) -> Stuff { let p = plan(f); p.slots.iter().find(|s| !s.core).map_or(Stuff::Bark, |s| s.stuff) }
/// How thick a run is made, to the middle of its outermost strand.
pub fn girth(f: Figure) -> f32 { match f { Figure::RootGreat => 0.12, Figure::Root => 0.075, Figure::Rootlet => 0.04, _ => 0.02 } }
/// The run that is made nearest to so thick.
pub fn run_of(r: f32) -> Figure { if r > 0.095 { Figure::RootGreat } else if r > 0.055 { Figure::Root } else { Figure::Rootlet } }
pub fn is_run(f: Figure) -> bool { matches!(f, Figure::RootGreat | Figure::Root | Figure::Rootlet | Figure::Vine) }

/// Furrows along it, and here and there a crack across. In the space of a limb, which runs along z.
fn furrows(p: V) -> f32 {
    let a = p.1.arctangent2(p.0);
    let f = (a * 5. + (p.2 * 23.).sine() * 0.9).sine();
    let across = (p.2 * 61. + a * 2.).sine();
    if across > 0.97 { -0.9 } else if f < -0.45 { -1. } else if f > 0.6 { 0.7 } else { 0. }
}
pub fn bark() -> Mat { mt(BARK, -0.1).pat(furrows).of(Stuff::Bark) }

/// Something that grows along `way`, thick where that says so: one limb from each knot to the next, grown into each other.
pub fn limbs(m: &mut Model, mat: Mat, way: &[Knot]) {
    for (i, w) in way.windows(2).enumerate() {
        if i == 0 { m.limb(mat, w[0].at, w[1].at, w[0].r, w[1].r); } else { m.join_limb(0.012, mat, w[0].at, w[1].at, w[0].r, w[1].r); }
    }
}

pub fn build(m: &mut Model, f: Figure) {
    let g = girth(f);
    let at = |k: f32, y: f32, z: f32| v(k * LONG, y, UP + z);
    if f == Figure::Vine {
        let stem = mt(LEAF, -0.9).of(Stuff::Creeper);
        let leaf = mt(LEAF, 0.5).of(Stuff::Creeper);
        for k in 0..LENGTHS {
            m.on(if k == 0 { Zone::Heart } else { Zone::Torso });
            limbs(m, stem, &[Knot { at: at(k as f32, 0., 0.), r: g }, Knot { at: at(k as f32 + 1., 0., 0.), r: g }]);
            m.on(Zone::Loose);
            for j in 0..3 { let a = (k * 3 + j) as f32 * 2.4; let (s, c) = a.sine_cosine(); m.turn(leaf.up(0.5 * s), crate::sdf::ball(0.05, 0.032, 0.012), at(k as f32 + 0.2 + 0.3 * j as f32, c * 0.055, s * 0.055), aim(v(-0.5, c, s), v(1., 0., 0.))); }
        }
        return;
    }
    // Strands wound about each other: no root is a pipe.
    let n = match f { Figure::RootGreat => 3, Figure::Root => 2, _ => 1 };
    let (off, thick) = match n { 3 => (0.5, 0.62), 2 => (0.42, 0.68), _ => (0.12, 0.95) };
    for s in 0..n {
        let knot = |k: usize| {
            let a = s as f32 * std::f32::consts::TAU / n as f32 + k as f32 * 0.62;
            let swells = 1. + 0.13 * hash2(k as i32, s, 5) - 0.05;
            // The ends of runs that follow each other are alike.
            let end = k == 0 || k == LENGTHS;
            let a = if k == LENGTHS { s as f32 * std::f32::consts::TAU / n as f32 } else { a };
            Knot { at: at(k as f32, a.cosine() * off * g, a.sine() * off * g), r: thick * g * if end { 1. } else { swells } }
        };
        for k in 0..LENGTHS { m.on(if k == 0 { Zone::Heart } else { Zone::Torso }); limbs(m, bark().up(-0.5 * (s % 2) as f32), &[knot(k), knot(k + 1)]); }
    }
    // Where a side root was, and finer ones.
    for (k, side) in [(1.6, 1.), (4.4, -1.), (6.3, 1.)] { m.on(Zone::Torso).put(bark().up(0.4), orb(g * 0.5), at(k, side * g * 0.45, g * 0.3)); }
    let fine = mt(BARK, 0.9).of(Stuff::Bark);
    // They lean the way it runs, lie down on the stone and end in it: a grain is as thin as anything gets, so nothing can come to
    // a point but by going out of sight.
    let twigs: &[(f32, f32)] = if f == Figure::Rootlet { &[(1.6, 0.8), (4.7, 0.65)] } else { &[(0.7, 1.), (3., 0.8), (5.3, 0.9)] };
    for (i, &(k, long)) in twigs.iter().enumerate() {
        let side = if i % 2 == 0 { 1. } else { -1. };
        m.on(if i % 2 == 0 { Zone::ArmL } else { Zone::ArmR });
        let (a, b, c) = (at(k, side * g * 0.6, -g * 0.1), at(k + 0.8 * long, side * (g + 0.028), -g * 0.35), at(k + 1.75 * long, side * (g + 0.062), -g * 0.45 - 0.035));
        m.limb(fine, a, b, 0.018, 0.014).join_limb(0.01, fine, b, c, 0.014, 0.006);
    }
}

/// Which length of its run a part is on, by where it is when the run is straight.
pub fn length_of(p: &Part) -> usize { ((p.at.0 / LONG + 0.01).larger(0.) as usize).smaller(LENGTHS - 1) }
/// Every part of a run where it is when that is straight, and the length each is on. Worked out once: there are many runs, and
/// they are laid anew in every picture.
fn straight(f: Figure) -> &'static (Vec<Part>, Vec<u8>) {
    static ALL: [std::sync::OnceLock<(Vec<Part>, Vec<u8>)>; 4] = [const { std::sync::OnceLock::new() }; 4];
    ALL[f as usize - Figure::RootGreat as usize].get_or_init(|| { let mut p = vec![]; pose(f, Act::Idle, 0., &mut p); let l = p.iter().map(|p| length_of(p) as u8).collect(); (p, l) })
}
/// The length that each part of a run is on.
pub fn lengths(f: Figure) -> &'static [u8] { &straight(f).1 }

/// Lays a run along `way`: one bead at each end of each length.
pub fn lay(f: Figure, way: &[Bead; LENGTHS + 1], parts: &mut Vec<Part>) {
    let (rest, on) = straight(f);
    parts.clear();
    let frames: [R; LENGTHS] = std::array::from_fn(|k| {
        let (a, b) = (way[k], way[k + 1]);
        let d = b.at - a.at;
        let x = d.norm();
        let o = a.out + b.out;
        let z = o - x * x.dot(o);
        // Straight out of what it lies on: any side will do.
        let z = if z.len() < 0.05 { let e = if x.2.abs() < 0.8 { v(0., 0., 1.) } else { v(1., 0., 0.) }; (e - x * x.dot(e)).norm() } else { z.norm() };
        let t = (a.thick + b.thick) * 0.5;
        R(d * (1. / LONG), z.cross(x) * t, z * t)
    });
    parts.extend(rest.iter().zip(on).map(|(p, k)| {
        let k = *k as usize;
        let own = v(p.at.0 - k as f32 * LONG, p.at.1, p.at.2 - UP);
        Part { at: way[k].at + frames[k].go(own), turn: frames[k].then(p.turn) }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GRAIN;

    const RUNS: [Figure; 4] = [Figure::RootGreat, Figure::Root, Figure::Rootlet, Figure::Vine];

    #[test]
    fn a_run_follows_its_path_and_no_grain_leaves_it() {
        // Up a wall, over the edge and along the roof.
        let way: [Bead; LENGTHS + 1] = std::array::from_fn(|k| { let a = (k as f32 / LENGTHS as f32).smaller(1.) * 1.57; Bead { at: v(1. - a.cosine(), 0., a.sine()), out: v(a.cosine(), 0., -a.sine()), thick: 1. - 0.05 * k as f32 } });
        let mut parts = vec![];
        for f in RUNS {
            lay(f, &way, &mut parts);
            assert_eq!(parts.len(), plan(f).parts);
            for s in &plan(f).slots {
                let at = parts[s.part as usize].put(s.at);
                let far = way.windows(2).map(|w| { let d = w[1].at - w[0].at; let t = ((at - w[0].at).dot(d) / d.dot(d)).clamp(0., 1.); (at - w[0].at - d * t).len() }).fold(f32::MAX, Alike::smaller);
                assert!(far < girth(f) * 1.3 + 0.09, "{f:?}: a grain {far} from the middle of it");
            }
        }
    }
    #[test]
    fn it_is_bark_without_and_wood_within() {
        for f in [Figure::RootGreat, Figure::Root] {
            let p = plan(f);
            let (skin, core): (Vec<&crate::Slot>, Vec<&crate::Slot>) = p.slots.iter().partition(|s| !s.core);
            assert!(core.len() > 12, "{f:?} is hollow: {}", core.len());
            assert!(skin.iter().all(|s| s.stuff == Stuff::Bark) && core.iter().all(|s| s.stuff == Stuff::Wood), "{f:?}");
        }
        for f in RUNS { let p = plan(f); println!("{f:?}: {} grains, {} parts, {:.2} thick, a grain is {GRAIN:.3}", p.slots.len(), p.parts, girth(f)); }
    }
    #[test]
    fn a_length_knows_its_place() {
        for f in RUNS { let l = lengths(f); assert!((0..LENGTHS as u8).all(|k| l.contains(&k)), "{f:?}: {l:?}"); }
    }
}
