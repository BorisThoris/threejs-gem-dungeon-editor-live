//! The clouds as the card sees them: for every grain of the sky a tone, from the dark of an underside to full sun. The rules say
//! which grains there are (`gem_core::clouds`); how the light gets to each is worked out here, a few rows a frame, because it
//! hardly changes and the card should not have to ask it for every pixel. `clouded` in `common.wgsl` walks through it.

use crate::{camera::V3, gpu::Gpu};
use gem_core::clouds::{ACROSS, Clouds, LAYERS, PUFF};

/// Two texels to a column, four bits to a grain, the lowest first: 0 for none, else its tone and one. Beside all of those one
/// more to each: how hard it comes down from there; the rest is free.
pub const WIDE: usize = ACROSS * 3;
/// Rows of columns worked out in a frame.
const ROWS: usize = 2;
/// Tiles between the places asked for shade on the way to the sun and overhead.
const STRIDE: f32 = 4.;

#[derive(Default)]
pub struct Sheet { card: Vec<[u8; 4]>, turn: usize, up: bool }
impl Sheet {
    pub fn frame(&mut self, gpu: &Gpu, c: Option<&Clouds>, to: V3) {
        let Some(c) = c.filter(|c| !c.grains.is_empty()) else { self.up = false; return };
        // All of it at once when somebody comes out under the sky.
        let rows = if self.up { ROWS } else { self.turn = 0; self.card = vec![[0; 4]; WIDE * ACROSS]; ACROSS };
        self.up = true;
        for y in self.turn..self.turn + rows { for x in 0..ACROSS { let t = column(&c.grains, c.load[y * ACROSS + x], x, y, to); self.card[y * WIDE + x * 2..][..2].copy_from_slice(&t);
            let i = y * ACROSS + x;
            self.card[y * WIDE + ACROSS * 2 + x] = [if c.pours[i] { c.load[i] } else { 0 }, 0, 0, 0];
        } }
        gpu.send_clouds(self.turn, &self.card[self.turn * WIDE..(self.turn + rows) * WIDE]);
        self.turn = (self.turn + rows) % ACROSS;
    }
}

fn held(g: &[u16], x: i32, y: i32, z: i32) -> bool {
    let n = ACROSS as i32 - 1;
    (0..LAYERS as i32).contains(&z) && g[(y & n) as usize * ACROSS + (x & n) as usize] >> z & 1 == 1
}
/// The tones of one column. The water it carries darkens it, most at the foot.
fn column(g: &[u16], load: u8, x: usize, y: usize, to: V3) -> [[u8; 4]; 2] {
    let mut out = [[0u8; 4]; 2];
    let (x, y) = (x as i32, y as i32);
    for z in (0..LAYERS as i32).filter(|z| held(g, x, y, *z)) {
        let t = 1 + ((tone(g, (x, y, z), to) - load as f32 / 255. * (0.7 - 0.04 * z as f32)).max(0.) * 14. + 0.5) as u8;
        out[z as usize / 8][z as usize % 8 / 2] |= t << (z % 2 * 4);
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
            for z in 0..16 { assert_eq!(c[z / 8][z % 8 / 2] >> (z % 2 * 4) & 15 != 0, g[y * ACROSS + x] >> z & 1 == 1); }
        }
    }
}
