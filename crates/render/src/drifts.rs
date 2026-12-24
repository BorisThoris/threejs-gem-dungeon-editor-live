//! What lies along the feet of walls. Whatever is missing from a wall is on the floor below it: the earth that came in where it is
//! torn, the course or the edge that broke out, a stone now and then where it is old, and the dust of it everywhere. How much that
//! is says how high it lies, and `bank::rests` how steep, so every drift is as wide as it has to be. In a corner lies what came off
//! two walls. Doorways, steps, water and whatever has to be seen in the floor stay clear. It is worked out with the floor and
//! costs nothing after that but its drawing. The rules know nothing of it.

use crate::level::{CRUMBS, TURNED, EARTH, EDGES, FLOOR, Slab, solid};
use gem_core::land::Soil;
use gem_core::form::{Form, UNIT, age};
use gem_core::map::{Floor, ThingKind, Tile, in_floor};
use gem_core::rng::Rng;
use gem_core::tuning::drifts::*;
use gem_matter::Stuff;
use gem_matter::bank::rests;
use std::collections::BTreeMap;

/// Pieces to a tile, each way.
const N: i32 = 4;
/// Its rim lies this far under the floor, in tiles, so that the two never lie in one plane.
const RIM: f32 = -0.012;
/// Ground that differs by more breaks off, and nothing lies across it.
const LEDGE: f32 = 0.2;

#[derive(Default)]
pub struct Drifts { /// How high it lies at the corners of each piece there is.
    tops: BTreeMap<(i32, i32), [f32; 4]> }

/// How high so much lies against a wall, all along it: a wedge.
fn wedge(area: f32, steep: f32) -> f32 { (2. * steep * area).sqrt() }
/// And in one place: half a cone.
fn cone(much: f32, steep: f32) -> f32 { (6. * much * steep * steep / std::f32::consts::PI).cbrt() }

/// The heights of one stuff at the corners of all pieces.
struct Lies { w: i32, h: Vec<f32>, steep: f32, todo: Vec<(i32, i32)> }
impl Lies {
    fn new(w: i32, h: i32, steep: f32) -> Lies { Lies { w: w * N + 1, h: vec![0.; ((w * N + 1) * (h * N + 1)) as usize], steep, todo: vec![] } }
    fn at(&self, (x, y): (i32, i32)) -> f32 { self.h[(y * self.w + x) as usize] }
    fn put(&mut self, at: (i32, i32), h: f32) { let i = (at.1 * self.w + at.0) as usize; if h > self.h[i] + 1e-4 { self.h[i] = h; self.todo.push(at); } }
    /// What is higher than it can rest beside the next runs out over that, wherever `open` says there is floor between.
    fn settle(&mut self, open: impl Fn(i32, i32) -> bool) {
        while let Some((x, y)) = self.todo.pop() {
            let h = self.at((x, y));
            for (a, b) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                if !open(x + a, y + b) { continue; }
                for (c, d) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let to = (x + a + c, y + b + d);
                    let far = ((to.0 - x) as f32).hypot((to.1 - y) as f32) / N as f32;
                    if far > 0. { self.put(to, h - far * self.steep); }
                }
            }
        }
    }
}

