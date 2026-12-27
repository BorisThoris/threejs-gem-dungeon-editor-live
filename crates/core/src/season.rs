//! The year. It is a number that follows from the clock, and it does two things only: days grow longer and shorter, and warmer
//! and colder. All that is seen of a season comes from those two, by the rules that hold for warmth and light at any time.
//!
//! Leaves are the first of them. A bud opens on warm days that are not too dark. When days grow short the leaf grows old, sooner
//! where it is cold: it turns, and lets go. So a tree on warm ground keeps its leaves longer, and nobody had to say so.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::sky::Sky;
use crate::state::*;
use crate::map::ThingKind;
use crate::tuning::{season::*, sky::DAY};
use std::f32::consts::FRAC_PI_2;

/// Where in the year a day is, counted from the first morning: 0 the middle of spring, 1 of summer, 2 of autumn, 3 of winter.
pub fn year_at(days: f64) -> f32 { (FIRST + days / DAYS).rem_euclid(4.) as f32 }
/// The clock at which it is that time of the year, the first time round, the same time of day as on the first morning.
pub fn clock_of(year: f32) -> f64 { ((year as f64 - FIRST).rem_euclid(4.) * DAYS).round() * DAY }
/// How long the days are: 1 in summer, -1 in winter. The sun's height goes by it.
pub fn daylight(year: f32) -> f32 { (year * FRAC_PI_2).sine() }
/// Degrees in the middle of a middling day.
pub fn warmth(year: f32) -> f32 { MIDDLING + SWINGS * daylight(year) }

impl Sky {
    /// Days since the first morning, with their fraction: those lived through and those that dives have cost.
    pub fn days(&self) -> f64 { (self.clock + self.ahead) / DAY }
    pub fn year(&self) -> f32 { year_at(self.days()) }
}

/// How old the leaves of a tree are after a day of so many degrees and so much daylight, `longer` or shorter than the one before:
/// 0 is a bud, 1 a leaf; from there to 2 it turns and lets go, and what is left is the bud of the next.
fn ages(leaf: f32, warm: f32, light: f32, longer: bool, days: f32) -> f32 {
    if leaf < 1. {
        // Warmth alone opens nothing in the dark of the year.
        if light < DIM || !longer && leaf <= 0. { return leaf; }
        return (leaf + ((warm - BUDS) / WELL).clamp(0., 1.6) * days / OPENS).smaller(1.);
    }
    // What is still there when the days grow again, on warm ground, is pushed off by the next.
    if longer && leaf > 1. { let old = leaf + days; return if old >= 2. { 0. } else { old }; }
    if longer || light > SHORT { return leaf; }
    let old = leaf + (0.35 + 0.65 * (SHORT - light)) * ((26. - warm) / 14.).clamp(0.12, 1.5) * days / TURNS;
    if old >= 2. { 0. } else { old }
}
/// The leaves of a tree after so many days, where the ground is so much warmer than elsewhere; `early`, -1 to 1, is its own. It is
/// gone through from the winter before last, so it holds after any time away and need not be kept.
pub fn leaf_at(days: f64, warmer: f32, early: f32) -> f32 {
    const STEP: f64 = 0.125;
    let mut leaf = 0.;
    let begin = (FIRST + days / DAYS).div_euclid(4.) * 4. - 5.;
    let mut t = (begin - FIRST) * DAYS;
    while t < days {
        let year = year_at(t) + early * APART * 0.25;
        leaf = ages(leaf, warmth(year) + warmer, daylight(year), (year * FRAC_PI_2).cosine() > 0., STEP as f32);
        t += STEP;
    }
    leaf
}

/// How much of a crown has come down at that age.
fn down(leaf: f32) -> f32 { ((leaf - LETS) / (2. - LETS)).clamp(0., 1.) }
/// How much of a crown lies under a tree after so many days, 1 for all of one: what has come down and has not rotted since. `down`
/// says how much of it has at what age, of leaves or of petals, and those rot so much faster.
pub(crate) fn lies_at(days: f64, warmer: f32, early: f32, down: fn(f32) -> f32, tender: f32) -> f32 {
    const STEP: f64 = 0.125;
    let (mut leaf, mut lies) = (0f32, 0f32);
    let mut t = ((FIRST + days / DAYS).div_euclid(4.) * 4. - 5. - FIRST) * DAYS;
    while t < days {
        let year = year_at(t) + early * APART * 0.25;
        let now = ages(leaf, warmth(year) + warmer, daylight(year), (year * FRAC_PI_2).cosine() > 0., STEP as f32);
        lies += if leaf > 1. && now < 1. { 1. - down(leaf) } else { down(now) - down(leaf) };
        lies *= (1. - crate::litter::rots(warmth(year) + warmer, 0.3) * tender * STEP as f32).larger(0.);
        leaf = now;
        t += STEP;
    }
    lies
}

