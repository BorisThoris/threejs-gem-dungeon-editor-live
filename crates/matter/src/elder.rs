//! The elder trees: a handful on the whole land, older than anything else on it. Each is one body like any other tree, only so big
//! that one walks in among its roots. Its bark is as fine as furniture, for it is stood in front of; its leaves are coarse, for
//! nobody is ever near them (`Mat::big`). In the cracks of the bark lives what shines (`Stuff::Glimmer`).

use crate::Figure;
use crate::palette::*;
use crate::sdf::{Model, Shape::{Ball, Cyl}, ball};
use crate::space::*;
use crate::{Stuff, Zone};
use std::f32::consts::TAU;

const CROWN: Ramp = &[0x10231f, 0x1a3d2c, 0x2b5f35, 0x4b883b, 0x8ab548, 0xdfe37e];
const HANGS: Ramp = &[0x1c2a26, 0x2f4738, 0x4c6a48, 0x73905a, 0xa3b877, 0xd4dda2];
const CAP: Ramp = &[0x1d3a40, 0x2f6b68, 0x60bea8, 0x9de8cf, 0xe8fff0];
/// How the bark of one shines, in its cracks.
const LIGHT: [u8; 3] = [186, 240, 132];

fn polar(a: f32, r: f32, z: f32) -> V { v(a.cos() * r, a.sin() * r, z) }
/// Which elder a figure is, if it is one.
pub fn is(f: Figure) -> bool { matches!(f, Figure::ElderBroad) }

/// Bark in long ropes that wind about each other, dark between them.
fn ropes(p: V, n: f32) -> f32 { (p.1.atan2(p.0) * n + (p.2 * 1.9).sin() * 1.1 + (p.2 * 5.1).sin() * 0.3).sin() }
fn trunk_bark(p: V) -> f32 { let k = ropes(p, 11.); if k > 0.62 { 0.9 } else if k < -0.55 { -1.5 } else { ((p.2 * 23.).sin() * 0.35).round() * 0.6 } }
fn root_bark(p: V) -> f32 { let k = ropes(p, 5.); if k > 0.6 { 0.8 } else if k < -0.6 { -1.2 } else { 0. } }
/// Only down in the cracks, and not in all of them, nor all the way.
fn cracked(p: V) -> bool { ropes(p, 11.) < -0.95 && ((p.1.atan2(p.0) * 3.).sin() + (p.2 * 1.3 + p.0 * 2.).sin()) > 0.75 && (p.2 * 7. + p.0 * 9.).sin() > -0.6 }
fn root_cracked(p: V) -> bool { ropes(p, 5.) < -0.97 && (p.2 * 2.7 + p.0 * 3.).sin() > 0.6 && (p.2 * 11.).sin() > -0.4 }
/// A drop of it here and there in what hangs.
fn beaded(p: V) -> bool { (p.2 * 31.).sin() > 0.93 && (p.2 * 3.7).sin() > 0.4 }
static VEINS: Seam = Seam { runs: cracked, rgb: LIGHT, stuff: Stuff::Glimmer, glow: 190 };
static ROOT_VEINS: Seam = Seam { runs: root_cracked, rgb: LIGHT, stuff: Stuff::Glimmer, glow: 170 };
static BEADS: Seam = Seam { runs: beaded, rgb: LIGHT, stuff: Stuff::Glimmer, glow: 150 };
fn lined(p: V) -> bool { (p.2 * 9. + p.0 * 6.).sin() * (p.1 * 14. + p.2 * 5.).sin() > 0.72 }
static LINING: Seam = Seam { runs: lined, rgb: LIGHT, stuff: Stuff::Glimmer, glow: 200 };
/// Lit in patches, as light falls through more leaves.
fn dapple(p: V) -> f32 { let s = (p.0 * 5.1).sin() * (p.1 * 6.3 + 1.).sin() + (p.2 * 5.7 + p.0 * 2.3).sin() + 0.5 * (p.1 * 17. + p.2 * 13.).sin(); if s > 0.85 { 0.9 } else if s < -0.8 { -0.9 } else { 0. } }

/// What one of them is like.
struct Shape { /// Of the trunk at the waist, and how high it is to the first bough.
    thick: f32, clear: f32, /// How many boughs, how far out they go and how much they rise.
    boughs: usize, out: f32, rise: f32, /// The size of a cloud of leaves.
    cloud: f32, roots: usize, /// Which of the roots goes over in an arch that is walked under.
    arch: usize }
const BROAD: Shape = Shape { thick: 1.2, clear: 4., boughs: 7, out: 4.7, rise: 2.2, cloud: 1.55, roots: 9, arch: 2 };

fn some(i: usize, k: u32) -> f32 { hash(i as u32 * 13 + k * 7919 + 5) }

