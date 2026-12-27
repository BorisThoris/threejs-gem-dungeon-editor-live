//! What people planted, and what they built to grow it by. Told apart by outline first and by colour second. Each fills one tile
//! and hangs on its foot like a tree (`green`): a row of cabbages is several of these.

use crate::same::Same;
use crate::green::polar;
use crate::palette::*;
use crate::sdf::{Model, Shape, Shape::{Cone, Cyl, Ring}, ball, block, orb};
use crate::space::*;
use crate::{Figure, Stuff, Zone};
use std::f32::consts::{PI, TAU};

const APPLE: Ramp = &[0x1a2a1f, 0x2a4a2a, 0x44702f, 0x6d9a3a, 0x9fc04c, 0xd8dc7e];
const KALE: Ramp = &[0x142a28, 0x20433c, 0x356650, 0x558b62, 0x86b378, 0xc2d79c];
const STEM: Ramp = &[0x1d2c1c, 0x34502a, 0x527636, 0x7a9c44, 0xa9c25e, 0xdbe08c];
const LILAC: Ramp = &[0x2a2246, 0x46376c, 0x6b5596, 0x9779bd, 0xc3a5da, 0xecd8f0];
const ROSE: Ramp = &[0x4a1a2b, 0x8a2443, 0xc73d5c, 0xe8728a, 0xf6abb0, 0xffe0d8];

/// How much bigger its grains are than those of what walks.
pub fn coarse(f: Figure) -> f32 { match f { Figure::Beans | Figure::Trellis => 1.25, Figure::Creel => 1.65, Figure::Well => 1.4, Figure::Wicket => 1.2, _ => 1. } }
/// See `green::sways`. What is tied to a pole hardly does.
pub fn sways(f: Figure) -> f32 { match f { Figure::Sunflower | Figure::SunflowerLow => 0.03, Figure::Herbs => 0.05, Figure::Beans => 0.008, _ => 0. } }

fn speck(p: V) -> f32 { let s = (p.0 * 19.).sine() * (p.1 * 23. + 1.).sine() + (p.2 * 21. + p.0 * 9.).sine(); if s > 0.85 { 0.9 } else if s < -0.85 { -0.9 } else { 0. } }
fn bark(p: V) -> f32 { if ((p.0 + p.1) * 34. + (p.2 * 14.).sine() * 2.).sine() > 0.5 { -0.8 } else { 0.2 } }
/// Courses of stone, each shifted by half.
fn stones(p: V) -> f32 {
    let row = (p.2 * 5.5).floor();
    let along = p.1.arctangent2(p.0) / TAU * 11. + row * 0.5;
    if (p.2 * 5.5 - row) < 0.14 || along - along.floor() < 0.1 { -1.6 } else { hash2(along.floor() as i32, row as i32, 5) * 1.2 - 0.5 }
}
fn leafy(r: Ramp, up: f32) -> Mat { mt(r, up).pat(speck).of(Stuff::Leaf) }
fn plain(r: Ramp, up: f32, s: Stuff) -> Mat { mt(r, up).of(s) }

