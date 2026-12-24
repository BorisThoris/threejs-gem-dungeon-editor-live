//! What came off the walls (`gem_core::crumbs`), as it lies there until somebody touches it: ground that rises a hand's breadth.
//! How much, of what and where is all the rules' own; here it is only laid in as few pieces as its slopes allow.

use crate::level::{CRUMBS, FLOOR, Slab, TURNED, lifts};
use gem_core::form::Form;
use gem_core::map::Floor;
use gem_core::places::Which;
use gem_core::tuning::wet::CELLS;
use std::collections::BTreeMap;

/// Pieces to a tile, each way.
const N: i32 = CELLS;
/// Its rim lies this far under the floor, in tiles, so that the two never lie in one plane.
const RIM: f32 = -0.012;
/// Pieces are laid as one where none of their corners is further than this from its face: a grain.
const EVEN: f32 = gem_matter::GRAIN;
#[derive(Default)]
pub struct Drifts { pub slabs: Vec<Slab>, /// How high it lies at the corners of each piece there is.
    tops: BTreeMap<(i32, i32), [f32; 4]>, /// Which tile each slab is on.
    on: Vec<u32>, key: Option<(Which, u32, usize)> }

/// One piece before it is laid: how high its corners stand, how far each is moved to reach the wall, and of what sort it is.
#[derive(Clone, Copy)]
struct Piece { stands: [f32; 4], nudge: [[i8; 2]; 4], of: u8 }
/// What the four corners of a face make of a point of it.
fn between(c: [f32; 4], u: f32, v: f32) -> f32 { (c[0] * (1. - u) + c[1] * u) * (1. - v) + (c[2] * (1. - u) + c[3] * u) * v }
/// So many pieces each way as one, from one of them on, if all of them are there, of one sort and as good as in one face.
fn as_one(all: &[Option<Piece>; (N * N) as usize], x: i32, y: i32, w: i32, h: i32) -> Option<Piece> {
    let at = |a: i32, b: i32| all[(b * N + a) as usize];
    let first = at(x, y)?;
    let ends = [(x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)];
    let mut one = first;
    for (k, (a, b)) in ends.into_iter().enumerate() { let p = at(a, b)?; (one.stands[k], one.nudge[k]) = (p.stands[k], p.nudge[k]); }
    for b in 0..h { for a in 0..w {
        let p = at(x + a, y + b).filter(|p| p.of == first.of)?;
        for (k, (c, d)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
            let (u, v) = ((a + c) as f32 / w as f32, (b + d) as f32 / h as f32);
            if (between(one.stands, u, v) - p.stands[k]).abs() > EVEN || [0, 1].iter().any(|j| (between(one.nudge.map(|n| n[*j] as f32), u, v) - p.nudge[k][*j] as f32).abs() > 1.) { return None; }
        }
    } }
    Some(one)
}

