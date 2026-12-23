//! What is over the open places: the hour, the light, the wind and the weather. All of it follows from a seed and a clock and
//! nothing else, so a save keeps the clock. What the weather leaves behind (`soaked`, `lying`) is kept beside it. Whatever has
//! a roof over it knows none of this. Rain is the water there is already, laid in the hollows of the ground; cold is the air
//! `heat` has always asked about.

use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, clouds::SPARKS, sky::*, wet::CELLS};
use gem_matter::{Meet, Stuff, bank::{AIR, sears}, meet};
use std::f32::consts::{PI, TAU};

/// Where a light in the sky stands, for a world where y runs south, and how much there is of it: 0 below the edge of the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine { pub to: (f32, f32, f32), pub much: f32, pub rgb: [f32; 3] }

/// So much of each, 0 to 1. For whoever wants a certain weather and will not wait for it.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Weather { pub hour: f32, pub cloud: f32, pub rain: f32, pub snow: f32, pub mist: f32, /// Tiles a second.
    pub wind: f32, /// Degrees.
    pub warm: f32 }

#[derive(Clone, Debug, Default)]
pub struct Sky {
    /// Some of this floor has no roof. Where none has, the clock goes on and nothing else does.
    pub on: bool,
    /// What its weather is drawn from, and seconds since the first morning.
    pub seed: u32, pub clock: f64,
    /// 0..24; 12 is noon. Then 0 to 1 each.
    pub hour: f32, pub cloud: f32, /// What comes down round the player. Elsewhere it is another matter: see `World::rains_on`.
    pub rain: f32, pub snow: f32, pub mist: f32,
    /// How much rain and snow the weather is for. What does fall, and where, is for the clouds to say.
    pub front: (f32, f32),
    /// How fast it blows, in tiles a second, the way it goes, and how far the gusts have come: see `gust`.
    pub wind: f32, pub blows: (f32, f32), pub drift: f32,
    /// Degrees in the shade, as `bank::AIR`.
    pub warm: f32,
    /// How full the ground is of water, and how deep snow lies, 0 to 1 each.
    pub soaked: f32, pub lying: f32,
    /// Lightning: 1 as it strikes, gone in a moment. Whoever draws it has to ask whether flashes are wanted.
    pub flash: f32,
    /// Somebody wants it like this.
    pub fixed: Option<Weather>,
    /// Tiles with nothing over them; cells rain stands in, lowest first; and cells of standing water by a shore.
    open: Vec<bool>, hollows: Vec<u32>, shores: Vec<u32>, turn: usize,
}

fn dice(seed: u32, a: u32, b: u32) -> f32 { let h = (seed ^ a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35)).wrapping_mul(0x9e37_79b1); let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); ((h ^ h >> 13) >> 8) as f32 / 16777216. }
/// Goes from one throw to the next in `every` seconds, without a corner.
fn slow(seed: u32, what: u32, clock: f64, every: f64) -> f32 {
    let t = clock / every;
    let (i, f) = (t.floor(), t.fract() as f32);
    let (a, b) = (dice(seed, what, i as u32), dice(seed, what, (i as u32).wrapping_add(1)));
    a + (b - a) * f * f * (3. - 2. * f)
}
fn over(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }

/// What the weather is at a time. The first hours are fair, whatever the dice say.
pub fn weather(seed: u32, clock: f64) -> Weather {
    let hour = ((clock / DAY * 24. + FIRST_HOUR as f64) % 24.) as f32;
    let settled = over(0., FAIR, clock as f32);
    let front = slow(seed, 1, clock, FRONT) * 0.7 + slow(seed, 2, clock, FRONT / 3.) * 0.3;
    let cloud = 0.25 + (over(0.3, 0.62, front) - 0.25) * (0.35 + 0.65 * settled);
    let falls = over(0.58, 0.8, front) * over(FAIR * 0.5, FAIR, clock as f32);
    let sun = ((hour - 9.) / 12. * PI).sin();
    let warm = MILD + SWING * sun - 4. * cloud + (slow(seed, 3, clock, DAY * 1.6) - 0.5) * SPELLS * settled;
    let cold = 1. - over(0., 2., warm);
    let wind = 0.4 + 5. * front * front + 1.6 * slow(seed, 4, clock, 70.);
    // It lies where the night was still and the ground is wet, and goes when the sun is on it.
    let early = over(2., 5., hour) * (1. - over(7.5, 10., hour));
    let mist = (early * over(0.35, 0.7, slow(seed, 5, clock, DAY * 0.7)) * settled + 0.3 * falls) * (1. - over(2., 4.5, wind)).max(0.25);
    Weather { hour, cloud, rain: falls * (1. - cold), snow: falls * cold, mist: mist.min(1.), wind, warm }
}

