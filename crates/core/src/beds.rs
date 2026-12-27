//! The ground over a room, in the beds it lies in, and what of it comes down when the roof under it is gone. A built roof holds
//! the ground up; where that is open, the lowest bed over each tile hangs by the ones beside it, by the walls, and by whatever
//! stands under it. It is the same sum as in `frame`: how far each is bent goes by its weight and by its neighbours. What is
//! asked too much of says so first, and then falls. What is loose does not hang at all, it runs out. All of it is heaped in the
//! room afterwards, in the cells of `heaps`, and a heap that reaches the roof holds that up.
//!
//! Everything here is in whole numbers, so that it comes out the same on every machine. Heights are in 64ths of a tile, weights
//! in 4096ths of a tile of stone. How much there is of what falls is counted in cells of a heap, a 64th high, as it lies
//! loose: a tile of a bed a 64th thick is as many of them as its `swells` says.
//!
//! Nothing is worked out until a roof is opened, and nothing once all of it lies still. Then the ground over that room is known and some
//! way round it, and that over the next one when its roof opens: one column for a tile, whichever room asked. A floor that has no `Beds` pays nothing.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::layers;
use crate::lie::{Lie, Stands, Whole, cell};
use crate::links::NearbyFloors;
use crate::map::*;
use crate::places::PlaceId;
use crate::state::*;
use crate::sum::{self, JOINT, NONE};
use crate::support::{Load, On, Rest};
use crate::tuning::beds::*;
use crate::tuning::heaps::HIGH;
use crate::tuning::lie;
use gem_matter::Stuff;
use std::borrow::Cow;

/// 64ths of a tile, and how many cells of a heap there are across one.
pub const TILE: i32 = 64;
const ACROSS: usize = crate::tuning::wet::CELLS as usize;
const CELLS: usize = ACROSS * ACROSS;
/// So many of what falls are one full cell.
const FULL: f32 = TILE as f32 * HIGH;
/// A tile of stone, in the units that all weights go by: see `sum`. The table counts it as 4096.
const HEAVY: i32 = 54;
const SIDES: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// What the ground is made of, as far as it bears and runs. The numbers of each are in `tuning::beds::ROWS`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Ground { Turf, Earth, Sand, Gravel, Clay, Chalk, Flint, Limestone, Sandstone, Slate, Coal, Granite, /// Sand or gravel that is full of water.
    Drowned }
crate::pack::pack_all!(Ground);
impl Ground {
    pub const ALL: [Ground; 13] = { use Ground::*; [Turf, Earth, Sand, Gravel, Clay, Chalk, Flint, Limestone, Sandstone, Slate, Coal, Granite, Drowned] };
    /// What a bed of the country is, so wet, 255 being all it holds.
    pub fn of(bed: layers::Bed, wet: u8) -> Ground {
        match bed { layers::Bed::Sand | layers::Bed::Gravel if wet >= FULL_OF_WATER => Ground::Drowned, b => Ground::ALL[b as usize] }
    }
    pub const fn row(self) -> &'static Row { &ROWS[self as usize] }
    pub fn named(s: &str) -> Option<Ground> { Ground::ALL.into_iter().find(|g| format!("{g:?}") == s) }
    /// It hangs by nothing.
    pub fn loose(self) -> bool { self.row().spans == 0 }
    /// It goes down with what it lies on, instead of staying behind over a gap.
    fn soft(self) -> bool { self.row().spans < SOFT }
}

/// One bed over one tile, from its underside to its top.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bed { pub of: Ground, pub lo: i32, pub hi: i32 }
crate::pack::pack!(Bed { of, lo, hi });

/// All that lies over a tile, lowest first, as far as `top`, and from where to where it is full of water. `sky`: over that is the day, and not another place or a cave.
pub struct Over { pub beds: Vec<Bed>, pub top: i32, pub water: Option<(i32, i32)>, pub sky: bool }
impl Over {
    /// From what lies there in the country, in quarters of a tile above the world's nought, for a place whose own is so high in it. A cave in it
    /// ends it: what lies over that rests on its own roof. `floor`: the upper side of the roof, that the lowest lies on.
    pub fn of(runs: &[layers::Run], nought: i32, floor: i32, sky: bool) -> Over {
        let z = |v: i32| (v - nought) * (TILE / crate::tuning::lie::CELLS);
        let (mut beds, mut top, mut water): (Vec<Bed>, _, Option<(i32, i32)>) = (vec![], floor, None);
        for r in runs.iter().take_while(|r| !r.is.hollow) {
            let (of, hi) = (Ground::of(r.is.bed, r.is.wet), z(r.high));
            if hi <= top { continue; }
            if of == Ground::Drowned { water = Some((water.map_or(top, |w| w.0), hi)); }
            match beds.last_mut() { Some(b) if b.of == of => b.hi = hi, _ => beds.push(Bed { of, lo: top, hi }) }
            top = hi;
        }
        Over { beds, top, water, sky }
    }
}

/// The lowest of the ground over a tile that has no roof any more.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    /// Which column it is of, and the pieces beside it. None: a roof or a wall, that hold.
    pub col: u32, near: [u32; 4], /// What it has to bear, what it could, and how far it is bent.
    weighs: i32, may: i32, bends: i32, /// How far it will be bent once all has come to rest; and how thick what hangs is.
    ends: i32, thick: i32, /// Tiles to the nearest that holds.
    far: i32, /// It carries itself, as a vault does.
    vault: bool, /// Steps it has been asked too much, steps until it goes, and a shake that is on its way out, in hundredths of what it bears.
    over: i32, goes: i32, shaken: i32, /// A heap holds it, or something that stands there does.
    held: bool, /// Steps since it last ran.
    dry: i32,
}
crate::pack::pack!(Piece { col, near, weighs, may, bends, ends, thick, far, vault, over, goes, shaken, held, dry });
impl Piece {
    /// How much of what it bears is asked of it, in hundredths.
    pub fn share(&self) -> i32 { if self.held || self.vault || self.thick == 0 { 0 } else { (self.bends as i64 * 100 / self.may.max(1) as i64).min(9999) as i32 + self.shaken } }
    fn settled(&self) -> i32 { (self.ends as i64 * 100 / self.may.max(1) as i64).min(9999) as i32 }
    /// How near it is to coming down, in hundredths of the time it warns: none if it is not going.
    pub fn warns(&self) -> Option<i32> { (self.goes > 0).then(|| (WARNS - self.goes.smaller(WARNS)) * 100 / WARNS) }
    /// It is running out just now.
    pub fn runs(&self) -> bool { self.dry < RUNS_ON }
}

/// A lump on its way down: a quarter of what a tile lost, or less.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lump { pub col: u32, /// Which quarter of the tile.
    pub part: u8, pub of: Ground, /// How much there is of it, and how thick it is.
    pub much: i32, pub thick: i32, /// Its underside and how fast that goes down, in 64ths of a 64th; and steps until it lets go.
    pub z: i32, pub v: i32, pub waits: i32, /// It strikes whoever is under it.
    strikes: bool }
crate::pack::pack!(Lump { col, part, of, much, thick, z, v, waits, strikes });

/// What stands under the ground and holds it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prop { pub thing: usize, pub col: u32, /// What of the ground it bears. Whether that is too much is up to `frame`: it lies on the bay there.
    pub bears: i32 }
crate::pack::pack!(Prop { thing, col, bears });

#[derive(Clone, Default, Debug)]
pub struct Beds {
    /// How wide the floor is; which tile each column stands over, in the order in which somebody asked; and which column stands over each tile.
    w: i32, tiles: Vec<u32>, place: Vec<u32>, /// How high what is known of each reaches, and from where to where it is full of water, if it is anywhere.
    tops: Vec<i32>, water: Vec<Option<(i32, i32)>>, sky: Vec<bool>, /// For each: its beds, lowest first; the floor, or none where no heap can lie; the underside of its roof as it is; and as it was built.
    cols: Vec<Vec<Bed>>, foot: Vec<Option<i32>>, roof: Vec<i32>, built: Vec<i32>, pub pieces: Vec<Piece>, pub lumps: Vec<Lump>, pub props: Vec<Prop>,
    /// How high the heaps in the room are in every cell under each that is open, as they were at the last look.
    heap: Vec<Vec<i32>>, /// And how high they may be there and leave a way to the doors: see `Floor::heaped_to`.
    most: Vec<Vec<i32>>, /// What is down and has found no room yet: into which cell it wants, what it is and how much.
    down: Vec<(u32, Ground, i32)>, /// How much of each kind is out of the ground, and how much of that is in the heaps, in the measure of what falls.
    out: Vec<i64>, given: Vec<i64>, /// How much may still run in this step, and whose turn it is to run.
    flow: i32, turn: u32, beat: u32, /// Steps since a heap in the room last moved.
    calm: i32, /// Something has changed that bears or weighs.
    look: bool, pub still: bool, /// Goes up with every change that shows.
    pub rev: u32,
}
crate::pack::pack!(Beds { w, tiles, place, tops, water, sky, cols, foot, roof, built, pieces, lumps, props, heap, most, down, out, given, flow, turn, beat, calm, look, still, rev });

/// What a step of it does to the rest of the world.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Does { /// It has begun to give, there.
    Warns(u32), /// Crumbs of what lies over it trickle out.
    Trickles(u32, Ground), /// It pours, and so raises dust where it comes down.
    Pours(u32, Ground), /// It has let go.
    Goes(u32, Ground), /// The underside over that tile is another one.
    Opens(u32), /// Some of it has come down, and whether that strikes.
    Lands(u32, Ground, bool), /// That one holds after all.
    Holds(u32) }

fn z_of(h: f32) -> i32 { (h * TILE as f32).round() as i32 }

