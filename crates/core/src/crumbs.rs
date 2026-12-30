//! What has come off the walls and lies along their feet. Nobody rolls for it: the edges of the stones above are worn round and
//! their corners knocked off, whole blocks are out (`pieces.rs`), earth sifts in between planks, and as much as is missing there
//! lies below. How much that is says how high it lies, and how steeply it rests says how far it reaches,
//! so in a corner lies what came off two walls. It is worked out as a floor begins, and costs no step after that.
//!
//! As long as nobody touches it, it is no more than a hand high and feet, sight and shots pass over it. Whatever throws it about
//! makes it real first: the share of that tile goes into the cells of `heaps.rs`, and from then on it is a heap like any other.
//! The chips and splinters on it are grains of the wall's own face, and are among the loose ones of `ether.rs` from then on:
//! whoever comes by takes them up, and what nobody takes settles into the heap after a while.
//! Whoever draws it asks `Share::cells` and `Share::bits`, which are what it is made real from, so nobody sees it happen.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::Soil;
use crate::map::{Floor, ThingKind, Tile, in_floor};
use crate::state::*;
use crate::tuning::drifts::*;
use crate::tuning::heaps::{HEAPS_MAX, HIGH, LEAST};
use crate::tuning::ether::GRAINS_MAX;
use crate::tuning::wet::{CELLS, DROP};
use crate::heft::whole;
use gem_matter::{Figure, Stuff};
use crate::ether::{Grain, Mind};
use crate::wet::Cell;
use gem_matter::bank::{rests, stands_up};
use gem_matter::{GRAIN, lay};
use gem_matter::slow::{self, breath};
use std::collections::VecDeque;

/// Corners of cells in a tile, each way.
const SIDE: i32 = CELLS + 1;
/// Ground that differs by more breaks off, and nothing lies across it.
const LEDGE: f32 = 0.2;
/// So far from what has to stay clear, in tiles, it makes no difference.
const BARE: f32 = 1.5;
/// A height is kept in so many parts of a hand: a tenth of a grain each, and a save stays small.
const PARTS: f32 = 63.;
/// The corners of the four sides of a tile, west, north, east, south: two by two, and which way that wall is.
const WAYS: [([(i32, i32); 2], (i32, i32)); 4] = [([(0, 0), (0, 1)], (-1, 0)), ([(0, 0), (1, 0)], (0, -1)), ([(1, 0), (1, 1)], (1, 0)), ([(0, 1), (1, 1)], (0, 1))];

/// For `Share::side`: off none of them.
const NONE: u8 = 4;
/// How much of a full cell one grain is.
pub(crate) const BIT: f32 = GRAIN * GRAIN * GRAIN * (CELLS * CELLS) as f32 / HIGH;

