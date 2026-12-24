//! The clouds as the card sees them: for every grain of the sky a tone, from the dark of an underside to full sun. The rules say
//! which grains there are (`gem_core::clouds`); how the light gets to each is worked out here, a few rows a frame, because it
//! hardly changes and the card should not have to ask it for every pixel. `clouded` in `clouds.wgsl` walks through it.

use crate::{camera::V3, gpu::Gpu};
use gem_core::clouds::{ACROSS, Clouds, LAYERS, PUFF};

/// Two texels to a column, each seven grains of four bits, the lowest first: 0 for none, else its tone and one. The last four
/// bits say how many columns off, whichever way, the nearest is that has any: so far a look may leap. Beside all of those one
/// more to each: how hard it comes down from there; the rest is free.
pub const WIDE: usize = ACROSS * 3;
/// Rows of columns worked out in a frame.
const ROWS: usize = 2;
/// Tiles between the places asked for shade on the way to the sun and overhead.
const STRIDE: f32 = 4.;

/// The furthest a look leaps.
const LEAP: usize = 15;

#[derive(Default)]
pub struct Sheet { card: Vec<[u8; 4]>, /// By column: how far off along its own row the nearest cloud is.
    aside: Vec<u8>, turn: usize, up: bool }
impl Sheet {
    pub fn frame(&mut self, gpu: &Gpu, c: Option<&Clouds>, to: V3) {
        let Some(c) = c.filter(|c| !c.grains.is_empty()) else { self.up = false; return };
        // All of it at once when somebody comes out under the sky.
        let rows = if self.up { ROWS } else { self.turn = 0; self.card = vec![[0; 4]; WIDE * ACROSS]; self.aside = vec![0; ACROSS * ACROSS]; ACROSS };
        self.up = true;
        for y in self.turn..self.turn + rows { along(&c.grains[y * ACROSS..][..ACROSS], &mut self.aside[y * ACROSS..][..ACROSS]); }
        for y in self.turn..self.turn + rows { for x in 0..ACROSS {
            let mut t = column(&c.grains, c.load[y * ACROSS + x], x, y, to);
            let off = leaps(&self.aside, x, y) << 4;
            for t in &mut t { t[3] |= off; }
            self.card[y * WIDE + x * 2..][..2].copy_from_slice(&t);
            let i = y * ACROSS + x;
            self.card[y * WIDE + ACROSS * 2 + x] = [if c.pours[i] { c.load[i] } else { 0 }, 0, 0, 0];
        } }
        gpu.send_clouds(self.turn, &self.card[self.turn * WIDE..(self.turn + rows) * WIDE]);
        self.turn = (self.turn + rows) % ACROSS;
    }
}

/// How far off the nearest cloud is along a row, which goes round.
fn along(row: &[u16], to: &mut [u8]) {
    for (x, d) in to.iter_mut().enumerate() { *d = (0..=LEAP).find(|k| row[(x + k) % ACROSS] != 0 || row[(x + ACROSS - k) % ACROSS] != 0).unwrap_or(LEAP) as u8; }
}
/// And in any direction, a step aslant counting as one.
fn leaps(aside: &[u8], x: usize, y: usize) -> u8 {
    let at = |k: usize| aside[(y + k) % ACROSS * ACROSS + x].min(aside[(y + ACROSS - k) % ACROSS * ACROSS + x]);
    let mut best = LEAP as u8;
    for k in 0..=LEAP { if k as u8 >= best { break; } best = best.min(at(k).max(k as u8)); }
    best
}

