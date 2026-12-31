//! Getting about: distance fields for pursuit and sound, straight lines for light, and circles sliding along walls.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::heights::{CLIMB, Feet, HEAD, NOWHERE};
use crate::map::{Floor, OPAQUE, ROUND, ROUND_R, SOLID};
use std::sync::Arc;

pub const FAR: u16 = u16::MAX;

/// A distance field over the tile grid. One breadth-first pass answers "how far, and which way" for every body chasing
/// the same target, so a floor full of pursuers costs one search. Buffers are reused; nothing allocates.
#[derive(Default, Clone)]
pub struct Field { pub d: Vec<u16>, q: Vec<u32>, w: usize, /// Where feet can go, on a floor where that is not everywhere. Sound has none.
    pub feet: Option<Arc<Feet>>, /// For every tile, across which of its four sides the open leaf of a door comes to stand: see `doors::leaves_across`. Sound has none.
    /// For somebody broad it is also where they would have to squeeze: see `broadens`.
    leaves: Vec<u8> }
/// Only the tile it was last filled from. All the rest follows from that, the walls and the heights, which `rebuild` asks
/// again whenever a way opens or shuts: see `again`.
impl crate::pack::Pack for Field {
    fn put(&self, o: &mut crate::pack::Out) { let Field { d: _, q, w: _, feet: _, leaves: _ } = self; Source { tile: q.first().copied().unwrap_or(0) }.put(o); }
    fn get(i: &mut crate::pack::In) -> Option<Field> { let Source { tile } = Source::get(i)?; Some(Field { d: vec![], q: vec![tile], w: 0, feet: None, leaves: vec![] }) }
    fn shape(s: &mut crate::pack::Shape) { Source::shape(s); }
}
struct Source { tile: u32 }
crate::pack::pack!(Source { tile });

impl Field {
    /// For whoever walks: a way goes round the leaf of a door, and through its place only where there is no other.
    pub fn new(f: &Floor) -> Self { Field { leaves: crate::doors::leaves_across(f), ..Field::plain(f) } }
    /// For what no leaf turns aside: sound, and laying out a floor.
    pub fn plain(f: &Floor) -> Self { let n = (f.w * f.h) as usize; Field { d: vec![FAR; n], q: vec![0; n], w: f.w as usize, feet: Feet::of(f), leaves: vec![] } }
    /// Whether a leaf comes to stand between that place and the next one on this side. None does on a deck.
    fn leaf(&self, place: usize, side: usize) -> bool { self.leaves.get(place).is_some_and(|l| l >> side & 1 != 0) }
    /// Makes it one for somebody whose shoulders are broader than a tile. Where furniture leaves a gap of a single tile, their way
    /// goes through it only if there is no other. To be done before it is filled.
    pub(crate) fn broadens(&mut self, f: &Floor, walk: &[bool]) {
        self.leaves = crate::doors::leaves_across(f);
        self.leaves.resize(f.tiles.len(), 0);
        for i in (0..f.tiles.len()).filter(|&i| !walk[i] && f.room_at[i] >= 0) {
            for (side, (dx, dy)) in crate::heights::WAYS.iter().enumerate() {
                let next = |i: usize, dx: i32, dy: i32| (i as i32 + dx + dy * f.w) as usize;
                let j = next(i, *dx, *dy);
                if walk[j] || f.room_at[j] != f.room_at[i] { continue; }
                // What lies beside that step on its left and on its right.
                let beside = [1, -1].map(|s| [i, j].map(|k| next(k, dy * s, dx * s)));
                let tight = beside.iter().all(|b| b.iter().any(|&k| walk[k])) && beside.iter().flatten().any(|&k| walk[k] && f.tiles[k].open());
                if tight { self.leaves[i] |= 1 << side; }
            }
        }
    }
    /// One that has just been read is filled as it was, if what it says still `holds`. If not, whoever wants it fills it first.
    pub(crate) fn again(&mut self, f: &Floor, blocked: &[bool], holds: bool) { self.again_as(Field::new(f), blocked, holds); }
    /// The same for the way of somebody broad.
    pub(crate) fn again_broad(&mut self, f: &Floor, walk: &[bool], blocked: &[bool], holds: bool) {
        let mut made = Field::new(f);
        made.broadens(f, walk);
        self.again_as(made, blocked, holds);
    }
    fn again_as(&mut self, made: Field, blocked: &[bool], holds: bool) {
        let from = self.q.first().copied().unwrap_or(0) as usize;
        *self = made;
        self.q[0] = from as u32;
        if holds { self.flood((from % self.w) as f32 + 0.5, (from / self.w) as f32 + 0.5, blocked, FAR - 1); }
    }

