//! What stands here: the one question about any place of a floor. `Floor::stands_at` answers for a point, `stands_in` for a
//! box, and both in pieces: each of a stuff, so big, cut and set in its own way, and the joints it has with whatever is beside
//! it. Picture, blows, weight, sound, damp and roots ask here, and hear the same of a wall that nobody has touched, out of the
//! floor itself, as of one that has been bitten, out of `Walls`.
//!
//! A line, a crack, a hole or a stone that stands out is a joint or a piece, or it is not there. How any of it is kept is nobody
//! else's business: a piece may be of any size, and its `Id` means nothing but that it is this one for as long as it stands.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::bond::{self, Flat, Is, Meet, Stone, TILE, Yard, by_tile, dice, stands_out, without};
use crate::map::{Floor, is_hung};
use crate::paving::{Cut, Lay, Still};
use crate::tuning::bond::{WAYS, Way};
use crate::tuning::lie::CELLS;
use crate::tuning::paving::BOARD;
use gem_matter::{GRAIN, Stuff};

pub use crate::bond::axis as along;

/// The ways out of a piece: the four `SIDES`, up and down.
pub const UP: usize = 4;
pub const DOWN: usize = 5;
pub(crate) fn back(d: usize) -> usize { match d { UP => DOWN, DOWN => UP, d => (d + 2) % 4 } }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id(u64);
impl Id {
    fn new(x: i32, y: i32, layer: u32, n: u32) -> Id { Id((y as u64 & 0xf_ffff) << 44 | (x as u64 & 0xf_ffff) << 24 | (layer as u64) << 20 | n as u64) }
    fn layer(self) -> u32 { (self.0 >> 20 & 15) as u32 }
    /// Nobody laid it: it is what the floor was dug into, below it, over it, beside it and off its map.
    pub fn ground(self) -> bool { matches!(self.layer(), BELOW | BORE | ABOVE | PORT_ROOF | INSIDE | OUTSIDE) }
    /// Whose stone it is, and its number there. None: it is no stone of a wall.
    pub(crate) fn stone(self) -> Option<(i32, i32, u16)> { (self.layer() == 0).then_some(((self.0 >> 24 & 0xf_ffff) as i32, (self.0 >> 44 & 0xf_ffff) as i32, self.0 as u16)) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { /// Somebody cut it and set it.
    Laid, /// A deck or a bridge.
    Slab, /// Nobody did.
    Rock, Earth }

/// One stone, brick or plank, or as much rock or earth as is told of at once. Places are the floor's own: east, south, and up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piece { pub id: Id, pub kind: Kind, pub of: Stuff, /// Its bed: the room it has in the wall, up to the middle of every joint. Beds leave no gap, and none lies over another.
    pub from: [f32; 3], pub to: [f32; 3], /// How far the stone itself stands out of its bed to each of the four `SIDES`, less than nothing being back. It counts where there is air.
    pub out: [f32; 4], /// How far round its edges are worn; what is off each corner, whose number has 1 for east, 2 for south, 4 for up; and how far it is turned, in radians.
    pub edge: f32, pub chips: [f32; 8], pub turn: f32, /// How far a flag lies over the level of its floor, and what is overhead hangs under its own; less than nothing being the other way.
    pub rise: f32, /// How much of it is whole, 0 to 1.
    pub sound: f32, /// Nothing gets it out, and it bears whatever is asked: rock and earth, until they are asked about, and walls that may not be opened.
    pub firm: bool,
    /// The two triangles of natural ground that clip the top of this geological cell.
    slope: Option<[f32; 4]> }
impl Piece {
    pub fn holds(&self, p: [f32; 3]) -> bool {
        (0..3).all(|k| p[k] >= self.from[k] && p[k] < self.to[k])
            && self.slope.is_none_or(|c| p[2] < crate::land::rise(c, p[0] - p[0].floor(), p[1] - p[1].floor()))
    }
    fn reaches(&self, from: [f32; 3], to: [f32; 3]) -> bool {
        let low = [0, 1, 2].map(|k| self.from[k].larger(from[k]));
        let high = [0, 1, 2].map(|k| self.to[k].smaller(to[k]));
        if (0..3).any(|k| low[k] >= high[k]) { return false; }
        self.slope.is_none_or(|c| {
            let [x, y] = [self.from[0].floor(), self.from[1].floor()];
            low[2] < crest(c, [low[0] - x, low[1] - y], [high[0] - x, high[1] - y])
        })
    }
    /// The midpoint of the bounds, used for ordering and inspecting pieces.
    pub fn mid(&self) -> [f32; 3] { [0, 1, 2].map(|k| (self.from[k] + self.to[k]) / 2.) }
}

/// The highest point of the two triangles within a rectangle is a corner or a crossing with their shared edge.
fn crest(c: [f32; 4], [a, b]: [f32; 2], [u, v]: [f32; 2]) -> f32 {
    let high = [[a, b], [a, v], [u, b], [u, v]].into_iter().map(|[x, y]| crate::land::rise(c, x, y)).reduce(Alike::larger).unwrap();
    let (left, right) = (a.larger(1. - v), u.smaller(1. - b));
    if left > right { return high; }
    high.larger(crate::land::rise(c, left, 1. - left)).larger(crate::land::rise(c, right, 1. - right))
}

/// Where a laid piece meets one thing on one side: a flat box in the middle of what is between them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Joint { pub of: Id, pub side: u8, /// What is there. None: air, and this is a face one can see.
    pub to: Option<Id>, pub from: [f32; 3], pub upto: [f32; 3], /// How wide it is.
    pub wide: f32, /// 0 is as good as it was laid, 1 cracked through: then it bears nothing.
    pub open: f32, /// Somebody has touched one of the two, and `open` is all there is to say. Otherwise its years are still to be asked: see `Floor::aged`.
    pub kept: bool, /// And nothing grows there any more, whatever its years would say.
    pub dead: bool }
impl Joint {
    pub fn area(&self) -> f32 { (0..3).filter(|k| *k != axis(self.side as usize)).map(|k| self.upto[k] - self.from[k]).product() }
}
/// Which way a side looks: 0 along east and west, 1 along south and north, 2 up and down.
pub fn axis(side: usize) -> usize { bond::axis(side).0 }

/// What stands in a box of the world: every piece that reaches into it, whole, and all joints of the laid ones.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Stands { pub pieces: Vec<Piece>, pub joints: Vec<Joint> }
impl Stands {
    pub fn piece(&self, id: Id) -> Option<&Piece> { self.pieces.iter().find(|p| p.id == id) }
    /// Which one a point is in. None: air.
    pub fn at(&self, p: [f32; 3]) -> Option<&Piece> { self.pieces.iter().find(|q| q.holds(p)) }
    /// All it meets, on every side.
    pub fn round(&self, id: Id) -> impl Iterator<Item = &Joint> { self.joints.iter().filter(move |j| j.of == id) }
}

/// What a piece belongs to that is no wall's: rock and earth are told of by geological cell.
const BELOW: u32 = 1;
const ABOVE: u32 = 2;
const DECK: u32 = 3;
const INSIDE: u32 = 4;
const OUTSIDE: u32 = 5;
/// And the flags of a floor, and what is laid overhead.
const FLAG: u32 = 6;
const OVER: u32 = 7;
const BORE: u32 = 8;
const PORT_ROOF: u32 = 9;
/// Further than this from its level nothing is laid of either.
const NEAR: f32 = 0.5;

