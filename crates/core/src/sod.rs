//! What open ground is, lump by lump: tussocks of grass with earth between them, stones that lie in it, sand in ripples, turned rows,
//! and rock in beds where nothing covers it. Any tile can be asked by itself and tells the same lumps as those about it, so none is
//! kept. What grows on it is `green`'s: where that is eaten, trodden, burnt or out, the earth under it is what is left to be seen.
//!
//! Whoever draws the land, sets a foot on it or strikes it asks here. How high a lump stands is for the eye: feet go by `Floor::ground_at`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::green::{Sort, Tuft};
use crate::land::{SUNK, Soil, dice, lumps, rise};
use crate::map::{Floor, Tile};
use crate::rock::{Chunk, Mass};
use crate::state::World;
use crate::tuning::sod::*;
use gem_matter::Stuff;

/// Lumps to a tile, each way.
pub const LUMPS: i32 = 16;

/// What a lump is, or what stands rooted in it and covers it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Is { #[default] Earth, Sand, Stone, /// Grass, down to its foot.
    Grass, /// What grows in the shade of trees.
    Fern, /// And what grows in the wet.
    Rush, /// Leaves of other years.
    Litter, /// What a fire left of what stood there.
    Black, /// A bed exposed at the surface and what occupies it.
    Rock(crate::layers::Bed, Stuff) }
impl Is {
    pub fn stuff(self) -> Stuff { match self { Is::Earth => Stuff::Earth, Is::Sand => Stuff::Sand, Is::Stone => Stuff::Stone, Is::Grass | Is::Fern | Is::Rush | Is::Litter => Stuff::Leaf, Is::Black => Stuff::Ash, Is::Rock(_, stuff) => stuff } }
    /// Whether it is alive.
    pub fn green(self) -> bool { matches!(self, Is::Grass | Is::Fern | Is::Rush) }
}
/// `high`: how far it stands over the level of the ground, in quarters of a grain. `tone`: how light it is of its kind, 0 to 7, by how
/// it was laid down, how old it is or how it lies. `damp`: 0 to 15.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Lump { pub is: Is, pub high: i8, pub tone: u8, pub damp: u8 }
impl From<Chunk> for Lump {
    fn from(c: Chunk) -> Self { Self { is: Is::Rock(c.of, c.stuff), high: c.high, tone: c.tone, damp: c.damp } }
}

fn part(k: f32) -> f32 { k - k.floor() }
/// A stone lying in the ground: its middle, half as long and half as broad as it is, which way it lies, how high it is, how light.
struct Lying { at: (f32, f32), size: (f32, f32), turn: (f32, f32), high: f32, tone: f32 }
impl Lying {
    /// How much of it there is over a point, 0 at its edge and 1 in the middle.
    fn over(&self, u: f32, v: f32) -> f32 {
        let (a, b) = (u - self.at.0, v - self.at.1);
        1. - ((a * self.turn.0 + b * self.turn.1) / self.size.0).raised(2) - ((b * self.turn.0 - a * self.turn.1) / self.size.1).raised(2)
    }
}

/// All that has to be known of a tile and those beside it before its lumps can be told.
struct Here<'a> { f: &'a Floor, tufts: &'a [Tuft], x: i32, y: i32, i: usize, seed: u32, lies: [f32; 4], /// How damp it is at its corners, by what grows there.
    damp: [f32; 4], /// Where water stands near by, if any does.
    water: Option<f32>, stones: Vec<Lying>, rock: Option<Mass<'a>> }

