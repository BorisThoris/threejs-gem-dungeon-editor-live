//! No two nights are quite alike. Most are quiet; now and then one has falling stars, a red moon or lights in the north, and when
//! something has been achieved below, lanterns go up over the village. Nobody is told, and none of them does any harm.

use crate::sky::Sky;
use crate::data::Deed;
use crate::tuning::nights::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Night { #[default] Quiet, Falling, Red, Lights, Lanterns }
crate::pack::pack_enum!(Night { Quiet, Falling, Red, Lights, Lanterns });

/// Lanterns are waiting for a night that somebody is out in.
pub(crate) const WAITING: u32 = u32::MAX;
// In the saved lantern-night number, a call from the village bell also asks Bram to walk.
const CALLED: u32 = 1 << 31;

/// What the dice say of a night. The first is quiet, for the stars alone are enough to look at.
fn thrown(seed: u32, n: u32) -> Night {
    if n < 2 { return Night::Quiet; }
    match crate::sky::dice(seed, 9, n) { d if d < FALLING => Night::Falling, d if d < FALLING + RED => Night::Red, d if d < FALLING + RED + LIGHTS => Night::Lights, _ => Night::Quiet }
}

impl Night { pub const ALL: [Night; 5] = [Night::Quiet, Night::Falling, Night::Red, Night::Lights, Night::Lanterns]; }

impl Sky {
    /// What kind of night this one is, or the one that is coming.
    pub fn night_is(&self) -> Night {
        if let Some(k) = self.night_fixed { return k; }
        let n = self.night_no();
        if self.lanterns != WAITING && (self.lanterns == n.saturating_add(1) || self.called_procession()) { return Night::Lanterns; }
        // Never two running, or it would be nothing out of the way.
        if thrown(self.seed, n.saturating_sub(1)) != Night::Quiet { return Night::Quiet; }
        thrown(self.seed, n)
    }
    pub(crate) fn call_lanterns(&mut self, procession: bool) {
        let night = self.night_no().saturating_add(1);
        self.lanterns = if procession && night < CALLED - 1 { night | CALLED } else { night };
    }
    pub(crate) fn called_procession(&self) -> bool {
        let night = self.night_no().saturating_add(1);
        night < CALLED - 1 && self.lanterns == (night | CALLED)
    }
    /// How dark it is for such things, 0 to 1.
    pub fn deep(&self) -> f32 { crate::sky::over(0.1, 0.35, -self.up()) }
    /// How much of a rainbow there is: the sun is out and not high, and the ground is still wet from what has just gone by.
    pub fn bow(&self) -> f32 {
        let up = self.up();
        crate::sky::over(0.05, 0.2, up) * (1. - crate::sky::over(0.5, 0.64, up)) * crate::sky::over(0.3, 0.6, self.soaked) * (1. - crate::sky::over(0.05, 0.3, self.rain + self.snow)) * (1. - crate::sky::over(0.55, 0.85, self.cloud))
    }
    /// Something was done that they will hear of up there.
    pub(crate) fn heard(&mut self, d: Deed) { if matches!(d, Deed::Crowned | Deed::Routed | Deed::Reclaimed | Deed::EveryDraught) { self.lanterns = WAITING; } }
    /// Somebody is out in the night: if lanterns were waiting for that, this is it.
    pub(crate) fn seen(&mut self) { if self.lanterns == WAITING && self.night() { self.lanterns = self.night_no() + 1; } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(seed: u32, n: u32, hour: f32) -> Sky { let mut s = Sky::new(seed); while s.night_no() < n || (s.hour - hour).abs() > 0.1 { s.clock += 1.; s.read(); } s }
    #[test]
    fn most_nights_are_quiet_and_every_kind_comes() {
        if !gem_asked::all("a share of 400 nights") { return; }
        let (mut quiet, mut met) = (0, vec![]);
        for seed in 0..8 {
            let mut last = Night::Quiet;
            for n in 0..50 {
                let mut s = Sky::new(seed);
                // Midnight.
                s.clock = (n as f64 + 0.7) * crate::tuning::sky::DAY;
                s.read();
                assert!(s.night() && s.night_no() == n + 1, "{n}: {} {}", s.hour, s.night_no());
                let k = s.night_is();
                assert!(k == Night::Quiet || last == Night::Quiet, "{seed}: two running at {n}");
                if n == 0 { assert_eq!(k, Night::Quiet); }
                if k == Night::Quiet { quiet += 1; } else if !met.contains(&k) { met.push(k); }
                last = k;
            }
        }
        assert!(quiet > 230 && quiet < 340, "{quiet} of 400 are quiet");
        assert_eq!(met.len(), 3, "{met:?}");
    }
    /// They wait till somebody is there to see them, burn for that night, and are gone with it. A save keeps them.
    #[test]
    fn lanterns_wait_for_somebody_to_see_them() {
        let mut s = at(3, 1, 14.);
        s.heard(Deed::Escape);
        assert_eq!(s.lanterns, 0);
        s.heard(Deed::Routed);
        s.seen();
        assert!(s.lanterns == WAITING && s.night_is() != Night::Lanterns, "not by day");
        let mut s = Sky::from_text(s.to_text().strip_prefix("sky="), 1);
        while !s.night() { s.clock += 1.; s.read(); }
        s.seen();
        assert_eq!(s.night_is(), Night::Lanterns);
        assert_eq!(Sky::from_text(s.to_text().strip_prefix("sky="), 1).night_is(), Night::Lanterns);
        s.clock += crate::tuning::sky::DAY; s.read(); s.seen();
        assert_ne!(s.night_is(), Night::Lanterns);
    }
    #[test]
    fn a_rainbow_needs_wet_ground_a_low_sun_and_no_rain() {
        let mut s = Sky::new(3);
        (s.hour, s.soaked, s.rain, s.snow, s.cloud) = (16.5, 0.9, 0., 0., 0.3);
        assert!(s.bow() > 0.5);
        for f in [(|s: &mut Sky| s.hour = 12.) as fn(&mut Sky), |s| s.hour = 23., |s| s.soaked = 0.1, |s| s.rain = 0.6, |s| s.cloud = 1.] { let mut t = s.clone(); f(&mut t); assert_eq!(t.bow(), 0.); }
    }
}
