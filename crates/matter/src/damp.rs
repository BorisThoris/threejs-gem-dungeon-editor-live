//! What water does to a stuff, and cold, and whatever else can soak into it. One row each and one set of questions: a stuff
//! and how damp it is go in, an answer comes out. Nothing here knows what the thing is that is made of it.
//!
//! Every stuff has a damp it is at when nothing has been done to it. There every answer that is a factor is 1, so what
//! nobody has wetted, dried or frozen is as the other rows say it is.

use crate::same::Alike;
use crate::bank::{Meet, carries, meet};
use crate::{Stuff, looks};

/// What a stuff does with what it is given to drink. Shares are of all it can hold, and go by the second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soaks {
    /// How full it is when nothing has been done to it.
    pub rest: f32,
    /// What all it can hold weighs, as a share of its own weight. 0: nothing gets in, and it is only wet outside.
    pub holds: f32,
    /// The share of the gap it closes in a second where it is in it, and to what is beside it.
    pub drinks: f32, pub passes: f32,
    /// How much it loses in a second in the air, at an even pace.
    pub dries: f32,
    /// How much more of it a blow breaks when it is dry through, full, and frozen; and frozen when it was full.
    pub dry: f32, pub full: f32, pub frozen: f32, pub split: f32,
    /// How much bigger it is full than at rest; it is as much smaller when dry.
    pub swells: f32,
    /// Above this no fire takes hold of it.
    pub fires: f32,
    /// What it is full of keeps it alive: it heals of plenty, sickens of what is bad in it, and lets go when it is dry.
    pub lives: bool,
    /// What it heals of, if there is plenty of it.
    pub feeds: Option<Stuff>,
    /// How many tiles high water climbs in it by itself.
    pub climbs: f32,
    /// The share of it that water carries off in a second, if it lies between others as their bed and is full.
    pub washes: f32,
}
/// Wet outside, and what a frost does to it.
const fn film(frozen: f32, split: f32) -> Soaks { Soaks { rest: 0., holds: 0., drinks: 6., passes: 0., dries: 0.05, dry: 1., full: 1., frozen, split, swells: 0., fires: 0.3, lives: false, feeds: None, climbs: 0., washes: 0. } }

/// From here on it is frozen.
pub const FROZEN: f32 = 0.5;
/// What cold does in a second, and what a second without it does.
pub const CHILLS: f32 = 0.7;
pub const THAWS: f32 = 0.03;
/// What a second of open fire drives out.
pub const STEAMS: f32 = 0.16;
/// Below this share of its rest it begins to be brittle.
const DRY_AT: f32 = 0.4;
/// How much better what is dry through burns.
const PARCHED: f32 = 0.6;
/// How bad what it drank has to be to kill it, and how much of that it gets rid of in a second.
pub const KILLS: f32 = 0.45;
pub const MENDS: f32 = 0.01;
/// Of what is beside it, less than this is not drawn.
const LEAST: f32 = 0.02;
/// The share of what it holds that a cut lets out.
pub const BLEEDS: f32 = 0.35;

