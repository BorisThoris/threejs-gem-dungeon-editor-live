//! Walls that come apart. A tile of wall that something has bitten is kept stone by stone from then on, as `bond` says they were
//! laid: each joined to those beside it, to the ground it stands on and to the wall about it that nobody has touched. Take some
//! out, and what they carried goes round the hole by whatever is stiffest. A joint that is asked for more than its stuff bears
//! cracks, the worst first, and what no joint holds any more comes down as pieces like anything else (see `shards`).
//!
//! What a joint bears is the bank's row for the stuff and how large it is, and nothing else: pressed from above, pulled at its
//! sides and from below. Untouched walls are not kept, and a touched one costs nothing once it lies still.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::bond::{self, DEEP, Is, Plot, ROCK, TILE, Yard, axis};
use crate::building::{Chip, Meets, SIDES, Weak};
use crate::map::*;
use crate::pieces::{DOWN, Joint, UP, back};
use crate::state::*;
use crate::tuning::{DT, masonry::*};
use crate::sum::{JOINT, NONE, Piece, UNIT, grains, rounds_with, units};
use gem_matter::{GRAIN, Stuff, V};
use crate::pack::{In, Out, Pack, Shape};

mod air;
mod weather;
pub(crate) use air::{Port, Ports, Vents};

/// A bit per tile and the exact heights of just the tiles that can be opened. Within each group of 64
/// the number of earlier bits set gives the height's place. Digging only adds to the group it touches.
#[derive(Clone, Debug, Default)]
pub struct Openings { len: usize, groups: Vec<(u64, Vec<Option<f32>>)> }
impl Openings {
    fn new(len: usize) -> Self { Self { len, groups: vec![Default::default(); len.div_ceil(64)] } }
    fn allow(&mut self, i: usize, ground: f32) {
        let (mask, levels) = &mut self.groups[i / 64];
        let bit = 1u64 << (i % 64);
        debug_assert_eq!(*mask & bit, 0);
        levels.insert((*mask & (bit - 1)).count_ones() as usize, Some(ground));
        *mask |= bit;
    }
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
    pub fn fill(&mut self, ground: Option<f32>) {
        *self = Self::new(self.len);
        if let Some(g) = ground { for i in 0..self.len { self.allow(i, g); } }
    }
    pub fn get(&self, i: usize) -> Option<&Option<f32>> { (i < self.len).then(|| &self[i]) }
    pub fn iter(&self) -> impl Iterator<Item = &Option<f32>> { (0..self.len).map(|i| &self[i]) }
    fn bytes(&self) -> usize {
        std::mem::size_of_val(self.groups.as_slice()) + self.groups.iter().map(|(_, g)| g.capacity() * size_of::<Option<f32>>()).sum::<usize>()
    }
}
impl std::ops::Index<usize> for Openings {
    type Output = Option<f32>;
    fn index(&self, i: usize) -> &Self::Output {
        assert!(i < self.len);
        let (mask, levels) = &self.groups[i / 64];
        let bit = 1u64 << (i % 64);
        if mask & bit == 0 { &None } else { &levels[(mask & (bit - 1)).count_ones() as usize] }
    }
}
// Same list of optional heights on disk as before.
impl Pack for Openings {
    fn put(&self, o: &mut Out) { o.count(self.len as u64); crate::pack::column(self.iter(), o); }
    fn get(i: &mut In) -> Option<Self> {
        let all = Vec::<Option<f32>>::get(i)?;
        let mut out = Self::new(all.len());
        for (k, g) in all.into_iter().enumerate() { if let Some(g) = g { out.allow(k, g); } }
        Some(out)
    }
    fn shape(s: &mut Shape) { Vec::<Option<f32>>::shape(s); }
}

#[test]
fn the_same_openings_fit_an_older_save() {
    for n in [0, 1, 63, 64, 65, 155] {
        let mut may = Openings::new(n);
        let mut old = vec![None; n];
        for i in (0..n).rev().filter(|i| i % 3 != 1) {
            let g = -(i as f32) / 17.;
            may.allow(i, g);
            old[i] = Some(g);
        }
        let (mut a, mut b) = (Out::default(), Out::default());
        old.put(&mut a);
        may.put(&mut b);
        assert_eq!(a.0, b.0);
        let back = <Openings as Pack>::get(&mut In::new(&a.0)).unwrap();
        assert!(back.iter().eq(old.iter()));
        assert_eq!(back.get(n), None);
    }
}

/// Between which heights there may be blocks.
pub const LOWEST: f32 = -1.;
pub const HIGHEST: f32 = 7.;
/// Grains in half a tile each way, which is what `tuning::masonry` counts in, and in one face of that.
const WHOLE: f32 = (DEEP * DEEP * DEEP) as f32;
const FACE: f32 = (DEEP * DEEP) as f32;
/// A tile moves what is beside it if one of its blocks went so far in a round, and lies still if none went so far, in `sum`'s units.
const STIRS: i32 = (DEEP * DEEP * DEEP) as i32 * UNIT / 50;
const RESTS: i32 = (DEEP * DEEP * DEEP) as i32 * UNIT / 500;

/// What a block is joined to on one side, the ground or rock if to no other; how large the joint is, and how much of it is open.
#[derive(Clone, Copy, Debug)]
pub struct Tie { pub side: u8, /// Of `CUT`, which is all of it: then it is cracked through. And whether it is so by what was done to it, and not by its years alone.
    open: u16, done: bool, /// What grew there is dead, and nothing does any more.
    dead: bool, /// Whose the other is, counted from the tile it is in itself, and its number. `FIRM`: no other's.
    to: (i8, i8, u16), pub area: u16, /// Where that is among the walls that are kept: which of them, and which of its blocks. See `Walls::finds`.
    at: (u16, u16) }
const FIRM: (i8, i8, u16) = (0, 0, u16::MAX);
/// It is the ground, or wall that nobody has touched; and there is no such stone.
const IS_FIRM: (u16, u16) = (u16::MAX, 0);
const IS_NONE: (u16, u16) = (u16::MAX, 1);
const CUT: u16 = u16::MAX;
impl Tie {
    fn cut(&self) -> bool { self.area == 0 || self.open == CUT }
    fn open(&self) -> f32 { if self.cut() { 1. } else { self.open as f32 / CUT as f32 } }
    /// As much of it as still carries, in grains.
    fn bears(&self) -> f32 { self.area as f32 * (1. - self.open()) }
}
/// One stone of a wall. Where it lies is in grains of the world.
#[derive(Clone, Debug)]
pub struct Block { /// Its number in its tile; the lower lies lower.
    pub key: u16, pub from: [i16; 3], pub to: [i16; 3], pub of: Stuff, /// Whether it is still in the wall.
    pub there: bool, /// How much of it is whole, 0 to 1; which way it was knocked; how much more it carries than it was laid to, in `sum`'s units; for how long it has had nothing to hold it; and how much its joints have been torn at, 0 to 1.
    sound: f32, shove: (f32, f32), bends: i32, hang: f32, torn: f32, pub ties: Box<[Tie]> }
/// A block that reaches into a tile, whosever it is, and where it lies.
#[derive(Clone, Copy, Debug)]
pub struct Into { x: i16, y: i16, key: u16, pub from: [i16; 3], pub to: [i16; 3] }
/// A tile of wall in blocks.
#[derive(Clone, Debug)]
pub struct Wall {
    pub x: i32, pub y: i32, /// From how high to how high in the world anybody can see it.
    pub lo: f32, pub hi: f32, /// What it was built of.
    pub of: Stuff, /// The blocks whose middle is in it, and all that reach into it.
    pub blocks: Vec<Block>, pub into: Vec<Into>, /// The roof has been told that nothing is left at the top; what that put on it when somebody first asked, and what more it puts now on each quarter of it.
    bare: bool, roofed: Option<i32>, laden: i32, /// The weight in it is still finding its way.
    busy: bool, /// The most that is asked of any joint in it, 1 being all it bears.
    asks: f32, /// When something about its blocks last changed, by `Walls::clock`; and which joint is asked the most, and when that was found out.
    moved: u64, worst: (f32, usize, usize), told_at: u64,
}
#[derive(Clone, Debug, Default)]
pub struct Walls {
    pub of: Vec<Wall>, /// Goes up whenever a block goes, for whoever draws them.
    pub rev: u32, /// Goes up whenever a block is seen to be more worn: see `Block::worn`. Nothing about how they lie has changed then.
    pub wears: u32, /// How high the ground would be in each tile of wall that may be opened, and what was built in every tile. They are asked once, of the floor as it was built.
    pub may: Openings, pub plots: Vec<Plot>, /// Which of `of` a tile is, and one more; how wide the floor is.
    nth: Vec<u16>, wide: i32, /// Something is on its way out, or has just gone.
    loose: bool, /// For how long some joint has had too much.
    over: f32, /// Where one of them groaned last, and when.
    said: (f32, f32, f32), /// Where a hand struck one last, and when.
    hand: (f32, f32, f32), /// Every joint knows where the other one is: until another tile is kept, or one is laid anew.
    found: bool, /// The number of the first block of each tile, counted through all of them; and what every block was last seen to be held by.
    first: Vec<usize>, held: Vec<(u16, u16)>, /// The stones that have been laid out in this step, for the next tile that it bites into: one blast asks for the same ones many times.
    pub(crate) laid: bond::Laid, /// Goes up with every change to a block; and which tiles have joints with each.
    clock: u64, beside: Vec<Vec<usize>>,
    /// Missing wall grains and recessed paving columns. The high key bits distinguish the two paving faces from walls.
    removed: std::collections::BTreeMap<u32, Vec<[i32; 3]>>,
}
const PAVING_FLOOR: u32 = 1 << 30;
const PAVING_ROOF: u32 = 2 << 30;
const DETACHED_SUPPORT: u32 = PAVING_ROOF | (1 << 28);
const SUPPORT_TILE: u32 = (1 << 28) - 1;
pub(crate) const SUPPORT_DEPTH: i32 = crate::tuning::paving::GREAT.1 + crate::tuning::paving::BOSS_DOWN;
const _: () = assert!(SUPPORT_DEPTH >= crate::tuning::paving::BEAM.1);
const ROOF_TOP: u32 = PAVING_ROOF | (1 << 29);
const ROOF_TOP_TILE: u32 = (1 << 29) - 1;
const ROOF_GRAINS: u32 = ROOF_TOP | (1 << 28);
pub(crate) const ROOF_GRAIN_LIMIT: i32 = 2 * TILE;
const BORE_POCKET: u32 = 3 << 30;
const CUT_TILE: u32 = PAVING_FLOOR - 1;
// Where the other one is they find out for themselves.
crate::pack::pack!(Tie { side, open, done, dead, to, area } anew { at: IS_NONE });
crate::pack::pack!(Block { key, from, to, of, there, sound, shove, bends, hang, torn, ties });
crate::pack::pack!(Into { x, y, key, from, to });
crate::pack::pack!(Wall { x, y, lo, hi, of, blocks, into, bare, roofed, laden, busy, asks } anew { moved: 0, worst: (0., 0, 0), told_at: 0 });
// `rev` and `wears` are for whoever draws them: see `past::takes_over`.
crate::pack::pack!(Walls { of, may, plots, nth, wide, loose, over, said, hand, removed } anew { rev: 0, wears: 0, found: false, first: vec![], held: vec![], laid: Default::default(), clock: 0, beside: vec![] });
/// What is on the other side of a joint.
enum Next { Block(usize, usize), /// The ground, or wall that nobody has touched.
    Firm, Nothing }

impl Block {
    /// From how high to how high in the world.
    pub fn span(&self) -> (f32, f32) { (self.from[2] as f32 * GRAIN, self.to[2] as f32 * GRAIN) }
    pub fn mid(&self) -> [f32; 3] { [0, 1, 2].map(|k| (self.from[k] as f32 + self.to[k] as f32) / 2. * GRAIN) }
    fn volume(&self) -> f32 { (0..3).map(|k| (self.to[k] - self.from[k]) as f32).product() }
    /// How large it is against half a tile each way.
    fn size(&self) -> f32 { self.volume() / WHOLE }
    /// What it takes to get it out, by its size: not all of one that is twice as large, for it reaches further than whoever
    /// digs has to go. So a hole of one width costs much the same, however large the stones are.
    fn takes(&self) -> f32 { (self.size() * self.size().sqrt()).sqrt() }
    /// Pressure fades away from the contact. What can crumble goes to grains once the stone itself has had enough.
    fn crushes(&self, V(x, y, z): V, force: f32) -> bool {
        let d = [x, y, z].into_iter().enumerate().map(|(i, v)| {
            let near = v.clamp(self.from[i] as f32 * GRAIN, self.to[i] as f32 * GRAIN);
            ((v - near) / CRUMBLE_REACH).raised(2)
        }).sum::<f32>();
        force >= (1. + d) * CRUMBLE * tough(self.of.bears()) * self.takes() * self.sound.larger(CRUMBLE_MIN)
    }
    fn lies_on(&self) -> f32 { (self.to[0] - self.from[0]) as f32 * (self.to[1] - self.from[1]) as f32 }
    /// How much of it is whole, 0 to 1.
    pub fn sound(&self) -> f32 { self.sound }
    fn cut_faces(&self, g: [i32; 3]) -> u8 {
        let mut faces = 0;
        for side in 0..6 {
            let (i, on) = axis(side);
            let edge = if on { self.to[i] - 1 } else { self.from[i] };
            if g[i] == edge as i32 { faces |= 1 << side; }
        }
        faces
    }
    /// How far gone it is, for whoever draws it: 0 whole, 8 all but out.
    pub fn worn(&self) -> u8 { ((1. - self.sound) * 8.).ceil().clamp(0., 8.) as u8 }
    /// How far open it is towards what it is joined to on a side; None there is ground or rock. None: it is not joined to that.
    pub(crate) fn open(&self, side: usize, to: Option<(i8, i8, u16)>) -> Option<(f32, bool)> { self.ties.iter().filter(|t| t.side as usize == side && t.to == to.unwrap_or(FIRM)).map(|t| (t.open(), t.dead)).reduce(|a, b| (a.0.larger(b.0), a.1 || b.1)) }
}
impl Block {
    fn tiles(&self) -> impl Iterator<Item = (i32, i32)> + use<> { bond::Stone { x: 0, y: 0, key: 0, from: self.from.map(|v| v as i32), to: self.to.map(|v| v as i32), own: 0 }.tiles() }
}
impl Into {
    pub fn is_coping(&self) -> bool { bond::is_cap(self.key) }
    /// How deep it reaches into a tile, at the least of the two ways.
    fn deep(&self, x: i32, y: i32) -> i32 { [x, y].iter().enumerate().map(|(k, t)| (self.to[k] as i32).smaller(t * TILE + TILE) - (self.from[k] as i32).larger(t * TILE)).min().unwrap_or(0) }
    fn span(&self) -> (f32, f32) { (self.from[2] as f32 * GRAIN, self.to[2] as f32 * GRAIN) }

}

