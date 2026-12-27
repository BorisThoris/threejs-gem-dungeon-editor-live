//! Clouds over the place above. They are grains of water like any other, only few and large: far things need no more. They hang
//! in a grid of their own that goes with the wind and joins up at its edges, so what drifts off on one side comes in on the other.
//! A cloud grows and goes a grain at a time, where the air rises; nothing here rolls the run's dice.
//! Below ground there is no sky, and none of this is there.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::sky::Weather;
use crate::state::*;
use crate::tuning::{DT, clouds::*};
use std::sync::OnceLock;

/// Grains across the sky each way, and the most that lie over one another.
pub const ACROSS: usize = 128;
pub const LAYERS: usize = 14;
/// Tiles across one grain, how high the lowest of them hang, and how far it is until the sky begins again.
pub const PUFF: f32 = 3.;
pub const LOFT: f32 = 44.;
/// Parts of water in one grain.
pub const WHOLE: i64 = 16;
pub const ROUND: f32 = ACROSS as f32 * PUFF;

#[derive(Clone, Default)]
pub struct Clouds {
    /// Which grains are there: a bit for each layer, the lowest first, by column. Empty where there is no sky.
    pub grains: Vec<u16>,
    /// How far the wind has carried all of it, in tiles.
    pub drift: (f32, f32),
    /// Water a column carries beyond what its grains are made of, in parts of a grain: the more, the darker. And whether it lets go of it.
    pub load: Vec<u8>, pub pours: Vec<bool>,
    /// What has gathered in a column by its rubbing, 0 to 255: only one that stands high and pours gets any.
    pub charge: Vec<u8>,
    /// How warm the air is that comes up into a column from fires below. Warm air keeps its water unseen.
    pub warm: Vec<u8>,
    /// Water in the air that nobody sees, in the same parts; and what has come in with the wind, gone out with it, and fallen.
    pub air: i64, pub came: i64, pub went: i64, pub fell: i64,
    /// Less than a part, come up from below.
    waits: f32,
    /// How much more readily the air rises over each place of the land: over water and over hills.
    lifts: Vec<f32>, wide: usize,
    /// How hard it comes down on the land, all of it taken together, 0 to 1.
    pub shed: f32,
    /// The column looked at next; and what weather somebody had asked for when it was last looked at.
    turn: usize, asked: Option<Weather>,
}
crate::pack::pack!(Clouds { grains, drift, load, pours, charge, warm, air, came, went, fell, waits, lifts, wide, shed, turn, asked });
impl Clouds {
    /// As many of everything as there are columns, or no sky at all; and no more water than could ever have come.
    pub(crate) fn sane(&self) -> bool {
        let n = self.grains.len();
        [0, ACROSS * ACROSS].contains(&n) && [self.load.len(), self.pours.len(), self.charge.len(), self.warm.len()] == [n; 4] && self.turn <= n
            && self.grains.iter().all(|g| g >> LAYERS == 0) && [self.air, self.came, self.went, self.fell].iter().all(|a| a.unsigned_abs() < 1 << 50)
            && (0. ..=1.).contains(&self.waits) && (0. ..=1.).contains(&self.shed) && self.wide <= self.lifts.len()
    }
}

/// What the weather asks of the clouds.
#[derive(Clone, Copy, Debug)]
pub struct Asks { pub clock: f64, /// Of the wind over the ground, in tiles a second.
    pub wind: (f32, f32), /// How much of the sky is to be covered, and how hard it is to rain or snow, 0 to 1.
    pub cover: f32, pub falls: f32 }