    /// From the ground of the tile there. The source is always allowed. A floor's outer ring is always solid, so neighbours stay in range.
    pub fn flood(&mut self, x: f32, y: f32, blocked: &[bool], limit: u16) {
        let s = y.floor() as usize * self.w + x.floor() as usize;
        self.flood_from(s, blocked, limit);
    }
    /// The same from a place, which may be a deck: see `Floor::place`.
    pub fn flood_from(&mut self, s: usize, blocked: &[bool], limit: u16) {
        // Decks come and go.
        if let Some(feet) = &self.feet && feet.ways.len() != self.d.len() { self.d.resize(feet.ways.len(), FAR); self.q.resize(feet.ways.len(), 0); }
        self.d.fill(FAR);
        if s >= self.d.len() || self.w == 0 { return; }
        self.d[s] = 0;
        self.q[0] = s as u32;
        let (mut head, mut tail) = (0, 1);
        loop {
            while head < tail {
                let i = self.q[head] as usize;
                head += 1;
                let n = self.d[i] + 1;
                if n > limit { break; }
                for side in 0..4 { if !self.leaf(i, side) && let Some(j) = self.free(i, side, blocked) { self.d[j] = n; self.q[tail] = j as u32; tail += 1; } }
            }
            // What lies behind a leaf and nowhere else is still reached, past the leaf.
            head = tail;
            for i in 0..self.leaves.len() {
                if self.leaves[i] == 0 || self.d[i] >= limit { continue; }
                for side in 0..4 { if self.leaf(i, side) && let Some(j) = self.free(i, side, blocked) { self.d[j] = self.d[i] + 1; self.q[tail] = j as u32; tail += 1; } }
            }
            if head == tail { return; }
        }
    }
    /// The place on this side of one, if feet get there and it has no number yet. Walking leads there and back alike, so it does not
    /// matter that this goes from the end to the beginning. What stands on the ground is not in the way on a deck over it.
    fn free(&self, i: usize, side: usize, blocked: &[bool]) -> Option<usize> {
        let j = match &self.feet {
            Some(feet) => Some(feet.ways[i][side]).filter(|j| *j != NOWHERE)? as usize,
            None => [i + 1, i.wrapping_sub(1), i + self.w, i.wrapping_sub(self.w)][side],
        };
        let shut = if self.feet.is_some() { blocked.get(j).copied().unwrap_or(false) } else { j >= self.d.len() || blocked[j] };
        (!shut && self.d[j] == FAR).then_some(j)
    }

    pub fn at(&self, x: f32, y: f32) -> u16 {
        if x < 0. || y < 0. { return FAR; }
        self.at_place(y as usize * self.w + x as usize)
    }
    pub fn at_place(&self, place: usize) -> u16 { self.d.get(place).copied().unwrap_or(FAR) }

    /// The next tile centre downhill (or uphill) from the ground here. Cuts corners only where both sides are clear.
    pub fn step(&self, x: f32, y: f32, up: bool) -> Option<(f32, f32)> { self.step_from((y.floor() as i32 * self.w as i32 + x.floor() as i32) as usize, up).map(|s| s.0) }
    /// The same from a place, and which place that centre is.
    pub fn step_from(&self, place: usize, up: bool) -> Option<((f32, f32), usize)> {
        let w = self.w as i32;
        let tile = self.feet.as_ref().map_or(place, |f| f.tile_of(place)) as i32;
        let (tx, ty) = (tile % w, tile / w);
        // Where a way of eight leads, and how far that is.
        let get = |dx: i32, dy: i32| -> (u16, usize) {
            let to = match &self.feet { Some(f) => f.leads(place, dx, dy), None => Some((place as i32 + dy * w + dx) as usize) };
            to.and_then(|to| Some((*self.d.get(to)?, to))).unwrap_or((FAR, 0))
        };
        let here = get(0, 0).0;
        let mut best = if up && here == FAR { -1 } else { here as i32 };
        let mut to = None;
        // The sides of a tile are numbered as in `heights::WAYS`. A step to a corner goes by four of them.
        let side = |dx: i32, dy: i32| if dx != 0 { (dx < 0) as usize } else { 2 + (dy < 0) as usize };
        let leaf = |x: i32, y: i32, dx: i32, dy: i32| place as i32 == tile && self.leaf((tile + y * w + x) as usize, side(dx, dy));
        let crosses = |dx: i32, dy: i32| if dx == 0 || dy == 0 { leaf(0, 0, dx, dy) } else { leaf(0, 0, dx, 0) || leaf(0, 0, 0, dy) || leaf(dx, 0, 0, dy) || leaf(0, dy, dx, 0) };
        // Past a leaf only where nothing else leads on. Nobody runs away into one.
        for past in [false, true] { if past && (up || to.is_some()) { break; } for dy in -1..=1 { for dx in -1..=1 {
            let (v, at) = get(dx, dy);
            if (dx, dy) != (0, 0) && crosses(dx, dy) && !(past && (dx == 0 || dy == 0)) { continue; }
            if v == FAR || dx == 0 && dy == 0 || dx != 0 && dy != 0 && (get(dx, 0).0 == FAR || get(0, dy).0 == FAR) { continue; }
            if if up { v as i32 > best } else { (v as i32) < best } { best = v as i32; to = Some((((tx + dx) as f32 + 0.5, (ty + dy) as f32 + 0.5), at)); }
        } } }
        to
    }
}

