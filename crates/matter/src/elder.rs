//! The elder trees: a handful on the whole land, older than anything else on it. Each is one body like any other tree, only so big
//! that one walks in among its roots. Its foot is put together out of shapes, its crown is grown (`grow`, `tree`). In the cracks of the bark lives what shines (`Stuff::Glimmer`).

use crate::same::Same;
use crate::same::Alike;
use crate::slow::breath;
use crate::Figure;
use crate::palette::*;
use crate::grain::Blueprint;
use crate::grow::{self, Colonize, Dice, Skeleton, colonize};
use crate::sdf::{Model, Shape::{Ball, Cyl}};
use crate::space::*;
use crate::tree::{Bark, Leaves, lay, masses};
use crate::{NONE as NOBODY, Plan, Slot, Stuff, Zone};
use std::f32::consts::TAU;
use std::sync::OnceLock;

const CROWN: Ramp = &[0x10231f, 0x1a3d2c, 0x2b5f35, 0x4b883b, 0x8ab548, 0xdfe37e];
const HANGS: Ramp = &[0x1c2a26, 0x2f4738, 0x4c6a48, 0x73905a, 0xa3b877, 0xd4dda2];
const CAP: Ramp = &[0x1d3a40, 0x2f6b68, 0x60bea8, 0x9de8cf, 0xe8fff0];
/// How the bark of one shines, in its cracks.
const LIGHT: [u8; 3] = [186, 240, 132];

fn polar(a: f32, r: f32, z: f32) -> V { v(a.cosine() * r, a.sine() * r, z) }
/// Which elder a figure is, if it is one.
pub fn is(f: Figure) -> bool { matches!(f, Figure::ElderBroad) }

/// Bark in long ropes that wind about each other, dark between them.
fn ropes(p: V, n: f32) -> f32 { (p.1.arctangent2(p.0) * n + (p.2 * 1.9).sine() * 1.1 + (p.2 * 5.1).sine() * 0.3).sine() }
fn trunk_bark(p: V) -> f32 { let k = ropes(p, 11.); if k > 0.62 { 0.9 } else if k < -0.55 { -1.5 } else { ((p.2 * 23.).sine() * 0.35).round() * 0.6 } }
fn root_bark(p: V) -> f32 { let k = ropes(p, 5.); if k > 0.6 { 0.8 } else if k < -0.6 { -1.2 } else { 0. } }
/// Only down in the cracks, and not in all of them, nor all the way.
fn cracked(p: V) -> bool { ropes(p, 11.) < -0.95 && ((p.1.arctangent2(p.0) * 3.).sine() + (p.2 * 1.3 + p.0 * 2.).sine()) > 0.75 && (p.2 * 7. + p.0 * 9.).sine() > -0.6 }
fn root_cracked(p: V) -> bool { ropes(p, 5.) < -0.97 && (p.2 * 2.7 + p.0 * 3.).sine() > 0.6 && (p.2 * 11.).sine() > -0.4 }
/// A drop of it here and there in what hangs.
fn beaded(p: V) -> bool { (p.2 * 31.).sine() > 0.93 && (p.2 * 3.7).sine() > 0.4 }
static VEINS: Seam = Seam { runs: cracked, rgb: LIGHT, stuff: Stuff::Glimmer, glow: 190 };
static ROOT_VEINS: Seam = Seam { runs: root_cracked, rgb: LIGHT, stuff: Stuff::Glimmer, glow: 170 };
static BEADS: Seam = Seam { runs: beaded, rgb: LIGHT, stuff: Stuff::Glimmer, glow: 150 };
fn lined(p: V) -> bool { (p.2 * 9. + p.0 * 6.).sine() * (p.1 * 14. + p.2 * 5.).sine() > 0.72 }
static LINING: Seam = Seam { runs: lined, rgb: LIGHT, stuff: Stuff::Glimmer, glow: 200 };
/// What one of them is like.
struct Shape { /// Of the trunk at the waist.
    thick: f32, roots: usize, /// Which of the roots goes over in an arch that is walked under.
    arch: usize }
const BROAD: Shape = Shape { thick: 1.2, roots: 9, arch: 2 };

fn some(i: usize, k: u32) -> f32 { hash(i as u32 * 13 + k * 7919 + 5) }

/// How many places something hangs from.
const STRANDS: usize = 40;

