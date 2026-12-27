//! How far each light is seen by day beside what light is there already: the sky's, the sun's and that of stronger lamps. No further is it
//! worked out, and before that it runs out softly. One rule for all of them, by how strong a light is and what falls on the ground round it.
//! By night and below ground nothing is taken away: there a lamp is seen as far as it reaches.
//! What burns is drawn as ever, hands are lit as ever, and the rules know nothing of this: whoever finds somebody by a light goes by
//! `World::lights`.

use crate::camera::{Camera, V3};
use crate::scene::Glow;
use crate::sky::Day;
use gem_core::land::SKY;
use gem_core::map::Floor;
use gem_core::nav::clear;

/// How many times what is there already a light has to add at a place for its end to be no nearer: in the dark, and under the sky in full
/// day, when eyes have narrowed. Where it adds a quarter of that its end is half as far off as the place.
const SHOWS: [f32; 2] = [0.02, 0.8];
/// From this share of its end on a light runs out: `ends` in reach.wgsl.
const SOFT: f32 = 0.65;
/// As far as anybody looks, in reaches of the light. From there on nothing of it is taken away.
const ALL: f32 = 1.02 / SOFT;
/// One is looked at again after so many seconds, for the sun goes slowly, or when it has moved so far, in tiles, or is so much stronger or
/// weaker than it was; never more than one in a frame.
const AGAIN: f32 = 1.;
const MOVED: f32 = 0.25;
const CHANGED: f32 = 0.1;
/// Across how many places each way at the most it is looked at from its middle.
const PLACES: f32 = 16.;
/// Of those that are new in a picture so many are looked at in it, and the rest begin whole.
const NEW: usize = 8;
/// How fast its end moves out and in, in reaches a second.
const OUT: f32 = 1.;
const IN: f32 = 0.5;
/// What there is to see by where there is no light.
const DARK: f32 = 0.02;
/// A light that has moved no further than this between two frames is the same one, in tiles.
const SAME: f32 = 0.7;

#[derive(Clone, Copy)]
struct Known { at: V3, hand: bool, now: f32, to: f32, /// How strong it is, how long ago it was looked at, and where and how strong it was then.
    much: f32, ago: f32, then: (V3, f32) }
#[derive(Default)]
pub struct Beside { known: Vec<Known>, was: Vec<Known> }

fn apart(a: V3, b: V3) -> f32 { (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]) }
fn luma(c: V3) -> f32 { 0.26 * c[0] + 0.68 * c[1] + 0.06 * c[2] }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
/// How strong a light is on the whole. As it wavers it would else end somewhere else at every look.
fn steady(g: &Glow) -> f32 { luma([g.color[0], g.color[1], g.color[2]]) / g.gain.max(0.05) }
/// What gets from a light to something so far off, as light.wgsl has it.
fn gives(g: &Glow, d: f32) -> f32 {
    let (r, k) = (g.at[3], (d / g.at[3]).powi(2));
    if k >= 1. { return 0.; }
    let small = (r / 5.9).min(1.);
    let held = if g.color[3] < 0. { (0.22 + 0.78 * smooth(0.5, 9.5, d)).max(0.4) } else { 0.12 + 0.88 * smooth(0.2 * small, 2.6 * small, d) };
    steady(g) * held * (1. - k) * (1. - k) / (1. + 2.5 * k)
}
/// The least of the sky that `opened` gives under a roof, and under none.
const LEAST: [f32; 2] = [0.14, 0.45];
/// How much of the sky is over a place, as `opened` in sky.wgsl has it.
fn opened(f: &Floor, x: f32, y: f32) -> f32 {
    let open = |x: f32, y: f32| { let i = f.idx(x, y); if f.tiles[i].open() { (f.ceil[i] >= SKY) as u8 as f32 } else { 0.25 } };
    let roofed = open(x, y) == 0.;
    let much = (0..9).map(|k| { let far = if roofed { 1. + 0.4 * (k * 4 % 9) as f32 } else { 1.6 }; let o = open(x + ((k % 3) as f32 - 1.) * far, y + ((k / 3) as f32 - 1.) * far); if roofed && o < 1. { 0. } else { o } }).sum::<f32>() / 9.;
    if roofed { LEAST[0] + 0.8 * much } else { LEAST[1] + 0.55 * much }
}
/// Whether the sun, or the moon, gets to the ground there past walls and roofs.
fn sunny(f: &Floor, x: f32, y: f32, to: V3) -> bool {
    if to[2] <= 0.02 || f.ceil[f.idx(x, y)] < SKY { return false; }
    let (z, flat) = (f.bare_at(x, y), to[0].hypot(to[1]).max(1e-3));
    (1..=12).all(|k| { let far = k as f32 * 0.7; let i = f.idx(x + to[0] / flat * far, y + to[1] / flat * far); f.tiles[i].open() && f.ceil[i] >= SKY || z + to[2] / flat * far > if f.tiles[i].open() { f.over[i] } else { f.ceil[i] } })
}