/// A point in space: x, y, and how high.
pub type Point = (f32, f32, f32);
/// The height of feet that are not on anything: neither ground nor roof stops them.
pub const NO_FEET: f32 = f32::NAN;
/// How high a line of sight or a blow is taken to be over the ground when nobody says.
pub const WAIST: f32 = 0.9;

/// How far a ball flies from (x, y) along `angle` before a wall or a shut door stops it, at most `reach`. It goes level, at the
/// height of whoever stands there: `flight` is the same for one that does not.
pub fn ray(f: &Floor, x: f32, y: f32, angle: f32, reach: f32) -> f32 { flight(f, (x, y, if f.tall { f.ground_at(x, y) + WAIST } else { 0. }), angle, 0., reach) }

/// The same from a point in space, climbing `tilt` for each tile. Where there are levels, ground and ceiling stop it too.
pub fn flight(f: &Floor, from: Point, angle: f32, tilt: f32, reach: f32) -> f32 {
    let (dy, dx) = angle.sine_cosine();
    flies::<false>(f, None, from, (dx, dy, tilt), reach).line()
}

pub(crate) struct Flight {
    pub wall: f32, pub stone: Option<(f32, usize, usize)>, ground: Option<f32>,
    pub slope: Option<f32>, pub roof: Option<crate::pieces::RoofHit>, pub bore_end: bool, deck: Option<(usize, f32)>,
}
impl Flight {
    pub fn line(&self) -> f32 { self.ground.map_or(self.wall, |g| g.smaller(self.wall)) }
}

/// A deck struck before anything else along an upward line.
pub(crate) fn deck_ahead(f: &Floor, from: Point, angle: f32, tilt: f32, reach: f32) -> Option<(usize, f32)> {
    let (dy, dx) = angle.sine_cosine();
    flies::<false>(f, None, from, (dx, dy, tilt), reach).deck
}

/// A line whose tip can pass through a cut in a wall.
pub(crate) fn shot(f: &Floor, from: Point, way: Point, reach: f32) -> Flight { flies::<true>(f, None, from, way, reach) }

/// Player projectiles can meet a surveyed roof from the floor above it.
pub(crate) fn shot_in(world: &crate::World, from: Point, way: Point, reach: f32) -> Flight {
    flies::<true>(&world.floor, Some(world), from, way, reach)
}