impl Stuff {
    pub const fn soaks(self) -> &'static Soaks {
        match self {
            // Dry it splits, wet it is tough, and frozen it splits all the more.
            Stuff::Wood => const { &Soaks { rest: 0.2, holds: 0.9, drinks: 0.35, passes: 0.12, dries: 0.012, dry: 1.6, full: 0.75, frozen: 1.6, split: 2.6, swells: 0.08, fires: 0.55, lives: false, feeds: None, climbs: 0.5, washes: 0. } },
            Stuff::Bone => const { &Soaks { rest: 0.2, holds: 0.25, drinks: 0.25, passes: 0.05, dries: 0.012, dry: 1.9, full: 1., frozen: 1.5, split: 2.4, swells: 0., fires: 0.7, lives: false, feeds: None, climbs: 0.3, washes: 0. } },
            Stuff::Cloth => const { &Soaks { rest: 0.1, holds: 2.5, drinks: 1.6, passes: 0.6, dries: 0.02, dry: 1.1, full: 0.6, frozen: 2.5, split: 4., swells: 0., fires: 0.35, lives: false, feeds: None, climbs: 0.6, washes: 0. } },
            Stuff::Flesh => const { &Soaks { rest: 0.6, holds: 0.3, drinks: 0.12, passes: 0.05, dries: 0.006, dry: 1.3, full: 1., frozen: 2., split: 2.6, swells: 0.06, fires: 0.95, lives: false, feeds: None, climbs: 0.2, washes: 0. } },
            // It takes little and slowly, and that little is what bursts it. Dry through, it crumbles.
            Stuff::Stone | Stuff::Lightstone => const { &Soaks { rest: 0.05, holds: 0.06, drinks: 0.12, passes: 0.03, dries: 0.008, dry: 1.3, full: 1.1, frozen: 1.2, split: 6., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0.9, washes: 0. } },
            Stuff::Clinker => const { &Soaks { rest: 0., holds: 0.2, drinks: 0.5, passes: 0.1, dries: 0.012, dry: 1., full: 1.1, frozen: 1.3, split: 5., swells: 0., fires: 1., lives: false, feeds: None, climbs: 1.2, washes: 0. } },
            Stuff::Ash => const { &Soaks { rest: 0., holds: 1.5, drinks: 2., passes: 0.5, dries: 0.01, dry: 1., full: 1., frozen: 1., split: 1., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0.5, washes: 1. / 60. } },
            // Water goes through sand and stays in earth.
            Stuff::Sand | Stuff::Quicklime => const { &Soaks { rest: 0.05, holds: 0.3, drinks: 1.5, passes: 0.6, dries: 0.012, dry: 1., full: 1., frozen: 1., split: 1., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0.4, washes: 1. / 300. } },
            Stuff::Gravel => const { &Soaks { rest: 0., holds: 0.1, drinks: 1.5, passes: 0.8, dries: 0.02, dry: 1., full: 1., frozen: 1., split: 1., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0.05, washes: 0. } },
            Stuff::Earth => const { &Soaks { rest: 0.2, holds: 0.4, drinks: 0.8, passes: 0.3, dries: 0.004, dry: 1., full: 1., frozen: 1., split: 1., swells: 0., fires: 1., lives: false, feeds: None, climbs: 1.5, washes: 1. / 900. } },
            // Slow to drink, and nothing gets through it. As it dries it splits, and wet it is the easier dug.
            Stuff::Clay => const { &Soaks { rest: 0.6, holds: 0.4, drinks: 0.05, passes: 0., dries: 0.002, dry: 1.4, full: 1.5, frozen: 1., split: 1.3, swells: 0.1, fires: 1., lives: false, feeds: None, climbs: 1.8, washes: 1. / 900. } },
            // It drinks more than stone does and lets it go again, so it takes a wet frost a little better.
            Stuff::Brick => const { &Soaks { rest: 0.05, holds: 0.25, drinks: 0.8, passes: 0.2, dries: 0.012, dry: 1., full: 1.1, frozen: 1.3, split: 5., swells: 0., fires: 1., lives: false, feeds: None, climbs: 1.2, washes: 0. } },
            // Frost bursts it worst of all, and water takes it with it, a little in a lifetime.
            Stuff::Lime => const { &Soaks { rest: 0.2, holds: 0.35, drinks: 0.5, passes: 0.12, dries: 0.006, dry: 1., full: 1.3, frozen: 1.3, split: 7., swells: 0., fires: 1., lives: false, feeds: None, climbs: 1.2, washes: 1. / 20000. } },
            // Water goes through sandstone, and lies on slate, granite and flint. Slate that is wet bursts along its sheets.
            Stuff::Limestone => const { &Soaks { rest: 0.05, holds: 0.05, drinks: 0.1, passes: 0.02, dries: 0.008, dry: 1., full: 1.1, frozen: 1.2, split: 4., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0.9, washes: 0. } },
            Stuff::Sandstone => const { &Soaks { rest: 0.1, holds: 0.2, drinks: 0.6, passes: 0.3, dries: 0.01, dry: 1., full: 1.2, frozen: 1.2, split: 5., swells: 0., fires: 1., lives: false, feeds: None, climbs: 1.2, washes: 0. } },
            Stuff::Slate => const { &Soaks { rest: 0.02, holds: 0.03, drinks: 0.05, passes: 0., dries: 0.01, dry: 1., full: 1.1, frozen: 1.2, split: 6., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0.3, washes: 0. } },
            Stuff::Granite => const { &Soaks { rest: 0., holds: 0.02, drinks: 0.04, passes: 0., dries: 0.01, dry: 1., full: 1., frozen: 1.2, split: 2., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0.2, washes: 0. } },
            Stuff::Coal => const { &Soaks { rest: 0.05, holds: 0.08, drinks: 0.1, passes: 0.05, dries: 0.01, dry: 1., full: 1., frozen: 1.2, split: 3., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0.5, washes: 0. } },
            Stuff::Flint => const { &Soaks { rest: 0., holds: 0.01, drinks: 0.01, passes: 0., dries: 0.05, dry: 1., full: 1., frozen: 1.2, split: 2., swells: 0., fires: 1., lives: false, feeds: None, climbs: 0., washes: 0. } },
            Stuff::Iron | Stuff::Wilful | Stuff::Lode => const { &film(1.5, 1.8) },
            Stuff::Gold => const { &film(1., 1.) },
            Stuff::Gem | Stuff::Fireglass => const { &film(1.5, 2.) },
            Stuff::Ice => const { &film(1., 1.) },
            Stuff::Ember | Stuff::Ether => const { &film(1., 1.) },
            Stuff::Creeper => const { &Soaks { rest: 0.7, holds: 0.8, drinks: 0.5, passes: 0.5, dries: 0.028, dry: 1.5, full: 0.9, frozen: 4., split: 4.5, swells: 0.25, fires: 0.95, lives: true, feeds: Some(Stuff::Water), climbs: 0.6, washes: 0. } },
            Stuff::Bark => const { &Soaks { rest: 0.7, holds: 0.8, drinks: 0.5, passes: 0.5, dries: 0.028, dry: 1.5, full: 1., frozen: 4., split: 4.5, swells: 0.25, fires: 0.95, lives: true, feeds: Some(Stuff::Water), climbs: 1.0, washes: 0. } },
            Stuff::Leaf | Stuff::Petal => const { &Soaks { rest: 0.7, holds: 0.6, drinks: 0.6, passes: 0.5, dries: 0.03, dry: 2., full: 0.9, frozen: 4., split: 4.5, swells: 0.12, fires: 0.95, lives: true, feeds: Some(Stuff::Water), climbs: 0.3, washes: 0. } },
            // It lives on the dead and not on water.
            Stuff::Fungus => const { &Soaks { rest: 0.6, holds: 1., drinks: 0.8, passes: 0.4, dries: 0.02, dry: 1.8, full: 0.9, frozen: 3., split: 3.5, swells: 0.2, fires: 0.9, lives: true, feeds: Some(Stuff::Blood), climbs: 0.5, washes: 0. } },
            // It lives on light: water only wets it.
            Stuff::Glimmer => const { &film(1., 1.) },
            // What runs is wet already, and foul air is no grain.
            Stuff::Water | Stuff::Quicksilver | Stuff::Blood | Stuff::Oil | Stuff::Tallow | Stuff::Slag | Stuff::Bile | Stuff::Venom | Stuff::Balm | Stuff::Void | Stuff::Damp | Stuff::Sap => const { &film(1., 1.) },
        }
    }
}

