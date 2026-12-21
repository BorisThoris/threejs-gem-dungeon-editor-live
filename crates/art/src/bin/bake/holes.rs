//! What is cut into the world and stays a picture: the stair, a broken flag and a crack.

use crate::raster::{Frame, Px, finish};
use gem_art::PPU;
use gem_matter::palette::*;
use gem_matter::rig::lantern;
use gem_matter::sdf::*;
use std::f32::consts::{FRAC_PI_2, PI};

const SOUTH: V = v(0., 1., 0.);
/// Things set into the floor sit at floor brightness, so they read as part of it.
const SLAB: Mat = mat(STONE).up(-1.2);
/// The crack is drawn for a doorway-sized piece of wall.
const DOOR_W: f32 = 2.;
const DOOR_H: f32 = 2.6;
/// Pits and speckle for dressed stone.
fn pitted(p: V) -> f32 { let q = p * 11.; let h = hash2((q.0 + q.2 * 3.).floor() as i32, (q.1 + q.2 * 7.).floor() as i32, 21); if h > 0.93 { -1. } else if h < 0.05 { 0.7 } else { 0. } }

/// One flagstone: whole, cracked, or fallen in.
pub fn flag(m: &mut Model, anim: &str) {
        if anim == "fallen" {
        m.put(VOID, block(0.52, 0.52, 1.5, 0.), v(0., 0., -1.501)).cut(mt(STONE, -2.6).flat(0.7).pat(|p| if (p.2 * 5.).fract().abs() < 0.2 { -1. } else { 0. }), block(0.45, 0.44, 1.4, 0.03), v(0., 0., -0.9));
        for (i, (x, y)) in [(-0.42, -0.36), (0.40, -0.10), (-0.38, 0.40), (0.36, 0.42), (0.1, 0.45)].into_iter().enumerate() { m.put(SLAB.up(0.2), Shape::Rock(v(0.11, 0.08, 0.05), i as u32), v(x, y, 0.)); }
    } else {
        m.put(SLAB.up(0.4).pat(pitted), block(0.46, 0.45, 0.10, 0.03), v(0., 0., -0.07));
        let bad = anim == "cracked";
        let paths: &[&[(f32, f32)]] = if bad { &[&[(-0.46, -0.10), (-0.2, 0.02), (0., -0.08), (0.18, 0.12), (0.46, 0.08)], &[(0., -0.08), (0.08, -0.45)], &[(-0.2, 0.02), (-0.14, 0.24), (-0.24, 0.45)], &[(0.18, 0.12), (0.14, 0.45)]] } else { &[&[(0.20, -0.45), (0.12, -0.28), (0.16, -0.16)]] };
        for p in paths { for w in p.windows(2) { m.cut_line(SLAB.up(-2.6), v(w[0].0, w[0].1, 0.03), v(w[1].0, w[1].1, 0.03), if bad { 0.032 } else { 0.02 }); } }
    }
}