impl Wall {
    fn sane(&self) -> bool {
        self.blocks.len() < 1000 && self.into.len() < 1000 && self.blocks.is_sorted_by_key(|b| b.key)
            && self.blocks.iter().all(|b| [b.sound, b.shove.0, b.shove.1, b.hang, b.torn].iter().all(|v| v.is_finite()) && b.ties.iter().all(|t| t.side < 6))
            && self.blocks.iter().map(|b| (b.from, b.to)).chain(self.into.iter().map(|b| (b.from, b.to))).all(|(a, b)| (0..3).all(|k| a[k] < b[k] && (-1000..20_000).contains(&a[k]) && b[k] < 20_000))
            && [self.lo, self.hi, self.asks].iter().all(|v| v.is_finite())
    }
    pub fn block(&self, key: u16) -> Option<&Block> { self.blocks.binary_search_by_key(&key, |b| b.key).ok().map(|k| &self.blocks[k]) }
    /// All of its own that are still in it.
    pub fn stand(&self) -> impl Iterator<Item = (usize, &Block)> { self.blocks.iter().enumerate().filter(|b| b.1.there) }
    /// All that will make a difference to it, for whoever compares two runs.
    pub(crate) fn told(&self, mut to: impl FnMut(u64)) {
        to((self.laden as u32 as u64) << 32 | (self.bare as u64) << 1 | self.busy as u64);
        for (_, b) in self.stand() {
            to((b.key as u64) << 48 | (b.of as u64) << 32 | b.hang.to_bits() as u64);
            to((b.shove.0.to_bits() as u64) << 32 | b.shove.1.to_bits() as u64);
            to((b.sound.to_bits() as u64) << 32 | b.bends as u32 as u64);
            to((b.torn.to_bits() as u64) << 32 | b.ties.iter().fold(1, |a: u32, t| a.wrapping_mul(16777619) ^ t.open as u32 ^ (t.dead as u32) << 16) as u64);
        }
    }
    /// The most that is asked of any joint in it, and for how long something has hung there with nothing to hold it.
    pub fn hangs(&self) -> (f32, f32) { (self.asks, self.blocks.iter().map(|b| b.hang).fold(0., Alike::larger)) }
    /// The most that any block in it carries more, or less, than it was laid to, in `sum`'s units.
    pub fn leans(&self) -> i32 { self.stand().map(|b| b.1.bends.abs()).max().unwrap_or(0) }
    /// Whether some of it is coming down, and not only complaining.
    fn comes(&self) -> bool { self.asks > 1. || self.stand().any(|b| b.1.hang > 0.) }
    /// How near it is to coming down, 0 to 1, for whoever has to hear of it. 1 only when it does come.
    pub fn strain(&self) -> f32 { if self.comes() { 1. } else { ((self.asks - GROANS) / (1. - GROANS)).clamp(0., 1.) * MURMURS } }
}
impl Walls {
    /// Nothing in them is on its way down, or finding out that it is.
    pub fn quiet(&self) -> bool { !self.loose && self.over == 0. && self.of.iter().all(|w| !w.busy) }
    /// How many bytes all this is, and of how many tiles.
    pub fn weighs(&self) -> (usize, usize) {
        use std::mem::size_of;
        let one = |w: &Wall| size_of::<Wall>() + w.into.len() * size_of::<Into>() + w.blocks.iter().map(|b| size_of::<Block>() + b.ties.len() * size_of::<Tie>()).sum::<usize>();
        (self.of.iter().map(one).sum::<usize>() + self.nth.len() * 2 + self.may.bytes() + self.plots.len() * size_of::<Plot>(), self.of.len())
    }
    /// Whether they can be those of a floor so wide and so high, for whoever reads them from a file: every list is as long as it has
    /// to be, every number finite, and each tile is found where it says it is.
    pub fn sane(&self, w: i32, h: i32) -> bool {
        let n = (w * h) as usize;
        let on = |x: i32, y: i32| x > 0 && y > 0 && x < w - 1 && y < h - 1;
        self.may.len() == n && (self.plots.is_empty() || self.plots.len() == n) && self.plots.iter().all(|p| p.sane()) && self.may.iter().flatten().all(|g| g.is_finite())
            && (self.of.is_empty() && self.nth.is_empty() || self.nth.len() == n && self.wide == w)
            && self.nth.iter().filter(|k| **k > 0).count() == self.of.len()
            && self.of.iter().enumerate().all(|(k, o)| on(o.x, o.y) && self.nth[(o.y * w + o.x) as usize] as usize == k + 1 && o.sane())
            && self.removed.iter().all(|(&key, cells)| {
                let i = (key & CUT_TILE) as usize;
                if key >= BORE_POCKET {
                    use crate::land::BORE_GRID;
                    let fine = cells.first().is_some_and(|p| p[0] >= BORE_GRID);
                    // The offset distinguishes fine pocket records from the original survey cells.
                    let (first, count) = if fine { (BORE_GRID, BORE_GRID) } else { (0, crate::tuning::lie::CELLS) };
                    return i < n && self.paving_gone(i) && !cells.is_empty()
                        && cells.windows(2).all(|p| p[0][..2] < p[1][..2])
                        && cells.iter().all(|&[u, v, z]| (first..first + count).contains(&u) && (0..count).contains(&v)
                            && (-1_048_576..=1_048_576).contains(&z));
                }
                if key >= ROOF_GRAINS {
                    let tile = (key & SUPPORT_TILE) as usize;
                    return tile < n && !cells.is_empty() && cells.windows(2).all(|p| p[0] < p[1])
                        && cells.iter().all(|&[x, y, z]| x.div_euclid(TILE) == tile as i32 % w
                            && y.div_euclid(TILE) == tile as i32 / w && (0..ROOF_GRAIN_LIMIT).contains(&z));
                }
                if key >= ROOF_TOP {
                    let tile = (key & ROOF_TOP_TILE) as usize;
                    return tile < n && !cells.is_empty() && cells.windows(2).all(|p| p[0][..2] < p[1][..2])
                        && cells.iter().all(|&[x, y, z]| x.div_euclid(TILE) == tile as i32 % w
                            && y.div_euclid(TILE) == tile as i32 / w
                            && (-crate::tuning::paving::BEAM.1.larger(crate::tuning::paving::GREAT.1 + crate::tuning::paving::BOSS_DOWN)..TILE).contains(&z));
                }
                if key >= DETACHED_SUPPORT {
                    let tile = (key & SUPPORT_TILE) as usize;
                    return tile < n && cells.windows(2).all(|p| p[0][..2] < p[1][..2])
                        && cells.iter().all(|&[x, y, mask]| x.div_euclid(TILE) == tile as i32 % w
                            && y.div_euclid(TILE) == tile as i32 / w && (1..1 << SUPPORT_DEPTH).contains(&mask));
                }
                let paving = key >= PAVING_FLOOR;
                i < n && (paving || self.kept(i).is_some()) && (!cells.is_empty() || key >> 30 == 1)
                    && cells.windows(2).all(|p| if paving { p[0][..2] < p[1][..2] } else { p[0] < p[1] })
                    && cells.iter().all(|&[x, y, z]| x.div_euclid(TILE) == i as i32 % w && y.div_euclid(TILE) == i as i32 / w
                        && if paving {
                            (1..=if key >= PAVING_ROOF { crate::paving::CHIP_DEPTH } else { crate::paving::YARD_CUT_DEPTH }).contains(&z)
                        } else { (-1000..20_000).contains(&z) })
            })
            && [self.over, self.said.0, self.said.1, self.said.2, self.hand.0, self.hand.1, self.hand.2].iter().all(|v| v.is_finite())
    }
    fn nth(&self, x: i32, y: i32) -> Option<usize> { if self.of.is_empty() || x < 0 || y < 0 || x >= self.wide { return None; } self.nth.get((y * self.wide + x) as usize).and_then(|n| (*n as usize).checked_sub(1)) }
    /// The same by the number of the tile.
    pub(crate) fn kept(&self, tile: usize) -> Option<usize> { self.nth.get(tile).and_then(|n| (*n as usize).checked_sub(1)) }
    /// Whether nothing of a wall there reaches the roof any more.
    pub fn bare(&self, x: i32, y: i32) -> bool { self.at(x, y).is_some_and(|w| w.bare) }
    pub fn at(&self, x: i32, y: i32) -> Option<&Wall> { self.nth(x, y).map(|n| &self.of[n]) }
    /// What is across a joint, whether it still stands or not, looked up.
    fn across(&self, x: i32, y: i32, to: (i8, i8, u16)) -> (u16, u16) {
        if to == FIRM { return IS_FIRM; }
        let Some(m) = self.nth(x + to.0 as i32, y + to.1 as i32) else { return IS_FIRM };
        self.of[m].blocks.binary_search_by_key(&to.2, |b| b.key).map_or(IS_NONE, |k| (m as u16, k as u16))
    }
    /// Lets every joint know where the other one is, if that has changed. Who lies beside whom stays as it is while stones come out
    /// and joints open, and is asked for all of them several times a step.
    fn finds(&mut self) {
        if std::mem::replace(&mut self.found, true) { return; }
        let mut at = vec![];
        for w in &self.of { for b in &w.blocks { at.extend(b.ties.iter().map(|t| self.across(w.x, w.y, t.to))); } }
        let mut n = 0;
        self.first = self.of.iter().map(|w| { n += w.blocks.len(); n - w.blocks.len() }).collect();
        self.held = vec![IS_NONE; n];
        let mut to = at.iter();
        self.beside = self.of.iter().map(|w| {
            let mut all: Vec<usize> = to.by_ref().take(w.blocks.iter().map(|b| b.ties.len()).sum()).filter(|a| a.0 != u16::MAX).map(|a| a.0 as usize).collect();
            all.sort();
            all.dedup();
            all
        }).collect();
        for n in 0..self.of.len() { self.moves(n); }
        for (t, at) in self.of.iter_mut().flat_map(|w| &mut w.blocks).flat_map(|b| &mut b.ties).zip(at) { t.at = at; }
    }
    /// What is on the other side of a joint now. `finds` comes first.
    fn next(&self, t: &Tie) -> Next {
        debug_assert!(self.found);
        self.stood(t, t.at)
    }
    fn stood(&self, t: &Tie, at: (u16, u16)) -> Next {
        if t.cut() { return Next::Nothing; }
        match at { IS_FIRM => Next::Firm, IS_NONE => Next::Nothing, (m, k) => { let (m, k) = (m as usize, k as usize); if self.of[m].blocks[k].there { Next::Block(m, k) } else { Next::Nothing } } }
    }
    /// Something about the blocks of a tile is not as it was, so its joints and those beside it are asked something else.
    fn moves(&mut self, n: usize) { self.clock += 1; self.of[n].moved = self.clock; }
    /// Whether what the joints of a tile are asked is what was found out last.
    fn still_asks(&self, n: usize) -> bool { let at = self.of[n].told_at; self.of[n].moved <= at && self.beside[n].iter().all(|m| self.of[*m].moved <= at) }
    /// Nobody knows any more what holds a block: it is out, or a joint of it has gone.
    fn slips(&mut self, n: usize, k: usize) { if self.found { self.held[self.first[n] + k] = IS_NONE; } }
    /// The blocks that nothing holds: no way through joints that are whole to the ground, or to wall that nobody has touched.
    /// Whatever hung by what is still there hangs by it yet: only the others look for something else.
    fn adrift(&mut self) -> Vec<(usize, usize)> {
        self.finds();
        let mut firm: Vec<Option<bool>> = self.held.iter().map(|h| match *h { IS_FIRM => Some(true), IS_NONE => Some(false), _ => None }).collect();
        let mut way = vec![];
        for i in 0..firm.len() {
            let mut at = i;
            let is = loop { match firm[at] { Some(is) => break is, None => { way.push(at); let (m, k) = self.held[at]; at = self.first[m as usize] + k as usize; } } };
            for at in way.drain(..) { firm[at] = Some(is); }
        }
        let mut all = vec![];
        for (n, w) in self.of.iter().enumerate() { for (k, b) in w.blocks.iter().enumerate() { if firm[self.first[n] + k] != Some(true) && b.there { all.push((n, k)); } } }
        loop {
            let had = all.len();
            all.retain(|&(n, k)| {
                let by = self.of[n].blocks[k].ties.iter().find(|t| match self.next(t) { Next::Firm => true, Next::Block(m, j) => firm[self.first[m] + j] == Some(true), Next::Nothing => false }).map(|t| t.at);
                let i = self.first[n] + k;
                (firm[i], self.held[i]) = (Some(by.is_some()), by.unwrap_or(IS_NONE));
                by.is_none()
            });
            if all.len() == had { return all; }
        }
    }
    /// Keeps the blocks that a changed wall needs to answer for.
    fn keeps(&mut self, w: Wall, wide: i32, tiles: usize) -> usize {
        let i = (w.y * wide + w.x) as usize;
        self.of.push(w);
        self.found = false;
        self.rev += 1;
        self.wide = wide;
        self.nth.resize(tiles, 0);
        self.nth[i] = self.of.len() as u16;
        self.of.len() - 1
    }
    /// That tile and those about it, as far as a stone of it reaches, have something to work out again.
    fn stir(&mut self, x: i32, y: i32) { for (a, b) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1), (2, 0), (0, 2), (-2, 0), (0, -2)] { if let Some(n) = self.nth(x + a, y + b) { self.of[n].busy = true; } } }
    /// Which of them have a block that lies against a tile, or in it. A long one reaches round a corner.
    fn against(&self, x: i32, y: i32) -> Vec<usize> {
        let (from, to) = ([x * TILE, y * TILE], [(x + 1) * TILE, (y + 1) * TILE]);
        let at = |b: &Block| { let (a, z) = (b.from.map(|v| v as i32), b.to.map(|v| v as i32)); (0..2).all(|k| a[k] <= to[k] && z[k] >= from[k]) && (0..2).any(|k| a[k] < to[k] && z[k] > from[k]) };
        self.of.iter().enumerate().filter(|(_, w)| (w.x - x).abs() < 4 && (w.y - y).abs() < 4 && w.stand().any(|b| at(b.1))).map(|w| w.0).collect()
    }
    /// The block that is at a place in the world, if one is there and no grain of it is missing there: of which wall, and its number in that.
    pub(crate) fn block_at(&self, p: gem_matter::V) -> Option<(usize, usize)> {
        let g = [p.0, p.1, p.2].map(|v| (v / GRAIN).floor() as i32);
        let parts = &self.at(g[0].div_euclid(TILE), g[1].div_euclid(TILE))?.into;
        let b = parts.iter().find(|b| (0..3).all(|i| (b.from[i] as i32..b.to[i] as i32).contains(&g[i])))?;
        self.whose(b).filter(|(n, k)| self.of[*n].blocks[*k].there && !self.grain_out(g))
    }
    /// Whose and which one a block is that reaches into a tile. None if nobody has touched where it belongs: then it is whole.
    fn whose(&self, b: &Into) -> Option<(usize, usize)> { let n = self.nth(b.x as i32, b.y as i32)?; self.of[n].blocks.binary_search_by_key(&b.key, |b| b.key).ok().map(|k| (n, k)) }
    pub fn stands(&self, b: &Into) -> bool { self.whose(b).is_none_or(|(n, k)| self.of[n].blocks[k].there) }
    /// What a piece of backing is made of where it differs from its wall's facing.
    pub fn backing_stuff(&self, b: &Into) -> Option<Stuff> {
        let (n, k) = self.whose(b)?;
        let w = &self.of[n];
        let of = w.blocks[k].of;
        let native = bond::bank_key(b.key) && self.plots.get((w.y * self.wide + w.x) as usize).is_some_and(|p| p.backing().is_some());
        (native || of != w.of).then_some(of)
    }
    /// All that is left standing in a tile, or reaches into it.
    pub fn left<'a>(&'a self, w: &'a Wall) -> impl Iterator<Item = &'a Into> { w.into.iter().filter(|b| self.stands(b)) }
    /// Whether anything is out of what was in a tile.
    pub fn bitten(&self, w: &Wall) -> bool { !self.removed_at(w.x, w.y).is_empty() || w.into.iter().any(|b| !self.stands(b)) }
    fn removed_at(&self, x: i32, y: i32) -> &[[i32; 3]] {
        if self.removed.is_empty() || x < 0 || y < 0 || x >= self.wide { return &[]; }
        self.removed.get(&((y * self.wide + x) as u32)).map_or(&[], Vec::as_slice)
    }
    /// Whether a grain at this position remains absent even though its original block is standing.
    pub(crate) fn grain_out(&self, g: [i32; 3]) -> bool {
        self.removed_at(g[0].div_euclid(TILE), g[1].div_euclid(TILE)).binary_search(&g).is_ok()
    }
    pub(crate) fn removed_grains(&self) -> impl Iterator<Item = &[i32; 3]> {
        self.removed.range(..PAVING_FLOOR).flat_map(|(_, g)| g)
    }
    fn paving_key(tile: usize, roof: bool) -> u32 { tile as u32 | if roof { PAVING_ROOF } else { PAVING_FLOOR } }
    pub(crate) fn has_paving_cuts(&self) -> bool { self.removed.last_key_value().is_some_and(|(&k, _)| k >= PAVING_FLOOR) }
    pub(crate) fn paving_cut_at(&self, tile: usize) -> bool {
        self.has_paving_cuts() && (!self.paving_cut(tile, false).is_empty() || !self.paving_cut(tile, true).is_empty() || !self.roof_top_cut(tile).is_empty() || !self.roof_grain_cut(tile).is_empty() || self.has_support_record(tile))
    }
    pub(crate) fn paving_cut(&self, tile: usize, roof: bool) -> &[[i32; 3]] {
        self.removed.get(&Self::paving_key(tile, roof)).map_or(&[], Vec::as_slice)
    }
    pub(crate) fn paving_cuts(&self) -> impl Iterator<Item = (usize, bool, &[[i32; 3]])> {
        self.removed.range(PAVING_FLOOR..DETACHED_SUPPORT).filter(|(_, c)| !c.is_empty()).map(|(&k, c)| ((k & CUT_TILE) as usize, k >= PAVING_ROOF, c.as_slice()))
    }
    pub(crate) fn has_support_record(&self, tile: usize) -> bool { self.removed.contains_key(&(DETACHED_SUPPORT | tile as u32)) }

    /// Keep a surviving bearer visible even if the ceiling over its untouched end later falls.
    pub(crate) fn support_kept(&mut self, tile: usize) {
        if let std::collections::btree_map::Entry::Vacant(cut) = self.removed.entry(DETACHED_SUPPORT | tile as u32) {
            cut.insert(vec![]);
            self.rev = self.rev.wrapping_add(1);
        }
    }

    pub(crate) fn support_cut(&self, tile: usize) -> &[[i32; 3]] {
        self.removed.get(&(DETACHED_SUPPORT | tile as u32)).map_or(&[], Vec::as_slice)
    }
    pub(crate) fn support_cuts(&self) -> impl Iterator<Item = (usize, &[[i32; 3]])> {
        self.removed.range(DETACHED_SUPPORT..ROOF_TOP).map(|(&key, cuts)| ((key & SUPPORT_TILE) as usize, cuts.as_slice()))
    }
    pub(crate) fn support_remove(&mut self, tile: usize, grains: &[[i32; 3]]) {
        let masks = self.removed.entry(DETACHED_SUPPORT | tile as u32).or_default();
        for &[x, y, z] in grains {
            let bit = 1 << (-z - 1);
            match masks.binary_search_by_key(&(x, y), |&[a, b, _]| (a, b)) {
                Ok(i) => masks[i][2] |= bit,
                Err(i) => masks.insert(i, [x, y, bit]),
            }
        }
        self.rev = self.rev.wrapping_add(1);
    }
    pub(crate) fn roof_top_cut(&self, tile: usize) -> &[[i32; 3]] {
        self.removed.get(&(ROOF_TOP | tile as u32)).map_or(&[], Vec::as_slice)
    }
    pub(crate) fn roof_top_cuts(&self) -> impl Iterator<Item = (usize, &[[i32; 3]])> {
        self.removed.range(ROOF_TOP..ROOF_GRAINS).map(|(&key, cuts)| ((key & ROOF_TOP_TILE) as usize, cuts.as_slice()))
    }
    pub(crate) fn roof_top_keeps(&mut self, tile: usize, cuts: Vec<[i32; 3]>) {
        self.removed.insert(ROOF_TOP | tile as u32, cuts);
        self.rev = self.rev.wrapping_add(1);
    }
    pub(crate) fn roof_grain_cut(&self, tile: usize) -> &[[i32; 3]] {
        self.removed.get(&(ROOF_GRAINS | tile as u32)).map_or(&[], Vec::as_slice)
    }
    pub(crate) fn roof_grain_cuts(&self) -> impl Iterator<Item = (usize, &[[i32; 3]])> {
        self.removed.range(ROOF_GRAINS..BORE_POCKET).map(|(&key, cuts)| ((key & SUPPORT_TILE) as usize, cuts.as_slice()))
    }
    /// Absolute horizontal address and height in grains above the original soffit.
    pub(crate) fn roof_grain_remove(&mut self, tile: usize, grain: [i32; 3]) -> bool {
        if !(0..ROOF_GRAIN_LIMIT).contains(&grain[2]) { return false; }
        let cuts = self.removed.entry(ROOF_GRAINS | tile as u32).or_default();
        let Err(at) = cuts.binary_search(&grain) else { return false };
        cuts.insert(at, grain);
        self.rev = self.rev.wrapping_add(1);
        true
    }
    pub(crate) fn bore_pockets(&self, tile: usize) -> &[[i32; 3]] {
        if self.removed.last_key_value().is_none_or(|(&k, _)| k < BORE_POCKET) { return &[]; }
        self.removed.get(&(tile as u32 | BORE_POCKET)).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn bore_tiles(&self) -> impl Iterator<Item = usize> + '_ {
        self.removed.range(BORE_POCKET..).map(|(&key, _)| (key & CUT_TILE) as usize)
    }

    /// Iterate over saved pockets in fine-grid coordinates. Old survey pockets retain their full area.
    pub(crate) fn bore_columns(&self, tile: usize) -> impl Iterator<Item = [i32; 3]> + '_ {
        use crate::land::BORE_GRID;
        let cuts = self.bore_pockets(tile);
        let fine = cuts.first().is_some_and(|p| p[0] >= BORE_GRID);
        let scale = if fine { 1 } else { BORE_GRID / crate::tuning::lie::CELLS };
        cuts.iter().flat_map(move |&[u, v, z]| {
            let x = if fine { u - BORE_GRID } else { u * scale };
            (0..scale).flat_map(move |a| (0..scale).map(move |b| [x + a, v * scale + b, z]))
        })
    }

    pub(crate) fn bore_pockets_fit(&self, ground: &[f32]) -> bool {
        let step = 1. / crate::tuning::lie::CELLS as f32;
        self.removed.range(BORE_POCKET..).all(|(&key, cuts)| ground.get((key & CUT_TILE) as usize).is_some_and(|&top| {
            cuts.iter().all(|p| {
                let bed = p[2] as f32 / crate::scoops::BORE_STEPS;
                bed < top && bed >= top - step
            })
        }))
    }

    pub(crate) fn bore_keeps(&mut self, tile: usize, cuts: Vec<[i32; 3]>) {
        let key = tile as u32 | BORE_POCKET;
        if cuts.is_empty() {
            if self.removed.remove(&key).is_none() { return; }
        } else { self.removed.insert(key, cuts); }
        self.rev = self.rev.wrapping_add(1);
    }

    /// A floor cut with no remaining flag surface. Roof cuts always name individual grains.
    pub(crate) fn paving_gone(&self, tile: usize) -> bool {
        self.removed.get(&Self::paving_key(tile, false)).is_some_and(Vec::is_empty)
    }
    pub(crate) fn exposed_paving(&self) -> impl Iterator<Item = usize> + '_ {
        self.removed.range(PAVING_FLOOR..PAVING_ROOF)
            .filter(|(_, cuts)| cuts.is_empty()).map(|(&key, _)| (key & CUT_TILE) as usize)
    }
    pub(crate) fn paving_keeps(&mut self, tile: usize, roof: bool, cuts: Vec<[i32; 3]>) {
        self.removed.insert(Self::paving_key(tile, roof), cuts);
        self.rev = self.rev.wrapping_add(1);
    }
    pub(crate) fn paving_forget(&mut self, tile: usize, roof: bool) {
        let bottom = self.removed.remove(&Self::paving_key(tile, roof)).is_some();
        let top = roof && self.roof_top_cut(tile).iter().all(|p| p[2] >= 0)
            && self.removed.remove(&(ROOF_TOP | tile as u32)).is_some();
        let grains = roof && self.removed.remove(&(ROOF_GRAINS | tile as u32)).is_some();
        if bottom || top || grains { self.rev = self.rev.wrapping_add(1); }
    }
    fn cuts_in(&self, (from, to): bond::Flat) -> Vec<[i32; 3]> {
        if self.removed.is_empty() { return vec![]; }
        let mut cuts = vec![];
        for y in from[1].div_euclid(TILE)..=(to[1] - 1).div_euclid(TILE) { for x in from[0].div_euclid(TILE)..=(to[0] - 1).div_euclid(TILE) {
            cuts.extend(self.removed_at(x, y).iter().copied().filter(|g| (0..3).all(|k| (from[k]..to[k]).contains(&g[k]))));
        } }
        cuts.sort_unstable();
        cuts
    }
    /// A place on a joint only carries if there is material on both sides.
    fn contact_area(&self, m: bond::Meet) -> u16 {
        let ((k, on), mut from, mut upto) = (axis(m.side as usize), m.from, m.upto);
        if on || m.to.is_some() { from[k] -= 1; }
        if !on || m.to.is_some() { upto[k] += 1; }
        let mut cuts = self.cuts_in((from, upto));
        // A hole cut from both sides takes up one place on the joint.
        for g in &mut cuts { g[k] = m.from[k]; }
        cuts.sort_unstable();
        cuts.dedup();
        m.area().saturating_sub(cuts.len() as i32).clamp(0, u16::MAX as i32) as u16
    }
    /// Occupied boxes after subtracting the recorded grains. The uncut case is one box.
    pub fn grain_sections(&self, area: bond::Flat) -> Vec<bond::Flat> {
        if (0..3).any(|k| area.1[k] <= area.0[k]) { return vec![]; }
        let cuts = self.cuts_in(area);
        let mut boxes = vec![area];
        let mut i = 0;
        // Cut a whole run along a column at once.
        while let Some(&[x, y, z]) = cuts.get(i) {
            i += 1;
            let mut end = z + 1;
            while cuts.get(i) == Some(&[x, y, end]) { i += 1; end += 1; }
            bond::cut_box(&mut boxes, ([x, y, z], [x + 1, y + 1, end]));
        }
        boxes
    }
    /// Whether a band of a stone still has matter inside this tile.
    fn fills_band(&self, w: &Wall, b: &Into, low: i32, high: i32) -> bool {
        let (x, y) = (w.x * TILE, w.y * TILE);
        let [(ax, bx), (ay, by), (az, bz)] = [
            (x.larger(b.from[0] as i32), (x + TILE).smaller(b.to[0] as i32)),
            (y.larger(b.from[1] as i32), (y + TILE).smaller(b.to[1] as i32)),
            (low.larger(b.from[2] as i32), high.smaller(b.to[2] as i32)),
        ];
        if bx <= ax || by <= ay || bz <= az { return false; }
        let volume = ((bx - ax) * (by - ay) * (bz - az)) as usize;
        let cuts = self.removed_at(w.x, w.y);
        cuts.len() < volume || cuts.iter().filter(|g| (ax..bx).contains(&g[0]) && (ay..by).contains(&g[1]) && (az..bz).contains(&g[2])).count() < volume
    }
    fn foot_blocked(&self, w: &Wall, ground: f32) -> bool {
        let (low, high) = (((ground + STEP + 0.05) / GRAIN).floor() as i32, ((ground + HEAD) / GRAIN).ceil() as i32);
        self.left(w).any(|b| b.deep(w.x, w.y) > TOOTH && self.fills_band(w, b, low, high))
    }
    /// The height of the actual lower and upper grains of a stone in this tile.
    fn standing_span(&self, w: &Wall, b: &Into) -> Option<(f32, f32)> {
        if self.removed_at(w.x, w.y).is_empty() { return Some(b.span()); }
        let zs = b.from[2] as i32..b.to[2] as i32;
        let stands = |&z: &i32| self.fills_band(w, b, z, z + 1);
        let lo = zs.clone().find(stands)?;
        let hi = zs.rev().find(stands).unwrap_or(lo);
        Some((lo as f32 * GRAIN, (hi + 1) as f32 * GRAIN))
    }
    /// From how high to how high there is nothing over a flat piece of a tile, in grains, the lowest first.
    fn gaps(&self, w: &Wall, from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
        let mut is: Vec<(i32, i32)> = self.left(w).flat_map(|b| {
            let from = [from.0.larger(b.from[0] as i32), from.1.larger(b.from[1] as i32), b.from[2] as i32];
            let to = [to.0.smaller(b.to[0] as i32), to.1.smaller(b.to[1] as i32), b.to[2] as i32];
            self.grain_sections((from, to)).into_iter().map(|(lo, hi)| (lo[2], hi[2]))
        }).collect();
        is.sort();
        let (mut at, mut out) = ((w.lo / GRAIN).round() as i32, vec![]);
        for (a, b) in is { if a - at >= LOOKS { out.push((at, a)); } at = at.larger(b); }
        let top = (w.hi / GRAIN).round() as i32;
        if top - at >= LOOKS { out.push((at, top)); }
        out
    }
    /// Every gap one can look through from one side to the other.
    fn through(&self, w: &Wall) -> Vec<(f32, f32)> {
        let (x, y) = (w.x * TILE, w.y * TILE);
        (0..TILE / LOOKS).flat_map(|k| { let k = k * LOOKS; [self.gaps(w, (x + k, y), (x + k + LOOKS, y + TILE)), self.gaps(w, (x, y + k), (x + TILE, y + k + LOOKS))] }).flatten().map(|g| (g.0 as f32 * GRAIN, g.1 as f32 * GRAIN)).collect()
    }
    /// From how high to how high a hole goes right through, the tallest there is.
    pub fn hole(&self, w: &Wall) -> Option<(f32, f32)> { self.through(w).into_iter().reduce(|a, b| if b.1 - b.0 > a.1 - a.0 { b } else { a }) }
}

