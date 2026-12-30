//! What stands behind the title: a wall and the ground before it as they are laid, the stair with its arch, and a torch that burns.

use crate::taken::{Dot, Eye, Picture, Shot, lit};
use crate::{Atlas, PPU};
use gem_matter::lay::{BLOCK, Deep, LOWEST, Page, ROUND, Side, flat, leaf, wall};
use gem_matter::light::{bed, flame};
use gem_matter::{Act, COVER, Figure, GRAIN, Stuff, V};

/// Dressed stone, among the ways of building.
const STONE: usize = 1;
/// The lamp is with whoever stands before the wall, and less of it falls on that.
const DUSK: f32 = 0.72;
/// How much of the wall is shown, in blocks.
const HIGH: i32 = 11;

/// The arch is drawn larger than whoever stands before it, or they would hide the way down.
const ARCH: f32 = PPU * 1.25;
/// The way in under it, and the steps that go down behind it: as wide, as high, as deep and as steep as the stair in the dungeon.
const HALF: f32 = 0.48;
const TALL: f32 = 2.05;
const DEEP: f32 = 0.3;
const RISE: f32 = 0.12;
const STEPS: i32 = 9;
/// How far the light of the room gets down them, in units.
const REACH: f32 = 2.2;

/// How far the gas goes up that a torch's embers give off before it is cold, how much it is drawn together on the way, and how many
/// grains of it are on their way from each ember.
const RISES: f32 = 0.52;
const DRAWN: f32 = 0.85;
const PUFFS: usize = 5;

impl Atlas {
    pub(crate) fn scenery(&mut self, shot: &mut Shot) {
        // A grain to a pixel, from the foot of the wall up.
        self.wall = self.lay(&laid(leaf(Side::Wall, STONE, Deep::Face), HIGH * BLOCK, (-LOWEST / GRAIN) as i32));
        self.floor = self.lay(&laid(leaf(Side::Floor, STONE, Deep::Face), ROUND, 0));
        self.stairs = self.lay(&stairs(shot));
        self.torch = std::array::from_fn(|i| self.lay(&torch(shot, i as f32 / 6.)));
    }
}
fn laid(page: &Page, high: i32, from: i32) -> Picture {
    let rgba = (0..high).rev().flat_map(|v| (0..ROUND).map(move |u| page.at(u, from + v))).flat_map(|g| { let [r, u, o] = g.normal; let [r, g, b] = lit(g.rgb, V(r, u, o), g.glow).map(|c| (c as f32 * DUSK) as u8); [r, g, b, 255] }).collect();
    Picture { w: ROUND as u32, h: high as u32, ax: 0, ay: 0, rgba }
}
/// The arch, and through it the steps, each further from the light.
fn stairs(shot: &mut Shot) -> Picture {
    shot.dots.clear();
    let eye = Eye::FRONT.at(ARCH);
    shot.look(Figure::StairArch, Act::Idle, 0., eye);
    // One looks down on them, so that every step shows its tread over the one before it.
    let down = 0.62;
    let r = GRAIN * COVER * 0.5 * ARCH;
    let mut put = |x: f32, y: f32, z: f32, rgb: [u8; 3], n: V| {
        let far = (1. + (y / REACH) * (y / REACH)).recip();
        shot.dots.push(Dot { x: x * ARCH, y: (-z - y * down) * ARCH, near: -0.2 - y, r, rgb: lit(rgb, n, 0.).map(|c| (c as f32 * far) as u8) });
    };
    let n = (HALF / GRAIN) as i32;
    for u in -n..=n {
        let x = u as f32 * GRAIN;
        // Behind it all it is dark.
        for v in 0..(TALL / GRAIN) as i32 {
            let z = v as f32 * GRAIN;
            if z > TALL - HALF && x * x + (z - TALL + HALF) * (z - TALL + HALF) > HALF * HALF { continue; }
            let y = STEPS as f32 * DEEP;
            put(x, y, z - y * down, wall(STONE, x, z, 0).rgb.map(|c| c / 3), V(0., 0., 1.));
        }
        for k in 0..STEPS { for d in 0..(DEEP / GRAIN) as i32 {
            let y = k as f32 * DEEP + d as f32 * GRAIN;
            let g = flat(Side::Floor, STONE, x + 4., 4. - y, 0);
            // The end of a step is what light falls on; right under the one before it, it is dark.
            let edge = if d == 0 { 0.45 } else { 0.8 + 0.4 * d as f32 * GRAIN / DEEP };
            put(x, y, -RISE * k as f32, g.rgb.map(|c| (c as f32 * edge).min(255.) as u8), V(g.normal[0], g.normal[2], g.normal[1]));
        } }
    }
    shot.print(true)
}
/// Its embers give off gas: that rises, is drawn together, and is as light as it is still hot. One after another, so that the last picture
/// goes on into the first.
fn torch(shot: &mut Shot, t: f32) -> Picture {
    shot.dots.clear();
    shot.look(Figure::Torch, Act::Idle, 0., Eye::FRONT);
    let embers = bed(Figure::Torch);
    let Some(of) = flame(Stuff::Wood) else { return shot.print(true) };
    let start = of.root(1.);
    let mid = embers.iter().fold(V::default(), |a, e| a + e.1) * (1. / embers.len().max(1) as f32);
    let wide = embers.iter().fold(GRAIN, |a, e| a.max((e.1 - mid).len()));
    for (i, (_, at)) in embers.iter().enumerate() {
        // The gas over the middle of the bed gets the least air and goes furthest.
        let tall = RISES * (1.15 - 0.75 * (*at - mid).len() / wide);
        for k in 0..PUFFS {
            let u = ((k as f32 + i as f32 * 0.618) / PUFFS as f32 + t).fract();
            let (x, warm) = (-mid.1 - (at.1 - mid.1) * (1. - DRAWN * u), 1. - u);
            let rgb = of.body(start, warm).map(|c| (c.powf(1. / 2.2) * 255.) as u8);
            shot.dots.push(Dot { x: x * PPU, y: -(at.2 + tall * u) * PPU, near: at.0 + 0.2 + warm * 0.1, r: GRAIN * PPU * (0.35 + 0.75 * warm), rgb });
        }
    }
    shot.print(true)
}
