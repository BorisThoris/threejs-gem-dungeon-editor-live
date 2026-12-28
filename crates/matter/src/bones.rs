//! Which parts of a figure are one bone, and where and how far its bones turn against each other.
//!
//! Nobody wrote that down for any figure: it is read off how it moves. Two parts that lie side by side and never stir against
//! each other, whatever it does, are one bone. Where two bones touch is the joint, and how far that turns is as far as
//! any of its own poses turns it, and a little more.

use crate::same::Same;
use crate::same::Alike;
use crate::space::*;
use crate::{Act, Figure, Part, Zone, plan, pose};
use std::sync::OnceLock;

/// One of them, and what it hangs on.
#[derive(Clone, Debug)]
pub struct Bone {
    /// The part that says where it is and how it is turned.
    pub lead: u16, /// The bone it hangs on, which comes before it; the first hangs on nothing.
    pub on: Option<usize>, /// Pairs of places that touch there, one of the bone it hangs on and one of its own.
    pub joint: Vec<(u16, u16)>, /// The middle of all the ways it is turned against that one, and how far from there it goes, in radians.
    pub mid: R, pub most: f32, /// The least it is ever bent against what it hangs on, where both are slim: then how it is bent is all there is to know.
    pub least: f32,
    /// Of a slim one, an arm or a shin, the way it runs, as its lead has it. How far round it is turned about that nobody can see,
    /// and no pose says the same of it as the next.
    pub runs: Option<V>, /// And which way that is in the middle of all its ways, as the one it hangs on has it.
    pub points: V, /// A leg, or part of one: what the rest stands on.
    pub leg: bool, /// Which way is up as its lead has it, when it stands.
    pub up: V,
}
pub struct Frame { pub bones: Vec<Bone>, /// Which bone each part is of.
    pub of: Vec<u8> }

/// So little may a part stir against its neighbour and be one with it: radians, and tiles.
const STIFF: (f32, f32) = (0.14, 0.035);
/// Never more bones than this, and none with less than this share of the grains.
const MOST: usize = 16;
const LEAST: f32 = 0.007;
/// A joint goes a little further than any pose takes it, but this far at least and at most.
const GIVES: f32 = 0.2;
const TURNS: (f32, f32) = (0.4, 2.2);
/// So many times longer than thick is slim.
const SLIM: f32 = 1.35;
/// So many pairs say where a joint is.
const PAIRS: usize = 12;

/// The places that stick out furthest, of all of these: along the axes and from corner to corner. No place twice.
pub fn corners(of: &[V], out: &mut Vec<V>) {
    let from = out.len();
    for i in (0..27).filter(|i| *i != 13) {
        let d = v((i % 3) as f32 - 1., (i / 3 % 3) as f32 - 1., (i / 9) as f32 - 1.);
        // Not the middles of the edges.
        if d.dot(d) == 2. { continue; }
        if let Some(q) = of.iter().max_by(|a, b| a.dot(d).against(&b.dot(d))) && !out[from..].contains(q) { out.push(*q); }
    }
}
/// The turn alone, of axes that may be stretched.
pub fn square(r: R) -> R { let a = r.0.norm(); let b = (r.1 - a * a.dot(r.1)).norm(); R(a, b, a.cross(b)) }
/// How far one way is from another, in radians, and about which axis.
pub fn between(a: V, b: V) -> (f32, V) { let n = a.cross(b); let s = n.len(); (s.arctangent2(a.dot(b)), if s < 1e-6 { v(0., 0., 1.) } else { n * (1. / s) }) }
/// `b` as seen from `a`.
pub fn within(a: R, b: R) -> R { R(a.back(b.0), a.back(b.1), a.back(b.2)) }
/// How far a turn goes, in radians, and about which axis.
pub fn angle(r: R) -> (f32, V) {
    let c = ((r.0.0 + r.1.1 + r.2.2 - 1.) * 0.5).clamp(-1., 1.);
    let w = v(r.1.2 - r.2.1, r.2.0 - r.0.2, r.0.1 - r.1.0);
    let s = w.len();
    // Half a turn has no such axis: it is the longest of these.
    if s < 1e-4 { if c > 0. { return (0., v(0., 0., 1.)); } let n = [r.0 + v(1., 0., 0.), r.1 + v(0., 1., 0.), r.2 + v(0., 0., 1.)].into_iter().fold(V::default(), |a, b| if b.len() > a.len() { b } else { a }); return (std::f32::consts::PI, n.norm()); }
    ((s * 0.5).arctangent2(c), w * (1. / s))
}

