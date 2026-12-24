//! What stands here: the one question about any place in the world. `Floor::stands_at` answers for a point, `stands_in` for a
//! box, and both in pieces: each of a stuff, so big, cut and set in its own way, and the joints it has with whatever is beside
//! it. Picture, blows, weight, sound, damp and roots ask here, and hear the same of a wall that nobody has touched, out of the
//! floor itself, as of one that has been bitten, out of `Walls`.
//!
//! A line, a crack, a hole or a stone that stands out is a joint or a piece, or it is not there. How any of it is kept is nobody
//! else's business: a piece may be of any size, and its `Id` means nothing but that it is this one for as long as it stands.

use crate::building::SIDES;
use crate::map::{Biome, Floor, Tile, is_hung};
use crate::masonry::{BLOCK, Wall, back, fresh};
use crate::rng::Rng;
use crate::tuning::pieces::*;
use gem_matter::Stuff;
use std::borrow::Cow;

/// The ways out of a piece: the four `SIDES`, up and down.
pub const UP: usize = 4;
pub const DOWN: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id(u64);
impl Id {
    fn new(x: i32, y: i32, layer: u32, n: u32) -> Id { Id((y as u64) << 44 | (x as u64) << 24 | (layer as u64) << 20 | n as u64) }
    fn parts(self) -> (i32, i32, u32, u32) { ((self.0 >> 24 & 0xf_ffff) as i32, (self.0 >> 44) as i32, (self.0 >> 20 & 15) as u32, (self.0 & 0xf_ffff) as u32) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { /// Somebody cut it and set it.
    Laid, /// A deck or a bridge.
    Slab, /// Nobody did.
    Rock, Earth }

/// One stone, brick or plank, or as much rock or earth as is told of at once. Places are the world's: east, south, and up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piece { pub id: Id, pub kind: Kind, pub of: Stuff, /// Its bed: the room it has in the wall, up to the middle of every joint. Beds leave no gap, and none lies over another.
    pub from: [f32; 3], pub to: [f32; 3], /// How far the stone itself stands out of its bed to each of the four `SIDES`, less than nothing being back. It counts where there is air.
    pub out: [f32; 4], /// How far round its edges are worn; what is off each corner, whose number has 1 for east, 2 for south, 4 for up; and how far it is turned, in radians.
    pub edge: f32, pub chips: [f32; 8], pub turn: f32, /// How much of it is whole, 0 to 1.
    pub sound: f32, /// Nothing gets it out, and it bears whatever is asked: rock and earth, until they are asked about, and walls that may not be opened.
    pub firm: bool }
impl Piece {
    pub fn holds(&self, p: [f32; 3]) -> bool { (0..3).all(|k| p[k] >= self.from[k] && p[k] < self.to[k]) }
    pub fn mid(&self) -> [f32; 3] { [0, 1, 2].map(|k| (self.from[k] + self.to[k]) / 2.) }
}

/// Where a laid piece meets one thing on one side: a flat box in the middle of what is between them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Joint { pub of: Id, pub side: u8, /// What is there. None: air, and this is a face one can see.
    pub to: Option<Id>, pub from: [f32; 3], pub upto: [f32; 3], /// How wide it is.
    pub wide: f32, /// 0 is as good as it was laid, 1 cracked through: then it bears nothing.
    pub open: f32 }
impl Joint {
    pub fn area(&self) -> f32 { (0..3).filter(|k| *k != axis(self.side as usize)).map(|k| self.upto[k] - self.from[k]).product() }
}
/// Which way a side looks: 0 along east and west, 1 along south and north, 2 up and down.
pub fn axis(side: usize) -> usize { if side >= UP { 2 } else if SIDES[side].0 != 0 { 0 } else { 1 } }
fn ahead(side: usize) -> bool { side == UP || side < UP && SIDES[side].0 + SIDES[side].1 > 0 }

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

/// What a piece belongs to that is no wall's: rock and earth are told of by the cube, below a floor, over a roof, inside a hill.
const BELOW: u32 = 1;
const ABOVE: u32 = 2;
const DECK: u32 = 3;
const INSIDE: u32 = 4;
/// Heights are counted from here, so that none is less than nothing.
const DEEP: i32 = -512;

