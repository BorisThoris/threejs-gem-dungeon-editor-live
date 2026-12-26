//! What a stuff can bear: its weight, how much of it a grain carries, and what becomes of it when it is given more. One row
//! each; whatever is made of a stuff stands, leans and breaks by this and by nothing else.

use crate::same::Alike;
use crate::{GRAIN, Stuff, bank::ALIGHT};

/// How a stuff takes a hard knock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Breaks {
    /// Into a few blocks and chips.
    Blocks,
    /// Along its length, where it was joined and where its grain runs.
    Splinters,
    /// All at once, into slivers.
    Shatters,
    /// It rings, and is what it was.
    Rings,
    /// It gives, and lies where it fell.
    Gives,
}

/// How a stuff bears weight. All weights are in grains of stone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bears {
    /// What a grain of it weighs, where one of stone weighs 1. Less than nothing is what falls upwards.
    pub weighs: f32,
    /// What a grain in the way of a load carries before it is crushed.
    pub pressed: f32,
    /// What it holds on to when it is pulled, as the outer side of anything is that is bent. Stone has next to nothing of that.
    pub pulled: f32,
    /// The share of both that is left when it is as hot as a fire makes it.
    pub hot: f32,
    pub breaks: Breaks,
}
/// The share of its pull that is left to what was quenched and is brittle.
pub const BRITTLE: f32 = 0.2;