/// How a piece of matter is, each from 0 to 1: how full, how much of that is something else and worse, and how frozen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Damp {
    pub wet: f32,
    pub cold: f32,
    /// What it is full of. What goes all through water is `with` it and not here: see `Damp::of`.
    pub of: Stuff,
    pub with: Stuff,
    /// How much of it `with` is.
    pub share: f32,
}

/// Whether two that run keep apart.
fn apart(a: Stuff, b: Stuff) -> bool { a != b && !matches!(meet(a, b), Some((Meet::Foul, _))) }
/// Whether `what` in its water harms a stuff that lives on that: what eats it does, and what gets into it.
pub fn sickens(what: Stuff, s: Stuff) -> bool { matches!(meet(what, s), Some((Meet::Eat | Meet::Sicken, true))) }
/// Whether it is worse than what is only there. Where two are in the water, that is the one to keep count of.
pub fn harms(what: Stuff) -> bool { crate::bank::MEETINGS.iter().any(|m| m.0 == what && matches!(m.2, Meet::Eat | Meet::Sicken)) }
/// Whether anything can be wet with it.
pub fn wets(s: Stuff) -> bool { s.row().flow.is_some() && s.row().warmth.melts.is_none() && !crate::bank::sears(s) && crate::bank::rests(s).is_none() }

