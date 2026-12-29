//! Snow on the ground: ice that fell loose and lies loose, in the cells the pools lie in. A cell knows how deep it is, how much
//! water is in it and how packed it is, and goes by the warmth where it is. So it lies in the lee and not on warm ground, goes
//! first where it is thin, wets the ground it goes from, and sets to glaze when the cold comes back, whether that is the weather's
//! doing or somebody's.
//!
//! It falls on what stands out there by the same law. What nobody has touched has what the open sky has laid all over, and that is
//! kept nowhere. Only where it went otherwise, by a fire, a blow or because the thing came later, has a thing a `Cap` of its own.
//!
//! `Sky::lying` is how deep it lies all over: what counts on floors below, where the clock goes on, and what a save has. When
//! the land is opened the cells are laid by it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::state::*;
use crate::ether::Grain;
use crate::tuning::{DT, season::BELOW, sky::{COVERS, FILLS, MELTS, PUDDLES}, snow::*, wet::{CELLS, DROP}};
use gem_matter::Stuff;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Flakes { pub deep: u8, pub wet: u8, pub packed: u8 }
crate::pack::pack!(Flakes { deep, wet, packed });

/// What lies on top of a thing, by its place in `floor.things`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cap { pub thing: usize, pub on: Flakes }
crate::pack::pack!(Cap { thing, on });

#[derive(Clone, Default)]
pub struct Snow {
    pub w: i32, pub h: i32, /// Nothing at all where there is no sky.
    pub cells: Vec<Flakes>, /// Goes up when any of it can be seen to be different.
    pub rev: u32, /// How deep it was before it began to go, as `Sky::lying`.
    pub peak: f32, /// The depth of all cells together, how many it can lie on, and how many are wet.
    pub all: u64, open: u32, wet: u32,
    /// How much of what falls stays in a cell, 100 for a middling one.
    lee: Vec<u8>, turn: usize, /// Of things, those that have not what all have.
    pub caps: Vec<Cap>, /// So many things stood there when it was laid. On what came later none has fallen yet.
    known: usize, /// What lies on roofs has cells of its own.
    pub roofs: crate::roofs::Roofs, /// And what lies on loose bodies goes with them.
    pub loads: Vec<crate::loads::Load>, /// Water that the ground had no room for and that has not come to a hollow yet, in full cells of a pool.
    runs: f32,
}
// `rev` is for whoever draws it: see `past::takes_over`.
crate::pack::pack!(Snow { w, h, cells, peak, all, open, wet, lee, turn, caps, known, roofs, loads, runs } anew { rev: 0 });
impl Snow { pub(crate) fn sane(&self, wide: i32, high: i32, things: usize) -> bool { self.runs >= 0. && self.runs.is_finite() && self.known <= things && self.loads.iter().all(|l| l.sane()) && self.roofs.sane((wide / CELLS * (high / CELLS)) as usize) && self.caps.iter().all(|c| c.thing < things) && self.lee.len() == self.cells.len() && (self.cells.is_empty() || (self.w, self.h) == (wide, high) && self.cells.len() == (wide * high) as usize) } }

/// The same for a cell every time, and another each round.
pub(crate) fn whim(c: usize, round: usize) -> f32 { let h = (c as u32 ^ (round as u32).wrapping_mul(0x85eb_ca6b)).wrapping_mul(0x9e37_79b1); ((h ^ h >> 15).wrapping_mul(0x2c1b_3c6d) >> 8) as f32 / 16777216. }
/// In whole units, right on the average.
pub(crate) fn whole(v: f32, dice: f32) -> u8 {
    // The two are never added up: next to a big one a dice just short of 1 is 1, and there would be snow out of nothing.
    let low = v.floor();
    (low + (v - low + dice >= 1.) as u8 as f32).clamp(0., 255.) as u8
}