/// How green grass is after so many days, 0 straw to 1, where the ground is so much warmer than elsewhere: it goes after the
/// warmth and a little after the light, days behind them, and holds after any time away.
pub fn sward_at(days: f64, warmer: f32) -> f32 {
    const STEP: f64 = 0.25;
    let mut green = 1.;
    for k in (0..40).rev() {
        let year = year_at(days - k as f64 * STEP);
        let goal = ((warmth(year) + warmer - 3.) / 7.).clamp(0., 1.) * (0.85 + 0.15 * daylight(year));
        green += (goal - green) * STEP as f32 / FADES;
    }
    green
}

/// A needle is made to stay the winter, and ages as fast as it grows.
fn stays(k: ThingKind) -> bool { k == ThingKind::Pine }

/// Where a crown is in the year. Bud is 0, full green 127, and bare 254.
pub fn leaf_step(leaf: f32) -> u8 { (leaf.clamp(0., 2.) * 127.).round() as u8 }

/// When a leaf grain opens and falls. Leaves that turn to the light open first and keep longer.
/// The low four bits are the opening, the high four the fall from the second half of the year.
pub fn leaf_life(s: &gem_matter::Slot) -> u8 {
    let light = ((s.normal.2 + 1.) * 0.5).clamp(0., 1.);
    let opens = ((1. - light) * LEAF_OPENS).round() as u8;
    let falls = (LEAF_FALLS.0 + light * (LEAF_FALLS.1 - LEAF_FALLS.0)).round() as u8;
    opens | (falls << 4)
}
/// Whether that leaf grain is open and still on the twig at this age.
pub fn leaf_out(step: u8, life: u8) -> bool { step > (life & 15) * 8 && step < 128 + (life >> 4) * 8 }

