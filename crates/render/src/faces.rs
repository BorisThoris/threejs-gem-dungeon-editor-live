//! What lies on the faces of walls and on ceilings (`gem_core::faces`), on its way to the card: a page of cells for every face that
//! has anything on it, in the ground's picture under what hangs in the air, and beside that a list of which page is whose. A page
//! has a column for every cell along a face and one more at each end, which is the next face's, so that the card goes from cell to cell without
//! asking whose the next is (a ceiling's has the same above and below); and for a wall a row for every cell of height, counted from the bottom of the world and round again after `TALL`, so nobody has
//! to know where the wall stands. A page stays where it is as long as its face has anything on it, and only pages that are not as they were are sent.
//! `quad` in level.wgsl reads both.

use crate::gpu::{FACES, GAS, Gpu};
use crate::level::MAP;
use crate::pools::{WIDE, growing};
use gem_core::World;
use gem_core::building::SIDES;
use gem_core::faces::{thick, OVER, SHADES};
use gem_core::map::Floor;
use gem_core::tuning::wet::CELLS;
use std::collections::{BTreeMap, BTreeSet};

const ALONG: usize = CELLS as usize;
/// A page with the cells of its neighbours.
pub(crate) const ACROSS: usize = ALONG + 2;
/// As many rows as the highest wall has: one that is higher begins again.
pub(crate) const TALL: usize = 16;
/// How many rows of the picture there are for all pages, how many pages stand side by side, and how many there are.
pub(crate) const ROWS: usize = 752;
pub(crate) const BESIDE: usize = WIDE / ACROSS;
const MOST: usize = BESIDE * (ROWS / TALL);
/// Seconds between two looks at what has changed.
const LOOK: f32 = 0.1;
/// Whose page: a tile, and which side of it.
type Face = (u32, u8);
/// What is on a face, row by row, each cell as `card` has it.
type Cells = [[[u8; 4]; ALONG]; TALL];
type Page = [[[u8; 4]; ACROSS]; TALL];

#[derive(Default)]
pub struct Faces { /// How damp the ground makes the walls of this floor, a row at a time: that does not change.
    rest: BTreeMap<Face, [u8; TALL]>, card: Vec<[u8; 4]>, index: Vec<[u8; 4]>, /// Where the page of a face is, and which places are free again.
    at: BTreeMap<Face, usize>, free: Vec<usize>,
    floor: Option<gem_core::places::Which>, opened: usize, rev: u32, wait: f32 }
/// What is to be sent: pieces of the pages (from where, how large), and rows of the list.
#[derive(Default, Debug)]
struct Sends { pages: Vec<((usize, usize), (usize, usize))>, list: Option<(usize, usize)> }

/// How damp every wall is that nobody has wetted.
fn rest(f: &Floor) -> BTreeMap<Face, [u8; TALL]> {
    let mut out = BTreeMap::new();
    if f.is_land() { return out; }
    for i in 0..f.tiles.len() {
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        if f.tiles[i].open() || f.wet_ground(x, y) <= 0. { continue; }
        for (s, d) in SIDES.iter().enumerate() {
            let (a, b) = (x + d.0, y + d.1);
            if a < 0 || b < 0 || a >= f.w || b >= f.h || !f.tiles[(b * f.w + a) as usize].open() { continue; }
            let ground = f.ground[(b * f.w + a) as usize];
            let mut page = [0; TALL];
            for v in 0..TALL as i32 {
                let row = (ground * CELLS as f32).floor() as i32 + v;
                page[row.rem_euclid(TALL as i32) as usize] = (f.face_rest(x, y, (row as f32 / CELLS as f32 - ground).max(0.)) * 255.) as u8;
            }
            if page != [0; TALL] { out.insert((i as u32, s as u8), page); }
        }
    }
    out
}

