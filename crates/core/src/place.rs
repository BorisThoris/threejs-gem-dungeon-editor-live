//! What a floor was built as, before anybody came to live in it: three things that are decided apart from one another and are
//! kept side by side for every room. Its **shape** and how it is joined to the next (`delve`), what it is **made of** (a mix of
//! grounds rather than one of them), and what it was **for**. A temple can stand in moss, and a prison be round.
//!
//! The order in which `delve` settles them, so that each can ask about what is before it: the mission (which rooms, and what
//! leads where), the house and its wings, purposes, shapes and drawings, places on the map, what each is made of, what stands
//! in it. Nobody overwrites what an earlier step has settled: whoever gives purposes takes rooms that are still `Any`.

use crate::map::{Biome, Floor};

/// The whole floor: what somebody once meant by it. `Delve` is only dug.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum House { #[default] Delve, Fortress, Temple, Palace, Prison, College }
crate::pack::pack_enum!(House { Delve, Fortress, Temple, Palace, Prison, College });

/// How a room is laid out, whatever size it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Shape { /// Four walls, more or less.
    #[default] Chamber, /// Small enough to be at both ends of at once.
    Cell, /// Longer than it is wide, by a good deal.
    Gallery, /// Big, and open from side to side.
    Hall, /// A walk all round something in the middle.
    Court, Round, /// Two halls through one another.
    Cross, /// One arm longer than the other.
    Ell, /// A room with another in it.
    Nested, /// Nobody built it.
    Cave }
crate::pack::pack_enum!(Shape { Chamber, Cell, Gallery, Hall, Court, Round, Cross, Ell, Nested, Cave });

/// What a room was for. Wings are given theirs with the house; the rest is for whoever has a use for a room.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Purpose { /// Nobody has said.
    #[default] Any,
    Barracks, Armoury, Refectory, Library, Chapel, Prison, Throne, Garden, Stores,
    Shrine, Workshop, Nursery, Archive, Market, Haven, Mine }
crate::pack::pack_enum!(Purpose { Any, Barracks, Armoury, Refectory, Library, Chapel, Prison, Throne, Garden, Stores, Shrine, Workshop, Nursery, Archive, Market, Haven, Mine });

impl Purpose {
    /// Said on the way into the first such room of a floor.
    pub fn line(self) -> &'static str {
        match self {
            Purpose::Barracks => "Bunks, made up in rows. Nobody has been relieved in a long while.",
            Purpose::Armoury => "Racks along the walls. Somebody took stock, and then took the rest.",
            Purpose::Refectory => "Long tables. The places are still laid.",
            Purpose::Library => "Books to the ceiling, and quiet between them.",
            Purpose::Chapel => "Pews, all facing the same stone face.",
            Purpose::Prison => "Cells. All of them are open.",
            Purpose::Throne => "A hall built to make whoever came in feel small.",
            Purpose::Garden => "Somebody kept a garden down here, without any sun.",
            Purpose::Stores => "Stores, stacked for a siege that must have come.",
            _ => crate::delve::trades::line(self),
        }
    }
}

/// Of what a place is made: so much of each `Biome`, in their order. What is not said to be anything is nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Blend(pub [u8; 6]);
crate::pack::pack_tuple!(Blend 0 a);
impl Blend {
    pub fn of(b: Biome) -> Blend { let mut w = [0; 6]; w[b as usize] = 255; Blend(w) }
    /// By how much there is of each beside the others. Nothing of anything is nothing.
    pub fn from(w: [f32; 6]) -> Blend { let all: f32 = w.iter().sum(); if all > 0. { Blend(w.map(|v| (v / all * 255. + 0.5) as u8)) } else { Blend::default() } }
    /// How much of all there is here is this, 0 to 1.
    pub fn share(&self, b: Biome) -> f32 { let all: u32 = self.0.iter().map(|v| *v as u32).sum(); if all == 0 { 0. } else { self.0[b as usize] as f32 / all as f32 } }
    /// What there is most of.
    pub fn main(&self) -> Biome { Biome::ALL.into_iter().rev().max_by_key(|b| self.0[*b as usize]).unwrap_or(Biome::Stone) }
    /// The two there is most of, in the order of `Biome`: so two places side by side say the same two the same way round.
    pub fn pair(&self) -> (Biome, Biome) {
        let a = self.main();
        let b = Biome::ALL.into_iter().rev().filter(|b| *b != a).max_by_key(|b| self.0[*b as usize]).unwrap_or(a);
        if (a as u8) < b as u8 { (a, b) } else { (b, a) }
    }
    /// How far along it is from the first of two to the second, 0 to 1.
    pub fn between(&self, (a, b): (Biome, Biome)) -> f32 { let (a, b) = (self.0[a as usize] as f32, self.0[b as usize] as f32); if a + b > 0. { b / (a + b) } else { 0. } }
}
impl Biome { pub const ALL: [Biome; 6] = [Biome::Timber, Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone]; }

