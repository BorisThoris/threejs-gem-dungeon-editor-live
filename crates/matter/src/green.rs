//! What is left of a tree and what lies beside it; trees and bushes themselves are grown (`tree`). A tree is one body like any
//! other: it hangs on its foot (`Zone::Heart`), and whatever is cut off that comes down. Their grains are coarser than anybody
//! else's, for there is a great deal of them.

use crate::same::Same;
use crate::Figure;
use crate::palette::*;
use crate::sdf::{Model, Shape::Cyl};
use crate::space::*;
use crate::{Stuff, Zone};
use std::f32::consts::TAU;

pub(crate) fn polar(a: f32, r: f32, z: f32) -> V { v(a.cosine() * r, a.sine() * r, z) }

/// How much bigger its grains are than those of what walks.
pub fn coarse(f: Figure) -> f32 { match f { _ if crate::tree::is(f) => 1.3, Figure::Stump | Figure::Log | Figure::Brushwood => 1.4, Figure::ElderBroad => 1.3, _ => crate::garden::coarse(f) } }
/// How far the wind takes the top of it, for each unit of height squared; 0 for what is no plant.
pub fn sways(f: Figure) -> f32 { match f { Figure::Oak | Figure::Oak1 | Figure::Oak2 => 0.0011, Figure::Pine | Figure::Pine1 => 0.0012, Figure::Birch | Figure::Birch1 => 0.0024, Figure::Bush => 0.02,
    Figure::ElderBroad => 0.0009, _ => crate::garden::sways(f) } }
/// From how much further off than another thing it is seen as finely.
pub fn looms(f: Figure) -> f32 { if crate::elder::is(f) { 2.4 } else if crate::tree::is(f) { 1.2 } else { 1. } }
/// Whether it is a tree that stands.
pub fn is_tree(f: Figure) -> bool { f != Figure::Bush && crate::tree::is(f) }
/// Where a trunk is cut: what begins below it is the stump.
pub const CUT: f32 = 0.42;

fn bark(p: V) -> f32 { if ((p.0 + p.1) * 40. + (p.2 * 9.).sine() * 2.).sine() > 0.4 { -0.8 } else { 0.2 } }

fn foot(m: &mut Model, wood: Mat, r: f32, roots: usize) {
    m.on(Zone::Heart).limb(wood, V::default(), v(0., 0., CUT), r * 1.35, r);
    for i in 0..roots { let a = i as f32 * TAU / roots as f32 + 0.5; m.join_limb(0.05, wood, polar(a, r * 0.6, 0.16), polar(a, r * 2.6, -0.02), r * 0.5, r * 0.2); }
}

pub fn build(m: &mut Model, f: Figure) {
    let wood = mt(WOOD, -0.4).pat(bark).of(Stuff::Wood);
    match f {
        Figure::Stump => {
            foot(m, wood, 0.2, 5);
            m.on(Zone::Torso).put(mt(WOOD, 1.4).of(Stuff::Wood).pat(|p| if (p.0.hypotenuse(p.1) * 90.).sine() > 0.3 { -1. } else { 0. }), Cyl(0.17, 0.03, 0.01), v(0., 0., CUT + 0.17));
        }
        Figure::Brushwood => {
            let end = mt(WOOD, 1.15).of(Stuff::Wood);
            m.on(Zone::Heart).limb(wood, v(-0.15, -0.38, 0.09), v(0.06, 0.38, 0.10), 0.105, 0.073);
            m.limb(wood, v(0.22, -0.35, 0.065), v(0.02, 0.25, 0.143), 0.075, 0.045);
            m.limb(wood, v(-0.31, 0.13, 0.06), v(0.24, -0.13, 0.164), 0.064, 0.041);
            m.limb(end, v(-0.15, -0.38, 0.09), v(-0.18, -0.45, 0.083), 0.089, 0.042);
            m.limb(end, v(0.22, -0.35, 0.065), v(0.25, -0.41, 0.061), 0.063, 0.028);
            m.limb(end, v(-0.31, 0.13, 0.06), v(-0.38, 0.16, 0.047), 0.048, 0.022);
        }
        // It lies along the way it faces.
        _ => {
            let r = 0.19;
            m.on(Zone::Heart).limb(wood, v(0., -1.15, r), v(0., 1.15, r * 0.85), r, r * 0.8);
            for (y, a) in [(-0.3, 0.5), (0.5, -0.6), (0.9, 0.9)] { m.on(Zone::Torso).limb(wood, v(0., y, r), v(a * 0.5, y + 0.16, r + 0.22), 0.05, 0.03); }
        }
    }
}
