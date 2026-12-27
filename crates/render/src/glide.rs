//! Presentation between simulation steps. Doors supply their last accepted movement directly. The
//! remaining effects are sampled when a picture is drawn.
//!
//! The rules go at sixty steps a second and the screen at whatever it likes. Where bodies are they know themselves: `Mob::stand`.

use gem_core::map::MobKind;
use gem_core::state::{Mob, Mode};
use gem_core::tuning::DT;
use gem_core::World;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { /// Of somebody over the ground, by number, like the next two.
    Height, /// How near a dive is.
    Dive, /// Which way a sentry's light points.
    Beam, /// The star on its way down: x, y, height, and how far it is.
    Star, /// How far a portcullis has dropped.
    Grate }

#[derive(Default)]
pub struct Glide { was: Vec<(u64, f32)>, now: Vec<(u64, f32)>, time: f32, place: Option<gem_core::places::Which>, /// Steps from the one to the other: more than one where pictures are slower than the rules.
    steps: f32, ahead: f32 }
/// After so many steps at once it was no slow picture, but another moment.
const FAR: f32 = 8.;

fn key(what: What, id: u32) -> u64 { (what as u64) << 32 | id as u64 }
/// How near a harrier's dive is, 0 to 1, while there is one.
pub fn dive(m: &Mob) -> Option<f32> { if m.kind != MobKind::Harrier { return None; } match m.mode { Mode::Windup => Some((m.t / 1.5).min(1.)), Mode::Attack => Some(1.), _ => None } }

impl Glide {
    /// Once for every picture, `ahead` of a step from the last one to this one.
    pub fn follow(&mut self, w: Option<&World>, ahead: f32) {
        self.ahead = ahead;
        let Some(w) = w else { *self = Glide::default(); return };
        if self.time == w.time && self.place == Some(w.floor.which()) { return; }
        self.steps = ((w.time - self.time) / DT).round();
        std::mem::swap(&mut self.was, &mut self.now);
        if self.place != Some(w.floor.which()) || !(1. ..=FAR).contains(&self.steps) { self.was.clear(); }
        (self.time, self.place) = (w.time, Some(w.floor.which()));
        self.now.clear();
        for (i, d) in w.floor.doors.iter().enumerate() {
            let k = key(What::Grate, i as u32);
            let goal = (d.grate_until > w.time) as u8 as f32;
            let prev = self.was.binary_search_by_key(&k, |n| n.0).map_or(goal, |i| self.was[i].1);
            // Seconds of travel. Gravity drops the grate faster than its counterweight lifts it.
            let dt = self.steps.max(0.) * DT;
            let drop = prev + (goal - prev).clamp(-dt / 0.30, dt / 0.18);
            self.now.push((k, drop));
        }
        for m in w.mobs.iter().filter(|m| !m.gone) {
            self.now.push((key(What::Height, m.id), m.h));
            if m.kind == MobKind::Sentry { self.now.push((key(What::Beam, m.id), m.v)); }
            if let Some(k) = dive(m) { self.now.push((key(What::Dive, m.id), k)); }
        }
        if let Some((x, y, h, t)) = w.star_at() { self.now.extend([x, y, h, t].iter().enumerate().map(|(i, v)| (key(What::Star, i as u32), *v))); }
        self.now.sort_unstable_by_key(|n| n.0);
    }
    /// Where to draw what stands at `now` in the rules. What was not there a step ago is where it is.
    pub fn at(&self, what: What, id: u32, now: f32) -> f32 {
        let k = key(what, id);
        let Ok(i) = self.was.binary_search_by_key(&k, |n| n.0) else { return now };
        let mut by = now - self.was[i].1;
        if what == What::Beam { by = by.sin().atan2(by.cos()); }
        now - by / self.steps * (1. - self.ahead)
    }
    pub fn door(&self, world: &World, i: usize) -> f32 {
        let now = world.floor.doors[i].open;
        if self.ahead >= 1. { return now; }
        let Some(before) = world.door_open_before_step(i) else { return now };
        if self.ahead <= 0. { return before; }
        now - (now - before) * (1. - self.ahead)
    }

    pub fn grate(&self, i: usize, down: bool) -> f32 {
        let k = key(What::Grate, i as u32);
        let now = self.now.binary_search_by_key(&k, |n| n.0).map_or(down as u8 as f32, |i| self.now[i].1);
        let drop = self.at(What::Grate, i as u32, now);
        drop * drop
    }
    pub fn star(&self, w: &World) -> Option<(f32, f32, f32, f32)> {
        let (x, y, h, t) = w.star_at()?;
        let at = |i, v| self.at(What::Star, i, v);
        Some((at(0, x), at(1, y), at(2, h), at(3, t)))
    }
}