/// Shot contact with the material of a roof. Height is measured from that tile's soffit.
#[derive(Clone, Copy)]
pub(crate) struct RoofHit {
    pub along: f32, pub tile: usize, pub grain: [i32; 3], pub of: Stuff,
    pub bore: Option<(crate::places::PlaceId, usize)>,
}
pub(crate) struct RoofRay { pub hit: Option<RoofHit>, pub top: Option<f32> }

/// Trace an actual laid piece on its tile's grain lattice, from either side.
pub(crate) fn laid_piece_hit(tile: usize, at: (i32, i32), base: f32, piece: &Piece,
    mut a: [f32; 3], v: [f32; 3], span: (f32, f32)) -> Option<RoofHit> {
    use crate::masonry::{box_span, grain_ray};
    a[2] -= base;
    let lattice = |p: [f32; 3]| [p[0], p[1], p[2] - base].map(|n| (n / GRAIN).round() as i32);
    let (mut lo, mut hi) = (lattice(piece.from), lattice(piece.to));
    for (k, edge) in [at.0 * TILE, at.1 * TILE].into_iter().enumerate() {
        lo[k] = lo[k].larger(edge);
        hi[k] = hi[k].smaller(edge + TILE);
    }
    if (0..3).any(|k| lo[k] >= hi[k]) { return None; }
    let bounds = (lo.map(|n| n as f32 * GRAIN), hi.map(|n| n as f32 * GRAIN));
    let span = box_span(a, v, bounds, span)?;
    let (along, grain) = grain_ray(a, v, lo, hi, span, |_| true)?;
    Some(RoofHit { along, tile, grain, of: piece.of, bore: None })
}

/// A flag, slab, joist or rib in grains, its height counted from the level it was laid to.
#[derive(Clone, Copy)]
struct Paved { from: [i32; 3], to: [i32; 3], level: f32, up: i32, of: Stuff, id: Id, chips: bool, along: Option<usize> }
impl Paved {
    fn high(&self, z: i32) -> f32 { self.level + z as f32 * GRAIN }
    fn place(&self, p: [i32; 3]) -> [f32; 3] { [p[0] as f32 * GRAIN, p[1] as f32 * GRAIN, self.high(p[2])] }
    fn over(&self, p: [f32; 3]) -> bool { (0..2).all(|k| p[k] >= self.from[k] as f32 * GRAIN && p[k] < self.to[k] as f32 * GRAIN) }
    fn piece(&self) -> Piece { Piece { id: self.id, kind: Kind::Laid, of: self.of, from: self.place(self.from), to: self.place(self.to), out: [0.; 4], edge: 0., chips: [0.; 8], turn: 0., rise: self.up as f32 * GRAIN / 4., sound: 1., firm: true, slope: None } }
    fn belongs_to(&self, s: &crate::beams::Spar) -> bool {
        let (along, across) = (s.along, 1 - s.along);
        self.along == Some(along) && self.of == s.of && self.from[2] == -s.thick
            && self.from[along] >= s.from && self.to[along] <= s.to
            && (self.from[across] + self.to[across]) / 2 == s.at
    }
    fn holds_grain(&self, p: [i32;3]) -> bool { (0..3).all(|k| (self.from[k]..self.to[k]).contains(&p[k])) }
    fn pieces(&self, f: &Floor) -> Vec<Piece> {
        let q = self.piece();
        let roof = self.id.layer() == OVER;
        if !(self.chips || roof) || !f.walls.has_paving_cuts() { return vec![q]; }
        let mut boxes = vec![(self.from, self.to)];
        for y in self.from[1].div_euclid(TILE)..=(self.to[1] - 1).div_euclid(TILE) {
            for x in self.from[0].div_euclid(TILE)..=(self.to[0] - 1).div_euclid(TILE) {
                if !f.inside(x, y) { continue; }
                let tile = (y * f.w + x) as usize;
                if self.chips {
                    for &[u, v, deep] in f.walls.paving_cut(tile, roof) {
                        let (lo, hi) = if roof { (self.from[2], self.from[2] + deep) } else { (self.to[2] - deep, self.to[2]) };
                        bond::cut_box(&mut boxes, ([u, v, lo], [u + 1, v + 1, hi]));
                    }
                }
                if roof {
                    for &g in f.walls.roof_grain_cut(tile) {
                        bond::cut_box(&mut boxes, (g, g.map(|n| n + 1)));
                    }
                    if self.from[2] < 0 {
                        for &[u, v, mask] in f.walls.support_cut(tile) {
                            for bit in 0..crate::masonry::SUPPORT_DEPTH {
                                if mask & (1 << bit) != 0 { bond::cut_box(&mut boxes, ([u, v, -bit - 1], [u + 1, v + 1, -bit])); }
                            }
                        }
                    }
                    for &[u, v, z] in f.walls.roof_top_cut(tile) {
                        if z < self.to[2] {
                            bond::cut_box(&mut boxes, ([u, v, z], [u + 1, v + 1, self.to[2]]));
                        }
                    }
                }
            }
        }
        boxes.into_iter().map(|(a, b)| Piece { from: self.place(a), to: self.place(b), ..q }).collect()
    }
}
/// What is laid on floors and overhead, for whoever asks about many tiles: every room is looked at once.
struct Paver<'a> { f: &'a Floor, rooms: gem_matter::same::Found<(i16, bool, bool), Lay<'a>>, bearers: bool }
impl<'a> Paver<'a> {
    fn new(f: &'a Floor) -> Paver<'a> { Paver { f, rooms: Default::default(), bearers: false } }
    /// All that reaches over a tile, each whole.
    fn tile(&mut self, x: i32, y: i32, roof: bool) -> Vec<Paved> {
        let f = self.f;
        if !f.inside(x, y) || !f.tiles[(y * f.w + x) as usize].open() { return vec![]; }
        let i = (y * f.w + x) as usize;
        let bearers = roof && (self.bearers || f.walls.has_support_record(i));
        let bare = roof && f.roof_bare(i);
        if roof && (bare && !bearers || f.is_land() && f.roof_was(i) >= crate::land::SKY) { return vec![]; }
        // The surface flight is laid stone by stone at each tread's physical height.
        let steps = if roof { None } else { f.steps_in(i) };
        if steps.is_some() && !f.is_land() { return vec![]; }
        let room = f.room_at[i];
        let beds = if let Some(l) = self.rooms.get(&(room, roof, bearers)) { l.beds(x, y) } else {
            let Some(l) = (if bearers { f.laid_bearers(x, y) } else { f.laid(x, y, roof) }) else { return vec![] };
            let beds = l.beds(x, y);
            if room >= 0 { self.rooms.insert((room, roof, bearers), l); }
            beds
        };
        let level = if roof { f.roof_was(i) } else { f.ground[i] };
        // Where a flag has crumbled there is only the ground.
        let pieces = beds.into_iter().filter(|b| b.still != Still::Gone && (!bare || b.beam)).map(|b| {
            // What bears hangs under the slabs, and they lie on it.
            // Boards lie on their bearers.
            let (lo, hi) = if !roof && b.beam { (-BOARD - b.thick, -BOARD) } else if !roof || b.cut != Cut::Flat { (-b.thick, 0) } else { (0, b.thick) };
            let hi = if roof && f.is_land() && b.cut == Cut::Flat {
                let grains = (f.over[i] - level) / GRAIN;
                if f.is_country() && room == crate::land::Spot::Yard as i16 { grains.round() as i32 } else { grains.ceil() as i32 }
            } else { hi };
            let level = if steps.is_some() {
                let u = (b.from[0] + b.to[0] - 2 * x * TILE) as f32 * GRAIN / 2.;
                let v = (b.from[1] + b.to[1] - 2 * y * TILE) as f32 * GRAIN / 2.;
                f.bare_in(i, u, v)
            } else { level };
            Paved { from: [b.from[0], b.from[1], lo], to: [b.to[0], b.to[1], hi], level, up: if b.cut == Cut::Flat { b.up } else { 0 }, of: b.of,
                id: Id((b.id as u64) << 24 | (if roof { OVER } else { FLAG } as u64) << 20), chips: b.cut == Cut::Flat && !b.beam, along: if let Cut::Along(k) = b.cut { Some(k as usize) } else { None } }
        });
        if !roof || !f.cap_shaped(i) { return pieces.collect(); }
        let side = crate::land::CAP_SIDE;
        let mut shaped = Vec::new();
        for b in pieces {
            if !b.chips { shaped.push(b); continue; }
            let from = [b.from[0].larger(x * TILE), b.from[1].larger(y * TILE)];
            let to = [b.to[0].smaller(x * TILE + TILE), b.to[1].smaller(y * TILE + TILE)];
            if from[0] >= to[0] || from[1] >= to[1] { continue; }
            for v in from[1].div_euclid(side)..=(to[1] - 1).div_euclid(side) {
                for u in from[0].div_euclid(side)..=(to[0] - 1).div_euclid(side) {
                    let lo = [(u * side).larger(from[0]), (v * side).larger(from[1]), b.from[2]];
                    let hi = [((u + 1) * side).smaller(to[0]), ((v + 1) * side).smaller(to[1]), f.cap_height(i, u * side, v * side)];
                    let patch = (v * (crate::land::W * TILE / side) + u + 1) as u64;
                    shaped.push(Paved { from: lo, to: hi, id: Id(b.id.0 | patch), ..b });
                }
            }
        }
        shaped
    }
    /// What is laid over or under a point near one of the two levels of its tile.
    fn near(&mut self, p: [f32; 3]) -> Vec<Paved> {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        if !self.f.inside(x, y) { return vec![]; }
        let i = (y * self.f.w + x) as usize;
        let mut all = vec![];
        if (p[2] - self.f.ground[i]).abs() < NEAR { all = self.tile(x, y, false); }
        let roof = if !self.f.walls.has_support_record(i) { self.f.ceil[i] } else { self.f.roof_was(i) };
        let roof_near = (p[2] - roof).abs() < NEAR;
        let over = self.f.is_land() && self.f.soil.get(i) == Some(&crate::land::Soil::Built) && p[2] >= roof;
        let near = if over { p[2] < self.f.over[i] } else { roof_near };
        if near { all.extend(self.tile(x, y, true)); }
        all.retain(|b| b.over(p));
        all
    }
}

/// Where two sides that look along `k` lie against each other, but for what of that is met before. Whichever of the two is asked, it comes in the same parts.
fn shared(one: Flat, other: Flat, before: &[Flat], k: usize) -> Vec<Flat> {
    let (from, upto) = ([0, 1, 2].map(|i| one.0[i].larger(other.0[i])), [0, 1, 2].map(|i| one.1[i].smaller(other.1[i])));
    if (0..3).any(|i| i != k && from[i] >= upto[i]) { return vec![]; }
    before.iter().fold(vec![(from, upto)], |left, b| left.into_iter().flat_map(|l| without(l, *b, k)).collect())
}
/// How far round its edges a stone is worn.
fn worn(s: &Stone, way: &Way) -> f32 { (2 + dice(s.own, 20, way.corner + 1)) as f32 * GRAIN / 4. }
/// What is off one of its corners: as much off a small one as looks right on it.
fn chip(s: &Stone, way: &Way, c: usize) -> f32 {
    let most = ((0..3).map(|k| s.to[k] - s.from[k]).min().unwrap_or(0) / 3).smaller(way.corner);
    dice(s.own, 24 + c as i32, most * 4 + 1) as f32 * (GRAIN / 4.)
}

pub(crate) fn built_of(p: &bond::Plot) -> Option<(f32, f32)> { matches!(p.is, Is::Wall | Is::Under).then(|| (p.lo as f32 * GRAIN, p.hi as f32 * GRAIN)) }
impl Floor {
    pub fn inside(&self, x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < self.w && y < self.h }
    /// Laid pieces that support the floor over this tile, before it falls.
    pub(crate) fn paving_in_tile(&self, x: i32, y: i32) -> Vec<Piece> {
        Paver::new(self).tile(x, y, false).iter().flat_map(|b| b.pieces(self)).collect()
    }
    /// The surviving laid pieces over a tile, with their saved cuts.
    pub fn roof_pieces(&self, x: i32, y: i32) -> Vec<Piece> {
        Paver::new(self).tile(x, y, true).iter().flat_map(|b| b.pieces(self)).collect()
    }