impl Sky {
    pub fn new(seed: u32) -> Sky { let mut s = Sky { seed, ..Default::default() }; s.read(); s }
    /// Sets what it is like from the clock, or from whoever has said.
    fn read(&mut self) {
        let w = self.fixed.unwrap_or_else(|| weather(self.seed, self.clock));
        (self.hour, self.cloud, self.front, self.mist, self.wind, self.warm) = (w.hour, w.cloud, (w.rain, w.snow), w.mist, w.wind, w.warm);
        // It goes round slowly, and never quite the same way.
        let a = slow(self.seed, 6, self.clock, 400.) * TAU * 1.5;
        self.blows = (a.cos(), a.sin());
    }
    /// From here on it is like this, or like itself again.
    pub fn fix(&mut self, w: Option<Weather>) { self.fixed = w; self.read(); }
    /// 0 in the dead of night to 1 at noon under a clear sky: what there is to see by.
    pub fn light(&self) -> f32 { let up = self.up(); (over(-0.12, 0.35, up) * (1. - 0.45 * self.cloud)).max(NIGHT + MOONLIT * over(-0.05, 0.3, -up) * (1. - self.cloud)) }
    /// What falls now falls as snow.
    pub fn snows(&self) -> bool { self.front.1 > self.front.0 || self.front == (0., 0.) && self.warm < 1. }
    pub fn night(&self) -> bool { self.up() < -0.02 }
    /// How high the sun is: -1 at midnight, 1 at noon.
    fn up(&self) -> f32 { ((self.hour - 6.) / 12. * PI).sin() }
    /// It comes up in the east, and at noon it stands in the south.
    pub fn sun(&self) -> Shine {
        let a = (self.hour - 6.) / 12. * PI;
        let up = a.sin();
        let low = 1. - over(0.05, 0.55, up);
        Shine { to: norm((a.cos(), 0.45, up)), much: over(-0.02, 0.14, up) * (1. - 0.75 * self.cloud), rgb: [1., 0.93 - 0.32 * low, 0.8 - 0.5 * low] }
    }
    /// The other way about, and never more than a share of that.
    pub fn moon(&self) -> Shine {
        let a = (self.hour - 18.) / 12. * PI;
        Shine { to: norm((a.cos(), 0.6, a.sin())), much: 0.22 * over(0., 0.2, a.sin()) * (1. - 0.85 * self.cloud), rgb: [0.62, 0.72, 1.] }
    }
    /// How strong the wind is at a point against what it is all over: gusts, going the way it blows. `weather.wgsl` says the same.
    pub fn gust(&self, x: f32, y: f32) -> f32 {
        let (along, aside) = (x * self.blows.0 + y * self.blows.1, y * self.blows.0 - x * self.blows.1);
        let s = along * GUSTS - self.drift;
        0.75 + 0.4 * s.sin() + 0.25 * (s * 2.3 + aside * 0.2).sin()
    }
    /// Whether nothing is over a tile, by its place in the floor's.
    pub fn over(&self, i: usize) -> bool { self.on && self.open.get(i).copied().unwrap_or(false) }
    pub(crate) fn to_text(&self) -> String { format!("sky={},{},{},{},{}", self.seed, self.clock, self.soaked, self.lying, self.drift) }
    /// As `to_text` wrote it. A save from before there was a sky says nothing, and gets the first morning.
    pub(crate) fn from_text(s: Option<&str>, seed: u32) -> Sky {
        let mut sky = Sky::new(seed);
        let v: Vec<&str> = s.unwrap_or("").split(',').collect();
        if let [a, b, c, d, e] = v[..] && let (Ok(a), Ok(b), Ok(c), Ok(d), Ok(e)) = (a.parse::<u32>(), b.parse::<f64>(), c.parse::<f32>(), d.parse::<f32>(), e.parse::<f32>()) && b.is_finite() && b >= 0. && c.is_finite() && d.is_finite() && e.is_finite() {
            (sky.seed, sky.clock, sky.soaked, sky.lying, sky.drift) = (a, b, c.clamp(0., 1.), d.clamp(0., 1.), e);
            sky.read();
        }
        sky
    }
}
fn norm(v: (f32, f32, f32)) -> (f32, f32, f32) { let l = (v.0 * v.0 + v.1 * v.1 + v.2 * v.2).sqrt(); (v.0 / l, v.1 / l, v.2 / l) }

