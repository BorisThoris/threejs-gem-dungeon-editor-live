//! What a stuff is by nature, as far as that decides what it does with another: how sour it is, whether it spoils, whether it
//! mixes with water. One row each, and no row for the rest of them: a stuff that nobody has decided about does not compile. What the
//! other rows say already is not said again here. What comes of all this is in `laws`.
//!
//! A row says what holds in this game. Where nature says more, the laws would have these too, and nothing in them says why it is not so:
//! - Cloth, leaves, petals, bark and earth rot as well: fungus would grow on each.
//! - Bone, flesh, cloth, leaves and petals yield to what is sour, and ash takes the sourness out of it: bile would eat all six.
//! - A pool of quicksilver and foul air are poison: flesh would sicken of both, and balm would undo foul air.
//! - Sap weighs a little more than water and less than blood: it would float on blood, and water, bile, venom and balm on it.
//! - Slag goes hard as clinker, which is what the floor has then, though the bank says stone.

use crate::Stuff;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kin {
    /// At how many degrees it melts, where the bank has nothing for it to melt into. None: it burns or goes to pieces first, or it runs already.
    pub melts: Option<f32>,
    /// Over 0 it is sour and under 0 it takes the sourness out of what is, from -1 to 1.
    pub sour: f32,
    /// What is sour eats it though nothing in it is spent on that: metal that rusts, and what is soft and grows.
    pub yields: bool,
    /// It mixes with water. What runs and does not is a metal, or is fat and burns.
    pub mixes: bool,
    /// What a grain of it weighs, where one of stone weighs 1. None: as `breaks` has it, which is too rough to say which oil lies on water.
    pub density: Option<f32>,
    /// Over 0 it closes wounds, and under 0 it is poison, from -1 to 1.
    pub life: f32,
    /// It can be made ill, and healed.
    pub heals: bool,
    /// It was alive, and what lives on the dead finds something in it.
    pub rots: bool,
    /// What it goes hard as: robbed of its heat if it comes molten, and wetted if it comes dry.
    pub sets: Option<Stuff>,
    /// How damp the walls are where it lies about, from 0 to 1: cloth and paper do not keep on them. What puts a fire out does not always.
    pub damps: f32,
    /// What is left of it where something has eaten it, and how much of it that is, from 0 to 1. None: nothing that anybody could find.
    pub eaten: Option<(Stuff, f32)>,
}
/// It is neither sour nor alive nor ever was, and stays as it is.
const DULL: Kin = Kin { melts: None, sour: 0., yields: false, mixes: false, density: None, life: 0., heals: false, rots: false, sets: None, damps: 0., eaten: None };
const WATERY: Kin = Kin { mixes: true, ..DULL };
const DEAD: Kin = Kin { rots: true, ..DULL };
const fn melts(at: f32) -> Kin { Kin { melts: Some(at), ..DULL } }

impl Stuff {
    pub const fn kin(self) -> &'static Kin {
        match self {
            Stuff::Water => const { &Kin { damps: 1., ..WATERY } },
            Stuff::Blood => const { &Kin { rots: true, ..WATERY } },
            Stuff::Bile => const { &Kin { sour: 1., ..WATERY } },
            // It burns, and goes through water all the same.
            Stuff::Venom => const { &Kin { life: -1., ..WATERY } },
            Stuff::Balm => const { &Kin { life: 1., ..WATERY } },
            Stuff::Oil => const { &Kin { density: Some(0.33), ..DULL } },
            Stuff::Tallow => const { &Kin { density: Some(0.35), rots: true, ..melts(45.) } },
            Stuff::Flesh => const { &Kin { heals: true, ..DEAD } },
            Stuff::Bone | Stuff::Wood => const { &DEAD },
            Stuff::Creeper | Stuff::Fungus => const { &Kin { yields: true, ..DULL } },
            // Wilful iron is iron.
            Stuff::Iron | Stuff::Wilful => const { &Kin { yields: true, ..melts(1538.) } },
            // Nothing sour touches it.
            Stuff::Gold => const { &melts(1064.) },
            // What is sour is spent on these, and they on it.
            Stuff::Lime => const { &Kin { sour: -0.5, ..DULL } },
            // There is sand in it, and nothing sour touches that.
            Stuff::Limestone => const { &Kin { sour: -0.5, eaten: Some((Stuff::Sand, 0.25)), ..DULL } },
            Stuff::Quicklime => const { &Kin { sour: -1., sets: Some(Stuff::Lime), ..DULL } },
            Stuff::Slag => const { &Kin { sets: Some(Stuff::Stone), ..DULL } },
            Stuff::Stone | Stuff::Clinker => const { &melts(1200.) },
            Stuff::Granite => const { &melts(1250.) },
            Stuff::Lode => const { &melts(1590.) },
            Stuff::Sand | Stuff::Flint => const { &melts(1700.) },
            Stuff::Fireglass => const { &melts(1000.) },
            // At what heat ice melts is in the bank, as it melts into something.
            Stuff::Ice => const { &DULL },
            Stuff::Gem | Stuff::Lightstone | Stuff::Brick | Stuff::Sandstone | Stuff::Slate | Stuff::Gravel | Stuff::Earth | Stuff::Clay => const { &DULL },
            Stuff::Cloth | Stuff::Leaf | Stuff::Petal | Stuff::Bark | Stuff::Sap | Stuff::Coal | Stuff::Glimmer | Stuff::Ash => const { &DULL },
            Stuff::Quicksilver | Stuff::Ember | Stuff::Ether | Stuff::Damp | Stuff::Void => const { &DULL },
        }
    }
}
