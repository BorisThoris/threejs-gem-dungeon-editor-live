//! How a stuff goes where it is put: whether it runs or heaps, how a heap of it stands wet, what it does to hot iron and to a
//! blow, and whether a charge or a fire goes on through it. One row each, and no row for the rest of them: a stuff that nobody has
//! decided about does not compile. The questions about it (`runs`, `rests`, `sears` ..) are in `bank`.

use crate::Stuff;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goes {
    /// How many cells of floor (a quarter of a tile) it runs in a second where the floor falls away. 0: it lies where it is.
    pub runs: f32,
    /// How fast it takes the heat out of what is put into it, 0 to 1.
    pub quenches: f32,
    /// How steeply a heap of it lies, in tiles up for a tile along. None: it does not heap.
    pub rests: Option<f32>,
    /// How steeply that is when it is wet through, and when water stands in it up to its top, of how it is dry.
    pub slumps: f32, pub drowns: f32,
    /// A heap of it is broken pieces the size of a fist, and not grains.
    pub lumpy: bool,
    /// How much of the weight of a blow a grain of it takes up, 0 to 1.
    pub gives: f32,
    /// A metal, or as good as one: a charge goes through it dry.
    pub metal: bool,
    /// It sets light to what it touches.
    pub sears: bool,
    /// By how many degrees a fire that eats it is hotter than any other.
    pub fierce: f32,
    /// What lies there when it has been broken small. None: gravel, if it breaks at all.
    pub crumbs: Option<Stuff>,
}
/// It stays where it is put, hands a blow on, and lets nothing through.
const LIES: Goes = Goes { runs: 0., quenches: 0., rests: None, slumps: 1., drowns: 1., lumpy: false, gives: 0., metal: false, sears: false, fierce: 0., crumbs: None };
const METAL: Goes = Goes { metal: true, ..LIES };
const fn runs(runs: f32, quenches: f32) -> Goes { Goes { runs, quenches, ..LIES } }
const fn heaps(rests: f32, slumps: f32, drowns: f32) -> Goes { Goes { rests: Some(rests), slumps, drowns, ..LIES } }
const fn gives(gives: f32) -> Goes { Goes { gives, ..LIES } }

impl Stuff {
    pub const fn goes(self) -> &'static Goes {
        match self {
            Stuff::Water => const { &runs(15., 1.) },
            Stuff::Bile => const { &runs(7.5, 0.9) },
            Stuff::Oil | Stuff::Venom => const { &runs(7.5, 0.35) },
            Stuff::Blood => const { &runs(5., 0.7) },
            Stuff::Balm => const { &runs(5., 0.35) },
            Stuff::Tallow => const { &runs(2., 0.2) },
            // It runs faster than water, and is a metal all the same.
            Stuff::Quicksilver => const { &Goes { metal: true, ..runs(18., 0.) } },
            // Too thick for a bath.
            Stuff::Sap => const { &runs(1.5, 0.) },
            Stuff::Slag => const { &Goes { sears: true, metal: true, ..runs(5., 0.) } },
            Stuff::Ember => const { &Goes { sears: true, ..LIES } },
            // Wet earth runs, wet sand holds together until it is drowned and then lies nearly level, wet clay is butter, and gravel
            // lets water by.
            Stuff::Earth => const { &heaps(0.9, 0.35, 0.35) },
            Stuff::Sand => const { &heaps(0.6, 1.4, 0.3) },
            Stuff::Clay => const { &heaps(0.7, 0.38, 0.38) },
            Stuff::Gravel => const { &heaps(0.75, 1., 1.) },
            Stuff::Quicklime => const { &Goes { lumpy: true, ..heaps(0.65, 1., 1.) } },
            Stuff::Cloth => const { &gives(1.) },
            Stuff::Flesh | Stuff::Fungus | Stuff::Creeper => const { &gives(0.6) },
            // Wilful iron is iron.
            Stuff::Iron | Stuff::Wilful | Stuff::Gold => const { &METAL },
            Stuff::Bone | Stuff::Wood | Stuff::Bark | Stuff::Stone | Stuff::Lightstone | Stuff::Brick | Stuff::Lime | Stuff::Clinker | Stuff::Lode => const { &LIES },
            // Grains of sand that held together, and no longer do.
            Stuff::Sandstone => const { &Goes { crumbs: Some(Stuff::Sand), ..LIES } },
            // It lies in lumps as gravel does, and is the one thing down there that lime can be burnt with.
            Stuff::Coal => const { &Goes { lumpy: true, fierce: 480., ..heaps(0.75, 1., 1.) } },
            Stuff::Limestone => const { &Goes { lumpy: true, ..heaps(0.75, 1., 1.) } },
            Stuff::Flint | Stuff::Slate | Stuff::Granite => const { &LIES },
            // Crystal and ice keep a charge out.
            Stuff::Gem | Stuff::Ice | Stuff::Fireglass => const { &LIES },
            // Too thin to take up a blow.
            Stuff::Leaf | Stuff::Petal | Stuff::Glimmer | Stuff::Ash => const { &LIES },
            // No grain of these is ever struck or poured.
            Stuff::Ether | Stuff::Damp => const { &LIES },
            // It is to run like slag; until `gem_core::void` has a rule for it, it lies.
            Stuff::Void => const { &LIES },
        }
    }
}