/// What lies on one tile: of what, off which side most of it came, and how high at the corners of its cells.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Share { pub tile: u32, pub of: Stuff, side: u8, high: [u8; (SIDE * SIDE) as usize] }
crate::pack::pack!(Share { tile, of, side, high });
impl Share {
    /// How high it lies at a corner of its cells, in tiles.
    pub fn at(&self, x: i32, y: i32) -> f32 { self.high[(y * SIDE + x) as usize] as f32 / PARTS * HAND }
    /// How much of it is in a cell, in full cells, and the chips on it counted in.
    fn cell(&self, x: i32, y: i32) -> f32 { [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|c| self.at(x + c.0, y + c.1)).sum::<f32>() / 4. / HIGH }
    /// The cells it is, as they are among the others once it is real.
    pub fn cells(&self, f: &Floor) -> Vec<Cell> { self.without(f, &self.bits(f)) }
    /// Those, and the bits on them, for whoever wants both.
    pub fn both(&self, f: &Floor) -> (Vec<Cell>, Vec<Grain>) { let bits = self.bits(f); (self.without(f, &bits), bits) }
    fn without(&self, f: &Floor, bits: &[Grain]) -> Vec<Cell> {
        let (tx, ty) = (self.tile as i32 % f.w, self.tile as i32 / f.w);
        let mut much: [f32; (CELLS * CELLS) as usize] = std::array::from_fn(|k| self.cell(k as i32 % CELLS, k as i32 / CELLS));
        for g in bits { let k = |v: f32| ((v - v.floor()) * CELLS as f32) as usize; much[k(g.y) * CELLS as usize + k(g.x)] -= BIT; }
        let warm = self.of.row().warmth.comes;
        much.iter().map(|m| crate::sands::whole(*m)).enumerate().filter(|(_, m)| *m >= LEAST).map(|(k, deep)| {
            let (x, y) = (tx * CELLS + k as i32 % CELLS, ty * CELLS + k as i32 / CELLS);
            Cell { at: (y * f.w * CELLS + x) as u32, stuff: self.of, deep, warm, under: None, wet: 0., on: 0. }
        }).collect()
    }
    /// The larger bits on it: chips of stone, brick and bone, and splinters, each out of a place in the face of the wall above.
    pub fn bits(&self, f: &Floor) -> Vec<Grain> {
        let Some((_, to)) = WAYS.get(self.side as usize) else { return vec![] };
        let (tx, ty) = ((self.tile as i32 % f.w) as f32, (self.tile as i32 / f.w) as f32);
        let out = (-to.0, -to.1);
        let all: f32 = (0..CELLS * CELLS).map(|k| self.cell(k % CELLS, k / CELLS)).sum();
        let mut bits = vec![];
        for n in 0..((all / CHIP).ceil() as u32).smaller(CHIPS) {
            let dice = |k: u32| { let h = (self.tile ^ f.seed.rotate_left(16)).wrapping_mul(0x9e37_79b1) ^ (n * 8 + k).wrapping_mul(0x85eb_ca6b); ((h ^ h >> 15).wrapping_mul(0x2c1b_3c6d) >> 16) as f32 / 65536. };
            // Where it came out of, and how far it rolled from there.
            let (along, far, high) = (0.1 + 0.8 * dice(0), 0.08 + ROLLS * dice(1) * dice(2), f.ground[self.tile as usize] + 2. * dice(3));
            let at = |far: f32| { let side = |to: i32, v: f32| match to { 1 => v + 1. - far, -1 => v + far, _ => v + along }; (side(to.0, tx), side(to.1, ty)) };
            let (wx, wy) = at(0.001);
            let l = lay::wall(f.look_of(wx, wy, high, out), lay::along(out, wx, wy), high, 1);
            if l.stuff() == Stuff::Earth { continue; }
            // Wood splits along its grain.
            let (long, way) = (if l.stuff() == Stuff::Wood { 4 } else { 2 + (dice(4) < 0.4) as i32 }, dice(5) * std::f32::consts::PI);
            let (x, y) = at(far);
            for k in 0..long {
                let (x, y) = if k == 2 && long == 3 { (x - way.sine() * GRAIN, y + way.cosine() * GRAIN) } else { (x + way.cosine() * GRAIN * k as f32, y + way.sine() * GRAIN * k as f32) };
                if (x.floor(), y.floor()) == (tx, ty) { bits.push(Grain::chip((x, y, GRAIN / 2.), Mind::Lie, (0., 0., 0.), l.stuff(), l.rgb)); }
            }
        }
        bits
    }
}
/// All of it that nobody has touched, in the order of the tiles.
#[derive(Clone, Default, Debug)]
pub struct Crumbs { pub lie: Vec<Share>, /// Goes up whenever some of it is touched, for whoever draws it.
    pub rev: u32, /// Which cells it was last looked for something that had come to lie on it.
    seen: Option<u32> }
crate::pack::pack!(Crumbs { lie } anew { rev: 0, seen: None });
impl Crumbs {
    fn place(&self, tile: usize) -> Option<usize> { self.lie.binary_search_by_key(&(tile as u32), |s| s.tile).ok() }
    pub fn on(&self, tile: usize) -> Option<&Share> { self.place(tile).map(|k| &self.lie[k]) }
    pub(crate) fn sane(&self, n: usize) -> bool { self.lie.iter().all(|s| (s.tile as usize) < n && rests(s.of).is_some() && s.side <= NONE) && self.lie.windows(2).all(|l| l[0].tile < l[1].tile) }
}

pub use gem_matter::bank::crumbles;
/// What a chip of a stuff is once it has lain there for long. None: it melts, or it is a splinter, and both are gone some day.
pub(crate) fn settles_as(s: Stuff) -> Option<Stuff> { crumbles(s).filter(|_| s.row().warmth.melts.is_none()) }

