//! How high what is heaped (`heaps.rs`) lies over the ground, for feet, sight and shots. The cells hold how much there is; this is
//! the shape they make together, from corner to corner, as `render/heaps.rs` draws it. It is worked out anew a few times a second
//! while something slides, and lies with the floor in between: `Floor::ground_at` has it in it, and `bare_at` has not.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::heights::HEAD;
use crate::map::Floor;
use crate::state::*;
use crate::tuning::heaps::HIGH;
use crate::tuning::wet::CELLS;
use gem_matter::bank::stands_up;

/// Corners of cells in a tile, each way.
const SIDE: i32 = CELLS + 1;
/// Two cells whose ground differs by more than this have a ledge between them, and each heap ends at it.
const LEDGE: f32 = 0.2;
/// A line is looked at so often on its way, in tiles; and what lies no higher than that stops nothing.
const STEP: f32 = 0.1;
/// So many beats go by between two looks.
const LOOKS: u32 = 5;

/// The tiles something is heaped on, in order, and how high it is at each corner of their cells; and what that was made of.
#[derive(Clone, Default, Debug)]
pub struct Mounds { lie: Vec<(u32, [f32; (SIDE * SIDE) as usize])>, sum: u32 }
crate::pack::pack!(Mounds { lie, sum });
impl Mounds {
    pub(crate) fn none(&self) -> bool { self.lie.is_empty() }
    fn tile(&self, i: usize) -> Option<&[f32; (SIDE * SIDE) as usize]> { self.lie.binary_search_by_key(&(i as u32), |l| l.0).ok().map(|k| &self.lie[k].1) }
    pub(crate) fn on(&self, i: usize) -> bool { self.tile(i).is_some() }
    /// How high at a point of a tile.
    pub(crate) fn over(&self, i: usize, u: f32, v: f32) -> f32 {
        let Some(h) = self.tile(i) else { return 0. };
        let (u, v) = ((u * CELLS as f32).larger(0.), (v * CELLS as f32).larger(0.));
        let (a, b) = ((u as i32).smaller(CELLS - 1), (v as i32).smaller(CELLS - 1));
        let (u, v) = (u - a as f32, v - b as f32);
        let h = |x: i32, y: i32| h[((b + y) * SIDE + a + x) as usize];
        (h(0, 0) * (1. - u) + h(1, 0) * u) * (1. - v) + (h(0, 1) * (1. - u) + h(1, 1) * u) * v
    }
    pub(crate) fn sane(&self, n: usize) -> bool { self.lie.iter().all(|l| (l.0 as usize) < n && l.1.iter().all(|h| (0. ..=HIGH).contains(h))) && self.lie.windows(2).all(|l| l[0].0 < l[1].0) }
}

impl Floor {
    /// Where a line from a point in space, climbing `tilt` for each tile, goes into what is heaped, if it does before `reach`.
    pub fn mound_ahead(&self, (x, y, z): crate::nav::Point, angle: f32, tilt: f32, reach: f32) -> Option<f32> {
        if self.heaps.none() { return None; }
        let (dx, dy) = (angle.cosine(), angle.sine());
        (1..(reach / STEP) as i32).map(|k| k as f32 * STEP).find(|d| { let (px, py) = (x + dx * d, y + dy * d); self.heaps.on(self.idx(px, py)) && z + tilt * d < self.ground_at(px, py) && self.ground_at(px, py) > self.bare_at(px, py) + STEP })
    }
}

impl World {
    /// The shape of all heaps, if any of them is another than before.
    pub(crate) fn mounds_step(&mut self) { if self.pools.run.beat.is_multiple_of(LOOKS) { self.mounds_lie(); } }
    pub(crate) fn mounds_lie(&mut self) {
        let heaped = || self.pools.cells.iter().filter(|c| stands_up(c.stuff));
        // The same whatever order they are listed in.
        let sum = heaped().fold(0u32, |s, c| s.wrapping_add((c.at + 1).wrapping_mul(0x9e37_79b1) ^ c.deep.to_bits().wrapping_mul(0x85eb_ca6b)));
        if sum == self.floor.heaps.sum { return; }
        let (f, p, w) = (&self.floor, &self.pools, self.pools.w);
        // How high each lies and over what ground, in the places they have among the pools.
        let lies: Vec<Option<(f32, f32)>> = p.cells.iter().map(|c| stands_up(c.stuff).then(|| { let (x, y) = p.spot(c.at); (c.deep * HIGH, f.bare_at(x, y)) })).collect();
        let shut = |(x, y): (i32, i32)| { let (x, y) = (x.div_euclid(CELLS), y.div_euclid(CELLS)); x < 0 || y < 0 || x >= f.w || y >= f.h || !f.tiles[(y * f.w + x) as usize].open() };
        // The middle of what the cells about a corner are, and nothing where one of them has none.
        let corner = |x: i32, y: i32, g: f32| {
            let (mut sum, mut n) = (0., 0.);
            for c in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
                if shut(c) { continue; }
                match p.place((c.1 * w + c.0) as u32).and_then(|i| lies[i]) { Some((h, on)) if (on - g).abs() < LEDGE => { sum += h; n += 1.; } _ => return 0. }
            }
            if n == 0. { 0. } else { sum / n }
        };
        // From west to east, whatever order they are listed in: where the ground of a tile slopes, the last has the say at a corner.
        let mut order: Vec<(i32, i32, f32)> = p.cells.iter().zip(&lies).filter_map(|(c, l)| l.map(|l| (c.at as i32 % w, c.at as i32 / w, l.1))).collect();
        order.sort_by_key(|c| (c.0, c.1));
        let (mut lie, mut place): (Vec<(u32, [f32; (SIDE * SIDE) as usize])>, _) = (vec![], vec![0usize; f.tiles.len()]);
        for (x, y, g) in order {
            let i = (y / CELLS * f.w + x / CELLS) as usize;
            // Whoever is on it still has room to stand under a low roof: there it is trodden down.
            let most = (f.ceil[i] - g - HEAD).clamp(0., HIGH);
            if place[i] == 0 { lie.push((i as u32, [0.; (SIDE * SIDE) as usize])); place[i] = lie.len(); }
            let to = &mut lie[place[i] - 1].1;
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { to[((y % CELLS + b) * SIDE + x % CELLS + a) as usize] = corner(x + a, y + b, g).smaller(most); }
        }
        lie.sort_by_key(|l| l.0);
        self.floor.heaps = Mounds { lie, sum };
    }
}