impl World {
    /// A floor has been opened: where it has no roof, and where on it water would stand.
    pub(crate) fn sky_lay(&mut self) {
        let f = &self.floor;
        let s = &mut self.sky;
        s.open = (0..f.tiles.len()).map(|i| f.is_land() && f.tiles[i].open() && f.ceil[i] >= crate::land::SKY).collect();
        s.on = s.open.iter().any(|o| *o);
        (s.turn, s.flash) = (0, 0.);
        (s.hollows, s.shores) = (vec![], vec![]);
        s.read();
        if !s.on { return; }
        let lies = |x: i32, y: i32| { let i = (y.clamp(0, f.h - 1) * f.w + x.clamp(0, f.w - 1)) as usize; f.tiles[i].open().then(|| f.ground[i]) };
        let wide = f.w * CELLS;
        let mut low: Vec<(f32, u32)> = vec![];
        for i in (0..f.tiles.len()).filter(|i| s.open[*i]) {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let cells = (0..CELLS * CELLS).map(|k| ((y * CELLS + k / CELLS) * wide + x * CELLS + k % CELLS) as u32);
            if f.tiles[i] == Tile::Water {
                // The ice comes from the shore.
                if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| f.tiles[((y + b).clamp(0, f.h - 1) * f.w + (x + a).clamp(0, f.w - 1)) as usize] == Tile::Floor) { s.shores.extend(cells); }
                continue;
            }
            if f.flags[i] & SOLID != 0 { continue; }
            // Lower than what is round it.
            let (mut sum, mut n) = (0., 0.);
            for b in -2..=2 { for a in -2..=2 { if let Some(h) = lies(x + a, y + b) { (sum, n) = (sum + h, n + 1.); } } }
            let deep = sum / n - f.ground[i];
            for c in cells { let (cx, cy) = ((c as i32 % wide) as f32 / CELLS as f32, (c as i32 / wide) as f32 / CELLS as f32); low.push((deep + ROUGH * lumps(s.seed, cx, cy), c)); }
        }
        low.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let most = PUDDLES.min(low.len() / 6);
        s.hollows = low[..most].iter().map(|c| c.1).collect();
        s.shores.truncate(SHORES);
    }
    /// The wind at a point, in tiles a second. Under a roof there is none.
    pub fn wind_at(&self, x: f32, y: f32) -> (f32, f32) {
        if !self.sky.over(self.floor.idx(x, y)) { return (0., 0.); }
        let k = self.sky.wind * self.sky.gust(x, y);
        (self.sky.blows.0 * k, self.sky.blows.1 * k)
    }
    /// How hard it rains on a point.
    pub fn rains_on(&self, x: f32, y: f32) -> f32 { if self.sky.snows() { 0. } else { self.falls_on(x, y) } }
    /// How much daylight, or moonlight, there is at a point.
    pub fn sky_lights(&self, x: f32, y: f32) -> f32 { if self.sky.over(self.floor.idx(x, y)) { self.sky.light() } else { 0. } }
    /// How warm the air is where no fire is near.
    pub(crate) fn sky_air(&self, x: f32, y: f32) -> f32 { if self.sky.on && self.sky.over(self.floor.idx(x, y)) { self.sky.warm } else { AIR } }
    /// Fire goes with the wind more readily than against it. 1 where there is none.
    pub(crate) fn sky_fans(&self, x: i32, y: i32, dx: i32, dy: i32) -> f32 {
        if !self.sky.on { return 1.; }
        let w = self.wind_at(x as f32 + 0.5, y as f32 + 0.5);
        (1. + (w.0 * dx as f32 + w.1 * dy as f32) * FANS / (dx as f32).hypot(dy as f32)).clamp(0.15, 3.) * (1. - 0.8 * self.rains_on(x as f32 + 0.5, y as f32 + 0.5))
    }
    /// How far a noise carries through the rain, or over snow.
    pub(crate) fn sky_hushes(&self, x: f32, y: f32) -> f32 { if self.sky.on && self.sky.over(self.floor.idx(x, y)) { (1. - RAIN_HUSH * self.rains_on(x, y)) * (1. - SNOW_HUSH * self.sky.lying) } else { 1. } }

    pub(crate) fn sky_step(&mut self) {
        // Over the whole land, for the ground is one.
        let shed = self.clouds.shed;
        let s = &mut self.sky;
        let (rain, snow) = if s.snows() { (0., shed) } else { (shed, 0.) };
        s.clock += DT as f64;
        s.flash = (s.flash - DT * 3.5).max(0.);
        s.read();
        s.drift = (s.drift + s.wind * GUSTS * DT) % (TAU * 10.);
        // What has fallen stays a while.
        let melts = if s.lying > 0. { ((s.warm - 1.).max(0.) * MELTS + rain * 0.01) * DT } else { 0. };
        s.soaked = (s.soaked + rain * DT / SOAKS + melts.min(s.lying) - (1. - rain).max(0.) * DT / DRIES).clamp(0., 1.);
        s.lying = (s.lying + snow * DT / COVERS - melts).clamp(0., 1.);
        if !s.on { return; }
        self.rain_stands();
        self.rain_quenches();
        self.shores_freeze();
        self.sky_strikes();
    }
    /// The hollows fill, the lowest first, and stay full for as long as the ground is.
    fn rain_stands(&mut self) {
        let n = (self.sky.hollows.len() as f32 * over(0.08, 1., self.sky.soaked)) as usize;
        if n == 0 { return; }
        // It runs on from where it fell: when there is enough of it about, what falls goes into the ground.
        if self.pools.cells.len() * 5 > PUDDLES * 4 { return; }
        let stands = Stuff::Water.row().flow.map_or(0.3, |f| f.stands);
        for _ in 0..FILLS {
            self.sky.turn = (self.sky.turn + 1) % n;
            let at = self.sky.hollows[self.sky.turn];
            let (x, y) = self.pools.spot(at);
            match self.pools.at(x, y) {
                // Where none stands yet it has to fall first.
                None => if self.rains_on(x, y) > 0. { self.pools.put(at, Stuff::Water, stands * 0.3); }
                Some((Stuff::Water, d)) => { self.pools.put(at, Stuff::Water, (d + stands * 0.2).min(stands)); }
                Some((s, d)) if sears(s) => { self.pools.lift(at, d); self.set_hard(at, match meet(s, Stuff::Water) { Some((Meet::Set(into), _)) => into, _ => Stuff::Stone }); self.came(s, Stuff::Water, x, y); }
                Some((Stuff::Ice, _)) => {}
                // It washes the rest away.
                Some((_, d)) => { if self.rains_on(x, y) > 0. { self.pools.lift(at, d.min(0.08)); } }
            }
        }
    }
    /// Whatever burns under it burns worse, and then not at all.
    fn rain_quenches(&mut self) {
        if self.clouds.shed <= 0. { return; }
        let snows = self.sky.snows();
        let falls = |w: &World, x: f32, y: f32| { let k = w.falls_on(x, y); if snows { k * 0.3 } else { k } };
        for i in 0..self.fires.len() {
            let f = self.fires[i];
            let much = falls(self, f.x as f32 + 0.5, f.y as f32 + 0.5);
            if f.fuel <= 0. || much < 0.1 { continue; }
            self.fires[i].fuel -= much * RAIN_TAKES * DT;
            if self.fires[i].fuel > 0. { continue; }
            // Put out, and not burnt out.
            (self.fires[i].fuel, self.fires[i].heat) = (0., 0.);
            self.came_to_fire(Meet::Quench, f.x, f.y);
            self.sim.doused.push((f.x, f.y));
            self.steam(f.x as f32 + 0.5, f.y as f32 + 0.5);
        }
        if self.time < self.player.blade_lit_until && self.rains_on(self.player.x, self.player.y) > 0. { self.player.blade_lit_until -= self.rains_on(self.player.x, self.player.y) * 2. * DT; }
        if !self.sim.beat.is_multiple_of(RAIN_LOOKS) { return; }
        let wet = |w: &World, x: f32, y: f32| falls(w, x, y) > 0.1;
        for i in 0..self.mobs.len() { let m = &self.mobs[i]; if m.body.hot > 0 && wet(self, m.x, m.y) { self.sim.rained += falls(self, self.mobs[i].x, self.mobs[i].y); if self.sim.rained >= 2. { self.sim.rained = 0.; self.mobs[i].body.douse(); } } }
        for i in 0..self.props.len() { let t = &self.floor.things[self.props[i].thing]; let (x, y) = (t.x, t.y); if self.props[i].body.hot > 0 && wet(self, x, y) && !self.hot(x, y) { self.props[i].body.douse(); } }
    }
    /// Still water by the land goes over with ice when it is cold enough for long enough. What thaws it is what thaws any.
    fn shores_freeze(&mut self) {
        if self.sky.warm > FREEZES || self.sky.shores.is_empty() || !self.sim.beat.is_multiple_of(4) { return; }
        let k = self.sim.beat as usize / 4 % self.sky.shores.len();
        // Not one after the other along the shore.
        let at = self.sky.shores[k * 101 % self.sky.shores.len()];
        let (x, y) = self.pools.spot(at);
        if self.pools.at(x, y).is_none() && self.floor.tile(x, y) == Tile::Water { self.pools.skin_over(x, y, Stuff::Ice); }
    }

    /// In heavy weather it lightens now and then, and sometimes it comes down: on what stands highest, never by the player.
    fn sky_strikes(&mut self) {
        if self.sky.front.0 < STORM { return; }
        let (was, now) = (((self.sky.clock - DT as f64) / BOLTS) as u32, (self.sky.clock / BOLTS) as u32);
        if was == now { return; }
        let roll = dice(self.sky.seed, 11, now);
        if roll > 0.75 { return; }
        if !self.clouds.charged() { return; }
        self.sky.flash = 1.;
        // Out of the cloud that has most, into whatever stands highest under it.
        let Some((x, y)) = (roll <= 0.3).then(|| self.struck()).flatten() else { self.emit(Ev::Thunder, self.player.x + 40., self.player.y, 0.); return; };
        self.clouds.spend(x, y);
        self.sky_bolt(x, y);
    }
    /// What the next stroke goes to: the highest thing in the open under a cloud that is charged enough, iron before wood. Never by the player.
    fn struck(&self) -> Option<(f32, f32)> {
        self.floor.things.iter().filter(|t| !t.gone && self.sky.over(self.floor.idx(t.x, t.y)) && (t.x - self.player.x).hypot(t.y - self.player.y) > SPARED && self.clouds.charge_at(t.x, t.y) >= SPARKS)
            .filter_map(|t| {
                let p = gem_matter::plan(crate::props::stance(t)?.0);
                let iron = p.slots.iter().filter(|s| s.stuff == Stuff::Iron).count() as f32 / p.slots.len().max(1) as f32;
                Some((self.floor.ground[self.floor.idx(t.x, t.y)] + p.size.1 + iron * IRON_DRAWS, (t.x, t.y)))
            }).filter(|(high, _)| *high > 0.).max_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1)
    }
    /// It comes down there: what stands there burns, and it runs on through whatever is wet.
    pub(crate) fn sky_bolt(&mut self, x: f32, y: f32) {
        self.sky.flash = 1.;
        self.emit(Ev::Thunder, x, y, 1.);
        self.noise(x, y, 40., false);
        self.ignite_by(x, y, BOLT_BURNS, crate::blame::Spark::Stray);
        // Nobody did that: it is not the player's kill, and it does the player no harm however far the water goes.
        let was = std::mem::replace(&mut self.sim.wild, true);
        self.arc(x, y);
        self.sim.wild = was;
    }
}
/// No ground is quite even.
fn lumps(seed: u32, x: f32, y: f32) -> f32 {
    let at = |a: i32, b: i32| dice(seed, 0x51 ^ a as u32, b as u32);
    let (x, y) = (x * 0.7, y * 0.7);
    let (i, j, u, v) = (x.floor() as i32, y.floor() as i32, x.fract(), y.fract());
    let (u, v) = (u * u * (3. - 2. * u), v * v * (3. - 2. * v));
    let (a, b) = (at(i, j) + (at(i + 1, j) - at(i, j)) * u, at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * u);
    a + (b - a) * v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_first_hours_are_fair_and_every_weather_comes_in_time() {
        let (mut rain, mut snow, mut mist, mut storm, mut fair, n) = (0, 0, 0, 0, 0, 24 * 40);
        for seed in 0..12 {
            for k in 0..60 { let w = weather(seed, k as f64 * 2.); assert!(w.rain + w.snow < 0.05 && w.cloud < 0.7, "{seed} {w:?}"); }
            for k in 0..n {
                let w = weather(seed, k as f64 * DAY / 24. + FAIR as f64);
                for v in [w.cloud, w.rain, w.snow, w.mist] { assert!((0. ..=1.).contains(&v), "{w:?}"); }
                assert!((-20. ..32.).contains(&w.warm) && (0. ..9.).contains(&w.wind) && (0. ..24.).contains(&w.hour), "{w:?}");
                (rain, snow, mist, storm, fair) = (rain + (w.rain > 0.3) as u32, snow + (w.snow > 0.3) as u32, mist + (w.mist > 0.4) as u32, storm + (w.rain > STORM) as u32, fair + (w.rain + w.snow < 0.05) as u32);
            }
        }
        let all = 12. * n as f32;
        let of = |n: u32| n as f32 / all;
        println!("rain {:.3} snow {:.3} mist {:.3} storm {:.3} fair {:.3}", of(rain), of(snow), of(mist), of(storm), of(fair));
        assert!((0.05..0.3).contains(&of(rain)) && (0.01..0.15).contains(&of(snow)) && of(mist) > 0.02 && of(storm) > 0.005 && of(fair) > 0.55);
    }
    #[test]
    fn nothing_jumps() {
        let mut was = weather(5, 0.);
        for k in 1..200_000 { let w = weather(5, k as f64 * 0.1); for (a, b) in [(w.cloud, was.cloud), (w.rain, was.rain), (w.snow, was.snow), (w.mist, was.mist), (w.wind / 5., was.wind / 5.), (w.warm / 20., was.warm / 20.)] { assert!((a - b).abs() < 0.02, "{k}: {was:?} {w:?}"); } was = w; }
    }
    #[test]
    fn the_sun_comes_up_in_the_east_and_the_moon_when_it_is_down() {
        let at = |hour: f32| { let mut s = Sky::new(1); s.fix(Some(Weather { hour, warm: 12., ..Default::default() })); s };
        assert!(at(7.).sun().to.0 > 0.8 && at(17.).sun().to.0 < -0.8 && at(12.).sun().to.2 > 0.85);
        assert!(at(12.).sun().much > 0.9 && at(12.).moon().much == 0. && at(0.).sun().much == 0. && at(0.).moon().much > 0.15);
        assert!(at(12.).light() > 0.95 && (0.03..0.3).contains(&at(0.).light()) && at(0.).night() && !at(9.).night());
    }
    #[test]
    fn a_sky_comes_back_as_it_was_written_and_nonsense_does_not() {
        let mut s = Sky::new(9);
        (s.clock, s.soaked, s.lying, s.drift) = (4321.0987, 0.4, 0.2, 7.25);
        s.read();
        let t = s.to_text();
        let b = Sky::from_text(t.strip_prefix("sky="), 1);
        assert_eq!((b.seed, b.clock, b.soaked, b.lying, b.warm, b.drift), (9, s.clock, 0.4, 0.2, s.warm, 7.25));
        for bad in [None, Some(""), Some("1,2"), Some("a,b,c,d,e"), Some("1,NaN,0,0,0"), Some("1,-5,0,0,0"), Some("1,inf,0,0,0"), Some("1,5,0,0,NaN")] { assert_eq!(Sky::from_text(bad, 3).clock, 0., "{bad:?}"); }
    }
}