    /// What a shot sees within this tile of a laid roof. The uncut slab marks where backing begins.
    pub(crate) fn laid_roof_ray(&self, tile: usize, a: [f32; 3], v: [f32; 3], span: (f32, f32)) -> Option<RoofRay> {
        use crate::masonry::SUPPORT_DEPTH;
        let roof = self.roof_was(tile);
        let height = |t| a[2] + v[2] * t;
        if height(span.0).larger(height(span.1)) <= roof - SUPPORT_DEPTH as f32 * GRAIN { return None; }
        let (x, y) = (tile as i32 % self.w, tile as i32 / self.w);
        let mut laid = Paver::new(self).tile(x, y, true);
        if laid.is_empty() { return None; }
        let top = laid.iter().filter(|p| p.chips && p.to[2] > 0).map(|p| p.high(p.to[2])).reduce(Alike::larger);
        laid.sort_by_key(|p| (p.from[2], p.id));
        let mut nearest = span.1;
        let mut hit = None;
        for p in laid {
            for q in p.pieces(self) {
                if let Some(q) = laid_piece_hit(tile, (x, y), p.level, &q, a, v, (span.0, nearest)) {
                    nearest = q.along;
                    hit = Some(q);
                }
            }
        }
        Some(RoofRay { hit, top })
    }
    /// First standing bearer on a line already clipped against walls, the floor, and decks.
    pub(crate) fn support_ahead(&self, a: [f32; 3], v: [f32; 3], reach: f32) -> Option<(f32, [f32; 3], Stuff)> {
        use crate::masonry::{SUPPORT_DEPTH, box_span};
        if reach <= 0. { return None; }
        let end = [0, 1, 2].map(|k| a[k] + v[k] * reach);
        let range = |k: usize| a[k].smaller(end[k]).floor() as i32..=a[k].larger(end[k]).floor() as i32;
        let mut paver = Paver::new(self);
        let mut nearest = reach;
        let mut found = None;
        for y in range(1) { for x in range(0) {
            if !self.inside(x, y) { continue; }
            let tile = (y * self.w + x) as usize;
            let roof = self.roof_was(tile);
            if a[2] >= roof || end[2] <= roof - SUPPORT_DEPTH as f32 * GRAIN { continue; }
            for b in paver.tile(x, y, true).into_iter().filter(|p| p.from[2] < 0) {
                for q in b.pieces(self) {
                    let lo = [q.from[0].larger(x as f32), q.from[1].larger(y as f32), q.from[2]];
                    let hi = [q.to[0].smaller(x as f32 + 1.), q.to[1].smaller(y as f32 + 1.), q.to[2]];
                    let Some((first, last)) = box_span(a, v, (lo, hi), (0., reach)) else { continue; };
                    if first >= nearest { continue; }
                    nearest = first;
                    // Sample just inside the struck face, without crossing its first grain.
                    let at = first + ((last - first) * 0.5).smaller(GRAIN * 0.05 / v[2].larger(1.));
                    found = Some((first, [0, 1, 2].map(|k| a[k] + v[k] * at), q.of));
                }
            }
        } }
        found
    }

