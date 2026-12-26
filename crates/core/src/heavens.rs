//! What stands over the land by night, and is there whether anybody looks or not. The stars are bodies: each has its place on the sphere,
//! how large it is and how hot, by the seed, and its colour is that of whatever is so hot. One that falls is one of them, and is not up
//! there any more. The moon is a ball of stone that others have hit; it goes round once in so many nights, so how much of it is lit and
//! when it is up follow from where it stands, and so does how dark a night is. The aurora is charge high up in the air. It is fed on some
//! nights and by storms, runs on, gathers and dies away; what stands in the open under it and draws lightning (`bank::draws`) takes some of it on, is heard and seen to,
//! and lets go of it through whatever carries a charge (`World::arc`), which is the one way a charge goes anywhere.

use crate::ether::Grain;
use crate::sky::{Sky, dice, over, slow};
use crate::state::*;
use crate::tuning::{heavens::*, stars::EMPTY};
use gem_matter::same::{Alike, Same};
use gem_matter::{Stuff, V, bank::draws, light};
use std::f32::consts::{PI, TAU};

/// The sphere of the stars in rings about its pole, a degree and a half each, and the most places in one of them.
pub const RINGS: i32 = 120;
pub const ACROSS: usize = 256;
/// How many places there are in a ring: none is stretched.
pub fn many(ring: i32) -> i32 { ((((ring as f32 + 0.5) / RINGS as f32 - 0.5) * PI).cosine() * 240.).larger(1.) as i32 }

/// One of them: where in its place it stands, 0 to 1 each way, how many of all are fainter, 0 to 1, and how hot, in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star { pub at: (f32, f32), pub bright: f32, pub heat: f32 }

/// Which way a point on the sphere is when it has not turned yet.
fn on(ring: f32, nth: f32, of: i32) -> V {
    let (lat, lon) = ((ring / RINGS as f32 - 0.5) * PI, nth / of as f32 * TAU);
    V(lat.cosine() * lon.cosine(), lat.cosine() * lon.sine(), lat.sine())
}
/// How thick they stand there, 0 to 1. Most of them lie in one plane, as in any wheel, and dust lies in it and hides some.
pub fn thick(seed: u32, ring: i32, nth: i32) -> f32 {
    let p = on(ring as f32 + 0.5, nth as f32 + 0.5, many(ring));
    let lumps = |s: u32, k: f32| crate::sky::lumps(seed ^ s, (p.0 + 2.) * k + p.2 * 3., (p.1 + 2.) * k - p.2 * 2.);
    let off = p.dot(V(0.42, 0.56, 0.714)) + 0.1 * (lumps(0x31, 3.) - 0.5);
    let wheel = (1. - off.abs() * 4.6).larger(0.);
    wheel * wheel * over(0.25, 0.65, 0.6 * lumps(0x32, 9.) + 0.4 * lumps(0x33, 22.))
}
/// The star that has this place, if one has.
pub fn star(seed: u32, ring: i32, nth: i32) -> Option<Star> {
    let d = |k: u32| dice(seed ^ 0x57a2, ring as u32 * 1024 + nth as u32, k);
    // Something hangs right about the pole, and none is seen there: `World::empty_sky`.
    if (RINGS - ring) as f32 * PI / RINGS as f32 <= EMPTY.3 + 0.03 || d(0) > SOWN.0 + SOWN.1 * thick(seed, ring, nth) { return None; }
    let heat = HEAT.0 + (HEAT.1 - HEAT.0) * d(2) * d(2);
    Some(Star { at: (0.1 + 0.8 * d(3), 0.1 + 0.8 * d(4)), bright: d(1), heat })
}
/// What light has from something so hot: red, then white, then blue. Under 1900 degrees it is what embers are.
pub fn starlight(heat: f32) -> [f32; 3] {
    if heat < 1900. { return light::hot(heat); }
    let k = over(1900., 6000., heat);
    let blue = over(6000., 11_000., heat);
    let warm = light::hot(1500.);
    [0, 1, 2].map(|i| { let white = warm[i] + (1. - warm[i]) * k; white * (1. - blue * [0.5, 0.25, 0.][i]) })
}