impl Floor {
    /// What a strike meets where a cut in dressed masonry exposes a different material.
    pub(crate) fn cut_backing_stuff(&self, x: i32, y: i32, side: usize, along: f32, z: f32) -> Option<Stuff> {
        let w = self.walls.at(x, y)?;
        if self.rock_wall((y * self.w + x) as usize) || self.walls.removed_at(x, y).is_empty() { return None; }
        let (k, on) = axis(side);
        let mut g = [x * TILE, y * TILE, (z / GRAIN).floor() as i32];
        g[1 - k] += (along * TILE as f32).floor().clamp(0., (TILE - 1) as f32) as i32;
        g[k] += if on { TILE - 1 } else { 0 };
        if !self.walls.grain_out(g) { return None; }
        for _ in 0..TILE {
            if !self.walls.grain_out(g)
                && let Some(b) = self.walls.left(w).find(|b| (0..3).all(|j| (b.from[j] as i32..b.to[j] as i32).contains(&g[j]))) {
                return self.walls.backing_stuff(b);
            }
            g[k] += if on { -1 } else { 1 };
        }
        None
    }

    /// What a timber end or a wedge actually touches on the other side of its seat.
    pub(crate) fn bearing_grain(&self, g: [i32; 3]) -> bool {
        let [x, y, z] = g;
        let (x, y) = (x.div_euclid(TILE), y.div_euclid(TILE));
        if !self.inside(x, y) || self.walls.grain_out(g) { return false; }
        if let Some(w) = self.walls.at(x, y) {
            return self.walls.left(w).any(|b| (0..3).all(|k| (b.from[k] as i32..b.to[k] as i32).contains(&g[k])));
        }
        let i = (y * self.w + x) as usize;
        match self.walls.plots.get(i) {
            Some(p) if matches!(p.is, Is::Wall | Is::Under) => (p.lo as i32..p.hi as i32).contains(&z),
            _ => self.tiles[i] == Tile::Wall,
        }
    }
}

/// Which tiles of wall may be opened, and how high the ground will be there: every one that has open floor about it which anyone
/// can already walk to, and nothing else: no doorway, nothing at the rim of the map, and nothing beside a room that locks, hides
/// or shuts somebody in. All of them at once let nobody past anything.
pub fn may_open(f: &Floor) -> Openings {
    let mut out = Openings::new(f.tiles.len());
    let all: Vec<(i32, i32)> = (2..f.h - 2).flat_map(|y| (2..f.w - 2).map(move |x| (x, y))).collect();
    may_too(f, &mut out, &all);
    out
}
/// The same for some tiles, and for a floor somebody has dug in: what has opened since is ground like any other, so the rock
/// behind it may open next, and a way goes on as far as the rock does.
fn may_too(f: &Floor, out: &mut Openings, some: &[(i32, i32)]) {
    let (w, reach) = (f.w, f.reachable(false));
    let shut = |r: i16| r >= 0 && matches!(f.rooms[r as usize].kind, RoomKind::Vault | RoomKind::Secret | RoomKind::Arena | RoomKind::Trap | RoomKind::Boss);
    // What cannot fall off a wall holds the tile it is built into.
    let mut keep = vec![false; f.tiles.len()];
    for t in f.things.iter().filter(|t| is_hung(t.kind) && !falls_off(t.kind)) {
        let o = t.out();
        let (x, y) = ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32);
        if f.inside(x, y) { keep[(y * w + x) as usize] = true; }
    }
    for &(x, y) in some {
        if x < 2 || y < 2 || x >= w - 2 || y >= f.h - 2 { continue; }
        let i = (y * w + x) as usize;
        if out[i].is_some() { continue; }
        if f.is_land() {
            if f.tiles[i] == Tile::Wall && f.soil.get(i) == Some(&crate::land::Soil::Built) && !keep[i]
                && let Some(g) = f.beside(i).filter(|j| reach[*j] && f.tiles[*j].open() && f.flags[*j] & SOLID == 0).map(|j| f.ground[j]).reduce(Alike::larger) { out.allow(i, g); }
            continue;
        }
        let fine = |j: usize| f.door_at[j] < 0 && (!f.tiles[j].open() || reach[j] || f.flags[j] & SOLID != 0) && !shut(f.room_at[j]);
        if f.tiles[i] != Tile::Wall || keep[i] || !(-1..=1).all(|b| (-1..=1).all(|a| fine((i as i32 + b * w + a) as usize))) { continue; }
        // No higher than a step from anything beside it that is open, or may be.
        // From somewhere one can stand, and not only from behind what stands there.
        let (mut low, mut high, mut way) = (f32::MIN, f32::MAX, false);
        for d in [1, -1, w, -w] { let j = (i as i32 + d) as usize; let g = if f.tiles[j].open() { Some(f.ground[j]) } else { out[j] }; way |= f.tiles[j].open() && f.flags[j] & (SOLID | OPAQUE) != SOLID; if let Some(g) = g { (low, high) = (low.larger(g - STEP), high.smaller(g + STEP)); } }
        if low > high || !way { continue; }
        out.allow(i, 0f32.clamp(low, high));
    }
}
/// Nothing opens onto the dark: the rock about a tile that is about to open is wall from now on.
pub fn walled_about(f: &mut Floor, x: i32, y: i32) {
    for b in -1..=1 { for a in -1..=1 { let i = ((y + b) * f.w + x + a) as usize; if f.tiles[i] == Tile::Void { (f.tiles[i], f.flags[i]) = (Tile::Wall, SOLID | OPAQUE); } } }
}
/// Hangs on a wall, and comes down with it.
pub fn falls_off(k: ThingKind) -> bool { matches!(k, ThingKind::Torch | ThingKind::Banner | ThingKind::Shelf) }

/// Stones still in a tile even when enough have gone for someone to walk through.
pub(crate) fn remaining(f: &Floor, x: i32, y: i32) -> impl Iterator<Item = &Into> {
    f.walls.at(x, y).into_iter().flat_map(|w| &w.into).filter(|b| f.walls.whose(b).is_some_and(|(n, k)| f.walls.of[n].blocks[k].there))
}

/// From how high to how high it is free at a point of a wall that something has bitten, the lowest gap there is; None where
/// there is none, and in walls that may not be opened.
pub fn room_in(f: &Floor, x: f32, y: f32) -> Option<(f32, f32)> {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    let w = f.walls.at(tx, ty)?;
    f.walls.may.get((ty * f.w + tx) as usize).copied().flatten()?;
    let (gx, gy) = ((x / GRAIN).floor() as i32, (y / GRAIN).floor() as i32);
    f.walls.gaps(w, (gx, gy), (gx + 1, gy + 1)).first().map(|g| (g.0 as f32 * GRAIN, g.1 as f32 * GRAIN))
}

/// The part of a line inside a material box in world coordinates.
pub(crate) fn box_span(a: [f32; 3], v: [f32; 3], (lo, hi): ([f32; 3], [f32; 3]), (mut first, mut last): (f32, f32)) -> Option<(f32, f32)> {
    for k in 0..3 {
        let (lo, hi) = (lo[k], hi[k]);
        if v[k] == 0. {
            if !(lo..hi).contains(&a[k]) { return None; }
            continue;
        }
        let (inward, outward) = if v[k] > 0. { (lo, hi) } else { (hi, lo) };
        first = first.larger((inward - a[k]) / v[k]);
        last = last.smaller((outward - a[k]) / v[k]);
        if first >= last { return None; }
    }
    (first < last).then_some((first, last))
}

/// The first occupied grain along an already clipped line through a lattice.
pub(crate) fn grain_ray(a: [f32; 3], v: [f32; 3], lo: [i32; 3], hi: [i32; 3], (mut first, last): (f32, f32), holds: impl Fn([i32; 3]) -> bool) -> Option<(f32, [i32; 3])> {
    let mut g = [0; 3];
    let mut next = [f32::INFINITY; 3];
    let step = v.map(|d| if d < 0. { -1 } else { 1 });
    let crosses = |k: usize, g: i32| {
        if v[k] == 0. { f32::INFINITY }
        else { ((g + i32::from(step[k] > 0)) as f32 * GRAIN - a[k]) / v[k] }
    };
    for j in 0..3 {
        let at = (a[j] + v[j] * first) / GRAIN;
        g[j] = (if v[j] < 0. { at.ceil() as i32 - 1 } else { at.floor() as i32 }).clamp(lo[j], hi[j] - 1);
        next[j] = crosses(j, g[j]);
    }
    // Cross exactly the grains in this line. Entire uncut boxes take no grain walk.
    loop {
        let after = next[0].smaller(next[1]).smaller(next[2]);
        if after > first && holds(g) { return Some((first, g)); }
        if after >= last { return None; }
        for j in 0..3 { if next[j] == after {
            g[j] += step[j];
            if !(lo[j]..hi[j]).contains(&g[j]) { return None; }
            next[j] = crosses(j, g[j]);
        } }
        first = first.larger(after);
    }
}

/// Where a line first comes to standing material within a kept wall tile.
pub(crate) fn stops_in(f: &Floor, w: &Wall, a: [f32; 3], v: [f32; 3], span: (f32, f32)) -> Option<(f32, usize, usize)> {
    let (x, y) = (w.x * TILE, w.y * TILE);
    let cuts = f.walls.removed_at(w.x, w.y);
    f.walls.left(w).filter_map(|b| {
        let (n, k) = f.walls.whose(b)?;
        let ([x0, y0, z0], [x1, y1, z1]) = (b.from.map(i32::from), b.to.map(i32::from));
        let lo = [x0.larger(x), y0.larger(y), z0];
        let hi = [x1.smaller(x + TILE), y1.smaller(y + TILE), z1];
        let world = |p: [i32; 3]| p.map(|x| x as f32 * GRAIN);
        let (first, last) = box_span(a, v, (world(lo), world(hi)), span)?;
        if cuts.is_empty() { return Some((first, n, k)); }
        grain_ray(a, v, lo, hi, (first, last), |g| cuts.binary_search(&g).is_err()).map(|(d, _)| (d, n, k))
    }).min_by(|a, b| a.0.against(&b.0))
}

/// Where a line first comes to standing material in the kept walls it crosses.
pub fn stops(f: &Floor, x: f32, y: f32, h: f32, rise: f32, angle: f32, far: f32) -> Option<(f32, usize, usize)> {
    let (dy, dx) = angle.sine_cosine();
    let (a, v) = ([x, y, h], [dx, dy, rise]);
    let (end_x, end_y) = (x + dx * far, y + dy * far);
    let (lo_x, hi_x) = (x.smaller(end_x).floor() as i32, x.larger(end_x).floor() as i32);
    let (lo_y, hi_y) = (y.smaller(end_y).floor() as i32, y.larger(end_y).floor() as i32);
    f.walls.of.iter().filter(|w| (lo_x..=hi_x).contains(&w.x) && (lo_y..=hi_y).contains(&w.y))
        .filter_map(|w| stops_in(f, w, a, v, (0., far))).min_by(|a, b| a.0.against(&b.0))
}

/// The wall with a hole in it that a blade meets within `reach`. One reaches for what is left about the hole, not through it.
pub(crate) fn ahead(f: &Floor, x: f32, y: f32, angle: f32, reach: f32) -> Option<Meets> {
    if f.walls.of.is_empty() { return None; }
    let (dx, dy) = (angle.cosine(), angle.sine());
    let mut was = (x.floor() as i32, y.floor() as i32);
    for s in 1..=(reach.larger(0.) / 0.03) as usize {
        let far = s as f32 * 0.03;
        let (px, py) = (x + dx * far, y + dy * far);
        let at = (px.floor() as i32, py.floor() as i32);
        if at == was { continue; }
        let d = (was.0 - at.0, was.1 - at.1);
        was = at;
        if at.0 < 0 || at.1 < 0 || at.0 >= f.w || at.1 >= f.h { return None; }
        let i = (at.1 * f.w + at.0) as usize;
        if f.flags[i] & OPAQUE != 0 { return None; }
        if f.tiles[i].open() || f.walls.at(at.0, at.1).is_none() { continue; }
        // Over a corner it goes in by the side it is nearer to.
        let d = if d.0 != 0 && (d.1 == 0 || dx.abs() > dy.abs()) { (d.0, 0) } else { (0, d.1) };
        let side = SIDES.iter().position(|s| *s == d)?;
        return Some(Meets { x: at.0, y: at.1, side: side as u8, along: if d.0 != 0 { py - at.1 as f32 } else { px - at.0 as f32 }, far });
    }
    None
}

impl Floor {
    /// The walls are laid anew for the rooms as they are now. Only before anybody has touched one.
    pub(crate) fn walls_follow(&mut self) {
        debug_assert!(self.walls.of.is_empty());
        if !self.walls.plots.is_empty() { (self.walls.plots, self.walls.laid) = (bond::plots(self), Default::default()); }
    }
}

/// A wall has other stones beside it, rock where no room was laid, and ground under its foot.
fn has_tie(f: &Floor, m: &bond::Meet) -> bool {
    if m.to.is_some() || m.side as usize == DOWN { return true; }
    if m.side as usize == UP { return false; }
    let (k, on) = axis(m.side as usize);
    let mut at = [m.from[0], m.from[1]];
    if !on { at[k] -= 1; }
    let (x, y) = (at[0].div_euclid(TILE), at[1].div_euclid(TILE));
    f.walls.plots.get((y * f.w + x) as usize).is_none_or(|p| p.is == Is::Rock)
}

/// A tile of wall where it was laid, with the contact left at each joint.
fn fresh(f: &Floor, yard: &mut Yard, x: i32, y: i32) -> Wall {
    let i = (y * f.w + x) as usize;
    let into: Vec<bond::Stone> = yard.reach(x, y).to_vec();
    let of = f.faced(i);
    let (lo, hi) = into.iter().filter(|s| !bond::is_cap(s.key)).fold((i32::MAX, i32::MIN), |a, s| (a.0.smaller(s.from[2]), a.1.larger(s.to[2])));
    let (lo, hi) = if lo < hi { (lo as f32 * GRAIN, hi as f32 * GRAIN) } else { (0., DOOR_H) };
    let own: Vec<bond::Stone> = into.iter().filter(|s| (s.x, s.y) == (x, y)).copied().collect();
    // How far open each of its joints is after all its years, or as its neighbour has it if that has been touched.
    let mut open = f.years(yard, &own).into_iter();
    let blocks = own.iter().map(|s| {
        let ties = open.next().into_iter().flatten().filter(|(m, _)| has_tie(f, m)).map(|(m, open)| Tie {
            side: m.side, to: m.to.map_or(FIRM, |o| ((o.0 - x) as i8, (o.1 - y) as i8, o.2)), area: f.walls.contact_area(m),
            open: (open * CUT as f32) as u16, done: false, dead: false, at: IS_NONE,
        }).collect();
        Block { key: s.key, from: s.from.map(|v| v as i16), to: s.to.map(|v| v as i16), of: f.stone_stuff(s), there: true, sound: 1., shove: (0., 0.), bends: 0, hang: 0., torn: 0., ties }
    }).collect();
    Wall { x, y, lo, hi, of, blocks, into: into.iter().map(|s| Into { x: s.x as i16, y: s.y as i16, key: s.key, from: s.from.map(|v| v as i16), to: s.to.map(|v| v as i16) }).collect(), bare: false, roofed: None, laden: 0, busy: true, asks: 0., moved: 0, worst: (0., 0, 0), told_at: 0 }
}


fn tough(b: &gem_matter::breaks::Bears) -> f32 { (b.pressed * b.pulled).sqrt() * TOUGH }
/// Blast pressure must tear a ductile lining. It does not have a cutting edge.
pub(crate) fn blast_stands(of: Stuff) -> f32 {
    if of.breaks() == gem_matter::breaks::Breaks::Rings { tough(of.bears()) } else { stands(of) }
}
/// What a block of that takes before it comes out, held on every side.
pub(crate) fn stands(of: Stuff) -> f32 { tough(of.bears()).smaller(of.row().edge * CUTS).larger(0.1) }

