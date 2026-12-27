//! What grows on open ground, blade by blade. How high it all is belongs to the tile (`green`); which blades there are and where follows
//! from the tile alone, and what is kept is only which of them somebody has cut, trodden, had out or burnt. A blade reaches as far as the arm
//! that swings it, a foot presses down what is under it, and the head of a flower flies off in its own colour.

use crate::ether::Grain;
use crate::green::{Sort, Tuft};
use crate::state::*;
use crate::tuning::green::*;
use gem_matter::Stuff;
use gem_matter::same::{Alike, Same};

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

/// A tile where somebody has been: a bit for each blade that is cut, for each that lies flat, for each that feet or a pick have had
/// out, and for each that fire has had.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Touched { pub tile: u32, pub cut: u64, pub flat: u64, pub gone: u64, pub black: u64 }
crate::pack::pack!(Touched { tile, cut, flat, gone, black });
impl Touched { fn whole(&self) -> bool { self.cut | self.flat | self.gone | self.black == 0 } }

/// Which sixteenths of a tile have for their nearest blade one of `bits`: how the ground under them looks.
fn cells(x: i32, y: i32, there: u64, bits: u64) -> u16 {
    if bits & there == 0 { return 0; }
    let at: Vec<(u32, (f32, f32))> = (0..BLADES).filter(|b| there >> b & 1 == 1).map(|b| (b, stands(dice(x, y, b)))).collect();
    (0..16).fold(0, |all, c| {
        let (u, v) = ((c % 4) as f32 * 0.25 + 0.125, (c / 4) as f32 * 0.25 + 0.125);
        let far = |p: &(u32, (f32, f32))| (p.1.0 - u) * (p.1.0 - u) + (p.1.1 - v) * (p.1.1 - v);
        let near = at.iter().fold(None, |a: Option<&(u32, (f32, f32))>, p| if a.is_none_or(|a| far(p) < far(a)) { Some(p) } else { a });
        if near.is_some_and(|p| bits >> p.0 & 1 == 1) { all | 1 << c } else { all }
    })
}
/// So many of them at most: the first come back first.
fn fewer(mut bits: u64, most: u32) -> u64 { while bits.count_ones() > most { bits &= bits - 1; } bits }

/// All that grow on one, `drift`: which flowers and how thick.
pub fn all(t: &Tuft, drift: Option<(u8, f32)>) -> u64 {
    let heads = if t.sort == Sort::Flowers { drift.map_or(0, |d| (HEADS as f32 * d.1).ceil().clamp(0., HEADS as f32) as u32) } else { 0 };
    ((1u64 << most(t.sort)) - 1) | ((1u64 << heads) - 1) << BLADES
}

impl World {
    pub fn touched(&self, tile: usize) -> Touched { self.green.touched.binary_search_by_key(&(tile as u32), |t| t.tile).map_or(Touched { tile: tile as u32, ..Default::default() }, |k| self.green.touched[k]) }
    /// Roots replanted in a marked bed bear heads again. Fire and the rest of the ground keep their marks.
    pub(crate) fn grow_reed_heads(&mut self, tile: usize, heads: u64) {
        let was = self.touched(tile);
        let ripe = heads & self.blades_on(tile) & was.gone & !was.black;
        if ripe != 0 { self.touch(Touched { gone: was.gone & !ripe, ..was }); }
    }

