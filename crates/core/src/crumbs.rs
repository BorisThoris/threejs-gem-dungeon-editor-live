//! What has come off the walls and lies along their feet. Nobody rolls for it: the edges of the stones above are worn round and
//! their corners knocked off (`pieces.rs`), a course or a cornice has come down (`form.rs`), earth sifts in between planks, and as
//! much as is missing there lies below. How much that is says how high it lies, and how steeply it rests says how far it reaches,
//! so in a corner lies what came off two walls. It is worked out as a floor begins, and costs no step after that.
//!
//! As long as nobody touches it, it is no more than a hand high and feet, sight and shots pass over it. Whatever throws it about
//! makes it real first: the share of that tile goes into the cells of `heaps.rs`, and from then on it is a heap like any other.

use crate::form::Form;
use crate::land::Soil;
use crate::map::{Floor, ThingKind, Tile, in_floor};
use crate::state::*;
use crate::tuning::drifts::*;
use crate::tuning::heaps::{HIGH, LEAST};
use crate::tuning::wet::{CELLS, DROP, POOLS_MAX};
use gem_matter::Stuff;
use gem_matter::bank::rests;
use std::collections::VecDeque;

/// Corners of cells in a tile, each way.
const SIDE: i32 = CELLS + 1;
/// Ground that differs by more breaks off, and nothing lies across it.
const LEDGE: f32 = 0.2;
/// So far from what has to stay clear, in tiles, it makes no difference.
const BARE: f32 = 1.5;
/// A height is kept in so many parts of a hand.
const PARTS: f32 = 255.;
/// The corners of the four sides of a tile, west, north, east, south: two by two, and which way that wall is.
const WAYS: [([(i32, i32); 2], (i32, i32)); 4] = [([(0, 0), (0, 1)], (-1, 0)), ([(0, 0), (1, 0)], (0, -1)), ([(1, 0), (1, 1)], (1, 0)), ([(0, 1), (1, 1)], (0, 1))];

/// What lies on one tile: of what, and how high at the corners of its cells.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Share { pub tile: u32, pub of: Stuff, high: [u8; (SIDE * SIDE) as usize] }
crate::pack::pack!(Share { tile, of, high });
impl Share {
    /// How high it lies at a corner of its cells, in tiles.
    pub fn at(&self, x: i32, y: i32) -> f32 { self.high[(y * SIDE + x) as usize] as f32 / PARTS * HAND }
    /// How much of it is in a cell, in full cells.
    fn cell(&self, x: i32, y: i32) -> f32 { [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|c| self.at(x + c.0, y + c.1)).sum::<f32>() / 4. / HIGH }
}
/// All of it that nobody has touched, in the order of the tiles.
#[derive(Clone, Default, Debug)]
pub struct Crumbs { pub lie: Vec<Share>, /// Goes up whenever some of it is touched, for whoever draws it.
    pub rev: u32 }
crate::pack::pack!(Crumbs { lie } anew { rev: 0 });
impl Crumbs {
    fn place(&self, tile: usize) -> Option<usize> { self.lie.binary_search_by_key(&(tile as u32), |s| s.tile).ok() }
    pub fn on(&self, tile: usize) -> Option<&Share> { self.place(tile).map(|k| &self.lie[k]) }
    pub(crate) fn sane(&self, n: usize) -> bool { self.lie.iter().all(|s| (s.tile as usize) < n && rests(s.of).is_some()) && self.lie.windows(2).all(|l| l[0].tile < l[1].tile) }
}

/// What becomes of a stuff that comes down in crumbs. None: that does not lie in heaps.
pub fn crumbles(s: Stuff) -> Option<Stuff> { if rests(s).is_some() { Some(s) } else { gem_matter::bank::brittle(s).then_some(Stuff::Gravel) } }

/// How high so much lies against a wall, all along it: a wedge.
fn wedge(area: f32, steep: f32) -> f32 { (2. * steep * area).sqrt() }
/// And in one place: half a cone.
fn cone(much: f32, steep: f32) -> f32 { (6. * much * steep * steep / std::f32::consts::PI).cbrt() }

/// Heights at the corners of all cells.
struct Lies { w: i32, h: Vec<f32>, steep: f32, todo: VecDeque<(i32, i32)> }
impl Lies {
    fn new(w: i32, h: i32, steep: f32) -> Lies { Lies { w: w * CELLS + 1, h: vec![0.; ((w * CELLS + 1) * (h * CELLS + 1)) as usize], steep, todo: VecDeque::new() } }
    fn at(&self, (x, y): (i32, i32)) -> f32 { self.h[(y * self.w + x) as usize] }
    fn put(&mut self, at: (i32, i32), h: f32) { let i = (at.1 * self.w + at.0) as usize; if h > self.h[i] + 1e-4 { self.h[i] = h; self.todo.push_back(at); } }
    /// What is higher than it can rest beside the next runs out over that, wherever `open` says there is floor between.
    fn settle(&mut self, open: impl Fn(i32, i32) -> bool) {
        // The highest first: they reach furthest, and hardly any corner is come to twice.
        let mut first: Vec<_> = self.todo.drain(..).collect();
        first.sort_by(|a, b| self.at(*b).total_cmp(&self.at(*a)).then(a.cmp(b)));
        self.todo.extend(first);
        while let Some((x, y)) = self.todo.pop_front() {
            let h = self.at((x, y));
            for (a, b) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                if !open(x + a, y + b) { continue; }
                for (c, d) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let to = (x + a + c, y + b + d);
                    let far = ((to.0 - x) as f32).hypot((to.1 - y) as f32) / CELLS as f32;
                    if far > 0. { self.put(to, h - far * self.steep); }
                }
            }
        }
    }
}