/// The open tile a face looks onto.
fn before(f: &Floor, (tile, side): Face) -> usize { if side as usize == OVER { return tile as usize; } let d = SIDES[side as usize]; (tile as i32 + d.1 * f.w + d.0) as usize }
/// The face that goes on where this one ends: west or north of it, or east or south. `up`: the ceiling's other two.
fn next(f: &Floor, (tile, side): Face, on: bool, up: bool) -> Option<Face> {
    let over = side as usize == OVER;
    let step = if over && up || !over && SIDES[side as usize].0 != 0 { f.w } else { 1 };
    let to = tile as i32 + if on { step } else { -step };
    if to < 0 || to as usize >= f.tiles.len() { return None; }
    let to = (to as u32, side);
    let there = |i: usize| f.tiles.get(i).is_some_and(|t| t.open());
    (there(to.0 as usize) == over && there(before(f, to))).then_some(to)
}
/// The place of a face in the list: which texel, and which half of it. A tile is open or it is not, so what is over it has the place of its first side.
fn place(f: &Floor, (tile, side): Face) -> Option<(usize, usize)> {
    let (x, y) = (tile as usize % f.w as usize, tile as usize / f.w as usize);
    let side = if side as usize == OVER { 0 } else { side as usize };
    (x < MAP && y < MAP).then_some((y * 2 * MAP + side / 2 * MAP + x, side % 2 * 2))
}