impl Floor {
    /// Ground nobody laid, open or on top of rock: what `sod` is about.
    pub fn grown(&self, i: usize) -> bool { self.is_land() && self.tiles[i] != Tile::Void && self.tiles[i] != Tile::Water && self.soil.get(i).is_some_and(|s| *s != Soil::Built) }
    /// How damp the ground of a tile is at its corners, by what grows there.
    pub fn damp_round(&self, tufts: &[Tuft], x: i32, y: i32) -> [f32; 4] {
        [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(a, b)| {
            let (mut sum, mut n) = (0., 0.);
            for (a, b) in [(a - 1, b - 1), (a, b - 1), (a - 1, b), (a, b)] {
                if a < 0 || b < 0 || a >= self.w || b >= self.h { continue; }
                if let Some(t) = tufts.get((b * self.w + a) as usize).filter(|t| t.sort != Sort::Bare) { (sum, n) = (sum + t.damp + self.rich(a, b) * RICH, n + 1.); }
            }
            if n > 0. { sum / n } else { DAMP }
        })
    }
    /// The lumps in a face of a tile that is solid, or under one that is open: `high` rows of them, the lowest first, from `low` on, counted from
    /// the height of nought. `side`: 0 it looks west, 1 north, 2 east, 3 south, and 4 down, where rows go south.
    pub fn sod_face(&self, x: i32, y: i32, side: usize, low: i32, high: i32, soil: Soil) -> Vec<Lump> {
        if soil == Soil::Rock { return self.rock_face(x, y, side, low, high).into_iter().map(Lump::from).collect(); }
        let h = Here { f: self, tufts: &[], x, y, i: (y * self.w + x) as usize, seed: self.seed ^ 0x50d, lies: [0.; 4], damp: [DAMP; 4], water: None, stones: vec![], rock: None };
        (0..high * LUMPS).map(|k| {
            let (i, j) = (k % LUMPS, k / LUMPS);
            let (u, v, z) = match side { 0 => (x * LUMPS, y * LUMPS + i, low + j), 1 => (x * LUMPS + i, y * LUMPS, low + j), 2 => ((x + 1) * LUMPS, y * LUMPS + i, low + j), 3 => (x * LUMPS + i, (y + 1) * LUMPS, low + j), _ => (x * LUMPS + i, y * LUMPS + j, low) };
            h.cut(u, v, z, soil)
        }).collect()
    }
    /// How high the top of what is solid is at a corner, for the beds that show there.
    fn crest(&self, x: i32, y: i32) -> f32 {
        let (mut sum, mut n) = (0., 0.);
        for (a, b) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            if a < 0 || b < 0 || a >= self.w || b >= self.h { continue; }
            let i = (b * self.w + a) as usize;
            if self.tiles[i] == Tile::Wall { (sum, n) = (sum + self.ceil[i], n + 1.); }
        }
        if n > 0. { sum / n } else { 0. }
    }
    /// The lumps of a tile and `more` all round it, row by row from the north-west; none where somebody built, but for turf on top of that. What is under water has some too. `tufts`: what grows on
    /// the floor, if anything does.
    pub fn sod(&self, x: i32, y: i32, more: i32, tufts: &[Tuft]) -> Vec<Lump> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || !self.is_land() || !self.grown((y * self.w + x) as usize) && !self.turfed(x, y) && self.tiles[(y * self.w + x) as usize] != Tile::Water { return vec![]; }
        let mut h = Here::of(self, tufts, x, y);
        (-more..LUMPS + more).flat_map(|j| (-more..LUMPS + more).map(move |i| (i, j))).map(|(i, j)| h.lump(i, j)).collect()
    }
}

