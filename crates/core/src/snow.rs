//! Snow on the ground: ice that fell loose and lies loose, in the cells the pools lie in. A cell knows how deep it is, how much
//! water is in it and how packed it is, and goes by the warmth where it is. So it lies in the lee and not on warm ground, goes
//! first where it is thin, wets the ground it goes from, and sets to glaze when the cold comes back, whether that is the weather's
//! doing or somebody's.
//!
//! `Sky::lying` is how deep it lies all over: what counts on floors below, where the clock goes on, and what a save has. When
//! the land is opened the cells are laid by it.

use crate::state::*;
use crate::ether::Grain;
use crate::tuning::{DT, season::BELOW, sky::{COVERS, MELTS}, snow::*, wet::CELLS};
use gem_matter::Stuff;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Flakes { pub deep: u8, pub wet: u8, pub packed: u8 }
crate::pack::pack!(Flakes { deep, wet, packed });

#[derive(Clone, Default)]
pub struct Snow {
    pub w: i32, pub h: i32, /// Nothing at all where there is no sky.
    pub cells: Vec<Flakes>, /// Goes up when any of it can be seen to be different.
    pub rev: u32, /// How deep it was before it began to go, as `Sky::lying`.
    pub peak: f32, /// The depth of all cells together, how many it can lie on, and how many are wet.
    pub all: u64, open: u32, wet: u32,
    /// How much of what falls stays in a cell, 100 for a middling one.
    lee: Vec<u8>, turn: usize,
}
// `rev` is for whoever draws it: see `past::takes_over`.
crate::pack::pack!(Snow { w, h, cells, peak, all, open, wet, lee, turn } anew { rev: 0 });
impl Snow { pub(crate) fn sane(&self, wide: i32, high: i32) -> bool { self.lee.len() == self.cells.len() && (self.cells.is_empty() || (self.w, self.h) == (wide, high) && self.cells.len() == (wide * high) as usize) } }

/// The same for a cell every time, and another each round.
fn whim(c: usize, round: usize) -> f32 { let h = (c as u32 ^ (round as u32).wrapping_mul(0x85eb_ca6b)).wrapping_mul(0x9e37_79b1); ((h ^ h >> 15).wrapping_mul(0x2c1b_3c6d) >> 8) as f32 / 16777216. }
/// In whole units, right on the average.
fn whole(v: f32, dice: f32) -> u8 { (v + dice).floor().clamp(0., 255.) as u8 }

impl Snow {
    fn cell(&self, x: f32, y: f32) -> Option<usize> { let (cx, cy) = ((x * CELLS as f32).floor() as i32, (y * CELLS as f32).floor() as i32); (cx >= 0 && cy >= 0 && cx < self.w && cy < self.h).then_some((cy * self.w + cx) as usize) }
    pub fn at(&self, x: f32, y: f32) -> Flakes { self.cell(x, y).and_then(|c| self.cells.get(c)).copied().unwrap_or_default() }
    fn set(&mut self, c: usize, to: Flakes) {
        let was = self.cells[c];
        if was == to { return; }
        self.all = self.all + to.deep as u64 - was.deep as u64;
        self.wet = self.wet + (to.wet > 0) as u32 - (was.wet > 0) as u32;
        if shown(to) != shown(was) { self.rev = self.rev.wrapping_add(1); }
        self.cells[c] = to;
    }
    /// Whether there is any, or the water of any, anywhere.
    pub fn lies(&self) -> bool { self.all > 0 || self.wet > 0 }
    /// How far out of the wind a cell is: 1 for a middling one, more in a hollow.
    pub(crate) fn shelter(&self, c: usize) -> f32 { self.lee.get(c).map_or(1., |l| *l as f32 / 100.).max(0.3) }
    /// A foot comes down there.
    pub(crate) fn trodden(&mut self, x: f32, y: f32) {
        let Some(c) = self.cell(x, y).filter(|c| *c < self.cells.len()) else { return };
        let f = self.cells[c];
        if f.deep == 0 { return; }
        let packed = (f.packed as f32 + PRESSES).min(TRODDEN).max(f.packed as f32) as u8;
        let sinks = SINKS * (1. - f.packed as f32 / 255.);
        self.set(c, Flakes { deep: (f.deep as f32 * (1. - sinks)) as u8, packed, ..f });
    }
    pub(crate) fn to_text(&self) -> String { if self.peak > 0. { format!(" snow={}", self.peak) } else { String::new() } }
    pub(crate) fn from_text(s: Option<&str>) -> Snow { Snow { peak: s.and_then(|s| s.parse::<f32>().ok()).filter(|p| p.is_finite()).unwrap_or(0.).clamp(0., 1.), ..Default::default() } }
}
/// What the picture has of it, in one byte: sixteen depths, and four steps each of wet and packed. Snow the least deep is not 0.
pub fn shown(f: Flakes) -> u8 { f.deep.div_ceil(17) << 4 | (f.wet >> 6) << 2 | f.packed >> 6 }

