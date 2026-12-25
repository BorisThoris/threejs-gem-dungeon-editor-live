//! What a bath makes of hot iron. How fast it took the heat decides, and nothing else: fast, and the iron is hard, bites deeper
//! and chips; slowly, and it is tough. Whose iron it is, is nobody's business here: a blade's, or an arm's.

use crate::same::Alike;
use crate::bank::{ALIGHT, meet, quenches};
use crate::{Meet, Stuff};

/// So hot at least, in the steps of a grain, or the bath only wets it.
pub const TAKES_FROM: u8 = 40;
/// From here on it is hard, and below it tough; and where it is toughest.
const HARD: f32 = 0.5;
const TOUGHEST: f32 = 0.27;

/// How fast the heat went, in hundredths. 0: as it was forged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Temper(u8);

/// What becomes of a stuff so hot that goes into that bath. None: nothing, for it was not hot enough, or no bath, or not a stuff
/// that water does anything to.
pub fn quenched(of: Stuff, heat: u8, bath: Stuff) -> Option<Temper> {
    let q = quenches(bath);
    if q <= 0. || heat < TAKES_FROM || meet(of, Stuff::Water) != Some((Meet::Temper, true)) { return None; }
    let k = heat.smaller(ALIGHT) as f32 / ALIGHT as f32;
    Some(Temper((q * (0.7 + 0.3 * k) * 100.).round().clamp(1., 100.) as u8))
}
impl Temper {
    fn at(self) -> f32 { self.0 as f32 / 100. }
    pub fn any(self) -> bool { self.0 > 0 }
    pub fn hard(self) -> bool { self.at() >= HARD }
    pub fn tough(self) -> bool { self.any() && !self.hard() }
    /// How hard, 0 to 1; and how tough. Never both.
    fn hardness(self) -> f32 { ((self.at() - HARD) / (1. - HARD)).clamp(0., 1.) }
    fn toughness(self) -> f32 { if self.tough() { (1. - (self.at() - TOUGHEST).abs() / TOUGHEST).clamp(0.2, 1.) } else { 0. } }
    /// How well it bites and how fast it goes, against iron as it was forged.
    pub fn bites(self) -> f32 { 1. + 0.25 * self.hardness() }
    pub fn chips(self) -> f32 { 1. + 0.6 * self.hardness() - 0.35 * self.toughness() }
    /// How many notches it takes before a hard knock snaps it, where iron as it was forged takes `n`. Tough, it does not.
    pub fn bears(self, n: u32) -> u32 { if self.tough() { u32::MAX } else { (n as f32 * (1. - 0.5 * self.hardness())).round() as u32 } }
    /// What it does to the ring of iron: how much higher, and how much longer it goes on.
    pub fn rings(self) -> (f32, f32) { (1. + 0.12 * self.hardness(), 1. - 0.55 * self.hardness() + 0.8 * self.toughness()) }
    /// The colour the bath leaves on iron, and how much of it: straw where it is hard, blue where it is tough.
    pub fn tint(self) -> Option<([u8; 3], f32)> { if !self.any() { None } else if self.hard() { Some(([226, 214, 178], 0.25 + 0.25 * self.hardness())) } else { Some(([74, 98, 168], 0.3 + 0.3 * self.toughness())) } }
    /// One word for a save, and back. What makes no sense is as it was forged.
    pub fn word(self) -> u8 { self.0 }
    pub fn from_word(n: u8) -> Temper { if n <= 100 { Temper(n) } else { Temper(0) } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_is_hard_and_slow_is_tough() {
        let of = |b| quenched(Stuff::Iron, 150, b);
        let (water, oil, tallow) = (of(Stuff::Water).unwrap(), of(Stuff::Oil).unwrap(), of(Stuff::Tallow).unwrap());
        assert!(water.hard() && water.bites() > 1.15 && water.chips() > 1.3 && water.bears(8) < 8);
        for t in [oil, tallow] { assert!(t.tough() && t.bites() == 1. && t.chips() < 0.9 && t.bears(8) > 8); }
        // An edge that is bound on is better than either: see `Stuff::hone`.
        for n in 0..=100 { let t = Temper::from_word(n); assert!(t.bites() <= 1.25 && t.chips() >= 0.65 && Temper::from_word(t.word()) == t && !(t.hard() && t.tough())); }
        assert_eq!(Temper::from_word(200), Temper::default());
    }
    #[test]
    fn it_has_to_be_hot_and_a_bath_and_something_that_minds() {
        assert!(quenched(Stuff::Iron, TAKES_FROM - 1, Stuff::Water).is_none() && quenched(Stuff::Bone, 150, Stuff::Water).is_none() && quenched(Stuff::Iron, 150, Stuff::Slag).is_none());
        // Whatever takes heat away runs, and is not itself fire.
        for s in Stuff::ALL { let q = quenches(s); assert!((0. ..=1.).contains(&q) && (q == 0. || crate::bank::runs(s) > 0. && !crate::bank::sears(s)), "{s:?}"); }
    }
}