impl World {
    /// The blocks of a tile of wall, laid if this is the first that anything has bitten out of it; and those of its neighbours that
    /// reach into it.
    pub(crate) fn wall_laid(&mut self, x: i32, y: i32) -> usize {
        if self.floor.walls.nth(x, y).is_none() {
            // All at once, for they lie in each other and are laid out together.
            let had = std::mem::take(&mut self.floor.walls.laid);
            let mut yard = Yard::with(&self.floor, had);
            let mut tiles: Vec<(i32, i32)> = yard.reach(x, y).iter().map(|s| (s.x, s.y)).collect();
            tiles.insert(0, (x, y));
            let laid: Vec<Wall> = (0..tiles.len()).filter(|k| !tiles[..*k].contains(&tiles[*k])).map(|k| tiles[k]).filter(|t| self.floor.walls.nth(t.0, t.1).is_none()).map(|t| fresh(&self.floor, &mut yard, t.0, t.1)).collect();
            self.floor.walls.laid = yard.laid;
            for w in laid { self.wall_keeps(w); }
        }
        let n = self.wall_kept(x, y);
        for (a, b) in self.floor.walls.of[n].into.iter().map(|b| (b.x as i32, b.y as i32)).collect::<Vec<_>>() { self.wall_kept(a, b); }
        n
    }
    fn wall_kept(&mut self, x: i32, y: i32) -> usize {
        if let Some(k) = self.floor.walls.nth(x, y) { return k; }
        let had = std::mem::take(&mut self.floor.walls.laid);
        let mut yard = Yard::with(&self.floor, had);
        let w = fresh(&self.floor, &mut yard, x, y);
        self.floor.walls.laid = yard.laid;
        self.wall_keeps(w)
    }
    fn wall_keeps(&mut self, w: Wall) -> usize { self.floor.walls.keeps(w, self.floor.w, self.floor.tiles.len()) }
    /// The blocks that reach into a tile and are there: whose, which one, and where it lies.
    fn wall_into(&self, n: usize) -> Vec<(usize, usize, Into)> {
        let walls = &self.floor.walls;
        walls.of[n].into.iter().filter_map(|b| walls.whose(b).map(|(m, k)| (m, k, *b))).filter(|(m, k, _)| walls.of[*m].blocks[*k].there).collect()
    }
    /// The standing stone at this grain, if none of its material has gone from there.
    fn grain_block(walls: &Walls, parts: &[(usize, usize, Into)], g: [i32; 3]) -> Option<(Stuff, usize, usize)> {
        if walls.grain_out(g) { return None; }
        let &(n, k, _) = parts.iter().find(|(_, _, b)| (0..3).all(|i| (b.from[i] as i32..b.to[i] as i32).contains(&g[i])))?;
        Some((walls.of[n].blocks[k].of, n, k))
    }
    /// The first standing grain along a row from the exposed face.
    fn face_grain(&self, parts: &[(usize, usize, Into)], mut g: [i32; 3], k: usize, inward: i32) -> Option<([i32; 3], Stuff, usize, usize)> {
        for _ in 0..TILE {
            if let Some((of, n, i)) = Self::grain_block(&self.floor.walls, parts, g) { return Some((g, of, n, i)); }
            g[k] += inward;
        }
        None
    }
    fn grain_of(walls: &Walls, parts: &[(usize, usize, Into)], g: [i32; 3]) -> Option<(Stuff, usize, usize)> {
        Self::grain_block(walls, parts, g).filter(|(of, ..)| crate::crumbs::settles_as(*of).is_some())
    }
    fn wall_keeps_cuts(&mut self, x: i32, y: i32, removed: Vec<[i32; 3]>) {
        if removed.is_empty() { return; }
        let walls = &mut self.floor.walls;
        let cuts = walls.removed.entry((y * walls.wide + x) as u32).or_default();
        cuts.extend(removed);
        cuts.sort_unstable();
        walls.stir(x, y);
        self.flow_wake_wall(x, y);
    }
    fn wall_loses_grains(&mut self, per_stone: std::collections::BTreeMap<(usize, usize), (u32, u8)>) {
        if per_stone.is_empty() { return; }
        self.floor.walls.rev += 1;
        for ((n, k), (lost, faces)) in per_stone {
            let walls = &mut self.floor.walls;
            let b = &mut walls.of[n].blocks[k];
            let was = b.worn();
            b.sound = (b.sound - lost as f32 / b.volume()).larger(0.);
            let (worn, out) = (b.worn() != was, b.sound <= 0.);
            walls.wears += worn as u32;
            walls.loose |= out;
            walls.moves(n);
            if faces != 0 { self.wall_cut_ties(n, k, faces); }
        }
    }
    fn wall_cut_space(&mut self, n: usize) {
        let w = &self.floor.walls.of[n];
        let i = (w.y * self.floor.w + w.x) as usize;
        self.beams_unseated(i);
        let w = &self.floor.walls.of[n];
        if self.floor.tiles[i].open() { return self.wall_opens(n, false); }
        let (x, y) = (w.x, w.y);
        let planned = self.floor.walls.may.get(i).copied().flatten();
        let ground = planned.or_else(|| {
            let f = &self.floor;
            if !self.breaks() || x < 1 || y < 1 || x >= f.w - 1 || y >= f.h - 1
                || f.tiles[i] != Tile::Wall || f.door_at[i] >= 0
                || f.walls.plots[i].is != Is::Wall
                || self.secrets.hollows.iter().any(|h| !h.open && h.beside(x, y)) { return None; }
            f.beside(i).filter(|&j| f.tiles[j].open() && f.flags[j] & SOLID == 0)
                .map(|j| f.ground[j]).min_by(|a, b| (a - w.lo).abs().against(&(b - w.lo).abs()))
        });
        if let Some(g) = ground.filter(|&g| !self.floor.walls.foot_blocked(w, g)) {
            if planned.is_none() { self.floor.walls.may.allow(i, g); }
            self.wall_opens(n, false);
        }
    }
    /// Old tears in laid walls start as missing masonry, with the loose grains before them.
    pub(crate) fn torn_masonry(&mut self) -> (Vec<crate::form::Torn>, Vec<crate::made::Lie>) {
        use crate::tuning::form::{TORN, TORN_DEEP, TORN_LESS};
        let (mut sites, mut spoil) = (Vec::new(), Vec::new());
        if self.floor.is_land() || self.floor.plan.tiles.is_empty() { return (sites, spoil); }
        let hung = self.floor.hung();
        let mut cuts = Vec::new();
        for tear in crate::form::torn(&self.floor) {
            let f = &self.floor;
            let (dx, dy) = SIDES[tear.side];
            let (x, y) = (tear.x - dx, tear.y - dy);
            if !f.inside(x, y) || hung.contains(&(x, y)) || !self.wall_gives(x, y) { continue; }
            let room = (tear.y * f.w + tear.x) as usize;
            let tile = (y * f.w + x) as usize;
            if f.tiles[tile] != Tile::Wall || !f.tiles[room].open()
                || f.door_at[room] >= 0 || f.door_at[tile] >= 0
                || f.lining_at(room).is_some() || f.lining_at(tile).is_some()
                || f.walls.plots.get(tile).is_none_or(|p| p.is != Is::Wall) { continue; }
            let (axis, on) = axis(tear.side);
            let less = if tear.middle { 0. } else { TORN_LESS };
            let low = ((f.ground[room] + TORN[0] + less * 0.5) / GRAIN).ceil() as i32;
            let high = ((f.ground[room] + TORN[1] - less).smaller(f.ceil[room] - 0.2) / GRAIN).floor() as i32;
            // Only a wall against solid ground has a bed behind its facing.
            let backed = SIDES.iter().filter(|(a, b)| f.inside(x + a, y + b)
                && f.tiles[((y + b) * f.w + x + a) as usize].open()).count() == 1
                && f.inside(x - dx, y - dy) && f.walls.plots[((y - dy) * f.w + x - dx) as usize].is == Is::Rock;
            let shallow = (TORN_DEEP / GRAIN).round() as i32;
            if high - low <= shallow { continue; }
            let depth = if backed && high - low > DEEP && self.floor.walls.against(x, y).is_empty() {
                self.floor.walls.plots[tile].backs(tear.side);
                DEEP
            } else { shallow };
            cuts.push((tear, (x, y), (axis, on), (low, high), depth));
        }
        // All banks must be known before any piece beside them gets its contacts.
        if cuts.iter().any(|c| c.4 == DEEP) { self.floor.walls.laid.clear(); }
        for (tear, (x, y), (axis, on), (low, high), depth) in cuts {
            let (dx, dy) = SIDES[tear.side];
            let along = 1 - axis;
            let corner = [x * TILE, y * TILE];
            let n = self.wall_laid(x, y);
            let parts = self.wall_into(n);
            let mut gone = Vec::new();
            let mut loose = [0; Stuff::ALL.len()];
            let mut per_stone = std::collections::BTreeMap::<_, (u32, u8)>::new();
            for u in 0..TILE {
                let offset = bond::dice(self.seed ^ x as u32, y * TILE + u, 3) - 1;
                for d in 0..depth {
                    // The sides of the recess open wider at the mouth, with the old sill beneath them.
                    for z in low + d / 2 + offset..high - d / 2 + offset {
                        let mut g = [corner[0], corner[1], z];
                        g[axis] += if on { TILE - 1 - d } else { d };
                        g[along] += u;
                        let Some((of, wall, block)) = Self::grain_of(&self.floor.walls, &parts, g) else { continue };
                        if of == Stuff::Gem { continue; }
                        let (lost, faces) = per_stone.entry((wall, block)).or_default();
                        *lost += 1;
                        *faces |= self.floor.walls.of[wall].blocks[block].cut_faces(g);
                        gone.push(g);
                        loose[of as usize] += 1;
                    }
                }
            }
            if gone.is_empty() { continue; }
            self.wall_keeps_cuts(x, y, gone);
            self.wall_loses_grains(per_stone);
            sites.push(tear);
            let (a, b) = (tear.x as f32 + 0.5 - dx as f32 * 0.3, tear.y as f32 + 0.5 - dy as f32 * 0.3);
            for (of, count) in Stuff::ALL.into_iter().zip(loose).filter(|(_, n)| *n > 0) {
                if let Some(stuff) = crate::crumbs::settles_as(of) {
                    spoil.push(crate::made::Lie { stuff, x: a, y: b, much: count as f32 * crate::crumbs::BIT, from: None });
                }
            }
        }
        (sites, spoil)
    }
    /// A stone that an old tear took every grain of went long ago. Nothing of it is left to come down when the floor wakes.
    pub(crate) fn spent_masonry(&mut self) {
        let spent: Vec<(usize, usize)> = self.floor.walls.of.iter().enumerate().flat_map(|(n, w)| w.stand().filter(|b| b.1.sound <= 0.).map(move |(k, _)| (n, k))).collect();
        for &(n, k) in &spent { self.wall_out(n, k); }
        for (n, k) in spent { self.wall_after(n, k); }
    }
    /// Remove the grains reached by the hit, starting at the first one still along that line.
    pub(crate) fn wall_grains(&mut self, x: i32, y: i32, chip: crate::building::Chip) -> [u32; Stuff::ALL.len()] {
        let side = SIDES[chip.side as usize];
        let foothill = self.floor.foothill_face(x, y);
        if let Some((out, lo, hi)) = foothill {
            if side != out { return [0; Stuff::ALL.len()]; }
            let tile = (y * self.floor.w + x) as usize;
            if let Some(plot) = self.floor.walls.plots.get_mut(tile) {
                if plot.is == Is::Rock {
                    *plot = Plot { is: Is::Wall, way: ROCK + (x + y).rem_euclid(2) as u8,
                        lo: (lo / GRAIN).floor() as i16, hi: (hi / GRAIN).ceil() as i16 };
                    self.floor.walls.found = false;
                    self.floor.walls.laid.clear();
                }
            }
        }
        let n = self.wall_laid(x, y);
        let (k, on) = axis(chip.side as usize);
        let (along, tile) = (1 - k, [x, y]);
        let edge = tile[k] * TILE + if on { TILE - 1 } else { 0 };
        let offset = (chip.along * TILE as f32).floor().clamp(0., (TILE - 1) as f32) as i32;
        let mut at = [x * TILE, y * TILE, (chip.h / GRAIN).floor() as i32];
        at[along] += offset;
        let parts = self.wall_into(n);
        let depth = |d| if on { edge - d } else { edge + d };
        let mut out = [0; Stuff::ALL.len()];
        // Recoverable chips must fit before their standing grains are removed.
        let gems = self.splinter_room() as u32;
        // A surface dent leaves a continuous band of native rock behind it.
        let depth_limit = if foothill.is_some() { TILE / 3 } else { TILE };
        let Some((face, facing)) = (0..depth_limit).find_map(|d| {
            at[k] = depth(d);
            Self::grain_block(&self.floor.walls, &parts, at).map(|(of, ..)| (d, of))
        }) else { return out };
        if crate::crumbs::settles_as(facing).is_none() { return out; }
        at[k] = depth(face);
        let radius = (chip.r / GRAIN).ceil() as i32;
        let mut cut_tiles = Vec::new();
        let mut per_stone = std::collections::BTreeMap::<_, (u32, u8)>::new();
        let (start, end) = (at[along] - radius, at[along] + radius);
        for t in start.div_euclid(TILE)..=end.div_euclid(TILE) {
            let mut here = tile;
            here[along] = t;
            let [x, y] = here;
            let nearby;
            let parts = if here == tile { &parts } else {
                let f = &self.floor;
                let (a, b) = (x + side.0, y + side.1);
                if foothill.is_some() || f.foothill_face(x, y).is_some()
                    || !self.grain_wall(x, y) || !f.inside(a, b) || !f.tiles[(b * f.w + a) as usize].open() { continue; }
                let n = self.wall_laid(x, y);
                nearby = self.wall_into(n);
                &nearby
            };
            let walls = &self.floor.walls;
            let marked = self.building.marked.iter().find(|m| (m.x, m.y) == (x, y));
            let mut removed = vec![];
            for z in at[2] - radius..=at[2] + radius {
                for a in start.larger(t * TILE)..=end.smaller((t + 1) * TILE - 1) {
                    for d in face..=(face + radius).smaller(depth_limit - 1) {
                        let mut g = at;
                        (g[k], g[along], g[2]) = (depth(d), a, z);
                        let square = (d - face).pow(2) + (a - at[along]).pow(2) + (z - at[2]).pow(2);
                        if square as f32 * GRAIN * GRAIN <= chip.r * chip.r && let Some((of, n, k)) = Self::grain_of(walls, parts, g) {
                            if of == Stuff::Gem && out[of as usize] >= gems { continue; }
                            // A saved surface mark already released spoil from this part of the wall.
                            if !marked.is_some_and(|m| {
                                let [x, y, z] = g.map(|i| (i as f32 + 0.5) * GRAIN);
                                m.bitten((x, y, z))
                            }) { out[of as usize] += 1; }
                            if foothill.is_none() {
                                let (lost, faces) = per_stone.entry((n, k)).or_default();
                                *lost += 1;
                                *faces |= walls.of[n].blocks[k].cut_faces(g);
                            }
                            removed.push(g);
                        }
                    }
                }
            }
            if !removed.is_empty() { cut_tiles.push((x, y)); }
            self.wall_keeps_cuts(x, y, removed);
        }
        if foothill.is_some() && !cut_tiles.is_empty() { self.floor.walls.rev += 1; }
        self.wall_loses_grains(per_stone);
        for (x, y) in cut_tiles { if let Some(n) = self.floor.walls.nth(x, y) { self.wall_cut_space(n); } }
        out
    }
    /// Refresh the contacts on the sides a cut has actually reached, including the other stone at each contact.
    fn wall_cut_ties(&mut self, n: usize, k: usize, faces: u8) {
        let w = &self.floor.walls.of[n];
        let (x, y) = (w.x, w.y);
        let b = &w.blocks[k];
        let s = bond::Stone { x, y, key: b.key, from: b.from.map(i32::from), to: b.to.map(i32::from), own: 0 };
        let had = std::mem::take(&mut self.floor.walls.laid);
        let mut yard = Yard::with(&self.floor, had);
        let meets = yard.meets(&s);
        self.floor.walls.laid = yard.laid;
        let changes: Vec<_> = meets.into_iter().filter(|m| has_tie(&self.floor, m)).enumerate().filter_map(|(i, m)| {
            if faces & (1 << m.side) == 0 { return None; }
            let t = self.floor.walls.of[n].blocks[k].ties.get(i)?;
            let to = m.to.map_or(FIRM, |to| ((to.0 - x) as i8, (to.1 - y) as i8, to.2));
            if (t.side, t.to) != (m.side, to) { return None; }
            let area = self.floor.walls.contact_area(m);
            (t.area != area).then_some((i, m.to, area))
        }).collect();
        if changes.is_empty() { return; }
        for (i, to, area) in changes {
            if let Some((x, y, _)) = to { self.wall_kept(x, y); self.floor.walls.stir(x, y); }
            self.wall_tie(n, k, i, |t| t.area = area);
            self.floor.walls.loose |= area == 0;
        }
        self.floor.walls.stir(x, y);
    }
    /// Old saves knew which grains were gone. Their joints catch up with those cuts when the floor wakes.
    pub(crate) fn wall_cuts_again(&mut self) {
        let w = &self.floor.walls;
        let mut faces = std::collections::BTreeMap::<_, u8>::new();
        for (&tile, grains) in w.removed.range(..PAVING_FLOOR) {
            let Some(n) = w.kept(tile as usize) else { continue };
            let parts = self.wall_into(n);
            for &g in grains {
                if let Some(&(m, k, _)) = parts.iter().find(|(_, _, b)| (0..3).all(|i| (b.from[i] as i32..b.to[i] as i32).contains(&g[i]))) {
                    *faces.entry((m, k)).or_default() |= w.of[m].blocks[k].cut_faces(g);
                }
            }
        }
        for ((n, k), f) in faces { if f != 0 { self.wall_cut_ties(n, k, f); } }
    }
    /// A block is no longer in its wall. Every tile it reached into has a hole now.
    fn wall_out(&mut self, n: usize, k: usize) {
        let b = &mut self.floor.walls.of[n].blocks[k];
        (b.there, b.hang) = (false, 0.);
        b.ties = Box::default();
        let tiles: Vec<(i32, i32)> = b.tiles().collect();
        self.floor.walls.slips(n, k);
        self.floor.walls.moves(n);
        for (x, y) in &tiles { self.wall_laid(*x, *y); }
        for (x, y) in &tiles { self.floor.walls.stir(*x, *y); self.flow_wake_wall(*x, *y); }
        self.floor.walls.rev += 1;
        self.building.rev += 1;
    }
    /// A tile of wall is whole again, or something else altogether.
    pub(crate) fn wall_forget(&mut self, x: i32, y: i32) {
        let walls = &mut self.floor.walls;
        walls.removed.remove(&((y * walls.wide + x) as u32));
        walls.of.retain(|w| (w.x, w.y) != (x, y));
        walls.found = false;
        walls.nth.fill(0);
        for (n, w) in walls.of.iter().enumerate() { walls.nth[(w.y * walls.wide + w.x) as usize] = n as u16 + 1; }
        walls.rev += 1;
        walls.stir(x, y);
    }
    /// Rock that a wall has opened onto has a face from now on, as high as the way to it, and is of stones as well. Those of one tile lie in none
    /// of the next, so that whatever was laid or kept before stays as it was.
    fn rock_bared(&mut self, x: i32, y: i32, ground: f32) {
        let grains = |h: f32| (h * TILE as f32).round() as i16;
        for (x, y) in SIDES.map(|s| (x + s.0, y + s.1)) {
            let i = (y * self.floor.w + x) as usize;
            if self.floor.tiles[i] != Tile::Wall || !self.floor.walls.plots.get(i).is_some_and(|p| p.is == Is::Rock) { continue; }
            self.floor.walls.plots[i] = Plot { is: Is::Wall, way: ROCK + (x + y).rem_euclid(2) as u8, lo: grains(ground), hi: grains(ground + DOOR_H) };
            // What was joined to rock there is joined to one stone or another of it.
            self.floor.walls.found = false;
            self.floor.walls.laid.clear();
            for n in self.floor.walls.against(x, y) {
                let had = std::mem::take(&mut self.floor.walls.laid);
                let mut yard = Yard::with(&self.floor, had);
                let now = fresh(&self.floor, &mut yard, self.floor.walls.of[n].x, self.floor.walls.of[n].y);
                self.floor.walls.laid = yard.laid;
                for b in self.floor.walls.of[n].blocks.iter_mut().filter(|b| b.there) {
                    let Some(new) = now.block(b.key) else { continue };
                    b.ties = new.ties.iter().map(|t| b.ties.iter().find(|o| (o.side, o.to) == (t.side, t.to)).map_or(*t, |o| Tie { area: t.area, ..*o })).collect();
                }
            }
        }
    }
    /// Whether anything can be got out of it. What hides something behind it does not, and sounds hollow.
    pub fn wall_gives(&self, x: i32, y: i32) -> bool {
        let i = (y * self.floor.w + x) as usize;
        self.floor.walls.may.get(i).is_some_and(|g| g.is_some()) && !self.floor.tiles[i].open()
            && !self.secrets.hollows.iter().any(|h| !h.open && h.beside(x, y))
    }

    /// Something strikes the face of a tile that looks out to `side`, `along` it and `h` high in the world. The first block it
    /// comes to there feels it; where there is none left, the nearest there is.
    pub(crate) fn wall_struck(&mut self, x: i32, y: i32, side: usize, along: f32, h: f32, force: f32) {
        let n = self.wall_laid(x, y);
        self.floor.walls.hand = (x as f32 + 0.5, y as f32 + 0.5, self.time);
        let s = SIDES[side];
        let (k, on) = axis(side);
        let edge = [x, y][k] * TILE + if on { TILE } else { 0 };
        let (u, v) = ([y, x][k] * TILE + (along * TILE as f32) as i32, (h / GRAIN) as i32);
        let off = |a: i32, from: i32, to: i32| (from - a).larger(a - to + 1).max(0);
        // As high as it was aimed before anything else, then beside that, and what is behind it last.
        let mut near: Vec<(i32, usize, usize)> = self.wall_into(n).into_iter().filter(|(m, k, _)| self.floor.walls.of[*m].blocks[*k].sound > 0.).map(|(m, q, b)| {
            let (from, to) = (b.from.map(|v| v as i32), b.to.map(|v| v as i32));
            let behind = if on { edge - to[k] } else { from[k] - edge }.max(0);
            (3 * off(v, from[2], to[2]) + 2 * off(u, from[1 - k], to[1 - k]) + behind, m, q)
        }).collect();
        near.sort();
        // What one does not take up goes on into the next, until as much wall has felt it as a blow reaches: two large stones or
        // five small ones, a hole of one width is the same work.
        let (mut left, mut felt) = (force, 0.);
        for (_, n, k) in near {
            let b = &self.floor.walls.of[n].blocks[k];
            let (edge, size, sheets) = (b.of.row().edge * CUTS, b.size(), gem_matter::bank::sheets(b.of));
            // Along a sheet a crack runs on by itself, and what is beside it has as much of the blow.
            left -= self.wall_harm(n, k, left, edge, (s.0 as f32, s.1 as f32)) / if sheets { SHEETS } else { 1. };
            felt += size;
            if left <= 0. || felt >= OUT_OF * if sheets { SHEETS } else { 1. } { break; }
        }
    }
    /// A block takes harm, and is on its way `to` when it has had enough: it breaks, or is cut through if that takes less, which is
    /// `edge`. The smaller it is and the less holds it, the less that is. Says what it
    /// had left to give.
    pub(crate) fn wall_harm(&mut self, n: usize, k: usize, force: f32, edge: f32, to: (f32, f32)) -> f32 {
        let (walls, w) = (&self.floor.walls, &self.floor.walls.of[n]);
        let b = &w.blocks[k];
        // More tiles may be kept with every blow of a blast: only this one looks.
        let joined: f32 = b.ties.iter().filter(|t| !matches!(walls.stood(t, walls.across(w.x, w.y, t.to)), Next::Nothing)).map(|t| t.bears()).sum();
        let d = [0, 1, 2].map(|k| (b.to[k] - b.from[k]) as f32);
        let all = 2. * (d[0] * d[1] + d[1] * d[2] + d[2] * d[0]);
        let w = &mut self.floor.walls.of[n];
        w.busy = true;
        let b = &mut w.blocks[k];
        let row = b.of.bears();
        let stands = tough(row).smaller(edge) * (ALONE + (1. - ALONE) * joined / all) * b.takes();
        let (had, was) = (b.sound * stands, b.worn());
        b.sound = (b.sound - force / stands).larger(0.);
        if b.sound <= 0. { b.shove = to; }
        let (worn, out) = (b.worn() != was, b.sound <= 0.);
        self.floor.walls.moves(n);
        self.floor.walls.wears += worn as u32;
        self.floor.walls.loose |= out;
        had
    }
    /// A blast at (x, y) goes into the blocks of a tile, the nearest first, and through them as far as it lasts.
    pub(crate) fn wall_blown(&mut self, bx: i32, by: i32, x: f32, y: f32, radius: f32, struck: &mut gem_matter::same::Seen<(usize, usize)>) {
        let n = self.wall_laid(bx, by);
        let low = self.floor.ground_at(x, y) + 0.3;
        // A surface course can straddle the hit tile. Each such block feels the blast once.
        let blocks: Vec<_> = if self.floor.is_land() { self.wall_into(n).into_iter().map(|(m, k, _)| (m, k)).collect() } else { self.floor.walls.of[n].stand().map(|(k, _)| (n, k)).collect() };
        let distance = |&(m, k): &(usize, usize)| { let [a, b, h] = self.floor.walls.of[m].blocks[k].mid(); (a - x).hypotenuse(b - y).hypotenuse(h - low) };
        let mut near: Vec<_> = blocks.into_iter().map(|p| (distance(&p), p)).collect();
        near.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        let d = (bx as f32 + 0.5 - x, by as f32 + 0.5 - y);
        let long = d.0.hypotenuse(d.1).larger(0.1);
        for (far, (n, k)) in near {
            let left = BLAST * (1. - far / radius).larger(0.).raised(2);
            // The larger one is the more of it goes into it.
            let left = left * self.floor.walls.of[n].blocks[k].takes();
            if left > 0. && struck.insert((n, k)) { self.wall_harm(n, k, left, f32::MAX, (d.0 / long * 3., d.1 / long * 3.)); }
        }
    }
    /// A wall that was cracked through, or thin, has had enough: as high as somebody is, all of it goes at once, `on` and away.
    /// Its tile is open by now.
    pub(crate) fn wall_bursts(&mut self, x: i32, y: i32, on: (i32, i32), at: V, force: f32) {
        let n = self.wall_laid(x, y);
        let i = (y * self.floor.w + x) as usize;
        let ground = self.floor.ground[i];
        let all: Vec<(usize, usize, Into)> = self.wall_into(n).into_iter().filter(|b| b.2.deep(x, y) > TOOTH && in_the_way(b.2.span(), ground)).collect();
        let (mut stood, mut spoil) = ([0; Stuff::ALL.len()], [0; Stuff::ALL.len()]);
        let mut seats = std::collections::BTreeSet::new();
        for (n, k, b) in &all {
            let block = &mut self.floor.walls.of[*n].blocks[*k];
            let into = crate::crumbs::settles_as(block.of).filter(|_| block.crushes(at, force));
            (block.sound, block.shove) = (0., (on.0 as f32 * 2.5, on.1 as f32 * 2.5));
            let count = block.volume() as usize;
            stood[block.of as usize] += count as u32;
            self.floor.walls.moves(*n);
            // The chips already struck out are on the ground.
            if let Some(of) = into {
                seats.extend(self.floor.walls.of[*n].blocks[*k].tiles());
                let missing = self.floor.walls.cuts_in((b.from.map(i32::from), b.to.map(i32::from))).len();
                spoil[of as usize] += count.saturating_sub(missing);
                self.wall_out(*n, *k);
            }
        }
        self.floor.walls.of[n].busy = true;
        self.floor.walls.loose = true;
        for (x, y) in seats { self.beams_unseated((y * self.floor.w + x) as usize); }
        self.wall_roofs(n);
        // What goes up as dust comes out of what was crushed, as far as there is any, and else off the faces that went over each other.
        for (of, count) in Stuff::ALL.into_iter().zip(stood).filter(|(_, count)| *count > 0) {
            let up = self.wall_dusts(of, count, (x as f32 + 0.5, y as f32 + 0.5, at.2 - ground), (on.1 as f32).arctangent2(on.0 as f32), crate::tuning::building::DUST_FALLS) as usize;
            if let Some(into) = crate::crumbs::settles_as(of) { spoil[into as usize] = spoil[into as usize].saturating_sub(up); }
        }
        for (of, count) in Stuff::ALL.into_iter().zip(spoil).filter(|(_, count)| *count > 0) {
            self.pour(of, x as f32 + 0.5, y as f32 + 0.5, count as f32 * crate::crumbs::BIT);
        }
    }