/// The wood of its crown, grown from the top of the trunk into the room there is: masses with sky between them.
fn bones(f: Figure) -> &'static Skeleton {
    static ALL: OnceLock<Skeleton> = OnceLock::new();
    let _ = f;
    ALL.get_or_init(|| {
        let mut d = Dice::new(977);
        let mut s = Skeleton::default();
        let mut on = s.add(v(0.1, 0.12, 2.9), crate::grow::NONE);
        for k in 0..6 { on = s.add(v(0.1 - 0.035 * k as f32, 0.12 + 0.012 * k as f32, 3.12 + 0.22 * k as f32), on); }
        let turn = d.roll();
        let mut of = vec![];
        for i in 0..9 { let r = d.between(1.15, 1.5); of.push((grow::polar(turn + (i as f32 + d.off(0.25)) / 9., d.between(3.7, 4.9), d.between(5., 6.3)), v(r, r, r * 0.55))); }
        for i in 0..6 { let r = d.between(1.1, 1.45); of.push((grow::polar(turn + 0.08 + (i as f32 + d.off(0.25)) / 6., d.between(2., 3.1), d.between(6.9, 7.9)), v(r, r, r * 0.6))); }
        for i in 0..3 { let r = d.between(1., 1.35); of.push((grow::polar(turn + i as f32 / 3., d.between(0.6, 1.3), d.between(8.5, 9.1)), v(r, r, r * 0.6))); }
        let room = masses(&mut d, &of, 62);
        colonize(&mut s, &room, Colonize { step: 0.22, kills: 0.48, feels: 12., up: v(0., 0., 0.04), keeps: 0.4, from: 3, most: 3200 });
        s.thicken(1.);
        let twig = TOP / (s.nodes[0].tips as f32).sqrt();
        s.relocate().smooth(2).sag(0.004).thicken(twig);
        s
    })
}
/// How thick the trunk is where the crown grows out of it.
const TOP: f32 = 0.84;
const BARK: Bark = Bark { ramp: WOOD, twig: WOOD, ridges: 8., deep: 0.16, birch: false, flare: 0., high: 0., big: 1.5 };
const LEAVES: Leaves = Leaves { ramp: CROWN, apart: 0.56, wide: (0.45, 0.85), flat: 0.6, tufts: 9, each: 9, tuft: 0.25, hang: -0.14, big: 2., on: 6, flowers: 0 };
/// Boughs that are parts of their own, at most.
const PARTS: usize = 24;

