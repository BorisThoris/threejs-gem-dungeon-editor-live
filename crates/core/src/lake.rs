//! Ice on still water under the open sky. Each tile of it has a sheet so thick, which grows from the shore when it is cold and
//! goes when it is not, and near a fire. What it carries is asked of the bank, as for any slab: ice that is given more than
//! that cracks, says so, and breaks. Whoever goes through is in the water, with their light out.
//!
//! The middle of a lake is too deep to wade. Somebody goes over ice, or jumps in beside an intact towline. Whoever is already
//! out when the ice goes, in the water or on an island, swims: the deep is open for as long as they are.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::season::year_at;
use crate::sky::{Sky, weather};
use crate::state::*;
use crate::tuning::{DT, PLAYER_R, lake::*, noise, sky::{DAY, FREEZES}, wet::{CELLS, SLIPS}};
use gem_matter::Stuff;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Sheet { pub tile: u32, /// How many tiles from the shore.
    pub far: u8, /// Too deep to wade.
    pub deep: bool, /// In tiles.
    pub thick: f32, /// 0 whole, 1 through.
    pub cracked: f32 }
crate::pack::pack!(Sheet { tile, far, deep, thick, cracked });

#[derive(Clone, Default)]
pub struct Lake { pub sheets: Vec<Sheet>, /// Where a tile's is among them, and one more; nothing at all where there is none.
    at: Vec<u16>, /// Ground that only the deep leads to.
    cut: Vec<bool>, turn: usize, /// Somebody is out there with no ice under them.
    out: bool, /// Goes up when any of it can be seen to be different.
    pub rev: u32 }
// `rev` is for whoever draws it: see `past::takes_over`.
crate::pack::pack!(Lake { sheets, at, cut, turn, out } anew { rev: 0 });

/// What a sheet carries for as long as one likes, in grains of stone.
pub fn carries(thick: f32) -> f32 { Stuff::Ice.slab(thick, 1., 0, 0) }

/// So thick after so long at so many degrees, so far from the shore. The thicker it is, the slower the cold gets through it, and
/// the more water there is under it, the longer that keeps its warmth.
pub(crate) fn grown(thick: f32, far: u8, warm: f32, secs: f32) -> f32 {
    if warm > 0. { return (thick - warm * THAWS * secs).larger(0.); }
    if thick == 0. && warm > FREEZES { return 0.; }
    (thick * thick - 2. * warm * GROWS / (1. + far as f32 * KEEPS) * secs).sqrt().smaller(MOST)
}

/// How far a cell is from the nearest line ice breaks along, in floes: it goes in pieces, and not in crumbs.
fn seam(x: i32, y: i32) -> f32 {
    let (i, j) = (x.div_euclid(FLOE), y.div_euclid(FLOE));
    let (mut near, mut next) = (f32::MAX, f32::MAX);
    for (a, b) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (i + a, j + b))) {
        // Mixed twice, or floes beside each other lie in rows.
        let dice = |n: u32| { let h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca6b) ^ n.wrapping_mul(0xc2b2_ae35); let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); let h = (h ^ h >> 13).wrapping_mul(0x297a_2d39); (h >> 8) as f32 / 16777216. };
        let d = ((a as f32 + dice(1)) * FLOE as f32 - x as f32).hypotenuse((b as f32 + dice(2)) * FLOE as f32 - y as f32) / FLOE as f32;
        if d < near { (near, next) = (d, near); } else { next = next.smaller(d); }
    }
    next - near
}