impl Damp {
    pub fn rest(s: Stuff) -> Damp { Damp { wet: s.soaks().rest, cold: 0., of: Stuff::Water, with: Stuff::Water, share: 0. } }
    /// Full of `what`: of water with that in it, if it goes through water.
    pub fn of(what: Stuff) -> Damp {
        let fouls = matches!(meet(what, Stuff::Water), Some((Meet::Foul, true)));
        Damp { wet: 1., cold: 0., of: if fouls { Stuff::Water } else { what }, with: what, share: if fouls { 1. } else { 0. } }
    }
    /// How damp a piece gets that stands `high` tiles over something this damp, if it is left alone for long. `from`: what that is of.
    pub fn climbed(self, from: Stuff, s: Stuff, high: f32) -> Damp {
        let r = s.soaks();
        let much = if self.frozen() || r.climbs <= 0. { 0. } else { self.over(from) * (1. - high.larger(0.) / r.climbs).larger(0.) };
        if much < LEAST { return Damp::rest(s); }
        Damp { wet: r.rest + (1. - r.rest) * much, cold: 0., ..self }
    }
    pub fn dry(self, s: Stuff) -> bool { let r = s.soaks(); r.holds > 0. && self.wet < r.rest * DRY_AT }
    pub fn frozen(self) -> bool { self.cold > FROZEN }
    /// How much of the way from rest it is to full, and to dry through.
    pub fn over(self, s: Stuff) -> f32 { let r = s.soaks().rest; ((self.wet - r) / (1. - r)).clamp(0., 1.) }
    pub fn parched(self, s: Stuff) -> f32 { let r = s.soaks(); if r.rest == 0. { 0. } else { (1. - self.wet / (r.rest * DRY_AT)).clamp(0., 1.) } }
    /// How much there is in it that harms it.
    pub fn bad(self, s: Stuff) -> f32 { if sickens(self.with, s) { self.share } else { 0. } }
    pub fn killed(self, s: Stuff) -> bool { s.soaks().lives && self.bad(s) > KILLS }

    /// How much more of it a blow breaks than when nothing has been done to it.
    pub fn brittle(self, s: Stuff) -> f32 {
        let r = s.soaks();
        if self.frozen() { return r.frozen + (r.split - r.frozen) * if stays_wet(self) { 0. } else { self.over(s) }; }
        1. + (r.dry - 1.) * self.parched(s) + (r.full - 1.) * self.over(s)
    }
    /// How badly it splits when it freezes as it is, 0 to 1.
    pub fn bursts(self, s: Stuff) -> f32 { let r = s.soaks(); if stays_wet(self) { 0. } else { self.over(s) * ((r.split - r.frozen) / 5.).smaller(1.) } }
    /// How big it is, of what it is at rest.
    pub fn thick(self, s: Stuff) -> f32 { let r = s.soaks(); 1. + r.swells * if self.wet >= r.rest { self.over(s) } else { self.wet / r.rest - 1. } }
    /// How well it burns, of how it does at rest. Water has to go first; oil is what burns best.
    pub fn burns(self, s: Stuff) -> f32 {
        let r = s.soaks();
        if self.of.row().tinder > 0. { return 1. + self.wet; }
        if self.wet <= r.rest { 1. + if r.rest > 0. { PARCHED * (1. - self.wet / r.rest) } else { 0. } } else { (1. - (self.wet - r.rest) / (r.fires - r.rest).larger(0.01)).larger(0.) }
    }
    pub fn takes_fire(self, s: Stuff) -> bool { self.burns(s) > 0. }
    /// What a grain of it weighs more than at rest, where one of stone weighs 1; less than nothing if it is dry. It is to be added:
    /// there are stuffs that weigh less than nothing themselves.
    pub fn adds(self, s: Stuff) -> f32 { let r = s.soaks(); r.holds * (self.wet - r.rest) * s.weighs().abs() }
    /// Whether a charge runs through it for what it holds, whatever it is made of itself. Not once that is ice.
    pub fn carries(self, s: Stuff) -> bool { self.over(s) > 0.35 && carries(self.of) && !self.frozen() }
    /// Whether it has enough to grow again of what it feeds on. Whether it may is for whoever asks to say.
    pub fn heals(self, s: Stuff) -> bool { s.soaks().feeds.is_some_and(|f| f == self.of || f == self.with && self.share > 0.5) && self.over(s) > 0.65 && self.bad(s) <= 0.05 && !self.frozen() }
    /// Whether it still holds on to what it has grown to. `own` (0 to 1) sets one piece apart from the next.
    pub fn holds(self, s: Stuff, own: f32) -> bool { !s.soaks().lives || self.wet >= 0.06 * (0.4 + 0.6 * own) }
    /// What runs out of a cut and how much of all it can hold that is. What lives holds it under pressure; the rest only drips when it is full.
    pub fn bleeds(self, s: Stuff) -> Option<(Stuff, f32)> {
        let r = s.soaks();
        if self.frozen() || r.holds == 0. || self.dry(s) { return None; }
        let much = if r.lives { self.wet } else { self.over(s) - 0.5 };
        (much > 0.).then_some((if self.share > 0.5 { self.with } else { self.of }, BLEEDS * much))
    }

