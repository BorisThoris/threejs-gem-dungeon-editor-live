//! What grows on open ground, blade by blade. How high it all is belongs to the tile (`green`); which blades there are and where follows
//! from the tile alone, and what is kept is only which of them somebody has cut or trodden flat. A blade reaches as far as the arm
//! that swings it, a foot presses down what is under it, and the head of a flower flies off in its own colour.

use crate::ether::Grain;
use crate::green::{Sort, Tuft};
use crate::state::*;
use crate::tuning::green::*;
use gem_matter::Stuff;
use gem_matter::same::Same;

/// So many blades to a tile at most, and then as many flowers in a drift: together the bits there are.
pub const BLADES: u32 = 34;
pub const HEADS: u32 = 30;
/// Flowers that stand among the grass by ones and twos, a kind to a patch.
const PETALS: [[u8; 3]; 5] = [[236, 232, 214], [240, 200, 74], [214, 84, 92], [142, 120, 214], [236, 232, 214]];
/// The flowers of a meadow that lies in drifts (`garden`): ox-eyes, buttercups, poppies, cornflowers; their colour and
/// how wide they are.
pub const DRIFTS: [([u8; 3], u8); crate::tuning::garden::DRIFTS as usize] = [([236, 232, 214], 62), ([240, 194, 52], 50), ([204, 48, 38], 66), ([88, 102, 214], 56)];

/// The dice of one blade.
pub fn hash(x: i32, y: i32, k: u32) -> u32 { let h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ k.wrapping_mul(0xc2b2_ae35); let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); let h = (h ^ h >> 12).wrapping_mul(0x297a_2d39); h ^ h >> 15 }
/// Those of the blade or the flower that has this bit.
pub fn dice(x: i32, y: i32, bit: u32) -> u32 { hash(x, y, if bit < BLADES { bit } else { 500 + bit - BLADES }) }
/// Where on its tile it stands.
pub fn stands(h: u32) -> (f32, f32) { ((h & 255) as f32 / 255., (h >> 8 & 255) as f32 / 255.) }
/// How many blades there are to a tile of a sort.
pub fn most(s: Sort) -> u32 { match s { Sort::Bare => 0, Sort::Fern => 16, Sort::Reed => 24, _ => BLADES } }
/// Which flower is on a blade of a tile where no drift is, if one is.
pub fn petal(x: i32, y: i32, bit: u32) -> Option<[u8; 3]> {
    (bit < BLADES && bit % 4 == 1).then(|| PETALS[(hash(x.div_euclid(3), y.div_euclid(3), 77) as usize + (dice(x, y, bit) >> 28) as usize / 13) % PETALS.len()])
}

/// A tile where somebody has been: a bit for each blade that is cut, and for each that lies flat.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Touched { pub tile: u32, pub cut: u64, pub flat: u64 }
crate::pack::pack!(Touched { tile, cut, flat });

/// All that grow on one, `drift`: which flowers and how thick.
pub fn all(t: &Tuft, drift: Option<(u8, f32)>) -> u64 {
    let heads = if t.sort == Sort::Flowers { drift.map_or(0, |d| (HEADS as f32 * d.1).ceil().clamp(0., HEADS as f32) as u32) } else { 0 };
    ((1u64 << most(t.sort)) - 1) | ((1u64 << heads) - 1) << BLADES
}