#[cfg(test)]
#[path = "glide_door_tests.rs"]
mod door_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn opening_door() -> World {
        let mut lab = World::lab(7);
        lab.floor.rooms[0].biome = gem_core::map::Biome::Timber;
        lab.lab_leaf(9., 7.);
        lab.floor.doors[0].barred = false;
        let mut w = World::lab_on(lab.floor);
        w.mobs.clear();
        let (x, y) = w.floor.doors[0].center();
        let x = x + 0.95;
        (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y);
        w
    }

    /// Follows a whole floor on a screen of so many a second: `see` is asked for what is drawn, and the furthest that went from one picture
    /// to the next comes back, beside the furthest it went in the rules in one step.
    fn play(w: &mut World, rate: f32, secs: f32, see: impl Fn(&World, &Glide) -> f32, rule: impl Fn(&World) -> f32) -> (f32, f32) {
        let (mut g, mut owed, mut drawn, mut stepped) = (Glide::default(), 0f32, 0f32, 0f32);
        g.follow(Some(w), 1.);
        let (mut last, mut r) = (see(w, &g), rule(w));
        for _ in 0..(secs * rate) as u32 {
            owed += 1. / rate;
            while owed >= DT { owed -= DT; w.step(&Default::default()); let n = rule(w); stepped = stepped.max((n - r).abs()); r = n; }
            g.follow(Some(w), owed / DT);
            let n = see(w, &g);
            drawn = drawn.max((n - last).abs());
            last = n;
        }
        (drawn, stepped)
    }
    /// A door that opens before the player moves as evenly as the screen allows, fast or slow, and ends where the rules have it.
    #[test]
    fn a_door_moves_at_the_pace_of_the_screen() {
        for rate in [60f32, 144., 240., 40.] {
            let mut w = opening_door();
            let i = 0;
            let (drawn, stepped) = play(&mut w, rate, 1., |w, g| g.door(w, i), |w| w.floor.doors[i].open);
            assert!(w.floor.doors[i].open == 1. && stepped > 0.05, "it did not open: {stepped} a step");
            assert!(drawn < stepped * 60. / rate * 1.05, "at {rate} a second it leapt {drawn}, where {stepped} is a step");
        }
    }
    #[test]
    fn the_grate_drops_and_lifts_over_several_steps() {
        let mut w = World::lab_door(1, gem_core::map::Biome::Timber);
        let mut g = Glide::default();
        g.follow(Some(&w), 1.);
        assert_eq!(g.grate(0, false), 0.);
        w.lab_bar(0, false, 1.);
        for step in 1..=12 {
            w.step(&Default::default());
            g.follow(Some(&w), 1.);
            let k = g.grate(0, true);
            if step == 1 { assert!(k > 0. && k < 0.1, "the grate dropped {k} in a step"); }
        }
        assert_eq!(g.grate(0, true), 1.);
        w.lab_bar(0, false, 0.);
        w.step(&Default::default());
        g.follow(Some(&w), 1.);
        assert!((0.5..1.).contains(&g.grate(0, false)));
        for _ in 0..18 {
            w.step(&Default::default());
            g.follow(Some(&w), 1.);
        }
        assert_eq!(g.grate(0, false), 0.);
    }

    /// A hit holds the world still: the last step is shown whole, and `ahead` stays at 1 until the next step comes. A door that is opening then
    /// neither goes on nor falls back, and sets off again no faster than it ever goes.
    #[test]
    fn a_hit_that_holds_the_world_holds_the_door() {
        for rate in [60f32, 144., 240.] {
            let mut w = opening_door();
            let i = 0;
            let open = |w: &World| w.floor.doors[i].open;
            let (mut g, mut owed, mut step) = (Glide::default(), 0f32, 0f32);
            g.follow(Some(&w), 1.);
            let mut last = open(&w);
            // How long it is still held, whether the last step is shown whole, and how many pictures were.
            let (mut held, mut hit, mut whole, mut pinned) = (0f32, false, 0, false);
            for _ in 0..rate as u32 {
                let was = pinned;
                if held > 0. { held -= 1. / rate; } else {
                    owed += 1. / rate;
                    while owed >= DT { owed -= DT; pinned = false; let n = open(&w); w.step(&Default::default()); step = step.max(open(&w) - n); if !hit && open(&w) > 0.4 { (hit, held, owed, pinned) = (true, 0.07, 0., true); } }
                }
                g.follow(Some(&w), if pinned { 1. } else { owed / DT });
                let n = g.door(&w, i);
                if was && pinned { whole += 1; assert!(n == last && n == open(&w), "at {rate} it went from {last} to {n} while it was held"); }
                // The picture of the hit shows its step whole at once: that is the one that may leap, by less than two steps.
                else { assert!(n - last > -1e-6 && n - last < step * if pinned { 2. } else { (60. / rate).max(1.) * 1.05 } + 1e-6, "at {rate} it went from {last} to {n}, where {step} is a step"); }
                if was && !pinned { assert!(n - last < step * 60. / rate * 1.05 + 1e-6, "at {rate} it leapt after the hit: {last} to {n}"); }
                last = n;
            }
            assert!(hit && whole as f32 >= 0.07 * rate - 1. && last == 1., "{rate}: {whole} pictures held, open {last}");
        }
    }
    /// With the whole step gone by it is where the rules have it, to the bit: a still is what it was. So is whatever has just come, and all of it after a leap.
    #[test]
    fn at_the_end_of_a_step_nothing_is_changed() {
        let mut w = opening_door();
        let before = w.floor.doors[0].open;
        w.step(&Default::default());
        let now = w.floor.doors[0].open;
        assert!(now > before);
        let mut g = Glide { was: vec![(key(What::Height, 3), 0.2), (key(What::Beam, 1), 3.1)], steps: 1., ahead: 1., ..Default::default() };
        assert_eq!(g.door(&w, 0), now);
        g.ahead = 0.5;
        assert_eq!(g.door(&w, 0), now - (now - before) * 0.5);
        // Round the back the short way.
        assert!((g.at(What::Beam, 1, -3.1) - -3.1).abs() < 0.05);
        // Other tracks still use the observations made two steps apart.
        g.steps = 2.;
        assert!((g.at(What::Height, 3, 0.4) - 0.35).abs() < 1e-6);
        let mut w = World::new(7, gem_core::Delver::ALL[0]);
        g.follow(Some(&w), 0.);
        w.time += 3.;
        g.follow(Some(&w), 0.);
        assert!(g.was.is_empty());
    }
}