fn flies<const GRAINS: bool>(f: &Floor, world: Option<&crate::World>, from: Point, way: Point, reach: f32) -> Flight {
    let (x, y, z) = from;
    let (dx, dy, tilt) = way;
    let (mut tx, mut ty) = (x.floor() as i32, y.floor() as i32);
    let start = (tx, ty);
    let (ix, iy) = ((1. / dx).abs().smaller(1e9), (1. / dy).abs().smaller(1e9));
    let mut nx = if GRAINS && dx == 0. { f32::INFINITY } else { (if dx > 0. { tx as f32 + 1. - x } else { x - tx as f32 }) * ix };
    let mut ny = if GRAINS && dy == 0. { f32::INFINITY } else { (if dy > 0. { ty as f32 + 1. - y } else { y - ty as f32 }) * iy };
    let (a, v) = ([x, y, z], [dx, dy, tilt]);
    let (mut was, mut ground, mut slope, mut deck, mut roof) = (0., None, None, None, None);
    let mut bore_end = false;
    loop {
        if tx < 0 || ty < 0 || tx >= f.w || ty >= f.h { return Flight { wall: was, stone: None, ground, slope, roof, deck, bore_end }; }
        let i = (ty * f.w + tx) as usize;
        let d = nx.smaller(ny);
        let to = d.smaller(reach);
        let solid = (GRAINS || (tx, ty) != start) && f.flags[i] & OPAQUE != 0;
        let stone = if GRAINS {
            let w = f.walls.at(tx, ty);
            if solid && !admits(f, i, w, a, v, (was, to)) { return Flight { wall: was, stone: None, ground, slope, roof, deck, bore_end }; }
            w.and_then(|w| crate::masonry::stops_in(f, w, a, v, (was, to)))
        } else {
            if solid { return Flight { wall: was, stone: None, ground, slope, roof, deck, bore_end }; }
            None
        };
        // Same-level aim can pass a level plane, but the ball still has to clear every natural slope before the wall.
        let near_roof = GRAINS && ((z + tilt * was).larger(z + tilt * to) >= f.ceil[i] - crate::masonry::SUPPORT_DEPTH as f32 * gem_matter::GRAIN
            || f.walls.has_support_record(i));
        if ground.is_none() || GRAINS && slope.is_none() && f.slopes(i) {
            let bore = world.filter(|_| tilt < 0. && z + tilt * to <= f.bed(i) + RAY_CLEARANCE)
                .and_then(|w| w.exposed_bore_roof(i));
            if d >= reach && let Some(bore) = &bore {
                bore_end = bore.exposes(x + dx * reach, y + dy * reach);
            }
            if bore.is_some() || f.tall || near_roof || f.walls.paving_cut_at(i) {
                let surface = meets(f, i, from, way, was, stone.map_or(to, |s| s.0), near_roof, bore.as_ref());
                if ground.is_none() { (deck, roof) = (surface.deck, surface.roof); }
                ground = ground.or(surface.line);
                slope = slope.or(surface.slope);
                if !GRAINS && ground.is_some() { return Flight { wall: to, stone: None, ground, slope, roof, deck, bore_end }; }
            }
        }
        if let Some(hit) = stone { return Flight { wall: hit.0, stone, ground, slope, roof, deck, bore_end }; }
        if d >= reach { return Flight { wall: reach, stone: None, ground, slope, roof, deck, bore_end }; }
        was = d;
        if nx < ny { nx += ix; tx += if dx > 0. { 1 } else { -1 }; } else { ny += iy; ty += if dy > 0. { 1 } else { -1 }; }
    }
}

/// A coarse wall can admit a line once its edited material can answer for the space.
fn admits(f: &Floor, i: usize, w: Option<&crate::masonry::Wall>, a: [f32; 3], v: [f32; 3], (from, to): (f32, f32)) -> bool {
    f.door_at[i] < 0 && w.is_some_and(|w| {
        let z = |t| a[2] + v[2] * t;
        f.walls.bitten(w) && z(from).smaller(z(to)) >= w.lo && z(from).larger(z(to)) < w.hi
    })
}

/// Clearance allowed when a line just touches a surface.
const RAY_CLEARANCE: f32 = 1e-3;

#[derive(Default)]
struct SurfaceHit { line: Option<f32>, slope: Option<f32>, roof: Option<crate::pieces::RoofHit>, deck: Option<(usize, f32)> }