impl Faces {
    pub fn frame(&mut self, gpu: &Gpu, world: Option<&World>, dt: f32) {
        let Some(sends) = self.follow(world, dt) else { return };
        for ((x, y), size) in sends.pages { gpu.send_ground(x, FACES + y, bytemuck::cast_slice(&self.card[y * WIDE + x..]), WIDE, size); }
        if let Some((from, to)) = sends.list { gpu.send_ground(MAP, GAS + from, bytemuck::cast_slice(&self.index[from * 2 * MAP..]), 2 * MAP, (2 * MAP, to - from)); }
    }
    /// What the ground makes of a face, if that is still one.
    fn rests(&self, f: &Floor, of: Face) -> Cells {
        let mut out = [[[0; 4]; ALONG]; TALL];
        if !f.tiles[of.0 as usize].open() && let Some(r) = self.rest.get(&of) { for (row, k) in out.iter_mut().zip(r) { for c in row { c[1] = *k; } } }
        out
    }
    /// What there is on a face now, over what the ground makes of it.
    fn cells(&self, w: &World, of: Face) -> Cells {
        let mut out = self.rests(&w.floor, of);
        let row = |up: i16| (up as i32).rem_euclid(TALL as i32) as usize;
        for (s, l) in w.traces.faces.on(of.0, of.1) { let to = &mut out[row(s.up)][s.along as usize]; for k in 0..3 { to[k] = to[k].max(l[k] / SHADES * SHADES); } }
        for (s, g) in w.traces.faces.green_on(of.0, of.1) { out[row(s.up)][s.along as usize][3] = growing(g.0, thick(g.1) as f32 / 4.); }
        out
    }
    /// Brings the pages up to the world, and says what of them is not what it was.
    fn follow(&mut self, world: Option<&World>, dt: f32) -> Option<Sends> {
        self.wait -= dt;
        let (floor, rev, opened) = (world.map(|w| w.floor.which()), world.map_or(0, |w| w.traces.faces.rev), world.map_or(0, |w| w.floor.opened.len()));
        let fresh = floor != self.floor || self.card.is_empty();
        if !fresh && ((rev, opened) == (self.rev, self.opened) || self.wait > 0.) { return None; }
        let mut out = Sends::default();
        if fresh {
            *self = Faces { card: vec![[0; 4]; WIDE * ROWS], index: vec![[0; 4]; 2 * MAP * MAP], free: (0..MOST).rev().collect(), rest: world.map_or(Default::default(), |w| rest(&w.floor)), ..Default::default() };
            out.pages.push(((0, 0), (WIDE, ROWS)));
            out.list = Some((0, MAP));
        }
        let (whole, last) = (fresh || opened != self.opened, self.rev);
        (self.floor, self.rev, self.opened, self.wait) = (floor, rev, opened, LOOK);
        let Some(w) = world else { return Some(out) };
        let f = &w.floor;
        let about = |of: Face| [(false, false), (true, false), (false, true), (true, true)].into_iter().filter(move |k| !k.1 || of.1 as usize == OVER).filter_map(move |k| next(f, of, k.0, k.1));
        let faces = &w.traces.faces;
        // Those that have changed, and their neighbours, who have a column of them.
        let mut look: BTreeSet<Face> = BTreeSet::new();
        match faces.changed(last).filter(|_| !whole) {
            Some(changed) => look.extend(changed),
            None => { look.extend(faces.all().map(|(s, _)| (s.tile, s.side)).chain(faces.green().map(|(s, _)| (s.tile, s.side)))); look.extend(self.rest.keys().chain(self.at.keys())); }
        }
        for of in look.clone() { look.extend(about(of)); }
        let mut sent: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
        for of in look {
            let page = self.page(w, of);
            let empty = page.iter().flatten().all(|c| *c == [0; 4]);
            let Some((texel, half)) = place(f, of) else { continue };
            let listed = |out: &mut Sends| { let y = texel / (2 * MAP); out.list = Some(out.list.map_or((y, y + 1), |l| (l.0.min(y), l.1.max(y + 1)))); };
            let n = match (self.at.get(&of).copied(), empty) {
                (None, true) => continue,
                (Some(n), true) => { self.at.remove(&of); self.free.push(n); self.index[texel][half..half + 2].fill(0); listed(&mut out); continue; }
                (Some(n), false) => n,
                (None, false) => {
                    let Some(n) = self.free.pop() else { continue };
                    self.at.insert(of, n);
                    self.index[texel][half..half + 2].copy_from_slice(&(n as u16 + 1).to_le_bytes());
                    listed(&mut out);
                    n
                }
            };
            let (row, col) = (n / BESIDE, n % BESIDE);
            let mut unlike = false;
            for (v, cells) in page.iter().enumerate() { let to = &mut self.card[(row * TALL + v) * WIDE + col * ACROSS..][..ACROSS]; if to != cells { to.copy_from_slice(cells); unlike = true; } }
            if unlike { let k = sent.entry(row).or_insert((col, col + 1)); *k = (k.0.min(col), k.1.max(col + 1)); }
        }
        if !fresh { out.pages.extend(sent.into_iter().map(|(row, (a, b))| ((a * ACROSS, row * TALL), ((b - a) * ACROSS, TALL)))); }
        (!out.pages.is_empty() || out.list.is_some()).then_some(out)
    }
    /// A face as the card has it: its cells, those of its neighbours beside them, and past its ends the last there are.
    fn page(&self, w: &World, of: Face) -> Page {
        let f = &w.floor;
        let cells = |of: Face| self.cells(w, of);
        let own = cells(of);
        let (west, east) = (next(f, of, false, false).map(cells), next(f, of, true, false).map(cells));
        let mut out: Page = [[[0; 4]; ACROSS]; TALL];
        for v in 0..TALL {
            out[v][1..=ALONG].copy_from_slice(&own[v]);
            out[v][0] = west.map_or(own[v][0], |c| c[v][ALONG - 1]);
            out[v][ALONG + 1] = east.map_or(own[v][ALONG - 1], |c| c[v][0]);
        }
        if of.1 as usize == OVER {
            // It has as many rows as columns, one further down; those round it are the ones before and after.
            let (n, s) = (next(f, of, false, true).map(cells), next(f, of, true, true).map(cells));
            out[..ACROSS].rotate_right(1);
            (out[0], out[ACROSS - 1]) = (out[1], out[ALONG]);
            for k in 0..ALONG { if let Some(c) = n { out[0][k + 1] = c[ALONG - 1][k]; } if let Some(c) = s { out[ACROSS - 1][k + 1] = c[0][k]; } }
            return out;
        }
        let Some(i) = Some(before(f, of)).filter(|i| *i < f.tiles.len()) else { return out };
        let (low, high) = ((f.ground[i] * CELLS as f32).floor() as i32, (f.ceil[i] * CELLS as f32).ceil() as i32);
        let row = |v: i32| v.rem_euclid(TALL as i32) as usize;
        for v in high.max(low + 1)..low + TALL as i32 { out[row(v)] = out[row(if v - high < (low + TALL as i32 - high) / 2 { high.max(low + 1) - 1 } else { low })]; }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::Input;
    use gem_matter::Stuff;

    /// What the shader finds for a place on a wall, by the same way it goes.
    fn read(f: &Faces, x: i32, y: i32, side: usize, along: usize, up: i32) -> [u8; 4] {
        let e = f.index[y as usize * 2 * MAP + side / 2 * MAP + x as usize];
        let n = u16::from_le_bytes([e[side % 2 * 2], e[side % 2 * 2 + 1]]) as usize;
        if n == 0 { return [0; 4]; }
        let n = n - 1;
        f.card[(n / BESIDE * TALL + up.rem_euclid(TALL as i32) as usize) * WIDE + n % BESIDE * ACROSS + 1 + along]
    }
    #[test]
    fn every_cell_of_a_wall_is_found_where_the_shader_looks() {
        let mut w = World::lab_walls(5, gem_core::map::Biome::Stone, 1);
        w.lab_light(6.5, 9.5);
        for y in [3., 3.5] { w.lab_pour(Stuff::Water, 6.7, y); }
        for _ in 0..600 { w.player.lives = 9; w.step(&Input::default()); }
        let mut f = Faces::default();
        assert!(f.follow(Some(&w), 1.).is_some());
        assert!(f.follow(Some(&w), 1.).is_none(), "nothing has changed");
        let mut n = [0; 3];
        for (s, l) in w.traces.faces.all() {
            let (x, y) = (s.tile as i32 % w.floor.w, s.tile as i32 / w.floor.w);
            let got = read(&f, x, y, if s.side as usize == OVER { 0 } else { s.side as usize }, s.along as usize, s.up as i32 + (s.side as usize == OVER) as i32);
            for k in 0..3 { assert!(got[k] >= l[k] / SHADES * SHADES, "{s:?}"); n[k] += (l[k] > 0) as u32; }
        }
        assert!(n[0] > 20 && n[1] > 20, "{n:?}");
        // A damp wall that is broken through leaves no damp on what is over it then.
        let (mut f, i) = (World::new(3, gem_core::data::Delver::ALL[0]), &mut Faces::default());
        i.follow(Some(&f), 1.);
        let was = *i.rest.keys().find(|r| r.1 == 0).expect("a damp wall on that floor");
        let (x, y) = (was.0 as i32 % f.floor.w, was.0 as i32 / f.floor.w);
        assert!((0..TALL as i32).any(|v| read(i, x, y, 0, 0, v)[1] > 0));
        f.floor.tiles[was.0 as usize] = gem_core::map::Tile::Floor;
        f.floor.opened.push(was.0 as usize);
        i.follow(Some(&f), 1.);
        assert!((0..TALL as i32).all(|v| read(i, x, y, 0, 0, v) == [0; 4]));
        let s = include_str!("shaders/level.wgsl");
        for says in [format!("const FACES: i32 = {FACES};"), format!("const FACE_LIST: i32 = {GAS};"), format!("const PAGE: vec2i = vec2i({ACROSS}, {BESIDE});")] { assert!(s.contains(&says), "{says}"); }
    }
    /// Whatever has happened, what the card was sent bit by bit is what it would be sent at once; and a little costs little.
    #[test]
    fn what_was_sent_bit_by_bit_is_what_there_is() {
        let mut w = World::lab_walls(5, gem_core::map::Biome::Stone, 1);
        let (mut f, mut card) = (Faces::default(), vec![[0u8; 4]; WIDE * ROWS]);
        let mut most = 0;
        for k in 0..60 {
            if k == 2 { w.lab_light(6.5, 9.5); }
            if k == 5 { w.lab_pour(Stuff::Water, 6.7, 3.); }
            if k == 12 { w.lab_pour(Stuff::Ice, 6.7, 11.); }
            if k == 20 { w.lab_block_out([7.2, 9.5, 1.2]); }
            for _ in 0..60 { w.player.lives = 9; w.step(&Input::default()); }
            let Some(s) = f.follow(Some(&w), 1.) else { continue };
            for ((x, y), (a, b)) in &s.pages { for v in *y..y + b { card[v * WIDE + x..v * WIDE + x + a].copy_from_slice(&f.card[v * WIDE + x..v * WIDE + x + a]); } }
            if k > 0 { most = most.max(s.pages.iter().map(|p| p.1.0 * p.1.1).sum::<usize>()); }
            assert!(card == f.card);
            let mut g = Faces::default();
            g.follow(Some(&w), 1.);
            assert_eq!(f.at.keys().collect::<Vec<_>>(), g.at.keys().collect::<Vec<_>>(), "{k}");
            for (of, n) in &f.at { let m = g.at[of]; for v in 0..TALL { let row = |f: &Faces, n: usize| f.card[(n / BESIDE * TALL + v) * WIDE + n % BESIDE * ACROSS..][..ACROSS].to_vec(); assert_eq!(row(&f, *n), row(&g, m), "{k} {of:?}"); } }
        }
        println!("at most {most} texels at once, of {}", WIDE * ROWS);
        assert!(most > 0 && most < WIDE * TALL * 2);
    }
    /// A floor with thirty tiles of it alight, wet and frozen at once: how much is sent at each look. The times are only told.
    #[test]
    fn a_burning_floor_sends_little() {
        let mut w = World::new(3, gem_core::data::Delver::ALL[0]);
        let (fw, at) = (w.floor.w, |i: usize, fw: i32| ((i as i32 % fw) as f32 + 0.5, (i as i32 / fw) as f32 + 0.5));
        let beside: Vec<usize> = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i].open() && [1, fw as usize].iter().any(|d| !w.floor.tiles[i - d].open())).collect();
        let (mut f, mut most, mut looks, mut steps) = (Faces::default(), 0, vec![], vec![]);
        for t in 0..900 {
            if t % 15 == 0 { for k in 0..30 { let (x, y) = at(beside[(k * 37 + t / 300) % beside.len()], fw); match k % 3 { 0 if t % 120 == 0 => w.lab_pour(Stuff::Water, x, y), 1 if t % 240 == 0 => w.lab_pour(Stuff::Ice, x, y), _ => w.lab_light_only(x, y) } } }
            w.player.lives = 9;
            let was = std::time::Instant::now();
            w.step(&Input::default());
            steps.push(was.elapsed().as_secs_f32() * 1e3);
            let was = std::time::Instant::now();
            let s = f.follow(Some(&w), 1. / 60.);
            looks.push(was.elapsed().as_secs_f32() * 1e3);
            if t > 0 && let Some(s) = s { most = most.max(s.pages.iter().map(|p| p.1.0 * p.1.1).sum::<usize>()); }
        }
        let n = w.traces.faces.all().count();
        for t in [&mut looks, &mut steps] { t.sort_by(f32::total_cmp); }
        let mean = |t: &[f32]| t.iter().sum::<f32>() / t.len() as f32;
        println!("{n} cells on {} faces; a look costs {:.3} ms of a frame, {:.2} at most; a step of the rules {:.2}; at most {most} texels sent, of {}", f.at.len(), mean(&looks), looks[looks.len() - 2], mean(&steps), WIDE * ROWS);
        assert!(n > 1000 && most < WIDE * ROWS / 4);
    }
}
