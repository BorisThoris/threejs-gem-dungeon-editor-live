//! Clouds over the place above. They are grains of water like any other, only few and large: far things need no more. They hang
//! in a grid of their own that goes with the wind and joins up at its edges, so what drifts off on one side comes in on the other.
//! A cloud grows and goes a grain at a time, where the air rises; nothing here reads a clock or rolls the run's dice.
//! Below ground there is no sky, and none of this is there.

use crate::state::*;
use crate::tuning::{DT, clouds::*};
use std::sync::OnceLock;

/// Grains across the sky each way, and the most that lie over one another.
pub const ACROSS: usize = 128;
pub const LAYERS: usize = 14;
/// Tiles across one grain, how high the lowest of them hang, and how far it is until the sky begins again.
pub const PUFF: f32 = 3.;
pub const LOFT: f32 = 44.;
pub const ROUND: f32 = ACROSS as f32 * PUFF;

#[derive(Clone, Default)]
pub struct Clouds {
    /// Which grains are there: a bit for each layer, the lowest first, by column. Empty where there is no sky.
    pub grains: Vec<u16>,
    /// How far the wind has carried all of it, in tiles.
    pub drift: (f32, f32),
    /// Seconds they have been changing for, and the column looked at next.
    age: f64, turn: usize,
}

fn dice(a: u32, b: u32, c: u32) -> f32 {
    let h = (a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35) ^ c.wrapping_mul(0x27d4_eb2f)).wrapping_mul(0x9e37_79b1);
    let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    ((h ^ h >> 13) >> 8) as f32 / 16777216.
}
fn soft(f: f32) -> f32 { f * f * (3. - 2. * f) }
/// Lumps, 0 to 1, `n` of them across the sky, that meet at its edges.
fn lumps(what: u32, n: u32, x: f32, y: f32) -> f32 {
    let (x, y) = (x * n as f32 / ACROSS as f32, y * n as f32 / ACROSS as f32);
    let (i, j, u, v) = (x as u32, y as u32, soft(x.fract()), soft(y.fract()));
    let at = |a: u32, b: u32| dice(what, (i + a) % n, (j + b) % n);
    let (a, b) = (at(0, 0) + (at(1, 0) - at(0, 0)) * u, at(0, 1) + (at(1, 1) - at(0, 1)) * u);
    a + (b - a) * v
}
/// The same, and going over into others without a stop.
fn stirred(what: u32, n: u32, x: f32, y: f32, age: f64, every: f64) -> f32 {
    let t = age / every;
    let (i, f) = (t.floor() as u32, soft(t.fract() as f32));
    let a = lumps(what ^ i << 8, n, x, y);
    a + (lumps(what ^ (i + 1) << 8, n, x, y) - a) * f
}
/// How readily a grain is held at each place of the grid, by itself: flat below, heaped above, in lobes of a few grains.
fn heaps() -> &'static [f32] {
    static MADE: OnceLock<Vec<f32>> = OnceLock::new();
    MADE.get_or_init(|| {
        let slab = |what: u32, n: u32, high: f32, x: usize, y: usize, z: usize| {
            let h = z as f32 * high;
            let (k, f) = (h.floor() as u32, soft(h.fract()));
            let a = lumps(what + k, n, x as f32, y as f32);
            a + (lumps(what + k + 1, n, x as f32, y as f32) - a) * f
        };
        (0..ACROSS * ACROSS * LAYERS).map(|i| {
            let (z, x, y) = (i % LAYERS, i / LAYERS % ACROSS, i / LAYERS / ACROSS);
            let up = (z as f32 + 0.5) / LAYERS as f32;
            (slab(100, 46, 0.45, x, y, z) - 0.5) * LOBES + (slab(200, 101, 0.9, x, y, z) - 0.5) * CURLS - up * HEAVES - 0.1 * (-up * 9.).exp()
        }).collect()
    })
}