impl Crumbs {
    /// All that lies on a floor as it begins.
    pub fn of(f: &Floor) -> Crumbs {
        let form = Form::of(f);
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let solid = |x: i32, y: i32| x < 0 || y < 0 || x >= f.w || y >= f.h || !f.tiles[id(x, y)].open();
        // Doorways, steps, water and whatever has to be seen in the floor stay clear.
        let mut clear: Vec<bool> = (0..f.tiles.len()).map(|i| f.tiles[i] != Tile::Floor || f.door_at[i] >= 0 || f.steps_in(i).is_some() || f.slopes(i) && !f.is_land() || f.ground[i] >= f.ceil[i]).collect();
        for t in &f.things { if in_floor(t.kind) || matches!(t.kind, ThingKind::Slab | ThingKind::Snare | ThingKind::Plate | ThingKind::Scale | ThingKind::Stairs | ThingKind::Boards | ThingKind::Sluice) { clear[f.idx(t.x, t.y)] = true; } }
        let open = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w * CELLS && y < f.h * CELLS && !clear[id(x / CELLS, y / CELLS)];
        let steep = rests(Stuff::Gravel).expect("it lies in heaps") * DRAWN;
        let (mut lies, mut keep) = (Lies::new(f.w, f.h, steep), Lies::new(f.w, f.h, 1.));
        let mut shed = std::collections::BTreeMap::new();
        let mut of = vec![Stuff::Gravel; f.tiles.len()];

        for y in 0..f.h { for x in 0..f.w {
            if clear[id(x, y)] { continue; }
            let mut most = 0.;
            for (k, (ends, (dx, dy))) in WAYS.into_iter().enumerate() {
                let (a, b) = (x + dx, y + dy);
                // The corners of the cells along this side.
                let along = |s: i32| ((x + ends[0].0) * CELLS + (ends[1].0 - ends[0].0) * s, (y + ends[0].1) * CELLS + (ends[1].1 - ends[0].1) * s);
                if !solid(a, b) || f.is_land() && f.soil[id(a, b)] != Soil::Built {
                    if !solid(a, b) && (clear[id(a, b)] || f.slopes(id(a, b)) != f.slopes(id(x, y)) || !f.slopes(id(x, y)) && (f.ground[id(a, b)] - f.ground[id(x, y)]).abs() > LEDGE) { for s in 0..=CELLS { keep.put(along(s), BARE); } }
                    continue;
                }
                // Houses in the open are not built of pieces yet: there it goes by their years.
                let known = if f.is_land() { Some((Stuff::Gravel, YARD)) } else { shed.entry((a, b)).or_insert_with(|| f.shed(a, b))[k] };
                let Some((stuff, mut much)) = known else { continue };
                // A course or a cornice that is out: as high as the hole is where it is highest, and as deep.
                if let Some(b) = form.bite(x, y, k).filter(|b| !b.torn) {
                    let high = ends.map(|(p, q)| { let z = |tag: u32| form.more(x + p, y + q).iter().find(|m| m.tag == tag).map(|m| m.z); z(b.tag).map_or(0., |from| z(b.tag + 1).unwrap_or(form.knots(x + p, y + q)[2]) - from) }).into_iter().fold(0., f32::max);
                    much += high * b.back.max(0.);
                }
                if much > most { (most, of[id(x, y)]) = (much, stuff); }
                for s in 0..=CELLS {
                    // Off two walls at once.
                    let turns = s == 0 && solid(x - dy.abs(), y - dx.abs()) || s == CELLS && solid(x + dy.abs(), y + dx.abs());
                    lies.put(along(s), wedge(if turns { much * 2. } else { much }, steep).min(HAND));
                }
            }
            for (p, q) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                if let Some(n) = form.nick(p, q) { let wide = n.wide(); lies.put((p * CELLS, q * CELLS), cone(wide * wide / 2. * (n.to - n.from), steep).min(HAND)); }
            }
        } }
        for l in [&mut lies, &mut keep] { l.settle(open); }

