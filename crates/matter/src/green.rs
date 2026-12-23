//! What stands rooted in the open: trees, bushes, what is left of a tree and what lies beside it. A tree is one body like any
//! other: it hangs on its foot (`Zone::Heart`), and whatever is cut off that comes down. Their grains are coarser than anybody
//! else's, for there is a great deal of them.

use crate::Figure;
use crate::palette::*;
use crate::sdf::{Model, Shape::{Cone, Cyl}, ball};
use crate::space::*;
use crate::{Stuff, Zone};
use std::f32::consts::TAU;

fn polar(a: f32, r: f32, z: f32) -> V { v(a.cos() * r, a.sin() * r, z) }

const LEAF: Ramp = &[0x16231d, 0x22402a, 0x35602f, 0x568337, 0x86a845, 0xc4d272];
const NEEDLE: Ramp = &[0x101f22, 0x193430, 0x25503f, 0x3a6f4c, 0x67945a, 0xa4bf7c];
const PALE: Ramp = &[0x1f2a1c, 0x3a5228, 0x5f7f35, 0x8fae48, 0xc0cf66, 0xeef0a0];
const BIRCH: Ramp = &[0x3a3238, 0x6d6468, 0xa39c98, 0xcfc9bd, 0xeeeadb, 0xffffff];

/// How much bigger its grains are than those of what walks.
pub fn coarse(f: Figure) -> f32 { match f { Figure::Oak | Figure::Pine | Figure::Birch => 1.9, Figure::Bush => 1.5, Figure::Stump | Figure::Log => 1.4,
    Figure::ElderBroad => 1.8, _ => 1. } }
/// How far the wind takes the top of it, for each unit of height squared; 0 for what is no plant.
pub fn sways(f: Figure) -> f32 { match f { Figure::Oak => 0.0045, Figure::Pine => 0.0035, Figure::Birch => 0.0075, Figure::Bush => 0.02,
    Figure::ElderBroad => 0.0009, _ => 0. } }
/// From how much further off than another thing it is seen as finely.
pub fn looms(f: Figure) -> f32 { if crate::elder::is(f) { 2.4 } else { 1. } }
/// Whether it is a tree that stands.
pub fn is_tree(f: Figure) -> bool { matches!(f, Figure::Oak | Figure::Pine | Figure::Birch) }
/// Where a trunk is cut: what begins below it is the stump.
pub const CUT: f32 = 0.42;

/// Leaves catch the light here and there.
fn dapple(p: V) -> f32 { let s = (p.0 * 11.).sin() * (p.1 * 13. + 1.).sin() + (p.2 * 12. + p.0 * 5.).sin(); if s > 0.9 { 0.8 } else if s < -0.9 { -0.8 } else { 0. } }
fn bark(p: V) -> f32 { if ((p.0 + p.1) * 40. + (p.2 * 9.).sin() * 2.).sin() > 0.4 { -0.8 } else { 0.2 } }
fn bands(p: V) -> f32 { if (p.2 * 17. + (p.0 * 21.).sin()).sin() > 0.72 { -2.6 } else { 0. } }

fn foot(m: &mut Model, wood: Mat, r: f32, roots: usize) {
    m.on(Zone::Heart).limb(wood, V::default(), v(0., 0., CUT), r * 1.35, r);
    for i in 0..roots { let a = i as f32 * TAU / roots as f32 + 0.5; m.join_limb(0.05, wood, polar(a, r * 0.6, 0.16), polar(a, r * 2.6, -0.02), r * 0.5, r * 0.2); }
}
fn clump(m: &mut Model, leaf: Mat, at: V, r: f32) { m.on(Zone::Loose).put(leaf, ball(r, r, r * 0.74), at); }