impl Clouds {
    /// A sky as it is after so many seconds, with this much of it covered, 0 to 1.
    pub fn new(age: f64, cover: f32) -> Clouds {
        let mut c = Clouds { grains: vec![0; ACROSS * ACROSS], age, ..Default::default() };
        for i in 0..c.grains.len() { c.grains[i] = c.wants(i, cover); }
        c
    }
    /// The grains that would hang in a column if it had time to gather them.
    fn wants(&self, i: usize, cover: f32) -> u16 {
        let (x, y) = ((i % ACROSS) as f32, (i / ACROSS) as f32);
        let rises = stirred(1, 8, x, y, self.age, STIRS) * 0.72 + stirred(2, 21, x, y, self.age, STIRS * 0.6) * 0.28;
        let much = rises - (BARE + (FULL - BARE) * cover);
        if much < -0.12 { return 0; }
        heaps()[i * LAYERS..(i + 1) * LAYERS].iter().enumerate().fold(0, |bits, (z, h)| bits | ((much * 2.4 + h > 0.) as u16) << z)
    }
    /// The next few columns: each takes in or lets go of one grain at most, from below and from the top.
    pub fn step(&mut self, wind: (f32, f32), cover: f32) {
        if self.grains.is_empty() { return; }
        self.age += DT as f64;
        self.drift = ((self.drift.0 + wind.0 * DT).rem_euclid(ROUND), (self.drift.1 + wind.1 * DT).rem_euclid(ROUND));
        for _ in 0..LOOKS {
            // All over the sky, and not along a line that could be seen.
            self.turn = (self.turn + 1) % self.grains.len();
            let i = self.turn * 6151 % self.grains.len();
            let (has, wants) = (self.grains[i], self.wants(i, cover));
            let (more, less) = (wants & !has, has & !wants);
            if less != 0 { self.grains[i] ^= 1 << less.ilog2(); } else if more != 0 { self.grains[i] ^= 1 << more.trailing_zeros(); }
        }
    }
    /// The column over a spot of the land, by its place in `grains`.
    pub fn over(&self, x: f32, y: f32) -> usize {
        let k = |v: f32| ((v / PUFF).rem_euclid(ACROSS as f32) as usize).min(ACROSS - 1);
        k(y - self.drift.1) * ACROSS + k(x - self.drift.0)
    }
}

impl World {
    /// A floor has been opened: over the land there are clouds, and below there are none.
    pub(crate) fn clouds_lay(&mut self) { self.clouds = if self.is_above() { Clouds::new(0., COVER) } else { Clouds::default() }; }
    pub(crate) fn clouds_step(&mut self) { self.clouds.step(WIND, COVER); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn many(c: &Clouds) -> u32 { c.grains.iter().map(|g| g.count_ones()).sum() }

    #[test]
    fn a_fine_sky_has_clouds_and_more_blue() {
        for k in 0..12 {
            let c = Clouds::new(k as f64 * 97., COVER);
            let over = c.grains.iter().filter(|g| **g != 0).count() as f32 / c.grains.len() as f32;
            assert!((0.12..0.5).contains(&over), "{over} of the sky at {k}");
            assert!(c.grains.iter().all(|g| g >> LAYERS == 0) && c.grains.iter().any(|g| g.count_ones() > 7), "none of them stands high");
        }
        assert!(many(&Clouds::new(0., 0.9)) > 2 * many(&Clouds::new(0., COVER)));
    }
    /// What goes off on one side has to come in on the other: no seam is rougher than the rest of the sky.
    #[test]
    fn the_sky_joins_up_at_its_edges() {
        let c = Clouds::new(0., 0.5);
        let step = |x: usize| (0..ACROSS).map(|y| (c.grains[y * ACROSS + x] ^ c.grains[y * ACROSS + (x + 1) % ACROSS]).count_ones()).sum::<u32>();
        let worst = (0..ACROSS - 1).map(step).max().unwrap();
        assert!(step(ACROSS - 1) <= worst, "{} at the seam, {worst} elsewhere", step(ACROSS - 1));
    }
    #[test]
    fn they_go_with_the_wind_and_change_a_grain_at_a_time() {
        let mut c = Clouds::new(0., COVER);
        let (at, first) = (c.over(50., 50.), c.grains.clone());
        for _ in 0..60 * 120 {
            let was = c.grains.clone();
            c.step((2., 0.), COVER);
            assert!(was.iter().zip(&c.grains).all(|(a, b)| (a ^ b).count_ones() < 2));
        }
        assert_eq!(c.over(50. + 240., 50.), at);
        let moved: u32 = first.iter().zip(&c.grains).map(|(a, b)| (a ^ b).count_ones()).sum();
        assert!(moved > 200 && moved < many(&c), "{moved} of {}", many(&c));
    }
    #[test]
    fn the_same_sky_twice_and_none_below() {
        let go = || { let mut w = World::lab_land(3); for _ in 0..600 { w.step(&Input::default()); } w.clouds };
        let (a, b) = (go(), go());
        assert!(a.grains == b.grains && a.drift == b.drift && a.drift.0 > 0. && !a.grains.is_empty());
        let mut w = World::new(7, crate::data::Delver::ALL[0]);
        w.step(&Input::default());
        assert!(w.clouds.grains.is_empty());
    }
}
