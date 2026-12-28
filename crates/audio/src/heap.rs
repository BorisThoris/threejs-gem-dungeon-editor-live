//! Many pieces coming down at once. Each says how it landed, and two dozen in half a second would be a wall of noise and take
//! every voice there is. An ear tells a few of them apart, the hardest; the rest it hears as one rattle behind those.

use crate::touch::{State, Touch};
use crate::voice::Place;
use gem_core::{Event, World};
use gem_matter::{breaks::Breaks, ring::Timbre};

/// Seconds between two that are told apart, and how much softer than what has just been heard the softest of them may be.
pub const APART: f32 = 0.055;
/// The same between two things that come apart: each of those is many sounds by itself.
pub const BREAKS: f32 = 0.11;
const UNDER: f32 = 0.2;
/// Seconds in which that is down to a third again.
const FADES: f32 = 0.3;
/// The same between two scrapes, and how fast a piece slides that is heard to.
const SCRAPES: f32 = 0.24;
const SLIDES: f32 = 0.35;

#[derive(Default)]
pub struct Heap { wait: Vec<(Touch, Event, Place, f32)>, busy: f32, heard: f32, scraped: f32 }
impl Heap {
    pub fn add(&mut self, t: Touch, e: Event, at: Place) {
        let loud = at.gain * loud(t);
        self.wait.push((t, e, at, loud));
    }
    /// A frame on: who of those that waited is to be heard now.
    pub fn next(&mut self, dt: f32, apart: f32, mut play: impl FnMut(Touch, Event, Place)) {
        self.busy = (self.busy - dt).max(0.);
        self.heard *= (-dt / FADES).exp();
        // The first after a while waits for nobody.
        if self.wait.is_empty() || self.busy > 0. { return; }
        self.busy = apart;
        self.wait.sort_by(|a, b| b.3.total_cmp(&a.3));
        let first = self.wait[0];
        // One of another sort is heard beside it: an iron bar among stones.
        let other = self.wait.iter().find(|w| timbre(w.0) != timbre(first.0) && w.3 > first.3 * 0.35).copied();
        let rest = self.wait.iter().skip(1).map(|w| w.3 * w.3).sum::<f32>().sqrt();
        self.wait.clear();
        if first.3 < self.heard * UNDER { return; }
        self.heard = self.heard.max(first.3);
        play(Touch { mail: (rest / first.3.max(1e-6)).min(1.), ..first.0 }, first.1, first.2);
        if let Some(o) = other { play(o.0, o.1, o.2); }
    }
    /// What grates along the floor, whoever pushed it: the loudest of them. The ears say where each of them is.
    pub fn slides(&mut self, w: &World, dt: f32, hear: impl Fn(f32, f32) -> Place) -> Option<(Touch, Place)> {
        self.scraped += dt;
        if self.scraped < SCRAPES { return None; }
        let of = w.lost.iter().filter(|l| !l.rests && l.v.2.abs() < 0.4).filter_map(|l| {
            let s = l.shard.as_ref()?;
            let v = l.v.0.hypot(l.v.1);
            if v < SLIDES || l.at.2 > 0.6 || s.of.breaks() == Breaks::Gives { return None; }
            let t = Touch { on: w.underfoot(l.at.0, l.at.1).stuff, by: s.of, state: State::Dragged, size: weighs(s.mass), force: (v / 3.).min(1.), mail: 0. };
            let at = hear(l.at.0, l.at.1);
            Some((t, at, at.gain * loud(t)))
        }).max_by(|a, b| a.2.total_cmp(&b.2)).filter(|s| s.2 > self.heard * UNDER)?;
        self.scraped = 0.;
        Some((of.0, of.1))
    }
}
fn timbre(t: Touch) -> Timbre { t.on.ring().timbre }
fn loud(t: Touch) -> f32 { crate::touch::hard(t) * (0.2 + 0.8 * t.size) }
/// How big something of that weight is for the ear, in grains of stone: a splinter next to nothing, a whole pillar all there is.
pub fn weighs(mass: f32) -> f32 { ((mass.max(1.) / 10.).ln() / 6.4).clamp(0.03, 1.) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::HERE;
    use gem_matter::Stuff;

    #[test]
    fn of_many_at_once_a_few_are_told_apart() {
        let of = |on, size| Touch { on, size, force: 0.8, ..Touch::default() };
        let mut h = Heap::default();
        let (mut said, mut first) = (vec![], None);
        for i in 0..60 {
            if i < 30 { for k in 0..4 { h.add(of(Stuff::Stone, 0.2 + 0.1 * k as f32), Event::default(), HERE); } }
            if i == 12 { h.add(of(Stuff::Iron, 0.4), Event::default(), HERE); }
            h.next(1. / 60., APART, |t, _, _| { first.get_or_insert(i); said.push(t); });
        }
        let stones: Vec<_> = said.iter().filter(|t| t.on == Stuff::Stone).collect();
        assert!((6..=10).contains(&stones.len()), "{} of 120", stones.len());
        assert!(stones.iter().skip(1).all(|t| t.size == 0.5 && t.mail > 0.5), "the hardest, with the rest behind it");
        assert_eq!(said.iter().filter(|t| t.on == Stuff::Iron).count(), 1, "and the one that is not like them");
        assert!(first == Some(0), "nor does the first of them wait");
        // A tap under a crash is not worth a voice; by itself it is.
        let mut h = Heap::default();
        let mut n = 0;
        h.add(of(Stuff::Stone, 1.), Event::default(), HERE);
        for i in 0..90 { if i == 6 || i == 80 { h.add(Touch { force: 0.05, ..of(Stuff::Stone, 0.05) }, Event::default(), HERE); } h.next(1. / 60., APART, |_, _, _| n += 1); }
        assert_eq!(n, 2);
    }

    #[test]
    fn what_weighs_more_is_bigger() {
        let all = [12., 150., 1500., 6000.].map(weighs);
        assert!(all.windows(2).all(|w| w[1] > w[0] + 0.15) && all[3] <= 1., "{all:?}");
    }
}