    /// A second or so in `what`, or in the rain. Oil keeps out of what is full of water, and water out of what is full of oil.
    pub fn drinks(&mut self, s: Stuff, what: Damp, secs: f32) {
        let by = (what.wet - self.wet) * (s.soaks().drinks * secs).smaller(1.);
        // What fouls goes into what is full already.
        let through = what.share.larger(self.share) > 0. && !self.frozen() && !self.apart(s, what);
        if by <= 0. && !through { return; }
        self.takes(s, what, by.larger(0.), if through { (s.soaks().drinks * 0.6 * secs).smaller(1.) } else { 0. });
    }
    fn apart(self, s: Stuff, what: Damp) -> bool { self.wet > s.soaks().rest + LEAST && apart(what.of, self.of) }
    /// `by` more of `what` goes in, and what is in both evens out by `mixes`.
    fn takes(&mut self, s: Stuff, what: Damp, by: f32, mixes: f32) {
        if self.frozen() || self.apart(s, what) { return; }
        // What it has killed drinks no more, but it still seeps on through it.
        let dead = self.killed(s);
        let by = if dead { 0. } else { by };
        // The little that was in it is no more to be told from what comes.
        if self.of != what.of { *self = Damp { of: what.of, with: what.with, share: 0., ..*self }; }
        let had = self.wet * self.share;
        self.wet = (self.wet + by).smaller(1.);
        if self.wet <= 0. { if !dead { self.share = 0.; } return; }
        // One thing at a time is counted in the water, and what harms goes before what does not. Neither becomes the other.
        let (old, new) = (self.share > 0. && self.with != self.of, what.share > 0.);
        let takes_over = new && self.with != what.with && (!old || harms(what.with) && !harms(self.with));
        let had = if takes_over { 0. } else { had };
        if takes_over { self.with = what.with; }
        let there = if self.with == what.with { what.share } else { 0. };
        let of = (had + there * by) / self.wet;
        self.share = (of + (there - of) * mixes).clamp(0., 1.);
    }
    /// `secs` beside another piece, `other` of stuff `o`: what it draws from that one. The two are to be asked with what both were before.
    pub fn draws(&mut self, s: Stuff, other: Damp, o: Stuff, secs: f32) {
        let k = (s.soaks().passes.smaller(o.soaks().passes) * secs).smaller(0.25);
        if k == 0. || other.frozen() { return; }
        // It goes by how far each is from its own rest: dry wood in dry stone drinks nothing.
        let gap = other.level(o) - self.level(s);
        if gap > LEAST { self.takes(s, other, gap * k * (1. - s.soaks().rest), k * 0.6); }
        else if gap < -LEAST && self.wet > s.soaks().rest && !self.frozen() && !apart(self.of, other.of) { self.wet = (self.wet + gap * k * (1. - s.soaks().rest)).larger(s.soaks().rest); }
        else if other.share > self.share && other.of == self.of && other.over(o) > LEAST { self.takes(s, other, 0., k * 0.6); }
    }
    /// How full it is for its kind: 0 at rest, 1 full, below 0 dry.
    fn level(self, s: Stuff) -> f32 { let r = s.soaks().rest; if self.wet >= r { self.over(s) } else { (self.wet - r) / r } }
    /// `secs` in the air: down to its rest, and no further. What lives and is fed by nothing goes on until it is dry.
    pub fn airs(&mut self, s: Stuff, fed: bool, secs: f32) {
        let r = s.soaks();
        self.cold = (self.cold - THAWS * secs).larger(0.);
        if self.cold > 0. { return; }
        let to = if r.lives && !fed { 0. } else { r.rest };
        if self.wet > to { self.wet = (self.wet - r.dries * secs).larger(to); }
        if r.lives && !self.killed(s) { self.share = (self.share - MENDS * secs).larger(0.); }
        // What was in the water stays behind when that is gone, and is not worth keeping count of.
        if !r.lives && self.wet <= r.rest { *self = Damp { wet: self.wet, ..Damp::rest(s) }; }
    }
    /// What lives, drawing on what feeds it (`None`: it is cut off): up to as much as there is, whichever way that is.
    pub fn fed(&mut self, s: Stuff, from: Option<Damp>, secs: f32) {
        let (r, frozen, dead) = (s.soaks(), self.frozen(), self.killed(s));
        if !frozen { if let Some(f) = from {
            if dead { self.takes(s, f, 0., (r.passes * 0.6 * secs).smaller(1.)); }
            else if f.wet > self.wet { self.takes(s, f, (f.wet - self.wet) * (r.passes * secs).smaller(1.), (r.passes * 0.6 * secs).smaller(1.)); }
            else { self.wet += (f.wet - self.wet) * (r.passes * 0.5 * secs).smaller(1.); if f.share > self.share { self.takes(s, f, 0., (r.passes * 0.6 * secs).smaller(1.)); } }
        } }
        let (wet, fed) = (self.wet, from.is_some() && !dead);
        self.airs(s, fed, secs);
        if fed { self.wet = wet; }
    }
    /// `secs` of fire on it, from 0 to 1: the water goes first. True while there is enough of that to hiss.
    pub fn heated(&mut self, s: Stuff, heat: f32, secs: f32) -> bool {
        let hiss = self.over(s) > 0.1 && self.of.row().tinder == 0.;
        self.cold = 0.;
        self.wet = (self.wet - STEAMS * heat * secs).larger(0.);
        hiss
    }
    /// `secs` of hard frost. True once: when it freezes.
    pub fn chilled(&mut self, secs: f32) -> bool { let was = self.frozen(); self.cold = (self.cold + CHILLS * secs).smaller(1.); !was && self.frozen() }
    /// Nothing about it is other than at rest, or will change by itself. What is dry stays so until it drinks.
    pub fn sleeps(self, s: Stuff) -> bool { self.cold == 0. && self.wet <= s.soaks().rest && (!s.soaks().lives || self.wet == 0. || self.wet == s.soaks().rest && self.share == 0.) }
    /// What there is to hear of it, in two bits each: 0 dry, 1 as at rest, 2 damp, 3 soaked; and 0 not frozen, 1 thawing or not
    /// yet through, 2 frozen, 3 frozen when it was full.
    pub fn told(self, s: Stuff) -> (u8, u8) {
        let over = self.over(s);
        (if self.parched(s) > 0.4 { 0 } else if over > 0.6 { 3 } else if over > 0.15 { 2 } else { 1 }, if self.cold == 0. { 0 } else if !self.frozen() { 1 } else if over > 0.3 && !stays_wet(self) { 3 } else { 2 })
    }
    /// What there is to see of it.
    pub fn seen(self, s: Stuff) -> looks::Wet {
        let q = |v: f32| (v.clamp(0., 1.) * 8.).round() as u8 * 31;
        let of = if self.share > 0.3 { self.with } else { self.of };
        looks::Wet { wet: q(self.over(s)), dry: q(self.parched(s)), cold: q(if self.cold > 0. { 0.3 + 0.7 * self.cold } else { 0. }), of: (of != Stuff::Water && self.over(s) > 0.05).then_some(of) }
    }
}
/// What does not freeze cannot burst anything.
fn stays_wet(d: Damp) -> bool { d.of.row().warmth.freezes.is_none() }

