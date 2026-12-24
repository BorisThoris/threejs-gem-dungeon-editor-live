//! What lies along the feet of walls. Whatever is missing from a wall is on the floor below it: the earth that came in where it is
//! torn, the course or the edge that broke out, a stone now and then where it is old, and the dust of it everywhere. How much that
//! is says how high it lies, and `bank::rests` how steep, so every drift is as wide as it has to be. In a corner lies what came off
//! two walls. Doorways, steps, water and whatever has to be seen in the floor stay clear. It is worked out with the floor and
//! costs nothing after that but its drawing. The rules know nothing of it.

use crate::level::{CRUMBS, TURNED, EARTH, EDGES, FLOOR, Slab, solid};
use gem_core::land::Soil;
use gem_core::form::{Form, UNIT, age};
use gem_core::map::{Floor, ThingKind, Tile, is_trap};
use gem_core::rng::Rng;
use gem_core::tuning::drifts::*;
use gem_matter::Stuff;
use gem_matter::bank::rests;
use std::collections::BTreeMap;

/// Pieces to a tile, each way.
const N: i32 = 4;
/// Its rim lies this far under the floor, in tiles, so that the two never lie in one plane.
const RIM: f32 = -0.012;
/// Pieces are laid as one where none of their corners is further than this from its face: a grain.
const EVEN: f32 = gem_matter::GRAIN;
/// Ground that differs by more breaks off, and nothing lies across it.
const LEDGE: f32 = 0.2;

#[derive(Default)]
pub struct Drifts { /// How high it lies at the corners of each piece there is.
    tops: BTreeMap<(i32, i32), [f32; 4]> }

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
        for t in &f.things { if is_trap(t.kind) || matches!(t.kind, ThingKind::Slab | ThingKind::Snare | ThingKind::Plate | ThingKind::Scale | ThingKind::Stairs | ThingKind::Boards | ThingKind::Sluice) { bare[f.idx(t.x, t.y)] = true; } }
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

        // The largest first, so that few of them are left over.
        let mut sizes: Vec<(i32, i32)> = (1..=N).flat_map(|w| (1..=N).map(move |h| (w, h))).collect();
        sizes.sort_by_key(|(w, h)| (-w * h, (w - h).abs(), *w));
        for ty in 0..f.h { for tx in 0..f.w {
            if bare[id(tx, ty)] { continue; }
            let ground = f.ground[id(tx, ty)];
            // On a slope each corner has its own ground, and the wall it lies against is no rock.
            let tilts = f.slopes(id(tx, ty)).then(|| f.corners(tx, ty));
            let mut all: [Option<Piece>; (N * N) as usize] = std::array::from_fn(|i| {
                let (x, y) = (tx * N + i as i32 % N, ty * N + i as i32 / N);
                let at = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
                // No higher than it can be, so near to where there has to be none.
                let own = |l: &Lies| at.map(|c| l.at(c).min((BARE - keep.at(c)) * l.steep));
                let (dirt, dust) = (own(&earth), own(&chips));
                let tops: [f32; 4] = std::array::from_fn(|k| dirt[k].max(dust[k]));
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
                let of = if tilts.is_some() { TURNED } else if dirt.iter().sum::<f32>() > dust.iter().sum::<f32>() * 0.6 { EARTH } else { CRUMBS };
                Some(Piece { stands: std::array::from_fn(|k| foot[k] + tops[k]), nudge, of })
            });
            if all.iter().all(|p| p.is_none()) { continue; }
            let biome = biomes[id(tx, ty)];
            // Corners of whole tiles may slip on land (`Level::loosen`), and the pieces beside them would not go along.
            for (w, h) in sizes.iter().filter(|s| s.0 < N || !f.is_land()) { for y in 0..=N - h { for x in 0..=N - w {
                let Some(p) = as_one(&all, x, y, *w, *h) else { continue };
                for b in 0..*h { for a in 0..*w { all[((y + b) * N + x + a) as usize] = None; } }
                let c = p.stands;
                let g = tilts.map_or(ground, |own| [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].map(|c| gem_core::land::rise(own, c.0 as f32 / N as f32, c.1 as f32 / N as f32)).iter().sum::<f32>() / 4.);
                // How much it falls to the east and to the south, for the light.
                let byte = |v: f32, n: i32| (v * (N as f32 / n as f32) / 1.5 * 127.).round().clamp(-127., 127.) as i8;
                let (e, s) = ([0, 0, 2, 2].map(|k| byte(c[k] - c[k + 1], *w)), [0, 1, 0, 1].map(|k| byte(c[k] - c[k + 2], *h)));
                slabs.push(Slab { pos: [tx as f32 + x as f32 / N as f32, ty as f32 + y as f32 / N as f32, g, g], size: [w, h].map(|n| *n as f32 / N as f32), meta: [FLOOR, biome | biome << 4, 0, p.of],
                    lift: c.map(|h| ((h - g) * 256.).round() as i16), lean: [e, s], nudge: p.nudge, ..Default::default() });
            } } }
        } }
    }
    /// How much higher the ground is there for it.
    pub fn over(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x * N as f32, y * N as f32);
        let Some(h) = self.tops.get(&(x.floor() as i32, y.floor() as i32)) else { return 0. };
        let (u, v) = (x - x.floor(), y - y.floor());
        between(*h, u, v).max(0.)
    }
}
/// So far from what has to stay clear, in tiles, it makes no difference.
const BARE: f32 = 1.5;

#[cfg(test)]
mod tests {
    use super::*;

    /// On whole floors: none is steeper than it rests, none lies where it must not, and under every torn wall there is a heap.
    #[test]
    fn what_came_off_a_wall_lies_at_its_foot() {
        let (mut torn, mut most, mut worst, mut laid, mut pieces) = (0, 0, (0, 0), 0, 0);
        for seed in 1..25 { for depth in 1..4 {
            let f = Floor::generate(seed, depth, Default::default());
            let (form, biomes) = (Form::of(&f), vec![0; f.tiles.len()]);
            let (mut d, mut slabs) = (Drifts::default(), vec![]);
            d.build(&f, &form, &biomes, &mut slabs);
            // Every piece is laid, and none of them twice.
            assert_eq!(slabs.iter().map(|s| (s.size[0] * s.size[1] * (N * N) as f32) as usize).sum::<usize>(), d.tops.len(), "seed {seed}");
            (laid, pieces) = (laid + slabs.len(), pieces + d.tops.len());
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
        println!("{pieces} pieces in {laid} faces");
        assert!(torn > 10 && laid * 2 < pieces, "{torn}, {laid} of {pieces}");
    }
}