/// How far on the moon is in its round, 0 to 1: 0 is new and a half is full.
pub fn moon_age(days: f64) -> f32 { if WANES { (days / MONTH + FIRST_AGE).rem_euclid(1.) as f32 } else { 0.5 } }
/// Which way it is. New, it goes with the sun; full, it comes up when that goes down.
pub fn moon_way(hour: f32, age: f32) -> V { let a = (hour - 6.) / 12. * PI - age * TAU; V(a.cosine(), 0.6, a.sine()).norm() }
/// How much of the side we see is lit.
pub fn moon_lit(age: f32) -> f32 { 0.5 - 0.5 * (age * TAU).cosine() }

/// How many lumps the face of the moon is across.
pub const FACE: usize = 48;
/// The face of the moon: how high each lump stands, in the same measure as across, and how light its stone is, 0 to 1. Everything on it was
/// made by what came down there, the great ones first.
pub fn moon_face(seed: u32) -> Vec<(f32, f32)> {
    let half = FACE as f32 / 2.;
    let mut all = vec![(0f32, 0.62f32); FACE * FACE];
    for k in 0..HITS {
        let d = |n: u32| dice(seed ^ 0x3003, k, n);
        let r = half * (0.05 + 0.42 * (1. - k as f32 / HITS as f32).raised(4)) * (0.7 + 0.6 * d(0));
        let (cx, cy) = (FACE as f32 * d(1), FACE as f32 * d(2));
        // What was hit hard enough ran full of dark stone from below.
        let ran = r > half * 0.24;
        for (i, l) in all.iter_mut().enumerate() {
            let (x, y) = ((i % FACE) as f32 + 0.5 - cx, (i / FACE) as f32 + 0.5 - cy);
            let far = (x * x + y * y).sqrt() / r;
            if far > 1.5 { continue; }
            if far < 0.85 { l.0 = if ran { l.0 * 0.2 - 0.05 * r } else { l.0 - 0.22 * r * (1. - far * far) }; if ran { l.1 = 0.34 + 0.08 * d(3); } }
            else { let rim = 1. - (far - 1.).abs() / 0.5; l.0 += 0.09 * r * rim.larger(0.); if !ran { l.1 = (l.1 + 0.22 * rim.larger(0.)).smaller(1.); } }
        }
    }
    all
}

/// What of all this is not the seed's: which stars have fallen, and the charge there is.
#[derive(Clone, Debug, Default)]
pub struct Heavens { /// Places whose star is gone, in order.
    pub gone: Vec<u32>, /// Two belts of it round the north, one behind the other, each from west to east, as long as there is any: how much charge, and how high
    /// its hem hangs, 0 to 255 each.
    pub high: Vec<u8>, pub hem: Vec<u8>, /// Iron that has taken some on: whose it is, by its place among the things, and how much, 1 when it can hold no more.
    pub laden: Vec<(u32, f32)>, /// Until when nothing lets go of any.
    pub spent: f32, /// Somebody wants the moon so far on.
    pub moon_fixed: Option<f32>, /// Goes up when what one sees of it is another.
    pub rev: u32 }
crate::pack::pack!(Heavens { gone, high, hem, laden, spent, moon_fixed } anew { rev: 0 });
/// So many places the charge has in a belt, and so many belts.
pub const REACH: usize = 256;
pub const BELTS: usize = 2;
impl Heavens {
    pub(crate) fn sane(&self, things: usize) -> bool {
        self.gone.windows(2).all(|g| g[0] < g[1]) && self.gone.iter().all(|g| *g < RINGS as u32 * ACROSS as u32) && [0, REACH * BELTS].contains(&self.high.len()) && self.hem.len() == self.high.len()
            && self.laden.iter().all(|l| (l.0 as usize) < things && (0. ..=2.).contains(&l.1)) && self.spent.is_finite() && self.moon_fixed.is_none_or(|a| (0. ..=1.).contains(&a))
    }
    /// The strongest there is of it, 0 to 1.
    pub fn most(&self) -> f32 { self.high.iter().copied().max().unwrap_or(0) as f32 / 255. }
}

