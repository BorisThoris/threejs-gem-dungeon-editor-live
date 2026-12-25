//! What becomes of the joint between two pieces that somebody laid: water washes its bed out, ice opens it, roots widen it,
//! what grows closes it, and what lives draws it together. How damp a piece is and what that does to its stuff is in `damp`; how
//! much a stuff bears is in `breaks`. Nothing here knows which wall it is in, or how old that is: the years before anybody came
//! are the same calls with more seconds in them.

use crate::same::Alike;
use crate::Stuff;
use crate::bank::{Meet, meet};
use crate::damp::Damp;

/// Over this much of the way to full, water runs in a bed and does not only stand there.
pub const RUNS: f32 = 0.5;
/// How far the worst of all frosts opens a joint, and how much of one a piece that swells takes up.
pub const SPLITS: f32 = 0.22;
pub const PRESSES: f32 = 1.5;
/// How damp it has to be for anything to grow in it, how wide a gap that can fill, and how much of a joint it fills in a second.
/// Without food it goes as fast as it came.
pub const SPROUTS: f32 = 0.12;
pub const SPANS: f32 = 0.45;
pub const FILLS: f32 = 1. / 240.;
/// How much of a joint what lives draws together in a second, if it has plenty.
pub const DRAWS: f32 = 1. / 300.;
/// The seconds of wet that a year is worth, and those in which something grows.
pub const WET_YEAR: f32 = 20.;
pub const GREEN_YEAR: f32 = 60.;

/// A piece as its joint knows it: of what, and how damp.
pub type Side = (Stuff, Damp);

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Joint {
    /// What the two lie in. None: one was laid on the other, dry.
    pub bed: Option<Stuff>,
    /// The share of it with nothing in it, 0 to 1.
    pub open: f32,
    /// What grows there, and how much of the joint it fills: never more than is open.
    pub grown: Option<(Stuff, f32)>,
}

/// How damp it is in the joint: as the damper of the two.
fn damper(a: Side, b: Side) -> Side { if a.1.over(a.0) >= b.1.over(b.0) { a } else { b } }

impl Joint {
    pub fn laid(bed: Option<Stuff>) -> Joint { Joint { bed, ..Default::default() } }
    /// The share of it that carries: what grows there carries nothing.
    pub fn bears(&self) -> f32 { 1. - self.open }
    /// The share that lets air, water, a draught and a sound through, with its two pieces as damp as they are. Planks close as they swell, and
    /// gape when they are dry.
    pub fn lets(&self, a: Side, b: Side) -> f32 {
        let swells = (a.1.thick(a.0) - 1. + b.1.thick(b.0) - 1.) * PRESSES;
        (self.open - self.grown.map_or(0., |g| g.1) - swells).clamp(0., 1.)
    }
    fn opens(&mut self, by: f32) -> f32 { let was = self.open; self.open = (self.open + by.larger(0.)).smaller(1.); self.open - was }
    fn closes(&mut self, by: f32) -> f32 {
        let was = self.open;
        self.open = (self.open - by.larger(0.)).larger(0.);
        if let Some(g) = &mut self.grown { g.1 = g.1.smaller(self.open); }
        was - self.open
    }

