//! The bank: what every stuff is and does, one row each. Rules, fire, pools, blows, gloss and the inspector all read these
//! rows; nothing else says what iron is. A row never changes while the game runs: what happens to one grain (its heat,
//! whether it is held) is kept with the grain.

use crate::same::Alike;
use crate::Stuff;

/// How a stuff that runs behaves once it is on the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    /// Seconds until one full cell of it has dried away.
    pub lasts: f32,
    /// How deep a cell of it stands before the rest runs on: thick stuff heaps up, thin stuff goes far.
    pub stands: f32,
    /// Seconds a full tile of it burns, once lit. 0: it does not.
    pub fuel: f32,
    pub rgb: [u8; 3],
}

/// How a stuff that grows behaves where it has taken hold. What it lives on is in `MEETINGS`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grows {
    /// Seconds a full tile of it burns, once lit.
    pub fuel: f32,
    /// How much of a footstep it swallows, 0 to 1.
    pub hush: f32,
    /// Its light where it stands thick, 0 to 255. What is seen by it is seen by everybody.
    pub light: u8,
    /// Loose grains lie still in it.
    pub holds: bool,
    pub rgb: [u8; 3],
}

/// How a stuff behaves when it hangs in the air as gas. All of it lies in the one field of `gem_core::smoke`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Airs {
    /// What it is called then.
    pub name: &'static str,
    /// Where it hangs: 1 under the ceiling, 0 along the floor.
    pub rises: f32,
    /// Seconds until half of it is gone.
    pub lasts: f32,
    /// How much of a difference to the next tile it makes up in a second.
    pub spreads: f32,
    /// How much of what is behind a full tile of it is lost to an eye, how it shuts a throat, and how it scalds bare skin, 0 to 1.
    pub hides: f32, pub chokes: f32, pub scalds: f32,
    /// Seconds a full tile of it burns when a flame gets to it, all of it at once. 0: it does not.
    pub fuel: f32,
    pub rgb: [u8; 3],
}

/// What warmth does to a stuff, in degrees of the thermometer. A grain on a body counts them in steps: see `degrees`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warmth {
    /// How warm it is when it comes.
    pub comes: f32,
    /// The share of the gap to what is about it that it closes in a second. 0: it holds none, and is either cold or alight.
    pub takes: f32,
    /// The same for the gap to the grain beside it.
    pub passes: f32,
    /// Above this it is that instead, and below this that: as much of it as there was.
    pub melts: Option<(f32, Stuff)>, pub freezes: Option<(f32, Stuff)>,
    /// Held over so many degrees it is that instead after so many seconds, from cold, and stays so whatever comes.
    pub bakes: Option<(f32, f32, Stuff)>,
    /// What is hotter than this goes into it with steam.
    pub boils: Option<f32>,
}
/// The air down there.
pub const AIR: f32 = 12.;
const PLAIN: Warmth = Warmth { comes: AIR, takes: 0., passes: 0., melts: None, freezes: None, bakes: None, boils: None };
const fn holds(takes: f32, passes: f32) -> Warmth { Warmth { takes, passes, ..PLAIN } }

/// A grain on a body says how hot it is in steps of 4 degrees above the air. Up to `ALIGHT` that is all it is: as hot as a fire
/// makes things that do not burn. Above it, it burns by itself, and only what has `tinder` ever does.
pub const ALIGHT: u8 = 200;
/// From here on it is as good as open fire to whatever it touches.
pub const SEARING: u8 = 80;
/// And from here on it can be seen to be hot.
pub const SHINES: u8 = 100;
pub fn degrees(heat: u8) -> f32 { AIR + heat as f32 * 4. }
/// What it is to whatever it touches: anything hot enough is fire.
pub fn acts(s: Stuff, heat: u8) -> Stuff { if heat >= SEARING { Stuff::Ember } else { s } }
/// What a colour is when it is this hot, dull red to orange, and how much light it gives, 0 to 255. `grain.wgsl` says the same.
pub fn shines(rgb: [u8; 3], heat: u8) -> Option<([u8; 3], u8)> {
    let k = heat.smaller(ALIGHT).checked_sub(SHINES)? as f32 / (ALIGHT - SHINES) as f32;
    let (a, b, u) = if k < 0.5 { ([96., 22., 16.], [204., 52., 18.], k * 2.) } else { ([204., 52., 18.], [255., 136., 40.], k * 2. - 1.) };
    // Its own light and dark still show in it.
    let lit = (0.3 + 1.4 * rgb.iter().map(|c| *c as f32).sum::<f32>() / 765.).smaller(1.1);
    Some((std::array::from_fn(|i| { let (was, hot) = (rgb[i] as f32, (a[i] + (b[i] - a[i]) * u) * lit); (was + (hot - was) * (0.4 + 0.6 * k)) as u8 }), (20. + 80. * k) as u8))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub name: &'static str,
    /// What a grain of it, worn or built with, costs an edge and a ball, where bare flesh costs 1. Never less than 1.
    pub edge: f32, pub ball: f32,
    /// A blow that would do this much harm to flesh cracks it, whatever it is dealt with, and costs a quarter. 0: it does not crack.
    pub cracks: i32,
    /// How readily it takes fire from beside it, 0 to 1; 0 never burns.
    pub tinder: f32,
    /// How it shines, 0 to 15.
    pub gloss: u8,
    /// Its light when it is a free grain, 0 to 255.
    pub glow: u8,
    /// Seconds a splinter of it goes on shining after it broke off: what light was in it runs out. 0: there was none.
    pub gleams: f32,
    pub flow: Option<Flow>,
    pub warmth: Warmth,
    pub grows: Option<Grows>,
    /// How much of its light it keeps for when somebody is near, 0 to 1.
    pub stirs: f32,
    /// What it is in the air, if it can be.
    pub airs: Option<Airs>,
}

impl Row {
    /// The light of a free grain of it, 0 to 255, `t` seconds after it came to rest or, in the air, after it broke off.
    pub fn gleam(&self, t: f32) -> u8 { if self.gleams > 0. { self.glow.larger((GLEAM * (1. - t / self.gleams).clamp(0., 1.)) as u8) } else { self.glow } }
}
/// How brightly a splinter gleams at first, 0 to 255: less than ether does.
const GLEAM: f32 = 150.;