/// The new surface height of a country tile, in world cells.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SurfaceCut { tile: (i32, i32), top: i32 }
impl SurfaceCut {
    fn enters(self, floor: &Floor) -> Option<(usize, i32)> {
        let at = floor.rock_lie?;
        let (x, y) = at.under(self.tile.0, self.tile.1);
        let b = &floor.beds;
        let c = b.col(x, y)? as usize;
        if !b.sky[c] { return None; }
        let bottom = b.cols[c].first()?.lo;
        let top = ((self.top - at.nought) * (TILE / lie::CELLS)).larger(bottom);
        (top < b.tops[c]).then_some((c, top))
    }

    fn applies_to(self, floor: &mut Floor) -> bool {
        let Some((c, top)) = self.enters(floor) else { return false };
        floor.beds.trim(c, top);
        true
    }
}

impl Beds {
    pub fn none(&self) -> bool { self.cols.is_empty() }
    fn known(&self, tile: usize) -> bool { self.place.get(tile).is_some_and(|c| *c != NONE) }
    fn col(&self, x: i32, y: i32) -> Option<u32> { (x >= 0 && y >= 0 && x < self.w).then(|| self.place.get((y * self.w + x) as usize).copied()).flatten().filter(|c| *c != NONE) }
    /// The tile a column stands over.
    pub fn at(&self, col: u32) -> (i32, i32) { let i = self.tiles[col as usize] as i32; (i % self.w, i / self.w) }
    /// The column beside one, if anybody knows it.
    fn beside(&self, c: u32, (dx, dy): (i32, i32)) -> Option<u32> { let (x, y) = self.at(c); self.col(x + dx, y + dy) }
    /// The beds over a tile, lowest first.
    pub fn over(&self, x: i32, y: i32) -> &[Bed] { self.col(x, y).map_or(&[], |c| &self.cols[c as usize]) }
    /// Whether the ground there has nothing under it but the room.
    pub fn open(&self, x: i32, y: i32) -> bool { self.col(x, y).is_some_and(|c| self.pieces.binary_search_by_key(&c, |p| p.col).is_ok()) }
    /// Whether it is running out over a tile just now.
    pub fn runs_at(&self, x: i32, y: i32) -> bool { self.col(x, y).and_then(|c| self.pieces.binary_search_by_key(&c, |p| p.col).ok()).is_some_and(|k| self.pieces[k].runs()) }
    /// How high the built roof over a tile was, whether it is there or not.
    pub fn built(&self, x: i32, y: i32) -> Option<i32> { self.col(x, y).map(|c| self.built[c as usize]) }
    /// How high the ground there reaches, as far as anybody knows.
    pub fn top(&self, x: i32, y: i32) -> Option<i32> { self.col(x, y).map(|c| self.tops[c as usize]) }
    /// Whether it is day over all the ground there is.
    pub fn sky(&self, x: i32, y: i32) -> bool { self.col(x, y).is_some_and(|c| self.sky[c as usize]) }
    /// The underside of the ground there, or of what lies over it.
    fn under(&self, c: u32) -> i32 { self.cols[c as usize].first().map_or(self.tops[c as usize], |b| b.lo) }
    /// How high a heap may be there.
    fn lid(&self, c: usize) -> i32 { self.roof[c].max(0) }
    /// Some of this ground has let go but has not landed yet.
    pub(crate) fn falling(&self) -> bool { !self.lumps.is_empty() }

    /// What came out of the ground of a kind, and what of it has been heaped or is still on its way there. The two are the same, always.
    pub fn books(&self, of: Ground) -> (i64, i64) {
        let of_it = |v: &[i64]| v.get(of as usize).copied().unwrap_or(0);
        let on_its_way = self.lumps.iter().filter(|l| l.of == of).map(|l| l.much as i64).sum::<i64>() + self.down.iter().filter(|d| d.1 == of).map(|d| d.2 as i64).sum::<i64>();
        (of_it(&self.out), of_it(&self.given) + on_its_way)
    }
    /// How much of a kind the heaps of the room have been given, in 64ths of a full cell.
    pub fn given(&self, of: Ground) -> i64 { self.given.get(of as usize).copied().unwrap_or(0) }
    /// How much of a kind is still over the room and round about, in the same measure.
    pub fn stays(&self, of: Ground) -> i64 { self.cols.iter().flatten().filter(|b| b.of == of).map(|b| (b.hi - b.lo) as i64 * of.row().swells as i64).sum() }
    /// Remove the top of a column. The surface dig already put this soil in its spoil heaps.
    fn trim(&mut self, c: usize, top: i32) {
        let beds = &mut self.cols[c];
        beds.truncate(beds.partition_point(|b| b.lo < top));
        if let Some(last) = beds.last_mut() { last.hi = last.hi.smaller(top); }
        self.tops[c] = top;
        self.water[c] = self.water[c].filter(|&(foot, _)| foot < top).map(|(foot, high)| (foot, high.smaller(top)));
        self.rev += 1;
        if !self.pieces.is_empty() { (self.look, self.still) = (true, false); }
    }
    pub(crate) fn sane(&self, w: i32, h: i32, things: usize) -> bool {
        let n = self.cols.len();
        n == 0 && self.tiles.is_empty() && self.place.is_empty() && self.pieces.is_empty() && self.lumps.is_empty() && self.props.is_empty() && self.down.is_empty() || self.w == w && self.place.len() == (w * h) as usize && self.tiles.len() == n
            && self.tiles.iter().zip(0..).all(|(t, c)| self.place.get(*t as usize) == Some(&c)) && self.place.iter().filter(|c| **c != NONE).count() == n && self.tops.len() == n && self.water.len() == n && self.sky.len() == n
            && self.foot.len() == n && self.roof.len() == n && self.heap.len() == n && self.most.len() == n && self.most.iter().zip(&self.heap).all(|(m, h)| m.len() == h.len()) && self.heap.iter().all(|h| h.is_empty() || h.len() == CELLS) && self.pieces.iter().all(|p| self.heap.get(p.col as usize).is_some_and(|h| !h.is_empty())) && self.pieces.windows(2).all(|p| p[0].col < p[1].col) && [&self.out, &self.given].iter().all(|o| o.len() == Ground::ALL.len()) && self.down.iter().all(|d| (d.0 as usize) < n * CELLS && !self.heap[d.0 as usize / CELLS].is_empty() && d.2 > 0)
            && self.water.iter().flatten().all(|(a, b)| a.abs() < HIGHEST && b.abs() < HIGHEST) && self.tops.iter().all(|t| t.abs() < HIGHEST) && self.cols.iter().all(|c| c.iter().all(|b| b.lo < b.hi && b.lo.abs() < HIGHEST && b.hi < HIGHEST) && c.windows(2).all(|b| b[0].hi <= b[1].lo)) && self.heap.iter().flatten().all(|h| (0..HIGHEST).contains(h))
            && self.built.len() == n && self.roof.iter().chain(&self.built).chain(self.foot.iter().flatten()).all(|z| z.abs() < HIGHEST) && self.pieces.iter().all(|p| (p.col as usize) < n && p.near.iter().all(|o| *o == NONE || (*o as usize) < self.pieces.len()))
            && self.lumps.iter().all(|l| self.heap.get(l.col as usize).is_some_and(|h| !h.is_empty()) && l.part < 4 && l.much > 0) && self.props.iter().all(|p| (p.col as usize) < n && p.thing < things)
    }

    /// The roof over that tile is gone, and what lies on it is on its own.
    fn opens(&mut self, x: i32, y: i32) -> Option<i32> {
        let c = self.col(x, y)?;
        if let Err(k) = self.pieces.binary_search_by_key(&c, |p| p.col) {
            self.pieces.insert(k, Piece { col: c, near: [NONE; 4], weighs: 0, may: 1, bends: 0, ends: 0, thick: 0, far: 1, vault: false, over: 0, goes: 0, shaken: 0, held: false, dry: RUNS_ON });
        }
        if self.heap[c as usize].is_empty() { (self.heap[c as usize], self.most[c as usize]) = (vec![0; CELLS], vec![HIGHEST; CELLS]); }
        self.roof[c as usize] = self.under(c);
        (self.look, self.still, self.rev) = (true, false, self.rev + 1);
        Some(self.under(c))
    }