impl Snow {
    fn cell(&self, x: f32, y: f32) -> Option<usize> { let (cx, cy) = ((x * CELLS as f32).floor() as i32, (y * CELLS as f32).floor() as i32); (cx >= 0 && cy >= 0 && cx < self.w && cy < self.h).then_some((cy * self.w + cx) as usize) }
    /// The same, if snow can lie there.
    pub(crate) fn cell_in(&self, x: f32, y: f32) -> Option<usize> { self.cell(x, y).filter(|c| self.lee[*c] > 0) }
    /// So much more in a cell, or as much of it as there is room for: says how much that was.
    pub(crate) fn takes(&mut self, c: usize, much: u32) -> u32 {
        let f = self.cells[c];
        let more = much.smaller(255 - f.deep as u32);
        self.set(c, Flakes { deep: f.deep + more as u8, ..f });
        more
    }
    /// The sky has got in there.
    pub(crate) fn opens(&mut self, tile: usize, wide: i32) {
        let (x, y) = (tile as i32 % wide * CELLS, tile as i32 / wide * CELLS);
        for c in (0..CELLS * CELLS).map(|k| ((y + k / CELLS) * self.w + x + k % CELLS) as usize) { if self.lee[c] == 0 { (self.lee[c], self.open) = (100, self.open + 1); } }
    }
    /// The new roof takes what would fall here. The snow already on the ground melts there.
    pub(crate) fn shelters(&mut self, tile: usize, wide: i32) {
        if self.cells.is_empty() { return; }
        let (x, y) = (tile as i32 % wide * CELLS, tile as i32 / wide * CELLS);
        for c in (0..CELLS * CELLS).map(|k| ((y + k / CELLS) * self.w + x + k % CELLS) as usize) {
            if std::mem::take(&mut self.lee[c]) > 0 { self.open = self.open.saturating_sub(1); }
        }
        self.roofs.shelters(tile);
    }
    pub fn at(&self, x: f32, y: f32) -> Flakes { self.cell(x, y).and_then(|c| self.cells.get(c)).copied().unwrap_or_default() }
    pub(crate) fn set(&mut self, c: usize, to: Flakes) {
        let was = self.cells[c];
        if was == to { return; }
        self.all = self.all + to.deep as u64 - was.deep as u64;
        self.wet = self.wet + (to.wet > 0) as u32 - (was.wet > 0) as u32;
        if shown(to) != shown(was) { self.rev = self.rev.wrapping_add(1); }
        self.cells[c] = to;
    }
    /// Whether there is any, or the water of any, anywhere.
    pub fn lies(&self) -> bool { self.all > 0 || self.wet > 0 || !self.roofs.all.is_empty() || !self.loads.is_empty() }
    /// How far out of the wind a cell is: 1 for a middling one, more in a hollow.
    pub(crate) fn shelter(&self, c: usize) -> f32 { self.lee.get(c).map_or(1., |l| *l as f32 / 100.).larger(0.3) }
    /// A foot comes down there.
    pub(crate) fn trodden(&mut self, x: f32, y: f32) {
        let Some(c) = self.cell(x, y).filter(|c| *c < self.cells.len()) else { return };
        let f = self.cells[c];
        if f.deep == 0 { return; }
        let packed = (f.packed as f32 + PRESSES).smaller(TRODDEN).larger(f.packed as f32) as u8;
        let sinks = SINKS * (1. - f.packed as f32 / 255.);
        self.set(c, Flakes { deep: (f.deep as f32 * (1. - sinks)) as u8, packed, ..f });
    }
    pub(crate) fn to_text(&self) -> String { if self.peak > 0. { format!(" snow={}", self.peak) } else { String::new() } }
    pub(crate) fn from_text(s: Option<&str>) -> Snow { Snow { peak: s.and_then(|s| s.parse::<f32>().ok()).filter(|p| p.is_finite()).unwrap_or(0.).clamp(0., 1.), ..Default::default() } }
}
/// What the picture has of it, in one byte: sixteen depths, and four steps each of wet and packed. Snow the least deep is not 0.
pub fn shown(f: Flakes) -> u8 { f.deep.div_ceil(17) << 4 | (f.wet >> 6) << 2 | f.packed >> 6 }