    /// What went down through a joint when it was laid: all that was over it, and its share of the roof.
    fn wall_bore(&self, n: usize, b: &Block, t: &Tie) -> f32 {
        let (f, w) = (&self.floor, &self.floor.walls.of[n]);
        let hi = |x: i32, y: i32| f.walls.plots.get((y * f.w + x) as usize).map_or(0, |p| p.hi) as f32;
        let over = hi(w.x, w.y).larger(if t.to == FIRM { 0. } else { hi(w.x + t.to.0 as i32, w.y + t.to.1 as i32) });
        let depth = (over - (if t.side as usize == UP { b.to[2] } else { b.from[2] }) as f32).larger(0.);
        // Uncut rock is backed by the bed, which carries the roof. Only the exposed half-tile
        // can bear down on a joint before the load spreads into the rock behind it.
        // The inside of a corner can touch a cave only diagonally. It has no exposed face
        // to sample a bed from, yet it is braced by rock like the two adjoining faces.
        let buried = || {
            let at = w.y * f.w + w.x;
            let by = [1, -1, f.w, -f.w].map(|d| f.walls.plots.get((at + d) as usize).map(|p| p.is));
            by.contains(&Some(Is::Rock)) && by.iter().all(|p| matches!(p, Some(Is::Rock | Is::Wall)))
        };
        if !matches!(w.of, Stuff::Wood | Stuff::Stone | Stuff::Brick) || buried() {
            return depth.smaller(DEEP as f32) * w.of.weighs() * t.area as f32;
        }
        let roof = if f.is_land() && !f.beside((w.y * f.w + w.x) as usize).any(|i| f.tiles[i].open() && f.ceil[i] < crate::land::SKY) { 0. } else { ROOF / FACE };
        (depth * w.of.weighs() + roof) * t.area as f32
    }
    /// What goes down through a joint of a block to what is under it, or out through one at its side, over what it bears.
    fn wall_asked(&self, n: usize, k: usize, t: &Tie) -> f32 {
        let next = self.floor.walls.next(t);
        let other = match next { Next::Block(m, j) => self.floor.walls.of[m].blocks[j].bends, Next::Firm => 0, Next::Nothing => return 0. };
        // A joint carries through the surrounding bed on each side. Its weakest side sets the limit,
        // and damage to an individual block still reduces how much of that joint can carry.
        let one = |w: &Wall, b: &Block, presses: f32, slides: f32| w.of.asked(0, 0, (b.sound * (1. - b.torn)).larger(0.05) * t.bears() * MORTAR, DEEP as f32, presses, 0., slides);
        let b = &self.floor.walls.of[n].blocks[k];
        let down = t.side as usize == DOWN;
        let goes = grains(b.bends - other) * stiff(t);
        let (presses, slides) = if down { (goes + self.wall_bore(n, b, t), 0.) } else { (0., goes.abs()) };
        let a = one(&self.floor.walls.of[n], b, presses, slides);
        if let Next::Block(m, j) = next { let w = &self.floor.walls.of[m]; a.larger(one(w, &w.blocks[j], presses, slides)) } else { a }
    }
    /// The most that is asked of any joint of each block of a wall that is kept; 0 for one that is out. Of what lies on it a block is told by
    /// the block over it, so that joint is not asked twice.
    pub(crate) fn wall_shares(&self, n: usize) -> Vec<f32> {
        let walls = &self.floor.walls;
        if !walls.found { return vec![]; }
        walls.of[n].blocks.iter().enumerate().map(|(k, b)| if b.there { b.ties.iter().filter(|t| t.side as usize != UP).map(|t| self.wall_asked(n, k, t)).fold(0., Alike::larger) } else { 0. }).collect()
    }
    /// Lets the weight find its way for so many rounds: every block gives a little towards where what lies on it and its
    /// neighbours would have it. Counted from how it was laid, so that what nobody touched is at rest. `rests`: what
    /// does not move any more is left alone from now on; nothing may be before somebody has asked whether it can bear that.
    fn wall_rounds(&mut self, rounds: usize, rests: bool) {
        self.floor.walls.finds();
        let blocks: Vec<(usize, usize)> = self.floor.walls.of.iter().enumerate().filter(|w| w.1.busy).flat_map(|(n, w)| w.stand().map(move |(k, _)| (n, k))).collect();
        // Which piece of the sum a block is. Those beside them that lie still come after them: nothing pulls at one, so it stays as it is.
        let first = &self.floor.walls.first;
        let mut at = vec![NONE; self.floor.walls.held.len()];
        for (i, (n, k)) in blocks.iter().enumerate() { at[first[*n] + k] = i as u32; }
        let mut all: Vec<Piece> = blocks.iter().map(|&(n, k)| Piece::new(0, self.floor.walls.of[n].blocks[k].bends)).collect();
        let mut near: Vec<(u32, i32)> = vec![];
        for (i, &(n, k)) in blocks.iter().enumerate() {
            let w = &self.floor.walls.of[n];
            let b = &w.blocks[k];
            let mut much = if !bond::is_cap(b.key) && b.span().1 >= w.hi - 0.01 { grains(w.laden) * b.lies_on() / FACE } else { 0. };
            let from = near.len() as u32;
            for t in &b.ties {
                let next = self.floor.walls.next(t);
                // What came down on it from there does not any more; and what it leant on there it leans on elsewhere.
                if let Next::Nothing = next { match t.side as usize { UP => much -= self.wall_bore(n, b, t), DOWN => much += self.wall_bore(n, b, t), _ => {} } continue; }
                // However small, it is there.
                let s = ((stiff(t) * JOINT as f32).round() as i32).max(1);
                match next {
                    Next::Block(m, j) => {
                        let o = &mut at[first[m] + j];
                        if *o == NONE { *o = all.len() as u32; all.push(Piece::new(0, self.floor.walls.of[m].blocks[j].bends)); }
                        near.push((*o, s));
                    }
                    _ => all[i].firm += s,
                }
            }
            (all[i].weighs, all[i].more) = (units(much), (from, near.len() as u32));
        }
        rounds_with(&mut all, &near, rounds, 0);
        let mut most = vec![0; self.floor.walls.of.len()];
        for (&(n, k), p) in blocks.iter().zip(&all) { if std::mem::replace(&mut self.floor.walls.of[n].blocks[k].bends, p.bends) != p.bends { self.floor.walls.moves(n); } most[n] = most[n].larger(p.went.saturating_abs()); }
        // What still moves moves what is beside it, and what does not is left alone until something else does.
        for (n, m) in most.into_iter().enumerate() {
            let w = &mut self.floor.walls.of[n];
            if m > STIRS { let (x, y) = (w.x, w.y); self.floor.walls.stir(x, y); } else if m < RESTS && rests { w.busy = false; }
        }
    }
    /// Where anything has changed: the weight goes on its way, what has too much to bear cracks, and what is loose comes down.
    pub(crate) fn walls_step(&mut self) {
        self.floor.walls.laid.clear();
        // A roof that shifts shifts what it lies on.
        if self.floor.walls.of.is_empty() || self.floor.walls.quiet() && self.building.frames.iter().all(|f| f.still) { return; }
        for (n, on) in self.frames_on_walls().into_iter().enumerate() {
            let w = &mut self.floor.walls.of[n];
            let Some(on) = on.filter(|_| !w.bare) else { continue };
            let laden = (on - *w.roofed.get_or_insert(on)) / 4;
            if (laden - w.laden).abs() > 20 * UNIT { (w.laden, w.busy) = (laden, true); }
        }
        if self.floor.walls.loose {
            // The lowest first, or what is over them would lie on them in the air.
            let mut out: Vec<(usize, usize)> = self.floor.walls.of.iter().enumerate().flat_map(|(n, w)| w.stand().filter(|b| b.1.sound <= 0.).map(move |(k, _)| (n, k))).collect();
            let mut adrift = self.floor.walls.adrift();
            adrift.retain(|a| !out.contains(a));
            let mut told = vec![];
            for (n, k) in &adrift {
                let b = &mut self.floor.walls.of[*n].blocks[*k];
                let new = b.hang == 0.;
                if new && !told.contains(n) { told.push(*n); }
                b.hang += DT;
                if b.hang >= HANGS { out.push((*n, *k)); }
                if new { self.floor.walls.moves(*n); }
            }
            for n in told {
                let w = &self.floor.walls.of[n];
                let low = adrift.iter().filter(|a| a.0 == n).map(|a| a.1).min().map_or(1., |k| w.blocks[k].span().0);
                self.wall_tells(n, low, 12, SAYS_AGAIN);
            }
            if !out.is_empty() {
                out.sort_by_key(|(n, k)| (self.floor.walls.of[*n].blocks[*k].from[2], *n, *k));
                for (n, k) in out.into_iter().take(OUTS) { self.wall_sheds(n, k); }
                self.wall_rounds(SETTLES, false);
                return;
            }
            // It hangs there a while yet, for whoever is under it. What stands elsewhere does not wait for that.
            self.floor.walls.loose = !adrift.is_empty();
        }
        let busy: Vec<bool> = self.floor.walls.of.iter().map(|w| w.busy).collect();
        self.wall_rounds(ROUNDS, true);
        let tried = self.sim.trial.is_some();
        let mut worst = (1., 0, 0, 0);
        for n in 0..self.floor.walls.of.len() {
            if !busy[n] && self.floor.walls.over == 0. { continue; }
            // What stands about it as it stood is not asked again. What stuffs are is only ever changed on the bench.
            if tried || !self.floor.walls.still_asks(n) {
                let mut most = (0., 0, 0);
                for (k, b) in self.floor.walls.of[n].stand().filter(|b| b.1.hang == 0.) { for (i, t) in b.ties.iter().enumerate().filter(|t| t.1.side as usize != UP) {
                    let a = self.wall_asked(n, k, t);
                    if a > most.0 { most = (a, k, i); }
                } }
                let at = if tried { 0 } else { self.floor.walls.clock };
                let w = &mut self.floor.walls.of[n];
                (w.worst, w.told_at) = (most, at);
            }
            let (asks, k, i) = self.floor.walls.of[n].worst;
            if asks > worst.0 { worst = (asks, n, k, i); }
            self.floor.walls.of[n].asks = asks;
        }
        if worst.0 <= 1. {
            // What has cracked once does not hold on as long again.
            self.floor.walls.over = (self.floor.walls.over - DT).larger(0.);
            return;
        }
        let was = self.floor.walls.over;
        self.floor.walls.over += DT;
        let (_, n, k, i) = worst;
        let ((x, y), [mx, my, _], h) = { let w = &self.floor.walls.of[n]; ((w.x as f32 + 0.5, w.y as f32 + 0.5), w.blocks[k].mid(), w.blocks[k].span().0) };
        // It says so before it comes down, as a roof does, and goes on saying it: the crack grows, and more runs out of it.
        if was == 0. { self.wall_tells(n, h, 4, SAYS); }
        else if (was / TELLS) as u32 != (self.floor.walls.over / TELLS) as u32 {
            self.rain(x, y, 0.5, h.larger(0.1), 3 + (was / TELLS) as usize);
            for (side, s) in SIDES.iter().enumerate() { if self.floor.tile(x + s.0 as f32, y + s.1 as f32).open() {
                let g = self.floor.ground_at(x + s.0 as f32, y + s.1 as f32);
                let along = if s.0 != 0 { my - y.floor() } else { mx - x.floor() }.clamp(0.1, 0.9);
                let out = self.building.mark(x as i32, y as i32, Chip { side: side as u8, along, h: h.larger(g + 0.1), r: GROWS });
                let at = if s.0 != 0 { (x + s.0 as f32 * 0.53, y.floor() + along) } else { (x.floor() + along, y + s.1 as f32 * 0.53) };
                let up = (h - g).larger(0.1);
                let of = self.wall_of(at.0, at.1, up, *s);
                self.wall_yields(of, out, (at.0, at.1, up), (s.1 as f32).arctangent2(s.0 as f32), 0.6);
            } }
        }
        if self.floor.walls.over < HOLDS_ON { return; }
        self.floor.walls.over -= CRACKS_EVERY;
        self.wall_joint(n, k, i, CUT);
        self.floor.walls.wears += 1;
        self.floor.walls.loose = true;
        { let (x, y) = (self.floor.walls.of[n].x, self.floor.walls.of[n].y); self.floor.walls.stir(x, y); }
        self.events.push(Event { kind: Ev::Chip, x, y, h, n: gem_matter::Figure::Block as usize as f32, cells: 40, mob: None });
        self.rain(x, y, 0.45, h.larger(0.1), 3);
    }

    /// A joint is so far open from now on, for both that meet there.
    fn wall_joint(&mut self, n: usize, k: usize, tie: usize, open: u16) { self.wall_tie(n, k, tie, |t| (t.open, t.done) = (open, true)); }
    /// The same is done to a joint in both that know of it.
    fn wall_tie(&mut self, n: usize, k: usize, tie: usize, does: impl Fn(&mut Tie)) {
        let w = &mut self.floor.walls.of[n];
        let (key, t) = (w.blocks[k].key, &mut w.blocks[k].ties[tie]);
        does(t);
        let (side, me, to) = (back(t.side as usize), (-t.to.0, -t.to.1, key), t.to);
        self.floor.walls.slips(n, k);
        self.floor.walls.moves(n);
        let w = &self.floor.walls.of[n];
        if to == FIRM { return; }
        let (x, y, key) = (w.x + to.0 as i32, w.y + to.1 as i32, to.2);
        let Some(m) = self.floor.walls.nth(x, y) else { return };
        if let Ok(j) = self.floor.walls.of[m].blocks.binary_search_by_key(&key, |b| b.key) { self.floor.walls.slips(m, j); self.floor.walls.moves(m); for t in &mut self.floor.walls.of[m].blocks[j].ties { if t.side as usize == side && t.to == me { does(t); } } }
    }
    /// Which of the kept walls a joint is in, and what that knows of it: which block, which of its ties, and how far open that is.
    /// Both tiles are kept from then on. None where a wall may not be opened.
    fn joint_ties(&mut self, joint: &Joint) -> Option<(usize, Vec<(usize, usize, u16)>)> {
        let (x, y, key) = joint.of.stone()?;
        let to = joint.to?.stone();
        let gives = |x: i32, y: i32| self.floor.walls.may.get((y * self.floor.w + x) as usize).is_some_and(|g| g.is_some());
        if !gives(x, y) && !to.is_some_and(|t| gives(t.0, t.1)) { return None; }
        let n = self.wall_kept(x, y);
        if let Some(t) = to { self.wall_kept(t.0, t.1); }
        let to = to.map_or(FIRM, |t| ((t.0 - x) as i8, (t.1 - y) as i8, t.2));
        let (k, b) = self.floor.walls.of[n].stand().find(|b| b.1.key == key)?;
        Some((n, b.ties.iter().enumerate().filter(|t| t.1.side == joint.side && t.1.to == to).map(|t| (k, t.0, t.1.open)).collect()))
    }
    /// Opens a joint by so much of the whole of it, or closes it if that is less than nothing: the one way for water, frost, roots
    /// and whoever mends a wall. It goes on from what its years have made of it. Open all the way it bears nothing. Says how
    /// much that was: nothing where a wall may not be opened, or if it is too little to be told of, so whoever does it in small
    /// steps adds them up. Both tiles are kept from then on, so nobody calls it for what has not changed.
    pub fn joint_opens(&mut self, joint: &Joint, by: f32) -> f32 {
        if by == 0. { return 0.; }
        let Some((n, ties)) = self.joint_ties(joint) else { return 0. };
        let (x, y) = (self.floor.walls.of[n].x, self.floor.walls.of[n].y);
        let Some(was) = ties.iter().map(|t| t.2).max() else { return 0. };
        let open = (was as f32 + by * CUT as f32).round().clamp(0., CUT as f32) as u16;
        if open == was { return 0.; }
        for (k, i, _) in ties { self.wall_joint(n, k, i, open); }
        // It is drawn again when anybody could see the difference.
        self.floor.walls.wears += (open / SEEN_OPEN != was / SEEN_OPEN) as u32;
        self.floor.walls.loose |= open == CUT;
        self.floor.walls.stir(x, y);
        (open as f32 - was as f32) / CUT as f32
    }

    /// What grows in a joint is dead: from then on it holds nothing there. Both tiles are kept.
    pub fn joint_dies(&mut self, joint: &Joint) {
        let Some((n, ties)) = self.joint_ties(joint) else { return };
        for (k, i, open) in ties { self.wall_tie(n, k, i, |t| (t.open, t.done, t.dead) = (open, true, true)); }
        self.floor.walls.wears += 1;
    }

