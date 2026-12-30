//! Contacts of posed bodies with the room. A limb gives at its joint before the whole body gives.

use std::sync::OnceLock;
use gem_matter::same::{Alike, Same};
use gem_matter::{Act, Figure, GRAIN, Part, R, V, Zone, bones::frame, plan, pose, yaw};
use crate::doors::DoorPose;
use crate::ether::Body;
use crate::map::{DOOR_H, DoorKind, Floor, OPAQUE, ROUND, ROUND_R, SOLID, Tile};
use crate::pose_sweep::{PartPath, path_clear};
use crate::state::{Mob, World};
use crate::tuning::wall_pose::*;

#[path = "door_sweep.rs"]
mod door_sweep;
#[path = "delver_leaf.rs"]
mod delver_leaf;
#[path = "delver_tilt.rs"]
mod delver_tilt;
pub(crate) use delver_leaf::{delver_fits, delver_vertical};
pub(crate) use door_sweep::{steps_out_of_swing, wait_for_swing};

#[derive(Clone, Copy)]
struct Bounds { low: V, high: V }

impl Bounds {
    fn empty() -> Self { Self { low: V(f32::MAX, f32::MAX, f32::MAX), high: V(f32::MIN, f32::MIN, f32::MIN) } }
    fn add(&mut self, p: V) {
        self.low = V(self.low.0.smaller(p.0), self.low.1.smaller(p.1), self.low.2.smaller(p.2));
        self.high = V(self.high.0.larger(p.0), self.high.1.larger(p.1), self.high.2.larger(p.2));
    }
    fn and(mut self, p: V) -> Self { self.add(p); self }
    fn around(p: V, r: f32) -> Self { let by = V(r, r, r); Self { low: p - by, high: p + by } }
    fn along(a: V, b: V, r: f32) -> Self { let mut out = Self::around(a, r); let b = Self::around(b, r); out.add(b.low); out.add(b.high); out }
    fn nearest(self, at: V) -> V { V(at.0.clamp(self.low.0, self.high.0), at.1.clamp(self.low.1, self.high.1), at.2.clamp(self.low.2, self.high.2)) }
    /// Where a round body is against a rectangular solid, from the side its motion came in on.
    fn push(self, at: V, r: f32, from: V) -> Option<V> {
        let by = at - self.nearest(at);
        let square = by.dot(by);
        if square > 0. {
            if square >= r * r { return None; }
            let far = square.sqrt();
            return Some(by * ((r - far) / far));
        }
        let sides = [
            (V(self.low.0 - at.0 - r, 0., 0.), from.0 < self.low.0), (V(self.high.0 - at.0 + r, 0., 0.), from.0 > self.high.0),
            (V(0., self.low.1 - at.1 - r, 0.), from.1 < self.low.1), (V(0., self.high.1 - at.1 + r, 0.), from.1 > self.high.1),
            (V(0., 0., self.low.2 - at.2 - r), from.2 < self.low.2), (V(0., 0., self.high.2 - at.2 + r), from.2 > self.high.2),
        ];
        let from_here = sides.iter().any(|&(_, entered)| entered);
        sides.into_iter().filter(|&(_, entered)| entered || !from_here).min_by(|a, b| a.0.dot(a.0).against(&b.0.dot(b.0))).map(|(by, _)| by)
    }
    /// Too far for `push` to find anything, in this or in any box within it: no side of one that lies inside is nearer.
    fn clears(self, at: V, r: f32) -> bool { let by = at - self.nearest(at); let far = by.dot(by); far > 0. && far >= r * r }
    /// The first point where a swept sphere crosses a face, an edge or a corner of this box.
    fn crosses(self, from: V, to: V, r: f32, until: f32) -> Option<Crossing> {
        if until <= 0. || !self.overlaps(Self::along(from, to, r)) { return None; }
        let d = to - from;
        let found = |at: f32| {
            let p = from.lerp(to, at);
            let normal = (p - self.nearest(p)).norm();
            let normal = if normal.dot(normal) > 0. { normal } else { self.push(p, r, from).map_or_else(|| -d.norm(), |by| by.norm()) };
            Crossing { at, normal, surface: Surface::Fixed }
        };
        let axes = [(from.0, d.0, self.low.0, self.high.0), (from.1, d.1, self.low.1, self.high.1), (from.2, d.2, self.low.2, self.high.2)];
        let mut cuts = [0.; 8];
        cuts[1] = until;
        let mut n = 2;
        for (x, v, lo, hi) in axes {
            if v == 0. { continue; }
            for edge in [lo, hi] {
                let t = (edge - x) / v;
                if 0. < t && t < until { cuts[n] = t; n += 1; }
            }
        }
        cuts[..n].sort_by(Same::against);
        let wide = r * r;
        for w in cuts[..n].windows(2) {
            let (start, end) = (w[0], w[1]);
            if start == end { continue; }
            let mid = (start + end) * 0.5;
            if r == 0. {
                if axes.into_iter().all(|(p, v, lo, hi)| { let at = p + v * mid; lo < at && at < hi }) { return Some(found(start)); }
                continue;
            }
            // Each coordinate is on one side of the nearest box face until the next cut.
            let (mut aa, mut ab, mut bb) = (0., 0., 0.);
            for (p, v, lo, hi) in axes {
                let at = p + v * mid;
                if lo <= at && at <= hi { continue; }
                let near = if at < lo { lo } else { hi };
                let k = p + v * start - near;
                (aa, ab, bb) = (aa + v * v, ab + k * v, bb + k * k);
            }
            if bb < wide { return Some(found(start)); }
            if aa == 0. { continue; }
            let t = (-ab / aa).clamp(0., end - start);
            if (aa * t + 2. * ab) * t + bb >= wide { continue; }
            let root = ((-ab - (ab * ab - aa * (bb - wide)).larger(0.).sqrt()) / aa).larger(0.);
            return Some(found((start + root).smaller(end)));
        }
        None
    }
    /// An existing overlap can leave through a separating face of this solid.
    fn departing(self, from: V, to: V, radius: f32) -> bool {
        self.push(from, radius, from).is_some_and(|push| (to - from).dot(push) > 0.)
    }
    fn overlaps(self, q: Self) -> bool { self.low.0 < q.high.0 && self.high.0 > q.low.0 && self.low.1 < q.high.1 && self.high.1 > q.low.1 && self.low.2 < q.high.2 && self.high.2 > q.low.2 }
    fn corners(self) -> [V; 8] { std::array::from_fn(|k| V(if k & 1 == 0 { self.low.0 } else { self.high.0 }, if k & 2 == 0 { self.low.1 } else { self.high.1 }, if k & 4 == 0 { self.low.2 } else { self.high.2 })) }
    fn posed(self, p: Part) -> Self { let mut b = Self::empty(); for q in self.corners() { b.add(p.put(q)); } b }
}

#[derive(Clone, Copy)]
struct Crossing { at: f32, normal: V, surface: Surface }

struct Shape { bounds: Vec<Bounds>, slots: Vec<Vec<usize>>, bins: OnceLock<Vec<Bin>>, clusters: OnceLock<Vec<Vec<Cluster>>> }

/// A patch of a part's attached places. The ordering is independent of how the part bends.
pub(crate) struct Cluster { pub at: V, pub reach: f32, pub slots: Vec<usize> }

impl Cluster {
    pub(crate) fn held(&self, f: Figure, body: &Body) -> Option<(V, f32)> {
        if body.skin.is_empty() || self.slots.iter().all(|&i| body.skin.get(i).is_some_and(|g| g.held)) { return Some((self.at, self.reach)); }
        let p = plan(f);
        let mut b = Bounds::empty();
        let held = || self.slots.iter().filter(|&&i| body.skin.get(i).is_some_and(|g| g.held)).map(|&i| &p.slots[i]);
        for s in held() { b.add(s.at); }
        if b.low.0 > b.high.0 { return None; }
        let at = (b.low + b.high) * 0.5;
        Some((at, held().map(|s| (s.at - at).len() + p.grain * s.big * SKIN).fold(0., Alike::larger)))
    }
}

pub(crate) fn clusters(f: Figure) -> &'static [Vec<Cluster>] {
    use crate::tuning::tumble::WALL_CELL;
    let shape = shape(f);
    shape.clusters.get_or_init(|| {
        let p = plan(f);
        shape.slots.iter().map(|slots| {
            let mut cells = std::collections::BTreeMap::<_, Vec<usize>>::new();
            for &i in slots {
                let s = &p.slots[i];
                let cell = |x: f32| (x / WALL_CELL).floor() as i32;
                cells.entry((cell(s.at.0), cell(s.at.1), cell(s.at.2))).or_default().push(i);
            }
            cells.into_values().map(|slots| {
                let mut b = Bounds::empty();
                for &i in &slots { b.add(p.slots[i].at); }
                let at = (b.low + b.high) * 0.5;
                let reach = slots.iter().map(|&i| { let s = &p.slots[i]; (s.at - at).len() + p.grain * s.big * SKIN }).fold(0., Alike::larger);
                Cluster { at, reach, slots }
            }).collect()
        }).collect()
    })
}

pub(crate) fn breadth(p: &Part) -> f32 { p.turn.0.len().larger(p.turn.1.len()).larger(p.turn.2.len()) }


/// The grains nearest a probe, kept in squares two grains wide so places in a far corner are never read.
#[derive(Default)]
struct Bin { cells: Vec<([i32; 3], usize)>, /// The box round each of them, in the same order, before a roof cuts any.
    boxes: Vec<Bounds>, widest: f32, /// The box round all of them, the first and the last square of each way, and where each row of squares begins.
    all: Bounds, low: [i32; 3], high: [i32; 3], rows: Vec<u32> }
