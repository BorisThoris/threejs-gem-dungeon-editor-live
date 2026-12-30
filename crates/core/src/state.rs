//! Everything a run is made of, as plain data. The simulation is the only writer; the renderer, the audio and the
//! interface read it between steps and drain `World::events`.
//!
//! World space: one unit is one tile. `x` runs east, `y` runs SOUTH, height `h` runs up. Angles are
//! `(dy).atan2(dx)` with y south, so 0 is east and PI/2 is south. Time is in seconds.

use crate::data::*;
use crate::map::{Floor, MobKind};
use crate::pack::{pack, pack_enum};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Act { #[default] Idle, Walk, Run, Attack, Kick, Hurt, Dead, Parry, Charge }
const ACTS: [Act; 9] = [Act::Idle, Act::Walk, Act::Run, Act::Attack, Act::Kick, Act::Hurt, Act::Dead, Act::Parry, Act::Charge];
impl crate::pack::Pack for Act {
    fn put(&self, out: &mut crate::pack::Out) { out.byte(*self as u8); }
    fn get(input: &mut crate::pack::In) -> Option<Self> { ACTS.get(input.byte()? as usize).copied() }
    // The two new poses use spare discriminants in the existing one-byte field.
    fn shape(s: &mut crate::pack::Shape) { s.named(concat!(module_path!(), "::Act Idle Walk Run Attack Kick Hurt Dead"), |_| {}); }
}

#[derive(Clone, Debug, Default)]
pub struct Player {
    /// Now, and one step ago. Draw at lerp(prev, now, alpha).
    pub x: f32, pub y: f32, pub px: f32, pub py: f32,
    /// Speed over the ground, in units a second. It builds and dies quickly, not at once.
    pub vx: f32, pub vy: f32,
    /// How high the feet are in the world, one step ago too, how fast that grows, and where they were when it was last asked.
    pub z: f32, pub pz: f32, pub vz: f32, pub stood: (f32, f32),
    pub face: f32, pub moving: bool, pub sprinting: bool,
    pub act: Act, /// Seconds since `act` began.
    pub act_t: f32, /// What their blow is doing. See `contact`.
    pub swing: crate::contact::Swing, /// World times when the next swing and the next kick are allowed.
    pub ready_at: f32, pub kick_at: f32, pub sent_by_friend: bool,
    pub weapon: Weapon, pub weapons: Vec<Weapon>,
    pub wield: crate::wield::Wield,
    pub lives: i32, pub max_lives: i32, /// World time until which nothing can hurt the player.
    pub safe_until: f32,
    pub gems: i32, pub keys: i32, pub kits: i32, /// Powder and ball for the guns.
    pub charges: i32, /// The substance itself, 0..=100. Loads an empty gun, feeds a dry lamp, and when full becomes a life.
    pub ether: f32, /// World time until which the blade is on fire.
    pub blade_lit_until: f32,
    pub oil: f32, pub lamp_up: bool, /// 0..1 while the lamp is being raised, 1 when it is up.
    pub raise: f32, /// How far the player's own lamp lights, with band, gloom and raising already counted.
    pub sees: f32,
    /// What is wearing out: edges, plates, the lantern's glass.
    pub gear: crate::gear::Gear,
    pub arms: crate::arsenal::Arms, pub loot: crate::loot::Loot,
    /// What is the matter with them, besides the hearts that are gone.
    pub wounds: crate::wounds::Wounds,
    /// What they are made of, where it is not flesh.
    pub limbs: crate::limbs::Limbs,
    /// What has been gathered to work with, and the power to hand.
    pub craft: crate::craft::Craft,
    /// The satchel. The first four are the belt.
    pub items: Vec<Item>, /// Places among them that were emptied, a bit each. See `satchel`.
    pub gaps: u32, pub slots: usize, pub known: Vec<Item>, pub relics: Vec<Relic>,
    pub swift_until: f32, pub mire_until: f32, pub gloom_until: f32,
    /// How much poison is in the blood, 0 for none: see `poison`.
    pub ill: f32, /// Balm that has gone towards the next life.
    pub mends: f32,
    /// Room index, or -1 in a passage.
    pub room: i32, /// 0..1: how lit the player is, and so how quickly they are seen.
    pub exposure: f32, /// Gems a door let them by without: the next one asks for them. See `crate::passage`.
    pub owed: i32,
    /// Seconds that something hungry has been in the hand without a bite. See `crate::uniques`.
    pub starved: f32,
    pub using: Option<crate::item_use::ItemUse>,
    pub motion: crate::traversal::Motion,
}
pack!(Player {
    x, y, px, py, vx, vy, z, pz, vz, stood, face, moving, sprinting, act, act_t, ready_at, kick_at, sent_by_friend, weapon, weapons, lives, max_lives, safe_until, gems, keys, kits, charges, ether,
    blade_lit_until, oil, lamp_up, raise, sees, gear, items, gaps, slots, known, relics, swift_until, mire_until, gloom_until, ill, mends, room, exposure, owed, craft, wounds, limbs, arms, loot, swing, wield,
} item_use { using } traversal { motion } gifts { starved });

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode { #[default] Idle, Wander, Seek, Chase, Windup, Attack, Stagger, Flee, Sleep, Rise, Away, Down, Kneel, Dead, Carry }
pack_enum!(Mode { Idle, Wander, Seek, Chase, Windup, Attack, Stagger, Flee, Sleep, Rise, Away, Down, Kneel, Dead, Carry });

#[derive(Clone, Debug)]
pub struct Mob {
    pub id: u32, pub kind: MobKind, pub x: f32, pub y: f32, pub px: f32, pub py: f32,
    /// Height off the ground, for things that fly.
    pub h: f32,
    /// As the player's: how high what it stands on is in the world, one step ago, and how fast that changes.
    pub z: f32, pub pz: f32, pub vz: f32, pub stood: (f32, f32),
    pub face: f32, pub mode: Mode, /// Seconds since `mode` began.
    pub t: f32,
    pub hp: i32, pub max_hp: i32, pub moving: bool, /// World time until which it flashes from a blow.
    pub hurt_until: f32, pub room: i32, pub gone: bool,
    /// Kind-specific. Sentry: beam angle. Toad: 1 when under. Bats: 0 roosting, 0..1 stirring, 1 flying. Reaper: seconds it has been looked at.
    /// Courtyard folk: world time until they return if dead, or until their anger wears off if alive.
    pub v: f32, /// It died in its armour, and is in it still. See `Mob::figure`.
    pub clad: bool,
    /// The grains it is holding, and what it was doing before this and how far through that it got. See `ether`.
    pub body: crate::ether::Body, pub was: (gem_matter::Act, f32), /// Seconds since it stopped doing that.
    pub since: f32,
    // --- the simulation's own business ---
    pub tx: f32, pub ty: f32, pub timer: f32, pub wounds: i32, pub flag: bool, pub wits: crate::minds::Wits,
    /// Grains it has eaten or is carrying, whose they are until it lets them fall; and 0 to 1, how much light.
    pub maw: Vec<crate::ether::Grain>, pub fed: f32,
    /// What it holds in front of itself.
    pub shield: Option<crate::shields::Held>,
    /// What it is like, what it wants and what it has noticed. See `life`.
    pub soul: crate::life::Soul,
    /// What bad air has done to it.
    pub lungs: crate::smoke::Lungs,
    /// How far a push still takes it, in tiles; and how it holds itself after a blow, until it is up again. See `tumble`.
    pub slips: (f32, f32), /// How fast it flies, tiles a second, off its feet. See `kick`.
    pub flung: (f32, f32),
    /// Speed earned by the last deliberate step after room and crowd constraints, in tiles a second.
    pub drive: (f32, f32), pub limp: Option<Box<crate::tumble::Limp>>, /// For how long a blow still sticks in it.
    pub stuck: f32,
    /// The other piece of what it was, if it makes for one.
    pub rejoin: crate::beings::rejoin::Rejoin,
    /// The lumps it is made of, while they are not where the figure has them.
    pub clump: Option<Box<crate::clump::Clump>>,
}
pack!(Mob {
    id, kind, x, y, px, py, h, z, pz, vz, stood, face, mode, t, hp, max_hp, moving, hurt_until, room, gone, v, clad, was, since, tx, ty, timer, wounds, flag, wits,
    maw, fed, soul, shield, lungs, slips, flung, limp, stuck,
} body { body: Some(if *clad { gem_matter::Figure::Ironhand } else { crate::ether::figure(*kind) }) } mob_drive { drive } mob_rejoin { rejoin } mob_clump { clump });

/// One burning tile. Heat 0..1 is how tall the flame stands.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fire { pub x: i32, pub y: i32, pub heat: f32, pub fuel: f32 }
pack!(Fire { x, y, heat, fuel });

#[derive(Clone, Debug, Default)]
pub struct Prompt { pub text: String, pub x: f32, pub y: f32, /// False when it can be read but not done.
    pub ok: bool }
pack!(Prompt { text, x, y, ok });

/// The spinning arms that wake when the arena's gem is lifted. World times.
#[derive(Clone, Debug)]
pub struct Arena { pub x: f32, pub y: f32, pub from: f32, pub until: f32, pub angle: f32, pub arms: u32, pub inner: f32, pub outer: f32, pub room: i32 }
pack!(Arena { x, y, from, until, angle, arms, inner, outer, room });

/// What there is to know of the Crown Warden. `hp`, `max`, `x` and `y` are the creature's, as of the last step: see `crown`.
#[derive(Clone, Debug)]
pub struct Boss { pub hp: i32, pub max: i32, pub x: f32, pub y: f32, pub beat: i32, /// The struck zone is lit and about to land.
    pub warning: bool, /// 0..1 through the warning.
    pub progress: f32, /// Outside `radius` is struck, rather than inside.
    pub outer: bool, pub radius: f32,
    pub crown: crate::crown::Crown }
pack!(Boss { hp, max, x, y, beat, warning, progress, outer, radius, crown });

#[derive(Clone, Debug)]
pub struct Memory { pub room: i32, /// Plate now flashing (its `n`), or -1.
    pub show: i32, pub playing: bool, pub expect: usize, pub order: Vec<i32>, pub t: f32 }
pack!(Memory { room, show, playing, expect, order, t });

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase { #[default] Play, /// Between floors: the screen is dark and names the next floor.
    Descend, /// At the last stair, toll paid: the player chooses the Crown Chamber or another cycle.
    Crossroads, Won, Lost }
pack_enum!(Phase { Play, Descend, Crossroads, Won, Lost });

#[derive(Clone, Debug, Default)]
pub struct Stats { pub taken: i32, pub spent: i32, pub lives_lost: i32, pub kills: i32, pub rooms: i32, pub seconds: f32, pub floor_lamp: bool }
pack!(Stats { taken, spent, lives_lost, kills, rooms, seconds, floor_lamp });

#[derive(Clone, Debug, Default)]
pub struct Lore { /// What an unknown kind looks like, by `Item as usize`.
    pub unknown: Vec<String>, /// Which potion colour (0 cloudy, 1 amber, 2 inky, 3 green).
    pub tint: Vec<u8>, pub charge: Vec<Charge> }
pack!(Lore { unknown, tint, charge });
impl Lore {
    /// The star defaults to plain. Keep the original lore list in checkpoints and replay marks.
    pub(crate) fn written_charge(&self) -> &[Charge] {
        let star = Item::ThrowingStar as usize;
        if self.charge.get(star) == Some(&Charge::Plain) { &self.charge[..star] } else { &self.charge }
    }
}

/// A light the simulation knows about, so what you see and what sees you agree.
#[derive(Clone, Copy, Debug)]
pub struct Light { pub x: f32, pub y: f32, pub h: f32, pub radius: f32, pub kind: LightKind }
pack!(Light { x, y, h, radius, kind });
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LightKind { Lamp, Brazier, Torch, Wisp, Warden, Sentry, Ward, Moth, Shop, Font, Boss, Bomb, Fire, /// Bile, through the skin of what holds it.
    Sac, /// What grows and shines, or what has eaten it.
    Glow, /// What falls down a stair from outside.
    Day, /// Oil behind glass, out of the wind.
    Glass, /// Ether in the rock, through a cut stone. It never burns out.
    Glim, Heart }
pack_enum!(LightKind {
    Lamp, Brazier, Torch, Wisp, Warden, Sentry, Ward, Moth, Shop, Font, Boss, Bomb, Fire,
    Sac,
    Glow, Day, Glass, Glim, Heart,
});

#[derive(Clone)]
pub struct World {
    pub party: crate::party::Party,
    pub seed: u32, pub cycle: u32, pub delver: Delver,
    pub floor: Floor, /// 1..=3, or 4 in the Crown Chamber.
    pub depth: u32,
    pub phase: Phase, pub phase_t: f32, pub time: f32, /// Seconds on this floor.
    pub dwell: f32,
    /// Pieces of creatures that belong to nobody yet, and what is burning.
    /// Every grain nobody holds.
    pub grains: Vec<crate::ether::Grain>, pub fires: Vec<Fire>, /// Two who stand guard together, by id. See `pair`.
    pub pair: Option<[u32; 2]>, /// What has been spilt, furniture that has been hit, and what was struck out of somebody's hand.
    pub building: crate::building::Building, pub pools: crate::wet::Pools, pub caldera: crate::caldera::Rock, pub icehouse: crate::icehouse::Ice, pub flesh: crate::gullet::Flesh, pub drift: crate::adrift::Drift, pub props: Vec<crate::props::Prop>, pub lost: Vec<crate::lost::Lost>, /// Loose things that have been moved, and how they lie.
    pub lying: Vec<crate::lying::Lies>, /// What a push has sent off whole, and what is still in it.
    pub bowled: Vec<crate::bowled::Bowled>, /// What is held back behind gates.
    pub stores: Vec<crate::store::Store>, /// Which two stuffs have met where the player could see it.
    pub met: gem_matter::bank::Pairs, /// What stuffs and creatures have done in front of the player.
    pub codex: crate::codex::Seen, /// What went down before the player did, and lies on the floor below.
    pub fallen: Vec<crate::ground::Fallen>, /// What grows, in cells like the pools'.
    pub growth: crate::wet::Pools, /// What creeps over the walls.
    pub roots: crate::roots::Roots,
    /// What the floor knows of its own life: see `life`.
    pub life: crate::life::Life,
    pub player: Player, pub mobs: Vec<Mob>, /// Rebuilt every step.
    pub lights: Vec<Light>,
    pub alarm: f32, pub heat: f32,
    /// What the Warden is doing, in words; empty when there is none.
    pub warden_says: &'static str,
    pub toll: i32, pub prompt: Option<Prompt>,
    /// What is there to be found. See `crate::secrets`.
    pub secrets: crate::secrets::Secrets,
    /// What stands about shut. See `crate::hoard`.
    pub hoard: Vec<crate::hoard::Coffer>,
    /// What there is one of, if it is on this floor. See `crate::wonders`.
    pub wonder: Option<crate::wonders::Marvel>,
    /// The odd place this run has, if it has one, and what is known of them. See `crate::odd`.
    pub odds: crate::odd::Odds,
    /// The newest line of narration, and when it was said.
    pub notice: String, pub notice_at: f32,
    pub mapped: bool, pub lore: Lore,
    pub arena: Option<Arena>, pub boss: Option<Boss>, pub memory: Option<Memory>,
    pub stats: Stats, pub ended_by: &'static str,
    /// Lives lost, what might have been done, and what has been tried.
    pub fate: crate::fate::Fate,
    /// Deeds earned this run, newest last.
    pub deeds: Vec<Deed>,
    /// Drained by the shell every frame.
    pub events: Vec<Event>,
    /// What rang of what those tell of, for ears only.
    pub rung: crate::bulk::Rung,
    /// What feet and fire and water have left behind them, and the smoke under the ceiling: for eyes and ears only.
    pub tread: crate::tread::Treads,
    pub traces: crate::traces::Traces,
    /// Who is stuck in sand that has gone quick, and how deep.
    pub mire: crate::mire::Mire,
    /// What comes of two kinds of place meeting: see `crate::hems`.
    pub hems: crate::hems::Hems,
    pub smoke: crate::smoke::Smoke,
    /// What hangs over the land: see `crate::clouds`.
    pub clouds: crate::clouds::Clouds,
    /// The hour and the weather: see `crate::sky`.
    pub sky: crate::sky::Sky,
    /// What of it lies on the ground.
    pub snow: crate::snow::Snow,
    /// The ice on the water up there.
    pub lake: crate::lake::Lake,
    /// How the leaves are on what is rooted here.
    pub leaves: crate::season::Leaves, /// And how those lie that they have let go.
    pub litter: crate::litter::Litter,
    /// What falls out of it on some nights.
    pub stars: crate::stars::Stars,
    /// Where something draws the sun together.
    pub gathered: crate::gathered::Gathered,
    /// Grass, and what is rooted in the open.
    pub green: crate::green::Green,
    /// How safe it is where the player is: see `crate::haven`.
    pub haven: crate::haven::Haven,
    /// The room between this floor and the one above: see `crate::landing`.
    pub landing: crate::landing::Landing,
    /// Who shines there at dusk.
    pub flies: crate::flies::Flies,
    /// How this run goes between the place above and what is under it.
    /// What lies open at a rest.
    pub slab: crate::slab::Slab,
    pub ways: crate::ways::Ways,
    /// The places that were left, and how: see `crate::stays`.
    pub asleep: crate::stays::Asleep,
    /// Water that runs without end, and where it falls.
    pub streams: crate::stream::Streams,
    /// What those above remember.
    pub home: crate::home::Home,
    /// What has been paid to the specialists on this run.
    pub(crate) jobs: crate::village_jobs::Jobs,
    /// What there is to show for it, up there. The shell says so: it follows from the records.
    pub shown: crate::house::Shown,
    pub(crate) sim: crate::sim::Hidden,
}
// What happened is told once, and whoever was to hear it has.
pack!(World {
    seed, cycle, delver, floor, depth, phase, phase_t, time, dwell, grains, fires, pair, pools, caldera, icehouse, flesh, drift, lost, lying, bowled, stores, met, codex, home, shown,
    growth, hems, secrets, tread, traces, mire, smoke, ways, fallen, roots, life, hoard, wonder, odds, fate, sky, clouds, stars, gathered, green, snow, lake, leaves, litter, haven, landing, slab, flies, streams,
    player, mobs, lights, alarm, heat, warden_says, toll, prompt, notice, notice_at, mapped, lore, arena, boss, memory, stats, ended_by, deeds, sim,
} on floor { building, props } anew { events: vec![], rung: Default::default(), asleep: Default::default(), party: Default::default(), jobs: Default::default() });

/// Something that happened, somewhere. `n` is a size, count or index where one makes sense.
#[derive(Clone, Copy, Debug, Default)]
pub struct Event { pub kind: Ev, pub x: f32, pub y: f32, pub n: f32,
    /// For things made of grains: the height it happened at, how many it happened to (for `Grain`, its colour as 0xRRGGBB;
    /// for `Smash`, one more than the `Figure` that broke, and its n two more than what that was of), and whose they were.
    pub h: f32, pub cells: u64, pub mob: Option<MobKind> }
impl Event {
    /// A delver took shape at a courtyard stone on this step of the party.
    pub fn crossed(step: u32, seat: usize, x: f32, y: f32) -> Self {
        Self { kind: Ev::Crossed, x, y, h: 0.9, cells: (u64::from(step) << 32) | seat as u64, ..Default::default() }
    }

    /// The step and seat of a courtyard crossing, together as it was witnessed.
    pub fn crossing(self) -> Option<(u32, usize)> {
        (self.kind == Ev::Crossed).then_some(((self.cells >> 32) as u32, self.cells as u32 as usize))
    }

    /// The seat and hand whose shield stopped the blow. Seat zero keeps the original hand markers.
    pub fn shield_block(self) -> Option<(usize, crate::wield::Hand)> {
        if self.kind != Ev::Blocked || self.mob.is_some() { return None; }
        let hand = crate::wield::Hand::ALL.get((self.cells & 3).checked_sub(1)? as usize)?;
        Some(((self.cells >> 2) as usize, *hand))
    }

    /// Which of the player's shields had the blow.
    pub fn guarding_hand(self) -> Option<crate::wield::Hand> {
        self.shield_block().map(|(_, hand)| hand)
    }

    /// The seat, hand and weapon that caught a blow. The direction is in `n`.
    pub fn parry(self) -> Option<(usize, crate::wield::Hand, Weapon)> {
        if self.kind != Ev::Parried { return None; }
        let weapon = Weapon::from_index((self.cells & 255) as usize)?;
        Some(((self.cells >> 9 & 127) as usize, crate::wield::Hand::ALL[(self.cells >> 8 & 1) as usize], weapon))
    }

    const DARK: u64 = 1 << 16;

    /// The two that met in a parry make no spark between them.
    pub(crate) fn stays_dark(&mut self) { self.cells |= Self::DARK; }
    pub fn parry_sparks(self) -> bool { self.kind == Ev::Parried && self.cells & Self::DARK == 0 }

    /// A power that found something to work on, in whose seat, and whether a staff did it. Seat zero keeps the original marks.
    pub(crate) fn worked(seat: usize, staff: bool, verb: usize, x: f32, y: f32) -> Self {
        Self { kind: Ev::Worked, x, y, h: 0.4, n: verb as f32, cells: (seat as u64) << 1 | staff as u64, ..Default::default() }
    }

    /// The seat whose bare hand worked a power, and which. The strokes of a staff are not among them.
    pub fn bare_power(self) -> Option<(usize, crate::powers::Verb)> {
        if self.kind != Ev::Worked || self.cells & 1 != 0 { return None; }
        Some(((self.cells >> 1) as usize, *crate::powers::Verb::ALL.get(self.n as usize)?))
    }

    const SHIELDED_HIT: u64 = 1 << 25;

    pub(crate) fn impact_by(&mut self, seat: usize) {
        self.cells |= (seat as u64 + 1) << 32;
    }

    pub(crate) fn hit_shield(&mut self) { self.cells |= Self::SHIELDED_HIT; }

    /// The player whose weapon or boot made contact. The low bits still describe its material and force.
    pub fn impact_seat(self) -> Option<usize> {
        if !matches!(self.kind, Ev::Hit | Ev::Kick | Ev::Kill) { return None; }
        ((self.cells >> 32) as usize).checked_sub(1)
    }

    /// The blow was stopped by a creature's shield, before it could touch the body.
    pub fn shielded_impact(self) -> bool { self.kind == Ev::Hit && self.cells & Self::SHIELDED_HIT != 0 }

    const SWING_CHARGED: u64 = 1;
    const SWING_LEVER: u64 = 2;

    pub(crate) fn swing(seat: usize, x: f32, y: f32, weapon: Weapon, charged: bool, lever: bool) -> Self {
        let cells = ((seat as u64 + 1) << 2)
            | if charged { Self::SWING_CHARGED } else { 0 }
            | if lever { Self::SWING_LEVER } else { 0 };
        Self { kind: Ev::Swing, x, y, n: weapon as usize as f32, cells, ..Default::default() }
    }

    /// The player whose weapon moved. This stays with the event when another seat hears it.
    pub fn swinging_seat(self) -> Option<usize> {
        (self.kind == Ev::Swing && self.mob.is_none()).then_some(self.cells >> 2)
            .and_then(|seat| seat.checked_sub(1)).map(|seat| seat as usize)
    }

    pub fn charged_swing(self) -> bool { self.kind == Ev::Swing && self.cells & Self::SWING_CHARGED != 0 }

    pub fn levered_piece(self) -> bool { self.kind == Ev::Swing && self.cells & Self::SWING_LEVER != 0 }

    pub(crate) const BOLT_RELEASE: u32 = u32::MAX;

    /// Which seat loosed the shaft, and whether it came from a string or a rail.
    pub fn shaft_release(self) -> Option<(usize, Weapon)> {
        let seat = (self.cells >> 32) as usize;
        if self.kind != Ev::BowDraws || self.n != 2. || seat == 0 { return None; }
        let weapon = if self.cells as u32 == Self::BOLT_RELEASE { Weapon::Crossbow } else { Weapon::Bow };
        Some((seat - 1, weapon))
    }

    /// The seat and tension of a hand bow as its shaft leaves the string.
    pub fn bow_release(self) -> Option<(usize, f32)> {
        let (seat, weapon) = self.shaft_release()?;
        (weapon == Weapon::Bow).then(|| (seat, f32::from_bits(self.cells as u32)))
    }

    /// The seat that fired this report.
    pub fn shooter(self) -> Option<usize> { (self.kind == Ev::Shoot).then_some((self.cells >> 1) as usize) }

    /// Whether a report and its sparks come from the left-hand muzzle.
    pub fn left_shot(self) -> bool { self.kind == Ev::Shoot && self.cells & 1 != 0 }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum Ev {
    /// n: 0 walk, 1 run.
    #[default] Step, Splash, /// n: weapon index, cells: 1 for a charge.
    Swing, /// A gun goes off. n: weapon index.
    Shoot, /// A ball lands on wall or furniture, at height `h`.
    Puff, /// The trigger pulled on nothing.
    DryFire, /// Another weapon comes to hand. n: weapon index.
    Draw, /// n: how many.
    Charges, /// A boot reaches the end of its swing. cells: a `blow::Met` on contact. n: how much rebounds.
    Kick, Hit, Kill, Hurt, Die,
    Gem, Vein, Key, Chest, ItemGet, Drink, Read, Buy, Deny, Heal, RelicGet, WeaponGet,
    LampUp, LampDown, EnterRoom,
    DoorOpen, DoorShut, Unlock, Bar, Unbar, BarHit, GrateDrop, GrateLift, GrateBreak,
    SpikesArm, SpikesUp, /// n: direction the bolt flies, in radians.
    Dart, FlagCrack, FlagFall,
    BombLit, BombTick, Boom, Smash, WallOpen, Draft, SnareSet, SnareSprung, WardSet, Rattle, Echo,
    /// n: the plate's own number.
    Plate, PlateGood, PlateBad, PuzzleWon,
    /// A piece cut off a creature. n: the angle of the cut on screen, in radians.
    Shed, Grain, /// A piece comes apart and flies into the HUD. n: ether gained.
    Unravel, /// A piece knits itself into a creature. n: that creature's id.
    Knit, /// Pieces stand up together.
    HuskRise, /// Something catches fire.
    Ignite, /// Something has burnt up. n: its ThingKind, or -1 for a piece.
    Consumed, /// The Warden drags ether out of the HUD. n: how much.
    Pull, /// A hundred ether became a life.
    Mend, /// Ether leaves the HUD for the empty gun. n: how much.
    EtherShot, /// The blade passes through flame and keeps it.
    BladeLit, /// A blow on armour, or iron on stone. n: how much of it was stopped, 0 to 1.
    Clang, /// A weapon is struck out of a hand; and picked up again.
    Disarm, Rearm, /// A piece out of furniture. n: its Figure. cells: how many grains.
    Chip, /// Something that runs gets out. n: which Stuff. cells: how much.
    Pour, /// Fire or slag meets water: steam.
    Quench, /// A shot of ether runs through everything wet that touches. n: how many cells it lit.
    Arc,
    ArenaStart, ArenaEnd, BossBeat, BossStrike, BossDead,
    WardenStep, WardenSpots, WardenLoses, WardenSwing, WardenStagger, WardenRout, WardenReturns,
    BoneRise, BoneSwing, BoneDown, HarrierCome, HarrierDive, HarrierDown, ThiefCome, ThiefTakes, ThiefCaught, ThiefAway,
    SentrySees, SentryAlarm, BatsStir, BatsBurst, RatSqueak, ToadCroak, ToadPlop, MothSettles, WispCalls,
    KeeperSwing, KeeperKneels, KeeperRises, ReaperComes, ReaperStrikes,
    /// n: the new alarm.
    AlarmUp, /// n: the heat band reached, 1..=4.
    HeatUp, Descend, FloorStart, Win, Lose, DeedDone,
    /// A notch in the player's own blade. n: how much of its edge is gone, 0 to 1.
    Nick, /// Edge and glass put right.
    Whet, /// Plates stop a blow. n: how much of them is left.
    Plated, /// They knock together at a step. n: as `Step`. cells: hundredths of a suit.
    Clink, /// The lantern's glass goes.
    Crack, /// Cracked stone gives way, and there is a gap where it was.
    WallFall, /// A pillar has had enough: what it holds is coming down. n: in how many seconds. And then it does.
    PillarGives, RoofFall, /// A door falls in. n: 1 for wood.
    DoorFall, /// Water goes to ice. n: how many cells.
    Freeze, /// Ice is broken. n: how many grains of it.
    IceBreaks, /// Something with no weapon draws itself together to throw itself at you. n: 1 with its head down, 0 from the ground.
    Gather, /// A gate is open, and what was behind it is coming. n: which stuff.
    Flood, /// Something with more on it than it holds. n: in how many seconds it goes. cells: one more than its Stuff, or 0 for wood.
    Creak, /// Something grown is cut down. n: how many cells.
    Reap, /// A spore cap has felt somebody, and then it goes.
    Swell, Burst, /// Something is the matter with the player. n: how bad it is by now, 0 to 1. cells: which `Ail`.
    Wound, /// And no longer. cells: as `Wound`.
    Eased, /// A shield stops a blow. n: how much of it is left.
    Blocked, /// And comes apart.
    Splits, /// A blade breaks. n: how much of it is left.
    Snaps,
    /// A blow is felt through iron, and what is under it breaks. n: how much arrived, 0 to 1. cells: how many grains.
    Crunch, /// A point meets whole iron square on, and slides off. n: how much was stopped.
    Skids,
    /// Something is on the blade that was not. n: which Stuff.
    Bound,
    /// The last of it is off again. n: which Stuff. cells: how many grains went at once.
    EdgeGoes,
    /// A power has done something there; and another one comes to hand. n: which.
    Worked,
    PowerTurns,
    /// A golem: stone going over stone. For this and the next two, n is as `beings::WAKES` and what follows it.
    Grind,
    /// A clockwork guard.
    Ratchet,
    /// A slime.
    Slosh,
    /// Two stuffs have been brought together for the first time in this run. n: which, as `Pair::number`.
    Tried,
    /// Thin ground cracks. n: how much of it is gone, 0 to 1. And then it goes; and somebody who went with it lands.
    GroundCracks,
    GroundGives,
    Lands,
    /// A trap is only so much iron now. n: its Figure. And one that would have gone off cannot.
    TrapBreaks,
    TrapJams,
    /// Bars are down, or up, for good. n: which Stuff. And a pan sinks (n: 1) or comes up again (0).
    BarsGive,
    PanMoves,
    /// Slag that walks. This and the next three as the three before.
    Seethe,
    /// Crystal that walks.
    Shiver,
    /// What has roots.
    Rustle,
    /// What was a crate.
    Clatter,
    /// A wall is struck and there is nothing behind it. n: 1 on the place, less beside it.
    Hollow,
    /// Furniture or stone is jogged. n: 1 if something in it moves. cells: its Figure.
    Shift,
    /// What is spilt runs away into a crack.
    Seep,
    /// A creature's foot comes down. n: how much of that foot there is, 0 to 1, or -1 for one that drags itself. cells: its id.
    Tread,
    /// Something that has not long to stand says so. n: its Stuff, and after the point how far gone it is.
    Groan,
    /// Poison gets into somebody. n: 1 for the player. And balm does its work on them.
    Sicken, Soothe,
    /// Bad air gets into a throat. n: 1 for the player's.
    Cough,
    /// Gas goes off, all of it at once. n: how many tiles of it.
    Flash,
    /// Wilful iron finds its shape again. n: how many grains.
    Wake,
    /// The void has eaten. n: which Stuff. cells: hundredths of a cell of it.
    Devour,
    /// The Crown has lost a plate. n: the `Zone` it lay over.
    CrownLoses,
    /// The Crown sets off with its head down (n: 0), or runs into something that does not give (1).
    CrownReels,
    /// A piece of something comes down on what is there. n: its Stuff, and after the point its speed in tens. cells: what it weighs.
    PieceDown,
    /// A thing or a piece of one comes apart. n: its Stuff. cells: what it weighed.
    ComesApart,
    /// A great bell is struck. n: how often it has been.
    Toll,
    /// Somebody cries out to its own. n: which `life::herd::Word`.
    Cry,
    /// Something with no eyes clicks, and listens. n: 0 to itself, 1 it has heard something, 2 as it strikes.
    Click,
    /// Something in a shell shuts it, or lets it go again. n: 1 for shut.
    Clamp,
    /// Lightning. n: 1 if it came down there, 0 if it was a long way off.
    Thunder,
    /// Hot iron has gone into a bath and come out something else. n: `Temper::word`. cells: the bath.
    Tempered,
    /// A bubble of what lies low comes up through it and bursts. n: how thick it lies there, 0 to 1.
    Bubble,
    /// A crack hums like what it wants. n: that, as a `Stuff`.
    Hum,
    /// It has been given something. n: 1 if it kept any of it, 0 if it had it back out.
    Gulp,
    /// A room has become safe; is about to be so no longer; and is not.
    HavenHolds,
    HavenWavers,
    HavenGoes,
    /// The Warden knocks on its own iron, once for each gem the player has. n: which knock this is, from 1. cells: of how many.
    Knock, /// Somebody speaks, a syllable at a time. Not of the simulation: whoever listens for the player puts it there. n: the note.
    Speaks,
    /// The player has tried two stuffs on each other, and they leave each other alone. n and cells: which.
    Idle,
    /// They would have done something. n: how nearly it was warm enough, 0 to 1, or 2 for too little. cells: the second of them.
    Nearly,
    /// A roof that had cracked has found its rest, and holds. n: its Stuff.
    Holds,
    /// Somebody came down off something. `n` is how fast, after whatever was soft there.
    Land,
    /// Something that runs has fallen a long way and landed. n: on which Stuff. cells: which Stuff it is. h: how high, if on somebody.
    Drip,
    /// Grains fly off something, and are not kept. n: which way, or over 9 for every way. cells: a `flakes::Flakes`.
    Off,
    /// A bird sings in its tree. n: which song. cells: its pitch of 64, and which way it says it this time. See `song`.
    Sings,
    /// A stuff takes a place in the player. n: how much of a whole one. cells: the `Place`, and the stuff above it. For the next two as well.
    LimbSets,
    /// Some of it comes off again. n: the share that is left.
    LimbChips,
    /// And the last of it. n: 1 if it broke off whole.
    LimbGoes,
    /// A blow is drawn back for where the player does not look. cells: whose.
    Looms,
    /// Something out of the satchel is thrown.
    Thrown,
    /// A bow in a wall. n: 0 its weight starts to draw it, 1 it is caught by its latch or something is laid in or taken out, 2 it goes with
    /// nothing in it, 3 its weight is wound up by hand.
    BowDraws,
    /// Somebody far below has heard the Warden count, and knocks once.
    Answers,
    /// A satchel is set down (`n` 0), taken up (1), or something goes into it (2); or somebody is about to go without it (3).
    Satchel,
    Outfit,
    ItemReady,
    Notice,
    /// The kick starts. The impact, if any, is heard separately.
    KickWindup,
    /// A weapon deflects a blow. n: direction across the guard, -1 to 1. cells: seat, hand and weapon.
    Parried,
    /// A delver pushes away from the ground. n: takeoff speed.
    Jump,
    /// A named weapon passes from a hand to a loose body.
    WeaponLay,
    Jet, Rumble, Breach,
    IceGives, Thawed, Flinch, Throb, Slack, Tilt, Remade,
    /// Exposed iron takes on charge from the air. n: how much it holds.
    IronHums,
    /// A carried torch or shield passes to the other hand.
    SupportPass,
    /// A courtyard stone gathers a delver from Ether. cells: the party step and seat.
    Crossed,
}

impl Ev {
    /// The number of event kinds, for tables indexed by the event.
    pub const COUNT: usize = Self::Crossed as usize + 1;
}

/// One step's worth of intent, filled in by the shell. The booleans past `sprint` are true for one step per press.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Movement, length 0..=1.
    pub mx: f32, pub my: f32,
    /// How far up the eyes are turned, in radians: where on a body the blow lands.
    pub pitch: f32,
    /// Facing in radians, or None to face the way you walk, with gentle help towards a threat.
    pub aim: Option<f32>,
    pub sprint: bool, pub attack: bool, pub offhand: bool, pub kick: bool, pub use_: bool, pub lamp: bool, pub bar: bool, pub mark: bool, pub drop_key: bool, /// Bring the next weapon to hand (or the previous).
    pub next: bool, pub prev: bool,
    /// 1..=4 to use that belt slot, 0 for none.
    pub slot: u8,
    /// What is in that slot is thrown where the eyes are, or laid there within arm's reach, and not used. The slot may then be any
    /// place of the satchel, counted from 1.
    pub toss: bool,
    /// A deliberate throw from the hand, with strength from 1 to 3. Zero keeps the belt’s usual behaviour.
    pub toss_force: u8,
    /// Release the selected weapon as a loose body.
    pub throw_arm: bool,
    /// The satchel comes off the back, or goes on again.
    pub bag: bool,
    /// Down for as long as the button is: a tap works the power to hand, and holding brings the next.
    pub power: bool,
    pub heavy: bool, pub bench: u8,
    /// The new combat buttons: with attack, draw back a melee blow; on its own, defend or use the weapon's special.
    pub combat: bool,
    /// A player offhand press draws a melee blow until it is released.
    pub offhand_draw: bool,
    pub jump: bool, pub low: bool,
    /// Interact is still down after its initial press.
    pub use_held: bool,
    /// Toggle left hand, back or right hand (1 to 3), or stow all weapons (4).
    pub loadout: u8,
}
impl Input {
    /// The same, where a number that is none counts for nothing.
    pub(crate) fn sane(&self) -> Input { let n = |v: f32| if v.is_finite() { v } else { 0. }; Input { mx: n(self.mx), my: n(self.my), pitch: n(self.pitch), aim: self.aim.filter(|a| a.is_finite()), loadout: if self.loadout <= 4 { self.loadout } else { 0 }, ..*self } }
}
impl Default for Input {
    fn default() -> Self { Self { mx: 0., my: 0., pitch: 0., aim: None, sprint: false, attack: false, offhand: false, kick: false, use_: false, lamp: false, bar: false, mark: false, drop_key: false, next: false, prev: false, slot: 0, toss: false, toss_force: 0, throw_arm: false, bag: false, power: false, heavy: false, bench: 0, combat: false, offhand_draw: false, jump: false, low: false, use_held: false, loadout: 0 } }
}

/// Where the player's eyes are pointed. The shell owns it, so looking is as smooth as the screen; the rules only ever hear
/// the yaw, as `Input::aim`. Yaw is a world angle (0 east, PI/2 south); pitch is up when positive. Radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View { pub yaw: f32, pub pitch: f32 }

/// What a machine remembers between runs. A record, not a progression: nothing here changes a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Records {
    pub runs: u32, pub escapes: u32, pub best_haul: i32, pub deepest: u32, /// Seconds; 0 when nobody has escaped.
    pub fastest: f32, pub gems_ever: u32, pub escaped_as: Vec<Delver>, pub deeds: Vec<Deed>, pub last_delver: Option<Delver>, /// Gems of the run in progress that are in `gems_ever` already: those of the times round before this one.
    pub counted: i32, /// What has been found out, for the handbook, and what need not be said again.
    pub learnt: crate::learn::Learnt, /// The ways out of the yard that were ever opened: `Ways::open`.
    pub open: u8,
    /// The yard stairs used to come back from below after marking the road.
    pub road_returns: u8,
    pub lake_practice: bool,
    /// Which odd places were found, and how long ago: a new run asks, so that it does not have the same again.
    pub odd: crate::odd::Known, /// What has been heard from those who have words, for `gem_talk::Said` to read. No spaces in it.
    pub said: String,
}