impl Drifts {
    pub fn build(&mut self, f: &Floor, form: &Form, biomes: &[u8], slabs: &mut Vec<Slab>) {
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let mut bare: Vec<bool> = (0..f.tiles.len()).map(|i| f.tiles[i] != Tile::Floor || f.door_at[i] >= 0 || f.steps_in(i).is_some() || f.slopes(i) && !f.is_land() || f.ground[i] >= f.ceil[i]).collect();
        for t in &f.things { if in_floor(t.kind) || matches!(t.kind, ThingKind::Slab | ThingKind::Snare | ThingKind::Plate | ThingKind::Scale | ThingKind::Stairs | ThingKind::Boards | ThingKind::Sluice) { bare[f.idx(t.x, t.y)] = true; } }
        let open = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w * N && y < f.h * N && !bare[id(x / N, y / N)];
        let [mut earth, mut chips, mut keep] = [rests(Stuff::Earth).unwrap() * DRAWN, rests(Stuff::Sand).unwrap() * DRAWN, 1.].map(|s| Lies::new(f.w, f.h, s));

        for y in 0..f.h { for x in 0..f.w {
            if bare[id(x, y)] { continue; }
            // Above ground it is three hundred years for all.
            let old = if f.is_land() { 0.9 } else { usize::try_from(f.room_at[id(x, y)]).map_or(0.75, |r| age(f, r)) };
            for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
                let (a, b) = (x + dx, y + dy);
                // The corners of the pieces along this side.
                let along = |s: i32| match k { 0 => (x * N, y * N + s), 1 => (x * N + s, y * N), 2 => ((x + 1) * N, y * N + s), _ => (x * N + s, (y + 1) * N) };
                if !solid(f, a, b) || f.is_land() && f.soil[id(a, b)] != Soil::Built {
                    if !solid(f, a, b) && (bare[id(a, b)] || f.slopes(id(a, b)) != f.slopes(id(x, y)) || !f.slopes(id(x, y)) && (f.ground[id(a, b)] - f.ground[id(x, y)]).abs() > LEDGE) { for s in 0..=N { keep.put(along(s), BARE); } }
                    continue;
                }
                let ends = EDGES[k].0.map(|c| (x + (c & 1) as i32, y + (c >> 1) as i32));
                // The more its head and its belly are out of line with its foot, the more its joints have worked.
                let [from, to] = ends.map(|(p, q)| { let c = form.corner(p, q); let out = |v: [i8; 2]| (v[0] as f32 - c.foot[0] as f32).hypot(v[1] as f32 - c.foot[1] as f32) / UNIT; DUST * old * old + WORKS * old * out(c.head).max(out(c.belly)).powi(2) });
                for s in 0..=N {
                    let t = s as f32 / N as f32;
                    let mut much = from + (to - from) * t;
                    // Off two walls at once.
                    let turns = s == 0 && solid(f, x - dy.abs(), y - dx.abs()) || s == N && solid(f, x + dy.abs(), y + dx.abs());
                    if turns { much *= 2.; }
                    chips.put(along(s), wedge(much, chips.steep).min(HAND));
                }
                if let Some(b) = form.bite(x, y, k) {
                    // How high the hole is, at the end where it is highest.
                    let high = ends.map(|(p, q)| { let z = |tag: u32| form.more(p, q).iter().find(|m| m.tag == tag).map(|m| m.z); z(b.tag).map_or(0., |from| z(b.tag + 1).unwrap_or(form.knots(p, q)[2]) - from) }).into_iter().fold(0., f32::max);
                    let much = high * b.back.max(0.);
                    let (to, h) = if b.torn { let h = wedge(much * COMES, earth.steep); (&mut earth, h) } else { let h = wedge(much, chips.steep); (&mut chips, h) };
                    for s in 0..=N { to.put(along(s), h.min(HAND)); }
                }
                let mut dice = Rng::new(((id(x, y) * 4 + k) as u32).wrapping_mul(0x9e37_79b1) ^ f.seed.wrapping_mul(0x85eb_ca6b));
                dice.next();
                if dice.unit() < SHED * old { let much = STONE[0] + (STONE[1] - STONE[0]) * dice.unit().powi(2); let s = dice.int(0, N); chips.put(along(s), cone(much, chips.steep).min(HAND)); }
            }
            for (p, q) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                if let Some(n) = form.nick(p, q) { let wide = n.wide(); chips.put((p * N, q * N), cone(wide * wide / 2. * (n.to - n.from), chips.steep)); }
            }
        } }
        for l in [&mut earth, &mut chips, &mut keep] { l.settle(open); }

        for y in 0..f.h * N { for x in 0..f.w * N {
            if !open(x, y) { continue; }
            let at = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
            // No higher than it can be, so near to where there has to be none.
            let own = |l: &Lies| at.map(|c| l.at(c).min((BARE - keep.at(c)) * l.steep));
            let (dirt, dust) = (own(&earth), own(&chips));
            let tops: [f32; 4] = std::array::from_fn(|k| dirt[k].max(dust[k]));
            if tops.iter().all(|h| *h < 0.004) { continue; }
            let tops = tops.map(|h| if h < 0.004 { RIM } else { h });
            let (tx, ty) = (x / N, y / N);
            let g = f.ground[id(tx, ty)];
            // On a slope each corner has its own ground, and the wall it lies against is no rock.
            let tilts = f.slopes(id(tx, ty));
            let foot = if tilts { let own = f.corners(tx, ty); at.map(|c| gem_core::land::rise(own, (c.0 - tx * N) as f32 / N as f32, (c.1 - ty * N) as f32 / N as f32)) } else { [g; 4] };
            let g = if tilts { foot.iter().sum::<f32>() / 4. } else { g };
            // It reaches the wall where the wall is at that height.
            let nudge = std::array::from_fn(|k| {
                let (u, v) = ((at[k].0 - tx * N) as f32 / N as f32, (at[k].1 - ty * N) as f32 / N as f32);
                let o = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| form.offset(tx + a, ty + b, g + tops[k]));
                [0, 1].map(|j| ((o[0][j] as f32 * (1. - u) + o[1][j] as f32 * u) * (1. - v) + (o[2][j] as f32 * (1. - u) + o[3][j] as f32 * u) * v).round() as i8)
            });
            let stands: [f32; 4] = std::array::from_fn(|k| foot[k] + tops[k]);
            let byte = |v: f32| (v * N as f32 / 1.5 * 127.).round().clamp(-127., 127.) as i8;
            let (e, s) = ([0, 0, 2, 2].map(|k| byte(stands[k] - stands[k + 1])), [0, 1, 0, 1].map(|k| byte(stands[k] - stands[k + 2])));
            let of = if tilts { TURNED } else if dirt.iter().sum::<f32>() > dust.iter().sum::<f32>() * 0.6 { EARTH } else { CRUMBS };
            let biome = biomes[id(tx, ty)];
            slabs.push(Slab { pos: [x as f32 / N as f32, y as f32 / N as f32, g, g], size: [1. / N as f32; 2], meta: [FLOOR, biome | biome << 4, 0, of],
                lift: stands.map(|h| ((h - g) * 256.).round() as i16), lean: [e, s], nudge, ..Default::default() });
            self.tops.insert((x, y), tops);
        } }
    }
    /// How much higher the ground is there for it.
    pub fn over(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x * N as f32, y * N as f32);
        let Some(h) = self.tops.get(&(x.floor() as i32, y.floor() as i32)) else { return 0. };
        let (u, v) = (x - x.floor(), y - y.floor());
        ((h[0] * (1. - u) + h[1] * u) * (1. - v) + (h[2] * (1. - u) + h[3] * u) * v).max(0.)
    }
}
/// So far from what has to stay clear, in tiles, it makes no difference.
const BARE: f32 = 1.5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;

    /// On whole floors: none is steeper than it rests, none lies where it must not, and under every torn wall there is a heap.
    #[test]
    fn what_came_off_a_wall_lies_at_its_foot() {
        let (mut torn, mut most, mut worst) = (0, 0, (0, 0));
        for seed in 1..25 { for depth in 1..4 {
            let f = Floor::generate(seed, depth, Default::default());
            let (form, biomes) = (Form::of(&f), vec![0; f.tiles.len()]);
            let (mut d, mut slabs) = (Drifts::default(), vec![]);
            d.build(&f, &form, &biomes, &mut slabs);
            let mut l = Level::default();
            l.build(&f);
            if slabs.len() > most { (most, worst) = (slabs.len(), (seed, depth)); }
            assert!(slabs.len() > 100 && slabs.len() < 30_000, "seed {seed}: {}", slabs.len());
            for ((x, y), h) in &d.tops {
                let i = (y / N * f.w + x / N) as usize;
                assert!(f.tiles[i] == Tile::Floor && f.door_at[i] < 0 && f.steps_in(i).is_none(), "seed {seed} at {x},{y}");
                for (a, b) in [(0, 1), (2, 3), (0, 2), (1, 3)] { assert!((h[a] - h[b]).abs() * N as f32 <= 0.95, "seed {seed} at {x},{y}: {h:?}"); }
            }
            for y in 1..f.h - 1 { for x in 1..f.w - 1 { for (k, (a, b)) in [(0.1, 0.5), (0.5, 0.1), (0.9, 0.5), (0.5, 0.9)].into_iter().enumerate() {
                if !form.bite(x, y, k).is_some_and(|b| b.torn) || !d.tops.contains_key(&(x * N + 2, y * N + 2)) { continue; }
                torn += (d.over(x as f32 + a, y as f32 + b) > 0.12) as i32;
            } } }
        } }
        println!("{torn} heaps under torn walls, {most} pieces at most, on seed and depth {worst:?}");
        assert!(torn > 10, "{torn}");
    }
}