impl World {
    pub fn touched(&self, tile: usize) -> Touched { self.green.touched.binary_search_by_key(&(tile as u32), |t| t.tile).map_or(Touched { tile: tile as u32, ..Default::default() }, |k| self.green.touched[k]) }
    fn touch(&mut self, to: Touched) {
        let all = &mut self.green.touched;
        match all.binary_search_by_key(&to.tile, |t| t.tile) {
            Ok(k) if to.cut | to.flat == 0 => { all.remove(k); }
            Ok(k) => all[k] = to,
            Err(_) if to.cut | to.flat == 0 => return,
            Err(k) => all.insert(k, to),
        }
        self.green.rev += 1;
    }
    /// The whole tile is short, whatever was cut in it before.
    pub(crate) fn blades_gone(&mut self, tile: usize) { if !self.green.touched.is_empty() { self.touch(Touched { tile: tile as u32, ..Default::default() }); } }
    fn blades_on(&self, tile: usize) -> u64 { let w = self.floor.w; all(&self.green.tufts[tile], self.floor.drift(tile as i32 % w, tile as i32 / w)) }
    /// How high what stands on a tile is on the whole, when some of it is cut and some lies.
    pub(crate) fn blades_mean(&self, tile: usize, t: &Tuft) -> f32 {
        let is = self.touched(tile);
        if is.cut | is.flat == 0 || t.high <= STUBBLE { return t.high; }
        let there = self.blades_on(tile);
        let low = ((is.cut | is.flat) & there).count_ones() as f32 / there.count_ones().max(1) as f32;
        STUBBLE * low + t.high * (1. - low)
    }
    /// A blade goes over a tile: whatever `reached` says it meets is cut. Says which share of what grew there it was.
    pub(crate) fn blades_cut(&mut self, tile: usize, reached: impl Fn(f32, f32) -> bool) -> f32 {
        let (tx, ty) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let (t, was, there) = (self.green.tufts[tile], self.touched(tile), self.blades_on(tile));
        let blooms = t.sort == Sort::Flowers && self.green_fresh(tx as f32 + 0.5, ty as f32 + 0.5) > 0.5;
        let drift = self.floor.drift(tx, ty);
        let (mut now, mut n) = (was, 0);
        for bit in (0..64).filter(|b| there >> b & 1 == 1 && was.cut >> b & 1 == 0) {
            let at = stands(dice(tx, ty, bit));
            let (x, y) = (tx as f32 + at.0, ty as f32 + at.1);
            if !reached(x, y) { continue; }
            now.cut |= 1 << bit;
            now.flat &= !(1 << bit);
            n += 1;
            // A head goes off whole. Of the grass one sees a blade here and there.
            let head = match drift { _ if !blooms => None, Some((k, _)) => (bit >= BLADES).then(|| DRIFTS[k as usize % DRIFTS.len()].0), None => petal(tx, ty, bit) };
            if let Some(rgb) = head.or((bit % 6 == 0).then(|| crate::green::leaf_rgb(t.sort))) {
                let a = crate::sky::dice(self.sim.beat, tile as u32, bit) * std::f32::consts::TAU;
                self.free(Grain::dust(x, y, 0.1 + 0.6 * t.high, (a.cosine() * 0.7, a.sine() * 0.7, 1.4), Stuff::Leaf, rgb));
            }
        }
        if n == 0 { return 0.; }
        if now.cut & there == there { self.green.tufts[tile].high = STUBBLE; self.blades_gone(tile); } else { self.touch(now); }
        self.green.rev += 1;
        n as f32 / there.count_ones() as f32
    }
    /// A foot comes down: what stands under it lies.
    pub(crate) fn blades_pressed(&mut self, x: f32, y: f32) {
        if self.green.tufts.is_empty() { return; }
        for (dx, dy) in [(0., 0.), (-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
            let (px, py) = (x + dx * FOOT, y + dy * FOOT);
            let (tx, ty) = (px.floor() as i32, py.floor() as i32);
            // Each tile the foot is on, once.
            if (dx, dy) != (0., 0.) && (tx, ty) == (x.floor() as i32, y.floor() as i32) || tx < 0 || ty < 0 || tx >= self.floor.w || ty >= self.floor.h { continue; }
            let tile = (ty * self.floor.w + tx) as usize;
            if self.green.tufts[tile].sort == Sort::Bare || self.green.tufts[tile].high <= STUBBLE { continue; }
            let (was, there) = (self.touched(tile), self.blades_on(tile));
            let under = (0..64).filter(|b| there >> b & 1 == 1).fold(0u64, |a, b| { let at = stands(dice(tx, ty, b)); let (u, v) = (tx as f32 + at.0 - x, ty as f32 + at.1 - y); if u * u + v * v < FOOT * FOOT { a | 1 << b } else { a } }) & !was.cut;
            if under & !was.flat != 0 { self.touch(Touched { flat: was.flat | under, ..was }); }
        }
    }
    /// A tile has its turn: what lay stands up again, and some of what was cut has grown. `fresh`: how well anything grows.
    pub(crate) fn blades_grow(&mut self, tile: usize, fresh: f32) {
        if self.green.touched.is_empty() { return; }
        let mut is = self.touched(tile);
        if is.cut | is.flat == 0 { return; }
        is.flat = 0;
        if fresh > 0.3 { for _ in 0..REGROWN { is.cut &= is.cut.wrapping_sub(1); } }
        self.touch(is);
    }
}
/// For a save that was read: tiles in their order, and none past the last.
pub(crate) fn sane(all: &[Touched], tiles: usize) -> bool { all.windows(2).all(|t| t[0].tile < t[1].tile) && all.last().is_none_or(|t| (t.tile as usize) < tiles) }