/// Roots and trunk are put together, for one of them is a gate; the crown is grown; and the two are one body.
pub(crate) async fn blueprint(f: Figure) -> Blueprint {
    let foot = crate::grain::sculpted(f).await;
    let parts = crate::grain::foot_at_rest(&foot, f);
    let bones = bones(f).clone();
    breath().await;
    let t = lay(977, bones, BARK, Some(LEAVES));
    breath().await;
    let nodes = &t.bones.nodes;
    let each = nodes.iter().map(|n| n.bough as usize).max().unwrap_or(0).div_ceil(PARTS).max(1);
    // The first part is all that was put together, the second the stem, and then come the boughs.
    let part = |bough: u16| if bough == 0 { 1 } else { (bough as usize - 1) / each + 2 };
    let mut rest = vec![V::default(), nodes[0].at];
    for n in nodes { if part(n.bough) == rest.len() { rest.push(nodes[n.from as usize].at); } }
    let Plan { slots, mut near, grain, .. } = foot.plan;
    let mut slots: Vec<Slot> = slots.into_iter().map(|s| { let p = &parts[s.part as usize]; Slot { part: 0, at: p.put(s.at), normal: p.turn.go(s.normal), ..s } }).collect();
    let n = slots.len();
    slots.extend(t.laid.iter().map(|g| { let k = part(nodes[g.node as usize].bough); let zone = if g.zone == Zone::Heart { Zone::Torso } else { g.zone }; Slot { part: k as u16, at: g.at - rest[k], normal: g.normal, rgb: g.rgb, stuff: g.stuff, glow: 0, zone, worn: false, over: zone, core: g.core, big: g.big, thin: g.thin } }));
    near.extend(t.near.iter().map(|o| o.map(|j| if j == NOBODY { NOBODY } else { j + n as u16 })));
    // The stem holds on to the trunk all round, and what hangs from a bough to that bough.
    let free = |near: &Vec<[u16; 6]>, i: usize| near[i].iter().position(|j| *j == NOBODY);
    let tie = |near: &mut Vec<[u16; 6]>, a: usize, b: usize| if let (Some(i), Some(j)) = (free(near, a), free(near, b)) { if !near[a].contains(&(b as u16)) { near[a][i] = b as u16; near[b][j] = a as u16; } };
    let all: Vec<V> = slots.iter().map(|s| s.at + rest[s.part as usize]).collect();
    let reach = |near: &mut Vec<[u16; 6]>, i: usize, on: std::ops::Range<usize>, most: f32| {
        if free(near, i).is_none() { return; }
        let best = on.filter(|j| slots[*j].stuff == Stuff::Wood && free(near, *j).is_some()).map(|j| { let d = all[j] - all[i]; (d.dot(d), j) }).min_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        if let Some((_, j)) = best.filter(|b| b.0 < most * most) { tie(near, i, j); }
    };
    let stem: Vec<usize> = (n..all.len()).filter(|i| slots[*i].part == 1 && slots[*i].stuff == Stuff::Wood && (3.3..3.9).contains(&all[*i].2)).step_by(2).collect();
    for i in stem { reach(&mut near, i, 0..n, 0.5); }
    // The top of each strand: whatever of it has nothing of its own over it.
    let hangs: Vec<usize> = (0..n).filter(|i| slots[*i].stuff == Stuff::Creeper && all[*i].2 > 2.).collect();
    // Before they were hung up they were tied to the nearest of the trunk, so that nothing was loose: that goes.
    for &i in &hangs { for k in 0..6 { let j = near[i][k] as usize; if j < n && slots[j].stuff == Stuff::Wood { near[i][k] = NOBODY; for o in &mut near[j] { if *o as usize == i { *o = NOBODY; } } } } }
    let tops: Vec<usize> = hangs.iter().copied().filter(|i| near[*i].iter().all(|j| *j == NOBODY || all[*j as usize].2 <= all[*i].2 + 0.01)).collect();
    for i in tops { reach(&mut near, i, n..all.len(), 1.); }
    breath().await;
    whole(&mut near, &all);
    let size = all.iter().fold((0f32, 0f32), |a, p| (a.0.larger(p.0.hypotenuse(p.1)), a.1.larger(p.2)));
    let thin = crate::thin::mixed(&slots.iter().map(|s| (!s.core).then_some(s.part)).collect::<Vec<_>>());
    Blueprint { plan: Plan { slots, parts: rest.len(), size: (size.0 * 2., size.1), grain, flame: None, near, of: vec![], sections: vec![], thin }, rest }
}
/// Whatever is still loose is tied to the nearest that is not, and holes in the lists are closed.
fn whole(near: &mut [[u16; 6]], at: &[V]) {
    for o in near.iter_mut() { o.sort_by_key(|j| *j == NOBODY); }
    let mut seen = vec![false; at.len()];
    fn flood(near: &[[u16; 6]], seen: &mut [bool], from: usize) { let mut todo = vec![from]; seen[from] = true; while let Some(i) = todo.pop() { for j in near[i] { if j != NOBODY && !std::mem::replace(&mut seen[j as usize], true) { todo.push(j as usize); } } } }
    flood(near, &mut seen, 0);
    for i in 0..at.len() {
        if seen[i] || near[i][5] != NOBODY { continue; }
        let best = (0..at.len()).filter(|j| seen[*j] && near[*j][5] == NOBODY).map(|j| { let d = at[j] - at[i]; (d.dot(d), j) }).min_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        let Some((_, j)) = best else { return };
        for (a, b) in [(i, j), (j, i)] { let k = near[a].iter().position(|o| *o == NOBODY).unwrap(); near[a][k] = b as u16; }
        flood(near, &mut seen, i);
    }
}