pub fn build(m: &mut Model, f: Figure) {
    let wood = mt(WOOD, -0.4).pat(bark).of(Stuff::Wood);
    match f {
        Figure::Oak => {
            foot(m, wood, 0.2, 5);
            m.on(Zone::Torso).limb(wood, v(0., 0., CUT), v(0., 0., 1.7), 0.2, 0.14);
            let leaf = mt(LEAF, 0.3).pat(dapple).of(Stuff::Leaf);
            // Evenly round it: what leans further out than its trunk is wide goes over at the first cut (`shards::weakest`).
            let tops = [(0.4, 0.62, 2.1, 0.62), (1.66, 0.58, 2.7, 0.62), (2.91, 0.64, 2.25, 0.64), (4.17, 0.6, 2.0, 0.6), (5.43, 0.6, 2.55, 0.62)];
            for (i, (a, d, h, r)) in tops.into_iter().enumerate() {
                let to = polar(a, d, h);
                m.on(if i % 2 == 0 { Zone::ArmL } else { Zone::ArmR }).limb(wood, v(0., 0., 1.2 + 0.09 * i as f32), to, 0.09, 0.04);
                clump(m, leaf.up(if i > 2 { 0.4 } else { 0. }), to, r);
            }
            clump(m, leaf, v(0., 0., 2.6), 0.62);
        }
        Figure::Birch => {
            let white = mat(BIRCH).pat(bands).of(Stuff::Wood);
            foot(m, white.up(-1.), 0.15, 4);
            m.on(Zone::Torso).limb(white, v(0., 0., CUT), v(0., 0., 2.9), 0.15, 0.06);
            let leaf = mt(PALE, 0.1).pat(dapple).of(Stuff::Leaf);
            for (i, (a, d, h, r)) in [(0.8, 0.38, 1.95, 0.38), (3.94, 0.38, 2.3, 0.38), (2.37, 0.34, 2.55, 0.4), (5.51, 0.34, 2.85, 0.4)].into_iter().enumerate() {
                let to = polar(a, d, h);
                m.on(if i % 2 == 0 { Zone::ArmL } else { Zone::ArmR }).limb(white, v(0., 0., h - 0.45), to, 0.045, 0.025);
                clump(m, leaf, to, r);
            }
            clump(m, leaf.up(0.4), v(0., 0., 3.3), 0.32);
        }
        Figure::Pine => {
            foot(m, wood.up(-0.4), 0.16, 4);
            m.on(Zone::Torso).limb(wood.up(-0.4), v(0., 0., CUT), v(0., 0., 3.7), 0.16, 0.04);
            let leaf = mt(NEEDLE, 0.).pat(dapple).of(Stuff::Leaf);
            // Skirts, one over the other.
            for i in 0..5 { let (k, i) = (i as f32 / 4., i as f32); m.on(Zone::Loose).put(leaf.up(k * 0.5), Cone(0.92 - 0.6 * k, 0.16 - 0.13 * k, 0.42 - 0.06 * k), v(0., 0., 1.85 + 0.52 * i)); }
        }
        Figure::Bush => {
            m.on(Zone::Heart).limb(wood, V::default(), v(0., 0., 0.3), 0.07, 0.05);
            let leaf = mt(LEAF, 0.1).pat(dapple).of(Stuff::Leaf);
            for (a, d, h, r) in [(0.3, 0.2, 0.42, 0.36), (2.4, 0.24, 0.36, 0.34), (4.4, 0.2, 0.5, 0.36)] { let to = polar(a, d, h); m.on(Zone::Torso).limb(wood, v(0., 0., 0.12), to, 0.04, 0.03); clump(m, leaf, to, r); }
            // Berries.
            for i in 0..7 { let a = i as f32 * 2.4; let p = polar(a, 0.44, 0.4 + 0.07 * (i % 3) as f32); m.on(Zone::Loose).put(mt(RED, 1.).of(Stuff::Leaf), ball(0.045, 0.045, 0.045), p); }
        }
        Figure::Stump => {
            foot(m, wood, 0.2, 5);
            m.on(Zone::Torso).put(mt(WOOD, 1.4).of(Stuff::Wood).pat(|p| if (p.0.hypot(p.1) * 90.).sin() > 0.3 { -1. } else { 0. }), Cyl(0.17, 0.03, 0.01), v(0., 0., CUT + 0.17));
        }
        // It lies along the way it faces.
        _ => {
            let r = 0.19;
            m.on(Zone::Heart).limb(wood, v(0., -1.15, r), v(0., 1.15, r * 0.85), r, r * 0.8);
            for (y, a) in [(-0.3, 0.5), (0.5, -0.6), (0.9, 0.9)] { m.on(Zone::Torso).limb(wood, v(0., y, r), v(a * 0.5, y + 0.16, r + 0.22), 0.05, 0.03); }
        }
    }
}
