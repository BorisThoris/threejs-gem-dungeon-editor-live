//! What somebody wears over their face, as they see it themselves: a rim round all they look at. It is the grains of the coat that lie
//! over the head, so a helmet that has lost its left cheek is open on the left. Only whoever draws asks; no rule follows from it.

use crate::gear::Gear;
use gem_matter::{Zone, bank::soaks, plan};

/// One grain of it: which way it is from the eyes, ahead, to the right and up, its colour, and whether it is still there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bit { pub to: [f32; 3], pub rgb: [u8; 3], pub held: bool }

/// Nothing at all for a bare head.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brow { pub bits: Vec<Bit>, /// How much of it is left, 0 to 1, and how much of that is hard: a hood hangs, a helmet does not.
    pub shut: f32, pub hard: f32 }

impl Gear {
    /// A walk over the whole coat: ask again when its `rev` has moved, and not before.
    pub fn brow(&self) -> Brow {
        let Some((f, b)) = &self.plates else { return Brow::default() };
        let (mut bits, mut left, mut hard) = (vec![], 0., 0.);
        // What is behind the eyes is in nobody's way.
        for (k, s) in b.skin.iter().zip(&plan(*f).slots).filter(|(_, s)| s.worn && !s.core && s.over == Zone::Head && s.normal.0 > -0.2) {
            bits.push(Bit { to: [s.normal.0, -s.normal.1, s.normal.2], rgb: k.rgb, held: k.held });
            if k.held { left += 1.; hard += (soaks(k.stuff) == 0.) as u8 as f32; }
        }
        if left == 0. { return Brow::default(); }
        Brow { shut: left / bits.len() as f32, hard: hard / left, bits }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is before a bare face, all of a new helmet is there, and where a grain has been knocked out it is that one that is gone.
    #[test]
    fn a_helmet_is_open_where_its_grains_are_gone() {
        assert_eq!(Gear::default().brow(), Brow::default());
        let mut g = Gear::worn_to(0., true, false);
        let whole = g.brow();
        assert!(whole.bits.len() > 60 && whole.bits.iter().all(|b| b.held) && whole.shut == 1. && whole.hard > 0.5, "{} grains", whole.bits.len());
        let (f, b) = g.plates.as_mut().unwrap();
        for (i, s) in plan(*f).slots.iter().enumerate().filter(|(_, s)| s.worn && s.over == Zone::Head && s.normal.1 > s.normal.2.abs()) { b.drop(s, i); }
        let cut = g.brow();
        assert!(cut.shut < 1. && cut.bits.iter().all(|b| b.held == (-b.to[1] <= b.to[2].abs())));
    }
}