impl Lake {
    pub(crate) fn sane(&self, tiles: usize) -> bool {
        (self.at.len() == tiles || self.at.is_empty() && self.sheets.is_empty()) && self.cut.len() == self.at.len() && self.at.iter().all(|n| *n as usize <= self.sheets.len())
            && self.sheets.iter().enumerate().all(|(k, s)| self.at.get(s.tile as usize) == Some(&(k as u16 + 1)) && (0. ..=MOST).contains(&s.thick) && (0. ..=1.).contains(&s.cracked))
    }
    fn on(&self, tile: usize) -> Option<usize> { self.at.get(tile).and_then(|n| (*n as usize).checked_sub(1)) }
    /// The sheet over a tile, if there is ice there.
    pub fn sheet(&self, tile: usize) -> Option<&Sheet> { self.on(tile).map(|k| &self.sheets[k]).filter(|s| s.thick > 0.) }
    /// The ice of each cell that has any, by its place in the pools' grid, and how thick that is there: ragged where it is thin, and
    /// open along its cracks.
    pub fn cells(&self, wide: i32) -> impl Iterator<Item = (u32, f32)> + '_ {
        self.sheets.iter().filter(|s| s.thick > 0.).flat_map(move |s| {
            let (x, y) = (s.tile as i32 % wide * CELLS, s.tile as i32 / wide * CELLS);
            (0..CELLS * CELLS).filter_map(move |k| {
                let at = ((y + k / CELLS) * wide * CELLS + x + k % CELLS) as u32;
                let dice = crate::wet::whim(at);
                (s.thick > RAGGED * dice && (s.cracked == 0. || seam(x + k % CELLS, y + k / CELLS) >= s.cracked * GAPES)).then_some((at, s.thick))
            })
        })
    }
    /// Where feet may go on it: over ice, and anywhere for as long as somebody is out there.
    pub(crate) fn ways(&self, walk: &mut [bool], thru: &mut [bool]) {
        for s in self.sheets.iter().filter(|s| s.deep && (self.out || s.thick > SKIN)) { (walk[s.tile as usize], thru[s.tile as usize]) = (false, false); }
    }
    /// How thick it would be so far from the shore, after the weather there has been.
    pub(crate) fn thick_by(sky: &Sky, farthest: u8) -> Vec<f32> {
        let mut thick = vec![0f32; farthest as usize + 1];
        // Their first morning is in spring, and nobody knows of a winter before it.
        let begin = (sky.clock + sky.ahead - BACK * DAY).larger(0.);
        let steps = ((sky.clock + sky.ahead - begin) / LOOKS as f64) as u32;
        for k in 0..steps {
            let then = begin + k as f64 * LOOKS as f64;
            let warm = sky.fixed.map_or_else(|| weather(sky.seed, then, year_at(then / DAY)).warm, |w| w.warm);
            for n in (0..thick.len()).rev() { if n == 0 || thick[n] > 0. || warm > 0. || thick[n - 1] > SKIN { thick[n] = grown(thick[n], n as u8, warm, LOOKS); } }
        }
        thick
    }
}

impl World {
    pub(crate) fn deep_water(&self, tile: usize) -> bool {
        self.lake.on(tile).is_some_and(|k| self.lake.sheets[k].deep && self.lake.sheets[k].thick <= SKIN)
    }

    /// Ice that bears a foot, or did until now, lies over the water there.
    pub fn frozen_over(&self, x: f32, y: f32) -> bool { !self.lake.sheets.is_empty() && self.lake.sheet(self.floor.idx(x, y)).is_some() }

    pub(crate) fn lake_lay(&mut self) {
        self.lake = Lake { rev: self.lake.rev.wrapping_add(1), ..Default::default() };
        let f = &self.floor;
        if !self.sky.on || !f.tiles.contains(&Tile::Water) { return; }
        let n = f.tiles.len();
        let round = |i: usize| [1, -1, f.w, -f.w].into_iter().map(move |d| (i as i32 + d) as usize).filter(move |j| *j < n);
        let wet = |i: usize| f.tiles[i] == Tile::Water && self.sky.over(i);
        // From the shore inwards.
        let mut far = vec![u8::MAX; n];
        let mut next: Vec<usize> = (0..n).filter(|&i| wet(i) && round(i).any(|j| f.tiles[j].open() && f.tiles[j] != Tile::Water)).collect();
        for i in &next { far[*i] = 0; }
        let mut k = 0;
        while k < next.len() { let i = next[k]; k += 1; for j in round(i) { if wet(j) && far[j] == u8::MAX { far[j] = far[i].saturating_add(1); next.push(j); } } }
        next.sort_unstable();
        // What can be walked to, wading where that can be done.
        let dry = |i: usize| f.tiles[i].open() && f.flags[i] & SOLID == 0;
        let mut goes = vec![false; n];
        let mut todo = vec![f.idx(f.start.0, f.start.1)];
        goes[todo[0]] = true;
        while let Some(i) = todo.pop() { for j in round(i) { if !goes[j] && (dry(j) || !wet(j) && f.tiles[j].open()) { goes[j] = true; todo.push(j); } } }
        let thick = Lake::thick_by(&self.sky, next.iter().map(|i| far[*i]).max().unwrap_or(0));
        let l = &mut self.lake;
        (l.at, l.cut) = (vec![0; n], vec![false; n]);
        for i in next {
            l.sheets.push(Sheet { tile: i as u32, far: far[i], deep: !dry(i), thick: thick[far[i] as usize], cracked: 0. });
            l.at[i] = l.sheets.len() as u16;
        }
        // From the deep on, whatever is not that.
        let mut todo: Vec<usize> = l.sheets.iter().filter(|s| s.deep).map(|s| s.tile as usize).collect();
        while let Some(i) = todo.pop() { for j in round(i) { if !goes[j] && !l.cut[j] && dry(j) { l.cut[j] = true; todo.push(j); } } }
        self.sim.dirty = true;
    }
    /// For the lab: as thick as that all over, and whole.
    pub fn lab_ice(&mut self, thick: f32) { for k in 0..self.streams.falls.len() { self.fall_ice_is(k, thick, false); } self.sim.dirty = true; for s in &mut self.lake.sheets { (s.thick, s.cracked) = (thick.smaller(MOST), 0.); } self.lake.rev += 1; self.deep_opens(); }