/// Where a line meets the ground or the ceiling of one tile, between `from` and `to` along it.
fn meets(f: &Floor, i: usize, a: Point, v: Point, from: f32, to: f32, near_roof: bool, bore: Option<&crate::breach::BoreRoof>) -> SurfaceHit {
    if i >= f.tiles.len() || !f.tiles[i].open() { return SurfaceHit::default(); }
    let z = |k: f32| a.2 + v.2 * k;
    // The first place along it that is under so high a ground, or over so high a roof.
    let first = |at: f32, h: f32, over: bool, to: f32| {
        let bad = |k: f32| if over { z(k) > h + RAY_CLEARANCE } else { z(k) < h - RAY_CLEARANCE };
        if bad(at) { Some(at) } else if bad(to) { Some((h - a.2) / v.2) } else { None }
    };
    let chipped = f.walls.paving_cut_at(i);
    let pockets = bore.is_some() || f.bore_has_pockets(i) || f.shaft_port(i, false).is_some() || f.shaft_port(i, true).is_some();
    // Twice the paving lattice includes the boundaries of both the 24- and 16-column surfaces.
    const SHARED_GRID: i32 = 2 * crate::paving::TILE;
    const _: () = assert!(SHARED_GRID % crate::land::BORE_GRID == 0);
    let grid = match (chipped, pockets) {
        (true, true) => SHARED_GRID,
        (true, false) => crate::paving::TILE,
        (false, true) => crate::land::BORE_GRID,
        (false, false) => 0,
    };
    let shaped = f.cap_shaped(i);
    let laid = near_roof.then(|| f.laid_roof_ray(i, [a.0, a.1, a.2], [v.0, v.1, v.2], (from, to))).flatten();
    let roof_hit = laid.as_ref().and_then(|r| r.hit);
    let top = laid.and_then(|r| r.top);
    let roof = if let Some(h) = top {
        let backing = (!f.is_land()).then(|| first(from, h, true, to)).flatten().filter(|&t| {
            f.shaft_port(i, true).is_none_or(|p| !p.contains(a.0 + v.0 * t, a.1 + v.1 * t))
        });
        [roof_hit.map(|r| r.along), backing].into_iter().flatten().reduce(Alike::smaller)
    } else if shaped {
        let (near, far) = (z(from), z(to));
        if near.larger(far) <= f.ceil[i] + RAY_CLEARANCE || near.smaller(far) >= f.over[i] { None }
        else {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            f.roof_pieces(x, y).into_iter().filter(|p| p.from[2] >= f.ceil[i]).filter_map(|p| {
                crate::masonry::box_span([a.0, a.1, a.2], [v.0, v.1, v.2], (p.from, p.to), (from, to)).map(|hit| hit.0)
            }).reduce(Alike::smaller)
        }
    } else if grid > 0 { None } else { first(from, f.ceil[i], true, to) };
    let mut slope = None;
    let mut bore_hit = None;
    let ground = if grid > 0 { cut_planes(f, i, a, v, from..to, grid, |x, y, at, end| {
        let floor = if let Some(bore) = bore.filter(|b| b.exposes(x, y)) {
            bore_hit = bore.shot([a.0, a.1, a.2], [v.0, v.1, v.2], (at, end));
            bore_hit.map(|r| r.along)
        } else { first(at, f.ground_at(x, y), false, end) };
        let above = if shaped || top.is_some() { None } else { first(at, f.ceil_at(x, y), true, end) };
        floor.into_iter().chain(above).reduce(Alike::smaller)
    }) }
    else if f.lies_level(i) { first(from, f.ground[i], false, to) }
    else if f.slopes(i) && !f.heaps.on(i) && f.steps_in(i).is_none() {
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        let corners = f.corners(x, y);
        let hit = slope_contact(corners, (a.0 - x as f32, a.1 - y as f32, a.2), v, from, to);
        if corners[1..].iter().any(|&h| h != corners[0]) { slope = hit; }
        hit
    } else {
        // Steps and ground with heaps are looked at a little at a time, from just inside.
        let n = ((to - from) * 8.).ceil().larger(1.);
        (0..n as i32).map(|k| from + (to - from) * (k as f32 + 0.5) / n).find(|&k| z(k) < f.ground_in(i, (a.0 + v.0 * k).clamp((i as i32 % f.w) as f32, (i as i32 % f.w) as f32 + 0.999) - (i as i32 % f.w) as f32, (a.1 + v.1 * k).clamp((i as i32 / f.w) as f32, (i as i32 / f.w) as f32 + 0.999) - (i as i32 / f.w) as f32) - RAY_CLEARANCE)
    };
    let deck = f.deck_over(i).and_then(|k| {
        let ((under, top), (za, zb)) = (f.deck_faces(k), (z(from), z(to)));
        if za.larger(zb) <= under + RAY_CLEARANCE || za.smaller(zb) >= top - RAY_CLEARANCE { return None; }
        let at = if za >= top { (top - a.2) / v.2 } else if za <= under { (under - a.2) / v.2 } else { from };
        Some((k, at))
    });
    let line = [roof, roof_hit.map(|r| r.along), ground, deck.map(|(_, at)| at)].into_iter().flatten().reduce(Alike::smaller);
    SurfaceHit { line, slope, roof: roof_hit.into_iter().chain(bore_hit).find(|r| line == Some(r.along)), deck: deck.filter(|&(_, at)| line == Some(at)) }
}

/// The ground is planar on either side of the same diagonal used by `rise`.
fn slope_contact(corners: [f32; 4], a: Point, v: Point, from: f32, to: f32) -> Option<f32> {
    let point = |t: f32| ((a.0 + v.0 * t).clamp(0., 1.), (a.1 + v.1 * t).clamp(0., 1.));
    let gap = |t: f32, (u, w): (f32, f32)| a.2 + v.2 * t - crate::land::rise(corners, u, w);
    let first = |at: f32, low: f32, end: f32, high: f32| {
        if low < -RAY_CLEARANCE { return Some(at); }
        if high >= -RAY_CLEARANCE { return None; }
        Some(at + (end - at) * (low / (low - high)).clamp(0., 1.))
    };
    let (near, far) = (point(from), point(to));
    let (low, high) = (gap(from, near), gap(to, far));
    let (d0, d1) = (near.0 + near.1 - 1., far.0 + far.1 - 1.);
    if d0 != 0. && d1 != 0. && (d0 < 0.) != (d1 < 0.) {
        let at = from + (to - from) * (d0 / (d0 - d1));
        let there = gap(at, point(at));
        first(from, low, at, there).or_else(|| first(at, there, to, high))
    } else { first(from, low, to, high) }
}