    /// What of the ground over a tile rests on its lowest bed: that itself, and up through whatever does not carry itself over a
    /// hole that far across. Loose ground stands in an arch, and no higher than that does it weigh.
    fn load(&self, c: usize, far: i32) -> (i32, i32) {
        let col = &self.cols[c];
        let Some(first) = col.first() else { return (0, 0) };
        let r = first.of.row();
        let thick = (first.hi - first.lo).smaller(r.bed);
        if first.of.loose() { return (0, thick); }
        let mut load = r.weighs * thick / TILE;
        let (mut z, mut arch) = (first.lo + thick, i32::MAX);
        let mut k = (first.hi <= z) as usize;
        while let Some(b) = col.get(k) {
            let (r, lo) = (b.of.row(), b.lo.larger(z));
            // With a gap under it, it lies on nothing of ours.
            if lo > z { break; }
            let part = (b.hi - lo).smaller(r.bed);
            // It is as wide to the other side.
            if !b.of.loose() && r.spans * part / r.bed >= (far * 2 - 1) * TILE { break; }
            let up = if b.of.loose() { arch = arch.smaller(lo + far * TILE * 16 / r.rests); b.hi } else { lo + part }.smaller(arch);
            if up > lo { load += r.weighs * (up - lo) / TILE; }
            if up >= arch { break; }
            z = up;
            if z >= b.hi { k += 1; }
        }
        // Water does not arch: all of it stands on what is tight under it.
        if let Some((foot, top)) = self.water[c] && first.lo < foot && first.lo + thick >= foot - TIGHT { load += WATER * (top - foot) / TILE; }
        (load.saturating_mul(HEAVY), thick)
    }
    /// How far each piece is from what holds, and by that what it has to bear, and what it could.
    fn looks(&mut self) {
        const FAR: i32 = i32::MAX / 4;
        let n = self.pieces.len();
        let mut at = vec![NONE; self.cols.len()];
        for (k, p) in self.pieces.iter().enumerate() { at[p.col as usize] = k as u32; }
        let near: Vec<[u32; 4]> = self.pieces.iter().map(|p| SIDES.map(|d| self.beside(p.col, d).map_or(NONE, |c| at[c as usize]))).collect();
        for (p, near) in self.pieces.iter_mut().zip(near) { p.near = near; }
        let low: Vec<i32> = self.pieces.iter().map(|p| self.under(p.col)).collect();
        for k in 0..n {
            let c = self.pieces[k].col;
            self.pieces[k].held = !self.cols[c as usize].is_empty() && (self.choked(c as usize) || self.props.iter().any(|p| p.col == c));
        }
        // One beside what holds. A tile further in is one more; but beside ground that hangs lower and is nearer to that it is
        // none more, for there it stands on it: so a dome steps in, and holds.
        let mut line = std::collections::VecDeque::with_capacity(n);
        for k in 0..n {
            let p = &self.pieces[k];
            let edge = p.held || p.near.iter().any(|o| *o == NONE || self.pieces[*o as usize].held);
            self.pieces[k].far = if edge { line.push_back(k); 1 } else { FAR };
        }
        while let Some(k) = line.pop_front() {
            let (far, near) = (self.pieces[k].far, self.pieces[k].near);
            if self.cols[self.pieces[k].col as usize].is_empty() { continue; }
            for o in near.into_iter().filter(|o| *o != NONE).map(|o| o as usize) {
                let up = low[o] > low[k];
                let to = far + !up as i32;
                if to < self.pieces[o].far { self.pieces[o].far = to; if up { line.push_front(o) } else { line.push_back(o) } }
            }
        }
        for k in 0..n {
            let (c, far) = (self.pieces[k].col as usize, self.pieces[k].far.smaller(n as i32 + 1));
            let (load, thick) = self.load(c, far);
            let p = &mut self.pieces[k];
            (p.weighs, p.thick, p.vault) = (load, thick, false);
            let Some(b) = self.cols[c].first() else { p.may = 1; continue };
            let r = b.of.row();
            // Thick rock leans on itself all the way to what holds it, unless water stands on it or in it.
            p.vault = r.vaults && (b.hi - b.lo) * 3 >= far * TILE && self.water[c].is_none_or(|(foot, top)| foot > b.hi || top < b.lo);
            // A full bed bears itself over so wide a hole, and one half as thick a quarter of that.
            let whole = (r.weighs as i64 * HEAVY as i64 * r.bed as i64 / TILE as i64) * (r.spans as i64 * r.spans as i64) / (TILE as i64 * TILE as i64 * 8);
            p.may = (whole * thick as i64 * thick as i64 / (r.bed as i64 * r.bed as i64)).clamp(1, i32::MAX as i64) as i32;
        }
        // Where all this ends up decides who warns.
        let was: Vec<i32> = self.pieces.iter().map(|p| p.bends).collect();
        self.round(&low, SETTLES);
        for (p, b) in self.pieces.iter_mut().zip(was) { (p.ends, p.bends) = (p.bends, b); }
    }
    /// Lets the weight find its way for so many rounds, by the one `sum`. Says how far the piece still went that went furthest.
    fn round(&mut self, low: &[i32], rounds: usize) -> i32 {
        let rigid = |p: &Piece| p.held || p.vault || p.thick == 0 || self.cols[p.col as usize][0].of.loose();
        let mut all: Vec<sum::Piece> = self.pieces.iter().enumerate().map(|(k, p)| {
            if rigid(p) { return sum::Piece::new(0, 0); }
            let mut s = sum::Piece { adrift: p.may.saturating_mul(4), ..sum::Piece::new(p.weighs, p.bends) };
            for (d, o) in p.near.into_iter().enumerate() {
                // What holds is half a tile away, and a piece a whole one.
                if o == NONE { s.firm += HOLDS * JOINT; continue; }
                let (q, l) = (&self.pieces[o as usize], low[o as usize]);
                if q.held || q.vault || l < low[k] && q.far <= p.far { s.firm += HOLDS * JOINT; continue; }
                if l == low[k] && !rigid(q) { s.near[d] = (o, JOINT); }
            }
            s
        }).collect();
        let most = sum::rounds(&mut all, rounds, 1);
        for (p, s) in self.pieces.iter_mut().zip(&all) { p.bends = s.bends.max(0); }
        most
    }
    /// What each thing that stands under it has to bear: the ground over its own tile, and what the pieces beside that hand on.
    fn leans(&mut self) {
        for k in 0..self.props.len() {
            let c = self.props[k].col;
            let mut on = self.load(c as usize, 1).0;
            for d in SIDES {
                let Some(o) = self.beside(c, d) else { continue };
                if let Ok(i) = self.pieces.binary_search_by_key(&o, |p| p.col) { on = on.saturating_add(self.pieces[i].bends.saturating_mul(HOLDS)); }
            }
            self.props[k].bears = on;
        }
    }

    /// Every column has its cells for itself, row by row.
    fn cells(&self, c: usize) -> [usize; CELLS] { std::array::from_fn(|k| c * CELLS + k) }
    fn heap(&self, i: usize) -> i32 { self.heap[i / CELLS][i % CELLS] }
    /// How much more goes between the heap on a tile and what is over it.
    fn room(&self, c: usize) -> i32 { let Some(foot) = self.foot[c] else { return 0 }; self.heap[c].iter().zip(&self.most[c]).map(|(h, most)| ((self.lid(c) - foot).smaller(*most) - h).max(0)).sum() }
    /// The heap there has reached the roof, and bears it.
    fn choked(&self, c: usize) -> bool { self.foot[c].is_some() && self.room(c) < CELLS as i32 }
    /// Spreads it over these cells, the lowest first, for the heaps to take from there.
    fn falls_on(&mut self, cells: &[usize], of: Ground, much: i32) {
        let each = (much / cells.len() as i32 / 2).max(1);
        let mut left = much;
        while left > 0 {
            let k = *cells.iter().min_by_key(|i| (self.heap(**i), **i)).unwrap();
            let n = left.smaller(each);
            self.heap[k / CELLS][k % CELLS] += n;
            match self.down.iter_mut().find(|d| (d.0, d.1) == (k as u32, of)) { Some(d) => d.2 += n, None => self.down.push((k as u32, of, n)) }
            left -= n;
        }
    }

    /// Loose ground over a hole draws in what lies beside it, as steeply as it rests, and what is soft goes down with what it lay on.
    fn draws_in(&mut self) -> bool {
        let mut any = false;
        for i in 0..self.cols.len() {
            let Some(p) = self.cols[i].iter().position(|b| b.of.loose()) else { continue };
            for d in SIDES {
                let Some(j) = self.beside(i as u32, d).map(|j| j as usize) else { continue };
                let b = self.cols[i][p];
                // The same bed goes on there, a little higher or lower.
                let Some(q) = (0..self.cols[j].len()).filter(|q| self.cols[j][*q].of == b.of).min_by_key(|q| (self.cols[j][*q].lo - b.lo).abs()) else { continue };
                let o = self.cols[j][q];
                // Up to what lies over it, and no further.
                let room = self.cols[i].get(p + 1).map_or(self.tops[i], |u| u.lo) - b.hi;
                let gives = ((o.hi - b.hi - b.of.row().rests * TILE / 16) / 4).smaller(room).smaller(o.hi - o.lo - 1);
                if gives <= 0 { continue; }
                (self.cols[j][q].hi, self.cols[i][p].hi, any) = (o.hi - gives, b.hi + gives, true);
            }
        }
        any
    }
    fn sinks(&mut self) -> bool {
        let mut any = false;
        for c in &mut self.cols { for k in 1..c.len() {
            let gap = c[k].lo - c[k - 1].hi;
            if gap <= 0 || !c[k].of.soft() { continue; }
            let by = gap.smaller(SINKS);
            (c[k].lo, c[k].hi, any) = (c[k].lo - by, c[k].hi - by, true);
        } }
        any
    }

    /// Something shook the ground there: by so many hundredths of what it bears, over every piece within `r` tiles.
    fn shakes(&mut self, x: f32, y: f32, r: f32, by: i32) {
        for k in 0..self.pieces.len() {
            let (a, b) = self.at(self.pieces[k].col);
            let (dx, dy) = (a as f32 + 0.5 - x, b as f32 + 0.5 - y);
            if dx * dx + dy * dy < r * r { let p = &mut self.pieces[k]; p.shaken = (p.shaken + by).smaller(SHAKEN); self.still = false; }
        }
    }

