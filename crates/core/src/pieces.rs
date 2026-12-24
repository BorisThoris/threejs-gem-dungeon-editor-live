//! What stands here: the one question about any place of a floor. `Floor::stands_at` answers for a point, `stands_in` for a
//! box, and both in pieces: each of a stuff, so big, cut and set in its own way, and the joints it has with whatever is beside
//! it. Picture, blows, weight, sound, damp and roots ask here, and hear the same of a wall that nobody has touched, out of the
//! floor itself, as of one that has been bitten, out of `Walls`.
//!
//! A line, a crack, a hole or a stone that stands out is a joint or a piece, or it is not there. How any of it is kept is nobody
//! else's business: a piece may be of any size, and its `Id` means nothing but that it is this one for as long as it stands.

use crate::bond::{self, Is, Meet, Stone, Yard, dice, stands_out};
use crate::map::{Floor, is_hung};
use crate::tuning::bond::WAYS;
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
    /// Nobody laid it: it is what the floor was dug into, below it, over it, beside it and off its map.
    pub fn ground(self) -> bool { matches!((self.0 >> 20 & 15) as u32, BELOW | ABOVE | INSIDE | OUTSIDE) }
    /// Whose stone it is, and its number there. None: it is no stone of a wall.
    pub(crate) fn stone(self) -> Option<(i32, i32, u16)> { (self.0 >> 20 & 15 == 0).then_some(((self.0 >> 24 & 0xf_ffff) as i32, (self.0 >> 44 & 0xf_ffff) as i32, self.0 as u16)) }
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
    pub open: f32, /// Somebody has touched one of the two, and `open` is all there is to say. Otherwise its years are still to be asked: see `Floor::aged`.
    pub kept: bool }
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

/// What a piece belongs to that is no wall's: rock and earth are told of by the cube, below a floor, over a roof, inside a hill.
const BELOW: u32 = 1;
const ABOVE: u32 = 2;
const DECK: u32 = 3;
const INSIDE: u32 = 4;
const OUTSIDE: u32 = 5;
/// Heights are counted from here, so that none is less than nothing.
const DEEP: i32 = -512;

