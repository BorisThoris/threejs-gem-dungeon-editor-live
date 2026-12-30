//! Blueprints for everything made of grains: shapes and rigs in code, a `Plan` that says where each grain of a figure
//! sits, and `pose`, which says where the figure's parts are at any moment.
//!
//! A slot belongs to one part and keeps its place in it, so a grain is at `parts[slot.part].put(slot.at)`.
//! Nothing here depends on anything, needs a thread, or gives two answers to one question.

pub mod aloft;
pub mod along;
pub mod anatomy;
pub mod arms;
pub mod bank;
pub mod temper;
pub mod bones;
pub mod breaks;
pub mod damp;
pub mod bars;
pub mod blocks;
pub mod beings;
pub mod deep;
mod changers;
pub mod bosses;
pub mod delvers;
pub mod doors;
pub mod folk;
pub mod foes;
mod grain;
pub mod guns;
pub mod hands;
pub mod husk;
pub mod looks;
pub mod thin;
pub mod palette;
pub mod parcel;
pub mod props;
pub mod plates;
pub mod rig;
pub mod ring;
pub mod same;
pub mod sdf;
pub mod shields;
pub mod sheet;
pub mod swallows;
pub mod muffles;
pub mod slow;
pub mod ores;
mod space;
pub mod trial;
pub mod vermin;
pub mod green;
pub mod grow;
pub mod tree;
pub mod elder;
pub mod garden;
mod holds;
pub use holds::HOOK as MEMORIAL_HOOK_HEIGHT;
pub use holds::{ROAD_HOOD, ROAD_WICK, ROAD_LENS_OFFSET, SHELTER_CAP};
pub mod machines;
mod caldera;
mod icehouse;
mod gullet;
mod adrift;
pub mod roots;
pub mod joint;
pub mod lay;
pub mod mat;
pub mod light;
mod cases;
mod wonders;
mod throwing_star;
pub mod moves;
pub mod works;
pub mod wrought;
pub mod goes;
pub mod pendulum;
pub mod kin;
pub mod laws;
pub mod sinew;
pub mod struck;

pub use anatomy::{Can, able, anatomy, chills, has, wields};
pub use anatomy::{bulky, gland};
pub use bank::{Meet, meet};
pub use space::*;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

/// Spacing of grains on a surface, in units.
pub const GRAIN: f32 = 1. / 24.;
/// How wide to draw one that sits in a body, in grains: neighbours overlap a little, so nothing shines through.
pub const COVER: f32 = 1.3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Stuff { Bone, Iron, Flesh, Cloth, Wood, Stone, Gold, Gem, Ember, Ether, Ash, /// From here on they run: see `bank`.
    Water, Blood, Oil, /// What the dead have for blood. It burns.
    Tallow, /// The Warden's: iron that has not set.
    Slag, /// A Harrier's. It eats iron.
    Bile, /// Water that has frozen, and lies where the water lay.
    Ice, /// What grows, from here on: a leaf that lives on water, and what lives on the dead.
    Creeper,
    Fungus,
    /// Slag that has met water: a crust that bears a foot.
    Clinker,
    /// Of what stands rooted under the sky, and grass.
    Leaf,
    /// It gets into the blood of whatever has any. It burns, and what goes up from it is as bad.
    Venom,
    /// It closes flesh, and spends itself on poison.
    Balm,
    /// Air that has gone bad: it lies low, and goes off at a flame. It is never anything but air.
    Damp,
    /// Iron that knows its shape, and goes back to it when it is warm.
    Wilful,
    /// Stone that draws whatever is loose, and iron most.
    Lode,
    /// It lives on what it touches, and starves without.
    Void,
    /// What lives in the bark of very old trees and on what lies under them. It shines, and more when it is stirred.
    Glimmer,
    /// Stone that falls upwards.
    Lightstone,
    /// The skin of a root, and what runs under it.
    Bark,
    Sap,
    /// What pours and heaps, from here on: see `rests` in `bank`. Stone worn to dust.
    Sand,
    /// Stone broken small.
    Gravel,
    /// What everything that grew has left behind.
    Earth,
    Clay,
    Brick,
    Lime,
    Quicklime,
    Quicksilver,
    /// What the ground is, under the soil: see `layers` in the core. Hard knots in the chalk, that fly apart when they are struck.
    Flint,
    /// Water eats caverns out of it, and a long fire burns it to quicklime.
    Limestone,
    /// Sand that holds together until it is struck.
    Sandstone,
    /// It splits in sheets.
    Slate,
    /// It takes fire, where any of it is left whole.
    Coal,
    /// The hardest and the deepest.
    Granite,
    Fireglass,
    /// A grain of hawthorn blossom.
    Petal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Zone { Head, /// While this holds, the rest does.
    Heart, Torso, ArmL, ArmR, LegL, LegR, /// Weapons and tools, in the right hand.
    Held, /// Cloth and chains, and what is worn.
    Loose }
impl Zone { pub const COUNT: usize = 9;
    pub const ALL: [Zone; Zone::COUNT] = { use Zone::*; [Head, Heart, Torso, ArmL, ArmR, LegL, LegR, Held, Loose] }; }

/// One place for one grain.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slot {
    pub part: u16, /// Where it sits in its part, and which way it faces there.
    pub at: V, pub normal: V,
    /// Its own colour, darkened in the hollows but by no light. `glow`: how much of it it gives off by itself.
    pub rgb: [u8; 3], pub stuff: Stuff, pub glow: u8, pub zone: Zone,
    /// On top of the body and not of it: the body goes on underneath.
    pub worn: bool,
    /// What it is worn over, or else its own zone.
    pub over: Zone,
    /// Inside what is solid all through: it has no face (`normal` is nothing) and is seen only where it has been broken open.
    pub core: bool,
    /// So much wider than the figure's other grains. A leaf below one is a needle.
    pub big: f32,
    /// A leaf or a twig: seen from both sides, and light comes through a leaf.
    pub thin: bool,
}
impl Slot {
    /// Worn, and it stops things: iron is armour, and the padding under it is not, nor what that is soaked in. Only its own stuff ever takes a worn place.
    pub fn plate(&self) -> bool { self.worn && bank::soaks(self.stuff) == 0. && self.stuff.row().flow.is_none() }
}
pub struct Plan {
    pub slots: Vec<Slot>, pub parts: usize,
    /// Width across the shoulders and height, at rest.
    pub size: (f32, f32),
    /// How big its grains are: `GRAIN`, but for what is held close to the eye.
    pub grain: f32,
    /// Where its fire is, if it has one: a part, and a place in it.
    pub flame: Option<(u16, V)>,
    /// Neighbours on the surface and under it, for heat and for holding together: both name each other, `NONE` fills up the rest.
    /// Following them gets from any slot to any other.
    pub near: Vec<[u16; 6]>,
    /// Of what has limbs that fork: which section each slot belongs to, and the sections, the one in the ground first and every other
    /// after the one it stands on. Nothing for the rest.
    pub of: Vec<u16>, pub sections: Vec<Section>,
    /// In what order they are given up from afar.
    pub thin: thin::Thin,
}
/// A slice across a limb: the next one towards the ground (`NONE`: that is it), which way the limb runs there, and in which part's space.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Section { pub towards: u16, pub axis: V, pub part: u16 }
pub const NONE: u16 = u16::MAX;