    /// The span owning the struck grain, or the first occupied layer from below.
    pub(crate) fn supporting_spar(&self, x: f32, y: f32, z: Option<f32>, all: &[crate::beams::Spar]) -> Option<usize> {
        let (a, b) = (x.floor() as i32, y.floor() as i32);
        if !self.inside(a, b) { return None; }
        let tile = (b * self.w + a) as usize;
        let [u, v] = [x, y].map(|p| (p * TILE as f32).floor() as i32);
        let cut = self.walls.support_cut(tile);
        let limit = Self::roof_top_limit(self.walls.roof_top_cut(tile), u, v).smaller(0);
        let mask = Self::paving_depth(cut, u, v);
        let mut pieces = Paver::new(self).tile(a, b, true);
        pieces.sort_by_key(|p| (p.from[2], p.id));
        let z = z.map(|z| ((z - self.roof_was(tile)) / GRAIN).floor() as i32);
        for at in -crate::masonry::SUPPORT_DEPTH..limit {
            if mask & (1 << (-at - 1)) != 0 || z.is_some_and(|p| p != at) { continue; }
            let p = [u, v, at];
            let Some(owner) = pieces.iter().find(|b| b.holds_grain(p)) else { continue; };
            if let Some(i) = all.iter().position(|s| owner.belongs_to(s)
                && (!s.gone || self.walls.has_support_record(tile) && s.stub_holds(p, [s.split(0), s.split(1)])))
            { return Some(i); }
        }
        None
    }

    /// The present grains assigned to this span, with their heights relative to its ceiling.
    pub(crate) fn spar_grains(&self, x: i32, y: i32, s: &crate::beams::Spar) -> Vec<[i32; 3]> {
        self.spar_grains_in(x, y, s, s.from..s.to)
    }

    pub(crate) fn spar_grains_in(&self, x: i32, y: i32, s: &crate::beams::Spar, run: std::ops::Range<i32>) -> Vec<[i32; 3]> {
        let mut released = vec![];
        self.spar_columns(x, y, s, run, |[u, v], _, left| {
            for z in (-s.thick).larger(-crate::masonry::SUPPORT_DEPTH)..0 {
                if left & (1 << (-z - 1)) != 0 { released.push([u, v, z]); }
            }
        });
        released
    }

    /// What each column owned when laid and what is left there now.
    pub(crate) fn spar_columns(&self, x: i32, y: i32, s: &crate::beams::Spar, run: std::ops::Range<i32>, mut column: impl FnMut([i32; 2], u32, u32)) {
        use crate::masonry::SUPPORT_DEPTH;
        let mut paver = Paver::new(self);
        paver.bearers = true;
        let mut pieces = paver.tile(x, y, true);
        if !pieces.iter().any(|p| p.belongs_to(s)) { return; }
        pieces.sort_by_key(|p| (p.from[2], p.id));
        let tile = (y * self.w + x) as usize;
        let top = self.walls.roof_top_cut(tile);
        let gone = self.walls.support_cut(tile);
        let mut bounds = [s.across(), s.across()];
        bounds[s.along] = run;
        let xs = bounds[0].start.larger(x * TILE)..bounds[0].end.smaller((x + 1) * TILE);
        let ys = bounds[1].start.larger(y * TILE)..bounds[1].end.smaller((y + 1) * TILE);
        for u in xs { for v in ys.clone() {
            let from = (-s.thick).larger(-SUPPORT_DEPTH);
            let upper = Self::roof_top_limit(top, u, v).clamp(from, 0);
            let mask = Self::paving_depth(gone, u, v) as u32 | ((1 << -upper) - 1);
            let mut original = 0;
            for z in from..0 {
                if pieces.iter().find(|b| b.holds_grain([u, v, z])).is_some_and(|b| b.belongs_to(s)) {
                    original |= 1 << (-z - 1);
                }
            }
            if original != 0 { column([u, v], original, original & !mask); }
        } }
    }

    /// What can detach from the flat roof above this tile. The spars underneath have their own supports.
    pub(crate) fn roof_grains(&self, x: i32, y: i32) -> Option<Vec<Option<Stuff>>> {
        self.laid_roof_grains(x, y, false).map(|(_, grains)| grains)
    }