impl Floor {
    fn inside(&self, x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < self.w && y < self.h }
    /// A stone as whoever cut it cut that one, and as it is now. None: it is out.
    fn cut(&self, s: &Stone, hung: &[(i32, i32)]) -> Option<Piece> {
        let i = (s.y * self.w + s.x) as usize;
        let block = match self.walls.at(s.x, s.y) { Some(w) => Some(w.block(s.key).filter(|b| b.there)?), None => None };
        let way = &WAYS[self.walls.plots[i].way as usize];
        // What hangs on a wall was hung where it is even.
        let even = s.tiles().any(|t| hung.contains(&t));
        let part = GRAIN / 4.;
        let out = [0, 1, 2, 3].map(|d| { let v = stands_out(way, s.own, d); (if even { v.clamp(-1, 0) } else { v }) as f32 * part });
        let edge = (2 + dice(s.own, 20, way.corner + 1)) as f32 * part;
        // As much off a small one as looks right on it.
        let most = ((0..3).map(|k| s.to[k] - s.from[k]).min().unwrap_or(0) / 3).min(way.corner);
        let chips = [0, 1, 2, 3, 4, 5, 6, 7].map(|c| dice(s.own, 24 + c, most * 4 + 1) as f32 * part);
        let firm = !s.tiles().any(|t| self.walls.may.get((t.1 * self.w + t.0) as usize).is_some_and(|g| g.is_some()));
        let kind = if self.bare(i) { Kind::Rock } else { Kind::Laid };
        Some(Piece { id: Id::new(s.x, s.y, 0, s.key as u32), kind, of: block.map_or_else(|| self.faced(i), |b| b.of), from: s.from.map(|v| v as f32 * GRAIN), to: s.to.map(|v| v as f32 * GRAIN), out, edge, chips, turn: 0., sound: block.map_or(1., |b| b.sound()), firm })
    }
    /// The tiles of wall that something hangs on.
    fn hung(&self) -> Vec<(i32, i32)> { self.things.iter().filter(|t| is_hung(t.kind)).map(|t| { let o = t.out(); ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32) }).collect() }
    /// What a stone is joined to, and where it can be seen.
    fn joined(&self, meets: &[Meet], s: &Stone, to: &mut Vec<Joint>) {
        let (id, own) = (Id::new(s.x, s.y, 0, s.key as u32), WAYS[self.walls.plots[(s.y * self.w + s.x) as usize].way as usize].joint);
        let told = |a: (i32, i32, u16), side: usize, b: Option<(i32, i32, u16)>| self.walls.at(a.0, a.1)?.block(a.2)?.open(side, b.map(|b| ((b.0 - a.0) as i8, (b.1 - a.1) as i8, b.2)));
        for &Meet { side, to: next, from, upto } in meets {
            let (from, upto, d) = (from.map(|v| v as f32 * GRAIN), upto.map(|v| v as f32 * GRAIN), side as usize);
            // Whichever of the two is kept knows.
            let me = (s.x, s.y, s.key);
            let open = told(me, d, next).or_else(|| told(next?, back(d), Some(me)));
            if let Some(o) = next && self.walls.at(o.0, o.1).is_none_or(|w| w.block(o.2).is_some_and(|b| b.there)) {
                // As wide as whoever of the two worked the rougher made it.
                let wide = own.max(WAYS[self.walls.plots[(o.1 * self.w + o.0) as usize].way as usize].joint) as f32 * GRAIN;
                to.push(Joint { of: id, side, to: Some(Id::new(o.0, o.1, 0, o.2 as u32)), from, upto, wide, open: open.unwrap_or(0.), kept: open.is_some() });
                continue;
            }
            // Just over there, whatever that is: where another was is nothing.
            let (k, on) = along(d);
            let mut m = [0, 1, 2].map(|i| (from[i] + upto[i]) / 2.);
            m[k] += if on { 0.01 } else { -0.01 };
            let there = if next.is_some() { None } else { self.mass(m).map(|q| q.id) };
            to.push(Joint { of: id, side, to: there, from, upto, wide: if there.is_some() { own as f32 * GRAIN } else { 0. }, open: if there.is_some() { open.unwrap_or(0.) } else { 0. }, kept: open.is_some() });
        }
    }
    /// All that each of some stones meets, and how far open every such joint is by now.
    pub(crate) fn years(&self, yard: &mut Yard, own: &[Stone]) -> Vec<Vec<(Meet, f32)>> {
        let mut near: Vec<Stone> = own.to_vec();
        let mut had: std::collections::HashSet<(i32, i32, u16)> = own.iter().map(|s| (s.x, s.y, s.key)).collect();
        let (mut all, mut of) = (Stands::default(), vec![]);
        for s in own {
            let meets = yard.meets(s);
            for (x, y, key) in meets.iter().filter_map(|m| m.to) { if had.insert((x, y, key)) { near.extend(yard.reach(x, y).iter().find(|o| (o.x, o.y, o.key) == (x, y, key))); } }
            self.joined(&meets, s, &mut all.joints);
            of.push(meets);
        }
        all.pieces = near.iter().filter_map(|s| self.cut(s, &[])).collect();
        let mut open = self.aged(&all).into_iter().zip(&all.joints).map(|(a, j)| a.map_or(j.open, |a| a.open));
        of.into_iter().map(|m| m.into_iter().zip(open.by_ref()).collect()).collect()
    }
    /// What is at a point that nobody has laid piece by piece: a deck, the ground, what is over a roof, and the inside of a hill.
    fn mass(&self, p: [f32; 3]) -> Option<Piece> {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        let i = if self.inside(x, y) { Some((y * self.w + x) as usize) } else { None };
        let piece = |kind: Kind, of: Stuff, layer: u32, n: u32, lo: f32, hi: f32| Some(Piece { id: Id::new(x, y, layer, n), kind, of, from: [x as f32, y as f32, lo], to: [x as f32 + 1., y as f32 + 1., hi], out: [0.; 4], edge: 0., chips: [0.; 8], turn: 0., sound: 1., firm: true });
        let cube = |layer: u32, lo: f32, hi: f32| {
            let z = p[2].floor();
            let kind = if self.is_land() && i.is_some_and(|i| self.soil.get(i).is_some_and(|s| !matches!(s, crate::land::Soil::Rock | crate::land::Soil::Built))) { Kind::Earth } else { Kind::Rock };
            piece(kind, Stuff::Stone, layer, (z as i32 - DEEP).max(0) as u32, z.max(lo), (z + 1.).min(hi))
        };
        let Some(i) = i else { return if self.is_land() { None } else { cube(OUTSIDE, f32::MIN, f32::MAX) } };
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
    /// From how high to how high a tile is built of pieces, whether they are there or not.
    fn built(&self, x: i32, y: i32) -> Option<(f32, f32)> {
        if !self.inside(x, y) { return None; }
        let p = self.walls.plots.get((y * self.w + x) as usize)?;
        matches!(p.is, Is::Wall | Is::Under).then(|| (p.lo as f32 * GRAIN, p.hi as f32 * GRAIN))
    }
    /// What stands at a point of the floor, and what that is joined to. None: air. Rock and earth say what they are and no joints yet.
    pub fn stands_at(&self, p: [f32; 3]) -> Option<(Piece, Vec<Joint>)> {
        let mut yard = Yard::new(self);
        let (q, s) = self.piece_at(&mut yard, p, &self.hung())?;
        let mut all = vec![];
        if let Some(s) = s { self.joined(&yard.meets(&s), &s, &mut all); }
        Some((q, all))
    }
    /// The same without its joints, for whoever asks about many points at once; and as a stone, if it is one of a wall.
    pub(crate) fn piece_at(&self, yard: &mut Yard, p: [f32; 3], hung: &[(i32, i32)]) -> Option<(Piece, Option<Stone>)> {
        let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
        if let Some((lo, hi)) = self.built(x, y) {
            let g = p.map(|v| (v / GRAIN).floor() as i32);
            if let Some(s) = yard.reach(x, y).iter().find(|s| (0..3).all(|k| g[k] >= s.from[k] && g[k] < s.to[k])).copied() { return Some((self.cut(&s, hung)?, Some(s))); }
            if p[2] >= lo && p[2] < hi { return None; }
        }
        self.mass(p).map(|q| (q, None))
    }
    /// What stands in a box of the floor. It is worked out anew for whoever asks: ask once, by the room or the tile, and keep it
    /// for as long as `walls.rev` and `walls.wears` stay as they are. `mass`: rock, earth and decks too, a cube at a time.
    pub fn stands_in(&self, from: [f32; 3], to: [f32; 3], mass: bool) -> Stands {
        let (mut all, mut yard, hung) = (Stands::default(), Yard::new(self), self.hung());
        let into = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| b[k] > from[k] && a[k] < to[k]);
        let tiles: Vec<(i32, i32)> = (from[1].floor() as i32..to[1].ceil() as i32).flat_map(|y| (from[0].floor() as i32..to[0].ceil() as i32).map(move |x| (x, y))).collect();
        let mut had = std::collections::HashSet::new();
        for &(x, y) in &tiles {
            for s in yard.reach(x, y).to_vec() {
                if !into(s.from.map(|v| v as f32 * GRAIN), s.to.map(|v| v as f32 * GRAIN)) || !had.insert((s.x, s.y, s.key)) { continue; }
                let Some(q) = self.cut(&s, &hung) else { continue };
                all.pieces.push(q);
                self.joined(&yard.meets(&s), &s, &mut all.joints);
            }
            if !mass { continue; }
            let built = self.built(x, y);
            let mut z = from[2];
            while z < to[2] {
                if let Some((lo, hi)) = built && z >= lo && z < hi { z = hi; continue; }
                match self.mass([x as f32 + 0.5, y as f32 + 0.5, z]) {
                    Some(mut q) => { if let Some((lo, hi)) = built { if q.from[2] < lo { q.to[2] = q.to[2].min(lo); } else { q.from[2] = q.from[2].max(hi); } } z = q.to[2].max(z + 0.01); all.pieces.push(q); }
                    None => z += 0.125,
                }
            }
        }
        all
    }
}