/// The two boxes' common face on that side of the first, if they touch there.
fn touch(a: &Piece, b: &Piece, side: usize) -> Option<([f32; 3], [f32; 3])> {
    let (k, on) = (axis(side), ahead(side));
    let at = if on { a.to[k] } else { a.from[k] };
    if (at - if on { b.from[k] } else { b.to[k] }).abs() > 1e-3 { return None; }
    let (mut from, mut upto) = ([0, 1, 2].map(|i| a.from[i].max(b.from[i])), [0, 1, 2].map(|i| a.to[i].min(b.to[i])));
    (from[k], upto[k]) = (at, at);
    (0..3).all(|i| i == k || upto[i] - from[i] > 1e-3).then_some((from, upto))
}

impl Floor {
    fn inside(&self, x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < self.w && y < self.h }
    /// The wall in a tile, bitten or not. Houses in the open are not built of pieces yet, and rock that nobody can get at is rock.
    fn wall_there(&self, x: i32, y: i32) -> Option<Cow<'_, Wall>> {
        if !self.inside(x, y) { return None; }
        if let Some(w) = self.walls.at(x, y) { return Some(Cow::Borrowed(w)); }
        let i = (y * self.w + x) as usize;
        if self.is_land() || self.tiles[i] != Tile::Wall { return None; }
        let seen = || (-1..=1).any(|b| (-1..=1).any(|a| self.inside(x + a, y + b) && { let j = ((y + b) * self.w + x + a) as usize; self.tiles[j].open() && self.walls.at(x + a, y + b).is_none() }));
        (self.gives(i) || !self.bare(i) && seen()).then(|| Cow::Owned(fresh(self, x, y)))
    }
    fn gives(&self, i: usize) -> bool { self.walls.may.get(i).is_some_and(|g| g.is_some()) }
    /// How whoever built there worked.
    fn hand(&self, i: usize, of: Stuff) -> &'static Hand {
        if of == Stuff::Wood { &PLANKS } else if self.bare(i) || matches!(self.near_at(i), Biome::Moss | Biome::Bone) { &RUBBLE } else { &ASHLAR }
    }
    /// The pieces of a wall, each cut as whoever laid it cut that one: it goes by the place and nothing that happens there.
    fn cut(&self, w: &Wall) -> Vec<Piece> {
        let i = (w.y * self.w + w.x) as usize;
        let kind = if self.bare(i) { Kind::Rock } else { Kind::Laid };
        // What hangs there was hung on a wall that is even.
        let hung = self.things.iter().any(|t| is_hung(t.kind) && { let o = t.out(); ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32) == (w.x, w.y) });
        let firm = !self.gives(i) && !self.tiles[i].open();
        w.courses().flat_map(|c| (0..4).map(move |j| c * 4 + j)).filter(|k| w.has(*k)).map(|k| {
            let hand = self.hand(i, w.stuff(k));
            let mut d = Rng::new(self.seed ^ self.depth.wrapping_mul(0xc2b2_ae35) ^ (i as u32 * 64 + k as u32).wrapping_mul(0x9e37_79b1));
            d.next();
            // Most are nearly even with the wall, and a few clearly are not.
            let out = SIDES.map(|_| { let v = d.unit() * 2. - 1.; let v = v * v.abs().sqrt() * v.abs(); if hung { v.min(0.) * hand.back * 0.3 } else if v > 0. { v * hand.out } else { v * hand.back } });
            let edge = hand.edge.0 + (hand.edge.1 - hand.edge.0) * d.unit();
            let mut chips = [0.; 8];
            for c in &mut chips { let (often, much) = (d.unit(), d.unit()); if often < hand.chips { *c = hand.chip * (0.3 + 0.7 * much); } }
            let turn = (d.unit() * 2. - 1.) * hand.turn;
            let (x, y, z) = (w.x as f32 + BLOCK * (k & 1) as f32, w.y as f32 + BLOCK * (k >> 1 & 1) as f32, w.span(k / 4));
            Piece { id: Id::new(w.x, w.y, 0, k as u32), kind, of: w.stuff(k), from: [x, y, z.0], to: [x + BLOCK, y + BLOCK, z.1], out, edge, chips, turn, sound: w.whole(k), firm }
        }).collect()
    }
    /// What is off a wall on each of its four `SIDES`, for a tile of it, in cubic tiles, and of what: worn edges, corners and whole
    /// blocks. Behind planks is earth, and that is what comes through where they do not meet.
    pub(crate) fn shed(&self, x: i32, y: i32) -> [Option<(Stuff, f32)>; 4] {
        use crate::tuning::drifts::{PLANK, SIFTS};
        let Some(w) = self.wall_there(x, y) else { return [None; 4] };
        let own = self.cut(&w);
        std::array::from_fn(|side| {
            let (k, on) = (axis(side), ahead(side));
            let mut much = 0.;
            let mut of = None;
            for p in own.iter().filter(|p| if on { p.to[k] > (if k == 0 { x } else { y }) as f32 + 0.99 } else { p.from[k] < (if k == 0 { x } else { y }) as f32 + 0.01 }) {
                let (wide, high) = (p.to[1 - k] - p.from[1 - k], p.to[2] - p.from[2]);
                of = of.or(crate::crumbs::crumbles(p.of));
                if p.of == Stuff::Wood { let j = self.hand((y * self.w + x) as usize, p.of).joint; (of, much) = (Some(Stuff::Earth), much + (j.0 + j.1) / 2. * SIFTS * PLANK * high); continue; }
                // An edge worn round is a square less a quarter of a circle, and a corner that is off a pyramid.
                much += (1. - std::f32::consts::FRAC_PI_4) * p.edge * p.edge * 2. * (wide + high);
                much += (0..8).filter(|c| (c >> k & 1 == 1) == on).map(|c| p.chips[c].powi(3) / 6.).sum::<f32>();
            }
            let blocks = w.courses().flat_map(|c| (0..4).map(move |j| c * 4 + j)).filter(|j| !w.has(*j) && (j >> k & 1 == 1) == on).count();
            of.map(|s| (s, much + blocks as f32 * BLOCK * BLOCK * BLOCK))
        })
    }
    /// The joints of a wall's pieces. One is as wide on its one side as on its other.
    fn joined(&self, w: &Wall, own: &[Piece], only: Option<Id>, to: &mut Vec<Joint>) {
        let beside: Vec<Option<(Cow<'_, Wall>, Vec<Piece>)>> = SIDES.iter().map(|s| self.wall_there(w.x + s.0, w.y + s.1).map(|w| { let all = self.cut(&w); (w, all) })).collect();
        let hand = |p: &Piece| { let at = p.id.parts(); self.hand((at.1 * self.w + at.0) as usize, p.of) };
        let wide = |a: &Piece, b: &Piece| {
            let (a, b) = if a.id < b.id { (a, b) } else { (b, a) };
            let mut d = Rng::new(self.seed ^ (a.id.0 ^ a.id.0 >> 24 ^ b.id.0.rotate_left(7) ^ b.id.0 >> 19) as u32);
            d.next();
            let (p, q) = (hand(a).joint, hand(b).joint);
            let (from, upto) = ((p.0 + q.0) / 2., (p.1 + q.1) / 2.);
            from + (upto - from) * d.unit()
        };
        for p in own.iter().filter(|p| only.is_none_or(|o| o == p.id)) { for side in 0..6 {
            let (k, had) = (axis(side), to.len());
            let cracked = w.cracked(p.id.parts().3 as usize, side);
            let next = own.iter().map(|q| (w, q)).chain(beside.get(side).into_iter().flatten().flat_map(|(w, all)| all.iter().map(move |q| (&**w, q)))).filter(|(_, q)| q.id != p.id);
            to.extend(next.filter_map(|(v, q)| touch(p, q, side).map(|(from, upto)| {
                // Whichever of the two has come away from the other.
                let open = if cracked || v.cracked(q.id.parts().3 as usize, back(side)) { 1. } else { 0. };
                Joint { of: p.id, side: side as u8, to: Some(q.id), from, upto, wide: wide(p, q), open }
            })));
            if to.len() > had { continue; }
            let (mut from, mut upto) = (p.from, p.to);
            (from[k], upto[k]) = if ahead(side) { (p.to[k], p.to[k]) } else { (p.from[k], p.from[k]) };
            // Just over there, whatever that is.
            let mut m = p.mid();
            m[k] = from[k] + if ahead(side) { 0.01 } else { -0.01 };
            let there = self.mass(m).map(|q| q.id);
            to.push(Joint { of: p.id, side: side as u8, to: there, from, upto, wide: if there.is_some() { hand(p).joint.0 } else { 0. }, open: if there.is_some() && cracked { 1. } else { 0. } });
        } }
    }
    /// What is at a point that nobody has laid piece by piece: a deck, the ground, what is over a roof, and the inside of a hill.
    fn mass(&self, p: [f32; 3]) -> Option<Piece> {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        let i = if self.inside(x, y) { Some((y * self.w + x) as usize) } else { None };
        let piece = |kind: Kind, of: Stuff, layer: u32, n: u32, lo: f32, hi: f32| Some(Piece { id: Id::new(x.max(0), y.max(0), layer, n), kind, of, from: [x as f32, y as f32, lo], to: [x as f32 + 1., y as f32 + 1., hi], out: [0.; 4], edge: 0., chips: [0.; 8], turn: 0., sound: 1., firm: true });
        let cube = |layer: u32, lo: f32, hi: f32| {
            let z = p[2].floor();
            let kind = if self.is_land() && i.is_some_and(|i| self.soil.get(i).is_some_and(|s| !matches!(s, crate::land::Soil::Rock | crate::land::Soil::Built))) { Kind::Earth } else { Kind::Rock };
            piece(kind, Stuff::Stone, layer, (z as i32 - DEEP).max(0) as u32, z.max(lo), (z + 1.).min(hi))
        };
        let Some(i) = i else { return if self.is_land() { None } else { cube(INSIDE, f32::MIN, f32::MAX) } };
        if let Some(k) = self.deck_over(i) { let (lo, hi) = self.deck_faces(k); if p[2] >= lo && p[2] < hi { return piece(Kind::Slab, self.decks[k].stuff, DECK, k as u32, lo, hi); } }
        if self.tiles[i].open() {
            let ground = self.ground[i];
            if p[2] < ground { return cube(BELOW, f32::MIN, ground); }
            let (roof, top) = (self.ceil[i], if self.is_land() { self.over.get(i).copied().unwrap_or(0.) } else { f32::MAX });
            return if p[2] >= roof && p[2] < top { cube(ABOVE, roof, top) } else { None };
        }
        // As high as a wall in the open is, and no end to it down here.
        let top = if self.is_land() { self.ceil[i] } else { f32::MAX };
        if p[2] < top { cube(INSIDE, f32::MIN, top) } else { None }
    }
    /// What stands at a point of the world, and what that is joined to. None: air. Rock and earth say what they are and no joints yet.
    pub fn stands_at(&self, p: [f32; 3]) -> Option<(Piece, Vec<Joint>)> {
        if let Some(w) = self.wall_there(p[0].floor() as i32, p[1].floor() as i32) {
            let own = self.cut(&w);
            if let Some(q) = own.iter().find(|q| q.holds(p)) { let mut all = vec![]; self.joined(&w, &own, Some(q.id), &mut all); return Some((*q, all)); }
            // A hole in it is air.
            if p[2] >= w.lo && p[2] < w.hi { return None; }
        }
        self.mass(p).map(|q| (q, vec![]))
    }
    /// What stands in a box of the world. It is worked out anew for whoever asks: ask once, by the room or the tile, and keep it
    /// for as long as `walls.rev` and `walls.wears` stay as they are. `mass`: rock, earth and decks too, a cube at a time.
    pub fn stands_in(&self, from: [f32; 3], to: [f32; 3], mass: bool) -> Stands {
        let mut all = Stands::default();
        let into = |q: &Piece| (0..3).all(|k| q.to[k] > from[k] && q.from[k] < to[k]);
        for y in from[1].floor() as i32..to[1].ceil() as i32 { for x in from[0].floor() as i32..to[0].ceil() as i32 {
            let w = self.wall_there(x, y);
            if let Some(w) = &w {
                let own = self.cut(w);
                let mut joints = vec![];
                self.joined(w, &own, None, &mut joints);
                let had = all.pieces.len();
                all.pieces.extend(own.into_iter().filter(into));
                all.joints.extend(joints.into_iter().filter(|j| all.pieces[had..].iter().any(|p| p.id == j.of)));
            }
            if !mass { continue; }
            let mut z = from[2];
            while z < to[2] {
                match self.mass([x as f32 + 0.5, y as f32 + 0.5, z]).filter(|_| w.as_ref().is_none_or(|w| z < w.lo || z >= w.hi)) {
                    Some(mut q) => { if let Some(w) = &w { if q.from[2] < w.lo { q.to[2] = q.to[2].min(w.lo); } else { q.from[2] = q.from[2].max(w.hi); } } z = q.to[2].max(z + 0.01); all.pieces.push(q); }
                    None => z += 0.125,
                }
            }
        } }
        all
    }
}