/// An arch cut in the north wall, and steps going down through it. The wall's face is y = 0.
pub fn stairs(m: &mut Model) {
    let stone = ROCK.pat(pitted);
    // Solid wall with the passage taken out of it; only what the cut shows is drawn.
    m.put(VOID, block(1.6, 1.5, 3.4, 0.), v(0., -1.5, -1.)).cut(mt(STONE, -1.9).pat(|p| if (p.2 * 3.2).fract().abs() < 0.16 { -1. } else { 0. }), block(0.95, 1.6, 2.25, 0.), v(0., -1.2, -0.85)).cut_turn(mt(STONE, -1.9), Shape::Cyl(0.95, 1.6, 0.), v(0., -1.2, 1.38 - 0.5), roll(FRAC_PI_2));
    m.put(VOID, block(1.6, 1.5, 1.5, 0.), v(0., 1.51, -1.502));
    for i in 0..8 { let k = i as f32; m.put(stone.up(0.2 - 0.62 * k), block(0.96, 0.20, 1., 0.02), v(0., -0.12 - 0.36 * k, -1.0 - 0.13 * k)); }
    // Dressed blocks round the arch, a keystone with a crown on it, two lamps.
    for y in [-1., 1.] { for i in 0..4 { let k = i as f32; m.put(stone.up(0.1 + 0.3 * hash(i + 40) - if i % 2 == 0 { 0.3 } else { 0. }), block(if i % 2 == 0 { 0.17 } else { 0.21 }, 0.10, 0.135, 0.025), v(1.12 * y, 0.08, 0.14 + 0.27 * k)); } }
    for i in 0..9 { let a = PI * (i as f32 + 0.5) / 9.; m.turn(stone.up(0.4 * hash(i + 7)), block(0.155, 0.10, 0.17, 0.025), v(a.cos() * 1.08, 0.08, 1.06 + a.sin() * 1.02), pitch(FRAC_PI_2 - a)); }
    m.put(stone.up(0.9), block(0.17, 0.15, 0.20, 0.03), v(0., 0.10, 2.12));
    for (x, z) in [(-0.10, 2.20), (0., 2.24), (0.10, 2.20), (-0.10, 2.12), (-0.05, 2.12), (0., 2.12), (0.05, 2.12), (0.10, 2.12)] { m.dot(v(x, 0.26, z), SOUTH, 0xd99a3c, 0.2); }
    m.put(stone.up(-0.2), block(1.30, 0.14, 0.05, 0.02), v(0., 0.14, 0.04));
    for x in [-1.40, 1.40] { m.put(PLATE, block(0.05, 0.04, 0.08, 0.01), v(x, 0.04, 1.42)).join_limb(0., PLATE, v(x, 0.04, 1.44), v(x, 0.20, 1.50), 0.03, 0.03); m.within(v(x, 0.20, 1.50), R::ID, |m| lantern(m, V::default(), (0., 0.))); }
}

/// Only the crack itself, to be laid over whatever wall is there: a jagged black run with branches, a lit lip, crumbs.
pub fn crack() -> Frame {
    let (w, h) = ((DOOR_W * PPU) as usize, (DOOR_H * PPU) as usize);
    let mut grid: Vec<Option<Px>> = vec![None; w * h];
    let mut put = |x: f32, y: f32, step: i32| {
        let (c, r) = (x.floor() as i32, y.floor() as i32);
        if c < 0 || r < 0 || c >= w as i32 || r >= h as i32 { return; }
        let q = &mut grid[r as usize * w + c as usize];
        if q.is_none_or(|q| q.step > step) { *q = Some(Px { part: 0, mat: mat(STONE), step, fine: false, n: v(if step == 3 { -0.5 } else { 0.3 }, 0., 0.8).norm(), out: 0., near: 0., rgb: (step == 0).then_some((INK, 0.)) }); }
    };
    // Each run is bent at random on the way; the first is wide in the middle.
    let runs: [([f32; 4], f32, u32); 8] = [([24., 0., 38., 82.], 2.6, 1), ([30., 24., 8., 44.], 1.2, 2), ([33., 40., 57., 58.], 1.5, 3), ([35., 62., 18., 78.], 1.1, 4), ([27., 12., 45., 20.], 1., 5), ([14., 40., 10., 60.], 0.6, 6), ([50., 53., 54., 74.], 0.7, 7), ([44., 20., 52., 9.], 0.6, 8)];
    for ([ax, ay, bx, by], wide, seed) in runs {
        let n = ((bx - ax).hypot(by - ay)) as i32 * 2;
        for i in 0..=n {
            let u = i as f32 / n as f32;
            let j = |k: f32, s: u32| { let q = u * k; let f = q.fract(); lerp(hash(q as u32 * 7 + seed * 91 + s), hash((q as u32 + 1) * 7 + seed * 91 + s), f) - 0.5 };
            let (x, y) = (lerp(ax, bx, u) + (j(6., 0) * 10. + j(17., 5) * 3.) * (PI * u).sin().max(0.15), lerp(ay, by, u) + j(9., 9) * 4.);
            let r = wide * (0.3 + (PI * u).sin()) * (0.7 + 0.6 * hash(i as u32 / 5 + seed * 17));
            let mut k = -r; while k <= r { put(x + k, y, 0); k += 0.5; }
            put(x + r + 1., y, 3);
            if hash(i as u32 * 3 + seed) > 0.6 { put(x - r - 1., y, 1); }
        }
    }
    finish(&grid, w, h, w as i32 / 2, h as i32, false)
}