/// How high so much lies against a wall, all along it: a wedge.
fn wedge(area: f32, steep: f32) -> f32 { (2. * steep * area).sqrt() }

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
        first.sort_by(|a, b| self.at(*b).against(&self.at(*a)).then(a.cmp(b)));
        self.todo.extend(first);
        // One corner of a cell is as far from the next as any other two.
        let falls = [1f32, 1f32.hypotenuse(1.)].map(|far| far / CELLS as f32 * self.steep);
        while let Some((x, y)) = self.todo.pop_front() {
            let h = self.at((x, y));
            for (a, b) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                if !open(x + a, y + b) { continue; }
                for (c, d) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let to = (x + a + c, y + b + d);
                    let far = (to.0 - x).abs() + (to.1 - y).abs();
                    if far > 0 { self.put(to, h - falls[far as usize - 1]); }
                }
            }
        }
    }
}

/// What has come off the walls of a floor, by the tile of wall and the side of it. To know that every stone has to be laid, so it is
/// asked once, however often things are moved about on the floor before it opens.
#[derive(Default)]
pub struct Off(gem_matter::same::Found<(i32, i32, usize), Option<(Stuff, f32)>>, bool);
impl Off {
    /// The walls about a room are not what they were: they are asked once more, and what lies there is laid once more.
    pub(crate) fn forget(&mut self, r: &crate::map::Room) {
        for y in r.y - ABOUT..r.y + r.h + ABOUT { for x in r.x - ABOUT..r.x + r.w + ABOUT { for side in 0..4 { self.0.remove(&(x, y, side)); } } }
        self.1 = true;
    }
    pub(crate) fn forgot(&self) -> bool { self.1 }
}
/// How far off, in tiles, a wall still has stones in common with one that has changed.
const ABOUT: i32 = 5;

impl Crumbs {
    /// All that lies on a floor as it begins.
    pub fn of(f: &Floor) -> Crumbs { slow::now(Crumbs::lay(f, &mut Off::default())) }
    /// The same, for whoever has to stop part-way, or knows already what has come `off`.
    pub async fn lay(f: &Floor, off: &mut Off) -> Crumbs {
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let solid = |x: i32, y: i32| x < 0 || y < 0 || x >= f.w || y >= f.h || !f.tiles[id(x, y)].open();
        // Doorways, steps, water and whatever has to be seen in the floor stay clear.
        let mut clear: Vec<bool> = (0..f.tiles.len()).map(|i| f.tiles[i] != Tile::Floor || f.door_at[i] >= 0 || f.steps_in(i).is_some() || f.slopes(i) && !f.is_land() || f.ground[i] >= f.ceil[i]).collect();
        for t in &f.things { if in_floor(t.kind) || matches!(t.kind, ThingKind::Slab | ThingKind::Hatch | ThingKind::Snare | ThingKind::Plate | ThingKind::Scale | ThingKind::Stairs | ThingKind::Boards | ThingKind::Sluice | ThingKind::Lever) { clear[f.idx(t.x, t.y)] = true; } }
        let open = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w * CELLS && y < f.h * CELLS && !clear[id(x / CELLS, y / CELLS)];
        let steep = rests(Stuff::Gravel).expect("it lies in heaps") * DRAWN;
        let (mut lies, mut keep) = (Lies::new(f.w, f.h, steep), Lies::new(f.w, f.h, 1.));
        let mut yard = if off.0.is_empty() { crate::bond::Yard::lay(f).await } else { crate::bond::Yard::new(f) };
        let mut of = vec![(Stuff::Gravel, NONE); f.tiles.len()];

        for y in 0..f.h {
            if y % 16 == 0 { breath().await; }
            for x in 0..f.w {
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
                let known = if f.is_land() { Some((Stuff::Gravel, YARD)) } else { *off.0.entry((a, b, k)).or_insert_with(|| f.shed(&mut yard, a, b, k)) };
                let Some((stuff, much)) = known else { continue };
                if much > most { (most, of[id(x, y)]) = (much, (stuff, k as u8)); }
                for s in 0..=CELLS {
                    // Off two walls at once.
                    let turns = s == 0 && solid(x - dy.abs(), y - dx.abs()) || s == CELLS && solid(x + dy.abs(), y + dx.abs());
                    lies.put(along(s), wedge(if turns { much * 2. } else { much }, steep).smaller(HAND));
                }
            }
        } }
        breath().await;
        lies.settle(open);
        breath().await;
        keep.settle(open);
        breath().await;