impl Default for Bounds { fn default() -> Self { Self::empty() } }
fn cell(p: V) -> [i32; 3] { [p.2, p.1, p.0].map(|v| below(v / (2. * GRAIN))) }
/// The whole number below, as `floor` has it. Where the machine has no instruction for that, `floor` is a call, and this is asked all the time.
fn below(v: f32) -> i32 { let n = v as i32; if n as f32 > v { n.saturating_sub(1) } else { n } }

impl Bin {
    fn new(f: Figure, of: &[usize]) -> Self {
        let p = plan(f);
        let widest = of.iter().map(|&i| p.slots[i].big * p.grain * SKIN).fold(0., Alike::larger);
        let mut cells: Vec<_> = of.iter().map(|&i| (cell(p.slots[i].at), i)).collect();
        cells.sort_unstable();
        let boxes = cells.iter().map(|&(_, i)| Bounds::around(p.slots[i].at, p.grain * p.slots[i].big * SKIN)).collect();
        let mut all = Bounds::empty();
        for b in &boxes { let b: &Bounds = b; all.add(b.low); all.add(b.high); }
        let (mut low, mut high) = ([i32::MAX; 3], [i32::MIN; 3]);
        for (c, _) in &cells { for k in 0..3 { low[k] = low[k].smaller(c[k]); high[k] = high[k].larger(c[k]); } }
        let mut rows = vec![];
        if !cells.is_empty() {
            for z in low[0]..=high[0] { for y in low[1]..=high[1] { rows.push(cells.partition_point(|([a, b, _], _)| (*a, *b) < (z, y)) as u32); } }
            rows.push(cells.len() as u32);
        }
        Self { cells, boxes, widest, all, low, high, rows }
    }

    /// Row after row, and in each only the squares within reach.
    fn near(&self, b: Bounds) -> impl Iterator<Item = (usize, Bounds)> + '_ {
        let fringe = V(self.widest, self.widest, self.widest);
        let (low, high) = (cell(b.low - fringe), cell(b.high + fringe));
        let across = self.high[1].wrapping_sub(self.low[1]).wrapping_add(1);
        let reach = move |k: usize| low[k].larger(self.low[k])..=high[k].smaller(self.high[k]);
        let sides = if high[2] < self.low[2] || low[2] > self.high[2] { 1..=0 } else { reach(0) };
        sides.flat_map(move |z| reach(1).map(move |y| ((z - self.low[0]) * across + y - self.low[1]) as usize)).flat_map(move |row| {
            let (from, to) = (self.rows[row] as usize, self.rows[row + 1] as usize);
            self.cells[from..to].iter().zip(&self.boxes[from..to]).skip_while(move |((k, _), _)| k[2] < low[2]).take_while(move |((k, _), _)| k[2] <= high[2]).map(|(&(_, i), &b)| (i, b))
        })
    }
}

fn shape(f: Figure) -> &'static Shape {
    static ALL: [OnceLock<Shape>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let p = plan(f);
        let mut a = Shape { bounds: vec![Bounds::empty(); p.parts], slots: vec![vec![]; p.parts], bins: OnceLock::new(), clusters: OnceLock::new() };
        for (i, s) in p.slots.iter().enumerate() {
            let k = s.part as usize;
            let r = p.grain * s.big * SKIN;
            let s = Bounds::around(s.at, r);
            a.bounds[k].add(s.low);
            a.bounds[k].add(s.high);
            a.slots[k].push(i);
        }
        a
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(12, make), None => ALL[f as usize].get_or_init(make) }
}

#[derive(Clone, Copy)]
pub(crate) struct Placed<'a> {
    figure: Figure,
    part: Part,
    bounds: Bounds,
    grains: &'static Bin,
    skin: Option<&'a Body>,
    roof: f32,
    surface: Surface,
}

impl Placed<'_> {
    /// The box round a grain as `Bin` keeps it, if the grain is still held, up to the roof.
    fn grain(&self, i: usize, mut b: Bounds) -> Option<Bounds> {
        if self.skin.and_then(|b| b.skin.get(i)).is_some_and(|s| !s.held) { return None; }
        if self.roof != f32::MAX { b.high.2 = b.high.2.smaller(self.roof - self.part.at.2); }
        (b.low.2 < b.high.2).then_some(b)
    }

    /// Whether a grain pushes at all, be it by nothing.
    fn touches(&self, at: V, r: f32) -> bool {
        if at.2 - r >= self.roof || !self.bounds.overlaps(Bounds::around(at, r)) { return false; }
        let here = self.part.turn.back(at - self.part.at);
        !self.grains.all.clears(here, r)
            && self.grains.near(Bounds::around(here, r)).any(|(i, b)| !b.clears(here, r) && self.grain(i, b).is_some_and(|b| b.push(here, r, here).is_some()))
    }
    /// The deepest of what its grains push, or for somebody who only asks whether one does, the first.
    fn push_of<const ANY: bool>(&self, at: V, r: f32, from: V) -> Option<V> {
        if at.2 - r >= self.roof || !self.bounds.overlaps(Bounds::around(at, r)) { return None; }
        let here = self.part.turn.back(at - self.part.at);
        if self.grains.all.clears(here, r) { return None; }
        let was = self.part.turn.back(from - self.part.at);
        let mut all = self.grains.near(Bounds::around(here, r)).filter(|(_, b)| !b.clears(here, r)).filter_map(|(i, b)| self.grain(i, b)?.push(here, r, was));
        let by = if ANY { all.find(|by| by.dot(*by) > 0.) } else { all.max_by(|a, b| a.dot(*a).against(&b.dot(*b))) };
        by.map(|by| self.part.turn.go(by))
    }

    fn crosses<const DEPARTS: bool>(&self, from: V, to: V, r: f32, until: Crossing) -> Crossing {
        if !self.bounds.overlaps(Bounds::along(from, from.lerp(to, until.at), r)) { return until; }
        let a = self.part.turn.back(from - self.part.at);
        let b = self.part.turn.back(to - self.part.at);
        let mut met = until;
        let way = Bounds::along(a, b, r);
        if !self.grains.all.overlaps(way) { return until; }
        for (i, all) in self.grains.near(Bounds::along(a, a.lerp(b, until.at), r)) {
            if all.overlaps(way) && let Some(grain) = self.grain(i, all) && (!DEPARTS || !grain.departing(a, b, r))
                && let Some(crossing) = grain.crosses(a, b, r, met.at)
            {
                met = Crossing { normal: self.part.turn.go(crossing.normal), surface: self.surface, ..crossing };
            }
        }
        met
    }
}

#[derive(Clone, Copy)]
struct Hit { at: V, by: V, surface: Surface }

#[derive(Clone, Copy)]
pub(crate) enum Surface { Fixed, Deck(usize), Thing(usize) }

/// The room-facing side and point on the grain that stopped a translation.
#[derive(Clone, Copy)]
pub(crate) struct BodyContact { pub at: V, pub normal: V, pub surface: Surface }

pub(crate) struct Room<'a> { f: &'a Floor, placed: Vec<Placed<'a>>, shaped: Vec<usize>, tile_boxes: Option<TileBoxes> }

#[derive(Clone, Copy)]
struct Slab { bounds: Bounds, surface: Surface }

/// The static slabs cut out of each tile. A body can ask the same tile hundreds of times while its joints find room.
struct TileBoxes {
    x: i32, y: i32, w: i32, h: i32,
    boxes: std::cell::OnceCell<(Vec<usize>, Vec<Slab>)>, /// The corners of a tile that runs from corner to corner, and nothing for one that does not.
    slopes: Vec<std::cell::OnceCell<Option<[f32; 4]>>>, /// No ground of the tile is higher.
    tops: Vec<std::cell::OnceCell<f32>>, /// Whether anybody asked for a tile outside it.
    strayed: std::cell::Cell<bool> }

impl TileBoxes {
    fn around(b: Bounds) -> Option<Self> {
        let (x, y) = (below(b.low.0), below(b.low.1));
        let (w, h) = ((below(b.high.0)).checked_sub(x)?.checked_add(1)?, (below(b.high.1)).checked_sub(y)?.checked_add(1)?);
        if w <= 0 || h <= 0 || w.checked_mul(h)? > TILE_CACHE { return None; }
        Some(Self { x, y, w, h, boxes: std::cell::OnceCell::new(), slopes: vec![Default::default(); (w * h) as usize], tops: vec![Default::default(); (w * h) as usize], strayed: Default::default() })
    }

    fn has(&self, x: i32, y: i32) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }

    /// The ground of an open tile, as `Floor::ground_in` has it. Every grain over a tile asks for the same four corners.
    fn ground_in(&self, f: &Floor, i: usize, x: i32, y: i32, u: f32, v: f32) -> f32 {
        let (a, b) = (x - self.x, y - self.y);
        if a < 0 || a >= self.w || b < 0 || b >= self.h { return f.ground_in(i, u, v); }
        match self.slopes[(b * self.w + a) as usize].get_or_init(|| f.slopes(i).then(|| f.corners(x, y))) {
            Some(corners) => crate::land::rise(*corners, u, v) + f.heaps.over(i, u, v),
            None => f.ground_in(i, u, v),
        }
    }

    /// How high the ground of an open tile is at most. A slope lies between its corners. Steps are asked place by place.
    fn top(&self, f: &Floor, i: usize, x: i32, y: i32) -> f32 {
        let (a, b) = (x - self.x, y - self.y);
        if a < 0 || a >= self.w || b < 0 || b >= self.h || f.steps_in(i).is_some() { return f32::MAX; }
        *self.tops[(b * self.w + a) as usize].get_or_init(|| {
            let bare = if f.slopes(i) { f.corners(x, y).into_iter().fold(f32::MIN, Alike::larger) } else { f.ground[i] };
            bare + f.heaps.top(i)
        })
    }

    fn at(&self, x: i32, y: i32, room: &Room<'_>) -> Option<&[Slab]> {
        let (u, v) = (x - self.x, y - self.y);
        if u < 0 || u >= self.w || v < 0 || v >= self.h { return None; }
        let (starts, boxes) = self.boxes.get_or_init(|| {
            let mut starts = Vec::with_capacity((self.w * self.h + 1) as usize);
            let mut boxes = vec![];
            for y in self.y..self.y + self.h { for x in self.x..self.x + self.w {
                starts.push(boxes.len());
                room.tile_solids(x, y, room.tile(x, y), |b| boxes.push(b));
            } }
            starts.push(boxes.len());
            (starts, boxes)
        });
        let i = (v * self.w + u) as usize;
        Some(&boxes[starts[i]..starts[i + 1]])
    }
}