    /// `secs` with its pieces as damp as that. Says how much of the bed went, as a share of the joint, and of what: it lies somewhere now.
    pub fn washes(&mut self, a: Side, b: Side, secs: f32) -> Option<(Stuff, f32)> {
        let bed = self.bed?;
        let (s, d) = damper(a, b);
        // Only what runs like water does that, and only while it runs.
        if d.frozen() || d.of != Stuff::Water { return None; }
        let runs = ((d.over(s) - RUNS) / (1. - RUNS)).larger(0.);
        // What has roots in it is held.
        let held = self.grown.map_or(0., |g| (g.1 / SPANS).smaller(1.));
        let went = self.opens(bed.soaks().washes * runs * (1. - held) * secs);
        (went > 0.).then_some((bed, went))
    }
    /// It has frozen, once. What was full bursts it; and so does what stood in the gap itself, whatever is about that. Says by how much.
    pub fn freezes(&mut self, a: Side, b: Side) -> f32 {
        let (s, d) = damper(a, b);
        let ice = if d.of.row().warmth.freezes.is_some() { d.over(s) * self.open.smaller(SPANS) } else { 0. };
        self.opens(a.1.bursts(a.0).larger(b.1.bursts(b.0)).larger(ice) * SPLITS)
    }
    /// Something in it has grown thicker by so much of the joint: a root. It goes only where there is a gap, or a bed that gives way.
    pub fn wedged(&mut self, by: f32) -> f32 { if self.open > 0. || self.bed.is_some_and(|b| b.soaks().washes > 0.) { self.opens(by) } else { 0. } }
    /// Whether `s` finds in it what it lives on: in the water there, or in the pieces themselves.
    pub fn feeds(&self, s: Stuff, a: Side, b: Side) -> bool {
        let (p, d) = damper(a, b);
        let drinks = s.soaks().feeds.is_some_and(|f| f == d.of || f == d.with && d.share > 0.5);
        let eats = [a.0, b.0].into_iter().chain(self.bed).any(|o| meet(s, o) == Some((Meet::Feed, true)));
        d.over(p) > SPROUTS && !d.frozen() && d.bad(s) <= 0.05 && (drinks || eats)
    }
    /// `secs` for what grows there, or for `seed` if nothing does yet and that is about. Says whether anything changed.
    pub fn grows(&mut self, seed: Option<Stuff>, a: Side, b: Side, secs: f32) -> bool {
        let Some((s, had)) = self.grown.or(seed.filter(|s| s.soaks().lives).map(|s| (s, 0.))) else { return false };
        let to = if self.feeds(s, a, b) { (had + FILLS * secs).smaller(self.open.smaller(SPANS)).larger(had.smaller(self.open)) } else { (had - FILLS * secs).larger(0.) };
        let was = self.grown;
        self.grown = (to > 0.).then_some((s, to));
        was != self.grown
    }
    /// `secs` of a piece beside it that lives, and draws together what has come apart if it has enough of what feeds it. Says by how much.
    pub fn draws(&mut self, a: Side, b: Side, secs: f32) -> f32 {
        let n = [a, b].into_iter().filter(|p| p.1.heals(p.0)).count();
        if n == 0 { 0. } else { self.closes(DRAWS * n as f32 * secs) }
    }
    /// One year: it is wet, it freezes if it does there, it thaws, and things grow. `went` is told what the water took.
    pub fn year(&mut self, a: Side, b: Side, frost: bool, seed: Option<Stuff>, mut went: impl FnMut(Stuff, f32)) {
        if let Some((s, much)) = self.washes(a, b, WET_YEAR) { went(s, much); }
        if frost {
            let cold = |p: Side| (p.0, Damp { cold: 1., ..p.1 });
            self.freezes(cold(a), cold(b));
        }
        self.grows(seed, a, b, GREEN_YEAR);
        self.draws(a, b, GREEN_YEAR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damp::Damp;
    use Stuff::*;
    fn full(s: Stuff) -> Side { (s, Damp { wet: 1., ..Damp::rest(s) }) }
    fn rest(s: Stuff) -> Side { (s, Damp::rest(s)) }
    fn cold(p: Side) -> Side { (p.0, Damp { cold: 1., ..p.1 }) }
    fn gap(open: f32) -> Joint { Joint { open, ..Joint::laid(None) } }

    /// What nobody wets, freezes or feeds is after a thousand years as it was laid, whatever it is of.
    #[test]
    fn nothing_becomes_of_a_joint_at_rest() {
        for s in Stuff::ALL.into_iter().filter(|s| s.row().flow.is_none() && !s.soaks().lives) { for bed in [None, Some(Clay), Some(Lime)] {
            let mut j = Joint::laid(bed);
            for _ in 0..1000 { j.year(rest(s), rest(s), true, Some(Creeper), |s, n| panic!("{s:?} {n}")); }
            assert_eq!(j, Joint::laid(bed), "{s:?}");
            assert_eq!((j.bears(), j.lets(rest(s), rest(s))), (1., 0.));
        } }
    }
    #[test]
    fn water_takes_clay_long_before_lime_and_no_more_goes_than_was_there() {
        let years = |bed: Stuff, p: Side| { let (mut j, mut all, mut n) = (Joint::laid(Some(bed)), 0., 0); while j.open < 1. && n < 5000 { j.year(p, p, false, None, |s, much| { assert_eq!(s, bed); all += much; }); n += 1; } assert!((all - j.open).abs() < 1e-3, "{all} {}", j.open); n };
        let (clay, lime) = (years(Clay, full(Stone)), years(Lime, full(Stone)));
        println!("clay {clay} years, lime {lime}");
        assert!((20..100).contains(&clay) && (500..2000).contains(&lime));
        // Damp alone carries nothing off, and nor does ice.
        let damp = (Stone, Damp { wet: 0.4, ..Damp::rest(Stone) });
        assert_eq!((years(Clay, damp), years(Clay, cold(full(Stone)))), (5000, 5000));
    }
    #[test]
    fn it_climbs_as_high_as_the_stuff_lets_it_and_never_out_of_ice() {
        let pool = Damp::of(Water);
        for s in [Stone, Wood, Clay, Lime] {
            let at = |h: f32| pool.climbed(Water, s, h).over(s);
            assert!(at(0.) > 0.95 && at(0.1) < at(0.) && at(s.soaks().climbs * 0.5) > 0.3 && at(s.soaks().climbs) == 0., "{s:?}");
            assert_eq!(Damp { cold: 1., ..pool }.climbed(Water, s, 0.), Damp::rest(s));
        }
        assert_eq!(pool.climbed(Water, Iron, 0.), Damp::rest(Iron));
    }
    #[test]
    fn a_wet_wall_that_freezes_splits_and_a_dry_one_does_not() {
        let frosts = |p: Side| { let (mut j, mut n) = (Joint::laid(Some(Lime)), 0); while j.open < 0.6 && n < 100 { j.freezes(cold(p), cold(p)); n += 1; } n };
        println!("wet {} frosts", frosts(full(Stone)));
        assert!((2..6).contains(&frosts(full(Stone))) && frosts(rest(Stone)) == 100);
        // Oil does not freeze.
        assert_eq!(frosts((Stone, Damp::of(Oil))), 100);
    }
    #[test]
    fn moss_shuts_a_small_gap_and_holds_what_is_left_of_the_bed() {
        let (wet, mut j) = (full(Stone), gap(0.3));
        for _ in 0..200 { j.grows(Some(Creeper), wet, wet, 1.); }
        assert_eq!((j.lets(wet, wet), j.bears()), (0., 0.7));
        // Not a wide one, and not where it is dry or poisoned. There what stood dies back.
        let mut wide = gap(0.9);
        for _ in 0..2000 { wide.grows(Some(Creeper), wet, wet, 1.); }
        assert!((wide.lets(wet, wet) - (0.9 - SPANS)).abs() < 1e-4);
        let bad = (Stone, Damp { share: 0.8, with: Bile, ..wet.1 });
        for p in [rest(Stone), bad, cold(wet)] { let mut k = j; for _ in 0..300 { k.grows(None, p, p, 1.); } assert!(k.grown.is_none() && k.open == j.open, "{p:?}"); }
        let went = |grown| { let mut k = Joint { bed: Some(Clay), open: SPANS, grown }; k.washes(wet, wet, 60.); k.open - SPANS };
        assert!(went(None) > 0.05 && went(Some((Creeper, SPANS))) == 0.);
    }
    #[test]
    fn what_lives_closes_itself_if_it_is_watered() {
        let (mut fed, mut dry, mut dead) = (gap(0.5), gap(0.5), gap(0.5));
        let bad = (Creeper, Damp { share: 0.8, with: Bile, ..full(Creeper).1 });
        for _ in 0..200 { fed.draws(full(Creeper), full(Creeper), 1.); dry.draws(rest(Creeper), rest(Creeper), 1.); dead.draws(bad, bad, 1.); }
        assert_eq!((fed.open, dry.open, dead.open), (0., 0.5, 0.5));
        assert_eq!(gap(0.5).draws(full(Stone), full(Stone), 999.), 0.);
    }
    #[test]
    fn planks_close_when_they_are_wet_and_gape_when_they_are_dry() {
        let (j, parched) = (gap(0.1), (Wood, Damp { wet: 0., ..Damp::rest(Wood) }));
        let at = |p: Side| j.lets(p, p);
        assert!(at(full(Wood)) == 0. && at(rest(Wood)) == 0.1 && at(parched) > 0.2, "{} {} {}", at(full(Wood)), at(rest(Wood)), at(parched));
        assert_eq!(j.bears(), 0.9);
    }
    #[test]
    fn a_root_needs_a_way_in() {
        assert_eq!(Joint::laid(None).wedged(0.2), 0.);
        assert!(Joint::laid(Some(Clay)).wedged(0.2) > 0.19 && gap(0.1).wedged(0.2) > 0.19);
    }
}
