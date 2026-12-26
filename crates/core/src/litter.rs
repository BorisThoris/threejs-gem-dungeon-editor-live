//! What trees have let go and what has been cut: leaves on the ground, in the cells the pools and the snow lie in. They go with
//! the wind while they are dry, as far as something stands in the way or the ground is out of it; they rot by warmth and damp, so
//! they last a winter and not a spring; they burn when they are dry; and a foot that goes through them can be heard.
//!
//! None of it is kept. What lies when the land is opened follows from the days there have been, as the leaves on the trees do.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::state::*;
use crate::ether::Grain;
use crate::sky::dice;
use crate::tuning::{DT, litter::*, wet::CELLS};
use gem_matter::Stuff;

/// How thick they lie, 0 to 255, and whose they are, by `HUES`: leaves, or petals.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Fallen { pub deep: u8, pub hue: u8 }
crate::pack::pack!(Fallen { deep, hue });
#[derive(Clone, Default)]
pub struct Litter { pub w: i32, pub h: i32, /// Nothing at all where there is no sky.
    pub cells: Vec<Fallen>, /// Goes up when any of it can be seen to be different.
    pub rev: u32, pub all: u64, turn: usize }
// `rev` is for whoever draws it: see `past::takes_over`.
crate::pack::pack!(Litter { w, h, cells, all, turn } anew { rev: 0 });
impl Litter { pub(crate) fn sane(&self, wide: i32, high: i32) -> bool { self.cells.is_empty() || (self.w, self.h) == (wide, high) && self.cells.len() == (wide * high) as usize } }

impl Litter {
    fn cell(&self, x: f32, y: f32) -> Option<usize> { let (cx, cy) = ((x * CELLS as f32).floor() as i32, (y * CELLS as f32).floor() as i32); (cx >= 0 && cy >= 0 && cx < self.w && cy < self.h).then_some((cy * self.w + cx) as usize) }
    pub fn at(&self, x: f32, y: f32) -> Fallen { self.cell(x, y).and_then(|c| self.cells.get(c)).copied().unwrap_or_default() }
    fn set(&mut self, c: usize, to: Fallen) {
        let was = self.cells[c];
        if was == to { return; }
        self.all = self.all + to.deep as u64 - was.deep as u64;
        if (shown(to.deep), to.hue) != (shown(was.deep), was.hue) { self.rev = self.rev.wrapping_add(1); }
        self.cells[c] = to;
    }
    /// So much more of them. What there is more of gives the colour.
    fn add(&mut self, c: usize, much: u32, hue: u8) { let f = self.cells[c]; self.set(c, Fallen { deep: (f.deep as u32 + much).min(255) as u8, hue: if much > f.deep as u32 { hue } else { f.hue } }); }
}
/// What the picture has of how thick they lie: nothing, a clump, two, or more, which hides nearly all of the ground.
pub fn shown(deep: u8) -> u8 { (deep as u32).div_ceil(CLUMP).min(3) as u8 }
/// Whose leaves they are, as they lie.
pub fn hue_of(k: ThingKind) -> u8 { match k { ThingKind::Oak => 1, ThingKind::Birch => 2, ThingKind::Bush => 3, _ => 0 } }
fn hue_like(rgb: [u8; 3]) -> u8 { HUES.iter().position(|h| *h == rgb).unwrap_or(0) as u8 }