    /// The occupied roof columns, with their bottom in grains relative to the laid ceiling.
    pub(crate) fn laid_roof_grains(&self, x: i32, y: i32, include_spars: bool) -> Option<(i32, Vec<Option<Stuff>>)> {
        const _: () = assert!(TILE as usize == gem_matter::ROOF_TILE_SIDE);
        let mut pieces: Vec<_> = Paver::new(self).tile(x, y, true).into_iter()
            .filter(|p| p.from[2] < p.to[2] && (include_spars || p.chips && p.to[2] > 0)).collect();
        if pieces.is_empty() { return self.laid(x, y, true).map(|_| (0, vec![])); }
        // The beam owns any material where a shallower joist was let into it.
        if include_spars { pieces.sort_by_key(|p| (p.from[2], p.id)); }
        let (low, high) = pieces.iter().fold((0, 0), |(low, high), p| (low.smaller(p.from[2]), high.larger(p.to[2])));
        let (a, b) = (x * TILE, y * TILE);
        let tile = (y * self.w + x) as usize;
        let cuts = self.walls.paving_cut(tile, true);
        let top = self.walls.roof_top_cut(tile);
        let gone = self.walls.support_cut(tile);
        let pierced = self.walls.roof_grain_cut(tile);
        let mut grains = vec![None; ((high - low) * TILE * TILE) as usize];
        for p in pieces {
            for v in b.larger(p.from[1])..(b + TILE).smaller(p.to[1]) {
                for u in a.larger(p.from[0])..(a + TILE).smaller(p.to[0]) {
                    let start = p.from[2] + if p.chips { Self::paving_depth(cuts, u, v) } else { 0 };
                    let end = Self::roof_top_limit(top, u, v).smaller(p.to[2]);
                    let detached = Self::paving_depth(gone, u, v);
                    for z in start..end {
                        if z < 0 && detached & (1 << (-z - 1)) != 0 || pierced.binary_search(&[u, v, z]).is_ok() { continue; }
                        grains[(((z - low) * TILE + v - b) * TILE + u - a) as usize].get_or_insert(p.of);
                    }
                }
            }
        }
        Some((low, grains))
    }
    /// Blocks left in a cave or exposed by digging take their material from the bed they stand in.
    pub(crate) fn stone_stuff(&self, s: &Stone) -> Stuff {
        let i = (s.y * self.w + s.x) as usize;
        if self.rock_wall(i) || self.walls.plots[i].backing().is_some() && bond::bank_key(s.key) {
            let [x, y, z] = [0, 1, 2].map(|k| (s.from[k] + s.to[k]) as f32 * (GRAIN / 2.));
            self.rock_at(x, y, z)
        } else { self.faced(i) }
    }
    /// A stone as whoever cut it cut that one, and as it is now. None: it is out.
    pub(crate) fn cut(&self, s: &Stone, hung: &[(i32, i32)]) -> Option<Piece> {
        let i = (s.y * self.w + s.x) as usize;
        let block = match self.walls.at(s.x, s.y) { Some(w) => Some(w.block(s.key).filter(|b| b.there)?), None => None };
        let plot = self.walls.plots[i];
        let way = &WAYS[plot.style() as usize];
        let native = plot.backing().is_some() && bond::bank_key(s.key);
        // What hangs on a wall was hung where it is even.
        let even = s.tiles().any(|t| hung.contains(&t));
        let part = GRAIN / 4.;
        let out = if native { [0.; 4] } else { [0, 1, 2, 3].map(|d| { let v = stands_out(way, s.own, d); (if even { v.clamp(-1, 0) } else { v }) as f32 * part }) };
        let (edge, chips) = if native { (0., [0.; 8]) } else { (worn(s, way), [0, 1, 2, 3, 4, 5, 6, 7].map(|c| chip(s, way, c))) };
        let firm = !s.tiles().any(|t| self.walls.may.get((t.1 * self.w + t.0) as usize).is_some_and(|g| g.is_some()));
        let kind = if native || self.rock_wall(i) { Kind::Rock } else { Kind::Laid };
        Some(Piece { id: Id::new(s.x, s.y, 0, s.key as u32), kind, of: block.map_or_else(|| self.stone_stuff(s), |b| b.of), from: s.from.map(|v| v as f32 * GRAIN), to: s.to.map(|v| v as f32 * GRAIN), out, edge, chips, turn: 0., rise: 0., sound: block.map_or(1., |b| b.sound()), firm, slope: None })
    }
    /// What is off a wall on one of its four `SIDES`, for a tile of it, in cubic tiles, and of what: worn edges, corners and whole
    /// stones. Behind planks is earth, and that is what comes through where they do not meet.
    pub(crate) fn shed(&self, yard: &mut Yard, x: i32, y: i32, side: usize) -> Option<(Stuff, f32)> {
        use crate::tuning::drifts::{PLANK, SIFTS};
        if self.built_in(x, y).is_none() { return None; }
        let i = (y * self.w + x) as usize;
        let (own, joint) = (yard.reach(x, y), WAYS[self.walls.plots[i].style() as usize].joint as f32 * GRAIN);
        let edges = [x * TILE, y * TILE];
        // Old weathering is told of for the face as a whole.
        let faced = self.faced(i);
        let (k, on) = along(side);
        let (mut of, mut much) = (None, 0.);
        for s in own.iter().filter(|s| if on { s.to[k] == edges[k] + TILE } else { s.from[k] == edges[k] }) {
            // What lies in the next tile too comes down there.
            let (from, to) = (s.from[1 - k].larger(edges[1 - k]), s.to[1 - k].smaller(edges[1 - k] + TILE));
            if from >= to { continue; }
            let (wide, high) = ((to - from) as f32 * GRAIN, (s.to[2] - s.from[2]) as f32 * GRAIN);
            let home = (s.y * self.w + s.x) as usize;
            let kept = self.walls.at(s.x, s.y).map(|w| w.block(s.key).filter(|b| b.there).map(|b| b.of));
            let Some(is) = kept.unwrap_or_else(|| Some(if home == i { faced } else { self.faced(home) })) else {
                of = of.or(crate::crumbs::crumbles(faced));
                much += wide * high * (s.to[k] - s.from[k]) as f32 * GRAIN;
                continue;
            };
            if is == Stuff::Wood { (of, much) = (Some(Stuff::Earth), much + (wide + high) * joint * SIFTS * PLANK); continue; }
            of = of.or(crate::crumbs::crumbles(is));
            let (way, edge) = { let w = &WAYS[self.walls.plots[home].style() as usize]; (w, worn(s, w)) };
            // An edge worn round is a square less a quarter of a circle, and a corner that is off a pyramid.
            much += (1. - std::f32::consts::FRAC_PI_4) * edge * edge * 2. * (wide + high);
            let here = |c: usize| if c >> (1 - k) & 1 == 1 { s.to[1 - k] == to } else { s.from[1 - k] == from };
            much += (0..8).filter(|c| (c >> k & 1 == 1) == on && here(*c)).map(|c| chip(s, way, c).raised(3) / 6.).sum::<f32>();
        }
        of.map(|s| (s, much))
    }
    /// The tiles of wall that something hangs on.
    pub(crate) fn hung(&self) -> Vec<(i32, i32)> { self.things.iter().filter(|t| is_hung(t.kind)).map(|t| { let o = t.out(); ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32) }).collect() }
    /// Where a stone ends at flags or slabs each of them is met by itself, and what is under or over them by itself: `bedded` tells of
    /// the same places from the other side.
    fn by_flags(paver: &mut Paver, s: &Stone, meets: Vec<Meet>) -> Vec<Meet> {
        let (mut out, mut known): (Vec<Meet>, Vec<((u8, i32, i32), Vec<Flat>)>) = (vec![], vec![]);
        for m in meets {
            let (k, on) = along(m.side as usize);
            if m.to.is_some() || k == 2 { out.push(m); continue; }
            let (at, mut t) = (m.from[k], [m.from[0], m.from[1]]);
            if !on { t[k] -= 1; }
            let (x, y) = (t[0].div_euclid(TILE), t[1].div_euclid(TILE));
            let n = known.iter().position(|a| a.0 == (m.side, x, y)).unwrap_or_else(|| {
                let mut flags = paver.tile(x, y, false);
                flags.extend(paver.tile(x, y, true));
                flags.retain(|b| (if on { b.from[k] } else { b.to[k] }) == at);
                // Of two that cross, the deeper is met.
                flags.sort_by_key(|b| (b.from[2], b.id));
                let flags: Vec<Flat> = flags.iter().map(|b| {
                    let level = (b.level / GRAIN).round() as i32;
                    let (mut lo, mut hi) = ([b.from[0], b.from[1], b.from[2] + level], [b.to[0], b.to[1], b.to[2] + level]);
                    (lo[k], hi[k]) = (at, at);
                    (lo, hi)
                }).collect();
                // Each is met on all that the two share, however other stones and flags part the rest of that side.
                let (mut from, mut upto) = (s.from, s.to);
                (from[k], upto[k]) = (at, at);
                for face in by_tile((from, upto), k).into_iter().filter(|f| f.0[1 - k].div_euclid(TILE) == [x, y][1 - k]) {
                    for (n, b) in flags.iter().enumerate() { out.extend(shared(face, *b, &flags[..n], k).into_iter().map(|(from, upto)| Meet { from, upto, ..m })); }
                }
                known.push(((m.side, x, y), flags));
                known.len() - 1
            });
            let left = known[n].1.iter().fold(vec![(m.from, m.upto)], |left, b| left.into_iter().flat_map(|l| without(l, *b, k)).collect());
            out.extend(left.into_iter().map(|(from, upto)| Meet { from, upto, ..m }));
        }
        out
    }
    /// What a stone is joined to, and where it can be seen.
    fn joined(&self, meets: &[Meet], s: &Stone, to: &mut Vec<Joint>) {
        let (id, own) = (Id::new(s.x, s.y, 0, s.key as u32), WAYS[self.walls.plots[(s.y * self.w + s.x) as usize].style() as usize].joint);
        let told = |a: (i32, i32, u16), side: usize, b: Option<(i32, i32, u16)>| self.walls.at(a.0, a.1)?.block(a.2)?.open(side, b.map(|b| ((b.0 - a.0) as i8, (b.1 - a.1) as i8, b.2)));
        let mut paver = None;
        for &Meet { side, to: next, from, upto } in meets {
            let (from, upto, d) = (from.map(|v| v as f32 * GRAIN), upto.map(|v| v as f32 * GRAIN), side as usize);
            // Whichever of the two is kept knows.
            let me = (s.x, s.y, s.key);
            let open = told(me, d, next).or_else(|| told(next?, back(d), Some(me)));
            if let Some(o) = next && self.walls.at(o.0, o.1).is_none_or(|w| w.block(o.2).is_some_and(|b| b.there)) {
                // As wide as whoever of the two worked the rougher made it.
                let wide = own.larger(WAYS[self.walls.plots[(o.1 * self.w + o.0) as usize].style() as usize].joint) as f32 * GRAIN;
                to.push(Joint { of: id, side, to: Some(Id::new(o.0, o.1, 0, o.2 as u32)), from, upto, wide, open: open.map_or(0., |o| o.0), kept: open.is_some(), dead: open.is_some_and(|o| o.1) });
                continue;
            }
            // Just over there, whatever that is: where another was is nothing.
            let (k, on) = along(d);
            let mut m = [0, 1, 2].map(|i| (from[i] + upto[i]) / 2.);
            m[k] += if on { 0.01 } else { -0.01 };
            let there = if next.is_some() { None } else { self.mass_at(m).map(|q| q.id) };
            // Beside its foot is the floor's edge, and beside its top the roof's.
            let there = there.map(|id| if matches!(id.layer(), BELOW | BORE | ABOVE | PORT_ROOF) { paver.get_or_insert_with(|| Paver::new(self)).near(m).iter().filter(|b| b.piece().holds(m)).min_by_key(|b| (b.from[2], b.id)).map_or(id, |b| b.id) } else { id });
            to.push(Joint { of: id, side, to: there, from, upto, wide: if there.is_some() { own as f32 * GRAIN } else { 0. }, open: if there.is_some() { open.map_or(0., |o| o.0) } else { 0. }, kept: open.is_some(), dead: open.is_some_and(|o| o.1) });
        }
    }
    /// All that each of some stones meets, and how far open every such joint is by now.
    pub(crate) fn years(&self, yard: &mut Yard, own: &[Stone]) -> Vec<Vec<(Meet, f32)>> {
        let mut near: Vec<Stone> = own.to_vec();
        let mut had: gem_matter::same::Seen<(i32, i32, u16)> = own.iter().map(|s| (s.x, s.y, s.key)).collect();
        let (mut all, mut of) = (Stands::default(), vec![]);
        for s in own {
            let meets = yard.meets(s);
            for (x, y, key) in meets.iter().filter_map(|m| m.to) { if had.insert((x, y, key)) { near.extend(yard.reach(x, y).iter().find(|o| (o.x, o.y, o.key) == (x, y, key))); } }
            self.joined(&meets, s, &mut all.joints);
            of.push(meets);
        }
        all.pieces = near.iter().filter_map(|s| self.cut(s, &[])).collect();
        let mut open = self.aged_in(yard, &all).into_iter().zip(&all.joints).map(|(a, j)| a.map_or(j.open, |a| a.open));
        of.into_iter().map(|m| m.into_iter().zip(open.by_ref()).collect()).collect()
    }
    /// The same ground planes the delver walks on.
    fn ground_slope(&self, x: i32, y: i32) -> Option<[f32; 4]> {
        (self.inside(x, y) && self.slopes((y * self.w + x) as usize)).then(|| self.corners(x, y))
    }