    /// Dust from the joint and a groan, over the very spot: whoever is under it has until it goes. Not `again` so soon.
    fn wall_tells(&mut self, n: usize, h: f32, dust: usize, again: f32) {
        let (x, y, of) = { let w = &self.floor.walls.of[n]; (w.x as f32 + 0.5, w.y as f32 + 0.5, w.of) };
        self.rain(x, y, 0.5, h.larger(0.1), dust);
        // One groan for all of it that goes together.
        let last = self.floor.walls.said;
        if last.2 > 0. && self.time - last.2 < again && (last.0 - x).hypotenuse(last.1 - y) < TOGETHER { return; }
        self.floor.walls.said = (x, y, self.time);
        self.events.push(Event { kind: Ev::Groan, x, y, h, n: of as usize as f32 + 0.95, ..Default::default() });
    }
    /// What of the walls there is to hear: of those that lie together only the one that is worst off.
    pub(crate) fn walls_strained(&self) -> Vec<(usize, f32)> {
        let all: Vec<(usize, f32)> = self.floor.walls.of.iter().enumerate().map(|(n, w)| (n, w.strain())).filter(|s| s.1 > 0.).collect();
        let far = |a: usize, b: usize| { let (a, b) = (&self.floor.walls.of[a], &self.floor.walls.of[b]); ((a.x - b.x) as f32).hypotenuse((a.y - b.y) as f32) };
        all.iter().copied().filter(|&(n, s)| !all.iter().any(|&(m, t)| m != n && (t > s || t == s && m < n) && far(n, m) < TOGETHER)).collect()
    }
    /// Keep a wall only if a block within reach could react. Asking about an inert wall does not touch it.
    fn wall_reacts(&mut self, x: i32, y: i32, top: f32, reacts: impl Fn(Stuff) -> bool) -> Option<usize> {
        if self.floor.walls.nth(x, y).is_some() { return Some(self.wall_laid(x, y)); }
        let had = std::mem::take(&mut self.floor.walls.laid);
        let f = &self.floor;
        let mut yard = Yard::with(f, had);
        let any = yard.reach(x, y).iter().filter(|s| s.from[2] as f32 * GRAIN < top).any(|s| {
            match f.walls.at(s.x, s.y) {
                Some(w) => w.block(s.key).is_some_and(|b| b.there && reacts(b.of)),
                None => reacts(f.stone_stuff(s)),
            }
        });
        self.floor.walls.laid = yard.laid;
        any.then(|| self.wall_laid(x, y))
    }
    /// Flames consume the exposed grains that take fire and leave the rest in place.
    pub(crate) fn walls_burn(&mut self) {
        if !self.sim.beat.is_multiple_of(BURNS_EVERY) { return; }
        let hot: Vec<_> = self.fires.iter().filter(|f| f.heat > 0.).copied().collect();
        let salt = self.floor.seed ^ self.sim.beat.rotate_left(11);
        for f in hot {
            let from = (f.x as f32 + 0.5, f.y as f32 + 0.5);
            let floor = self.floor.ground_at(from.0, from.1);
            let top = floor + FLAME;
            let rate = f.heat * BURNS * BURNS_EVERY as f32 * DT / GRAIN;
            let mut gone = 0;
            for (d, off) in SIDES.into_iter().enumerate() {
                let (x, y) = (f.x + off.0, f.y + off.1);
                if !self.wall_gives(x, y) { continue; }
                let Some(n) = self.wall_reacts(x, y, top, |of| of.row().tinder > 0.) else { continue };
                gone += self.wall_burnt(n, (d + 2) % 4, (floor, top), rate, salt);
            }
            if gone > 0 {
                let tile = self.floor.idx(from.0, from.1);
                self.gas_lay(Stuff::Ash, tile, gone as f32 * GRAIN.raised(3) / crate::tuning::gas::ROOM);
            }
        }
    }

    fn wall_burnt(&mut self, n: usize, side: usize, (floor, top): (f32, f32), rate: f32, salt: u32) -> usize {
        let w = &self.floor.walls.of[n];
        let (x, y) = (w.x, w.y);
        let (k, on) = axis(side);
        let tile = [x, y];
        let edge = tile[k] * TILE + if on { TILE - 1 } else { 0 };
        let inward = if on { -1 } else { 1 };
        let parts = self.wall_into(n);
        if !parts.iter().any(|&(n, i, b)| b.span().0 < top && self.floor.walls.of[n].blocks[i].of.row().tinder > 0.) { return 0; }
        let mut cuts = Vec::new();
        let mut by = std::collections::BTreeMap::<_, (u32, u8)>::new();
        for high in (floor / GRAIN).floor() as i32..(top / GRAIN).ceil() as i32 { for across in 0..TILE {
            let mut start = [0, 0, high];
            (start[k], start[1 - k]) = (edge, tile[1 - k] * TILE + across);
            let Some((g, of, n, i)) = self.face_grain(&parts, start, k, inward) else { continue };
            let heat = of.row().tinder * rate;
            let rolls = (bond::hash(g[0], g[1], g[2], salt) >> 8) as f32 / 16_777_216.;
            if rolls >= heat { continue; }
            let along = (across as f32 + 0.5) * GRAIN;
            let z = (high as f32 + 0.5) * GRAIN;
            let damp = self.face_damp(of, (x, y), side, along, z).burns(of);
            let char = self.face_level(crate::traces::Trace::Char, (x, y), side, along, z) as f32 / 255.;
            if rolls >= heat * damp * (1. - crate::tuning::faces::SHIELDS * char) { continue; }
            cuts.push(g);
            let (lost, faces) = by.entry((n, i)).or_default();
            *lost += 1;
            *faces |= self.floor.walls.of[n].blocks[i].cut_faces(g);
        } }
        let gone = cuts.len();
        if gone > 0 {
            self.floor.walls.wears += 1;
            self.wall_keeps_cuts(x, y, cuts);
            self.wall_loses_grains(by);
            self.wall_cut_space(n);
        }
        gone
    }
    /// What eats stone works along the wet face a grain at a time.
    pub(crate) fn walls_dissolve(&mut self) {
        use crate::tuning::wet::CELLS;
        if !self.sim.beat.is_multiple_of(BURNS_EVERY) || self.pools.runs == 0 { return; }
        let mut eats = [false; Stuff::ALL.len()];
        for &(s, _, how) in gem_matter::trial::meetings() { if how == gem_matter::Meet::Eat { eats[s as usize] = true; } }
        let mut wet: Vec<_> = self.pools.cells[..self.pools.runs].iter().filter(|c| eats[c.stuff as usize] || c.under.is_some_and(|u| eats[u.0 as usize])).map(|c| c.at).collect();
        wet.sort_unstable();
        let quota = DISSOLVES * BURNS_EVERY as f32 * DT * (TILE * TILE * TILE) as f32;
        let cost = crate::reacts::A_GRAIN;
        for at in wet { for d in 0..4 {
            let Some(to) = self.pools.beside(at, d) else { continue };
            let tile = self.pools.tile_of(to);
            if tile == self.pools.tile_of(at) { continue; }
            let (bx, by) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
            if !self.wall_gives(bx, by) { continue; }
            let (px, py) = self.pools.spot(at);
            let floor = self.floor.ground_at(px, py);
            let side = (d + 2) % 4;
            let (k, _) = axis(side);
            let lane = (if k == 0 { at as i32 / self.pools.w } else { at as i32 % self.pools.w }) % CELLS;
            let width = TILE / CELLS;
            let first = [bx, by][1 - k] * TILE + lane * width;
            for below in [true, false] {
                let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]) else { break };
                let (layer, foot) = if below { (c.under, floor) } else { (Some((c.stuff, c.deep)), floor + c.under.map_or(0., |u| u.1 / CELLS as f32)) };
                let Some((s, deep)) = layer.filter(|(s, deep)| eats[*s as usize] && *deep >= cost) else { continue };
                let top = foot + (deep / CELLS as f32).smaller(LAPS);
                let Some(n) = self.wall_reacts(bx, by, top, |of| gem_matter::bank::eats(s, of)) else { continue };
                let limit = (deep / cost).smaller(quota / CELLS as f32) as usize;
                let gone = self.wall_dissolved(n, side, first..first + width, (foot, top), s, limit);
                if gone == 0 { continue; }
                let spent = (cost * gone as f32).smaller(deep);
                self.pools.draw(at, below, spent);
                self.pools.run.went(s, spent, crate::flow::Why::Used);
                self.steam(px, py);
            }
        } }
    }

    fn wall_dissolved(&mut self, n: usize, side: usize, along: std::ops::Range<i32>, (foot, top): (f32, f32), s: Stuff, limit: usize) -> usize {
        let w = &self.floor.walls.of[n];
        let (x, y) = (w.x, w.y);
        let (k, on) = axis(side);
        let edge = [x, y][k] * TILE + if on { TILE - 1 } else { 0 };
        let inward = if on { -1 } else { 1 };
        let parts = self.wall_into(n);
        let mut cuts = Vec::new();
        let mut by = std::collections::BTreeMap::<_, (u32, u8)>::new();
        let mut stuff = [false; Stuff::ALL.len()];
        'face: for z in (foot / GRAIN).floor() as i32..(top / GRAIN).ceil() as i32 { for a in along.clone() {
            if cuts.len() >= limit { break 'face; }
            let mut start = [0, 0, z];
            (start[k], start[1 - k]) = (edge, a);
            let Some((g, of, n, i)) = self.face_grain(&parts, start, k, inward) else { continue };
            if gem_matter::bank::eats(s, of) {
                cuts.push(g);
                let (lost, faces) = by.entry((n, i)).or_default();
                *lost += 1;
                *faces |= self.floor.walls.of[n].blocks[i].cut_faces(g);
                stuff[of as usize] = true;
            }
        } }
        let gone = cuts.len();
        if gone == 0 { return 0; }
        self.floor.walls.wears += 1;
        self.wall_keeps_cuts(x, y, cuts);
        self.wall_loses_grains(by);
        self.wall_cut_space(n);
        for (of, hit) in Stuff::ALL.into_iter().zip(stuff) { if hit { self.came(s, of, x as f32 + 0.5, y as f32 + 0.5); } }
        gone
    }

    /// Every tile a block reached into that is out of it now may be open, or without a top.
    fn wall_after(&mut self, n: usize, k: usize) {
        for (x, y) in self.floor.walls.of[n].blocks[k].tiles().collect::<Vec<_>>() {
            let n = self.wall_laid(x, y);
            self.beams_unseated((y * self.floor.w + x) as usize);
            self.wall_opens(n, false);
            self.wall_bared(n);
        }
    }
    /// A block is out of the wall and a piece by itself, as large as it was.
    fn wall_sheds(&mut self, n: usize, k: usize) {
        let b = self.floor.walls.of[n].blocks[k].clone();
        // What tears out of a wall by its own weight shakes what it was joined to.
        if b.sound > 0. { for t in &b.ties {
            let (w, to) = (&self.floor.walls.of[n], t.to);
            let Some((m, j)) = self.floor.walls.whose(&Into { x: (w.x + to.0 as i32) as i16, y: (w.y + to.1 as i32) as i16, key: to.2, from: b.from, to: b.to }) else { continue };
            let o = &mut self.floor.walls.of[m].blocks[j];
            o.torn = (o.torn + JOLT * t.area as f32 / FACE).smaller(1. - SHAKES_TO);
            self.floor.walls.moves(m);
        } }
        self.wall_out(n, k);
        self.wall_after(n, k);
        let area = (b.from.map(i32::from), b.to.map(i32::from));
        if breaks_on_release(&b) {
            for (lo, hi) in falling_areas(area) {
                let [a, d, _] = [0, 1, 2].map(|k| (lo[k] + hi[k]) as f32 * (GRAIN / 2.));
                self.wall_drops(&b, (a, d), [0, 1, 2].map(|k| hi[k] - lo[k]));
            }
        } else {
            let (lo, hi) = area;
            let (d, [a, y, _]) = ([0, 1, 2].map(|k| hi[k] - lo[k]), b.mid());
            let along = if d[1] > d[0] { 1 } else { 0 };
            let parts = if d[along] > 2 * DEEP { 2 } else { 1 };
            for part in 0..parts {
                let mut size = d;
                size[along] /= parts;
                let by = (part as f32 - (parts - 1) as f32 * 0.5) * size[along] as f32 * GRAIN;
                self.wall_drops(&b, if along == 0 { (a + by, y) } else { (a, y + by) }, size);
            }
        }
    }
    fn wall_drops(&mut self, b: &Block, mut mid: (f32, f32), size: [i32; 3]) {
        let (shove, lay, span, breaks) = (b.shove, mid, b.span(), breaks_on_release(b));
        let (x, y) = (mid.0.floor() as i32, mid.1.floor() as i32);
        let i = (y * self.floor.w + x) as usize;
        let tall = (span.1 - span.0) * 0.5;
        let mut crowded = false;
        if !self.floor.tiles[i].open() {
            // There is no room for it in there: it comes out on the side it was knocked to, or the nearest there is.
            let to = (mid.0 - x as f32 - 0.5 + shove.0, mid.1 - y as f32 - 0.5 + shove.1);
            let Some((k, s)) = SIDES.into_iter().enumerate().filter(|(_, s)| self.floor.tile((x + s.0) as f32 + 0.5, (y + s.1) as f32 + 0.5).open()).max_by(|(_, p), (_, q)| (p.0 as f32 * to.0 + p.1 as f32 * to.1).against(&(q.0 as f32 * to.0 + q.1 as f32 * to.1))) else { return };
            let half = size[axis(k).0] as f32 * GRAIN / 2.;
            if s.0 != 0 { mid.0 = x as f32 + 0.5 + s.0 as f32 * (0.53 + half); } else { mid.1 = y as f32 + 0.5 + s.1 as f32 * (0.53 + half); }
            // What was behind comes out after what was before it, not into it: two in one place would hold each other up in the air.
            let there = |w: &World, m: (f32, f32)| { let z = span.0 + tall; w.lost.iter().any(|l| l.figure == gem_matter::Figure::Block && (l.at.0 - m.0).hypotenuse(l.at.1 - m.1) < 0.4 && (l.at.2 + w.floor.ground_at(l.at.0, l.at.1) - z).abs() < 0.4) };
            if there(self, mid) {
                let was = mid;
                mid = (mid.0 + s.0 as f32 * 2. * half, mid.1 + s.1 as f32 * 2. * half);
                if !self.floor.tile(mid.0, mid.1).open() || there(self, mid) { (mid, crowded) = (was, true); }
            }
        }
        // What was struck out of the wall here lies at its foot already, unless it is of what leaves nothing there.
        let marked: Vec<_> = self.building.marked.iter().filter(|m| crate::crumbs::settles_as(b.of).is_some() && (m.x as f32 + 0.5 - lay.0).hypotenuse(m.y as f32 + 0.5 - lay.1) < 3.).cloned().collect();
        let lo = [(lay.0 / GRAIN - size[0] as f32 * 0.5).round() as i32, (lay.1 / GRAIN - size[1] as f32 * 0.5).round() as i32, b.from[2] as i32];
        let hi = [0, 1, 2].map(|k| lo[k] + size[k]);
        let cuts = self.floor.walls.cuts_in(if breaks { (lo, hi) } else { (b.from.map(i32::from), b.to.map(i32::from)) });
        // A crowded pile takes more spoil without adding another loose body.
        // One with a nick in it is as much in the way as a whole one.
        let each = if marked.is_empty() { 1. } else { NICKED };
        let lies: f32 = self.lost.iter().filter(|l| l.figure == gem_matter::Figure::Block && (l.at.0 - mid.0).hypotenuse(l.at.1 - mid.1) < HEAP_R).map(|l| l.body.left as f32 * each).sum();
        if crowded || lies + (size[0] * size[1] * size[2]) as f32 > HEAP * WHOLE {
            if !breaks { return self.rain(mid.0, mid.1, 0.3, span.0.larger(0.1), 24); }
            if let Some(of) = crate::crumbs::settles_as(b.of) {
                let grains = if marked.is_empty() { (size[0] * size[1] * size[2]) as usize - cuts.len() } else {
                    let mut grains = 0;
                    for x in lo[0]..hi[0] { for y in lo[1]..hi[1] { for z in lo[2]..hi[2] {
                        let [a, b, c] = [x, y, z].map(|g| (g as f32 + 0.5) * GRAIN);
                        if cuts.binary_search(&[x, y, z]).is_err() && !marked.iter().any(|m| m.bitten((a, b, c))) { grains += 1; }
                    } } }
                    grains
                };
                let (x, y) = if self.floor.tile(mid.0, mid.1).open() { mid } else { self.within(mid.0, mid.1) };
                self.pour(of, x, y, grains as f32 * crate::crumbs::BIT);
                return;
            }
            return self.rain(mid.0, mid.1, 0.3, span.0.larger(0.1), 24);
        }
        // The figure is a long stone along y as it is posed. As much of that as this one was large.
        let turn = size[0] > size[1];
        let (wide, long) = if turn { (size[1], size[0]) } else { (size[0], size[1]) };
        let half = V(wide as f32, long as f32, size[2] as f32) * (GRAIN / 2.);
        let foot = span.0 - self.floor.ground_at(mid.0, mid.1);
        let (r, v) = { let id = self.sim.next_id; let mut d = crate::rng::Rng::named(self.seed ^ id.wrapping_mul(0x9e37_79b1), "stone"); (V(d.between(-0.8, 0.8), d.between(-0.8, 0.8), d.between(-0.5, 0.5)), V(shove.0 * 1.3 + d.between(-0.2, 0.2), shove.1 * 1.3 + d.between(-0.2, 0.2), 0.)) };
        // It falls without what is out of it.
        let whole = |q: V| q.0.abs() <= half.0 && q.1.abs() <= half.1 && q.2 <= half.2 * 2.;
        let there = |q: V| {
            let (a, b) = if turn { (-q.1, q.0) } else { (q.0, q.1) };
            let (x, y, z) = (lay.0 + a, lay.1 + b, span.0 + q.2);
            cuts.binary_search(&[x, y, z].map(|p| (p / GRAIN).floor() as i32)).is_err()
                && !marked.iter().any(|m| m.bitten((x, y, z)))
        };
        let fell = self.block_falls(gem_matter::Figure::Block, V(mid.0, mid.1, foot.larger(0.02)), if turn { std::f32::consts::FRAC_PI_2 } else { 0. }, b.of, |q| whole(q) && there(q), v, V(-v.1, v.0, 0.) * 0.8 + r);
        // A blown joint lets the stone fall whole. An impact that breaks brittle stone sends its pieces out from the hit.
        let hand = self.floor.walls.hand;
        let theirs = hand.2 > 0. && self.time - hand.2 < AT_IT && (hand.0 - mid.0).hypotenuse(hand.1 - mid.1) < AT_IT_R;
        let Some(l) = fell else { return };
        if breaks {
            let z = (span.0 + span.1) * 0.5;
            let struck = (lay.0, lay.1, z);
            let distance = |p: &(f32, f32, f32)| (V(p.0, p.1, p.2) - V(struck.0, struck.1, struck.2)).len();
            let at = marked.iter().flat_map(|m| m.chips.iter().map(|c| c.at(m.x, m.y)))
                .min_by(|p, q| distance(p).against(&distance(q)));
            let speed = shove.0.hypotenuse(shove.1);
            let (dx, dy) = (shove.0 / speed, shove.1 / speed);
            let at = at.unwrap_or((lay.0 - dx * size[0] as f32 * GRAIN * 0.5, lay.1 - dy * size[1] as f32 * GRAIN * 0.5, z));
            let hit = V(mid.0 + at.0 - lay.0, mid.1 + at.1 - lay.1, foot.larger(0.02) + at.2 - span.0);
            self.shard_wall_break(l, hit);
        } else if b.sound <= 0. { self.shard_spent(l); } else if theirs { self.shard_theirs(l); }
    }
    /// The roof has nothing to lie on there any more, if that was the last at the top.
    fn wall_bared(&mut self, n: usize) {
        let w = &self.floor.walls.of[n];
        let i = (w.y * self.floor.w + w.x) as usize;
        if !self.floor.walls.left(w).any(|b| !bond::is_cap(b.key) && b.span().1 >= w.hi - 0.01) && !std::mem::replace(&mut self.floor.walls.of[n].bare, true) { self.frame_unwalled(i); }
    }

    /// Whether one can see through a tile of wall now, or walk. `was`: a line says so, and what hung there or came down is in that already.
    fn wall_opens(&mut self, n: usize, was: bool) {
        let (x, y) = { let w = &self.floor.walls.of[n]; (w.x, w.y) };
        let i = (y * self.floor.w + x) as usize;
        if self.floor.tiles[i].open() { return self.wall_roofs(n); }
        let w = &self.floor.walls.of[n];
        let Some(ground) = self.floor.walls.may.get(i).copied().flatten() else { return };
        if self.floor.walls.foot_blocked(w, ground) {
            if self.floor.flags[i] & OPAQUE != 0 && self.floor.walls.through(w).iter().any(|g| g.1.smaller(ground + SEEN.1) - g.0.larger(ground + SEEN.0) >= LOOKS as f32 * GRAIN) { self.floor.flags[i] = SOLID; self.sim.dirty = true; }
            return;
        }
        let room = SIDES.into_iter().map(|s| self.floor.room_at[((y + s.1) * self.floor.w + x + s.0) as usize]).find(|r| *r >= 0).unwrap_or(-1);
        if !was { self.wall_let_go(x, y); }
        self.wall_under(x, y);
        if !self.floor.is_land() { walled_about(&mut self.floor, x, y); }
        self.floor.open_up(x, y, room, ground);
        self.building.weak.retain(|w| (w.x, w.y) != (x, y));
        if !self.floor.is_land() { self.rock_bared(x, y, ground); }
        let mut may = std::mem::take(&mut self.floor.walls.may);
        may_too(&self.floor, &mut may, &[(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        self.floor.walls.may = may;
        self.wall_roofs(n);
        self.sim.gaps.push(Weak { x, y, room, ground, left: 0. });
        self.sim.dirty = true;
        if was { return; }
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        self.emit(Ev::WallFall, cx, cy, 0.);
        self.noise(cx, cy, crate::tuning::building::FALL_HEARD, true);
        self.rain(cx, cy, 0.45, ground + DOOR_H, 60);
    }
    /// The roof about a tile was made while that was wall: it is reckoned out before that opens.
    pub(crate) fn wall_under(&mut self, x: i32, y: i32) {
        for s in SIDES { let j = ((y + s.1) * self.floor.w + x + s.0) as usize; if self.floor.tiles[j].open() { self.frame_at(j); } }
    }
    /// How high it is under what is left of the wall over an opening.
    fn wall_roofs(&mut self, n: usize) {
        let w = &self.floor.walls.of[n];
        let i = (w.y * self.floor.w + w.x) as usize;
        let g = self.floor.ground[i];
        // The lowest over the middle of it.
        let left = self.floor.walls.left(w).filter(|b| !bond::is_cap(b.key) && b.deep(w.x, w.y) > TOOTH)
            .filter_map(|b| self.floor.walls.standing_span(w, b)).filter(|&b| !in_the_way(b, g) && b.0 > g + 1.);
        let sky = self.floor.is_land();
        let (top, over) = left.fold((if sky { crate::land::SKY } else { w.hi }, 0.), |(lo, hi), b| (lo.smaller(b.0), hi.larger(b.1)));
        if sky { self.floor.over[i] = over; }
        if self.floor.ceil[i] != top { self.floor.ceil[i] = top; self.floor.walls.rev += 1; }
    }
    /// For `scene`: a tile that somebody had opened is open. Says whether it is one that may be.
    pub(crate) fn wall_was_open(&mut self, x: i32, y: i32) -> bool {
        let i = (y * self.floor.w + x) as usize;
        let Some(ground) = self.floor.walls.may.get(i).copied().flatten().filter(|_| !self.floor.tiles[i].open()) else { return false };
        let n = self.wall_laid(x, y);
        for (m, k, _) in self.wall_into(n).into_iter().filter(|b| b.2.deep(x, y) > TOOTH && in_the_way(b.2.span(), ground)) { self.wall_out(m, k); }
        self.wall_opens(n, true);
        self.floor.tiles[i].open()
    }
    /// What hung on a wall that is going comes off it.
    pub(crate) fn wall_let_go(&mut self, x: i32, y: i32) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            let o = t.out();
            if t.gone || !falls_off(t.kind) || ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32) != (x, y) { continue; }
            match t.kind { ThingKind::Torch => self.spill(i, o.1.arctangent2(o.0)), ThingKind::Shelf => self.smash(i), _ => self.floor.things[i].gone = true }
        }
    }

    /// For `scene`: which stones of which tiles are out, and which joints something has been done to since they were laid.
    pub(crate) fn walls_text(&self) -> String {
        // By where they are, and not by which was bitten into first: a line read back lays those that are open before the others.
        let mut all: Vec<_> = self.floor.walls.of.iter().filter(|w| w.blocks.iter().any(|b| !b.there)).collect();
        all.sort_by_key(|w| (w.y, w.x));
        all.iter().map(|w| format!(" stones={},{}", w.x, w.y) + &w.blocks.iter().filter(|b| !b.there).map(|b| format!(",{}", b.key)).collect::<String>()).collect::<String>() + &self.joints_text()
    }
    fn joints_text(&self) -> String {
        let mut all = std::collections::BTreeMap::new();
        for w in &self.floor.walls.of { for (_, b) in w.stand() { for t in b.ties.iter().filter(|t| t.done) {
            let to = (w.x + t.to.0 as i32, w.y + t.to.1 as i32, t.to.2);
            // What is gone has no joints, and one that two know of is written down once.
            if t.to != FIRM && self.floor.walls.nth(to.0, to.1).is_some_and(|m| self.floor.walls.of[m].block(to.2).is_none_or(|b| !b.there)) { continue; }
            let me = (w.x, w.y, b.key);
            let (a, side, b) = if t.to == FIRM || t.side as usize == UP || t.side < 2 { (me, t.side, t.to) } else { (to, back(t.side as usize) as u8, (-t.to.0, -t.to.1, b.key)) };
            all.insert((a.1, a.0, a.2, side, b), (t.open, t.dead));
        } } }
        all.iter().map(|((y, x, key, side, to), (open, dead))| format!(" joint={x},{y},{key},{side},{},{},{},{open}{}", to.0, to.1, to.2, if *dead { ",1" } else { "" })).collect()
    }
    pub(crate) fn joint_from(&mut self, v: &str) -> Option<()> {
        let v: Vec<i32> = v.split(',').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let [x, y, key, side, dx, dy, to, open, ref dead @ ..] = v[..] else { return None };
        self.wall_there(x, y)?;
        let to: (i8, i8, u16) = (dx.try_into().ok()?, dy.try_into().ok()?, to.try_into().ok()?);
        let open: u16 = open.try_into().ok()?;
        let n = self.wall_kept(x, y);
        if to != FIRM { self.wall_there(x + dx, y + dy)?; self.wall_kept(x + dx, y + dy); }
        let Some((k, b)) = self.floor.walls.of[n].stand().find(|b| b.1.key as i32 == key) else { return Some(()) };
        for i in b.ties.iter().enumerate().filter(|t| t.1.side as i32 == side && t.1.to == to).map(|t| t.0).collect::<Vec<_>>() { self.wall_joint(n, k, i, open); if *dead == [1] { self.wall_tie(n, k, i, |t| t.dead = true); } }
        self.floor.walls.loose |= open == CUT;
        self.floor.walls.stir(x, y);
        Some(())
    }
    pub(crate) fn walls_from(&mut self, v: &str) -> Option<()> {
        let v: Vec<i32> = v.split(',').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let [x, y, ref out @ ..] = v[..] else { return None };
        self.wall_there(x, y)?;
        let n = self.wall_laid(x, y);
        self.walls_without(n, |b| out.contains(&(b.key as i32)));
        Some(())
    }
    /// The same as it was written when every block was half a tile each way: what lay in one that was out is out.
    pub(crate) fn walls_from_halves(&mut self, v: &str) -> Option<()> {
        let v: Vec<&str> = v.split(',').collect();
        let (x, y, held) = match v[..] { [x, y, held] | [x, y, held, _, _] => (x.parse().ok()?, y.parse().ok()?, u64::from_str_radix(held, 16).ok()?), _ => return None };
        self.wall_there(x, y)?;
        let n = self.wall_laid(x, y);
        self.walls_without(n, |b| { let m = b.mid(); held >> ((((m[2] - LOWEST) / 0.5) as usize).min(15) * 4 + (m[1] - y as f32 >= 0.5) as usize * 2 + (m[0] - x as f32 >= 0.5) as usize) & 1 == 0 });
        Some(())
    }
    fn wall_there(&self, x: i32, y: i32) -> Option<()> { (x >= 1 && y >= 1 && x < self.floor.w - 1 && y < self.floor.h - 1).then_some(()) }
    fn walls_without(&mut self, n: usize, out: impl Fn(&Block) -> bool) {
        let gone: Vec<usize> = self.floor.walls.of[n].stand().filter(|b| out(b.1)).map(|b| b.0).collect();
        for k in &gone { self.wall_out(n, *k); }
        self.floor.walls.loose = true;
        let mut tiles: Vec<(i32, i32)> = gone.iter().flat_map(|k| self.floor.walls.of[n].blocks[*k].tiles()).collect();
        tiles.sort();
        tiles.dedup();
        for (x, y) in tiles { let n = self.wall_laid(x, y); self.wall_opens(n, true); }
    }
    /// All that reaches into a tile between two heights in the world, out of it.
    pub fn lab_blocks_out(&mut self, x: i32, y: i32, from: f32, to: f32) {
        let n = self.wall_laid(x, y);
        for (m, k, b) in self.wall_into(n) { let s = b.span(); if b.deep(x, y) > TOOTH && s.1 > from + 0.01 && s.0 < to - 0.01 { self.floor.walls.of[m].blocks[k].sound = 0.; self.floor.walls.moves(m); } }
        self.floor.walls.loose = true;
    }
    /// The one block that is at a point, out of its wall.
    pub fn lab_block_out(&mut self, at: [f32; 3]) {
        let (n, g) = (self.wall_laid(at[0].floor() as i32, at[1].floor() as i32), at.map(|v| (v / GRAIN).floor() as i32));
        for (m, k, _) in self.wall_into(n).into_iter().filter(|b| (0..3).all(|i| g[i] >= b.2.from[i] as i32 && g[i] < b.2.to[i] as i32)) { self.floor.walls.of[m].blocks[k].sound = 0.; self.floor.walls.moves(m); }
        self.floor.walls.loose = true;
    }
    /// The lab's room with a wall across it, of what a biome builds with, that may be opened.
    pub fn lab_walls(seed: u32, biome: Biome, thick: i32) -> World {
        let mut f = Floor::lab(seed);
        f.rooms[0].biome = biome;
        for x in 7..7 + thick { for y in 2..12 { let i = (y * f.w + x) as usize; if !(5..=6).contains(&y) { (f.tiles[i], f.flags[i], f.room_at[i]) = (Tile::Wall, SOLID | OPAQUE, -1); } } }
        f.things.retain(|t| !(6.5..=8. + thick as f32).contains(&t.x));
        for (k, t) in f.things.iter_mut().enumerate() { t.id = k; }
        let mut w = World::lab_on(f);
        w.mobs.clear();
        (w.player.x, w.player.y, w.player.face) = (5.5, 8.5, 0.);
        (w.player.lives, w.player.max_lives, w.player.charges) = (9, 9, 12);
        w.player.weapons = crate::data::Weapon::MADE.to_vec();
        w.sim.checkpoint.clear();
        w.building.weak.clear();
        w
    }
}
/// Whether a course that reaches from here to there is in somebody's way who stands on that ground.
fn in_the_way(s: (f32, f32), ground: f32) -> bool { s.1 > ground + STEP + 0.05 && s.0 < ground + HEAD }
/// How stiff a joint is: the more of it is whole the more, and one on the other more than side by side.
fn stiff(t: &Tie) -> f32 { t.bears() / FACE * if t.side as usize >= UP { STIFF } else { 1. } }

