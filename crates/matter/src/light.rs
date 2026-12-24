//! What light a stuff gives when it burns, and of what colour. So far only on a wick: what somebody may carry in a lantern.

use crate::Stuff;

/// How a stuff burns on a wick behind glass, against lamp oil, which is 1 throughout and leaves the glass clean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wick {
    /// How far its light goes, and how long the same measure of it lasts.
    pub far: f32, pub lasts: f32,
    /// The smoke it gives, where a burning tile gives 1.
    pub soots: f32,
    /// In linear light, the strongest part 1, but for what soot takes away.
    pub rgb: [f32; 3],
}

/// None for what no wick draws up, or does not burn there.
pub fn wick(s: Stuff) -> Option<Wick> {
    Some(match s {
        Stuff::Oil => Wick { far: 1., lasts: 1., soots: 0., rgb: [1., 0.66, 0.34] },
        // Kitchen fat: it burns low and brown, and hangs under the ceiling behind whoever carries it.
        Stuff::Tallow => Wick { far: 0.78, lasts: 1.15, soots: 0.1, rgb: [0.86, 0.45, 0.16] },
        Stuff::Venom => Wick { far: 0.85, lasts: 0.8, soots: 0.03, rgb: [0.42, 0.9, 0.3] },
        // Resin: a bright yellow light, long, under a rope of black smoke.
        Stuff::Sap => Wick { far: 0.92, lasts: 1.5, soots: 0.2, rgb: [1., 0.56, 0.2] },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_runs_and_burns_burns_on_a_wick() {
        for s in Stuff::ALL { assert_eq!(wick(s).is_some(), s.row().flow.is_some_and(|f| f.fuel > 0.), "{s:?}"); }
    }
}