pub fn build(m: &mut Model, f: Figure) {
    let s = BROAD;
    let bark = mt(WOOD, -0.3).pat(trunk_bark).seam(&VEINS).of(Stuff::Wood).big(1.5);
    let root = mt(WOOD, -0.2).pat(root_bark).seam(&ROOT_VEINS).of(Stuff::Wood).big(1.5);
    let r = s.thick;
    // The trunk leans one way and then the other, and has a waist.
    let line = [(v(0., 0., -0.2), r * 1.45), (v(0.06, -0.05, 1.1), r * 1.05), (v(0.16, 0.08, 2.3), r * 0.9), (v(0.05, 0.14, 3.5), r * 0.74)];
    m.on(Zone::Heart).limb(bark, line[0].0, line[1].0, line[0].1, line[1].1);
    m.join_limb(0.3, bark, line[1].0, line[2].0, line[1].1, line[2].1);
    m.on(Zone::Torso).join_limb(0.3, bark, line[2].0, line[3].0, line[2].1, line[3].1);
    // Roots: thin walls that come down off the trunk, run out over the ground and go under.
    m.on(Zone::Heart);
    for i in (0..s.roots).filter(|i| *i != s.arch) {
        let a = (i as f32 + 0.35 * some(i, 1)) * TAU / s.roots as f32;
        let (far, turn, high) = (3.1 + 1.7 * some(i, 2), (some(i, 3) - 0.5) * 0.9, 1.3 + 0.8 * some(i, 4));
        let p = [polar(a, r * 0.75, high), polar(a + turn * 0.25, r + 0.75, high * 0.48), polar(a + turn * 0.6, r + far * 0.48, 0.24 + 0.1 * high), polar(a + turn, r + far, -0.16)];
        m.join_limb(0.35, root, p[0], p[1], 0.34, 0.3).join_limb(0.12, root, p[1], p[2], 0.3, 0.25).join_limb(0.1, root, p[2], p[3], 0.25, 0.12);
        // Down to the ground, so that it is a wall and no bridge.
        m.join_limb(0.2, root, polar(a, r * 0.9, 0.3), polar(a + turn * 0.6, r + far * 0.48, 0.02), 0.42, 0.24);
    }
    // One goes over whoever walks there.
    let a = s.arch as f32 * TAU / s.roots as f32;
    let p = [polar(a, r * 0.6, 2.35), polar(a + 0.1, r + 1.1, 2.75), polar(a + 0.16, r + 2.4, 2.45), polar(a + 0.12, r + 3.3, 1.3), polar(a + 0.06, r + 3.7, -0.2)];
    for (k, w) in p.windows(2).enumerate() { let t = [0.36, 0.33, 0.3, 0.3, 0.34]; m.join_limb(0.2, root, w[0], w[1], t[k], t[k + 1]); }
    // Behind it the trunk is open: a cleft as high as a door, and what lives in the bark is thick on its walls.
    m.cut(mt(WOOD, -1.4).seam(&LINING).of(Stuff::Wood).big(1.5), Ball(v(0.85, 0.46, 1.25)), polar(a, r * 1.05, 0.85));
    // What hangs from its boughs.
    let moss = mt(HANGS, 0.2).of(Stuff::Creeper).seam(&BEADS).thin().big(1.2);
    m.on(Zone::Loose);
    let mut last: Vec<V> = vec![];
    for (n, at) in bones(f).nodes.iter().enumerate().filter(|(_, n)| (0.05..0.34).contains(&n.r) && n.at.2 < 7.4 && n.at.0.hypotenuse(n.at.1) > 1.5).map(|(i, n)| (i, n.at - v(0., 0., n.r * 0.6))) {
        if last.len() >= STRANDS || last.iter().any(|o| (*o - at).len() < 0.85) { continue; }
        last.push(at);
        for k in 0..4 {
            let i = n * 4 + k;
            let from = at + v((some(i, 60) - 0.5) * 0.5, (some(i, 61) - 0.5) * 0.5, 0.05);
            let long = (0.5 + 1.7 * some(i, 64) * some(n, 65)).smaller(from.2 - 2.1);
            let to = from + v((some(i, 62) - 0.5) * 0.14, (some(i, 63) - 0.5) * 0.14, -long);
            if k == 0 { m.limb(moss, from, to, 0.05, 0.02); } else { m.join_limb(0., moss, from, to, 0.05, 0.02); }
        }
    }
    // Shelves of fungus up one side of it, where the rain runs down.
    let cap = mat(CAP).glow(0.5).of(Stuff::Fungus);
    m.on(Zone::Loose);
    for i in 0..8 { let (a, z) = (3.9 + 0.75 * some(i, 70), 0.75 + 0.27 * i as f32); let w = 0.13 + 0.13 * some(i, 71); m.put(cap, Cyl(w, 0.035, 0.02), polar(a, r * (1.12 - 0.05 * z), z)); }
}
