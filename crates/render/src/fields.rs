//! Open ground on the page of `pages`: a texel to a lump, as `sod` in core tells it, with the colour of what it is and the way it leans.
//! The whole country has its place there from the first picture on; what is there is filled in some tiles at a time, the nearest first,
//! and again where something has been eaten, trodden, burnt or has grown. `fs_land` in land.wgsl reads it by nothing but the place.

use crate::pages::{N, Part, WIDE};
use crate::palette;
use std::collections::HashMap;
use gem_core::green::{Sort, Tuft};
use gem_core::land::Soil;
use gem_core::map::Floor;
use gem_core::sod::{Is, LUMPS, Lump};

/// Tiles that are looked at and sent together, each way.
const PATCH: i32 = 4;
/// How often anybody looks whether something else grows there, in seconds.
const EVERY: f32 = 0.2;
/// How steep a lump looks that is so many quarters of a grain higher than the next.
const STEEP: f32 = 0.085;

/// What is added to how far a row of a face lies from its lump, so that it is never less than nought. land.wgsl has the same.
pub(crate) const OFF: i32 = 1024;

/// As much of what grows on a tile as its ground shows.
#[derive(Clone, Copy, PartialEq, Default)]
struct From { sort: Sort, worn: u8, bare: u16, black: u16, damp: u8 }
impl From { fn of(t: &Tuft) -> From { From { sort: t.sort, worn: (t.worn * 5.).round() as u8, bare: t.bare, black: t.black, damp: (t.damp * 15.) as u8 } } }

#[derive(Default)]
pub struct Fields { tufts: Vec<Tuft>, was: Vec<From>, rev: u32, since: f32, todo: Vec<(i32, i32)>, /// Single tiles that are not as they were. They go first, for somebody has just been there.
    anew: Vec<(i32, i32)>, wide: i32, high: i32, /// Where each face has its place, and which still has to be looked at.
    faces: HashMap<Face, (usize, usize)>, blank: Vec<Face>, /// Free strips one lump tile wide, beside the land and wherever it is sea: from where, and from which row to which. Then the
    /// rows below all that was built.
    lanes: Vec<(usize, usize, usize)>, shelf: (usize, usize, usize) }
/// A face of rock or earth, or the underside of some: whose, which way it looks (`Floor::sod_face`), from which lump up and how many, and its soil.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Face { pub at: (i32, i32), pub side: usize, pub low: i32, pub high: i32, pub soil: Soil }

/// Colours as the page has them.
pub(crate) type Rgb = [f32; 3];
fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) }
fn step(k: f32) -> f32 { (k.clamp(0., 1.) * 4.).round() / 4. }
/// What a lump of the ground, or a blade on it, looks like: by what it is, how wet, 0 to 1, and how light of its kind, 0 to 1.
pub(crate) fn hue(is: Is, damp: f32, tone: f32) -> Rgb {
    static TINTS: std::sync::OnceLock<palette::Tints> = std::sync::OnceLock::new();
    let t = TINTS.get_or_init(palette::stuff);
    let of = |k: usize| [t[k][0], t[k][1], t[k][2]];
    let pair = |k: usize| mix(of(k), of(k + 1), tone);
    let wet = |c: Rgb, by: f32| c.map(|v| v * (1. - by * damp));
    match is {
        // Lush where it is damp, and yellower where it is dry.
        Is::Grass => {
            let (lush, dry) = (step((damp - 0.42) * 2.2), step((0.36 - damp) * 2.4));
            mix(mix(pair(palette::MEADOW), pair(palette::LUSH), lush), pair(palette::DRY), dry)
        }
        Is::Fern => pair(palette::WOOD),
        Is::Rush => pair(palette::MARSH),
        Is::Litter => wet(pair(palette::LITTER), 0.4),
        Is::Sand => wet(pair(palette::SAND), 0.55),
        Is::Stone => wet(pair(palette::ROCK), 0.4),
        Is::Earth => wet(pair(palette::PATH), 0.6),
        Is::Black => mix([0.012, 0.010, 0.010], [0.045, 0.040, 0.038], tone),
    }
}
pub(crate) fn byte(v: f32) -> u8 { let v = v.clamp(0., 1.); ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }) * 255.).round() as u8 }