impl<'a> Here<'a> {
    fn of(f: &'a Floor, tufts: &'a [Tuft], x: i32, y: i32) -> Here<'a> {
        let i = (y * f.w + x) as usize;
        let corners = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
        let lies = if f.tiles[i].open() { f.corners(x, y) } else { corners.map(|c| f.crest(c.0, c.1)) };
        let on = |a: i32, b: i32| a >= 0 && b >= 0 && a < f.w && b < f.h;
        let damp = f.damp_round(tufts, x, y);
        let water = (-WET_FROM..=WET_FROM).flat_map(|b| (-WET_FROM..=WET_FROM).map(move |a| (x + a, y + b))).filter(|p| on(p.0, p.1)).map(|p| (p.1 * f.w + p.0) as usize)
            .filter(|j| f.tiles[*j] == Tile::Water).map(|j| f.ground[j] - SUNK).reduce(Alike::larger);
        let rock = (f.soil[i] == Soil::Rock && f.tiles[i] != Tile::Water).then(|| Mass::ground(f, lies));
        let mut h = Here { f, tufts, x, y, i, seed: f.seed ^ 0x50d, lies, damp, water, stones: vec![], rock };
        if h.rock.is_some() { return h; }
        // Those that reach in from beside it as well.
        for b in -1..=1 { for a in -1..=1 { if on(x + a, y + b) { h.lie(x + a, y + b); } } }
        h
    }
    /// The stones whose middle is on a tile.
    fn lie(&mut self, x: i32, y: i32) {
        let j = (y * self.f.w + x) as usize;
        if !self.f.grown(j) || !self.f.tiles[j].open() { return; }
        let (often, most) = STONES[self.f.soil[j] as usize];
        for k in 0..TRIES {
            let d = |n: i32| dice(self.seed ^ 0x57 ^ (k * 16 + n) as u32, x, y);
            if d(0) >= often { continue; }
            // Few are large.
            let long = LEAST + (most - LEAST) * d(1) * d(1);
            let a = d(2) * std::f32::consts::PI;
            self.stones.push(Lying { at: ((x as f32 + d(3)) * LUMPS as f32, (y as f32 + d(4)) * LUMPS as f32), size: (long, long * (0.55 + 0.4 * d(5))), turn: (a.cosine(), a.sine()), high: (long * (0.9 + 0.8 * d(6))).smaller(HIGHEST), tone: 1. + 4. * d(7) });
        }
    }
    /// Whose ground a lump has: where two sorts meet one runs into the other, and never twice the same way.
    fn soil(&self, u: i32, v: i32) -> usize {
        if !self.f.tiles[self.i].open() { return self.i; }
        let off = |s: u32| (lumps(self.seed ^ s, u, v, 9.) - 0.5) * STRAYS.0 + (lumps(self.seed ^ s ^ 1, u, v, 3.) - 0.5) * STRAYS.1;
        let (a, b) = ((u as f32 + 0.5) / LUMPS as f32 + off(20), (v as f32 + 0.5) / LUMPS as f32 + off(22));
        let (a, b) = (a.floor() as i32, b.floor() as i32);
        if a < 0 || b < 0 || a >= self.f.w || b >= self.f.h { return self.i; }
        let j = (b * self.f.w + a) as usize;
        if self.f.grown(j) && self.f.tiles[j].open() { j } else { self.i }
    }
    fn lump(&mut self, i: i32, j: i32) -> Lump {
        let (u, v) = (self.x * LUMPS + i, self.y * LUMPS + j);
        let (a, b) = ((i as f32 + 0.5) / LUMPS as f32, (j as f32 + 0.5) / LUMPS as f32);
        let z = rise(self.lies, a, b);
        if let Some(rock) = &mut self.rock { return rock.exposed(u, v, z).into(); }
        let at = self.soil(u, v);
        // On what somebody built and nobody mows there is turf.
        let soil = if self.f.soil[at] == Soil::Built { Soil::Meadow } else { self.f.soil[at] };
        let fine = dice(self.seed ^ 1, u, v);
        let slow = |c: [f32; 4]| c[0] * (1. - a) * (1. - b) + c[1] * a * (1. - b) + c[2] * (1. - a) * b + c[3] * a * b;
        // What lies low by water has it in it, as high as it climbs.
        let soaked = self.water.map_or(0., |w| (1. - (z - w) / CLIMBS).clamp(0., 1.));
        let damp = slow(self.damp).larger(soaked);
        let tell = |is: Is, high: f32, tone: f32, damp: f32| Lump { is, high: high.round().clamp(-12., 24.) as i8, tone: tone.round().clamp(0., 7.) as u8, damp: (damp * 15.).round().clamp(0., 15.) as u8 };
        // Under water there is sand, in banks, and nothing is rooted in it.
        if self.f.tiles[self.i] == Tile::Water { return tell(Is::Sand, 24. * (lumps(self.seed ^ 6, u, v, 11.) - 0.5) + 3. * (fine - 0.5), 3. + 2.4 * (fine - 0.5), 1.); }
        // A stone hides whatever is under it.
        if let Some((s, k)) = self.stones.iter().map(|s| (s, s.over(u as f32 + 0.5, v as f32 + 0.5) + (fine - 0.5) * 0.25)).filter(|s| s.1 > 0.).max_by(|a, b| (a.1 * a.0.high).against(&(b.1 * b.0.high))) {
            return tell(Is::Stone, s.high * k.smaller(1.).sqrt(), s.tone + 1.5 * k + 1.2 * (fine - 0.5), soaked);
        }
        // What stands rooted here, over whatever it is rooted in.
        if let Some((is, high, tone)) = self.grows(at, soil, u, v) { return tell(is, high, tone, damp); }
        let crumb = lumps(self.seed ^ 2, u, v, 2.6);
        match soil {
            Soil::Shore => {
                // The wind laid it in ripples, and where water comes over it they are gone.
                let bent = u as f32 * 0.35 + v as f32 + 7. * lumps(self.seed ^ 3, u, v, 14.);
                let wave = (bent * std::f32::consts::TAU / RIPPLE).sine() * (1. - soaked);
                tell(Is::Sand, 2. + 1.6 * wave, 3.6 + 1.6 * wave + 2.4 * (fine - 0.5), soaked)
            }
            Soil::Bed => {
                // Two rows to a tile, turned up by hand, with a furrow between them that keeps the wet.
                let ridge = 0.5 - 0.5 * (part((v as f32 + 0.5) / ROW) * std::f32::consts::TAU).cosine();
                tell(Is::Earth, -4. + 12. * ridge + 3. * (crumb - 0.5) * 2., 1. + 2.6 * ridge + 2.4 * (crumb - 0.5) + (fine - 0.5), (damp + 0.45 * (1. - ridge)).smaller(1.))
            }
            _ => {
                // Feet have pressed a path hard and pale, and earth nobody walks on is loose and dark.
                let pressed = if soil == Soil::Path { 1. } else { 0.35 };
                let hollow = lumps(self.seed ^ 4, u, v, 11.);
                tell(Is::Earth, 4. * hollow + 3. * (1. - 0.5 * pressed) * crumb - 4., 1.4 + 2. * pressed + 2.6 * (crumb - 0.5) + 1.4 * (hollow - 0.5) + 1.2 * (fine - 0.5), damp)
            }
        }
    }
    /// The plant that covers a lump: what it is, how high it is there and how light. Plants stand in tussocks, and what wears them
    /// down begins at the edge of each.
    fn grows(&self, at: usize, soil: Soil, u: i32, v: i32) -> Option<(Is, f32, f32)> {
        let t = self.tufts.get(at).copied().unwrap_or_default();
        // How near it is to the middle of its tussock, and which that is.
        let (p, q) = (u.div_euclid(TUSSOCK), v.div_euclid(TUSSOCK));
        let (mut near, mut own) = (f32::MAX, 0.);
        for b in -1..=1 { for a in -1..=1 {
            let (p, q) = (p + a, q + b);
            let d = |s: u32| dice(self.seed ^ s, p, q);
            let far = (((p as f32 + d(30)) * TUSSOCK as f32 - u as f32 - 0.5).raised(2) + ((q as f32 + d(31)) * TUSSOCK as f32 - v as f32 - 0.5).raised(2)) / (0.6 + 0.8 * d(32));
            if far < near { (near, own) = (far, d(33)); }
        } }
        let out = near.sqrt() / TUSSOCK as f32;
        let fine = dice(self.seed ^ 5, u, v);
        let is = match t.sort { Sort::Fern => Is::Fern, Sort::Reed => Is::Rush, _ => Is::Grass };
        let full = if !self.f.tiles[at].open() { IN_CRACKS } else { COVERS[t.sort as usize] * if soil == Soil::Path { 0.2 } else { 1. } };
        // In the wood little grows on the ground itself, and what fell lies there; and little holds in sand.
        let full = full * match soil { Soil::Wood => 0.45, Soil::Shore => 0.25, _ => 1. };
        // The sixteenth of the tile it is in, whose blades are there or not.
        let (x, y) = (at as i32 % self.f.w * LUMPS, at as i32 / self.f.w * LUMPS);
        let cell = |k: i32, from: i32| (k - from).clamp(0, LUMPS - 1) / (LUMPS / 4);
        let one = 1u16 << (cell(v, y) * 4 + cell(u, x));
        let worn = if t.bare & one != 0 { t.worn.larger(BARE) } else { t.worn * 0.3 };
        let cover = full * (1. - WEARS * worn);
        let edge = out + 0.3 * (fine - 0.5) + 0.35 * (own - 0.5);
        if edge < cover {
            if t.black & one != 0 { return Some((Is::Black, 1. + 2. * fine, 3. * fine)); }
            let k = (1. - out).larger(0.);
            return Some((is, 2. + 7. * k * (0.6 + 0.4 * own), 1.2 + 3.6 * k + 2. * (own - 0.5) + 2.2 * (fine - 0.5)));
        }
        (soil == Soil::Wood && edge < cover + LITTERS).then(|| (Is::Litter, 1. + 3. * own, 7. * own * 0.6 + 3. * fine))
    }
    /// What one sees of the inside where the ground is cut: beds of rock, or earth with stones in it.
    fn cut(&self, u: i32, v: i32, z: i32, soil: Soil) -> Lump {
        // A throw for each place in the ground, whichever way it was cut.
        let fine = dice(self.seed ^ 7 ^ (z as u32).wrapping_mul(0x9e37), u, v);
        let along = u + v;
        let crumb = lumps(self.seed ^ 8, along, z, 3.);
        let stone = lumps(self.seed ^ 9, along, z, 4.) + 0.2 * (fine - 0.5);
        if stone > 0.8 { return Lump { is: Is::Stone, high: (30. * (stone - 0.8)) as i8 + 3, tone: (2. + 2. * fine) as u8, damp: 4 }; }
        Lump { is: if soil == Soil::Shore { Is::Sand } else { Is::Earth }, high: (6. * (crumb - 0.5)) as i8, tone: (1. + 3. * crumb + 1.5 * fine) as u8, damp: 6 }
    }
}