/// Walk the exact horizontal columns only in tiles that have cut paving or exposed rock.
fn cut_planes(f: &Floor, i: usize, a: Point, v: Point, span: std::ops::Range<f32>, grid: i32, mut first: impl FnMut(f32, f32, f32, f32) -> Option<f32>) -> Option<f32> {
    let (mut from, to) = (span.start, span.end);
    let width = 1. / grid as f32;
    let (a, v) = ([a.0, a.1], [v.0, v.1]);
    let tile = [i as i32 % f.w, i as i32 / f.w];
    let start = tile.map(|v| v * grid);
    let step = v.map(|d| if d < 0. { -1 } else { 1 });
    let mut cell = [0, 1].map(|k| {
        let p = (a[k] + v[k] * from) * grid as f32;
        (if v[k] < 0. { p.ceil() as i32 - 1 } else { p.floor() as i32 }).clamp(start[k], start[k] + grid - 1)
    });
    let cross = |k: usize, cell: i32| if v[k] == 0. { f32::INFINITY } else { ((cell + i32::from(step[k] > 0)) as f32 * width - a[k]) / v[k] };
    loop {
        let next = [0, 1].map(|k| cross(k, cell[k]));
        let exit = next[0].smaller(next[1]);
        let end = to.smaller(exit);
        if end > from {
            let [x, y] = [0, 1].map(|k| (a[k] + v[k] * ((from + end) / 2.)).clamp(tile[k] as f32, tile[k] as f32 + 0.999));
            if let Some(hit) = first(x, y, from, end) { return Some(hit); }
        }
        if exit >= to { return None; }
        for k in 0..2 { if next[k] == exit {
            cell[k] += step[k];
            if !(start[k]..start[k] + grid).contains(&cell[k]) { return None; }
        } }
        from = from.larger(exit);
    }
}

/// `sees` between two places on the ground, at the height of whoever stands there.
pub fn clear(f: &Floor, ax: f32, ay: f32, bx: f32, by: f32, props: bool) -> bool {
    let up = |x: f32, y: f32| f.ground_at(x, y) + WAIST;
    sees(f, (ax, ay, up(ax, ay)), (bx, by, up(bx, by)), props)
}

/// Whether light travels from a to b: the one question of whether a point can be seen or hit from another. A grid walk; round
/// furniture blocks by its own width when `props`. A cut wall stops the line at what is left standing.
pub fn sees(f: &Floor, a: Point, b: Point, props: bool) -> bool {
    let ((ax, ay, az), (bx, by, bz)) = (a, b);
    let (mut x, mut y) = (ax.floor() as i32, ay.floor() as i32);
    let start = (x, y);
    let (ex, ey, dx, dy) = (bx.floor() as i32, by.floor() as i32, bx - ax, by - ay);
    let (sx, sy) = (if dx > 0. { 1 } else { -1 }, if dy > 0. { 1 } else { -1 });
    let ix = if dx != 0. { (1. / dx).abs() } else { 1e9 };
    let iy = if dy != 0. { (1. / dy).abs() } else { 1e9 };
    let mut tx = if dx == 0. { 1e9 } else { (if dx > 0. { x as f32 + 1. - ax } else { ax - x as f32 }) * ix };
    let mut ty = if dy == 0. { 1e9 } else { (if dy > 0. { y as f32 + 1. - ay } else { ay - y as f32 }) * iy };
    let len2 = (dx * dx + dy * dy).larger(1e-6);
    let (a, v) = ([ax, ay, az], [dx, dy, bz - az]);
    let mut was = 0.;
    for _ in 0..128 {
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return false; }
        let i = (y * f.w + x) as usize;
        let to = tx.smaller(ty).smaller(1.);
        let end = x == ex && y == ey;
        let edited = f.walls.at(x, y).filter(|w| f.walls.bitten(w));
        if edited.is_some_and(|w| crate::masonry::stops_in(f, w, a, v, (was, to)).is_some()) { return false; }
        let traverses = (x, y) != start && !end;
        if traverses && f.flags[i] & OPAQUE != 0 && !admits(f, i, edited, a, v, (was, to)) { return false; }
        if traverses && props && f.flags[i] & ROUND != 0 {
            let (cx, cy) = (x as f32 + 0.5 - ax, y as f32 + 0.5 - ay);
            let u = (cx * dx + cy * dy) / len2;
            let (px, py) = (cx - dx * u, cy - dy * u);
            if u > 0. && u < 1. && px * px + py * py < ROUND_R * ROUND_R { return false; }
        }
        if f.tall || f.walls.paving_cut_at(i) {
            let exact = !f.walls.roof_grain_cut(i).is_empty();
            if meets(f, i, (ax, ay, az), (dx, dy, bz - az), was, to, exact, None).line.is_some() { return false; }
        }
        if end { return true; }
        was = to;
        if tx < ty { tx += ix; x += sx; } else { ty += iy; y += sy; }
    }
    false
}