/// One cell, `secs` later. `warm` degrees there; `falls` so much snow and `rains` so much rain, 0 to 1; `lee` of what falls stays.
pub(crate) fn after(f: Flakes, warm: f32, falls: f32, rains: f32, lee: f32, secs: f32, dice: f32) -> Flakes {
    let (mut deep, mut wet, mut packed) = (f.deep as f32, f.wet as f32, f.packed as f32);
    if falls > 0. && warm < STAYS {
        let new = falls * secs * FULL / COVERS * lee;
        // Fresh snow lies loose on whatever there was.
        packed *= deep / (deep + new).larger(0.01);
        deep += new;
    }
    if deep > 0. && (warm > 0. || rains > 0.) {
        let thin = 1. + DARK * (1. - deep / THIN).larger(0.);
        let goes = ((warm.larger(0.) * MELTS + rains * 0.01) * FULL * secs * thin * (1. - HOLDS * packed / 255.)).smaller(deep);
        deep -= goes;
        wet += goes * GIVES;
    }
    if warm < 0. && wet > 0. {
        let sets = (-warm * SETS * secs).smaller(wet);
        wet -= sets;
        if deep > 0. { packed += ((GLAZE + 55.) - packed).larger(0.) * (sets / HARD).smaller(1.); }
    } else { wet -= 255. * secs / DRINKS; }
    if deep < 0.5 { packed = 0.; }
    Flakes { deep: whole(deep, dice), wet: whole(wet, dice), packed: whole(packed, dice) }
}

