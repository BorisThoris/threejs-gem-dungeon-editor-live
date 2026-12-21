//! Soot, painted flat.

use crate::raster::{Frame, rgba};
use gem_art::PPU;
use gem_matter::palette::*;
use gem_matter::sdf::*;

fn paint(w: usize, h: usize, ay: i32, n: impl Fn(f32, f32) -> Option<(u32, u8)>) -> Frame {
    let mut f = Frame { w, h, ax: w as i32 / 2, ay, color: vec![[0; 4]; w * h], aux: vec![[0; 4]; w * h] };
    for i in 0..w * h { if let Some((rgb, glow)) = n((i % w) as f32 + 0.5 - w as f32 / 2., (i / w) as f32 + 0.5) { (f.color[i], f.aux[i]) = (rgba(rgb), [128, 128, 128, glow]); } }
    f
}
/// Where something burnt: soot blown outward, its edge breaking up, a crumb or two still red.
pub fn scorch(kind: usize) -> Frame {
    let seed = kind as u32 * 23 + 9;
    let mut f = paint(PPU as usize, PPU as usize, PPU as i32 / 2, |x, y| {
        let y = y - 16.;
        let (r, a) = (x.hypot(y) / 15.5, y.atan2(x) + 9.);
        let ray = hash2((a * 5.5) as i32, 0, seed) * 0.42 + hash2((a * 13.) as i32, 1, seed) * 0.20;
        let k = r + ray - 0.12;
        let grit = hash2(x.floor() as i32, y.floor() as i32, seed);
        if k > 1. || k > 0.70 && grit > (1. - k) * 3. { return None; }
        let ash = hash2((x / 2.).floor() as i32, (y / 2.).floor() as i32, seed + 1);
        if k < 0.75 && ash > 0.965 { return Some((FIRE[1], 180)); }
        Some((if ash > 0.88 { DARK_IRON[2] } else if k < 0.42 { INK } else if ash > 0.4 { DARK_IRON[0] } else { DARK_IRON[1] }, 0))
    });
    f.ax = 16;
    f
}
