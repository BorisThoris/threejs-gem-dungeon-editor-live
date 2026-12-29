//! One floor of the dungeon: a tile grid, the rooms on it, the doors between them and what stands inside.

use gem_matter::same::Alike;
use crate::pack::{pack, pack_enum};
use crate::tuning::{FLOORS, SPARE_GEMS, toll_for};
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Tile { #[default] Void, Wall, Floor, Water }
impl Tile { #[inline] pub fn open(self) -> bool { self as u8 >= Tile::Floor as u8 } }
pack_enum!(Tile { Void, Wall, Floor, Water });

/// Cell flags: stops bodies...
pub const SOLID: u8 = 1;
/// ...stops light, sight and beams...
pub const OPAQUE: u8 = 2;
/// ...is round furniture tall enough to throw a shadow and hide behind (radius `ROUND_R` about the tile's centre).
pub const ROUND: u8 = 4;
pub const ROUND_R: f32 = 0.35;

/// Neighbouring tiles of ground never differ by more than this...
pub const STEP: f32 = 0.25;
/// ...nor any tile from the level of the doorways by more than this.
pub const RELIEF: f32 = 0.75;
/// The height of every doorway, and of the slab in it.
pub const DOOR_H: f32 = 2.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum RoomKind { Start, Exit, Normal, Treasure, Shop, Shrine, Vault, Arena, Memory, Ledger, Trap, Secret, Boss, /// Between two floors: see `crate::landing`.
    Landing }
pack_enum!(RoomKind { Start, Exit, Normal, Treasure, Shop, Shrine, Vault, Arena, Memory, Ledger, Trap, Secret, Boss, Landing });
/// In the same order as the art's floor_*, wall_* and top_* surfaces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Biome { Timber, Stone, Moss, Cistern, Ember, Bone }
pack_enum!(Biome { Timber, Stone, Moss, Cistern, Ember, Bone });
/// What the rooms of each floor are built like.
pub const FLOORS_OF: [[Biome; 3]; 3] = [[Biome::Timber, Biome::Stone, Biome::Moss], [Biome::Moss, Biome::Cistern, Biome::Stone], [Biome::Ember, Biome::Bone, Biome::Stone]];

#[derive(Clone, Debug)]
pub struct Room {
    pub id: usize, pub kind: RoomKind, /// Its cell in the plan of the floor. Where it is in tiles its interior says.
    pub cx: i32, pub cy: i32,
    /// Interior, in tiles.
    pub x: i32, pub y: i32, pub w: i32, pub h: i32,
    /// Rooms away from the way in.
    pub dist: i32, pub biome: Biome, pub links: Vec<usize>, /// What the drawing it was built from is called.
    pub name: &'static str,
    /// Walked into; on the map without having been; marked by the player; a draft from a cracked wall was felt here.
    pub visited: bool, pub charted: bool, pub marked: bool, pub felt: bool,
}
impl Room {
    /// The tile in the middle of its interior.
    pub fn middle(&self) -> (i32, i32) { (self.x + self.w / 2, self.y + self.h / 2) }
}
pack!(Room { id, kind, cx, cy, x, y, w, h, dist, biome, links, name, visited, charted, marked, felt });
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DoorKind { Door, Vault, /// A wall until something breaks it.
    Crack,
    /// An opening with no leaf in it, `wide` tiles from side to side. Nothing shuts it: no trap room, arena or vault has one.
    Arch,
}
pack_enum!(DoorKind { Door, Vault, Crack, Arch });
#[derive(Clone, Debug)]
pub struct Door {
    pub kind: DoorKind,
    /// The north-west of the doorway's tiles, two but for an arch. `across`: the passage runs east-west, so the second tile is south of the first; otherwise it is east.
    pub x: i32, pub y: i32, pub across: bool,
    /// The room it opens into, and the room at the far end of the passage.
    pub room: usize, pub other: usize,
    /// 0 shut .. 1 open, and on to 2 where the leaf folds back into the wall: see `doors::goes_to`.
    pub open: f32, pub locked: bool, pub barred: bool, /// A trap grate is down until this world time.
    pub grate_until: f32, pub jammed: bool, pub seen: bool,
    pub hits: i32, /// The latch or the leaf has gone, and the leaf can no longer shut.
    pub broken: bool, /// Tiles from side to side.
    pub wide: i32, /// The leaf swings out to the east or south of its doorway, and else to the west or north. Settled as it leaves the frame.
    pub away: bool,
}
pack!(Door { kind, x, y, across, room, other, open, locked, barred, grate_until, jammed, seen, hits, broken, wide } sided { away });
impl Door {
    pub fn center(&self) -> (f32, f32) {
        let half = self.wide as f32 / 2.;
        if self.across { (self.x as f32 + 0.5, self.y as f32 + half) } else { (self.x as f32 + half, self.y as f32 + 0.5) }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ThingKind {
    Gem, Chest, Key, Brazier, Torch, Pillar, Barrel, Crate, Urn, Statue, Table, Shelf, Bones, Rubble, Web, Mushroom, Banner,
    /// `state`: 0 down, 1 armed and about to rise, 2 up.
    Spikes, Dart, /// `state`: 0 whole, 1 cracked, 2 fallen (and spiked from then on).
    Flag,
    /// A shop stand; what is on it is `Thing::goods`.
    Stand, Shopkeeper, Font, Lectern, Plate, Plinth, Stairs, Nest, Vein, Writing, Snare, Bomb, Rattle, Ward,
    /// An item lying loose: `n` is its index in Item.
    Drop, /// Powder and ball, picked up by walking over it. n: how many.
    Charges,
    /// What stands in rooms made of something (`crate::made`). A forge is on until it is drowned, a cauldron until it is tipped.
    Forge, Anvil, Tub, Cask, Cauldron, Sac,
    /// `state`: 1 when it has felt somebody and is about to go; then `t` is for how long.
    Sporecap,
    /// In a wall, for whoever digs. `n`: which `crate::secrets::Ore`.
    Ore, /// A slip of paper, read by walking over it. `n`: which hollow it is about.
    Slip,
    /// A gate in a wall with something held back behind it: `n` says what, see `store`. The rest is `support`: a post under a bad
    /// roof, a lamp on a rope, the cleat the rope is made fast to, and boards over a hole.
    Sluice, Post, Lamp, Cleat, Boards,
    /// Somebody's, and shut: see `hoard`. `n`: which `crate::hoard::Case`.
    Coffer,
    /// Part of what there is one of: see `wonders`. `n`: a bell, a skull, a rib.
    Wonder,
    /// What is rooted in the open (`crate::green`). A stump's `n` is 1 if fire left it.
    Oak, Pine, Birch, Bush, Stump, Log,
    /// Thin ground, one to a tile: see `crate::ground`. `state`: 0 sound to look at, 1 cracked, 2 going, 3 a hole. `t`: what it can still take.
    Slab,
    /// Bars across an alcove, solid until they are out of the way, and a pan in the floor that lifts them while enough lies on
    /// it: see `crate::cages`. `n` of a scale is the bars it lifts; `n` of bars what they are made of.
    Bars, Scale,
    /// Sealed, and good for one blow: `n` is the `Stuff` in it.
    Jar,
    /// It draws what is loose: see `lode`.
    Lodestone,
    /// A lantern on a post by a road. `on` is the only word on whether it burns; it hangs out over the side it faces.
    Lamppost,
    /// Hung up at home for something that was done. `n`: which `Deed`.
    Keepsake,
    /// A bare board on a wall, and what somebody sleeps on: see `house`.
    Ledge, Bed,
    /// Of coal, for one fire. `n`: how many are left in it.
    Scuttle,
    /// Three stuffs lie open on it: see `crate::slab`.
    Bench,
    /// A tree that covers many tiles: see `crate::elder`.
    Elder,
    /// What people planted, and what they built to grow it by (`crate::garden`).
    Cabbage, Herbs, Sunflower, Beans, Trellis, Well, Wicket,
    /// A light in a wall, set there by those who built the place: crystal over a vein, with a crumb of ether behind it. No seam, and nobody's ore.
    Glim,
    /// For the lamp of somebody who went down. `on`: it is back. `n`: which of `Home::gone` (`crate::hooks`).
    Hook,
    /// Parts of a machine: see `crate::machines`. A bow in a wall, `v` its darts; the weight that draws it; a tile of chain in the floor.
    Wallbow, Sinker, Line,
    Lever,
    /// A satchel off its back, open: see `crate::bags`. `n`: how many places its owner has with it on, the belt's among them.
    Satchel,
    /// A length of the rope a lamp hangs by: see `crate::ropes`.
    Rope,
    /// A small bell on a wall that a chain rings.
    Chime,
    /// A blade on a beam: see `crate::pendulums`.
    Pendulum,
    /// A pipe in a wall, with a valve: see `crate::pipes`.
    Pipe,
    /// A grate that hangs over a doorway: see `crate::grates`.
    Grate,
    /// A tile of the lid over a hollow: see `crate::hatches`.
    Hatch,
    /// See `crate::carts`.
    Cart,
    Vent, Bulge, Shard,
    Icefast, Sunk, Gland, Rind, Lode, Cage,
}
pack_enum!(ThingKind {
    Gem, Chest, Key, Brazier, Torch, Pillar, Barrel, Crate, Urn, Statue, Table, Shelf, Bones, Rubble, Web, Mushroom, Banner, Spikes, Dart, Flag,
    Stand, Shopkeeper, Font, Lectern, Plate, Plinth, Stairs, Nest, Vein, Writing, Snare, Bomb, Rattle, Ward, Drop, Charges,
    Forge, Anvil, Tub, Cask, Cauldron, Sac,
    Sporecap,
    Ore, Slip, Sluice, Post, Lamp, Cleat, Boards,
    Coffer, Wonder, Oak, Pine, Birch, Bush, Stump, Log, Slab, Bars, Scale, Jar, Lodestone,
    Keepsake, Ledge, Bed, Lamppost, Bench, Scuttle,
    Elder,
    Cabbage, Herbs, Sunflower, Beans, Trellis, Well, Wicket,
    Glim,
    Hook,
    Wallbow, Sinker, Line,
    Lever,
    Satchel,
    Rope,
    Chime,
    Pendulum,
    Pipe,
    Grate,
    Hatch,
    Cart,
    Vent, Bulge, Shard,
    Icefast, Sunk, Gland, Rind, Lode, Cage,
});
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Goods { #[default] None, /// The nth relic the shop offers.
    Relic(u8), Bomb, Oil, Weapon }
pack_enum!(Goods { None, Relic(n), Bomb, Oil, Weapon });
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Puzzle { #[default] None, Memory, Ledger }
pack_enum!(Puzzle { None, Memory, Ledger });
#[derive(Clone, Debug)]
pub struct Thing {
    pub id: usize, pub kind: ThingKind, pub x: f32, pub y: f32, pub room: usize, pub solid: bool,
    /// Chest opened, brazier lit, plate pressed, font dry, bomb lit...
    pub on: bool, pub state: u8, pub t: f32,
    /// A count or number: gems in a nest or plinth, a plate's number, a writing's line, an item's index, the ledger's sum.
    pub n: i32, /// Which look, 0..4.
    pub v: u8, pub goods: Goods, pub puzzle: Puzzle, pub gone: bool,
    /// The way a wall-hung thing faces, out of its wall: 0 east, PI/2 south.
    pub face: f32,
}
// Its number is its place among them: whoever reads a floor counts them (`Floor::count_things`).
pack!(Thing { kind, x, y, room, solid, on, state, t, n, v, goods, puzzle, gone, face } anew { id: 0 });
impl Thing {
    /// One step out of the wall it hangs on.
    pub fn out(&self) -> (f32, f32) { match (self.face / std::f32::consts::FRAC_PI_2).round() as i32 & 3 { 0 => (1., 0.), 1 => (0., 1.), 2 => (-1., 0.), _ => (0., -1.) } }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MobKind { Warden, Harrier, Bonehand, Rat, Moth, Bats, Toad, Cutpurse, Sentry, Keeper, Reaper, Crown, Wisp, /// Loose pieces of other creatures that found each other.
    Husk, /// They want nothing of the player: one grazes on what grows, the other hunts what is small.
    Louse, Stoat,
    /// These four are rows in `crate::beings`.
    Golem, Clockwork, Slime, Gob,
    /// They were here first. One hunts by what it hears and feels, the other grazes on what the walls are made of.
    Olm, Chiton,
    /// The few who live above: see `crate::folk`.
    Smith, Lamplighter, Watcher,
    /// See `crate::changes`.
    Cinder, Prism, Briar, Mimic,
    /// From here on they are sheets, and the first is the lab's: see `crate::kept`.
    Draft,
    Wick,
    Outfitter,
}
pack_enum!(MobKind {
    Warden, Harrier, Bonehand, Rat, Moth, Bats, Toad, Cutpurse, Sentry, Keeper, Reaper, Crown, Wisp, Husk,
    Louse, Stoat,
    Golem, Clockwork, Slime, Gob, Olm, Chiton,
    Smith, Lamplighter, Watcher, Cinder, Prism, Briar, Mimic, Draft, Wick, Outfitter,
});
#[derive(Clone, Copy, Debug)]
pub struct Spawn { pub kind: MobKind, pub x: f32, pub y: f32, pub room: usize }
pack!(Spawn { kind, x, y, room });

#[derive(Clone, Debug)]
pub struct Floor {
    pub seed: u32, pub depth: u32, pub w: i32, pub h: i32,
    pub tiles: Vec<Tile>, pub flags: Vec<u8>, /// Room index per tile, or -1.
    pub room_at: Vec<i16>, /// Door index per tile, or -1.
    pub door_at: Vec<i16>, /// World height of the ceiling and of the ground, per tile. For the eye only: bodies and sight ignore them.
    pub ceil: Vec<f32>, pub ground: Vec<f32>,
    pub rooms: Vec<Room>, pub doors: Vec<Door>, pub things: Vec<Thing>, pub spawns: Vec<Spawn>,
    /// Tiles that were wall when this was drawn and are not now, in the order they were opened.
    pub opened: Vec<usize>, pub start: (f32, f32), pub exit: (f32, f32), pub exit_room: usize, pub toll: i32, pub free_gems: i32,
    /// Rooms made of something: see `crate::made`.
    pub made: Vec<crate::made::Making>,
    /// What the ground is like: see `crate::nature`.
    pub nature: crate::nature::Nature,
    /// Rebuilt from the seed and placement. Neither is a second record of the world in a save.
    pub(crate) rock_lie: Option<crate::lie::Lie>, pub(crate) layers: std::sync::OnceLock<crate::layers::Layers>,
    /// The two kinds of shaft mouth, rebuilt from the links rather than saved again with the floor.
    pub(crate) floor_holes: Vec<usize>, pub(crate) roof_holes: Vec<usize>,
    pub(crate) shaft_ports: Vec<crate::links::ShaftPort>,
    /// Physical stair lining, rebuilt from the stair anchors.
    pub(crate) lining: Vec<u32>,
    /// Only where there is a sky, empty below: the top of what is over a roofed tile, and what the ground is. See `crate::land`.
    pub over: Vec<f32>, pub soil: Vec<crate::land::Soil>,
    /// What it was built as, room by room: see `crate::place`.
    pub plan: crate::place::Plan,
    /// Walls that have been bitten into, block by block: see `crate::masonry`.
    pub walls: crate::masonry::Walls,
    /// Where water comes out that never stops: see `crate::stream`.
    pub springs: Vec<crate::stream::Spring>,
    /// It has edges, flights or decks, so heights count for feet, sight and shots. Built steps, a byte a tile, or empty. See `crate::heights`.
    pub tall: bool, pub treads: Vec<u8>,
    /// What lies over the ground to walk on, which of them is over each tile (counted from 1, or no list at all), and what carries some of them up and down. See `crate::decks`.
    pub decks: Vec<crate::decks::Deck>, pub deck_at: Vec<u16>, pub rafts: Vec<crate::decks::Raft>,
    /// How high what is heaped on the ground lies over it: see `crate::mounds`.
    pub heaps: crate::mounds::Mounds,
    /// What has come off its walls and lies at their feet, wherever nobody has touched it: see `crate::crumbs`.
    pub crumbs: crate::crumbs::Crumbs,
    /// The ground over a room, where somebody has said what it is: see `crate::beds`.
    pub beds: crate::beds::Beds,
    /// Tiles that have lost their roof, and how high that was. Whoever asks how it was built goes by this.
    pub bare: Vec<(usize, f32)>,
    /// Which place of the world it is, and how often it has been made anew: see `crate::places`.
    pub place: crate::places::PlaceId, pub anew: u32,
}
// Whole, and not as what a seed draws: a build that draws floors otherwise spoils no save.
pack!(Floor {
    seed, depth, w, h, tiles, flags, room_at, door_at, ceil, ground, rooms, doors, things, spawns, opened, start, exit, exit_room, toll, free_gems,
    made,
    nature, plan, over, soil, tall, treads, walls, decks, deck_at, rafts, springs, heaps, crumbs,
    beds, bare,
} anew { place: Default::default(), anew: 0, rock_lie: None, layers: Default::default(), floor_holes: vec![], roof_holes: vec![], shaft_ports: vec![], lining: vec![] });

pub fn is_solid(k: ThingKind) -> bool {
    use ThingKind::*;
    if matches!(k, Bars | Cage) { return true; }
    matches!(k, Chest | Brazier | Pillar | Barrel | Crate | Urn | Statue | Table | Stand | Shopkeeper | Font | Lectern | Plinth | Forge | Anvil | Tub | Cask | Cauldron | Sac
        | Jar | Lodestone
        | Post | Lamppost
        | Coffer | Bulge | Icefast | Gland | Lode
        | Wonder | Oak | Pine | Birch | Scuttle
        | Cart
        | Bench | Elder | Well)
}
pub fn is_round(k: ThingKind) -> bool { crate::green::is_tree(k) || matches!(k, ThingKind::Pillar | ThingKind::Statue | ThingKind::Barrel | ThingKind::Crate | ThingKind::Forge | ThingKind::Cask
    | ThingKind::Post | ThingKind::Lamppost
    | ThingKind::Wonder | ThingKind::Bulge | ThingKind::Icefast | ThingKind::Gland | ThingKind::Lode
    | ThingKind::Elder | ThingKind::Well) }
/// Hangs on a wall: its place is on the wall's face, just inside the tile of floor in front of it.
pub fn is_hung(k: ThingKind) -> bool { matches!(k, ThingKind::Torch | ThingKind::Banner | ThingKind::Shelf | ThingKind::Writing | ThingKind::Vein | ThingKind::Stairs | ThingKind::Rind | ThingKind::Ore | ThingKind::Glim
    | ThingKind::Sluice | ThingKind::Cleat
    | ThingKind::Wallbow | ThingKind::Sinker | ThingKind::Chime | ThingKind::Pipe
    | ThingKind::Ledge | ThingKind::Hook) }
/// Let into the floor: it neither stands nor lies there, and is struck by who looks down at it.
pub fn in_floor(k: ThingKind) -> bool { is_trap(k) || k == ThingKind::Line }
pub fn hurts_feet(k: ThingKind) -> bool { is_trap(k) || k == ThingKind::Vent }
pub fn is_trap(k: ThingKind) -> bool { matches!(k, ThingKind::Spikes | ThingKind::Dart | ThingKind::Flag) }
/// Somebody will want to lay a hand on it, so there must be somewhere to stand.
fn matters(k: ThingKind) -> bool { use ThingKind::*; matches!(k, Gem | Chest | Key | Stand | Shopkeeper | Font | Lectern | Plate | Plinth | Stairs | Nest | Vein | Writing) }
/// Comes apart under a blade or a ball, a little at a time.
pub fn takes_blows(k: ThingKind) -> bool { is_breakable(k) || in_stone(k) || crate::perches::is_perch(k) || k == ThingKind::Elder }
/// Stone, or in it: a blade has to be aimed at it, and only what breaks walls breaks it at once.
pub fn in_stone(k: ThingKind) -> bool { matches!(k, ThingKind::Pillar | ThingKind::Statue) || is_set(k) }
/// Set in a wall and not standing before it: it is worked out of there, and what it is worth comes out with it.
pub fn is_set(k: ThingKind) -> bool { matches!(k, ThingKind::Ore | ThingKind::Glim) }
/// Has the roof on it, and brings it down.
pub fn holds_roof(k: ThingKind) -> bool { matches!(k, ThingKind::Pillar | ThingKind::Post) }
pub fn is_breakable(k: ThingKind) -> bool { crate::green::is_wood(k) || crate::garden::is_garden(k) || matches!(k, ThingKind::Barrel | ThingKind::Crate | ThingKind::Urn | ThingKind::Table | ThingKind::Shelf | ThingKind::Tub | ThingKind::Cask | ThingKind::Sac | ThingKind::Sporecap
    | ThingKind::Jar | ThingKind::Lodestone
    | ThingKind::Sluice | ThingKind::Cleat | ThingKind::Lamppost | ThingKind::Bars | ThingKind::Cage
    | ThingKind::Coffer | ThingKind::Bulge | ThingKind::Icefast | ThingKind::Gland | ThingKind::Lode | ThingKind::Rind
    | ThingKind::Wonder
    | ThingKind::Ledge | ThingKind::Bed
    | ThingKind::Wallbow | ThingKind::Sinker | ThingKind::Chime | ThingKind::Pipe
    | ThingKind::Lever
    | ThingKind::Hatch | ThingKind::Cart
    | ThingKind::Elder) }
/// What the audit asks of every floor: the gems for the toll, the key, the way down, the shopkeeper, and the nest that stolen things
/// are carried to. A new rule that burns, eats, freezes, melts or breaks a thing has to ask this first and leave such a thing be.
pub fn is_needed(k: ThingKind) -> bool { matches!(k, ThingKind::Gem | ThingKind::Key | ThingKind::Stairs | ThingKind::Shopkeeper | ThingKind::Nest) }
/// Has a flame of its own to light a blade at, and to be knocked over.
pub fn is_alight(t: &Thing) -> bool { t.kind == ThingKind::Torch || matches!(t.kind, ThingKind::Brazier | ThingKind::Cauldron) && t.on }
/// Burns in something made for it, whoever lit it.
/// A font has one under it only where somebody has lit one.
pub fn is_hearth(t: &Thing) -> bool { matches!(t.kind, ThingKind::Brazier | ThingKind::Forge | ThingKind::Cauldron) && t.on || t.kind == ThingKind::Font && t.state == TENDED }
/// The `state` of a hearth the player has seen to. The dungeon's own burn low until then.
pub const TENDED: u8 = 1;
/// Burns, and the player has lit it, trimmed it or worked at it.
pub fn is_kept_fire(t: &Thing) -> bool { is_hearth(t) && t.state == TENDED }

/// Nothing in play sets these since the relics that did are gone; the type goes too once every branch that passes it is in.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Options { /// More paying rooms.
    pub tally: bool, /// The vault is a hoard.
    pub hoard: bool }

impl Floor {
    #[inline]
    pub fn idx(&self, x: f32, y: f32) -> usize { (y.floor() as i32 * self.w + x.floor() as i32).clamp(0, self.w * self.h - 1) as usize }
    /// The nearest place that is on the map at all, for whoever goes over walls.
    pub fn within(&self, x: f32, y: f32) -> (f32, f32) { (x.clamp(0.1, self.w as f32 - 0.1), y.clamp(0.1, self.h as f32 - 0.1)) }
    /// The tiles beside one: west, east, north and south, as far as there are any: air gets to the edge of the land, where nobody can walk.
    pub(crate) fn beside(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        let (w, h, x, y) = (self.w, self.h, i as i32 % self.w, i as i32 / self.w);
        [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].into_iter().filter(move |(x, y)| (0..w).contains(x) && (0..h).contains(y)).map(move |(x, y)| (y * w + x) as usize)
    }
    #[inline]
    pub fn tile(&self, x: f32, y: f32) -> Tile { self.tiles[self.idx(x, y)] }
    pub fn room_of(&self, x: f32, y: f32) -> i32 { self.room_at[self.idx(x, y)] as i32 }
    /// What a tile is built like, or most of it: see `crate::place`.
    pub fn built_at(&self, i: usize) -> Biome { self.mix_at(i).main() }
    /// Where nobody has said: passages, and the walls between, belong to whichever room is nearest.
    pub(crate) fn near_at(&self, i: usize) -> Biome {
        if let Some(r) = usize::try_from(self.room_at[i]).ok().and_then(|r| self.rooms.get(r)) { return r.biome; }
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        if self.is_land() {
            if self.walls.plots.is_empty() { return crate::land::legacy_built(x, y); }
            return self.walls.plots.get(i).and_then(crate::bond::Plot::land_biome).unwrap_or(Biome::Stone);
        }
        self.rooms.iter().min_by_key(|r| { let (dx, dy) = ((r.x - x).larger(x - r.x - r.w + 1).max(0), (r.y - y).larger(y - r.y - r.h + 1).max(0)); dx * dx + dy * dy }).map_or(Biome::Stone, |r| r.biome)
    }

    pub fn ceil_at(&self, x: f32, y: f32) -> f32 {
        let i = self.idx(x, y);
        if let Some(port) = self.shaft_port(i, true).filter(|p| p.contains(x, y)) { return port.surface; }
        self.ceil[i] + self.paving_recess(i, x, y, true)
    }
    /// How high whatever stands there stands: on the ground, or on what is heaped on it.
    pub fn ground_at(&self, x: f32, y: f32) -> f32 {
        let i = self.idx(x, y);
        let base = if self.treads.is_empty() && self.soil.is_empty() && self.heaps.none() { self.ground[i] } else { self.ground_in(i, x - x.floor(), y - y.floor()) };
        let bed = self.shaft_port(i, false).filter(|p| p.contains(x, y)).map(|p| p.surface).or_else(|| self.bore_bed_in(i, x, y));
        base - self.paving_recess(i, x, y, false) - bed.map_or(0., |z| self.ground[i] - z)
    }
    /// The ground itself.
    pub fn bare_at(&self, x: f32, y: f32) -> f32 {
        let i = self.idx(x, y);
        self.shaft_port(i, false).filter(|p| p.contains(x, y)).map(|p| p.surface)
            .or_else(|| self.bore_bed_in(i, x, y)).unwrap_or_else(|| self.bare_in(i, x - x.floor(), y - y.floor()) - self.paving_recess(i, x, y, false))
    }

    /// The best of several layouts, every one of which passes its own audit. See `delve`.
    pub fn generate(seed: u32, depth: u32, opts: Options) -> Floor {
        #[cfg(feature = "test-costs")]
        crate::test_costs::floor();
        let mut f = crate::delve::floor(seed, depth, opts);
        f.lay_stair_lining();
        f
    }

    /// Walls go wherever solid ground touches floor, and flags follow the tiles.
    pub(crate) fn wall_up(&mut self) {
        let (w, h) = (self.w, self.h);
        for y in 0..h { for x in 0..w {
            let i = (y * w + x) as usize;
            if self.tiles[i].open() { continue; }
            let near = (-1..=1).any(|dy| (-1..=1).any(|dx| {
                let (nx, ny) = (x + dx, y + dy);
                nx >= 0 && ny >= 0 && nx < w && ny < h && self.tiles[(ny * w + nx) as usize].open()
            }));
            self.tiles[i] = if near { Tile::Wall } else { Tile::Void };
            self.flags[i] = SOLID | OPAQUE;
        } }
    }

    /// After it has been read: restore thing IDs and physical geometry required by the retained edits.
    pub(crate) fn count_things(&mut self) {
        for (i, t) in self.things.iter_mut().enumerate() { t.id = i; }
        // Earlier saves could keep a missing roof without enabling height-aware movement.
        self.tall |= !self.bare.is_empty();
        self.lay_stair_lining();
    }
    pub fn add_thing(&mut self, kind: ThingKind, x: f32, y: f32, room: usize) -> &mut Thing {
        let id = self.things.len();
        let solid = is_solid(kind);
        if solid { let i = self.idx(x, y); self.flags[i] |= SOLID | if is_round(kind) { ROUND } else { 0 }; }
        self.things.push(Thing { id, kind, x, y, room, solid, on: false, state: 0, t: 0., n: 0, v: 0, goods: Goods::None, puzzle: Puzzle::None, gone: false, face: std::f32::consts::FRAC_PI_2 });
        self.things.last_mut().unwrap()
    }

    /// Tiles walked from here to everywhere through ordinary doors; `u16::MAX` where no walk goes.
    pub fn steps(&self, from: (f32, f32)) -> Vec<u16> { self.flood(from, false, false) }
    /// Everywhere feet can go from the way in; `force` also breaks locks and cracked walls.
    pub fn reachable(&self, force: bool) -> Vec<bool> { self.flood(self.start, force, false).into_iter().map(|d| d < u16::MAX).collect() }

    /// Everywhere without breaking a lock or setting foot on a trap.
    pub fn careful(&self) -> Vec<bool> { self.flood(self.start, false, true).into_iter().map(|d| d < u16::MAX).collect() }
    /// `careful` never sets foot on a trap.
    fn flood(&self, from: (f32, f32), force: bool, careful: bool) -> Vec<u16> {
        let tiles = self.tiles.len();
        let mut out = vec![u16::MAX; tiles + self.decks.len()];
        if careful { for t in &self.things { if hurts_feet(t.kind) { out[self.idx(t.x, t.y)] = u16::MAX - 1; } } }
        let s = self.idx(from.0, from.1);
        out[s] = 0;
        let mut q = VecDeque::from([s]);
        while let Some(i) = q.pop_front() {
            let at = self.tile_of(i);
            for d in [1, -1, self.w, -self.w] {
                let next = (at as i32 + d) as usize;
                // The ground there, and a deck over it.
                for n in std::iter::once(next).chain(self.deck_over(next).map(|k| tiles + k)) {
                    if out[n] != u16::MAX || n < tiles && self.flags[n] & SOLID != 0 { continue; }
                    if self.tall && self.feet(i, n) != crate::heights::Go::Walk { continue; }
                    let door = self.door_at[next];
                    if door >= 0 && !force && self.doors[door as usize].kind != DoorKind::Door && self.doors[door as usize].kind != DoorKind::Arch { continue; }
                    out[n] = out[i] + 1;
                    q.push_back(n);
                }
            }
        }
        out.truncate(tiles);
        for d in &mut out { if *d == u16::MAX - 1 { *d = u16::MAX; } }
        out
    }

    /// The promises a floor has to keep before anyone walks on it.
    pub fn audit(&self) -> Result<(), String> {
        use ThingKind::*;
        let no = |what: String| Err(what);
        let has = |k| self.things.iter().any(|t| t.kind == k);
        let loose = self.things.iter().filter(|t| t.kind == Gem && !matches!(self.rooms[t.room].kind, RoomKind::Vault | RoomKind::Secret | RoomKind::Arena | RoomKind::Memory | RoomKind::Ledger)).count() as i32;
        if self.free_gems != loose { return no(format!("{} gems counted and {loose} lying about", self.free_gems)); }
        if loose < self.toll + SPARE_GEMS { return no(format!("only {loose} free gems for a toll of {}", self.toll)); }
        for k in [Key, Stairs, Shopkeeper] { if self.things.iter().filter(|t| t.kind == k).count() != 1 { return no(format!("not exactly one {k:?}")); } }
        for g in [Goods::Bomb, Goods::Oil, Goods::Weapon, Goods::Relic(0), Goods::Relic(1), Goods::Relic(2)] {
            if !self.things.iter().any(|t| t.goods == g) { return no(format!("shop has no {g:?}")); }
        }
        if self.depth > 1 && !has(Nest) { return no("no nest".into()); }

        // Who is here, and how far from the way in.
        let near = |m: &Spawn, p: (f32, f32), r: f32| { let (dx, dy) = (m.x - p.0, m.y - p.1); dx * dx + dy * dy < r * r };
        if self.spawns.iter().filter(|m| m.kind == MobKind::Warden).count() != 1 { return no("not exactly one Warden".into()); }
        if self.depth == FLOORS && !self.spawns.iter().any(|m| m.kind == MobKind::Keeper && m.room == self.exit_room && near(m, self.exit, 3.5)) { return no("no Keeper by the stair".into()); }
        let walk = self.steps(self.start);
        for m in &self.spawns {
            let far = if m.kind == MobKind::Warden { crate::tuning::WARDEN_FROM_START } else { 5. };
            if m.kind == MobKind::Bonehand && crate::nav::clear(self, self.start.0, self.start.1, m.x, m.y, false) { return no("a sleeper can be seen from the way in".into()); }
            if near(m, self.start, far) { return no(format!("{:?} waits at the way in", m.kind)); }
            let i = self.idx(m.x, m.y);
            if self.flags[i] & SOLID != 0 || walk[i] == u16::MAX && !matches!(self.rooms[m.room].kind, RoomKind::Vault | RoomKind::Secret) { return no(format!("{:?} is stuck at {},{}", m.kind, m.x, m.y)); }
        }

        for r in &self.rooms {
            let all = |k, p| self.things.iter().filter(move |t| t.room == r.id && t.kind == k && t.puzzle == p);
            let plates = |p| { let mut n: Vec<i32> = all(Plate, p).map(|t| t.n).collect(); n.sort_unstable(); n };
            let ok = match r.kind {
                RoomKind::Memory => plates(Puzzle::Memory) == [0, 1, 2, 3] && all(Lectern, Puzzle::Memory).count() == 1,
                RoomKind::Ledger => {
                    let mut n = plates(Puzzle::Ledger);
                    let sum = all(Lectern, Puzzle::Ledger).map(|t| t.n).next().unwrap_or(0);
                    let three = (0..n.len()).any(|a| (0..a).any(|b| (0..b).any(|c| n[a] + n[b] + n[c] == sum)));
                    n.dedup();
                    n.len() == 5 && n[0] >= 1 && n[4] <= 6 && three
                }
                RoomKind::Arena => all(Plinth, Puzzle::None).count() == 1 && all(Plinth, Puzzle::None).all(|p| p.n == 2 && (-5..=5).all(|dy: i32| (-5..=5).all(|dx: i32| {
                    dx * dx + dy * dy > 25 || dx == 0 && dy == 0 || { let i = self.idx(p.x + dx as f32, p.y + dy as f32); self.flags[i] & SOLID == 0 && self.room_at[i] == r.id as i16 }
                }))),
                RoomKind::Shrine => all(Font, Puzzle::None).count() == 1,
                RoomKind::Vault => self.doors.iter().filter(|d| d.room == r.id).all(|d| d.kind == DoorKind::Vault && d.locked),
                RoomKind::Trap => r.links.len() > 1,
                _ => true,
            };
            if !ok { return no(format!("{:?} room is missing a piece", r.kind)); }
        }

        for d in &self.doors {
            let (dx, dy) = if d.across { (0, 1) } else { (1, 0) };
            let open = |k: i32| self.tiles[((d.y + dy * k) * self.w + d.x + dx * k) as usize].open();
            if !(0..d.wide).all(open) || open(-1) || open(d.wide) { return no(format!("the doorway at {},{} is not {} tiles wide", d.x, d.y, d.wide)); }
            if d.kind == DoorKind::Arch { if !(d.open == 1. && d.broken) || [d.room, d.other].iter().any(|r| matches!(self.rooms[*r].kind, RoomKind::Trap | RoomKind::Arena | RoomKind::Vault | RoomKind::Secret)) { return no(format!("the arch at {},{} would have to shut", d.x, d.y)); } }
            else if d.wide != 2 { return no(format!("no leaf is {} tiles wide", d.wide)); }
        }

        // What the eye is told: doorways level and alike, steps that can be climbed, water that lies flat, room for a head.
        let w = self.w as usize;
        for i in (0..self.tiles.len()).filter(|&i| self.tiles[i].open()) {
            let (g, c) = (self.ground[i], self.ceil[i]);
            let bad = if self.door_at[i] >= 0 && (g != 0. || c != DOOR_H && (c < DOOR_H || self.doors[self.door_at[i] as usize].kind != DoorKind::Arch)) { "uneven doorway" }
                else if !self.tall && g.abs() > RELIEF || c - g < 2.2 || !self.tall && c - g < 2.5 || c > if self.tall { 7.9 } else { 6. } { "floor or ceiling out of bounds" }
                else if !self.tall && [i + 1, i + w].iter().any(|&j| self.tiles[j].open() && (self.ground[j] - g).abs() > STEP) { "step too high" }
                else if [i + 1, i + w].iter().any(|&j| self.tiles[i] == Tile::Water && self.tiles[j] == Tile::Water && self.ground[j] != g) { "sloping water" }
                else { continue };
            return no(format!("{bad} at {},{}", i % w, i / w));
        }

        let (reach, all) = (self.reachable(false), self.reachable(true));
        // A floor can be crossed, emptied and left without once stepping on a trap.
        let (safe, safe_all): (Vec<u16>, Vec<u16>) = (self.flood(self.start, false, true), self.flood(self.start, true, true));
        if safe[self.idx(self.exit.0, self.exit.1)] == u16::MAX { return no("the stair cannot be reached".into()); }
        for i in 0..self.tiles.len() { if self.tiles[i].open() && self.flags[i] & SOLID == 0 && !all[i] { return no(format!("{},{} is cut off", i % w, i / w)); } }
        let mut stood = vec![false; self.tiles.len()];
        for t in &self.things {
            let i = self.idx(t.x, t.y);
            if t.solid && std::mem::replace(&mut stood[i], true) { return no(format!("two things stand at {},{}", t.x, t.y)); }
            if !self.tiles[i].open() { return no(format!("{:?} is inside a wall", t.kind)); }
            if is_hung(t.kind) && self.tile(t.x - t.out().0 * 0.5, t.y - t.out().1 * 0.5).open() { return no(format!("{:?} hangs on nothing", t.kind)); }
            let shut = matches!(self.rooms[t.room].kind, RoomKind::Vault | RoomKind::Secret);
            if shut && t.kind == Key { return no("the key is behind its own lock".into()); }
            if !matters(t.kind) { continue; }
            let map = if shut { &safe_all } else { &safe };
            let ok = if t.solid { [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| map[self.idx(t.x + d.0, t.y + d.1)] < u16::MAX) } else { map[i] < u16::MAX || self.room_at[i] < 0 && reach[i] };
            if !ok { return no(format!("{:?} at {},{} cannot be reached", t.kind, t.x, t.y)); }
        }
        Ok(())
    }

    /// The last room of all: one chamber, four fires, no doors.
    pub fn crown_chamber(seed: u32) -> Floor {
        let mut rng = crate::rng::Rng::named(seed, "crown vault");
        // The length of a charge sets the clear span between the four piers. The galleries
        // outside it go as far as the rock allows, each corner giving way separately.
        let (w, h) = (27, 26);
        let (cx, cy) = (w / 2, (h - 1) / 2);
        let (west, east) = (cx - rng.int(8, 10), cx + rng.int(8, 10));
        let (north, south) = (cy - rng.int(6, 8), cy + rng.int(7, 9));
        let room = Room { id: 0, kind: RoomKind::Boss, cx: 0, cy: 0, x: west, y: north, w: east - west + 1, h: south - north + 1,
            dist: 0, biome: Biome::Bone, links: vec![], name: "The Crown Chamber", visited: false, charted: false, marked: false, felt: false };
        let mut f = blank(seed, FLOORS + 1, w, h, vec![room]);
        let (ox, oy) = (cx as f32 + 0.5, cy as f32 + 0.5);
        f.start = (ox, oy + 6.);
        f.exit = f.start;
        f.toll = 0;
        f.nature = crate::nature::Nature::draw(seed, f.depth, f.w, f.h);
        f.spawns.push(Spawn { kind: MobKind::Crown, x: ox, y: oy, room: 0 });
        let cuts = [(); 4].map(|_| rng.int(1, 4));
        for y in north..=south { for x in west..=east {
            let corner = (x > cx) as usize + 2 * (y > cy) as usize;
            let inset = (x - west).smaller(east - x) + (y - north).smaller(south - y);
            if inset < cuts[corner] { continue; }
            let i = (y * w + x) as usize;
            f.tiles[i] = Tile::Floor;
            f.room_at[i] = 0;
            let d = (x - cx).abs().larger((y - cy).abs());
            f.ground[i] = -((7 - d).clamp(0, 2) as f32) * STEP;
            f.ceil[i] = 6. - (d - 5).clamp(0, 3) as f32 * 0.75;
        } }
        f.wall_up();
        crate::delve::clad(&mut f);
        // Fire along the wings, with a way past each fire to the outer wall.
        for side in [-1, 1] {
            let wall = if side < 0 { west } else { east };
            let reach = (wall - cx).abs() - 3;
            for dy in [-3, 4] {
                let x = cx + side * rng.int(5, reach);
                f.add_thing(ThingKind::Brazier, x as f32 + 0.5, oy + dy as f32, 0).on = true;
            }
        }
        let span = rng.int(2, 4) as f32;
        for dx in [-span, 0., span] { f.add_thing(ThingKind::Banner, ox + dx, north as f32 + 0.02, 0); }
        // Keep the forge on the lip of the basin even when the gallery grows.
        f.add_thing(ThingKind::Forge, ox, oy - 5., 0).on = true;
        let hand = if rng.chance(0.5) { -1. } else { 1. };
        f.add_thing(ThingKind::Tub, ox + hand * 1.1, oy - 3., 0);
        for side in [-1., 1.] { f.add_thing(ThingKind::Tub, ox + side * 2.6, oy + 0.9, 0); }
        for dx in [-3., 3.] { for dy in [-4., 4.] { f.add_thing(ThingKind::Pillar, ox + dx, oy + dy, 0); } }
        f
    }
}

pub(crate) fn blank(seed: u32, depth: u32, w: i32, h: i32, rooms: Vec<Room>) -> Floor {
    let n = (w * h) as usize;
    Floor {
        seed, depth, w, h, tiles: vec![Tile::Void; n], flags: vec![0; n], room_at: vec![-1; n], door_at: vec![-1; n], ceil: vec![3.; n], ground: vec![0.; n], rooms, doors: vec![], things: vec![],
        spawns: vec![], opened: vec![], start: (0., 0.), exit: (0., 0.), exit_room: 0, toll: toll_for(depth), free_gems: 0, made: vec![],
        nature: Default::default(), rock_lie: None, layers: Default::default(), floor_holes: vec![], roof_holes: vec![], shaft_ports: vec![], lining: vec![], over: vec![], soil: vec![],
        plan: Default::default(),
        walls: Default::default(),
        springs: vec![],
        heaps: Default::default(), crumbs: Default::default(), beds: Default::default(), bare: vec![], tall: false, treads: vec![],
        decks: vec![], deck_at: vec![], rafts: vec![],
        place: crate::places::PlaceId::of(depth, 0), anew: 0,
    }
}