const fn dry(name: &'static str, edge: f32, ball: f32, tinder: f32, gloss: u8) -> Row { Row { name, edge, ball, cracks: 0, tinder, gloss, glow: 0, gleams: 0., flow: None, warmth: PLAIN, grows: None, stirs: 0., airs: None } }
const fn wet(name: &'static str, tinder: f32, gloss: u8, glow: u8, flow: Flow) -> Row { Row { name, edge: 1., ball: 1., cracks: 0, tinder, gloss, glow, gleams: 0., flow: Some(flow), warmth: PLAIN, grows: None, stirs: 0., airs: None } }

impl Stuff {
    /// What it does with light that falls on it: more than 0 lets it through and draws it together, less throws it back as a
    /// mirror does. Iron would, if any here were ever without rust.
    pub const fn gathers(self) -> f32 { match self { Stuff::Gem => 1., Stuff::Ice => 0.7, Stuff::Gold => -0.8, _ => 0. } }
    pub const ALL: [Stuff; 48] = { use Stuff::*; [Bone, Iron, Flesh, Cloth, Wood, Stone, Gold, Gem, Ember, Ether, Ash, Water, Blood, Oil, Tallow, Slag, Bile, Ice, Creeper, Fungus,
        Clinker, Leaf,
        Venom,
        Balm,
        Damp,
        Wilful,
        Lode,
        Void,
        Glimmer,
        Lightstone,
        Bark,
        Sap,
        Sand, Gravel, Earth,
        Stuff::Clay,
        Stuff::Brick,
        Stuff::Lime,
        Stuff::Quicklime,
        Stuff::Quicksilver,
        Flint, Limestone, Sandstone, Slate, Coal, Granite, Fireglass, Petal,
    ] };
    /// What the rules read: the row as it is written here, or as the lab would have it (`trial`).
    #[inline]
    pub fn row(self) -> &'static Row { crate::trial::row(self).unwrap_or(self.written()) }
    pub const fn written(self) -> &'static Row {
        match self {
            Stuff::Bone => const { &dry("bone", 1.2, 1.4, 0.35, 1) },
            Stuff::Iron => const { &Row { warmth: holds(0.35, 3.), ..dry("iron", 4., 2.2, 0., 7) } },
            Stuff::Flesh => const { &dry("flesh", 1., 1., 0.5, 0) },
            Stuff::Cloth => const { &dry("cloth", 1., 1., 1., 0) },
            Stuff::Wood => const { &dry("wood", 1.3, 1., 0.6, 0) },
            Stuff::Stone => const { &Row { cracks: 4, warmth: holds(0.12, 0.3), airs: Some(Airs { name: "stone dust", rises: 0., lasts: 5., spreads: 1.2, hides: 0.9, chokes: 0.3, scalds: 0., fuel: 0., rgb: [150, 143, 132] }), ..dry("stone", 9., 6., 0., 1) } },
            Stuff::Gold => const { &Row { warmth: holds(0.45, 4.), ..dry("gold", 2.5, 2., 0., 11) } },
            Stuff::Gem => const { &Row { cracks: 4, gleams: 14., warmth: holds(0.05, 0.6), ..dry("gemstone", 12., 8., 0., 14) } },
            Stuff::Ember => const { &Row { glow: 0, warmth: Warmth { comes: 900., ..PLAIN }, ..dry("ember", 1., 1., 0., 0) } },
            Stuff::Ether => const { &Row { glow: 170, ..dry("ether", 1., 1., 0., 6) } },
            Stuff::Ash => const { &Row { airs: Some(Airs { name: "smoke", rises: 1., lasts: 9., spreads: 1.6, hides: 0.8, chokes: 0.4, scalds: 0., fuel: 0., rgb: [66, 58, 54] }), ..dry("ash", 1., 1., 0., 0) } },
            Stuff::Water => const { &Row { airs: Some(Airs { name: "steam", rises: 0.7, lasts: 3.5, spreads: 2.4, hides: 1., chokes: 0., scalds: 0.5, fuel: 0., rgb: [176, 186, 190] }), warmth: Warmth { freezes: Some((0., Stuff::Ice)), boils: Some(100.), ..holds(0.03, 0.) }, ..wet("water", 0., 14, 0, Flow { lasts: 45., stands: 0.35, fuel: 0., rgb: [38, 62, 74] }) } },
            Stuff::Blood => const { &wet("blood", 0., 10, 0, Flow { lasts: 60., stands: 0.6, fuel: 0., rgb: [92, 14, 20] }) },
            Stuff::Oil => const { &wet("lamp oil", 1., 13, 0, Flow { lasts: 180., stands: 0.4, fuel: 6., rgb: [58, 44, 18] }) },
            Stuff::Tallow => const { &wet("tallow", 0.9, 5, 0, Flow { lasts: 120., stands: 0.9, fuel: 4., rgb: [176, 160, 112] }) },
            Stuff::Slag => const { &Row { warmth: Warmth { comes: 1200., ..PLAIN }, ..wet("slag", 0., 3, 235, Flow { lasts: 9., stands: 1., fuel: 0., rgb: [255, 112, 28] }) } },
            Stuff::Bile => const { &wet("bile", 0., 11, 60, Flow { lasts: 25., stands: 0.5, fuel: 0., rgb: [122, 168, 38] }) },
            // It does not dry: it melts, and then that does. Nor does it stand deeper than the water it was.
            Stuff::Ice => const { &Row { edge: 1.5, warmth: Warmth { comes: -30., melts: Some((0., Stuff::Water)), ..holds(0.03, 0.) }, ..wet("ice", 0., 12, 0, Flow { lasts: f32::INFINITY, stands: 0.35, fuel: 0., rgb: [138, 176, 194] }) } },
            Stuff::Creeper => const { &Row { grows: Some(Grows { fuel: 2.6, hush: 0.6, light: 0, holds: false, rgb: [58, 92, 38] }), ..dry("creeper", 1., 1., 1., 0) } },
            Stuff::Fungus => const { &Row { airs: Some(Airs { name: "spores", rises: 0.4, lasts: 6., spreads: 0.8, hides: 0.3, chokes: 1., scalds: 0., fuel: 1.2, rgb: [196, 150, 110] }), grows: Some(Grows { fuel: 2., hush: 0., light: 120, holds: true, rgb: [96, 190, 168] }), ..dry("fungus", 1., 1., 0.7, 0) } },
            Stuff::Venom => const { &Row { airs: Some(Airs { name: "poison fumes", rises: 0.4, lasts: 7., spreads: 1., hides: 0.4, chokes: 0.3, scalds: 0., fuel: 0., rgb: [128, 64, 160] }), ..wet("poison", 0.4, 12, 40, Flow { lasts: 70., stands: 0.4, fuel: 2.5, rgb: [116, 52, 150] }) } },
            Stuff::Balm => const { &wet("balm", 0., 10, 90, Flow { lasts: 90., stands: 0.6, fuel: 0., rgb: [236, 150, 170] }) },
            Stuff::Damp => const { &Row { airs: Some(Airs { name: "foul air", rises: 0., lasts: 90., spreads: 0.5, hides: 0.3, chokes: 0.5, scalds: 0., fuel: 1.6, rgb: [122, 128, 84] }), ..dry("foul air", 1., 1., 1., 0) } },
            Stuff::Wilful => const { &Row { warmth: holds(0.5, 3.), ..dry("wilful iron", 4., 2.2, 0., 8) } },
            Stuff::Lode => const { &Row { glow: 30, warmth: holds(0.05, 0.3), ..dry("lodestone", 9., 6., 0., 3) } },
            Stuff::Void => const { &wet("void", 0., 0, 0, Flow { lasts: 20., stands: 1., fuel: 0., rgb: [10, 5, 18] }) },
            // Slag that has gone hard. It bears a foot, and nothing runs over it.
            Stuff::Clinker => const { &Row { edge: 9., ball: 6., ..wet("clinker", 0., 1, 0, Flow { lasts: 900., stands: 1., fuel: 0., rgb: [62, 54, 56] }) } },
            // These do not dry away. They lie in heaps, and run only where one is steeper than they rest.
            Stuff::Sand => const { &Row { edge: 3., ball: 3., warmth: holds(0.08, 0.3), ..wet("sand", 0., 2, 0, Flow { lasts: f32::INFINITY, stands: 1., fuel: 0., rgb: [186, 154, 98] }) } },
            Stuff::Gravel => const { &Row { edge: 6., ball: 4., warmth: holds(0.1, 0.3), ..wet("gravel", 0., 1, 0, Flow { lasts: f32::INFINITY, stands: 1., fuel: 0., rgb: [112, 108, 112] }) } },
            Stuff::Earth => const { &Row { edge: 2., ball: 3., ..wet("earth", 0., 0, 0, Flow { lasts: f32::INFINITY, stands: 1., fuel: 0., rgb: [84, 58, 38] }) } },
            Stuff::Leaf => const { &dry("leaf", 1., 1., 0.9, 1) },
            Stuff::Glimmer => const { &Row { glow: 150, stirs: 0.75, ..dry("glimmer", 1., 1., 0.4, 2) } },
            // Which way it falls is in what it bears: see `breaks`. For the rest it is a stone, and a soft one.
            Stuff::Petal => const { &dry("petal", 1., 1., 0.9, 2) },
            Stuff::Fireglass => const { &Row { glow: 30, warmth: holds(0.05, 0.6), ..dry("fireglass", 6., 2., 0., 8) } },
            Stuff::Lightstone => const { &Row { cracks: 4, glow: 12, warmth: holds(0.12, 0.3), ..dry("light stone", 6., 4., 0., 3) } },
            Stuff::Bark => const { &dry("bark", 1.6, 1.2, 0.4, 0) },
            // It creeps, and is long in drying.
            Stuff::Sap => const { &wet("sap", 0.6, 13, 0, Flow { lasts: 150., stands: 0.8, fuel: 3., rgb: [168, 104, 30] }) },
            // Fine soil that water neither leaves nor gets through. It gives to a hand as long as it is damp.
            Stuff::Clay => const { &Row { edge: 1.5, ball: 2.5, warmth: Warmth { bakes: Some((600., 40., Stuff::Brick)), ..PLAIN }, ..wet("clay", 0., 3, 0, Flow { lasts: f32::INFINITY, stands: 1., fuel: 0., rgb: [128, 98, 82] }) } },
            // Clay out of the kiln: tiles and glaze are this with a skin. It has been through worse than a fire, so none cracks it.
            Stuff::Brick => const { &Row { cracks: 3, warmth: holds(0.12, 0.2), ..dry("brick", 7., 5., 0., 1) } },
            // What mortar and plaster are, and chalky rock.
            Stuff::Lime => const { &Row { cracks: 2, warmth: Warmth { bakes: Some((900., 60., Stuff::Quicklime)), ..holds(0.12, 0.2) }, ..dry("lime", 3., 3., 0., 0) } },
            // Lime that has been through a long fire: the whitest thing down there, and dry. What wets it, it boils.
            Stuff::Quicklime => const { &Row { edge: 2., ball: 2., warmth: holds(0.08, 0.3), ..wet("quicklime", 0., 0, 0, Flow { lasts: f32::INFINITY, stands: 1., fuel: 0., rgb: [212, 209, 198] }) } },
            // A metal that runs, faster than water and under everything else that does. It never dries, and shows whoever bends over it.
            Stuff::Quicksilver => const { &wet("quicksilver", 0., 15, 0, Flow { lasts: f32::INFINITY, stands: 0.25, fuel: 0., rgb: [176, 184, 196] }) },
            // What the ground is. Struck, it cracks as stone does; and what is as hard as iron or harder gives a spark.
            Stuff::Flint => const { &Row { cracks: 4, warmth: holds(0.12, 0.3), ..dry("flint", 12., 8., 0., 6) } },
            Stuff::Limestone => const { &Row { cracks: 4, warmth: Warmth { bakes: Some((900., 90., Stuff::Quicklime)), ..holds(0.12, 0.3) },
                flow: Some(Flow { lasts: f32::INFINITY, stands: 1., fuel: 0., rgb: [158, 154, 140] }), ..dry("limestone", 9., 6., 0., 2) } },
            Stuff::Sandstone => const { &Row { cracks: 4, warmth: holds(0.1, 0.3), ..dry("sandstone", 6., 5., 0., 1) } },
            Stuff::Slate => const { &Row { cracks: 4, warmth: holds(0.12, 0.3), ..dry("slate", 6., 4., 0., 4) } },
            // It is long in burning, longer than oil by fifteen times, and a heap of it goes on when everything about it is ash.
            Stuff::Coal => const { &Row { edge: 2., ball: 2., cracks: 3, ..wet("coal", 0.25, 8, 0, Flow { lasts: f32::INFINITY, stands: 1., fuel: 90., rgb: [26, 25, 28] }) } },
            Stuff::Granite => const { &Row { cracks: 4, warmth: holds(0.1, 0.4), ..dry("granite", 12., 8., 0., 5) } },
        }
    }
}

/// What a stuff makes of a blade it is bound to the edge of. The bare blade is 1 throughout, and every row is plainly better
/// than that at something: to bind one costs a walk to a forge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hone {
    /// How well it bites what is worn or built; and how much more harm it does.
    pub bite: f32, pub cuts: i32,
    /// Its weight: how long it takes to come back, and how far it throws.
    pub heft: f32,
    /// How fast it goes.
    pub chips: f32,
    /// It meets armour as a hammer does, and pays what a ball would.
    pub blunt: bool,
    /// All of it goes at once on anything as hard as iron.
    pub shatters: bool,
    /// In a word or two; and its colour by itself.
    pub says: &'static str, pub rgb: [u8; 3],
}
impl Stuff {
    /// None for what makes no edge. Whatever has one here can be gathered, kept and bound.
    pub const fn hone(self) -> Option<&'static Hone> {
        const IRON: Hone = Hone { bite: 1., cuts: 0, heft: 1., chips: 1., blunt: false, shatters: false, says: "", rgb: [172, 180, 192] };
        Some(match self {
            Stuff::Iron => const { &Hone { bite: 1.3, heft: 0.9, chips: 0.6, says: "fresh ground, and lasts", ..IRON } },
            Stuff::Bone => const { &Hone { bite: 0.8, heft: 0.6, chips: 1.6, says: "light and quick, and chips", rgb: [222, 210, 178], ..IRON } },
            Stuff::Wood => const { &Hone { bite: 0.7, heft: 0.7, chips: 1.4, says: "quick but soft, and burns long", rgb: [134, 88, 48], ..IRON } },
            Stuff::Stone => const { &Hone { cuts: 1, heft: 1.2, chips: 0.8, blunt: true, says: "slow, hits hard, breaks plate", rgb: [112, 106, 102], ..IRON } },
            Stuff::Gem => const { &Hone { bite: 2.5, cuts: 2, chips: 1.2, shatters: true, says: "very sharp, and shatters", rgb: [96, 224, 240], ..IRON } },
            Stuff::Fireglass => const { &Hone { bite: 1.6, cuts: 1, heft: 0.9, chips: 6., says: "deeper than iron, and soon gone", rgb: [88, 196, 170], ..IRON } },
            Stuff::Lightstone => const { &Hone { bite: 0.7, heft: 0.45, chips: 1.6, says: "weighs less than nothing", rgb: [150, 190, 212], ..IRON } },
            Stuff::Brick => const { &Hone { cuts: 1, heft: 1.15, chips: 1.3, blunt: true, says: "hits hard, and crumbles", rgb: [128, 78, 62], ..IRON } },
            _ => return None,
        })
    }
    /// What somebody who builds or binds with it makes up with when there is not enough of it: the two are laid alike.
    pub const fn made_up(self) -> Option<Stuff> { match self { Stuff::Stone => Some(Stuff::Brick), Stuff::Brick => Some(Stuff::Stone), _ => None } }
}

