//! What the ground under the country is made of where nobody has dug or built, down to below the last floor. It is a sum and not a
//! store: a seed has its beds, how they lie, and the faults that cut them, and any place is worked out from that when somebody asks.
//!
//! From the top: sand, clay, chalk with its flint, limestone with caverns in it, then sandstone, slate and coal by turns, and granite under all. The beds
//! tilt and fold, the more the deeper; beyond a fault they go on higher or lower. What stands above the yard is sandstone, for only
//! what is hard is still there. Turf and earth are a skin that follows the land, so whoever asks for them says how high that is.
//!
//! Where something is goes by whole numbers alone, so it is the same everywhere. Places are in quarters of a tile, as east, south and
//! up in the country; inside, everything is in 64ths. What is built or dug is for whoever asks first to know.

use gem_matter::same::Alike;
use crate::land::Soil;
use crate::rng::Rng;
use crate::tuning::layers::*;
use gem_matter::Stuff;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Bed { Turf, Earth, Sand, Gravel, Clay, Chalk, Flint, Limestone, Sandstone, Slate, Coal, Granite }
impl Bed {
    pub const ALL: [Bed; 12] = { use Bed::*; [Turf, Earth, Sand, Gravel, Clay, Chalk, Flint, Limestone, Sandstone, Slate, Coal, Granite] };
    /// What it is made of. Turf is earth with grass on it, and chalk is lime.
    pub fn stuff(self) -> Stuff {
        match self {
            Bed::Turf | Bed::Earth => Stuff::Earth, Bed::Sand => Stuff::Sand, Bed::Gravel => Stuff::Gravel, Bed::Clay => Stuff::Clay,
            Bed::Chalk => Stuff::Lime, Bed::Flint => Stuff::Flint, Bed::Limestone => Stuff::Limestone, Bed::Sandstone => Stuff::Sandstone,
            Bed::Slate => Stuff::Slate, Bed::Coal => Stuff::Coal, Bed::Granite => Stuff::Granite,
        }
    }
}
/// What is in one place: which bed, how sound it is and how wet, 255 being all, and whether there is ore in it. `hollow`: water has
/// eaten a cavern out of the bed there, and where that is wet through a stream stands in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lies { pub bed: Bed, pub sound: u8, pub wet: u8, pub ore: bool, pub hollow: bool }
impl Lies {
    /// What occupies this cell. A mineral seam takes the place of its host bed here.
    pub fn stuff(self) -> Stuff {
        match (self.ore, self.bed) {
            (true, Bed::Slate) => Stuff::Iron,
            (true, Bed::Granite) => Stuff::Gold,
            (true, Bed::Limestone) => Stuff::Gem,
            _ => self.bed.stuff(),
        }
    }
}
/// As much of a column as is the same all through, from `low` up to but not with `high`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Run { pub low: i32, pub high: i32, pub is: Lies }

/// A flat sheet through the ground that leans: a fault, or a seam of ore.
#[derive(Clone, Debug)]
struct Sheet { at: [i32; 2], /// Which way is across it, in 1024ths.
    across: [i32; 2], /// How far it goes sideways on its way down, in 64ths.
    lean: i32, /// How far a fault drops what is beyond it, or how thick a seam is to either side.
    by: i32, salt: u32 }
impl Sheet {
    fn new(rng: &mut Rng, lean: (i32, i32), by: (i32, i32)) -> Sheet {
        let at = [rng.int(ABOUT[0] - SHEETS, ABOUT[0] + SHEETS) * TILE, rng.int(ABOUT[1] - SHEETS, ABOUT[1] + SHEETS) * TILE];
        let (x, y) = (rng.int(-999, 999), rng.int(1, 999));
        let long = (x * x + y * y).isqrt();
        let turned = |rng: &mut Rng, v: i32| if rng.int(0, 1) == 0 { v } else { -v };
        let (lean, by) = (rng.int(lean.0, lean.1), rng.int(by.0, by.1));
        Sheet { at, across: [x * ONE / long, y * ONE / long], lean: turned(rng, lean), by, salt: rng.next() }
    }
    /// How far a place is beyond it; less than nothing on this side.
    fn beyond(&self, x: i32, y: i32, z: i32) -> i32 {
        ((x - self.at[0]) * self.across[0] + (y - self.at[1]) * self.across[1]) / ONE + z * self.lean / TILE + wave(self.salt, x, y, BENT.0) * BENT.1 / ONE
    }
}