impl World {
    /// The land has been opened, and the leaves on the trees are known: what they let go before that lies where it would by now.
    pub(crate) fn litter_lay(&mut self) {
        let rev = self.litter.rev.wrapping_add(1);
        self.litter = Litter { rev, ..Default::default() };
        if !self.sky.on { return; }
        (self.litter.w, self.litter.h) = (self.floor.w * CELLS, self.floor.h * CELLS);
        self.litter.cells = vec![Fallen::default(); (self.litter.w * self.litter.h) as usize];
        for i in 0..self.floor.things.len() {
            let lies = self.lies_under(i);
            if lies > 0. { self.sheds(i, lies, false); }
            self.petals_lay(i);
        }
    }
    /// A tree lets go so much of its crown. Near the player they are seen to come down.
    pub(crate) fn sheds(&mut self, i: usize, much: f32, seen: bool) {
        if self.litter.cells.is_empty() { return; }
        let t = &self.floor.things[i];
        let (x, y, hue) = (t.x, t.y, hue_of(t.kind));
        let (r, clumps) = if t.kind == ThingKind::Bush { (0.8, CROWN.1) } else { (CROWN.2, CROWN.0) };
        let n = (much * clumps + dice(self.sim.beat, i as u32, 71)) as u32;
        let near = seen && self.anybody(|p| (x - p.x).hypotenuse(y - p.y) < SEEN);
        for k in 0..n {
            let d = |j| dice(self.sim.beat ^ k.wrapping_mul(0x9e37), i as u32, j);
            let (a, far, high) = (d(72) * std::f32::consts::TAU, r * d(73).sqrt(), 1.4 + d(74));
            let (px, py) = (x + a.cosine() * far, y + a.sine() * far);
            if !self.floor.tile(px, py).open() { continue; }
            let w = self.wind_at(px, py);
            if near { self.free(Grain::dust(px, py, high, (w.0 * 0.25, w.1 * 0.25, 0.), Stuff::Leaf, HUES[hue as usize])); }
            else { self.litter_takes(px + w.0 * 0.1, py + w.1 * 0.1, hue); }
        }
    }
    /// Loose leaves come down there, and lie with the others. Not under a roof, and not on water.
    pub(crate) fn litter_takes(&mut self, x: f32, y: f32, hue: u8) -> bool {
        let Some(c) = self.litter.cell(x, y).filter(|c| *c < self.litter.cells.len()) else { return false };
        if !self.lies_open(x, y) { return false; }
        self.litter.add(c, if hue == PETALS { PETAL } else { CLUMP }, hue);
        true
    }
    fn lies_open(&self, x: f32, y: f32) -> bool { self.floor.under_sky(x, y) && !self.watery(x, y) && self.pools.at(x, y).is_none_or(|p| p.0.row().warmth.melts.is_some() || gem_matter::bank::rests(p.0).is_some()) }
    pub(crate) fn litter_lands(&mut self, g: &Grain) -> bool { !self.litter.cells.is_empty() && g.heat <= 0. && self.litter_takes(g.x, g.y, if g.stuff == Stuff::Petal { PETALS } else { hue_like(g.rgb) }) }
    /// How thick they lie at a point, 0 to 1. Snow lies over them.
    pub fn litter_at(&self, x: f32, y: f32) -> f32 { self.litter.at(x, y).deep as f32 / 255. }