/// A hard impact also breaks the brittle stone itself. Lesser blows can loosen it from its bed.
fn breaks_on_release(b: &Block) -> bool {
    use gem_matter::breaks::Breaks;
    b.sound <= 0. && b.shove.0 * b.shove.0 + b.shove.1 * b.shove.1 >= 4.
        && matches!(b.of.breaks(), Breaks::Blocks | Breaks::Shatters)
}

/// A long stone may hinge into two pieces as it falls. Keep the extra grain on an odd length.
fn falling_areas((lo, hi): bond::Flat) -> impl Iterator<Item = bond::Flat> {
    let axis = if hi[1] - lo[1] > hi[0] - lo[0] { 1 } else { 0 };
    let len = hi[axis] - lo[axis];
    let split = len > 2 * DEEP;
    let (mut end, mut start) = (hi, lo);
    if split { (end[axis], start[axis]) = (lo[axis] + len / 2, lo[axis] + len / 2); }
    [(lo, end), (start, hi)].into_iter().take(if split { 2 } else { 1 })
}

#[test]
fn generated_wall_tears_leave_air_in_front_of_the_surviving_stone() {
    let mut checked = 0;
    for (seed, depth) in [(1, 1), (2, 3)] {
        let w = World::lab_on(Floor::generate(seed, depth, Default::default()));
        let f = &w.floor;
        let back = World::resume(&w.save_exact()).expect("generated tears survive an exact reload");
        for t in crate::form::torn(f) {
            let (dx, dy) = SIDES[t.side];
            let (x, y) = (t.x - dx, t.y - dy);
            if !f.inside(x, y) { continue; }
            let (axis, on) = axis(t.side);
            let edge = [x, y][axis] * TILE + if on { TILE - 1 } else { 0 };
            let mut face = f.walls.removed_at(x, y).iter().filter(|p| p[axis] == edge);
            let Some(&cut) = face.next() else { continue };
            let ground = f.ground[(t.y * f.w + t.x) as usize];
            let [sill, lintel] = crate::tuning::form::TORN;
            for p in std::iter::once(&cut).chain(face) {
                let height = (p[2] as f32 + 0.5) * GRAIN - ground;
                assert!((sill - GRAIN..=lintel + GRAIN).contains(&height),
                    "seed {seed}, depth {depth}: {t:?} has a missing face grain at {height} above the floor");
            }
            let at = cut.map(|g| (g as f32 + 0.5) * GRAIN);
            let a = (at[0] + dx as f32 * 0.5, at[1] + dy as f32 * 0.5, at[2]);
            let way = (-dx as f32, -dy as f32, 0.);
            for floor in [f, &back.floor] {
                assert!(floor.stands_at(at).is_none());
                assert!(crate::nav::sees(floor, a, (at[0], at[1], at[2]), false));
                let hit = crate::nav::shot(floor, a, way, 1.2);
                assert!(hit.stone.is_some() && hit.wall > 0.5, "seed {seed}, depth {depth}: the ray hits the surviving wall behind the opening");
                assert_eq!(floor.tiles[(y * floor.w + x) as usize], Tile::Wall);
            }
            checked += 1;
        }
    }
    assert!(checked > 0, "the generated floors have a physical tear");
}

#[test]
fn a_generated_wall_bank_contains_only_the_grains_cut_from_it() {
    let mut w = World::lab_on(Floor::generate(2, 3, Default::default()));
    let plots = bond::plots(&w.floor);
    let may = std::mem::take(&mut w.floor.walls.may);
    w.floor.walls = Walls { plots, may, ..Default::default() };
    let (tears, spoil) = w.torn_masonry();
    assert!(!tears.is_empty() && !spoil.is_empty());
    let mut source = [0; Stuff::ALL.len()];
    for wall in &w.floor.walls.of {
        for &g in w.floor.walls.removed_at(wall.x, wall.y) {
            let b = w.floor.walls.left(wall).find(|b| (0..3).all(|k| (b.from[k] as i32..b.to[k] as i32).contains(&g[k]))).unwrap();
            let (n, k) = w.floor.walls.whose(b).unwrap();
            let block = &w.floor.walls.of[n].blocks[k];
            source[crate::crumbs::settles_as(block.of).unwrap() as usize] += 1;
        }
    }
    for (of, count) in Stuff::ALL.into_iter().zip(source) {
        let much: f32 = spoil.iter().filter(|p| p.stuff == of).map(|p| p.much).sum();
        assert!((much - count as f32 * crate::crumbs::BIT).abs() < 0.001, "{of:?}: {count} removed, {much} in the bank");
    }
}

#[test]
fn rock_behind_a_generated_tear_can_be_picked_out() {
    let (x, y, side) = (49, 18, 3);
    let w = World::lab_on(Floor::generate(2, 3, Default::default()));
    let mut spots: Vec<_> = w.floor.walls.removed_at(x, y).iter().filter(|g| g[1] == y * TILE).filter_map(|g| {
        let along = (g[0].rem_euclid(TILE) as f32 + 0.5) * GRAIN;
        let z = (g[2] as f32 + 0.5) * GRAIN;
        let at = [(g[0] as f32 + 0.5) * GRAIN, y as f32 + 0.5 + GRAIN / 2., z];
        (w.floor.cut_backing_stuff(x, y, side, along, z) == Some(Stuff::Granite)
            && w.floor.stands_at(at).is_some_and(|(p, _)| p.of == Stuff::Granite)).then_some((at, along))
    }).collect();
    spots.sort_by(|(a, _), (b, _)| (a[0] - x as f32 - 0.5).abs().against(&(b[0] - x as f32 - 0.5).abs()).then(a[2].against(&b[2])));
    let (at, along) = spots[0];
    let mut w = World::resume(&w.save_exact()).unwrap();
    assert_eq!(w.floor.rock_at(at[0], at[1], at[2]), Stuff::Granite);
    assert_eq!(w.floor.stands_at(at).unwrap().0.of, Stuff::Granite);
    let chip = Chip { side: side as u8, h: at[2], along, r: 2. * GRAIN };
    let mut direct = w.clone();
    assert!(direct.wall_grains(x, y, chip)[Stuff::Granite as usize] > 0);
    assert!(direct.floor.stands_at(at).is_none());
    assert!(World::resume(&direct.save_exact()).unwrap().floor.stands_at(at).is_none());

    w.mobs.clear();
    w.lab_stand(at[0], y as f32 - 0.6);
    w.lab_pick();
    let before = w.floor.clone();
    let ground = w.floor.ground_at(x as f32 + 0.5, y as f32 - 0.5);
    let aim = Input { aim: Some(std::f32::consts::FRAC_PI_2),
        pitch: (at[2] - ground - crate::tuning::EYE_H).arctangent2(y as f32 - w.player.y), ..Default::default() };
    w.step(&Input { attack: true, ..aim });
    for _ in 0..60 { w.step(&aim); }
    let freshly_cut = w.floor.walls.removed_at(x, y).iter().filter(|g| before.walls.removed_at(x, y).binary_search(g).is_err()).any(|g| {
        before.stands_at(g.map(|v| (v as f32 + 0.5) * GRAIN)).is_some_and(|(p, _)| p.of == Stuff::Granite)
    });
    assert!(freshly_cut, "a live pick swing at {at:?} from ({}, {}, {}) with pitch {} removes some of the granite behind the opening", w.player.x, w.player.y, w.player.z, aim.pitch);
}

#[test]
fn two_beds_of_a_generated_backing_keep_their_own_grains() {
    let (x, y, side) = (84, 97, 3);
    let w = World::lab_on(Floor::generate(7, 2, Default::default()));
    let floor = &w.floor;
    let tile = (y * floor.w + x) as usize;
    let whole = Yard::whole(floor).reach(x, y).to_vec();
    assert_eq!(whole, bond::stones(floor, x, y), "both wall layouts expose the same geology");
    let mut laid = floor.clone();
    laid.walls.plots[tile].way = laid.walls.plots[tile].style();
    let volume = |stones: &[bond::Stone]| stones.iter().map(|s| s.volume()).sum::<i32>();
    assert_eq!(volume(&whole), volume(&bond::stones(&laid, x, y)), "the strata replace the old volume exactly");

    let mut w = World::resume(&w.save_exact()).unwrap();
    let mut cuts = Vec::new();
    for of in [Stuff::Slate, Stuff::Coal] {
        let (at, chip) = w.floor.walls.removed_at(x, y).iter().filter(|g| g[1] == y * TILE).find_map(|g| {
            let at = [(g[0] as f32 + 0.5) * GRAIN, y as f32 + 0.5 + GRAIN / 2., (g[2] as f32 + 0.5) * GRAIN];
            let along = (g[0].rem_euclid(TILE) as f32 + 0.5) * GRAIN;
            let seen = w.floor.cut_backing_stuff(x, y, side, along, at[2]);
            let stands = w.floor.stands_at(at).is_some_and(|(p, _)| p.kind == crate::pieces::Kind::Rock && p.of == of);
            (seen == Some(of) && stands).then_some((at, Chip { side: side as u8, h: at[2], along, r: GRAIN / 2. }))
        }).unwrap_or_else(|| panic!("The generated tear must expose {of:?}"));
        assert_eq!(w.floor.rock_at(at[0], at[1], at[2]), of);
        let radius = GRAIN / 4.;
        let in_box = w.floor.stands_in(at.map(|v| v - radius), at.map(|v| v + radius), false);
        assert!(in_box.pieces.iter().any(|p| p.holds(at) && p.of == of));
        assert_eq!(w.wall_grains(x, y, chip)[of as usize], 1, "one grain of {of:?} comes out");
        assert!(w.floor.stands_at(at).is_none());
        cuts.push(at);
    }
    let back = World::resume(&w.save_exact()).unwrap();
    assert!(cuts.into_iter().all(|at| back.floor.stands_at(at).is_none()));
}

#[test]
fn connected_masonry_can_open_without_a_room_permission() {
    let mut w = World::new(0, crate::data::Delver::ALL[0]).with_breaks();
    let f = &w.floor;
    let faces: Vec<_> = (2..f.h - 2).flat_map(|y| (2..f.w - 2).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let i = (y * f.w + x) as usize;
            if f.tiles[i] != Tile::Wall || f.door_at[i] >= 0 || f.lining_at(i).is_some()
                || f.walls.plots[i].is != Is::Wall || f.walls.may[i].is_some()
                || w.secrets.hollows.iter().any(|h| !h.open && h.beside(x, y)) { return None; }
            let mut sides = SIDES.iter().enumerate().filter_map(|(side, (dx, dy))| {
                let j = ((y + dy) * f.w + x + dx) as usize;
                (f.tiles[j].open() && f.flags[j] & SOLID == 0).then_some((side as u8, f.ground[j]))
            });
            let (side, ground) = sides.next()?;
            sides.next().is_none().then_some((x, y, side, ground))
        }).collect();
    let (x, y, ground) = faces.into_iter().find_map(|(x, y, side, ground)| {
        assert!(w.grain_wall(x, y));
        let bite = w.wall_grains(x, y, Chip { side, along: 0.5, h: ground + 1., r: 4. * GRAIN });
        (bite.iter().sum::<u32>() > 0).then_some((x, y, ground))
    }).expect("a chip in a generated wall outside the room allowlist");
    let i = (y * w.floor.w + x) as usize;
    assert!(!w.floor.tiles[i].open());
    let n = w.wall_laid(x, y);
    let low = ((ground + STEP + 0.05) / GRAIN).floor() as i32;
    let high = ((ground + HEAD) / GRAIN).ceil() as i32;
    let cuts: Vec<_> = (x * TILE..(x + 1) * TILE).flat_map(|a| {
        (y * TILE..(y + 1) * TILE).flat_map(move |b| (low..high).map(move |z| [a, b, z]))
    }).collect();
    let removed = w.floor.walls.removed.entry(i as u32).or_default();
    removed.extend(cuts);
    removed.sort_unstable();
    removed.dedup();
    w.wall_cut_space(n);
    assert!(w.floor.tiles[i].open());
    let back = World::resume(&w.save_exact()).unwrap();
    assert!(back.floor.tiles[i].open());
    assert_eq!(back.floor.walls.removed_at(x, y), w.floor.walls.removed_at(x, y));
}