const TILE: i32 = 64;
const CELL: i32 = TILE / 4;
const ONE: i32 = 1024;
fn mid(cell: i32) -> i32 { cell * CELL + CELL / 2 }
fn roll(salt: u32, at: [i32; 3]) -> Rng { Rng::new(at.iter().fold(salt, |h, v| Rng::new(h ^ *v as u32).next())) }
/// Slow and smooth, from -1024 to 1024, with a new throw every `size`.
fn wave(salt: u32, x: i32, y: i32, size: i32) -> i32 {
    let (i, j) = (x.div_euclid(size), y.div_euclid(size));
    let soft = |v: i32| { let t = v * ONE / size; t * t / ONE * (3 * ONE - 2 * t) / ONE };
    let (s, t) = (soft(x.rem_euclid(size)), soft(y.rem_euclid(size)));
    let at = |i, j| roll(salt, [i, j, 0]).int(-ONE, ONE);
    let along = |j| { let (a, b) = (at(i, j), at(i + 1, j)); a + (b - a) * s / ONE };
    let (a, b) = (along(j), along(j + 1));
    a + (b - a) * t / ONE
}

#[derive(Clone, Debug)]
pub struct Layers { salt: u32, width: i32, stream: i32, tilt: [i32; 2], faults: Vec<Sheet>, seams: Vec<Sheet> }
impl Layers {
    pub fn new(seed: u32) -> Layers {
        let mut rng = Rng::named(seed, "layers");
        let tilt = [rng.int(-TILT, TILT), rng.int(-TILT, TILT)];
        let faults = (0..rng.int(FAULTS.0, FAULTS.1)).map(|_| Sheet::new(&mut rng, FAULT_LEANS, DROPS)).collect();
        // Keep the beds and faults in place when a vein runs out or another comes through.
        let hill = crate::hill::Hill::of(seed);
        let lean = hill.lean();
        let width = CAVES.1 + crate::tuning::hill::WIDER * lean.caves as i32;
        let stream = (STREAM as f32 * lean.run) as i32;
        let mut seams: Vec<_> = (0..SEAMS).map(|_| Sheet::new(&mut rng, SEAM_LEANS, SEAM_THICK)).collect();
        let salt = rng.next();
        seams.resize_with(hill.lodes(SEAMS), || Sheet::new(&mut rng, SEAM_LEANS, SEAM_THICK));
        Layers { salt, width, stream, tilt, faults, seams }
    }
    /// What the ground is made of there, as if it reached up for ever.
    pub fn ground_of(&self, x: i32, y: i32, z: i32) -> Lies { self.over(x, y).at(z) }
    /// The same under the land, whose top is so high there, in 64ths of a tile, and is of that soil. None: that is over the ground.
    pub fn under(&self, x: i32, y: i32, z: i32, top: i32, soil: Soil) -> Option<Lies> { self.over(x, y).under(z, top, soil) }
    /// From the bottom up and without gaps. Whoever wants more than one place of a column asks for this.
    pub fn column(&self, x: i32, y: i32, low: i32, high: i32) -> Vec<Run> {
        let over = self.over(x, y);
        let mut runs: Vec<Run> = vec![];
        for z in low..high {
            let is = over.at(z);
            match runs.last_mut() { Some(r) if r.is == is => r.high = z + 1, _ => runs.push(Run { low: z, high: z + 1, is }) }
        }
        runs
    }
    pub(crate) fn over(&self, x: i32, y: i32) -> Over<'_> {
        let (x, y) = (mid(x), mid(y));
        let tilt = ((x - ABOUT[0] * TILE) * self.tilt[0] + (y - ABOUT[1] * TILE) * self.tilt[1]) / ONE;
        let fold: i32 = FOLDS.iter().zip(1..).map(|((size, high), k)| wave(self.salt ^ k, x, y, *size) * high / ONE).sum();
        // No foot moves by more than a quarter of the thinner bed beside it, so none gets past the next.
        let feet = std::array::from_fn(|k| {
            let thick = |k: usize| BEDS[k].1 - if k == 0 { 0 } else { BEDS[k - 1].1 };
            BEDS[k].1 + wave(self.salt ^ (16 + k as u32), x, y, FEET) * (thick(k).smaller(if k + 1 < BEDS.len() { thick(k + 1) } else { thick(k) }) / 4) / ONE
        });
        Over { of: self, x, y, lies: tilt + fold, feet }
    }
}