impl World {
    /// The land has been opened: what snow there is, is laid where it would have stayed.
    pub(crate) fn snow_lay(&mut self) {
        let (peak, rev, f) = (self.snow.peak, self.snow.rev.wrapping_add(1), &self.floor);
        self.snow = Snow { peak, rev, roofs: crate::roofs::Roofs::none(self.snow.roofs.rev.wrapping_add(1)), ..Default::default() };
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
        self.caps_lay();
        self.roofs_lay();
        self.loads_lay();
    }
    /// So deep all over, by where it stays and how much of it has gone since `peak`.
    fn snow_as(&mut self, lying: f32) {
        let s = &mut self.snow;
        s.peak = if lying > 0. { s.peak.larger(lying) } else { 0. };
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
            let mut deep = (peak * l as f32 / 100. - a).larger(0.) * if way { WAYS } else { 1. };
            // A way is trodden out where little lies, and the ground under it is warm or wet as it would be.
            if way { deep = (deep - 12.).larger(0.); }
            if self.snow_floats(x, y) || self.sky.hearth(x, y) > 0.1 { deep = 0.; }
            let gone = peak > 0. && a > 1.;
            let f = Flakes { deep: whole(deep, 0.5), wet: if gone && self.sky.warm > 0. { whole(255. * soaked.larger(0.3) * (1. - deep / 200.).larger(0.), 0.5) } else { 0 }, packed: if way && deep > 0. { TRODDEN as u8 } else if gone { 40 } else { 0 } };
            self.snow.set(c, f);
        }
    }
    /// Snow does not lie on what runs.
    fn snow_floats(&self, x: f32, y: f32) -> bool { match self.pools.at(x, y) { Some((s, _)) => s.row().warmth.melts.is_none() && gem_matter::bank::rests(s).is_none(), None => self.watery(x, y) } }
    /// How deep it lies at a point, 0 to 1.
    pub fn snow_at(&self, x: f32, y: f32) -> f32 { (self.snow.at(x, y).deep as f32 / FULL).smaller(1.) }
    /// How wet with melt the ground, or what lies on it, is there, 0 to 1. What rain has done is `Sky::soaked`.
    pub fn melt_at(&self, x: f32, y: f32) -> f32 { self.snow.at(x, y).wet as f32 / 255. }
    /// Ice under a foot there: it was water, or snow that melted and set.
    pub fn glazed(&self, x: f32, y: f32) -> bool { self.glaze_at(x, y) > 0. || self.frozen_over(x, y) || self.pools.at(x, y).is_some_and(|p| p.0 == Stuff::Ice) }
    /// How near snow there is to being ice all through, 0 to 1: trodden is not, what melted and set is.
    pub(crate) fn glaze_at(&self, x: f32, y: f32) -> f32 { let f = self.snow.at(x, y); if f.deep == 0 { 0. } else { ((f.packed as f32 - GLAZE) / (255. - GLAZE)).clamp(0., 1.) } }

    pub(crate) fn snow_step(&mut self) {
        if !self.sky.on || self.snow.open == 0 { return; }
        // Out of the cloud over each place. Where nothing falls anywhere, nobody has to ask.
        let (shed, snows) = (self.clouds.shed > 0., self.sky.snows());
        // Nothing lies, falls or runs: it is asleep.
        if !self.snow.lies() && !(shed && snows) { if self.snow.peak > 0. { self.snow.peak = 0.; self.sky.lying = 0.; } self.snow.caps.clear(); self.snow.known = self.floor.things.len(); return; }
        let turn = self.snow.turn;
        self.snow.turn = turn.wrapping_add(1);
        let secs = SHARE as f32 * DT;
        let (round, mut c) = (turn / SHARE, turn % SHARE);
        while c < self.snow.cells.len() {
            let (f, l) = (self.snow.cells[c], self.snow.lee[c]);
            if l > 0 && shed && snows || f.deep > 0 || f.wet > 0 {
                let (x, y) = self.pools.spot(c as u32);
                let much = if l > 0 && shed { self.clouds.falls_at(x, y) } else { 0. };
                let (falls, rains) = if snows { (much, 0.) } else { (0., much) };
                let warm = self.sky.warm + self.about(x, y) - self.sky_air(x, y) + BELOW * self.sky.hearth(x, y);
                let to = if self.snow_floats(x, y) { Flakes::default() } else { after(f, warm, falls, rains, l as f32 / 100., secs, whim(c, round)) };
                // Ground that is full of water drinks no more of it.
                if to.wet == 255 && to.deep < f.deep { self.snow.runs += (f.deep - to.deep) as f32 / CRUMB * DROP; }
                self.snow.set(c, to);
            }
            c += SHARE;
        }
        self.melt_stands();
        self.snow_on_things(turn, secs);
        self.roofs_step(turn, secs);
        self.loads_step(turn, secs);
        let lying = (self.snow.all as f32 / FULL / self.snow.open as f32).smaller(1.);
        self.sky.lying = lying;
        self.snow.peak = self.snow.peak.larger(lying);
    }
    /// What has melted and found no room in the ground comes to the hollows that rain fills too: to the more of them the more of
    /// the land is wet. The snow that lay in one is water with it.
    fn melt_stands(&mut self) {
        if self.snow.runs <= 0. { return; }
        // The last of it goes into the ground.
        if self.snow.wet == 0 { self.snow.runs = 0.; return; }
        let share = self.snow.wet as f32 / self.snow.open as f32;
        let stands = Stuff::Water.row().flow.map_or(0., |f| f.stands);
        if self.pools.cells.len() * 5 > PUDDLES * 4 { return; }
        for _ in 0..FILLS {
            let Some(at) = self.sky.hollow(share).filter(|_| self.snow.runs > 0.) else { return };
            let (x, y) = self.pools.spot(at);
            let has = match self.pools.at(x, y) { None => 0., Some((Stuff::Water, d)) => d, Some(_) => continue };
            let more = (stands - has).smaller(stands * 0.2).smaller(self.snow.runs);
            if more <= 0. || !self.pools.put(at, Stuff::Water, has + more) { continue; }
            self.pools.run.came(Stuff::Water, more);
            self.snow.runs += self.snow.cells[at as usize].deep as f32 / CRUMB * DROP - more;
            self.snow.set(at as usize, Flakes::default());
        }
    }
    /// Something tears at it or comes down on it, `r` round a point: up to `share` of what lies loose there flies, at that speed.
    /// What is packed holds, and more than can be in the air at once is pushed out to the rim.
    pub(crate) fn snow_flung(&mut self, x: f32, y: f32, r: f32, share: f32, speed: f32) {
        if self.snow.all == 0 { return; }
        let n = (r * 1.4 * CELLS as f32).ceil() as i32;
        let (mut taken, mut from, mut rim) = (0u32, vec![], vec![]);
        for j in -n..=n { for i in -n..=n {
            let (cx, cy) = (x + i as f32 / CELLS as f32, y + j as f32 / CELLS as f32);
            let far = (cx - x).hypotenuse(cy - y) / r;
            let Some(c) = self.snow.cell(cx, cy).filter(|c| far <= 1.4 && self.snow.lee[*c] > 0) else { continue };
            // Not through a wall, nor off the top of one.
            if !self.floor.tile(cx, cy).open() || !crate::nav::clear(&self.floor, x, y, cx, cy, false) { continue; }
            if far > 1. { rim.push(c); continue; }
            let f = self.snow.cells[c];
            let goes = (f.deep as f32 * share * (1. - far * far * 0.6) * (1. - f.packed as f32 / 255.)) as u8;
            if goes == 0 { continue; }
            self.snow.set(c, Flakes { deep: f.deep - goes, ..f });
            taken += goes as u32;
            from.push(c);
        } }
        let crumbs = (taken / CRUMB as u32).smaller(FLUNG);
        for k in 0..crumbs {
            let c = from[k as usize * from.len() / crumbs as usize];
            let ((cx, cy), a, b) = (self.pools.spot(c as u32), whim(c, k as usize), whim(c, k as usize + 977));
            // Outwards, and from the middle anywhere.
            let way = if (cx - x).hypotenuse(cy - y) < 0.15 { a * std::f32::consts::TAU } else { (cy - y).arctangent2(cx - x) + (a - 0.5) * 0.9 };
            let v = speed * (0.3 + 0.7 * b);
            self.free(Grain::dust(cx, cy, self.snow_at(cx, cy) * HIGH + 0.03, (way.cosine() * v * 0.6, way.sine() * v * 0.6, v), Stuff::Ice, WHITE));
        }
        self.snow_heaps(&rim, taken - crumbs * CRUMB as u32);
    }
    /// So much more lies on these cells, as much on each.
    pub(crate) fn snow_heaps(&mut self, on: &[usize], much: u32) {
        let n = on.len() as u32;
        for (k, c) in on.iter().enumerate() {
            let more = much * (k as u32 + 1) / n - much * k as u32 / n;
            self.snow_piles(*c, more);
        }
    }
    /// So much comes down on one cell. What has no room on it rolls off to the nearest that has, on the same ground or the same rock.
    fn snow_piles(&mut self, c: usize, much: u32) {
        let mut much = much - self.snow.takes(c, much);
        let open = |w: &World, c: usize| { let (x, y) = w.pools.spot(c as u32); w.floor.tile(x, y).open() };
        let (here, (x, y)) = (open(self, c), (c as i32 % self.snow.w, c as i32 / self.snow.w));
        for r in 1..=ROLLS {
            for (a, b) in (-r..=r).flat_map(|b| (-r..=r).map(move |a| (a, b))).filter(|(a, b)| a.abs().larger(b.abs()) == r) {
                if much == 0 { return; }
                if x + a < 0 || y + b < 0 || x + a >= self.snow.w || y + b >= self.snow.h { continue; }
                let to = ((y + b) * self.snow.w + x + a) as usize;
                if self.snow.lee[to] > 0 && open(self, to) == here { much -= self.snow.takes(to, much); }
            }
        }
    }

    /// What the open sky has laid on a thing that nobody touched, or on what is left of it; none for what has no sky over it or stands on warm ground.
    fn cap_laid(&self, i: usize) -> Option<Flakes> {
        let t = self.floor.things.get(i).filter(|t| self.sky.on && self.sky.over(self.floor.idx(t.x, t.y)))?;
        Some(Flakes { deep: if self.sky.hearth(t.x, t.y) > 0.1 { 0 } else { (self.sky.lying * FULL) as u8 }, ..Default::default() })
    }
    /// What lies on top of a thing.
    pub fn snow_on(&self, i: usize) -> Flakes {
        let Some(laid) = self.cap_laid(i) else { return Flakes::default() };
        self.snow.caps.iter().find(|c| c.thing == i).map_or(if i < self.snow.known && !self.floor.things[i].gone { laid } else { Flakes::default() }, |c| c.on)
    }
    /// The same for whoever only knows where it stands, 0 to 1.
    pub fn snow_over(&self, x: f32, y: f32) -> f32 {
        if !self.sky.on || self.sky.lying <= 0. && self.snow.caps.is_empty() || !self.sky.over(self.floor.idx(x, y)) || self.sky.hearth(x, y) > 0.1 { return 0.; }
        let near = |c: &&Cap| { let t = &self.floor.things[c.thing]; (t.x - x).abs() < 0.3 && (t.y - y).abs() < 0.3 };
        // Of two in one place the later one stands there.
        self.snow.caps.iter().filter(near).max_by_key(|c| c.thing).map_or(self.sky.lying, |c| c.on.deep as f32 / FULL).smaller(1.)
    }
    fn cap_is(&mut self, i: usize, on: Flakes) { match self.snow.caps.iter_mut().find(|c| c.thing == i) { Some(c) => c.on = on, None => self.snow.caps.push(Cap { thing: i, on }) } }
    /// It has none, though there be some all round: it is new there, or it has burnt down and this is what is left of it.
    pub(crate) fn snow_bared(&mut self, i: usize) { if self.cap_laid(i).is_some_and(|l| l.deep > 0) { self.cap_is(i, Flakes::default()); } }
    /// It is laid on all that stands there, but for what is too warm for any: a fire kept it off for as long as that has burnt.
    fn caps_lay(&mut self) {
        self.snow.caps.clear();
        self.snow.known = self.floor.things.len();
        for i in 0..self.snow.known { let t = &self.floor.things[i]; if !t.gone && self.sky.warm + self.about(t.x, t.y) - self.sky_air(t.x, t.y) > KEEPS_OFF { self.snow_bared(i); } }
    }
    /// Nothing of it stands there any more: what lay on it comes down, and nobody has to remember it.
    pub(crate) fn snow_drops(&mut self, i: usize) { self.snow_shaken(i, 1.); self.snow.caps.retain(|c| c.thing != i); }
    /// By the law of the ground, and only for what has not what all have: what a fire warms, what was struck, what came later.
    fn snow_on_things(&mut self, turn: usize, secs: f32) {
        let n = self.floor.things.len();
        for i in self.snow.known.smaller(n)..n { if !self.floor.things[i].gone { self.snow_bared(i); } }
        self.snow.known = n;
        let (round, mut i) = (turn / SHARE, turn % SHARE);
        while i < n {
            let own = self.snow.caps.iter().position(|c| c.thing == i);
            let at = i;
            i += SHARE;
            let Some(laid) = self.cap_laid(at) else { if let Some(k) = own { self.snow.caps.swap_remove(k); } continue };
            let (x, y) = (self.floor.things[at].x, self.floor.things[at].y);
            let more = self.about(x, y) - self.sky_air(x, y);
            if own.is_none() && (more < 1. || laid.deep == 0 || self.floor.things[at].gone) { continue; }
            let much = if self.clouds.shed > 0. { self.clouds.falls_at(x, y) } else { 0. };
            let (falls, rains) = if self.sky.snows() { (much, 0.) } else { (0., much) };
            let to = after(own.map_or(laid, |k| self.snow.caps[k].on), self.sky.warm + more + BELOW * self.sky.hearth(x, y), falls, rains, 1., secs, whim(at, round));
            // It has come to what lies all round again: nobody has to remember it.
            if let Some(k) = own && to.deep.abs_diff(laid.deep) <= 2 && (more < 1. || laid.deep == 0) { self.snow.caps.swap_remove(k); } else { self.cap_is(at, to); }
        }
    }
    /// A thing is shaken: that much of what lies loose on it flies off its top and comes down as snow, all of it.
    pub(crate) fn snow_shaken(&mut self, i: usize, share: f32) {
        let on = self.snow_on(i);
        let goes = (on.deep as f32 * share * (1. - on.packed as f32 / 255.)) as u8;
        if goes == 0 { return; }
        self.cap_is(i, Flakes { deep: on.deep - goes, ..on });
        let t = &self.floor.things[i];
        let Some((f, _)) = crate::props::stance(t) else { return };
        let (x, y, plan) = (t.x, t.y, gem_matter::plan(f));
        // From how far round it falls, and from how high.
        let (r, low, top) = if crate::green::is_tree(t.kind) { gem_matter::tree::crown(f) } else { (plan.size.0 * 0.5, plan.size.1, plan.size.1) };
        let n = (r * CELLS as f32).ceil() as i32;
        let mut under = vec![];
        for j in -n..=n { for i in -n..=n {
            let (cx, cy) = (x + i as f32 / CELLS as f32, y + j as f32 / CELLS as f32);
            if (cx - x).hypotenuse(cy - y) <= r.larger(0.3) && let Some(c) = self.snow.cell(cx, cy).filter(|c| self.snow.lee[*c] > 0) { under.push(c); }
        } }
        if under.is_empty() { return; }
        // Of a crown not every place has a bough with a level top.
        let taken = (goes as f32 * under.len() as f32 * if top > low { BOUGHS } else { 1. }) as u32;
        let crumbs = (taken / CRUMB as u32).smaller(FLUNG);
        for k in 0..crumbs {
            let c = under[k as usize * under.len() / crumbs as usize];
            let ((cx, cy), a, b) = (self.pools.spot(c as u32), whim(c, k as usize), whim(c, k as usize + 977));
            // Over rock it does not fly: it lies on top of that at once.
            if !self.floor.tile(cx, cy).open() { self.snow_heaps(&[c], CRUMB as u32); continue; }
            let way = (cy - y).arctangent2(cx - x) + (a - 0.5);
            self.free(Grain::dust(cx, cy, low + (top - low) * b + 0.05, (way.cosine() * SHAKEN * a, way.sine() * SHAKEN * a, SHAKEN * b), Stuff::Ice, WHITE));
        }
        self.snow_heaps(&under, taken - crumbs * CRUMB as u32);
    }
    /// A crumb of ice comes down there. In snow, or where snow would stay, that is what it is from now on.
    pub(crate) fn snow_takes(&mut self, x: f32, y: f32) -> bool {
        let Some(c) = self.snow.cell(x, y).filter(|c| self.snow.lee.get(*c).is_some_and(|l| *l > 0)) else { return false };
        let f = self.snow.cells[c];
        if self.snow_floats(x, y) || f.deep == 0 && self.sky.warm + self.about(x, y) - self.sky_air(x, y) + BELOW * self.sky.hearth(x, y) >= STAYS { return false; }
        // It lies loose on what is packed.
        self.snow.set(c, Flakes { packed: (f.packed as f32 * f.deep as f32 / (f.deep as f32 + CRUMB)) as u8, ..f });
        self.snow_piles(c, CRUMB as u32);
        true
    }
    /// `secs` of something cold at a point: what is wet there sets.
    pub(crate) fn snow_chill(&mut self, x: f32, y: f32, r: f32, secs: f32) {
        if self.snow.wet == 0 { return; }
        let n = (r * CELLS as f32).ceil() as i32;
        for j in -n..=n { for i in -n..=n {
            let (cx, cy) = (x + i as f32 / CELLS as f32, y + j as f32 / CELLS as f32);
            if (cx - x).hypotenuse(cy - y) > r { continue; }
            let Some(c) = self.snow.cell(cx, cy) else { continue };
            let f = self.snow.cells[c];
            if f.wet > 0 { let to = after(f, crate::tuning::heat::FROST, 0., 0., 0., secs, whim(c, self.sim.beat as usize)); self.snow.set(c, to); }
        } }
    }
    /// So wet and so deep all over, and so deep as it once was. For trying things in.
    pub fn lab_snow(&mut self, soaked: f32, lying: f32, once: f32) {
        (self.sky.soaked, self.sky.lying, self.snow.peak) = (soaked, lying, once.larger(lying));
        if self.snow.open == 0 { return; }
        for c in 0..self.snow.cells.len() { self.snow.set(c, Flakes::default()); }
        self.snow_as(lying);
        self.caps_lay();
        self.roofs_lay();
        self.loads_lay();
    }
}