    /// A sixtieth of a second of it.
    pub fn step(&mut self) -> Vec<Does> {
        let mut does = vec![];
        if self.still || self.none() { return does; }
        self.beat += 1;
        if std::mem::take(&mut self.look) { self.looks(); }
        let low: Vec<i32> = self.pieces.iter().map(|p| self.under(p.col)).collect();
        let most = self.round(&low, ROUNDS);
        self.leans();
        let mut busy = most > HEAVY;
        // Who gives, worst first.
        let mut goes = vec![];
        for k in 0..self.pieces.len() {
            let share = self.pieces[k].share();
            let p = &mut self.pieces[k];
            p.dry = (p.dry + 1).smaller(RUNS_ON);
            if p.shaken > 0 { p.shaken -= (self.beat % CALMS == 0) as i32; busy = true; }
            if p.held || p.vault || p.thick == 0 { (p.over, p.goes) = (0, 0); continue; }
            let c = p.col;
            if p.goes > 0 {
                busy = true;
                p.goes -= 1;
                let goes_on = p.goes > 0;
                if self.beat.is_multiple_of(TRICKLE) {
                    // Of itself, until it is the last of its layer: then of what lies on that.
                    let (col, thick) = (&self.cols[c as usize], self.pieces[k].thick);
                    does.push(Does::Trickles(c, col.get(1).filter(|_| col[0].hi - col[0].lo <= thick).map_or(col[0].of, |b| b.of)));
                }
                if goes_on { continue; }
                // The rest may have come to bear it after all.
                if share <= 100 { self.pieces[k].over = 0; does.push(Does::Holds(c)); } else { goes.push((-share, c, k)); }
                continue;
            }
            if share <= 100 { p.over = 0; continue; }
            busy = true;
            p.over += 1;
            // While the weight is still finding its way there may be too much of it for a moment: it warns only if it would come down.
            let ends = p.settled() + p.shaken;
            if p.over < FINDS || ends <= 100 { continue; }
            p.goes = WARNS + (self.cols[c as usize][0].of.row().lasts * 6000 / (ends - 100)).smaller(SLOWEST);
            does.push(Does::Warns(c));
        }
        goes.sort();
        for (n, (_, c, k)) in goes.into_iter().enumerate() {
            // So many in a step, however many were to come down in it.
            if n >= FALL { self.pieces[k].goes = 1; continue; }
            let of = self.lets_go(c, k);
            does.extend([Does::Goes(c, of), Does::Opens(c)]);
        }
        busy |= self.runs(&mut does);
        busy |= self.drops(&mut does);
        if self.beat.is_multiple_of(SLIDES) {
            let sinks = self.sinks();
            if self.draws_in() || sinks { (busy, self.look) = (true, true); }
            // A heap that has come to reach the roof holds it, and one that slid away does not.
            if self.pieces.iter().any(|p| !self.props.iter().any(|q| q.col == p.col) && !self.cols[p.col as usize].is_empty() && p.held != self.choked(p.col as usize)) { (busy, self.look) = (true, true); }
        }
        // Between two looks at the heaps nobody can say that they lie still.
        self.still = !busy && !self.look && self.calm >= CALM && self.beat.is_multiple_of(SLIDES);
        does
    }
    /// That much of its lowest bed is a lump in the air now.
    fn lets_go(&mut self, c: u32, k: usize) -> Ground {
        let of = self.release(c, self.pieces[k].thick, true);
        (self.pieces[k].over, self.pieces[k].goes, self.pieces[k].bends) = (0, 0, 0);
        of
    }

    /// What came away now falls with the same material and volume it had in the ground.
    fn release(&mut self, c: u32, thick: i32, strikes: bool) -> Ground {
        let col = &mut self.cols[c as usize];
        let b = col[0];
        col[0].lo += thick;
        if col[0].lo >= col[0].hi { col.remove(0); }
        let much = thick * b.of.row().swells;
        self.out[b.of as usize] += much as i64;
        for part in 0..4u8 {
            let n = much / 4 + ((much % 4) > part as i32) as i32;
            if n == 0 { continue; }
            // There is only so much in the air: the rest is down with it.
            if self.lumps.len() >= FALLING { let on = self.quarter(c, part); self.falls_on(&on, b.of, n); continue; }
            let waits = (gem_matter::hash(c * 4 + part as u32 + self.beat * 977) * APART as f32) as i32;
            self.lumps.push(Lump { col: c, part, of: b.of, much: n, thick, z: b.lo * TILE, v: 0, waits, strikes: strikes && part == 0 });
        }
        self.roof[c as usize] = self.under(c);
        (self.look, self.still, self.rev) = (true, false, self.rev + 1);
        b.of
    }
    fn quarter(&self, c: u32, part: u8) -> [usize; CELLS / 4] {
        let (all, half) = (self.cells(c as usize), ACROSS / 2);
        std::array::from_fn(|k| all[(part as usize / 2 * half + k / half) * ACROSS + part as usize % 2 * half + k % half])
    }
    /// What hangs by nothing runs out of the hole, and no more in a second than goes through one.
    fn runs(&mut self, does: &mut Vec<Does>) -> bool {
        let n = self.pieces.len() as u32;
        let loose = |b: &Beds, k: usize| b.cols[b.pieces[k].col as usize].first().is_some_and(|b| b.of.loose()) && !b.pieces[k].held;
        self.flow = (self.flow + FLOW).smaller(FLOW * 4);
        let mut any = false;
        for step in 0..n {
            let k = ((self.turn + step) % n) as usize;
            if !loose(self, k) { continue; }
            let c = self.pieces[k].col;
            let b = self.cols[c as usize][0];
            let each = b.of.row().swells;
            let runs = b.of.row().runs;
            let gives = runs.smaller(b.hi - b.lo).smaller(self.room(c as usize) / each);
            if gives <= 0 { continue; }
            // A full pile under an outlet is at rest until it moves. A flow budget exhausted this step is only a delay.
            any = true;
            if self.flow < each * runs { self.turn = k as u32; break; }
            self.flow -= gives * each;
            self.out[b.of as usize] += (gives * each) as i64;
            let on = self.cells(c as usize);
            self.falls_on(&on, b.of, gives * each);
            if self.pieces[k].dry > 0 || (self.beat + c).is_multiple_of(TRICKLE) { does.push(Does::Pours(c, b.of)); }
            self.pieces[k].dry = 0;
            let col = &mut self.cols[c as usize];
            col[0].hi -= gives;
            if col[0].hi <= col[0].lo {
                col.remove(0);
                self.roof[c as usize] = self.under(c);
                (self.look, self.rev) = (true, self.rev + 1);
                does.push(Does::Opens(c));
            }
        }
        any
    }
    /// Lumps on their way down.
    fn drops(&mut self, does: &mut Vec<Does>) -> bool {
        if self.lumps.is_empty() { return false; }
        for mut l in std::mem::take(&mut self.lumps) {
            if l.waits > 0 { l.waits -= 1; self.lumps.push(l); continue; }
            (l.v, l.z) = (l.v + PULL, l.z - l.v - PULL);
            let on = self.quarter(l.col, l.part);
            let foot = self.foot[l.col as usize].unwrap_or(0) + on.iter().map(|i| self.heap(*i)).max().unwrap_or(0);
            if l.z > foot * TILE { self.lumps.push(l); continue; }
            self.falls_on(&on, l.of, l.much);
            does.push(Does::Lands(l.col, l.of, l.strikes));
        }
        true
    }
    /// How much of what it bears is asked of the worst of it once all has come to rest, in hundredths, if every tile of these had
    /// no roof. It opens them, and lets nothing fall.
    pub fn would(&mut self, tiles: &[(i32, i32)]) -> i32 {
        for (x, y) in tiles { self.opens(*x, *y); }
        self.looks();
        self.pieces.iter().filter(|p| !p.held && !p.vault && p.thick > 0).map(Piece::settled).max().unwrap_or(0)
    }
    /// Something of it moves, so whoever draws it has to look again.
    pub fn moves(&self) -> bool { !self.lumps.is_empty() || self.pieces.iter().any(|p| p.runs() || p.goes > 0) }
}

impl Floor {
    /// The ground over a piece of the floor and `BESIDE` round about it: its beds from the lowest up, each so many 64ths of a
    /// tile, and from where to where over the lowest of them it is full of water.
    pub fn ground_over(&mut self, (x0, y0, x1, y1): (i32, i32, i32, i32), beds: &[(Ground, i32)], water: Option<(i32, i32)>) {
        let (x, y) = ((x0 - BESIDE).max(0), (y0 - BESIDE).max(0));
        let (w, h) = ((x1 + BESIDE).smaller(self.w) - x, (y1 + BESIDE).smaller(self.h) - y);
        let tiles: Vec<usize> = (0..w * h).map(|c| ((y + c / w) * self.w + x + c % w) as usize).collect();
        // It lies on the highest of the roofs under it.
        let lies = tiles.iter().filter(|i| self.tiles[**i].open()).map(|i| z_of(self.ceil[*i])).max().unwrap_or(0) + ROOF;
        let mut z = lies;
        let col: Vec<Bed> = beds.iter().filter(|b| b.1 > 0).map(|&(of, thick)| { z += thick; Bed { of, lo: z - thick, hi: z } }).collect();
        self.beds = Beds::default();
        self.ground_known(&tiles, |_| Over { beds: col.clone(), top: z, water: water.map(|(a, b)| (a + lies, b + lies)), sky: true });
    }
    /// What lies over these tiles is known from now on. Whoever is known already stays as it is, with whatever has come of it.
    pub fn ground_known(&mut self, tiles: &[usize], mut over: impl FnMut(usize) -> Over) {
        let b = &mut self.beds;
        (b.w, b.rev) = (self.w, b.rev + 1);
        if b.none() { (b.place, b.out, b.given, b.still) = (vec![NONE; self.tiles.len()], vec![0; Ground::ALL.len()], vec![0; Ground::ALL.len()], true); }
        for &i in tiles {
            if b.place[i] != NONE { continue; }
            let (o, z) = (over(i), z_of(self.bare.iter().find(|b| b.0 == i).map_or(self.ceil[i], |b| b.1)));
            b.place[i] = b.cols.len() as u32;
            b.tiles.push(i as u32);
            b.foot.push((self.tiles[i].open() && self.door_at[i] < 0).then(|| z_of(self.ground[i])));
            (b.roof.push(z), b.built.push(z), b.heap.push(vec![]), b.most.push(vec![]), b.tops.push(o.top), b.water.push(o.water), b.sky.push(o.sky), b.cols.push(o.beds));
        }
        // Whoever has a column beside it now that it had not has another way to hold.
        b.look |= !b.pieces.is_empty();
        b.still &= b.pieces.is_empty();
    }
    /// How high the underside of the ground over a tile is, now that its roof is gone. None where nobody has said what lies there.
    pub(crate) fn beds_open(&mut self, i: usize) -> Option<f32> { let (x, y) = (i as i32 % self.w, i as i32 / self.w); self.beds.opens(x, y).map(|z| z as f32 / TILE as f32) }
}