impl Drifts {
    /// Whether they are other slabs than before.
    pub fn follow(&mut self, f: &Floor, form: Option<&Form>, biomes: &[u8]) -> bool {
        let key = Some((f.which(), f.crumbs.rev, f.crumbs.lie.len()));
        let Some(form) = form.filter(|_| key != self.key) else { return false };
        // Of what lies there some may be gone, and none ever comes to it: then all that is left lies as it is drawn.
        let same = self.key.is_some_and(|k| k.0 == f.which()) && f.crumbs.lie.iter().all(|s| self.on.binary_search(&s.tile).is_ok());
        self.key = key;
        if same {
            let left = |tile: u32| f.crumbs.on(tile as usize).is_some();
            let mut k = 0;
            self.slabs.retain(|_| { k += 1; left(self.on[k - 1]) });
            self.on.retain(|t| left(*t));
            self.tops.retain(|(x, y), _| left((y / N * f.w + x / N) as u32));
        } else { self.build(f, form, biomes); }
        true
    }
    fn build(&mut self, f: &Floor, form: &Form, biomes: &[u8]) {
        self.tops.clear();
        self.slabs.clear();
        self.on.clear();
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        // The largest first, so that few of them are left over.
        let mut sizes: Vec<(i32, i32)> = (1..=N).flat_map(|w| (1..=N).map(move |h| (w, h))).collect();
        sizes.sort_by_key(|(w, h)| (-w * h, (w - h).abs(), *w));
        for share in &f.crumbs.lie {
            let (tx, ty) = (share.tile as i32 % f.w, share.tile as i32 / f.w);
            let ground = f.ground[id(tx, ty)];
            // On a slope each corner has its own ground, and the wall it lies against is no rock.
            let tilts = f.slopes(id(tx, ty)).then(|| f.corners(tx, ty));
            let mut all: [Option<Piece>; (N * N) as usize] = std::array::from_fn(|i| {
                let (x, y) = (tx * N + i as i32 % N, ty * N + i as i32 / N);
                let at = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
                let tops = at.map(|c| share.at(c.0 - tx * N, c.1 - ty * N));
                if tops.iter().all(|h| *h < 0.004) { return None; }
                let tops = tops.map(|h| if h < 0.004 { RIM } else { h });
                let part = at.map(|c| ((c.0 - tx * N) as f32 / N as f32, (c.1 - ty * N) as f32 / N as f32));
                let foot = part.map(|(u, v)| tilts.map_or(ground, |own| gem_core::land::rise(own, u, v)));
                let g = foot.iter().sum::<f32>() / 4.;
                // It reaches the wall where the wall is at that height.
                let nudge = std::array::from_fn(|k| {
                    let o = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| form.offset(tx + a, ty + b, g + tops[k]));
                    [0, 1].map(|j| between(o.map(|o| o[j] as f32), part[k].0, part[k].1).round() as i8)
                });
                self.tops.insert((x, y), tops);
                let of = if tilts.is_some() { TURNED } else { CRUMBS };
                Some(Piece { stands: std::array::from_fn(|k| foot[k] + tops[k]), nudge, of })
            });
            if all.iter().all(|p| p.is_none()) { continue; }
            let biome = biomes[id(tx, ty)];
            for (w, h) in &sizes { for y in 0..=N - h { for x in 0..=N - w {
                let Some(p) = as_one(&all, x, y, *w, *h) else { continue };
                for b in 0..*h { for a in 0..*w { all[((y + b) * N + x + a) as usize] = None; } }
                let c = p.stands;
                let g = tilts.map_or(ground, |own| [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].map(|c| gem_core::land::rise(own, c.0 as f32 / N as f32, c.1 as f32 / N as f32)).iter().sum::<f32>() / 4.);
                // How much it falls to the east and to the south, for the light.
                let byte = |v: f32, n: i32| (v * (N as f32 / n as f32) / 1.5 * 127.).round().clamp(-127., 127.) as i8;
                let (e, s) = ([0, 0, 2, 2].map(|k| byte(c[k] - c[k + 1], *w)), [0, 1, 0, 1].map(|k| byte(c[k] - c[k + 2], *h)));
                self.on.push(share.tile);
                self.slabs.push(Slab { pos: [tx as f32 + x as f32 / N as f32, ty as f32 + y as f32 / N as f32, g, g], size: [w, h].map(|n| *n as f32 / N as f32), meta: [FLOOR, biome | biome << 4, 0, p.of],
                    // Never all level, or it would not be drawn from underneath.
                    lift: lifts(g, c).map(|l| l * 2 + if l == 0 { 2 } else { 0 }), lean: [e, s], nudge: p.nudge, ..Default::default() });
            } } }
        }
    }
    /// How much higher the ground is there for it.
    pub fn over(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x * N as f32, y * N as f32);
        let Some(h) = self.tops.get(&(x.floor() as i32, y.floor() as i32)) else { return 0. };
        let (u, v) = (x - x.floor(), y - y.floor());
        between(*h, u, v).max(0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::crumbs::Crumbs;

    #[test]
    fn all_that_lies_there_is_laid_once_and_in_few_pieces() {
        let (mut laid, mut pieces) = (0, 0);
        for seed in 1..25 { for depth in 1..4 {
            let mut f = Floor::generate(seed, depth, Default::default());
            f.walls.plots = gem_core::bond::plots(&f);
            f.crumbs = Crumbs::of(&f);
            let (form, biomes) = (Form::of(&f), vec![0; f.tiles.len()]);
            let mut d = Drifts::default();
            assert!(d.follow(&f, Some(&form), &biomes) && !d.follow(&f, Some(&form), &biomes), "nothing has touched it");
            assert_eq!(d.slabs.iter().map(|s| (s.size[0] * s.size[1] * (N * N) as f32) as usize).sum::<usize>(), d.tops.len(), "seed {seed}");
            (laid, pieces) = (laid + d.slabs.len(), pieces + d.tops.len());
            // What is taken away is not drawn any more, and the rest is.
            let (gone, had) = (f.crumbs.lie.remove(0), d.tops.len());
            assert!(d.follow(&f, Some(&form), &biomes) && d.tops.len() < had, "seed {seed}");
            let mut again = Drifts::default();
            again.follow(&f, Some(&form), &biomes);
            assert!(bytemuck::cast_slice::<_, u8>(&d.slabs) == bytemuck::cast_slice::<_, u8>(&again.slabs) && d.tops == again.tops, "seed {seed}: as if it had been drawn anew");
            assert_eq!(d.over((gone.tile as i32 % f.w) as f32 + 0.1, (gone.tile as i32 / f.w) as f32 + 0.1), 0.);
        } }
        println!("{pieces} pieces in {laid} faces");
        assert!(laid * 2 < pieces, "{laid} of {pieces}");
    }
}
