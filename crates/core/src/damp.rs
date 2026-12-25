//! What a stuff does with the water in it. It asks for the stuff and how it is, and never for the thing that is made of it.
//! A stand-in: the common law of all stuffs takes its place, behind the same questions.

use gem_matter::same::Alike;
use crate::tuning::damp::*;
use gem_matter::Stuff;

/// How a piece of matter is, each from 0 to 1: how full of water, how bad that water is, how frozen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Damp { pub wet: f32, pub bad: f32, pub cold: f32 }

/// Whether water runs through it by itself, so that it can heal and be poisoned.
pub fn lives(s: Stuff) -> bool { matches!(s, Stuff::Bark | Stuff::Creeper) }
/// Whether it takes water in at all.
pub fn soaks(s: Stuff) -> bool { lives(s) || s == Stuff::Wood }

impl Damp {
    pub fn dry(self, s: Stuff) -> bool { soaks(s) && self.wet < DRY }
    pub fn frozen(self) -> bool { self.cold > FROZEN }
    /// The water in it has killed it.
    pub fn killed(self, s: Stuff) -> bool { lives(s) && self.bad > KILLS }
    /// How much more of it a blow breaks than when it is fresh.
    pub fn brittle(self, s: Stuff) -> f32 { if !soaks(s) { 1. } else if self.frozen() { FROZEN_BITE } else if self.dry(s) { DRY_BITE } else { 1. } }
    /// How thick it is, of what it is when fresh.
    pub fn thick(self, s: Stuff) -> f32 { if !soaks(s) { 1. } else if self.wet < DAMP { 1. - SHRINKS * (1. - self.wet / DAMP) } else { 1. + SWELLS * (self.wet - DAMP) / (FULL - DAMP) } }
    /// Whether it is dry enough to take fire.
    pub fn takes_fire(self, s: Stuff) -> bool { !soaks(s) || self.wet < BURNS }
    /// Whether it has water to spare for growing again.
    pub fn heals(self, s: Stuff) -> bool { lives(s) && self.wet > 0.9 && self.bad <= 0.05 }
    /// Whether it still holds on to what it has grown to. `own` (0 to 1) sets one piece apart from the next.
    pub fn holds(self, s: Stuff, own: f32) -> bool { !lives(s) || self.wet >= LETS_GO * (0.4 + 0.6 * own) }
    /// What runs out of a cut, and how much of the water in it that is.
    pub fn bleeds(self, s: Stuff) -> Option<(Stuff, f32)> { (lives(s) && !self.dry(s) && !self.frozen()).then(|| (if self.killed(s) { Stuff::Bile } else { Stuff::Sap }, BLEEDS * self.wet)) }
    /// `secs` of fire on it, from 0 to 1: the water goes first. True while there is enough of that to hiss.
    pub fn heated(&mut self, heat: f32, secs: f32) -> bool { let hiss = self.wet > BURNS; self.wet = (self.wet - STEAMS * heat * secs).larger(0.); self.cold = 0.; hiss }
    pub fn chilled(&mut self, secs: f32) { self.cold = (self.cold + CHILLS * secs).smaller(1.); }
    /// `secs` beside something wetter that it touches: water comes over, and what is in that. Nothing comes from what is drier.
    pub fn draws(self, s: Stuff, from: Damp, secs: f32) -> Damp {
        let mut d = self;
        if !soaks(s) || self.frozen() || from.frozen() || from.wet <= self.wet { return d; }
        if !self.killed(s) { d.wet += (from.wet - self.wet) * (RISES * secs).smaller(1.); }
        d.bad += (from.bad - self.bad).larger(0.) * (RISES * 0.6 * secs).smaller(1.);
        d
    }
    /// `secs` beside what it draws from (none: it is cut off from that).
    pub fn passes(self, s: Stuff, from: Option<Damp>, secs: f32) -> Damp {
        let mut d = self;
        if !soaks(s) { return d; }
        // Poisoned right through it draws nothing more. Frozen, nothing runs.
        let drinks = from.filter(|_| !self.killed(s));
        let to = drinks.map_or(0., |f| f.wet);
        if !self.frozen() {
            d.wet = if to > self.wet { self.wet + (to - self.wet) * (RISES * secs).smaller(1.) }
                else if drinks.is_some() { self.wet + (to - self.wet) * (RISES * 0.5 * secs).smaller(1.) }
                // What dries does so at an even pace, or it would never be done.
                else { (self.wet - DRIES * (1.6 - self.wet) * secs).larger(0.) };
        }
        // Poison seeps on through what it has killed, as long as there is water to carry it. If it did not, the first bit to die
        // would keep the rest alive.
        match from.filter(|f| f.wet > 0.) {
            Some(f) if f.bad > self.bad => if !self.frozen() { d.bad += (f.bad - self.bad) * (RISES * 0.6 * secs).smaller(1.); },
            Some(f) if f.bad >= 0.05 => {}
            _ => if !self.killed(s) { d.bad = (self.bad - MENDS * secs).larger(0.); },
        }
        d.cold = (self.cold - THAWS * secs).larger(0.);
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FRESH: Damp = Damp { wet: DAMP, bad: 0., cold: 0. };
    #[test]
    fn cut_off_it_dries_and_fed_it_swells() {
        let (mut cut, mut fed) = (FRESH, FRESH);
        for _ in 0..600 { cut = cut.passes(Stuff::Bark, None, 0.2); fed = fed.passes(Stuff::Bark, Some(Damp { wet: FULL, ..FRESH }), 0.2); }
        assert!(cut.wet == 0. && cut.brittle(Stuff::Bark) > 1. && cut.takes_fire(Stuff::Bark) && !cut.holds(Stuff::Bark, 0.));
        assert!(fed.thick(Stuff::Bark) > 1.2 && fed.heals(Stuff::Bark) && !fed.takes_fire(Stuff::Bark));
    }
    #[test]
    fn poison_goes_on_through_what_it_has_killed() {
        let mut row = [FRESH; 4];
        for _ in 0..200 { for k in 0..4 { let from = if k == 0 { Damp { wet: FULL, bad: 1., cold: 0. } } else { row[k - 1] }; row[k] = row[k].passes(Stuff::Bark, Some(from), 0.2); } }
        assert!(row.iter().all(|d| d.killed(Stuff::Bark) && d.wet < DAMP), "{row:?}");
    }
    #[test]
    fn at_rest_nothing_changes() { assert_eq!(FRESH.passes(Stuff::Bark, Some(FRESH), 0.2), FRESH); }
    #[test]
    fn what_soaks_nothing_up_is_left_alone() { let d = Damp { wet: 0., bad: 0., cold: 1. }; assert!(d.passes(Stuff::Iron, None, 1.) == d && d.brittle(Stuff::Iron) == 1.); }
}