#[test]
fn a_grain_wide_hole_lets_sight_through_but_keeps_the_wall() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (x, y) = (7, 8);
    w.wall_laid(x, y);
    let row = y * TILE + TILE / 3;
    let high = TILE + TILE / 3;
    let middle = |g| (g as f32 + 0.5) * GRAIN;
    let (a, b) = ((x as f32 - 0.5, middle(row), middle(high)), (x as f32 + 1.5, middle(row), middle(high)));
    let sees = |w: &World| crate::nav::sees(&w.floor, a, b, false) && crate::nav::sees(&w.floor, b, a, false);
    let near = |w: &World, from: (f32, f32, f32), face| stops(&w.floor, from.0, from.1, from.2, 0., face, 2.).map(|hit| hit.0);
    assert!(!crate::nav::sees(&w.floor, a, b, false));
    let middle_grain = x * TILE + TILE / 2;
    let tile = (y * w.floor.w + x) as u32;
    let cuts: Vec<_> = (x * TILE..(x + 1) * TILE).filter(|&g| g != middle_grain).map(|g| [g, row, high]).collect();
    w.floor.walls.removed.insert(tile, cuts);
    assert_eq!(near(&w, a, 0.), Some(middle_grain as f32 * GRAIN - a.0));
    let tail = (middle_grain + 1) as f32 * GRAIN;
    assert!((near(&w, b, std::f32::consts::PI).unwrap() - (b.0 - tail)).abs() < 1e-5);
    assert!(!crate::nav::sees(&w.floor, a, b, false));
    let cuts = w.floor.walls.removed.get_mut(&tile).unwrap();
    cuts.insert(TILE as usize / 2, [middle_grain, row, high]);
    let kept = World::save_unpack(&w.save_pack()).0.expect("the open grain row survives a save");
    for w in [&w, &kept] {
        assert!(sees(w), "both sides can see through the same slit");
        assert!(near(w, a, 0.).is_none());
        let beside = (a.1 + GRAIN, b.1 + GRAIN);
        assert!(!crate::nav::sees(&w.floor, (a.0, beside.0, a.2), (b.0, beside.1, b.2), false));
        assert!(!w.floor.tile(x as f32 + 0.5, y as f32 + 0.5).open(), "a slit is no way for feet");
    }
}

#[test]
fn a_physical_cut_does_not_pay_again_for_a_saved_dent() {
    let (x, y) = (7, 8);
    let chip = Chip { side: 2, along: 0.5, h: 1.5, r: 0.25 };
    let mut clean = World::lab_walls(5, Biome::Stone, 1);
    let mut marked = World::lab_walls(5, Biome::Stone, 1);
    assert!(marked.building.mark(x, y, chip) > 0.);
    let clean_spoil: u32 = clean.wall_grains(x, y, chip).iter().sum();
    let marked_spoil: u32 = marked.wall_grains(x, y, chip).iter().sum();
    assert!(clean_spoil > 0 && marked_spoil < clean_spoil);
    assert_eq!(clean.floor.walls.removed, marked.floor.walls.removed);
}

#[test]
fn a_grain_cut_stops_at_iron_in_front_of_stone() {
    let (x, y) = (7, 8);
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let n = w.wall_laid(x, y);
    let all = w.wall_into(n);
    let edge = x * TILE;
    let (along, h, n, k, of) = (1..2 * TILE).find_map(|z| (1..TILE - 1).find_map(|a| {
        let grain = |d| World::grain_block(&w.floor.walls, &all, [edge + d, y * TILE + a, z]);
        let (of, n, k) = grain(0)?;
        (1..TILE).any(|d| grain(d).is_some_and(|(back, j, l)| {
            (j, l) != (n, k) && crate::crumbs::settles_as(back).is_some()
        })).then_some((a, z, n, k, of))
    })).expect("stone stands on two courses through this wall");
    let chip = Chip { side: 2, along: (along as f32 + 0.5) / TILE as f32, h: (h as f32 + 0.5) * GRAIN, r: 0.1 };
    w.floor.walls.of[n].blocks[k].of = Stuff::Iron;
    assert_eq!(w.wall_grains(x, y, chip).iter().sum::<u32>(), 0);
    assert!(w.floor.walls.removed.is_empty(), "iron keeps the stone it covers");
    w.floor.walls.of[n].blocks[k].of = of;
    assert!(w.wall_grains(x, y, chip).iter().sum::<u32>() > 0);
}

#[test]
fn a_recess_in_stone_gives_the_weapon_room() {
    use crate::tuning::{EYE_H, contact::{HAND_DROP, HAND_ROOM}};
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (x, y) = (7, 8);
    w.wall_laid(x, y);
    w.lab_stand(6.7, 8.5);
    w.player.face = 0.;
    let near = w.weapon_clearance([true; 2]);
    assert!(near.into_iter().all(|d| d < HAND_ROOM * 0.5), "a solid wall tucks both hands: {near:?}");
    let high = ((w.player.z + EYE_H - HAND_DROP) / GRAIN).floor() as i32;
    let tile = (y * w.floor.w + x) as u32;
    let mut cuts = vec![];
    for gx in x * TILE..x * TILE + 16 {
        for gy in y * TILE + 1..(y + 1) * TILE - 1 { cuts.push([gx, gy, high]); }
    }
    w.floor.walls.removed.insert(tile, cuts);
    assert_eq!(w.weapon_clearance([true; 2]), [HAND_ROOM; 2]);
    assert!(!w.floor.tile(7.5, 8.5).open(), "a recess for a weapon is still a wall to feet");
}

#[test]
fn a_ball_and_an_arrow_can_cross_a_slit_in_stone() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (x, y) = (7, 8);
    w.wall_laid(x, y);
    let row = y * TILE + TILE / 2;
    let high = ((crate::tuning::EYE_H - 0.1) / GRAIN).floor() as i32;
    let tile = (y * w.floor.w + x) as u32;
    let mut cuts = vec![];
    for gx in x * TILE..(x + 1) * TILE {
        for gy in row - 2..=row + 2 { for gz in high - 2..=high + 2 { cuts.push([gx, gy, gz]); } }
    }
    w.floor.walls.removed.insert(tile, cuts);
    let kept = World::save_unpack(&w.save_pack()).0.expect("a slit in stone saves");
    for weapon in [crate::Weapon::Pistol, crate::Weapon::Bow, crate::Weapon::Crossbow] {
        for (mut w, open) in [(w.clone(), false), (kept.clone(), true)] {
            let y = (row as f32 + if open { 0.5 } else { 8.5 }) * GRAIN;
            w.lab_stand(6.5, y);
            // A little to the side: an arrow that has fallen so far goes between his bones, and touches none of them.
            w.lab_guard(8.7, y - 0.07, false);
            w.mobs[0].set(crate::Mode::Stagger);
            w.mobs[0].timer = 10.;
            w.player.weapons.push(weapon);
            w.equip(weapon);
            w.player.arms.arrows = 2;
            // The bolt starts seated so this comparison measures the shot, not the loading stroke.
            if weapon == crate::Weapon::Crossbow { w.player.arms.draw = 1.; }
            // It comes off the back before a finger is on it.
            while w.time < w.player.ready_at { w.step(&crate::Input { aim: Some(0.), ..Default::default() }); }
            let ray = crate::nav::shot(&w.floor, (6.5, y, crate::tuning::EYE_H - 0.1), (1., 0., 0.), 2.);
            assert_eq!(ray.wall == 2., open, "stone contact at {} on the lane for {weapon:?}", ray.wall);
            for step in 0..100 {
                w.step(&crate::Input { attack: step == 30 || weapon == crate::Weapon::Bow && (30..72).contains(&step), aim: Some(0.), ..Default::default() });
                let done = if weapon != crate::Weapon::Pistol { w.player.arms.arrows < 2 && w.shafts().is_empty() }
                    else { w.events.iter().any(|e| e.kind == crate::Ev::Shoot) };
                if done { break; }
            }
            let fired = if weapon != crate::Weapon::Pistol { w.player.arms.arrows < 2 && w.shafts().is_empty() }
                else { w.events.iter().any(|e| e.kind == crate::Ev::Shoot) };
            assert!(fired, "{weapon:?} flies and stops");
            let hits: Vec<_> = w.events.iter().filter(|e| e.kind == crate::Ev::Hit).map(|e| e.n).collect();
            assert_eq!(!hits.is_empty(), open, "{weapon:?}, open {open}, hits {hits:?}");
        }
    }
}

#[test]
fn a_chip_at_a_joint_takes_away_contact_from_both_stones() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (x, y) = (7, 8);
    let at = [x * TILE, y * TILE + TILE / 3, 0];
    let page = w.wall_laid(x, y);
    let all = w.wall_into(page);
    let at_face = |b: &Into| (0..2).all(|i| (b.from[i] as i32..b.to[i] as i32).contains(&at[i]));
    let (n, k, low) = *all.iter().find(|(_, _, b)| at_face(b) && b.from[2] == 0).unwrap();
    let (m, j, high) = *all.iter().find(|(_, _, b)| at_face(b) && b.from[2] == low.to[2]).unwrap();
    let at_tie = |w: &World, n: usize, k: usize, m: usize, j: usize, side: usize| {
        let (a, b) = (&w.floor.walls.of[n], &w.floor.walls.of[m]);
        a.blocks[k].ties.iter().position(|t| t.side as usize == side && t.to == ((b.x - a.x) as i8, (b.y - a.y) as i8, b.blocks[j].key)).unwrap()
    };
    let up = at_tie(&w, n, k, m, j, UP);
    let down = at_tie(&w, m, j, n, k, DOWN);
    let area = |w: &World| (w.floor.walls.of[n].blocks[k].ties[up].area, w.floor.walls.of[m].blocks[j].ties[down].area);
    let old = area(&w);
    let seam = low.to[2] as i32;
    let chip = Chip { side: 2, along: 1. / 3., h: (seam as f32 + 0.5) * GRAIN, r: 0.18 };
    w.wall_grains(x, y, chip);
    let mut empty = 0;
    let mut both = 0;
    let across = low.from[0].larger(high.from[0]) as i32..low.to[0].smaller(high.to[0]) as i32;
    let along = low.from[1].larger(high.from[1]) as i32..low.to[1].smaller(high.to[1]) as i32;
    for x in across.clone() {
        for y in along.clone() {
            let a = w.floor.walls.grain_out([x, y, seam - 1]);
            let b = w.floor.walls.grain_out([x, y, seam]);
            empty += u16::from(a || b);
            both += u16::from(a && b);
        }
    }
    assert!(both > 0 && empty < old.0, "the chip takes grains from both stones and leaves support around it");
    let remains = (old.0 - empty, old.1 - empty);
    assert_eq!(area(&w), remains);
    let restored = World::save_unpack(&w.save_pack()).0.expect("the exposed joint saves");
    assert_eq!(area(&restored), remains);
    // A save with the old contact area recovers it from the cuts too.
    w.floor.walls.of[n].blocks[k].ties[up].area = old.0;
    w.floor.walls.of[m].blocks[j].ties[down].area = old.1;
    let mut restored = World::save_unpack(&w.save_pack()).0.expect("the earlier wall save still reads");
    assert_eq!(area(&restored), remains);
    for x in across { for y in along.clone() {
        let tile = (y.div_euclid(TILE) * restored.floor.w + x.div_euclid(TILE)) as u32;
        let cuts = restored.floor.walls.removed.entry(tile).or_default();
        let grain = [x, y, seam - 1];
        if let Err(at) = cuts.binary_search(&grain) { cuts.insert(at, grain); }
    } }
    restored.wall_cut_ties(n, k, 1 << UP);
    assert_eq!(area(&restored), (0, 0), "the two stones share no contact after the last grain is cut");
    assert!(matches!(restored.floor.walls.stood(&restored.floor.walls.of[n].blocks[k].ties[up], (m as u16, j as u16)), Next::Nothing));
    assert!(restored.floor.walls.of[n].blocks[k].ties.iter().any(|t| t.side as usize == DOWN && !t.cut()), "the foot can still carry");
}

#[test]
fn a_wall_crumbles_where_the_blow_lands_and_keeps_its_spoil() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (x, y) = (7, 8);
    let n = w.wall_laid(x, y);
    let tile = w.floor.idx(x as f32 + 0.5, y as f32 + 0.5);
    let ground = w.floor.ground[tile];
    let parts: Vec<_> = w.wall_into(n).into_iter().filter(|(_, _, b)| b.deep(x, y) > TOOTH && in_the_way(b.span(), ground)).collect();
    let fitting = parts.iter().find(|(_, _, b)| (y * TILE..y * TILE + TILE).contains(&(b.from[1] as i32))
        && b.from[0] as i32 <= x * TILE + TOOTH && b.span().0 < ground + 0.6).unwrap();
    let (a, b) = (fitting.2.from.map(i32::from), fitting.2.to.map(i32::from));
    let h = (a[2] + b[2]) as f32 * GRAIN * 0.5;
    let along = (a[1] + b[1]) as f32 * GRAIN * 0.5 - y as f32;
    w.wall_grains(x, y, crate::building::Chip { side: 2, along, h, r: 0.18 });
    let (near, key, _) = *fitting;
    let contact = V(x as f32, y as f32 + along, h);
    let force = 8.;
    let spoil = crate::crumbs::settles_as(Stuff::Stone).unwrap();
    let was = w.pools.all_of(spoil);
    w.floor.open_up(x, y, 0, ground);
    let mut high = w.clone();
    let mut soft = w.clone();
    w.wall_bursts(x, y, (1, 0), contact, force);
    high.wall_bursts(x, y, (1, 0), contact + V(0., 0., 1.5), force);
    soft.wall_bursts(x, y, (1, 0), contact, 0.25 * force);
    assert!(!w.floor.walls.of[near].blocks[key].there && high.floor.walls.of[near].blocks[key].there,
        "the same stone crumbles only when the blow is close enough");
    assert!(soft.floor.walls.of[near].blocks[key].there, "the weaker blow leaves the stone in pieces rather than grains");
    let (mut all, mut missing) = (0., 0);
    for (n, k, _) in parts {
        let b = &w.floor.walls.of[n].blocks[k];
        if b.there || crate::crumbs::settles_as(b.of) != Some(spoil) { continue; }
        all += b.volume();
        missing += w.floor.walls.cuts_in((b.from.map(i32::from), b.to.map(i32::from))).len();
    }
    assert!(missing > 0, "the crumbling stone has a chip already");
    let expect = crate::sands::whole((all - missing as f32) * crate::crumbs::BIT);
    // Some of it is in the air yet.
    let hangs = w.smoke.billows.iter().filter(|b| b.stuff() == Stuff::Stone).map(|b| b.holds).sum::<f32>() * crate::tuning::gas::DUST_GRAINS * crate::crumbs::BIT;
    let got = w.pools.all_of(spoil) - was + hangs;
    assert!((got - expect).abs() < 0.01, "the remaining courses make {expect} cells of spoil, got {got}");
    let back = World::save_unpack(&w.save_pack()).0.expect("the spoil survives reload");
    assert_eq!(back.pools.all_of(spoil), w.pools.all_of(spoil));
}

#[test]
fn a_stone_that_cannot_fit_among_rubble_keeps_its_uncut_grains() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (x, y) = (7, 8);
    let n = w.wall_laid(x, y);
    let mut b = w.floor.walls.of[n].blocks.iter().find(|b| b.of == Stuff::Stone).unwrap().clone();
    (b.sound, b.shove) = (0., (2., 0.));
    let [a, d, _] = b.mid();
    let (lo, hi) = (b.from.map(i32::from), b.to.map(i32::from));
    let cut = [lo[0], lo[1], lo[2]];
    let tile = w.floor.idx(a, d);
    let cut_tile = (cut[1].div_euclid(TILE) * w.floor.w + cut[0].div_euclid(TILE)) as u32;
    w.floor.walls.removed.insert(cut_tile, vec![cut]);
    w.floor.open_up(a.floor() as i32, d.floor() as i32, 0, w.floor.ground[tile]);
    let mut crowded = 0;
    while (crowded as f32) < HEAP * WHOLE {
        let before = w.lost.len();
        w.lab_piece(gem_matter::Figure::Block, a, d, 0.1);
        assert!(w.lost.len() > before);
        crowded += w.lost[before..].iter().map(|l| l.body.left).sum::<u32>();
    }
    let bodies = w.lost.len();
    let gravel = crate::crumbs::settles_as(b.of).unwrap();
    let was = w.pools.all_of(gravel);
    w.wall_drops(&b, (a, d), [0, 1, 2].map(|k| hi[k] - lo[k]));
    let want = crate::sands::whole((b.volume() - 1.) * crate::crumbs::BIT);
    assert!((w.pools.all_of(gravel) - was - want).abs() < 0.01, "expected {want} cells of spoil");
    assert_eq!(w.lost.len(), bodies, "the rubble pile still limits the number of loose bodies");
}

#[test]
fn a_stone_broken_by_impact_leaves_smaller_moving_pieces() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let n = w.wall_laid(7, 8);
    let mut b = w.floor.walls.of[n].blocks.iter().filter(|b| b.of == Stuff::Stone && b.volume() < HEAP * WHOLE)
        .max_by(|a, b| a.volume().against(&b.volume())).unwrap().clone();
    let [x, y, _] = b.mid();
    w.floor.open_up(x.floor() as i32, y.floor() as i32, 0, 0.);
    let size = [0, 1, 2].map(|k| (b.to[k] - b.from[k]) as i32);
    let mut fell = w.clone();
    fell.wall_drops(&b, (x, y), size);
    assert_eq!(fell.lost.len(), 1, "support alone releases the stone");
    b.sound = 0.;
    b.shove = (2., 0.);
    w.wall_drops(&b, (x, y), size);
    w.lost_step();
    assert!(w.lost.len() >= 2, "the impact should release several pieces");
    assert!(w.lost.iter().all(|l| l.body.left < fell.lost[0].body.left && !l.rests));
    assert!(w.lost.windows(2).any(|p| p[0].v != p[1].v), "pieces fly apart");
}

#[test]
fn a_pick_recovers_the_actual_gem_grains_cut_from_a_cave() {
    let mut w = World::lab_on(Floor::generate(23, 2, Options::default()));
    let at = [96. + GRAIN * 0.5, 76. + 8.5 * GRAIN, 30.5 * GRAIN];
    let (wall, row) = (96, 76);
    assert!(w.floor.wild(wall - 1, row) && w.wall_gives(wall, row));
    assert_eq!(w.floor.stands_at(at).unwrap().0.of, Stuff::Gem);
    assert_eq!(w.floor.shows_at(95.95, at[1], at[2], (-1, 0)), Stuff::Gem);
    assert!(w.floor.things.iter().all(|t| t.kind != ThingKind::Ore || (t.x - at[0]).hypotenuse(t.y - at[1]) > 2.));
    let [x, y, z] = at;
    let (stand, edge) = (x.floor() - 0.6, x.floor());
    w.mobs.clear();
    w.lab_stand(stand, y);
    w.lab_pick();
    w.player.ready_at = 0.;
    let before = w.floor.clone();
    let mut full = w.clone();
    let dust = crate::ether::Grain::dust(stand, y, 0.1, (0., 0., 0.), Stuff::Stone, [100; 3]);
    full.grains.resize(crate::tuning::ether::GRAINS_MAX / 2, dust);
    let chip = Chip { side: 2, along: y - y.floor(), h: z, r: 0.18 };
    assert_eq!(full.wall_grains(x.floor() as i32, y.floor() as i32, chip)[Stuff::Gem as usize], 0);
    assert_eq!(full.floor.stands_at(at).unwrap().0.of, Stuff::Gem, "a full grain budget leaves the seam in the rock");
    let stock = |w: &World| w.player.craft.store.of(Stuff::Gem) as usize;
    let loose = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Gem && g.stays()).count();
    let (initial, on_floor) = (stock(&w), loose(&w));
    let aim = Input { aim: Some(0.), pitch: (z - w.player.z - crate::tuning::EYE_H).arctangent2(edge - stand), ..Default::default() };
    w.step(&Input { attack: true, ..aim });
    for _ in 0..60 {
        if !w.floor.walls.removed.is_empty() { break; }
        w.step(&aim);
    }
    let cut = w.floor.walls.removed.values().flat_map(|cuts| cuts.iter()).filter(|g| {
        before.stands_at(g.map(|v| (v as f32 + 0.5) * GRAIN)).is_some_and(|(p, _)| p.of == Stuff::Gem)
    }).count();
    assert!(cut > crate::tuning::building::CHIPS_FLY as usize, "seed {}, depth {}, at {at:?}: cut {cut} gems", w.seed, w.depth);
    assert!(w.floor.stands_at(at).is_none());
    assert_eq!(loose(&w), on_floor + cut);
    let mut back = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!(loose(&back), loose(&w));
    let want = initial + cut + on_floor;
    let counts = |world: &World| world.grains.iter().filter(|g| g.stuff == Stuff::Gem).count();
    let remaining = |world: &World| world.grains.iter().filter(|g| g.stuff == Stuff::Gem).copied().collect::<Vec<_>>();
    for world in [&mut w, &mut back] {
        for k in 0..420 {
            let face = if k >= 150 {
                world.grains.iter().filter(|g| g.stuff == Stuff::Gem && g.stays())
                    .min_by(|a, b| {
                        let d = |g: &crate::ether::Grain| (g.x - world.player.x).hypotenuse(g.y - world.player.y);
                        d(a).against(&d(b))
                    }).map_or(0., |g| (g.y - world.player.y).arctangent2(g.x - world.player.x))
            } else { 0. };
            world.step(&Input { aim: Some(face), ..aim });
            assert_eq!(stock(world) + counts(world), want, "step {k}, seed {}: gemstone escaped the cut ledger", world.seed);
            if stock(world) == want { break; }
        }
        assert_eq!(stock(world), want, "seed {}, depth {}, cut {cut}: grains still on the floor or in flight: {:?}", world.seed, world.depth, remaining(world));
        assert!(world.floor.stands_at(at).is_none());
    }
    assert_eq!(back.floor.walls.removed, w.floor.walls.removed);
    let recovered = World::resume(&back.save_exact()).expect("the collected material is saved in the pack");
    assert_eq!(stock(&recovered), want);
    assert_eq!(counts(&recovered), 0);
    println!("seed {}, depth {}, at {at:?}: kept and collected all {cut} gemstone grains", w.seed, w.depth);
}