fn held(g: &[u16], x: i32, y: i32, z: i32) -> bool {
    let n = ACROSS as i32 - 1;
    (0..LAYERS as i32).contains(&z) && g[(y & n) as usize * ACROSS + (x & n) as usize] >> z & 1 == 1
}
/// The tones of one column. The water it carries darkens it, most at the foot.
fn column(g: &[u16], load: u8, x: usize, y: usize, to: V3) -> [[u8; 4]; 2] {
    let mut out = [[0u8; 4]; 2];
    let (x, y) = (x as i32, y as i32);
    // One with nothing at all beside it is too thin to be seen: it would hang there like a ball.
    let n = ACROSS as i32 - 1;
    if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(a, b)| g[((y + b) & n) as usize * ACROSS + ((x + a) & n) as usize] == 0) { return out; }
    for z in (0..LAYERS as i32).filter(|z| held(g, x, y, *z)) {
        // Kept as its root: an eye tells the dark ones apart better than the light.
        let t = 1 + ((tone(g, (x, y, z), to) * (1. - load as f32 / 255. * (0.6 - 0.04 * z as f32))).sqrt() * 14. + 0.5) as u8;
        let (half, k) = (z as usize / 7, z as usize % 7);
        out[half][k / 2] |= t << (k % 2 * 4);
    }
    out
}
/// 0 to 1: which way the cloud bulges at a grain, and how much of it is between there and the sun, and overhead.
fn tone(g: &[u16], (x, y, z): (i32, i32, i32), to: V3) -> f32 {
    let mut out = [0f32; 3];
    for k in 0..3 { for s in [-1, 1] { for (far, much) in [(1, 0.7), (2, 1.)] {
        let mut e = [0; 3];
        e[k] = s * far;
        if !held(g, x + e[0], y + e[1], z + e[2]) { out[k] += s as f32 * much; }
    } } }
    let l = out.iter().map(|v| v * v).sum::<f32>().sqrt().max(0.5);
    let at = |k: f32, way: V3| held(g, (x as f32 + 0.5 + way[0] * k).floor() as i32, (y as f32 + 0.5 + way[1] * k).floor() as i32, (z as f32 + 0.5 + way[2] * k).floor() as i32);
    let deep = (1..7).filter(|k| at(*k as f32 * STRIDE / PUFF, to)).count() as f32;
    let over = (1..5).filter(|k| at(*k as f32 * STRIDE / PUFF, [0., 0., 1.])).count() as f32;
    let faces = (out[0] * to[0] + out[1] * to[1] + out[2] * to[2]) / l;
    // From below there is only what comes through: the thicker it is there, the darker. That gives an underside its hollows.
    if !held(g, x, y, z - 1) {
        let n = ACROSS as i32 - 1;
        let thick = (0..9).map(|k| g[((y + k / 3 - 1) & n) as usize * ACROSS + ((x + k % 3 - 1) & n) as usize].count_ones()).sum::<u32>() as f32 / 9.;
        return (0.6 * (-0.16 * thick).exp() + 0.2 * faces.max(0.)).clamp(0., 1.);
    }
    (0.68 + 0.4 * faces + 0.08 * out[2] / l - 0.06 * deep - 0.07 * over).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_faces_the_sun_is_lighter_than_what_does_not_and_no_grain_is_lost() {
        let mut g = vec![0u16; ACROSS * ACROSS];
        for y in 0..9 { for x in 0..9 { g[y * ACROSS + x] = 0x1ff; } }
        let to = [0.8, 0., 0.6];
        let t = |x, y, z| tone(&g, (x, y, z), to);
        assert!(t(8, 4, 8) > 0.9 && t(8, 4, 4) > t(0, 4, 4) + 0.3 && t(4, 4, 8) > t(4, 4, 0) + 0.3, "{} {} {} {} {}", t(8, 4, 8), t(8, 4, 4), t(0, 4, 4), t(4, 4, 8), t(4, 4, 0));
        for (x, y) in [(0, 0), (4, 4), (8, 2), (20, 20)] {
            let c = column(&g, 0, x, y, to);
            for z in 0..14 { assert_eq!(c[z / 7][z % 7 / 2] >> (z % 7 % 2 * 4) & 15 != 0, g[y * ACROSS + x] >> z & 1 == 1); }
        }
    }
    /// A look that leaps must not leap over a cloud.
    #[test]
    fn nothing_is_nearer_than_it_says() {
        let c = Clouds::new(gem_core::clouds::Asks { clock: 0., wind: (0., 0.), cover: 0.25, falls: 0. }, vec![], 0);
        let mut aside = vec![0; ACROSS * ACROSS];
        for (g, a) in c.grains.chunks(ACROSS).zip(aside.chunks_mut(ACROSS)) { along(g, a); }
        for i in (0..c.grains.len()).step_by(37) {
            let (x, y) = (i % ACROSS, i / ACROSS);
            let near = (0..=LEAP).find(|k| { let s = 2 * k + 1; (0..s * s).any(|j| c.grains[(y + ACROSS - k + j / s) % ACROSS * ACROSS + (x + ACROSS - k + j % s) % ACROSS] != 0) }).unwrap_or(LEAP);
            assert_eq!(leaps(&aside, x, y) as usize, near, "{x} {y}");
        }
    }
}
