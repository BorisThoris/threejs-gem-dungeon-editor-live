//! Which place of the world a floor is, whatever its number on the stair says. The land, each floor, the Crown's chamber: every
//! one has a name of its own for as long as a run lasts, and nobody who wants to know whether it is still the same one asks how
//! deep it lies. What a place was built as is `place`'s business.
//!
//! The world holds one place at a time, under the names everybody knows: `floor`, `mobs`, `pools`. `World::place_lifts` takes all that is
//! this place's out of it, and `World::place_lays` puts it back or puts another there. What is whose is said once, in the two lists below.

use crate::map::{Floor, blank};
use crate::sim::Hidden;
use crate::state::*;
use crate::tuning::FLOORS;
use std::mem::swap;

/// The name of a place. Every cycle goes on counting where the last one ended, so that none is used twice in a run.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct PlaceId(pub u16);
crate::pack::pack_tuple!(PlaceId 0 a);
impl PlaceId {
    /// The land is 0, and stays that through all cycles: it is the same land.
    pub fn of(depth: u32, cycle: u32) -> PlaceId { PlaceId(if depth == 0 { 0 } else { (depth + cycle * (FLOORS + 1)) as u16 }) }
}

/// What whoever has drawn a place, or listened to it, keeps to know that it is still the one: the run's seed for it, its name, and how
/// often it has been made anew under that name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Which { pub seed: u32, pub place: PlaceId, pub anew: u32 }

impl Floor {
    pub fn which(&self) -> Which { Which { seed: self.seed, place: self.place, anew: self.anew } }
    /// Something about it is otherwise that never is in a run, such as a wall where none was. Whoever has drawn it draws all of it again.
    pub fn made_anew(&mut self) { self.anew += 1; }
    /// It comes after another that somebody has drawn, and is not that one, however alike they are.
    pub fn comes_after(&mut self, was: &Floor) { if self.which() == was.which() { self.anew = was.anew + 1; } }
}