pub fn frame(f: Figure) -> &'static Frame {
    static ALL: [OnceLock<Frame>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || made(f);
    match crate::sheet::of(f) { Some(s) => s.keep(11, make), None => ALL[f as usize].get_or_init(make) }
}
fn made(f: Figure) -> Frame {
    let p = plan(f);
    let mut poses: Vec<Vec<Part>> = vec![];
    // Not how it lies dead or gets up out of a heap: there its parts have come away from each other.
    for act in [Act::Idle, Act::Walk, Act::Attack, Act::Stagger, Act::Kneel, Act::Carry] { for k in 0..5 { let mut out = vec![]; pose(f, act, k as f32 / 5., &mut out); poses.push(out); } }
    let turns: Vec<Vec<R>> = poses.iter().map(|q| q.iter().map(|p| square(p.turn)).collect()).collect();
    let mut many = vec![0usize; p.parts];
    for s in &p.slots { many[s.part as usize] += 1; }
    // Who touches whom, and where.
    let mut touch: std::collections::BTreeMap<(u16, u16), Vec<(u16, u16)>> = Default::default();
    for (i, near) in p.near.iter().enumerate() { for &j in near.iter().filter(|j| **j != crate::NONE && (**j as usize) > i) {
        let (a, b) = (p.slots[i].part, p.slots[j as usize].part);
        if a < b { touch.entry((a, b)).or_default().push((i as u16, j)); } else if b < a { touch.entry((b, a)).or_default().push((j, i as u16)); }
    } }
    let put = |q: &[Part], i: u16| { let s = &p.slots[i as usize]; q[s.part as usize].put(s.at) };
    let stiff = |a: u16, b: u16, at: &[(u16, u16)]| {
        let (a, b, pair) = (a as usize, b as usize, at[at.len() / 2]);
        let was = within(turns[0][a], turns[0][b]);
        let gap = |k: usize| turns[k][a].back(put(&poses[k], pair.1) - put(&poses[k], pair.0));
        (1..poses.len()).all(|k| angle(within(was, within(turns[k][a], turns[k][b]))).0 < STIFF.0 && (gap(k) - gap(0)).len() < STIFF.1)
    };
    let mut of: Vec<usize> = (0..p.parts).collect();
    let join = |of: &mut Vec<usize>, a: usize, b: usize| for o in of.iter_mut() { if *o == b { *o = a; } };
    for ((a, b), at) in &touch { let (x, y) = (of[*a as usize], of[*b as usize]); if x != y && stiff(*a, *b, at) { join(&mut of, x, y); } }
    // What is next to nothing goes with whatever it has most to do with.
    loop {
        let mut on = vec![0usize; p.parts];
        for s in p.slots.iter().filter(|s| matches!(s.over, Zone::LegL | Zone::LegR)) { on[of[s.part as usize]] += 1; }
        let mut size = vec![0usize; p.parts];
        for (i, o) in of.iter().enumerate() { size[*o] += many[i]; }
        let leg: Vec<bool> = on.iter().zip(&size).map(|(n, all)| n * 2 > *all).collect();
        let all: Vec<usize> = (0..p.parts).filter(|o| size[*o] > 0).collect();
        // Too many of them: anything else goes before a leg, for whoever stands on one that does not bend falls like a post.
        let crowd = all.len() > MOST;
        let Some(&small) = all.iter().min_by_key(|o| (crowd && leg[**o], size[**o], **o)) else { break };
        if all.len() <= 1 || all.len() <= MOST && size[small] as f32 >= LEAST * p.slots.len() as f32 { break; }
        let mut by = vec![0usize; p.parts];
        for ((a, b), at) in &touch { let (x, y) = (of[*a as usize], of[*b as usize]); if x == small && y != small { by[y] += at.len(); } else if y == small && x != small { by[x] += at.len(); } }
        let to = all.iter().copied().filter(|o| *o != small).max_by_key(|o| (by[*o], size[*o], std::cmp::Reverse(*o))).expect("there are two");
        join(&mut of, to, small);
    }
    // From the one with its heart in it outwards, over whatever holds best.
    let mut heart = vec![0usize; p.parts];
    let mut legs = vec![(0usize, 0usize); p.parts];
    for s in &p.slots {
        let o = of[s.part as usize];
        heart[o] += match s.over { Zone::Heart => 4, Zone::Torso => 3, _ => 0 };
        legs[o] = (legs[o].0 + matches!(s.over, Zone::LegL | Zone::LegR) as usize, legs[o].1 + 1);
    }
    let first = (0..p.parts).filter(|o| legs[*o].1 > 0).max_by_key(|o| (heart[*o], legs[*o].1, std::cmp::Reverse(*o))).unwrap_or(0);
    // So much longer than it is thick, and it is slim.
    let runs = |lead: usize| {
        let turn = square(poses[0][lead].turn);
        let mut far = [(f32::MAX, f32::MIN); 3];
        for (i, _) in p.slots.iter().enumerate().filter(|(_, s)| s.part as usize == lead) { let q = turn.back(put(&poses[0], i as u16)); for (f, x) in far.iter_mut().zip([q.0, q.1, q.2]) { *f = (f.0.smaller(x), f.1.larger(x)); } }
        let long = far.map(|f| f.1 - f.0);
        let k = (0..3).max_by(|a, b| long[*a].against(&long[*b])).expect("three");
        (0..3).all(|j| j == k || long[k] > long[j] * SLIM).then(|| [v(1., 0., 0.), v(0., 1., 0.), v(0., 0., 1.)][k])
    };
    let lead = |o: usize| (0..p.parts).filter(|i| of[*i] == o).max_by_key(|i| (many[*i], std::cmp::Reverse(*i))).unwrap_or(0);
    let mut ids = vec![first];
    let mut bones = vec![Bone { lead: lead(first) as u16, on: None, joint: vec![], mid: R::ID, most: 0., least: 0., runs: runs(lead(first)), points: V::default(), leg: legs[first].0 * 2 > legs[first].1, up: turns[0][lead(first)].back(v(0., 0., 1.)) }];
    loop {
        let mut best: std::collections::BTreeMap<(usize, usize), Vec<(u16, u16)>> = Default::default();
        for ((a, b), at) in &touch {
            let (x, y) = (of[*a as usize], of[*b as usize]);
            if x == y { continue; }
            match (ids.iter().position(|i| *i == x), ids.iter().position(|i| *i == y)) {
                (Some(k), None) => best.entry((k, y)).or_default().extend(at),
                (None, Some(k)) => best.entry((k, x)).or_default().extend(at.iter().map(|p| (p.1, p.0))),
                _ => {}
            }
        }
        let Some(((on, o), pairs)) = best.into_iter().max_by_key(|((k, o), at)| (at.len(), std::cmp::Reverse((*k, *o)))) else { break };
        let (a, b) = (bones[on].lead as usize, lead(o));
        let ways: Vec<R> = turns.iter().map(|t| within(t[a], t[b])).collect();
        let (over, own) = (bones[on].runs, runs(b));
        let (mut least, mut points) = (0., V::default());
        let far = |m: R| ways.iter().map(|w| angle(within(m, *w)).0).fold(0f32, Alike::larger);
        let (mid, most) = ways.iter().map(|w| (*w, far(*w))).min_by(|a, b| a.1.against(&b.1)).expect("it stands somehow");
        let mut most = (most + GIVES).clamp(TURNS.0, TURNS.1);
        if let Some(own) = own {
            let ways: Vec<V> = turns.iter().map(|t| t[a].back(t[b].go(own))).collect();
            let far = |m: V| ways.iter().map(|w| between(m, *w).0).fold(0f32, Alike::larger);
            if let Some(over) = over {
                let bent = ways.iter().map(|w| between(over, *w).0).fold((f32::MAX, 0f32), |a, x| (a.0.smaller(x), a.1.larger(x)));
                (least, most) = ((bent.0 - GIVES).larger(0.), (bent.1 + GIVES).smaller(std::f32::consts::PI));
            } else {
                points = ways.iter().copied().min_by(|a, b| far(*a).against(&far(*b))).expect("it stands somehow");
                most = (far(points) + GIVES).clamp(TURNS.0, TURNS.1);
            }
        }
        let step = pairs.len().div_ceil(PAIRS);
        bones.push(Bone { lead: b as u16, on: Some(on), joint: pairs.into_iter().step_by(step).collect(), mid, most: most, least, runs: own, points, leg: legs[o].0 * 2 > legs[o].1 || bones[on].leg, up: turns[0][b].back(v(0., 0., 1.)) });
        ids.push(o);
    }
    // A part with no grains, or that touches nobody, goes with the first.
    let of: Vec<u8> = of.iter().map(|o| ids.iter().position(|i| i == o).unwrap_or(0) as u8).collect();
    Frame { of, bones }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Figure; 14] = [Figure::Bonehand, Figure::Ironhand, Figure::Husk, Figure::Warden, Figure::Cutpurse, Figure::Golem, Figure::Clockwork, Figure::Gob, Figure::Rat, Figure::Louse, Figure::Stoat, Figure::Harrier, Figure::Slime, Figure::Olm];

    /// `cargo test --release -p gem_matter --lib bones -- --nocapture`
    #[test]
    fn every_creature_has_bones_that_hang_together() {
        for f in ALL {
            let (p, b) = (plan(f), frame(f));
            let n = |k: usize| p.slots.iter().filter(|s| b.of[s.part as usize] as usize == k).count();
            println!("{f:?}: {} parts, {} grains", p.parts, p.slots.len());
            for (k, o) in b.bones.iter().enumerate() {
                let mut z = [0; Zone::COUNT];
                for s in p.slots.iter().filter(|s| b.of[s.part as usize] as usize == k) { z[s.zone as usize] += 1; }
                let most = Zone::ALL.into_iter().max_by_key(|q| z[*q as usize]).unwrap();
                println!("  {k}: {most:?} {} grains on {:?} leg {} slim {} turns {:.2} to {:.2}", n(k), o.on, o.leg, o.runs.is_some(), o.least, o.most);
            }
            assert!((1..=MOST).contains(&b.bones.len()) && b.of.len() == p.parts);
            assert!(b.bones[0].on.is_none() && b.bones.iter().enumerate().skip(1).all(|(k, o)| o.on.is_some_and(|a| a < k) && !o.joint.is_empty()), "{f:?}");
            assert!((0..b.bones.len()).all(|k| n(k) > 0), "{f:?} has a bone of nothing");
        }
    }
    #[test]
    fn whoever_goes_on_two_legs_has_knees() {
        for f in [Figure::Bonehand, Figure::Ironhand, Figure::Warden, Figure::Cutpurse] { let n = frame(f).bones.iter().filter(|b| b.leg).count(); assert!(n >= 4, "{f:?} has {n} bones in its legs"); }
    }
    #[test]
    fn a_turn_is_as_far_as_it_goes() {
        for a in [0.01f32, 0.5, 1.5, 3.0] { for r in [yaw(a), pitch(a), roll(a)] { let (b, n) = angle(r); assert!((a - b).abs() < 2e-3, "{a} {b}"); assert!((n.len() - 1.).abs() < 1e-3); assert!((r.go(n) - n).len() < 2e-3); } }
    }
}