/// A column of the country is asked for in pieces so long, in cells.
const SLICE: i32 = 16;
/// How thick the rock over a room is that was set up by hand.
const BY_HAND: i32 = 6 * TILE;
/// What the ground is there, from a cell of the world upwards to the first cave, to another place or to the sky, and whether it is that.
fn truly(whole: &Whole, land: &Floor, (x, y): (i32, i32), low: i32) -> (Vec<layers::Run>, bool) {
    let mut runs: Vec<layers::Run> = vec![];
    for z in (low..low + HIGHEST / (TILE / lie::CELLS)).step_by(SLICE as usize) {
        for r in whole.column(x, y, z, z + SLICE) {
            match r.is {
                Stands::Ground(is) if !is.hollow => match runs.last_mut() { Some(l) if l.is == is => l.high = r.high, _ => runs.push(layers::Run { low: r.low, high: r.high, is }) },
                // The top of its own walls and of the roof beside it.
                Stands::Built(_) if runs.is_empty() && r.high < low + SLICE => {}
                is => return (runs, is == Stands::Air(land.place)),
            }
        }
    }
    (runs, false)
}

/// The current geometry of the land and floors down to this roof, at their surveyed positions.
struct Country<'a> { land: Cow<'a, Floor>, all: Vec<Cow<'a, Floor>>, lies: Vec<Lie> }
impl Country<'_> {
    fn own(&self) -> &Floor { &self.all[self.all.len() - 1] }
    fn whole(&self, seed: u32) -> Whole<'_> {
        let mut whole = Whole::new(seed, &self.land);
        for (l, f) in self.lies.iter().zip(&self.all) { whole.puts(*l, f); }
        whole
    }
    /// What lies over a tile of the lowest. Over a wall it lies as high as over the roof beside it, which is that of `by`.
    fn over(&self, whole: &Whole, i: usize, by: usize) -> Over {
        let (own, here) = (self.own(), self.lies[self.lies.len() - 1]);
        let z = own.ceil[if own.tiles[i].open() { i } else { by }];
        let bare = own.wild(i as i32 % own.w, i as i32 / own.w);
        let floor = z_of(z) + if bare { 0 } else { ROOF };
        let start = if bare { cell(z) } else { floor.div_euclid(TILE / lie::CELLS) };
        let (a, b) = here.over(i as i32 % own.w, i as i32 / own.w);
        let (runs, sky) = truly(whole, &self.land, (a * lie::CELLS + lie::CELLS / 2, b * lie::CELLS + lie::CELLS / 2), here.nought + start);
        Over::of(&runs, here.nought, floor, sky)
    }
}

impl Floor {
    /// The ceiling is exposed geology, either originally or after its built cap fell.
    pub(crate) fn bed_roof(&self, tile: usize) -> bool {
        let (x, y) = (tile as i32 % self.w, tile as i32 / self.w);
        !self.is_land() && !self.shut(x, y) && !self.roof_hole(tile) && !self.shaft_lined(tile)
            && (self.wild(x, y) || self.roof_bare(tile) && self.beds.open(x, y))
    }
}

impl World {
    pub(crate) fn surface_lowered(&mut self, tile: (i32, i32), before: f32, after: f32) {
        let top = crate::lie::cell(after);
        if self.floor.is_country() && top < crate::lie::cell(before) {
            self.sim.surface_cuts.push(SurfaceCut { tile, top });
            self.send_surface_cuts();
        }
    }

    /// During an offscreen step the other awake floors are temporarily detached.
    /// Send their edits once the original floor and its peers are back.
    pub(crate) fn send_surface_cuts(&mut self) {
        if self.sim.nobody { return; }
        if self.sim.surface_cuts.is_empty() && self.sim.surface_openings.is_empty() && self.sim.cave_openings.is_empty() && self.sim.bore_cuts.is_empty() { return; }
        for cut in std::mem::take(&mut self.sim.surface_cuts) {
            cut.applies_to(&mut self.floor);
            for l in &mut self.sim.links.awake {
                if cut.applies_to(&mut l.floor) { l.text.take(); }
            }
            for l in &mut self.asleep.0 {
                let Some((c, top)) = cut.enters(&l.floor) else { continue };
                let l = std::sync::Arc::make_mut(l);
                l.floor.beds.trim(c, top);
                l.text.take();
            }
        }
        if !self.sim.surface_openings.is_empty() { self.finish_surface_openings(); }
        for (under, tile) in std::mem::take(&mut self.sim.cave_openings) { self.open_cave_shaft(under, tile); }
        let mut bores = std::mem::take(&mut self.sim.bore_cuts).into_iter().peekable();
        while let Some((place, tile, cut)) = bores.next() {
            self.edits_linked_floor(place, |w| {
                w.cut_exposed_bore(tile, cut);
                while bores.peek().is_some_and(|(next, _, _)| *next == place) {
                    let (_, tile, cut) = bores.next().expect("another cut on this floor");
                    w.cut_exposed_bore(tile, cut);
                }
            });
        }
    }