impl Stuff {
    /// The colour of a lump of it, where it has one of its own.
    pub fn rgb(self) -> Option<[u8; 3]> {
        match self {
            Stuff::Lime => Some([222, 220, 206]),
            Stuff::Gold => Some([210, 161, 67]),
            Stuff::Flint => Some([58, 56, 60]), Stuff::Limestone => Some([158, 154, 140]), Stuff::Sandstone => Some([170, 120, 78]),
            Stuff::Slate => Some([66, 70, 82]), Stuff::Coal => Some([26, 25, 28]), Stuff::Granite => Some([136, 124, 122]),
            _ => { let r = self.row(); self.hone().map(|h| h.rgb).or(r.flow.map(|f| f.rgb)).or(r.grows.map(|g| g.rgb)) }
        }
    }
}

/// What comes of two stuffs meeting. Open fire goes by `Ember`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meet {
    /// Both are spent: the fire is out, and there is steam.
    Quench,
    /// The first takes fire.
    Light,
    /// The first goes hard, as this, with steam.
    Set(Stuff),
    /// The second is eaten away by the first.
    Eat,
    /// The first, if it is hot, is cold at once, with steam, and brittle for a while.
    Temper,
    /// The first, hot but no longer glowing, cools slowly in the second and comes out tough.
    Toughen,
    /// The first melts: into what, its row says.
    Melt,
    /// The first grows where the second is.
    Feed,
    /// The first gets into the second, and goes on harming it.
    Sicken,
    /// The first closes what has been done to the second.
    Mend,
    /// Both are spent, and nothing is left of the harm.
    Cure,
    /// The first goes off, all of it at once.
    Flash,
    /// The first, warmed, goes back to the shape it was made in.
    Wake,
    /// The first draws the second to it from afar.
    Draw,
    /// The first lies on the second and spreads over all of it, and keeps the air from it.
    Float,
    /// The first goes through all of the second: that is still there, and is as bad as the first.
    Foul,
    /// The first lies on the second and keeps the air from it, and is as it was.
    Smother,
    /// The first grows as hot as a fire where the second wets it, boils that away, and is this from then on.
    Slake(Stuff),
}
impl Meet {
    /// What comes of it, as a sentence about any two stuffs: a new row needs no words of its own, and a new way of meeting
    /// has to bring its sentence here. The handbook, the lessons and the lab's page of reasons all say this one.
    pub fn says(self, a: Stuff, b: Stuff) -> String {
        let (burns, flame) = (a.row().tinder > 0., b == Stuff::Ember);
        let (a, b) = (name(a), name(b));
        let mut s = match self {
            Meet::Quench => format!("{a} puts out {b}."),
            Meet::Light => if flame { format!("{a} takes {b}.") } else { format!("{a} takes fire from {b}.") },
            Meet::Set(into) => format!("{a} sets hard in {b}, as {}.", name(into)),
            Meet::Eat => format!("{a} eats {b}."),
            Meet::Temper => format!("{a}, hot, goes cold and brittle in {b}."),
            Meet::Toughen => format!("{a}, hot but dark, goes tough in {b}."),
            Meet::Melt => format!("{a} melts by {b}."),
            Meet::Feed => format!("{a} grows on {b}."),
            Meet::Sicken => format!("{a} gets into {b} and keeps on hurting it."),
            Meet::Mend => format!("{a} closes wounds in {b}."),
            Meet::Cure => format!("{a} undoes {b}, and both are used up."),
            Meet::Flash => format!("{a} goes off in {b}, all of it at once."),
            Meet::Wake => format!("{a}, warmed by {b}, goes back to the shape it was made in."),
            Meet::Draw => format!("{a} pulls {b} to itself from afar."),
            Meet::Float => format!("{a} floats on {b}{}.", if burns { ", and still burns there" } else { "" }),
            Meet::Foul => format!("{a} spreads through {b} and fouls it."),
            Meet::Smother => format!("{a} thrown on {b} smothers it."),
            Meet::Slake(into) => format!("{a} burns hot in {b}, and is {} then.", name(into)),
        };
        if let Some(c) = s.get_mut(..1) { c.make_ascii_uppercase(); }
        s
    }
}
/// What people call a stuff. Open fire goes by `Ember` in the tables, and by its own name everywhere else.
pub fn name(s: Stuff) -> &'static str { if s == Stuff::Ember { "fire" } else { s.row().name } }
/// How many stuffs there may be: sets of them are kept as a bit each in a `u128`. There may be any number of meetings.
pub const MOST: usize = 128;
/// Two stuffs that do something to each other, as their row in `MEETINGS` has them: the one it is about first. Whoever keeps what has
/// been seen keeps this, so a new row changes nothing about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Pair(pub Stuff, pub Stuff);
impl Pair {
    /// All there are, in the order of the table.
    pub fn all() -> impl Iterator<Item = Pair> { MEETINGS.into_iter().map(|m| Pair(m.0, m.1)) }
    /// The two that touch, whichever is named first. None: they leave each other alone.
    pub fn met(a: Stuff, b: Stuff) -> Option<Pair> { MET[a as usize][b as usize].map(|(_, first)| if first { Pair(a, b) } else { Pair(b, a) }) }
    /// What the first does with the second. None: the table has no such row.
    pub fn how(self) -> Option<Meet> { MET[self.0 as usize][self.1 as usize].filter(|m| m.1).map(|m| m.0) }
    /// Its own number, which stays: a new stuff goes behind all the others.
    pub const fn number(self) -> u16 { (self.0 as u16) << 8 | self.1 as u16 }
    pub fn of(number: u16) -> Option<Pair> { Some(Pair(*Stuff::ALL.get(number as usize >> 8)?, *Stuff::ALL.get(number as usize & 255)?)) }
    /// The one that stood at a place of the table when saves went by places; and back.
    pub fn placed(n: usize) -> Option<Pair> { Pair::all().take(PLACED).nth(n) }
    pub fn place(self) -> Option<usize> { Pair::all().take(PLACED).position(|p| p == self) }
}
/// So many rows there were while a save, or a mark on a tape, knew them by their places. They stay the first of `MEETINGS`, in their
/// order, and what is new goes behind them; otherwise such a save gives only the start of its floor.
pub const PLACED: usize = 50;
/// A set of them, each once and by their numbers, so that it is the same on every machine however it came about.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Pairs(Vec<Pair>);
impl Pairs {
    pub fn has(&self, p: Pair) -> bool { self.at(p).is_ok() }
    /// True when it was not in it yet.
    pub fn add(&mut self, p: Pair) -> bool { let at = self.at(p); if let Err(i) = at { self.0.insert(i, p); } at.is_err() }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn list(&self) -> &[Pair] { &self.0 }
    fn at(&self, p: Pair) -> Result<usize, usize> { self.0.binary_search_by_key(&p.number(), |q| q.number()) }
}
impl FromIterator<Pair> for Pairs {
    fn from_iter<I: IntoIterator<Item = Pair>>(all: I) -> Pairs { let mut s = Pairs::default(); for p in all { s.add(p); } s }
}
/// A row of `MEETINGS`, as a sentence. Nothing, where there is none.
pub fn fact(p: Pair) -> String { p.how().map_or(String::new(), |how| how.says(p.0, p.1)) }
/// The whole of the chemistry. Either order may be asked for; the answer is told from the side of the row.
pub const MEETINGS: [(Stuff, Stuff, Meet); 93] = {
    use Stuff::*;
    [
        (Water, Ember, Meet::Quench),
        (Oil, Ember, Meet::Light),
        (Tallow, Ember, Meet::Light),
        (Slag, Water, Meet::Set(Stone)),
        (Slag, Blood, Meet::Set(Stone)),
        (Bile, Iron, Meet::Eat),
        (Iron, Water, Meet::Temper),
        (Ice, Ember, Meet::Melt),
        (Slag, Ice, Meet::Set(Stone)),
        (Creeper, Water, Meet::Feed),
        (Fungus, Blood, Meet::Feed),
        (Fungus, Tallow, Meet::Feed),
        (Fungus, Flesh, Meet::Feed),
        (Fungus, Bone, Meet::Feed),
        (Creeper, Ember, Meet::Light),
        (Fungus, Ember, Meet::Light),
        (Bile, Creeper, Meet::Eat),
        (Bile, Fungus, Meet::Eat),
        (Venom, Ember, Meet::Light),
        (Venom, Flesh, Meet::Sicken),
        (Balm, Flesh, Meet::Mend),
        (Balm, Venom, Meet::Cure),
        (Stone, Water, Meet::Temper),
        (Oil, Water, Meet::Float),
        (Tallow, Water, Meet::Float),
        (Oil, Blood, Meet::Float),
        (Bile, Water, Meet::Foul),
        (Blood, Water, Meet::Foul),
        (Venom, Water, Meet::Foul),
        (Venom, Blood, Meet::Foul),
        (Iron, Oil, Meet::Toughen),
        (Iron, Tallow, Meet::Toughen),
        (Damp, Ember, Meet::Flash),
        (Lightstone, Water, Meet::Temper),
        // Old boards, in the damp.
        (Fungus, Wood, Meet::Feed),
        (Sap, Ember, Meet::Light),
        (Sand, Ember, Meet::Smother),
        (Gravel, Ember, Meet::Smother),
        (Earth, Ember, Meet::Smother),
        (Clay, Ember, Meet::Smother),
        (Quicklime, Ember, Meet::Smother),
        (Quicklime, Water, Meet::Slake(Lime)),
        (Quicklime, Blood, Meet::Slake(Lime)),
        (Quicksilver, Gold, Meet::Eat),
        (Water, Quicksilver, Meet::Float),
        (Blood, Quicksilver, Meet::Float),
        (Oil, Quicksilver, Meet::Float),
        (Tallow, Quicksilver, Meet::Float),
        (Coal, Ember, Meet::Light),
        (Bile, Limestone, Meet::Eat),
        (Leaf, Ember, Meet::Light),
        (Petal, Ember, Meet::Light),
        (Bark, Ember, Meet::Light),
        (Glimmer, Ember, Meet::Light),
        // Slag is as hot as a fire, and lights what a fire lights.
        (Oil, Slag, Meet::Light),
        (Tallow, Slag, Meet::Light),
        (Creeper, Slag, Meet::Light),
        (Fungus, Slag, Meet::Light),
        (Leaf, Slag, Meet::Light),
        (Petal, Slag, Meet::Light),
        (Bark, Slag, Meet::Light),
        (Sap, Slag, Meet::Light),
        (Coal, Slag, Meet::Light),
        (Venom, Slag, Meet::Light),
        (Glimmer, Slag, Meet::Light),
        (Damp, Slag, Meet::Flash),
        // What is hot and cannot give cracks in water, whatever it was cut or burnt out of.
        (Brick, Water, Meet::Temper),
        (Lime, Water, Meet::Temper),
        (Flint, Water, Meet::Temper),
        (Sandstone, Water, Meet::Temper),
        (Slate, Water, Meet::Temper),
        (Granite, Water, Meet::Temper),
        (Fireglass, Water, Meet::Temper),
        // The lighter lies on the heavier.
        (Oil, Bile, Meet::Float),
        (Oil, Venom, Meet::Float),
        (Oil, Balm, Meet::Float),
        (Tallow, Blood, Meet::Float),
        (Tallow, Bile, Meet::Float),
        (Tallow, Venom, Meet::Float),
        (Tallow, Balm, Meet::Float),
        (Bile, Quicksilver, Meet::Float),
        (Venom, Quicksilver, Meet::Float),
        (Balm, Quicksilver, Meet::Float),
        (Sap, Quicksilver, Meet::Float),
        (Bile, Blood, Meet::Foul),
        (Bile, Balm, Meet::Foul),
        (Blood, Balm, Meet::Foul),
        // They are mostly water, and do what water does.
        (Blood, Ember, Meet::Quench),
        (Bile, Ember, Meet::Quench),
        (Slag, Bile, Meet::Set(Stone)),
        (Quicklime, Bile, Meet::Slake(Lime)),
        (Limestone, Ember, Meet::Smother),
        (Bile, Lime, Meet::Eat),
    ]
};
/// What `meet` answers for any two, by their places in `Stuff::ALL`: looked up, as some rooms ask a million times while they are made.
pub(crate) type Met = [[Option<(Meet, bool)>; Stuff::ALL.len()]; Stuff::ALL.len()];
/// The table of a list of meetings. Of two rows about the same pair the first counts.
pub(crate) const fn tabled(list: &[(Stuff, Stuff, Meet)]) -> Met {
    let (mut t, mut i): (Met, _) = ([[None; Stuff::ALL.len()]; Stuff::ALL.len()], 0);
    while i < list.len() {
        let (a, b, m) = list[i];
        let (a, b) = (a as usize, b as usize);
        if t[a][b].is_none() { t[b][a] = Some((m, false)); t[a][b] = Some((m, true)); }
        i += 1;
    }
    t
}
pub(crate) static MET: Met = tabled(&MEETINGS);
/// What happens where `a` and `b` touch, and whether `a` is the one the row is about.
#[inline]
pub fn meet(a: Stuff, b: Stuff) -> Option<(Meet, bool)> { crate::trial::table()[a as usize][b as usize] }
/// Whether the first eats the second away; and whether there is anything it eats.
pub fn eats(a: Stuff, b: Stuff) -> bool { meet(a, b) == Some((Meet::Eat, true)) }
pub fn devours(s: Stuff) -> bool { crate::trial::meetings().iter().any(|m| m.0 == s && m.2 == Meet::Eat) }
/// Whether a charge runs through it.
pub fn carries(s: Stuff) -> bool { matches!(s, Stuff::Water | Stuff::Quicksilver | Stuff::Blood | Stuff::Bile
    | Stuff::Venom | Stuff::Balm) }