/// Is a circle at (x, y) touching anything it may not stand in? Furniture is round-cornered, so bodies brush past it. It stands
/// on the ground there: `bumps_at` is for one that may not.
pub fn bumps(f: &Floor, x: f32, y: f32, r: f32, blocked: &[bool]) -> bool { bumps_at(f, (x, y, if f.tall { f.ground_at(x, y) } else { 0. }), r, HEAD, blocked) }
/// The same for a body whose feet are so high and that needs `head` over them: ground it would have to climb is a wall to it, and
/// so is a roof too low for it.
pub fn bumps_at(f: &Floor, at: Point, r: f32, head: f32, blocked: &[bool]) -> bool {
    let (x, y, z) = at;
    for ty in (y - r).floor() as i32..=(y + r).floor() as i32 { for tx in (x - r).floor() as i32..=(x + r).floor() as i32 {
        if tx < 0 || ty < 0 || tx >= f.w || ty >= f.h { return true; }
        let i = (ty * f.w + tx) as usize;
        // What stands on the ground is not in the way of whoever is on a deck over it.
        if !blocked[i] || f.deck_over(i).is_some_and(|k| { let top = f.deck_faces(k).1; top > f.ground[i] && top <= z + CLIMB + 1e-3 }) {
            if f.tall && f.walls_off(x.clamp(tx as f32, tx as f32 + 0.999), y.clamp(ty as f32, ty as f32 + 0.999), z, head) { return true; }
            continue;
        }
        if f.flags[i] & SOLID != 0 && f.flags[i] & OPAQUE == 0 && f.tiles[i].open() && (x - tx as f32 - 0.5).hypotenuse(y - ty as f32 - 0.5) > r + 0.4 { continue; }
        return true;
    } }
    false
}

/// Slides a circle along the grid. Returns the new position and whether anything stopped it.
pub fn slide(f: &Floor, x: f32, y: f32, dx: f32, dy: f32, r: f32, blocked: &[bool]) -> (f32, f32, bool) { slide_at(f, (x, y, if f.tall { f.ground_at(x, y) } else { 0. }), dx, dy, r, HEAD, blocked, false) }
/// The same from so high up. `careful`: it does not go over an edge.
pub fn slide_at(f: &Floor, at: Point, dx: f32, dy: f32, r: f32, head: f32, blocked: &[bool], careful: bool) -> (f32, f32, bool) {
    slide_at_with(f, at, dx, dy, r, head, blocked, careful, |_, to| to)
}