/// Squares to a tile in which a border is drawn: the grains a wall or a floor is laid of.
pub const FINE: f32 = 1. / gem_matter::GRAIN;
// `common.wgsl` has the same two.
fn hash(x: f32, y: f32) -> f32 {
    let q = [x, y, x].map(|v| (v * 0.1031).rem_euclid(1.));
    let d = q[0] * (q[1] + 33.33) + q[1] * (q[2] + 33.33) + q[2] * (q[0] + 33.33);
    ((q[0] + q[1] + d * 2.) * (q[2] + d)).rem_euclid(1.)
}
pub(crate) fn noise(x: f32, y: f32) -> f32 {
    let (i, j, s) = (x.floor(), y.floor(), |f: f32| f * f * (3. - 2. * f));
    let (u, v) = (s(x - i), s(y - j));
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    mix(mix(hash(i, j), hash(i + 1., j), u), mix(hash(i, j + 1.), hash(i + 1., j + 1.), u), v)
}
/// How ragged a border is in one of those squares, 0.1 to 0.9: past this much of the second of two, it is the second. `level.wgsl` has the same.
pub fn ragged(x: f32, y: f32) -> f32 { 0.1 + 0.4 * noise(x * 0.06, y * 0.06) + 0.35 * noise(x * 0.227, y * 0.227) + 0.05 * hash(x, y) }

/// Rooms that belong together. The first of a floor's wings is the body of the house, which the others open off.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Wing { pub purpose: Purpose }
crate::pack::pack!(Wing { purpose });

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Site { pub shape: Shape, /// Which of `Plan::wings`.
    pub wing: u8, pub purpose: Purpose, pub blend: Blend }
crate::pack::pack!(Site { shape, wing, purpose, blend });

/// `sites` has one for each of the floor's rooms, or none at all where nobody planned anything.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Plan { pub house: House, pub wings: Vec<Wing>, pub sites: Vec<Site>,
    /// What each tile is made of, or none at all, and then they are as their rooms are.
    pub tiles: Vec<Blend> }
crate::pack::pack!(Plan { house, wings, sites, tiles });

impl Floor {
    /// Whether nobody is to lie in wait there.
    pub fn haven(&self, room: usize) -> bool { self.site(room).purpose == Purpose::Haven }
    /// What was meant by a room. Where nothing was, it is made of what its biome says and is for nothing.
    pub fn site(&self, room: usize) -> Site {
        let mut s = self.plan.sites.get(room).copied().unwrap_or_default();
        if s.blend == Blend::default() && let Some(r) = self.rooms.get(room) { s.blend = Blend::of(r.biome); }
        s
    }
    /// What there is at a tile.
    pub fn mix_at(&self, i: usize) -> Blend { self.plan.tiles.get(i).copied().filter(|b| *b != Blend::default()).unwrap_or_else(|| Blend::of(self.near_at(i))) }
    /// The two that meet at a tile, and how far it is from the first to the second at each of its corners: west before east, north before south.
    pub fn border(&self, i: usize) -> ((Biome, Biome), [u8; 4]) {
        let two = self.mix_at(i).pair();
        if self.plan.tiles.is_empty() { return (two, [if self.mix_at(i).main() == two.1 { 255 } else { 0 }; 4]); }
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        (two, [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(cx, cy)| {
            let mut sum = [0.; 6];
            for (ox, oy) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                let (tx, ty) = (x + cx + ox, y + cy + oy);
                if tx >= 0 && ty >= 0 && tx < self.w && ty < self.h { for (s, v) in sum.iter_mut().zip(self.plan.tiles[(ty * self.w + tx) as usize].0) { *s += v as f32; } }
            }
            let (a, b) = (sum[two.0 as usize], sum[two.1 as usize]);
            if a + b > 0. { (b / (a + b) * 255. + 0.5) as u8 } else { 0 }
        }))
    }
    /// What the ground is laid with at a point, to the square: what can be seen there is what a foot comes down on.
    pub fn laid_at(&self, x: f32, y: f32) -> Biome {
        let (two, c) = self.border(self.idx(x, y));
        if c == [0; 4] { return two.0; }
        if c == [255; 4] { return two.1; }
        let (qx, qy) = ((x * FINE).floor(), (y * FINE).floor());
        let (u, v) = ((qx + 0.5) / FINE - x.floor(), (qy + 0.5) / FINE - y.floor());
        let c = c.map(|c| c as f32 / 255.);
        let (n, s) = (c[0] + (c[1] - c[0]) * u, c[2] + (c[3] - c[2]) * u);
        if n + (s - n) * v > ragged(qx, qy) { two.1 } else { two.0 }
    }
    /// What a wall is faced with at a point on it, `z` up from nought as the ground is, to the square: what can be seen there. `out` is the
    /// way it faces, one step along x or y. A wall goes by the open tile before it, so the two sides of one need not be alike.
    pub fn faced_at(&self, x: f32, y: f32, z: f32, out: (i32, i32)) -> Biome {
        let i = self.idx(x + out.0 as f32 * 0.5, y + out.1 as f32 * 0.5);
        let (two, c) = self.border(i);
        // The two corners at the foot of it, and how far along from the first the point is.
        let (p, q) = match out { (1, _) => (0, 2), (_, 1) => (0, 1), (-1, _) => (1, 3), _ => (2, 3) };
        if c[p] == 0 && c[q] == 0 { return two.0; }
        let (a, b) = (c[p] as f32 / 255., c[q] as f32 / 255.);
        // Squares are counted to the right of whoever faces it, as `level.wgsl` does.
        let to = (out.1 - out.0) as f32;
        let qx = ((x * out.1 as f32 - y * out.0 as f32) * FINE).floor();
        if a + (b - a) * ((qx + 0.5) / FINE * to).rem_euclid(1.) > ragged(qx, (z * FINE).floor()) { two.1 } else { two.0 }
    }
}