        let mut all = Crumbs::default();
        for y in 0..f.h { for x in 0..f.w {
            if clear[id(x, y)] { continue; }
            // No higher than it can be, so near to where there has to be none.
            let high = std::array::from_fn(|k| { let c = (x * CELLS + k as i32 % SIDE, y * CELLS + k as i32 / SIDE); (lies.at(c).smaller((BARE - keep.at(c)) * steep).larger(0.) / HAND * PARTS).round() as u8 });
            if high.iter().all(|h| *h as f32 / PARTS * HAND < LEAST) { continue; }
            // No wall beside it: it ran out from the tile next to it that has most.
            let from = if of[id(x, y)].1 != NONE { of[id(x, y)].0 } else {
                let much = |a: i32, b: i32| (0..SIDE * SIDE).map(|k| lies.at((a * CELLS + k % SIDE, b * CELLS + k / SIDE))).sum::<f32>();
                (0..9).map(|k| (x + k % 3 - 1, y + k / 3 - 1)).filter(|(a, b)| *a >= 0 && *b >= 0 && *a < f.w && *b < f.h && of[id(*a, *b)].1 != NONE)
                    .max_by(|p, q| much(p.0, p.1).against(&much(q.0, q.1))).map_or(Stuff::Gravel, |(a, b)| of[id(a, b)].0)
            };
            all.lie.push(Share { tile: id(x, y) as u32, of: if f.is_land() && f.slopes(id(x, y)) { Stuff::Earth } else { from }, side: of[id(x, y)].1, high });
        } }
        all
    }
}