    fn country<'a>(&'a mut self, nearby: NearbyFloors<'a>) -> Country<'a> {
        let depths = 1..=self.depth;
        // Survey from the original layouts if needed. Later edits change material, never these offsets.
        for depth in depths.clone() {
            let id = PlaceId::of(depth, self.cycle);
            if !self.links().lies.iter().any(|&(place, _)| place == id) {
                self.lie_found(&Floor::generate(self.seed, depth, Options::default()));
            }
        }
        let floor = |depth| {
            let id = PlaceId::of(depth, self.cycle);
            if self.floor.place == id { return Some(&self.floor); }
            nearby.floor(id).or_else(|| self.links().awake.iter().map(|l| &l.floor).find(|f| f.place == id)).or_else(|| self.asleep.floor(id))
        };
        let land = floor(0).map(Cow::Borrowed).unwrap_or_else(|| Cow::Owned(Floor::land(self.sky.seed)));
        let all = depths.clone().map(|d| floor(d).map(Cow::Borrowed)
            .unwrap_or_else(|| Cow::Owned(Floor::generate(self.seed, d, Options::default())))).collect();
        let lies = depths.map(|d| self.links().lie(PlaceId::of(d, self.cycle))).collect();
        Country { land, all, lies }
    }
    /// The first slab of a roof goes. What truly lies over that room and some way round it is asked of the country, once, and the floor knows it from then on.
    pub(crate) fn ground_learnt(&mut self, tile: usize, nearby: NearbyFloors<'_>) {
        if self.floor.is_land() || self.floor.beds.known(tile) { return; }
        let f = &self.floor;
        let (x, y) = (tile as i32 % f.w, tile as i32 / f.w);
        let (x0, y0, x1, y1) = f.rooms.get(f.room_at[tile].max(0) as usize).filter(|_| f.room_at[tile] >= 0).map_or((x, y, x + 1, y + 1), |r| (r.x, r.y, r.x + r.w, r.y + r.h));
        let (xs, ys) = ((x0 - BESIDE).larger(0)..(x1 + BESIDE).smaller(f.w), (y0 - BESIDE).larger(0)..(y1 + BESIDE).smaller(f.h));
        let tiles: Vec<usize> = ys.flat_map(|b| xs.clone().map(move |a| (b * f.w + a) as usize)).filter(|&i| !f.beds.known(i)).collect();
        // A room set up by hand lies nowhere in the country, and stands in rock.
        if self.depth == 0 || f.plan.tiles.is_empty() {
            let low = z_of(self.floor.ceil[tile]) + ROOF;
            return self.floor.ground_known(&tiles, |_| Over { beds: vec![Bed { of: Ground::Granite, lo: low, hi: low + BY_HAND }], top: low + BY_HAND, water: None, sky: false });
        }
        let seed = self.seed;
        let mut cols = {
            let country = self.country(nearby);
            let whole = country.whole(seed);
            tiles.iter().map(|&i| country.over(&whole, i, tile)).collect::<Vec<_>>().into_iter()
        };
        self.floor.ground_known(&tiles, |_| cols.next().expect("a survey for every new tile"));
    }
    /// The first bed taking an overhead strike in a cave.
    pub(crate) fn cave_roof_stuff(&mut self, tile: usize, nearby: NearbyFloors<'_>) -> Option<Stuff> {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        if !self.floor.bed_roof(tile) || self.floor.ceil[tile] >= crate::land::SKY
            || !self.breaks() && crate::picks::shuts(&self.floor, tile)
        { return None; }
        self.ground_learnt(tile, nearby);
        let c = self.floor.beds.col(x, y)?;
        // An older survey may have reserved a thickness for masonry over bare rock.
        if !self.floor.beds.open(x, y) && self.floor.beds.under(c) > z_of(self.floor.ceil[tile]) {
            let seed = self.seed;
            let over = { let country = self.country(nearby); country.over(&country.whole(seed), tile, tile) };
            let b = &mut self.floor.beds;
            (b.cols[c as usize], b.tops[c as usize], b.water[c as usize], b.sky[c as usize]) = (over.beds, over.top, over.water, over.sky);
            (b.look, b.still, b.rev) = (true, false, b.rev + 1);
        }
        if let Some((sill, top)) = self.cave_sill((x, y), nearby) {
            let b = &mut self.floor.beds;
            let high = b.tops[c as usize];
            let sill = z_of(sill);
            if high > sill && high <= z_of(top) + TILE / lie::CELLS / 2 && b.under(c) <= sill {
                b.trim(c as usize, sill);
                if b.cols[c as usize].is_empty() {
                    if !b.open(x, y) { b.opens(x, y); }
                    self.bed_exposed(c, tile);
                    return None;
                }
            }
            if b.open(x, y) && b.cols[c as usize].is_empty() { self.sim.cave_openings.push((self.floor.place, tile)); }
        }
        self.floor.beds.over(x, y).first().map(|b| b.of.row().stuff)
    }
    /// Take a share of the exposed bed. The next bed remains on its own supports.
    pub(crate) fn cave_roof_bitten(&mut self, tile: usize, by: f32) {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let beds = &mut self.floor.beds;
        let Some(c) = beds.col(x, y) else { return };
        let Some(b) = beds.cols[c as usize].first() else { return };
        let thick = z_of(by).smaller(b.hi - b.lo);
        if thick <= 0 { return; }
        if !beds.open(x, y) { beds.opens(x, y); }
        beds.release(c, thick, false);
        self.bed_exposed(c, tile);
    }
    fn bed_exposed(&mut self, c: u32, tile: usize) {
        self.floor.tall = true;
        self.floor.ceil[tile] = self.floor.beds.under(c) as f32 / TILE as f32;
        self.floor.opened.push(tile);
        if !self.sim.dirty { self.sim.dirty = self.walk_changed_at(tile); }
        if self.breaks() && self.depth > 1 && self.floor.beds.cols[c as usize].is_empty() {
            self.sim.cave_openings.push((self.floor.place, tile));
        }
    }
    pub(crate) fn beds_step(&mut self) {
        if self.floor.beds.none() { return; }
        self.beds_propped();
        self.beds_see();
        if self.floor.beds.still { return; }
        let does = self.floor.beds.step();
        self.beds_heap();
        let mut creaks = true;
        for d in does {
            let place = |w: &World, c: u32| { let (x, y) = w.floor.beds.at(c); (x as f32 + 0.5, y as f32 + 0.5, (y * w.floor.w + x) as usize) };
            match d {
                Does::Warns(c) => {
                    let (x, y, i) = place(self, c);
                    // Several that begin together are one sound.
                    if !std::mem::take(&mut creaks) { continue; }
                    let of = self.floor.beds.over(i as i32 % self.floor.w, i as i32 / self.floor.w)[0].of.row().stuff;
                    self.events.push(Event { kind: Ev::Creak, x, y, n: WARNS as f32 / 60., cells: of as u64 + 1, ..Default::default() });
                    self.noise(x, y, crate::tuning::noise::HIT, true);
                    if self.beside(x, y) { self.say("The ground over you shifts. Get out from under it."); }
                }
                Does::Trickles(c, of) => { let (x, y, i) = place(self, c); self.beds_crumble(x, y, self.floor.ceil[i], of, 1, i as u32); }
                Does::Pours(c, of) => { let (x, y, i) = place(self, c); self.beds_crumble(x, y, self.floor.ceil[i], of, 1, i as u32); self.beds_dusts(x, y, of, i as u32); }
                Does::Goes(c, of) => { let (x, y, i) = place(self, c); self.beds_crumble(x, y, self.floor.ceil[i], of, CRUMBS, i as u32); }
                Does::Opens(c) => {
                    let (_, _, i) = place(self, c);
                    self.bed_exposed(c, i);
                }
                Does::Holds(c) => {
                    let (x, y, i) = place(self, c);
                    let h = self.floor.ceil[i];
                    self.beds_crumble(x, y, h, self.floor.beds.over(i as i32 % self.floor.w, i as i32 / self.floor.w).first().map_or(Ground::Earth, |b| b.of), CRUMBS, i as u32);
                    self.events.push(Event { kind: Ev::Holds, x, y, h, n: Stuff::Earth as usize as f32, ..Default::default() });
                }
                Does::Lands(c, of, strikes) => {
                    let (x, y, i) = place(self, c);
                    self.beds_crumble(x, y, self.floor.ground_at(x, y) + 0.4, of, CRUMBS, i as u32 ^ 0x55);
                    if !strikes { continue; }
                    if self.time - self.building.crashed > crate::tuning::frame::CRASH_EVERY { self.building.crashed = self.time; self.emit(Ev::RoofFall, x, y, 1.); self.noise(x, y, crate::tuning::building::ROOF_HEARD, true); }
                    self.crushes(x, y, crate::tuning::frame::BAY_R, crate::tuning::building::ROOF_HURTS, "the ground over a roof you brought down");
                }
            }
        }
        for p in self.floor.beds.props.clone() { let (x, y) = self.floor.beds.at(p.col); self.roof_laden((y * self.floor.w + x) as usize, crate::frame::Lies::Ground, p.bears); }
    }
    /// Let what was already falling come to rest, even when the room itself has stopped.
    pub(crate) fn beds_fall_only(&mut self) {
        if !self.floor.beds.falling() { return; }
        // Only refresh the surfaces that can be hit, without surveying the roof again.
        for i in 0..self.floor.beds.lumps.len() {
            let l = self.floor.beds.lumps[i];
            for k in self.floor.beds.quarter(l.col, l.part) {
                let on = self.pools.heaped_in(self.beds_cell(k));
                self.floor.beds.heap[k / CELLS][k % CELLS] = (on * FULL).ceil() as i32;
            }
        }
        let mut landed = Vec::new();
        self.floor.beds.drops(&mut landed);
        if landed.is_empty() { return; }
        self.beds_heap();
        self.mounds_lie();
        for d in landed {
            if let Does::Lands(c, _, true) = d {
                let (x, y) = self.floor.beds.at(c);
                self.crushes(x as f32 + 0.5, y as f32 + 0.5, crate::tuning::frame::BAY_R,
                    crate::tuning::building::ROOF_HURTS, "the ground over a roof you brought down");
            }
        }
    }

    /// Which cell of the pools one of its own is, for a floor so wide.
    fn beds_cell(&self, k: usize) -> u32 {
        let ((x, y), n) = (self.floor.beds.at((k / CELLS) as u32), k % CELLS);
        ((y as usize * ACROSS + n / ACROSS) * self.floor.w as usize * ACROSS + x as usize * ACROSS + n % ACROSS) as u32
    }
    /// How high the heaps lie that whatever falls comes down on. If somebody has dug one away, what it held may want to come.
    fn beds_see(&mut self) {
        let b = &self.floor.beds;
        if b.pieces.is_empty() || b.still && !self.sim.beat.is_multiple_of(SLIDES) { return; }
        let on: Vec<Vec<i32>> = b.heap.iter().enumerate().map(|(c, h)| (0..h.len()).map(|k| (self.pools.heaped_in(self.beds_cell(c * CELLS + k)) * FULL).ceil() as i32).collect()).collect();
        let most: Vec<Vec<i32>> = b.heap.iter().enumerate().map(|(c, h)| (0..h.len()).map(|k| {
            let (x, y) = self.pools.spot(self.beds_cell(c * CELLS + k));
            ((self.floor.heaped_to(x, y) - self.floor.bare_at(x, y)) * TILE as f32).clamp(0., HIGHEST as f32) as i32
        }).collect()).collect();
        let b = &mut self.floor.beds;
        b.calm = (b.calm + 1).smaller(CALM);
        if on != b.heap || most != b.most { (b.heap, b.most, b.calm, b.still) = (on, most, 0, false); }
    }
    /// What has come down is one with the heaps from here on, and slides, soaks and is dug as they are. What finds no room
    /// tries again: it is up under the roof.
    fn beds_heap(&mut self) {
        for (k, of, much) in std::mem::take(&mut self.floor.beds.down) {
            let r = of.row();
            let at = self.beds_cell(k as usize);
            // By whole ones, or the two books would not say the same.
            let goes = (((self.heap_room(at) - self.pools.heaped_in(at)) * FULL) as i32).smaller(much);
            let full = goes as f32 / FULL;
            let n = if goes <= 0 { 0 } else { (self.heap_comes(at, r.heaps, full, if of == Ground::Drowned { full * r.heaps.soaks().holds } else { 0. }) * FULL).round() as i32 };
            let b = &mut self.floor.beds;
            b.given[of as usize] += n as i64;
            if n < much { b.down.push((k, of, much - n)); }
        }
    }
    /// What stands under it and holds a roof holds this as well.
    fn beds_propped(&mut self) {
        let f = &self.floor;
        let b = &f.beds;
        let gone = b.props.iter().any(|p| f.things.get(p.thing).is_none_or(|t| t.gone));
        if !gone && b.still { return; }
        let mut props: Vec<Prop> = vec![];
        for r in &self.building.rests {
            let (Load::Roof, On::Thing(i)) = (r.load, r.on) else { continue };
            let Some(t) = f.things.get(i).filter(|t| !t.gone) else { continue };
            let Some(col) = b.col(t.x.floor() as i32, t.y.floor() as i32) else { continue };
            let was = b.props.iter().find(|p| p.thing == i);
            props.push(Prop { thing: i, col, bears: was.map_or(0, |p| p.bears) });
        }
        props.sort_by_key(|p| p.thing);
        let b = &mut self.floor.beds;
        if props.len() != b.props.len() || props.iter().zip(&b.props).any(|(p, q)| p.thing != q.thing) { (b.look, b.still) = (true, false); }
        b.props = props;
    }
    pub(crate) fn beds_shaken(&mut self, x: f32, y: f32, r: f32) { if !self.floor.beds.none() { self.floor.beds.shakes(x, y, r, SHAKES); } }
    /// What pours raises dust where it comes down.
    // Dust is a non-flowing carrier: the actual material already entered the heap in beds_heap.
    // A second grain of a flowing stuff would be poured again when it landed.
    fn beds_dusts(&mut self, x: f32, y: f32, of: Ground, id: u32) {
        let (mut d, row) = (crate::rng::Rng::named(self.seed ^ id.wrapping_mul(0x9e37_79b1) ^ self.floor.beds.beat, "dust"), of.row());
        for _ in 0..DUSTS {
            let (a, b, turn, fast) = (d.between(-0.45, 0.45), d.between(-0.45, 0.45), d.between(0., std::f32::consts::TAU), d.between(0.3, 1.1));
            if !self.floor.tile(x + a, y + b).open() { continue; }
            self.free(crate::ether::Grain::dust(x + a, y + b, 0.05, (turn.cosine() * fast, turn.sine() * fast, d.between(0.6, 1.9)), Stuff::Stone, row.rgb.map(|c| (c as f32 * 0.9) as u8)));
        }
    }
    /// Crumbs of the ground, in its own colour, from so high.
    fn beds_crumble(&mut self, x: f32, y: f32, top: f32, of: Ground, n: usize, id: u32) {
        let (mut d, row) = (crate::rng::Rng::named(self.seed ^ id.wrapping_mul(0x9e37_79b1) ^ self.floor.beds.beat, "beds"), of.row());
        for _ in 0..n {
            let (a, b, k) = (d.between(-0.48, 0.48), d.between(-0.48, 0.48), d.between(0.7, 1.15));
            let v = (d.between(-0.4, 0.4), d.between(-0.4, 0.4), 0.);
            if !self.floor.tile(x + a, y + b).open() { continue; }
            // For the eye only, and so of nothing that would add to a heap.
            self.free(crate::ether::Grain::dust(x + a, y + b, (top - 0.05).larger(0.05), v, Stuff::Stone, row.rgb.map(|c| (c as f32 * k).smaller(255.) as u8)));
        }
    }