/// One cell, `secs` later. `warm` degrees there; `falls` so much snow and `rains` so much rain, 0 to 1; `lee` of what falls stays.
fn after(f: Flakes, warm: f32, falls: f32, rains: f32, lee: f32, secs: f32, dice: f32) -> Flakes {
    let (mut deep, mut wet, mut packed) = (f.deep as f32, f.wet as f32, f.packed as f32);
    if falls > 0. && warm < STAYS {
        let new = falls * secs * FULL / COVERS * lee;
        // Fresh snow lies loose on whatever there was.
        packed *= deep / (deep + new).max(0.01);
        deep += new;
    }
    if deep > 0. && (warm > 0. || rains > 0.) {
        let thin = 1. + DARK * (1. - deep / THIN).max(0.);
        let goes = ((warm.max(0.) * MELTS + rains * 0.01) * FULL * secs * thin * (1. - HOLDS * packed / 255.)).min(deep);
        deep -= goes;
        wet += goes * GIVES;
    }
    if warm < 0. && wet > 0. {
        let sets = (-warm * SETS * secs).min(wet);
        wet -= sets;
        if deep > 0. { packed += ((GLAZE + 55.) - packed).max(0.) * (sets / HARD).min(1.); }
    } else { wet -= 255. * secs / DRINKS; }
    if deep < 0.5 { packed = 0.; }
    Flakes { deep: whole(deep, dice), wet: whole(wet, dice), packed: whole(packed, dice) }
}