    fn touch(&mut self, to: Touched) {
        let i = to.tile as usize;
        let (x, y, there) = (i as i32 % self.floor.w, i as i32 / self.floor.w, self.blades_on(i));
        let was = self.touched(i);
        let t = &mut self.green.tufts[i];
        if was.gone != to.gone { t.bare = cells(x, y, there, to.gone); }
        if was.black != to.black { t.black = cells(x, y, there, to.black); }
        let all = &mut self.green.touched;
        match all.binary_search_by_key(&to.tile, |t| t.tile) {
            Ok(k) if to.whole() => { all.remove(k); }
            Ok(k) => all[k] = to,
            Err(_) if to.whole() => return,
            Err(k) => all.insert(k, to),
        }
        self.green.rev += 1;
    }
    fn blades_on(&self, tile: usize) -> u64 { let w = self.floor.w; all(&self.green.tufts[tile], self.floor.drift(tile as i32 % w, tile as i32 / w)) }
    /// How high what stands on a tile is on the whole, when some of it is cut, some lies and some is gone.
    pub(crate) fn blades_mean(&self, tile: usize, t: &Tuft) -> f32 {
        let (is, left) = (self.touched(tile), 1. - t.worn);
        let short = is.cut | is.flat | is.black | is.gone & self.shore_reed_heads(tile, t.sort);
        if short == 0 { return t.high * left; }
        let there = self.blades_on(tile);
        let low = (short & there).count_ones() as f32 / there.count_ones().max(1) as f32;
        (t.high.smaller(STUBBLE) * low + t.high * (1. - low)) * left
    }
    /// What still stands up of a tile.
    fn blades_up(&self, tile: usize) -> u64 { let is = self.touched(tile); self.blades_on(tile) & !(is.cut | is.gone | is.black) }
    /// Of `from` so many, those next to a point first.
    fn nearest(&self, tile: usize, from: u64, x: f32, y: f32, many: u32) -> u64 {
        let (tx, ty) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let mut all: Vec<(f32, u32)> = (0..64).filter(|b| from >> b & 1 == 1).map(|b| { let p = stands(dice(tx, ty, b)); let (u, v) = (tx as f32 + p.0 - x, ty as f32 + p.1 - y); (u * u + v * v, b) }).collect();
        all.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        all.iter().take(many as usize).fold(0, |a, b| a | 1 << b.1)
    }
    /// As many are out as the tile is worn, and those went first that are next to where the foot or the pick came down.
    pub(crate) fn blades_worn(&mut self, tile: usize, x: f32, y: f32) {
        let (is, there) = (self.touched(tile), self.blades_on(tile));
        let want = (there.count_ones() as f32 * self.green.tufts[tile].worn).round() as u32;
        let have = (is.gone & there).count_ones();
        if want <= have { return; }
        let out = self.nearest(tile, there & !is.gone, x, y, want - have);
        self.touch(Touched { gone: is.gone | out, cut: is.cut & !out, flat: is.flat & !out, black: is.black & !out, ..is });
    }
    /// Somebody has bitten off so great a share of what stands here, next to its mouth.
    pub(crate) fn blades_bitten(&mut self, tile: usize, x: f32, y: f32, share: f32) -> f32 {
        let (is, up, there) = (self.touched(tile), self.blades_up(tile), self.blades_on(tile).count_ones().max(1) as f32);
        let bite = self.nearest(tile, up, x, y, (there * share).ceil() as u32);
        if bite == 0 { return 0.; }
        self.touch(Touched { cut: is.cut | bite, flat: is.flat & !bite, ..is });
        bite.count_ones() as f32 / there
    }
    /// A fire is on this tile and goes on from blade to blade. What is mown does not take it.
    pub(crate) fn blades_catch(&mut self, tx: i32, ty: i32) {
        if self.green.tufts.is_empty() || tx < 0 || ty < 0 || tx >= self.floor.w || ty >= self.floor.h { return; }
        let tile = (ty * self.floor.w + tx) as usize;
        let (is, up) = (self.touched(tile), self.blades_up(tile));
        if up == 0 || self.green.tufts[tile].high <= STUBBLE { return; }
        let places = |x: i32, y: i32, bits: u64| -> Vec<(u32, f32, f32)> { (0..64).filter(|b| bits >> b & 1 == 1).map(|b| { let p = stands(dice(x, y, b)); (b, x as f32 + p.0, y as f32 + p.1) }).collect() };
        // It comes over from beside, and if it does not, it began here in the middle.
        let mut hot = places(tx, ty, is.black);
        if hot.is_empty() {
            for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let (x, y) = (tx + a, ty + b);
                if x >= 0 && y >= 0 && x < self.floor.w && y < self.floor.h { hot.extend(places(x, y, self.touched((y * self.floor.w + x) as usize).black)); }
            }
        }
        let mut now = places(tx, ty, up).iter().filter(|p| hot.iter().any(|h| (h.1 - p.1) * (h.1 - p.1) + (h.2 - p.2) * (h.2 - p.2) < LEAPS * LEAPS)).fold(0u64, |a, p| a | 1 << p.0);
        if now == 0 && is.black == 0 { now = self.nearest(tile, up, tx as f32 + 0.5, ty as f32 + 0.5, 1); }
        if now == 0 { return; }
        let black = is.black | now;
        self.touch(Touched { black, flat: is.flat & !now, ..is });
        // As much of it is burnt from now on, or it would be thought to have grown again while the fire is still at it.
        self.green.tufts[tile].burnt = black.count_ones() as f32 / self.blades_on(tile).count_ones().max(1) as f32;
    }
    /// A fire has burnt out here: all that stood is black, and what was short before is as it was.
    pub(crate) fn blades_burnt(&mut self, tile: usize) {
        let (is, up, there) = (self.touched(tile), self.blades_up(tile), self.blades_on(tile));
        let black = is.black | up;
        self.touch(Touched { black, flat: 0, ..is });
        self.green.tufts[tile].burnt = black.count_ones() as f32 / there.count_ones().max(1) as f32;
    }
    /// A blade goes over a tile: whatever `reached` says it meets is cut. Says which share of what grew there it was.
    pub(crate) fn blades_cut(&mut self, tile: usize, reached: impl Fn(f32, f32) -> bool) -> f32 {
        let (tx, ty) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let (t, was, there) = (self.green.tufts[tile], self.touched(tile), self.blades_on(tile));
        let blooms = t.sort == Sort::Flowers && self.green_fresh(tx as f32 + 0.5, ty as f32 + 0.5) > 0.5;
        let drift = self.floor.drift(tx, ty);
        let heads = self.shore_reed_heads(tile, t.sort);
        let harvest = heads != 0 && !self.sim.fist && self.player.edged();
        let (mut now, mut n) = (was, 0);
        for bit in (0..64).filter(|b| there >> b & 1 == 1 && (was.cut | was.gone | was.black) >> b & 1 == 0) {
            let at = stands(dice(tx, ty, bit));
            let (x, y) = (tx as f32 + at.0, ty as f32 + at.1);
            if !reached(x, y) { continue; }
            now.flat &= !(1 << bit);
            n += 1;
            if harvest && heads >> bit & 1 == 1 && self.drop_shore_reed(x, y, t.high) {
                now.gone |= 1 << bit;
                continue;
            }
            now.cut |= 1 << bit;
            // A head goes off whole. Of the grass one sees a blade here and there.
            let head = match drift { _ if !blooms => None, Some((k, _)) => (bit >= BLADES).then(|| DRIFTS[k as usize % DRIFTS.len()].0), None => petal(tx, ty, bit) };
            if let Some(rgb) = head.or((bit % 6 == 0).then(|| crate::green::leaf_rgb(t.sort))) {
                let a = crate::sky::dice(self.sim.beat, tile as u32, bit) * std::f32::consts::TAU;
                self.free(Grain::dust(x, y, 0.1 + 0.6 * t.high, (a.cosine() * 0.7, a.sine() * 0.7, 1.4), Stuff::Leaf, rgb));
            }
        }
        if n == 0 { return 0.; }
        // With none left standing the tile as a whole is short, and grows from there.
        if (now.cut | now.gone | now.black) & there == there { self.green.tufts[tile].high = STUBBLE; self.touch(Touched { cut: 0, flat: 0, ..now }); } else { self.touch(now); }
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
            let under = (0..64).filter(|b| there >> b & 1 == 1).fold(0u64, |a, b| { let at = stands(dice(tx, ty, b)); let (u, v) = (tx as f32 + at.0 - x, ty as f32 + at.1 - y); if u * u + v * v < FOOT * FOOT { a | 1 << b } else { a } }) & !(was.cut | was.gone | was.black);
            if under & !was.flat != 0 { self.touch(Touched { flat: was.flat | under, ..was }); }
            self.blades_worn(tile, x, y);
        }
    }
    /// A tile has its turn: what lay stands up again, and some of what was cut has grown. `fresh`: how well anything grows.
    pub(crate) fn blades_grow(&mut self, tile: usize, fresh: f32) {
        if self.green.touched.is_empty() { return; }
        let was = self.touched(tile);
        if was.whole() { return; }
        let (t, many) = (self.green.tufts[tile], self.blades_on(tile).count_ones() as f32);
        let harvested = was.gone & self.shore_reed_heads(tile, t.sort);
        let worn = ((many * t.worn).round() as u32).saturating_sub(harvested.count_ones());
        let mut is = Touched { flat: 0, gone: harvested | fewer(was.gone & !harvested, worn), black: fewer(was.black, (many * t.burnt).round() as u32), ..was };
        if fresh > 0.3 { is.cut = fewer(was.cut, was.cut.count_ones().saturating_sub(REGROWN)); }
        if is == was { return; }
        self.touch(is);
    }
}
/// For a save that was read: tiles in their order, and none past the last.
pub(crate) fn sane(all: &[Touched], tiles: usize) -> bool { all.windows(2).all(|t| t[0].tile < t[1].tile) && all.last().is_none_or(|t| (t.tile as usize) < tiles) }