    /// A bare room under so much ground, whoever asked for it in the middle of its south side, looking north. It is never saved.
    pub fn lab_beds(seed: u32, beds: &[(Ground, i32)], water: Option<(i32, i32)>) -> World {
        let mut f = Floor::lab(seed);
        f.things.retain(|t| t.kind == ThingKind::Brazier);
        for (k, t) in f.things.iter_mut().enumerate() { t.id = k; }
        for (t, x) in f.things.iter_mut().zip([2.6, 16.4]) { (t.x, t.y) = (x, 11.4); }
        f.spawns.clear();
        let r = &f.rooms[0];
        let of = (r.x, r.y, r.x + r.w, r.y + r.h);
        f.ground_over(of, beds, water);
        let mut w = World::lab_on(f);
        w.mobs.clear();
        (w.player.lives, w.player.max_lives, w.player.charges, w.player.face) = (9, 9, 12, -std::f32::consts::FRAC_PI_2);
        w.player.weapons = crate::data::Weapon::ALL.to_vec();
        w.sim.checkpoint.clear();
        w.lab_stand(9.5, 11.);
        w
    }
    /// Find a real three-by-three patch with at least a tile of the requested bed above every slab.
    /// The observer stands three tiles south, looking north. Only open a world after finding a match.
    pub fn lab_beneath(seed: u32, of: Ground) -> World {
        Self::lab_beneath_at_least(seed, of, TILE)
    }
    fn lab_beneath_at_least(seed: u32, of: Ground, thick: i32) -> World {
        for s in (0..400).map(|k| seed.wrapping_add(k)) {
            let mut country = Country { land: Cow::Owned(Floor::land(s)), all: vec![], lies: vec![] };
            for depth in 1..=2 {
                country.all.push(Cow::Owned(Floor::generate(s, depth, Options::default())));
                let here = country.whole(s).hang(country.own());
                country.lies.push(here);
                let whole = country.whole(s);
                let f = country.own();
                for (r, room) in f.rooms.iter().enumerate() {
                    if room.w < 7 || room.h < 7 || room.kind != RoomKind::Normal { continue; }
                    // Search the usable span of the roof, not just its geometric centre. The
                    // same room may sit across several beds. The observer stands three tiles south.
                    for y in room.y + 1..room.y + room.h - 3 { for x in room.x + 1..room.x + room.w - 1 {
                        let at = |x: i32, y: i32| (y * f.w + x) as usize;
                        let (i, foot) = (at(x, y), at(x, y + 3));
                        if f.tiles[foot] != Tile::Floor || f.flags[foot] & SOLID != 0 || f.room_at[foot] != r as i16 || f.faced(i) == Stuff::Wood { continue; }
                        let fits = |xx, yy| {
                            let j = at(xx, yy);
                            if f.room_at[j] != r as i16 || !f.tiles[j].open() { return false; }
                            let col = country.over(&whole, j, j);
                            let Some(bed) = col.beds.first() else { return false; };
                            bed.of == of && bed.hi - bed.lo >= thick
                        };
                        if (y - 1..=y + 1).any(|yy| (x - 1..=x + 1).any(|xx| !fits(xx, yy))) { continue; }
                        let mut w = World::lab_on(f.clone());
                        w.ground_learnt(i, NearbyFloors::default());
                        w.mobs.clear();
                        w.lab_stand(x as f32 + 0.5, (y + 3) as f32 + 0.5);
                        (w.player.lives, w.player.max_lives, w.player.face) = (9, 9, -std::f32::consts::FRAC_PI_2);
                        return w;
                    } }
                }
            }
        }
        panic!("no room from {seed} on lies under {of:?}")
    }
    /// The roof over these tiles comes down, but for what stands on a prop, a few of its slabs after the others.
    pub fn lab_unroof(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.building.rests = crate::support::rests(&self.floor);
        for y in y0..y1 { for x in x0..x1 {
            let tile = (y * self.floor.w + x) as usize;
            let on = |r: &Rest| matches!((r.load, r.on), (Load::Roof, On::Thing(i)) if { let t = &self.floor.things[i]; !t.gone && self.floor.idx(t.x, t.y) == tile });
            if !self.floor.tiles[tile].open() || self.building.fallen.contains(&tile) || self.building.rests.iter().any(on) { continue; }
            // With all it had when it was built.
            self.frame_at(tile);
            let f = crate::building::Fall { thing: usize::MAX, x: x as f32 + 0.5, y: y as f32 + 0.5, at: self.time + crate::tuning::frame::LOOSENS, load: Load::Bay(tile), loose: true };
            self.bay_looses(tile, NearbyFloors::default());
            self.building.falls.push(f);
        } }
    }
}

#[test]
fn a_pick_and_a_blast_cut_the_rock_after_a_generated_cap_falls() {
    let mut w = World::lab_beneath(133, Ground::Sand);
    let (x, y) = (w.player.x, w.player.y - 3.);
    let tile = w.floor.idx(x, y);
    let cap = w.floor.ceil[tile];
    assert!(w.floor.paving_stuff(x, y, true).is_some());
    w.lab_unroof(x as i32, y as i32, x as i32 + 1, y as i32 + 1);
    let under = w.floor.ceil[tile];
    assert!(under > cap && w.floor.paving_stuff(x, y, true).is_none());
    assert!(w.floor.stands_at([x, y, (cap + under) / 2.]).is_none());
    let (x, y) = [0.35, 0.5, 0.65, 0.8].into_iter().flat_map(|u| {
        [0.25, 0.5, 0.75].into_iter().map(move |v| (x.floor() + u, y.floor() + v))
    }).find(|&(x, y)| w.beam_over(x, y).is_none()).expect("exposed sand between the remaining beams");
    let point = [x, y, under + gem_matter::GRAIN / 4.];
    assert_eq!(w.floor.stands_at(point).unwrap().0.of, Ground::Sand.row().stuff);
    let stays = w.floor.beds.stays(Ground::Sand);
    w.lab_stand(x - 0.15, y);
    w.lab_pick();
    // Swing from close beneath the raised underside, as when jumping up to it.
    w.player.z = under - crate::tuning::EYE_H + 0.1 - 0.8;
    w.player.pz = w.player.z;
    w.player.face = 0.;
    w.sim.pitch = ((under - w.player.z - crate::tuning::EYE_H + 0.1) / 0.125).arctangent();
    assert!(w.roof_hewn(12, 2.), "the pick reaches the exposed roof");
    assert!(w.floor.ceil[tile] > under && w.floor.beds.stays(Ground::Sand) < stays,
        "the pick cuts sand at ({x}, {y}), ceiling {under} → {}: {}", w.floor.ceil[tile], w.notice);
    assert!(w.floor.stands_at(point).is_none());
    assert!(!w.floor.roof_hole(tile));

    let mut w = World::resume(&w.save_exact()).unwrap();
    let under = w.floor.ceil[tile];
    let push = w.shove(x, y, crate::tuning::BOMB_RADIUS);
    w.blast_terrain(&push, under - 0.1, Default::default());
    assert!(w.floor.ceil[tile] > under, "the blast also reaches the exposed bed");
    let (out, accounted) = w.floor.beds.books(Ground::Sand);
    assert!(out > 0);
    assert_eq!(out, accounted);
}

#[test]
fn a_volume_query_keeps_two_thin_roof_beds_in_one_survey_cell() {
    let mut w = World::lab_beds(5, &[(Ground::Slate, 1), (Ground::Clay, 1)], None);
    let (x, y) = (9.5, 6.5);
    let tile = w.floor.idx(x, y);
    w.lab_unroof(9, 6, 10, 7);
    let under = w.floor.ceil[tile];
    let grain = 1. / TILE as f32;
    let volumes = w.floor.stands_in([x, y, under - 3. * grain], [x + 0.1, y + 0.1, under + 2. * grain], true);
    for (depth, of) in [(0., Ground::Slate), (1., Ground::Clay)] {
        let stuff = of.row().stuff;
        let at = [x, y, under + (depth + 0.5) * grain];
        assert_eq!(w.floor.stands_at(at).unwrap().0.of, stuff);
        assert!(volumes.pieces.iter().any(|b| b.of == stuff && b.holds(at) && b.to[2] - b.from[2] == grain));
    }
    assert!(w.floor.stands_at([x, y, under + 2.5 * grain]).is_some(), "unlinked backing remains occupied");
}