const fn row(weighs: f32, pressed: f32, pulled: f32, hot: f32, breaks: Breaks) -> Bears { Bears { weighs, pressed, pulled, hot, breaks } }
impl Stuff {
    pub const fn bears(self) -> &'static Bears {
        use Breaks::*;
        match self {
            Stuff::Stone => const { &row(1., 1200., 27., 0.8, Blocks) },
            Stuff::Brick => const { &row(0.8, 900., 22., 0.9, Blocks) },
            Stuff::Lime => const { &row(0.75, 350., 12., 0.8, Blocks) },
            Stuff::Clinker => const { &row(1., 500., 12., 0.6, Blocks) },
            // Of the ground granite bears most, and slate and sandstone hold least when they are bent.
            Stuff::Granite => const { &row(1.05, 2400., 90., 0.25, Blocks) },
            Stuff::Limestone => const { &row(1., 1500., 45., 0.5, Blocks) },
            Stuff::Sandstone => const { &row(0.85, 800., 20., 0.8, Blocks) },
            Stuff::Slate => const { &row(1., 1000., 14., 0.7, Shatters) },
            Stuff::Coal => const { &row(0.5, 400., 9., 0.4, Blocks) },
            Stuff::Flint => const { &row(1., 2400., 30., 0.4, Shatters) },
            Stuff::Bone => const { &row(0.7, 800., 160., 0.6, Blocks) },
            Stuff::Wood => const { &row(0.3, 500., 300., 0.35, Splinters) },
            Stuff::Iron => const { &row(3., 4000., 4000., 0.3, Rings) },
            Stuff::Gold => const { &row(6., 1500., 1500., 0.15, Rings) },
            Stuff::Gem => const { &row(1., 2000., 14., 0.7, Shatters) },
            Stuff::Ether => const { &row(0.4, 300., 40., 1., Shatters) },
            Stuff::Ice => const { &row(0.4, 250., 9., 0.1, Shatters) },
            Stuff::Flesh => const { &row(0.4, 60., 60., 0.7, Gives) },
            Stuff::Cloth => const { &row(0.15, 12., 90., 0.2, Gives) },
            Stuff::Creeper => const { &row(0.15, 25., 50., 0.2, Gives) },
            Stuff::Fungus => const { &row(0.15, 40., 20., 0.3, Gives) },
            Stuff::Ash | Stuff::Ember => const { &row(0.15, 4., 1., 1., Gives) },
            Stuff::Slag => const { &row(2., 2., 1., 1., Gives) },
            // Nearly as heavy as gold, and it still runs.
            Stuff::Quicksilver => const { &row(5.2, 1., 1., 1., Gives) },
            Stuff::Water | Stuff::Blood | Stuff::Oil | Stuff::Bile => const { &row(0.4, 1., 1., 1., Gives) },
            Stuff::Bark => const { &row(0.3, 300., 120., 0.35, Splinters) },
            Stuff::Sap => const { &row(0.4, 1., 1., 1., Gives) },
            Stuff::Tallow => const { &row(0.4, 20., 8., 0.1, Gives) },
            Stuff::Venom | Stuff::Balm | Stuff::Void => const { &row(0.4, 1., 1., 1., Gives) },
            Stuff::Clay => const { &row(0.75, 45., 4., 1., Gives) },
            Stuff::Sand | Stuff::Quicklime | Stuff::Earth => const { &row(0.8, 2., 1., 1., Gives) },
            Stuff::Gravel => const { &row(1., 2., 1., 1., Gives) },
            Stuff::Damp => const { &row(0.15, 1., 1., 1., Gives) },
            Stuff::Wilful => const { &row(3., 4000., 4000., 0.3, Rings) },
            Stuff::Lode => const { &row(2., 1200., 27., 0.8, Blocks) },
            Stuff::Leaf => const { &row(0.04, 6., 20., 0.2, Gives) },
            Stuff::Glimmer => const { &row(0.1, 20., 20., 0.2, Gives) },
            // It falls upwards, and pulls that way at whatever holds it.
            Stuff::Petal => const { &row(0.02, 4., 14., 0.2, Gives) },
            Stuff::Fireglass => const { &row(1., 1500., 10., 0.7, Shatters) },
            Stuff::Lightstone => const { &row(-1.5, 700., 27., 0.8, Blocks) },
        }
    }
    pub const fn breaks(self) -> Breaks { self.bears().breaks }
    pub const fn weighs(self) -> f32 { self.bears().weighs }
    /// How hard a grain of it is to get going, or to stop, whichever way it falls.
    pub const fn heft(self) -> f32 { self.bears().weighs.abs() }
    pub const fn rises(self) -> bool { self.bears().weighs < 0. }
    /// What a grain of it carries pressed and pulled as it is now: `heat` and `frail` as a body keeps them for each.
    pub fn holds(self, heat: u8, frail: u8) -> (f32, f32) {
        let b = self.bears();
        let k = 1. - (1. - b.hot) * (heat as f32 / ALIGHT as f32).smaller(1.);
        (b.pressed * k, b.pulled * k * if frail > 0 { BRITTLE } else { 1. })
    }
    /// How much of what it bears is asked of a joint, or of any place in a thing: over 1 it goes. `area` is how many grains there
    /// are across it and `deep` how many it is thick the way it is bent; `presses` is the weight on it, less than nothing when
    /// it hangs, `bends` that weight times how many grains to the side of it that lies, and `slides` what would shear it off.
    #[allow(clippy::too_many_arguments)]
    pub fn asked(self, heat: u8, frail: u8, area: f32, deep: f32, presses: f32, bends: f32, slides: f32) -> f32 {
        let (pressed, pulled) = self.holds(heat, frail);
        let area = area.larger(1.);
        let (n, m) = (presses / area, bends * 6. / (area * deep.larger(1.)));
        // What presses on it also keeps it from sliding.
        let slid = (slides / area - n.larger(0.) * 0.6) / pulled;
        ((n + m) / pressed).larger((m - n) / pulled).larger(slid).larger(0.)
    }
    /// What may lie on the middle of a slab of it one tile wide before that cracks through: `thick`, and held up at both ends
    /// `across` tiles apart. Its own weight is not in it.
    pub fn slab(self, thick: f32, across: f32, heat: u8, frail: u8) -> f32 {
        let t = thick / GRAIN;
        // A load in the middle bends it by a quarter of itself times the span, and the slab stands that by its width times
        // the square of how thick it is, over six.
        let (pressed, pulled) = self.holds(heat, frail);
        pressed.smaller(pulled) * t * t * (4. / 6.) / across.larger(0.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heat_and_frost_take_the_strength_out_of_a_stuff() {
        for s in Stuff::ALL {
            let (b, cold, hot, quenched) = (s.bears(), s.holds(0, 0), s.holds(ALIGHT, 0), s.holds(0, 9));
            assert!(b.weighs != 0. && (b.weighs > 0.) == (s != Stuff::Lightstone) && b.pressed > 0. && b.pulled > 0. && (0. ..=1.).contains(&b.hot), "{s:?}");
            assert_eq!(cold, (b.pressed, b.pulled));
            assert!(hot.0 <= cold.0 && hot.1 <= cold.1 && quenched.1 < cold.1 && quenched.0 == cold.0, "{s:?}");
        }
        // Iron spans where stone does not, and twice as thick bears four times as much.
        let slab = |s: Stuff, t: f32| s.slab(t, 1., 0, 0);
        assert!(slab(Stuff::Iron, 0.1) > slab(Stuff::Wood, 0.1) && slab(Stuff::Wood, 0.1) > slab(Stuff::Stone, 0.1) && slab(Stuff::Stone, 0.1) > slab(Stuff::Ice, 0.1));
        // Weight on it keeps a wall from tipping; hung out to the side by itself stone goes and timber does not.
        let asked = |s: Stuff, presses: f32, bends: f32| s.asked(0, 0, 100., 10., presses, bends, 0.);
        assert!(asked(Stuff::Stone, 20_000., 20_000.) < 1. && asked(Stuff::Stone, 0., 20_000.) > 1. && asked(Stuff::Wood, 0., 20_000.) < 1.);
        assert!((slab(Stuff::Stone, 0.2) / slab(Stuff::Stone, 0.1) - 4.).abs() < 0.01);
    }
}