        let mut all = Crumbs::default();
        for y in 0..f.h { for x in 0..f.w {
            if clear[id(x, y)] { continue; }
            // No higher than it can be, so near to where there has to be none.
            let high = std::array::from_fn(|k| { let c = (x * CELLS + k as i32 % SIDE, y * CELLS + k as i32 / SIDE); (lies.at(c).min((BARE - keep.at(c)) * steep).max(0.) / HAND * PARTS).round() as u8 });
            if high.iter().all(|h| *h as f32 / PARTS * HAND < LEAST) { continue; }
            all.lie.push(Share { tile: id(x, y) as u32, of: if f.is_land() && f.slopes(id(x, y)) { Stuff::Earth } else { of[id(x, y)] }, high });
        } }
        all
    }
}

impl World {
    /// What came off the walls lies there as a floor begins. A room set up by hand is swept.
    pub(crate) fn crumbs_lie(&mut self) {
        let rev = self.floor.crumbs.rev + 1;
        self.floor.crumbs = if self.floor.is_land() || !self.floor.plan.tiles.is_empty() { Crumbs::of(&self.floor) } else { Default::default() };
        self.floor.crumbs.rev = rev;
    }
    /// The share of a tile is real from now on, if there is room for it among the cells.
    fn crumbs_real(&mut self, tile: usize) {
        let Some(k) = self.floor.crumbs.place(tile) else { return };
        if self.pools.cells.len() + (CELLS * CELLS) as usize > POOLS_MAX / 2 { return; }
        let s = self.floor.crumbs.lie.remove(k);
        self.floor.crumbs.rev += 1;
        let (tx, ty) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        for y in 0..CELLS { for x in 0..CELLS {
            let much = s.cell(x, y);
            if much >= LEAST { self.pour(s.of, tx as f32 + (x as f32 + 0.5) / CELLS as f32, ty as f32 + (y as f32 + 0.5) / CELLS as f32, much); }
        } }
    }
    /// Something goes through what lies loose within `r`: up to `share` of it flies, outwards or the way it was kicked, and comes
    /// down as what it was. It may be crumbs that nobody had touched, or any heap.
    pub(crate) fn heaps_flung(&mut self, x: f32, y: f32, r: f32, share: f32, speed: f32, kicked: Option<f32>) {
        let n = (r * CELLS as f32).ceil() as i32;
        let reach: Vec<(f32, f32, f32)> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (i, j))).filter_map(|(i, j)| {
            let (px, py) = (x + i as f32 / CELLS as f32, y + j as f32 / CELLS as f32);
            let far = (px - x).hypot(py - y) / r;
            (far < 1. && self.floor.tile(px, py) == Tile::Floor).then_some((px, py, share * (1. - far * far * 0.6)))
        }).collect();
        // What so little would come to nobody sees, and it stays as it is.
        let lies = |w: &World, px: f32, py: f32| {
            let c = |v: f32| ((v - v.floor()) * CELLS as f32) as i32;
            w.floor.crumbs.on(w.floor.idx(px, py)).map_or(0., |s| s.cell(c(px), c(py))) + w.heaped(px, py) / HIGH
        };
        if reach.iter().map(|p| lies(self, p.0, p.1) * p.2).sum::<f32>() < DROP { return; }
        // Not through a wall.
        let reach: Vec<(f32, f32, f32)> = reach.into_iter().filter(|p| lies(self, p.0, p.1) > 0. && crate::nav::clear(&self.floor, x, y, p.0, p.1, false)).collect();
        for p in &reach { self.crumbs_real(self.floor.idx(p.0, p.1)); }
        let goes: Vec<(u32, Stuff, f32)> = reach.iter().filter_map(|p| {
            let at = self.pools.cell(p.0, p.1);
            self.pools.place(at).map(|i| self.pools.cells[i]).filter(|c| rests(c.stuff).is_some()).map(|c| (at, c.stuff, c.deep * p.2))
        }).collect();
        // A grain is a drop of it. All that flies is of the cells, and all of it comes down into them.
        for of in [Stuff::Gravel, Stuff::Earth, Stuff::Sand, Stuff::Clay] {
            let own: Vec<_> = goes.iter().filter(|g| g.1 == of).collect();
            let all: f32 = own.iter().map(|g| g.2).sum();
            let flies = ((all / DROP) as usize).min(FLUNG);
            if flies == 0 { continue; }
            let part = flies as f32 * DROP / all;
            for g in &own { self.pools.lift(g.0, g.2 * part); self.pools.wake(g.0); }
            let rgb = of.row().flow.map_or([90, 80, 70], |f| f.rgb);
            for k in 0..flies {
                let at = own[k * own.len() / flies].0;
                let ((px, py), a, b) = (self.pools.spot(at), crate::wet::whim(at + k as u32), crate::wet::whim(at + k as u32 + 977));
                let way = kicked.map_or_else(|| (py - y).atan2(px - x), |k| k) + (a - 0.5) * 1.2;
                let v = speed * (0.4 + 0.6 * b);
                let g = self.floor.ground_at(px, py);
                self.free(crate::ether::Grain::dust(px, py, g + 0.05, (way.cos() * v, way.sin() * v, 1. + v * 0.5 * a), of, rgb));
            }
        }
    }
}