#[test]
fn creature_routes_follow_rubble_as_it_falls() {
    let mut w = World::lab_beneath(133, Ground::Sand);
    let (x, y) = (w.player.x as i32, w.player.y as i32 - 3);
    let from = ((y - 2) * w.floor.w + x - 1) as usize;
    let to = from + w.floor.w as usize;
    w.lab_unroof(x - 1, y - 1, x + 2, y + 2);
    w.rebuild();
    let route = |w: &World| w.sim.to_player.feet.as_ref().unwrap().leads(from, 0, 1);
    assert_eq!(route(&w), Some(to), "there is headroom before the rubble lands");
    for _ in 0..1800 {
        w.player.lives = 9;
        w.step(&crate::Input::default());
        if w.floor.feet(from, to) == crate::heights::Go::Shut { break; }
    }
    assert_eq!(w.floor.feet(from, to), crate::heights::Go::Shut);
    // Heaps move late in a step. Creatures use the refreshed routes on the next step.
    w.step(&crate::Input::default());
    assert_eq!(route(&w), None, "creatures must stop routing through the blocked edge");
    for _ in 0..32 {
        if w.floor.feet(from, to) == crate::heights::Go::Walk { break; }
        assert!(w.heap_bitten(to, 0.17).unwrap());
    }
    assert_eq!(w.floor.feet(from, to), crate::heights::Go::Walk);
    assert!(w.sim.dirty, "clearing the edge invalidates the cached route");
    w.rebuild();
    assert_eq!(route(&w), Some(to));
}

#[test]
fn coal_from_a_generated_cave_in_can_be_burned_after_reload() {
    use crate::flow::Why;

    let mut w = World::lab_beneath_at_least(188, Ground::Coal, TILE / lie::CELLS);
    let (x, y) = (w.player.x as i32, w.player.y as i32 - 3);
    println!("seed {} floor {}: coal over {x},{y}", w.seed, w.depth);
    let before = w.pools.all_of(Stuff::Coal);
    let spent = w.pools.gone(Stuff::Coal, Why::Used);
    let sunk = w.pools.gone(Stuff::Coal, Why::Sunk);
    let r = &w.floor.rooms[w.floor.room_of(x as f32 + 0.5, y as f32 + 0.5) as usize];
    w.lab_unroof(r.x, r.y, r.x + r.w, r.y + r.h);
    for _ in 0..1800 {
        w.player.lives = 9;
        w.step(&crate::Input::default());
        if w.floor.beds.still { break; }
    }
    let (fell, tracked) = w.floor.beds.books(Ground::Coal);
    assert!(fell > 0 && fell == tracked, "{fell} fell and {tracked} remains accounted for");
    let made = w.floor.beds.given(Ground::Coal) as f32 / FULL;
    let accounted = w.pools.all_of(Stuff::Coal) - before + w.pools.gone(Stuff::Coal, Why::Used) - spent + w.pools.gone(Stuff::Coal, Why::Sunk) - sunk;
    assert!(made > 0. && (made - accounted).abs() < 0.001, "{made} fell, {accounted} entered the floor");
    let mut back = World::resume(&w.save_exact()).expect("the collapse has an exact save");
    assert_eq!(back.floor.beds.books(Ground::Coal), (fell, tracked));
    assert_eq!(back.pools.all_of(Stuff::Coal), w.pools.all_of(Stuff::Coal));
    let cell = back.pools.cells.iter().find(|c| c.stuff == Stuff::Coal).expect("coal at the foot of the fall");
    let (a, b) = back.pools.spot(cell.at);
    let spent = back.pools.gone(Stuff::Coal, Why::Used);
    back.lab_light_only(a, b);
    for _ in 0..600 {
        back.player.lives = 9;
        back.step(&crate::Input::default());
        if back.pools.gone(Stuff::Coal, Why::Used) > spent { break; }
    }
    assert!(back.pools.gone(Stuff::Coal, Why::Used) > spent, "fallen coal feeds the fire");
    back.audit().unwrap();
}

#[test]
fn a_dig_on_the_surface_lightens_the_roof_below_after_reload() {
    let mut w = World::lab_land(crate::land::LAND);
    w.set_stays(true);
    w.lab_under();
    assert_eq!(w.depth, 1);
    let id = PlaceId::of(0, w.cycle);
    let seed = w.seed;
    assert!(w.asleep.floor(id).is_some(), "the surface was left asleep");
    let (under, surface, original) = {
        let country = w.country(NearbyFloors::default());
        let whole = country.whole(seed);
        let land = &country.land;
        let f = country.own();
        (0..f.tiles.len()).filter(|&i| f.tiles[i].open() && f.room_at[i] >= 0 && f.door_at[i] < 0).find_map(|i| {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let (a, b) = country.lies[0].over(x, y);
            if !land.inside(a, b) { return None; }
            let j = (b * land.w + a) as usize;
            if !land.slopes(j) || land.ceil[j] < crate::land::SKY || land.flags[j] & SOLID != 0
                || land.deck_over(j).is_some() || land.things.iter().any(|t| !t.gone && land.idx(t.x, t.y) == j) { return None; }
            let over = country.over(&whole, i, i);
            (over.sky && over.beds.last().is_some_and(|bed| bed.hi - bed.lo >= TILE))
                .then_some((i, j, over.top))
        }).expect("a room under deep, open ground")
    };
    let (x, y) = (under as i32 % w.floor.w, under as i32 / w.floor.w);
    let mut surveyed = w.clone();
    surveyed.ground_learnt(under, NearbyFloors::default());
    let mut bombed = surveyed.clone();
    surveyed.floor.unroof(under);
    let b = &mut surveyed.floor.beds;
    let col = b.col(x, y).unwrap();
    let piece = b.pieces.binary_search_by_key(&col, |p| p.col).unwrap();
    let first = b.cols[col as usize][0];
    b.pieces[piece].thick = (first.hi - first.lo).smaller(TILE / 4);
    b.lets_go(col, piece);
    let underside = b.under(col);
    let already_fell = Ground::ALL.map(|of| b.books(of));
    surveyed.floor.ceil[under] = underside as f32 / TILE as f32;
    let before = w.asleep.floor(id).unwrap().bed(surface);
    for world in [&mut w, &mut surveyed] {
        world.lab_up();
        assert_eq!(world.depth, 0);
        for _ in 0..3 {
            if before - world.floor.bed(surface) >= 0.25 { break; }
            assert_eq!(world.soil_bitten(surface, 0.6, Default::default()), None);
        }
        world.lab_under();
        assert_eq!(world.depth, 1);
    }
    let dug = w.asleep.floor(id).unwrap().bed(surface);
    assert!(dug <= before - 0.25, "surface moved from {before} to {dug}");
    let expected = ((dug * lie::CELLS as f32 - 0.5).ceil() as i32 - w.lie_here().unwrap().nought) * (TILE / lie::CELLS);
    let surveyed = World::resume(&surveyed.save_exact()).expect("the collapse and later cuts are saved");
    let b = &surveyed.floor.beds;
    assert_eq!(b.top(x, y), Some(expected), "an earlier survey was trimmed by a later dig");
    assert_eq!(b.under(col), underside, "the part that fell from below stays out");
    assert_eq!(Ground::ALL.map(|of| b.books(of)), already_fell, "the cut did not duplicate or consume collapse debris");
    let surface_lift = bombed.asleep.wakes(id).expect("the surface can be woken");
    let width = surface_lift.floor.w as usize;
    bombed.sim.links.awakens(surface_lift);
    bombed.place_within(id, |land| land.lab_bomb((surface % width) as f32 + 0.5, (surface / width) as f32 + 0.5)).unwrap();
    bombed.phase = crate::Phase::Play;
    for _ in 0..60 {
        bombed.step(&crate::Input::default());
        if bombed.floor.beds.top(x, y) != Some(original) { break; }
    }
    let crater = bombed.links().awake.iter().find(|l| l.floor.place == id).unwrap().floor.bed(surface);
    let crater_top = (crate::lie::cell(crater) - bombed.lie_here().unwrap().nought) * (TILE / lie::CELLS);
    assert!(crater_top < original, "the offscreen bomb digs down through the surface, from {before} to {crater}");
    assert_eq!(bombed.floor.beds.top(x, y), Some(crater_top), "the blast edit reached the live roof below");
    assert!(bombed.sim.surface_cuts.is_empty());
    let restored = World::resume(&w.save_exact()).expect("the edited run is saved");
    assert_eq!(restored.asleep.floor(id).expect("the surface was saved").bed(surface), dug);
    let awake = w.asleep.wakes(id).expect("the edited surface can be woken");
    w.sim.links.awakens(awake);
    let underground = w.floor.place;
    let mut offscreen = w.clone();
    let frame = offscreen.frame_at(under).expect("the room has a roof");
    let roof = &mut offscreen.building.frames[frame];
    let bay = roof.bays.iter_mut().find(|b| b.tile == under).expect("the room has a bay over the test tile");
    bay.rots(0.);
    bay.bends = 2;
    roof.still = true;
    offscreen.building.falls.push(crate::building::Fall {
        thing: usize::MAX, x: x as f32 + 0.5, y: y as f32 + 0.5, at: offscreen.time,
        load: Load::Bay(under), loose: false,
    });
    // The survey can see the edit both from the player's floor and from a second offscreen floor.
    for depth in [0, 2] {
        let mut world = offscreen.clone();
        if depth == 2 {
            let mut observer = World::lab_on(Floor::generate(seed, depth, Options::default()));
            world.lie_found(&observer.floor);
            world.sim.links.awakens(observer.place_lifts());
        }
        assert!(world.walks_over(depth), "the player leaves the roof to fall");
        world.phase = crate::Phase::Play;
        world.step(&crate::Input::default());
        assert_eq!(world.depth, depth, "the player stays elsewhere");
        world.place_within(underground, |below| {
            assert!(below.building.fallen.contains(&under), "the roof gave way offscreen");
            assert_eq!(below.floor.beds.top(x, y), Some(expected), "the offscreen roof sees the surface cut with the player on floor {depth}");
        }).expect("the underground floor is awake");
    }
    for mut world in [w, restored] {
        world.ground_learnt(under, NearbyFloors::default());
        assert_eq!(world.floor.beds.top(x, y), Some(expected), "original top {original}, surface lowered {before} to {dug}");
        assert!(expected < original && world.floor.beds.sky(x, y));
    }
}