    fn mass_at(&self, p: [f32; 3]) -> Option<Piece> {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        self.deck_piece(x, y).filter(|q| q.holds(p))
            .or_else(|| self.mass(p, self.ground_slope(x, y)).filter(|q| q.holds(p)))
    }

    /// The deck of this tile shares its occupied bounds with movement and sight.
    fn deck_piece(&self, x: i32, y: i32) -> Option<Piece> {
        if self.decks.is_empty() || !self.inside(x, y) { return None; }
        let k = self.deck_over((y * self.w + x) as usize)?;
        let (lo, hi) = self.deck_faces(k);
        Some(Piece { id: Id::new(x, y, DECK, 0), kind: Kind::Slab, of: self.decks[k].stuff,
            from: [x as f32, y as f32, lo], to: [x as f32 + 1., y as f32 + 1., hi], out: [0.; 4],
            edge: 0., chips: [0.; 8], turn: 0., rise: 0., sound: 1., firm: true, slope: None })
    }

    /// The material cell at a height. The ground can fill just part of its upper cells.
    fn mass(&self, p: [f32; 3], slope: Option<[f32; 4]>) -> Option<Piece> {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        let i = self.inside(x, y).then(|| (y * self.w + x) as usize);
        let piece = |id, kind, of, from, to| Piece { id, kind, of, from, to, out: [0.; 4], edge: 0., chips: [0.; 8], turn: 0., rise: 0., sound: 1., firm: true, slope: None };
        let [a, b, c] = p.map(|v| (v * CELLS as f32).floor() as i32);
        let from = [a, b, c].map(|v| v as f32 / CELLS as f32);
        let to = [a, b, c].map(|v| (v + 1) as f32 / CELLS as f32);
        let cube = |layer: u32, lo: f32, hi: f32, exposed: Option<Stuff>| {
            let backing = layer == BELOW && i.is_some_and(|i| self.yard_backing(i) || self.yard_cut_through(p[0], p[1], i));
            let of = if let Some(of) = exposed { of }
            else if backing { self.yard_material(p[0], p[1], p[2]) }
            else if let Some((i, soil)) = i.and_then(|i| self.soil.get(i).map(|&s| (i, s)))
                .filter(|&(_, soil)| layer == BELOW && self.is_country() && !matches!(soil, crate::land::Soil::Rock | crate::land::Soil::Built))
            {
                let top = crate::lie::cell(crate::lie::column_ground(self, i, (a.rem_euclid(CELLS), b.rem_euclid(CELLS))));
                let layers = self.layers.get_or_init(|| crate::layers::Layers::new(self.seed));
                layers.under(a, b, c.smaller(top - 1), top * (64 / CELLS), soil).map_or(Stuff::Earth, |l| l.stuff())
            } else { self.rock_at(p[0], p[1], p[2]) };
            let earth = matches!(of, Stuff::Earth | Stuff::Sand | Stuff::Clay | Stuff::Gravel);
            let kind = if earth { Kind::Earth } else { Kind::Rock };
            let bottom = from[2].larger(lo);
            // More than one bed can fit inside a survey cell.
            let id = if exposed.is_some() { (bottom * crate::beds::TILE as f32).round() as i32 } else { c };
            let (mut low, mut high) = (from, to);
            let fine_bed = layer == BELOW && i.is_some_and(|i| self.bore_has_pockets(i) || self.shaft_port(i, false).is_some());
            let fine_roof = layer == ABOVE && i.is_some_and(|i| self.shaft_port(i, true).is_some());
            let (a, b, layer) = if fine_bed || fine_roof {
                let grid = crate::land::BORE_GRID as f32;
                let [u, v, _] = p.map(|v| (v * grid).floor() as i32);
                for (k, cell) in [u, v].into_iter().enumerate() {
                    low[k] = cell as f32 / grid;
                    high[k] = (cell + 1) as f32 / grid;
                }
                (u, v, if fine_bed { BORE } else { PORT_ROOF })
            } else { (a, b, layer) };
            Some(piece(Id::new(a, b, layer, id as u32 & 0xf_ffff), kind, of, [low[0], low[1], bottom], [high[0], high[1], high[2].smaller(hi)]))
        };
        let Some(i) = i else { return if self.is_land() { None } else { cube(OUTSIDE, f32::MIN, f32::MAX, None) } };
        if self.tiles[i].open() {
            let ground = if let Some(c) = slope {
                crest(c, [from[0] - x as f32, from[1] - y as f32], [to[0] - x as f32, to[1] - y as f32])
            } else if self.steps_in(i).is_some() || self.yard_cut_through(p[0], p[1], i) { self.bare_at(p[0], p[1]) }
            else { self.bore_bed_in(i, p[0], p[1]).unwrap_or_else(|| self.bed(i)) };
            if p[2] < ground {
                return if !self.floor_hole(i) && !self.shaft_port(i, false).is_some_and(|port| port.contains(p[0], p[1])) {
                    cube(BELOW, f32::MIN, ground, None).map(|p| Piece { slope, ..p })
                } else { None };
            }
            let (roof, top) = (self.ceil[i], if self.is_land() { self.over.get(i).copied().unwrap_or(0.) } else { f32::MAX });
            if p[2] < roof || p[2] >= top || self.roof_hole(i)
                || self.shaft_port(i, true).is_some_and(|port| port.contains(p[0], p[1])) { return None; }
            if self.cap_shaped(i) { return None; }
            if self.beds.open(x, y) {
                let high = |z| z as f32 / crate::beds::TILE as f32;
                let beds = self.beds.over(x, y);
                if let Some(bed) = beds.iter().find(|b| p[2] >= high(b.lo) && p[2] < high(b.hi)) {
                    return cube(ABOVE, high(bed.lo), high(bed.hi), Some(bed.of.row().stuff));
                }
                // Exhausting the surveyed bed does not prove a linked opening.
                let backing = beds.last().map_or(roof, |b| high(b.hi));
                if p[2] >= backing { return cube(ABOVE, backing, top, Some(self.rock_at(p[0], p[1], p[2]))); }
                return None;
            }
            return cube(ABOVE, roof, top, None);
        }
        // As high as a wall in the open is, and no end to it down here.
        let top = if !self.is_land() { f32::MAX } else if self.tiles[i] == crate::map::Tile::Void && self.is_country() { self.bed(i) } else { self.ceil[i] };
        if p[2] < top { cube(INSIDE, f32::MIN, top, None) } else { None }
    }
    /// From how high to how high a tile is built of pieces, whether they are there or not.
    pub fn built_in(&self, x: i32, y: i32) -> Option<(f32, f32)> {
        if !self.inside(x, y) { return None; }
        built_of(self.walls.plots.get((y * self.w + x) as usize)?)
    }
    /// What stands at a point of the floor, and what that is joined to. None: air. Rock and earth say what they are and no joints yet.
    pub fn stands_at(&self, p: [f32; 3]) -> Option<(Piece, Vec<Joint>)> {
        let mut yard = Yard::new(self);
        let (q, s) = self.piece_at(&mut yard, p, &self.hung())?;
        let mut all = vec![];
        let mut paver = Paver::new(self);
        if let Some(s) = s { self.joined(&Self::by_flags(&mut paver, &s, yard.meets(&s)), &s, &mut all); } else {
            if let Some(b) = paver.near(p).into_iter().find(|b| b.id == q.id) { self.bedded(&mut yard, &mut paver, &b, b.id.layer() == OVER, &mut all); }
        }
        Some((q, all))
    }
    /// The same without its joints, for whoever asks about many points at once; and as a stone, if it is one of a wall.
    pub(crate) fn piece_at(&self, yard: &mut Yard, p: [f32; 3], hung: &[(i32, i32)]) -> Option<(Piece, Option<Stone>)> {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        if let Some((lo, hi)) = self.built_in(x, y) {
            let g = p.map(|v| (v / GRAIN).floor() as i32);
            if self.walls.grain_out(g) { return None; }
            if let Some(s) = yard.reach(x, y).iter().find(|s| (0..3).all(|k| g[k] >= s.from[k] && g[k] < s.to[k])).copied() { return Some((self.cut(&s, hung)?, Some(s))); }
            if p[2] >= lo && p[2] < hi { return None; }
        }
        if self.walls.has_paving_cuts() && self.inside(x, y) {
            let i = (y * self.w + x) as usize;
            if p[2] < self.ground[i] && p[2] >= self.ground[i] - self.paving_recess(i, p[0], p[1], false)
                || p[2] >= self.ceil[i] && p[2] < self.ceil_at(p[0], p[1]) { return None; }
        }
        let near = Paver::new(self).near(p);
        // A joist is let into the beam it crosses: there it is the beam.
        let top = self.inside(x, y).then(|| self.walls.roof_top_cut((y * self.w + x) as usize)).unwrap_or_default();
        let [u, v] = [p[0], p[1]].map(|m| (m / GRAIN).floor() as i32);
        let limit = Self::roof_top_limit(top, u, v);
        let clipped = |b: &Paved| {
            let mut q = b.piece();
            if b.id.layer() == OVER && limit < b.to[2] {
                q.to[2] = b.high(limit);
                q.from[0] = q.from[0].larger(u as f32 * GRAIN);
                q.from[1] = q.from[1].larger(v as f32 * GRAIN);
                q.to[0] = q.to[0].smaller((u + 1) as f32 * GRAIN);
                q.to[1] = q.to[1].smaller((v + 1) as f32 * GRAIN);
            }
            q
        };
        let tile = self.inside(x, y).then_some((y * self.w + x) as usize);
        let detached = tile.is_some_and(|i| self.walls.has_support_record(i));
        let perforated = tile.is_some_and(|i| !self.walls.roof_grain_cut(i).is_empty());
        let mut laid = None;
        for b in &near {
            let q = if b.id.layer() == OVER && (perforated || detached && b.from[2] < 0) {
                b.pieces(self).into_iter().find(|q| q.holds(p))
            } else {
                let q = clipped(b);
                q.holds(p).then_some(q)
            };
            if let Some(q) = q && laid.as_ref().is_none_or(|a: &Piece| (q.from[2], q.id) < (a.from[2], a.id)) { laid = Some(q); }
        }
        if let Some(b) = laid { return Some((b, None)); }
        if perforated && near.iter().any(|b| b.id.layer() == OVER && b.piece().holds(p)
            && self.walls.roof_grain_cut(tile.unwrap()).binary_search(&[u, v, ((p[2] - b.level) / GRAIN).floor() as i32]).is_ok()) { return None; }
        if near.iter().any(|b| b.id.layer() == OVER && limit < b.to[2] && b.piece().holds(p)) { return None; }
        let mut q = self.mass_at(p)?;
        // The ground begins under the flag, and the rock over the slab.
        for b in near.iter().map(|b| b.piece()) { if b.from[2] > p[2] { q.to[2] = q.to[2].smaller(b.from[2]); } else { q.from[2] = q.from[2].larger(b.to[2]); } }
        Some((q, None))
    }
    /// What a flag, a slab or what bears one meets: those beside it, over it and under it, and whatever else is there.
    fn bedded(&self, yard: &mut Yard, paver: &mut Paver, me: &Paved, roof: bool, to: &mut Vec<Joint>) {
        let mut near: Vec<Paved> = vec![];
        for y in (me.from[1] - 1).div_euclid(TILE)..=me.to[1].div_euclid(TILE) { for x in (me.from[0] - 1).div_euclid(TILE)..=me.to[0].div_euclid(TILE) {
            // Beside a step what lies higher or lower is met as well, with its heights counted from here.
            for o in paver.tile(x, y, roof) { if o.id != me.id && !near.iter().any(|n| n.id == o.id) {
                let by = ((o.level - me.level) / GRAIN).round() as i32;
                near.push(Paved { from: [o.from[0], o.from[1], o.from[2] + by], to: [o.to[0], o.to[1], o.to[2] + by], level: me.level, ..o });
            } }
            // The wall it ends at, stone by stone.
            let level = (me.level / GRAIN).round() as i32;
            for s in yard.reach(x, y) {
                let id = Id::new(s.x, s.y, 0, s.key as u32);
                if near.iter().any(|n| n.id == id) || self.walls.at(s.x, s.y).is_some_and(|w| w.block(s.key).is_none_or(|b| !b.there)) { continue; }
                near.push(Paved { from: [s.from[0], s.from[1], s.from[2] - level], to: [s.to[0], s.to[1], s.to[2] - level], level: me.level, up: 0, of: Stuff::Stone, id, chips: false, along: None });
            }
        } }
        // Where a joist crosses a beam it is the beam that whatever lies there lies on.
        near.sort_by_key(|o| (o.from[2], o.id));
        let level = (me.level / GRAIN).round() as i32;
        for side in 0..6 {
            let ((k, on), (mut from, mut upto)) = (along(side), (me.from, me.to));
            let at = if on { me.to[k] } else { me.from[k] };
            (from[k], upto[k]) = (at, at);
            // Where it is let into something deeper it is that which meets the rest; of two as deep as each other the one `piece_at` finds.
            let into = |o: &Paved| side != DOWN && (o.from[2], o.id) < (me.from[2], me.id) && if on { o.from[k] < at && at <= o.to[k] } else { o.from[k] <= at && at < o.to[k] };
            let ends = |o: &Paved| (if on { o.from[k] } else { o.to[k] }) == at;
            let flat = |o: &Paved| { let (mut a, mut b) = (o.from, o.to); (a[k], b[k]) = (at, at); (a, b) };
            let by: Vec<&Paved> = near.iter().filter(|o| into(o) || ends(o)).collect();
            for (n, o) in by.iter().enumerate().filter(|(_, o)| ends(o)) {
                let over: Vec<Flat> = by.iter().enumerate().filter(|(i, c)| *i < n || into(c)).map(|(_, c)| flat(c)).collect();
                let mut met = |from, upto| to.push(Joint { of: me.id, side: side as u8, to: Some(o.id), from, upto, wide: GRAIN, open: 0., kept: false, dead: false });
                if o.id.stone().is_none() { for (a, b) in shared((from, upto), flat(o), &over, k) { met(me.place(a), me.place(b)); } continue; }
                // With a stone it is told of tile by tile and in the wall's own measures, as the stone tells of it.
                let there = |p: [i32; 3]| [p[0], p[1], p[2] + level].map(|v| v as f32 * GRAIN);
                for face in by_tile((from, upto), k) { for (a, b) in shared(face, flat(o), &over, k) { met(there(a), there(b)); } }
            }
            let left = by.iter().filter(|o| into(o)).chain(by.iter().filter(|o| ends(o))).fold(vec![(from, upto)], |left, o| left.into_iter().flat_map(|l| without(l, flat(o), k)).collect());
            for (a, b) in left.into_iter().flat_map(|l| by_tile(l, k)) {
                let (a, b) = (me.place(a), me.place(b));
                let mut m = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.);
                m[k] += if on { 0.01 } else { -0.01 };
                let there = self.piece_at(yard, m, &[]).map(|q| q.0.id);
                to.push(Joint { of: me.id, side: side as u8, to: there, from: a, upto: b, wide: if there.is_some() { GRAIN } else { 0. }, open: 0., kept: false, dead: false });
            }
        }
    }
    /// What stands in a box of the floor. It is worked out anew for whoever asks: ask once, by the room or the tile, and keep it
    /// for as long as `walls.rev` and `walls.wears` stay as they are. `mass`: rock, earth and decks too, a cube at a time.
    pub fn stands_in(&self, from: [f32; 3], to: [f32; 3], mass: bool) -> Stands { self.stands_among(&mut Yard::new(self), from, to, mass) }
    /// The same for whoever has laid out some of its stones already.
    pub(crate) fn stands_among(&self, yard: &mut Yard, from: [f32; 3], to: [f32; 3], mass: bool) -> Stands {
        let (mut all, hung) = (Stands::default(), self.hung());
        let into = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| b[k] > from[k] && a[k] < to[k]);
        let tiles: Vec<(i32, i32)> = (from[1].floor() as i32..to[1].ceil() as i32).flat_map(|y| (from[0].floor() as i32..to[0].ceil() as i32).map(move |x| (x, y))).collect();
        let mut had = gem_matter::same::Seen::new();
        let (mut paver, mut laid) = (Paver::new(self), gem_matter::same::Seen::new());
        for &(x, y) in &tiles {
            if let Some(q) = self.deck_piece(x, y).filter(|q| into(q.from, q.to)) { all.pieces.push(q); }
            for s in yard.reach(x, y).to_vec() {
                if !into(s.from.map(|v| v as f32 * GRAIN), s.to.map(|v| v as f32 * GRAIN)) || !had.insert((s.x, s.y, s.key)) { continue; }
                let Some(q) = self.cut(&s, &hung) else { continue };
                all.pieces.extend(self.walls.grain_sections((s.from, s.to)).into_iter().filter_map(|(lo, hi)| {
                    let (from, to) = (lo.map(|v| v as f32 * GRAIN), hi.map(|v| v as f32 * GRAIN));
                    into(from, to).then_some(Piece { from, to, ..q })
                }));
                self.joined(&Self::by_flags(&mut paver, &s, yard.meets(&s)), &s, &mut all.joints);
            }
            let mut own = vec![];
            for roof in [false, true] {
                for b in paver.tile(x, y, roof) {
                    let q = b.piece();
                    own.push(q);
                    if into(q.from, q.to) && laid.insert(q.id) {
                        if self.walls.has_paving_cuts() { all.pieces.extend(b.pieces(self).into_iter().filter(|p| into(p.from, p.to))); }
                        else { all.pieces.push(q); }
                        self.bedded(yard, &mut paver, &b, roof, &mut all.joints);
                    }
                }
            }
            if !mass { continue; }
            // Rock and earth are told of from under the thickest flag and over the thickest slab of the tile.
            let (under, over) = own.iter().fold((f32::MAX, f32::MIN), |a, q| if q.id.layer() == FLAG { (a.0.smaller(q.from[2]), a.1) } else { (a.0, a.1.larger(q.to[2])) });
            let built = self.built_in(x, y);
            let slope = self.ground_slope(x, y);
            let bed_roof = self.beds.open(x, y).then(|| self.ceil[(y * self.w + x) as usize]);
            let fine = self.inside(x, y) && {
                let i = (y * self.w + x) as usize;
                (from[2] < self.bed(i) && (self.bore_has_pockets(i) || self.shaft_port(i, false).is_some()))
                    || (to[2] > self.ceil[i] && self.shaft_port(i, true).is_some())
            };
            let grid = if fine { crate::land::BORE_GRID } else { CELLS };
            let cells = |k: usize, t: i32| (t * grid).larger((from[k] * grid as f32).floor() as i32)..((t + 1) * grid).smaller((to[k] * grid as f32).ceil() as i32);
            for b in cells(1, y) { for a in cells(0, x) {
                let mut z = from[2];
                while z < to[2] {
                    if let Some((lo, hi)) = built && z >= lo && z < hi { z = hi; continue; }
                    match self.mass([(a as f32 + 0.5) / grid as f32, (b as f32 + 0.5) / grid as f32, z], slope) {
                        Some(mut q) => {
                            if let Some((lo, hi)) = built { if q.from[2] < lo { q.to[2] = q.to[2].smaller(lo); } else { q.from[2] = q.from[2].larger(hi); } }
                            z = if q.to[2] > z { q.to[2] } else { z + 0.01 };
                            match q.id.layer() { BELOW | BORE => q.to[2] = q.to[2].smaller(under), ABOVE | PORT_ROOF => q.from[2] = q.from[2].larger(over), _ => {} }
                            if q.reaches(from, to) && laid.insert(q.id) { all.pieces.push(q); }
                        }
                        None => z = bed_roof.filter(|&h| h > z && h < z + 0.125).unwrap_or(z + 0.125),
                    }
                }
            } }
        }
        all
    }
}