pub fn build(m: &mut Model, _f: Figure) {
    let s = BROAD;
    let bark = mt(WOOD, -0.3).pat(trunk_bark).seam(&VEINS).of(Stuff::Wood);
    let root = mt(WOOD, -0.2).pat(root_bark).seam(&ROOT_VEINS).of(Stuff::Wood);
    let bough = mt(WOOD, -0.6).pat(root_bark).of(Stuff::Wood);
    let r = s.thick;
    // The trunk leans one way and then the other, and has a waist.
    let line = [(v(0., 0., -0.2), r * 1.45), (v(0.06, -0.05, 1.1), r * 1.05), (v(0.16, 0.08, 2.3), r * 0.9), (v(0.02, 0.18, s.clear + 0.5), r * 0.86), (v(-0.2, 0.05, s.clear + 2.2), r * 0.5), (v(-0.1, -0.1, s.clear + 4.), r * 0.22)];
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
    m.cut(mt(WOOD, -1.4).seam(&LINING).of(Stuff::Wood), Ball(v(0.85, 0.46, 1.25)), polar(a, r * 1.05, 0.85));
    // The leader, and boughs that rest on nothing.
    m.on(Zone::Torso).limb(bough, line[3].0, line[4].0, line[3].1, line[4].1).join_limb(0.2, bough, line[4].0, line[5].0, line[4].1, line[5].1);
    let leaf = mt(CROWN, 0.1).pat(dapple).of(Stuff::Leaf).big(2.5).rough(1.1);
    let moss = mt(HANGS, 0.2).of(Stuff::Creeper).seam(&BEADS).thin().big(1.35);
    let mut strands: Vec<(V, f32)> = vec![];
    let mut clouds: Vec<(V, f32, f32)> = vec![];
    for i in 0..s.boughs {
        let a = (i as f32 + 0.3 * some(i, 11)) * TAU / s.boughs as f32 + 0.3;
        let low = s.clear + 0.15 + 0.9 * some(i, 12);
        let far = s.out * (0.86 + 0.28 * some(i, 13));
        let bend = (some(i, 14) - 0.5) * 0.7;
        let p = [v(0.02, 0.15, low), polar(a, far * 0.36, low + 0.75), polar(a + bend * 0.6, far * 0.7, low + s.rise * 0.62), polar(a + bend, far, low + s.rise)];
        m.on(if i % 2 == 0 { Zone::ArmL } else { Zone::ArmR }).limb(bough, p[0], p[1], 0.42, 0.33).join_limb(0.1, bough, p[1], p[2], 0.33, 0.22).join_limb(0.08, bough, p[2], p[3], 0.22, 0.1);
        for (k, to) in [(0, -0.5), (1, 0.5)] {
            let q = polar(a + bend * 0.6 + to, far * (0.88 + 0.16 * some(i, 20 + k)), low + s.rise * (0.8 + 0.35 * some(i, 22 + k)));
            m.join_limb(0.06, bough, p[2], q, 0.16, 0.06);
            clouds.push((q + v(0., 0., 0.25), s.cloud * (0.62 + 0.25 * some(i, 24 + k)), i as f32 * 0.07));
            strands.push((q, 1.));
        }
        clouds.push((p[3] + v(0., 0., 0.35), s.cloud * (0.85 + 0.25 * some(i, 15)), 0.));
        for k in 0..5 { let t = 0.25 + 0.17 * k as f32; let on = if t < 0.5 { p[1].lerp(p[2], t * 2.) } else { p[2].lerp(p[3], t * 2. - 1.) }; strands.push((on, 0.7 + 0.6 * some(i * 5 + k, 30))); }
    }
    // Over all of it.
    for i in 0..5 { let a = i as f32 * TAU / 5. + 0.9; clouds.push((polar(a, s.out * 0.46, s.clear + s.rise + 1.75 + 0.5 * some(i, 40)), s.cloud * (0.95 + 0.2 * some(i, 41)), 0.4)); }
    clouds.push((v(-0.1, 0., s.clear + s.rise + 2.9), s.cloud * 1.1, 0.7));
    m.on(Zone::Loose);
    for (n, (at, r, up)) in clouds.iter().enumerate() {
        let leaf = leaf.up(*up);
        m.put(leaf, Ball(v(*r, *r, *r * 0.6)), *at);
        // Its edge is made of smaller ones.
        for k in 0..6 { let a = k as f32 * TAU / 6. + n as f32; let q = r * (0.36 + 0.18 * some(n * 7 + k, 50)); m.join(0.12, leaf, ball(q, q, q * 0.72), *at + polar(a, r * 0.82, r * (0.22 * some(n * 7 + k, 51) - 0.2))); }
    }
    for (n, (at, long)) in strands.iter().enumerate() {
        for k in 0..4 {
            let i = n * 4 + k;
            let from = *at + v((some(i, 60) - 0.5) * 0.7, (some(i, 61) - 0.5) * 0.7, 0.05);
            let to = from + v((some(i, 62) - 0.5) * 0.12, (some(i, 63) - 0.5) * 0.12, -long * (0.55 + 1.1 * some(i, 64)));
            if k == 0 { m.limb(moss, from, to, 0.05, 0.02); } else { m.join_limb(0., moss, from, to, 0.05, 0.02); }
        }
    }
    // Shelves of fungus up one side of it, where the rain runs down.
    let cap = mat(CAP).glow(0.5).of(Stuff::Fungus);
    m.on(Zone::Loose);
    for i in 0..8 { let (a, z) = (3.9 + 0.75 * some(i, 70), 0.75 + 0.27 * i as f32); let w = 0.13 + 0.13 * some(i, 71); m.put(cap, Cyl(w, 0.035, 0.02), polar(a, r * (1.12 - 0.05 * z), z)); }
}