impl Sky {
    /// How far on the moon is: 0 is new and a half is full.
    pub fn moon_age(&self) -> f32 { self.heavens.moon_fixed.unwrap_or_else(|| moon_age(self.days())) }
    /// How much light it gives, 0 to 1: how high it is, how much of it is lit, and that the sun is away.
    pub(crate) fn moonlight(&self) -> f32 {
        let away = over(-0.05, 0.3, -self.up());
        if WANES { away * over(0., 0.25, moon_way(self.hour, self.moon_age()).2) * moon_lit(self.moon_age()) } else { away }
    }
}
impl World {
    /// How much charge hangs over a point, 0 to 1. None gets in under a roof.
    pub fn high_charge(&self, x: f32, y: f32) -> f32 {
        let high = &self.sky.heavens.high;
        if high.is_empty() || !self.sky.over(self.floor.idx(x, y)) { return 0.; }
        let i = (x / self.floor.w as f32 * REACH as f32) as i32;
        AURORA * (-4..4).map(|k| high[(i + k).clamp(0, REACH as i32 - 1) as usize] as f32).sum::<f32>() / (8. * 255.)
    }
    /// A star that is up there now, for one to fall: the brightest of a few. It is gone from there.
    pub(crate) fn star_leaves(&mut self, throw: impl Fn(u32) -> f32) -> Option<V> {
        let (seed, hour) = (self.sky.seed, self.sky.hour);
        let gone = &mut self.sky.heavens.gone;
        let mut best: Option<(f32, u32, V)> = None;
        for k in 0..FEELS {
            let ring = (RINGS as f32 * (0.35 + 0.6 * throw(k * 2))) as i32;
            let nth = (many(ring) as f32 * throw(k * 2 + 1)) as i32;
            let id = ring as u32 * ACROSS as u32 + nth as u32;
            let Some(s) = star(seed, ring, nth).filter(|_| gone.binary_search(&id).is_err()) else { continue };
            let way = turned(on(ring as f32 + s.at.1, nth as f32 + s.at.0, many(ring)), hour);
            if way.2 > 0.15 && best.as_ref().is_none_or(|b| s.bright > b.0) { best = Some((s.bright, id, way)); }
        }
        let (_, id, way) = best?;
        // There are thousands, and a save has no need to know of more than so many.
        if gone.len() < GONE && let Err(k) = gone.binary_search(&id) { gone.insert(k, id); }
        Some(way)
    }
    /// Lightning has gone through the air there, and some of it stays high up.
    pub(crate) fn heavens_struck(&mut self, x: f32) {
        self.air_there();
        let i = (x / self.floor.w as f32 * REACH as f32) as i32;
        for k in -STORMS..=STORMS { if let Some(q) = self.sky.heavens.high.get_mut((i + k).clamp(0, REACH as i32 - 1) as usize) { *q = q.saturating_add((STRUCK * (1. - k.abs() as f32 / STORMS as f32)) as u8); } }
    }
    fn air_there(&mut self) { let h = &mut self.sky.heavens; if h.high.is_empty() { (h.high, h.hem) = (vec![0; REACH * BELTS], vec![128; REACH * BELTS]); } }
    pub(crate) fn heavens_step(&mut self) {
        if !self.sky.on || !self.sim.beat.is_multiple_of(STEP) { return; }
        let fed = if self.sky.night_is() == crate::nights::Night::Lights { self.sky.deep() } else { 0. };
        if fed > 0. { self.air_there(); }
        if self.sky.heavens.high.is_empty() { return; }
        let (beat, seed, clock) = (self.sim.beat / STEP, self.sky.seed, self.sky.clock);
        for belt in 0..BELTS { self.belt_runs(belt, fed, beat, seed, clock); }
        let h = &mut self.sky.heavens;
        h.rev = h.rev.wrapping_add(1);
        if fed <= 0. && h.high.iter().all(|q| *q < 3) { (h.high, h.hem) = (vec![], vec![]); }
        self.iron_takes_on();
    }
    /// It comes in at a few places that wander, runs on, the far belt the other way, and dies away.
    fn belt_runs(&mut self, belt: usize, fed: f32, beat: u32, seed: u32, clock: f64) {
        let (own, run) = (belt as u32 * 1000, if belt == 0 { -1 } else { 1 });
        let h = &mut self.sky.heavens;
        let was: Vec<u8> = h.high[belt * REACH..][..REACH].to_vec();
        let low: Vec<u8> = h.hem[belt * REACH..][..REACH].to_vec();
        let at = |v: &[u8], i: i32| v[i.clamp(0, REACH as i32 - 1) as usize] as f32;
        let from: Vec<(f32, f32)> = (0..COMES_IN).map(|k| (slow(seed, own + 60 + k, clock, 70.) * REACH as f32, 0.4 + 0.6 * slow(seed, own + 80 + k, clock, 23.))).collect();
        for i in 0..REACH as i32 {
            let q = at(&was, i);
            let d = |k: u32| dice(seed ^ 0xa0 ^ own, beat, i as u32 * 2 + k);
            let feed: f32 = if fed > 0. { from.iter().map(|c| (1. - ((i as f32 - c.0) / WIDE_IN).raised(2)).larger(0.) * c.1).sum::<f32>() * fed * FEEDS * d(0).raised(6) } else { 0. };
            // What is strong runs faster, so it gathers in rays.
            let runs = (at(&was, i + run) - q) * (0.04 + 0.2 * q / 255.);
            h.high[belt * REACH + i as usize] = ((q + runs) * LASTS + feed + d(1)).floor().clamp(0., 255.) as u8;
        }
        // Where there is much of it, it hangs lower, and it takes what is beside it along.
        let sways: Vec<f32> = (0..9).map(|k| slow(seed, own + 100 + k, clock, 30.)).collect();
        for i in 0..REACH as i32 {
            let (k, f) = (i as usize / 32, (i % 32) as f32 / 32.);
            let sway = sways[k] + (sways[k + 1] - sways[k]) * f * f * (3. - 2. * f);
            let goal = 0.45 * (at(&low, i - 2) + at(&low, i + 2)) + 0.1 * (250. * sway + 40. - 0.4 * at(&was, i));
            h.hem[belt * REACH + i as usize] = goal.round().clamp(0., 255.) as u8;
        }
    }
    /// Iron out in the open under all that. It is heard and seen for a long time before it lets go, and only what stands in the wet is hurt.
    fn iron_takes_on(&mut self) {
        let n = self.floor.things.len();
        if n == 0 { return; }
        let secs = STEP as f32 * crate::tuning::DT;
        let near = |w: &World, i: usize| { let t = &w.floor.things[i]; !t.gone && (t.x - w.player.x).hypotenuse(t.y - w.player.y) < NEAR };
        // A few are looked at in a step, so that never all of them are at once.
        for k in 0..LOOKS {
            let i = (self.sim.beat / STEP * LOOKS + k) as usize % n;
            if !near(self, i) || self.sky.heavens.laden.iter().any(|l| l.0 as usize == i) { continue; }
            let t = &self.floor.things[i];
            if self.high_charge(t.x, t.y) > TAKES && iron_in(t) > IRON { self.sky.heavens.laden.push((i as u32, 0.)); }
        }
        let mut goes = None;
        for k in (0..self.sky.heavens.laden.len()).rev() {
            let (i, had) = self.sky.heavens.laden[k];
            let (x, y) = (self.floor.things[i as usize].x, self.floor.things[i as usize].y);
            let q = if near(self, i as usize) { self.high_charge(x, y) } else { 0. };
            let now = had + if q > TAKES { q * secs / HOLDS } else { -secs / LEAKS };
            if now < 0. { self.sky.heavens.laden.swap_remove(k); continue; }
            self.sky.heavens.laden[k].1 = now.smaller(1.);
            // Eight times on its way it hums, louder each time, and lets a few sparks go.
            if (now.smaller(1.) * 8.) as u32 > (had * 8.) as u32 { self.emit(Ev::IronHums, x, y, now.smaller(1.)); self.sparks_off(i as usize, 1 + (now * 5.) as u32); }
            if now >= 1. && self.time > self.sky.heavens.spent { goes = Some(k); }
        }
        let Some(k) = goes else { return };
        let (i, _) = self.sky.heavens.laden.swap_remove(k);
        self.sky.heavens.spent = self.time + RESTS;
        self.sparks_off(i as usize, SPARKS_OFF);
        let (x, y) = (self.floor.things[i as usize].x, self.floor.things[i as usize].y);
        self.noise(x, y, HEARD, false);
        // Nobody did that, and the player is left out of it, as with lightning.
        let was = std::mem::replace(&mut self.sim.wild, true);
        self.arc(x, y);
        self.sim.wild = was;
    }
    fn sparks_off(&mut self, i: usize, n: u32) {
        let (x, y, high) = { let t = &self.floor.things[i]; (t.x, t.y, crate::props::stance(t).map_or(1., |s| gem_matter::plan(s.0).size.1)) };
        for k in 0..n {
            let d = |s: u32| dice(self.sim.beat ^ (i as u32) << 8, k, 0x1e0 + s);
            let a = d(0) * TAU;
            self.free(Grain::dust(x + 0.1 * a.cosine(), y + 0.1 * a.sine(), high * (0.8 + 0.2 * d(1)), (a.cosine() * 1.2 * d(2), a.sine() * 1.2 * d(2), 0.6 + d(3)), Stuff::Ether, SPARK));
        }
    }
    /// So much of what it can hold a thing has taken on.
    pub fn laden(&self) -> &[(u32, f32)] { &self.sky.heavens.laden }
    /// For the lab: the moon so far on in its round, 0 new and .5 full.
    pub fn lab_moon(&mut self, age: f32) { self.sky.heavens.moon_fixed = Some(age.clamp(0., 1.)); }
}
/// How much of a thing a charge out of the air goes to, 0 to 1.
pub fn iron_in(t: &crate::map::Thing) -> f32 { crate::props::stance(t).map_or(0., |s| { let p = gem_matter::plan(s.0); p.slots.iter().filter(|s| draws(s.stuff)).count() as f32 / p.slots.len().max(1) as f32 }) }