/// Clips each grid-approved axis step against an additional obstacle at the same height.
pub(crate) fn slide_at_with(f: &Floor, at: Point, dx: f32, dy: f32, r: f32, head: f32, blocked: &[bool], careful: bool, mut clip: impl FnMut(Point, Point) -> Point) -> (f32, f32, bool) {
    let (mut x, mut y, mut z) = at;
    let steps = (dx.abs().larger(dy.abs()) / 0.2).ceil().larger(1.);
    let (sx, sy) = (dx / steps, dy / steps);
    // Something already overlapping (a door that shut on it, furniture it was thrown into) may always squeeze out.
    // By so little that a narrower body stands clear, or by nearly all of itself, where ground went beside it: then its middle.
    let r = [r, r * 0.3].into_iter().find(|r| !bumps_at(f, at, *r, head, blocked)).unwrap_or(0.);
    let mut hit = false;
    let no = |x: f32, y: f32, z: f32| bumps_at(f, (x, y, z), r, head, blocked) || careful && f.tall && f.bears(x, y, z) < z - CLIMB - 1e-3;
    // Nobody gets further than from one side of the place to the other, whatever a save says of how fast they go.
    let turns = steps.smaller((f.w.larger(f.h) as f32 / 0.2).ceil());
    for _ in 0..turns as i32 {
        for (sx, sy) in [(sx, 0.), (0., sy)] {
            let from = (x, y, z);
            let to = (x + sx, y + sy, z);
            if no(to.0, to.1, to.2) { hit = true; continue; }
            // The clipper only changes XY. Flyers deliberately have no finite foot height.
            let accepted = if (from.0, from.1) == (to.0, to.1) { to } else { clip(from, to) };
            hit |= (accepted.0, accepted.1) != (to.0, to.1);
            (x, y) = (accepted.0, accepted.1);
        }
        // Up and down with the ground, but not off it.
        if f.tall { let g = f.bears(x, y, z); if (g - z).abs() <= CLIMB + 1e-3 { z = g; } }
    }
    (x, y, hit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{land::Soil, map::{Tile, blank}};

    /// A row of furniture with a gap of one tile straight ahead, and one of two tiles further on.
    #[test]
    fn a_broad_one_goes_round_a_gap_it_would_stick_in_unless_there_is_no_other() {
        let mut f = blank(0, 0, 9, 9, vec![]);
        for y in 0..9 { for x in 0..9 {
            let (i, inside) = (y * 9 + x, (1..8).contains(&x) && (1..8).contains(&y));
            (f.tiles[i], f.flags[i], f.room_at[i]) = if inside { (Tile::Floor, 0, 0) } else { (Tile::Wall, SOLID | OPAQUE, -1) };
        } }
        for x in [1., 2., 4., 5.] { let i = f.idx(x, 4.); f.flags[i] |= SOLID; }
        let ways = |f: &Floor| {
            let walk: Vec<bool> = f.flags.iter().map(|g| g & SOLID != 0).collect();
            let (mut slim, mut broad) = (Field::new(f), Field::new(f));
            broad.broadens(f, &walk);
            [&mut slim, &mut broad].map(|w| { w.flood(3.5, 5.5, &walk, FAR - 1); (w.at(3.5, 3.5), w.step(3.5, 3.5, false)) })
        };
        assert_eq!(ways(&f), [(2, Some((3.5, 4.5))), (8, Some((4.5, 3.5)))]);
        for x in [6., 7.] { let i = f.idx(x, 4.); f.flags[i] |= SOLID; }
        assert_eq!(ways(&f), [(2, Some((3.5, 4.5))); 2], "nothing else leads on");
    }

    /// A speed can come out of a forged save. The steps are counted, not timed.
    #[test]
    fn a_push_takes_no_more_steps_than_the_place_is_wide() {
        let mut f = blank(0, 0, 40, 9, vec![]);
        for y in 1..8 { for x in 1..39 { let i = y * 40 + x; (f.tiles[i], f.flags[i], f.room_at[i]) = (Tile::Floor, 0, 0); } }
        let walk: Vec<bool> = f.tiles.iter().map(|t| !t.open()).collect();
        let most = 2 * (40. / 0.2_f32).ceil() as u32;
        let at = (1.5, 4.5, 0.);
        for by in [1e9, 1e30, 1e37] {
            let mut asked = 0;
            let held = slide_at_with(&f, at, by, by, 0.3, HEAD, &walk, false, |from, _| {
                asked += 1;
                assert!(asked <= most, "a push of {by} tiles asks for more than {most} steps in a place 40 wide");
                from
            });
            assert_eq!(held, (1.5, 4.5, true), "what holds it at every step keeps it where it is");
        }
        // As far as there is room, and no less for being pushed harder.
        let far = slide_at(&f, at, 60., 0., 0.3, HEAD, &walk, false);
        assert!(far.2 && far.0 > 38.4, "it gets to the far wall: {far:?}");
        let harder = slide_at(&f, at, 1e9, 0., 0.3, HEAD, &walk, false);
        assert!(harder.2 && (harder.0 - far.0).abs() < 0.01 && harder.1 == far.1, "{harder:?} instead of {far:?}");
    }

    #[test]
    fn a_ray_meets_the_first_face_of_a_narrow_ridge() {
        let mut f = blank(0, 0, 5, 5, vec![]);
        f.tall = true;
        f.tiles.fill(Tile::Floor);
        f.flags.fill(0);
        f.soil = vec![Soil::Rock; f.tiles.len()];
        for (x, y) in [(3., 1.), (1., 3.)] { let i = f.idx(x, y); f.ground[i] = CLIMB; }
        let [nw, ne, sw, se] = f.corners(2, 2);
        assert!(nw == 0. && ne == sw && se == 0. && ne > 0.09, "{nw}, {ne}, {sw}, {se}");

        let z = ne * 0.96;
        let (a, b) = ((2.25, 2.25, z), (2.75, 2.75, z));
        let contact = (z / ne - 0.5) * 0.5;
        for (a, b, step) in [(a, b, 1.), (b, a, -1.)] {
            let at = shot(&f, a, (step, step, 0.), 0.5).line();
            assert!((at - contact).abs() < 1e-6, "first contact {contact}, got {at}");
            assert!(!sees(&f, a, b, false), "the ridge blocks sight");
        }
        let z = ne + 0.01;
        assert!(sees(&f, (2.25, 2.25, z), (2.75, 2.75, z), false));
    }
}