impl Beside {
    pub fn forget(&mut self) { self.known.clear(); }
    /// Says of each where it ends, and leaves out those that are not seen at all.
    pub fn trim(&mut self, f: &Floor, day: Option<&Day>, wet: f32, cam: &Camera, glows: &mut Vec<Glow>, dt: f32) {
        std::mem::swap(&mut self.known, &mut self.was);
        self.known.clear();
        for g in glows.iter() {
            let (at, hand, much) = ([g.at[0], g.at[1], g.at[2]], g.color[3] < 0., steady(g) * g.at[3]);
            let far = |k: &Known| apart(k.at, at);
            let same = (0..self.was.len()).filter(|i| self.was[*i].hand == hand && far(&self.was[*i]) < SAME).min_by(|a, b| far(&self.was[*a]).total_cmp(&far(&self.was[*b])));
            self.known.push(same.map_or(Known { at, hand, now: -1., to: ALL, much, ago: AGAIN, then: (at, much) }, |i| { let k = self.was.swap_remove(i); Known { at, much, ago: k.ago + dt, ..k } }));
        }
        // One that has just come into the picture ends at once where it does: whoever turns round sees no light draw in.
        let mut new = NEW;
        for i in 0..glows.len() { if self.known[i].now < 0. { let (to, ago) = if new > 0 { new -= 1; (seen(f, day, wet, glows, i), 0.) } else { (ALL, AGAIN) }; (self.known[i].now, self.known[i].to, self.known[i].ago) = (to, to, ago); } }
        // Whoever has waited longest is first, and a step or another strength counts as waiting.
        let due = |k: &Known| k.ago / AGAIN + apart(k.at, k.then.0) / MOVED + (k.much / k.then.1.max(1e-3) - 1.).abs() / CHANGED;
        if let Some(i) = (0..glows.len()).max_by(|a, b| due(&self.known[*a]).total_cmp(&due(&self.known[*b]))).filter(|i| due(&self.known[*i]) >= 1.) {
            let k = &mut self.known[i];
            (k.to, k.ago, k.then) = (seen(f, day, wet, glows, i), 0., (k.at, k.much));
        }
        for (g, k) in glows.iter_mut().zip(&mut self.known) {
            k.now += (k.to - k.now).clamp(-IN * dt, OUT * dt);
            g.ends = g.at[3] * k.now;
            if k.now < 1. { g.cover = cam.cover(k.at, g.ends).unwrap_or([0.; 4]); }
        }
        glows.retain(|g| g.ends > 0.05 && g.cover[0] < g.cover[2]);
    }
}
/// Out to where one of them is seen, in its reaches.
fn seen(f: &Floor, day: Option<&Day>, wet: f32, all: &[Glow], own: usize) -> f32 {
    let Some(day) = day else { return ALL };
    let noon = smooth(0.1, 0.9, luma(day.fill) + luma(day.light) * 0.5);
    if noon <= 0. { return ALL; }
    let g = &all[own];
    let r = g.at[3];
    let step = (r / PLACES).ceil().max(1.);
    let n = (r / step).ceil() as i32;
    let mid = [g.at[0], g.at[1]].map(|v| (v / step).floor());
    // By day an eye sees little of a lamp, and out of doors nothing throws its light back: `daylight` and `lamplight` in above.wgsl.
    let bright = (luma(day.fill) * 1.6).min(1.);
    let mut most = 0f32;
    for b in -n..=n { for a in -n..=n {
        let (x, y) = ((mid[0] + a as f32 + 0.5) * step, (mid[1] + b as f32 + 0.5) * step);
        let far = |g: &Glow| (x - g.at[0]).hypot(y - g.at[1]).hypot(0.7);
        let d = far(g);
        // Nothing here could say that it goes further than is known by now.
        if d >= r || x < 0. || y < 0. || x >= f.w as f32 || y >= f.h as f32 || d * ALL * 1.2 <= most || !f.tiles[f.idx(x, y)].open() { continue; }
        let given = gives(g, d);
        let shows = |sky: f32| SHOWS[0] + (SHOWS[1] - SHOWS[0]) * sky * noon;
        let fill = |sky: f32| DARK + sky * 0.75 * luma(day.fill);
        // More of the sky only makes it end nearer, so most places need not be asked how much of it they have.
        let least = LEAST[(f.ceil[f.idx(x, y)] >= SKY) as usize];
        if d * (given * (1. + 2. * wet) / (fill(least) * shows(least))).sqrt() <= most { continue; }
        let sky = opened(f, x, y);
        let dims = (1. - 0.45 * sky) * (1. - 0.8 * sky * bright);
        let adds = |g: &Glow| gives(g, far(g)) * dims;
        let mine = given * dims * (1. + 2. * wet * sky);
        let goes = |there: f32| d * (mine / (there * shows(sky))).sqrt().min(ALL * 1.2);
        let mut there = fill(sky);
        if goes(there) <= most { continue; }
        if sunny(f, x, y, day.to) { there += luma(day.light) * (1. - 0.7 * day.cloud) * (0.3 + 0.7 * day.to[2]); }
        for (_, o) in all.iter().enumerate().filter(|(i, _)| *i != own) {
            let theirs = adds(o);
            // Of two that are alike neither gives way.
            if theirs > mine && clear(f, o.at[0], o.at[1], x, y, false) { there += theirs * smooth(1., 2., theirs / mine.max(1e-6)); }
        }
        if goes(there) > most && clear(f, g.at[0], g.at[1], x, y, false) { most = goes(there); }
    } }
    // Between places that lie apart there may be one that is seen when they are not.
    ((most + 0.7 * (step - 1.)) / r).min(ALL)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky;
    use gem_core::World;
    use gem_core::data::Delver;

    fn flame(x: f32, y: f32, h: f32, r: f32) -> Glow { Glow { at: [x, y, h, r], color: [5.5, 2.6, 0.9, 0.2], cover: [0.; 4], ends: 0., gain: 1. } }
    fn lantern(x: f32, y: f32) -> Glow { Glow { at: [x, y, 4., 15.], color: [6.5, 4.29, 2.21, -0.1], cover: [0.; 4], ends: 0., gain: 1. } }

    /// A clearing without a roof anywhere, and a fire in the middle of it.
    fn glade() -> (Floor, Glow) { let f = World::lab_glade(3, Default::default()).floor; let g = flame(f.w as f32 / 2. + 0.5, f.h as f32 / 2. + 0.5, 0.9, 7.5); (f, g) }

    #[test]
    fn by_day_a_fire_in_the_open_is_seen_less_far_than_under_the_gate_and_by_night_all_of_it_is() {
        let f = World::above(5, Delver::ALL[0]).floor;
        let (out, open) = glade();
        let at = |f: &Floor, g: &Glow, hour: f32| seen(f, Some(&sky::day(hour, 0.1, 0.5)), 0., &[*g], 0);
        let (noon, shade, night) = (at(&out, &open, 12.), at(&f, &flame(54.3, 41.5, 4.5, 6.), 12.), at(&out, &open, 0.));
        assert!(noon < 0.8 && shade > noon + 0.1, "noon {noon}, in the gate {shade}");
        assert_eq!(night, ALL, "by night nothing is taken away");
        // As the sun goes down it comes in little by little: in a minute of the clock, which is a second, by a fifth of what the easing could do.
        let all: Vec<f32> = (0..=720).map(|m| at(&out, &open, 12. + m as f32 / 60.)).collect();
        for (m, w) in all.windows(2).enumerate() { assert!((w[1] - w[0]).abs() < OUT / 5., "a jump of {} at {:.2}", w[1] - w[0], 12. + m as f32 / 60.); }
    }

    #[test]
    fn a_flame_that_wavers_ends_where_it_does_and_one_that_burns_down_is_looked_at_at_once() {
        let (f, fire) = glade();
        let noon = sky::day(12., 0.1, 0.5);
        let by = |gain: f32| Glow { color: [5.5 * gain, 2.6 * gain, 0.9 * gain, 0.2], gain, ..fire };
        let end = |g: Glow| seen(&f, Some(&noon), 0., &[g], 0);
        for gain in [0.6, 0.8, 1.3] { assert!((end(by(gain)) - end(fire)).abs() < 1e-3, "at {gain} times: {} and {}", end(by(gain)), end(fire)); }
        let (mut b, cam) = (Beside::default(), Camera::default());
        b.trim(&f, Some(&noon), 0., &cam, &mut vec![fire], 1. / 60.);
        b.trim(&f, Some(&noon), 0., &cam, &mut vec![Glow { gain: 1., ..by(0.5) }], 1. / 60.);
        assert_eq!(b.known[0].to, end(Glow { gain: 1., ..by(0.5) }), "half as strong, and in the next frame");
    }

    #[test]
    fn where_the_lantern_ends_goes_with_the_feet_and_leaps_only_where_a_corner_opens() {
        let f = World::above(5, Delver::ALL[0]).floor;
        for hour in [12., 16., 17.7] {
            let day = sky::day(hour, 0.1, 0.5);
            // Out through the gate, down the middle.
            let ends: Vec<f32> = (0..140).map(|k| seen(&f, Some(&day), 0., &[lantern(56., 40. + k as f32 * 0.1)], 0)).collect();
            let leaps: Vec<(f32, f32, f32)> = ends.windows(2).enumerate().filter(|(_, w)| (w[1] - w[0]).abs() > w[0] / 5.).map(|(k, w)| (40. + k as f32 * 0.1, w[0], w[1])).collect();
            println!("{hour}: {:?}, leaps {leaps:?}", ends.iter().map(|e| (e * 100.) as i32).collect::<Vec<_>>());
            assert!(leaps.len() <= 2, "{hour}: {leaps:?}");
        }
    }

    #[test]
    fn below_ground_nothing_is_taken_away_and_by_day_a_light_gives_way_to_a_stronger_one_only() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let torch = flame(9.5, 4.5, 1.5, 6.);
        assert_eq!(seen(&w.floor, None, 0., &[torch, lantern(9.5, 5.5)], 0), ALL);
        let (f, fire) = glade();
        let own = |all: &[Glow]| seen(&f, Some(&sky::day(12., 0.1, 0.5)), 0., all, 0);
        assert_eq!(own(&[fire, fire]), own(&[fire]), "of two alike neither gives way");
        assert!(own(&[fire, lantern(fire.at[0] + 1., fire.at[1])]) < own(&[fire]));
    }

    #[test]
    fn a_light_in_sight_goes_and_comes_softly_and_one_that_comes_into_sight_is_as_it_is() {
        let (f, fire) = glade();
        let (mut b, cam) = (Beside::default(), Camera::default());
        let mut at = |hour: f32| { b.trim(&f, Some(&sky::day(hour, 0.1, 0.5)), 0., &cam, &mut vec![fire], 1. / 60.); b.known[0].now };
        let first = at(12.);
        assert!(first < 1., "{first}");
        assert_eq!(at(12.), first, "nothing draws in");
        assert!((0..20).all(|_| at(0.) == first), "while nothing moves it is looked at once a second, not in every frame");
        let mut last = first;
        for _ in 0..180 { let now = at(0.); assert!(now >= last && now - last <= OUT / 60. + 1e-4, "{last} {now}"); last = now; }
        assert_eq!(last, ALL);
        for _ in 0..300 { let now = at(12.); assert!(now <= last && last - now <= IN / 60. + 1e-4, "{last} {now}"); last = now; }
        assert!((last - first).abs() < 1e-3, "{last} {first}");
    }
}
