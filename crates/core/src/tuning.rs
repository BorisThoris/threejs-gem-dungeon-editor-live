//! Every number the rules turn on. `tests/invariants.rs` holds these to the promises written beside them.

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
pub const CHARGES_START: i32 = 6;
pub const CHARGES_MAX: i32 = 24;
pub const CHARGES_PRICE: i32 = 1;
pub const CHARGES_BOX: i32 = 4;
pub const HURT_GRACE: f32 = 1.5;
pub const USE_REACH: f32 = 1.35;
pub const SHOVE_REACH: f32 = 2.1;
pub const SHOVE_ARC: f32 = 75.;
pub const SHOVE_WINDUP: f32 = 0.12;
pub const SHOVE_RECOVERY: f32 = 1.4;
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
    Band { name: "Dark", at: 0.01, sees: 6.5, buys: "Gem veins glint in the walls." },
    Band { name: "Lowered", at: 0., sees: 2.8, buys: "Cracked walls and veins show themselves." },
];
/// Index into BANDS.
pub fn band_for(oil: f32, up: bool) -> usize {
    if up { BANDS.iter().position(|b| oil >= b.at).unwrap_or(4) } else { 4 }
}

// --- Alarm and heat ---
pub const ALARM_MAX: f32 = 6.;
pub const ALARM_HUNTS: f32 = 3.;
pub fn heat_for(dwell: f32, alarm: f32, floor: u32) -> f32 {
    (dwell / 60. + alarm * 0.5) * 1.15f32.powi(floor as i32 - 1)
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
pub const WARDEN_REACH: f32 = 1.5;
pub const WARDEN_WINDUP: f32 = 0.5;
pub const WARDEN_SIGHT: f32 = 8.5;
pub const WARDEN_STAGGER: f32 = 3.5;
pub const WARDEN_RETURNS: f32 = 60.;
pub const HARRIER_HP: i32 = 6;
pub const HARRIER_SPEED: f32 = 7.;
pub const HARRIER_TOUCH: f32 = 0.8;
pub const BONE_HP: i32 = 4;
pub const BONE_SPEED: f32 = 3.6;
pub const BONE_REACH: f32 = 1.15;
pub const BONE_CLAWS: f32 = 0.8;
pub const BONE_WINDUP: f32 = 0.5;
/// Slower than a sprint and faster than a walk: catching it means running.
pub const THIEF_SPEED: f32 = 6.;
pub const REAPER_SPEED: f32 = 6.5;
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
pub const BOSS_PERIOD: f32 = 4.;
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
    /// Whoever has lost a leg: how far it leans, how far it pitches forward with neither, and how far down it comes.
    pub const LIMP_LEANS: f32 = 0.26;
    pub const CRAWL_LEANS: f32 = 0.9;
    pub const LEG_SINKS: f32 = 0.42;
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

/// Pools, and what they come out of. How each stuff behaves is in `gem_matter::bank`.
pub mod wet {
    /// Cells across a tile, how many may be wet at once, and how many one pour can look at.
    pub const CELLS: i32 = 4;
    pub const POOLS_MAX: usize = 4096;
    pub const REACHES: usize = 420;
    /// What one drop adds to a cell.
    pub const DROP: f32 = 0.10;
    /// Cells' worth of water that puts out a burning tile, and is gone in doing it.
    pub const QUENCHES: f32 = 0.8;
    /// Cells' worth in a barrel, and how much runs out of a hole in a second.
    pub const BARREL_HOLDS: f32 = 34.;
    pub const BARREL_RUNS: f32 = 6.;
    /// What a charge that runs through a pool does to whoever stands in it, and to whoever does so in iron.
    pub const ARC_HURTS: i32 = 1;
    pub const ARC_IRON: i32 = 3;
    /// How much of its footing a foot has on something slick, and how likely in a second a skeleton is to go over on it.
    pub const SLIDES: f32 = 0.16;
    pub const SLIPS: f32 = 0.7;
    /// The share of a piece of furniture that one of damage takes out, if it were made of nothing much; and what it needs to stand.
    pub const PROP_BITE: f32 = 0.16;
    pub const PROP_STANDS: f32 = 0.6;
    /// Fire goes one grain further in so many steps, and leaves nothing worth the name of what is down to this share.
    pub const PROP_BURNS: u32 = 14;
    pub const PROP_ASH: f32 = 0.2;
    /// So many grains will not carry a piece of furniture; and how it comes down when its feet are gone, tiles a second each second.
    pub const PROP_FOOT: u16 = 24;
    pub const PROP_FALLS: f32 = 6.;
}

/// How creatures make do with what is left of them. See `crate::minds` and `crate::salvage`.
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
    /// Those that carry it along: for how long, how near is a hit, and how long it lies open after.
    pub const DASH_S: f32 = 0.22;
    pub const DASH_TOUCH: f32 = 0.6;
    pub const DASH_SPENT: f32 = 1.2;
    /// With one arm a blow is so much slower to raise, and leaves it open so long.
    pub const ONE_ARM_SLOWER: f32 = 1.2;
    pub const ONE_ARM_SPENT: f32 = 1.05;
    /// How near a blind one must be to know by itself that you are there.
    pub const FEELS: f32 = 0.9;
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
    /// Furniture: from how far it is seen to have a club in it, from how near it is broken up, how long that takes, how long it
    /// tries to get there, how long until it looks again, and how many grains it takes.
    pub const CLUB_SEEN: f32 = 6.;
    pub const CLUB_REACH: f32 = 1.05;
    pub const WRENCHES: f32 = 0.8;
    pub const CLUB_TRIES: f32 = 4.;
    pub const CLUB_AGAIN: f32 = 6.;
    pub const CLUB_GRAINS: usize = 170;
    /// Less than this much of what its hand is made for is no weapon.
    pub const STUMP: f32 = 0.35;
    /// How long the weapon of one who is dead lies there whole for others to take.
    pub const LOOT_LASTS: f32 = 45.;
    /// How much of a blow plates on straps take, and how much more it does where they are gone.
    pub const PLATES_SPARE: f32 = 0.4;
    pub const OPEN_FEELS: f32 = 0.6;
    /// What the Warden's fist reaches.
    pub const WARDEN_FIST: f32 = 1.15;
}