/// How much one of them is ahead of the others, -1 to 1.
pub(crate) fn own(thing: usize) -> f32 { ((thing as u32).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 32768. - 1. }

/// How the leaves of everything rooted here are, by its place among the things: 1 for whatever has none.
#[derive(Clone, Default)]
pub struct Leaves { of: Vec<f32>, trees: Vec<u32>, turn: usize, /// Goes up when one looks otherwise.
    pub rev: u32 }
// `rev` is for whoever draws them: see `past::takes_over`.
crate::pack::pack!(Leaves { of, trees, turn } anew { rev: 0 });
impl Leaves { pub(crate) fn sane(&self, things: usize) -> bool { self.of.len() <= things && self.trees.iter().all(|t| (*t as usize) < self.of.len()) && self.turn < self.trees.len().max(1) * 4 } }
impl Leaves { pub fn of(&self, thing: usize) -> f32 { self.of.get(thing).copied().unwrap_or(1.) }
    /// Everything that has any, and how they are.
    pub fn all(&self) -> impl Iterator<Item = (usize, f32)> + '_ { self.trees.iter().map(|i| (*i as usize, self.of(*i as usize))) } }

impl World {
    /// Add a rooted shrub that has grown since this floor was laid.
    pub(crate) fn leaves_add(&mut self, i: usize) {
        if !self.sky.on { return; }
        let age = self.leaf_now(i);
        self.leaves.of.resize(self.floor.things.len(), 1.);
        self.leaves.of[i] = age;
        self.leaves.trees.push(i as u32);
        self.leaves.rev = self.leaves.rev.wrapping_add(1);
    }

    pub(crate) fn leaves_lay(&mut self) {
        self.leaves = Leaves { rev: self.leaves.rev.wrapping_add(1), ..Default::default() };
        if !self.sky.on { return; }
        self.leaves.trees = (0..self.floor.things.len()).filter(|i| crate::green::is_tree(self.floor.things[*i].kind) || self.floor.things[*i].kind == ThingKind::Bush).map(|i| i as u32).collect();
        self.leaves.of = vec![1.; self.floor.things.len()];
        for k in 0..self.leaves.trees.len() { let i = self.leaves.trees[k] as usize; self.leaves.of[i] = self.leaf_now(i); }
    }
    /// One of them a step. A day is long, and they are none of them in a hurry.
    pub(crate) fn leaves_step(&mut self) {
        if self.leaves.trees.is_empty() { return; }
        self.leaves.turn = (self.leaves.turn + 1) % (self.leaves.trees.len() * 4);
        if self.leaves.turn == 0 { self.petals_lost(); }
        if !self.leaves.turn.is_multiple_of(4) { return; }
        let i = self.leaves.trees[self.leaves.turn / 4] as usize;
        let now = self.leaf_now(i);
        let lets = down(now) - down(self.leaves.of[i]);
        if lets > 0. || now < 1. && self.leaves.of[i] > 1. { self.sheds(i, if lets > 0. { lets } else { 1. - down(self.leaves.of[i]) }, true); }
        self.petals_step(i, self.leaves.of[i], now);
        if leaf_step(now) != leaf_step(self.leaves.of[i]) { self.leaves.rev = self.leaves.rev.wrapping_add(1); }
        self.leaves.of[i] = now;
    }
    /// The wind takes a leaf off a crown now and then, one that sat loosely: it is gone from its tree, and lies where it comes down.
    pub(crate) fn leaf_blown(&mut self) {
        if self.leaves.trees.is_empty() || !self.sim.beat.is_multiple_of(TUGS) { return; }
        let beat = self.sim.beat;
        let d = |k| crate::sky::dice(beat, k, 0x1eaf);
        let (px, py) = (self.player.x, self.player.y);
        let near: Vec<usize> = self.leaves.trees.iter().map(|i| *i as usize).filter(|i| {
            let t = &self.floor.things[*i];
            crate::green::is_tree(t.kind) && !stays(t.kind) && !t.gone && (0.9..LETS).contains(&self.leaves.of[*i]) && (t.x - px).hypotenuse(t.y - py) < TUGGED && !self.building.falls.iter().any(|f| f.thing == *i)
        }).collect();
        if near.is_empty() { return; }
        let i = near[(d(1) * near.len() as f32) as usize];
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        let w = self.wind_at(x, y);
        if d(2) > w.0.hypotenuse(w.1) * TUG { return; }
        // Whatever has a body of its own is kept with every save, so no more than a few of them get one by this.
        let had = self.prop(i).is_some();
        if !had && self.props.iter().filter(|p| crate::green::is_tree(self.floor.things[p.thing].kind)).count() >= TORN { return; }
        let (mut p, mut lost) = (self.unprop(i), false);
        if let Some(f) = crate::props::stand(&self.floor.things[i], p.sunk, &mut self.sim.pose) {
            let slots = &gem_matter::plan(f).slots;
            let age = leaf_step(self.leaves.of(i));
            let loose = |j: &usize| {
                let s = &slots[*j];
                s.thin && s.stuff == gem_matter::Stuff::Leaf && p.body.skin[*j].held && p.body.skin[*j].heat == 0 && crate::ether::whim(*j) < LOOSE && leaf_out(age, leaf_life(s))
            };
            // A crown may reach over a wall, and what hangs there has nowhere to fly.
            let clear = |at: &(usize, gem_matter::V)| self.floor.tile(at.1.0, at.1.1).open();
            let mut all: Vec<_> = (0..TRIES).map(|k| (d(3 + k) * slots.len() as f32) as usize).filter(loose).map(|j| (j, self.sim.pose[slots[j].part as usize].put(slots[j].at))).filter(clear).take(HANDFUL).collect();
            all.sort_by_key(|a| a.0);
            all.dedup_by_key(|a| a.0);
            for (j, at) in all {
                lost = true;
                p.body.drop(&slots[j], j);
                self.free(crate::ether::Grain::dust(at.0, at.1, at.2, (w.0 * 0.25, w.1 * 0.25, 0.), gem_matter::Stuff::Leaf, crate::tuning::litter::HUES[crate::litter::hue_of(self.floor.things[i].kind) as usize]));
            }
        }
        if had || lost { self.props.push(p); }
    }
    fn leaf_now(&self, thing: usize) -> f32 {
        let t = &self.floor.things[thing];
        if stays(t.kind) { return 1.; }
        leaf_at(self.sky.days(), BELOW * self.sky.hearth(t.x, t.y), own(thing))
    }
    /// How the leaves are on a piece of a tree that lies there: like those of the nearest that loses any.
    pub fn leaf_by(&self, f: gem_matter::Figure, x: f32, y: f32) -> f32 {
        use gem_matter::Figure::{Pine, Pine1};
        if matches!(f, Pine | Pine1) { return 1.; }
        let far = |i: usize| (self.floor.things[i].x - x).hypotenuse(self.floor.things[i].y - y);
        self.leaves.all().filter(|a| !stays(self.floor.things[a.0].kind)).min_by(|a, b| far(a.0).against(&far(b.0))).map_or(1., |a| a.1)
    }
    /// How much of its crown lies under something rooted here, from before today.
    pub(crate) fn lies_under(&self, thing: usize) -> f32 {
        let t = &self.floor.things[thing];
        if stays(t.kind) || crate::litter::hue_of(t.kind) == 0 { return 0.; }
        lies_at(self.sky.days(), BELOW * self.sky.hearth(t.x, t.y), own(thing), down, 1.)
    }
    /// The same place at another time of the year, for trying things in.
    pub fn lab_year(&mut self, year: f32) { (self.sky.clock, self.sky.ahead) = (clock_of(year), 0.); self.sky.fix(self.sky.fixed); self.leaves_lay(); self.litter_lay(); (self.green.fresh, self.green.rev) = (sward_at(self.sky.days(), 0.), self.green.rev + 1); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grass_goes_to_straw_in_the_cold_and_comes_back_and_stays_green_on_warm_ground() {
        let at = |year: f32, warmer| { let mut d = (year as f64 - FIRST) * DAYS; if d < 0. { d += 4. * DAYS; } sward_at(d, warmer) };
        println!("{:?}", (0..16).map(|k| (k as f32 / 4., at(k as f32 / 4., 0.))).collect::<Vec<_>>());
        assert!(at(1., 0.) > 0.9 && at(0.7, 0.) > 0.85 && at(3.2, 0.) < 0.15 && at(3.2, 14.) > 0.6);
        // It is behind the warmth: at the same warmth there is more green in autumn than in spring.
        assert!(at(2.4, 0.) > at(3.6, 0.) + 0.1);
    }
    #[test]
    fn the_year_goes_round_and_begins_before_summer() {
        assert!((year_at(0.) - 0.6).abs() < 1e-4 && (year_at(24.) - 0.6).abs() < 1e-4);
        for y in [0., 1., 2., 3.] { let off = (year_at(clock_of(y) / DAY) - y).abs(); assert!(off.smaller(4. - off) < 0.1, "{y}: {off}"); }
        assert!(warmth(1.) > 20. && warmth(3.) < 3.);
    }
    #[test]
    fn leaves_come_turn_and_go_and_come_again() {
        let at = |year: f64| leaf_at((year - FIRST) * DAYS, 0., 0.);
        for round in [0., 4., 8.] {
            assert_eq!(at(round + 1.), 1., "green in summer");
            assert!((1.1..2.).contains(&at(round + 2.)), "turning in autumn: {}", at(round + 2.));
            assert_eq!(at(round + 3.), 0., "bare in winter");
            assert!((0.01..1.).contains(&at(round + 3.95)) , "in bud in spring: {}", at(round + 3.95));
        }
        assert_eq!(leaf_at(0., 0., 0.), 1., "the first morning is green");
    }
    #[test]
    fn warm_ground_keeps_them_longer_and_greens_nothing_in_winter() {
        let bare = |warmer: f32| (0..240).map(|k| 1. + k as f64 / 100.).find(|y| leaf_at((y - FIRST) * DAYS, warmer, 0.) == 0.).expect("they go");
        assert!(bare(12.) > bare(0.) + 0.1, "{} and {}", bare(12.), bare(0.));
        assert!(bare(-4.) < bare(0.));
        // However warm somebody makes it: a bud waits for the light.
        for k in 0..12 { let y = 2.5 + k as f32 * 0.1; assert_eq!(ages(0., 40., daylight(y), y > 3., 1.), 0., "{y}"); }
        assert!(ages(0., 20., daylight(3.95), true, 1.) > 0.3, "and in spring it does not");
    }
    #[test]
    fn nothing_jumps_but_the_last_leaf() {
        let mut was = leaf_at(0., 0., 0.);
        for k in 1..24 * 16 { let now = leaf_at(k as f64 / 16., 0., 0.); assert!((now - was).abs() < 0.12 || was > 1.85 && now < 0.1, "{k}: {was} {now}"); was = now; }
    }
}