/// The sphere has turned by the hour, about its pole over the mountains in the north. They come up in the east, as the sun does.
pub fn turned(p: V, hour: f32) -> V {
    let (pole, side) = (V(EMPTY.0, EMPTY.1, EMPTY.2), V(0., EMPTY.2, -EMPTY.1));
    let a = hour / 24. * TAU;
    let (c, s) = (a.cosine(), a.sine());
    let (x, y) = (p.0 * c - p.1 * s, p.0 * s + p.1 * c);
    V(x, 0., 0.) + side * y + pole * p.2
}

#[cfg(test)]
mod tests {
    use super::*;
    /// It is full when it comes up as the sun goes down, new when it goes with it, and a night is the darker the less of it there is.
    #[test]
    fn the_moon_goes_round() {
        let at = |hour: f32, age: f32| { let mut s = Sky::new(3); s.heavens.moon_fixed = Some(age); (s.hour, s.cloud) = (hour, 0.); s };
        assert!(moon_way(18.2, 0.5).2 > 0. && moon_way(17.8, 0.5).2 < 0. && moon_way(12., 0.).2 > 0.8);
        assert!(at(0., 0.5).moonlight() > 0.95 && at(0., 0.).moonlight() == 0. && at(23., 0.75).moonlight() == 0. && at(4., 0.75).moonlight() > 0.3);
        assert!(at(0., 0.5).light() > 2. * at(0., 0.).light() && at(0., 0.).light() > 0.);
        // The first night somebody is out has a moon.
        assert!(moon_lit(moon_age(0.6)) > 0.9);
    }
    #[test]
    fn stars_are_as_hot_as_they_look_and_stand_where_they_did() {
        let all: Vec<_> = (0..RINGS).flat_map(|r| (0..many(r)).map(move |n| (r, n))).filter_map(|(r, n)| star(7, r, n).map(|s| (r, s))).collect();
        println!("{} stars", all.len());
        assert!(all.len() > 2500 && all.len() < 8000 && all.iter().all(|s| s.0 < RINGS - 4) && (0..RINGS).all(|r| many(r) as usize <= ACROSS));
        let (cool, hot) = (starlight(HEAT.0), starlight(HEAT.1));
        assert!(cool[0] > 1.3 * cool[2] && hot[2] > 1.3 * hot[0], "{cool:?} {hot:?}");
        // It turns about the empty place, and comes up in the east.
        let p = turned(V(0., 0., 1.), 5.);
        assert!((p.dot(V(EMPTY.0, EMPTY.1, EMPTY.2)) - 1.).abs() < 0.01);
    }
}