impl World {
    /// The land has been opened: what snow there is, is laid where it would have stayed.
    pub(crate) fn snow_lay(&mut self) {
        let (peak, rev, f) = (self.snow.peak, self.snow.rev.wrapping_add(1), &self.floor);
        self.snow = Snow { peak, rev, ..Default::default() };
        if !self.sky.on { return; }
        let (w, h) = (f.w * CELLS, f.h * CELLS);
        // How much lower a tile lies than what is round it: that is where it blows to.
        let deep: Vec<f32> = (0..f.tiles.len()).map(|i| {
            // The top of rock is out in the open as much as the ground is.
            if !self.sky.over(i) && f.tiles[i].open() { return f32::NAN; }
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let (mut sum, mut n) = (0., 0.);
            for b in -2..=2 { for a in -2..=2 { let (x, y) = (x + a, y + b); if x >= 0 && y >= 0 && x < f.w && y < f.h { let j = (y * f.w + x) as usize; if f.tiles[j].open() { (sum, n) = (sum + f.ground[j], n + 1.); } } } }
            sum / n - f.ground[i]
        }).collect();
        let lee: Vec<u8> = (0..(w * h) as usize).map(|c| {
            let (cx, cy) = (c as i32 % w, c as i32 / w);
            let i = (cy / CELLS * f.w + cx / CELLS) as usize;
            if deep[i].is_nan() { return 0; }
            let (x, y) = (cx as f32 / CELLS as f32, cy as f32 / CELLS as f32);
            // Big drifts, small ones on them, and no two cells quite the same.
            let k = 0.45 + 0.7 * crate::sky::lumps(self.sky.seed ^ 0x51, x * 0.42, y * 0.42) + 0.3 * crate::sky::lumps(self.sky.seed ^ 0x52, x * 2.2, y * 2.2) + 0.1 * whim(c, 0);
            ((k + deep[i].clamp(-0.4, 0.6) * 0.7) * 100.).clamp(15., 220.) as u8
        }).collect();
        let s = &mut self.snow;
        (s.w, s.h, s.open, s.lee) = (w, h, lee.iter().filter(|l| **l > 0).count() as u32, lee);
        s.cells = vec![Flakes::default(); s.lee.len()];
        self.snow_as(self.sky.lying);
    }
    /// So deep all over, by where it stays and how much of it has gone since `peak`.
    fn snow_as(&mut self, lying: f32) {
        let s = &mut self.snow;
        s.peak = if lying > 0. { s.peak.max(lying) } else { 0. };
        let (peak, want) = (s.peak * FULL, lying as f64 * FULL as f64 * s.open as f64);
        // What has gone since is as much everywhere, to begin with, so the thin places are bare first.
        let mut like = [0u32; 256];
        for l in &s.lee { like[*l as usize] += 1; }
        let holds = |gone: f32| like.iter().enumerate().skip(1).map(|(l, n)| *n as f64 * (peak * l as f32 / 100. - gone).clamp(0., 255.) as f64).sum::<f64>();
        let (mut a, mut b) = (0f32, peak * 2.55);
        for _ in 0..18 { let m = (a + b) / 2.; if holds(m) > want { a = m; } else { b = m; } }
        // Nobody keeps to them every hour, but people go where the ways are.
        let way: Vec<bool> = self.floor.soil.iter().map(|k| *k == crate::land::Soil::Path).collect();
        let soaked = self.sky.soaked;
        for c in 0..self.snow.cells.len() {
            let l = self.snow.lee[c];
            if l == 0 { continue; }
            let (x, y) = self.pools.spot(c as u32);
            let i = self.floor.idx(x, y);
            let way = way.get(i).copied().unwrap_or(false);
            let mut deep = (peak * l as f32 / 100. - a).max(0.) * if way { WAYS } else { 1. };
            // A way is trodden out where little lies, and the ground under it is warm or wet as it would be.
            if way { deep = (deep - 12.).max(0.); }
            if self.snow_floats(x, y) || self.sky.hearth(x, y) > 0.1 { deep = 0.; }
            let gone = peak > 0. && a > 1.;
            let f = Flakes { deep: whole(deep, 0.5), wet: if gone && self.sky.warm > 0. { whole(255. * soaked.max(0.3) * (1. - deep / 200.).max(0.), 0.5) } else { 0 }, packed: if way && deep > 0. { TRODDEN as u8 } else if gone { 40 } else { 0 } };
            self.snow.set(c, f);
        }
    }
    /// Snow does not lie on what runs.
    fn snow_floats(&self, x: f32, y: f32) -> bool { match self.pools.at(x, y) { Some((s, _)) => s.row().warmth.melts.is_none() && gem_matter::bank::rests(s).is_none(), None => self.watery(x, y) } }
    /// How deep it lies at a point, 0 to 1.
    pub fn snow_at(&self, x: f32, y: f32) -> f32 { (self.snow.at(x, y).deep as f32 / FULL).min(1.) }
    /// How wet with melt the ground, or what lies on it, is there, 0 to 1. What rain has done is `Sky::soaked`.
    pub fn melt_at(&self, x: f32, y: f32) -> f32 { self.snow.at(x, y).wet as f32 / 255. }
    /// Ice under a foot there: it was water, or snow that melted and set.
    pub fn glazed(&self, x: f32, y: f32) -> bool { let f = self.snow.at(x, y); f.deep > 0 && f.packed as f32 >= GLAZE || self.pools.at(x, y).is_some_and(|p| p.0 == Stuff::Ice) }