/// All that is the same up and down a column.
pub(crate) struct Over<'a> { of: &'a Layers, x: i32, y: i32, lies: i32, feet: [i32; BEDS.len()] }
impl Over<'_> {
    pub(crate) fn at(&self, z: i32) -> Lies {
        let (x, y, z) = (self.x, self.y, mid(z));
        let (mut drop, mut sound) = (self.lies, 255);
        for f in &self.of.faults {
            let d = f.beyond(x, y, z);
            if d > 0 { drop += f.by; }
            if d.abs() < BROKEN { sound = BROKEN_SOUND; }
        }
        // What lies on top came last, and has not been bent as the old beds have.
        let deep = YARD - z;
        let deep = deep - drop * deep.clamp(0, BENDS) / BENDS;
        let nth = self.feet.iter().position(|f| deep < *f);
        let bed = nth.map_or(Bed::Granite, |k| BEDS[k].0);
        let bed = match bed {
            Bed::Chalk if self.flint(deep - self.feet[nth.unwrap() - 1]) => Bed::Flint,
            Bed::Sand if self.lens(z) => Bed::Gravel,
            Bed::Sandstone if deep > self.feet[0] && self.lens(z) => Bed::Clay,
            b => b,
        };
        let wet = match bed {
            // Rain comes down to the clay and stands on it.
            Bed::Sand | Bed::Gravel => { let foot = self.feet[nth.unwrap()]; if foot - deep < HANGS { 255 } else { DAMP } }
            Bed::Sandstone if deep > self.feet[0] => 255,
            Bed::Clay | Bed::Chalk | Bed::Limestone => DAMP,
            _ => 0,
        };
        let ore = matches!(bed, Bed::Granite | Bed::Slate | Bed::Limestone) && self.of.seams.iter().any(|s| s.beyond(x, y, z).abs() < s.by && wave(s.salt ^ 1, x + z, y - z, SEAM_LONG) > SEAM_GAPS);
        match nth.filter(|_| bed == Bed::Limestone).and_then(|k| self.cave(deep - self.feet[k - 1], self.feet[k] - self.feet[k - 1])) {
            Some(stream) => Lies { bed, sound, wet: if stream { 255 } else { 0 }, ore: false, hollow: true },
            None => Lies { bed, sound, wet, ore, hollow: false },
        }
    }
    /// Whether a cavern is so far down in a bed that is so thick, and whether its stream is there. They wind through it halfway down,
    /// here so low that one crawls and there as wide as a hall. Under one seed most of them hang together, under another a third.
    fn cave(&self, down: i32, thick: i32) -> Option<bool> {
        let off = wave(self.of.salt ^ 48, self.x, self.y, CAVES.0).abs();
        let wide = self.of.width + wave(self.of.salt ^ 49, self.x, self.y, CAVES.0 / 2) * CAVES.2 / ONE;
        if off >= wide { return None; }
        let high = thick * CAVE_HIGH / 100 * (wide * wide - off * off) / (wide * wide);
        let under = down - thick / 2;
        (under.abs() < high).then_some(under > thick * CAVE_HIGH / 100 - self.of.stream)
    }
    pub(crate) fn under(&self, z: i32, top: i32, soil: Soil) -> Option<Lies> {
        let deep = top - mid(z);
        if deep < 0 { return None; }
        let earth = EARTH.0 + wave(self.of.salt ^ 10, self.x, self.y, EARTH.2) * EARTH.1 / ONE;
        let skin = match soil {
            Soil::Rock => None,
            Soil::Shore if deep < earth => Some(Bed::Sand),
            Soil::Meadow | Soil::Wood | Soil::Marsh if deep < TURF => Some(Bed::Turf),
            _ if deep < earth => Some(Bed::Earth),
            _ => None,
        };
        Some(skin.map_or_else(|| self.at(z), |bed| Lies { bed, sound: 255, wet: if soil == Soil::Marsh { 255 } else { DAMP }, ore: false, hollow: false }))
    }
    /// Whether a piece of flint lies so far down in the chalk: in bands, each with its own gaps.
    fn flint(&self, down: i32) -> bool {
        let (apart, thick, long, gaps) = FLINT;
        down.rem_euclid(apart) >= apart - thick && wave(self.of.salt ^ (32 + down.div_euclid(apart) as u32), self.x, self.y, long) > gaps
    }
    /// Whether an egg of something else lies there. Each has a block of the ground to itself, and is whole within it.
    fn lens(&self, z: i32) -> bool {
        let (p, size) = ([self.x, self.y, z], [LENS[0].0, LENS[0].0, LENS[1].0]);
        let at: [i32; 3] = std::array::from_fn(|k| p[k].div_euclid(size[k]));
        let mut rng = roll(self.of.salt ^ 11, at);
        if rng.int(0, 99) >= LENSES { return false; }
        let far: i64 = [0, 0, 1].iter().enumerate().map(|(k, i)| {
            let r = rng.int(LENS[*i].1, LENS[*i].2);
            let d = (p[k] - at[k] * size[k] - rng.int(r, size[k] - r)) as i64 * ONE as i64 / r as i64;
            d * d
        }).sum();
        far < (ONE as i64).pow(2)
    }
}