fn dice(a: u32, b: u32, c: u32) -> f32 {
    let h = (a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35) ^ c.wrapping_mul(0x27d4_eb2f)).wrapping_mul(0x9e37_79b1);
    let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    ((h ^ h >> 13) >> 8) as f32 / 16777216.
}
fn soft(f: f32) -> f32 { f * f * (3. - 2. * f) }
/// Lumps, 0 to 1, `n` of them across the sky, that meet at its edges.
fn lumps(what: u32, n: u32, x: f32, y: f32) -> f32 {
    let (x, y) = (x * n as f32 / ACROSS as f32, y * n as f32 / ACROSS as f32);
    let (i, j, u, v) = (x as u32, y as u32, soft(x.fract()), soft(y.fract()));
    let at = |a: u32, b: u32| dice(what, (i + a) % n, (j + b) % n);
    let (a, b) = (at(0, 0) + (at(1, 0) - at(0, 0)) * u, at(0, 1) + (at(1, 1) - at(0, 1)) * u);
    a + (b - a) * v
}
/// The same, and going over into others without a stop.
fn stirred(what: u32, n: u32, x: f32, y: f32, age: f64, every: f64) -> f32 {
    let t = age / every;
    let (i, f) = (t.floor() as u32, soft(t.fract() as f32));
    let a = lumps(what ^ i << 8, n, x, y);
    a + (lumps(what ^ (i + 1) << 8, n, x, y) - a) * f
}
/// How readily a grain is held at each place of the grid, by itself: flat below, heaped above, in lobes of a few grains.
fn heaps() -> &'static [f32] {
    static MADE: OnceLock<Vec<f32>> = OnceLock::new();
    MADE.get_or_init(|| {
        let slab = |what: u32, n: u32, high: f32, x: usize, y: usize, z: usize| {
            let h = z as f32 * high;
            let (k, f) = (h.floor() as u32, soft(h.fract()));
            let a = lumps(what + k, n, x as f32, y as f32);
            a + (lumps(what + k + 1, n, x as f32, y as f32) - a) * f
        };
        (0..ACROSS * ACROSS * LAYERS).map(|i| {
            let (z, x, y) = (i % LAYERS, i / LAYERS % ACROSS, i / LAYERS / ACROSS);
            let up = (z as f32 + 0.5) / LAYERS as f32;
            (slab(100, 26, 0.3, x, y, z) - 0.5) * LOBES + (slab(200, 101, 0.9, x, y, z) - 0.5) * CURLS - up * HEAVES - 0.1 * (-up * 9.).exponential()
        }).collect()
    })
}

/// The grains that would hang in a column if it had time to gather them.
fn wants(i: usize, clock: f64, cover: f32, lift: f32) -> u16 {
    let (x, y) = ((i % ACROSS) as f32, (i / ACROSS) as f32);
    let rises = stirred(1, 8, x, y, clock, STIRS) * (1. - RAGGED) + stirred(2, 21, x, y, clock, STIRS * 0.6) * RAGGED;
    let much = rises + lift - (BARE + (FULL - BARE) * cover);
    if much < THINNEST { return 0; }
    heaps()[i * LAYERS..(i + 1) * LAYERS].iter().enumerate().fold(0, |bits, (z, h)| bits | ((much * STANDS + h > 0.) as u16) << z)
}

/// Parts of water in the unseen air for a sky as covered as this: always enough to make those clouds of, and to load them.
fn damp(cover: f32) -> i64 { ((AIR_FAIR + (AIR_FULL - AIR_FAIR) * cover) * (ACROSS * ACROSS) as f32 * WHOLE as f32) as i64 }