impl Floor {
    /// A room set up by hand: nothing lies there.
    pub(crate) fn swept(&self) -> bool { !self.is_land() && self.plan.tiles.is_empty() }
}
impl World {
    /// What came off the walls lies there as a floor begins, unless it is swept.
    pub(crate) fn crumbs_lie(&mut self, all: Crumbs) {
        let rev = self.floor.crumbs.rev + 1;
        self.floor.crumbs = if self.floor.swept() { Default::default() } else { all };
        self.floor.crumbs.rev = rev;
    }
    /// Something was laid in the floor since, and they lie beside it. What is real by now stays so, and does not come a second
    /// time. Under a pool nothing may be left of it, for it moved aside: there it is the pool that tells.
    pub(crate) fn crumbs_part(&mut self, off: &mut Off) {
        let real: gem_matter::same::Seen<u32> = self.pools.cells.iter().map(|c| { let (x, y) = self.pools.spot(c.at); self.floor.idx(x, y) as u32 }).collect();
        let all = slow::now(Crumbs::lay(&self.floor, off));
        self.crumbs_lie(all);
        self.floor.crumbs.lie.retain(|s| !real.contains(&s.tile));
    }
    /// Where something that stands up from the floor has come to lie on crumbs they are touched, and one heap with it. `buried`: so much came down there
    /// that no chip of them is to be seen. That is before anybody has come, and then what runs counts as well: it leaves them no room in its cell,
    /// and nobody is to see them move aside for it later.
    pub(crate) fn crumbs_covered(&mut self, buried: bool) {
        if self.floor.crumbs.lie.is_empty() || self.floor.crumbs.seen == Some(self.pools.rev) { return; }
        let (across, wide) = (self.floor.w * CELLS, self.floor.w);
        let mut under: Vec<usize> = self.pools.cells.iter().filter(|c| buried || stands_up(c.stuff)).map(|c| (c.at as i32 / across / CELLS * wide + c.at as i32 % across / CELLS) as usize).filter(|t| self.floor.crumbs.on(*t).is_some()).collect();
        under.sort_unstable();
        under.dedup();
        // What that adds may lie on the next tile's: the step after this one finds it.
        self.floor.crumbs.seen = Some(self.pools.rev);
        // What there was no room for is looked for again in the next step. Whoever opens a save does so too, and must not come to anything else.
        for tile in under { if !self.crumbs_real(tile, buried) { self.floor.crumbs.seen = None; } }
    }
    /// The share of a tile is real from now on, if there is room for it among the cells and the loose grains. Whether there was.
    fn crumbs_real(&mut self, tile: usize, buried: bool) -> bool {
        let Some(k) = self.floor.crumbs.place(tile) else { return true };
        if self.pools.heaps() + (CELLS * CELLS) as usize > HEAPS_MAX / 4 || self.grains.len() > GRAINS_MAX / 2 { return false; }
        let s = self.floor.crumbs.lie.remove(k);
        self.floor.crumbs.rev += 1;
        // Under what has come down on it nobody tells a chip from the rest.
        let bits = if buried { vec![] } else { s.bits(&self.floor) };
        for c in s.without(&self.floor, &bits) { let (x, y) = self.pools.spot(c.at); self.pour(c.stuff, x, y, c.deep); }
        if !bits.is_empty() { self.heaps_sized(); }
        for g in bits { self.grains.push(g); self.settle(self.grains.len() - 1); }
        true
    }
    /// How high crumbs lie in a cell that nobody has touched, in tiles: a heap beside them leans on them.
    pub(crate) fn crumbs_top(&self, at: u32) -> f32 {
        if self.floor.crumbs.lie.is_empty() { return 0.; }
        let (x, y) = (at as i32 % self.pools.w, at as i32 / self.pools.w);
        self.floor.crumbs.on((y / CELLS * self.floor.w + x / CELLS) as usize).map_or(0., |s| s.cell(x % CELLS, y % CELLS) * HIGH)
    }
    /// For a tool or a test: the crumbs of the tile at a point are real, and nothing has moved.
    pub fn lab_crumbs(&mut self, x: f32, y: f32) { self.crumbs_real(self.floor.idx(x, y), false); }
    /// So much of a stuff is let go at a point, in full cells.
    pub fn lab_strew(&mut self, stuff: Stuff, x: f32, y: f32, much: f32) { self.pour(stuff, x, y, much); }
    /// One step of kicking by all who run.
    pub fn lab_kicks(&mut self) { self.crumbs_kicked(); }
    /// Whoever else runs through it kicks it on as well, once a tile. It is asked only near the player: nobody sees it elsewhere.
    pub(crate) fn crumbs_kicked(&mut self) {
        for k in 0..self.mobs.len() {
            let m = &self.mobs[k];
            if !m.moving || (m.x.floor(), m.y.floor()) == (m.px.floor(), m.py.floor()) || m.h > KICK_LOW || !self.anybody(|p| (m.x - p.x).hypotenuse(m.y - p.y) <= KICK_SEEN) { continue; }
            let (x, y, dx, dy) = (m.x, m.y, m.x - m.px, m.y - m.py);
            if dx.hypotenuse(dy) < KICK_RUNS * crate::tuning::DT { continue; }
            // Who weighs little moves little.
            let share = KICKED * (m.heft() / whole(Figure::Bonehand)).smaller(1.);
            self.heaps_flung(x, y, KICK, share, 1.6, Some(dy.arctangent2(dx)));
        }
    }
    /// Something goes through what lies loose within `r`: up to `share` of it flies, outwards or the way it was kicked, and comes
    /// down as what it was. It may be crumbs that nobody had touched, or any heap.
    pub(crate) fn heaps_flung(&mut self, x: f32, y: f32, r: f32, share: f32, speed: f32, kicked: Option<f32>) {
        let n = (r * CELLS as f32).ceil() as i32;
        let reach: Vec<(f32, f32, f32)> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (i, j))).filter_map(|(i, j)| {
            let (px, py) = (x + i as f32 / CELLS as f32, y + j as f32 / CELLS as f32);
            let far = (px - x).hypotenuse(py - y) / r;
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
        for p in &reach { self.crumbs_real(self.floor.idx(p.0, p.1), false); }
        // The bits that lie there go with it.
        for k in 0..self.grains.len() {
            let g = &self.grains[k];
            let far = (g.x - x).hypotenuse(g.y - y);
            if !g.stays() || g.mind != Mind::Lie || far >= r || crate::ether::whim(k) > share || !crate::nav::clear(&self.floor, x, y, g.x, g.y, false) { continue; }
            self.lift(k);
            let (a, b) = (crate::ether::whim(k * 7 + 3), crate::ether::whim(k * 13 + 5));
            let g = &mut self.grains[k];
            let way = kicked.unwrap_or_else(|| (g.y - y).arctangent2(g.x - x)) + (a - 0.5) * 1.2;
            let v = speed * (0.4 + 0.6 * b);
            (g.mind, g.t, g.vx, g.vy, g.vh) = (Mind::Fly, 0., way.cosine() * v, way.sine() * v, 1. + v * 0.5 * a);
        }
        let goes: Vec<(u32, Stuff, f32)> = reach.iter().filter_map(|p| {
            let at = self.pools.cell(p.0, p.1);
            self.pools.place(at).map(|i| self.pools.cells[i]).filter(|c| rests(c.stuff).is_some()).map(|c| (at, c.stuff, c.deep * p.2))
        }).collect();
        // A grain is a drop of it. All that flies is of the cells, and all of it comes down into them.
        for of in [Stuff::Gravel, Stuff::Earth, Stuff::Sand, Stuff::Clay] {
            let own: Vec<_> = goes.iter().filter(|g| g.1 == of).collect();
            let all: f32 = own.iter().map(|g| g.2).sum();
            let flies = ((all / DROP) as usize).smaller(FLUNG);
            if flies == 0 { continue; }
            let part = flies as f32 * DROP / all;
            for g in &own { self.pools.lift(g.0, g.2 * part); self.pools.wake(g.0); }
            let rgb = of.row().flow.map_or([90, 80, 70], |f| f.rgb);
            for k in 0..flies {
                let at = own[k * own.len() / flies].0;
                let ((px, py), a, b) = (self.pools.spot(at), crate::wet::whim(at + k as u32), crate::wet::whim(at + k as u32 + 977));
                let way = kicked.map_or_else(|| (py - y).arctangent2(px - x), |k| k) + (a - 0.5) * 1.2;
                let v = speed * (0.4 + 0.6 * b);
                let g = self.floor.ground_at(px, py);
                self.free(Grain::dust(px, py, g + 0.05, (way.cosine() * v, way.sine() * v, 1. + v * 0.5 * a), of, rgb));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Laid again beside what was put in the floor since, nothing comes out of the walls a second time: not under a heap, and not under a pool,
    /// where what was poured out has moved aside and left none of itself.
    #[test]
    fn what_is_laid_again_is_not_poured_again() {
        let mut pools = 0;
        for (seed, depth) in gem_asked::among(0..12).flat_map(|s| (1..4).map(move |d| (s, d))) {
            let mut w = World::lab_on(Floor::generate(seed, depth, Default::default()));
            if w.floor.crumbs.lie.is_empty() { continue; }
            let lies = |w: &World| -> Vec<(u32, Stuff, u32)> { w.pools.cells.iter().map(|c| (c.at, c.stuff, (c.on + c.deep).to_bits())).collect() };
            let was = lies(&w);
            pools += w.pools.cells.iter().filter(|c| !stands_up(c.stuff)).count();
            w.crumbs_part(&mut Off::default());
            w.crumbs_covered(true);
            assert!(was == lies(&w), "seed {seed} depth {depth}: {} cells have something in them, and laid again it is {}", was.len(), w.pools.cells.len());
        }
        assert!(pools > 0);
    }
    /// What a heap came down on while there was no room for it is real as soon as there is some, whether or not anything else was poured. A save does not say
    /// what was looked at before it, and whoever opens it comes to the same.
    #[test]
    fn crumbs_there_was_no_room_for_are_not_forgotten() {
        let mut w = gem_asked::among(0..12).map(|s| World::lab_on(Floor::generate(s, 1, Default::default()))).find(|w| !w.floor.crumbs.lie.is_empty()).expect("a floor with crumbs");
        let tile = w.floor.crumbs.lie[0].tile as usize;
        let (x, y) = ((tile as i32 % w.floor.w) as f32 + 0.5, (tile as i32 / w.floor.w) as f32 + 0.5);
        w.lab_strew(Stuff::Gravel, x, y, 1.);
        let dust = Grain::dust(x, y, 0., (0., 0., 0.), Stuff::Gravel, [0; 3]);
        w.grains = vec![dust; GRAINS_MAX / 2 + 1];
        w.crumbs_covered(false);
        assert!(w.floor.crumbs.on(tile).is_some(), "there was no room");
        w.grains.clear();
        w.crumbs_covered(false);
        assert!(w.floor.crumbs.on(tile).is_none(), "now there is");
    }
}