    pub(crate) fn litter_step(&mut self) {
        if self.litter.all == 0 { return; }
        let turn = self.litter.turn;
        self.litter.turn = turn.wrapping_add(1);
        let secs = SHARE as f32 * DT;
        let mut c = turn % SHARE;
        while c < self.litter.cells.len() {
            let f = self.litter.cells[c];
            let (at, by) = (c, dice(turn as u32, c as u32, 75));
            c += SHARE;
            if f.deep == 0 { continue; }
            let (x, y) = self.pools.spot(at as u32);
            let snow = self.snow.at(x, y);
            let damp = self.sky.soaked.larger(snow.wet as f32 / 255.);
            let goes = (rots(self.sky.warm, damp) * if f.hue == PETALS { TENDER } else { 1. } * secs / crate::tuning::sky::DAY as f32 * f.deep as f32 + by) as u8;
            let deep = f.deep - goes.smaller(f.deep);
            self.litter.set(at, Fallen { deep, hue: if deep == 0 { 0 } else { f.hue } });
            // Wet leaves lie flat, and nothing under snow goes anywhere.
            if deep == 0 || damp > 0.5 || snow.deep > 0 { continue; }
            let w = self.wind_at(x, y);
            let v = w.0.hypotenuse(w.1);
            if v < LIFTS { continue; }
            let moves = (deep as f32 * ((v - LIFTS) / BLOWN).smaller(0.5) / self.snow.shelter(at)) as u32;
            if moves == 0 { continue; }
            let step = (1. + by * 2.) / CELLS as f32;
            let (tx, ty) = (x + w.0 / v * step, y + w.1 / v * step);
            // Against a wall they stay, and that is how a drift begins.
            if !self.floor.tile(tx, ty).open() { continue; }
            let Some(to) = self.litter.cell(tx, ty).filter(|to| *to != at) else { continue };
            let there = self.litter.cells[to].deep as u32;
            // What goes out on the water is gone with it.
            let moves = if self.lies_open(tx, ty) { let n = moves.smaller(255 - there); self.litter.add(to, n, f.hue); n } else { moves };
            self.litter.set(at, Fallen { deep: deep - moves as u8, hue: f.hue });
        }
    }
    /// A foot goes through them. They are thrown up if they are dry, and whoever listens hears it.
    pub(crate) fn litter_trod(&mut self, who: u32, x: f32, y: f32, face: f32) {
        let f = self.litter.at(x, y);
        // Petals make no noise.
        if f.hue == PETALS || (f.deep as u32) < CLUMP * 2 || self.snow.at(x, y).deep > 0 || self.sky.soaked > 0.5 { return; }
        let Some(c) = self.litter.cell(x, y) else { return };
        self.noise(x, y, RUSTLES * (f.deep as f32 / 128.).smaller(1.), who == 0);
        self.litter.set(c, Fallen { deep: f.deep - (CLUMP * 2) as u8, ..f });
        for k in 0..2 { let (a, b) = (face + (dice(self.sim.beat, c as u32, k) - 0.5) * 1.6, dice(self.sim.beat, c as u32, k + 5)); self.free(Grain::dust(x, y, 0.08, (a.cosine() * (0.6 + b), a.sine() * (0.6 + b), 1.2 + b), Stuff::Leaf, HUES[f.hue as usize])); }
    }
    /// Something tears at the ground round a point: what lies there flies, as much as can.
    pub(crate) fn litter_flung(&mut self, push: &crate::shove::Shove, speed: f32) {
        let ((x, y), r) = (push.at, push.reach());
        if self.litter.all == 0 { return; }
        let n = (r * CELLS as f32).ceil() as i32;
        let mut left = FLUNG;
        for j in -n..=n { for i in -n..=n {
            let (cx, cy) = (x + i as f32 / CELLS as f32, y + j as f32 / CELLS as f32);
            let Some(c) = self.litter.cell(cx, cy) else { continue };
            let f = self.litter.cells[c];
            let much = if f.hue == PETALS { PETAL } else { CLUMP };
            if (f.deep as u32) < much || left == 0 { continue; }
            let Some(p) = push.on(cx, cy) else { continue };
            left -= 1;
            self.litter.set(c, Fallen { deep: f.deep - much as u8, ..f });
            let (a, v) = (p.way.1.arctangent2(p.way.0), speed * (0.4 + 0.6 * dice(self.sim.beat, c as u32, 9)));
            self.free(Grain::dust(cx, cy, 0.1, (a.cosine() * v * 0.6, a.sine() * v * 0.6, v), if f.hue == PETALS { Stuff::Petal } else { Stuff::Leaf }, HUES[f.hue as usize]));
        } }
    }
    /// How long what lies on a tile would burn if it were dry, in seconds.
    pub(crate) fn litter_fuel(&self, tx: i32, ty: i32) -> f32 {
        if self.litter.all == 0 { return 0.; }
        BURNS * self.litter_on(tx, ty).map(|c| self.litter.cells[c].deep as f32).sum::<f32>() / (255 * CELLS * CELLS) as f32
    }
    /// So thick there, and whose. For trying things in.
    pub fn lab_litter(&mut self, x: f32, y: f32, deep: u8, hue: u8) { if let Some(c) = self.litter.cell(x, y).filter(|c| *c < self.litter.cells.len()) { self.litter.set(c, Fallen { deep, hue }); } }
    pub(crate) fn litter_burnt(&mut self, tx: i32, ty: i32) { if self.litter.all > 0 { for c in self.litter_on(tx, ty).collect::<Vec<_>>() { self.litter.set(c, Fallen::default()); } } }
    fn litter_on(&self, tx: i32, ty: i32) -> impl Iterator<Item = usize> + '_ { (0..CELLS * CELLS).filter_map(move |k| self.litter.cell(tx as f32 + (0.5 + (k % CELLS) as f32) / CELLS as f32, ty as f32 + (0.5 + (k / CELLS) as f32) / CELLS as f32)) }
}
/// What share of them goes in a day of so many degrees, `damp` 0 to 1.
pub(crate) fn rots(warm: f32, damp: f32) -> f32 { ROTS * warm.larger(0.) / 10. * (0.3 + damp) }