impl Clouds {
    /// Where the wind has carried them. All else about them follows from the weather, and gathers again by itself.
    pub(crate) fn to_text(&self) -> String { if self.drift == (0., 0.) { String::new() } else { format!(" clouds={},{}", self.drift.0, self.drift.1) } }
    /// As `to_text` wrote it. Nonsense, or nothing, is a sky that has not moved.
    pub(crate) fn blown(&mut self, s: Option<&str>) {
        let v: Vec<f32> = s.unwrap_or("").split(',').filter_map(|n| n.parse().ok()).collect();
        self.drift = match v[..] { [x, y] if x.is_finite() && y.is_finite() => (x.rem_euclid(ROUND), y.rem_euclid(ROUND)), _ => (0., 0.) };
    }
    /// The sky over a land as this weather has it once it has settled.
    pub fn new(asks: Asks, lifts: Vec<f32>, wide: usize) -> Clouds { Clouds::carried(asks, lifts, wide, (0., 0.)) }
    /// The same, after the wind has carried it so far.
    fn carried(asks: Asks, lifts: Vec<f32>, wide: usize, drift: (f32, f32)) -> Clouds {
        let n = ACROSS * ACROSS;
        let mut c = Clouds { grains: vec![0; n], load: vec![0; n], pours: vec![false; n], charge: vec![0; n], warm: vec![0; n], air: damp(asks.cover), lifts, wide, drift, ..Default::default() };
        for i in 0..n {
            c.grains[i] = wants(i, asks.clock, asks.cover, c.lift(i));
            if asks.falls > 0. && c.bears(i) { (c.load[i], c.pours[i]) = ((BRIMS as f32 * asks.falls).larger(SPENT as f32 + 1.) as u8, true); if c.grains[i].count_ones() >= TOWERS { c.charge[i] = SPARKS; } }
        }
        c.came = c.held();
        c
    }
    /// All the water there is up there, seen and unseen.
    pub fn held(&self) -> i64 { self.air + self.grains.iter().map(|g| g.count_ones() as i64 * WHOLE).sum::<i64>() + self.load.iter().map(|l| *l as i64).sum::<i64>() }
    /// Nothing is lost up there and nothing made.
    pub fn audit(&self) -> Result<(), String> { let (is, ought) = (self.held(), self.came - self.went - self.fell); if is == ought { Ok(()) } else { Err(format!("the sky holds {is} parts of water and should hold {ought}")) } }
    /// Whether a column stands high enough to grow heavy.
    fn bears(&self, i: usize) -> bool { self.grains[i].count_ones() >= HEAVY }
    /// The middle of a column, in tiles of the land.
    pub fn stands(&self, i: usize) -> (f32, f32) {
        let k = |v: usize, d: f32| ((v as f32 + 0.5) * PUFF + d).rem_euclid(ROUND);
        (k(i % ACROSS, self.drift.0), k(i / ACROSS, self.drift.1))
    }
    fn lift(&self, i: usize) -> f32 {
        let (x, y) = self.stands(i);
        let (x, y) = ((x / PUFF) as usize, (y / PUFF) as usize);
        if x < self.wide { self.lifts.get(y * self.wide + x).copied().unwrap_or(0.) } else { 0. }
    }
    /// The next few columns. Each takes in or lets go of one grain at most, from below and from the top; then it drinks, or pours.
    pub fn step(&mut self, asks: Asks) {
        if self.grains.is_empty() { return; }
        self.drift = ((self.drift.0 + asks.wind.0 * HIGHER * DT).rem_euclid(ROUND), (self.drift.1 + asks.wind.1 * HIGHER * DT).rem_euclid(ROUND));
        // The wind brings damp air in, or dry.
        let blows = (damp(asks.cover) - self.air) / BLOWS_IN;
        self.air += blows;
        if blows > 0 { self.came += blows; } else { self.went -= blows; }
        for _ in 0..LOOKS {
            // All over the sky, and not along a line that could be seen.
            self.turn = (self.turn + 1) % self.grains.len();
            let i = self.turn * 6151 % self.grains.len();
            let has = self.grains[i];
            let wants = if self.warm[i] >= PARTS { 0 } else { wants(i, asks.clock, asks.cover, self.lift(i)) };
            let (more, less) = (wants & !has, has & !wants);
            if less != 0 {
                // Warm air takes half of it at a time.
                let n = if self.warm[i] >= PARTS { less.count_ones().div_ceil(2) } else { 1 };
                for _ in 0..n { self.grains[i] ^= 1 << (self.grains[i] & less).ilog2(); }
                self.air += n as i64 * WHOLE;
            }
            else if more != 0 && self.air >= WHOLE { self.grains[i] ^= 1 << more.trailing_zeros(); self.air -= WHOLE; }
            self.warm[i] = self.warm[i].saturating_sub(COOLS);
            let load = self.load[i] as i64;
            // A thin cloud holds nothing back; a high one drinks while the weather is for rain, and dries when it is not.
            let drinks = if asks.falls > 0. && self.bears(i) { ((DRINKS as f32 * asks.falls).ceil() as i64).smaller(self.air).smaller(BRIMS as i64 - load) } else { -(load.smaller(DRIES)) };
            let load = load + drinks;
            self.air -= drinks;
            self.pours[i] = if self.pours[i] { load > SPENT as i64 } else { load >= BRIMS as i64 };
            let falls = if self.pours[i] { (load * FALLS + BRIMS as i64 / 2) / BRIMS as i64 } else { 0 };
            self.fell += falls;
            self.load[i] = (load - falls) as u8;
            let rubs = self.pours[i] && self.grains[i].count_ones() >= TOWERS;
            self.charge[i] = if rubs { self.charge[i].saturating_add(CHARGES) } else { self.charge[i].saturating_sub(LEAKS) };
        }
    }
    /// So many parts of water from below. What does not make a whole part yet waits for more.
    fn takes(&mut self, x: f32, y: f32, parts: f32) {
        if self.grains.is_empty() || !(parts > 0. && parts.is_finite()) { return; }
        self.waits += parts;
        let whole = self.waits.floor() as i64;
        self.waits -= whole as f32;
        let i = self.over(x, y);
        let holds = if self.grains[i] == 0 { 0 } else { whole.smaller(255 - self.load[i] as i64) };
        self.load[i] += holds as u8;
        self.air += whole - holds;
        self.came += whole;
    }
    /// Warm air from a fire as hot as this, 1 for a tile of burning wood. It widens on its way up.
    fn heats(&mut self, x: f32, y: f32, hot: f32) {
        if self.grains.is_empty() || !(hot > 0. && hot.is_finite()) { return; }
        for k in 0..9 {
            let i = self.over(x + (k % 3 - 1) as f32 * PUFF, y + (k / 3 - 1) as f32 * PUFF);
            self.warm[i] = self.warm[i].saturating_add((hot * WARMS) as u8);
        }
    }
    pub fn charge_at(&self, x: f32, y: f32) -> u8 { self.charge.get(self.over(x, y)).copied().unwrap_or(0) }
    pub(crate) fn waits(&self) -> f32 { self.waits }
    /// Whether any of them has enough for a stroke.
    pub fn charged(&self) -> bool { self.charge.iter().any(|c| *c >= SPARKS) }
    /// A stroke takes the charge of the whole cloud round there.
    pub(crate) fn spend(&mut self, x: f32, y: f32) {
        for b in -SPENDS..=SPENDS { for a in -SPENDS..=SPENDS { let i = self.over(x + a as f32 * PUFF, y + b as f32 * PUFF); if let Some(c) = self.charge.get_mut(i) { *c = 0; } } }
    }
    /// How hard it comes down on a spot, 0 to 1: as hard as the cloud over it is full.
    pub fn falls_at(&self, x: f32, y: f32) -> f32 {
        if self.grains.is_empty() { return 0.; }
        let i = self.over(x, y);
        if self.pours[i] { (self.load[i] as f32 / BRIMS as f32).smaller(1.) } else { 0. }
    }
    fn over_land(&self) -> f32 {
        let n = self.lifts.len().max(1);
        (0..n).map(|k| self.falls_at((k % self.wide.max(1)) as f32 * PUFF + PUFF / 2., (k / self.wide.max(1)) as f32 * PUFF + PUFF / 2.)).sum::<f32>() / n as f32
    }
    /// The column over a spot of the land, by its place in `grains`.
    pub fn over(&self, x: f32, y: f32) -> usize {
        let k = |v: f32| ((v / PUFF).rem_euclid(ACROSS as f32) as usize).smaller(ACROSS - 1);
        k(y - self.drift.1) * ACROSS + k(x - self.drift.0)
    }
}