impl Fields {
    /// How many rows of texels a floor takes, or none if that is no open country or has no room.
    pub fn takes(f: &Floor) -> usize { if f.is_land() && !f.soil.is_empty() && f.w * LUMPS <= WIDE as i32 { (f.h * LUMPS) as usize } else { 0 } }
    /// Another floor: all of it is to be looked at.
    pub fn begin(&mut self, f: &Floor) {
        (self.wide, self.high) = (f.w, f.h);
        (self.faces, self.blank, self.lanes, self.shelf, self.anew) = Default::default();
        let (l, high) = (LUMPS as usize, (f.h * LUMPS) as usize);
        self.lanes.extend(((f.w * LUMPS) as usize..WIDE + 1 - l).step_by(l).map(|u| (u, 0, high)));
        // Nobody sees the bed of the open sea, so what would be its place is free.
        for x in 0..f.w {
            let mut from = None;
            for y in 0..=f.h {
                let sea = y < f.h && bare(f, x, y);
                if sea { from = from.or(Some(y)); } else if let Some(a) = from.take() { self.lanes.push((x as usize * l, a as usize * l, y as usize * l)); }
            }
        }
        self.todo = (0..f.h.div_euclid(PATCH) + 1).flat_map(|b| (0..f.w.div_euclid(PATCH) + 1).map(move |a| (a, b))).filter(|p| p.0 * PATCH < f.w && p.1 * PATCH < f.h).collect();
    }
    /// Where a face lies on the page, for `ends` of its slab: in which strip, and how far its rows are from the lumps they stand for, and one more
    /// than nought. Nought if there is no room for it. `below`: the first row of texels that is free under everything that was built.
    pub fn face(&mut self, face: Face, below: usize) -> [u8; 4] {
        let l = LUMPS as usize;
        let at = match self.faces.get(&face) {
            Some(at) => *at,
            None => {
                let high = face.high as usize;
                let at = match self.lanes.iter_mut().find(|n| n.1 + high <= n.2) {
                    Some(n) => { let at = (n.0, n.1); n.1 += high; at }
                    None => {
                        if self.shelf.0 < below { self.shelf = (below, 0, 0); }
                        let (mut row, mut along, mut tall) = self.shelf;
                        if along + l > WIDE { (row, along, tall) = (row + tall, 0, 0); }
                        if row + high > crate::pages::MOST * N { return [0; 4]; }
                        tall = tall.max(high);
                        self.shelf = (row, along + l, tall);
                        (along, row)
                    }
                };
                self.faces.insert(face, at);
                self.blank.push(face);
                at
            }
        };
        let off = (at.1 as i32 - face.low + OFF) as u32;
        [(at.0 / l) as u8, (off & 255) as u8, (off >> 8) as u8, 255]
    }
    /// From which row on there are faces below everything that was built.
    pub fn first(&self) -> Option<usize> { (self.shelf.0 > 0).then(|| self.faces.values().map(|a| a.1).filter(|v| *v >= (self.high * LUMPS) as usize).min()).flatten() }
    /// How far down the page faces go.
    pub fn deep(&self) -> usize { if self.shelf.0 == 0 { 0 } else { self.shelf.0 + self.shelf.2 } }
    /// The ground has changed somewhere: what was dug out or fell in is looked at again.
    pub fn moved(&mut self, x: i32, y: i32) { for b in -1..=1 { for a in -1..=1 { self.again(x + a, y + b); } } }
    fn again(&mut self, x: i32, y: i32) {
        if x < 0 || y < 0 || x >= self.wide || y >= self.high { return; }
        // What is still to be laid with all of its patch is laid as it is then.
        if !self.anew.contains(&(x, y)) && !self.todo.contains(&(x / PATCH, y / PATCH)) { self.anew.push((x, y)); }
    }
    /// What grows there now.
    pub fn grows(&mut self, tufts: &[Tuft], rev: u32, dt: f32) {
        self.since += dt;
        if rev == self.rev && tufts.len() == self.tufts.len() || self.since < EVERY && tufts.len() == self.tufts.len() { return; }
        (self.rev, self.since) = (rev, 0.);
        self.tufts.clear();
        self.tufts.extend_from_slice(tufts);
        let same = self.was.len() == tufts.len();
        self.was.resize(tufts.len(), From::default());
        for (i, t) in tufts.iter().enumerate() {
            let now = From::of(t);
            if std::mem::replace(&mut self.was[i], now) != now && same && self.wide > 0 { self.moved(i as i32 % self.wide, i as i32 / self.wide); }
        }
    }
    pub fn done(&self) -> bool { self.todo.is_empty() && self.anew.is_empty() && self.blank.is_empty() }
    /// The nearest that is still to be looked at, and what that counts for. The part of the page is to be sent.
    pub fn fill(&mut self, f: &Floor, eye: [f32; 2], sides: &mut [Vec<[u8; 4]>; 2]) -> Option<(Part, usize)> {
        let far = |p: &(i32, i32)| ((p.0 as f32 + 0.5) * PATCH as f32 - eye[0]).hypot((p.1 as f32 + 0.5) * PATCH as f32 - eye[1]);
        if let Some(k) = (0..self.anew.len()).min_by(|a, b| { let off = |p: (i32, i32)| (p.0 as f32 + 0.5 - eye[0]).hypot(p.1 as f32 + 0.5 - eye[1]); off(self.anew[*a]).total_cmp(&off(self.anew[*b])) }) {
            let (x, y) = self.anew.swap_remove(k);
            self.tile(f, x, y, sides);
            let l = LUMPS as usize;
            return Some((Part { at: (x as usize * l, y as usize * l), size: (l, l) }, 1));
        }
        // Faces take turns with the ground, so that what one stands before is not the last.
        let near = |c: &Face| (c.at.0 as f32 - eye[0]).hypot(c.at.1 as f32 - eye[1]);
        let own = (0..self.blank.len()).min_by(|a, b| near(&self.blank[*a]).total_cmp(&near(&self.blank[*b])));
        if let Some(k) = own.filter(|k| self.todo.iter().all(|t| far(t) + PATCH as f32 > near(&self.blank[*k]))) {
            let c = self.blank.swap_remove(k);
            let at = self.faces[&c];
            self.cut(f, c, at, sides);
            return Some((Part { at, size: (LUMPS as usize, c.high as usize) }, (1 + c.high as usize / N)));
        }
        let k = (0..self.todo.len()).min_by(|a, b| far(&self.todo[*a]).total_cmp(&far(&self.todo[*b])))?;
        let (a, b) = self.todo.swap_remove(k);
        let (x0, y0, x1, y1) = (a * PATCH, b * PATCH, (a * PATCH + PATCH).min(f.w), (b * PATCH + PATCH).min(f.h));
        for y in y0..y1 { for x in x0..x1 { self.tile(f, x, y, sides); } }
        let (l, w) = (LUMPS as usize, LUMPS);
        Some((Part { at: (x0 as usize * l, y0 as usize * l), size: (((x1 - x0) * w) as usize, ((y1 - y0) * w) as usize) }, ((x1 - x0) * (y1 - y0)) as usize))
    }
    fn tile(&self, f: &Floor, x: i32, y: i32, sides: &mut [Vec<[u8; 4]>; 2]) {
        if bare(f, x, y) { return; }
        let all = f.sod(x, y, 1, &self.tufts);
        if all.is_empty() { return; }
        let wide = LUMPS + 2;
        for j in 0..LUMPS { for i in 0..LUMPS {
            let at = |i: i32, j: i32| all[((j + 1) * wide + i + 1) as usize];
            put(sides, ((x * LUMPS + i) as usize, (y * LUMPS + j) as usize), at(i, j), [at(i - 1, j), at(i + 1, j)], [at(i, j - 1), at(i, j + 1)]);
        } }
    }
    fn cut(&self, f: &Floor, c: Face, to: (usize, usize), sides: &mut [Vec<[u8; 4]>; 2]) {
        let all = f.sod_face(c.at.0, c.at.1, c.side, c.low, c.high, c.soil);
        for j in 0..c.high { for i in 0..LUMPS {
            let at = |i: i32, j: i32| all[(j.clamp(0, c.high - 1) * LUMPS + i.clamp(0, LUMPS - 1)) as usize];
            put(sides, (to.0 + i as usize, to.1 + j as usize), at(i, j), [at(i - 1, j), at(i + 1, j)], [at(i, j - 1), at(i, j + 1)]);
        } }
    }
}
/// Whether there is only the open sea.
fn bare(f: &Floor, x: i32, y: i32) -> bool { f.tiles[(y * f.w + x) as usize] == gem_core::map::Tile::Void }
/// One lump on the page, between those before and after it each way: it leans away from whatever is higher beside it.
fn put(sides: &mut [Vec<[u8; 4]>; 2], (u, v): (usize, usize), l: Lump, across: [Lump; 2], along: [Lump; 2]) {
    let lean = |[a, b]: [Lump; 2]| ((((a.high - b.high) as f32 * STEEP).clamp(-0.8, 0.8) * 16.).round() * 8. + 128.).clamp(0., 255.) as u8;
    let c = hue(l.is, l.damp as f32 / 15., l.tone as f32 / 7.);
    let k = v * WIDE + u;
    sides[0][k] = [byte(c[0]), byte(c[1]), byte(c[2]), 255];
    // What lives says how light it is: when it is cold it goes the way of all straw. See `faded`.
    sides[1][k] = [lean(across), lean(along), (l.high as i32 + 64).clamp(0, 255) as u8, if l.is.green() { 64 + l.tone * 27 } else { 0 }];
}
/// How many rows of cells of the page that is, with one free between them and whatever comes after.
pub(crate) fn rows(texels: usize) -> usize { if texels == 0 { 0 } else { texels.div_ceil(N) + 1 } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::Pages;

    /// All of the land has its place, the yard's flags have theirs beside it, and what has been trodden is seen to be.
    #[test]
    fn the_land_is_on_the_page_and_follows_what_grows() {
        let w = gem_core::World::lab_land(7);
        let mut p = Pages::default();
        let mut tufts = w.green.tufts.clone();
        p.fields.grows(&tufts, 1, 1.);
        p.follow(&w.floor, true);
        let from = std::time::Instant::now();
        let (mut n, mut longest) = (0, 0.);
        loop { let one = std::time::Instant::now(); let done = p.fill(&w.floor, [56., 53.5], 64); n += 1; longest = one.elapsed().as_secs_f32().max(longest); if done { break; } }
        println!("{n} pictures, {:.0} ms in all, the longest {:.1} ms, {} rows", from.elapsed().as_secs_f32() * 1000., longest * 1000., p.rows());
        assert!(p.rows() <= crate::pages::MOST && p.at(false, 56, 53).is_some(), "the yard is paved");
        let bare = |p: &Pages, x: i32, y: i32| (0..LUMPS * LUMPS).filter(|k| p.sides[1][(y * LUMPS + k / LUMPS) as usize * WIDE + (x * LUMPS + k % LUMPS) as usize][3] == 0).count();
        let i = (0..tufts.len()).find(|i| tufts[*i].sort == Sort::Grass && w.floor.soil[*i] == gem_core::land::Soil::Meadow && tufts[*i].worn == 0.).unwrap();
        let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
        let was = bare(&p, x, y);
        // Feet have been everywhere on it, and wherever they were no blade is left.
        (tufts[i].worn, tufts[i].bare) = (0.85, u16::MAX);
        p.fields.grows(&tufts, 2, 1.);
        p.fill(&w.floor, [x as f32, y as f32], usize::MAX);
        assert!(bare(&p, x, y) > was + 40, "{was} then {}", bare(&p, x, y));
    }
    /// However craggy a land is, every face of its rock has room, and nothing that was built lies on the same place.
    #[test]
    fn every_face_of_rock_has_its_place() {
        {
            let w = gem_core::World::lab_land(7);
            let mut l = crate::level::Level::default();
            l.build(&w.floor);
            let faces = |s: &&crate::level::Slab| s.program() == crate::level::Program::Land && s.meta[3] != 240 && matches!(s.meta[0] & 15, 2..=5) && s.size[1] >= 0.35;
            let (all, none) = (l.slabs.iter().filter(faces).count(), l.slabs.iter().filter(faces).filter(|s| s.ends[3] == 0).count());
            let room: usize = l.pages.fields.lanes.iter().map(|n| n.2 - n.1).sum();
            println!("{all} faces, {none} without a place, room for {room} rows of lumps more, {} rows of {}", l.pages.rows(), crate::pages::MOST);
            // Whoever digs makes more of them.
            assert!(room > 4_000);
            let at: Vec<_> = l.pages.fields.faces.iter().map(|(f, a)| (a.0, a.1, a.1 + f.high as usize)).collect();
            for (k, a) in at.iter().enumerate() { assert!(at[..k].iter().all(|b| a.0 != b.0 || a.2 <= b.1 || b.2 <= a.1), "two faces on one place"); }
            assert!(all > 300 && none == 0 && l.pages.rows() <= crate::pages::MOST);
        }
    }
}
