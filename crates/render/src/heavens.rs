//! What stands over the land by night, as `stars.wgsl` and `sky.wgsl` read it: a card beside what hangs in the air, 384 texels by 128. To the left the face
//! of the moon, to the right the stars, ring by ring from the pole one never sees, and under those the charge in the north, what
//! colour heat has, and where the moon is in its round. Everything on it is `gem_core::heavens`'; nothing is thrown here.

use crate::gpu::Gpu;
use gem_core::heavens::{ACROSS, BELTS, FACE, REACH, RINGS, Star, many, moon_face, star, starlight, thick};
use gem_core::sky::Sky;
use gem_core::tuning::heavens::HEAT;

/// Where the stars begin along a row; the row of the charge, and the one under it; how many heats are told apart.
const STARS: usize = 128;
const CHARGE: usize = RINGS as usize;
const REST: usize = CHARGE + BELTS;
const HEATS: usize = 16;
/// Where in the last row the moon says how far on it is.
const AGE: usize = 32;

#[derive(Default)]
pub struct Card { seed: Option<u32>, gone: usize, rev: u32, up: bool, age: f32 }

fn byte(v: f32) -> u8 { (v.clamp(0., 1.) * 255.).round() as u8 }
/// Where in its place it stands, how bright it is, and its heat with how thick they stand there, 0 to 15 each.
fn texel(s: Option<Star>, thick: f32) -> [u8; 4] {
    let t = (thick * 15.).round() as u8;
    s.map_or([0, 0, 0, t], |s| [byte(s.at.0), byte(s.at.1), byte(s.bright).max(1), (((s.heat - HEAT.0) / (HEAT.1 - HEAT.0) * 15.).round() as u8) << 4 | t])
}
fn stars(seed: u32, gone: &[u32]) -> Vec<[u8; 4]> {
    let mut all = vec![[0; 4]; ACROSS * RINGS as usize];
    for ring in 0..RINGS { for nth in 0..many(ring) {
        let id = ring as usize * ACROSS + nth as usize;
        all[id] = texel(star(seed, ring, nth).filter(|_| gone.binary_search(&(id as u32)).is_err()), thick(seed, ring, nth));
    } }
    all
}
/// How each lump of the moon leans, and how light its stone is.
fn face(seed: u32) -> Vec<[u8; 4]> {
    let all = moon_face(seed);
    let high = |x: usize, y: usize| all[y.min(FACE - 1) * FACE + x.min(FACE - 1)].0;
    (0..FACE * FACE).map(|i| {
        let (x, y) = (i % FACE, i / FACE);
        let lean = |a: f32, b: f32| byte(0.5 + 0.25 * (a - b));
        [lean(high(x.saturating_sub(1), y), high(x + 1, y)), lean(high(x, y.saturating_sub(1)), high(x, y + 1)), byte(all[i].1), 255]
    }).collect()
}
impl Card {
    /// Sends what is another than it was. `calm`: nothing up there stirs.
    pub fn frame(&mut self, gpu: &Gpu, sky: Option<&Sky>, calm: bool) {
        let Some(s) = sky.filter(|s| s.on) else { return };
        let h = &s.heavens;
        if self.seed != Some(s.seed) || h.gone.len() < self.gone {
            gpu.send_heavens((0, 0), &face(s.seed), FACE);
            gpu.send_heavens((STARS, 0), &stars(s.seed, &h.gone), ACROSS);
            let heats: Vec<[u8; 4]> = (0..HEATS).map(|k| { let c = starlight(HEAT.0 + (HEAT.1 - HEAT.0) * k as f32 / (HEATS - 1) as f32); [byte(c[0]), byte(c[1]), byte(c[2]), 255] }).collect();
            gpu.send_heavens((STARS, REST), &heats, HEATS);
            *self = Card { seed: Some(s.seed), gone: h.gone.len(), age: -1., up: true, ..Card::default() };
        }
        // One has fallen: which, the list does not say, but there are few.
        if h.gone.len() != self.gone {
            self.gone = h.gone.len();
            for id in &h.gone { let (ring, nth) = (*id as usize / ACROSS, *id as usize % ACROSS); gpu.send_heavens((STARS + nth, ring), &[texel(None, thick(s.seed, ring as i32, nth as i32))], 1); }
        }
        let age = s.moon_age();
        if (age - self.age).abs() > 0.0005 {
            self.age = age;
            let (sin, cos) = (age * std::f32::consts::TAU).sin_cos();
            gpu.send_heavens((STARS + AGE, REST), &[[byte(cos * 0.5 + 0.5), byte(sin * 0.5 + 0.5), 0, 255]], 1);
        }
        let any = !h.high.is_empty();
        if any && (h.rev != self.rev && !calm || !self.up) || !any && self.up {
            let all: Vec<[u8; 4]> = if any { h.high.iter().zip(&h.hem).map(|(q, h)| [*q, *h, 0, 255]).collect() } else { vec![[0; 4]; REACH * BELTS] };
            gpu.send_heavens((STARS, CHARGE), &all, REACH);
        }
        (self.rev, self.up) = (h.rev, any);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// It has room beside what hangs in the air, and the shader looks for everything where it lies.
    #[test]
    fn the_shader_knows_the_card() {
        assert!(REST < 128 && FACE <= STARS && STARS + ACROSS <= 384 && 128 + 384 <= crate::pools::WIDE);
        let sky = concat!(include_str!("shaders/stars.wgsl"), include_str!("shaders/sky.wgsl"));
        for says in [format!("HEAVENS: vec2i = vec2i(128, {});", crate::gpu::GAS), format!("STARS_AT: i32 = {STARS};"), format!("RINGS: f32 = {RINGS}.0;"), format!("MOON_FACE: f32 = {FACE}.0;")] { assert!(sky.contains(&says), "{says}"); }
    }
    /// A star that fell is gone from the card, and nothing else is.
    #[test]
    fn a_star_that_fell_is_not_up_there() {
        let all = stars(7, &[]);
        let id = all.iter().position(|t| t[2] > 0).unwrap();
        let now = stars(7, &[id as u32]);
        assert!(now[id][2] == 0 && all.iter().zip(&now).filter(|(a, b)| a != b).count() == 1);
    }
}