#[cfg(test)]
mod tests {
    use super::*;
    const S: f32 = 0.2;
    fn after(s: Stuff, mut d: Damp, secs: f32, f: impl Fn(&mut Damp)) -> Damp { for _ in 0..(secs / S) as usize { f(&mut d); } let _ = s; d }
    fn soaked(s: Stuff, what: Stuff, secs: f32) -> Damp { after(s, Damp::rest(s), secs, |d| d.drinks(s, Damp::of(what), S)) }
    fn chilled(mut d: Damp) -> Damp { d.chilled(2.); d }

    #[test]
    fn at_rest_every_factor_is_one_and_nothing_moves() {
        for s in Stuff::ALL {
            let (d, r) = (Damp::rest(s), s.soaks());
            assert_eq!((d.brittle(s), d.thick(s), d.burns(s), d.adds(s)), (1., 1., 1., 0.), "{s:?}");
            assert_eq!(d.told(s), (1, 0));
            assert!(d.sleeps(s) && !d.carries(s) && !d.dry(s) && d.seen(s) == looks::Wet::default(), "{s:?}");
            let (mut a, mut b) = (d, d);
            a.airs(s, true, 60.);
            for o in Stuff::ALL { b.draws(s, Damp::rest(o), o, 60.); }
            assert_eq!((a, b), (d, d), "{s:?}");
            assert!((0. ..1.).contains(&r.rest) && r.fires > r.rest && r.dry >= 1. && r.split >= r.frozen && r.frozen >= 1. && r.dries > 0., "{s:?}");
        }
    }
    #[test]
    fn what_soaks_is_heavy_and_tough_and_does_not_burn() {
        for s in [Stuff::Wood, Stuff::Cloth, Stuff::Bone] {
            let d = soaked(s, Stuff::Water, 30.);
            assert!(d.over(s) > 0.9 && (d.brittle(s) < 0.9 || s == Stuff::Bone) && d.burns(s) == 0. && d.adds(s) > s.weighs() * 0.1 && d.carries(s), "{s:?} {d:?}");
        }
        let d = soaked(Stuff::Wood, Stuff::Oil, 30.);
        assert!(d.burns(Stuff::Wood) > 1.8 && !d.carries(Stuff::Wood));
    }
    #[test]
    fn fire_drives_the_water_out_first_and_what_is_left_is_dry() {
        let mut d = soaked(Stuff::Wood, Stuff::Water, 30.);
        let mut secs = 0.;
        while !d.takes_fire(Stuff::Wood) { assert!(d.heated(Stuff::Wood, 1., S)); secs += S; }
        assert!((1.5..6.).contains(&secs), "{secs}");
        let dry = after(Stuff::Wood, d, 10., |d| { d.heated(Stuff::Wood, 1., S); });
        assert!(dry.dry(Stuff::Wood) && dry.brittle(Stuff::Wood) == 1.6 && dry.burns(Stuff::Wood) > 1.5 && dry.adds(Stuff::Wood) < 0.);
        assert!(dry.sleeps(Stuff::Wood), "it stays dry");
    }
    #[test]
    fn frost_is_worse_for_what_is_wet_and_wet_stone_splits() {
        for s in [Stuff::Stone, Stuff::Wood, Stuff::Cloth, Stuff::Bone, Stuff::Flesh] {
            let (as_it_was, full) = (chilled(Damp::rest(s)), chilled(soaked(s, Stuff::Water, 90.)));
            assert!(full.brittle(s) > as_it_was.brittle(s) * 1.25 && as_it_was.brittle(s) > 1., "{s:?}");
        }
        assert!(chilled(soaked(Stuff::Stone, Stuff::Water, 90.)).brittle(Stuff::Stone) > 5.);
        // Oil does not freeze.
        assert!(chilled(soaked(Stuff::Wood, Stuff::Oil, 30.)).brittle(Stuff::Wood) < 1.7);
    }
    #[test]
    fn everything_dries_at_an_even_pace_and_then_sleeps() {
        for s in Stuff::ALL {
            let mut d = chilled(soaked(s, Stuff::Water, 90.));
            let mut n = 0;
            while !d.sleeps(s) { d.airs(s, true, S); n += 1; assert!(n < 3000, "{s:?} {d:?}"); }
            assert_eq!(d.wet, s.soaks().rest, "{s:?}");
        }
    }
    #[test]
    fn it_goes_from_one_piece_to_the_next_and_no_more_comes_than_goes() {
        let (mut a, mut b) = (soaked(Stuff::Wood, Stuff::Water, 30.), Damp::rest(Stuff::Wood));
        let all = a.wet + b.wet;
        for _ in 0..100 { let was = (a, b); a.draws(Stuff::Wood, was.1, Stuff::Wood, S); b.draws(Stuff::Wood, was.0, Stuff::Wood, S); }
        assert!((a.wet + b.wet - all).abs() < 0.01 && b.over(Stuff::Wood) > 0.4, "{a:?} {b:?}");
        // Iron keeps it to itself.
        let mut c = Damp::rest(Stuff::Iron);
        c.draws(Stuff::Iron, a, Stuff::Wood, 10.);
        assert_eq!(c, Damp::rest(Stuff::Iron));
    }
    #[test]
    fn what_fouls_goes_into_what_is_full_of_water_and_oil_does_not() {
        let s = Stuff::Wood;
        let water = soaked(s, Stuff::Water, 60.);
        let foul = after(s, water, 20., |d| d.drinks(s, Damp::of(Stuff::Bile), S));
        assert!(foul.with == Stuff::Bile && foul.share > 0.6 && foul.of == Stuff::Water, "{foul:?}");
        // Water after it thins it.
        let thin = after(s, foul, 20., |d| d.drinks(s, Damp::of(Stuff::Water), S));
        assert!(thin.share < foul.share * 0.5 && thin.with == Stuff::Bile, "{thin:?}");
        assert_eq!(after(s, water, 20., |d| d.drinks(s, Damp::of(Stuff::Oil), S)), water);
        let oil = soaked(s, Stuff::Oil, 60.);
        assert_eq!(after(s, oil, 20., |d| d.drinks(s, Damp::of(Stuff::Water), S)), oil);
        // What harms is kept count of before what does not, and blood does not turn into it.
        let blood = soaked(s, Stuff::Blood, 60.);
        let mut both = blood;
        both.drinks(s, Damp::of(Stuff::Bile), S);
        assert!(both.with == Stuff::Bile && both.share < 0.2, "{both:?}");
        let was = foul.share;
        let less = after(s, foul, 4., |d| d.drinks(s, Damp::of(Stuff::Blood), S));
        assert!(less.with == Stuff::Bile && less.share < was, "{less:?}");
        // As it dries what is in the water goes with it: the last of it is no worse than the first.
        let dries = after(s, foul, 20., |d| d.airs(s, true, S));
        assert!(dries.wet < foul.wet && dries.share <= foul.share);
        // And it takes along what is in it.
        let mut next = Damp::rest(s);
        for _ in 0..60 { next.draws(s, foul, s, S); }
        assert!(next.share > 0.4 && next.with == Stuff::Bile, "{next:?}");
    }
    #[test]
    fn what_lives_dries_when_cut_off_heals_of_plenty_and_dies_of_what_is_bad() {
        let s = Stuff::Creeper;
        let run = |from: Option<Damp>, secs| after(s, Damp::rest(s), secs, |d| d.fed(s, from, S));
        let cut = run(None, 60.);
        assert!(cut.wet == 0. && cut.brittle(s) == 1.5 && !cut.holds(s, 0.) && cut.sleeps(s) && (cut.thick(s) - 0.75).abs() < 1e-3);
        let full = run(Some(Damp::of(Stuff::Water)), 60.);
        assert!(full.heals(s) && full.thick(s) > 1.2 && !full.takes_fire(s) && full.bleeds(s).is_some());
        let bad = run(Some(Damp::of(Stuff::Bile)), 60.);
        assert!(bad.killed(s) && !bad.heals(s), "{bad:?}");
        // It goes on through what it has killed, or nobody further up would ever get enough of it.
        let mut up = [Damp::rest(s); 6];
        for _ in 0..600 { let was = up; for k in 0..up.len() { up[k].fed(s, Some(if k == 0 { Damp::of(Stuff::Bile) } else { was[k - 1] }), S); } }
        assert!(up.iter().all(|d| d.killed(s)), "{up:?}");
        assert_eq!(run(Some(Damp::rest(s)), 60.), Damp::rest(s));
        assert!(chilled(Damp::rest(s)).brittle(s) == 4. && chilled(full).bleeds(s).is_none());
    }
}