    /// For tests: where nobody can walk.
    pub fn lab_ways(&self) -> Vec<bool> { self.sim.walk.iter().chain(&self.sim.thru).chain(&self.sim.shun).copied().collect() }

    /// Whether so wide a body there has the deep under it and no ice, or is where only that leads.
    fn is_out(&self, x: f32, y: f32, r: f32) -> bool {
        if self.lake.cut[self.floor.idx(x, y)] { return true; }
        ((y - r).floor() as i32..=(y + r).floor() as i32).any(|b| ((x - r).floor() as i32..=(x + r).floor() as i32).any(|a| {
            // As `nav::bumps` sees what is shut and not a wall.
            let (cx, cy) = (a as f32 + 0.5, b as f32 + 0.5);
            (x - cx).hypotenuse(y - cy) <= r + 0.4 && self.lake.on(self.floor.idx(cx, cy)).is_some_and(|k| { let s = &self.lake.sheets[k]; s.deep && s.thick <= SKIN })
        }))
    }
    /// A jump from shallow open water takes the swimmer's hands to the cord. Unguided wading keeps its usual limit.
    fn jumps_to_towline(&self, p: &Player) -> bool {
        p.vz > 0. && self.lake.on(self.floor.idx(p.px, p.py)).is_some_and(|k| {
            let wet = self.lake.sheets[k];
            !wet.deep && wet.thick <= SKIN
        }) && self.reaches_towline(p)
    }
    /// The deep is open to whoever is out there, and nobody goes out there because of that: from ground or from where one can wade
    /// no step leads into it.
    fn wade_ends(&mut self) {
        if !self.lake.out { return; }
        let l = &self.lake;
        let open = |i: usize| l.on(i).is_some_and(|k| { let s = &l.sheets[k]; s.deep && s.thick <= SKIN });
        // Where a step ends that would lead in: along the edge, or where it began.
        let ends = |f: &Floor, was: (f32, f32), is: (f32, f32), z: f32| {
            let from = f.idx(was.0, was.1);
            let fits = |p: (f32, f32)| {
                let to = f.idx(p.0, p.1);
                to == from || !open(to) || f.place(p.0, p.1, z) != to
            };
            if l.cut[from] || l.on(from).is_some_and(|k| l.sheets[k].deep) || fits(is) { return None; }
            Some([(is.0, was.1), (was.0, is.1)].into_iter().find(|p| fits(*p)).unwrap_or(was))
        };
        let back: Vec<(usize, (f32, f32))> = self.everybody().filter_map(|(k, p)| {
            let to = ends(&self.floor, (p.px, p.py), (p.x, p.y), p.z)?;
            (!self.jumps_to_towline(p)).then_some((k, to))
        }).collect();
        for m in self.mobs.iter_mut().filter(|m| !m.flies()) { if let Some(to) = ends(&self.floor, (m.px, m.py), (m.x, m.y), m.z) { (m.x, m.y) = to; } }
        for (k, to) in back { self.by(k, |w| { let p = &mut w.player; if to.0 != p.x { p.vx = 0.; } if to.1 != p.y { p.vy = 0.; } (p.x, p.y) = to; }); }
    }
    pub(crate) fn lake_step(&mut self) {
        if self.lake.sheets.is_empty() { return; }
        self.wade_ends();
        let out = self.anybody(|p| self.is_out(p.x, p.y, PLAYER_R) || self.jumps_to_towline(p))
            || self.mobs.iter().any(|m| !m.gone && m.mode != Mode::Dead && !m.flies() && self.is_out(m.x, m.y, m.girth()));
        if out != self.lake.out { self.lake.out = out; self.deep_opens(); }
        let secs = SHARE as f32 * DT;
        let (mut k, mut opens) = (self.lake.turn % SHARE, false);
        self.lake.turn = (self.lake.turn + 1) % SHARE;
        while k < self.lake.sheets.len() {
            let s = self.lake.sheets[k];
            let (tile, w) = (s.tile as i32, self.floor.w);
            let (x, y) = ((tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5);
            let warm = self.about(x, y);
            // It comes from the shore, or from ice that is there, and closes over nobody.
            let may = s.thick > 0. || s.far == 0 || [1, -1, w, -w].iter().any(|d| self.lake.sheet((tile + d) as usize).is_some_and(|o| o.thick > SKIN));
            let thick = if may && (s.thick > 0. || warm < 0. && self.weight_on(tile % w, tile / w) == 0.) { grown(s.thick, s.far, warm, secs) } else { s.thick };
            let mends = if warm < 0. { secs / HEALS } else { 0. };
            let to = Sheet { thick, cracked: if thick == 0. { 0. } else { (s.cracked - mends).larger(0.) }, ..s };
            self.sheet_is(k, to);
            opens |= s.deep && (s.thick > SKIN) != (thick > SKIN);
            k += SHARE;
        }
        if opens { self.deep_opens(); }
        if self.sim.beat.is_multiple_of(EVERY) { self.ice_bears(); }
        self.tow_survey_step();
    }
    /// Feet may go elsewhere on it than they could. That is as high as it was and nothing else stands there, so the ways of all the
    /// rest need not be looked at again, as `rebuild` does: on the land that takes a third of a step.
    fn deep_opens(&mut self) {
        let s = &mut self.sim;
        if s.dirty || s.walk.len() != self.lake.at.len() { return; }
        for d in self.lake.sheets.iter().filter(|d| d.deep) { let (i, shut) = (d.tile as usize, !self.lake.out && d.thick <= SKIN); (s.walk[i], s.thru[i], s.shun[i]) = (shut, shut, shut); }
        s.rev += 1;
    }
    fn sheet_is(&mut self, k: usize, to: Sheet) {
        let shows = |s: &Sheet| ((s.thick * 40.).ceil() as u32, (s.cracked * 12.) as u32);
        if shows(&self.lake.sheets[k]) != shows(&to) { self.lake.rev = self.lake.rev.wrapping_add(1); }
        self.lake.sheets[k] = to;
    }
    /// Whoever stands on it is a load on it.
    fn ice_bears(&mut self) {
        let mut on: Vec<usize> = self.mobs.iter().filter(|m| !m.gone && m.h < 0.3).map(|m| (m.x, m.y, m.z))
            .chain(self.everybody().map(|(_, p)| (p.x, p.y, p.z)))
            .filter_map(|(x, y, z)| {
                let tile = self.floor.idx(x, y);
                if self.floor.place(x, y, z) == tile { self.lake.on(tile) } else { None }
            }).filter(|k| self.lake.sheets[*k].thick > 0.).collect();
        on.sort_unstable();
        on.dedup();
        for k in on {
            let s = self.lake.sheets[k];
            let (tx, ty) = (s.tile as i32 % self.floor.w, s.tile as i32 / self.floor.w);
            let asked = self.weight_on(tx, ty) / carries(s.thick).larger(1.);
            // Under a little less than it can bear it cracks too, but only so far.
            let cracked = if asked > 1. { s.cracked + asked.smaller(HURRIES) * EVERY as f32 * DT / LASTS } else { s.cracked.larger((asked - SINGS) / (1. - SINGS) * HOLDS) };
            if cracked <= s.cracked { continue; }
            if cracked >= 1. { self.ice_gives(k); continue; }
            self.sheet_is(k, Sheet { cracked, ..s });
            let part = |c: f32| (c * WARNS).ceil() as u32;
            if part(cracked) == part(s.cracked) { continue; }
            // It runs on into what is round it, where whoever stands on it can see it.
            for (dx, dy) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))) {
                let Some(o) = self.lake.on(self.floor.idx((tx + dx) as f32 + 0.5, (ty + dy) as f32 + 0.5)).filter(|o| *o != k) else { continue };
                let of = self.lake.sheets[o];
                if of.thick > 0. && of.cracked < cracked * SPREADS { self.sheet_is(o, Sheet { cracked: cracked * SPREADS, ..of }); }
            }
            let (x, y) = (tx as f32 + 0.5, ty as f32 + 0.5);
            self.events.push(Event { kind: Ev::Groan, x, y, n: Stuff::Ice as usize as f32 + cracked.smaller(0.99), ..Default::default() });
            self.noise(x, y, noise::WALK, true);
            self.each(|w| if w.floor.idx(w.player.x, w.player.y) == s.tile as usize { w.say(if asked > 1. { "The ice is cracking under you." } else { "The ice sings. It is not much thicker than it has to be." }); });
        }
    }
    /// A tile of it is through, and whoever stood there is in the water.
    fn ice_gives(&mut self, k: usize) {
        let s = self.lake.sheets[k];
        self.sheet_is(k, Sheet { thick: 0., cracked: 0., ..s });
        if s.deep { self.deep_opens(); }
        let tile = s.tile as usize;
        let (x, y) = ((tile as i32 % self.floor.w) as f32 + 0.5, (tile as i32 / self.floor.w) as f32 + 0.5);
        self.emit(Ev::IceBreaks, x, y, (CELLS * CELLS) as f32);
        self.noise(x, y, noise::SPLASH, true);
        for i in 0..self.mobs.len() { if self.floor.idx(self.mobs[i].x, self.mobs[i].y) == tile && self.mobs[i].h < 0.3 && self.mobs[i].fightable() && self.mobs[i].mode != Mode::Sleep { self.mobs[i].reel(REELS); } }
        self.each(|w| w.ice_takes(tile));
    }
    /// Whoever stood there goes in.
    fn ice_takes(&mut self, tile: usize) {
        let (px, py) = (self.player.x, self.player.y);
        if self.floor.idx(px, py) != tile || self.lies_down() { return; }
        self.emit(Ev::Splash, px, py, 1.);
        self.sim.reels_until = self.sim.reels_until.larger(self.time + REELS);
        if self.player.lamp_up { (self.player.lamp_up, self.player.raise) = (false, 0.); self.goes_out(px, py, 0.); }
        self.say("You are through the ice. Make for the shore.");
    }
    /// Whether somebody on legs goes over there now: on ice over water and on glazed ground, and never in the water.
    pub(crate) fn slips_on_ice(&self, m: &Mob) -> bool {
        if self.pools.at(m.x, m.y).is_some() { return false; }
        let k = self.slides_at(m.x, m.y);
        k > 0. && crate::snow::whim(m.id as usize, self.sim.beat as usize) < SLIPS * k * DT
    }
    /// Something strikes it, `r` round a point: a bomb goes through it, a blade cuts a hole with many blows. Says whether there was any.
    pub(crate) fn ice_struck(&mut self, x: f32, y: f32, r: f32) -> bool {
        if self.lake.sheets.is_empty() { return false; }
        let (w, own) = (self.floor.w, self.floor.idx(x, y));
        let hit: Vec<usize> = (0..self.lake.sheets.len()).filter(|k| { let s = &self.lake.sheets[*k]; s.thick > 0. && (s.tile as usize == own || ((s.tile as i32 % w) as f32 + 0.5 - x).hypotenuse((s.tile as i32 / w) as f32 + 0.5 - y) < r) }).collect();
        for k in &hit {
            let s = self.lake.sheets[*k];
            let cracked = s.cracked + r / (s.thick * STRUCK);
            if cracked >= 1. { self.ice_gives(*k); } else { self.sheet_is(*k, Sheet { cracked, ..s }); }
        }
        !hit.is_empty()
    }
}
