//! What an arm of one's own has on it as a whole: the glove, which is of what is worn over the arm, and the wet. Neither changes its shape.

use super::{Vertex, own::{lying, told}};
use gem_core::{gear::Gear, gloves};
use gem_matter::Stuff;

/// What a mesh has as 1 is this bright on a grain.
const FULL: f32 = 235.;
/// How much darker a glove is of which as much as may be is gone.
const WORN: f32 = 0.35;
/// How much darker what is wet through is, as `grain.wgsl` has it for whoever is looked at, and the most that it shines.
/// From a quarter on `compose.wgsl` takes a face that looks up for a wet floor, and an arm is no mirror.
const DARKER: f32 = 0.38;
const SHINES: f32 = 3. / 15.;

/// Its color and gloss, what it is of and whether that is hard. None if the hands are in their own leather. `side`: 0 left, 1 right.
pub(super) fn glove(gear: &Gear, side: usize) -> Option<([f32; 4], Stuff, bool)> {
    let g = gloves::glove(gear, side)?;
    let k = (1. - WORN * (1. - g.left)) / FULL;
    let [r, gr, b] = g.rgb.map(|c| f32::from(c) * k);
    Some(([r, gr, b, (f32::from(g.gloss) / 15.).min(SHINES)], g.stuff, g.hard()))
}

/// `eighths`: how wet it is, as `gem_core::soaked::on_arms` has it.
pub(super) fn soak(mesh: &mut [Vertex], eighths: u8) {
    if eighths > 0 { for v in mesh { v.color = wetted(v.color, eighths); } }
}
pub(super) fn wetted([r, g, b, gloss]: [f32; 4], eighths: u8) -> [f32; 4] {
    if eighths == 0 { return [r, g, b, gloss]; }
    let wet = f32::from(eighths) / 8.;
    let ([r, g, b], (lies, gloss)) = ([r, g, b].map(|c| c * (1. - DARKER * wet)), told(gloss));
    [r, g, b, lying(lies, gloss + (SHINES - gloss).max(0.) * wet)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::World;

    #[test]
    fn a_glove_is_of_the_suit_and_a_bare_hand_keeps_its_own() {
        let mut w = World::lab(7);
        assert!([0, 1].iter().all(|side| glove(&w.player.gear, *side).is_none()));
        w.lab_gear(0., true, false);
        for side in 0..2 {
            let (finish, of, _) = glove(&w.player.gear, side).expect("a suit has gloves to it");
            assert_eq!(of, Stuff::Iron);
            assert!(finish.iter().all(|c| (0.05..1.).contains(c)), "{finish:?}");
        }
    }

    #[test]
    fn what_is_wet_is_darker_and_shines_and_is_of_the_same_stuff() {
        let dry = Vertex { at: [0.; 3], normal: [0., 0., 1.], local: [0.; 3], color: [0.4, 0.3, 0.2, lying(2., 0.1)], depth: 1. };
        let seen = |eighths| { let mut mesh = [dry]; soak(&mut mesh, eighths); mesh[0].color };
        assert_eq!(seen(0), dry.color);
        for (less, more) in [(0, 3), (3, 8)].map(|(a, b)| (seen(a), seen(b))) {
            assert!((0..3).all(|c| more[c] < less[c]) && told(more[3]).1 > told(less[3]).1 && told(more[3]).0 == 2., "{less:?} {more:?}");
        }
    }
}