/// Where a part is, in the figure's own space, standing at 0. The axes of `turn` may be a little longer or shorter than
/// one, or lean: that is how wings, chains and cloth stretch.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part { pub at: V, pub turn: R }
impl Default for Part { fn default() -> Part { Part { at: V::default(), turn: R::ID } } }
impl Part {
    #[inline] pub fn put(&self, p: V) -> V { self.at + self.turn.go(p) }
    pub fn face(&self, n: V) -> V { self.turn.go(n).norm() }
}

macro_rules! figures {
    ($($(#[$m:meta])* $v:ident)+) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        #[repr(u16)]
        pub enum Figure { $($(#[$m])* $v),+ }
        impl Figure {
            pub const ALL: &'static [Figure] = &[$(Figure::$v),+];
        }
    };
}
// Everything faces x. Things that hang are at the foot of their wall, facing out of it.
figures! {
    Warden Bonehand Cutpurse Harrier Keeper Reaper Crown Husk Rat Toad Moth Bat Wisp Sentry Shopkeeper
    /// A Bonehand that died in its armour.
    Ironhand
    /// The five who go down.
    Vagrant Robber Ratcatcher Courier Pilgrim
    Pillar Barrel Crate Urn Statue Table Stand Plinth Lectern Nest Brazier Font Chest
    /// Four looks each: see `Figure::look`.
    Bones0 Bones1 Bones2 Bones3 Rubble0 Rubble1 Rubble2 Rubble3 Mushroom0 Mushroom1 Mushroom2 Mushroom3
    /// Cloudy, amber, inky, green.
    Potion0 Potion1 Potion2 Potion3
    Spikes DartPlate Plate Web Snare Rattle Bomb Ward Gem Key Oil Charges Scroll
    WSword WSpear WAxe WPistol WBlunderbuss RChit RHook RGlove RFlint RCant RCut
    DartBolt ArenaArm
    Torch Banner Shelf Vein TorchStub
    /// What rooms made of something are furnished with. A cauldron tips over with `Open`, the way it faces.
    Forge Anvil Tub Cask Cauldron Sac
    /// What holds something back or up. A sluice's gate goes up with `Open`; it is lit when what is behind it is.
    Sluice Post Lamp Cleat Boards
    /// A bay of a roof, its underside at 0: what comes down when that has too much to bear.
    Slab
    /// Doors in Biome order; all of them stand across x, two units wide, their sill at 0.
    DoorTimber DoorStone DoorMoss DoorCistern DoorEmber DoorBone
    DoorVault Bars Grate
    /// The stones round a doorway.
    Frame
    /// The player's own hands, as their eyes see them: the eye is at the origin. Finer than the rest, see `Plan::grain`.
    /// Blades swing with `Attack`, guns kick with it and are loaded with `Open`, the lantern goes up with `Cast`.
    ArmLantern ArmSword ArmSpear ArmAxe ArmPistol ArmBlunderbuss LegKick
    /// What lives down there whether anybody comes or not.
    Louse Stoat
    /// A bag of spores on a stalk. It swells with `Open`.
    Sporecap
    /// Boards with an iron rim, for a left hand. With `Dead` it falls out of one.
    Shield
    /// The player's own, on the left arm: up with `Cast`, thrust out with `Attack`.
    ArmShield
    // Stone about an ether core; plates over clockwork; what has eaten everything in reach, and half of that: see `beings`.
    Golem Clockwork Slime Gob
    /// What grows in the walls: see `gem_core::secrets`.
    OreIron OreGold OreCrystal
    /// The same crystal, cut and set in iron by somebody.
    Glim
    /// What an alcove is shut with; a pan that goes down with `Open`; and one unit of the chain from it, away along its face.
    CageIron CageWood CageIce Pan Chain

    /// What somebody shut something up in, of oak, iron and stone. The lid is up with `Open`.
    Coffer Strongbox Tomb
    /// What there is one of: see `gem_core::wonders`. A bell swings with `Open`; the roof is lit when nothing else is.
    Bell Skull Rib Stars
    /// Who was here first: see `deep`.
    Olm Chiton
    /// What is rooted in the open, what is left of a tree, and what lies beside that: see `green`.
    Oak Pine Birch Bush Stump Log
    /// Sealed jars, and what can be seen through the side of each.
    JarVenom JarBalm JarVoid JarQuicksilver
    /// A standing stone with iron stuck all over it.
    Lodestone
    /// A lantern on a post.
    Lamppost
    /// The few who live above: see `folk`.
    Smith Lamplighter Watcher
    /// What is in their houses.
    Ledge Bed
    /// A tub like the other, with lamp oil in it.
    OilTub
    /// A slab at a rest, with three stuffs lying open on it.
    Bench
    /// Whose bodies change: slag that sets, crystal that grows, what has roots, and what is not a crate. See `changers`.
    Cinder Prism Briar Mimic
    /// Two stones of a wall side by side, along x, their middle at the origin's height and half: see `gem_core::masonry`.
    Block
    /// Older than anything else on the land: see `elder`.
    ElderBroad
    /// More of the same, no two alike: see `tree`.
    Oak1 Oak2 Pine1 Birch1
    /// What people planted: see `garden`.
    Cabbage Herbs Sunflower Beans Trellis Well Wicket SunflowerLow
    /// What falls upwards, what holds it down, and how it lies in a wall: see `aloft`.
    Boulder Mooring OreLight Fallen
    /// Runs of root by how thick they are, and what hangs down: see `roots`.
    RootGreat Root Rootlet Vine
    /// From here on they are sheets, and the first is the lab's: see `sheet`.
    Draft
    Wick
    /// Of coal; empty with `Dead`.
    Scuttle
    /// What a miner digs with, by itself.
    WPick
    /// A board on a wall with a hook in it, and the same with somebody's lamp on that.
    Hook HookLamp
    /// Parts of machines: see `machines`.
    Wallbow Sinker Line LineBend
    Lever LineTee
    /// A brazier that nobody has put coals in.
    Basket
    /// Open, with its flap thrown back.
    Satchel
    /// A length of rope under a roof, one that goes up, and a cleat with none on it.
    Rope RopeUp CleatBare RopeShort
    Chime
    Pendulum
    Pipe
    /// Two hands full of snow.
    Snowball
    Roundstone
    /// The tools in a hand, and the same things by themselves.
    ArmMaul ArmGreatsword ArmBill ArmKnife ArmPick ArmStaff ArmFlail ArmBow ArmBailiff ArmSurveyor ArmRam ArmCaster
    WMaul WGreatsword WBill WKnife WStaff WFlail WBow WBailiff WSurveyor WRam WCaster
    /// From the plain shaft to the one that carries balm, in the order of the quiver.
    Arrow Bodkin Blunt WaterArrow TowArrow RattleArrow LineArrow BileArrow BalmArrow
    Clapper IronShoe Shears Rail HollowShoe CrystalSight BellFoot CoalCup RuleBrace EmptyCup
    ArmSatchelLeft ArmSatchelRight WornSatchel Outfitter
    /// A delver’s closely drawn limbs. The current view chooses whose model supplies them.
    OwnLimbs
    ThrowingStar
    ArmCrossbow WCrossbow CrossbowBolt
    Hatch
    /// `Open`: how far round its wheels are.
    Cart
    /// A stone arch round the way in to a stair.
    StairArch
    /// The moving pan and its iron face. The face's Open pose selects one of ten cuts.
    PuzzlePlate PlateFace
    Vent Bulge Shard
    Icefast Sunk
    Gland Rind DoorFlesh
    Lode
    /// An addressable volume for grains detached from a laid roof.
    RoofTile
    CartWorn CartBraced
    RepairBoards
    TimberSaw
    ShelterPost
    ShelterScreen
    Brushwood
    Creel
    /// Every head and every haft at once: see `wrought::Recipe`.
    Wrought
}
/// The dimensions fix the saved address layout of detached roof grains.
pub const ROOF_TILE_SIDE: usize = 24;
pub const ROOF_TILE_LAYERS: usize = 12;
impl Figure {
    /// A piece that can be lifted by itself, even when it has lost its head.
    pub fn is_tool(self) -> bool { use Figure::*; matches!(self, WSword | WSpear | WAxe | WPick | WMaul | WGreatsword | WBill | WKnife | WStaff | WFlail | WBow | WCrossbow | Wrought) }
    /// The `n`th look after this one: `Figure::Bones0.look(2)`, `Figure::DoorTimber.look(biome)`.
    pub fn look(self, n: usize) -> Figure { Figure::ALL[self as usize + n] }
}

/// What a figure can be seen doing. One it does not know is taken as Idle.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
#[repr(u8)]
pub enum Act { #[default] Idle, Walk, Attack, Stagger, Dead, /// A heap that has not been woken; and out of it.
    Sleep, Rise, /// Cutpurse, with its hands up under something.
    Carry, Kneel, Cast, /// Harrier.
    Dive, Down, /// Toad, in the water.
    Under, /// Bat.
    Stir, Fly, /// Chest, lid up; spikes, out of the floor.
    Open, /// Whoever goes down, with a boot.
    Kick, /// A held blow released with commitment.
    Charge, /// The same from the other side, right to left, and from above.
    Reap, Fell }

/// Puts a figure together as it is at one moment. The same shapes in the same order, whatever it is doing.
pub fn figure(m: &mut sdf::Model, f: Figure, act: Act, t: f32) {
    use Figure::*;
    let f = sheet::like(f);
    let t = if span(f, act).1 { t.rem_euclid(1.) } else { t.clamp(0., 1.) };
    m.clear(match f {
        Warden | Bonehand | Ironhand | Cutpurse | Harrier | Keeper | Reaper | Crown | Husk | Rat | Louse | Stoat | Toad | Moth | Bat | Wisp | Shopkeeper | Vagrant | Robber | Ratcatcher | Courier | Pilgrim | DartBolt | ArenaArm | ArmLantern | ArmSword | ArmSpear | ArmAxe | ArmPistol | ArmBlunderbuss | LegKick => R::ID,
        Shield | ArmShield | ArmSatchelLeft | ArmSatchelRight | WornSatchel | OwnLimbs => R::ID,
        ArmMaul | ArmGreatsword | ArmBill | ArmKnife | ArmPick | ArmStaff | ArmFlail | ArmBow | ArmBailiff | ArmSurveyor | ArmRam | ArmCaster => R::ID,
        ArmCrossbow | WCrossbow | CrossbowBolt => R::ID,
        Arrow | Bodkin | Blunt | WaterArrow | TowArrow | RattleArrow | LineArrow | BileArrow | BalmArrow => R::ID,
        Clapper | IronShoe | Shears | Rail | HollowShoe | CrystalSight | BellFoot | CoalCup | RuleBrace | EmptyCup => R::ID,
        Golem | Clockwork | Slime | Gob => R::ID,
        Smith | Lamplighter | Watcher | Outfitter => R::ID,
        RootGreat | Root | Rootlet | Vine => R::ID,
        Olm | Chiton => R::ID,
        Cinder | Prism | Briar | Mimic => R::ID,
        // Built facing y.
        _ => yaw(-std::f32::consts::FRAC_PI_2),
    });
    match f {
        Warden => foes::warden(m, act, t),
        Bonehand => foes::bonehand(m, act, t),
        Ironhand => foes::ironhand(m, act, t),
        Cutpurse => foes::cutpurse(m, act, t),
        Shopkeeper => foes::shopkeeper(m, t),
        Keeper => bosses::keeper(m, act, t),
        Reaper => bosses::reaper(m, act, t),
        Crown => bosses::crown(m, act, t),
        Husk => husk::husk(m, act, t),
        Golem => beings::golem(m, act, t),
        Clockwork => beings::clockwork(m, act, t),
        Slime => beings::slime(m, act, t),
        Gob => beings::gob(m, act, t),
        Olm => deep::olm(m, act, t),
        Chiton => deep::chiton(m, act, t),
        Cinder => changers::cinder::build(m, act, t),
        Prism => changers::prism::build(m, act, t),
        Briar => changers::briar::build(m, act, t),
        Mimic => changers::mimic::build(m, act, t),
        Harrier => vermin::harrier(m, act, t),
        Rat => vermin::rat(m, act, t),
        Louse => vermin::louse(m, act, t),
        Stoat => vermin::stoat(m, act, t),
        Sporecap => works::sporecap(m, act, t),
        Toad => vermin::toad(m, act, t),
        Bat => vermin::bat(m, act, t),
        Moth => vermin::moth(m, t),
        Wisp => vermin::wisp(m, t),
        Vagrant | Robber | Ratcatcher | Courier | Pilgrim => delvers::build(m, f, act, t),
        OwnLimbs => delvers::build(m, moves::own_class(), act, t),
        Lode => adrift::build(m, f, act, t),
        Gland | Rind | DoorFlesh => gullet::build(m, f, act, t),
        Icefast | Sunk => icehouse::build(m, f, act, t),
        Vent | Bulge | Shard => caldera::build(m, f, act, t),
        StairArch => doors::arch(m),
        DoorTimber | DoorStone | DoorMoss | DoorCistern | DoorEmber | DoorBone | DoorVault | Bars | Grate | Frame => doors::build(m, f),
        ArmLantern | ArmSword | ArmSpear | ArmAxe | ArmPistol | ArmBlunderbuss | LegKick => { m.within(hands::place(f), R::ID, |m| hands::build(m, f, act, t)); }
        ArmMaul | ArmGreatsword | ArmBill | ArmKnife | ArmPick | ArmStaff | ArmFlail | ArmBow | ArmBailiff | ArmSurveyor | ArmRam | ArmCaster => { m.within(hands::place(f), R::ID, |m| hands::build(m, f, act, t)); }
        WMaul | WGreatsword | WBill | WKnife | WStaff | WFlail | WBow | WBailiff | WSurveyor | WRam | WCaster => hands::loose(m, f),
        ArmCrossbow => { m.within(hands::place(f), R::ID, |m| hands::build(m, f, act, t)); }
        WCrossbow => hands::loose(m, f),
        CrossbowBolt => hands::bolt(m),
        Arrow | Bodkin | Blunt | WaterArrow | TowArrow | RattleArrow | LineArrow | BileArrow | BalmArrow => hands::arrow(m, f),
        Clapper | IronShoe | Shears | Rail | HollowShoe | CrystalSight | BellFoot | CoalCup | RuleBrace | EmptyCup => hands::fitting(m, f, act),
        WornSatchel => props::worn_satchel(m),
        ArmSatchelLeft => hands::satchel(m, -1.),
        ArmSatchelRight => hands::satchel(m, 1.),
        Shield => shields::build(m, act, t),
        ArmShield => { m.within(hands::place(f), R::ID, |m| hands::shield(m, act, t)); }
        Forge | Anvil | Tub | OilTub | Cask | Cauldron | Sac | Scuttle | Bench | TimberSaw => works::build(m, f, act, t),
        JarVenom | JarBalm | JarVoid | JarQuicksilver => works::jar(m, f),
        Lodestone => works::lodestone(m),
        Snowball => { m.put(palette::mt(palette::SNOW, 0.6).of(Stuff::Ice), sdf::orb(0.085), V(0., 0., 0.085)); }
        OreIron | OreGold | OreCrystal | Glim => ores::build(m, f),
        Block => holds::stones(m),
        RoofTile => {},
        Smith | Lamplighter | Watcher | Outfitter => folk::build(m, f, act, t),
        RootGreat | Root | Rootlet | Vine => roots::build(m, f),
        Sluice | Post | ShelterPost | ShelterScreen | Lamp | Cleat | Boards | RepairBoards | Slab | Lamppost | Hook | HookLamp | Rope | RopeUp | RopeShort | CleatBare => holds::build(m, f, act, t),
        Wallbow | Sinker | Line | LineBend | Lever | LineTee | Chime | Pipe | Roundstone | Hatch | Cart | CartWorn | CartBraced => machines::build(m, f, act, t),
        Pendulum => pendulum::build(m, f, act, t),
        CageIron | CageWood | CageIce | Pan | Chain => bars::build(m, f, act, t),
        Coffer | Strongbox | Tomb => cases::build(m, f, act, t),
        Bell | Skull | Rib | Stars => wonders::build(m, f, act, t),
        ThrowingStar => throwing_star::build(m),
        Wrought => wrought::lies(m),
        Stump | Log | Brushwood => green::build(m, f),
        // Grown, and not put together: `tree::blueprint`.
        Oak | Pine | Birch | Oak1 | Oak2 | Pine1 | Birch1 | Bush => {}
        ElderBroad => elder::build(m, f),
        Cabbage | Herbs | Sunflower | SunflowerLow | Beans | Trellis | Well | Wicket | Creel => garden::build(m, f),
        Boulder | Mooring | OreLight | Fallen => aloft::build(m, f),
        _ => props::build(m, f, act, t),
    }
}
/// The models were drawn to one scale and are worn at another.
pub fn scale(f: Figure) -> f32 { match sheet::like(f) { Figure::Warden => 1.19, Figure::Keeper => 1.16, Figure::Crown => 1.28, Figure::Reaper => 1.36, Figure::Cutpurse => 1.44, Figure::Bonehand | Figure::Ironhand => 1.06, Figure::Husk => 1.16, Figure::Harrier => 1.3, /* Their eyes are where the rules have them. */ Figure::Vagrant | Figure::Robber | Figure::Ratcatcher | Figure::Courier | Figure::Pilgrim | Figure::OwnLimbs => 1.2, _ => 1. } }

static PLANS: [OnceLock<grain::Blueprint>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
#[cfg(all(feature = "startup-diagnostics", target_arch = "wasm32"))]
pub mod startup;
/// The one that `warm_while` has put down half made. Whoever needs it first makes the rest of it.
static BEGUN: Mutex<Option<(Figure, slow::Slow<grain::Blueprint>)>> = Mutex::new(None);
fn begun() -> MutexGuard<'static, Option<(Figure, slow::Slow<grain::Blueprint>)>> { BEGUN.lock().unwrap_or_else(|e| e.into_inner()) }

pub(crate) fn made(f: Figure) -> &'static grain::Blueprint {
    if f == Figure::OwnLimbs { return moves::own_blueprint(); }
    // The lab's own is whatever its world says it is.
    if let Some(s) = sheet::shown().filter(|_| f == Figure::Draft) { return s.blueprint(); }
    kept(f)
}
/// Any but that one, from the shelf.
fn kept(f: Figure) -> &'static grain::Blueprint {
    PLANS[f as usize].get_or_init(|| {
        #[cfg(all(feature = "startup-diagnostics", target_arch = "wasm32"))]
        let _figure = startup::span("figure-on-main");
        let half = begun().take_if(|b| b.0 == f);
        half.map_or_else(|| slow::now(grain::blueprint(f)), |b| b.1.finish())
    })
}
/// The blueprint, built the first time it is asked for.
pub fn plan(f: Figure) -> &'static Plan { &made(f).plan }
/// Whether it is built, for whoever would rather wait than build it.
pub fn is_made(f: Figure) -> bool { f == Figure::OwnLimbs || PLANS[f as usize].get().is_some() }

/// Whether nothing is left to build.
pub fn all_made() -> bool { Figure::ALL.iter().copied().all(is_made) }

/// What the title shows, and what every run needs in its first moments: these are built before the rest.
pub const FIRST: &[Figure] = { use Figure::*; &[
    ArmLantern, ArmSword, StairArch, Warden, DoorTimber, DoorMoss, DoorStone, DoorBone, Banner, Barrel, Crate, Torch, Shelf, Table, Web, Urn, Brazier, Chest, Spikes, Plate, Pillar, Lectern, Statue, Plinth, Frame, Sac,
    Rubble0, Rubble1, Rubble2, Rubble3, Bones0, Bones1, Bones2, Bones3, Mushroom0, Mushroom1, Mushroom2, Mushroom3, Gem, Bonehand, Rat, Moth, Bat, Louse, Stoat,
] };
/// Every figure once, in the order they are wanted.
pub fn in_order() -> impl Iterator<Item = Figure> { FIRST.iter().copied().chain(Figure::ALL.iter().copied().filter(|f| !FIRST.contains(f))) }

/// Builds what is not built yet, a few tenths of a millisecond at a time, for as long as `go` says so: every frame, until it
/// says true.
pub fn warm_while(mut go: impl FnMut() -> bool) -> bool {
    loop {
        let half = begun().take().filter(|b| !is_made(b.0));
        let Some((f, mut work)) = half.or_else(|| in_order().find(|f| !is_made(*f)).map(|f| (f, slow::Slow::new(grain::blueprint(f))))) else { return true };
        loop {
            if let Some(b) = work.step() { let _ = PLANS[f as usize].set(b); break; }
            if !go() { *begun() = Some((f, work)); return false; }
        }
        if !go() { return false; }
    }
}
/// The same for about as long as `budget`, by reckoning: the web's standard library has no clock. With all the time in the
/// world, any number of threads share the work.
pub fn warm(budget: Duration) -> bool {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    if budget == Duration::MAX {
        while let Some(f) = in_order().nth(NEXT.fetch_add(1, Relaxed)) { made(f); }
        // Those that others are still at.
        for &f in Figure::ALL { made(f); }
        return true;
    }
    let mut spent = Duration::ZERO;
    warm_while(|| { spent += BREATH; spent < budget })
}
const BREATH: Duration = Duration::from_micros(100);
/// Any moment: `t` runs 0..1 through what happens once and stays at the end, and wraps in what goes round.
pub fn pose(f: Figure, act: Act, t: f32, out: &mut Vec<Part>) { if let Some(s) = sheet::of(f) { return s.pose(act, t, out); } grain::pose_again(made(f), f, act, t, out); }
/// Whether it is the same all through, and no shell.
pub fn solid(f: Figure) -> bool { grain::solid(f) }
/// Whether it is what stands in a satchel, or one: made of finer grains, for it is looked at from near.
pub fn carried(f: Figure) -> bool { props::carried(f) }
/// Whether that is so much that it closes on a blade: a root is solid, and too thin for it.
pub fn closes(f: Figure) -> bool { solid(f) && !roots::is_run(f) }
/// How long `act` takes from t = 0 to 1, in seconds, and whether it goes round.
pub fn span(f: Figure, act: Act) -> (f32, bool) {
    use Act::*;
    use Figure::*;
    let f = sheet::like(f);
    match (act, f) {
        (Attack, Warden) => (0.58, false),
        (Attack | Rise, Golem) => (0.7, false),
        (Walk, Golem) => (0.95, true),
        (Idle, Clockwork) => (4., true),
        (Idle, Golem) => (2.4, true),
        (Idle, Slime) => (1.6, true),
        (Idle, Briar) => (3.2, true),
        (Idle | Down | Sleep, Smith | Lamplighter | Watcher | Outfitter) => (3.2, true),
        (Walk, Smith | Lamplighter | Watcher | Outfitter) => (0.95, true),
        (Kneel, Smith) => (1.3, true),
        (Kneel, Lamplighter | Watcher) => (3., true),
        (Kneel, Outfitter) => (1.65, false),
        (Sleep, Mimic) => (5., true),
        (Rise, Mimic) => (0.9, false),
        (Attack, ArmPistol) => (0.24, false),
        (Attack, ArmBlunderbuss) => (0.40, false),
        (Attack, ArmBailiff) => (0.21, false),
        (Attack | Kneel, ArmSurveyor) => (0.33, false),
        (Attack, ArmRam) => (0.47, false),
        (Attack, ArmCaster) => (0.23, false),
        (Attack, ArmCrossbow) => (0.22, false),
        (Open, ArmCrossbow) => (1.28, false),
        (Open, ArmPistol | ArmBlunderbuss | ArmBailiff | ArmSurveyor | ArmRam | ArmCaster) => (1.2, false),
        (Cast, ArmMaul | ArmGreatsword | ArmBill | ArmKnife | ArmPick | ArmStaff | ArmFlail | ArmBow | ArmBailiff | ArmSurveyor | ArmRam | ArmCaster) => (0.75, false),
        (Cast, ArmLantern) => (0.3, false),
        (Cast, ArmShield) => (0.3, false),
        (Charge | Reap | Fell, _) => (0.65, false),
        (Attack, _) => (if matches!(f, Bonehand | Ironhand | Husk) { 0.6 } else { 0.5 }, false),
        (Kick, _) => (0.55, false),
        (Rise | Open, _) => (if act == Rise { 0.5 } else { 0.25 }, false),
        (Dead, Warden) => (0.75, false),
        (Dead, Crown) => (1., false),
        (Dead, _) => (0.5, false),
        // A melee guard interpolates from ready to fully raised, which must stay raised at 1.
        (Carry, ArmSword | ArmSpear | ArmAxe | ArmMaul | ArmGreatsword | ArmBill | ArmKnife | ArmPick | ArmStaff | ArmFlail) => (0.38, false),
        (Walk, Cutpurse) | (Carry, _) => (0.38, true),
        (Walk, Warden) => (0.86, true),
        (Walk, Rat | Louse) | (Dive | Stir, _) => (0.25, true),
        (Walk, Stoat) => (0.32, true),
        (Walk, _) => (0.7, true),
        (Stagger | Down, _) => (0.35, true),
        (Kneel | Under, _) => (1., true),
        (Cast, _) => (0.67, true),
        (Fly, _) | (_, Moth) => (0.27, true),
        (_, Gem | Key) => (4., true),
        (_, Harrier) => (0.4, true),
        (_, Cutpurse | Reaper | Wisp) => (0.7, true),
        _ => (1., true),
    }
}
/// The `t` of Act::Attack at which the blow lands: the pose is snapped to exactly then.
pub fn strike(f: Figure) -> f32 {
    use Figure::*;
    match sheet::like(f) { Warden | Crown => 4. / 7., ArmSword | ArmSpear | ArmAxe | ArmMaul | ArmGreatsword | ArmBill | ArmKnife | ArmPick | ArmStaff | ArmFlail | ArmBow => 3. / 7., ArmPistol | ArmBlunderbuss | ArmBailiff | ArmSurveyor | ArmRam | ArmCaster => 0., _ => 0.5 }
}
/// From one set of parts to another: k = 0 is `a`, 1 is `b`.
pub fn mix(a: &[Part], b: &[Part], k: f32, out: &mut Vec<Part>) {
    out.clear();
    out.extend(a.iter().zip(b).map(|(a, b)| Part { at: a.at.lerp(b.at, k), turn: a.turn.blend(b.turn, k) }));
}

#[cfg(test)]
mod tests {
    use crate::same::Same;
    use crate::same::Alike;
    use super::*;

    const ACTS: [Act; 16] = [Act::Idle, Act::Walk, Act::Attack, Act::Stagger, Act::Dead, Act::Sleep, Act::Rise, Act::Carry, Act::Kneel, Act::Cast, Act::Dive, Act::Down, Act::Under, Act::Stir, Act::Fly, Act::Open];

    #[test]
    fn a_body_has_the_same_parts_whatever_it_does() {
        let mut out = vec![];
        for &f in Figure::ALL {
            let p = plan(f);
            assert!(p.slots.iter().all(|s| (s.part as usize) < p.parts), "{f:?}: a slot on no part");
            // An elder tree is that big; nothing else is.
            let far = if elder::is(f) { 13. } else { 9. };
            for act in ACTS { for i in 0..=12 {
                pose(f, act, i as f32 / 12., &mut out);
                assert_eq!(out.len(), p.parts, "{f:?} {act:?}");
                assert!(out.iter().all(|q| [q.at, q.turn.0, q.turn.1, q.turn.2].iter().all(|v| v.len().is_finite() && v.len() < far)), "{f:?} {act:?} {i}: a part flew off");
            } }
        }
    }

    #[test]
    fn a_body_is_one_piece_with_a_heart() {
        // Of one's own body only the limbs are seen, and those of whoever plays. A slab of a roof falls by its own rules and hangs on no heart.
        for &f in Figure::ALL.iter().filter(|f| !matches!(f, Figure::OwnLimbs | Figure::RoofTile)) {
            let p = plan(f);
            assert!(p.slots.iter().any(|s| s.zone == Zone::Heart), "{f:?} has no heart");
            assert_eq!(p.near.len(), p.slots.len());
            assert!(p.slots.len() < NONE as usize, "{f:?} has {} grains", p.slots.len());
            let (mut seen, mut todo, mut n) = (vec![false; p.slots.len()], vec![0usize], 1);
            seen[0] = true;
            while let Some(i) = todo.pop() {
                for &j in p.near[i].iter().filter(|&&j| j != NONE) {
                    assert!(p.near[j as usize].contains(&(i as u16)), "{f:?}: {i} knows {j}, not the other way round");
                    if !std::mem::replace(&mut seen[j as usize], true) { n += 1; todo.push(j as usize); }
                }
            }
            assert_eq!(n, p.slots.len(), "{f:?} comes apart by itself");
        }
    }

    #[test]
    fn the_same_every_time() {
        for f in [Figure::Bonehand, Figure::Barrel, Figure::Rat, Figure::Rubble2] {
            let (a, b) = (slow::now(grain::blueprint(f)).plan, slow::now(grain::blueprint(f)).plan);
            assert_eq!((format!("{:?}", a.slots), a.near), (format!("{:?}", b.slots), b.near));
        }
    }

    /// However often the work is put down, and whoever takes it up again, the figure is the one that is made in one go.
    #[test]
    fn a_pose_that_is_kept_is_the_one_that_would_be_made_now() {
        let told = |p: &[Part]| p.iter().map(|p| format!("{p:?}")).collect::<Vec<_>>();
        let (mut kept, mut made_now) = (vec![], vec![]);
        // Twice round, and more moments than are kept: some are told again and some have been put away.
        for _ in 0..2 { for who in [Figure::Vagrant, Figure::Robber] {
            let _view = moves::near_view(who);
            for f in [Figure::Bonehand, Figure::Rat, Figure::OwnLimbs] { for act in [Act::Idle, Act::Walk, Act::Attack] { for t in [0., 0.3, 0.3, 1.2] {
                pose(f, act, t, &mut kept);
                grain::pose(made(f), f, act, t, &mut made_now);
                assert_eq!(told(&kept), told(&made_now), "{f:?} {act:?} at {t}, seen by {who:?}");
            } } }
        } }
    }

    #[test]
    fn made_in_pieces_it_is_the_same_figure() {
        let told = |b: &grain::Blueprint| (format!("{:?}", b.plan.slots), b.plan.near.clone(), b.plan.thin.order.clone(), b.plan.thin.few, format!("{:?} {:?} {:?} {:?}", b.plan.parts, b.plan.size, b.plan.flame, b.rest));
        // Enough goes at it to put down every one of them, and now and then somebody cannot wait.
        let mut goes = 0;
        loop {
            let mut left = 40 + goes % 7 * 30;
            goes += 1;
            if warm_while(|| { left -= 1; left > 0 }) { break; }
            // Named first, so that nobody holds the lock while it is built.
            let half = begun().as_ref().map(|b| b.0);
            if goes % 50 == 0 && let Some(f) = half { plan(f); }
        }
        for &f in Figure::ALL.iter().filter(|f| **f != Figure::OwnLimbs) {
            assert!(is_made(f));
            assert!(told(&slow::now(grain::blueprint(f))) == told(made(f)), "{f:?} came out different");
        }
    }

    /// Take the armour off and there is somebody in it, all of him, still in one piece.
    #[test]
    fn what_is_worn_covers_a_whole_body() {
        let (bare, clad) = (plan(Figure::Bonehand), plan(Figure::Ironhand));
        assert!(bare.slots.iter().all(|s| !s.worn));
        let worn = clad.slots.iter().filter(|s| s.worn).count();
        assert!(worn > clad.slots.len() / 6, "{worn} of {} is hardly armour", clad.slots.len());
        for z in Zone::ALL.into_iter().filter(|z| !matches!(z, Zone::Loose | Zone::Held | Zone::Head)) {
            let n = |p: &Plan| p.slots.iter().filter(|s| s.zone == z && !s.worn).count() as f32;
            assert!(n(clad) > n(bare) * 0.85, "{z:?}: {} places under the armour, {} without it", n(clad), n(bare));
        }
        let (mut seen, mut todo) = (vec![false; clad.slots.len()], vec![]);
        for (i, s) in clad.slots.iter().enumerate() { if s.zone == Zone::Heart { seen[i] = true; todo.push(i); } }
        while let Some(i) = todo.pop() { for &j in clad.near[i].iter().filter(|j| **j != NONE && !clad.slots[**j as usize].worn) { if !std::mem::replace(&mut seen[j as usize], true) { todo.push(j as usize); } } }
        let (left, body) = (clad.slots.iter().zip(&seen).filter(|(s, seen)| !s.worn && **seen).count(), clad.slots.iter().filter(|s| !s.worn).count());
        assert!(left as f32 > body as f32 * 0.97, "only {left} of {body} hold together without it");
    }

    /// How much of a body still hangs on its heart when all it wears is gone, and how many plates of any size there are.
    fn bared(f: Figure) -> (f32, usize) {
        let p = plan(f);
        let flood = |from: Vec<usize>, seen: &mut Vec<bool>, worn: bool| { let (mut todo, mut n) = (from, 0); for i in &todo { seen[*i] = true; } while let Some(i) = todo.pop() { n += 1; for &j in p.near[i].iter().filter(|j| **j != NONE && p.slots[**j as usize].worn == worn) { if !std::mem::replace(&mut seen[j as usize], true) { todo.push(j as usize); } } } n };
        let mut seen = vec![false; p.slots.len()];
        let left = flood((0..p.slots.len()).filter(|i| p.slots[*i].zone == Zone::Heart).collect(), &mut seen, false);
        let mut plates = 0;
        for i in 0..p.slots.len() { if p.slots[i].worn && !seen[i] && flood(vec![i], &mut seen, true) > 40 { plates += 1; } }
        (left as f32 / p.slots.iter().filter(|s| !s.worn).count() as f32, plates)
    }
    #[test]
    fn whatever_wears_plates_stands_without_them() {
        for (f, plates) in [(Figure::Husk, 6), (Figure::Warden, 5), (Figure::Clockwork, 7), (Figure::Crown, 5)] {
            let (left, n) = bared(f);
            println!("{f:?} {left} {n} worn {} of {}", plan(f).slots.iter().filter(|s| s.worn).count(), plan(f).slots.len());
            assert!(left > 0.97, "{f:?}: only {left} of it holds together without them");
            assert!(n >= plates, "{f:?}: {n} plates");
            assert!(plan(f).slots.iter().all(|s| !s.worn || s.stuff == Stuff::Iron || f == Figure::Crown && matches!(s.stuff, Stuff::Gold | Stuff::Ember)), "{f:?} wears what is not iron");
        }
    }

    /// Each of the five covers what it should, and it can neither see nor reach without the two that matter.
    #[test]
    fn the_crown_wears_five_plates() {
        let p = plan(Figure::Crown);
        let n = |z: Zone, worn: bool| p.slots.iter().filter(|s| s.over == z && s.worn == worn).count();
        for z in [Zone::ArmL, Zone::ArmR, Zone::Heart, Zone::Torso, Zone::Head] { println!("{z:?}: {} worn over {}", n(z, true), n(z, false)); assert!(n(z, true) > 400, "{z:?}"); }
        assert!(p.slots.iter().filter(|s| s.zone == Zone::Head).all(|s| s.glow < 200 || s.stuff == Stuff::Ember));
        // With all of them off, and the arms, the rest still hangs together: what does not hang from its fire falls.
        let bare = |i: usize| !p.slots[i].worn && !matches!(p.slots[i].zone, Zone::ArmL | Zone::ArmR | Zone::Loose);
        let mut seen = vec![false; p.slots.len()];
        let mut todo: Vec<usize> = (0..p.slots.len()).filter(|i| p.slots[*i].zone == Zone::Heart && bare(*i)).collect();
        for i in &todo { seen[*i] = true; }
        while let Some(i) = todo.pop() { for j in p.near[i] { let j = j as usize; if j < seen.len() && !seen[j] && bare(j) { seen[j] = true; todo.push(j); } } }
        for z in [Zone::Torso, Zone::Head, Zone::LegL, Zone::LegR] {
            let (has, all) = (0..p.slots.len()).filter(|i| p.slots[*i].zone == z && bare(*i)).fold((0, 0), |a, i| (a.0 + seen[i] as usize, a.1 + 1));
            println!("{z:?}: {has} of {all} hang from the fire");
            assert!(has * 10 > all * 9, "{z:?}: {has} of {all}");
        }
    }

    /// The eyes behind the slit are his own, and a plate that is struck off takes no other plate with it.
    #[test]
    fn plates_come_off_one_by_one() {
        let (bare, clad) = (plan(Figure::Bonehand), plan(Figure::Ironhand));
        let eyes = |p: &Plan| p.slots.iter().filter(|s| s.zone == Zone::Head && s.glow > 200 && !s.worn).count();
        assert!(eyes(bare) > 0 && eyes(bare) == eyes(clad), "{} and {}", eyes(bare), eyes(clad));
        assert!(clad.slots.iter().all(|s| !s.worn || s.glow == 0));
        let (mut seen, mut big) = (vec![false; clad.slots.len()], [0; 2]);
        for from in 0..clad.slots.len() {
            if seen[from] || !clad.slots[from].worn { continue; }
            let (mut todo, mut n) = (vec![from], 0);
            seen[from] = true;
            while let Some(i) = todo.pop() { n += 1; for &j in clad.near[i].iter().filter(|j| **j != NONE && clad.slots[**j as usize].worn) { if !std::mem::replace(&mut seen[j as usize], true) { todo.push(j as usize); } } }
            if n > 40 { big[(clad.slots[from].stuff != Stuff::Iron) as usize] += 1; }
        }
        // Breast, back, two hoops, a cop and a plate on each shoulder, two greaves and the helmet; and under them a coat, two
        // sleeves and two thighs of padding, which is no iron.
        assert_eq!(big, [11, 5]);
        assert!(clad.slots.iter().all(|s| !s.worn || matches!(s.stuff, Stuff::Iron | Stuff::Cloth)));
    }

    /// Nothing teleports, and a blow falls faster than it is raised.
    #[test]
    fn it_moves_and_does_not_jump() {
        for f in [Figure::Warden, Figure::Bonehand, Figure::Ironhand, Figure::Keeper, Figure::Reaper, Figure::Husk, Figure::Clockwork] {
            let hand = plan(f).slots.iter().max_by(|a, b| a.at.len().against(&b.at.len()).then(a.part.cmp(&b.part))).filter(|s| s.zone == Zone::Held).or(plan(f).slots.iter().find(|s| s.zone == Zone::Held)).unwrap();
            let mut out = vec![];
            let mut at = |t: f32| { pose(f, Act::Attack, t, &mut out); out[hand.part as usize].put(hand.at) };
            let hit = strike(f);
            let step = |a: V, b: V| (a - b).len();
            assert!(step(at(hit - 0.03), at(hit)) > step(at(hit - 0.12), at(hit - 0.09)), "{f:?} strikes softly");
            for i in 0..200 { let (a, b) = (at(i as f32 / 200.), at((i + 1) as f32 / 200.)); assert!(step(a, b) < 1.0, "{f:?} jumps {} at {i}", step(a, b)); }
        }
    }

    /// `cargo test --release -p gem_matter -- --ignored --nocapture weigh`: grains, and the best of several builds and poses
    /// in the thread's own time.
    /// Time this thread has had, in milliseconds at 3 GHz: a busy machine does not make it longer.
    fn work(f: impl FnOnce()) -> f32 {
        #[cfg(windows)]
        unsafe extern "system" { fn GetCurrentThread() -> isize; fn QueryThreadCycleTime(thread: isize, cycles: *mut u64) -> i32; }
        #[cfg(windows)]
        let cycles = || { let mut c = 0; unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c); } c as f32 / 3e6 };
        #[cfg(not(windows))]
        let cycles = { let t = std::time::Instant::now(); move || t.elapsed().as_secs_f32() * 1e3 };
        let t = cycles();
        f();
        cycles() - t
    }

    #[test]
    #[ignore = "a measurement"]
    fn weigh() {
        let (mut all, mut time, mut out) = (0, 0., vec![]);
        for &f in Figure::ALL {
            let p = plan(f);
            let made = (0..5).map(|_| work(|| { std::hint::black_box(slow::now(grain::blueprint(f))); })).fold(f32::MAX, Alike::smaller);
            let act = |i: usize| [Act::Walk, Act::Attack, Act::Idle, Act::Dead][i % 4];
            let posed = (0..20).map(|_| work(|| for i in 0..50 { pose(f, act(i), i as f32 / 50., &mut out); }) * 20.).fold(f32::MAX, Alike::smaller);
            println!("{:12} {:6} grains {:3} parts {:4.2} x {:4.2} plan {made:6.2} ms pose {posed:5.2} us", format!("{f:?}"), p.slots.len(), p.parts, p.size.0, p.size.1);
            (all, time) = (all + p.slots.len(), time + made);
        }
        println!("{all} grains in {time:.0} ms");
    }
}
