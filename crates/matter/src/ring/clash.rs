//! Two stuffs meet hard, and between them they decide whether there is a spark. A spark is a filing that burns: one of the two has to
//! give filings that do (`bank::fines`), and the other has to be hard enough to take one off (`Ring::hard`, `Row::edge`).
//!
//! Nothing here knows a world, and no stuff is named: whoever knows what met what asks, and does with the answer what is theirs to do.

use crate::Stuff;
use crate::bank::{fines, sparks};
use crate::breaks::Breaks;

/// What comes of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Clash {
    /// How hot a filing is as it comes off, 0 to 1 as `Grain::heat` has it. Nothing: there is no spark.
    pub born: f32,
    /// What the filings are of.
    pub of: Stuff,
    /// How many of them are big enough to be hot still when they land. The rest are only seen.
    pub grains: u32,
    /// Neither burns, but light goes through one that breaks: it gleams from inside, and is cold.
    pub gleams: bool,
}

/// How hard a face has to be to take a filing off anything (`Ring::hard`).
const BITES: f32 = 0.9;
/// How hot the hardest blow makes a filing: off a sharp splinter, off another metal, and off dull stone. Over `ALIGHT` it would burn by
/// itself where it lies, and under `SEARING` it lights nothing: stone stays under that.
const SHARP: f32 = 0.78;
const METAL: f32 = 0.76;
const DULL: f32 = 0.28;
/// How much of that heat the lightest touch gives.
const LEAST: f32 = 0.8;
/// How much of a blow counts that goes straight in. All of one does that goes along the face.
const SQUARE: f32 = 0.5;
/// A lighter blow than this throws no filing that is hot when it lands; and how many the hardest does.
const TAP: f32 = 0.2;
const MOST: f32 = 4.;

/// Whether `on` takes filings off `by`, and they burn.
fn files(by: Stuff, on: Stuff) -> bool { fines(by) && on.ring().hard >= BITES && on.row().edge >= by.row().edge }

/// `force`: how hard, 0 to 1. `across`: how much of that goes along the face, from 0 square on to 1 a graze. Which of the two struck
/// makes no difference.
pub fn clash(a: Stuff, b: Stuff, force: f32, across: f32) -> Clash {
    // Of two that both burn the softer gives the filings, and of two alike the one that stands first in the bank.
    let (a, b) = if (b.row().edge, b as u32) < (a.row().edge, a as u32) { (b, a) } else { (a, b) };
    let Some((of, on)) = [(a, b), (b, a)].into_iter().find(|p| files(p.0, p.1)) else {
        let both = |is: fn(Stuff) -> bool| is(a) && is(b);
        let clear = a.row().gleams > 0. || b.row().gleams > 0. || both(|s| s.breaks() == Breaks::Shatters);
        return Clash { born: 0., of: a, grains: 0, gleams: clear && both(|s| s.ring().hard >= BITES && !fines(s)) };
    };
    let k = force.clamp(0., 1.) * (SQUARE + (1. - SQUARE) * across.clamp(0., 1.));
    let top = if sparks(on) { SHARP } else if fines(on) { METAL } else { DULL };
    let hot = top > DULL;
    Clash { born: top * (LEAST + (1. - LEAST) * k), of, grains: if hot && k >= TAP { (MOST * k).ceil() as u32 } else { 0 }, gleams: false }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::{ALIGHT, SEARING};

    const STEPS: [f32; 6] = [0., 0.2, 0.4, 0.6, 0.8, 1.];
    fn pairs() -> impl Iterator<Item = (Stuff, Stuff)> { Stuff::ALL.into_iter().flat_map(|a| Stuff::ALL.into_iter().map(move |b| (a, b))) }

    #[test]
    fn a_spark_needs_filings_that_burn_and_something_that_bites() {
        let lights = |heat: f32| (heat * 255.) as u8 >= SEARING;
        for (a, b) in pairs() {
            let c = clash(a, b, 1., 1.);
            let bites = |on: Stuff, of: Stuff| fines(of) && on.ring().hard >= BITES && on.row().edge >= of.row().edge;
            assert_eq!(c.born > 0., bites(a, b) || bites(b, a), "{a:?} on {b:?}: {c:?}");
            assert!(c.born == 0. || fines(c.of) && (c.of == a || c.of == b), "{a:?} on {b:?}: {c:?}");
            // None burns by itself where it falls, and what lands hot is hot enough to light something.
            assert!(((c.born * 255.) as u8) < ALIGHT && (c.grains > 0) == lights(c.born) && c.grains <= MOST as u32, "{a:?} on {b:?}: {c:?}");
            assert!(!(c.gleams && c.born > 0.), "{a:?} on {b:?}: {c:?}");
        }
        use Stuff::*;
        for on in [Iron, Wilful, Flint, Gem] { assert!(lights(clash(Iron, on, 1., 1.).born), "iron on {on:?}"); }
        for on in [Stone, Granite, Limestone] { let c = clash(Iron, on, 1., 1.); assert!(c.born > 0. && !lights(c.born), "iron on {on:?}: {c:?}"); }
        // No metal that nothing eats, and nothing that is no metal; and what is soft takes nothing off iron.
        for a in [Gold, Bone, Wood, Stone, Flint] { for b in [Gold, Bone, Wood, Stone, Flint] { assert_eq!(clash(a, b, 1., 1.).born, 0., "{a:?} on {b:?}"); } }
        for on in [Gold, Bone, Wood, Flesh, Cloth, Water] { assert_eq!(clash(Iron, on, 1., 1.).born, 0., "iron on {on:?}"); }
        assert!(clash(Gem, Gem, 1., 1.).gleams && !clash(Bone, Bone, 1., 1.).gleams);
    }

    #[test]
    fn it_does_not_matter_which_of_two_struck_the_other() {
        for (a, b) in pairs() { for k in STEPS { assert_eq!(clash(a, b, k, 0.6), clash(b, a, k, 0.6), "{a:?} and {b:?}, {k}"); } }
    }

    #[test]
    fn a_harder_blow_never_makes_a_cooler_spark() {
        for (a, b) in pairs() { for held in STEPS { for w in STEPS.windows(2) {
            for (less, more) in [(clash(a, b, w[0], held), clash(a, b, w[1], held)), (clash(a, b, held, w[0]), clash(a, b, held, w[1]))] {
                assert!(more.born >= less.born && more.grains >= less.grains, "{a:?} on {b:?}: {less:?}, then {more:?}");
            }
        } } }
        // A tap throws nothing that is still hot when it lands, and a hard blow does.
        assert_eq!((clash(Stuff::Iron, Stuff::Iron, 0.1, 1.).grains, clash(Stuff::Iron, Stuff::Iron, 1., 1.).grains), (0, MOST as u32));
    }
}