/// Whether a charge out of the air goes to it before anything else: lightning, and what hangs in the north by night.
pub fn draws(s: Stuff) -> bool { matches!(s, Stuff::Iron) }
/// How much of its footing a foot has on it, whoever's foot it is: how soon it is as fast as it would be, and how soon it stands. 1 is dry stone.
pub const fn grip(s: Stuff) -> f32 {
    match s {
        Stuff::Oil | Stuff::Tallow | Stuff::Ice => 0.16,
        Stuff::Stone | Stuff::Lime | Stuff::Brick | Stuff::Lightstone | Stuff::Clinker | Stuff::Wood | Stuff::Bone | Stuff::Iron | Stuff::Gold | Stuff::Gem | Stuff::Fireglass => 1.,
        Stuff::Flint | Stuff::Limestone | Stuff::Sandstone | Stuff::Slate | Stuff::Coal | Stuff::Granite => 1.,
        Stuff::Cloth | Stuff::Flesh | Stuff::Ash | Stuff::Ember | Stuff::Creeper | Stuff::Fungus | Stuff::Leaf | Stuff::Petal | Stuff::Glimmer => 1.,
        Stuff::Water | Stuff::Blood | Stuff::Bile | Stuff::Slag | Stuff::Ether => 1.,
        // It rolls away from under a foot.
        Stuff::Quicksilver => 0.5,
        // Bark is rough, and sap sticks.
        Stuff::Bark | Stuff::Sap => 1.,
        // A salve: it gives a little.
        Stuff::Balm => 0.6,
        Stuff::Venom | Stuff::Damp | Stuff::Wilful | Stuff::Lode | Stuff::Void => 1.,
        // It gives under a foot, but nobody goes over on it.
        Stuff::Sand | Stuff::Quicklime | Stuff::Gravel | Stuff::Earth | Stuff::Clay => 1.,
    }
}
/// The same when a heap of it is wet through: nobody stands fast on wet clay.
pub fn grip_wet(s: Stuff) -> f32 { if s == Stuff::Clay { 0.5 } else { grip(s) } }
/// How far it is from holding a foot, beside oil: 0 where one stands fast.
pub fn slides(s: Stuff) -> f32 { (1. - grip(s)) / (1. - grip(Stuff::Oil)) }
/// Whether a foot slides on it.
pub fn slick(s: Stuff) -> bool { grip(s) < 1. }
/// Whether the first comes to lie on the second when both run.
pub fn rides(a: Stuff, b: Stuff) -> bool { matches!(meet(a, b), Some((Meet::Float | Meet::Foul, true))) }
/// How many cells of floor (a quarter of a tile) it runs in a second where the floor falls away. 0: it lies where it is.
pub fn runs(s: Stuff) -> f32 { s.goes().runs }
/// How fast it takes the heat out of what is put into it, 0 to 1. Fast makes iron hard and slowly makes it tough: see `temper`.
pub fn quenches(s: Stuff) -> f32 { s.goes().quenches }
/// How steeply a heap of it lies, in tiles up for a tile along, before more of it slides off. Nothing: it does not heap.
pub fn rests(s: Stuff) -> Option<f32> { s.goes().rests }
/// Whether what lies of it in a cell stands up from the floor: what heaps, and what is hard and stays where it was baked.
pub fn stands_up(s: Stuff) -> bool { let r = s.row(); rests(s).is_some() || r.flow.is_none() && r.grows.is_none() }
/// Whether a heap of it is broken pieces the size of a fist and the dust of them, and not grains.
pub fn lumpy(s: Stuff) -> bool { s.goes().lumpy }
/// Whether it breaks when what lies over it is struck hard, though nothing has touched it.
pub fn brittle(s: Stuff) -> bool { use crate::breaks::Breaks::*; matches!(s.breaks(), Blocks | Shatters) }
/// What lies there when it has come down in crumbs. None: it does not lie in heaps.
pub fn crumbles(s: Stuff) -> Option<Stuff> { if rests(s).is_some() { Some(s) } else { s.goes().crumbs.or(brittle(s).then_some(Stuff::Gravel)) } }
/// How much of the weight of a blow a grain of it takes up, 0 to 1: what is soft gives, and what is hard hands it on. An edge
/// goes through it as through flesh.
pub fn soaks(s: Stuff) -> f32 { s.goes().gives }
/// How steeply it rests when it is wet through, of how it does dry: earth runs, sand holds together, clay is butter, and gravel lets water by.
pub fn slumps(s: Stuff) -> f32 { s.goes().slumps }
/// As what it goes up over a fire, a little at a time: what burns as its own air, and what does not burn as somebody else's.
pub fn fumes(s: Stuff) -> Option<Stuff> { if s == Stuff::Quicksilver { return Some(Stuff::Venom); } (s.row().airs.is_some() && s.row().flow.is_some_and(|f| f.fuel > 0.)).then_some(s) }
/// The same when water stands in it up to its top and nothing in it lies on anything else: sand lies nearly level.
pub fn drowns(s: Stuff) -> f32 { s.goes().drowns }
/// How many times as hard as iron it has to be for iron to come off worse.
const SCRATCHES: f32 = 2.5;
fn harder(s: Stuff) -> bool { s.row().edge >= SCRATCHES * Stuff::Iron.row().edge }
/// Whether iron that strikes it throws sparks that live long enough to light something: it is much harder, and its splinters are sharp
/// enough to cut some off.
pub fn sparks(s: Stuff) -> bool { harder(s) && s.breaks() == crate::breaks::Breaks::Shatters }
/// Whether a filing of it burns as it flies: a metal that rusts does slowly in one piece what it does at once as dust. One that nothing
/// eats comes off cold.
pub fn fines(s: Stuff) -> bool { s.goes().metal && s.kin().yields }
/// Whether a point turns on it: as hard as that, and it does not go to splinters.
pub fn turns(s: Stuff) -> bool { harder(s) && s.breaks() == crate::breaks::Breaks::Blocks }
/// Whether it comes away in sheets: it goes along a crack all at once, and is a rock, too soft to throw sparks.
pub fn sheets(s: Stuff) -> bool { s.breaks() == crate::breaks::Breaks::Shatters && !harder(s) && s.row().flow.is_none() && s.bears().pressed >= Stuff::Brick.bears().pressed }
/// By how many degrees a fire that eats it is hotter than any other.
pub fn fierce(s: Stuff) -> f32 { s.goes().fierce }
/// Whether it sets light to what it touches.
pub fn sears(s: Stuff) -> bool { s.goes().sears }
/// Whether a charge goes through it dry: metals do that, and whatever carries one in a pool.
pub fn leads(s: Stuff) -> bool { carries(s) || s.goes().metal }
/// Whether it has a grain that runs along it, as a haft needs: struck, it comes away in splinters.
pub fn fibrous(s: Stuff) -> bool { s.breaks() == crate::breaks::Breaks::Splinters }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stuff_has_a_row_of_its_own() {
        // A foot with no hold at all could never leave.
        for s in Stuff::ALL { assert!(grip(s) > 0., "{s:?}"); }
        // The rules keep sets of stuffs in this many bits.
        assert!(Stuff::ALL.len() <= MOST);
        for (i, s) in Stuff::ALL.iter().enumerate() {
            assert_eq!(*s as usize, i, "{s:?} is out of order");
            let r = s.row();
            assert!(r.edge >= 1. && r.ball >= 1. && (0. ..=1.).contains(&r.tinder) && r.gloss < 16, "{s:?}: {r:?}");
            assert!(Stuff::ALL[..i].iter().all(|o| o.row().name != r.name), "two called {}", r.name);
            if let Some(f) = r.flow { assert!(f.lasts > 0. && f.stands > 0. && f.stands <= 1.); assert_eq!(f.fuel > 0., r.tinder > 0., "{s:?} burns or it does not"); }
        }
    }

    #[test]
    fn the_table_says_what_the_list_says() {
        let listed = |a: Stuff, b: Stuff| MEETINGS.iter().find_map(|&(p, q, m)| if (p, q) == (a, b) { Some((m, true)) } else if (p, q) == (b, a) { Some((m, false)) } else { None });
        for a in Stuff::ALL { for b in Stuff::ALL { assert_eq!(meet(a, b), listed(a, b), "{a:?} and {b:?}"); } }
    }

    /// A save has these numbers in it: one that changes takes what somebody has found out for something else.
    #[test]
    fn a_pair_keeps_its_number_and_a_set_its_order() {
        assert_eq!([Pair(Stuff::Water, Stuff::Ember), Pair(Stuff::Oil, Stuff::Ember), Pair(Stuff::Bile, Stuff::Limestone)].map(Pair::number), [2824, 3336, 4137]);
        for p in Pair::all() { assert_eq!((Pair::of(p.number()), Pair::met(p.0, p.1), Pair::met(p.1, p.0)), (Some(p), Some(p), Some(p)), "{p:?}"); assert!(!fact(p).is_empty() && p.how().is_some(), "{p:?}"); }
        assert_eq!((Pair::of(u16::MAX), Pair::met(Stuff::Iron, Stuff::Iron), Pair(Stuff::Ember, Stuff::Water).how()), (None, None, None));
        for n in 0..PLACED { assert_eq!(Pair::placed(n).and_then(Pair::place), Some(n)); }
        assert_eq!(Pair::placed(PLACED), None);
        let (there, mut back) = (Pair::all().collect::<Pairs>(), Pairs::default());
        for p in Pair::all().collect::<Vec<_>>().into_iter().rev() { assert!(!back.has(p) && back.add(p) && !back.add(p) && back.has(p), "{p:?}"); }
        assert_eq!((back.len(), &back), (MEETINGS.len(), &there));
    }

    #[test]
    fn what_heaps_lies_and_does_not_run() {
        for s in Stuff::ALL { let Some(k) = rests(s) else { assert_eq!(slumps(s), 1.); continue }; assert!(k > 0. && slumps(s) > 0. && runs(s) == 0. && s.row().flow.is_some_and(|f| f.stands == 1. && f.lasts == f32::INFINITY), "{s:?}"); }
    }

    #[test]
    fn what_melts_can_freeze_and_nothing_is_lost_by_it() {
        for s in Stuff::ALL {
            let (r, w) = (s.row(), s.row().warmth);
            assert!(w.takes == 0. || r.tinder == 0., "{s:?} grows hot or it burns");
            if let Some((at, into)) = w.melts {
                let Some((under, back)) = into.row().warmth.freezes else { panic!("{into:?} never freezes") };
                assert!(back == s && under <= at && w.comes < at, "{s:?}");
                // It turns where it lies, so there has to be room for it there.
                assert_eq!(into.row().flow.map(|f| f.stands), r.flow.map(|f| f.stands));
                assert_eq!(meet(s, Stuff::Ember), Some((Meet::Melt, true)));
            }
            if let Some((_, into)) = w.freezes { assert!(into.row().warmth.melts.is_some_and(|m| m.1 == s)); }
        }
        for m in MEETINGS { if m.2 == Meet::Temper { assert!(m.0.row().warmth.takes > 0. && m.1.row().warmth.boils.is_some(), "{m:?}"); } }
        assert!(shines([90; 3], SHINES - 1).is_none() && shines([90; 3], SHINES).unwrap().1 < shines([90; 3], ALIGHT).unwrap().1);
        // The hand's own iron is told by its gloss.
        for s in Stuff::ALL { assert_eq!(s.row().gloss == Stuff::Iron.row().gloss, s == Stuff::Iron, "{s:?}"); }
        // `grain.wgsl` knows it by this number.
        assert_eq!(Stuff::Iron.row().gloss, 7);
        const { assert!(SEARING < SHINES && SHINES < ALIGHT) };
    }

    #[test]
    fn what_is_baked_is_hard_and_never_turns_back() {
        let mut n = 0;
        for s in Stuff::ALL { if let Some((at, long, into)) = s.row().warmth.bakes {
            n += 1;
            let r = into.row();
            assert!(at > AIR + 50. && long > 0. && into != s && r.warmth.bakes.is_none() && r.warmth.melts.is_none(), "{s:?}");
            // It turns where it lies.
            assert!(stands_up(into) && s.row().warmth.melts.is_none() && s.row().tinder == 0., "{s:?}");
            assert!(MEETINGS.iter().all(|m| m.2 != Meet::Set(s) || m.0 != into && m.1 != into), "{s:?} would be had back");
        } }
        assert!(n > 0);
    }

    #[test]
    fn what_hangs_in_the_air_does_something_there() {
        for s in Stuff::ALL {
            let Some(a) = s.row().airs else { continue };
            assert!(a.lasts > 0. && a.spreads > 0. && [a.rises, a.hides, a.chokes, a.scalds].iter().all(|k| (0. ..=1.).contains(k)) && a.hides + a.chokes + a.scalds + a.fuel > 0., "{s:?}");
            // Whatever goes off in the air is lit by fire elsewhere too.
            if a.fuel > 0. { assert!(matches!(meet(s, Stuff::Ember), Some((Meet::Light | Meet::Flash, true))), "{s:?}"); }
            assert!(Stuff::ALL.iter().all(|o| *o == s || o.row().airs.is_none_or(|b| b.name != a.name)));
        }
    }

    #[test]
    fn what_gives_does_not_break() {
        for s in Stuff::ALL { assert!((0. ..=1.).contains(&soaks(s)) && !(brittle(s) && soaks(s) > 0.) && (soaks(s) == 0. || s.row().edge == 1.), "{s:?}"); }
        assert!(brittle(Stuff::Bone) && soaks(Stuff::Cloth) > soaks(Stuff::Flesh) && !brittle(Stuff::Iron) && soaks(Stuff::Iron) == 0.);
    }

    #[test]
    fn two_stuffs_meet_in_one_way() {
        for (i, a) in MEETINGS.iter().enumerate() { for b in &MEETINGS[..i] { assert!((a.0, a.1) != (b.0, b.1) && (a.0, a.1) != (b.1, b.0), "{a:?} and {b:?}"); } }
        // Whatever grows lives on something, burns, and does not run; and nothing else lives on anything.
        for s in Stuff::ALL {
            assert_eq!(s.row().grows.is_some(), MEETINGS.iter().any(|m| m.0 == s && m.2 == Meet::Feed), "{s:?}");
            if let Some(g) = s.row().grows { assert!(g.fuel > 0. && s.row().tinder > 0. && s.row().flow.is_none() && meet(s, Stuff::Ember) == Some((Meet::Light, true)) && (0. ..1.).contains(&g.hush), "{s:?}"); }
        }
        // Whatever burns on the floor is lit by fire, and whatever is lit by fire burns.
        for s in Stuff::ALL { if let Some(f) = s.row().flow { assert_eq!(f.fuel > 0., meet(s, Stuff::Ember) == Some((Meet::Light, true)), "{s:?}"); } }
    }
}