impl<'a> Room<'a> {
    /// Coarse check before posing any doors or furniture. Open floor by itself needs no room solver.
    pub(crate) fn may_meet(f: &Floor, at: V, reach: f32) -> bool {
        let room = Room { f, placed: vec![], shaped: vec![], tile_boxes: None };
        let b = Bounds::around(at, reach);
        if room.near(b, false) { return true; }
        let reach = reach + DOOR_REACH.larger(PROP_REACH);
        let (x0, x1) = ((at.0 - reach).floor() as i32, (at.0 + reach).floor() as i32);
        let (y0, y1) = ((at.1 - reach).floor() as i32, (at.1 + reach).floor() as i32);
        (y0.max(0)..=y1.smaller(f.h - 1)).any(|y| (x0.max(0)..=x1.smaller(f.w - 1)).any(|x| {
            let i = (y * f.w + x) as usize;
            f.door_at[i] >= 0 || f.tiles[i].open() && f.flags[i] & SOLID != 0
        }))
    }

    pub(crate) fn around(f: &'a Floor, at: V, reach: f32) -> Self { Self::of(f, &[], &[], None, Bounds::around(at, reach), None) }
    pub(crate) fn around_world(w: &'a World, at: V, reach: f32) -> Self { Self::around_with(&w.floor, &w.props, &w.building.leaves, w.time, at, reach) }
    pub(crate) fn around_with(f: &'a Floor, props: &'a [crate::props::Prop], leaves: &'a [crate::doors::Leaf], time: f32, at: V, reach: f32) -> Self {
        Self::of(f, props, leaves, Some(time), Bounds::around(at, reach), None)
    }

    pub(crate) fn around_world_doors(w: &'a World, at: V, reach: f32, doors: Option<&dyn Fn(usize) -> DoorPose>) -> Self {
        Self::of(&w.floor, &w.props, &w.building.leaves, Some(w.time), Bounds::around(at, reach), doors)
    }

    fn of(f: &'a Floor, props: &'a [crate::props::Prop], leaves: &'a [crate::doors::Leaf], time: Option<f32>, b: Bounds, doors: Option<&dyn Fn(usize) -> DoorPose>) -> Self {
        let mut room = Self { f, placed: vec![], shaped: vec![], tile_boxes: TileBoxes::around(b) };
        let mut parts = vec![];
        room.place_doors(leaves, time, b, &mut parts, doors, |_, _| {});
        let (x0, x1) = ((b.low.0 - PROP_REACH).floor() as i32, (b.high.0 + PROP_REACH).floor() as i32);
        let (y0, y1) = ((b.low.1 - PROP_REACH).floor() as i32, (b.high.1 + PROP_REACH).floor() as i32);
        if (y0.max(0)..=y1.smaller(f.h - 1)).any(|y| (x0.max(0)..=x1.smaller(f.w - 1)).any(|x| {
            let i = (y * f.w + x) as usize;
            f.tiles[i].open() && f.flags[i] & SOLID != 0
        })) {
            for (i, t) in f.things.iter().enumerate().filter(|(_, t)| t.solid && !t.gone) {
                if t.x < b.low.0 - PROP_REACH || t.x > b.high.0 + PROP_REACH || t.y < b.low.1 - PROP_REACH || t.y > b.high.1 + PROP_REACH { continue; }
                let prop = props.iter().find(|p| p.thing == i);
                let Some(figure) = crate::props::stand(t, prop.map_or(0., |p| p.sunk), &mut parts) else { continue; };
                room.shaped.push(f.idx(t.x, t.y));
                let first = room.placed.len();
                room.place(figure, &parts, f.foot_of(t), prop.map(|p| &p.body), f32::MAX, b);
                for part in &mut room.placed[first..] { part.surface = Surface::Thing(i); }
            }
        }
        room
    }

    fn place_doors(&mut self, leaves: &'a [crate::doors::Leaf], time: Option<f32>, b: Bounds, parts: &mut Vec<Part>, doors: Option<&dyn Fn(usize) -> DoorPose>, mut note: impl FnMut(&crate::map::Door, std::ops::Range<usize>)) {
        let f = self.f;
        if !f.doors.is_empty() {
            let mut ids = vec![];
            let (x0, x1) = ((b.low.0 - DOOR_REACH).floor() as i32, (b.high.0 + DOOR_REACH).floor() as i32);
            let (y0, y1) = ((b.low.1 - DOOR_REACH).floor() as i32, (b.high.1 + DOOR_REACH).floor() as i32);
            for y in y0.max(0)..=y1.smaller(f.h - 1) { for x in x0.max(0)..=x1.smaller(f.w - 1) {
                let k = f.door_at[(y * f.w + x) as usize];
                if k < 0 || ids.contains(&k) { continue; }
                ids.push(k);
                let d = &f.doors[k as usize];
                if matches!(d.kind, DoorKind::Arch | DoorKind::Crack) { continue; }
                let (x, y) = d.center();
                let drawn = doors.map_or_else(|| DoorPose {
                    open: d.open, ground: f.ground_at(x, y),
                    grate: time.is_some_and(|t| d.grate_until > t) as u8 as f32,
                }, |at| at(k as usize));
                let ground = drawn.ground;
                let root = V(x, y, ground);
                let front = if d.across { 0. } else { std::f32::consts::FRAC_PI_2 };
                let forward = yaw(front).0;
                let top = ground + DOOR_H;
                let skin = leaves.iter().find(|l| l.door == k as usize).map(|l| &l.body);
                let first = self.placed.len();
                if !d.broken || skin.is_some() {
                    let figure = crate::doors::hang_at(f, d, drawn.open, parts);
                    self.place(figure, parts, ground, skin, top, b);
                }
                if d.barred {
                    pose(Figure::Bars, Act::Idle, 0., parts);
                    for p in parts.iter_mut() { *p = turn(*p, V::default(), yaw(front)); p.at = p.at + root + forward * crate::tuning::wall_pose::BAR_FACE; }
                    self.place(Figure::Bars, parts, 0., None, top, b);
                }
                if drawn.grate > 0. {
                    pose(Figure::Grate, Act::Idle, 0., parts);
                    let grate = root + V(0., 0., DOOR_H * (1. - drawn.grate));
                    for p in parts.iter_mut() { *p = turn(*p, V::default(), yaw(front)); p.at = p.at + grate - forward * BAR_FACE; }
                    self.place(Figure::Grate, parts, 0., None, top, b);
                }
                if first < self.placed.len() { note(d, first..self.placed.len()); }
            } }
        }
    }

    fn place(&mut self, figure: Figure, parts: &[Part], ground: f32, skin: Option<&'a Body>, roof: f32, b: Bounds) {
        let s = shape(figure);
        let bins = s.bins.get_or_init(|| s.slots.iter().map(|of| Bin::new(figure, of)).collect());
        for (i, &part) in parts.iter().enumerate().filter(|(i, _)| !s.slots[*i].is_empty()) {
            let part = Part { at: part.at + V(0., 0., ground), ..part };
            let bounds = s.bounds[i].posed(part);
            if bounds.overlaps(b) { self.placed.push(Placed { figure, part, bounds, grains: &bins[i], skin, roof, surface: Surface::Fixed }); }
        }
    }

    /// Everything that is asked about a tile begins here.
    fn tile(&self, x: i32, y: i32) -> Option<usize> {
        if let Some(c) = &self.tile_boxes && !c.has(x, y) { c.strayed.set(true); }
        (x >= 0 && y >= 0 && x < self.f.w && y < self.f.h).then_some((y * self.f.w + x) as usize)
    }

    /// All that a fit can learn from this room inside its window of tiles, to the bit. Nothing if there is no window. Whoever makes
    /// `near`, `hit` or `sweep` ask the floor for something new has to say it here too.
    fn told(&self, key: &mut Vec<u32>) -> bool {
        let Some(c) = &self.tile_boxes else { return false };
        let f = self.f;
        key.extend([c.x as u32, c.y as u32, c.w as u32, c.h as u32, f.w as u32, f.h as u32, f.is_land() as u32, self.placed.len() as u32]);
        for d in &self.placed {
            tell_which(d.grains, key);
            tell_which(plan(d.figure), key);
            tell_part(&d.part, key);
            tell([d.roof], key);
            key.push(d.skin.is_some() as u32);
            if let Some(body) = d.skin { tell_held(body, key); }
        }
        for y in c.y..c.y + c.h { for x in c.x..c.x + c.w {
            let i = self.tile(x, y);
            let from = key.len();
            key.push(0);
            self.boxes(x, y, i, |s| { let Bounds { low, high } = s.bounds; tell([low.0, low.1, low.2, high.0, high.1, high.2], key); });
            key[from] = (key.len() - from) as u32;
            let Some(i) = i else { continue };
            let (roof, deck) = (Self::roof_top(f, i), f.deck_over(i).map(|k| f.deck_faces(k)));
            let slope = f.slopes(i).then(|| f.corners(x, y));
            let heap = f.heaps.tile(i);
            let is = [f.tiles[i].open(), Self::closed(f, i), f.walls.kept(i).is_some(), self.plain(i), f.flags[i] & ROUND != 0, roof.is_some(), deck.is_some(), slope.is_some(), heap.is_some()];
            key.push(is.into_iter().fold(0u32, |all, one| all << 1 | one as u32) << 8 | f.treads.get(i).copied().unwrap_or(0) as u32);
            tell([f.ground[i], f.ceil[i]], key);
            tell(roof, key);
            if let Some((under, top)) = deck { tell([under, top], key); }
            tell(slope.into_iter().flatten(), key);
            tell(heap.into_iter().flatten().copied(), key);
        } }
        true
    }

    /// The cheap test against a posed grain box before any of its grains are read.
    fn near(&self, b: Bounds, bed: bool) -> bool { self.placed.iter().any(|d| d.bounds.overlaps(b)) || self.near_tiles(b, |_, _, i| bed && (!self.f.lies_level(i) || b.low.2 < self.f.ground[i] - SOLE)) }

    /// The same for a patch whose grains are asked for one by one, with the parts of doors and furniture that any of them can meet.
    /// The box has to be wider than the grains by more than a sum rounds off. High over uneven ground none of them meets it.
    fn near_with(&self, b: Bounds, bed: bool, beside: &mut Vec<usize>) -> bool {
        beside.clear();
        beside.extend(self.placed.iter().enumerate().filter(|(_, d)| d.bounds.overlaps(b)).map(|(i, _)| i));
        !beside.is_empty() || self.near_tiles(b, |x, y, i| bed && b.low.2 < self.tile_boxes.as_ref().map_or(f32::MAX, |c| c.top(self.f, i, x, y)) - SOLE)
    }

    fn near_tiles(&self, b: Bounds, bed: impl Fn(i32, i32, usize) -> bool) -> bool {
        let (x0, x1) = (below(b.low.0), below(b.high.0));
        let (y0, y1) = (below(b.low.1), below(b.high.1));
        for y in y0..=y1 { for x in x0..=x1 {
            let Some(i) = self.tile(x, y) else { return true };
            let f = self.f;
            if f.walls.kept(i).is_some() { return true; }
            if Self::closed(f, i) {
                if b.low.2 < Self::wall_top(f, i) { return true; }
                continue;
            }
            let g = f.ground[i];
            if Self::roof_top(f, i).is_some_and(|top| b.low.2 < top && b.high.2 > f.ceil[i])
                || f.deck_over(i).is_some_and(|k| { let (under, top) = f.deck_faces(k); b.high.2 > under && b.low.2 < top }) { return true; }
            if self.plain(i) && b.low.2 < g + FURNITURE { return true; }
            if bed(x, y, i) { return true; }
        } }
        false
    }

    /// Which tiles can meet this probe, including the wall past the edge of the floor.
    fn tiles(&self, b: Bounds) -> impl Iterator<Item = (i32, i32, Option<usize>)> + '_ {
        let (x0, x1) = (below(b.low.0), below(b.high.0));
        let (y0, y1) = (below(b.low.1), below(b.high.1));
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y, self.tile(x, y))))
    }

    fn boxes(&self, x: i32, y: i32, i: Option<usize>, add: impl FnMut(Slab)) {
        if let Some(boxes) = self.tile_boxes.as_ref().and_then(|cache| cache.at(x, y, self)) {
            boxes.iter().copied().for_each(add);
        } else {
            self.tile_solids(x, y, i, add);
        }
    }

    fn closed(f: &Floor, i: usize) -> bool { !f.tiles[i].open() || f.flags[i] & OPAQUE != 0 && f.door_at[i] < 0 }

    fn wall_top(f: &Floor, i: usize) -> f32 { if f.is_land() { f.ceil[i] } else { f32::MAX } }

    fn roof_top(f: &Floor, i: usize) -> Option<f32> {
        if !f.is_land() { return Some(f32::MAX); }
        f.over.get(i).copied().filter(|&top| top > f.ceil[i])
    }

    fn tile_solids(&self, x: i32, y: i32, i: Option<usize>, mut add: impl FnMut(Slab)) {
        let f = self.f;
        let tile = Bounds { low: V(x as f32, y as f32, -f32::MAX), high: V((x + 1) as f32, (y + 1) as f32, f32::MAX) };
        let Some(i) = i else { add(Slab { bounds: tile, surface: Surface::Fixed }); return; };
        if f.walls.kept(i).is_none() && Self::closed(f, i) {
            add(Slab { bounds: Bounds { high: V(tile.high.0, tile.high.1, Self::wall_top(f, i)), ..tile }, surface: Surface::Fixed });
            return;
        }
        for block in crate::masonry::remaining(f, x, y) {
            let [lx, ly, lz] = block.from.map(|v| v as f32 * GRAIN);
            let [hx, hy, hz] = block.to.map(|v| v as f32 * GRAIN);
            add(Slab { bounds: Bounds { low: V(lx, ly, lz), high: V(hx, hy, hz) }, surface: Surface::Fixed });
        }
        if let Some(top) = Self::roof_top(f, i) {
            let mut slab = |x0: f32, y0: f32, x1: f32, y1: f32| if x0 < x1 && y0 < y1 {
                add(Slab { bounds: Bounds { low: V(x0, y0, f.ceil[i]), high: V(x1, y1, top) }, surface: Surface::Fixed });
            };
            // The rock stands round the mouth of a fine shaft and not in it.
            if let Some(p) = f.shaft_port(i, true) {
                let [x0, y0, x1, y1] = p.bounds;
                slab(tile.low.0, tile.low.1, tile.high.0, y0);
                slab(tile.low.0, y1, tile.high.0, tile.high.1);
                slab(tile.low.0, y0, x0, y1);
                slab(x1, y0, tile.high.0, y1);
            } else { slab(tile.low.0, tile.low.1, tile.high.0, tile.high.1); }
        }
        if let Some(k) = f.deck_over(i) {
            let (under, top) = f.deck_faces(k);
            // Feet settle into planks as they do into the floor, or whoever comes to a deck as high as the ground would trip on its edge.
            add(Slab { bounds: Bounds { low: V(tile.low.0, tile.low.1, under), high: V(tile.high.0, tile.high.1, top - SOLE) }, surface: Surface::Deck(k) });
        }
    }

    /// Something stands there that has no shape of its own. The deep of a lake is shut to feet as well, and nothing stands in it.
    fn plain(&self, i: usize) -> bool { self.f.flags[i] & SOLID != 0 && self.f.tiles[i].open() && self.f.tiles[i] != Tile::Water && !self.shaped.contains(&i) }
    fn round_push(&self, p: V, r: f32, from: V, x: i32, y: i32, i: usize, g: f32) -> Option<V> {
        if p.2 - r >= g + FURNITURE || p.2 + r <= g { return None; }
        let center = V(x as f32 + 0.5, y as f32 + 0.5, p.2);
        let to = p - center;
        let radius = if self.f.flags[i] & ROUND != 0 { ROUND_R } else { FURNITURE_W };
        let deep = radius + r - to.len();
        if deep <= 0. { return None; }
        let up = g + FURNITURE + r - p.2;
        let dir = if to.len() > 0. { to.norm() } else { (V(from.0, from.1, p.2) - center).norm() };
        Some(if up < deep { V(0., 0., up) } else if dir.len() > 0. { dir * deep } else { V(deep, 0., 0.) })
    }

    fn hit(&self, p: V, r: f32, from: V, bed: bool) -> Option<Hit> { self.hit_of::<false>(p, r, from, bed, self.placed.iter()) }
    /// Whether there is a `hit` at all. It stops at the first and does not look for the deepest.
    fn meets(&self, p: V, r: f32, from: V, bed: bool) -> bool { self.hit_of::<true>(p, r, from, bed, self.placed.iter()).is_some() }

    fn hit_of<'b, const ANY: bool>(&'b self, p: V, r: f32, from: V, bed: bool, placed: impl Iterator<Item = &'b Placed<'a>>) -> Option<Hit> {
        let f = self.f;
        let (mut by, mut surface) = (V::default(), Surface::Fixed);
        let probe = Bounds::around(p, r);
        for (x, y, i) in self.tiles(probe) {
            self.boxes(x, y, i, |Slab { bounds: b, surface: solid }| {
                if (r == 0. || b.overlaps(probe)) && let Some(d) = b.push(p, r, from) && d.dot(d) > by.dot(by) { (by, surface) = (d, solid); }
            });
            let Some(i) = i.filter(|&i| f.tiles[i].open() && (bed || self.plain(i))) else { continue; };
            let (u, v) = ((p.0 - x as f32).clamp(0., 1.), (p.1 - y as f32).clamp(0., 1.));
            let g = self.tile_boxes.as_ref().map_or_else(|| f.ground_in(i, u, v), |c| c.ground_in(f, i, x, y, u, v));
            let up = g - SOLE + r - p.2;
            if bed && up > by.len() { (by, surface) = (V(0., 0., up), Surface::Fixed); }
            if self.plain(i) && let Some(d) = self.round_push(p, r, from, x, y, i, g) && d.dot(d) > by.dot(by) {
                by = d;
                surface = f.things.iter().position(|t| t.solid && !t.gone && f.idx(t.x, t.y) == i).map_or(Surface::Fixed, Surface::Thing);
            }
        }
        for d in placed {
            if ANY && by.len() > 0. { break; }
            if let Some(push) = d.push_of::<ANY>(p, r, from) && push.dot(push) > by.dot(by) { (by, surface) = (push, d.surface); }
        }
        (by.len() > 0.).then_some(Hit { at: p, by, surface })
    }

    pub(crate) fn stops_pose(&self, f: Figure, body: &Body, parts: &[Part], base: V, origin: V) -> bool {
        self.stops_pose_where(f, body, parts, base, origin, false)
    }

    pub(crate) fn stops_pose_with_floor(&self, f: Figure, body: &Body, parts: &[Part], base: V, origin: V) -> bool {
        self.stops_pose_where(f, body, parts, base, origin, true)
    }

    /// How much of a body's slide is clear for all its attached grains.
    pub(crate) fn translation_room(&self, f: Figure, body: &Body, parts: &[Part], base: V, by: V) -> f32 {
        self.body_travel::<false>(f, body, parts, base, by).0
    }

    /// Sweep a pushed body, including a separating move from an existing contact.
    pub(crate) fn pushed_body(&self, f: Figure, body: &Body, parts: &[Part], base: V, by: V) -> (f32, Option<BodyContact>) {
        self.body_travel::<true>(f, body, parts, base, by)
    }

    fn body_travel<const DEPARTS: bool>(&self, f: Figure, body: &Body, parts: &[Part], base: V, by: V) -> (f32, Option<BodyContact>) {
        let squared = by.dot(by);
        if squared == 0. { return (1., None); }
        let p = plan(f);
        let (mut clear, mut met) = (1., None);
        for (part, cells) in parts.iter().zip(clusters(f)) {
            let scale = breadth(part);
            // A blended turn can have non-orthogonal columns. Bound the Gram matrix's largest eigenvalue.
            let R(a, b, c) = part.turn;
            let (ab, ac, bc) = (a.dot(b).abs(), a.dot(c).abs(), b.dot(c).abs());
            let bound = (a.dot(a) + ab + ac).larger(b.dot(b) + ab + bc).larger(c.dot(c) + ac + bc).sqrt();
            for c in cells {
                let at = part.put(c.at) + base;
                if !self.near(Bounds::along(at, at + by * clear, c.reach * bound), false) { continue; }
                for &i in &c.slots {
                    if body.skin.get(i).is_some_and(|g| !g.held) { continue; }
                    let s = &p.slots[i];
                    let from = part.put(s.at) + base;
                    let radius = p.grain * s.big * scale * SKIN;
                    if let Some((at, normal, surface)) = self.sweep_probe::<DEPARTS>(from, from + by * clear, radius, false) {
                        clear = ((at - from).dot(by) / squared).clamp(0., clear);
                        met = Some(BodyContact { at: at - normal * radius, normal, surface });
                        if clear == 0. { return (0., met); }
                    }
                }
            }
        }
        (clear, met)
    }

    /// Certify the world-space path of attached grains after the pose is fitted at its new root.
    pub(crate) fn refit_room(&self, f: Figure, body: &Body, from: &[Part], to: &[Part], base: V, next_base: V, by: V) -> bool {
        use crate::tuning::crowd::SEAM;

        let p = plan(f);
        from.iter().zip(to).zip(clusters(f)).all(|((&a, &b), cells)| {
            let a = Part { at: a.at + base, ..a };
            let b = Part { at: b.at + next_base, ..b };
            // The straight root slide has already swept these unchanged parts.
            if a.turn == b.turn && (b.at - a.at - by).len() <= SEAM { return true; }
            let path = PartPath::new(a, b);
            let middle = path.at(0.5);
            let scale = path.breadth();
            let mut beside = vec![];
            cells.iter().all(|cell| {
                // Three scaled axes bound the sweep even when their blended frame leans.
                let reach = cell.reach * scale * 3f32.sqrt() + path.point_speed(cell.at) * 0.5;
                if !self.near_obstacle(middle.put(cell.at), reach) { return true; }
                path_clear(|t, half| {
                    let part = path.at(t);
                    let speed = path.point_speed(cell.at) + path.shape_speed(V(cell.reach, cell.reach, cell.reach), V::default());
                    // No grain of the patch leaves this box in the interval. If nothing is in it, none of them has to be asked.
                    let all = Bounds::around(part.put(cell.at), cell.reach * scale.larger(breadth(&part)) * 3f32.sqrt() + speed * half + GRAIN);
                    if !self.near_with(all, false, &mut beside) { return Some(true); }
                    let shut = |at: V, r: f32| self.hit_of::<true>(at, r, at, false, beside.iter().map(|&i| &self.placed[i])).is_some();
                    let mut clear = true;
                    for &i in &cell.slots {
                        if body.skin.get(i).is_some_and(|g| !g.held) { continue; }
                        let s = &p.slots[i];
                        let grain = p.grain * s.big * SKIN;
                        let at = part.put(s.at);
                        // The grain's full path in this interval stays inside this ball.
                        let around = grain * scale + path.point_speed(s.at) * half;
                        if shut(at, (around - SEAM).larger(0.)) {
                            if shut(at, (grain * breadth(&part) - SEAM).larger(0.)) { return Some(false); }
                            clear = false;
                        }
                    }
                    clear.then_some(true)
                })
            })
        })
    }

    fn stops_pose_where(&self, f: Figure, body: &Body, parts: &[Part], base: V, origin: V, bed: bool) -> bool {
        let p = plan(f);
        parts.iter().zip(clusters(f)).any(|(part, cells)| {
            let scale = breadth(part);
            cells.iter().filter(|c| self.near(Bounds::around(part.put(c.at) + base, c.reach * scale), bed))
                .flat_map(|c| &c.slots).any(|&i| {
                    let s = &p.slots[i];
                    body.skin.get(i).is_none_or(|g| g.held) &&
                        self.meets(part.put(s.at) + base, p.grain * s.big * scale * SKIN, origin, bed)
                })
        })
    }

    pub(crate) fn near_ball(&self, at: V, radius: f32) -> bool { self.near(Bounds::around(at, radius), true) }
    pub(crate) fn near_obstacle(&self, at: V, radius: f32) -> bool { self.near(Bounds::around(at, radius), false) }
    pub(crate) fn shut(&self, at: V, radius: f32) -> bool { self.meets(at, radius, at, false) }
    pub(crate) fn shut_with_floor(&self, at: V, radius: f32) -> bool { self.meets(at, radius, at, true) }

    /// The displacement that puts a probe outside the solid it meets. Ground support is asked by the caller.
    pub(crate) fn contact(&self, at: V, radius: f32, from: V) -> Option<V> { self.hit(at, radius, from, false).map(|h| h.by) }

    /// Last unblocked position before a crossing. A body already in a solid uses contact to get out.
    pub(crate) fn sweep(&self, from: V, to: V, radius: f32) -> Option<V> { self.sweep_hit(from, to, radius).map(|(p, _)| p) }

    /// The side a probe met, and where it was still free just before touching.
    pub(crate) fn sweep_hit(&self, from: V, to: V, radius: f32) -> Option<(V, V)> {
        self.sweep_probe::<false>(from, to, radius, false).map(|(at, n, _)| (at, n))
    }

    /// What one bone can meet anywhere on its way: the parts of doors and furniture beside it, in the order they stand in the room.
    /// Nothing if neither they nor a tile come near.
    pub(crate) fn beside(&self, low: V, high: V) -> Option<Vec<Placed<'a>>> {
        let by = V(GRAIN, GRAIN, GRAIN);
        let b = Bounds { low: low - by, high: high + by };
        let placed: Vec<_> = self.placed.iter().filter(|d| d.bounds.overlaps(b)).copied().collect();
        (!placed.is_empty() || self.near_tiles(b, |_, _, _| false)).then_some(placed)
    }

    /// `near_obstacle` for whoever has asked `beside` already.
    pub(crate) fn near_beside(&self, at: V, radius: f32, beside: &[Placed<'a>]) -> bool {
        let b = Bounds::around(at, radius);
        beside.iter().any(|d| d.bounds.overlaps(b)) || self.near_tiles(b, |_, _, _| false)
    }

    /// Where a probe is stopped on its way, or else how far it has to come out of what it is in. Whether it began in something is asked
    /// once for all the ways that begin there.
    pub(crate) fn stops(&self, from: V, at: V, radius: f32, beside: &[Placed<'a>], began: &std::cell::OnceCell<bool>) -> Option<V> {
        let shut = || *began.get_or_init(|| self.hit_of::<true>(from, radius, from, false, beside.iter()).is_some());
        self.sweep_beside::<false>(from, at, radius, false, beside, shut).map(|(p, n, _)| n * (p - at).dot(n).larger(0.))
            .or_else(|| self.hit_of::<false>(at, radius, from, false, beside.iter()).map(|h| h.by))
    }

    /// The hull in flight can meet the ground beneath it as well as a wall or a roof.
    pub(crate) fn sweep_with_floor(&self, from: V, to: V, radius: f32) -> Option<(V, V)> {
        self.sweep_probe::<false>(from, to, radius, true).map(|(at, n, _)| (at, n))
    }

    pub(crate) fn free_from_floor(&self, at: V, radius: f32) -> Option<V> {
        self.hit(at, radius, at, true).map(|h| h.by)
    }

    fn sweep_probe<const DEPARTS: bool>(&self, from: V, to: V, radius: f32, bed: bool) -> Option<(V, V, Surface)> {
        self.sweep_beside::<DEPARTS>(from, to, radius, bed, &self.placed, || self.meets(from, radius, from, bed))
    }

    fn sweep_beside<const DEPARTS: bool>(&self, from: V, to: V, radius: f32, bed: bool, beside: &[Placed<'a>], began: impl FnOnce() -> bool) -> Option<(V, V, Surface)> {
        if from == to { return None; }
        let bounds = Bounds::along(from, to, radius);
        let shut = |p| self.hit_of::<true>(p, radius, p, bed, beside.iter()).is_some();
        if !(beside.iter().any(|d| d.bounds.overlaps(bounds)) || self.near_tiles(bounds, |_, _, i| bed && (!self.f.lies_level(i) || bounds.low.2 < self.f.ground[i] - SOLE))) || !DEPARTS && began() { return None; }
        let mut until = Crossing { at: 1., normal: V::default(), surface: Surface::Fixed };
        let mut round = bed;
        for (x, y, i) in self.tiles(bounds) {
            if i.is_some_and(|i| self.plain(i)) { round = true; }
            self.boxes(x, y, i, |Slab { bounds: b, surface }| {
                if (!DEPARTS || !b.departing(from, to, radius))
                    && let Some(hit) = b.crosses(from, to, radius, until.at)
                { until = Crossing { surface, ..hit }; }
            });
        }
        for d in beside { until = d.crosses::<DEPARTS>(from, to, radius, until); }
        let length = (to - from).len();
        let safe = if until.at == 1. { 1. } else { (until.at - GAP / length.larger(GAP)).larger(0.) };
        if round {
            let n = (length * safe / SWEEP_STEP).ceil() as usize;
            let mut clear = from;
            for k in 1..=n {
                let mut p = from.lerp(to, k as f32 * safe / n as f32);
                if shut(p) {
                    for _ in 0..SWEEP_SPLIT {
                        let q = clear.lerp(p, 0.5);
                        if shut(q) { p = q; } else { clear = q; }
                    }
                    let (n, surface) = self.hit_of::<false>(p, radius, clear, bed, beside.iter())
                        .map_or_else(|| ((from - to).norm(), Surface::Fixed), |h| (h.by.norm(), h.surface));
                    return Some((clear, n, surface));
                }
                clear = p;
            }
        }
        (until.at < 1.).then(|| (from.lerp(to, safe), until.normal, until.surface))
    }
}

impl Floor {
    /// Whether a round probe in world space meets a wall, door, deck, roof, or furniture.
    pub fn body_shut(&self, at: V, radius: f32) -> bool { Room::around(self, at, radius).shut_with_floor(at, radius) }
}

fn rot(axis: V, a: f32) -> R {
    let (s, c) = a.sine_cosine();
    let turn = |q: V| q * c + axis.cross(q) * s + axis * (axis.dot(q) * (1. - c));
    R(turn(R::ID.0), turn(R::ID.1), turn(R::ID.2))
}

fn turn(q: Part, pivot: V, how: R) -> Part { Part { at: pivot + how.go(q.at - pivot), turn: how.then(q.turn) } }

/// The last fits, each with all that it was asked. The muscles, the crowd and the blows want the same body in the same place
/// within a step, and again at the start of the next. Nothing here is state: an answer is given again only to the same question to the bit.
#[derive(Default)]
struct Kept { fits: Vec<(Vec<u32>, Vec<Part>, u16)>, next: usize, key: Vec<u32> }
thread_local! { static KEPT: std::cell::RefCell<Kept> = std::cell::RefCell::default(); }

impl Kept {
    fn finds(&self, key: &[u32], out: &mut Vec<Part>) -> Option<u16> {
        let (_, parts, stopped) = self.fits.iter().find(|(k, _, _)| k == key)?;
        out.clone_from(parts);
        Some(*stopped)
    }
    fn keeps(&mut self, key: Vec<u32>, out: &[Part], stopped: u16) {
        if self.fits.len() < FITS_KEPT { self.fits.push((key, out.to_vec(), stopped)); return; }
        let old = &mut self.fits[self.next];
        self.next = (self.next + 1) % FITS_KEPT;
        self.key = std::mem::replace(&mut old.0, key);
        old.1.clear();
        old.1.extend_from_slice(out);
        old.2 = stopped;
    }
}

fn tell(of: impl IntoIterator<Item = f32>, key: &mut Vec<u32>) { key.extend(of.into_iter().map(f32::to_bits)); }
fn tell_part(p: &Part, key: &mut Vec<u32>) { let R(a, b, c) = p.turn; for v in [p.at, a, b, c] { tell([v.0, v.1, v.2], key); } }
/// Which grains are held, one bit for each.
fn tell_held(body: &Body, key: &mut Vec<u32>) {
    key.push(body.skin.len() as u32);
    key.extend(body.skin.chunks(32).map(|c| c.iter().enumerate().fold(0u32, |all, (i, g)| all | (g.held as u32) << i)));
}
/// Which of the things that are built once it is. The draft of a figure can be built anew, and is another one then.
fn tell_which<T>(of: &'static T, key: &mut Vec<u32>) { let at = std::ptr::from_ref(of) as usize as u64; key.extend([at as u32, (at >> 32) as u32]); }

struct Fitting<'a> { room: Room<'a>, figure: Figure, shape: &'static Shape, body: &'a Body, root: V, /// The part and grain that met something last: the next bend most often fails on the same.
    last: std::cell::Cell<(usize, usize)> }

impl<'a> Fitting<'a> {
    fn part(&self, i: usize, p: Part, joint: V) -> Option<(Hit, u16)> {
        let mut b = self.shape.bounds[i].posed(p);
        b.add(joint);
        if !self.room.near(b, true) { return None; }
        let plan = plan(self.figure);
        let stretch = p.turn.0.len().larger(p.turn.1.len()).larger(p.turn.2.len());
        let mut hit = None;
        let (mut zones, mut held_zones, mut beside) = (0, 0, vec![]);
        for c in &clusters(self.figure)[i] {
            // A patch with nothing near it has no grain that meets anything. Three scaled axes bound it even where a blended frame leans.
            let near = self.room.near_with(Bounds::around(p.put(c.at), c.reach * stretch * 3f32.sqrt() + GRAIN), true, &mut beside);
            for &k in &c.slots {
                if self.body.skin.get(k).is_some_and(|s| !s.held) { continue; }
                let s = &plan.slots[k];
                held_zones |= 1 << s.zone as u8;
                if !near { continue; }
                let at = p.put(s.at);
                if let Some(h) = self.room.hit_of::<false>(at, plan.grain * s.big * SKIN * stretch, self.root, true, beside.iter().map(|&i| &self.room.placed[i])) {
                    zones |= 1 << s.zone as u8;
                    // Of two as deep the one that comes first in the plan, whichever patch it is in.
                    let deep = h.by.len();
                    if hit.is_none_or(|(best, first): (Hit, usize)| deep > best.by.len() || deep == best.by.len() && k < first) { hit = Some((h, k)); }
                }
            }
        }
        if let Some((h, _)) = hit { return Some((h, zones)); }
        if held_zones == 0 { return None; }
        // A far part can be on the other side of a thin leaf even when it touches no grain there.
        self.room.sweep(joint, p.at, GRAIN * SKIN).map(|safe| (Hit { at: p.at, by: safe - p.at, surface: Surface::Fixed }, held_zones))
    }

    fn bone(&self, i: usize, poses: &[Part], joint: V, how: R) -> Option<(Hit, u16)> {
        let b = frame(self.figure);
        let mut best = None;
        let mut zones = 0;
        for (k, &p) in poses.iter().enumerate().filter(|&(k, _)| b.of[k] as usize == i && !self.shape.slots[k].is_empty()) {
            let p = if how == R::ID { p } else { turn(p, joint, how) };
            if let Some((h, z)) = self.part(k, p, if i == 0 { p.at } else { joint }) {
                zones |= z;
                if best.is_none_or(|q: Hit| h.by.len() > q.by.len()) { best = Some(h); }
            }
        }
        best.map(|h| (h, zones))
    }

    /// Whether `bone` would find anything at all. It stops at the first, for a bend is only asked whether it is free.
    fn bone_meets(&self, i: usize, poses: &[Part], joint: V, how: R) -> bool {
        let b = frame(self.figure);
        let lies = |k: usize| if how == R::ID { poses[k] } else { turn(poses[k], joint, how) };
        let of = |k: usize| b.of[k] as usize == i && !self.shape.slots[k].is_empty();
        let from = |p: Part| if i == 0 { p.at } else { joint };
        let (part, grain) = self.last.get();
        if of(part) && self.shape.slots[part].contains(&grain) {
            let p = lies(part);
            if self.room.near(self.shape.bounds[part].posed(p).and(from(p)), true) && self.grain_meets(p, breadth(&p), grain, self.room.placed.iter()) { return true; }
        }
        (0..poses.len()).filter(|&k| of(k)).any(|k| { let p = lies(k); self.part_meets(k, p, from(p)) })
    }

    fn grain_meets<'b>(&'b self, p: Part, stretch: f32, k: usize, placed: impl Iterator<Item = &'b Placed<'a>>) -> bool {
        let plan = plan(self.figure);
        let s = &plan.slots[k];
        self.body.skin.get(k).is_none_or(|s| s.held) && self.room.hit_of::<true>(p.put(s.at), plan.grain * s.big * SKIN * stretch, self.root, true, placed).is_some()
    }

    fn part_meets(&self, i: usize, p: Part, joint: V) -> bool {
        if !self.room.near(self.shape.bounds[i].posed(p).and(joint), true) { return false; }
        let (stretch, mut beside) = (breadth(&p), vec![]);
        for c in &clusters(self.figure)[i] {
            if !self.room.near_with(Bounds::around(p.put(c.at), c.reach * stretch * 3f32.sqrt() + GRAIN), true, &mut beside) { continue; }
            if let Some(&k) = c.slots.iter().find(|&&k| self.grain_meets(p, stretch, k, beside.iter().map(|&i| &self.room.placed[i]))) { self.last.set((i, k)); return true; }
        }
        let holds = clusters(self.figure)[i].iter().flat_map(|c| &c.slots).any(|&k| self.body.skin.get(k).is_none_or(|s| s.held));
        holds && self.room.sweep(joint, p.at, GRAIN * SKIN).is_some()
    }
}

impl Mob {
    /// The pose shared by grains, hurtboxes and muscle targets. Returns the zones stopped by the room.
    pub fn stand_on(&self, floor: &Floor, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> u16 {
        self.fit(floor, &[], &[], None, None, ahead, out, spare)
    }

    /// The contact pose in a room with furniture and doors in the state they are in now.
    pub fn stand_in(&self, world: &World, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> u16 {
        self.stand_with(&world.floor, &world.props, &world.building.leaves, world.time, ahead, out, spare)
    }

    pub(crate) fn stand_with(&self, floor: &Floor, props: &[crate::props::Prop], leaves: &[crate::doors::Leaf], time: f32, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> u16 {
        self.fit(floor, props, leaves, Some(time), None, ahead, out, spare)
    }

    /// Fit a drawn body against the door pose drawn in its frame.
    pub fn stand_at_doors(&self, world: &World, ahead: f32, doors: &dyn Fn(usize) -> DoorPose, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> u16 {
        self.fit(&world.floor, &world.props, &world.building.leaves, Some(world.time), Some(doors), ahead, out, spare)
    }

    /// Draw the accepted parts, using the same displayed room for the earlier movement.
    pub fn stand_drawn(&self, world: &World, drawn: crate::DrawnMob<'_>, doors: &dyn Fn(usize) -> DoorPose, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> u16 {
        if drawn.fitted_parts(false, out) { return 0; }
        self.wants_pose_at((drawn.at.0, drawn.at.1), out, spare);
        self.lays_lumps(drawn.ahead, out);
        self.sways(drawn.ahead, out);
        if drawn.rig_shift != V::default() && let Some(limp) = &self.limp {
            let frame = frame(self.figure());
            if limp.limbs.len() == frame.bones.len() {
                for (p, &k) in out.iter_mut().zip(&frame.of) {
                    if limp.limbs[k as usize].mass > 0. { p.at = p.at + drawn.rig_shift; }
                }
            }
        }
        self.fit_at(&world.floor, &world.props, &world.building.leaves, Some(world.time), Some(doors), drawn.at, out, spare)
    }

    fn fit(&self, floor: &Floor, props: &[crate::props::Prop], leaves: &[crate::doors::Leaf], time: Option<f32>, doors: Option<&dyn Fn(usize) -> DoorPose>, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> u16 {
        self.stand(ahead, out, spare);
        self.fit_at(floor, props, leaves, time, doors, self.pose_root(floor, ahead), out, spare)
    }

    fn fit_at(&self, floor: &Floor, props: &[crate::props::Prop], leaves: &[crate::doors::Leaf], time: Option<f32>, doors: Option<&dyn Fn(usize) -> DoorPose>, V(x, y, z): V, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> u16 {
        let rise = V(0., 0., z);
        let f = self.figure();
        let shape = shape(f);
        let mut b = Bounds::empty();
        for (i, (&p, &bounds)) in out.iter().zip(&shape.bounds).enumerate() {
            if shape.slots[i].is_empty() { continue; }
            let bounds = bounds.posed(p);
            b.add(bounds.low + rise);
            b.add(bounds.high + rise);
        }
        let room = Room::of(floor, props, leaves, time, Bounds { low: b.low - V(FIT_MARGIN, FIT_MARGIN, FIT_MARGIN), high: b.high + V(FIT_MARGIN, FIT_MARGIN, FIT_MARGIN) }, doors);
        if !room.near(b, true) { return 0; }
        let mut key = KEPT.with_borrow_mut(|k| std::mem::take(&mut k.key));
        key.clear();
        tell_which(shape, &mut key);
        tell_which(plan(f), &mut key);
        tell([x, y, z, self.h], &mut key);
        key.push(out.len() as u32);
        for p in out.iter() { tell_part(p, &mut key); }
        tell_held(&self.body, &mut key);
        let known = room.told(&mut key);
        if known && let Some(stopped) = KEPT.with_borrow(|k| k.finds(&key, out)) {
            KEPT.with_borrow_mut(|k| k.key = key);
            return stopped;
        }

        let fit = Fitting { room, figure: f, shape, body: &self.body, root: V(x, y, z + self.h), last: Default::default() };
        for p in out.iter_mut() { p.at = p.at + rise; }
        let frame = frame(f);
        let plan = plan(f);
        let mut stopped = 0;
        let mut least = f32::MAX;
        let best = &mut spare[0];
        for pass in 0..=FITS {
            let mut give = None;
            for (i, bone) in frame.bones.iter().enumerate() {
                let joint = if bone.joint.is_empty() { out[bone.lead as usize].at } else {
                    let at = |s: u16| { let s = &plan.slots[s as usize]; out[s.part as usize].put(s.at) };
                    bone.joint.iter().fold(V::default(), |p, &(a, b)| p + at(a) + at(b)) * (0.5 / bone.joint.len() as f32)
                };
                let Some((hit, z)) = fit.bone(i, out, joint, R::ID) else { continue };
                stopped |= z;
                let arm = hit.at - joint;
                let axis = arm.cross(hit.by).norm();
                let mut clear = None;
                if bone.on.is_some() {
                    let axes = [axis, R::ID.2, -R::ID.2, R::ID.0, -R::ID.0, R::ID.1, -R::ID.1];
                    let parent = &frame.bones[bone.on.unwrap()];
                    let old = gem_matter::bones::square(out[bone.lead as usize].turn);
                    let base = gem_matter::bones::square(out[parent.lead as usize].turn);
                    let (least, most) = crate::tumble::limits(bone, parent, base, old);
                    'find: for a in BENDS { for axis in axes.into_iter().filter(|a| a.len() > 0.5) {
                        let how = rot(axis, a);
                        let bend = crate::tumble::bend(bone, parent, base, how.then(old)).0;
                        if bend < least || bend > most || fit.bone_meets(i, out, joint, how) { continue; }
                        clear = Some(how);
                        break 'find;
                    } }
                }
                if let Some(how) = clear {
                    for (p, &k) in out.iter_mut().zip(&frame.of) {
                        let mut k = k as usize;
                        while k > i { let Some(on) = frame.bones[k].on else { break }; k = on; }
                        if k == i { *p = turn(*p, joint, how); }
                    }
                } else if give.is_none_or(|by: V| hit.by.len() > by.len()) { give = Some(hit.by); }
            }
            let Some(by) = give else { break };
            let depth = by.len();
            if depth < least { least = depth; best.clone_from(out); }
            if pass == FITS { out.clone_from(best); break; }
            for p in out.iter_mut() { p.at = p.at + by + by.norm() * GAP; }
        }
        for p in out.iter_mut() { p.at = p.at - rise; }
        let stopped = stopped & ((1 << Zone::COUNT) - 1);
        // What it met outside the window is not in the key.
        let known = known && fit.room.tile_boxes.as_ref().is_some_and(|c| !c.strayed.get());
        KEPT.with_borrow_mut(|k| if known { k.keeps(key, out, stopped) } else { k.key = key });
        stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::ThingKind;

    #[test]
    fn a_sliding_guards_attached_grains_stop_at_the_wall() {
        let mut world = World::lab(5);
        world.mobs.clear();
        world.floor.things.clear();
        world.props.clear();
        world.floor.ceil.fill(crate::land::SKY);
        for y in 5..=7 {
            for x in 7..=11 {
                let i = world.floor.idx(x as f32 + 0.5, y as f32 + 0.5);
                world.floor.tiles[i] = crate::map::Tile::Floor;
            }
        }
        let wall = world.floor.idx(10.5, 6.5);
        world.floor.tiles[wall] = crate::map::Tile::Wall;
        world.lab_guard(8.7, 6.5, false);
        let guard = &world.mobs[0];
        let root = V(guard.x, guard.y, 0.);
        let base = V(0., 0., world.floor.ground_at(guard.x, guard.y));
        let mut pose = vec![];
        guard.stand_in(&world, 1., &mut pose, &mut [vec![], vec![]]);
        let room = Room::around_world(&world, root + V(0.5, 0., 0.5), 2.);
        let f = guard.figure();
        let full = V(1.55, 0., 0.);
        assert!(!room.stops_pose(f, &guard.body, &pose, base, root));
        let clear = room.translation_room(f, &guard.body, &pose, base, full);
        assert!(clear > 0. && clear < 1., "the wall stopped the guard at {clear}");
        assert!(!room.stops_pose(f, &guard.body, &pose, base + full * clear, root + full * clear));
        assert!(room.stops_pose(f, &guard.body, &pose, base + full, root + full));
    }

    #[test]
    fn a_refitted_limb_cannot_turn_through_a_wall_between_clear_poses() {
        let mut world = World::lab(5);
        world.floor.things.clear();
        world.props.clear();
        world.floor.ceil.fill(crate::land::SKY);
        for y in 4..=8 {
            for x in 7..=11 {
                let i = world.floor.idx(x as f32 + 0.5, y as f32 + 0.5);
                world.floor.tiles[i] = crate::map::Tile::Floor;
            }
        }
        let wall = world.floor.idx(10.5, 6.5);
        world.floor.tiles[wall] = crate::map::Tile::Wall;
        world.lab_guard(8.7, 6.5, false);
        let f = world.mobs.last().unwrap().figure();
        let p = plan(f);
        let reach = |local: V| local.0.hypotenuse(local.1);
        // Isolate a held place of the real figure so another limb cannot produce the rejection.
        let (i, s) = p.slots.iter().enumerate().max_by(|(_, a), (_, b)| reach(a.at).against(&reach(b.at))).unwrap();
        let arm = reach(s.at);
        let radius = p.grain * s.big * SKIN;
        assert!(arm > 4. * radius);
        let mut body = Body::of(f, false, 0);
        body.skin[i].held = true;
        let k = s.part as usize;
        let facing = -s.at.1.arctangent2(s.at.0);
        let turn = std::f32::consts::FRAC_PI_3;
        let origin = V(10. - 0.75 * arm, 6.5, 1. - s.at.2);
        let (mut from, mut to) = (vec![Part::default(); p.parts], vec![Part::default(); p.parts]);
        from[k] = Part { at: origin, turn: yaw(facing - turn) };
        to[k] = Part { at: origin, turn: yaw(facing + turn) };
        let room = Room::around_world(&world, origin, 2. * arm + 1.);
        let still = V::default();
        assert!(!room.stops_pose(f, &body, &from, still, origin));
        assert!(!room.stops_pose(f, &body, &to, still, origin));
        assert!(room.sweep(from[k].put(s.at), to[k].put(s.at), radius).is_none());
        assert!(room.shut(PartPath::new(from[k], to[k]).at(0.5).put(s.at), radius));
        assert!(!room.refit_room(f, &body, &from, &to, still, still, still));

        let away = V(-arm, 0., 0.);
        assert!(room.refit_room(f, &body, &from, &to, away, away, still));
        body.skin[i].held = false;
        assert!(room.refit_room(f, &body, &from, &to, still, still, still));
    }

    #[test]
    fn a_fit_that_is_kept_is_the_one_that_would_be_made_now() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.floor.things.clear();
        w.props.clear();
        w.lab_guard(9.75, 6.5, false);
        let wall = w.floor.idx(10.5, 6.5);
        w.floor.tiles[wall] = crate::map::Tile::Wall;
        let fit = |w: &World| {
            let mut out = vec![];
            let stopped = w.mobs[0].stand_in(w, 1., &mut out, &mut Default::default());
            (out.iter().map(|p| format!("{p:?}")).collect::<Vec<_>>(), stopped)
        };
        let how_many = || KEPT.with_borrow(|k| k.fits.len());
        let mut asks = |what: &str, change: &mut dyn FnMut(&mut World)| {
            change(&mut w);
            let kept = fit(&w);
            let n = how_many();
            assert!(n > 0 && fit(&w) == kept && how_many() == n, "{what}: the same question was worked out twice");
            // What was fitted before each change is still kept here, and is not to be taken for this.
            let all = KEPT.with_borrow_mut(std::mem::take);
            assert_eq!(fit(&w), kept, "{what}: another fit was given for it");
            KEPT.set(all);
            kept
        };
        let beside = asks("a wall", &mut |_| {});
        assert!(beside.1 != 0, "the guard does not touch the wall");
        assert!(asks("a wall gone", &mut |w| w.floor.tiles[wall] = crate::map::Tile::Floor) != beside);
        let mut thing = 0;
        let crated = asks("a crate", &mut |w| thing = w.lab_rest(ThingKind::Crate, 10.2, 6.5));
        assert!(asks("a crate with no grains", &mut |w| w.lab_lacks(thing, |_| true)) != crated);
        asks("a deck", &mut |w| { w.floor.lay_deck(wall, 1., gem_matter::Stuff::Wood, 1); });
        asks("a low roof", &mut |w| w.floor.ceil[wall] = 0.7);
        asks("high ground", &mut |w| w.floor.ground[wall] = 0.3);
        asks("a wall again", &mut |w| w.floor.tiles[wall] = crate::map::Tile::Wall);
        asks("a body that lost half", &mut |w| for g in w.mobs[0].body.skin.iter_mut().step_by(2) { g.held = false; });
    }

    #[test]
    fn a_zero_width_sweep_crosses_the_inside_of_a_thin_solid() {
        let face = Bounds { low: V(1., 0., 0.), high: V(1.05, 2., 2.) };
        let hit = face.crosses(V(0., 1., 1.), V(2., 1., 1.), 0., 1.).expect("stone is in the line");
        assert_eq!(hit.at, 0.5);
        assert!(face.crosses(V(0., 0., 1.), V(2., 0., 1.), 0., 1.).is_none(), "grazes an edge");
        assert!(face.crosses(V(0., 1., 1.), V(2., 1., 1.), 0., 0.25).is_none(), "a nearer contact limits the ray");
    }

    #[test]
    fn a_pushed_grain_can_leave_the_near_face_but_cannot_cross_the_wall() {
        let mut w = World::lab(5);
        let i = w.floor.idx(10.5, 6.5);
        w.floor.tiles[i] = crate::map::Tile::Wall;
        let from = V(9.96, 6.5, 1.);
        let r = 0.06;
        let room = Room::around(&w.floor, from, 3.);
        assert!(room.shut(from, r), "the grain starts partly in stone");
        let free = V(9.50, 6.5, 1.);
        let beyond = V(11.50, 6.5, 1.);
        assert!(room.sweep_probe::<true>(from, free, r, false).is_none());
        assert_eq!(room.sweep_probe::<true>(from, beyond, r, false).map(|p| p.0), Some(from));
    }

    #[test]
    fn the_sky_is_clear_above_the_wall_and_roof() {
        let mut w = World::lab(5);
        let f = &mut w.floor;
        f.depth = 0;
        f.ceil.fill(crate::land::SKY);
        f.over = vec![0.; f.tiles.len()];
        let wall = f.idx(10.5, 6.5);
        let roof = f.idx(10.5, 7.5);
        f.tiles[wall] = crate::map::Tile::Wall;
        (f.ceil[wall], f.ceil[roof], f.over[roof]) = (2., 2., 3.);
        let at = V(10.5, 6.5, 2.);
        let floor = Room::around(f, at, 3.);
        for (y, h, meet) in [(6.5, 1., true), (6.5, 2.2, false), (7.5, 1., false), (7.5, 2.5, true), (7.5, 3.2, false)] {
            let from = V(9.5, y, h);
            let to = V(11.5, y, h);
            assert_eq!(floor.sweep(from, to, 0.06).is_some(), meet, "height {h} along row {y}");
        }
    }

    #[test]
    fn a_glancing_limb_keeps_its_motion_along_the_wall() {
        let mut w = World::lab(5);
        let i = w.floor.idx(10.5, 6.5);
        w.floor.tiles[i] = crate::map::Tile::Wall;
        let (from, to) = (V(9.5, 6.1, 1.), V(10.5, 6.9, 1.));
        let room = Room::around_world(&w, from, 2.);
        let (at, normal) = room.sweep_hit(from, to, 0.05).expect("the probe must hit the wall");
        assert!(normal.0 < -0.999 && normal.1.abs() < 1e-5, "a side hit at {at:?} has normal {normal:?}");
        let slide = to + normal * (at - to).dot(normal);
        assert!(slide.1 == to.1 && !room.shut(slide, 0.05), "it should slide to {slide:?} without sinking into the wall");
    }

    #[test]
    fn a_probe_cannot_skip_a_leaf_on_high_ground() {
        let mut w = World::lab(5);
        w.lab_leaf(9., 7.);
        w.floor.ground.fill(2.);
        w.floor.ceil.fill(5.);
        let door = w.floor.doors.last().unwrap();
        let (x, y) = door.center();
        let a = V(x - 0.6, y, 3.);
        let b = V(x + 0.6, y, 3.);
        let room = Room::around_world(&w, a.lerp(b, 0.5), 1.5);
        assert!(!room.shut(a, 0.03) && !room.shut(b, 0.03));
        let p = room.sweep(a, b, 0.03).expect("a leaf stops it between the two poses");
        assert!(p.0 < x && !room.shut(p, 0.03), "it stops at {p:?} before the leaf");
    }

    #[test]
    fn the_drawn_grate_leaves_clearance_below_its_rising_edge() {
        let mut w = World::lab(5);
        w.lab_leaf(9., 7.);
        let door = &mut w.floor.doors[0];
        (door.barred, door.broken, door.open, door.grate_until) = (false, true, 1., w.time + 1.);
        let (x, y) = door.center();
        let room = Room::around_world(&w, V(x, y, 1.), 2.5);
        let point = room.placed.iter().filter(|p| p.figure == Figure::Grate).flat_map(|p| {
            let plan = plan(p.figure);
            p.grains.cells.iter().map(move |&(_, i)| p.part.put(plan.slots[i].at))
        }).find(|at| (0.2..0.6).contains(&at.2)).expect("a grain in the lower part of the grate");
        assert!(room.shut(point, 0.02));

        let picture = Room::around_world_doors(&w, V(x, y, 1.), 2.5, Some(&|_| DoorPose {
            open: 1., ground: 0.35, grate: 0.5,
        }));
        assert!(!picture.shut(point, 0.02));
        assert!(picture.shut(point + V(0., 0., 0.35 + DOOR_H * 0.5), 0.02));
    }

    #[test]
    fn a_hole_in_furniture_leaves_room_for_a_limb() {
        let mut w = World::lab(5);
        let point = V(9.5, 6.5, 0.4);
        let i = w.lab_rest(ThingKind::Crate, point.0, point.1);
        let room = Room::around_world(&w, point, 1.);
        assert!(room.shut(point, 0.4), "the crate is solid");
        w.lab_lacks(i, |_| true);
        let room = Room::around_world(&w, point, 1.);
        assert!(!room.shut(point, 0.4), "the lost wood no longer stops a limb");
    }

    #[test]
    fn a_probe_catches_a_decks_edge_without_passing_over_it() {
        let mut w = World::lab(5);
        let i = w.floor.idx(10.5, 6.5);
        w.floor.lay_deck(i, 2., gem_matter::Stuff::Wood, 1);
        let a = V(9.8, 6.5, 1.9);
        let b = V(11.2, 6.5, 1.9);
        let room = Room::around_world(&w, a.lerp(b, 0.5), 1.5);
        let p = room.sweep(a, b, 0.03).expect("the side of the deck stops it");
        assert!(p.0 < 10. && !room.shut(p, 0.03), "it stops at {p:?} before the deck");
    }
}