impl World {
    fn clouds_asked(&self) -> Asks {
        let s = &self.sky;
        Asks { clock: s.clock, wind: (s.blows.0 * s.wind, s.blows.1 * s.wind), cover: s.cloud, falls: (s.front.0 + s.front.1).smaller(1.) }
    }
    /// A floor has been opened: over the land there are clouds, and below there are none.
    pub(crate) fn clouds_lay(&mut self) {
        (self.sky.rain, self.sky.snow) = (0., 0.);
        if !self.sky.on { self.clouds = Clouds { drift: self.clouds.drift, ..Default::default() }; return; }
        let (f, step) = (&self.floor, PUFF as i32);
        let wide = (f.w + step - 1) / step;
        let lifts = (0..wide * ((f.h + step - 1) / step)).map(|i| {
            let (mut sum, mut n) = (0., 0.);
            for y in (i / wide * step..(i / wide + 1) * step).take_while(|y| *y < f.h) { for x in (i % wide * step..(i % wide + 1) * step).take_while(|x| *x < f.w) {
                let k = (y * f.w + x) as usize;
                // A rock's top is its ceiling. Air has to go over both.
                let high = if f.tiles[k].open() { f.ground[k] } else { f.ceil[k] };
                sum += if f.tiles[k] == Tile::Water { OVER_WATER } else { (high.larger(0.) * OVER_HILLS).smaller(OVER_HILLS_MOST) };
                n += 1.;
            } }
            sum / Alike::larger(n, 1.)
        }).collect();
        // The wind may have carried them a long way since the run began.
        self.clouds = Clouds::carried(self.clouds_asked(), lifts, wide as usize, self.clouds.drift);
        self.clouds.asked = self.sky.fixed;
        self.clouds.shed = self.clouds.over_land();
        (self.sky.rain, self.sky.snow) = self.showers();
    }
    /// Rain and snow out of the cloud over the player, who hears it under a roof as well.
    fn showers(&self) -> (f32, f32) {
        let falls = self.clouds.falls_at(self.player.x, self.player.y);
        if self.sky.snows() { (0., falls) } else { (falls, 0.) }
    }
    pub(crate) fn clouds_step(&mut self) {
        // Whoever says what the weather is gets it at once, and does not wait for it to gather.
        if self.sky.on && self.clouds.asked != self.sky.fixed { self.clouds_lay(); }
        self.clouds.step(self.clouds_asked());
        if !self.sky.on { return; }
        if self.sim.beat.is_multiple_of(SUMS) {
            self.clouds.shed = self.clouds.over_land();
            for f in self.fires.iter().filter(|f| self.sky.over((f.y * self.floor.w + f.x) as usize)) { self.clouds.heats(f.x as f32 + 0.5, f.y as f32 + 0.5, f.heat); }
        }
        // Walking out of a shower takes a moment.
        let (rain, snow) = self.showers();
        let s = &mut self.sky;
        (s.rain, s.snow) = (s.rain + (rain - s.rain) * EASES * DT, s.snow + (snow - s.snow) * EASES * DT);
        if s.rain < DROP { s.rain = 0.; }
        if s.snow < DROP { s.snow = 0.; }
    }
    /// Steam that has risen out of the open, in cells of water: into the cloud over it, or into the air if there is none.
    pub fn cloud_takes(&mut self, x: f32, y: f32, cells: f32) { if self.sky.over(self.floor.idx(x, y)) { self.clouds.takes(x, y, cells * PARTS_A_CELL); } }
    /// How hard it rains or snows on a spot of the land, 0 to 1: out of the cloud over it, and out of nothing else.
    pub fn falls_on(&self, x: f32, y: f32) -> f32 {
        let tile = self.floor.idx(x, y);
        if self.sky.over(tile) && !self.floor.shelter_roof(tile) { self.clouds.falls_at(x, y) } else { 0. }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FINE: Asks = Asks { clock: 0., wind: (1.5, 0.), cover: 0.25, falls: 0. };
    const WET: Asks = Asks { cover: 1., falls: 0.65, ..FINE };
    fn sky(a: Asks) -> Clouds { Clouds::new(a, vec![0.; 38 * 32], 38) }
    fn many(c: &Clouds) -> u32 { c.grains.iter().map(|g| g.count_ones()).sum() }
    fn run(c: &mut Clouds, a: Asks, secs: u32) { for _ in 0..secs * 60 { c.step(a); } c.audit().unwrap(); }

    #[test]
    fn a_fine_sky_has_clouds_and_more_blue() {
        for k in 0..12 {
            let c = sky(Asks { clock: k as f64 * 397., ..FINE });
            let over = c.grains.iter().filter(|g| **g != 0).count() as f32 / c.grains.len() as f32;
            assert!((0.12..0.5).contains(&over), "{over} of the sky at {k}");
            assert!(c.grains.iter().all(|g| g >> LAYERS == 0) && c.grains.iter().any(|g| g.count_ones() > 7), "none of them stands high");
        }
        assert!(many(&sky(Asks { cover: 0.9, ..FINE })) > 2 * many(&sky(FINE)));
    }
    /// What goes off on one side has to come in on the other: no seam is rougher than the rest of the sky.
    #[test]
    fn the_sky_joins_up_at_its_edges() {
        let c = sky(Asks { cover: 0.5, ..FINE });
        let step = |x: usize| (0..ACROSS).map(|y| (c.grains[y * ACROSS + x] ^ c.grains[y * ACROSS + (x + 1) % ACROSS]).count_ones()).sum::<u32>();
        let worst = (0..ACROSS - 1).map(step).max().unwrap();
        assert!(step(ACROSS - 1) <= worst, "{} at the seam, {worst} elsewhere", step(ACROSS - 1));
    }
    #[test]
    fn they_go_with_the_wind_and_change_a_grain_at_a_time() {
        let mut c = sky(FINE);
        let (at, first) = (c.over(50., 50.), c.grains.clone());
        for k in 0..60 * 120 {
            let was = c.grains.clone();
            c.step(Asks { clock: k as f64 / 60., ..FINE });
            assert!(was.iter().zip(&c.grains).all(|(a, b)| (a ^ b).count_ones() < 2));
        }
        assert_eq!(c.over(50. + 1.5 * HIGHER * 120., 50.), at);
        let moved: u32 = first.iter().zip(&c.grains).map(|(a, b)| (a ^ b).count_ones()).sum();
        assert!(moved > 200 && moved < many(&c), "{moved} of {}", many(&c));
    }
    #[test]
    fn what_rains_was_in_the_cloud() {
        let mut c = sky(FINE);
        run(&mut c, FINE, 60);
        assert_eq!((c.fell, c.over_land()), (0, 0.));
        // It gathers first, and only then does it rain.
        run(&mut c, WET, 20);
        assert_eq!(c.fell, 0);
        let (mut most, mut sum) = (0f32, 0.);
        for _ in 0..40 { run(&mut c, WET, 10); most = most.larger(c.over_land()); sum += c.over_land(); }
        println!("it rains {:.2} of what was asked for, at most {most:.2}; {} parts fell, {} came", sum / 40. / WET.falls, c.fell, c.came);
        assert!(c.fell > 0 && most > 0.3);
        // Rained out: what is up there is what came, less what went and what fell, to the last part.
        run(&mut c, FINE, 200);
        let fell = c.fell;
        run(&mut c, FINE, 30);
        assert!(c.fell == fell && c.load.iter().all(|l| *l == 0) && many(&c) < 2 * many(&sky(FINE)));
    }
    #[test]
    fn steam_from_below_comes_down_again() {
        let mut c = sky(FINE);
        run(&mut c, FINE, 30);
        let i = (0..c.grains.len()).find(|i| c.grains[*i].count_ones() >= HEAVY).unwrap();
        let (x, y) = c.stands(i);
        let was = c.held();
        for _ in 0..1000 { c.takes(x, y, 0.2); }
        assert!((199..=200).contains(&(c.held() - was)), "{}", c.held() - was);
        c.audit().unwrap();
        run(&mut c, FINE, 10);
        assert!(c.fell > 0, "a full cloud holds it all");
    }
    #[test]
    fn a_great_fire_parts_the_cloud_over_it_and_a_small_one_does_not() {
        // The wind carries them over it, so what it parted lies to the lee.
        let grains = |tiles: usize, wind: f32, from: i32| {
            let asks = Asks { cover: 1., wind: (wind, 0.), ..FINE };
            let mut c = sky(asks);
            for k in 0..60 * 40 {
                if k % SUMS == 0 { for t in 0..tiles { c.heats(30.5 + (t % 3) as f32, 50.5 + (t / 3) as f32, 1.); } }
                c.step(asks);
            }
            c.audit().unwrap();
            (from..from + 8).map(|k| c.grains[c.over(30.5 + k as f32 * PUFF, 50.5)].count_ones()).sum::<u32>()
        };
        let (none, small, great) = (grains(0, 1.5, 5), grains(1, 1.5, 5), grains(9, 1.5, 5));
        assert!(none > 20 && small == none && great * 2 < none, "{none} without a fire, {small} over a small one, {great} over a great one");
        // Still air stays over a fire for as long as it burns.
        assert_eq!(grains(1, 0., -4), grains(0, 0., -4));
    }
    /// A sky without a cloud over it leaves a spot dry, however hard it rains elsewhere.
    #[test]
    fn it_rains_only_from_a_cloud() {
        let mut c = sky(WET);
        run(&mut c, WET, 30);
        for i in 0..c.grains.len() { let (x, y) = c.stands(i); if c.grains[i] == 0 && c.load[i] == 0 { assert_eq!(c.falls_at(x, y), 0.); } }
        assert!((0..c.grains.len()).any(|i| { let (x, y) = c.stands(i); c.over(x, y) == i && c.falls_at(x, y) > 0.3 }));
    }
    #[test]
    fn only_a_high_cloud_that_pours_is_charged_and_a_stroke_empties_it() {
        let mut c = sky(FINE);
        run(&mut c, FINE, 60);
        assert!(!c.charged());
        let c = &mut sky(WET);
        run(c, WET, 60);
        assert!(c.charged() && (0..c.grains.len()).all(|i| c.charge[i] < SPARKS || c.grains[i] != 0));
        let i = (0..c.grains.len()).find(|i| c.charge[*i] >= SPARKS).unwrap();
        let (x, y) = c.stands(i);
        c.spend(x, y);
        assert_eq!(c.charge_at(x, y), 0);
    }
    #[test]
    fn they_gather_over_water_and_hills() {
        // One lake may well have blue sky over it at any one time: a wide one, at a dozen times.
        let there = |c: &Clouds| (0..32).flat_map(|y| (0..38).map(move |x| y * ACROSS + x)).map(|i| c.grains[i].count_ones()).sum::<u32>();
        let (mut dry, mut wet) = (0, 0);
        for k in 0..12 {
            let a = Asks { clock: k as f64 * 397., ..FINE };
            let (flat, lake) = (sky(a), Clouds::new(a, vec![OVER_WATER; 38 * 32], 38));
            assert_eq!(many(&lake) - there(&lake), many(&flat) - there(&flat), "it has no business elsewhere");
            (dry, wet) = (dry + there(&flat), wet + there(&lake));
        }
        assert!(wet * 10 > dry * 11, "{wet} over water against {dry}");
    }
    #[test]
    fn they_hang_where_they_did_when_a_run_is_taken_up_again() {
        let mut c = Clouds { drift: (12.5, 301.), ..Default::default() };
        let t = c.to_text();
        c.blown(None);
        assert_eq!(c.drift, (0., 0.));
        c.blown(t.strip_prefix(" clouds="));
        assert_eq!(c.drift, (12.5, 301.));
        for bad in ["", "1", "a,b", "NaN,2", "1,inf", "1,2,3"] { c.blown(Some(bad)); assert_eq!(c.drift, (0., 0.), "{bad}"); }
    }
    #[test]
    fn the_same_sky_twice_and_none_below() {
        let go = || { let mut w = World::lab_land(3); for _ in 0..600 { w.step(&Input::default()); } w.clouds };
        let (a, b) = (go(), go());
        assert!(a.grains == b.grains && a.drift == b.drift && a.drift != (0., 0.) && !a.grains.is_empty());
        let mut w = World::new(7, crate::data::Delver::ALL[0]);
        w.step(&Input::default());
        assert!(w.clouds.grains.is_empty());
    }
}