pub fn build(m: &mut Model, f: Figure) {
    let wood = plain(WOOD, -0.1, Stuff::Wood).pat(bark);
    match f {
        // A wicker cage with a narrow mouth, two skids and a handle for pulling it out of the water.
        Figure::Creel => {
            for x in [-0.145, 0.145] { m.on(Zone::Heart).put(wood.up(-0.65), block(0.055, 0.32, 0.038, 0.012), v(x, 0., 0.038)); }
            let rim = |a: f32, y: f32, r: f32| v(r * a.cosine(), y, 0.24 + r * a.sine());
            for i in 0..10 {
                let a = i as f32 * TAU / 10.;
                let next = a + TAU / 10.;
                m.on(Zone::Torso).limb(wood.up(0.15 * (i % 3) as f32), rim(a, -0.27, 0.181), rim(a, 0.30, 0.113), 0.033, 0.031);
                for (y, r) in [(-0.25, 0.188), (-0.09, 0.174), (0.08, 0.152), (0.27, 0.126)] {
                    m.limb(wood.up(-0.45), rim(a, y, r), rim(next, y, r), 0.027, 0.026);
                }
            }
            m.on(Zone::Torso).put(wood, block(0.128, 0.028, 0.116, 0.016), v(0., -0.264, 0.24));
            for side in [-1., 1.] { m.on(Zone::Held).limb(wood.up(0.45), v(side * 0.13, -0.13, 0.26), v(side * 0.105, -0.13, 0.48), 0.035, 0.031); }
            m.limb(wood.up(0.45), v(-0.105, -0.13, 0.48), v(0.105, -0.13, 0.48), 0.034, 0.034);
        }
        // A head with its loose leaves open round it.
        Figure::Cabbage => {
            let (at, big) = (V::default(), 1.1);
            m.on(Zone::Heart).limb(plain(STEM, 0., Stuff::Leaf), at, at + v(0., 0., 0.1), 0.05, 0.05);
            for k in 0..6 {
                let a = k as f32 * TAU / 6.;
                m.on(Zone::Loose).turn(leafy(KALE, -0.5), ball(0.12 * big, 0.09 * big, 0.025), at + polar(a, 0.13 * big, 0.09), yaw(a).then(pitch(-0.55)));
            }
            m.on(Zone::Torso).put(leafy(KALE, 0.3), ball(0.125 * big, 0.125 * big, 0.11 * big), at + v(0., 0., 0.15));
        }
        // Lavender: a grey cushion and a haze of spikes.
        Figure::Herbs => {
            let at = V::default();
            m.on(Zone::Heart).put(leafy(KALE, -0.6), ball(0.17, 0.17, 0.17), at + v(0., 0., 0.13));
            for k in 0..11 {
                let (a, r) = (k as f32 * 2.4, 0.05 + 0.012 * k as f32);
                let (from, to) = (at + polar(a, r * 0.7, 0.24), at + polar(a, r * 1.9, 0.56 - 0.014 * k as f32));
                m.on(Zone::Torso).limb(plain(STEM, 0.2, Stuff::Leaf).thin(), from, to, 0.014, 0.012);
                m.on(Zone::Loose).limb(plain(LILAC, -0.7 + 0.6 * (k % 3) as f32, Stuff::Leaf), to, to + (to - from) * 0.45, 0.034, 0.018);
            }
        }
        // One taller than whoever looks at it, and one that is not.
        Figure::Sunflower | Figure::SunflowerLow => {
            let (foot, top) = (V::default(), if f == Figure::Sunflower { v(0.03, 0.1, 1.95) } else { v(-0.03, 0.1, 1.55) });
            let stem = plain(STEM, -0.2, Stuff::Leaf);
            m.on(Zone::Heart).limb(stem, foot, foot.lerp(top, 0.2), 0.042, 0.038);
            m.on(Zone::Torso).limb(stem, foot.lerp(top, 0.2), top, 0.038, 0.028);
            for k in 0..4 {
                let (a, t) = (k as f32 * 2.2, 0.28 + 0.16 * k as f32);
                m.on(Zone::Loose).turn(leafy(STEM, 0.1), ball(0.17, 0.11, 0.022), foot.lerp(top, t) + polar(a, 0.15, 0.02), yaw(a).then(pitch(0.35)));
            }
            // Its face: forward, and hung a little with its own weight.
            let face = roll(PI / 2. + 0.25);
            let mid = top + v(0., 0.05, 0.02);
            m.on(Zone::ArmL);
            for k in 0..13 { let a = k as f32 * TAU / 13.; m.turn(plain(GOLD, 1.1, Stuff::Leaf), ball(0.085, 0.034, 0.016), mid + face.go(polar(a, 0.175, 0.)), face.then(yaw(a))); }
            m.turn(plain(LEATHER, -0.6, Stuff::Leaf).pat(speck), Cyl(0.125, 0.03, 0.015), mid + face.go(v(0., 0., 0.015)), face);
        }
        // Three poles tied at the top, and beans up all of them.
        Figure::Beans => {
            let top = v(0., 0., 1.95);
            for i in 0..3 {
                let foot = polar(i as f32 * TAU / 3. + 0.4, 0.4, 0.);
                m.on(Zone::Heart).limb(wood, foot, foot.lerp(top, 0.15), 0.032, 0.032);
                m.on(Zone::Torso).limb(wood, foot.lerp(top, 0.15), top + (top - foot) * 0.1, 0.032, 0.024);
                for k in 0..9 {
                    let t = 0.08 + 0.095 * k as f32;
                    let a = k as f32 * 2.1 + i as f32;
                    let at = foot.lerp(top, t) + polar(a, 0.06, 0.);
                    m.on(Zone::Loose).turn(leafy(STEM, if k % 2 == 0 { 0.5 } else { -0.1 }), ball(0.12, 0.1, 0.035), at, yaw(a).then(pitch(0.6)));
                    if k % 3 == 1 { m.limb(plain(STEM, 1.3, Stuff::Leaf), at + polar(a, 0.07, 0.), at + polar(a, 0.09, -0.2), 0.02, 0.014); }
                    if k % 3 == 2 { m.put(plain(RED, 1.2, Stuff::Leaf), orb(0.04), at + polar(a, 0.1, 0.03)); }
                }
            }
            m.on(Zone::Torso).put(plain(DRAB, 0.4, Stuff::Cloth), Ring(0.045, 0.02), v(0., 0., 1.93));
        }
        // Laths against a wall, which is behind it, with roses all over them.
        Figure::Trellis => {
            let lath = plain(LINEN, -0.6, Stuff::Wood);
            for i in 0..4 { let x = -0.42 + 0.28 * i as f32; m.on(Zone::Heart).put(lath, block(0.025, 0.02, 0.1, 0.), v(x, 0., 0.1)); m.on(Zone::Torso).put(lath, block(0.025, 0.02, 0.86, 0.), v(x, 0., 1.04)); }
            for k in 0..5 { m.on(Zone::Torso).put(lath, block(0.48, 0.018, 0.025, 0.), v(0., 0.02, 0.35 + 0.36 * k as f32)); }
            m.on(Zone::Heart).limb(wood, v(0.05, 0.08, 0.), v(0.02, 0.06, 0.5), 0.045, 0.035);
            for i in 0..15 {
                let (x, z) = ((i as f32 * 0.618).fract() * 0.84 - 0.42, 0.42 + 1.42 * (i as f32 + hash2(i, 2, 4)) / 15.);
                let r = 0.13 + 0.05 * hash2(i, 3, 4);
                m.on(Zone::Loose).put(leafy(APPLE, -0.3 + hash2(i, 4, 4)), ball(r * 1.2, 0.09, r), v(x, 0.07, z));
                if i % 4 != 3 { let up = 0.9 * hash2(i, 5, 4); m.put(plain(ROSE, up, Stuff::Leaf), orb(0.07), v(x + 0.05, 0.16, z + 0.03)).put(plain(ROSE, up + 0.9, Stuff::Leaf), orb(0.035), v(x + 0.05, 0.215, z + 0.04)); }
            }
        }
        // It has stood open so long that it is grown fast.
        Figure::Wicket => {
            let pale = plain(DRAB, 0.2, Stuff::Wood).pat(bark);
            for i in 0..5 { let y = 0.1 + 0.17 * i as f32; m.on(if i == 0 { Zone::Heart } else { Zone::Torso }).put(pale, block(0.025, 0.055, 0.5 + 0.05 * (i as f32 * PI / 4.).sine(), 0.01), v(-0.43, y, 0.52)); }
            for z in [0.25, 0.78] { m.on(Zone::Torso).put(pale.up(-0.5), block(0.025, 0.4, 0.04, 0.), v(-0.4, 0.44, z)); }
        }
        // A ring of stone that goes on into the ground, two posts, a roof over the rope, and water a long way down for a well: a hand under its rim.
        _ => {
            let stone = plain(STONE, 0.5, Stuff::Stone).pat(stones);
            m.on(Zone::Heart).put(stone, Cyl(0.48, 0.4, 0.02), v(0., 0., 0.28)).cut(plain(STONE, -1.4, Stuff::Stone), Cyl(0.35, 0.3, 0.), v(0., 0., 0.62));
            m.put(plain(STONE, 1.3, Stuff::Stone), Ring(0.42, 0.065), v(0., 0., 0.7));
            m.put(plain(BLUE, -0.4, Stuff::Water).spec(2.), Cyl(0.35, 0.02, 0.), v(0., 0., 0.44));
            let post = plain(WOOD, 0.2, Stuff::Wood).pat(bark);
            for x in [-0.42, 0.42] { m.on(Zone::Torso).put(post, block(0.045, 0.045, 0.56, 0.01), v(x, 0., 1.22)); }
            m.turn(post, Shape::Limb(0.98, 0.06, 0.06), v(-0.49, 0., 1.36), pitch(PI / 2.));
            m.put(plain(DRAB, 0.6, Stuff::Cloth), Shape::Limb(0.34, 0.016, 0.016), v(0.02, 0.05, 1.0));
            m.put(post.up(0.4), Cone(0.075, 0.1, 0.08), v(0.02, 0.05, 0.94));
            for s in [-1., 1.] { m.on(Zone::ArmL).turn(plain(RUST, -1., Stuff::Wood).pat(|p| if (p.1 * 13.).fract().abs() < 0.2 { -1.4 } else { hash2((p.1 * 13.).floor() as i32, (p.0 * 6.).floor() as i32, 3) - 0.5 }), block(0.62, 0.3, 0.025, 0.), v(0., 0.23 * s, 1.88), roll(0.62 * s)); }
        }
    }
}