    pub(crate) fn snow_step(&mut self) {
        if !self.sky.on || self.snow.open == 0 { return; }
        // Out of the cloud over each place. Where nothing falls anywhere, nobody has to ask.
        let (shed, snows) = (self.clouds.shed > 0., self.sky.snows());
        // Nothing lies, falls or runs: it is asleep.
        if self.snow.all == 0 && self.snow.wet == 0 && !(shed && snows) { if self.snow.peak > 0. { self.snow.peak = 0.; self.sky.lying = 0.; } return; }
        let turn = self.snow.turn;
        self.snow.turn = turn.wrapping_add(1);
        let secs = SHARE as f32 * DT;
        let (round, mut c) = (turn / SHARE, turn % SHARE);
        while c < self.snow.cells.len() {
            let (f, l) = (self.snow.cells[c], self.snow.lee[c]);
            if l > 0 && (shed && snows || f.deep > 0 || f.wet > 0) {
                let (x, y) = self.pools.spot(c as u32);
                let much = if shed { self.clouds.falls_at(x, y) } else { 0. };
                let (falls, rains) = if snows { (much, 0.) } else { (0., much) };
                let warm = self.sky.warm + self.about(x, y) - self.sky_air(x, y) + BELOW * self.sky.hearth(x, y);
                let to = if self.snow_floats(x, y) { Flakes::default() } else { after(f, warm, falls, rains, l as f32 / 100., secs, whim(c, round)) };
                self.snow.set(c, to);
            }
            c += SHARE;
        }
        let lying = (self.snow.all as f32 / FULL / self.snow.open as f32).min(1.);
        self.sky.lying = lying;
        self.snow.peak = self.snow.peak.max(lying);
    }
    /// Something tears at it or comes down on it, `r` round a point: up to `share` of what lies loose there flies, at that speed.
    /// What is packed holds, and more than can be in the air at once is pushed out to the rim.
    pub(crate) fn snow_flung(&mut self, x: f32, y: f32, r: f32, share: f32, speed: f32) {
        if self.snow.all == 0 { return; }
        let n = (r * 1.4 * CELLS as f32).ceil() as i32;
        let (mut taken, mut from, mut rim) = (0u32, vec![], vec![]);
        for j in -n..=n { for i in -n..=n {
            let (cx, cy) = (x + i as f32 / CELLS as f32, y + j as f32 / CELLS as f32);
            let far = (cx - x).hypot(cy - y) / r;
            let Some(c) = self.snow.cell(cx, cy).filter(|c| far <= 1.4 && self.snow.lee[*c] > 0) else { continue };
            // Not through a wall.
            if !crate::nav::clear(&self.floor, x, y, cx, cy, false) { continue; }
            if far > 1. { rim.push(c); continue; }
            let f = self.snow.cells[c];
            let goes = (f.deep as f32 * share * (1. - far * far * 0.6) * (1. - f.packed as f32 / 255.)) as u8;
            if goes == 0 { continue; }
            self.snow.set(c, Flakes { deep: f.deep - goes, ..f });
            taken += goes as u32;
            from.push(c);
        } }
        let crumbs = (taken / CRUMB as u32).min(FLUNG);
        for k in 0..crumbs {
            let c = from[k as usize * from.len() / crumbs as usize];
            let ((cx, cy), a, b) = (self.pools.spot(c as u32), whim(c, k as usize), whim(c, k as usize + 977));
            // Outwards, and from the middle anywhere.
            let way = if (cx - x).hypot(cy - y) < 0.15 { a * std::f32::consts::TAU } else { (cy - y).atan2(cx - x) + (a - 0.5) * 0.9 };
            let v = speed * (0.3 + 0.7 * b);
            self.free(Grain::dust(cx, cy, self.snow_at(cx, cy) * HIGH + 0.03, (way.cos() * v * 0.6, way.sin() * v * 0.6, v), Stuff::Ice, WHITE));
        }
        let left = taken - crumbs * CRUMB as u32;
        if rim.is_empty() { return; }
        for (k, c) in rim.iter().enumerate() {
            let n = rim.len() as u32;
            let more = left * (k as u32 + 1) / n - left * k as u32 / n;
            let f = self.snow.cells[*c];
            self.snow.set(*c, Flakes { deep: (f.deep as u32 + more).min(255) as u8, ..f });
        }
    }
    /// A crumb of ice comes down there. In snow, or where snow would stay, that is what it is from now on.
    pub(crate) fn snow_takes(&mut self, x: f32, y: f32) -> bool {
        let Some(c) = self.snow.cell(x, y).filter(|c| self.snow.lee.get(*c).is_some_and(|l| *l > 0)) else { return false };
        let f = self.snow.cells[c];
        if self.snow_floats(x, y) || f.deep == 0 && self.sky.warm + self.about(x, y) - self.sky_air(x, y) + BELOW * self.sky.hearth(x, y) >= STAYS { return false; }
        let deep = f.deep as f32 + CRUMB;
        // It lies loose on what is packed.
        self.snow.set(c, Flakes { deep: deep.min(255.) as u8, packed: (f.packed as f32 * f.deep as f32 / deep) as u8, ..f });
        true
    }
    /// `secs` of something cold at a point: what is wet there sets.
    pub(crate) fn snow_chill(&mut self, x: f32, y: f32, r: f32, secs: f32) {
        if self.snow.wet == 0 { return; }
        let n = (r * CELLS as f32).ceil() as i32;
        for j in -n..=n { for i in -n..=n {
            let (cx, cy) = (x + i as f32 / CELLS as f32, y + j as f32 / CELLS as f32);
            if (cx - x).hypot(cy - y) > r { continue; }
            let Some(c) = self.snow.cell(cx, cy) else { continue };
            let f = self.snow.cells[c];
            if f.wet > 0 { let to = after(f, crate::tuning::heat::FROST, 0., 0., 0., secs, whim(c, self.sim.beat as usize)); self.snow.set(c, to); }
        } }
    }
    /// So wet and so deep all over, and so deep as it once was. For trying things in.
    pub fn lab_snow(&mut self, soaked: f32, lying: f32, once: f32) {
        (self.sky.soaked, self.sky.lying, self.snow.peak) = (soaked, lying, once.max(lying));
        if self.snow.open == 0 { return; }
        for c in 0..self.snow.cells.len() { self.snow.set(c, Flakes::default()); }
        self.snow_as(lying);
    }
}
