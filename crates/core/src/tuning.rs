//! Every number the rules turn on. `tests/invariants.rs` holds these to the promises written beside them.

use gem_matter::same::Same;
pub const DT: f32 = 1. / 60.;

// --- The run ---
pub const FLOORS: u32 = 3;
/// 3, 5, 7.
pub const fn toll_for(floor: u32) -> i32 { 1 + floor as i32 * 2 }
/// Gems lying in the open on every floor, over and above its toll.
pub const SPARE_GEMS: i32 = 2;
/// Enemy health and damage double with every New Game+ cycle.
pub const fn power(cycle: u32) -> i32 { 1 << if cycle > 20 { 20 } else { cycle } }

// --- The delver ---
pub const WALK: f32 = 5.;
pub const DASH: f32 = 8.;
pub const PLAYER_R: f32 = 0.3;
/// How quickly the feet reach the speed asked of them, and stop.
pub const FOOTING: f32 = 16.;
/// Height of the player's eyes above the ground they stand on.
pub const EYE_H: f32 = 1.35;
/// How far off a light still shows underground, across the map and down it.
pub const LIGHTS: (f32, f32) = (24., 20.);
pub const CHARGES_START: i32 = 6;
pub const CHARGES_MAX: i32 = 24;
pub const CHARGES_PRICE: i32 = 1;
pub const CHARGES_BOX: i32 = 4;
pub const HURT_GRACE: f32 = 1.5;
pub const USE_REACH: f32 = 1.35;
/// How far off a loose thing may lie that is looked at: an arm and a step, in tiles. And how far the sight may pass from its middle.
pub const SIGHT_REACH: f32 = 2.1;
pub const SIGHT_NEAR: f32 = 0.3;
/// How far off a doorway may be to be barred, in tiles: any that is near, and one that is looked at.
pub const BARS_NEAR: f32 = 1.9;
pub const BARS_FAR: f32 = 3.2;
/// How many tiles nearer a doorway has to be to be meant for every radian it lies to one side.
pub const BARS_TURN: f32 = 0.4;
/// This near the middle of a doorway somebody has only just stepped out of it, in tiles.
pub const BARS_LEFT: f32 = 1.2;
/// For how long the button for planks goes on asking after somebody pressed it in the doorway itself, in seconds.
pub const BARS_WAITS: f32 = 1.5;
/// How far to one side of the eyes a doorway may be and still be looked at, in radians.
pub const BARS_ASIDE: f32 = 0.8;
/// Nearer than this to the middle of a doorway one stands in it, and it cannot be barred, in tiles.
pub const UNDER_LINTEL: f32 = 0.75;
pub mod fists {
    /// Seconds to draw back a powered punch.
    pub const CHARGE: f32 = 0.42;
    /// Each row gives windup and recovery in seconds, reach in tiles, damage, and push speed in tiles a second.
    pub const PUNCH: (f32, f32, f32, i32, f32) = (0.10, 0.23, 0.87, 1, 0.9);
    pub const POWER: (f32, f32, f32, i32, f32) = (0.16, 0.41, 1.03, 3, 3.8);
    pub const SHOVE: (f32, f32, f32, i32, f32) = (0.12, 0.38, 0.95, 0, 6.4);
    /// The angle a free hand can reach either side of the aim, in radians.
    pub const ARC: f32 = 0.60;
    /// Contact is below the eyes by this much, in tiles.
    pub const HIGH: f32 = 0.25;
}
/// The kick: see `core::kick`. Speeds are in tiles a second, weights in grains of stone.
pub mod kick {
    /// How far the boot comes, in tiles, and how far to the side, in degrees.
    pub const REACH: f32 = 2.1;
    pub const ARC: f32 = 75.;
    /// Of two it could meet it takes the one in front: a radian aside counts as so many tiles further off.
    pub const ASIDE: f32 = 1.6;
    /// Seconds until it lands, until both feet are down again, and from landing until the next.
    pub const WINDUP: f32 = 0.12;
    pub const LASTS: f32 = 0.46;
    /// A short follow-through before the leg is pulled back.
    pub const THROUGH: f32 = 0.075;
    pub const RECOVERY: f32 = 1.4;
    /// How much of a walk is left while it is on its way, and once it has landed.
    pub const STEPS_IN: f32 = 0.8;
    pub const STANDS: f32 = 0.35;
    /// How fast it comes in, and how much of what comes back the other leg holds, on plain ground.
    pub const LEG: f32 = 12.;
    pub const BRACE: f32 = 4.5;
    /// Thrown back faster than this one staggers, so many seconds for each tile a second over it.
    pub const REELS_AT: f32 = 2.5;
    /// How fast whoever is struck in the middle of one is thrown back, and for how long they stagger.
    pub const CAUGHT: f32 = 5.;
    pub const CAUGHT_FOR: f32 = 0.6;
    /// Time to recover footing per tile a second above the fastest backward step.
    pub const FINDS_FEET: f32 = 0.075;
    pub const FINDS_FEET_MIN: f32 = 0.20;
    pub const FINDS_FEET_MAX: f32 = 0.66;
    /// How far under the line of sight it lands, and no higher than this over the ground.
    pub const DROPS: f32 = 0.3;
    pub const LOWEST: f32 = 0.1;
    pub const HIGHEST: f32 = 1.3;
    /// Radius of the boot's contact envelope, in tiles.
    pub const SOLE: f32 = 0.18;
    /// How much of what it sends somebody with bends them where it landed.
    pub const BENDS: f32 = 0.35;
    /// How far to the side something that stands there may be, in radians; and what lies loose: how far about a place so far ahead, how
    /// much of it flies, and how fast.
    pub const STANDS_WIDE: f32 = 0.7;
    pub const SCUFFS: (f32, f32, f32) = (0.6, 0.6, 3.);
    /// And how many times what turns them over whoever is kicked takes up, who leans into it; and how little hold there is on
    /// one leg.
    pub const HOLDS_OUT: f32 = 2.;
    pub const ON_ONE_LEG: f32 = 0.35;
    /// And how much faster it is with the shoulder behind a shield.
    pub const SHOULDER: f32 = 2.;
    /// Grains that fly off whoever it lands on.
    pub const CHIPS: u32 = 60;
    /// Nearer than this a wall is kicked, and kicks back.
    pub const AT_A_WALL: f32 = 0.9;
    /// How much of its speed a body loses on plain ground, a second; slower than this it lies still.
    pub const SLOWS: f32 = 9.;
    pub const STOPS: f32 = 1.;
    /// The share of the inward impulse that two bodies can spend on rubbing along their contact.
    pub const BODY_GRIP: f32 = 0.45;
    /// A launched body's grid clearance. Attached parts also sweep through the room.
    pub const FORCED_RADIUS: f32 = 0.3;
    /// Maximum contact intervals taken in the shared launch pass of one step.
    pub const FLIGHT_EVENTS: usize = 16;
    /// Bisections to bracket a room stop within the time left in this step.
    pub const FLIGHT_SPLIT: usize = 12;
    /// Being stopped by a wall or by somebody: what is not felt, and seconds of stagger for each unit over it. It is met with the
    /// back and the head, not with the feet, so it takes less than a fall does: the square of the speed that costs nothing yet, and
    /// how much more of it costs a heart.
    pub const FEELS_IT: f32 = 2.;
    pub const STAGGERS: f32 = 0.12;
    pub const TAKES_NONE: f32 = 16.;
    pub const A_HEART: f32 = 40.;
}
pub const SWIFT: f32 = 1.5;
pub const MIRE: f32 = 0.75;
pub const SWIFT_S: f32 = 18.;
pub const MIRE_S: f32 = 12.;
pub const GLOOM_S: f32 = 25.;

// --- The lantern: brighter shows you more, and shows more of you ---
pub const OIL_MAX: f32 = 100.;
pub const OIL_START: f32 = 90.;
pub const OIL_NEW_ROOM: f32 = 6.;
pub const OIL_KNOWN_ROOM: f32 = 1.;
pub const RAISE_S: f32 = 1.4;
pub const RAISE_OIL: f32 = 4.;
pub struct Band { pub name: &'static str, pub at: f32, pub sees: f32, pub buys: &'static str }
pub const BANDS: [Band; 5] = [
    Band { name: "Raised", at: 76., sees: 14., buys: "The far wall, and everything on it." },
    Band { name: "Trimmed", at: 51., sees: 11.5, buys: "" },
    Band { name: "Shrouded", at: 26., sees: 9., buys: "One chest in four holds a second thing." },
    Band { name: "Dark", at: 0.01, sees: 6.5, buys: "Gems glint in the walls." },
    Band { name: "Lowered", at: 0., sees: 2.8, buys: "Cracked walls show, and gems in the rock." },
];
/// Index into BANDS.
pub fn band_for(oil: f32, up: bool) -> usize {
    if up { BANDS.iter().position(|b| oil >= b.at).unwrap_or(4) } else { 4 }
}

// --- Alarm and heat ---
pub const ALARM_MAX: f32 = 6.;
pub const ALARM_HUNTS: f32 = 3.;
pub fn heat_for(dwell: f32, alarm: f32, floor: u32) -> f32 {
    (dwell / 60. + alarm * 0.5) * 1.15f32.raised(floor as i32 - 1)
}
pub const HEAT_BANDS: [(f32, &str); 5] = [
    (0., "the floor is quiet"), (2., "the floor has noticed"), (4., "the floor is looking"),
    (6., "the floor is awake"), (8., "IT KNOWS WHERE YOU ARE"),
];
pub fn heat_band(heat: f32) -> usize { HEAT_BANDS.iter().rposition(|b| heat >= b.0).unwrap_or(0) }

// --- The Warden: a sprint always gets away; once it is fully roused, a walk does not ---
pub const ESCAPE_MARGIN: f32 = 1.15;
pub fn warden_speed(alarm: f32) -> f32 { 2.6 + 2.6 * (alarm / ALARM_MAX).clamp(0., 1.) }
pub const WARDEN_HP: i32 = 12;
pub const WARDEN_R: f32 = 0.42;
/// How near it comes before it strikes, in tiles. From further off its blade passes whoever stands a little to one side of where it looks.
pub const WARDEN_REACH: f32 = 1.25;
pub const WARDEN_WINDUP: f32 = 0.5;
pub const WARDEN_SIGHT: f32 = 8.5;
pub const WARDEN_STAGGER: f32 = 3.5;
pub const WARDEN_RETURNS: f32 = 60.;
/// On the first floor it keeps to its own room so long, unless whoever came down rouses it or is heard.
pub const WARDEN_KEEPS: f32 = 120.;
/// Minimum distance in tiles from the entrance to a sleeping Warden.
pub const WARDEN_FROM_START: f32 = 20.;
/// There, too, it turns away when it has struck twice within `WARDEN_HUNT`, or when one life is left, and minds nothing for `WARDEN_TURNS`.
pub const WARDEN_HUNT: f32 = 30.;
pub const WARDEN_TURNS: f32 = 25.;
pub const HARRIER_HP: i32 = 6;
pub const HARRIER_SPEED: f32 = 7.;
/// Flight clearance of the Harrier's torso. Its wings and talons keep their own articulated clearance.
pub const HARRIER_CORE: (f32, f32) = (0.18, 0.35);
/// How far away it enters and leaves the space of the fight.
pub const HARRIER_REACH: f32 = 7.;
pub const BONE_HP: i32 = 4;
pub const BONE_SPEED: f32 = 3.6;
pub const BONE_REACH: f32 = 1.15;
pub const BONE_CLAWS: f32 = 0.8;
pub const BONE_WINDUP: f32 = 0.5;
/// Slower than a sprint and faster than a walk: catching it means running.
pub const THIEF_SPEED: f32 = 6.;
/// How far off, in tiles, a thief gets its hand into somebody's purse: further than anybody has to stay out of their face.
pub const THIEF_REACH: f32 = 1.1;
const _: () = assert!(THIEF_REACH > fair::APART * fair::APART_MOST);
/// What comes behind the back of whoever stays: how fast, which is less than a walk; how fast it backs away when it is looked at, for how
/// many seconds it holds off after that or after it has struck, and how long all together it bears to be looked at before it is gone for good.
pub const REAPER_SPEED: f32 = 4.2;
pub const REAPER_BACKS: f32 = 3.;
pub const REAPER_WAITS: f32 = 3.;
pub const REAPER_BEARS: f32 = 4.;
/// What every new look costs it besides, or it would lie in the rock and put its nose out for ever.
pub const REAPER_FLINCHES: f32 = 1.;
/// From how far it can be seen off, and from how far through a wall. And how near it has to be to strike.
pub const REAPER_SEEN: f32 = 14.;
pub const REAPER_FELT: f32 = 3.;
pub const REAPER_TOUCH: f32 = 0.9;
pub const KEEPER_REACH: f32 = 2.2;
pub const KEEPER_KNEEL: f32 = 9.;
pub const SENTRY_SPIN: f32 = 0.55;
pub const SENTRY_HALF: f32 = 0.42;
pub const SENTRY_RANGE: f32 = 7.5;
pub const SENTRY_PATIENCE: f32 = 0.9;
/// It can only be hurt after a strike lands and before the next one is drawn.
pub const BOSS_HP: i32 = 40;
pub const BOSS_REWARD: i32 = 10;
pub const BOSS_WARNING: f32 = 1.4;
pub const BOSS_RADIUS: f32 = 3.6;
pub const ARENA_WINDUP: f32 = 2.;
pub const ARENA_S: f32 = 14.;
pub const ARENA_ARMS: u32 = 3;
pub const ARENA_SPIN: f32 = 0.75;

// --- Tools ---
pub const BOMB_FUSE: f32 = 3.;
pub const BOMB_RADIUS: f32 = 3.2;
pub const BOMB_PRICE: i32 = 2;
pub const SNARE_HOLD: f32 = 5.;
pub const WARD_S: f32 = 30.;
pub const ECHO_S: f32 = 14.;
pub const KITS: i32 = 3;
pub const GRATE_S: f32 = 20.;
pub const OIL_PRICE: i32 = 1;
pub const OIL_MEASURE: f32 = 20.;
pub const NAME_PRICE: i32 = 1;
pub const LIFT_PRICE: i32 = 2;

// --- How far a sound carries, in tiles walked rather than flown ---
pub mod noise {
    pub const WALK: f32 = 2.2;
    pub const SPRINT: f32 = 11.;
    pub const DOOR: f32 = 4.;
    pub const SWING: f32 = 5.;
    pub const HIT: f32 = 7.;
    pub const BAR: f32 = 14.;
    pub const GEM: f32 = 5.;
    pub const SMASH: f32 = 10.;
    pub const SPLASH: f32 = 9.;
    pub const BATS: f32 = 16.;
    pub const GRATE: f32 = 14.;
    pub const DART: f32 = 7.;
    pub const BOMB: f32 = 34.;
    pub const RATTLE: f32 = 22.;
    pub const CHIME: f32 = 24.;
    /// From this hard a face on, of 0 to 1, whatever is struck rings as far as `HIT`, however light the blow was.
    pub const RINGS_OUT: f32 = 0.8;
}

/// How much of a body a blow takes off, against how much of its health.
pub const CUT_SHARE: f32 = 0.8;

/// What a grain is about, and what becomes of the ones nobody picks up. See `crate::ether`.
pub mod ether {
    pub const ETHER_MAX: f32 = 100.;
    /// What an empty gun takes from the purse for a shot, and a dry lamp in a second.
    pub const ETHER_SHOT: f32 = 8.;
    pub const LAMP_DRINKS: f32 = 0.9;
    /// Free grains there may be. More, and the oldest go.
    pub const GRAINS_MAX: usize = 16_000;
    /// Pieces that fly as one, at once.
    pub const PIECES: usize = 64;
    /// Heaps are measured in eighths of a tile, and this many grains there lie one deep.
    pub const HEAPS: usize = 8;
    pub const LAYER: u16 = 9;
    /// Grains fly to a player this near who is looking at them.
    pub const UNRAVEL_REACH: f32 = 3.4;
    /// Left alone this long, they go looking for company. Those worth nothing sink away after this long instead.
    pub const STIR_AFTER: f32 = 6.;
    pub const DUST_LASTS: f32 = 20.;
    pub const CREEP: f32 = 1.3;
    pub const CREEP_SEES: f32 = 9.;
    /// Grains that can climb onto bodies in one step, and that are taken back before anyone is told.
    pub const JOIN_AT_ONCE: u32 = 80;
    pub const KNITS: u32 = 120;
    /// Ether's worth of grains on one tile that will stand up, and how many may be standing.
    pub const HUSK_WORTH: f32 = 6.;
    pub const HUSKS_MAX: usize = 3;
    pub const HUSK_HP: i32 = 5;
    /// The share of their ether that getting up costs the pieces that do it: they do it a few times, and then lie.
    pub const HUSK_RISES_FOR: f32 = 0.3;
    /// Seconds until one that lies in pieces is no more than its pieces.
    pub const DEAD_LEAVE: f32 = 10.;
    /// Seconds a rising Husk waits for enough of them to climb in.
    pub const HUSK_GIVES_UP: f32 = 6.;
    /// The share of a body it cannot do without.
    pub const ENOUGH: f32 = 0.18;
    /// The lantern's beam: a share of how far it shows, and half its width.
    pub const BEAM_REACH: f32 = 0.65;
    pub const BEAM_HALF: f32 = 0.42;
    pub const WOOD_BURNS: f32 = 7.;
    pub const SPILL_BURNS: f32 = 4.5;
    pub const FIRES_MAX: usize = 40;
    /// Ten times a second for a grain alight on a body: the chance that each neighbour catches (by its stuff), and that it
    /// burns out.
    pub const CATCHES: f32 = 0.7;
    pub const BURNS_OUT: f32 = 0.08;
    pub const BLADE_BURNS: f32 = 10.;
    /// How much of what comes off furniture lies about as grains.
    pub const CRUMBS: f32 = 0.35;
    /// The share of a blow's harm that armour takes when it takes all of the blow.
    pub const ARMOUR_SPARES: f32 = 0.85;
    /// A blow that takes this share of a weapon strikes it out of the hand. It lies there so long, whose it was looks for it
    /// from this far, and picks it up from so near, in so many seconds.
    pub const KNOCKED: f32 = 0.10;
    pub const LOST_LASTS: f32 = 25.;
    pub const FETCHES: f32 = 9.;
    pub const PICKS_UP: f32 = 0.55;
    pub const STOOPS: f32 = 0.45;
    /// Radians of lean over the sound leg, and forward at full loss of support.
    pub const LIMP_LEANS: f32 = 0.33;
    pub const CRAWL_LEANS: f32 = 1.38;
    /// A share of the figure's height by which its centre comes back as it goes down.
    pub const CRAWL_CENTRE: f32 = 0.44;
    /// A share of maximum crawl effort, in tiles a step, and the length of one pull in seconds.
    pub const CRAWL_STEP: f32 = 0.018;
    pub const CRAWL_CYCLE: f32 = 0.72;
    /// Radians through which a sound arm reaches for a hold.
    pub const CRAWL_REACH: f32 = 0.48;
    /// Radians a crawling creature raises its face if it still sees.
    pub const CRAWL_LOOK: f32 = 1.08;
    /// How much the chest follows the reach as it lies low, and how much pull continues between arm strokes.
    pub const CRAWL_TIPS: f32 = 0.3;
    pub const CRAWL_TRACTION: f32 = 0.58;
    /// A loss of this share of a leg in one cut takes its weight off it.
    pub const LOSES_FOOTING: f32 = 0.22;
    /// Seconds before a fallen body tries to catch itself, and strength it regains per second.
    pub const CRAWL_DAZED: f32 = 0.1;
    pub const CRAWL_RECOVERS: f32 = 3.4;
    /// Drops for every grain cut away, the most that can be waiting to come out, and how fast they do: so many, every so many steps.
    pub const DRIPS: f32 = 0.12;
    pub const LEAK_MAX: f32 = 160.;
    pub const DRIPS_AT_ONCE: f32 = 3.;
    pub const DRIP_EVERY: u32 = 4;
    /// Iron grains that bile takes off whoever stands in it, five times a second.
    pub const EATS: usize = 14;
    /// Four times a second: the chance that fire runs on along something spilt.
    pub const RUNS: f32 = 0.6;
    /// How near the Warden must be to reach into the purse, and what it takes in a second.
    pub const PULL_REACH: f32 = 3.;
    pub const PULLS: f32 = 9.;
}

/// What the player carries, as it wears. See `crate::gear`.
pub mod gear {
    /// What a blow all of which meets iron or stone takes off an edge, what is left of its bite on armour when there is no edge
    /// to speak of, and how many notches that is.
    pub const WEAR: f32 = 0.04;
    pub const KEEN_LEAST: f32 = 0.5;
    pub const NICKS: u32 = 8;
    /// How far gone an edge is before it is worth anybody's while, and the ether it takes from there and from a cracked glass.
    pub const MENDS_AT: f32 = 0.25;
    pub const EDGE_ETHER: f32 = 10.;
    pub const GLASS_ETHER: f32 = 6.;
    pub const MEND_PRICE: i32 = 1;
    /// The share of a suit that has to be left for it to come down as one, with which nobody needs another, and that will not
    /// hang on by itself. How long it lies there.
    pub const SUIT_LEAST: f32 = 0.25;
    pub const SUIT_FULL: f32 = 0.95;
    pub const SUIT_HANGS: f32 = 0.06;
    pub const SUIT_LASTS: f32 = 60.;
    /// What stopping one life's worth of a blow takes off a suit; and how much further a whole one is heard, as a share.
    pub const BLOW_CHIPS: f32 = 0.34;
    pub const PLATES_LOUD: f32 = 0.6;
    /// Worn mass as a share of a full suit of iron. Intact iron is heavy.
    pub const MEDIUM_LOAD: f32 = 0.24;
    pub const HEAVY_LOAD: f32 = 0.68;
    /// Walking and running speed, as shares of the speed when lightly laden.
    /// Express equipment weight in kilograms, balancing it against the weight of an iron suit.
    pub const IRON_SUIT_KG: f32 = 23.;
    /// Loose grains of iron for the smaller fastenings in Orra's cut.
    pub const WATCH_IRON: u16 = 12;
    /// Iron grains in the first chest plates Orra fits from loose stock.
    pub const WATCH_PLATES: u16 = 32;
    /// Lamp oil spent on one bath for the held iron of a fitted coat.
    pub const WATCH_BATH_OIL: f32 = 15.;
    pub const WATCH_BATH: gem_matter::Stuff = gem_matter::Stuff::Oil;
    /// Heat of Orra’s forge, in the game’s grain heat scale.
    pub const WATCH_BATH_HEAT: u8 = 60;
    /// What Orra takes to work the held grains of each fit and to put her mark on a worked coat.
    pub const QUILT_TOGGLES: u16 = 8;
    pub const REED_SPLINTS: u16 = 6;
    pub const KILN_TILES: u16 = 10;
    /// Plate grains in the first stone apron fitted above.
    pub const KILN_FIRST_PLATES: u32 = 160;
    /// Plate grains in the first harness Orra fits from loose light stone.
    pub const MIRROR_FIRST_PLATES: u32 = 360;
    pub const MIRROR_SPARES: u16 = 6;
    pub const COAT_SIGNING: i32 = 4;
    pub const SIGNED_REWORK: u16 = 2;
    /// Shares of chill, noise and scald the worked parts keep off. A hard face gives up a share of its bite advantage as cushioning.
    pub const QUILT_WARMTH: f32 = 0.40;
    /// A fastened quilt traps air even when it only covers the chest.
    pub const QUILT_PAD_WEIGHT: f32 = 16.;
    pub const REED_HUSH: f32 = 0.45;
    pub const KILN_SHADE: f32 = 0.45;
    /// Seated stone tiles shield the front of the wearer even before the whole coat is covered.
    pub const KILN_TILE_WEIGHT: f32 = 6.;
    pub const MIRROR_FACE: f32 = 0.6;
    /// Bounds for the compressed text and unpacked plate record, in bytes.
    pub const WATCH_RECORD_MOST: usize = 1 << 18;
    /// The chest band that keeps iron, in tiles on the coat at rest.
    pub const WATCH_CHEST_LOW: f32 = 0.60;
    pub const WATCH_CHEST_HIGH: f32 = 1.37;
    pub const WATCH_CHEST_SIDE: f32 = 0.24;
    pub const MEDIUM_KG: f32 = 9.;
    pub const HEAVY_KG: f32 = 20.;
    pub const LOAD_GAIT: [(f32, f32); 3] = [(1., 1.), (0.94, 0.89), (0.85, 0.75)];
    /// Oil: out at once when the glass goes, then in a second, in one drop, and down to where the crack is. Cells it wets.
    pub const LAMP_GULP: f32 = 6.;
    pub const LEAKS: f32 = 0.7;
    pub const LAMP_DRIP: f32 = 0.7;
    pub const LEAKS_TO: f32 = 40.;
    pub const OIL_POURS: f32 = 0.6;
}

/// What is in the lantern. See `crate::lantern`.
pub mod lantern {
    /// Less than this on the floor, in measures of the lantern's hundred, is not worth filling it with.
    pub const WORTH_STOOPING: f32 = 5.;
}

/// Pools, and what they come out of. How each stuff behaves is in `gem_matter::bank`.
pub mod wet {
    /// Cells across a tile, how many may be wet at once, and how many one pour can look at.
    pub const CELLS: i32 = 4;
    pub const POOLS_MAX: usize = 4096;
    pub const REACHES: usize = 420;
    /// Less than this is no water, it is what the sums leave over.
    pub const REST: f32 = 1e-5;
    /// What one drop adds to a cell.
    pub const DROP: f32 = 0.10;
    /// Cells' worth of water that puts out a burning tile, and is gone in doing it.
    pub const QUENCHES: f32 = 0.8;
    /// Cells' worth of what heaps that puts out a burning tile. It stays there.
    pub const SMOTHERS: f32 = 3.;
    /// Cells' worth in a barrel, and how much runs out of a hole in a second.
    pub const BARREL_HOLDS: f32 = 34.;
    pub const BARREL_RUNS: f32 = 6.;
    /// And in a sealed jar.
    pub const JAR_HOLDS: f32 = 10.;
    /// What a charge that runs through a pool does to whoever stands in it, and to whoever does so in iron.
    pub const ARC_HURTS: i32 = 1;
    pub const ARC_IRON: i32 = 3;
    /// How likely in a second a skeleton is to go over on oil, and on the rest by `bank::slides`.
    pub const SLIPS: f32 = 0.7;
    /// Fire goes one grain further in so many steps, and leaves nothing worth the name of what is down to this share.
    pub const PROP_BURNS: u32 = 14;
    pub const PROP_ASH: f32 = 0.2;
    /// So many grains will not carry a piece of furniture; and how it comes down when its feet are gone, tiles a second each second.
    pub const PROP_FOOT: u16 = 24;
    pub const PROP_FALLS: f32 = 6.;
}

/// What the building takes, and what it does when it has had enough. See `crate::building`.
pub mod building {
    /// Tiles of wall that keep their marks, and how many each. More, and the oldest wall is whole again.
    pub const MARKED_MAX: usize = 240;
    pub const CHIPS_MAX: usize = 16;
    /// How wide a hole one of damage makes; it goes with the cube root. And the widest there is.
    pub const CHIP: f32 = 0.08;
    pub const CHIP_MOST: f32 = 0.42;
    /// A glancing impact can still take a shallow chip from a brittle wall.
    pub const WALL_SCAR: f32 = 0.55;
    /// So many grains of what comes out of one hole fly as chips; the rest is at the wall's foot at once.
    pub const CHIPS_FLY: u32 = 6;
    /// A bomb against a wall, in the same measure as a blade, and the bites it takes out of each face.
    pub const BLAST: f32 = 48.;
    pub const BLAST_CHIPS: usize = 4;
    /// What a cracked tile of wall takes in all: a bomb is enough for two, a sword wants six good blows for one.
    pub const WALL_STANDS: f32 = 12.;
    /// A blunt head drives already cracked brittle masonry apart, by its heft and how square it struck.
    pub const CRACK_CRUSH: f32 = 0.3;
    /// How many places on a floor are cracked through, how thick, how far from each other, and how many steps one has to save.
    pub const WEAK_PLACES: usize = 3;
    pub const WALL_THICK: i32 = 2;
    pub const WEAK_APART: i32 = 8;
    pub const WEAK_SAVES: i32 = 5;
    /// No blade is long enough to bite stone from further off than this.
    pub const WALL_REACH: f32 = 1.6;
    pub const WALL_CRUMBS: usize = 220;
    pub const FALL_HEARD: f32 = 16.;
    /// The share of what comes loose that is too fine to fall at once: under an edge or a point, under something blunt, by a blast, and
    /// of all that stood in a tile of wall that comes down. And no more grains of it at a time than this.
    pub const DUST_CUT: f32 = 0.01;
    pub const DUST_CRUSHED: f32 = 0.4;
    pub const DUST_BLAST: f32 = 0.04;
    pub const DUST_FALLS: f32 = 0.02;
    pub const DUST_MOST: f32 = 512.;
    /// Tilefuls of it that a tile is given at the most, and how fast it goes off, in tiles a second.
    pub const DUST_EACH: f32 = 0.9;
    pub const DUST_FLUNG: f32 = 0.8;
    /// A pillar, across, for a blade.
    pub const PILLAR_R: f32 = 0.42;
    /// A roof: how long it warns, what it does to whoever is there, and how far it is heard.
    pub const ROOF_WARNS: f32 = 1.5;
    /// Seconds in which whatever comes down on the player is one fall, and costs one heart.
    pub const ONE_FALL: f32 = 4.;
    pub const ROOF_HURTS: i32 = 6;
    pub const ROOF_HEARD: f32 = 22.;
    /// A door: what one of damage takes out of it if it were made of nothing much, what it needs to hang, and how many planks
    /// the rest of it goes in. How near a bomb takes it all at once, how long wood feeds a fire, and how often that goes on.
    pub const DOOR_BITE: f32 = 0.07;
    pub const DOOR_STANDS: f32 = 0.6;
    pub const DOOR_PLANKS: usize = 5;
    pub const DOOR_BLAST: f32 = 2.4;
    pub const DOOR_BURNS: f32 = 14.;
    pub const DOOR_BURN_EVERY: u32 = 30;
    pub const DOOR_HEARD: f32 = 12.;
    pub const DOOR_FALLS_HEARD: f32 = 18.;
    /// How far up a door goes when it is open.
    pub const DOOR_LIFTS: f32 = crate::map::DOOR_H - 0.12;
    pub const DOOR_OPEN_SPEED: f32 = 6.;
    /// How many quarters of a turn a leaf makes that would shut off the way with the first: round until it lies in the wall beside its doorway.
    pub const DOOR_FOLDS: f32 = 2.;
    /// How many tiles from its doorway there may still be a way round an open leaf. A longer way than that is none.
    pub const DOOR_ROUND: i32 = 6;
    /// How far a sliding leaf goes into its jamb, in tiles.
    pub const DOOR_SLIDES: f32 = gem_matter::doors::DOOR_W + 0.12;
    /// The share of a leaf a kick can take off at the latch.
    pub const DOOR_LATCH_BITE: f32 = 0.05;
    /// How much of a swing a kicked leaf covers each second.
    pub const DOOR_KICK_SWING: f32 = 9.;
}

/// Pieces of what has been broken, falling and lying. See `crate::shards`. What they weigh is in grains of stone.
/// What lies about loose. Speeds in tiles a second, places in tiles.
pub mod lying {
    /// So many ways up are tried, to find what a thing can lie on.
    pub const WAYS: usize = 700;
    /// What is set down on something lies as high as that is so near its middle.
    pub const SET_WITHIN: f32 = 0.2;
    /// It does not stay on a side that has its middle so many times as high as the lowest one has.
    pub const STANDS_UP: f32 = 1.45;
    /// As cosines: two sides are never nearer to each other than this, and a side is lower than all within this of it.
    pub const SIDES_APART: f32 = 0.8;
    pub const SIDES_ROUND: f32 = 0.93;
    /// How steeply one has to look down for a blade to come near the floor.
    pub const LOOKS_DOWN: f32 = 0.35;
    /// How fast it comes out of what it was in, sideways, and how it turns.
    pub const OUT: (f32, f32) = (0.4, 1.1);
    pub const SPINS: f32 = 5.;
    /// From how high: out of something broken, and out of a hand.
    pub const FROM_BOX: f32 = 0.4;
    pub const FROM_HAND: f32 = 0.9;
    /// What a knock moves at its full speed, in grains of stone, and the least and most that weight makes of it.
    pub const LIGHT: f32 = 300.;
    pub const HEFTS: (f32, f32) = (0.5, 1.2);
    /// How it turns for each tile a second.
    pub const ROLLS: f32 = 4.;
    /// A blow or a kick: along the floor, and up. How wide a kick is, and how near the eye must be to it for a blade.
    pub const KNOCKED: (f32, f32) = (2.6, 1.5);
    pub const KICKS_WIDE: f32 = 0.6;
    pub const STRUCK_WITHIN: f32 = 0.3;
    /// The same of a ball that hits it.
    pub const SHOT: (f32, f32) = (4., 2.);
    /// The same of a blast beside it.
    pub const BLOWN: (f32, f32) = (5., 4.);
    /// Feet kick it from this speed on, this near, with this much of their speed, off to the side by so much, and up.
    pub const KICKS_AT: f32 = 0.8;
    pub const KICKS_WITHIN: f32 = 0.22;
    pub const KICKS: f32 = 0.45;
    /// Nobody's foot is faster than this, wherever they were a step ago.
    pub const KICKS_MOST: f32 = 6.;
    pub const KICKS_ASIDE: f32 = 4.;
    pub const KICKS_UP: f32 = 0.5;
    /// What is drawn to the player comes down so far from them, turning as fast as this.
    pub const ARRIVES: f32 = 0.7;
    pub const DRAWN_SPINS: f32 = 6.;
    /// It is heard when it comes down faster than this.
    pub const HEARD: f32 = 0.6;
    /// What comes down hard makes it hop: so far off, so much for how hard, and not for less than this.
    pub const JOLT_FAR: f32 = 1.6;
    pub const JOLTS: f32 = 0.3;
    pub const JOLT_LEAST: f32 = 0.5;
    /// How often, in steps, it is looked whether each still has ground under it and can be got at; how far off a place is sought.
    pub const LOOKS_EVERY: u32 = 64;
    pub const BESIDE: i32 = 8;
}
/// The satchel off the back: see `crate::bags`.
pub mod bags {
    /// The places of the belt, which stay on; and how many there are in a satchel, across and deep.
    pub const BELT: usize = 4;
    pub const WIDE: usize = 4;
    pub const DEEP: usize = 3;
    /// How far from one another the middles of two are at least, whichever way they are turned.
    pub const APART: f32 = 1.6;
    /// How wide each is, in tiles, and how thick the leather under it.
    pub const EACH: f32 = 0.31;
    pub const BOTTOM: f32 = 0.06;
    /// How high the middle is of the tallest that stands in it: looked over that high, it is still looked into.
    pub const MOUTH: f32 = 0.44;
    /// How far before the feet its middle is set down, and from how far off it is reached.
    pub const OUT: f32 = 0.95;
    pub const REACH: f32 = 1.7;
    /// How far behind that its flap lies, which wants room as well where there is any.
    pub const FLAP: f32 = 0.95;
    /// How near the line of the eyes goes by a grain that it is on, and by one that it is next to.
    pub const ON: f32 = 0.03;
    pub const NEXT_TO: f32 = 0.09;
    /// How often what stands too close to another is moved aside, and how near the edge of its own place that may bring it.
    pub const ASIDE: usize = 24;
    pub const KEEPS: f32 = 0.012;
    /// How fast what stands in it flies when it is struck, in tiles a second: from a blade like a sword or lighter, and at the most, as
    /// from a boot. How much of that is upward as well.
    pub const FLINGS: (f32, f32) = (4.2, 5.);
    pub const FLINGS_UP: f32 = 0.9;
    /// How many fly for each tile a second, and how far apart they go: so many radians for each tile that one stands aside of the blow.
    pub const EMPTIES: f32 = 0.5;
    pub const FANS: f32 = 0.8;
}
/// What becomes of flasks out of the hand: see `crate::carried`.
pub mod carried {
    /// What a flask holds, in cells of a pool: a jar holds `props::JAR_HOLDS`.
    pub const HOLDS: f32 = 3.;
    /// How hard a blast must still push there for glass to break (`Push::hard`): the nearer half of its reach and a little more.
    pub const BLASTS: f32 = 0.4;
    /// How fast it sends the sherds, in tiles a second, and how much of that is upward as well.
    pub const SHERDS: (f32, f32) = (5., 0.4);
    /// Tiles a second straight into something that fired clay so thin does not stand. What is let go of, kicked or tossed to a place
    /// comes down with 8 at the most, turning as it goes. What has fallen further than a storey, or is flung into a wall, comes with more.
    pub const BREAKS: f32 = 8.5;
    /// From how near one sees what came out of it, in tiles: as far as one throws.
    pub const SEEN: f32 = 14.;
}
/// What is thrown or put down out of the satchel: see `crate::tossing`.
pub mod tossing {
    /// Seconds held, and the strength of the corresponding deliberate release.
    pub const CHARGES_AT: [f32; 2] = [0.26, 0.72];
    pub const CAST_SPEED: [f32; 3] = [0.73, 1.12, 1.63];
    /// A star flies lower and faster than the ordinary toss.
    pub const STAR_SPEED: [f32; 3] = [5.8, 7.3, 8.6];
    pub const STAR_LIFT: f32 = 0.045;
    pub const STAR_SPIN: f32 = 18.;
    pub const STAR_NOISE: f32 = 2.4;
    pub const STAR_HIT_MIN: f32 = 3.2;
    pub const STAR_FLIGHT: f32 = 0.58;
    pub const STAR_HARM: i32 = 2;

    /// How far off the feet a hand lays something down, in tiles, and how near them at the least.
    pub const ARM: f32 = 1.25;
    pub const FEET: f32 = 0.35;
    /// How far before the eyes it leaves the hand that throws, and how high that is; and how high the one that lays down.
    pub const HAND: f32 = 0.35;
    pub const HIGH: f32 = 1.15;
    pub const LAID: f32 = 0.2;
    /// Tiles a second of what weighs as much as `lying::LIGHT`: with all one has, and over the ground when a place is meant that is
    /// looked at. How far off that may be, and how much of the way is made in the air: the rest it slides.
    pub const THROWS: f32 = 9.;
    pub const LOBS: f32 = 5.;
    pub const SHORT: f32 = 0.95;
    pub const FAR: f32 = 6.;
    /// What is thrown with care loses this share of its way with every step that it touches something: flasks are round.
    pub const STAYS: f32 = 0.8;
    /// It rises no higher than this over the hand: there are lintels, and lamps on chains.
    pub const RISES: f32 = 0.45;
    /// The least it is in the air, in seconds; how much over the line of the eyes it goes when they are on nothing near; and how
    /// fast it turns, in radians a second.
    pub const UP: f32 = 0.35;
    pub const LIFT: f32 = 0.2;
    pub const TURNS: f32 = 6.;
    /// The dust that shows the way it would take: a grain for so many steps, no more steps than that, its colour, and how many lie
    /// how far round the place it comes down on.
    pub const EVERY: usize = 2;
    pub const LONGEST: usize = 120;
    pub const SHOWN: [u8; 3] = [214, 204, 184];
    /// Nearer than this to who throws, in tiles, none is shown.
    pub const CLEAR: f32 = 0.9;
    pub const RING: usize = 12;
    pub const ROUND: f32 = 0.2;
}
/// Weapons that are thrown: see `crate::lost::hurled`. Weights are in grains of stone, a knife being 350, a sword 690 and a maul 1900.
pub mod hurled {
    /// Tiles a second of what weighs `EASY` less what the arm itself weighs in a throw, which is `ARM_WEIGHS`.
    pub const SPEED: f32 = 9.8;
    pub const EASY: f32 = 650.;
    pub const ARM_WEIGHS: f32 = 350.;
    /// How far it turns on a tile of its way, in radians, for each time it is as hard to swing as `gem_matter::arms::Shape` counts, where a
    /// knife is 36 and a maul 680: twice as hard is half as far. And the furthest anything turns.
    pub const TURNS: f32 = 94.;
    pub const TURNS_MOST: f32 = 3.;
    /// With more than this share of its weight at the far end of it, what is long and pointed goes point first.
    pub const LEADS: f32 = 0.5;
    /// Slower than this, in tiles a second, it does nobody any harm. How far from its line somebody is still met, in tiles.
    pub const HARMLESS: f32 = 3.2;
    pub const THICK: f32 = 0.08;
    /// Weight times the square of the speed for one of harm with a point or an edge. The most it ever does.
    pub const HARMS: f32 = 14000.;
    pub const MOST: i32 = 6;
    /// The share of that which is left where it lands blunt: with no head to speak of, and with one that weighs `HEAD` times a blade.
    pub const CLUBS: (f32, f32) = (0.5, 0.8);
    pub const HEAD: f32 = 8.;
    /// So many grains of what is nothing but blunt count for a sword's blade.
    pub const BLADE: f32 = 690.;
    /// Weight times speed that pushes somebody back by a tile.
    pub const SHOVES: f32 = 25000.;
    /// How far before the place it meets the line of it is looked along, in tiles.
    pub const EYE: f32 = 0.75;
    /// How far it is heard for each of harm it could have done, in tiles, and the share of that a point keeps to itself in what is soft.
    pub const RINGS: f32 = 2.;
    pub const HUSHED: f32 = 0.6;
    /// The share of its speed that what is blunt has left, back the way it came.
    pub const REBOUNDS: f32 = 0.25;
    /// How fast a long one goes over that came down on its end, in radians a second. After so many seconds it stays as it is.
    pub const TIPS: f32 = 3.;
    pub const SETTLES: f32 = 2.5;
    /// What is lower than so many grains touches the ground, for one that goes over.
    pub const FLAT: f32 = 1.5;
}
pub mod shards {
    /// How many there may be at once, and how many grains it takes to be one.
    pub const MOST: usize = 40;
    /// How many of them may be on their way at once; and how many grains' worth of them breaks in one step.
    pub const MOVING: usize = 24;
    pub const BREAKS: usize = 1500;
    pub const LEAST: usize = 40;
    /// A grain inside a thing stands for so many on its face.
    pub const CORE_WEIGHS: f32 = 3.;
    /// What a blow still sends flying; what a whole pillar comes to; and what is small, and does not lie there long.
    pub const LIGHT: f32 = 150.;
    pub const WHOLE: f32 = 6000.;
    pub const SMALL: f32 = 200.;
    /// Grains that one of damage takes out of anything built, if it were made of nothing much.
    pub const BITE: f32 = 360.;
    /// And no more than this share of all there was of it.
    pub const BITE_MOST: f32 = 0.16;
    /// How much more it takes to cut timber that is solid than the same of it in boards; and iron.
    pub const BINDS: (f32, f32) = (12., 3.);
    /// How hard one of damage knocks against what is left, and a blast a tile off: as a weight that far out from its middle.
    pub const KNOCKS: f32 = 1000.;
    pub const BLAST_KNOCKS: f32 = 800_000.;
    /// How much of its lean is left to what has a roof on its head.
    pub const HELD: f32 = 0.3;
    /// Less than this share of the whole asks nothing of what is under it.
    pub const TRIFLE: f32 = 0.08;
    /// What is left of a cut is cracked and splintered: less of it than this share of what was there bears no more than so little of the whole.
    pub const FRAYED: (f32, f32) = (0.16, 0.01);
    /// How much further than it was made to it may lean.
    pub const LEANS_ON: f32 = 1.3;
    /// Which way a thing goes over that was cut through: how much the blow says, the slope, and the notch, against how far out it leaned.
    pub const WITH_BLOW: f32 = 0.6;
    pub const DOWNHILL: f32 = 1.6;
    pub const BY_NOTCH: f32 = 0.2;
    /// What an old lean has to say to that at most, and how far ahead a struck thing goes for each step aside.
    pub const LEANS_MOST: f32 = 0.35;
    pub const AHEAD: f32 = 0.4;
    /// A limb that comes to a stop bears so many times what hangs on it, for each tile a second; it snaps in so many places at
    /// once, and nothing less than this share of the whole counts.
    pub const LANDS: f32 = 0.5;
    pub const SNAPS: usize = 2;
    pub const SNAPS_OFF: f32 = 0.01;
    /// From what speed it is asked, and how often a piece may have snapped.
    pub const LIMB_BEARS: f32 = 1.2;
    pub const LIMB_WEARS: u8 = 8;
    /// So many boughs come off by one blow at most.
    pub const LIMBS: usize = 4;
    /// Seconds that the crushed foot of something undermined grinds before the thing goes over: time to look up and step aside.
    pub const GRINDS: f32 = 0.8;
    /// How far over it is, in radians, when it lets go of what it stood on.
    pub const LETS_GO: f32 = 0.9;
    /// Nothing falls faster than this in here.
    pub const FASTEST: f32 = 9.;
    /// What comes down is kept away from while its middle is higher than this over the ground, and so far beyond its own reach, in tiles.
    pub const FEARED: (f32, f32) = (0.5, 0.3);
    /// How it bounces, from how fast, and how it grates along.
    pub const BOUNCES: f32 = 0.6;
    pub const RUBS: f32 = 0.55;
    /// And how on the fresh cut of a stump, which is smooth: nothing stays standing on what it was cut from.
    pub const SLIPS: f32 = 0.05;
    /// Seconds after which it lies, whatever it still wants.
    pub const SETTLES: f32 = 8.;
    /// Seconds of hardly moving after which it lies for good, until something strikes it.
    pub const LIES: f32 = 0.25;
    /// Every so many steps it is asked whether there is still something so close under what lies.
    pub const ASKS_EVERY: u32 = 8;
    pub const LIES_ON: f32 = 0.12;
    /// If there is not, it is let go for so many steps, to try; it falls if it is faster than this by then, or than so much of
    /// it as it pulls less than stone does. With nothing to hold it, stone would be going at 0.9.
    pub const TRIES: usize = 4;
    pub const FALLS_AT: f32 = 0.4;
    /// And in which those that broke apart are out of each other's way.
    pub const PARTS_IN: f32 = 0.45;
    /// Where it hits, so far round it is chips; into how many it may go at once, and how often over.
    pub const CHIPS: f32 = 0.1;
    pub const PIECES: usize = 10;
    pub const WEARS: u8 = 2;
    /// So often, in steps, roofing that lies there settles into the heaps while there are more pieces than there may be.
    pub const SETTLES_EVERY: u32 = 6;
    /// What is heavy enough to do harm, and how heavy times how fast it takes to cost you a life.
    pub const HURTS: f32 = 250.;
    pub const HURTS_YOU: f32 = 2500.;
    /// What is so far under the ground beside it is stopped by the side of that, and does not come up onto it, in tiles.
    pub const BRINK: f32 = 0.45;
    /// How much room somebody needs over their feet.
    pub const TALL: f32 = 1.5;
    /// How high somebody steps without thinking of it; and seconds of leaning on it until it goes.
    pub const STEPS: f32 = 0.38;
    pub const GIVES: f32 = 1.6;
    /// The furthest somebody is moved in one step out of what lies against them, however many pieces that is, in tiles.
    pub const PUSHES: f32 = 0.08;
    /// What hangs this high over the floor is over everybody's head.
    pub const HEAD: f32 = 1.75;
    /// A piece that weighs so little against how much there is of it stays where it is in the air.
    pub const HANGS: f32 = 0.04;
    /// How fast a blast sends what lies next to it.
    pub const BLOWN: f32 = 5.;
    /// What weighs this much is not blown to pieces where it stands.
    pub const STOUT: f32 = 1500.;
    /// Seconds a small one lies there, and a big one.
    pub const LASTS: (f32, f32) = (60., 400.);
}

/// Furniture that is pushed: see `core::bowled`.
pub mod bowled {
    /// From this speed on a thing is off its feet and gone, tiles a second; and how fast at most.
    pub const GOES: f32 = 2.5;
    pub const FASTEST: f32 = 9.;
    /// What a leg does not lift at all, in grains of stone. Of what weighs next to nothing: how much of its speed is upwards, and how
    /// many radians it turns for each tile. What is too heavy for that turns by the first of these two, and drags so much on the floor.
    pub const LEG_LIFTS: f32 = 3200.;
    pub const LIFTS: f32 = 0.7;
    pub const ROLLS: f32 = 0.35;
    pub const TURNS: f32 = 1.4;
    pub const DRAGS: f32 = 0.45;
    /// How much of the room round a vessel is in it.
    pub const ROOM_IN: f32 = 0.6;
    /// What goes over its own foot is at least so much faster than it needs to be at the top of that, and at most, radians a second.
    pub const SPARE: (f32, f32) = (0.25, 0.75);
    /// So much weight times speed coming down is felt by whoever stands near.
    pub const FELT: f32 = 9000.;
    /// What a push comes to as a knock against what has a roof on its head, for each grain of stone at a tile a second.
    pub const KNOCK_OF: f32 = 20.;
    /// It is open once less than this share of it holds together.
    pub const OPENS: f32 = 0.93;
    /// How much of a push a door bears, for each grain's worth that its stuff bears pulled; how many times that with planks across it;
    /// and what a push that is nearly enough does to it, in blows of one.
    pub const DOOR_BEARS: f32 = 200.;
    pub const PLANKS_BEAR: f32 = 2.;
    pub const DOOR_SPLITS: f32 = 5.;
}

/// Rooms made of something. See `crate::made`.
pub mod made {
    /// Length in tiles of the iron strip, and ice in pool cells across its missing joint.
    pub const STRIP: i32 = 6;
    pub const CRYSTAL: f32 = 12.;
    /// What lies under a gate from the start, in full cells.
    pub const WEPT: f32 = 3.;
    /// How many there may be on each floor, by depth - 1, and how far from the way in the first may be, in rooms.
    pub const MOST: [usize; 3] = [1, 2, 2];
    pub const FROM: i32 = 2;
    /// Floor a room must have before it is worth filling, in tiles.
    pub const ROOMY: usize = 45;
    /// Dry floor kept between a doorway and the edge of anything that lies there, in tiles.
    pub const DOORSTEP: f32 = 1.5;
    /// What each of them starts with, in full cells.
    pub const SLAG: f32 = 24.;
    pub const BILE: f32 = 10.;
    pub const LEAK: f32 = 14.;
    pub const RUN: f32 = 14.;
    pub const TRAIL: f32 = 5.;
    pub const BLOOD: f32 = 16.;
    /// How far from a forge a tub of oil stands, in tiles.
    pub const OIL_OFF: f32 = 2.9;
    pub const VENOM: f32 = 11.;
    /// And how far from any door whoever lies in it must be, in tiles times tiles.
    pub const VENOM_OFF: i32 = 11;
    /// Of so many urns one is a jar of balm, one of quicksilver and three are poison, if they stand this far from a door, in tiles times
    /// tiles. With one in 15 there is a jar of poison on every twelfth floor or so.
    pub const JARS_ONE_IN: u32 = 15;
    pub const JARS_OFF: i32 = 9;
    /// Each patch of it, in cells: over the sleepers, and over the dead.
    pub const CREEPER: f32 = 180.;
    pub const FUNGUS: f32 = 50.;
    pub const CAULDRON_HOLDS: f32 = 40.;
    /// A source looks this often, in steps, whether its pool has shrunk, and then gives this much at most.
    pub const TOPS_EVERY: u32 = 30;
    pub const TOPS_UP: f32 = 3.;
    /// Cells' worth of something wet about a forge that puts it out.
    pub const DROWNS: f32 = 2.5;
    /// Slag this deep burns a foot. A few drops of it do not.
    pub const SEARS: f32 = 0.35;
    /// How near a sac is too near when it goes. A blade reaches further, just.
    pub const BURSTS: f32 = 1.4;
}


/// The Crown Warden: see `crate::crown`.
pub mod crown {
    /// How far from its middle a blade finds it, how far anybody is kept from there, and how far out its feet go.
    pub const GIRTH: f32 = 0.9;
    pub const STANDS: f32 = 0.95;
    pub const FOOT: f32 = 1.45;
    /// Seconds from one blow to the next with its fire starved, and with it fed.
    pub const SLOWEST: f32 = 4.4;
    pub const QUICKEST: f32 = 3.4;
    /// What it is fed by the forge, and by each brazier. Together they are 1.
    pub const FROM_FORGE: f32 = 0.6;
    pub const FROM_BRAZIER: f32 = 0.1;
    /// How far up it the slag's heat goes.
    pub const STOKED: f32 = 2.4;
    pub const FADES: f32 = 0.64;
    /// Grains that find their place again each time, and how many steps are between.
    pub const MENDS: usize = 8;
    pub const MENDS_EVERY: u32 = 12;
    /// Steps in which slag goes a cell further, and how far from the middle of the forge it comes out.
    pub const RUNS_EVERY: u32 = 6;
    pub const MOUTH: f32 = 0.6;
    /// Slag that it throws after a blow with its breast open, in grains, and how many in a step.
    pub const SPILLS: f32 = 110.;
    pub const THROWS: usize = 4;
    /// How far out the fire reaches that stands out of its open breast.
    pub const BLAZES: f32 = 5.5;
    /// A blow is over after so long; with one arm a sweep takes that much longer to raise.
    pub const RECOVERS: f32 = 0.6;
    pub const ONE_ARM: f32 = 0.6;
    /// Head down: how long it is drawn back for, how fast it goes and how far, how wide it is, and how near is a hit.
    pub const RAM_TELL: f32 = 1.2;
    pub const RAM_SPEED: f32 = 12.;
    pub const RAM_GOES: f32 = 7.5;
    pub const RAM_WIDE: f32 = 0.8;
    pub const RAM_TOUCHES: f32 = 1.2;
    /// How fast whoever it runs into goes aside.
    pub const THROWN: f32 = 12.;
    /// From how far off it does that to somebody, and how often to somebody nearer.
    pub const RAM_FROM: f32 = 2.8;
    pub const RAMS_NEAR: f32 = 0.35;
    /// How fast it drags itself back.
    pub const DRAGS: f32 = 1.4;
    /// Seconds it reels for: after a plate, against a wall, and under a pillar, which is longer than a roof takes to come down.
    pub const FLINCHES: f32 = 0.7;
    pub const DAZED: f32 = 1.4;
    pub const STUNNED: f32 = 2.8;
    pub const WALL_MARRED: f32 = 9.;
    /// How long there is to see it come down.
    pub const FALLS: f32 = 2.6;
    /// Seconds after that in which one sees what it stood on, and how far from its middle the floor goes.
    pub const GAPES: f32 = 4.;
    pub const GAP: f32 = 1.8;
    /// No nearer to the player than this.
    pub const GAP_OFF: f32 = 1.3;
    /// Its middle is at least so far from the player, or there would be no floor left that may go; and how far down it goes: from there on nothing is drawn.
    pub const GAP_CLEAR: f32 = 2.4;
    pub const GAP_DEEP: f32 = 16.;
    /// What a bomb and a roof do to it.
    pub const BLASTED: i32 = 6;
    pub const BURIED: i32 = 10;
    /// Seconds after which a plate lies as it lies.
    pub const TOPPLES: f32 = 4.;
    /// No plate of its that lies flat has its middle higher up than this.
    pub const LIES: f32 = 0.6;
    /// Fewer grains than this are not a plate.
    pub const WHOLE: usize = 200;
}

/// Finding things out.
pub mod temper {
    /// Seconds from cold until it glows from end to end, in live coals.
    pub const HEATS: f32 = 2.5;
    /// The share of its heat it loses in a second in the air, over a step a second: it glows for about eight, and is good for a bath for ten more.
    pub const COOLS: f32 = 0.08;
    /// How far from the coals one can stand and still hold it in them.
    pub const HOLDS_WITHIN: f32 = 1.7;
    /// What it boils away or sizzles off of the bath, in full cells, for the fastest of them.
    pub const BATH_TAKES: f32 = 0.5;
}
pub mod answers {
    /// Seconds before the same try rings again.
    pub const AGAIN: f32 = 0.35;
    /// How long what runs out of something the player has holed is their doing: a barrel is empty by then.
    pub const RUNS: f32 = 12.;
}
pub mod learn {
    /// How near something has to happen to be noticed, in tiles.
    pub const NOTICES: f32 = 7.;
    /// Loose grains and wet cells are looked over once in so many frames.
    pub const LOOKS: usize = 16;
}


/// What a fire leaves: see `crate::remains`.
pub mod remains {
    /// A coal by itself loses so many steps of the bank's in a second, and of that so much less with others all round it.
    pub const COALS_COOL: f32 = 11.;
    pub const KEEP_WARM: f32 = 0.6;
    /// How high the black ends of what burnt long ago stand at least, and how much higher some do.
    pub const STANDS: (f32, f32) = (0.1, 0.42);
    /// Of so many pieces at the most; of the rest the fire left nothing but black floor. There is room for what breaks after that.
    pub const LEAVES: usize = super::shards::MOST * 3 / 4;
}

/// Warmth as a thing that moves: see `crate::heat`. How each stuff takes it is in `gem_matter::bank`.
pub mod heat {
    /// A body that is hot or in the fire is worked out once in so many steps.
    pub const EVERY: u32 = 12;
    /// How far up from the floor open fire heats, and what lies there and glows.
    pub const FLAMES: f32 = 1.1;
    pub const STEEPS: f32 = 0.3;
    /// In air a thing loses warmth at this share of the speed at which it takes it from a fire.
    pub const COOLS: f32 = 0.4;
    /// A loose grain, in a second.
    pub const LOOSE_COOLS: f32 = 0.09;
    /// Each time: the chance that iron hot enough lights what it touches, by its stuff.
    pub const SINGES: f32 = 0.02;
    /// Harm in a second to whoever wears a whole suit of it as hot as it gets.
    pub const ROASTS: f32 = 3.;
    /// How long quenched iron stays brittle, in `EVERY`s; and what a grain of it costs a blow then.
    pub const BRITTLE: u8 = 100;
    pub const BRITTLE_COSTS: f32 = 1.;
    /// Cells' worth of water that goes up in steam for a thousand grains quenched.
    pub const STEAMS: f32 = 0.6;
    /// Seconds in which a blade cools once the fire on it is out, and how hot it must be to light what it cuts.
    pub const BLADE_COOLS: f32 = 8.;
    /// Seconds that fire on a blade takes from one of its twelve places to the next.
    pub const BLADE_CREEPS: f32 = 0.09;
    pub const BLADE_SEARS: f32 = 0.4;
    /// What the cold things freeze to, in degrees, and how fast: a share of the gap in a second.
    pub const FROST: f32 = -30.;
    pub const FREEZES: f32 = 0.4;
    /// How far ice feels a flame, and how hot it is at the heart of it.
    pub const THAWS: f32 = 2.5;
    pub const HEARTH: f32 = 500.;
    /// Fraction of open fire heat given off by a brazier or a torch.
    pub const COALS: f32 = 0.4;
    /// What an open fire has lost a tile from its edge, for what bakes beside it.
    pub const FIRE_FADES: f32 = 260.;
    /// How fast it cools again between two fires, beside how fast it grew hot.
    pub const BAKED_COOLS: f32 = 0.25;
    /// Grains that fly when a cell of wet clay bursts, and the water that goes up with them, in full cells.
    pub const BURSTS: u32 = 5;
    pub const BURST_STEAMS: f32 = 0.05;
    /// Degrees that something as hot as fire gives the ice it touches, each time.
    pub const TOUCH_WARMS: f32 = 12.;
    /// How far round it a ball breaks ice, and an edge.
    pub const BALL_CRACKS: f32 = 0.45;
    pub const EDGE_CRACKS: f32 = 0.6;
}


/// What stays on a body after it was done, 0 to 255. See `crate::stain`.
pub mod stain {
    /// How far round a grain that was eaten the others are, and the most that can come to.
    pub const GNAWS: u8 = 90;
    pub const GNAWED_MOST: u8 = 230;
    /// How much iron rusts for each third of the way that it dries, in a fifth of a second in water, and the most there is of it.
    pub const RUSTS: u8 = 60;
    pub const SOAKS: u8 = 2;
    pub const RUST_MOST: u8 = 230;
    /// On the plate of one who was found long after something ate through it.
    pub const EATEN_RUSTS: u8 = 190;
    /// Frost that goes in a fifth of a second: it is gone a little before what it made brittle is not.
    pub const THAWS: u8 = 3;
}

/// How creatures make do with what is left of them. See `crate::minds` and `crate::salvage`.
pub mod pair {
    /// The floors on which Nine and Four may stand, one of them drawn for a run; how far apart they are at most when they begin,
    /// and how far they see somebody. So many tiles off the shortest way through is still by the way.
    pub const OFF_WAY: u16 = 7;
    /// And never so near to where one comes in, in tiles.
    pub const FROM_START: f32 = 8.;
    pub const FLOORS: [u32; 5] = [1, 1, 2, 2, 3];
    pub const APART: f32 = 5.;
    pub const WATCHES: f32 = 9.;
}
pub mod minds {
    /// Below these they crawl, stay down, and cannot use an arm.
    pub const CRAWLS: f32 = 0.2;
    pub const FLIES: f32 = 0.5;
    pub const RAKES: f32 = 0.2;
    /// Seconds each is drawn back for: never less than an ordinary blow. How near it begins and how far it goes, in tiles.
    pub const RAKE_TELL: f32 = 0.55;
    pub const RAM_TELL: f32 = 0.7;
    pub const RAM_NEAR: f32 = 1.4;
    pub const RAM_GOES: f32 = 1.1;
    pub const LUNGE_TELL: f32 = 0.65;
    pub const LUNGE_NEAR: f32 = 1.3;
    pub const LUNGE_GOES: f32 = 0.9;
    /// The part of a swing that can wound, in seconds from when it starts to fall.
    pub const SWING_TOUCH: f32 = 0.25;
    /// How long a blow takes to come down and be over, in seconds, and how much of the way to where it falls it is drawn back.
    pub const SWING_S: f32 = 0.45;
    pub const DRAWN: f32 = 0.96;
    /// A body turns so many steps to either side at most to bring what it strikes with over somebody, each so many radians.
    pub const LANE_STEPS: usize = 12;
    pub const LANE_STEP: f32 = 0.0873;
    /// Where whoever is meant may stand, as shares of how near it comes before it strikes.
    pub const LANE_NEAR: [f32; 3] = [0.7, 0.85, 1.];
    /// How long a Harrier waits before it falls, and seconds of the fall.
    pub const DIVE_TELL: f32 = 1.5;
    pub const DIVE_TOUCH: f32 = 0.32;
    /// How many tiles a striking grain has to move in one step to hit.
    pub const MIN_SWING_STEP: f32 = 0.001;
    /// How long the Keeper takes to raise its weapon, in seconds.
    pub const KEEPER_TELL: f32 = 0.65;
    /// Those that carry it along: for how long, and how long it lies open after.
    pub const DASH_S: f32 = 0.22;
    pub const DASH_SPENT: f32 = 1.2;
    /// With one arm a blow is so much slower to raise, and leaves it open so long.
    pub const ONE_ARM_SLOWER: f32 = 1.2;
    pub const ONE_ARM_SPENT: f32 = 1.05;
    /// How near a blind one must be to know by itself that you are there.
    pub const FEELS: f32 = 0.9;
    /// Tiles a guard can sense around its back, with a standing or crouching delver respectively.
    pub const GUARD_AWARE: f32 = 1.6;
    pub const GUARD_FEELS: f32 = 0.6;
    /// How far a guard can see to one side in radians.
    pub const GUARD_VIEW: f32 = 1.3;
    /// Seconds a guard stands and looks before it comes, and for how many after that the next it sees or hears brings it at once.
    pub const GUARD_LOOKS: f32 = 0.6;
    pub const GUARD_WARY: f32 = 3.;
    /// How much of the crouch must be settled to sneak, from 0 to 1.
    pub const SNEAK_BEND: f32 = 0.65;
    /// How far beside the line of sight, in tiles, a body still counts as under it. A bare rib cage is mostly gaps.
    pub const SNEAK_SIGHT: f32 = 0.1;
    /// What it feels about it while it searches, beyond its own girth; for how long it does that, and how fast, as a share of how
    /// fast it goes; and how long it pushes at what is in its way.
    pub const FEELS_ROUND: f32 = 0.6;
    pub const SEARCHES: f32 = 20.;
    pub const GROPES: f32 = 0.6;
    pub const BALKED: f32 = 0.7;
    /// Whoever keeps within so many tiles can be smelt a little further off with every second, up to so far. How often one that
    /// cannot see tries the air.
    pub const SCENT_STAYS: f32 = 1.2;
    pub const SCENT_GROWS: f32 = 0.25;
    pub const SCENT_FAR: f32 = 9.;
    pub const SNIFFS: f32 = 2.5;
    /// Less armour than this is none. How far off one without keeps, how long until it dares, and for how long it does.
    pub const SHORN: f32 = 0.3;
    pub const KEEPS_OFF: f32 = 2.7;
    pub const DARES: f32 = 2.8;
    pub const DARES_FOR: f32 = 1.8;
    /// From how far it runs to another of its kind, and for how long at most.
    pub const REGROUPS: f32 = 11.;
    pub const REGROUPS_FOR: f32 = 5.;
    /// How far ahead it looks where it is going, how long it waits at the edge of what it dreads, and how long it then does not care.
    pub const LOOKS_AHEAD: f32 = 0.6;
    pub const PATIENCE: f32 = 3.;
    pub const DRIVEN: f32 = 1.5;
    /// From how near a gun full of ether keeps them out of the wet.
    pub const SHOCK_FEARED: f32 = 10.;
    /// On fire: how far off it sees water, and how fast it goes there.
    pub const WATER_SEEN: f32 = 7.;
    pub const BURNS_RUNS: f32 = 4.8;
    /// How fast somebody at rest gets out from under a roof that cracks.
    pub const STEPS_OUT: f32 = 2.4;
    /// Furniture: from how far it is seen to have a club in it, from how near it is broken up, how long that takes, how long it
    /// tries to get there, how long until it looks again, and how many grains it takes.
    pub const CLUB_SEEN: f32 = 6.;
    pub const CLUB_REACH: f32 = 1.05;
    pub const WRENCHES: f32 = 0.8;
    pub const CLUB_TRIES: f32 = 4.;
    pub const CLUB_AGAIN: f32 = 6.;
    pub const CLUB_GRAINS: usize = 170;
    /// Less than this much of what its hand is made for is no weapon. With just so much it is not `able::UNARMED` any more, and
    /// the far end of a snapped sword is a little over it.
    pub const STUMP: f32 = 0.32;
    /// How long the weapon of one who is dead lies there whole for others to take.
    pub const LOOT_LASTS: f32 = 45.;
    /// How much of a blow plates on straps take, and how much more it does where they are gone.
    pub const PLATES_SPARE: f32 = 0.4;
    pub const OPEN_FEELS: f32 = 0.6;
    /// What the Warden's fist reaches.
    pub const WARDEN_FIST: f32 = 1.15;
}
/// Fluids that run, and what is let go to run.
pub mod flow {
    use gem_matter::Stuff;
    /// Steps between one look at what is on its way and the next, and how many cells get one: the rest wait.
    pub const EVERY: u32 = 4;
    pub const AWAKE: usize = 320;
    /// Tiles from a step down at which a level floor still falls towards it.
    pub const RUNS: u8 = 5;
    /// The share of what it stands at that stays behind as a film, and dries there.
    pub const FILM: f32 = 0.12;
    /// How deep what floats is when it has done spreading.
    pub const SLICK: f32 = 0.03;
    /// What slag is once it has met water, and how much of it makes a crust.
    pub const CRUST: Stuff = Stuff::Clinker;
    pub const CRUSTS: f32 = 0.05;
}
/// What is held back behind a gate.
pub mod store {
    /// In full cells: of water, and of slag, which cools nearly as fast as it comes. How many come in a second.
    pub const HOLDS: f32 = 210.;
    pub const HOLDS_SLAG: f32 = 180.;
    pub const RUNS: f32 = 14.;
    /// Steps from one gush to the next.
    pub const LETS: u32 = 4;
    /// Seconds that a hand takes to wind a gate up, that a chain takes, and that it takes to fall; how near the wheel one has to stay; and
    /// how many teeth its catch has.
    pub const WOUND_IN: f32 = 2.5;
    pub const LIFTED_IN: f32 = 1.;
    pub const FALLS_IN: f32 = 0.35;
    pub const AT_WHEEL: f32 = 1.5;
    pub const TEETH: f32 = 20.;
    /// Seconds from the wheel to the water, and how far that is heard.
    pub const COMES: f32 = 1.2;
    pub const HEARD: f32 = 10.;
    /// Steps between drips while it is shut, and how much of a puddle they keep up.
    pub const WEEPS: u32 = 90;
    pub const WEPT: f32 = 1.5;
}
/// What rests on what.
pub mod support {
    /// How many of each a floor gets, how far apart, and how much room a lamp wants under the roof.
    pub const LAMPS: usize = 2;
    pub const POSTS: usize = 1;
    pub const BOARDS: usize = 1;
    pub const APART: i32 = 6;
    pub const LAMP_ROOM: f32 = 3.25;
    /// Tiles from a lamp to the wall its rope is made fast to.
    pub const ROPE: i32 = 5;
    /// What a wall can take before it shakes off what hangs on it: a blade does 1 to 3, a bomb close by about 9.
    pub const SHAKES: f32 = 4.;
    /// Seconds from when it gives to when it is down.
    pub const DROPS_IN: f32 = 0.5;
    pub const BOARDS_IN: f32 = 0.9;
    pub const LAMP_R: f32 = 0.9;
    pub const LAMP_HURTS: i32 = 3;
    /// Full cells of oil in a lamp.
    pub const LAMP_OIL: f32 = 7.;
    /// How deep the hole is under boards.
    pub const HOLE: f32 = 0.25;
}
/// Roofs, and what they stand on: see `crate::frame`.
pub mod frame {
    /// How stiff a pillar is, and a beam, where one bay to the next is 1.
    pub const PILLAR: f32 = 40.;
    pub const BEAM: f32 = 4.;
    /// How many times its own load everything was built to bear; how much of that goes by what all of the roof bears, and not
    /// by its own place; and what is left of it where the roof had to be shored up.
    pub const MARGIN: f32 = 2.4;
    pub const EVEN: f32 = 0.15;
    pub const SHORED: f32 = 0.55;
    /// The same for a pillar: what it was made for is so much of what crushes it.
    pub const SAFE: f32 = 0.25;
    /// How many rounds there are in a step, and in the first reckoning at most.
    pub const ROUNDS: usize = 6;
    pub const SETTLES: usize = 400;
    /// Seconds a bay has to have been over before it is going.
    pub const FINDS: f32 = 0.3;
    /// Steps between looks at where the weight will end up, and how far over a bay has to be there before it warns.
    pub const LOOKS: u32 = 6;
    pub const SURELY: f32 = 0.01;
    /// What a bay weighs, in grains of stone.
    pub const BAY_WEIGHS: f32 = 4000.;
    /// What is over by so much takes a second longer than it has to; and nothing takes longer than that.
    pub const SLOW: f32 = 0.15;
    pub const SLOWEST: f32 = 2.5;
    /// A pillar asked for twice what it bears buckles in a third of a second.
    pub const WEARS: f32 = 3.;
    /// What a blast shakes into the roof over it, how far off, how fast that is gone, and the most there can be.
    pub const BLAST_SHAKES: f32 = 0.7;
    pub const BLAST_FAR: f32 = 4.;
    pub const SHAKES_OUT: f32 = 0.3;
    pub const SHAKEN_MOST: f32 = 1.;
    /// Seconds before it lands that a slab lets go; how far about its middle it strikes; what flies off it.
    pub const LOOSENS: f32 = 0.5;
    /// So often, in steps, one more lets go while the floor is full of pieces.
    pub const CROWDED_EVERY: u32 = 30;
    pub const BAY_R: f32 = 0.75;
    pub const BAY_CRUMBS: usize = 60;
    pub const CRASH_EVERY: f32 = 0.35;
    /// What trickles out of the crack of one that holds after all.
    pub const HOLDS_CRUMBS: usize = 14;
    /// How far up the hole goes.
    pub const HOLE: (f32, f32) = (0.7, 1.3);
    /// How many times what a plain slab of it would bear is borne by what is laid over the open, for the joists under it; and how
    /// much of what it bears pressed it bears bent where it is laid in a bow.
    pub const JOISTS: f32 = 44.;
    /// How much of its weight and speed a landing bends what it is on.
    pub const LANDING: f32 = 0.6;
    pub const BOWED: f32 = 0.25;
}
/// What gets out of hand.
pub mod events {
    /// Steps between looks, burning tiles that make a room burn, and full cells that put one under water.
    pub const LOOKS: u32 = 20;
    pub const BLAZE: u32 = 3;
    pub const FLOODED: f32 = 20.;
    /// How far fire that has just got into a room wakes whoever sleeps there.
    pub const WAKES: f32 = 5.;
    /// Tiles at which what happens in the next room is the player's business.
    pub const HEARS: f32 = 14.;
    /// Seconds before the next such line.
    pub const AGAIN: f32 = 12.;
}

/// What hangs from a damp roof and falls: see `drips`.
pub mod drips {
    /// How far off open water still dampens a roof, in tiles, and how much of it, near, makes one as damp as it gets.
    pub const REACH: i32 = 3;
    pub const FULL: f32 = 4.;
    /// The share of a roof as damp as that which drips; seconds between two drops of one place; the share of those it may be late.
    pub const OFTEN: f32 = 0.06;
    pub const EVERY: (f32, f32) = (2.6, 8.);
    pub const WANDERS: f32 = 0.07;
    /// How near the player it has to be, in tiles.
    pub const NEAR: f32 = 14.;
    /// Falling faster than this, whatever runs is heard as it lands: it has come from over anybody's head.
    pub const LOUD: f32 = 6.8;
    /// The same for whom it meets on its way: they are nearer to the roof.
    pub const MEETS: f32 = 5.5;
    /// Where so much of the same lies already, a drop out of the roof runs off between the stones: a puddle stays one.
    pub const PUDDLE: f32 = 0.12;
    /// How far off the middle of somebody a drop still meets them, and how far off that is heard: by whoever is awake a tile
    /// away. A sleeper hears three quarters as far, which is nobody.
    pub const WIDE: f32 = 0.28;
    pub const HEARD: f32 = 1.3;
}

/// How hard a blow is for the ear: see `blow`. Weights are in grains of stone, speeds in tiles a second.
pub mod blow {
    /// How much louder twice the energy is, and how much is taken off for what is next to nothing.
    pub const LOUDER: f32 = 0.075;
    pub const FAINT: f32 = 0.2;
    /// And no blow is fainter than this.
    pub const LEAST: f32 = 0.05;
    /// A ball of lead: its weight and its speed.
    pub const BALL: (f32, f32) = (2., 60.);
    /// Seconds a blade is on its way after it was drawn back.
    pub const COMES: f32 = 0.1;
    /// How hard a hand strikes, and what stands for a point of harm where nobody says what did it: its weight and its speed.
    pub const HAND: f32 = 0.3;
    pub const HARM: (f32, f32) = (60., 6.);
}
/// What the world shows and tells of itself: see `tread`, `traces`, `smoke` and `groan`.
pub mod senses {
    /// A step is this much of how tall somebody is; one onto a foot that is gone is this much of that.
    pub const STRIDE: f32 = 0.5;
    pub const HOBBLES: f32 = 0.55;
    /// From this tall the ground shakes a little at every step.
    pub const HEAVY: f32 = 2.;
    /// How far apart the drags of one with no legs are.
    pub const DRAGS: f32 = 0.7;
    /// Steps that a wet sole still marks the floor, how many marks there may be, and how long one can be seen.
    pub const SOLE_LASTS: f32 = 7.;
    pub const PRINTS_MAX: usize = 96;
    pub const PRINT_LASTS: f32 = 40.;
    /// The share a step takes of the loose soot under it, and what of the rime; how much soot is burnt in and stays, and how much of it a sole has then.
    pub const RUBS: f32 = 0.6;
    pub const CRUSHES: f32 = 90.;
    pub const BURNT_IN: u8 = 40;
    pub const SOOTY: f32 = 0.7;
    /// How long somebody who has stood in water is wet, and seconds between drips.
    pub const SOAKED: f32 = 14.;
    pub const DRIPS_EVERY: f32 = 0.9;
    /// Traces are looked after in so many slices, one a step.
    pub const SLICES: usize = 32;
    /// How far round the middle of a burning tile it chars, in tiles, and how much more of it is black after a round.
    pub const CHARS: f32 = 0.95;
    pub const CHARRING: f32 = 26.;
    /// What a pool leaves when it is gone, and what the frost leaves: seconds until it cannot be seen.
    pub const DAMP_LASTS: f32 = 35.;
    pub const RIME_LASTS: f32 = 9.;
    /// How far it comes out at the foot of a wall that hides a way, how much faster than from ice, and how near one has to be.
    pub const SEAM_REACH: f32 = 0.5;
    pub const SEAM_COLD: f32 = 3.;
    pub const SEAM_FAR: f32 = 10.;
    /// How far past the ice the frost creeps, in tiles, and seconds it takes to get there.
    pub const RIME_REACH: f32 = 0.8;
    pub const RIME_TAKES: f32 = 3.;
    /// What hangs in the air moves so many steps apart. What a burning tile gives of smoke in a second. How it goes on is the bank's.
    pub const SMOKE_EVERY: u32 = 6;
    pub const SMOKES: f32 = 0.9;
    /// How often the weak are asked, in steps; from how near they are heard; how worn a thing is before it says so; and seconds
    /// between one creak and the next, at first and at the last.
    pub const GROAN_EVERY: u32 = 12;
    pub const GROAN_HEARD: f32 = 8.;
    pub const GROANS_FROM: f32 = 0.3;
    pub const GROAN_APART: (f32, f32) = (7., 1.4);
    /// Seconds until what stands is used to its load and still; how much more has to be asked of it to wake it; and of how many
    /// that is known.
    pub const QUIETS: f32 = 6.;
    pub const STIRS: f32 = 0.05;
    pub const USED_MOST: usize = 64;
}

/// How the Warden counts: see `knocks`. Seconds.
pub mod knocks {
    /// From one knock to the next, and after every fifth, so that an ear can keep up with it.
    pub const APART: f32 = 0.42;
    pub const FIVES: f32 = 0.95;
    /// After the player's gems are more or fewer, it lets this much pass and counts them again.
    pub const HEARS_OF_IT: f32 = 2.2;
    /// It does not count again for so long because it happens to stand still, or once it was kept from ending.
    pub const RESTS: f32 = 20.;
    pub const BROKEN_OFF: f32 = 6.;
    /// From the last knock of a count until it is answered from below. Longer than any breath in the count itself.
    pub const ANSWERS: f32 = 2.4;
}

/// What grows. Depths are 0 to 1, times in seconds, distances in tiles. See `growth`.
pub mod growth {
    /// Cells there may ever be, and how many a floor begins with at most, give or take a patch.
    pub const GROWTH_MAX: usize = 1600;
    pub const SOWN: usize = 900;
    /// A cell is looked at once in so many steps, and all of what follows is for one look.
    pub const LOOKS: usize = 64;
    pub const THICKENS: f32 = 0.03;
    pub const WITHERS: f32 = 0.35;
    /// What it takes out of the pool it stands in.
    pub const SIPS: f32 = 0.008;
    /// One look in so many puts out a runner.
    pub const RUNNERS: u32 = 7;
    /// How thick it has to be to hide something, and to hold loose grains still.
    pub const HIDES: f32 = 0.5;
    pub const HOLDS: f32 = 0.3;
    /// A second of frost.
    pub const FROST_KILLS: f32 = 0.8;
    /// How far a blade clears it.
    pub const CUTS: f32 = 1.5;
    /// Full cells within a tile or so that make a light, and how many of those are lit at once.
    pub const GLOWS: f32 = 5.;
    pub const GLOWS_SEEN: usize = 8;
    /// Spore caps: from how near one feels a foot, how long it swells, how far it reaches, how long that chokes, and how
    /// long a flash of it burns.
    pub const CAP_FEELS: f32 = 0.95;
    pub const CAP_SWELLS: f32 = 0.7;
    pub const SPORES: f32 = 1.7;
    pub const CHOKES: f32 = 2.5;
    pub const CAP_BURNS: f32 = 1.2;
    pub const CAPS_MAX: usize = 6;
}

/// What draws whom. See `appetite`.
pub mod appetite {
    /// How often it looks about, how long it keeps at one thing, and how long it then lets be.
    pub const LOOKS_EVERY: f32 = 0.7;
    pub const TRIES: f32 = 9.;
    pub const RESTS: f32 = 7.;
    pub const REACH: f32 = 0.4;
    pub const BITES_EVERY: f32 = 0.45;
    /// Grains to a mouthful, how many it holds, and how long until it lets them fall.
    pub const MOUTHFUL: usize = 12;
    pub const MAW: usize = 110;
    pub const KEEPS: f32 = 40.;
    /// Out of a pool, and off what grows; and what it leaves of that.
    pub const LAPS: f32 = 0.08;
    pub const GRAZES: f32 = 0.16;
    pub const LEAVES: f32 = 0.3;
    /// How long a full belly of light shines.
    pub const GLOW_LASTS: f32 = 40.;
    /// From how near the hunted know it.
    pub const PREY_FEELS: f32 = 2.2;
    /// How many rooms of a floor have grazers, and how many rats there must be before there is something after them.
    pub const LICE: usize = 3;
    pub const PREY_ENOUGH: usize = 3;
    /// Ether in what lies in the rot from the start.
    pub const ROT_WORTH: f32 = 4.;
}


/// What is the matter with the player. See `crate::wounds`.
pub mod wounds {
    /// How much of everything the light setting lets through.
    pub const LIGHT: f32 = 0.5;
    /// Seconds the worst of each lasts if nobody does anything about it, in the order of `Ail`.
    pub const LASTS: [f32; 5] = [30., 12., 20., 14., 20.];
    /// And so many times as long on the full one.
    pub const LINGERS: f32 = 3.;
    /// Less than this is a scratch: nobody shows it, or tears down a banner for it.
    pub const SCRATCH: f32 = 0.1;

    // What a blow comes to. Iron that stopped it lets so much of its weight through, and so much of what was sharp lands blunt.
    pub const THROUGH_IRON: f32 = 0.6;
    pub const EDGE_JARS: f32 = 0.3;
    /// A blow this heavy shakes a limb as badly as can be, in the weights of `arms::Force`. Lower than this it finds the leg, and
    /// what is sharp down there lames by so much. From the left the arm with the weapon has the whole body in front of it.
    pub const STUNS: f32 = 1.5;
    pub const LOW: f32 = 0.5;
    pub const HAMSTRINGS: f32 = 0.6;
    pub const FAR_SIDE: f32 = 0.4;
    /// What fire leaves, and how much worse it is on skin that is burnt already. The last two: a bomb's flash, and bile.
    pub const FIRE_BURNS: f32 = 0.6;
    pub const TENDER: f32 = 1.6;
    pub const FLASH_BURNS: f32 = 0.5;
    pub const BILE_BURNS: f32 = 0.7;

    // The cold: a share a second, and how far that goes.
    pub const ICE_CHILLS: (f32, f32) = (0.12, 0.8);
    pub const WATER_CHILLS: (f32, f32) = (0.06, 0.6);
    pub const COLD_ONES_CHILL: (f32, f32) = (0.25, 1.);
    /// How far past the edge of what it freezes a cold thing is felt.
    pub const COLD_FELT: f32 = 0.6;

    // What the worst of each does. A bad leg only tells in a sprint, a chill always; together they never cost more than this, so
    // that whoever sprints still gets away: see `tests/invariants.rs`.
    pub const LIMP: f32 = 0.15;
    pub const STIFF: f32 = 0.08;
    pub const WORST_GAIT: f32 = 0.85;
    /// So much longer from one blow to the next, for a shaken arm and for cold hands; and how far off its line the arm carries it.
    pub const SHAKEN: f32 = 0.35;
    pub const NUMB: f32 = 0.2;
    pub const WAVERS: f32 = 0.14;
    /// Burnt skin is longer about the next kick.
    pub const SORE: f32 = 0.6;
    /// Steps between two drops, and how much of a cell one is.
    pub const DRIP_EVERY: u32 = 24;
    pub const DRIP: f32 = 0.2;
    /// Seconds of the worst bleeding that cost a heart, on the full setting and never the last one; and how much it closes then.
    pub const BLEEDS_OUT: f32 = 35.;
    pub const CLOSES: f32 = 0.5;

    // What helps, in seconds for the worst of it: a fire near by, a run, water or ice on a burn, and rest, after standing so long.
    pub const FIRE_WARMS: f32 = 4.;
    pub const RUN_WARMS: f32 = 8.;
    pub const WATER_COOLS: f32 = 3.;
    pub const REST_HEALS: f32 = 5.;
    pub const REST_AFTER: f32 = 1.;
    /// A burn does not heal this close to a fire.
    pub const SMARTS: f32 = 2.;
    /// How much a binding takes off a limb (a wound it shuts), how many grains of cloth make one, and from how far.
    pub const SPLINTS: f32 = 0.6;
    pub const RAGS: usize = 12;
    pub const RAGS_REACH: f32 = 0.9;
    /// What it costs to sear a wound shut.
    pub const SEARING_BURNS: f32 = 0.5;
}

/// What a stuff that has taken a place in the player costs, does and wears by. What it is like stands in the bank. See `crate::limbs`.
pub mod limbs {
    /// Grains in a whole limb, and the ether that makes them one. Below this share the mould fills it up again.
    pub const TAKES: u16 = 400;
    pub const ETHER: f32 = 30.;
    pub const MENDS_UNDER: f32 = 0.75;
    /// How much further the player is heard for a limb as heavy as a whole one of iron.
    pub const CLANKS: f32 = 0.25;
    /// The harm a foot does for each time it is as heavy as stone, and at the most.
    pub const FIST: f32 = 0.7;
    pub const FIST_MOST: i32 = 3;
    /// The share of a limb that a blow of a sword's weight takes off it if it were as soft as flesh; and how much more off what
    /// does not ring. From this weight on, what is brittle breaks off whole.
    pub const CHIPS: f32 = 0.4;
    pub const CRUMBLES: f32 = 2.;
    pub const HEAVY: f32 = 1.5;
    /// The share that is eaten by a splash, by a blow into somebody full of it, and in a second of standing in it.
    pub const SPLASHED: f32 = 0.25;
    pub const WETTED: f32 = 0.08;
    pub const STEEPED: f32 = 0.1;
    /// How much of the player's arms is covered by a whole skin of something.
    pub const SKIN_COVERS: f32 = 0.6;
    /// How far apart the three on a slab lie, the grains of a handful thrown on it, and of the dust each leaves. Looking lower or
    /// higher than this (as a pitch) chooses the legs and the skin.
    pub const HEAPS_APART: f32 = 0.3;
    pub const HANDFUL: u16 = 100;
    pub const CRUMBS: u16 = 40;
    pub const LOOKS_DOWN: f32 = -0.75;
    pub const LOOKS_UP: f32 = 0.1;
    /// How much is spilt of what runs in the player when a blow opens them, for each heart it takes, in the measure of `World::pour`;
    /// how far towards whoever struck; and the share of it that is gone with that.
    pub const SPILLS: f32 = 0.5;
    pub const SPURTS: f32 = 0.6;
    pub const SPENT: f32 = 0.06;
    /// The share that fire takes off what burns, each time it burns the player.
    pub const SCORCHED: f32 = 0.2;
    /// So much of a leg has to be there still to keep the fire it stands in from the flesh; and from this heat on, half of what sears,
    /// it is felt.
    pub const BEARS: f32 = 0.5;
    pub const TELLS: f32 = 40.;
    /// How much of the light on somebody who keeps still is lost on a whole skin of what grows.
    pub const HIDES: f32 = 0.9;
    /// Hearts that opening one's own arm costs, and how much runs out, in the measure of `World::pour`.
    pub const OPENS: i32 = 1;
    pub const LETS: f32 = 3.;
    /// Seconds of warning before two stuffs in one body do anything to it.
    pub const WARNS: f32 = 6.;
    /// How far a charge jumps to metal, in tiles.
    pub const JUMPS: f32 = 1.;
}

/// How a blow meets iron. What a weapon does is `gem_matter::arms`; what each stuff gives way to is in the bank.
pub mod blows {
    /// With this share of it sharp a weapon cuts iron as well as it ever will.
    pub const CUTS_FROM: f32 = 0.8;
    /// How many times heavier than a sword's blade still counts for more.
    pub const HEAVIEST: f32 = 1.5;
    /// How far round the place it lands it is felt, in tiles, and how far the padding there helps.
    pub const FELT_ROUND: f32 = 0.24;
    pub const PADS_ROUND: f32 = 0.14;
    /// So many grains of padding there are all it can be, and take up this share of what comes through.
    pub const PAD_FULL: f32 = 20.;
    pub const PAD_TAKES: f32 = 0.5;
    /// How readily it catches there, against the same stuff in the open.
    pub const AIRLESS: f32 = 0.7;
    /// The share of what is brittle there that breaks when all of a blow arrives: a bone breaks, and does not go to dust.
    pub const BREAKS: f32 = 0.7;
    /// How much of what arrives takes life as if there had been no iron, and how much longer all of it makes one reel, in seconds.
    pub const BRUISES: f32 = 0.35;
    pub const REELS: f32 = 0.7;
    /// Fewer than this are not heard to break.
    pub const HEARD: usize = 4;
    /// How far from where it was aimed a point finds its way in, and how wide it is itself. So many grains of iron before it are none.
    pub const SEEKS: f32 = 0.1;
    pub const HEAD: f32 = 0.06;
    pub const GAP: u32 = 1;
    /// What whole iron costs a point that meets it square, times what it costs a ball; and from how much stopped it skids off.
    pub const SQUARE: f32 = 8.;
    pub const SKIDS: f32 = 0.6;
}

/// Where a body stops being able to. `crate::why` says them too.
pub mod able {
    /// Less of its heart than this and it ends; it sees less than this and is blind; its weapon is less than this and is none.
    pub const BEATS: f32 = 0.2;
    /// Shares of its head and torso that a living humanoid needs, and how many drops it can lose.
    pub const LIVING_HEAD: f32 = 0.35;
    pub const LIVING_TORSO: f32 = 0.5;
    pub const LIVING_BLOOD: f32 = 120.;
    /// A living humanoid needs this much use of its legs to stay on its feet.
    pub const SUPPORT: f32 = 0.4;
    pub const BLIND: f32 = 0.33;
    pub const UNARMED: f32 = 0.15;
}

/// What a hand can do in the lab. See `crate::tries`.
pub mod lab {
    /// How far off paint goes into the air; grains in a dab a tile to each side, in the air and on the floor; and the most in one.
    pub const AIR_FAR: f32 = 1.7;
    pub const AIR_GRAINS: f32 = 1600.;
    pub const FLOOR_GRAINS: f32 = 500.;
    pub const DAB_MOST: usize = 1500;
    /// Seconds a fire painted on bare stone burns, and until a bomb that is set down goes off.
    pub const FIRE_FUEL: f32 = 4.;
    pub const BOMB_FUSE: f32 = 2.;
    /// Steps of the thermometer to each one of strength, and how far round the spot it goes in.
    pub const HEAT_STEPS: u8 = 12;
    pub const HEAT_REACH: f32 = 0.2;
    /// How many tiles a big bomb can be made to reach, and seconds until it goes off.
    pub const BLASTS: [i32; 5] = [5, 8, 11, 14, 18];
    pub const BLAST_FUSE: f32 = 0.5;
    /// How many tiles across a dig can be. How far off one can be made, and how much of the ground one takes, in tiles.
    pub const DIGS: [i32; 4] = [1, 2, 3, 5];
    pub const DIG_FAR: f32 = 30.;
    pub const DIG_DEEP: f32 = 1.;
}

/// Fire carried in a hand. See `crate::torches`.
pub mod torches {
    /// Seconds of fuel in a full torch.
    pub const FUEL: f32 = 95.;
    /// How far a hand is to the side and ahead, and where the flame is above the floor, in tiles.
    pub const SIDE: f32 = 0.33;
    pub const AHEAD: f32 = 0.39;
    pub const HIGH: f32 = 1.48;
    pub const LIGHT: f32 = 5.2;
    pub const KINDLE: f32 = 1.55;
    pub const SET_DOWN: f32 = 0.7;
}

/// What is held in front. See `crate::shields`.
pub mod shields {
    /// How far a shield turns about the hand if the boards catch on the room.
    pub const SHIELD_GIVES: [f32; 4] = [0.26, 0.52, 0.82, 1.17];
    pub const SHOVES: f32 = 0.9;
    pub const SHOVES_FOR: f32 = 0.6;
    /// One in so many of those in armour has one.
    pub const DEALT: u32 = 4;
    /// How far up it has to be to stop anything, 0 to 1, and the seconds it takes to bring one up.
    pub const UP: f32 = 0.6;
    pub const RAISES: f32 = 0.25;
    /// How far round a kick may come from and still find it, in radians; for how long that drives it aside, and a heavy blow.
    pub const FRONT: f32 = 1.1;
    pub const ASIDE: f32 = 1.8;
    pub const REELS: f32 = 0.7;
    pub const HEAVY: i32 = 4;
    /// How thick the line of a blow is; so few places near it are a miss; and with fewer than this share filled it is a hole.
    pub const LINE: f32 = 0.12;
    pub const LEAST: u32 = 12;
    pub const HOLE: f32 = 0.5;
    /// What one of a blow's harm chops out of a whole one, before what it is made of is asked; what a creature's blow counts for;
    /// and how much of one has to be left for it to hold together.
    pub const BITE: f32 = 0.02;
    pub const YOURS: f32 = 1.;
    pub const STANDS: f32 = 0.35;
    /// How much of an arm holds one up.
    pub const HOLDS: f32 = 0.4;
    /// Seconds after a blow is stopped.
    pub const SPARES: f32 = 0.3;
    /// How far it turns to the side when it is down.
    pub const SIDE_TURN: f32 = 1.2;
}

/// What breaks in the hand, and what goes up it. See `crate::snaps`.
pub mod snaps {
    /// So much of what a blade meets has to be as hard as itself; so much of a creature's has to be brittle.
    pub const HARD: f32 = 0.5;
    pub const FRAIL: f32 = 0.4;
    /// How much of the iron is left on it, and how much of a weapon's reach is its length.
    pub const STUMP: f32 = 0.3;
    pub const SHORTER: f32 = 0.55;
    /// Seconds under fire until a haft is through.
    pub const HAFT_BURNS: f32 = 22.;
    /// Ether to make one whole again, and to put a new haft on; how far gone a haft is before anybody would.
    pub const WHOLE_ETHER: f32 = 18.;
    pub const CHAR_ETHER: f32 = 8.;
    pub const CHAR_MENDS: f32 = 0.25;
    /// Seconds a charge is felt in what it ran through.
    pub const LIVE: f32 = 2.5;
}

/// Weapons taken up off the floor: see `crate::takes`. Lengths are in tiles.
pub mod glands {
    /// Grains there have to be of one to be held; and how much is behind each of them, in cells of a pool. A jar holds ten.
    pub const LEAST: usize = 16;
    pub const EACH: f32 = 0.03;
    /// How near a ball has to pass to have gone through it.
    pub const BALL: f32 = 0.04;
    /// Tiles a second past which it does not stand being stopped. Whatever falls out of somebody, or is laid down, is slower.
    pub const BREAKS: f32 = 7.;
    /// How fast it is thrown, how much higher than one looks, how it turns, from how far before the eyes, and the seconds until
    /// the hand is back.
    pub const HURLS: f32 = 9.;
    pub const LIFT: f32 = 0.12;
    pub const TURNS: f32 = 7.;
    pub const ARM: f32 = 0.45;
    pub const AGAIN: f32 = 0.5;
    /// Where it is held, in lengths of it from its near end: by what it hung on, so that it stands over the hand.
    pub const STALK: f32 = -0.7;
    /// How much of a blow goes on with one that is cut off.
    pub const SHAKEN: f32 = 0.4;
    /// From its middle to its skin; how near somebody it breaks on them, and how high they are for that.
    pub const SIZE: f32 = 0.1;
    pub const REACHES: f32 = 0.12;
    pub const TALL: f32 = 1.2;
}
pub mod takes {
    /// Steps Interact must stay down to lift an oversized weapon.
    pub const LIFT_STEPS: u8 = 27;
    /// Grains there have to be of it for a hand to hold.
    pub const LEAST: usize = 40;
    /// The share of its length that is an end of it; from which share of iron it is nothing but a blade; and below which place
    /// along it iron is a knob and not a head.
    pub const END: f32 = 0.15;
    pub const BARE: f32 = 0.95;
    pub const KNOB: f32 = 0.25;
    /// How far what is thrust may stand out at its end, as a share of its length: an axe on a pole is still swung.
    pub const NARROW: f32 = 0.15;
    /// How far up a haft and a hilt the fist is, of the way to the iron; and how much of a bare blade it takes.
    pub const HAFT_AT: f32 = 0.35;
    pub const HILT_AT: f32 = 0.5;
    pub const PALM: f32 = 0.1;
    /// How far the arm reaches, and how far behind the fist a swing turns.
    pub const ARM: f32 = 1.04;
    pub const WRIST: f32 = 0.35;
    /// How hard a whole sword of the floor's is to swing: grains of iron, a tile off, twice as much for twice the grains and
    /// four times for twice as far. Nothing is quicker than the share of that; and how much of it is felt, as a power.
    pub const SWORD_SWINGS: f32 = 118.;
    pub const LIGHTEST: f32 = 0.12;
    pub const PACE: f32 = 0.5;
    /// From how many swords on a second hand helps to swing it, and the share of that which is left for each hand.
    pub const BOTH_HANDS: f32 = 5.;
    pub const HELPED: f32 = 0.5;
    /// The harm a sword's weight does, and how much of it is lost to whoever is not cut.
    pub const HARM: f32 = 1.6;
    pub const BLUNTER: f32 = 0.3;
    /// Shares of a blow from which it is a hammer's, and from which a thing is thrust; the weight of a head that is a maul's.
    pub const HAMMERS: f32 = 0.5;
    pub const POINTED: f32 = 0.5;
    pub const HEAVY: f32 = 1.;
    /// From what length it is a pole, and up to what length it is short.
    pub const POLE: f32 = 1.2;
    pub const SHORT: f32 = 0.6;
    /// How far before the feet a thing is laid, and from how high it is let go.
    pub const LAYS: f32 = 0.6;
    pub const LAYS_FROM: f32 = 0.4;
    /// How far down one looks to look at the floor, and how near the middle of the view a thing is that is looked at. Radians.
    pub const LOOKS_DOWN: f32 = -0.2;
    pub const LOOKS_AT: f32 = 0.45;
    /// On how many floors, of 0 to 1, lies a weapon that somebody put together, and how often one is thought of anew before it is a plain one.
    pub const WROUGHT_ON: f32 = 0.3;
    pub const TRIES: u32 = 12;
    /// How often it has a head at its end, at its front and at its back, and a knob at the butt, of 0 to 1.
    pub const TOPPED: f32 = 0.5;
    pub const FRONTED: f32 = 0.75;
    pub const BACKED: f32 = 0.4;
    pub const KNOBBED: f32 = 0.5;
    /// The least harm that is worth taking it up for, and the most it may be to swing, in swords.
    pub const HARMS: i32 = 2;
    pub const HEAVIEST: f32 = 7.;
}

/// What the ground is like: see `crate::nature`. Lengths are in cells of the mission's grid, a room to each.
pub mod nature {
    /// Tiles to a square of the map.
    pub const ACROSS: i32 = 4;
    /// From how much of something on a place is said to be that.
    pub const MARKED: f32 = 0.6;
    /// By depth: how wide the water stands where it gathers, and how wide it is on its way down.
    pub const POND: [f32; 3] = [0.85, 1.05, 0.75];
    pub const RUN: [f32; 3] = [0.45, 0.6, 0.4];
    /// How far the heat of the one source reaches. It comes from below.
    pub const HEARTH: [f32; 3] = [0.9, 1., 1.45];
    /// Seams of ore that cross a floor, and how wide the rock is good on either side.
    pub const LODES: [usize; 3] = [2, 2, 3];
    pub const LODE: f32 = 0.34;
    /// Places where ether comes up, and how far about them it is in everything: further where there is only one.
    pub const WELLS: [usize; 3] = [1, 2, 2];
    pub const WELL: [f32; 3] = [0.84, 0.75, 0.75];
    /// How much of the one is left where the other is all there is.
    pub const SHUTS: f32 = 0.85;
    /// As much of both as this, and they are at each other.
    pub const MEETS: f32 = 0.3;
    /// What the ground weighs beside a roll of 0 to 1: for a room made of something, and for whoever built the rest.
    pub const FILLS: f32 = 1.3;
    pub const BUILT: f32 = 2.2;
    /// The same for which rooms are made into something first.
    pub const PLAIN: f32 = 0.6;
    /// How many rooms further than the ground would have it the first floor's boards go.
    pub const BOARDED: f32 = 1.2;
    /// The same for what is in a barrel, and for where a vein runs, in tenths of a room's light.
    pub const SEEPS: f32 = 1.5;
    pub const RUNS: f32 = 22.;
    /// By depth: from how wet a place is it built round water, if it can be.
    pub const BASINS: [f32; 3] = [0.8, 0.54, 0.7];
    /// How damp it is where creeper gets into the walls, how many cells a patch of it is at most, and cells to a floor.
    pub const DAMP: f32 = 0.5;
    pub const CREEPS: f32 = 13.;
    pub const CREPT: usize = 150;
    /// The same in caves.
    pub const CREPT_CAVES: usize = 220;
    /// What a roll weighs beside the ground when a seam of ore finds its wall, and when one of the made beings finds its room.
    pub const SEAMED: f32 = 0.3;
    pub const HOMELY: f32 = 0.6;
    /// How much of a room is of another kind than its own, where the ground is all for that.
    pub const MIXED: f32 = 0.6;
}

/// What is told to whoever has found it out. See `crate::codex`.
pub mod codex {
    /// It can do less of something than this and is seen to have lost it.
    pub const LAME: f32 = 0.66;
    /// How near a creature something that eats at it has to be to be worth a word; and how near what would take fire.
    pub const AT_HAND: f32 = 3.;
    pub const LIGHTS: f32 = 3.5;
    /// How far off the line of a shot somebody may stand and be meant by it.
    pub const WIDE: f32 = 0.4;
}

/// What anybody may expect of a fight: see `crate::fair`.
pub mod fair {
    /// Further to the side than this nobody sees anything; and how near somebody there is a threat.
    pub const SEEN: f32 = 0.8;
    pub const LOOMS: f32 = 3.;
    /// On the first floor of a first lap: so much longer is a blow from there drawn back for, and so long after one blow the next begins.
    pub const GRACE: f32 = 0.6;
    pub const TURNS: f32 = 1.5;
    /// There, too, nobody but the Warden begins another blow for so long once a single life is left.
    pub const SPARES: f32 = 8.;
    /// How near anybody as tall as the player's eyes comes, how much further off the tallest stays, and how fast that is made good, a second.
    pub const APART: f32 = 0.7;
    pub const APART_MOST: f32 = 1.55;
    pub const GIVES_WAY: f32 = 30.;
    /// How near a player who walks into them gets, in tiles: what is less is left to the parts that touch.
    pub const WALKED_INTO: f32 = 0.55;
    /// Whoever strikes from nearer than it would stay comes to this share of how near it strikes from.
    pub const AT_HAND: f32 = 0.85;
}
/// What is put near the way in of the first floor: see `crate::first`.
pub mod first {
    /// Rooms away from the way in; how much of the dead man's suit is left; how far out of the way it may lie, in steps.
    pub const DOORS: i32 = 2;
    pub const LEFT_OF_IT: f32 = 0.3;
    pub const STREWN: f32 = 8.;
    /// Seconds it lies there once its room has been entered, before the time any plates have begins.
    pub const WAITS: f32 = 240.;
}
/// What is written on the walls: see `crate::scrawl`.
pub mod scrawl {
    /// The share of a thing a stuff has to be before anybody would write about it; and more letters than any line has.
    pub const MATTERS: f32 = 0.12;
    pub const LONGEST: usize = 110;
}
pub mod craft {
    /// Grains of one stuff that can be carried, how many an edge takes, and what mending something bigger does.
    pub const STORE_HOLDS: u16 = 600;
    pub const EDGE_TAKES: u16 = 200;
    pub const MEND_TAKES: u16 = 200;
    pub const VEIN_SHEDS: u16 = 240;
    /// The share of an iron edge that a blow wholly on iron takes off, and how hard what is soft counts as.
    pub const EDGE_WEAR: f32 = 0.05;
    pub const SOFT: f32 = 0.12;
    /// How much of a blow has to be on iron before what shatters does, and before iron strikes a spark.
    pub const SHATTERS: f32 = 0.4;
    pub const SPARKS: f32 = 0.4;
    /// How much longer an edge that would burn by itself keeps fire, times its tinder; steps between grains it loses to it.
    pub const EDGE_BURNS: f32 = 3.;
    pub const EDGE_BURNS_EVERY: u32 = 6;
    /// Blows a wet blade is good for, and the full cells it takes up. The fire oil makes under whoever it is struck into, in
    /// seconds. The share of a body bile takes in iron at a blow, and what it takes off an iron edge.
    pub const COAT_LASTS: u8 = 3;
    pub const DIP_TAKES: f32 = 0.6;
    pub const OIL_FLARES: f32 = 2.5;
    pub const BILE_EATS: f32 = 0.05;
    pub const BILE_DULLS: f32 = 0.05;

    /// The button: seconds down before it turns to the next power, and between that and the one after.
    pub const HELD_TURNS: f32 = 0.35;
    pub const HELD_AGAIN: f32 = 0.6;
    /// Ether for one use; how far off; how far it is heard.
    pub const SET_COSTS: f32 = 14.;
    pub const DRAW_COSTS: f32 = 8.;
    pub const MEND_COSTS: f32 = 16.;
    pub const POWER_REACH: f32 = 6.;
    pub const WORK_HEARD: f32 = 6.;
    /// Set: tiles about the place, and to either side of the way there; seconds of cold at once; how long somebody
    /// is dazed by it and a door held.
    pub const SET_REACH: f32 = 1.5;
    pub const SET_PATH: f32 = 0.7;
    pub const SET_SECS: f32 = 60.;
    pub const SET_STUNS: f32 = 1.2;
    pub const DOOR_ICED: f32 = 14.;
    /// Draw: tiles about the place, for what flies and for what runs; how fast weapons and small things are thrown up;
    /// how hard it pulls at a pillar; the share of a suit of brittle plates it takes; and how many grains are light.
    pub const DRAW_REACH: f32 = 1.6;
    pub const DRAW_POOLS: f32 = 2.6;
    pub const DRAW_LIFTS: f32 = 4.;
    pub const DRAW_PULLS: i32 = 4;
    pub const DRAW_PLATES: f32 = 0.4;
    pub const DRAW_LIGHT: usize = 900;
    /// Mend: how much of its strength a wall has again, and the share of a suit a handful of iron makes.
    pub const GAP_STANDS: f32 = 0.5;
    pub const GAP_OWES: u32 = 1200;
    pub const PLATES_REGROW: f32 = 0.35;
}


/// The end of a run, and what is paid for trying things: see `crate::fate`.
pub mod fate {
    /// Lives lost that are remembered, and pieces of advice at the end.
    pub const LOSSES: usize = 8;
    pub const HELPS: usize = 2;
    /// How far from where a blow came from whoever dealt it is, at most. Past what angle something is behind the player.
    pub const SAME_SPOT: f32 = 0.15;
    pub const BEHIND: f32 = 1.9;
    /// Near enough to have been got to; and near enough to strike.
    pub const WALKS: f32 = 3.5;
    pub const THROAT: f32 = 3.;
    /// Seconds for which plates have lain there; and between going through a door and being struck by who came after.
    pub const LAIN: f32 = 3.;
    pub const LET_IN: f32 = 8.;
    /// Ether for all the ways there are of bringing two stuffs together, if somebody finds every one in a run: a life's worth.
    pub const PURSE: usize = 100;
    /// And for the first time of each: a longer table does not pay more in all.
    pub const PAYS: f32 = pays(gem_matter::bank::MEETINGS.len());
    /// The next fraction under an even share, so that all of them together are never more than the purse.
    pub const fn pays(ways: usize) -> f32 { f32::from_bits((PURSE as f32 / ways as f32).to_bits() - 1) }
    /// How long, and how far about, what comes of something let loose is still the doing of whoever let it; and how many
    /// such places are kept.
    pub const WAKE_S: f32 = 8.;
    pub const WAKE_R: f32 = 2.5;
    pub const WAKES: usize = 16;
    /// Seconds that count as one fight; how near to somebody who fights something has to come about to be of it; and
    /// different things tried that are many.
    pub const ONE_FIGHT: f32 = 20.;
    pub const AMID: f32 = 3.;
    pub const MANY: u32 = 6;
}


/// Those that are only rows. What each of them is like is in `crate::beings::nature` and in its anatomy; this is what the
/// rules they share go by.
pub mod beings {
    /// Steps between one look at what is in them and what they stand in, and the next.
    pub const EVERY: u32 = 6;
    /// How much of its usual cost a stuff that cracks has under a blow heavy enough for it.
    pub const CRACKED: f32 = 0.25;
    /// How far one that is awake sees somebody in front of it.
    pub const WATCHES: f32 = 9.;
    /// How often one of those a floor has room for is really there.
    pub const TURNS_UP: f32 = 0.7;
    /// How much of a room has to be like what one of them is at home in.
    pub const AT_HOME: f32 = 0.35;
    /// A limb with less than this left is worth going for a new one; a heap is seen from so far, used from so near, and takes so long.
    pub const MISSES: f32 = 0.5;
    pub const HEAP_SEEN: f32 = 8.;
    pub const HEAP_REACH: f32 = 1.1;
    /// A fallen piece is as good as a heap if it has so much of what is missing in it.
    pub const PIECE_GIVES: f32 = 0.5;
    pub const REBUILDS: f32 = 1.6;
    /// How lively a dry one is. Drops that burn off in a second, and how much harm that does it; cells it laps up in one.
    pub const RUN_DOWN: f32 = 0.25;
    pub const BURNS_OFF: f32 = 30.;
    pub const BURNS_IN: f32 = 0.7;
    pub const LAPS: f32 = 0.5;
    /// Drops a blow lets out of it, over and above what was in the grains.
    pub const HOLED: f32 = 70.;
    /// Seconds in the cold before it seizes, and how long it is before it goes again.
    pub const SEIZES: f32 = 1.2;
    pub const SEIZED: f32 = 1.5;
    /// The share of itself that turns into what it stands in at a look; from what share of ice on it does not bend.
    pub const STEEPS: f32 = 0.07;
    pub const STIFF: f32 = 0.55;
    /// How much of a blade all that eats iron has, where plain iron has 1; and how far apart two halves go.
    pub const EATS_EDGE: f32 = 2.5;
    pub const SPLITS_APART: f32 = 0.45;
    /// How many pieces one may be cut into, and how many there may be on a floor; and the seconds before a blade parts the same piece again. Past
    /// that a cut only takes grains off.
    pub const PIECES: i32 = 4;
    pub const PIECES_ABOUT: i32 = 12;
    pub const CUT_AGAIN: f32 = 0.2;
    /// Seconds without a blow before a piece looks for the others, how far off one may be, in tiles from side to side, and the share of its
    /// speed it goes there at.
    pub const LEFT_ALONE: f32 = 4.;
    pub const SEEKS: f32 = 1.;
    pub const FLOWS: f32 = 0.5;
    /// How near, in tiles from side to side, is touching, and the seconds of that until two are one.
    pub const TOUCHES: f32 = 0.1;
    pub const REJOINS: f32 = 1.5;
}

/// The lumps of what runs: see `crate::clump`.
pub mod clump {
    /// The share of the grains from which a part is a lump, and how many lumps there are at most.
    pub const LEAST: f32 = 0.025;
    pub const MOST: usize = 32;
    /// How quickly a lump goes to its place, in a second, for each cell its stuff runs in one; and the least and the most of that.
    pub const PACE: f32 = 0.8;
    pub const SLOW: f32 = 2.5;
    pub const QUICK: f32 = 14.;
    /// The share by which the foremost is quicker than the middle, and the hindmost slower.
    pub const LEADS: f32 = 0.4;
    /// How far from its place one can be, in tiles. A body that has gone further than `JUMP` in a step was put there.
    pub const STRETCH: f32 = 0.35;
    pub const JUMP: f32 = 0.5;
    /// So near its place, in tiles, and so slow, in tiles a second, it is at rest.
    pub const REST: f32 = 0.002;
    pub const STILL: f32 = 0.02;
    /// How often a lump is pushed out in a step: a corner has two sides.
    pub const ROUNDS: usize = 2;
    /// How near somebody has to be for it to matter, in tiles.
    pub const SEEN: f32 = 14.;
}

/// Relics that do something to matter, what delvers bring of it, and what the shopkeeper is short of.
pub mod uniques {
    /// How many drops a blade of blood holds and how many it takes up with a cut. It loses them one by one, and all in the time a pool of it takes to dry.
    pub const LEECH_HOLDS: u8 = 24;
    pub const LEECH_DRINKS: u8 = 4;
    /// Dry and full: how long it is, of what the smith made it, and what that adds to a blow, in whole blows.
    pub const LEECH_SPAN: (f32, f32) = (0.7, 1.35);
    pub const LEECH_HARM: (f32, f32) = (-1., 2.);
    /// The same for a blade of ice, and how many drops a cut costs it. Then the seconds until it loses one: in a room, by a fire, and
    /// with fire on it; and until it gains one where it freezes, or in standing water. By a fire is from so many degrees on.
    pub const ICE_SPAN: (f32, f32) = (0.6, 1.15);
    pub const ICE_HARM: (f32, f32) = (-1., 1.);
    pub const ICE_CUTS: u8 = 1;
    pub const ICE_THAWS: [f32; 3] = [8., 1., 0.2];
    pub const ICE_GROWS: f32 = 1.;
    pub const ICE_WARM: f32 = 30.;
    /// For one that eats: what a cut feeds it, how much slower a full one is lifted, how many seconds it goes hungry in a hand before
    /// it eats of that, and how much that feeds it.
    pub const VOID_SPAN: (f32, f32) = (0.8, 1.3);
    pub const VOID_HARM: (f32, f32) = (0., 4.);
    pub const VOID_EATS: u8 = 8;
    pub const VOID_HEAVY: f32 = 0.6;
    pub const VOID_WAITS: f32 = 15.;
    pub const VOID_BITES: u8 = 16;
    /// For one that slops. Nobody can say how long it is next. And what its fumes do to whoever holds it, in a second with fire on it.
    pub const SLOP_SPAN: (f32, f32) = (0.45, 1.5);
    pub const SLOP_HARM: (f32, f32) = (-2., 3.);
    pub const SLOP_FUMES: f32 = 0.12;
    /// The share of runs that hold one of them, how much more it is for every run before that gave none, and the share of the great
    /// ones that have one on them, if the run has given none yet.
    pub const HOLDS: f32 = 0.12;
    pub const DRIER: f32 = 0.06;
    pub const GREAT: f32 = 0.1;
    /// In tiles: how far before whoever holds it the point of a rod is, how far off it calls a charge, and how near the point one is struck.
    pub const ROD_AHEAD: f32 = 1.6;
    pub const ROD_CALLS: f32 = 12.;
    pub const ROD_STRIKES: f32 = 0.9;
    /// Seconds of standing still until a coat of roots has hold, and of pulling until it lets go.
    pub const ROOTS_AFTER: f32 = 3.;
    pub const ROOT_PULLS: f32 = 0.6;
    /// In the wet it closes so many gaps every so many seconds, and takes so much of a puddle for it, in full cells.
    pub const ROOT_BEAT: f32 = 0.25;
    pub const ROOT_GROWS: usize = 5;
    pub const ROOT_DRINKS: f32 = 0.05;
}
pub mod wares {
    /// How many times as far a stuff goes with the hook.
    pub const HOOK_GOES: u16 = 2;
    /// A kick with the drowned man's boot: how far ahead the cold is, how far about that place it goes, and how many seconds of cold it is.
    pub const BOOT_REACH: f32 = 1.3;
    pub const BOOT_WIDE: f32 = 1.1;
    pub const BOOT_SECS: f32 = 20.;
    /// A step with it: how far before the foot the cold is, how far about that place it goes, in tiles, and how many seconds of cold it is.
    pub const BOOT_AHEAD: f32 = 0.5;
    pub const BOOT_TREADS: f32 = 1.1;
    pub const BOOT_STEP_SECS: f32 = 2.5;
    /// How far off a blow with the pommel puts its spark, and how far about it what is brittle splits.
    pub const FLINT_REACH: f32 = 1.1;
    pub const SPLIT_REACH: f32 = 1.1;
    /// A commission: grains of one stuff, the gems for it, and how many times that much has to be on the floor before he asks. How
    /// far down one looks to hand it over, when he could do something else.
    pub const ASKS: u16 = 150;
    pub const PAYS: i32 = 2;
    pub const PLENTY: f32 = 2.;
    pub const LOOKS_DOWN: f32 = -0.45;
    /// The share of a thing that comes to hand when it is broken, by how its stuff breaks (measured on thirty runs, and the low
    /// side of it); and of a body, but for its plate.
    pub const BLOCKS: f32 = 0.04;
    pub const RINGS: f32 = 0.07;
    pub const SPLINTERS: f32 = 0.2;
    pub const BODIES: f32 = 0.33;
}

/// Light out of matter, and what stands in its way. See `shine.rs`.
pub mod shine {
    /// How far a whole Warden and a full sac shine. What is left of either shines less far.
    pub const WARDEN: f32 = 3.4;
    pub const SAC: f32 = 4.;
    /// With no more than this share of it left a light is out.
    pub const GOES_OUT: f32 = 0.04;
    /// A body's shadow is so many times as wide as its grains are from its middle on the average, and goes by all but this share of them for its height.
    pub const REACHES: f32 = 0.85;
    pub const STRAY: f32 = 0.04;
}
/// Ground that gives way: see `crate::ground`.
pub mod ground {
    /// Patches of it by depth - 1: none on the last floor, where there is nothing to fall to. And places that are tried.
    pub const PATCHES: [usize; 3] = [1, 2, 0];
    pub const TRIES: usize = 24;
    /// Tiles from the way in.
    pub const FROM_START: f32 = 6.;
    /// How thick the slab is, in tiles: thin enough that it carries a rat for good, and not a person. Under just what it can
    /// carry it lasts so many seconds, under more it goes as many times faster, up to `MOST` times.
    pub const THICK: f32 = 0.13;
    pub const LASTS: f32 = 6.;
    pub const MOST: f32 = 6.;
    /// How thick a floor is where somebody digs through it.
    pub const WHOLE: f32 = 1.;
    /// It is weighed once in so many steps. It shows cracks when so much of it is used up, and once all is, it warns for so many seconds.
    pub const EVERY: u32 = 8;
    pub const CRACKS: f32 = 0.25;
    pub const WARNS: f32 = 0.7;
    /// What one of damage takes, what a bomb on top of it takes, and what a slab takes along of the ones it is joined to.
    pub const BLOW: f32 = 0.12;
    pub const BLAST: f32 = 2.2;
    pub const PULLS: f32 = 0.3;
    /// What comes down on it breaks it at once if its weight, times how fast it lands, is so many times what the slab carries.
    pub const AT_ONCE: f32 = 6.;
    /// How deep the hole looks.
    pub const DEEP: f32 = 2.6;
    /// Hearts it costs, and seconds nothing else can hurt you.
    pub const HURTS: i32 = 1;
    pub const LANDS_SAFE: f32 = 2.5;
    pub const STUNS: f32 = 2.5;
    /// Whoever is pushed is over the edge when it is this near.
    pub const TIPS: f32 = 0.7;
    /// Where you land is so far from the Warden, and from anybody else.
    pub const FROM_WARDEN: f32 = 12.;
    pub const FROM_FOES: f32 = 5.;
    /// Pieces that are found again below, and the most a save says of what fell.
    pub const PIECES: usize = 12;
    pub const SAVED: usize = 40;
}
/// Traps as bodies: see `crate::traps`.
pub mod traps {
    /// Share of distant wall bows below the first floor that carry one heavy load.
    pub const HEAVY_LOAD: f32 = 0.5;
    /// Tiles a second, turns in radians per tile and the foot of the stone above and out from the launch tile centre.
    pub const ROLL: f32 = 17.;
    pub const TURNS: f32 = 1. / gem_matter::machines::RADIUS;
    pub const RELEASE: f32 = 0.035;
    pub const STAND_OFF: f32 = 0.32;
    /// Harm from a direct hit with a full sac, before it bursts.
    pub const SAC_HIT: i32 = 4;
    /// Seconds left on a fuse that passed through fire.
    pub const HOT_FUSE: f32 = 0.35;
    /// The share of a trap a blow of 1 is measured by, before what its stuff costs; and the most any one blow takes.
    pub const TRAP_BITE: f32 = 0.16;
    pub const MOST: f32 = 0.95;
    /// It is dead with fewer of its teeth than this, or less of its frame; and one that has no teeth, with less of its plate.
    pub const TEETH: f32 = 0.35;
    pub const FRAME: f32 = 0.4;
    pub const PLATE: f32 = 0.68;
    /// How far about a foot teeth count, and the share of them that must still be there to find it.
    pub const FOOT: f32 = 0.28;
    pub const FINDS: f32 = 0.4;
    /// What must lie on it to hold it, in grains of stone. Any one thing counts from so much, for a dropped sword holds nothing
    /// down, and neither does a skin of ice.
    pub const WEIGHT: f32 = 30.;
    pub const HEAVY: f32 = 1150.;
    /// Seconds from the step to what comes of it: spikes, a false flag, a dart. How long spikes stay up, and how long whoever they
    /// have gone into holds them there by standing still.
    pub const SPIKES_ARM: f32 = 0.35;
    pub const FLAG_ARMS: f32 = 0.5;
    pub const DART_ARMS: f32 = 0.45;
    pub const STAYS_UP: f32 = 1.;
    pub const HOLDS: f32 = 3.;
    /// Beats from one bite of what eats it to the next, and grains to a bite.
    pub const EATEN_EVERY: u32 = 12;
    pub const EATS: usize = 6;
    /// What a bomb beside it does, and what is left of that at the edge of the blast.
    pub const BLOWN: f32 = 14.;
    pub const EDGE_OF_IT: f32 = 0.3;
    /// How far a dart flies, how high, and what it does to furniture.
    pub const ROW: f32 = 12.;
    pub const DART_H: f32 = 1.;
    /// Tiles a second that it flies, and how many go into one bow.
    pub const DART_FLIES: f32 = 26.;
    pub const QUIVER: u8 = 4;
    pub const DART_CHIPS: i32 = 1;
}
/// Alcoves behind bars: see `crate::cages`.
pub mod cages {
    /// How many floors look for a place for one, and little more than half of those find it; how far off the pan may be; and
    /// how many places are tried.
    pub const CHANCE: f32 = 0.9;
    pub const PAN_REACH: i32 = 3;
    /// The same on a floor that has to have one.
    pub const PAN_FAR: i32 = 6;
    pub const TRIES: usize = 60;
    /// How often it is the stuff that goes with the room.
    pub const SUITS: f32 = 0.7;
    /// The share of whole bars that one of damage takes out, if they were made of nothing much; and how much less where the
    /// stuff is as hard as a blade, until so much of it is brittle.
    pub const BITE: f32 = 0.015;
    pub const HARD: f32 = 0.1;
    pub const BRITTLE_SHARE: f32 = 0.05;
    /// What lies about them is looked at once in so many steps, and the pan is weighed as often.
    pub const EVERY: u32 = 12;
    pub const WEIGHS: u32 = 6;
    /// Cells' worth of something on their tile that is enough to work on them; grains it eats each time, and how far up.
    pub const LEAST: f32 = 0.5;
    pub const GNAWS: usize = 24;
    pub const GNAWS_TO: f32 = 1.3;
    /// Cells' worth of water in bars of ice.
    pub const MELTWATER: f32 = 1.5;
    /// How high they go; the share of that a second, up and down; where they are out of the way; and how far they stir at each
    /// notch of a pan that has not enough on it.
    pub const HIGH: f32 = 2.25;
    pub const RISES: f32 = 1.4;
    pub const DROPS: f32 = 2.;
    pub const CLEARS: f32 = 0.8;
    pub const STIRS: f32 = 0.03;
    /// The share of the way up a second that hands haul them, and that they run back once those have let go; and how near the chain one
    /// has to stay.
    pub const HAULS: f32 = 0.3;
    pub const SLIPS: f32 = 0.07;
    pub const HAULS_FROM: f32 = 1.1;
    /// Weights are in grains of stone, by `Stuff::weighs`. What lifts the bars, the share of it that keeps them up, and the least
    /// a pan feels.
    pub const LIFTS: f32 = 1180.;
    pub const KEEPS: f32 = 0.9;
    pub const FEELS: f32 = 35.;
    /// The player, with nothing on; a full cell of what weighs as much as stone; and how much more there is in a heap than its skin of grains.
    pub const YOU: f32 = 950.;
    pub const CELL: f32 = 1430.;
    pub const HEAP: f32 = 5.;
    pub const HEARD: f32 = 7.;
}
/// The place on a floor that asks for what was taken at the rest before it: see `crate::asks`.
pub mod asks {
    /// How far somebody has to see for it to be a feat to stand before them; how far from them it lies; and cells of growth beside it.
    pub const SEES: f32 = 6.;
    pub const NEAR: std::ops::RangeInclusive<f32> = 2.2..=6.;
    pub const PATCH: f32 = 40.;
}
/// What keeps a floor from ever being a dead end: see `crate::passage`.
pub mod passage {
    /// Alarm that goes down ahead of whoever owes, for every gem of it.
    pub const OWED_ROUSES: f32 = 0.25;
}
/// Bodies that change: see `crate::changes`.
pub mod changes {
    /// How many of them there may be on the first, second and third floor, all kinds together.
    pub const MOST: [usize; 3] = [1, 2, 2];
    pub mod cinder {
        /// The share of it that sets at a look in something wet, and in the cold; and all at once under the power. The cells of
        /// water that the whole of it uses up.
        pub const SETS: f32 = 0.05;
        pub const CHILLS: f32 = 0.025;
        pub const CHILLED: f32 = 0.45;
        pub const USES: f32 = 4.;
        /// The share that runs again at a look: in a fire, on slag, and from its own heart.
        pub const FIRE_MELTS: f32 = 0.04;
        pub const SLAG_MELTS: f32 = 0.025;
        pub const HEART_MELTS: f32 = 0.004;
        /// Set through more than this it does not bend. Past this share it does not bleed; before, so many drops at most.
        pub const STATUE: f32 = 0.7;
        pub const CLOTS: f32 = 0.4;
        pub const LEAKS: f32 = 10.;
        /// Set feet light nothing, and a set arm throws nothing: from this share on.
        pub const STEPS_LIGHT: f32 = 0.6;
        /// What stiff legs take off its pace, and stiff arms put on the time it draws back for.
        pub const LEGS_LOSE: f32 = 0.7;
        pub const ARMS_LOSE: f32 = 0.8;
        /// How stiff it is before it looks for a fire, and when it has had enough of one; how far it sees one; and how much further
        /// off than it can hit somebody has to be.
        pub const SEEKS: f32 = 0.3;
        pub const SOFT: f32 = 0.05;
        pub const FIRE_SEEN: f32 = 7.;
        pub const THROAT: f32 = 0.6;
        /// Cells of slag that its blow leaves where it falls, and that lie where it has died. Drops a cut throws.
        pub const SPLASH: f32 = 2.5;
        pub const PUDDLE: f32 = 6.;
        pub const SPRAY: usize = 6;
        /// What a grain that runs costs a blow, where flesh costs 1; and the share of it that breaks off in one lump.
        pub const CLOSES: f32 = 5.;
        pub const LUMP: f32 = 0.12;
    }
    pub mod prism {
        /// Plates it has on when it is first met; and what a whole suit of them takes off its pace and off its arm.
        pub const STARTS_WITH: usize = 2;
        pub const HEAVY: f32 = 0.35;
        /// How near loose ether has to lie to be stirred, how long it has lain there first, and how many grains at a time, ten
        /// times a second.
        pub const DRAWS: f32 = 2.2;
        pub const LIES: f32 = 1.5;
        pub const AT_ONCE: usize = 16;
        /// How much of the brightness of what has just set goes, in each tenth of a second.
        pub const DIMS: u8 = 16;
        /// A plate with less of it left than this comes off at the next blow.
        pub const BEARS: f32 = 0.65;
        /// Seconds it stirs nothing: after a blow, and after a noise that went through it.
        pub const STUNG: f32 = 1.2;
        pub const SHAKEN: f32 = 3.;
        /// What a noise loses with each tile it has walked, in the measure of `noise`; how much of it has to be left to take a
        /// plate off, and how much for two; and how often. A gun does it from six tiles, a bomb from ten; blows never, nor feet, unless they come at a run in a whole suit of iron.
        pub const FADES: f32 = 1.8;
        pub const CRACKS: f32 = 15.;
        pub const SHATTERS: f32 = 26.5;
        pub const CRACKS_EVERY: f32 = 2.5;
        /// And how long it reels, with plates on and without.
        pub const REELS: f32 = 1.3;
        pub const REELS_BARE: f32 = 0.7;
        /// A plate rings from so much of a blow, and how far that is heard: less than would crack it.
        pub const RINGS_FROM: f32 = 0.35;
        pub const RING_HEARD: f32 = 12.;
        /// Places a charge fills.
        pub const FEEDS: usize = 300;
        /// What its voice says besides what everybody's does: a plate is whole, and one has been struck.
        pub const GROWN: f32 = 5.;
        pub const RINGS: f32 = 6.;
    }
    pub mod briar {
        /// Tiles: how far the thick of its growth goes, how far any of it, and how many arms it has to begin with.
        pub const FOOT: f32 = 1.3;
        pub const SPREADS: f32 = 3.7;
        pub const ARMS: usize = 7;
        /// How far off its foot the way past it keeps, which is further than it strikes; and how far off a door it keeps itself.
        pub const KEEPS_OFF: f32 = 2.35;
        pub const DOORSTEP: f32 = 1.6;
        /// Thinner than this and it feels nothing through it. Steps from one look at what hangs together to the next.
        pub const THIN: f32 = 0.12;
        pub const LOOKS: u32 = 18;
        /// What is left of the speed of whoever walks in it.
        pub const DRAGS: f32 = 0.82;
        /// A root: how long the floor heaves, how far from the middle of that it strikes, how long until the next, and its harm to
        /// others than the player.
        pub const ROOT_TELL: f32 = 0.75;
        pub const ROOT_REACH: f32 = 0.6;
        pub const ROOT_RESTS: f32 = 1.1;
        pub const ROOT_HARM: i32 = 2;
        /// How fast what it tears up goes, in tiles a second: into view, and not as high as the eyes.
        pub const HEAVES: f32 = 6.;
        /// Runners: how long it goes on after somebody, how often, how many it has in it, and at how many cells it stops.
        pub const REMEMBERS: f32 = 12.;
        pub const RUNS_EVERY: f32 = 0.8;
        pub const SHOOTS: u32 = 60;
        pub const MOST: u32 = 320;
        /// Mending: how long after a blow, how often a cell goes into it, how many go into a limb, and how many it keeps.
        pub const SULKS: f32 = 1.5;
        pub const MENDS_EVERY: f32 = 0.3;
        pub const LIMB_COSTS: usize = 24;
        pub const SPARES: u32 = 50;
        /// How long it stays awake, and how far it turns in a step.
        pub const STIRRED: f32 = 3.;
        pub const TURNS: f32 = 0.035;
    }
    pub mod mimic {
        /// How near somebody comes before it opens; from how near it comes after them, how fast and how far from where it was; tiles to a knock.
        pub const SPRINGS: f32 = 1.05;
        pub const STALKS: f32 = 6.;
        pub const SHUFFLES: f32 = 0.9;
        pub const STRAYS: f32 = 3.;
        pub const STEP: f32 = 0.3;
        /// How far to either side of where they look it counts as seen, in radians.
        pub const WATCHED: f32 = 1.05;
        /// A noise that carries this far makes it jump, if it is half as near as that.
        pub const JUMPS_AT: f32 = 8.;
    }
}
/// What bears a standing flame, and how it goes.
pub mod perches {
    /// So far under its embers a blow meets what bears them and no longer the fire.
    pub const BELOW: f32 = 0.1;
    /// So far down, in radians, whoever means it looks.
    pub const MEANT: f32 = 0.05;
    /// With less of its bed than this a flame is out.
    pub const GOES_OUT: f32 = 0.25;
    /// How fast one goes that is knocked off or over, in tiles a second, and how fast it turns.
    pub const GOES: f32 = 1.6;
    pub const TURNS: f32 = 4.;
}


/// What is there to be found by whoever looks. See `crate::secrets`.
pub mod secrets {
    /// By depth - 1: hollow places, things inside things, seams in the walls, rooms that tell what happened.
    pub const HOLLOWS: [usize; 3] = [1, 2, 2];
    pub const STOWS: [usize; 3] = [2, 3, 3];
    pub const SEAMS: [usize; 3] = [2, 3, 4];
    pub const TALES: [usize; 3] = [1, 2, 2];
    /// Whoever went before: how black a fire left them, the share of what could be eaten on them that was, and how much ran out.
    pub const FOLLOWED_SINGED: f32 = 0.85;
    pub const FOLLOWED_EATEN: f32 = 0.7;
    pub const FOLLOWED_RUNS: f32 = 4.;
    /// Seconds after anything else was said before a word is said of them.
    pub const FOLLOWED_WAITS: f32 = 6.;
    /// Gems hidden on one floor, at most. The way down never counts on them.
    pub const GEMS: usize = 2;
    /// Tiles between two hollows, and how far beyond one there is somewhere else that is on the map.
    pub const APART: i32 = 8;
    pub const FLANKED: i32 = 8;
    /// What the thin wall of a hollow still takes once it has been struck, as `building::WALL_STANDS`.
    pub const THIN: f32 = 8.;
    /// A knock beside the place, against one on it.
    pub const BESIDE: f32 = 0.45;
    pub const TRICKLE: usize = 16;
    /// How far off the air that goes into a crack still bends a flame.
    pub const DRAWS: f32 = 3.2;
    /// What lies within so far of a crack runs to it; how much a cell gives each time, looked at once in so many steps; and what goes in.
    pub const RUNS_FROM: f32 = 1.8;
    pub const RUNS: f32 = 0.05;
    pub const SINKS: f32 = 0.10;
    pub const SEEP_EVERY: u32 = 6;
    pub const TAKES: f32 = 40.;
    /// Oil behind a wall that fire brings down.
    pub const BURSTS: f32 = 3.;
    /// Ether in a seam of iron, of crystal, of gold and of light stone, and behind a light in a wall, and how much of it each way of digging gets out.
    pub const WORTH: [f32; 5] = [3., 4., 6., 4., 1.];
    /// How far such a light shines, in tiles, and how many rooms on the way down may be without one between two that have.
    pub const GLIM_SHINES: f32 = 5.4;
    pub const GLIMS_APART: usize = 1;
    /// Tiles from which one counts as in view: no two are, from anywhere.
    pub const GLIM_SEEN: i32 = 16;
    pub const BLADE: f32 = 1.;
    pub const BALL: f32 = 0.6;
    pub const BILE: f32 = 0.5;
    pub const BOMB: f32 = 0.35;
    /// The share of iron, crystal, gold, light stone and a set light that one of damage takes out: crystal is hard and there is little of it.
    pub const SEAM_BITE: [f32; 5] = [0.07, 0.2, 0.08, 0.1, 0.2];
    /// Iron lies near heat and crystal near standing water, within so many tiles. Gold lies this far along the way down, 0 to 1.
    pub const BY_HEAT: f32 = 7.;
    pub const BY_WATER: f32 = 3.5;
    pub const FAR_IN: f32 = 0.6;
    pub const SEAMS_APART: i32 = 6;
    /// Bile at the foot of a seam: enough to be at work, places it eats each time, how often, and the iron that holds the gold.
    pub const EATS_AT: f32 = 0.3;
    pub const EATS: usize = 14;
    pub const EATS_EVERY: u32 = 12;
    pub const LETS_GO: f32 = 0.35;
    /// How often a floor with standing water has something frozen into it; how wide the ice is, and how near to the thing some must be left.
    pub const ICED: f32 = 0.7;
    pub const ICE_R: f32 = 1.3;
    pub const ICE_HOLDS: f32 = 0.3;
    /// Whoever a room tells of stays in it, though they wake, while the player is further off than this and has not been in.
    pub const STAYS: f32 = 9.;
}

/// How what a floor is made of runs into what is next to it: see `crate::delve::mingle`. Whole numbers are steps, five to a tile, but for `GIVES`.
pub mod mingle {
    /// How far a place is from being built like something whose rooms are elsewhere, however well the ground would do for it.
    pub const FOREIGN: u32 = 0;
    /// And how far it is from anything the ground does nothing for.
    pub const UNFIT: u32 = 90;
    /// The same for a room that was built like it all the same.
    pub const BUILT_SO: u32 = 14;
    /// How ragged all of that is.
    pub const RAGGED: u32 = 14;
    /// What it costs to come through a door that shuts. Through a vault's, or behind a cracked wall, nothing comes.
    pub const SILL: u32 = 4;
    /// At the foot of a stair, how far it is from being like the floor beyond.
    pub const STAIR: u32 = 0;
    /// How broad a border is: so many steps further off than what is nearest, and there is a quarter as much of it.
    pub const SOFT: f32 = 18.;
    /// The most of a floor's rooms that may be built alike, and how far one that has more is pushed back each time, in rooms.
    pub const MOST: f32 = 0.6;
    pub const YIELDS: f32 = 0.35;
    /// The same for the ground itself: the most of it, how many times one that has more gives way, and how many steps each time.
    pub const GROUND: f32 = 0.55;
    pub const GIVES: usize = 14;
    pub const GIVEN: u32 = 4;
}

/// Borders between two kinds of place: see `crate::hems`.
pub mod hems {
    /// How much of a tile each of the two is, at least; how far apart the patches lie, as a pitch; tiles left clear about a way.
    pub const BOTH: f32 = 0.28;
    pub const PATCHES: f32 = 0.45;
    pub const CLEAR: f32 = 2.2;
    /// Tiles to a floor that are wet for it, and that something grows on for it.
    pub const WET: usize = 26;
    pub const GROWS: usize = 34;
    /// No more is sown where a floor has so many cells already, over what it begins with.
    pub const OVER: usize = 380;
    /// Cells' worth: of water, of what lies on it, of a crust, and how many cells something takes hold in.
    pub const POOL: f32 = 2.4;
    pub const FILM: f32 = 0.5;
    pub const CRUST: f32 = 5.;
    pub const PATCH: f32 = 12.;
    /// Every seep has its turn once in so many steps, so far from the next one's, and gives so much at most: what dries off a tile and a little over.
    pub const SEEPS_EVERY: u32 = 120;
    pub const SEEPS_APART: usize = 2;
    pub const SEEPS: f32 = 0.25;
    /// Places that steam, how many steps from one hiss to the next, and how near one has to be.
    pub const STEAMS: usize = 8;
    pub const STEAMS_EVERY: u32 = 170;
    pub const HEARD: f32 = 10.;
}

/// What creeps over the walls: see `crate::roots`.
pub mod roots {
    /// A generated floor and any one room in it, including branches and hanging vines.
    pub const FLOOR_MAX: usize = 48;
    pub const ROOM_MAX: usize = 12;
    /// Relative density and the extra slope a bank can carry while bound through by a living root.
    pub const MUCH: f32 = 0.45;
    pub const HOLDS: f32 = 2.2;
    pub const HOLDS_TO: f32 = 1.2;
    /// Runs there may ever be on a floor.
    pub const RUNS_MAX: usize = 240;
    /// Roots that begin along one tile of wall where there are as many as there can be, and how near two of them begin.
    pub const EVERY_WALL: f32 = 0.42;
    pub const APART: f32 = 0.8;
    /// From how many tiles off they make for water, and how many there are where there is none, of those beside it.
    pub const SMELLS: f32 = 5.;
    pub const PARCHED: f32 = 0.12;
    /// How far its middle is from the stone, of its own thickness.
    pub const SITS: f32 = 0.45;
    /// How much its way changes with each length, and how a joint between blocks draws it.
    pub const WANDERS: f32 = 0.24;
    pub const SEAMS: f32 = 0.4;
    /// How strongly it comes back to the way it was bound for.
    pub const HOMES: f32 = 0.34;
    /// Nothing thinner has side roots.
    pub const THINNEST: f32 = 0.034;
    /// How often a run under the roof has a vine on it, and how high over the floor that ends.
    pub const VINES: f32 = 0.4;
    pub const CLEARS: f32 = 1.75;
    /// A root is looked at once in so many steps, and only while something is going on in it.
    pub const LOOKS: u32 = 12;
    /// Looks at the most, before anybody comes, until what stands in water is as full as it gets.
    pub const SETTLES: usize = 160;
    /// How long each of those is, in seconds. One in which less than so much changes in a second is at rest.
    pub const YEARS: f32 = 1.;
    pub const RESTS: f32 = 0.005;
    /// What one that stands in a pool takes out of it for each look.
    pub const DRINKS: f32 = 0.012;
    /// The share of a run's grains that a blow is worth for each point of its harm.
    pub const BITE: f32 = 0.12;
    /// How near a line of sight has to come to one for a blade to meet it.
    pub const NEAR: f32 = 0.3;
    /// Cells of sap for the water that a cut lets out of a length.
    pub const DROPS: f32 = 3.;
    /// How far from the middle of a burning tile, and how high, fire reaches one.
    pub const FIRE_R: f32 = 0.85;
    pub const FIRE_H: f32 = 1.3;
    /// For each look: how likely bark and wood that burn are gone, and how likely each sets light to a neighbour.
    pub const BARK_GOES: f32 = 0.07;
    pub const WOOD_GOES: f32 = 0.018;
    pub const SPREADS: f32 = 0.3;
    /// Grains that grow again for each look on one that has all the water it can hold.
    pub const GROWS: usize = 2;
    /// A length with less of itself than this is a gap.
    pub const GAP: f32 = 0.3;
    /// Burning runs that light a place, at most.
    pub const LIGHTS: usize = 5;
}
/// What water does to a stuff that takes it in (see `damp`).
pub mod damp {
    /// How full it is in damp earth, and in a pool.
    pub const DAMP: f32 = 0.7;
    pub const FULL: f32 = 1.;
    /// The share of the gap that is closed in a second where water comes; what is lost in a second where none does.
    pub const RISES: f32 = 0.5;
    pub const DRIES: f32 = 0.028;
    /// Below this it is dry and brittle; below that it lets go of what it grew to.
    pub const DRY: f32 = 0.28;
    pub const LETS_GO: f32 = 0.06;
    /// How much thinner it is without water, and thicker with all it can hold.
    pub const SHRINKS: f32 = 0.24;
    pub const SWELLS: f32 = 0.25;
    /// How much more a blow breaks of what is dry, and of what is frozen.
    pub const DRY_BITE: f32 = 1.5;
    pub const FROZEN_BITE: f32 = 4.;
    /// The share of its water that a cut lets out.
    pub const BLEEDS: f32 = 0.35;
    /// Water that fire drives out in a second, and how dry it has to be to burn.
    pub const STEAMS: f32 = 0.16;
    pub const BURNS: f32 = 0.34;
    /// Frost it takes in for each second of cold, how fast that leaves it, and from where on it is frozen.
    pub const CHILLS: f32 = 0.7;
    pub const THAWS: f32 = 0.03;
    pub const FROZEN: f32 = 0.5;
    /// How bad what it drank has to be to kill it, and how much of that is gone in a second.
    pub const KILLS: f32 = 0.45;
    pub const MENDS: f32 = 0.01;
}
/// Water that runs without end.
pub mod stream {
    /// Steps between one look at whether anything is in its way and the next.
    pub const EVERY: u32 = 20;
    /// How deep it stands over whatever it runs on, and in a hollow over the rim of it.
    pub const STANDS: f32 = 0.16;
    /// Ground this much lower is downhill; less is level.
    pub const LEVEL: f32 = 0.04;
    /// How deep a hollow it fills, and how many tiles of one, before the ground drinks what comes. How long it may be.
    pub const DEEPEST: f32 = 1.3;
    /// Of so many tiles of running water one at a time is looked at for ice.
    pub const FREEZES_AT_ONCE: u32 = 24;
    pub const DEEPEST_OF_A_RIVER: (f32, usize) = (2.2, 220);
    pub const POOL: usize = 90;
    pub const LONGEST: usize = 700;
    /// How much higher or lower than its bed the ground beside it may lie, to be under it too.
    pub const EASY: f32 = 0.4;
    /// How fast water goes away from under a tall fall, in tiles a second, and how far out that is felt; and from what depth on nobody stands firm in it.
    pub const BOILS: f32 = 2.6;
    pub const BOILS_OUT: f32 = 4.;
    pub const WAIST: f32 = 0.7;
    /// From this weight on (tiles of water a second times how far it falls) a fall beats down whoever is under it.
    pub const BEATS: f32 = 6.;
    /// How far out from its edge it comes down at the most.
    pub const FAR: f32 = 1.35;
    /// From this drop on it does not run down but falls; and from this one on it hides who is behind it.
    pub const FALLS: f32 = 0.55;
    pub const VEILS: f32 = 1.5;
    /// How fast it goes on the level and what a steep bed adds, in tiles a second; and in a pool.
    pub const RUNS: f32 = 1.;
    pub const STEEP: f32 = 7.;
    pub const FASTEST: f32 = 3.;
    pub const IDLES: f32 = 0.35;
    /// How high a tile is dammed by a crust all over it, and by something solid standing there.
    pub const CRUST: f32 = 0.35;
    pub const STOOD: f32 = 0.9;
    /// Steps between one look at what is in the water and the next.
    pub const BEAT: u32 = 6;
    /// What weighs so many grains of stone goes as fast as the water; twice that, half as fast. And how much of its speed the
    /// player has to put up with.
    pub const CARRIES: f32 = 260.;
    pub const TUGS: f32 = 0.3;
    /// How many stuffs may be adrift in how many places. How much is left of one after a tile, if it floats and if it mixes.
    pub const ADRIFT: usize = 64;
    pub const KEEPS: f32 = 0.98;
    pub const MIXES: f32 = 0.8;
    /// How long a slick burns on one tile before it has gone by, and how much of it that takes in a second.
    pub const SLICK_BURNS: f32 = 1.6;
    pub const SLICK_USES: f32 = 0.5;
    /// How far from where it lands the ground is wet.
    pub const SPRAY: f32 = 2.2;
}
/// Walls in blocks: see `crate::masonry`. What they bear is the bank's.
pub mod masonry {
    /// Weathered faces in the courtyard. Distances are in grains except the spacing between sites, in tiles.
    pub const WEATHER_SITES: usize = 6;
    pub const WEATHER_APART: i32 = 4;
    pub const WEATHER_EXIT: i32 = 3;
    pub const WEATHER_FOOT: i32 = 12;
    pub const WEATHER_WIDE: i32 = 6;
    pub const WEATHER_HIGH: i32 = 4;
    pub const WEATHER_DEPTH: i32 = 4;
    pub const WEATHER_SALT: u32 = 0x5e48_6af1;

    /// A block takes so much of the root of what its stuff bears pressed and pulled: two good blows of a sword for one of
    /// stone in a whole wall. So much of that is left to one that nothing holds.
    pub const TOUGH: f32 = 1. / 139.;
    pub const ALONE: f32 = 0.3;
    /// So much of a wall at the most feels one blow, in blocks of half a tile each way.
    pub const OUT_OF: f32 = 4.;
    /// How many times as much wall a blow reaches in what comes away in sheets.
    pub const SHEETS: f32 = 3.;
    /// How many cubic tiles of stone a full wet face can lose in a second, the tallest wet band, and the cost of one bite across the face.
    pub const DISSOLVES: f32 = 0.06;
    pub const LAPS: f32 = 0.4;
    pub const BITES: f32 = 0.12;
    /// Bare rock under what eats it goes a layer of grains at a time, on every third of the beats on which a wall is eaten, which is as
    /// fast. So many layers in all: a hollow one can step out of, and no shaft.
    pub const LAYER_EVERY: u32 = 3;
    pub const LAYERS: usize = 6;
    /// So many seconds after a blow, and so near to it, what comes down is still the work of whoever struck.
    pub const AT_IT: f32 = 4.;
    pub const AT_IT_R: f32 = 2.;
    /// A bomb, in the same measure, right beside it.
    pub const BLAST: f32 = 16.;
    /// What is left of a stuff's strength where two of its blocks meet.
    pub const MORTAR: f32 = 0.8;
    /// What the roof puts on each block at the top, in grains of stone, as it was built: a good bay's worth over the four.
    pub const ROOF: f32 = 1200.;
    /// How much stiffer they are one on the other than side by side; how many rounds there are in
    /// a step, and at once when something has gone.
    pub const STIFF: f32 = 12.;
    pub const ROUNDS: usize = 6;
    pub const SETTLES: usize = 24;
    /// Seconds a joint stands being asked too much, and between one that goes and the next.
    pub const HOLDS_ON: f32 = 1.;
    pub const CRACKS_EVERY: f32 = 0.05;
    /// A joint is drawn anew when it is open by one more of these, of 65535: a thirty-second of it.
    pub const SEEN_OPEN: u16 = 2048;
    /// How much of what a stone's joints bear is gone when another tears loose from it, by one of half a tile each way; and what is
    /// always left of it. A blow has no easier work with it.
    pub const JOLT: f32 = 1.0;
    pub const SHAKES_TO: f32 = 0.2;
    /// Seconds a block hangs that nothing holds, before it falls: time to get out from under it.
    pub const HANGS: f32 = 0.9;
    /// Seconds between one thing that a joint with too much on it lets run and the next, and how much its crack grows by then.
    pub const TELLS: f32 = 0.2;
    pub const GROWS: f32 = 0.06;
    /// So much of what it bears is asked of a wall before it creaks. One with a hole in it that stands is asked less.
    pub const GROANS: f32 = 0.6;
    /// How far gone one sounds that stands, at the most.
    pub const MURMURS: f32 = 0.7;
    /// Walls so near each other, in tiles, groan with one voice, and so many seconds apart at the least.
    pub const TOGETHER: f32 = 2.5;
    pub const SAYS: f32 = 1.5;
    /// The same for what hangs and is about to fall: that is always said, once for all that goes together.
    pub const SAYS_AGAIN: f32 = 0.4;
    /// What cuts a block through, in what a grain of its stuff costs an edge: wood is sooner cut than broken, stone never.
    pub const CUTS: f32 = 0.6;
    /// How high flames reach, how many tiles of depth they burn through per second at full heat and tinder, and how often the face is updated.
    pub const FLAME: f32 = 2.;
    pub const BURNS: f32 = 0.35;
    pub const BURNS_EVERY: u32 = 15;
    /// So much of a wall, in blocks of half a tile each way, lies so near together; any more there goes to bits.
    pub const HEAP: f32 = 2.;
    pub const HEAP_R: f32 = 0.8;
    /// So much more one counts for there than is left of it, if blows took their bite of it before it fell: three in a hundred is the most they take.
    pub const NICKED: f32 = 1.03;
    /// Pieces that come out in one step.
    pub const OUTS: usize = 3;
    /// Distance from a burst, in tiles, at which half the pressure is felt.
    pub const CRUMBLE_REACH: f32 = 0.45;
    /// What it takes to crush a stone to loose grains, in multiples of its breaking strength.
    pub const CRUMBLE: f32 = 3.;
    /// Even a badly chipped stone takes this share of what the whole stone took.
    pub const CRUMBLE_MIN: f32 = 0.25;
    /// How high somebody is who has to get through, and between which heights over the ground a hole is one to look through.
    pub const HEAD: f32 = 1.75;
    pub const SEEN: (f32, f32) = (0.25, 2.5);
    /// How far a stone may reach into a tile that is open, and how wide a gap is to see through, in grains.
    pub const TOOTH: i32 = 3;
    pub const LOOKS: i32 = 6;
}
/// How a wall that nobody has touched looks: see `crate::facing`.
pub mod facing {
    /// How sound the ground has to be to hold up a wall, of 255 taken from it; how far the wall is down at the worst, and over how many grains that
    /// goes, for it gives as a whole; and how far one floor lies under the next, in 64ths of a tile.
    pub const HOLDS: i32 = 60;
    pub const SINKS: i32 = 4;
    pub const WIDE: i32 = 30;
    pub const DOWN: i32 = 512;
    /// In quarters of a grain: how far the mortar lies back, and how much further one broke at its edges for every step a way of building is rougher.
    pub const MORTAR: i32 = 5;
    pub const BROKE: i32 = 2;
    /// Nothing of a stone stands out further, for whoever walks by.
    pub const OUTEST: i32 = 11;
    /// How much lighter or darker one stone is than another, in quarters of a step; and how dark rock is that is soft.
    pub const UNLIKE: i32 = 3;
    pub const SOFT: i32 = -2;
    /// Of a wall that is cracked through: in how many steps it goes, at which of them it begins, for one has to see it from across a room, how much deeper its joints are empty for each, and how far a stone slips, in
    /// quarters of a grain.
    pub const GAPES: i32 = 6;
    pub const SEEN: i32 = 3;
    pub const EMPTY: i32 = 6;
    pub const SLIPS: i32 = 3;
}
/// What the years before anybody came did to what was built: see `crate::age`.
pub mod age {
    /// How old what is built is on the first floor; the third is a third as old. In so many steps.
    pub const YEARS: f32 = 450.;
    pub const STEPS: u32 = 12;
    /// How many of those years count for a joint that was well made, and for the worst there is.
    pub const WELL: f32 = 0.3;
    pub const BADLY: f32 = 4.;
    /// Wetter ground than this makes a wall damp; and how damp moss keeps the foot of one anywhere.
    pub const DAMP_FROM: f32 = 0.12;
    pub const MOSS_DAMP: f32 = 0.75;
    /// Water runs down a wall so much further than it climbs in it: a tile down is as this much up.
    pub const RUNS_DOWN: f32 = 0.35;
    /// How far from the way in a winter gets.
    pub const FROST_REACH: f32 = 12.;
    /// No joint is further open than this by itself: whatever stands has stood until now.
    pub const MOST: f32 = 0.6;
}
/// What lies on walls and ceilings: see `crate::faces`.
pub mod faces {
    /// How high over the ground a fire smokes, in tiles.
    pub const FLAME: f32 = 0.35;
    /// How far to each side of its middle a tile burns: two that burn side by side blacken one roof.
    pub const BROAD: f32 = 0.4;
    /// How far past that its soot gets, by how far it chars the floor, and how much further up than aside.
    pub const REACHES: f32 = 0.9;
    pub const RISES: f32 = 3.8;
    /// So near, as a share of all that, everything is dry.
    pub const DRIES: f32 = 0.7;
    /// How much soot a fire lays in the end where it stands, on the scale of 255: over that it is black for good, and only further off or higher up it thins.
    pub const LAYS: f32 = 560.;
    /// How high rime stands over a rimed floor, in tiles; and how much of what is under a ceiling drips off in a second.
    pub const RIMES: f32 = 0.55;
    pub const DRIPS: f32 = 0.05;
    /// From here on a cell is wet: it can freeze through. And what a fire takes of that, of what it lays in soot.
    pub const WET: u8 = 40;
    pub const STEAMS: f32 = 2.;
    /// So much rime or soot on a wall, and nothing that climbs it holds there.
    pub const SLIPS: u8 = 200;
    /// How high rain wets a wall from its foot, in tiles.
    pub const RAINS: f32 = 1.2;
    /// What is charred through burns so much more slowly under it.
    pub const SHIELDS: f32 = 0.3;
    /// How much more slowly it dries under what grows on it.
    pub const KEEPS_WET: f32 = 0.6;
}
/// What grows up the walls: see `crate::climbs`.
pub mod climbs {
    /// The highest it gets, in tiles, from the thickest foot on the wettest wall; and how much of that on a dry one.
    pub const UP: f32 = 1.6;
    pub const DRY: f32 = 0.5;
    /// So thick it has to be for more to climb over it.
    pub const STANDS: f32 = 0.25;
    /// What it loses in a second with nothing under it.
    pub const CUT_OFF: f32 = 0.05;
    /// How high a blade is drawn along a wall.
    pub const HAND: f32 = 0.9;
}
/// What gets at the walls while somebody is there: see `crate::seeps`.
pub mod seeps {
    /// In steps: how often it is looked whether anything has. And in so many looks every wall has its turn with the water.
    pub const SEEPS_EVERY: u32 = 60;
    pub const TURNS: u32 = 40;
    /// From here on a cell counts as frozen through, and as burnt black.
    pub const RIMED: u8 = 128;
    pub const BLACK: u8 = 128;
    /// No joint is touched for less than this much of it.
    pub const LEAST: f32 = 0.004;
    /// In tiles: the highest that damp climbs in anything.
    pub const HIGHEST: f32 = 1.9;
    /// So full a root is as thick as it gets, and so dry it has shrunk again. That far into the stone and that far about it looks for a joint, and widens it by so
    /// much if it lies along all of it.
    pub const SWOLLEN: f32 = 0.9;
    pub const SHRUNK: f32 = 0.55;
    pub const IN: f32 = 0.12;
    pub const ROOT_AT: f32 = 0.2;
    pub const WEDGES: f32 = 0.08;
}
/// How whoever built a place cut and set its stones: see `crate::bond`. In grains, but for `out`, which is in quarters of one.
pub mod bond {
    pub struct Way { pub seed: u32, /// How a tile's height is made up of courses; and the one with the heads of doors in it, where a bed lies at `HEAD`.
        pub splits: &'static [&'static [i32]], pub head: &'static [&'static [i32]], /// How long a stone is in tenths of its height, and by how much of half its length a joint strays, of a hundred.
        pub long: i32, pub stray: i32, /// The shortest there is, and how far upright joints keep from those below.
        pub least: i32, pub lap: i32, /// How wide a joint is; of a hundred places how many have a stone two courses high; how much may be off a corner.
        pub joint: i32, pub jump: i32, pub corner: i32, /// Of a thousand so many stand out so far at most, from the commonest on. As many sit back, but none further than `BACK`.
        pub out: &'static [(u32, i32)] }
    /// Cut stone, stone squared by the hammer, whatever lay about, brick, and beams.
    /// And rock that somebody dug into, by turns, so that the next tile's is another's.
    pub const MEGALITHIC: u8 = 7;
    pub const WAYS: [Way; 8] = [
        Way { seed: 1, splits: &[&[12, 12], &[14, 10], &[10, 14], &[13, 11]], head: &[&[14, 10]], long: 22, stray: 60, least: 12, lap: 5, joint: 1, jump: 0, corner: 1, out: &[(800, 1), (1000, 2)] },
        Way { seed: 2, splits: &[&[10, 14], &[8, 9, 7], &[6, 10, 8], &[13, 11], &[9, 5, 10], &[15, 9], &[7, 7, 10]], head: &[&[14, 10], &[8, 6, 10], &[5, 9, 10]], long: 21, stray: 88, least: 6, lap: 4, joint: 1, jump: 34, corner: 2, out: &[(620, 2), (880, 4), (975, 7), (1000, 10)] },
        Way { seed: 3, splits: &[&[7, 9, 8], &[10, 6, 8], &[5, 8, 11], &[12, 12], &[6, 6, 5, 7], &[9, 15]], head: &[&[8, 6, 10], &[6, 8, 10], &[5, 9, 10]], long: 17, stray: 96, least: 5, lap: 3, joint: 2, jump: 46, corner: 3, out: &[(520, 3), (830, 5), (965, 8), (1000, 11)] },
        Way { seed: 4, splits: &[&[4, 4, 4, 4, 4, 4]], head: &[&[4, 5, 5, 5, 5]], long: 22, stray: 18, least: 4, lap: 2, joint: 1, jump: 0, corner: 1, out: &[(850, 1), (985, 2), (1000, 5)] },
        Way { seed: 5, splits: &[&[12, 12], &[14, 10], &[10, 14]], head: &[&[14, 10]], long: 30, stray: 70, least: 10, lap: 6, joint: 1, jump: 0, corner: 1, out: &[(900, 1), (1000, 2)] },
        Way { seed: 6, splits: &[&[12, 12], &[14, 10], &[10, 14], &[8, 16]], head: &[&[14, 10], &[8, 6, 10]], long: 17, stray: 96, least: 6, lap: 3, joint: 1, jump: 0, corner: 3, out: &[(520, 3), (830, 5), (965, 8), (1000, 11)] },
        Way { seed: 7, splits: &[&[12, 12], &[14, 10], &[10, 14], &[8, 16]], head: &[&[14, 10], &[8, 6, 10]], long: 17, stray: 96, least: 6, lap: 3, joint: 1, jump: 0, corner: 3, out: &[(520, 3), (830, 5), (965, 8), (1000, 11)] },
        Way { seed: 8, splits: &[&[17, 7], &[5, 19], &[14, 4, 6], &[8, 16], &[6, 5, 13], &[12, 12]], head: &[&[14, 10], &[5, 9, 10]], long: 28, stray: 100, least: 5, lap: 3, joint: 0, jump: 61, corner: 7, out: &[(260, 2), (620, 6), (925, 11), (1000, 15)] },
    ];
    pub const BACK: i32 = 6;
    /// The tile's height in which doors end, and how high in it.
    pub const HEAD: (i32, i32) = (2, 14);
    /// How long the stones at a corner are, by turns, and how far a lintel lies on the wall beside the door.
    pub const QUOIN: i32 = 20;
    pub const RESTS: i32 = 10;
    /// No stone is higher than this, and one that is two courses high lies so far from every end.
    pub const HIGHEST: i32 = 19;
    pub const CLEAR: i32 = 26;
}
/// Joists, beams and ribs (`beams.rs`).
pub mod beams {
    /// How many times what lay on it each was made to bear, as `frame::MARGIN` for the roof.
    pub const MARGIN: f32 = 2.4;
}
/// Floors and roofs, stone by stone (`paving.rs`). Lengths in grains, 24 to a tile; heights in quarters of one.
pub mod paving {
    /// The greatest loss from weathering the gatehouse's top course, in grains.
    pub const GATE_CAP_WEAR: f32 = 8.;
    /// The spacing of weathered patches in quarter tiles.
    pub const GATE_WEAR_SPAN: f32 = 2.4;
    /// Weathered boards in the lean-to vary in thickness along and across their grain.
    pub const BOARD_CAP_WEAR: f32 = 6.;
    /// Fall from the garden lintel's crown to either shoulder, in grains.
    pub const ARCH_CAP_SHOULDER: f32 = 3.;
    pub const ARCH_CAP_WEAR: f32 = 2.;
    /// How far a flag hangs lower that nothing holds, and at the most a piece of it once it is broken, in quarters.
    pub const HANGS: i32 = 2;
    pub const DROPS: i32 = 3;
    /// How many grains of gap there are round one, and how wide it is cracked, squared from the middle of the crack; how much darker than mortar it is in there, and than
    /// other stone the flag is, for the damp of the floor below seeps through it: in quarters of a step, and more than the quarry has of its own.
    pub const APART: i32 = 2;
    pub const CRACK: i64 = 3;
    pub const DARK: i32 = 12;
    pub const SEEPS: i32 = 8;
    /// How broad the rows are in two tiles. No joint lies nearer than `SLIVER` to the middle, where a wall may stand, unless it is there.
    pub const ROWS: &[&[i32]] = &[&[24, 24], &[14, 20, 14], &[18, 16, 14], &[16, 14, 18], &[24, 12, 12], &[12, 22, 14], &[16, 16, 16], &[14, 16, 18]];
    pub const SLIVER: i32 = 6;
    /// The same of boards, of which there are four rows at the least. After so many bearers their ends come round again, and one in so many goes on past its middle one.
    pub const BOARDS: &[&[i32]] = &[&[8, 9, 7, 8, 9, 7], &[10, 8, 12, 9, 9], &[9, 7, 8, 12, 12], &[11, 13, 8, 9, 7], &[7, 10, 13, 8, 10], &[12, 12, 9, 8, 7], &[9, 9, 12, 10, 8], &[8, 8, 8, 7, 9, 8], &[13, 11, 11, 13]];
    pub const TURNS: i32 = 5;
    pub const LONG: i32 = 4;
    /// How thick a board is; how broad and how deep the bearers under it are; how far from its end its nails are.
    pub const BOARD: i32 = 2;
    pub const BEARER: (i32, i32) = (6, 4);
    pub const NAIL: i32 = 2;
    /// How far boards have sprung or sunk, as `OUT` for flags. Of a thousand how many are split, and how many more for every quarter that feet took off; how
    /// deep a split is; and how many of the short ones on a way are trodden through.
    pub const SPRUNG: &[(i32, i32)] = &[(620, 0), (800, -1), (930, 1), (980, 2), (1000, 3)];
    pub const SPLIT: (i32, i32) = (50, 40);
    pub const SPLITS: i32 = 6;
    pub const TRODDEN: i32 = 45;
    /// The looks whose floors and roofs are laid piece by piece. One that is not in here has its old flat picture.
    pub const LAID: &[crate::map::Biome] = { use crate::map::Biome::*; &[Timber, Stone, Moss, Cistern, Ember, Bone] };
    /// Floors of many things of one sort (`courses.rs`): how broad the rows are in two tiles, how far apart joints are in a row, how far one may stray, how
    /// far every other row is shifted, and how many of a thousand are gone.
    pub struct Course { pub sort: gem_matter::blocks::Sort, pub rows: &'static [i32], pub pitch: i32, pub stray: i32, pub shift: i32, pub gone: i32 }
    use gem_matter::blocks::Sort;
    pub const COBBLES: Course = Course { sort: Sort::Cobble, rows: &[10, 9, 10, 9, 10], pitch: 11, stray: 2, shift: 5, gone: 12 };
    pub const TILES: Course = Course { sort: Sort::Tile, rows: &[12, 12, 12, 12], pitch: 12, stray: 0, shift: 0, gone: 28 };
    pub const BRICKS: Course = Course { sort: Sort::Brick, rows: &[12, 12, 12, 12], pitch: 24, stray: 0, shift: 12, gone: 8 };
    pub const CHIPS: Course = Course { sort: Sort::Tile, rows: &[8, 8, 8, 8, 8, 8], pitch: 9, stray: 2, shift: 4, gone: 30 };
    /// One tile in so many each way may have a grate; how broad its frame is, how far its bars are apart, and how broad each is.
    pub const GRATED: i32 = 5;
    /// Over the flues it is one in so many, and overhead one plate in so many is a grate.
    pub const FLUES: i32 = 3;
    pub const VENTS: i32 = 6;
    pub const GRATE: (i32, i32, i32) = (3, 4, 2);
    /// How damp it has to be for moss, of a hundred. How far in from the edge of a plate its rivets are, and how far apart.
    pub const COURSE_MOSS: i32 = 52;
    pub const RIVET: (i32, i32) = (2, 6);
    /// How much longer than broad a flag is as a rule, the shortest there is, how far a joint keeps from those of the next row, and how often that is tried.
    pub const LONGER: i32 = 7;
    pub const LEAST: i32 = 11;
    pub const LAP: i32 = 4;
    pub const TRIES: i32 = 9;
    /// How far flags lie up or down as they were laid: of a thousand, so many up to here.
    pub const OUT: &[(i32, i32)] = &[(400, 0), (560, -1), (700, 1), (790, -3), (870, 3), (930, -5), (970, 5), (1000, -7)];
    /// How near to a way from doorway to doorway the middle of a flag has to be, to be worn by it; and of a hundred ways, how many have to lead
    /// over it to take off each quarter.
    /// Nothing is lower than `LOW`, nor higher than `HIGH`.
    pub const TRACK: i32 = 14;
    pub const WORN: &[usize] = &[1, 34];
    pub const LOW: i32 = 8;
    pub const HIGH: i32 = 6;
    /// The same in a passage, by how far it is from there to the walls on both sides.
    pub const MIDDLE: &[i32] = &[14, 22];
    /// How many tiles one looks each way to see where a passage goes.
    pub const LOOKS: i32 = 7;
    /// How long the stones of a step are, and how far a joint strays.
    pub const TREAD: i32 = 34;
    pub const TREAD_STRAY: i32 = 8;
    /// How thick stones are, from and to; how much of a corner may be off; and how deep a joint is.
    pub const THICK: (i32, i32) = (3, 6);
    pub const CORNER: i32 = 3;
    pub const JOINT: i32 = 10;
    /// How far the joints of a roof stand open, in grains, that is just about to come down, and how deep one looks into them, in quarters.
    pub const PARTS: u8 = 4;
    pub const PARTED: i32 = 24;
    /// A thin flag cracks if it is longer than so many tenths of its breadth, or lies where feet go; and there it crumbles where the rock is so
    /// soft. How deep the ground lies that comes up where it was, and in a crack.
    pub const SLENDER: i32 = 18;
    pub const CRUMBLES: i32 = -2;
    pub const EARTH: (i32, i32) = (-9, -8);
    /// And how much darker than dry earth it is, in quarters of a step.
    pub const DAMP: i32 = 5;
    /// How much lighter feet rub a stone, in quarters of a step, for each quarter they take off.
    pub const RUBBED: i32 = 1;
    /// How far a slab hangs at the most; how broad a joist and a beam are, and how far each reaches down.
    pub const SAGS: i32 = 2;
    pub const JOIST: (i32, i32) = (6, 3);
    pub const BEAM: (i32, i32) = (8, 5);
    /// The quarry: how deep it goes, in grains; how thick its beds are, the thin ones and the thick; how far one is lighter or darker than
    /// the next, in quarters of a step; and how far off its bed a stone was split, in grains down for sixteen along.
    pub const QUARRY: i32 = 4096;
    pub const THIN: (i32, i32) = (5, 17);
    pub const BEDS: i32 = 4;
    pub const DIPS: i32 = 4;
    /// The chisel: how far one row of strokes is from the next, how long a stroke is, and of a hundred how many never bit.
    pub const STROKES: i32 = 4;
    pub const STROKE: i32 = 5;
    pub const LIFTED: i32 = 35;
    /// Under the sky: how deep the earth lies in a joint, of a hundred places how many have moss on it, how many are chipped along an edge and
    /// how many pitted, and how much lighter the weather makes a stone, in quarters of a step.
    pub const FILLED: i32 = -5;
    pub const MOSSY: i32 = 55;
    pub const CHIPPED: i32 = 14;
    pub const PITTED: i32 = 3;
    pub const BLEACHED: i32 = 2;
    /// Of a hundred places how many are pitted, for every quarter the rock is darker.
    pub const PITS: i32 = 5;
    /// The same of a rib, and of one that goes from pillar to pillar; how broad a boss is, and how much further down than the ribs it holds.
    pub const RIB: (i32, i32) = (8, 3);
    pub const GREAT: (i32, i32) = (10, 5);
    pub const BOSS: i32 = 14;
    pub const BOSS_DOWN: i32 = 1;
    /// How long the wedges of a rib are, and how far a joint strays.
    pub const WEDGE: i32 = 16;
    pub const WEDGE_STRAY: i32 = 3;
    /// How much is off a rib by its edges, from the outside in; and off a boss, out to so many halves of a grain from its middle, and at its rim.
    pub const MOULD: &[i32] = &[6, 3, 1];
    pub const TURNED: &[(i32, i32)] = &[(5, 0), (8, 5), (11, 1)];
    pub const TURNED_RIM: i32 = 4;
    /// From what depth on masons were finer, and how many tiles a flat vault reaches from wall to wall.
    pub const DEEP: u32 = 3;
    pub const REACHES: i32 = 14;
    /// How far feet keep from what they go round.
    pub const ROUND: i32 = 8;
}
/// The few who live above: see `crate::folk`.
pub mod folk {
    /// Tiles in a second, going about their day and running; for how long they run, and how far off is enough.
    pub const PACE: f32 = 1.5;
    pub const RUNS: f32 = 3.;
    pub const RUNS_FOR: f32 = 6.;
    pub const RUNS_TO: f32 = 12.;
    /// So near is there; so near they notice being looked at; and how long they wait for somebody in their way.
    pub const THERE: f32 = 0.25;
    pub const LOOKS: f32 = 3.;
    pub const WAITS: f32 = 3.;
    /// The hours between which lanterns by the road burn, and how long it takes to see to one.
    pub const LANTERNS_FROM: f32 = 17.5;
    pub const LANTERNS_TO: f32 = 5.5;
    pub const LIGHTS_IN: f32 = 1.5;
    /// How often whoever is at home looks to their fire, in seconds.
    pub const SEES_TO: f32 = 4.;
    /// How far off they can be spoken to: from where a whole head is in sight, with room under it.
    pub const TALKS: f32 = 2.4;
    /// Seconds to draw the outfit together.
    pub const FITS_FOR: f32 = 1.65;
    /// What it takes to put one down.
    pub const HP: i32 = 5;
    /// Seconds before the Ether Plane returns somebody to the courtyard, and how long they turn you away afterward.
    pub const RETURNS_IN: f32 = 45.;
    pub const ANGRY_FOR: f32 = 90.;
    /// Dives before a blow is forgotten, and from how far it is seen.
    pub const SORE_MOST: u8 = 3;
    pub const SEES_IT: f32 = 14.;
    /// How far through its swing the hammer meets the anvil.
    pub const STRIKES: f32 = 0.7;
    /// Grains: of iron for a whole edge, of what burns for a measure of oil, and for a lantern's glass.
    pub const EDGE_IRON: f32 = 120.;
    pub const OIL_WOOD: u16 = 80;
    pub const GLASS_TAKES: u16 = 40;
}
/// Poison and balm in the blood: see `poison`.
pub mod poison {
    /// Everything here is counted in full cells of it. The most that goes into one body, and how much of it can be seen on them.
    pub const MOST: f32 = 1.;
    pub const SHOWS: f32 = 0.12;
    /// A creature is looked at once in so many steps. Standing in it takes so much in a second, and so many times as much more
    /// when it is all wound; so many drops still to bleed count as that.
    pub const EVERY: u32 = 12;
    pub const TAKES: f32 = 1.2;
    pub const GAPES_MORE: f32 = 2.;
    pub const GAPES: f32 = 40.;
    /// Harm in a second with the most there can be, and how much is over in a second: half of the most is just enough for a rat.
    pub const HARMS: f32 = 0.25;
    pub const WEARS: f32 = 0.03;
    /// How much slower the worst of it makes them; how often they stop to retch, and for how long.
    pub const SLOWS: f32 = 0.45;
    pub const RETCH_EVERY: f32 = 3.5;
    pub const RETCHES: f32 = 0.8;
    /// What goes down with a mouthful that lay in it, and what one has in it whose blood it is.
    pub const SUPS: f32 = 0.3;
    pub const CARRIES: f32 = 0.35;
    /// Of a dozen drops so many are poison, out of whoever is as ill as can be; the less there is in them the fewer.
    pub const OF_A_DOZEN: f32 = 3.;
    /// How near a jar is too near when it bursts, and what that puts on a creature and on you. A blade reaches further, just.
    pub const SPLASHES: f32 = 0.95;
    pub const SPLASH: f32 = 0.6;
    pub const SPLASH_ME: f32 = 0.2;
    /// Deeper than this it is seen for what it is, and gone round.
    pub const SEEN: f32 = 0.2;
    /// What a blade takes up of it, and gives away by thirds. More than of anything else, as the half of it is bled out again.
    pub const COAT: f32 = 0.9;
    /// The player: taken in a second from what they stand in, from when it is said, what is left after it has cost a life, and
    /// how much clean water takes off in a second.
    pub const STEEPS: f32 = 0.2;
    pub const WARNS: f32 = 0.15;
    pub const AFTER: f32 = 0.4;
    pub const WASHES: f32 = 0.25;
    /// Balm: how much of it goes into anybody in a second; what a life takes, which is what is in a jar less what dries
    /// meanwhile; what a whole body takes to grow again, and a point of health.
    pub const DRINKS: f32 = 2.5;
    pub const HEART: f32 = 9.;
    pub const BODY: f32 = 6.;
    pub const HEALS: f32 = 1.5;
    /// From how far off it is seen, and how fast they go to it.
    pub const BALM_SEEN: f32 = 7.;
    pub const SEEKS: f32 = 2.2;
}
/// What hangs in the air: see `smoke`.
pub mod gas {
    /// The most tiles that may have any of it. Past that the thinnest go.
    pub const TILES_MAX: usize = 600;
    /// The largest share of what a tile holds that goes to one neighbour in one move, and what is too little to count.
    pub const SHARE_MOST: f32 = 0.24;
    pub const LEAST: f32 = 0.004;
    /// What does not rise runs down: a step of so much in the ground counts as this much more of it.
    pub const RUNS_DOWN: f32 = 2.4;
    /// A room with a door open or a wall down loses it so many times faster over again for each, up to so many of them.
    pub const AIRS_OUT: f32 = 1.5;
    pub const AIRED_MOST: f32 = 2.;
    /// What a burning tile of something that hangs in the air gives of that in a second, and what is over a pour may go on
    /// into so many tiles.
    pub const FUMES: f32 = 0.7;
    /// Grains of what breaks small in a tileful of its dust, both ways: up into the air, and down on the floor.
    pub const DUST_GRAINS: f32 = 64.;
    /// The same of a lantern that is up, with something in it that hangs in the air.
    pub const LAMP_FUMES: f32 = 0.04;
    pub const POURS_OVER: usize = 90;
    /// Over how many tiles somebody who cannot breathe looks for air they can.
    pub const OUT_OVER: usize = 160;
    /// Tilefuls of steam that a cell's worth of water makes.
    pub const STEAM: f32 = 1.5;
    /// What a cap lets out, in tilefuls, how much of that to a tile, and how much there has to be for the puff to be felt.
    pub const CAP_HOLDS: f32 = 3.2;
    pub const CAP_EACH: f32 = 0.6;
    pub const PUFF: f32 = 0.3;

    /// How far up and down a little of it reaches from where it hangs, in heights of a room, how much further a tileful does, and
    /// over how much it thins out there.
    pub const DEEP: (f32, f32) = (0.22, 0.75);
    pub const EDGE: f32 = 0.25;
    /// How high a room is for this, in tiles; how high eyes, flames and a hung torch are, in rooms.
    pub const ROOM: f32 = 2.6;
    pub const EYES: f32 = 0.6;
    pub const FLAME: f32 = 0.38;
    pub const TORCH: f32 = 0.6;

    /// Lungs are asked so often, in steps. Air this bad does something to them; seconds of the worst until the first cough; and
    /// seconds between one and the next, however bad it is.
    pub const BREATH: u32 = 10;
    pub const BAD: f32 = 0.15;
    pub const GASPS: f32 = 0.3;
    pub const COUGH_APART: f32 = 2.8;
    /// How long a cough takes the stroke from whoever has begun one, how long it slows, how much, and how far it is heard.
    pub const COUGH_REELS: f32 = 0.4;
    pub const COUGH_SLOWS: f32 = 1.;
    pub const SLOWED: f32 = 0.6;
    pub const COUGH_HEARD: f32 = 5.;
    /// How much air goes through a pair of lungs in a second, in tilefuls.
    pub const BREATHES: f32 = 0.12;
    /// Cells' worth of poison in a tileful of its fumes, both ways: off the floor into the air, and out of the air into a body.
    pub const HOLDS: f32 = 1.;
    /// Steam that scalds, counted as the bank does, and seconds in the thickest of it until it has.
    pub const SCALDS_FROM: f32 = 0.3;
    pub const SCALDS_IN: f32 = 1.2;
    /// Under plates it takes longer to come in.
    pub const PLATES_KEEP: f32 = 0.55;

    /// Whoever looks for the player loses them where the air on the way takes this share of the light; nearer than that they never do.
    pub const VEIL: f32 = 0.67;
    pub const VEIL_NEAR: f32 = 3.;

    /// What takes fire takes it from so much on; and it is damped by as much steam as there is.
    pub const LIGHTS: f32 = 0.12;
    /// Tiles that go off at once, and then so many rounds a second; how many burn, and the rest only goes.
    pub const FLASH_FIRST: u32 = 2;
    pub const FLASH_RUNS: f32 = 7.;
    pub const FLASH_MOST: usize = 90;
    /// What it does to whoever stands in it, and how far it throws them.
    pub const FLASH_HURTS: i32 = 2;
    pub const FLASH_THROWS: f32 = 0.45;
    /// How far before the muzzle a shot still burns, in tiles.
    pub const MUZZLE: f32 = 3.5;
    /// A cracked lantern in air that burns: how near that is said, and how long after it, at the least, it can go off.
    pub const WARNS: f32 = 1.6;
    pub const WARNED: f32 = 2.;
    /// What tells of air that burns. What lies low sends up a bubble so often, in seconds, from where it is this thick, to whoever
    /// is as near as that; and a lantern's flame changes for a breath of it that is so far off, in tiles, and fully for so much.
    pub const BUBBLES: f32 = 0.55;
    pub const BUBBLES_FROM: f32 = 0.2;
    pub const BUBBLES_FAR: f32 = 15.;
    pub const TELLS_FAR: f32 = 5.;
    pub const TELLS_ALL: f32 = 0.3;
    pub const TELLS_SAID: f32 = 0.05;
    pub const READS: f32 = 3.;
    /// The room full of bad air: how much of it, in tilefuls, how much to a tile, and how far from it the flame is.
    pub const SUMP: f32 = 13.;
    pub const SUMP_EACH: f32 = 0.85;
    pub const SUMP_FLAME: (f32, f32) = (4.6, 7.5);
    /// How long, and in what steps, it is followed in the head before the flame is stood there, in seconds; and so many times as
    /// much as comes there still has to be too little.
    pub const TRIED_FOR: f32 = 60.;
    pub const TRIED_STEP: f32 = 0.4;
    pub const SUMP_SAFE: f32 = 1.15;
    /// How far from the bed it is followed once the floor is done, in tiles.
    pub const GATHERS: f32 = 16.;
    /// Floor there has to be for it to thin out over before it is at the flame, in tiles.
    pub const SUMP_ROOM: usize = 64;
}
/// Iron that knows its shape: see `wilful`.
pub mod wilful {
}
/// Stone that draws: see `lode`.
pub mod lode {
}
/// What eats: see `void`.
pub mod void {
}
pub mod hoard {
    /// By depth - 1: coffers on a floor at most; and how often one that would fit is there.
    pub const MOST: [usize; 3] = [1, 2, 2];
    pub const CHANCE: f32 = 0.7;
    /// Gems in all of them on one floor, at most. The way down never counts on them.
    pub const GEMS: usize = 1;
    /// Places in a room that are tried; and grains to a tile that somebody lost on the way.
    pub const TRIES: usize = 6;
    pub const TRAIL: usize = 3;
    /// What must be left of a lock for it to hold.
    pub const LOCK_HOLDS: f32 = 0.45;
    /// Bile beside one: enough to be at work, how much of it goes each time, the places it eats, and how often.
    pub const EATS_AT: f32 = 0.3;
    pub const EATS_USES: f32 = 0.03;
    pub const EATS: usize = 6;
    pub const EATS_EVERY: u32 = 12;
}

pub mod wonders {
    /// How wide a room must be to have something in it that is told of, and how high its roof goes.
    pub const LEAST: i32 = 8;
    pub const HIGH: f32 = 5.5;
    /// How far from the middle of a room a bell may hang, and seconds in which another blow is the same stroke.
    pub const OFF_MID: f32 = 2.;
    pub const STILL_RINGS: f32 = 1.5;
    /// Alarm for ringing it again.
    pub const AGAIN: f32 = 1.;
    /// Pairs of ribs behind a skull at most, and ribs at least. Bone that old is nearly stone: as `wet::PROP_BITE`.
    pub const PAIRS: i32 = 5;
    pub const RIBS: usize = 4;
    /// Seconds in the dark until somebody sees what they are looking at.
    pub const LOOKS_UP: f32 = 3.;
    /// How loud something must be to make a bell hum anywhere on its floor (as in `noise`), and seconds until it does so again.
    pub const HUMS_AT: f32 = 14.;
    pub const HUMS_EVERY: f32 = 20.;
    /// So many places next door are tried for the rib that has gone through the wall.
    pub const STRAYS: usize = 6;
}

pub mod clouds {
    /// How much faster it blows up there than over the ground.
    pub const HIGHER: f32 = 1.3;
    /// How strongly the air has to rise for a cloud where none is wanted, and where the whole sky is to be one.
    pub const BARE: f32 = 0.75;
    pub const FULL: f32 = 0.1;
    /// How much of that is in small swells, that make its edges ragged; the least there is of it where any cloud hangs; and how
    /// steeply one stands up from its edge.
    pub const RAGGED: f32 = 0.18;
    pub const THINNEST: f32 = -0.12;
    pub const STANDS: f32 = 3.;
    /// How much the lobes stand out, and the curls on them; and how much harder a grain is held at the top than at the foot.
    pub const LOBES: f32 = 0.6;
    pub const CURLS: f32 = 0.05;
    pub const HEAVES: f32 = 1.35;
    /// Seconds in which where the air rises goes over into somewhere else.
    pub const STIRS: f64 = 900.;
    /// The same, over water and for every tile of a hill's height.
    pub const OVER_WATER: f32 = 0.05;
    pub const OVER_HILLS: f32 = 0.012;
    pub const OVER_HILLS_MOST: f32 = 0.1;
    /// Unseen water in the air, in grains to a column, on a day without a cloud and under a shut sky; steps in which the wind makes up what is missing.
    pub const AIR_FAIR: f32 = 1.5;
    pub const AIR_FULL: f32 = 9.;
    pub const BLOWS_IN: i64 = 600;
    /// Grains a column has to have before it can grow heavy. Parts of water it lets go at, and keeps.
    pub const HEAVY: u32 = 3;
    pub const BRIMS: u8 = 160;
    pub const SPENT: u8 = 30;
    /// Parts it takes in at a look, in the hardest weather; that fall from it when it is full, and fewer the less it holds: so a cloud in
    /// heavy weather rains as hard as was asked, and one in light weather in showers; and that it gives back to the air when it is to be fine.
    pub const DRINKS: i64 = 14;
    pub const FALLS: i64 = 14;
    pub const DRIES: i64 = 10;
    /// Grains a column has to have to be charged; what it gains at a look while it pours, and loses when it does not; what a stroke
    /// takes, and how many columns round it are empty after one.
    pub const TOWERS: u32 = 8;
    pub const CHARGES: u8 = 20;
    pub const LEAKS: u8 = 6;
    pub const SPARKS: u8 = 120;
    pub const SPENDS: i32 = 6;
    /// Parts of water in the sky that one cell of water on the ground makes.
    pub const PARTS_A_CELL: f32 = 0.5;
    /// Steps between two sums of what falls on the land, and how fast a shower begins round somebody, a second.
    pub const SUMS: u32 = 30;
    pub const EASES: f32 = 1.2;
    /// What a tile that burns adds to the warmth of the air over it at each of those sums; how warm a column has to be for its cloud to
    /// go, half of it at a look; and what it loses at a look,
    /// which is more than one tile gives it in that time: a camp fire never parts a cloud, in still air either.
    pub const WARMS: f32 = 6.;
    pub const PARTS: u8 = 160;
    pub const COOLS: u8 = 55;
    /// Less than this is none.
    pub const DROP: f32 = 0.004;
    /// Columns looked at in a step. All of them take four seconds.
    pub const LOOKS: usize = 64;
}

/// Cracks that drink. See `crate::secrets::mouth`.
pub mod mouth {
    /// How likely a floor has one.
    pub const CHANCE: f32 = 0.6;
    /// Tiles from its lip within which what lies there is tried; and grains it swallows in one beat.
    pub const REACH: f32 = 0.55;
    pub const GULP: usize = 12;
    /// What it likes by the bank's rows: `tinder`, `edge`, and how many seconds its ring lasts.
    pub const BURNS: f32 = 0.5;
    pub const HARD: f32 = 4.;
    pub const RINGS: f32 = 0.3;
    /// All the ether it has to give, as in `secrets::WORTH`; how much it gives at once, and for how many grains.
    pub const PURSE: f32 = 5.;
    pub const PAYS: f32 = 0.5;
    pub const PER: u32 = 10;
    /// Tiles from which it is heard, and seconds from one hum to the next.
    pub const HEARD: f32 = 5.;
    pub const HUMS_EVERY: f32 = 5.;
    /// Grains of what it would not have, before it.
    pub const LITTER: usize = 70;
    pub const DULL: [u8; 3] = [150, 142, 128];
}

/// Precipitation in sight. The sky and the clouds govern what accumulates everywhere.
pub mod drops {
    /// Drops, or flakes, that are on their way to a tile at once where it comes down as hard as it can; how fast they fall, in tiles a second; how
    /// long one lies before the next sets out; how much of the wind they go with; and how far they sway.
    pub struct Kind { pub many: u32, pub speed: f32, pub lies: f32, pub blown: f32, pub sways: f32 }
    pub const RAIN: Kind = Kind { many: 4, speed: 9., lies: 0.15, blown: 0.5, sways: 0. };
    pub const FLAKES: Kind = Kind { many: 10, speed: 1.1, lies: 0.3, blown: 0.4, sways: 0.16 };
    /// How high over the ground they come into sight, and how far round: less far in a browser, for each has to be asked after in every picture.
    pub const HIGH: f32 = 6.;
    pub const REACH: i32 = if cfg!(target_arch = "wasm32") { 6 } else { 8 };
    // A square bounds the circle even at full cloud cover. At most 2,890
    // candidate trajectories per view (1,690 in a browser), independent of map size.
    pub const TILES: usize = ((2 * REACH + 1) * (2 * REACH + 1)) as usize;
    const _: () = assert!(RAIN.many <= FLAKES.many && TILES * FLAKES.many as usize <= if cfg!(target_arch = "wasm32") { 1690 } else { 2890 });
}

/// How often a night is one of these. The rest are quiet; so is any after one that was not. See `nights.rs`.
pub mod nights {
    /// The bell is mounted within this many tiles of the village lodge door.
    pub const BELL_OFF: i32 = 4;
    /// The height of the wall behind the bell and its offset from the tile's middle, in tiles.
    pub const BELL_FACE: f32 = 2.2;
    pub const BELL_REST: f32 = 0.48;
    /// Space between the bell and any fixture already in the village, in tiles.
    pub const BELL_CLEAR: f32 = 0.9;
    /// Leave space between the bell and cellar even on the smallest map, in tiles along either axis.
    pub const BELL_STAIR_CLEAR: f32 = 8.;
    /// The evening hour at which the village gathers. Earlier than any new falling star.
    pub const EVENING: f32 = 19.5;
    /// Where to meet Bram outside the bell, with space for the delver to stand there too.
    pub const BELL_APPROACH: f32 = 1.05;
    pub const BELL_MEETING: f32 = 1.;
    /// How far away to hear Bram, and the light of his carried lantern.
    pub const HEAR_BRAM: f32 = 7.;
    pub const BRAM_LAMP_HEIGHT: f32 = 0.85;
    pub const BRAM_LAMP_REACH: f32 = 4.;
    pub const FALLING: f32 = 0.16;
    pub const RED: f32 = 0.11;
    pub const LIGHTS: f32 = 0.16;
}
/// What stands over the land by night. See `crate::heavens`.
pub mod heavens {
    /// Whether the moon goes through its phases, and the nights with it. Without, it is always full and up all night.
    pub const WANES: bool = true;
    /// How much more the stars light where there is no moon: nobody is blind out of doors.
    pub const STARLIGHT: f32 = 0.8;
    /// Days from one full moon to the next, and how far on it is on the first morning: so the first night has a full one.
    pub const MONTH: f64 = 8.;
    pub const FIRST_AGE: f64 = 0.43;
    /// How many of the places on the sphere have a star, and how many more where they stand thick.
    pub const SOWN: (f32, f32) = (0.16, 0.42);
    /// The coolest and the hottest, in degrees.
    pub const HEAT: (f32, f32) = (2600., 11_600.);
    /// What has come down on the moon, from the largest to the least.
    pub const HITS: u32 = 90;
    /// Out of so many stars the brightest falls; and no more of them than this are gone for good.
    pub const FEELS: u32 = 24;
    pub const GONE: usize = 4096;
    /// How much of the charge high up is felt on the ground: 0, and the aurora is only to be looked at.
    pub const AURORA: f32 = 1.;
    /// How much further a charge leaps to iron that is worn, right under the most of it.
    pub const FURTHER: f32 = 0.6;
    /// Beats from one look at it to the next.
    pub const STEP: u32 = 6;
    /// In how many places it comes in, how wide each is and how much it brings; what is left of it from one look to the next.
    pub const COMES_IN: u32 = 4;
    pub const WIDE_IN: f32 = 46.;
    pub const FEEDS: f32 = 22.;
    pub const LASTS: f32 = 0.965;
    /// What a stroke of lightning leaves of itself up there, and how far to each side.
    pub const STRUCK: f32 = 90.;
    pub const STORMS: i32 = 14;
    /// Iron within this of the player is looked at, so many things at a time; what share of a thing has to be iron: the hoops of a barrel are enough.
    pub const NEAR: f32 = 26.;
    pub const LOOKS: u32 = 24;
    pub const IRON: f32 = 0.12;
    /// How much charge there has to be for iron to take it on; seconds until it can hold no more, under the most of it, and until it has lost it again.
    pub const TAKES: f32 = 0.16;
    pub const HOLDS: f32 = 9.;
    pub const LEAKS: f32 = 12.;
    /// When one has let go, no other does for so many seconds. From how far off that is heard, and how many sparks one sees.
    pub const RESTS: f32 = 40.;
    pub const HEARD: f32 = 6.;
    pub const SPARKS_OFF: u32 = 26;
    pub const SPARK: [u8; 3] = [150, 240, 255];
}
/// The open sky and its weather. See `crate::sky`.
pub mod sky {
    /// Seconds in a day, the hour the first one begins at, and for how long it stays fair.
    pub const DAY: f64 = 1200.;
    pub const FIRST_HOUR: f32 = 10.;
    pub const FAIR: f32 = 700.;
    /// How the hours are spread over those seconds, from the first: day and evening go slowly, and a night is soon over.
    pub const HOURS: [(f32, f32); 7] = [(0., FIRST_HOUR), (0.33, 16.5), (0.47, 18.), (0.6, 20.5), (0.8, 28.9), (0.9, 32.), (1., 24. + FIRST_HOUR)];
    /// What share of a day a dive costs, besides the time it takes; the hour, just after sunrise, one comes up at who would come up at night twice running.
    pub const DIVE: f64 = 0.12;
    pub const EARLY: f32 = 6.1;
    /// Seconds from one weather to the next.
    pub const FRONT: f64 = 420.;
    /// Degrees: between noon and midnight each way, and between a warm week and a cold one. What the year does is `season::warmth`.
    pub const SWING: f32 = 5.;
    pub const SPELLS: f32 = 9.;
    /// How much sooner a front brings rain in the middle of spring and of autumn.
    pub const WETTER: f32 = 0.05;
    /// What there is to see by at night with no moon, and with one.
    pub const NIGHT: f32 = 0.05;
    pub const MOONLIT: f32 = 0.12;
    /// How close gusts follow each other, in radians a tile.
    pub const GUSTS: f32 = 0.35;
    /// How uneven ground is that was drawn flat; the most cells rain stands in, and how many it fills in a step.
    pub const ROUGH: f32 = 0.16;
    pub const PUDDLES: usize = 900;
    pub const FILLS: usize = 6;
    /// Seconds of the hardest rain until the ground is full, and until it is dry again; the same for snow; what a warm degree melts in a second.
    pub const SOAKS: f32 = 70.;
    pub const DRIES: f32 = 260.;
    pub const COVERS: f32 = 90.;
    pub const MELTS: f32 = 0.0012;
    /// Seconds of fuel that the hardest rain takes from a fire each second, and how often it looks at who burns.
    pub const RAIN_TAKES: f32 = 1.6;
    pub const RAIN_LOOKS: u32 = 15;
    /// How much less far a noise carries.
    pub const RAIN_HUSH: f32 = 0.4;
    pub const SNOW_HUSH: f32 = 0.35;
    /// How much more readily fire goes a tile, for each tile a second the wind blows that way.
    pub const FANS: f32 = 0.3;
    pub const FREEZES: f32 = -1.5;
    /// Rain as hard as this has lightning in it; seconds between two looks at that; how far from the player it stays; how long what it hits burns.
    pub const STORM: f32 = 0.7;
    pub const BOLTS: f64 = 9.;
    pub const SPARED: f32 = 7.;
    pub const BOLT_BURNS: f32 = 6.;
    /// How many tiles higher a thing counts that is all iron.
    pub const IRON_DRAWS: f32 = 3.;
}

/// What is rooted in the open. See `crate::green`.
pub mod green {
    /// Trees and bushes on one floor at most.
    pub const TREES: usize = 170;
    pub const BUSHES: usize = 100;
    /// Seconds until grass is as high as it was, until a path is gone, and until burnt ground is green.
    pub const GROWS: f32 = 420.;
    pub const WORN_LASTS: f32 = 240.;
    pub const BURNT_LASTS: f32 = 500.;
    pub const GROWN_AT_ONCE: usize = 8;
    /// How much one foot treads down.
    pub const TREADS: f32 = 0.05;
    /// Seconds of keeping still until one is part of it, and from how far off one is seen in none of it.
    pub const STILL: f32 = 0.8;
    pub const SEEN: f32 = 18.;
    /// How much of a step the highest swallows; what a blade leaves, and how far it mows.
    pub const HUSH: f32 = 0.45;
    pub const STUBBLE: f32 = 0.12;
    /// How far round its middle a foot presses blades down, and how many that were cut have grown again each time a tile has its turn.
    pub const FOOT: f32 = 0.17;
    pub const REGROWN: u32 = 3;
    /// How far a flame goes from one blade to the next, four times a second.
    pub const LEAPS: f32 = 0.3;
    pub const MOWS: f32 = 2.;
    /// Seconds: the highest and driest grass, and a tree.
    pub const GRASS_BURNS: f32 = 3.2;
    pub const TREE_BURNS: f32 = 16.;
    /// How often a burning crown throws a spark, in steps, and how often that takes.
    pub const SPARKS_EVERY: u32 = 40;
    pub const SPARKS: f32 = 0.35;
    /// How green ground that is warm from below keeps what grows on it, whatever the year does.
    pub const KEPT_GREEN: f32 = 0.85;
    /// How readily grass hands on fire, against oil: the shortest, and what the highest has over that.
    pub const CATCHES: (f32, f32) = (0.08, 0.2);
    /// How damp a tile is for each unit it lies below what is round it.
    pub const HOLLOWS: f32 = 1.4;
}
/// The country past the edge of the land: `crate::afar`. In tiles.
pub mod afar {
    /// How far out each ring goes, and how large a cube of it is.
    pub const RINGS: [(i32, i32); 3] = [(8, 1), (40, 2), (216, 4)];
    /// How high it is where the land ends, how much higher the mountains are at the most, and how far in they are that high.
    pub const FOOT: f32 = 12.;
    pub const PEAKS: f32 = 125.;
    pub const FULL: f32 = 180.;
    /// The same of islands, before what is under water is taken off.
    pub const ISLES: f32 = 90.;
    /// From about how high up snow lies, and up to where grass grows.
    pub const SNOWS: f32 = 60.;
    pub const TREES: f32 = 34.;
    /// Nobody in the land stands so high that they look down on more than this.
    pub const ROOFS: f32 = 26.;
    /// How far one looks about for what can be seen, from place to place, and how high eyes are, with what a leap adds.
    pub const LOOKS: usize = 14;
    pub const EYES: f32 = 2.5;
}
/// What open ground is, lump by lump: `crate::sod`. Lengths are in lumps, sixteen to a tile, where nothing else is said.
pub mod sod {
    /// How often a try leaves a stone on a tile, and the most half a stone is long, by `Soil`; and how many tries there are.
    pub const STONES: [(f32, f32); 8] = [(0., 0.), (0.05, 2.6), (0.07, 3.4), (0.1, 2.4), (0.3, 4.2), (0.03, 2.4), (0.5, 2.2), (0.08, 1.8)];
    pub const TRIES: i32 = 7;
    /// Half of the smallest that is seen as a stone at all; and how high one stands at the most, in quarters of a grain.
    pub const LEAST: f32 = 0.8;
    pub const HIGHEST: f32 = 9.;
    /// How far one sort of ground runs into the next, in tiles: in long tongues, and in crumbs.
    pub const STRAYS: (f32, f32) = (1.3, 0.5);
    /// How damp ground is where nothing grows that would tell, and how much damper deep soil keeps it.
    pub const DAMP: f32 = 0.3;
    pub const RICH: f32 = 0.35;
    /// So many tiles from water one asks how high that stands, and so high over it, in tiles, ground is wet.
    pub const WET_FROM: i32 = 2;
    pub const CLIMBS: f32 = 0.3;
    /// From one ripple of sand to the next, and from one row of turned earth to the next.
    pub const RIPPLE: f32 = 5.5;
    pub const ROW: f32 = 8.;
    /// About how far one tussock is from the next; how much of the ground they cover, by `Sort`; and how much of that goes where all is worn.
    pub const TUSSOCK: i32 = 6;
    pub const COVERS: [f32; 5] = [0.28, 0.95, 0.9, 0.62, 0.5];
    pub const WEARS: f32 = 0.95;
    /// The same in the cracks of rock; how much more of a wood's ground lies under old leaves; and how worn the ground at least is where the blades are out.
    pub const IN_CRACKS: f32 = 0.55;
    pub const LITTERS: f32 = 0.55;
    pub const BARE: f32 = 0.7;
    /// How many feet one blow of a pick is worth to what grows there.
    pub const UPROOTS: f32 = 6.;
}
/// The rock of caves. See `crate::rock`.
pub mod rock {
    use crate::rock::Breaks;
    /// About how far down the ground of each floor lies under the yard, in tiles, until it is known where each really hangs.
    pub const DOWN: [i32; 4] = [11, 22, 34, 46];
    /// From how wet the ground is on rock sweats (`nature::Bent::Wet`), and how damp it looks at the most from what is in its own bed.
    pub const SWEATS: f32 = 0.25;
    pub const SEEPS: f32 = 0.35;
    /// How far, in lumps, one bed runs into the next.
    /// How far sheets bend, in tiles, how far cracks do, in lumps, and how far those lean, in lumps to a lump of height.
    pub const BENT: f32 = 1.1;
    pub const WOBBLES: f32 = 15.;
    pub const LEANS: f32 = 0.33;
    /// How much more of the cracks gapes by a fault, where hardly any of it is sound.
    pub const SHATTERED: f32 = 0.5;
    const fn b(sheets: f32, told: f32, joint: f32, gapes: f32, faces: f32, specks: f32) -> Breaks { Breaks { sheets, told, joint, gapes, faces, specks } }
    /// By `Bed`: turf, earth, sand, gravel, clay; chalk, flint, limestone, sandstone, slate, coal, granite.
    pub const BREAKS: [Breaks; 12] = [b(1., 0.6, 60., 0., 0.4, 0.5), b(1., 0.6, 60., 0., 0.4, 0.5), b(3., 1.6, 90., 0., 0.2, 0.6), b(1., 0.8, 60., 0., 0.4, 1.), b(2., 1., 50., 0.12, 0.6, 0.15),
        b(1.1, 2.2, 34., 0.33, 4., 0.2), b(1., 0.5, 7., 0.1, 2.6, 0.1), b(1.6, 1.8, 30., 0.36, 2., 0.15), b(4.5, 2.6, 44., 0.3, 1.5, 0.3), b(9., 2.4, 26., 0.32, 2.4, 0.08), b(3., 1., 9., 0.3, 2.6, 0.2), b(0.5, 0.6, 46., 0.34, 2.4, 0.75)];
}
/// Where water comes out of the walls below. See `crate::delve::brook`.
pub mod brook {
    /// On how many floors, of those with a room for it, and how many ways through a room are tried.
    pub const OFTEN: f32 = 0.6;
    pub const TRIES: usize = 24;
    /// How high over its bed it comes out, how deep the bed is dug, and how long it may be.
    pub const HIGH: f32 = 2.2;
    pub const DEEP: f32 = 0.2;
    pub const SHORT: usize = 2;
    pub const LONG: usize = 16;
}
/// Fireflies: `crate::flies`.
pub mod flies {
    /// Swarms on one floor at most, and how far from each other.
    pub const SWARMS: usize = 26;
    pub const APART: f32 = 5.;
    /// Round an elder tree: how far they go from it, how high, and how many.
    pub const ELDER_R: f32 = 7.5;
    pub const ELDER_HIGH: f32 = 4.2;
    pub const ELDER_MANY: u16 = 320;
    /// Seconds until all of a swarm is out, or gone in; and until a fright has passed, and how quickly one comes.
    pub const COMES: f32 = 45.;
    pub const GOES: f32 = 6.;
    pub const CALMS: f32 = 14.;
    pub const STARTLES: f32 = 2.5;
    /// So many come by day to a tile full of open flowers.
    pub const GUESTS: f32 = 1.6;
    /// Tiles from somebody within which each is there by itself: further than one can be seen.
    pub const NEAR: f32 = 36.;
    /// Seconds from one time a firefly shines to the next if nobody asks it to, by how much they differ in that, and for how long it does.
    pub const EVERY: f32 = 4.6;
    pub const DIFFER: f32 = 0.06;
    pub const SHINES: f32 = 1.5;
    /// It answers one it sees within so many tiles, so many seconds later, once it has rested for this share of its time.
    pub const SEES: f32 = 1.3;
    pub const ANSWERS: (f32, f32) = (0.24, 0.46);
    pub const RESTED: f32 = 0.7;
    /// Tiles a second that one goes about, how quickly it turns, and how far from the middle of its patch.
    pub const GOES_ABOUT: f32 = 0.3;
    pub const TURNS: f32 = 3.;
    pub const PATCH: f32 = 1.1;
    /// Tiles a second that it rises while it shines, that it makes for its own height, and that it drops into the grass; and how high it sits there.
    pub const RISES: f32 = 0.16;
    pub const CLIMBS: f32 = 0.15;
    pub const DROPS: f32 = 0.5;
    pub const GRASS: f32 = 0.06;
    /// How near somebody may come before they make room, and how quickly they do right before them.
    pub const ROOM: f32 = 1.5;
    pub const DODGES: f32 = 3.5;
    /// Tiles from somebody within which those at the flowers are there by themselves, and how near one lets anybody come to where it sits.
    pub const VISITS: i32 = 16;
    pub const SHOOED: f32 = 0.8;
    /// Seconds one stays at a flower; tiles a second that it flies, how quickly it turns, how high over the flowers, and how unsteadily.
    pub const STAYS: (f32, f32) = (1.2, 4.);
    pub const FLIES: f32 = 1.1;
    pub const VEERS: f32 = 8.;
    pub const HOPS: f32 = 0.35;
    pub const REELS: f32 = 2.4;
    /// How often its wings open and shut in a second as it flies, and as it sits.
    pub const BEATS: (f32, f32) = (3., 0.35);
    /// Seconds until one that comes is seen whole, or one that leaves is gone; and how high up it comes from.
    pub const FADES: f32 = 0.7;
    pub const FROM: f32 = 1.5;
    /// Grass lower than this has no flowers.
    pub const MOWN: f32 = 0.15;
}
/// What an elder tree takes: `crate::elder`.
pub mod elder {
    /// How far beside the line of a blow it still meets something.
    pub const WIDE: f32 = 0.16;
    /// And how much further it reaches there: a root is looked down at.
    pub const DOWN: f32 = 0.5;
    /// How far from its way through the wood lightning still drives the water out of a trunk, how far out of leaves and twigs, and how
    /// near to it what is there takes fire at once.
    pub const DRIES: f32 = 1.;
    pub const PARCHES: f32 = 1.7;
    pub const SEARS: f32 = 0.16;
    /// What share of that heat sets a leaf or a twig alight there and then.
    pub const KINDLES: f32 = 0.65;
    /// What of that heat goes each time fire goes on, of 255. While it lasts, that place burns like dry wood.
    pub const COOLS: u8 = 1;
    /// How often fire goes on from grain to grain, in steps; and how high a fire on the ground licks, and how gladly it is taken.
    pub const BURNS_EVERY: u32 = 14;
    pub const LICKS: f32 = 1.3;
    pub const TAKES: f32 = 0.05;
    /// What of that living wood and leaves let through. Wood by itself goes out: each grain lights less than one other.
    pub const WOOD_WET: f32 = 0.04;
    pub const LEAF_WET: f32 = 0.12;
    pub const CATCHES: f32 = 0.7;
    /// A grain that burns ends so often, and so much of the wood that does is gone and not only black.
    pub const ENDS: f32 = 0.08;
    pub const EATEN: f32 = 0.3;
    pub const BOMB_BITES: i32 = 14;
}

/// The year. See `crate::season`.
pub mod season {
    /// Leaf opening in 127ths when the first and last petals come off, and how long each is out.
    pub const LETS_GO: (u8, u8) = (89, 126);
    pub const LASTS: u8 = 57;
    /// The latest opening and the earliest and latest fall, in eighths of the packed leaf age. For individual leaf grains.
    pub const LEAF_OPENS: f32 = 12.;
    pub const LEAF_FALLS: (f32, f32) = (5., 15.);
    /// Days in one of the four, and where in the year the first morning is: 0 is the middle of spring, 1 of summer.
    pub const DAYS: f64 = 6.;
    pub const FIRST: f64 = 0.6;
    /// Degrees a middling day has in the middle of spring, how much more in summer and less in winter; and what ground warm from below adds.
    pub const MIDDLING: f32 = 12.;
    pub const SWINGS: f32 = 11.;
    /// Days grass is behind the warmth, turning and greening.
    pub const FADES: f32 = 1.2;
    pub const BELOW: f32 = 25.;
    /// A bud opens on days warmer than this and no darker than that, and takes so many days over it, at so many degrees more.
    pub const BUDS: f32 = 8.;
    pub const DIM: f32 = -0.35;
    pub const OPENS: f32 = 2.;
    pub const WELL: f32 = 5.;
    /// Days that grow shorter than this make a leaf old, sooner the shorter and the colder they are, as many days at the worst.
    pub const SHORT: f32 = 0.5;
    pub const TURNS: f32 = 3.2;
    /// How old a leaf is when the first let go.
    pub const LETS: f32 = 1.35;
    /// How much one tree is ahead of another, in the same measure.
    pub const APART: f32 = 0.5;
    /// Steps between two tugs of the wind at the trees so near by, how likely one is for each tile a second it goes to have a leaf, which share of them
    /// sits loosely enough, how many places it feels for one, how many go at once, and how many trees at most have lost any so.
    pub const TUGS: u32 = 54;
    pub const TUGGED: f32 = 14.;
    pub const TUG: f32 = 0.14;
    pub const LOOSE: f32 = 0.08;
    pub const TRIES: u32 = 90;
    pub const HANDFUL: usize = 7;
    pub const TORN: usize = 10;
}

/// Leaves on the ground, by the cell. See `crate::litter`.
pub mod litter {
    /// Steps in which every cell has had its turn.
    pub const SHARE: usize = 240;
    /// How they lie: grass, oak, birch, bushes and hawthorn petals.
    pub const HUES: [[u8; 3]; 5] = [[124, 128, 66], [146, 86, 38], [206, 160, 52], [134, 58, 36], [236, 216, 220]];
    pub const PETALS: u8 = 4;
    /// How much faster petals rot than leaves, and how much one adds to a cell.
    pub const TENDER: f32 = 4.;
    pub const PETAL: u32 = 6;
    /// What one loose crumb of them stands for in a cell.
    pub const CLUMP: u32 = 24;
    /// Crumbs in the crown of a tree and in a bush, and how wide the crown is; and from how far off they are seen to fall.
    pub const CROWN: (f32, f32, f32) = (420., 60., 2.6);
    pub const SEEN: f32 = 18.;
    /// The share that rots in a day at ten degrees, half as fast in the dry.
    pub const ROTS: f32 = 0.22;
    /// Wind that lifts them, in tiles a second, and how much more moves all it can.
    pub const LIFTS: f32 = 2.2;
    pub const BLOWN: f32 = 8.;
    /// How far off a foot in them is heard, and how many fly at once.
    pub const RUSTLES: f32 = 5.;
    pub const FLUNG: u32 = 160;
    /// Seconds a tile burns that is thick with them.
    pub const BURNS: f32 = 6.;
}

/// Snow on the ground, by the cell. Its depth, its water and how packed it is go from 0 to 255 each. See `crate::snow`.
pub mod snow {
    /// How deep it is when it lies as deep as `Sky::lying` can say, and how high that is, in tiles.
    pub const FULL: f32 = 160.;
    pub const HIGH: f32 = 0.35;
    /// Steps in which every cell has had its turn.
    pub const SHARE: usize = 240;
    /// Degrees from which it does not stay where it falls.
    pub const STAYS: f32 = 1.5;
    /// How much faster it goes where the ground shows through, from what depth on; and how much slower when it is packed.
    pub const DARK: f32 = 1.8;
    pub const THIN: f32 = 90.;
    pub const HOLDS: f32 = 0.45;
    /// What a unit of it gives in water, and seconds until the ground has drunk what it stood full of.
    pub const GIVES: f32 = 5.;
    pub const DRINKS: f32 = 110.;
    /// So much water, set, leaves little of it loose.
    pub const HARD: f32 = 80.;
    /// Water that a degree of frost sets in a second, and how packed that leaves it: harder than feet can.
    pub const SETS: f32 = 1.6;
    pub const GLAZE: f32 = 200.;
    /// What a foot presses together and how far down, and how packed it can make it.
    pub const PRESSES: f32 = 55.;
    pub const SINKS: f32 = 0.2;
    pub const TRODDEN: f32 = 170.;
    /// Depth of a cell that a crumb of it in the air stands for, how many fly at once at the most, and what they look like.
    pub const CRUMB: f32 = 24.;
    /// How many cells away what finds no room may roll.
    pub const ROLLS: i32 = 10;
    pub const FLUNG: u32 = 240;
    pub const WHITE: [u8; 3] = [232, 238, 246];
    /// A foot that goes through this much of it, loose, throws some up: so far round, so much, and so fast.
    pub const WADED: u8 = 90;
    pub const KICKS: (f32, f32, f32) = (0.2, 0.25, 1.3);
    /// What comes down hard throws up so much of it, and at this part of its speed.
    pub const LANDS: (f32, f32) = (0.7, 0.45);
    /// How much of what lies on a thing a blow on it shakes off, and how fast that goes; and how much of the ground under a crown its boughs come to.
    pub const JOLTED: f32 = 0.6;
    /// Where it is so much over freezing no snow was ever left on a thing.
    pub const KEEPS_OFF: f32 = 20.;
    /// How much of the warmth under a roof gets through it, and from how much over freezing none was ever left on one.
    pub const THROUGH: f32 = 0.1;
    pub const THAWS_ROOF: f32 = 3.;
    /// How much of loose snow is ice.
    pub const LOOSE: f32 = 0.3;
    /// So steep a roof lets it go, once it is so deep there and dry.
    pub const STEEP: f32 = 0.6;
    /// What lies loose has another side up when what was up is so little so: the cosine of it.
    pub const TURNED: f32 = 0.8;
    pub const SLIDES: f32 = 70.;
    /// So many tiles from the eaves at the most.
    pub const REACHES: usize = 8;
    pub const SHAKEN: f32 = 0.9;
    pub const BOUGHS: f32 = 0.3;
    /// What is left on a way that people have gone all day.
    pub const WAYS: f32 = 0.3;
}

/// Falling, and landing. See `falls`.
pub mod falls {
    /// How fast speed grows on the way down: as for everything else that is loose.
    pub const FALLS: f32 = 14.;
    /// Below this speed nobody feels it; and seconds of stagger for each unit over it.
    pub const FEELS_IT: f32 = 4.7;
    pub const STAGGERS: f32 = 0.16;
    /// The square of the speed that costs nothing yet, and how much more of it costs a heart.
    pub const TAKES_NONE: f32 = 104.;
    pub const A_HEART: f32 = 35.;
    /// What a heart is to a creature, in its own hit points.
    pub const HEART_IS: f32 = 4.;
    /// Tiles of a fall that water to wade in takes off it, a pool as deep as they get, what grows there, and a body.
    pub const WATER_TAKES: f32 = 2.;
    pub const POOL_TAKES: f32 = 0.5;
    pub const GROWTH_TAKES: f32 = 0.8;
    pub const BODY_TAKES: f32 = 1.;
    /// How far a body can rise with the pose beneath it, and how steep a part can be and still hold it up.
    pub const SETTLES: f32 = gem_matter::GRAIN / 2.;
    pub const BEARS_UP: f32 = 0.5;
    /// How far landing is heard, by speed.
    pub const LOUD: f32 = 0.9;
    /// How much slower a staggered delver goes, and how little anybody steers in the air.
    pub const REELING: f32 = 0.3;
    pub const STEERS: f32 = 0.06;
    /// Further than this in a step is not a fall but being set down.
    pub const SET_DOWN: f32 = 3.;
    /// How quickly what flies follows the ground under it.
    pub const SOARS: f32 = 3.;
    /// How much higher or lower a thing may lie and still be taken up or used.
    pub const REACH_UP: f32 = 1.2;
    /// How far under and over the player's feet a creature's may be for a blow to land.
    pub const STRIKES: (f32, f32) = (-1.4, 1.7);
    /// Steps between one tile of a deck coming down and the next.
    pub const DECKS_EVERY: u32 = 6;
}

/// How damp bodies are: see `soaking`.
pub mod soaking {
    /// How wide a patch is that is kept as one, in grains.
    pub const WIDE: f32 = 4.;
    /// How long the lab leaves a thing in what it soaks it in, in fifths of a second.
    pub const LONG: u32 = 450;
    /// The share of what froze when it was full that comes off there and then, for what splits the worst.
    pub const BURSTS: f32 = 0.12;
}

/// What people planted in the land. See `crate::garden`.
pub mod garden {
    /// How high a garden's wall stands over the ground at its foot, and the arch over its way in.
    pub const WALL_H: f32 = 1.6;
    pub const ARCH_H: f32 = 2.2;
    /// Whether its well is dug. Not yet: at its foot the ground shows dark wedges that nobody has explained; it is level there.
    pub const WELL_DUG: bool = false;
    /// How many kinds of flowers a meadow has, each in drifts of its own.
    pub const DRIFTS: u8 = 4;
}

/// What a tended herb bed takes and when it is ready.
pub mod village_jobs {
    pub const SNARE_IRON: u16 = 8;
    pub const RATTLE_WOOD: u16 = 6;
    pub const MAP_STONE: u16 = 6;
    /// What Bram takes for each batch of supplies and pays in loose iron.
    pub const SUPPLY_WOOD: u16 = 48;
    pub const SUPPLY_LEAF: u16 = 18;
    pub const SUPPLY_IRON: u16 = 6;
    pub const WORK_TICKS: u16 = 360;
}

pub mod garden_work {
    /// Loose wood for a second work bed and loose iron to pin its frame.
    pub const FRAME_WOOD: u16 = 48;
    pub const FRAME_IRON: u16 = 6;
    /// Look below level by this many radians to work at the foot of a spare trellis.
    pub const FRAME_AIM: f32 = -0.55;
    /// Loose wood for the mulch.
    pub const WOOD: u16 = 6;
    /// Loose leaf from reed heads for one crop's winter mulch.
    pub const REEDS: u16 = 12;
    /// Seconds above before and after the bed is tended.
    pub const EARLY: f32 = 8.;
    pub const LATE: f32 = 10.;
    /// Air temperature below which the bed waits for thaw.
    pub const THAW: f32 = 2.;
    pub const REED_THAW: f32 = -2.;
    /// Loose wood for a crop of oil seeds, and the oil one crop yields in lantern units.
    pub const SUNFLOWER_WOOD: u16 = 24;
    pub const SUNFLOWER_OIL: f32 = 15.;
    /// A sunflower waits for warm ground. These are degrees and seconds spent growing above.
    pub const SUNFLOWER_WARM: f32 = 8.;
    pub const SUNFLOWER_EARLY: f32 = 10.;
    pub const SUNFLOWER_LATE: f32 = 16.;
    /// How far off level a crouching delver can look to choose an oil crop.
    pub const SUNFLOWER_AIM: f32 = 0.22;
    /// How far south of the trellis the herb is planted, in tiles.
    pub const PLANTED_AT: f32 = 0.39;
}

/// Cuttings and warmth for one sowing across a marked row of reeds.
pub mod reed_nursery {
    pub const CUTTINGS: u16 = 6;
    pub const CUT_HEADS: u32 = 12;
    pub const ROOTS: f32 = 24.;
    pub const WARM: f32 = 4.;
    /// How far down a crouching delver must look to mark the bed.
    pub const AIM: f32 = -0.55;
}

/// One planting beside a timber saw.
pub mod coppice {
    /// Grains of loose leaf, degrees of warmth, and seconds of growth in the awake yard.
    pub const CUTTINGS: u16 = 12;
    pub const WARM: f32 = 6.;
    pub const ROOTS: f32 = 32.;
}

/// How sound goes from tile to tile. See `crate::soundway`.
pub mod soundway {
    /// Specks a noise sends out, and how often each is thrown back.
    pub const SPECKS: u32 = 64;
    /// Tiles past which a noise gets half of them.
    pub const LONG: f32 = 20.;
    pub const BOUNCES: u32 = 6;
    /// How far off its straight way back a rough face throws a speck, as a share of a right angle's length either way.
    pub const ROUGH: f32 = 0.35;
    /// Specks go level and real sound goes every way: the share of the faces they meet that such a one would.
    pub const LEVEL: f32 = 0.785;
    /// What clean air takes on a tile's length, as a power of e, and what the thickest smoke adds.
    pub const AIR: [f32; 3] = [0.0002, 0.001, 0.008];
    pub const SMOKE: [f32; 3] = [0.01, 0.06, 0.25];
    /// What goes up into the open sky on a tile's length, and how low a roof counts at the least, in tiles.
    pub const SKY: f32 = 0.25;
    pub const LOW: f32 = 1.;
    /// Tiles a second, a tile being 1.2 metres.
    pub const FAST: f32 = 286.;
    /// How thick the leaf of a door is, and what stands in a cracked wall's place, in tiles.
    pub const LEAF: f32 = 0.1;
    pub const CRACKED: f32 = 0.35;
    /// How deep something has to lie to be the face that is met.
    pub const LIES: f32 = 0.03;
    /// What each band counts for in how loud something is to whoever listens.
    pub const COUNTS: [f32; 3] = [0.25, 0.5, 0.25];
    /// What is a third as loud seems so many tiles farther off.
    pub const TILES: f32 = 5.;
    /// How far the way there and back is followed for what a place answers.
    pub const ANSWERS: f32 = 60.;
    /// How far the player's ears are asked for: a great noise is heard all over a floor.
    pub const EARSHOT: f32 = 110.;
    /// What is lost on each tile round an edge that no speck went by, as a power of e.
    pub const BENDS: [f32; 3] = [0.05, 0.12, 0.3];
}

/// Where one is safe. See `crate::haven`.
pub mod haven {
    /// Seconds a room has to be as it should before it holds, and how long it goes on once it is not.
    pub const TAKES: f32 = 5.;
    pub const FAILS: f32 = 4.;
    /// In steps.
    pub const ASKED_EVERY: u32 = 15;
    /// Full cells of what runs, of which a tile has sixteen: from so many the floor is not dry.
    pub const PUDDLE: f32 = 10.;
    /// Tiles from a door at which somebody who is after the player is at it.
    pub const AT_THE_DOOR: f32 = 4.;
    /// How far a sound made inside carries, against the same one anywhere else.
    pub const HUSHES: f32 = 0.35;
}

/// The cellar hoist, and where its handles fit beside the stairs.
pub mod hoist {
    /// Loose iron, in grains, for replacement pins.
    pub const IRON: u16 = 12;
    /// Grains in a sealed parcel.
    pub const LOAD: u16 = 12;
    /// Wood grains used to ready the basket for each trip.
    pub const FEE: u16 = 4;
    /// Clear space beside a handle, in tiles.
    pub const ROOM: f32 = 0.85;
    /// In tiles from the landing.
    pub const NEAR: [f32; 4] = [2., 3., 4., 5.];
    /// How far feet could move towards the handle before taking a grip.
    pub const REACH_MARGIN: f32 = 1.;
}

/// The room between two floors (`landing.rs`), in tiles, seconds and grains.
pub mod landing {
    /// How wide it is and how deep, from the lower door to the upper; the first of the two tiles that both doors are in; and its roof.
    pub const WIDE: i32 = 6;
    pub const DEEP: i32 = 7;
    pub const LANE: i32 = 2;
    pub const ROOF: f32 = 3.;
    /// The longest way there may be from it to the room below.
    pub const THROAT: i32 = 12;
    /// How far its door keeps from what stands and hangs down there, and from other doors.
    pub const THINGS_OFF: f32 = 1.4;
    pub const HUNG_OFF: f32 = 1.8;
    pub const DOORS_OFF: f32 = 3.;
    /// The `state` of a font that nobody can drink from yet.
    pub const FROZEN: u8 = 2;
    /// A table and two crates of it, or thereabouts. An edge takes half of this.
    pub const WOOD_TAKES: u16 = 400;
    /// Whoever is after the player from so near comes as far as the door above, and knocks.
    pub const ON_HEELS: f32 = 14.;
    pub const COMES_AFTER: f32 = 2.5;
    pub const KNOCKS: u8 = 3;
    pub const KNOCKS_EVERY: f32 = 0.7;
    /// Seconds of dark on the way down.
    pub const DARK: f32 = 0.6;
}

/// The earth against the yard, and the yard's walls (`earth.rs`). Heights are over the yard's level, in tiles.
pub mod earth {
    /// How high the bank lies on the wall, and what the hill to the north has more.
    pub const BANK: f32 = 0.9;
    pub const HILL: f32 = 1.;
    /// How steep it is where it is steepest, in tiles a tile, and the power by which it runs out at its foot.
    pub const STEEP: f32 = 0.27;
    pub const FLARE: f32 = 1.35;
    /// How high the walk on the wall was, and how low it may be: nobody inside gets their hands over that.
    pub const WALK: f32 = 2.5;
    pub const LEAST: f32 = 1.5;
    /// How high the bank in the east lies: one looks over it at the lake. And how far down the wall begins that holds it.
    pub const TERRACE: f32 = 0.75;
    pub const FOOTING: f32 = 1.55;
    /// How deep a bank must lie for a road on it to be narrow, and broken by turf.
    pub const NARROW: f32 = 0.25;
    /// How much of that road is still bare, 0 to 1, by lumps of two tiles.
    pub const TRODDEN: f32 = 0.35;
    /// Stones that lie below the length that came down.
    pub const FALLEN: i32 = 22;
}

pub mod aloft {
    /// Whether any of what falls upwards is laid out in the world by itself. The rule holds either way, wherever there is any.
    pub const LAID: bool = false;
    /// Room above the moored stone, its anchors and the delver.
    pub const CAVE_HEADROOM: f32 = 2.3;
    /// Rise a chain’s footing can meet, in tiles.
    pub const CAVE_FOOTING: f32 = 0.2;
    /// Leave this much room between the chains and another fixture, in tiles.
    pub const CAVE_CLEAR: f32 = 1.15;
    /// A wedge lets loose the first plate, with enough for a fit and a bath when gathered.
    pub const CAVE_FIRST_CUT: usize = 500;
    /// What a person weighs with nothing in the bag, in grains of stone.
    pub const PERSON: f32 = 1800.;
    /// However much of it is in the bag, so much of a step is left.
    pub const LEAST_STEP: f32 = 0.3;
    /// How high over the ground whatever has nothing over it is out of sight and gone.
    pub const GONE: f32 = 40.;
    /// Tiles a second that a loose grain goes up at the most: the air holds it.
    pub const GRAIN_RISES: f32 = 5.;
    /// How the air holds what hardly weighs anything, for each second, where all of it falls upwards.
    pub const AIR_HOLDS: f32 = 4.5;
    /// How a chain pulls straight: the share of what is too long that is gone in a step; how much speed is left across it after a second;
    /// and how much of what it is asked is a jerk, against what lies in it steadily.
    pub const TAUT: f32 = 0.4;
    pub const SWAYS: f32 = 0.25;
    pub const SOON: f32 = 0.25;
    /// Tiles a second that a chain takes out of what jerks at it in one step, at the most.
    pub const JERK: f32 = 2.;
    /// Seconds between two looks of what lies against something overhead: is that still there?
    pub const LOOKS_UP: f32 = 2.;
    /// How far off another grain may be that a chain still finds hold on when its own is gone.
    pub const HOLDS_ON: f32 = 0.12;
}

pub mod creel {
    /// Maximum depth below the surface at the basket, in tiles.
    pub const REACH_DOWN: f32 = 1.05;
    /// Look within this angle of level to build, clear of the footbridge aim.
    pub const LOOK_LEVEL: f32 = 0.15;
    pub const BAIT: u16 = 9;
    /// Seconds of open water while the yard is awake.
    pub const SOAK: f32 = 38.;
    pub const OIL: f32 = 18.;
}

pub mod footbridge {
    /// Height above the usual footing in a lake tile, in tiles.
    pub const CLEAR: f32 = 0.08;
    /// The span is too exposed if the lake bed is farther below its top, in tiles.
    pub const DEPTH: f32 = 1.3;
    pub const LOOK_DOWN: f32 = -0.18;
    /// Longest crossing the road book will mark from the north bank, in sections.
    pub const SURVEY_REACH: i32 = 7;
}

pub mod stars {
    /// Lights that fall in a night: at least so many, and so many more at the most.
    pub const FEW: u32 = 14;
    pub const MORE: u32 = 16;
    /// And in a night that is known for them.
    pub const SHOWER: u32 = 90;
    /// Seconds one is seen for, at the least and how much longer at the most.
    pub const SEEN: (f32, f32) = (0.5, 0.8);
    /// No more of them at a time.
    pub const AT_ONCE: usize = 4;
    /// One night in so many it comes down, and never on the first.
    pub const ONE_IN: f32 = 3.;
    /// How far ahead the terrace chart can look, in nights, and the lamp oil a watch takes.
    pub const WATCH_NIGHTS: u32 = 6;
    pub const WATCH_OIL: f32 = 15.;
    /// Leave room between the chart stand and the next fixture, in tiles.
    pub const CHART_CLEAR: f32 = 0.9;
    /// How long that is on its way, how far off sideways it begins, and how high: all of it under the clouds.
    pub const COMES: f32 = 2.6;
    pub const FROM: (f32, f32) = (46., 42.);
    /// It comes down no nearer to anybody than this, and so far from whatever stands there.
    pub const OFF: f32 = 5.;
    pub const ROOM: f32 = 1.6;
    /// How far round it the ground is black, and how far off it is heard.
    pub const BURNS: f32 = 1.3;
    pub const HEARD: f32 = 20.;
    /// Where in the sky they all go out: which way and how high, and how wide the empty place there is, as an angle. All other
    /// stars turn about it, and from the yard it is over the watch hill.
    pub const EMPTY: (f32, f32, f32, f32) = (0., -0.743, 0.669, 0.075);
}

pub mod gathered {
    /// Whether light is gathered outside the lab as well. The owner has not decided it: off, everything is as it was.
    pub const LAW: bool = false;
    /// Asked every so many steps, of no more than so many things, so far from the player.
    pub const EVERY: u32 = 8;
    pub const MOST: usize = 8;
    pub const NEAR: f32 = 12.;
    /// So many grains of it are something, and so many as much as there can be.
    pub const FEW: usize = 40;
    pub const ENOUGH: f32 = 420.;
    /// Less than this is nothing to see and nothing to feel.
    pub const FAINT: f32 = 0.06;
    /// How far a beam goes, and how far off something still keeps the sun away.
    pub const REACH: f32 = 9.;
    pub const SHADED: f32 = 16.;
    /// It comes together so far off, give or take so much.
    pub const FOCUS: f32 = 0.9;
    pub const DEEP: f32 = 1.1;
    /// How wide the spot is, and how many degrees there are in it.
    pub const WIDE: f32 = 0.28;
    pub const WARMS: f32 = 70.;
    /// Seconds of all there can be until it smokes, and until there is a flame; how much of that is lost in a second without.
    pub const SMOULDERS: f32 = 3.;
    pub const LIGHTS: f32 = 7.;
    pub const COOLS: f32 = 2.;
}

/// Odd places, one to a run at most: `odd.rs`.
pub mod odd {
    /// The share of runs for each finished place, and the most of them all: the other half keep a wonder.
    pub const EACH: f32 = 1. / 8.;
    pub const MOST: f32 = 0.5;
    /// So many finished, and from then on one nobody has found counts so many times, and none in `DRY` runs is enough.
    pub const MANY: usize = 8;
    pub const UNMET: u32 = 2;
    pub const DRY: u32 = 3;
    /// How many of the last found are not drawn again yet.
    pub const LAST: usize = 3;
}

/// The push of a blast: see `crate::shove`.
pub mod shove {
    /// What is left of it past a corner.
    pub const CORNER: f32 = 0.6;
    /// So far from the middle of a tile, each way, it turns.
    pub const NEAR: f32 = 0.4;
    /// The fraction of a stone floor a close blast breaks, and how much it weakens its ceiling.
    pub const FLOOR_BITE: f32 = 0.48;
    pub const ROOF_BITE: f32 = 0.28;
    /// A blast can shake a roof further away than it can take material out of it.
    pub const ROOF_REACH: f32 = 3.6;
}
/// Smoke that has just come out: see `crate::billows`.
pub mod billows {
    /// Tilefuls to a tileful's room as it comes out, and what share of its width it has in the first moment.
    pub const DENSE: f32 = 0.9;
    pub const STARTS: f32 = 0.6;
    /// How much of what is wanting it swells in a second, and how many tiles more whatever is in it.
    pub const SWELLS: f32 = 14.;
    pub const SPREADS: f32 = 0.16;
    /// The air takes its speed, so much of it a second; and how fast it goes up by itself, if it is what rises. Tiles a second.
    pub const DRAG: f32 = 3.;
    pub const RISES: f32 = 0.28;
    pub const KEEPS_OFF: f32 = 2.5;
    /// Seconds that it keeps all it has; and in which half of it goes after that, as a share of how long its stuff `lasts` in a room.
    pub const HOLDS: f32 = 0.8;
    pub const HALF: f32 = 0.31;
    /// What has just burnt is finer than what has hung there for a while, and the same of it hides so much more; seconds in which that goes.
    pub const FINE: f32 = 2.6;
    pub const CLOTS: f32 = 2.5;
    /// Tilefuls that are too little to hang together.
    pub const LEAST: f32 = 0.03;
    /// Up to this age it takes in more of the same, and the most of them there are.
    pub const JOINS: f32 = 0.5;
    pub const MOST: usize = 16;
    /// Nobody has any of it right before their eyes, and beyond the second all of it. Tiles.
    pub const PARTS: (f32, f32) = (0.4, 1.4);
    /// A shot's two clouds: ahead and across in tiles, ahead and out in tiles a second.
    pub const POWDER_WAKE: [(f32, f32, f32, f32); 2] = [(0.96, 0.44, 0.9, 0.75), (1.42, 0.56, 3.2, 1.10)];
    /// The mouth is below the eyes, and the cloud lies this far off walls and ground. Tiles.
    pub const POWDER_LOW: f32 = 0.43;
    pub const POWDER_ROOM: f32 = 0.075;
}
/// What flies off what is struck: see `crate::flakes`.
pub mod flakes {
    /// Further from the player than this nobody says it.
    pub const SEEN: f32 = 16.;
    /// How many filings the hardest blow gives, where there is a spark at all (`gem_matter::ring::clash`).
    pub const FILINGS: f32 = 70.;
    /// How hard the least blow counts that strikes fire at all.
    pub const DULL_RING: f32 = 0.35;
    /// How much of a cut goes along the face of what it meets, and of a thrust or a hammer's blow, 0 to 1.
    pub const CUTS: f32 = 0.6;
    pub const THRUSTS: f32 = 0.3;
    /// How hard two blades meet in a parry, 0 to 1, and how much of that goes along them.
    pub const PARRIES: (f32, f32) = (0.8, 1.);
    /// How fast the filings that stay hot go up, and aside at most, in tiles a second: they come down at the foot of the blow.
    pub const LEAPS: f32 = 1.2;
    pub const STRAYS: f32 = 0.6;
    /// Grains of a wall or a roof that comes down, beyond those that stay.
    pub const FALLS: u32 = 360;
    /// Drops of blood to a life lost.
    pub const BLEEDS: u32 = 26;
    /// Tilefuls of smoke that a charge of powder makes, a bomb, and a flame that is put out; and of steam a drop on something hot, and
    /// water that is as warm as it can be without boiling.
    pub const POWDER: f32 = 0.34;
    pub const BOMB_SMOKE: f32 = 4.;
    pub const WICK: f32 = 0.15;
    pub const DROP_STEAM: f32 = 0.12;
    pub const WISP: f32 = 0.12;
    /// The most of it that one tile takes, of a shot and of a bomb: the first is less than makes anybody cough.
    pub const POWDER_EACH: f32 = 0.35;
    pub const BOMB_EACH: f32 = 0.7;
    /// What a spore cap lets go; and the glass of a lantern, for which the bank has no row.
    pub const SPORES: [u8; 3] = [220, 172, 126];
    pub const PANE: [u8; 3] = [255, 226, 170];
}

/// Who sings out of doors: see `song`. Hours of the day, seconds, tiles.
pub mod song {
    /// When the first and the last begin, when the first and the last go to roost, and between which hours the morning's zeal goes.
    pub const DAWN: (f32, f32) = (4.6, 6.2);
    pub const DUSK: (f32, f32) = (18.5, 20.4);
    pub const LULL: (f32, f32) = (7.5, 10.);
    /// How much of the morning's zeal there is in the evening, and at noon.
    pub const EVENING: f32 = 0.75;
    pub const NOON: f32 = 0.35;
    /// Degrees at which the last one is silent and the first is quite at ease; and how fast it blows when it is no longer worth it.
    pub const COLD: (f32, f32) = (2., 8.);
    pub const GALE: (f32, f32) = (3.5, 7.);
    /// The share of trees with a bird in them, and with an owl.
    pub const BIRDS: f32 = 0.35;
    pub const OWLS: f32 = 0.03;
    /// How far off one is heard at all.
    pub const FAR: f32 = 30.;
    /// Seconds between two times that one may sing.
    pub const EVERY: (f32, f32) = (6., 17.);
    /// Whoever moves this near its trunk silences it, and for so many seconds; so does a noise that goes this far, all the way it goes.
    pub const UNDER: f32 = 3.5;
    pub const QUIET: (f32, f32) = (9., 22.);
    pub const FRIGHTS: f32 = 7.;
    /// How high it sits, and the steps between two looks.
    pub const PERCH: f32 = 3.2;
    pub const TICK: u32 = 12;
    /// The song that is an owl's: those before it are for the day.
    pub const OWL: u8 = 5;
}

/// What pours and heaps (`heaps.rs`).
pub mod heaps {
    /// So many stuffs may lie on one another in a cell before one that comes goes to its own that is there already.
    pub const LAYERS: usize = 8;
    /// How high a full cell of it stands, in tiles.
    pub const HIGH: f32 = 1.;
    /// So many full cells of it may lie on each other in one, if the roof lets them; and so many cells may have some of it.
    pub const TALL: f32 = 8.;
    pub const HEAPS_MAX: usize = 16384;
    /// How many units a full cell has. An amount is always a whole number of them, and `TALL` cells of them are still exact in an
    /// `f32`: whatever slides from one cell to another, no unit comes or goes.
    pub const UNITS: f32 = 1048576.;
    /// How many cells that slide get a look each time what runs does. The rest wait.
    pub const AWAKE: usize = 640;
    /// Through a doorway that is full it runs on so many cells at the most.
    pub const THROUGH: i32 = 24;
    /// How steeply a heap goes down to a door of its room at the least where there is enough of it, in tiles for a tile.
    pub const DOWN_TO: f32 = 1.;
    /// The least that slides, in full cells: less than that stays, or a heap would never come to rest.
    pub const LEAST: f32 = 0.004;
    /// How far water creeps into a heap from its foot, in cells.
    pub const CREEPS: usize = 6;
}

/// Sand that has gone quick under somebody (`mire.rs`). Depths in tiles, and what is so much a second.
pub mod mire {
    /// How heavy it is in the middle, sand and water together, by the measure of `Stuff::weighs`.
    pub const QUICK: f32 = 0.64;
    /// Where the mouth is, as a share of how tall somebody is; and whoever keeps still floats at least so far under that.
    pub const MOUTH: f32 = 0.83;
    pub const SPARE: f32 = 0.1;
    /// Up to the knee it takes one quickly, then slowly up to where one floats, and deeper only who struggles.
    pub const KNEE: f32 = 0.35;
    pub const TAKES: f32 = 0.25;
    pub const SINKS: f32 = 0.045;
    pub const DEEPER: f32 = 0.04;
    /// How much of a struggle it is to walk.
    pub const WADES: f32 = 0.4;
    /// How quickly one floats up again; is hauled out by a hand or a plank; comes loose from sand that has set; and is out on firm ground.
    pub const FLOATS: f32 = 0.06;
    pub const HAULED: f32 = 0.2;
    pub const LOOSE: f32 = 0.08;
    pub const OUT: f32 = 0.8;
    /// How hard it holds a leg, by the square of how deep that is; and what is left to one who has something to hold on to.
    pub const DRAGS: f32 = 45.;
    pub const HELPED: f32 = 0.3;
    /// Seconds without air until it hurts, and from then on so often.
    pub const BREATH: f32 = 4.;
    pub const GASPS: f32 = 3.;
    /// How far wood has to reach from its middle to bear somebody, how far off a hold may be, and a hand.
    pub const PLANK: f32 = 0.5;
    pub const ARM: f32 = 0.8;
    pub const HAND: f32 = 1.3;
}

/// What grows hot where it is wetted (`slake.rs`).
pub mod slake {
    /// How far off along a heap it feels what wets it, in cells: less than water creeps, so the heart of a big heap stays dry.
    pub const REACH: usize = 3;
    /// How much hotter it grows in a second, and which share of that it loses again when it is dry, in degrees.
    pub const HEATS: f32 = 240.;
    pub const COOLS: f32 = 0.4;
    /// It steams from here on, lights what is near and burns whoever stands in it from here on, and here it is done.
    pub const STEAMS: f32 = 100.;
    pub const GLOWS: f32 = 300.;
    pub const DONE: f32 = 600.;
    /// How warm what is left lies there.
    pub const LEAVES: f32 = 90.;
    /// And how much of its height: it falls to powder.
    pub const SINKS: f32 = 0.7;
    /// Cells' worth of what wets it that go up in steam for a full cell of it.
    pub const DRINKS: f32 = 0.3;
    /// How wet a body has to be to set it off with its feet, over how damp it is by itself, and how far off that is, in tiles.
    pub const FEET: f32 = 0.02;
    pub const TREADS: f32 = 0.2;
}

/// Water in what heaps. See `crate::sands`.
pub mod sands {
    /// So full of water it holds together as well as it ever does.
    pub const DAMP: f32 = 0.1;
    /// What of its water is free to run, beyond the share it keeps, before it counts as standing in it; and how far over that
    /// water what lies there bears nothing either, in tiles.
    pub const FREE: f32 = 0.05;
    pub const FRINGE: f32 = 0.06;
    /// How much steeper it rests frozen, when it was damp.
    pub const FROZEN: f32 = 4.;
    /// The share of what it can hold that never runs out of it again, and has to dry.
    pub const KEEPS: f32 = 0.2;
    /// How much higher the water in it has to stand than what lies beside it before it runs out there, in tiles.
    pub const SEEPS: f32 = 0.05;
    /// The least that goes from one cell to the next, in full cells.
    pub const LEAST: f32 = 0.0005;
    /// How many cells are asked in a step whether they dry.
    pub const DRIES: usize = 16;
    /// In how many steps all are asked once whether they bake or slake.
    pub const TURNS: usize = 16;
    /// How near under its top water stands in sand that a foot or a stone goes into, how deep that has to lie, how fast it goes
    /// down, in tiles a second, and what of the sand's depth stays under it.
    pub const CRUST: f32 = 0.15;
    pub const LIES: f32 = 0.3;
    pub const SINKS: f32 = 0.25;
    pub const FLOOR: f32 = 0.1;
}

/// Earth against old walls outdoors, and roads worn hollow (`banks.rs`).
pub mod banks {
    /// How high it lies against a wall on level ground, in tiles, and how much higher for a tile that the ground above climbs.
    pub const BANK: f32 = 0.95;
    pub const HILL: f32 = 0.6;
    /// How much higher it may be for each tile further from where people go.
    pub const FREE: f32 = 0.45;
    /// How deep the middle of a road is worn, and ground so low over the lake is too wet to wear, in tiles.
    pub const WORN: f32 = 0.45;
    pub const DRY: f32 = 0.5;
    /// So far round the yard's ways out nothing changes, in tiles.
    pub const OUT: f32 = 2.5;
}

/// What lies along the feet of walls: as much as has come off them (`crumbs.rs`).
pub mod drifts {
    /// What came off a tile of wall in the open, in cubic tiles: three hundred years of it.
    pub const YARD: f32 = 0.028;
    /// How much of a joint between two planks what lies behind them has come through, and how deep a joint is, in tiles.
    pub const SIFTS: f32 = 0.3;
    pub const PLANK: f32 = 0.25;
    /// How steeply it still lies, of how it would rest: draughts and feet have drawn it out.
    pub const DRAWN: f32 = 0.55;
    /// No higher than a hand, in tiles: feet, shots and whoever hides know nothing of it.
    pub const HAND: f32 = 0.25;
    /// The share of what is loose that a blast throws, and that a foot does at a run; how far a foot reaches, in tiles; and how many
    /// grains fly at the most, each a drop.
    pub const BLOWN: f32 = 0.7;
    pub const KICKED: f32 = 0.5;
    pub const KICK: f32 = 0.6;
    pub const FLUNG: usize = 40;
    /// So much of it, in full cells, has one chip or splinter among it; how many a tile has at the most; and how far from the wall one
    /// comes to lie, in tiles.
    pub const CHIP: f32 = 0.2;
    pub const CHIPS: u32 = 3;
    pub const ROLLS: f32 = 0.6;
    /// How long one that nobody takes lies there before it is one more grain of what it lies on, in seconds.
    pub const SETTLES: f32 = 60.;
    /// Creatures kick it on as well: from this fast on, in tiles a second, no higher over the ground than this, and no further from the
    /// player, in tiles.
    pub const KICK_RUNS: f32 = 2.8;
    pub const KICK_LOW: f32 = 0.3;
    pub const KICK_SEEN: f32 = 12.;
}

/// What ails walls and roofs, and what time has taken off them. The bounds are in `form.rs`.
pub mod form {
    /// How much younger than the oldest room the youngest is, and how old one that is looked after has to be to have any faults.
    pub const YOUNG: f32 = 0.35;
    pub const NEW: f32 = 0.75;
    /// Ground is so many tiles deep, and a wall so many long, that no more of either pushes any harder.
    pub const DEEP: i32 = 5;
    pub const LONG: i32 = 14;
    /// So much ground behind a wall for its age pushes it in. Nearly every wall has some, and hardly any gives way to it.
    pub const PUSHED: f32 = 0.95;
    /// How many of the edges that stick out are knocked about where all is old, and how deep, in 254ths.
    pub const NICKED: f32 = 0.75;
    pub const NICK: [f32; 2] = [22., 46.];
    /// How many tiles of wall have a course that has shifted, how high a course is, and how far it went.
    pub const SHIFTED: f32 = 0.08;
    /// How many pieces of the cornice are gone though nothing lies there, and how many tiles come down at once.
    pub const FALLEN: f32 = 0.38;
    pub const LENGTH: i32 = 3;
    pub const COURSE: f32 = 0.25;
    pub const COURSE_IN: f32 = 0.15;
    pub const COURSE_OUT: f32 = 0.05;
    /// A piece of the cornice: how high, and how deep the hole is.
    pub const CORNICE: f32 = 0.27;
    pub const CORNICE_DEEP: f32 = 0.16;
    /// Where earth has come through a wall: from where to where over the ground, and how far back it is.
    /// It is over the chest, for lower down no wall may stand back so far. To either side of the middle it is less high by up to so much.
    pub const TORN: [f32; 2] = [1.32, 2.2];
    pub const TORN_LESS: f32 = 0.3;
    pub const TORN_DEEP: f32 = 0.26;
}

/// The world as one place and not as floors that come and go.
pub mod places {
    /// A place stays as it was left for as long as the run lasts. It goes on when a run is kept with all its places: see `save::EXACT`.
    pub const STAY: bool = false;
}

/// What digs: see `crate::picks`.
pub mod picks {
    /// The share of a blow that has to be point.
    pub const POINTED: f32 = 0.5;
    /// How much deeper a good point goes into what breaks in blocks; what is left of a blow in wood, that holds it, and on iron.
    pub const GOES_IN: f32 = 0.5;
    /// The same of an edge on stone, and of a hammer.
    pub const SLIDES: f32 = 0.7;
    pub const STICKS: f32 = 0.35;
    pub const RINGS: f32 = 0.1;
    /// The least and the most that a weapon takes out of furniture and doors, in times what a plain sword takes with the same harm.
    pub const SUITS: (f32, f32) = (0.4, 2.);
    /// What a blow takes off the point, where an edge that is drawn along stone loses 1.
    pub const KEEPS: f32 = 0.15;
    /// Share of the usual wear when a point cuts brittle rubble that can move with the blow.
    pub const LOOSE_WEAR: f32 = 0.8;
    /// How high over the eye a roof can be reached; how much less the bay bears for each point of harm; the crumbs of a blow.
    pub const OVERHEAD: f32 = 1.85;
    pub const ROOF: f32 = 0.04;
    pub const CRUMBS: usize = 10;
    /// How many blocks held on all sides one has to break to be through a floor. Half way down one hears what is below; and where the hole gets
    /// deeper to look at, and by how much.
    pub const DEEP: f32 = 5.5;
    pub const HALF_WAY: f32 = 0.5;
    /// What stands further than this from the line of a blow at the floor is not in its way.
    pub const ASIDE: f32 = 0.6;
    /// However soft it is, no blow takes more of a floor than this.
    pub const AT_MOST: f32 = 0.17;
    /// Footprint radius at the force that reaches the maximum depth of a single blow.
    pub const BORE_RADIUS: f32 = 0.3;
    pub const NOTCHES: [(f32, f32); 2] = [(0.25, 0.1), (0.6, 0.1)];
    /// Tiles from a stair.
    pub const FROM_STAIRS: f32 = 2.5;
    /// Of the rooms where rock is bare and nobody mined, so many have one lying in them.
    pub const IN_ROCK: f32 = 0.2;
}

pub mod save {
    /// How hard a run is squeezed when it is written down, 1 to 10. At 3 it is a quarter smaller on an ordinary floor, but on the
    /// fullest one takes three times as long. See `tests/save.rs`.
    pub const SQUEEZE: u8 = 1;
    /// The same of a place that sleeps: it is written once, when somebody has just gone, and there it is worth a seventh of the letters.
    pub const SQUEEZE_ASLEEP: u8 = 6;
    /// So many bytes of it are done in one go.
    pub const PIECE: usize = 16 << 10;
    /// So many milliseconds of a picture are for that. It stops with the first piece that goes over it.
    pub const A_PICTURE: f32 = 1.;
    /// A run is kept as it stands, to the last bit. Where this is off it is kept as the start of its floor, one line of text. It may
    /// be on only while `nothing_is_forgotten` (`tests/save.rs`) passes with nothing left out. `Game::keeps_all` asks it, and nobody else.
    pub const EXACT: bool = true;
}

/// What lies there after a fall, to whoever is behind it: see `shards::cover`.
pub mod rubble {
    /// From how far, in tiles, somebody is noticed of whom all shows; of whom half shows, from half as far.
    pub const SEEN_WHOLE: f32 = 12.;
    /// Half as wide as somebody is across, in tiles.
    pub const SHOULDER: f32 = 0.18;
    /// What a piece weighs, in grains of stone, that a blast does not throw aside first; and how much of somebody may show, at most, who is spared.
    pub const STANDS_BLAST: f32 = 1000.;
    pub const SHELTERS: f32 = 0.35;
}

/// The ground under everything: see `crate::layers`. In 64ths of a tile, but where it says otherwise.
pub mod layers {
    use crate::layers::Bed::{self, *};
    /// How high the yard lies: depths are counted from there. And its middle, in tiles, about which the beds tilt.
    pub const YARD: i32 = 192;
    pub const ABOUT: [i32; 2] = [56, 50];
    /// The beds from the top, each with how deep its foot is; granite goes on for ever. The first is what the hills are made of.
    /// The first floor lies 6 to 15 tiles down, the second 17 to 27, the third 29 to 39.
    pub const BEDS: [(Bed, i32); 13] = [(Sandstone, 96), (Sand, 192), (Clay, 320), (Chalk, 960), (Limestone, 1088),
        (Sandstone, 1216), (Slate, 1296), (Coal, 1328), (Sandstone, 1424), (Slate, 1488), (Coal, 1520), (Sandstone, 1632), (Slate, 1808)];
    /// How far they tilt at most, in 1024ths, each way.
    pub const TILT: i32 = 24;
    /// Two waves that fold them: how long and how high.
    pub const FOLDS: [(i32, i32); 2] = [(2560, 104), (960, 32)];
    /// How long the waves are by which each bed is thicker here and thinner there.
    pub const FEET: i32 = 1600;
    /// From how deep down they are tilted, folded and cut to the full.
    pub const BENDS: i32 = 512;
    /// How many faults, how far one drops what is beyond it, and how far it leans, by the tile.
    pub const FAULTS: (i32, i32) = (1, 2);
    pub const DROPS: (i32, i32) = (96, 176);
    pub const FAULT_LEANS: (i32, i32) = (8, 32);
    /// How far to either side of one the rock is broken, and how sound that still is, of 255.
    pub const BROKEN: i32 = 45;
    pub const BROKEN_SOUND: u8 = 102;
    /// How far from the middle of the country a fault or a seam may be begun, in tiles; how long the waves are that bend it, and how high.
    pub const SHEETS: i32 = 40;
    pub const BENT: (i32, i32) = (768, 96);
    /// How many seams of ore, how far one leans, how thick it is to either side, how long its good stretches are and how much of it is bare.
    pub const SEAMS: usize = 3;
    pub const SEAM_LEANS: (i32, i32) = (20, 70);
    pub const SEAM_THICK: (i32, i32) = (8, 26);
    pub const SEAM_LONG: i32 = 640;
    pub const SEAM_GAPS: i32 = -300;
    /// Flint: from band to band, how thick one is, and how long its pieces are; a piece is missing where the wave is under the last.
    pub const FLINT: (i32, i32, i32, i32) = (96, 16, 160, -350);
    /// Caverns in the limestone: how far it is from one bend to the next, how wide they are, in 1024ths of the wave they follow, and by
    /// how much more or less. How high the highest reach up and down from the middle of the bed, in hundredths of its thickness; and
    /// how deep a stream stands in those.
    pub const CAVES: (i32, i32, i32) = (1280, 130, 90);
    pub const CAVE_HIGH: i32 = 42;
    pub const STREAM: i32 = 20;
    /// How much of the sand stands in water, from its foot up; and how wet it is where it only seeps, of 255.
    pub const HANGS: i32 = 48;
    pub const DAMP: u8 = 64;
    /// In how many blocks of a hundred there is an egg of something else; how big a block is, and from what to what its egg: across, and up and down.
    pub const LENSES: i32 = 45;
    pub const LENS: [(i32, i32, i32); 2] = [(768, 128, 320), (192, 24, 56)];
    /// How deep the turf is; how deep the earth, by how much more or less, and over what length.
    pub const TURF: i32 = 16;
    pub const EARTH: (i32, i32, i32) = (80, 28, 512);
}
/// Bodies that go down. See `tumble.rs`.
/// Where an edge meets a body, and how the hand feels it. See `contact`.
pub mod guard {
    /// Time until the steel can catch a blow, when it ceases to, and when holding the button commits to a special.
    pub const OPENS: f32 = 0.045;
    pub const CLOSES: f32 = 0.185;
    pub const SPECIAL: f32 = 0.34;
    pub const RECOVERY: f32 = 0.12;
    /// The attacker's recovery on a deflection and the time to start a riposte.
    pub const STAGGER: f32 = 0.52;
    pub const RIPOSTE: f32 = 0.55;
    /// Forward arc, in radians either side of the player's aim.
    pub const FRONT: f32 = 0.78;
    /// The time held to commit the weight, and the part of its windup spent drawing it back.
    pub const CHARGE: f32 = 0.17;
    pub const WEIGHT: f32 = 0.68;
    pub const DRAWN: f32 = gem_matter::hands::DRAWN;
    /// How far one turns while a blow is held back before that says where it comes from, in radians: to a side, and up.
    pub const TURNED: f32 = 0.14;
    pub const RAISED: f32 = 0.21;
    /// The least step that says it, as a part of a full one, and how much of a step has to go aside for it to be a step to the side.
    pub const STEPPED: f32 = 0.3;
    pub const SIDELONG: f32 = 0.45;
}
/// What a push is told with where the rules have no weight or speed of their own for it.
pub mod felt {
    /// How many pushes of one step are kept.
    pub const KEEPS: usize = 64;
    /// How fast an edge comes, in metres a second, for how many seconds it presses, and the kilograms of the arm behind it. Estimated.
    pub const EDGE: f32 = 5.3; pub const DRAGS: f32 = 0.03; pub const ARM: f32 = 1.;
    /// The kilograms behind a boot. Estimated.
    pub const BOOT: f32 = 11.;
}
pub mod contact {
    /// How far along its edge a blow is taken to land where no one place is known, and how many it met are kept for the picture.
    pub const MOSTLY_MEETS: f32 = 0.75; pub const KEEPS_STRUCK: usize = 8;
    /// Moments the swing is looked at in, and how much of a weapon's length its end is.
    pub const STEPS: usize = 24; pub const END: f32 = 0.16;
    /// In how many steps a thrust is followed through somebody it does not land on.
    pub const PASSES: usize = 12;
    /// How much larger a thing off the floor is in the fist, where the five are drawn as large.
    pub const NEARER: f32 = 1.3;
    /// How much larger than it is made an arm is seen, at 90 degrees across: `Fit` in the renderer. The rules ask no window, or two players would
    /// not have the same blow.
    pub const SEEN: f32 = 1.34375;
    /// Where the blade begins over the hand; how far off the hand is, and how much further than its length a blow reaches because the arm goes along.
    pub const GUARD: f32 = 0.16; pub const ARM: f32 = 0.4; pub const GIVES: f32 = 0.35;
    /// Half the height of a blade contact in a full turn, while it is out of view.
    pub const TURN_DEPTH: f32 = 0.12;
    /// How much a blow goes ahead for each tile across.
    pub const INTO: f32 = 0.55;
    /// How soon a gash runs out along the way of the blade, into the body, and to its sides, each for itself.
    pub const LONG: f32 = 0.35; pub const DEEP: f32 = 2.6; pub const THIN: f32 = 3.;
    /// How much of what a blow takes off by its harm goes out of a gash.
    pub const GASH: f32 = 0.5;
    /// Of how much of it stopped a blow is thrown back.
    pub const BOUNCES: f32 = 0.35;
    pub const GUARD_REBUFF: f32 = 0.75;
    /// Width to look on either side of the line and height above the feet when there is no edge sample, in tiles.
    pub const COVER_WIDTH: f32 = 0.9;
    /// How far under the eye the shoulder is, in tiles.
    pub const COVER_SHOULDER: f32 = 0.65;
    /// Maximum horizontal distance for a thrust to converge on a grain under the sight.
    pub const POINT_SIGHT: f32 = 1.4;
    /// The wrist follows a struck point this far from the sight, in radians.
    pub const POINT_LEAN: f32 = 0.30;
    pub const COVER_HEIGHT: (f32, f32) = (0.25, 1.65);
    /// How far from the middle a grain is present, in grain widths.
    pub const COVER_GRAIN: f32 = 1.2;
    /// Weapon grip below eye height, and the most room it asks for in front, in tiles.
    pub const HAND_DROP: f32 = 0.18;
    pub const HAND_ROOM: f32 = 0.92;
    pub const HAND_NEAR: f32 = 0.24;
    /// Angle from the look to either hand's ready position, in degrees.
    pub const HAND_SWEEP: f32 = 28.;
    /// Half width of a solid obstacle that can catch the grip, in tiles.
    pub const HAND_OBSTACLE: f32 = 0.55;
    /// Arc of a wide stroke, and farthest angle sampled at the shoulder, in degrees.
    pub const ROOM_ARC: f32 = 35.;
    pub const ROOM_SWEEP: f32 = 70.;
    pub const ROOM_TRACES: u32 = 4;
    /// How much room a wide stroke needs to begin at the shoulder, in tiles.
    pub const SWING_ROOM: f32 = 0.48;
    /// How long a solid surface holds the blade, in seconds, and how much of the swing comes back.
    pub const SURFACE_HOLD: (f32, f32) = (0.018, 0.053);
    pub const SURFACE_BACK: (f32, f32) = (0.22, 0.90);
    /// How far under where one looks the blade goes through; how much of whoever is struck is too low, and too high, to be aimed at; how wide they
    /// are; and how far up or down an arm goes out of its way, in radians.
    pub const UNDER: f32 = 0.16; pub const SHINS: f32 = 0.3; pub const CROWN: f32 = 0.14; pub const WIDE: f32 = 0.16; pub const LEANS: f32 = 1.1;
    /// Where else a hand tries if there is nothing left of somebody where it aims, so far up, in radians.
    pub const ASTRAY: [f32; 5] = [0., -0.18, 0.14, -0.36, 0.28];
    /// How fast the line of a blow that comes down already turns after whoever straightens up, in radians a second. A shoulder lifts with 75 newton
    /// metres, and the heaviest weapon and the arms that hold it are 1.7 kilogram metres squared to turn. Whoever has to begin and end such a turn
    /// within the 0.16 seconds that a cut comes down in goes so fast on the average.
    pub const LINE_TURNS: f32 = 1.8;
    /// For how long a blow sticks in what it met, the lightest and the hardest, in seconds.
    pub const HOLDS: (f32, f32) = (0.03, 0.085);
    /// How much of the push on a body goes the way of the blade, and not the way one looks.
    pub const ASIDE: f32 = 0.6;
}
pub mod tumble {
    /// How many rounds can add new surface contacts, and how many times the constraints share their load each round.
    pub const WALL_CHECKS: usize = 2;
    pub const WALL_PASSES: usize = 3;
    /// Length of one recovery probe and the skin of free space left outside a surface, in tiles.
    pub const SWEEP: f32 = 0.09;
    pub const WALL_GAP: f32 = 0.002;
    /// How far to one side a walker sets their feet to bring the body round what caught it, and how far feet and trunk can be apart
    /// before the feet go after it, in tiles.
    pub const STEPS_ROUND: f32 = 0.3;
    pub const PARTED: f32 = 0.5;
    /// Side of a bin of nearby contact grains, in tiles.
    pub const WALL_CELL: f32 = 0.25;
    /// Grounded limbs take up their weight onto the surrounding floor within this many tiles of their usual stance.
    pub const CONTACT_MARGIN: f32 = 0.35;
    /// How fast anybody on their feet turns about, radians a second.
    pub const HEELS: f32 = 18.;
    /// How fast they fall, tiles a second squared: as everything that lies about does. A step is taken in so many parts.
    pub const FALLS: f32 = 14.;
    pub const PARTS: usize = 4;
    /// Half as many are enough for whoever goes slower than this in every bone, tiles a second.
    pub const SLOW: f32 = 1.6;
    /// So many are on their way down at once. Whoever dies beyond that comes down as grains.
    pub const AT_ONCE: usize = 12;
    /// Less than this share of a figure is not a body. The blow that ends somebody takes this share of what they had left with it.
    pub const A_BODY: f32 = 0.08;
    pub const BITE: f32 = 0.08;
    /// How fast the blow that ends it sends it, tiles a second, for each tile it would push the living; and the weight, in grains of
    /// stone, of somebody it sends just so far.
    pub const SENT: f32 = 8.;
    /// An edge, a point or a ball sends all of somebody no faster than this, tiles a second: they fall where they stood, and are not carried off.
    pub const CARRIES: f32 = 2.2;
    /// And what lands with nothing but its weight, no faster than this: a hammer does carry them off.
    pub const HURLS: f32 = 8.;
    pub const A_MAN: f32 = 2600.;
    /// What one bone can take of it, tiles a second. The fastest a bone goes, and turns, in radians.
    pub const FLUNG: f32 = 5.;
    pub const FASTEST: f32 = 12.;
    pub const WHIRLS: f32 = 10.;
    /// How soon two bones stop swinging against each other, a second; and how fast a joint that was bent too far gives that back, radians a second.
    pub const STIFF: f32 = 9.;
    pub const YIELDS: f32 = 1.5;
    /// No bone is easier to turn than this, for its weight, tiles squared. What is in the ground already comes out at so many tiles a second.
    pub const LEAST_ROUND: f32 = 0.004;
    pub const EASES: f32 = 0.6;
    /// How much of what presses it down keeps it from sliding.
    pub const GRIPS: f32 = 0.7;
    /// Slower than this, tiles a second, for so many seconds, and it lies: as much more again for each second it has been at it.
    /// After so many it lies anyway.
    pub const STILL: f32 = 0.22;
    pub const LIES: f32 = 0.15;
    pub const GIVES_UP: f32 = 2.4;
    /// And after so many if nothing of it falls faster than that any more, and its middle is lower than that share of its height: it only trembles.
    pub const TREMBLES: (f32, f32) = (1.5, 0.7); pub const DOWN: f32 = 0.3;
    /// How fast somebody dead who still stands tips over, in tiles a second each second for each tile over what they stand on.
    pub const TIPS: f32 = 5.;
    /// Whoever is struck dead leans over at so many radians a second at the least.
    pub const LEANS: f32 = 0.7;
    /// After so long the less it moves the longer it has been on its way down: so much of its speed goes, a second, for each second.
    pub const TOPPLES: f32 = 0.7;
    pub const TIRES: f32 = 8.;
    /// For whoever is no taller than this, in tiles. It goes up by the root of how much taller somebody is.
    pub const A_HEAD: f32 = 1.65;
    /// How long it lies as it fell before it is grains, in seconds; and how long at the least, before the player's light has it.
    pub const BODY_LIES: f32 = 8.;
    pub const SEEN: f32 = 1.2;
    /// Met by the ground this hard, tiles a second, plates are heard.
    pub const THUDS: f32 = 2.;
    /// Of those who lie there, how near, and how many bones of theirs, somebody falls on.
    pub const NEAR: f32 = 2.;
    pub const BED: usize = 24;
    /// The living. How fast a push is gone over: this share of what is left of it, a second.
    pub const SLIDES: f32 = 10.;
    /// And no faster than feet go backwards, tiles a second.
    pub const BACKS: f32 = 4.5;
    /// How fast a blow sends the bone it meets, as if it were all of them, tiles a second; and how much of its strength a cut costs
    /// somebody whom a kick costs all of it.
    pub const KNOCKS: f32 = 1.3;
    pub const BITES: f32 = 0.55;
    /// The share of a stagger that goes by before strength comes back, over the rest of it.
    pub const DAZED: f32 = 0.3;
    /// However long that is, strength is back after so many seconds.
    pub const REELS: f32 = 1.2;
    /// Once it is all there, how fast it stands as it means to again, times a second.
    pub const COMES_TO: f32 = 5.;
    /// How hard muscles pull, and how hard it keeps over its feet without any: turns a second, in radians.
    pub const PULLS: f32 = 18.;
    pub const KEEPS: f32 = 7.;
    /// How far over its middle a kick meets it.
    pub const CHEST: f32 = 0.35;
    /// A push of so many tiles is more than feet can catch, for somebody of a man's weight on two good legs; one they catch costs
    /// the legs this share of what it costs the rest of them. While there is so much of it to go they step, and a step is so long.
    pub const CATCHES: f32 = 1.75;
    pub const KNEES: f32 = 0.3;
    pub const STEPS: f32 = 0.12;
    pub const STRIDE: f32 = 0.9;
}

/// How a floor is gone through: see `delve::mission`.
pub mod routes {
    /// So many layouts are tried of what a floor was dealt before it is dealt again.
    pub const PATIENCE: u32 = 12;
    /// How often two ways that run side by side are joined, at each room.
    pub const RUNGS: f32 = 0.6;
    /// What a place on the short way is worth to a trap, to a shop or a shrine, to a riddle and to an arena, beside a roll of 0 to 1. A floor
    /// is one of these: traps, somewhere to stop, something to work out, a fight one can walk past, or none of them more than another.
    pub const TENORS: [[f32; 4]; 5] = [[3., -5., -2., -9.], [-3., 3., -2., -9.], [-3., -5., 3., -9.], [-3., -5., -2., 5.], [0., -2., 0., -9.]];
}

/// The walls of a room that was built for something: see `delve::house`.
pub mod shapes {
    /// How many of them are not four straight walls, if there is room for anything else, and how often that is tried.
    pub const WALLED: f32 = 0.8;
    pub const TRIES: u32 = 6;
    /// How much of what stood in it has to be left, and in how many places a doorway has to fit.
    pub const LEFT: f32 = 0.45;
    pub const SLOTS: usize = 8;
    /// In how many of its corners something was put away, or a web has been left alone, for each that a room of four walls has.
    pub const CORNERS: f32 = 4.;
}

/// The rooms no floor does without. See `delve::needs`.
pub mod needs {
    /// So often one is laid out before the whole floor is given up.
    pub const TRIES: u32 = 24;
    /// Among so many places nearest to the middle one comes in.
    pub const MIDDLES: usize = 12;
    /// So many gems a vault has a place for: as many as the most that anybody pays for.
    pub const GEMS: usize = 5;
    /// How often a dry treasure has teeth in the floor about it, and how many at the most. With a ring of them in every second one the Warden
    /// broke off five times as often there as in the rooms that were drawn.
    pub const TEETH: f32 = 0.25;
    pub const MOST_TEETH: i32 = 5;
    /// So often the stands of a shop are set out before other walls are taken.
    pub const ARRANGED: usize = 8;
    /// How often something that stood in a row is gone.
    pub const GONE: f32 = 0.12;
}
/// What a plain room was for: see `delve::works`.
pub mod works {
    /// How many plain rooms, if they are not caves, were for something that still stands there; the rest have a little of anything.
    pub const WORKED: f32 = 0.55;
    /// How many of those are basins, where the ground is wet enough to fill them.
    pub const BASINS: f32 = 0.75;
    /// How often a piece is not there any more, and one of the dead is not where they were laid.
    pub const GONE: f32 = 0.1;
    pub const EMPTY: f32 = 0.22;
    /// How often one sees that nobody has kept the place, and how often there is an island in a basin.
    pub const SINCE: f32 = 0.6;
    pub const ISLAND: f32 = 0.4;
    /// How many places are tried for a piece that stands by itself, and how many tiles a work has to fill to be one.
    pub const SEEKS: u32 = 24;
    pub const LEAST: usize = 5;
    /// Where somebody looks, how far it may be to something to go behind, and how many columns there are for that at most.
    pub const COVER: i32 = 3;
    pub const COVERS: u32 = 14;
    /// How much of the ground may be without, or nobody is posted in such a room.
    pub const BARE: f32 = 0.3;
    /// How often a room is tried before it gets four walls and nothing else.
    pub const TRIES: u32 = 12;
}

/// Parts of machines: see `crate::machines`.
pub mod pipes {
    /// Distance from a valve to the point where its contents reach the floor.
    pub const SPOUT: f32 = 0.3;
    /// Full cells behind one, how many of them come in a second, and how many steps go by between two lots.
    pub const HOLDS: f32 = 14.;
    pub const RUNS: f32 = 3.5;
    pub const LETS: u32 = 6;
    pub const SOUNDS: u32 = 45;
    /// How far off its plate one may be, how many of the plates have one and not a bow, and how many of those have oil in them.
    pub const OFF: f32 = 7.;
    pub const SHARE: f32 = 0.15;
    pub const OILY: f32 = 0.6;
}
pub mod blades {
    /// What it loses of its swing in a second, as a power of e, and how little of it is left when it hangs still, in radians.
    pub const SLOWS: f32 = 0.25;
    pub const HANGS: f32 = 0.12;
    /// Tiles a second below which it only pushes, and what it does to furniture.
    pub const CUTS: f32 = 2.;
    pub const HURTS: i32 = 3;
    /// How low it has to be for something on the floor to stop it.
    pub const STOPS_AT: f32 = 0.7;
    /// Half of its edge along the swing, and across.
    pub const WIDE: f32 = 0.30;
    pub const THICK: f32 = 0.12;
    /// Tiles to each side that have to be free, how high a roof its beam reaches, and how many of the plates have one and not a bow.
    pub const SPANS: i32 = 2;
    pub const ROOFS: std::ops::RangeInclusive<f32> = 3.0..=3.7;
    pub const SHARE: f32 = 0.2;
}
pub mod hatches {
    /// How many of the thin places are under a hatch, where there is a wall for its lever.
    pub const SHARE: f32 = 0.35;
}
pub mod carts {
    /// How many of the rooms with a slope for one have a cart. How long that slope is, at least and at most, and how far it falls.
    pub const SHARE: f32 = 0.5;
    pub const SHORTEST: i32 = 4;
    pub const LONGEST: i32 = 12;
    pub const FALLS: f32 = 0.5;
    /// The highest step a wheel goes over, and how far from where somebody arrives.
    pub const WHEELS_OVER: f32 = 0.35;
    pub const FROM_START: f32 = 5.;
    /// Tiles a second it is given by whoever sends it off, what its axles take of that in a second, and the most it reaches.
    pub const PUSHED: f32 = 0.8;
    pub const DRAGS: f32 = 0.45;
    pub const FASTEST: f32 = 9.;
    /// Where it would go slower than this, in its square, it may as well stand still.
    pub const SLOWEST: f32 = 0.3;
    /// How fast it has to be to hurt, how near to its front, how much, how much of its way it keeps, and beats until it can again.
    pub const STRIKES: f32 = 1.5;
    pub const WIDE: f32 = 0.62;
    pub const HURTS: i32 = 4;
    pub const KEEPS: f32 = 0.75;
    pub const AGAIN: i32 = 20;
    /// From its middle to its front.
    pub const HALF: f32 = 0.45;
}
pub mod grates {
    /// How high the foot of a grate hangs, so that its points are seen under the lintel, and where it is held up by whoever is under it.
    pub const UP: f32 = 2.2;
    pub const CAUGHT: f32 = 1.75;
    /// How near the middle of a tile of the doorway it strikes somebody.
    pub const UNDER: f32 = 0.51;
    /// Tiles from a door to the cleat beside it, and from its middle to the room before it.
    pub const BESIDE: i32 = 3;
    pub const DEEP: i32 = 3;
    /// Nobody arrives before one. How many of the doors have one, where there is a wall for the rope.
    pub const FROM_START: f32 = 6.;
    pub const SHARE: f32 = 0.18;
}
pub mod ropes {
    /// How far under the roof a rope runs, and out from the wall where it comes down.
    pub const UNDER_ROOF: f32 = 0.10;
    pub const OUT: f32 = 0.05;
    /// Half of the short length before the wall.
    pub const SHORT: f32 = 0.24;
    /// How far up the wall the rope on a cleat goes by itself, and from where on there is nothing else beside it.
    pub const CLEAT_TOP: f32 = 2.95;
    pub const OVER_CLEAT: f32 = 1.45;
    /// How near a line of sight has to come to one: a blade is long, and a ball is not.
    pub const BLADE: f32 = 0.35;
    pub const BALL: f32 = 0.09;
}
pub mod machines {
    /// Seconds that a small bell swings after it was pulled, and how far off a plate it may hang, in tiles of chain.
    pub const SWINGS: f32 = 1.4;
    pub const CHIMES_OFF: f32 = 9.;
    /// How often it is looked at what lies on a plate, in beats, and how long one takes to come up again.
    pub const LOOKS: u32 = 8;
    pub const RISES: f32 = 0.3;
    /// Seconds to draw a bow, and how often its weight can do that on its way down.
    pub const DRAW_SECS: f32 = 1.4;
    pub const WINDS: f32 = 4.;
    /// The share of a weight that still draws, of a string that still holds, and of a link that hands on a pull.
    pub const DRAWS_WITH: f32 = 0.6;
    pub const STRUNG: f32 = 0.55;
    pub const LINK: f32 = 0.34;
    /// The share of an arm or of a wheel that a hand can still work.
    pub const GRIP: f32 = 0.5;
    /// How high in a tile of chain the links begin.
    pub const GROOVE: f32 = 0.018;
    /// Where on its tile a bow hangs, how far beside it its weight does, how far both must be from what else hangs there, how high the
    /// room must be, how far up or down the ground may go between, and how many tiles of chain there are at most.
    pub const HUNG: f32 = 0.48;
    pub const BESIDE: f32 = 0.42;
    pub const APART: f32 = 0.95;
    pub const HEADROOM: f32 = 1.9;
    pub const UNEVEN: f32 = 0.3;
    pub const CHAIN: i32 = 16;
    /// Parts that a pull goes through at the most.
    pub const HOPS: usize = 40;
    /// How far a plate is moved that no wall can shoot at, and how far it stays from where one comes in.
    pub const MOVES: i32 = 4;
    pub const FROM_START: f32 = 4.;
    /// How far from a frame of spikes its weight may hang, in steps.
    pub const FRAMES_OFF: f32 = 8.;
    /// How far a lever stands from the gate it is for, at least, at most and best; how much room there is round it; how near the wall it
    /// stands; and how long it takes to go over.
    pub const LEVER_OFF: (f32, f32) = (3., 9.);
    pub const LEVER_BEST: f32 = 5.5;
    pub const LEVER_ROOM: f32 = 0.95;
    pub const LEVER_BACK: f32 = 0.2;
    pub const LEVER_SECS: f32 = 0.3;
    /// From how far off a dart on the floor is laid in.
    pub const PICKS_UP: f32 = 1.3;
}
/// What one does for another: see `crate::aid`.
pub mod aid {
    /// What a gem laid in a wound comes to. A life is 100.
    pub const GEM_WORTH: f32 = 50.;
}
/// Somebody else who goes down, as they look: see `crate::seen`.
pub mod seen {
    use gem_matter::along::Where::{self, Arm, Finger};
    /// Seconds from standing to lying; and those a gun kicks for.
    pub const FALLS: f32 = 0.7;
    pub const KICKS: f32 = 0.35;
    /// Glass with nothing burning behind it.
    pub const SOOT: [u8; 3] = [34, 30, 38];
    /// What lies on somebody goes in so many steps, and nothing is drawn again in between.
    pub const EIGHTHS: f32 = 8.;
    /// What lost hearts leave on the arms, and from what share of all hearts lost on: on the right arm or the left; where on it; half as
    /// long and half as wide, in tiles; and how it leans, in turns.
    pub type Place = (bool, f32, Where, [f32; 2], f32);
    pub const CUTS: &[Place] = &[
        (true, 0.10, Arm(0.80, 0.66), [0.042, 0.012], 0.06), (false, 0.10, Arm(0.72, -0.07), [0.042, 0.012], -0.10),
        (true, 0.35, Finger(4, 0.62, 0.78), [0.024, 0.011], 0.08), (false, 0.35, Arm(1.15, -0.15), [0.060, 0.013], 0.07),
        (true, 0.45, Arm(1.14, 0.42), [0.056, 0.013], 0.06), (true, 0.70, Arm(0.70, 0.60), [0.036, 0.012], 0.17),
        (false, 0.80, Arm(0.86, 0.06), [0.036, 0.012], 0.14),
    ];
    pub const SCRAPES: &[Place] = &[
        (true, 0.10, Finger(1, 0.27, 0.04), [0.012, 0.009], 0.), (true, 0.20, Finger(2, 0.25, 0.06), [0.011, 0.009], 0.),
        (false, 0.20, Arm(0.57, -0.05), [0.018, 0.016], 0.), (true, 0.30, Finger(0, 0.28, 0.08), [0.012, 0.009], 0.),
        (true, 0.30, Finger(1, 0.91, 0.), [0.015, 0.012], 0.), (false, 0.45, Finger(1, 0.91, 0.), [0.015, 0.012], 0.),
        (true, 0.55, Finger(3, 0.24, 0.05), [0.010, 0.008], 0.), (true, 0.55, Finger(0, 0.91, 0.), [0.015, 0.012], 0.),
        (false, 0.55, Finger(0, 0.91, 0.), [0.015, 0.012], 0.), (true, 0.60, Arm(1.24, 0.62), [0.052, 0.022], 0.05),
        (false, 0.70, Arm(1.32, 0.06), [0.052, 0.022], -0.05), (true, 0.80, Finger(2, 0.91, 0.), [0.014, 0.011], 0.),
    ];
    pub const BRUISES: &[Place] = &[
        (false, 0.30, Arm(0.86, -0.18), [0.028, 0.026], 0.), (true, 0.35, Arm(0.90, 0.58), [0.028, 0.026], 0.),
        (false, 0.45, Arm(1.36, -0.22), [0.050, 0.040], 0.), (true, 0.55, Arm(1.28, 0.30), [0.050, 0.040], 0.),
        (true, 0.80, Arm(0.72, 0.72), [0.026, 0.022], 0.), (false, 0.85, Arm(0.66, 0.07), [0.024, 0.020], 0.),
    ];
    /// Each begins this much of its size and is all there once so much more of the hearts is gone; and on a body of grains none is thinner than so much of one.
    pub const BEGINS: f32 = 0.8;
    pub const GROWS: f32 = 0.5;
    pub const THIN: f32 = 0.75;
    /// A cut is open for so much of its length and width, with the blood about it.
    pub const OPEN: [f32; 2] = [0.85, 0.4];
    /// And it is in its own shade: so bright is the flesh in it.
    pub const DEEP: f32 = 0.6;
    /// How much of the blood, of what is under the skin and of a bruise is seen there; and how dark blood is under the skin.
    pub const BLOODY: f32 = 0.6;
    pub const SCRAPED: f32 = 0.4;
    pub const BRUISED: f32 = 0.7;
    pub const UNDER: f32 = 0.5;
    /// Poison: so many of 256 grains for each eighth of it, and how violet those are. As `grain.wgsl` has it for whoever is looked at.
    pub const SICKENS: u32 = 21;
    pub const VIOLET: f32 = 0.65;
    /// Which patches it takes, among those that soot and rime take.
    pub const VIOLET_FROM: u32 = 41;
    /// With less than this of what is worn on an arm there is no glove to it; and how much darker and lighter than the whole a place of one is.
    pub const GLOVE_HOLDS: f32 = 0.5;
    pub const GLOVE_LIGHT: (f32, f32) = (0.6, 1.3);
    /// A hard glove is of rings, and the shade between them makes it so much of the light of the plates.
    pub const RINGS: f32 = 0.5;
    /// How wet wading makes somebody, of 1, which is no higher than the knee; and seconds in the hardest rain until they are wet through.
    pub const WADED_WET: f32 = 0.28;
    pub const RAINED: f32 = 10.;
    /// How high the arms are, of somebody's own height; and how the wet goes down from the top as they dry, as `grain.wgsl` has it: so
    /// many times their height for all of it, and how sharp its edge is.
    pub const ARM_HIGH: f32 = 0.5;
    pub const DRIES_FROM: (f32, f32) = (1.7, 3.);
}
/// Several players in one world.
pub mod party {
    /// How far from the courtyard socket its crystal can be reached, in tiles.
    pub const SOCKET_REACH: f32 = 2.;
    /// Reach for asking for a find or handing it to somebody, in tiles.
    pub const SHARE_AT: f32 = 2.45;
    /// How long a hand stays out, in seconds.
    pub const SHARE_FOR: f32 = 12.;
    /// How near each delver must stand to the tally stone, in tiles.
    pub const BARTER_AT: f32 = 1.65;
    /// Seconds to read an offer before it falls away.
    pub const BARTER_FOR: f32 = 25.;
    /// How near the stair everybody who stands has to be before the party goes down.
    pub const WAITS: f32 = 4.;
    /// Steps between two looks round for somebody else to be after.
    pub const LOOKS: u32 = 6;
    /// Somebody it does not notice counts as so many times as far away; the one it is after already as so much nearer.
    pub const UNSEEN: f32 = 4.;
    pub const KEEPS_TO: f32 = 0.7;
    /// Whoever strikes it has its mind for so many seconds.
    pub const GRUDGE: f32 = 3.;
    /// Friends who stand nearer than this drift apart, each so many tiles a second. It is far less than anybody walks, so whoever
    /// wants past somebody in a doorway gets past: nobody can shut a friend in.
    pub const APART: f32 = 0.8;
    pub const DRIFTS: f32 = 0.8;
}

/// Rock that falling water strikes: see `drench`.
pub mod drench {
    /// Cells to a tile of it across, and how many from the foot of a fall to its lip.
    pub const COLS: usize = 2;
    pub const ROWS: usize = 8;
    /// How wet a tile of water makes a cell, what share of that runs down in a second, and in how many seconds all of it dries.
    pub const DRINKS: f32 = 12.;
    pub const RUNS: f32 = 0.8;
    pub const DRIES: f32 = 25.;
    /// What share of what goes over clings to the rock, and how wet that has made it all the way down in the end.
    pub const CLINGS: f32 = 0.03;
    pub const CLUNG: f32 = 0.8;
    /// And of that, what gets half a tile further to the side.
    pub const CREEPS: f32 = 0.35;
    /// How often that is asked, in steps, and how many tiles of rock are kept.
    pub const EVERY: u32 = 12;
    pub const SIDES: usize = 160;
}
/// The surface of the water round a fall (`crate::swell`).
pub mod swell {
    /// So many tiles round where water comes down it is kept, and round whoever is there; laid out anew when they have gone so far.
    pub const AROUND: i32 = 8;
    pub const ROUND_ONE: i32 = 14;
    pub const MOVES_ON: i32 = 4;
    /// A step in the water so high keeps waves back.
    pub const STEPS: f32 = 0.12;
    /// By the square of how fast it runs, in tiles a second: what counts as standing; from what on it takes air in, and how much; and
    /// the most that counts for its eddies, how much they stir, and to how many cells there is one each time.
    pub const STILL: f32 = 0.01;
    pub const AIRS_FROM: f32 = 2.2;
    pub const AIRS: f32 = 0.12;
    pub const FASTEST: f32 = 4.;
    pub const STIRS: f32 = 0.35;
    pub const EDDIES: usize = 48;
    /// How hard it heaps up against what is in its way, for its speed.
    pub const HEAPS: f32 = 0.5;
    /// And how much air it takes in there.
    pub const BREAKS: f32 = 0.35;
    /// How hard a neighbour pulls, in cells and seconds: the root of it is how fast a wave runs. And how the whole of it settles, and dies.
    pub const STIFF: f32 = 80.;
    pub const LEVELS: f32 = 0.4;
    pub const DIES: f32 = 0.5;
    pub const HIGHEST: f32 = 0.3;
    /// What comes down moves the surface so much for its weight and speed, never more than that at once.
    pub const PRESSED: f32 = 0.3;
    pub const MOST_V: f32 = 1.6;
    /// Air that goes into it, for its weight and the square of its speed.
    pub const AIRED: f32 = 0.02;
    /// Whoever wades heaps it up before them in a step, for their speed, and leaves foam.
    pub const WADES: f32 = 0.09;
    pub const WADES_FOAM: f32 = 0.012;
    /// Foam moves every so many steps, is gone in about so many seconds, and spreads to each side by so much of it in one.
    pub const FOAM_EVERY: u32 = 2;
    pub const BURSTS: f32 = 3.5;
    pub const SPREADS: f32 = 0.25;
    /// The same where there is nothing but foam.
    pub const CROWDS: f32 = 4.;
    /// From further off than that nobody sees it move.
    pub const SEEN: f32 = 24.;
    /// So often it is asked anew which way the water goes.
    pub const LAID_EVERY: u32 = 120;
}
/// Falling water in lumps. See `spate`.
pub mod spate {
    /// Lumps that one tile's width of a fall lets go of in a second, side by side in so many strands; and the least there is in one, in tiles of water.
    pub const RATE: f32 = 30.;
    pub const STRANDS: u32 = 5;
    pub const LEAST: f32 = 0.004;
    /// How many there are at the most, and how many lips.
    pub const MOST: usize = 2600;
    pub const LIPS: usize = 96;
    /// Tiles a second, more in each second.
    pub const FALLS_BY: f32 = 14.;
    /// Seconds in which it swells to what comes, and runs dry when nothing does. What gathers behind a dam, in seconds of what came; how long that takes to go, and how much more than usual comes then at the most.
    pub const COMES: f32 = 0.5;
    pub const EBBS: f32 = 2.2;
    pub const HOLDS: f32 = 6.;
    pub const SURGES: f32 = 2.5;
    pub const SURGE: f32 = 1.2;
    /// Steps it has been falling for when somebody first sees it.
    pub const WARMS: u32 = 150;
    /// How much of what is adrift at the lip shows in it.
    pub const TINTS: f32 = 1.5;
    /// So near to where it lands somebody is in its way. A thing that stands there is so high.
    pub const MEETS: f32 = 2.2;
    pub const THING: f32 = 0.9;
    /// Slower than this it stays on whatever it falls on and runs off it, so much faster each second. Else it breaks, and is thrown out and up with these shares of its speed.
    pub const CLINGS: f32 = 2.2;
    pub const RUNS_OFF: f32 = 26.;
    pub const BREAKS_OUT: f32 = 0.17;
    pub const BREAKS_UP: f32 = 0.16;
    /// From this speed on it throws up drops where it comes to water: such a share of it in so many drops, out and up with at most these shares of its speed.
    pub const THROWS_FROM: f32 = 3.;
    pub const THROWN: f32 = 0.24;
    pub const THROWS: usize = 4;
    pub const THROWN_OUT: f32 = 0.15;
    pub const THROWN_UP: f32 = 0.42;
    /// From so far over the ground of its tile it may touch water, or what rises from there.
    pub const NEARS: f32 = 3.2;
    /// The mark of the finest drops; how many of what lands gives some, and how much of it that is.
    pub const FINE: u8 = 200;
    pub const FINES: f32 = 0.08;
    pub const FINE_MUCH: f32 = 0.02;
    /// How soon they go as the wind goes, how fast they sink in tiles a second, and after about how many seconds they are gone.
    pub const HANGS: f32 = 2.2;
    pub const SINKS: f32 = 0.35;
    /// Each asks for the wind at one step in so many.
    pub const FEELS: u32 = 4;
    pub const DRIES: f32 = 3.5;
    /// How far round it a drop wets what it comes to; in frost it is rime, as much as grows elsewhere in so many seconds.
    pub const WETS: f32 = 0.45;
    pub const RIMES: f32 = 0.5;
    /// A flame under that heat loses so many seconds of its fuel in a second to each of them.
    pub const SMALL: f32 = 0.6;
    pub const COOLS: f32 = 4.;
    /// How far a tile of water that comes down at a tile a second shoves whoever is under it, and the fastest that goes. So many steps they are wet.
    pub const SHOVES: f32 = 0.07;
    pub const SHOVES_MOST: f32 = 1.8;
    pub const STAYS_WET: u32 = 20;
}

/// The lake survey starts on the south-west shore, and passes high ground by the cave.
pub mod east {
    /// Tiles free around a survey post.
    pub const CLEAR: f32 = 1.;
    /// Where the bank is sought, relative to the island in the lake.
    pub const BANK_WEST: f32 = 10.;
    pub const BANK_SOUTH: f32 = 6.;
    /// Closest and furthest useful dry trail distances to the cave mouth.
    pub const PASS_GAP: u16 = 3;
    pub const PASS_RANGE: u16 = 30;
    /// Half opened cracks are left out of the surveyed route.
    pub const ICE_CRACK: f32 = 0.5;
    /// Walking distance from the survey post to the first bank and from the far bank to the cave mouth.
    pub const BANK_TO_POST: u16 = 23;
    pub const BANK_TO_CAVE: u16 = 22;
    /// The shortest and longest line the villagers run over a stretch of lake, in tiles.
    pub const TOW_MIN: u16 = 5;
    pub const TOW_MAX: u16 = 28;
    /// A handline crosses a continuous deep stretch, with shallows to land in at either end.
    pub const TOW_DEEP: u16 = 5;
    /// Height above the lower anchor, and the reach of a swimmer's hand.
    pub const TOW_HIGH: f32 = 0.63;
    pub const TOW_GRAB: f32 = 0.67;
    /// Added swimming pace along the cord, and how fast a stroke draws the body back toward it.
    pub const TOW_GAIN: f32 = 1.05;
    pub const TOW_STEER: f32 = 1.9;
    /// Every third filed survey can be a swim if the line is working and the lake is open.
    pub const TOW_SURVEY_EVERY: u32 = 3;
}

/// The dry side adit of a surveyed foothill cave.
pub mod east_exit {
    /// Longest walk between the ends, and how many right-angle turns fit along it.
    pub const LIMIT: usize = 16;
    pub const TURNS: u8 = 2;
    /// Walks below the side of the crag, leaving this much room over somebody's head.
    pub const HEADROOM: f32 = 1.85;
    pub const LOW: f32 = -0.75;
    pub const GRADE: f32 = 0.32;
    /// Leave space between the inside junction and stair, and between the two cave mouths.
    pub const STAIR_CLEAR: u16 = 3;
    pub const MOUTH_CLEAR: i32 = 7;
    pub const LAND_CLEAR: f32 = 0.7;
}

/// Ice on falling water (`icefall.rs`): how fast it grows is the lake's.
pub mod icefall {
    /// Steps between two looks at one tile's width of a fall.
    pub const TURN: u32 = 30;
    /// So thick, in tiles, all of it is ice; and from this share on nobody gets through.
    pub const WHOLE: f32 = 0.5;
    pub const SHUTS: f32 = 0.6;
    /// How high a body is that wants through.
    pub const BODY: f32 = 1.6;
    /// Cells of it across a tile and down; how thick a step of one is, how many steps hold the next one, and how many close it.
    pub const ACROSS: usize = 4;
    pub const DOWN: usize = 12;
    pub const CELLS: usize = ACROSS * DOWN;
    pub const LAYER: f32 = 0.1;
    pub const HOLDS: u8 = 3;
    pub const COVERS: u8 = 5;
    /// How many tiles from the shore each tile of water a second that comes down counts for.
    pub const RUSHES: f32 = 18.;
    /// One icicle comes off for so much ice that goes; how many steps of a cell a blow takes for each tile it
    /// reaches round it, and how high over the foot.
    pub const SHEDS: f32 = 0.08;
    pub const BLOW: f32 = 26.;
    pub const HITS: f32 = 1.;
    /// How high over the foot of a fall they come from at the most, how far off somebody still sees them, and how many there are at once.
    pub const FROM: f32 = 7.;
    pub const SEEN: f32 = 26.;
    pub const LIE: usize = 8;
}
/// Ice on still water. See `lake`.
pub mod lake {
    /// Steps in which every tile of it has had its turn, and between two looks at who stands on it.
    pub const SHARE: usize = 240;
    pub const EVERY: u32 = 6;
    /// What a degree of frost adds in a second to the square of how thick it is, halved; what a warm degree takes off it; and the most there is, in tiles.
    pub const GROWS: f32 = 1e-4;
    pub const THAWS: f32 = 2.5e-4;
    pub const MOST: f32 = 0.9;
    /// How much longer it takes for each tile from the shore, for the water is deeper there.
    pub const KEEPS: f32 = 0.08;
    /// So thick it holds the water back, though not a foot for long; and below what it does not close all over.
    pub const SKIN: f32 = 0.06;
    pub const RAGGED: f32 = 0.12;
    /// How many days back the weather is gone through when somebody comes there, and in what steps, in seconds.
    pub const BACK: f64 = 3.;
    pub const LOOKS: f32 = 60.;
    /// From what share of what it carries on it is heard, and how far it cracks for as long as it still carries.
    pub const SINGS: f32 = 0.6;
    pub const HOLDS: f32 = 0.5;
    /// Seconds under just too much until it breaks, by how many times at most that goes faster, and how often it is heard before.
    pub const LASTS: f32 = 2.4;
    pub const HURRIES: f32 = 6.;
    pub const WARNS: f32 = 4.;
    /// Seconds of frost until a crack is ice again, how much of a crack runs on into the ice round it, how many cells across a piece
    /// is that it breaks into, and how much of that the gaps are where it is all but through.
    pub const HEALS: f32 = 60.;
    pub const SPREADS: f32 = 0.6;
    pub const FLOE: i32 = 5;
    pub const GAPES: f32 = 0.2;
    /// How thick, in tiles, it has to be for each tile a blow reaches round it to be no more than a crack.
    pub const STRUCK: f32 = 3.;
    /// Seconds until whoever went in has their feet again.
    pub const REELS: f32 = 0.6;
}

/// Where the floors lie under the country: see `crate::lie`. In cells of a quarter tile, but where it says otherwise.
pub mod lie {
    pub const CELLS: i32 = 4;
    /// How much ground there is at least between a ceiling and whatever is over it.
    pub const COVER: i32 = 8;
    /// No bed of the sea lies lower, and past the edge of the map all of it is as low. The sea is at least so deep, in tiles; and so deep
    /// is water of which nobody says more.
    pub const SEABED: i32 = -14;
    pub const LEAST: f32 = 0.25;
    pub const SHALLOW: f32 = 0.5;
    /// How far down somebody looks for something to stand on.
    pub const DEEP: i32 = 256;
    /// How many tiles the first floor may lie to the side of the gate, and how many dry tiles of it there should be under the yard.
    pub const MOVES: i32 = 4;
    pub const LANDS: usize = 9;
}

/// Snow under the feet and in the hands: see `drift`.
pub mod drift {
    /// What is lost of the pace in loose snow as deep as it lies, and how deep it may be, of that, before it tells.
    pub const DRAGS: f32 = 0.45;
    pub const ANKLE: f32 = 0.2;
    /// How far round a low blow digs, how much of what lies loose there flies and how fast, and how much it loosens what is packed.
    pub const SPADE: f32 = 0.45;
    pub const THROWN: f32 = 1.;
    pub const SPADE_FLINGS: f32 = 2.2;
    pub const LOOSENS: u8 = 60;
    /// Crumbs in a ball, from how far round they are scraped together, from how near, and the seconds until it is in the hand.
    pub const BALL: u32 = 8;
    pub const SCOOPS: f32 = 0.4;
    pub const ARM: f32 = 1.3;
    pub const PRESSED_IN: f32 = 0.5;
    /// How far off somebody still gets it, for how long that stops them, and from what girth on they do not care; how fast it flies apart.
    pub const NEAR: f32 = 0.4;
    pub const STINGS: f32 = 0.3;
    pub const HEAVY: f32 = 0.45;
    pub const SPLASHES: f32 = 1.6;
    /// How near its middle something is in a tub, and how high its rim is.
    pub const TUB: f32 = 0.45;
    pub const RIM: f32 = 0.6;
    /// From how deep it comes down off a roof on somebody it takes them with it; the seconds for each such depth, and the most.
    pub const BURIES: f32 = 0.4;
    pub const LONG: f32 = 1.5;
    pub const LONGEST: f32 = 2.5;
}

#[path = "rune_costs.rs"] pub mod runes;
#[path = "arms_costs.rs"] pub mod arms;

#[path = "make_costs.rs"] pub mod make;
pub mod loot {
    pub const POCKETS: usize = 8;
    pub const PRIZE_ROLLS: usize = 5;
    pub const CLAD: f32 = 0.22;
    pub const PICKUP: f32 = 0.065;
    pub const IRON: u16 = 80;
    pub const PRICE: f32 = 12.;
    pub const SALVAGE: u16 = 12;
    pub const PER_TIER: u16 = 4;
    pub const KICK: f32 = 0.7;
    pub const FLETCH: f32 = 0.018;
}

/// When the item takes effect and when the hands are free again, in steps.
pub mod item_use {
    pub const DRINK: (u8, u8) = (30, 43);
    pub const READ: (u8, u8) = (25, 38);
    pub const SET: (u8, u8) = (16, 29);
    pub const LIGHT: (u8, u8) = (20, 32);
    pub const THROW: (u8, u8) = (15, 26);
    pub const PACE: f32 = 0.65;
}

/// Body clearance, launch and movement rates. Distances are in tiles and times in seconds.
pub mod traversal {
    /// Down far enough to see the boots without turning the camera over.
    pub const LOOK_DOWN: f32 = -1.48;
    pub const LEAP: f32 = 4.65;
    pub const LOW_LEAP: f32 = 0.79;
    pub const BUFFER: f32 = 0.12;
    pub const GRACE: f32 = 0.08;
    pub const STEP_EPSILON: f32 = 0.015;
    pub const AXIS: f32 = 0.1;
    pub const FOLD: f32 = 0.52;
    pub const FOLD_TIME: f32 = 0.13;
    pub const LOW_GAIT: f32 = 0.53;
    pub const LOW_HUSH: f32 = 0.38;
    pub const SLIDE_FROM: f32 = 3.2;
    pub const SLIDE_END: f32 = 1.25;
    pub const SLIDE_TRIP: f32 = 0.44;
    pub const SLIDE_CONTACT: f32 = 0.48;
    pub const SLIDE_DRAG: f32 = 5.2;
    pub const SLIDE_STEER: f32 = 1.35;
    pub const HAUL_REACH: f32 = 0.84;
    pub const HAUL_HIGH: f32 = 1.10;
    pub const HAUL_SPEED: f32 = 2.8;
    pub const HAND_GRIP: f32 = 0.3;
    pub const ROPE_REACH: f32 = 0.68;
    pub const ROPE_HAND: f32 = 0.92;
    pub const ROPE_HALF: f32 = 0.5;
    pub const ROPE_SPEED: f32 = 1.55;
    pub const LAKE_DEPTH: f32 = 1.8;
    pub const SWIM_DEPTH: f32 = 0.68;
    pub const SWIM_SPEED: f32 = 2.55;
    pub const CURRENT_SHARE: f32 = 0.62;
    pub const SURFACE_TIME: f32 = 0.42;
    pub const SWIM_BANK: f32 = 0.38;
    pub const SWIM_GRIP: f32 = 0.45;
    pub const STROKE: f32 = 2.0;
    pub const FLOAT: f32 = 0.86;
    pub const SINK: f32 = 0.48;
    pub const DIVE_FROM: f32 = 0.25;
    pub const AIR_KICK_WINDUP: f32 = 0.085;
    pub const AIR_KICK_SPEED: f32 = 7.3;
    pub const AIR_KICK_RISE: f32 = 3.2;
    pub const AIR_KICK_REACH: f32 = 1.62;
}

/// What kind of hill a run goes down into: see `crate::hill`.
pub mod hill {
    use crate::hill::Lean;
    /// How often it has some of everything and not much of anything.
    pub const PLAIN: f32 = 0.3;
    /// In the order of `Hill::ALL`. A wet one is not hot, and the other way about.
    pub const LEAN: [Lean; 6] = [
        Lean { pond: 1., run: 1., hearth: 1., lodes: 0, wells: 0, caves: 0, dug: 0.2 },
        Lean { pond: 1.5, run: 1.6, hearth: 0.6, lodes: 0, wells: 0, caves: 0, dug: 0.2 },
        Lean { pond: 0.6, run: 0.6, hearth: 1.5, lodes: 0, wells: 0, caves: 0, dug: 0.2 },
        Lean { pond: 0.8, run: 0.9, hearth: 1., lodes: 2, wells: 0, caves: 0, dug: 0.2 },
        Lean { pond: 1., run: 1., hearth: 0.8, lodes: 0, wells: 0, caves: 2, dug: 0.65 },
        Lean { pond: 1., run: 1., hearth: 1., lodes: 0, wells: 2, caves: 0, dug: 0.2 },
    ];
    /// How much wider the limestone passages are per extra cave, and how rich the upper rock has to be to show iron.
    pub const WIDER: i32 = 30;
    pub const IRON: f32 = 0.9;
    /// Where what came out of it lies in the yard, beside the way to the gate, and how much of it, in full cells.
    pub const HEAP: (f32, f32) = (53.2, 48.5);
    pub const HEAPED: f32 = 9.;
}

/// Several places awake at once: see `crate::links`.
pub mod links {
    /// Where somebody is who is nowhere: in the rim of the floor, which nobody sees through.
    pub const NOWHERE: (f32, f32) = (0.5, 0.5);
    /// The lab's two rooms: how thick the stone is between them, and how far under that a hole seems to go to whoever falls into it.
    pub const SLAB: f32 = 1.;
    pub const WELL: f32 = 2.6;
    /// How high the opening in the lower room's ceiling goes on over the upper one's floor.
    pub const OPEN: f32 = 3.;
    /// The one from the yard down: so many tiles, and how far under it the first ledge is, and each of the others under the one before. A fall
    /// of three tiles and a half costs nothing.
    pub const SHAFT: (i32, i32) = (2, 2);
    /// What fell out of a hollow lies under it: so many tiles full at the most, and nowhere deeper than so many when it is laid.
    pub const SPILT: f32 = 8.;
    /// Whoever is after somebody jumps after them from as far as this.
    pub const AFTER: f32 = 12.;
    /// And from so near they do not stop at the edge.
    pub const JUMPS: f32 = 1.3;
    pub const HEAPED: f32 = 2.;
    /// So near a hole, in tiles, the place behind it goes on. How much farther a noise has gone when it is through, and from how far
    /// behind it one hears what happens there.
    pub const NEAR: f32 = 14.;
    pub const THROUGH: f32 = 3.;
    pub const HEARD: f32 = 12.;
    pub const LEDGES: (f32, f32) = (2.5, 3.5);
    /// The hole: its west and north tile, and how wide and long it is.
    pub const HOLE: (i32, i32, i32, i32) = (9, 6, 2, 2);
}

/// The ground over a room: see `core::beds`. Whole numbers all of them, for it has to come out the same everywhere.
pub mod beds {
    use gem_matter::Stuff;
    /// What a kind of ground weighs, bears and does. These are the numbers of a kind that has grown where it lies and was never
    /// moved: whatever was dug spans two to three times less.
    pub struct Row { /// What a tile of it weighs, where one of stone is 4096.
        pub weighs: i32, /// How thick one bed of it is, in 64ths of a tile.
        pub bed: i32, /// The width at which a full bed bears just itself, in 64ths of a tile. None at all: it runs.
        pub spans: i32, /// How steeply it lies in a heap, in 16ths of a tile for a tile.
        pub rests: i32, /// How much of it lies there for every 16 that came down.
        pub swells: i32, /// Seconds a bed goes on for that is asked for twice what it bears.
        pub lasts: i32, /// How much of it runs out of a tile in a step, in 64ths of a tile.
        pub runs: i32, /// It carries itself, dry, where it is at least a third as thick as it is far to what holds it.
        pub vaults: bool, /// What it is to a hand, a foot or a fire, and its colour.
        pub stuff: Stuff, pub rgb: [u8; 3], /// What it is in a heap once it is down.
        pub heaps: Stuff }
    /// In the order of `Ground`: turf, earth, sand, gravel, clay, chalk, flint, limestone, sandstone, slate, coal, granite, and what is full of water.
    pub static ROWS: [Row; 13] = [
        Row { weighs: 3000, bed: 16, spans: 160, rests: 16, swells: 20, lasts: 5, runs: 0, vaults: false, stuff: Stuff::Earth, rgb: [72, 78, 40], heaps: Stuff::Earth },
        Row { weighs: 3280, bed: 32, spans: 128, rests: 14, swells: 19, lasts: 4, runs: 0, vaults: false, stuff: Stuff::Earth, rgb: [84, 62, 42], heaps: Stuff::Earth },
        Row { weighs: 3280, bed: 16, spans: 0, rests: 10, swells: 16, lasts: 0, runs: 3, vaults: false, stuff: Stuff::Sand, rgb: [166, 146, 110], heaps: Stuff::Sand },
        Row { weighs: 3480, bed: 16, spans: 0, rests: 12, swells: 17, lasts: 0, runs: 3, vaults: false, stuff: Stuff::Gravel, rgb: [124, 116, 106], heaps: Stuff::Gravel },
        Row { weighs: 3280, bed: 64, spans: 192, rests: 14, swells: 19, lasts: 12, runs: 0, vaults: false, stuff: Stuff::Clay, rgb: [138, 98, 78], heaps: Stuff::Clay },
        Row { weighs: 3200, bed: 48, spans: 448, rests: 16, swells: 22, lasts: 6, runs: 0, vaults: true, stuff: Stuff::Lime, rgb: [206, 202, 186], heaps: Stuff::Gravel },
        Row { weighs: 4096, bed: 16, spans: 256, rests: 18, swells: 24, lasts: 3, runs: 0, vaults: false, stuff: Stuff::Flint, rgb: [62, 60, 66], heaps: Stuff::Gravel },
        Row { weighs: 4000, bed: 96, spans: 832, rests: 20, swells: 24, lasts: 10, runs: 0, vaults: true, stuff: Stuff::Limestone, rgb: [168, 160, 140], heaps: Stuff::Gravel },
        Row { weighs: 3700, bed: 96, spans: 704, rests: 18, swells: 23, lasts: 8, runs: 0, vaults: true, stuff: Stuff::Sandstone, rgb: [164, 124, 86], heaps: Stuff::Sand },
        Row { weighs: 4000, bed: 24, spans: 320, rests: 16, swells: 22, lasts: 3, runs: 0, vaults: false, stuff: Stuff::Slate, rgb: [66, 74, 88], heaps: Stuff::Gravel },
        Row { weighs: 2200, bed: 32, spans: 256, rests: 16, swells: 22, lasts: 4, runs: 0, vaults: false, stuff: Stuff::Coal, rgb: [34, 32, 36], heaps: Stuff::Coal },
        Row { weighs: 4096, bed: 128, spans: 896, rests: 20, swells: 24, lasts: 10, runs: 0, vaults: true, stuff: Stuff::Granite, rgb: [104, 102, 108], heaps: Stuff::Gravel },
        Row { weighs: 4096, bed: 16, spans: 0, rests: 1, swells: 16, lasts: 0, runs: 5, vaults: false, stuff: Stuff::Sand, rgb: [122, 108, 80], heaps: Stuff::Sand },
    ];
    /// From how wet on sand and gravel run as water does, of 255.
    pub const FULL_OF_WATER: u8 = 200;
    /// What spans less than this goes down with what it lay on, in 64ths of a tile, and by how much between two looks.
    pub const SOFT: i32 = 192;
    pub const SINKS: i32 = 12;
    /// What a tile of water weighs, all of which stands on the first bed under it that is tight; and how far under it that may be.
    pub const WATER: i32 = 1638;
    pub const TIGHT: i32 = 64;
    /// How stiffly a piece is joined to what holds, where one piece to the next is 1.
    pub const HOLDS: i32 = 2;
    /// Rounds in a step, and at most when it is worked out where all of it ends up.
    pub const ROUNDS: usize = 6;
    pub const SETTLES: usize = 400;
    /// Steps a piece has to be asked too much before that counts, steps it warns at least, and at most on top of that.
    pub const FINDS: i32 = 18;
    pub const WARNS: i32 = 90;
    pub const SLOWEST: i32 = 900;
    /// So many beds let go in a step, and so many lumps are in the air; the quarters of one let go within so many steps.
    pub const FALL: usize = 3;
    pub const FALLING: usize = 24;
    pub const APART: i32 = 14;
    /// How much faster a lump falls with every step, in 4096ths of a tile.
    pub const PULL: i32 = 16;
    /// What runs through one hole in a step, in quarter tiles a 64th high: twelve tiles in a second. For so many steps after, it is seen to run.
    pub const FLOW: i32 = 204;
    pub const RUNS_ON: i32 = 12;
    /// Steps between two looks at the heaps, and for how many none of them must have moved before all of it lies still.
    pub const SLIDES: u32 = 6;
    pub const CALM: i32 = 30;
    /// What a blast shakes into it and the most there can be, in hundredths of what it bears; and steps until one of those is gone.
    pub const SHAKES: i32 = 25;
    pub const SHAKEN: i32 = 25;
    pub const CALMS: u32 = 4;
    /// How thick the built roof is under it, and how far round a room the ground is known.
    pub const ROOF: i32 = 16;
    pub const BESIDE: i32 = 6;
    /// Steps between crumbs while it warns, and how many fly when it goes.
    pub const TRICKLE: u32 = 4;
    pub const CRUMBS: usize = 8;
    /// How many fly up where it comes down as it pours, each time.
    pub const DUSTS: usize = 2;
    /// No ground is higher or lower than this, in 64ths of a tile.
    pub const HIGHEST: i32 = 8192;
}

/// The thin wall before a way that is hidden: see `crate::cracks`. Lengths are in grains.
pub mod cracks {
    /// How high a course is and how long a stone, from and to, and how far the furthest sits back.
    pub const COURSE: (i32, i32) = (5, 8);
    pub const LONG: (i32, i32) = (9, 17);
    pub const BACK: i32 = 2;
    /// Every so many steps something comes through one of its joints, so far from the player at most, in tiles: grains of ether, and dust.
    pub const EVERY: u32 = 75;
    pub const SEEPS_TO: f32 = 10.;
    pub const SEEPS: u32 = 5;
    pub const DUST: u32 = 3;
}

pub mod caldera {
    /// How many vents breathe for one rock.
    pub const VENTS: usize = 2;
    /// What it weeps from the start, in full cells.
    pub const WEEPS: f32 = 6.;
    /// The pressure it begins with, and what it gains in a second; and how many times that again for each vent that is stopped.
    pub const BEGINS: f32 = 0.3;
    pub const RISES: f32 = 0.02;
    pub const CHOKES: f32 = 2.;
    /// The share of it that one jet lets out. Above `HARD` a jet reaches further.
    pub const LETS: f32 = 0.16;
    pub const HARD: f32 = 0.7;
    /// Each vent in its turn: nothing, then a warning, then the jet. In seconds.
    pub const RESTS: f32 = 1.9;
    pub const WARNS: f32 = 1.1;
    pub const BLOWS: f32 = 1.;
    /// How often it bites a creature that is still on it, how far from its middle it reaches, and how fast it throws, in tiles.
    pub const BITES: f32 = 0.5;
    pub const WIDE: f32 = 0.55;
    pub const WIDER: f32 = 0.75;
    pub const THROWS: f32 = 5.;
    pub const LIFTS: f32 = 4.;
    /// Steps between looks at what lies on a vent; full cells of something wet that set what is in it, and of crust that hold it
    /// shut; and more grains than this of what is as hard as iron.
    pub const LOOKS: u32 = 15;
    pub const SOAKS: f32 = 1.2;
    pub const PLUGS: f32 = 2.;
    pub const HOLDS: u32 = 90;
    /// What one of damage adds to the pressure, for as long as the vents take to let it out again.
    pub const STRAINS: f32 = 0.04;
    /// How long the rock groans before it goes by itself, and how long the slag takes to come when it was broken.
    pub const GIVES: f32 = 4.;
    pub const SUDDEN: f32 = 1.;
    pub const CRUMBS: usize = 90;
    /// Full cells of slag for each tile it runs, how long they take to come, and in steps of how many.
    pub const RUNS: f32 = 14.;
    pub const RUNS_FOR: f32 = 3.;
    /// How far to the side of the middle one the other streams run; and full cells of anything on a tile that takes no more.
    pub const STREAMS: f32 = 0.6;
    pub const FULL: f32 = 12.;
    pub const FLOWS_EVERY: u32 = 6;
    /// Slag that is down to this has gone hard, before it is too thin to burn a foot; and the least there is of a crust.
    pub const SETS: f32 = 0.45;
    pub const CRUST: f32 = 0.5;
    /// From how far off the room is worth working out.
    pub const HEARD: f32 = 12.;
    /// Degrees the rock adds to the air beside it when it can bear no more, and how far that goes.
    pub const WARMS: f32 = 60.;
    pub const WARMS_FAR: f32 = 5.;
    /// How many cells must have set for each piece of glass there is.
    pub const GLASS_AT: [u32; 2] = [3, 24];
    pub const PICKS: f32 = 0.7;
}

/// Bats. See `life::roost`.
pub mod roost {
    /// How many hang together, and how far from the first of them.
    pub const IN_ONE: usize = 6;
    pub const SPREAD: f32 = 0.45;
    /// How high they hang; seconds from the first wing that stirs until the first is off; tiles in a second.
    pub const HANGS: f32 = 2.2;
    pub const STIRS: f32 = 1.2;
    pub const FLIES: f32 = 6.;
}

pub mod icehouse {
    /// Degrees that a block of ice takes off the air at arm's length, and how far that goes, in tiles.
    pub const COLD: f32 = 80.;
    pub const COLD_FAR: f32 = 6.;
    /// How many tiles of the tarn lie under ice, at least and at most; how far from a doorway, squared, and from a flame; and how far
    /// the furthest of them may be from a block, so that it stays frozen.
    pub const TARN: (usize, usize) = (4, 6);
    pub const TARN_DOOR2: i32 = 8;
    /// And from any door at all, through a wall or not, in tiles.
    pub const TARN_DOOR: f32 = 2.2;
    pub const TARN_FLAME: f32 = 2.6;
    pub const TARN_COLD: f32 = 3.3;
    /// How warm the coals beside the tarn have to be able to make it where the thing lies, in degrees.
    pub const OPENS: f32 = 15.;
    /// How many sleepers are held at most.
    pub const HELD: usize = 3;
    /// The ice on the dry floor, in full cells.
    pub const SLICK: f32 = 6.;
    /// Ice this many degrees under nothing bears all that ice ever does, which is 1. Standing still is so much of the load of a walk.
    pub const SOUND: f32 = 10.;
    pub const STANDS: f32 = 0.5;
    /// What the player weighs on it at a walk, and how much more in a whole suit of plates. Others weigh what their grains do: as
    /// much as so many of stone is 1.
    pub const PLAYER: f32 = 0.8;
    pub const PLATES: f32 = 0.6;
    pub const GRAINS: f32 = 1750.;
    /// How fast ice goes under too much, for each part of a load too many; the most in a second, for the player and for others; how
    /// much of the way it is when it creaks; and how fast it gets over it.
    pub const YIELDS: f32 = 4.;
    pub const YIELDS_MOST: (f32, f32) = (0.9, 2.2);
    pub const CREAKS: f32 = 0.3;
    pub const MENDS: f32 = 1.;
    /// How wide the hole is; how long whoever is in it flounders, and how long the cold stays with them, in seconds.
    pub const HOLE: f32 = 0.75;
    pub const FLOUNDERS: f32 = 3.5;
    pub const CHILLED: f32 = 5.;
    /// How long whoever was broken out of a block is brittle; and whoever was melted out of one is slow, and how slow that is.
    pub const BRITTLE: f32 = 3.;
    pub const SLOW: f32 = 8.;
    pub const PACE: f32 = 0.5;
    /// What a blast does to whoever is in the block it takes, brittle as they are.
    pub const BLAST: i32 = 3;
    /// Degrees a hot blade gives a block. A block is looked at once in so many steps. What it leaves on the floor, in full cells.
    pub const BLADE_WARMS: f32 = 18.;
    pub const EVERY: u32 = 15;
    pub const MELTS_TO: f32 = 5.;
    /// A blow chips the surface of the block: the most of it that one ball takes, and how much of any blow knocks against the rest.
    /// No single ball or stroke of a sword shears through every corner.
    pub const CHIP: f32 = 0.01;
    pub const IMPULSE: f32 = 0.1;
    /// Nothing is worked out for a room further off than this, in tiles.
    pub const NEAR: f32 = 10.;
}

pub mod gullet {
    /// How much of a blow reaches the heart through the cage of ribs.
    pub const YIELDS: f32 = 0.32;
    /// How many walls of it are flesh, and fewer than which are no room of it.
    pub const RINDS: usize = 6;
    pub const RINDS_LEAST: usize = 3;
    /// What lies about the heart, in full cells.
    pub const BILE: f32 = 2.;
    /// It lives while the player is this near its room, or in it.
    pub const LIVES: f32 = 10.;
    /// Seconds from one beat to the next, at peace and at worst.
    pub const BEAT: (f32, f32) = (1.5, 0.5);
    /// How much one wound vexes it, 0 to 1, and how long until it is over all of it.
    pub const VEXED: f32 = 0.2;
    pub const FORGIVES: f32 = 25.;
    /// How long it is left alone before it closes, the heart itself and all, and how many steps from one ring of grains to the next.
    pub const CLOSES_AFTER: f32 = 2.;
    pub const MENDS_AFTER: f32 = 5.;
    pub const RING_EVERY: u32 = 20;
    /// When one was cut right through: how long the wall is bare, and one grain in so many is where it starts again.
    pub const BARE: f32 = 5.;
    pub const STRANDS: usize = 60;
    /// Drops in a wound, the most there are ever to come, and how many fall at once, every so many steps.
    pub const BLEEDS: f32 = 26.;
    pub const BLEEDS_MOST: f32 = 60.;
    pub const DRIPS: usize = 3;
    pub const DRIPS_EVERY: u32 = 8;
    /// Cells of each that it will let lie in its room.
    pub const BLOOD_MOST: usize = 50;
    pub const BILE_MOST: usize = 36;
    /// Hurt once it is wary for so long, and only then is it a fight.
    pub const WARY: f32 = 7.;
    pub const ONE_BLOW: f32 = 0.3;
    /// Bile: how long it draws itself up, how long that is in the air, how far it is sent, how wide it comes down, how many drops
    /// that is, what it does to a creature, how soon there can be more, and how far off it is heard.
    pub const DRAWS: f32 = 0.9;
    pub const FLIES: f32 = 0.45;
    pub const FAR: f32 = 10.;
    pub const WIDE: f32 = 0.95;
    pub const DROPS: usize = 28;
    pub const EATS: i32 = 2;
    pub const AGAIN: f32 = 2.4;
    pub const HEARD: f32 = 10.;
    /// The door: how long it holds by itself, how long somebody leans on it before it gives, from how near, and how long it then
    /// stays open.
    pub const HOLDS: f32 = 12.;
    pub const LEANS: f32 = 1.2;
    pub const LEANS_FROM: f32 = 1.5;
    pub const GIVES: f32 = 4.;
    /// From how far off it takes what lies there, how much of a pool and how many grains are enough, and how long it is content.
    pub const TASTES: f32 = 2.6;
    pub const MEAL: f32 = 1.2;
    pub const MOUTHFUL: usize = 24;
    pub const CONTENT: f32 = 20.;
    /// Powder that somebody had on them.
    pub const HELD: i32 = 4;
}

pub mod adrift {
    /// How far from the stone down is another way, in tiles: about all of its room, so that what falls gets to a wall.
    pub const FAR: f32 = 9.;
    /// Tiles a second more every second, aside; and how much is left of what pulls down.
    pub const ASIDE: f32 = 11.;
    pub const DOWN: f32 = 0.35;
    /// What lies there goes on at so many tiles a second, and up a heap as steep as so many grains to an eighth of a tile.
    pub const SLIDES: f32 = 2.2;
    pub const STEEP: f32 = 2.;
    /// How far from the wall the first of them stops, in tiles.
    pub const SCATTERS: f32 = 0.7;
    /// The share of their own speed that walkers are carried.
    pub const LEAN: f32 = 0.22;
    /// Of the push of a blow, how much goes with the pull; and how near to whoever struck it brings anybody.
    pub const CARRIES: f32 = 0.6;
    pub const ARM: f32 = 0.95;
    /// Shots go in straight pieces so long, and turn so much on each for the pull there is.
    pub const PIECE: f32 = 0.25;
    pub const BENDS: f32 = 0.009;
    /// Harm that breaks the stone: seven blows of a sword, if it has not come apart before.
    pub const STANDS: u8 = 14;
    /// Radians a second that the stone comes round.
    pub const TURNS: f32 = 4.;
    /// Dust out of the air: at first, and then one in so many steps.
    pub const DUST_FIRST: u32 = 220;
    pub const DUST_EVERY: u32 = 3;
    pub const DUST: [[u8; 3]; 3] = [[196, 182, 160], [158, 146, 134], [226, 210, 184]];
    /// Furniture: the grains a broken piece leaves, the fewest it comes back from, after how long, how fast they come, and how long
    /// it waits for the last of them.
    pub const SPLINTERS: usize = 64;
    pub const FEWEST: usize = 16;
    pub const MENDS_AFTER: f32 = 7.;
    pub const COMES: f32 = 7.;
    pub const GIVES_UP: f32 = 5.;
    /// How far it is heard when the stone breaks and everything comes down.
    pub const FALLS_LOUD: f32 = 16.;
}

/// Timber for the signs at both of Bram's lamps, in loose grains.
pub mod road {
    pub const WOOD: u16 = 20;
    /// Height and radius of the lamplighter's pool of light, in tiles.
    pub const LIGHT_HEIGHT: f32 = 2.;
    pub const LIGHT_RADIUS: f32 = 7.;
    /// A closed shutter screens most of the spill behind the lantern.
    pub const SCREEN_RADIUS: f32 = 5.5;
    pub const SCREEN_REACH: f32 = 1.65;
}

pub mod worksite {
    /// Tiles either side of the cellar approach.
    pub const SEARCH: i32 = 12;
    /// Shortest and longest walks from the stair to a likely cart site, in tiles.
    pub const NEAR: u16 = 4;
    pub const FAR: u16 = 18;
    /// The difference in height from the cart to where a delver stands.
    pub const LEVEL: f32 = 0.36;
    /// Room to reach the wheels, in tiles.
    pub const CLEAR: f32 = 1.65;
}

pub mod brushwood {
    /// Clear ground around the fallen branches, in tiles.
    pub const CLEAR: f32 = 1.2;
}

pub mod shelter_sewing {
    /// Gathered leaf grains for one length of shelter cloth.
    pub const LEAF: u16 = 24;
    /// Cloth grains in one woven length.
    pub const CLOTH: u16 = 18;
    /// Plated places in the first quilt, before counting all the cloth that covers them.
    pub const QUILT_PLATES: u32 = 60;
    /// Up or down pitch from the screen's work surface.
    pub const LOOK_LEVEL: f32 = 0.35;
}

/// How much purchase a creature needs to turn, go, or commit its weight to a blow.
pub mod footing {
    /// A body that has fallen must have this much strength back before it can act.
    pub const CONTROL: f32 = 0.55;
    /// Below this share of an appendage, the ordinary outline can no longer be used to find the body.
    pub const OUTLINE: f32 = 0.8;
    /// Seconds to recover after losing the ground in the middle of a blow.
    pub const INTERRUPTED: f32 = 0.4;
    /// The least usable contact, as a share of a sound limb or head.
    pub const PURCHASE: f32 = 0.15;
    /// Maximum turn in radians a second, on the ground or on sound feet.
    pub const CRAWL_TURN: f32 = 2.4;
    pub const FOOT_TURN: f32 = 11.;
    /// The weakest a hold on the surface may be when steering or driving.
    pub const LEAST_GRIP: f32 = 0.16;
    /// A crawler's greatest speed in tiles a second, with both supports.
    pub const CRAWL_SPEED: f32 = 1.2;
    /// Acceleration in tiles a second squared, from a drag to a sound step.
    pub const DRAG_ACCEL: f32 = 3.5;
    pub const FOOT_ACCEL: f32 = 18.;
    /// A blow starts within this many radians of its intended direction.
    pub const FACES: f32 = 0.28;
    /// A low lunge takes this many seconds to cover its reach.
    pub const LOW_DASH: f32 = 0.55;
    /// Seconds to find footing after a Harrier hits the floor.
    pub const LANDED: f32 = 1.6;
    /// Air resistance on a falling Harrier's horizontal movement, per second.
    pub const AIR_DRAG: f32 = 4.5;
}

/// What creatures on foot can do to one another when there is too little room.
pub mod crowd {
    /// Clearance around the center when a body gives way, in tiles.
    pub const RADIUS: (f32, f32) = (0.13, 0.72);
    /// How far a body gives way per step, in tiles, and the added share of the distance a step came into it.
    pub const SEPARATE: f32 = 0.035;
    pub const YIELDS: f32 = 0.9;
    /// How far a neighbor can be brought into a solved contact, and how many times a chain can settle in one step.
    pub const CHAIN_MARGIN: f32 = 4. * SEPARATE;
    pub const CHAIN_PASSES: usize = 3;
    pub const COUPLED_PASSES: usize = 32;
    pub const SEAM: f32 = 1e-4;
    /// Extra reach for pairing bodies before they take their steps, in tiles per body.
    pub const TURN_NEAR: f32 = 0.35;
    /// Probe spacing for a moving part, bounded so a crowded room cannot make it arbitrarily expensive.
    pub const TURN_STEP: f32 = gem_matter::GRAIN / 4.;
    pub const TURN_PROBES: usize = 12;
    /// Budget for proving clearance of a fitted turn between its accepted endpoints.
    pub const REFIT_DEPTH: usize = 12;
    pub const REFIT_PROBES: usize = 64;
    pub const TURN_REFINE: usize = 4;
    /// Persistent pressure keeps distinct contact planes and shares a bounded correction over a few passes.
    pub const PRESS_FACES: usize = 3;
    pub const PRESS_PASSES: usize = 3;
    pub const SAME_FACE: f32 = 0.875;
    /// How much more a body holds its place when it has its feet under it.
    pub const BRACES: f32 = 1.5;
    /// Speed received that can take its balance, tiles a second, how long it reels, and the share used to drive a joint reaction.
    pub const REELS_AT: f32 = 2.7;
    pub const REELS_FOR: f32 = 0.25;
    pub const REELS_PUSH: f32 = 0.21;
}

/// How much room the actual grains of a creature need when it moves by a wall.
pub mod wall_pose {
    /// The largest room window whose tile faces are prepared for reuse, in tiles.
    pub const TILE_CACHE: i32 = 256;
    /// The share of a grain's width on one side of its center.
    pub const SKIN: f32 = 0.5;
    /// How far feet can settle into the floor without moving the whole pose.
    pub const SOLE: f32 = 0.05;
    /// Height and radius of the ordinary solid furniture proxy, in tiles.
    pub const FURNITURE: f32 = 0.8;
    pub const FURNITURE_W: f32 = 0.46;
    /// How far to look from the leaf for its doorway, in tiles.
    pub const DOOR_REACH: f32 = 3.4;
    /// How far an ordinary solid fixture can stretch out from its place, in tiles.
    pub const PROP_REACH: f32 = 2.5;
    /// The distance of a bar or grate from the doorway's middle, in tiles.
    pub const BAR_FACE: f32 = 0.2;
    /// The greatest distance between probes along a moving grain's path, in tiles.
    pub const SWEEP_STEP: f32 = gem_matter::GRAIN / 4.;
    pub const SWEEP_SPLIT: usize = 5;
    /// Room kept in view around a pose while it gives, and room left after giving.
    pub const FIT_MARGIN: f32 = 1.;
    pub const GAP: f32 = 0.001;
    pub const FITS: usize = 4;
    /// How many of the last fits are kept with all they were asked. A body beside something takes about five of them in a step.
    pub const FITS_KEPT: usize = 64;
    /// How far a delver shifts to one side to get past the edge of an open leaf, in tiles, and in how many tries that is looked for.
    /// As wide as they are: whoever makes for the middle of the tile that the leaf ends in gets round it.
    pub const EASES_PAST: f32 = 0.6;
    pub const EASE_TRIES: usize = 6;
    /// Whoever gets less than this share of a step forward has been stopped by the leaf.
    pub const STOPPED: f32 = 0.25;
    pub const BENDS: [f32; 5] = [0.12, 0.25, 0.5, 0.85, 1.25];
}

/// What rings when something is struck: see `bulk`.
pub mod bulk {
    /// The note of stone, against which every other stuff's stiffness is told.
    pub const STONE: f32 = 300.;
    /// How stiff what was quenched still is.
    pub const BRITTLE: f32 = 0.6;
    /// So few grains are no piece by themselves: they ring with what is round them.
    pub const LEAST: usize = 12;
    /// What is no harder than this takes the ring out of what it holds.
    pub const SOFT: f32 = 0.2;
    /// How far along it a piece comes down on: near an end of it.
    pub const LANDS: f32 = 0.08;
    /// So many are remembered until they are heard.
    pub const KEPT: usize = 64;
}