impl World {
    /// What open ground is at a point. None where it is something else: laid, water, or under the roof of a floor below.
    pub fn sod_at(&self, x: f32, y: f32) -> Option<Lump> {
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        if tx < 0 || ty < 0 || tx >= self.floor.w || ty >= self.floor.h || !self.floor.grown(self.floor.idx(x, y)) { return None; }
        let k = |v: f32| ((part(v) * LUMPS as f32) as i32).smaller(LUMPS - 1);
        Some(Here::of(&self.floor, &self.green.tufts, tx, ty).lump(k(x), k(y)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::ThingKind;

    #[test]
    fn exposed_surface_rock_matches_the_generated_bed() {
        let mut w = World::above(crate::land::LAND, crate::Delver::ALL[0]);
        let sites: Vec<_> = (0..w.floor.tiles.len()).filter(|&i| w.floor.slopes(i) && w.floor.soil[i] == Soil::Rock).step_by(7).collect();
        let check = |w: &World, i: usize| {
            let f = &w.floor;
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let sod = f.sod(x, y, 0, &[]);
            let face = f.rock_face(x, y, crate::rock::GROUND, 0, LUMPS);
            assert_eq!(sod.len(), (LUMPS * LUMPS) as usize);
            for (k, (l, rock)) in sod.iter().zip(face).enumerate() {
                let (u, v) = ((k as i32 % LUMPS) as f32 + 0.5, (k as i32 / LUMPS) as f32 + 0.5);
                let (a, b) = (x as f32 + u / LUMPS as f32, y as f32 + v / LUMPS as f32);
                let top = f.bare_at(a, b);
                let scale = crate::tuning::lie::CELLS as f32;
                let cell = ((top * scale).ceil() - 0.5) / scale;
                assert_eq!(l.is.stuff(), f.rock_at(a, b, cell), "exposed rock at {a}, {b}");
                assert_eq!(*l, Lump { damp: l.damp, ..rock.into() }, "the horizontal face at {a}, {b}");
                assert_eq!(w.sod_at(a, b).unwrap().is.stuff(), rock.stuff, "point on the face at {a}, {b}");
            }
        };
        for &i in &sites { check(&w, i); }

        // Begin at the bottom of a quarry that has already gone even through the upper bed.
        let i = sites[0];
        let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
        let at = (x as f32 + 0.5, y as f32 + 0.5);
        let upper = w.sod_at(at.0, at.1).unwrap().is.stuff();
        let mut low = w.floor.bed(i) - 2.;
        while low > w.floor.bed(i) - 20. && w.floor.rock_at(at.0, at.1, low - 0.125) == upper { low -= 0.25; }
        w.floor.sink(i, w.floor.bed(i) - low);
        assert_ne!(w.sod_at(at.0, at.1).unwrap().is.stuff(), upper, "the quarry exposes a lower bed");
        check(&w, i);
        let resumed = World::resume(&w.save_exact()).expect("the quarry is saved");
        check(&resumed, i);
    }

    /// What a foot comes down on out of doors is what lies there, and where a pick has struck often enough the turf is off.
    #[test]
    fn open_ground_is_what_it_looks_like() {
        let mut w = World::lab_land(7);
        let i = (0..w.floor.tiles.len()).find(|i| w.floor.soil[*i] == Soil::Meadow && w.green.tufts[*i].sort == Sort::Grass && w.green.tufts[*i].high > 0.3).unwrap();
        let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
        let bare = |w: &World| w.floor.sod(x, y, 0, &w.green.tufts).iter().filter(|l| !l.is.green()).count();
        let at = (0..LUMPS * LUMPS).map(|k| (x as f32 + (k % LUMPS) as f32 / 16. + 0.03, y as f32 + (k / LUMPS) as f32 / 16. + 0.03));
        for (p, l) in at.zip(w.floor.sod(x, y, 0, &w.green.tufts)) { assert_eq!(w.sod_at(p.0, p.1), Some(l)); assert_eq!(w.underfoot(p.0, p.1).stuff, l.is.stuff()); }
        let was = bare(&w);
        for _ in 0..4 { w.green_trod(x as f32 + 0.5, y as f32 + 0.5, UPROOTS); }
        assert!(bare(&w) > was + 40, "{was} then {}", bare(&w));
        let gate = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).map(|t| (t.x, t.y)).unwrap();
        assert!(w.sod_at(gate.0, gate.1).is_none(), "what somebody built is no sod");
    }
}