/// Says of every field of the world whether it is the place's or the run's, and makes of the place's what can be put down and
/// taken up again. A field in neither list does not compile, so nobody can add one without a thought to where it belongs: what
/// is left behind when somebody goes away is the place's, what goes with them the run's.
macro_rules! sorted {
    (place { $($(#[$d:meta])* $p:ident: $t:ty),* $(,)? } run { $($r:ident),* $(,)? } you { $($y:ident: $u:ty),* $(,)? }) => {
        /// A place that nobody is in: all there is of it, as they left it.
        #[derive(Clone)]
        pub struct Lifted { pub(crate) floor: Floor, $($(#[$d])* pub(crate) $p: $t,)* pub(crate) own: Own, pub(crate) sim: Box<Hidden>,
            /// It as text, once somebody has asked: nothing in it changes until it is laid again.
            pub(crate) text: std::sync::OnceLock<String> }
        impl Lifted {
            /// Nowhere: what the world holds while its place is elsewhere.
            fn bare() -> Lifted { Lifted { floor: blank(0, 0, 1, 1, vec![]), $($p: Default::default(),)* own: Own::default(), sim: Default::default(), text: Default::default() } }
        }
        impl World {
            /// Puts the place that is here where that one is, and that one here.
            pub(crate) fn trades(&mut self, l: &mut Lifted) {
                let World { floor, $($p,)* sim, $($r: _,)* $($y: _,)* } = self;
                swap(floor, &mut l.floor);
                $(swap($p, &mut l.$p);)*
                swap(sim, &mut *l.sim);
                sim.keeps(&mut l.sim);
                l.own.trades(&mut self.player, &mut self.stats, &mut self.odds);
            }
            /// Puts whoever is in the world where that one is, and that one here.
            pub(crate) fn you_trades(&mut self, o: &mut You) {
                $(swap(&mut self.$y, &mut o.$y);)*
                self.sim.you_trades(&mut o.sim);
            }
        }
        /// Whoever is in the world, and what they have done and been told: of what is the run's, all that goes on only where they are.
        #[derive(Default)]
        pub(crate) struct You { $(pub $y: $u,)* sim: YouHidden }
    };
}
sorted! {
    place {
        depth: u32, dwell: f32, alarm: f32, heat: f32, toll: i32, warden_says: &'static str, prompt: Option<Prompt>, mapped: bool,
        grains: Vec<crate::ether::Grain>, fires: Vec<Fire>, pair: Option<[u32; 2]>, building: crate::building::Building, pools: crate::wet::Pools, caldera: crate::caldera::Rock, icehouse: crate::icehouse::Ice, flesh: crate::gullet::Flesh, drift: crate::adrift::Drift, props: Vec<crate::props::Prop>,
        lost: Vec<crate::lost::Lost>, lying: Vec<crate::lying::Lies>, bowled: Vec<crate::bowled::Bowled>, stores: Vec<crate::store::Store>, growth: crate::wet::Pools,
        roots: crate::roots::Roots, life: crate::life::Life, mobs: Vec<Mob>, lights: Vec<Light>, secrets: crate::secrets::Secrets,
        hoard: Vec<crate::hoard::Coffer>, wonder: Option<crate::wonders::Marvel>, arena: Option<Arena>, boss: Option<Boss>, memory: Option<Memory>,
        tread: crate::tread::Treads, traces: crate::traces::Traces, mire: crate::mire::Mire, hems: crate::hems::Hems, smoke: crate::smoke::Smoke, green: crate::green::Green,
        haven: crate::haven::Haven, landing: crate::landing::Landing, flies: crate::flies::Flies, slab: crate::slab::Slab, streams: crate::stream::Streams,
        /// The weather is the run's and goes on without the place; how it lies on the ground here is not.
        sky: crate::sky::Sky, clouds: crate::clouds::Clouds, snow: crate::snow::Snow, lake: crate::lake::Lake, leaves: crate::season::Leaves, litter: crate::litter::Litter,
        stars: crate::stars::Stars, gathered: crate::gathered::Gathered,
    }
    run {
        seed, cycle, delver, time, fallen, odds, lore, ways, home, jobs, shown, asleep, party,
    }
    you {
        phase: Phase, phase_t: f32, player: Player, met: gem_matter::bank::Pairs, codex: crate::codex::Seen, notice: String, notice_at: f32, stats: Stats, ended_by: &'static str,
        fate: crate::fate::Fate, deeds: Vec<crate::data::Deed>, events: Vec<Event>, rung: crate::bulk::Rung,
    }
}

crate::pack::pack!(Lifted {
    floor, depth, dwell, alarm, heat, toll, warden_says, prompt, mapped, grains, fires, pair, pools, caldera, icehouse, flesh, drift, lost, lying, bowled, stores, growth, roots, life, mobs, lights,
    secrets, hoard, wonder, arena, boss, memory, tread, traces, mire, hems, smoke, green, haven, landing, flies, slab, streams, sky, clouds, snow, lake, leaves, litter,
    stars, gathered, own, sim,
} on floor { building, props } anew { text: Default::default() });

impl Lifted {
    pub(crate) fn put_for_tape(&self, out: &mut crate::pack::Out) {
        use crate::pack::{Pack, Parts};
        if !self.sim.flying_shafts.is_empty() { return self.put(out); }
        // Runs with no flying shafts retain their existing replay checksums.
        for (k, name) in self.names().iter().enumerate() {
            if *name == "sim" {
                for (i, name) in self.sim.names().iter().enumerate() {
                    if *name != "flying_shafts" { self.sim.part(i, out); }
                }
            } else { self.part(k, out); }
        }
    }
}

/// What is a place's of things that are otherwise the run's: the keys to its doors, what it had for
/// barring them, whether the lamp was kept up in it, and the odd place that lies on it.
#[derive(Clone, Default)]
pub(crate) struct Own { pub keys: i32, pub kits: i32, pub floor_lamp: bool, pub here: Option<crate::odd::Here> }
crate::pack::pack!(Own { keys, kits, floor_lamp, here });
impl Own {
    fn trades(&mut self, p: &mut Player, s: &mut Stats, o: &mut crate::odd::Odds) {
        swap(&mut p.keys, &mut self.keys);
        swap(&mut p.kits, &mut self.kits);
        swap(&mut s.floor_lamp, &mut self.floor_lamp);
        swap(&mut o.here, &mut self.here);
    }
}

impl You {
    /// One who is nowhere, wants for nothing and can be found by nobody.
    pub(crate) fn nobody() -> You {
        let (x, y) = crate::tuning::links::NOWHERE;
        let player = Player { x, y, px: x, py: y, stood: (x, y), lives: 1, max_lives: 1, ether: crate::tuning::ether::ETHER_MAX, safe_until: f32::INFINITY, room: -1, weapons: vec![crate::data::Weapon::default()], ..Default::default() };
        You { player, sim: YouHidden { nobody: true, ..Default::default() }, ..Default::default() }
    }
}

/// The same for the simulation's private business.
macro_rules! sorted_hidden {
    (place { $($p:ident),* $(,)? } run { $($r:ident),* $(,)? } you { $($y:ident: $u:ty),* $(,)? }) => {
        #[derive(Default)]
        struct YouHidden { $($y: $u,)* }
        impl Hidden {
            fn you_trades(&mut self, o: &mut YouHidden) { $(swap(&mut self.$y, &mut o.$y);)* }
            /// All of it has changed places with another's: this takes back what is the run's.
            fn keeps(&mut self, o: &mut Hidden) {
                let Hidden { $($p: _,)* $($r,)* $($y,)* } = self;
                $(swap($r, &mut o.$r);)*
                $(swap($y, &mut o.$y);)*
            }
        }
    };
}
sorted_hidden! {
    place {
        rng, next_id, checkpoint, fell, beat, sink,
        walk, thru, shun, deaf, dirty, rev, to_player, to_target, to_lure, to_nest, ear, to_errand, player_key, target_key, lure_key, nest_rev, errand_key, rounds,
        drips, songs, scent, noises, used, spans_ask, lamp_for, wards, warden, told_pull, told_husk, bought, heat_band, commission, rife, turn_at,
        draft_at, plate_under, door_shut_at, door_motion, delver_motion, mob_motion, beat_t, same_side, live, heaps, crowd, spot, view, coming, salvaging, owing, pieces, feet, doused, sparks,
        hiss_at, frost_at, felled, buried, stumps, trail, folk, caps, rot, glows, bitten, wild, bursts, gaps, iced, jolts, sprung, rained, darts, flying_shafts,
    }
    run {
        books_used, lore_seed, trial, lab, unharmed, draft, room, falls_free, closes, below, answers, pose, spare, blows, cut, links, cries, felt_by, touch, spots, surface_cuts, surface_openings, cave_openings, bore_cuts, shaft_exits,
    }
    you {
        nobody: bool, had: crate::data::Weapon, stolen: f32, why: Option<Box<crate::why::Why>>, stride: f32, loud_at: f32, struck: bool, still: f32, reels_until: f32, fell_on: f32, pitch: f32, swing_tilt: f32,
        pulled: f32, edge: Option<(f32, f32)>, told_dull: bool, force: Option<gem_matter::arms::Force>, struck_by_blow: Vec<crate::contact::Struck>, felt: f32, rung: f32, fist: bool, brews: f32, soothes_at: f32, wants: (f32, f32),
    }
}

impl World {
    /// Takes the place that is here out of the world, as it is. What is left is nowhere, and cannot be stepped, until another is
    /// laid.
    pub(crate) fn place_lifts(&mut self) -> Lifted {
        let (mut l, seen) = (Lifted::bare(), crate::past::seen(self));
        self.trades(&mut l);
        crate::past::goes_on(self, seen);
        l
    }
    /// And lays one.
    pub(crate) fn place_lays(&mut self, mut l: Lifted) {
        let seen = crate::past::seen(self);
        self.trades(&mut l);
        self.sim.door_motion.clear();
        self.sim.delver_motion.clear();
        self.sim.mob_motion.clear();
        // Growing it later would show.
        self.grains.reserve(crate::tuning::ether::GRAINS_MAX.saturating_sub(self.grains.len()));
        crate::past::goes_on(self, seen);
    }
    /// Lifts it and lays it again, which changes nothing.
    pub fn lab_lifts(&mut self) { let l = self.place_lifts(); self.place_lays(l); }
}
