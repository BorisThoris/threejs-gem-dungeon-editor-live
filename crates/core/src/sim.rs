//! The run itself, one fixed step at a time: the delver, what they touch, and what the floor does about it.
//! What lives down there is in `mobs.rs`.

use crate::contact::EdgeStrike;
use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ahead::{Ahead, Known, Next};
use crate::data::*;
use crate::ether::{self, Cut};
use crate::map::*;
use crate::nav::{self, Field, clear};
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{*, building::{DOOR_BLAST, WALL_REACH}};
use gem_matter::V;

#[path = "ball_line.rs"] mod ball_line;
use ball_line::LineOfFire;

/// The simulation's private business.
#[derive(Default, Clone)]
pub struct Hidden {
    pub rng: Option<Rng>,
    pub drips: crate::drips::Drips, pub songs: crate::song::Songs,
    /// Where bodies may not stand; the same with bars and grates ignored; where the Warden will not go; where sound stops.
    /// What hangs in the air about the player: see `blind`.
    pub scent: crate::blind::Scent, /// Until when nobody else begins a blow on the first floor: see `fair`.
    pub turn_at: f32, /// The Warden has been seen at the glass, and that was said.
    pub told_pull: bool,
    pub walk: Vec<bool>, pub thru: Vec<bool>, pub shun: Vec<bool>, pub deaf: Vec<bool>,
    pub dirty: bool, pub rev: u32,
    /// To the player; the Warden's own errand; the last loud thing that was not the player; the nest; and a spare for sound.
    pub to_player: Field, pub to_target: Field, pub to_lure: Field, pub to_nest: Field, pub ear: Field,
    pub player_key: (usize, u32), pub target_key: (usize, u32, bool),
    pub noises: Vec<Noise>, /// Until when what falls is still the same fall that has cost a heart already.
    pub fell_on: f32, /// What stands though much is asked of it: who, how much it is used to, and for how many seconds: see `groan`.
    pub used: Vec<(u32, f32, f32)>,
    pub stride: f32, pub loud_at: f32, pub struck: bool, pub still: f32, /// Until when the player goes unsteadily, having come down hard.
    pub reels_until: f32, /// What was in hand before something was taken up.
    pub had: Weapon, /// A deck has gone, so others may have to.
    pub spans_ask: bool, pub lamp_for: f32,
    pub wards: Vec<(usize, f32)>,
    pub warden: WardenMind,
    pub bought: [bool; 4], pub heat_band: usize,
    /// It is the room for trying things in, where nobody is hunted.
    pub lab: bool,
    /// Nothing takes a life or leaves a wound, for as long as whoever tries things out says so: see `might`.
    pub unharmed: bool,
    /// Whatever wounds the player closes as it opens, which only a test asks for: it leaves the run as one without wounds.
    pub(crate) closes: bool,
    /// What the shopkeeper is short of on this floor.
    pub commission: Option<crate::wares::Commission>, pub rife: crate::events::Rife,
    pub books_used: bool, pub draft_at: f32, pub next_id: u32,
    pub plate_under: Option<usize>, pub door_shut_at: Vec<f32>, pub beat_t: f32, pub same_side: u32,
    pub(crate) door_motion: crate::doors::DoorMotion,
    pub(crate) delver_motion: crate::delver_path::DelverPath,
    pub(crate) mob_motion: crate::mob_path::MobMotion,
    pub lure_key: (usize, u32), pub nest_rev: u32, pub lore_seed: u32, pub checkpoint: String,
    /// Where the player's blow is aimed, and the slant of this swing. Ether the Warden holds, and not yet told of.
    pub pitch: f32, pub swing_tilt: f32, pub stolen: f32, pub pulled: f32, pub told_husk: bool, /// While a blade lands: how well it bites, and how much of what it met was as hard as it is.
    pub edge: Option<(f32, f32)>, pub told_dull: bool,
    /// What kind of blow is landing, while one of the player's is. See `crate::blows`.
    pub force: Option<gem_matter::arms::Force>,
    /// How much of the last one arrived under the iron it met, 0 to 1.
    pub felt: f32,
    /// While an edge lands: where, and which way it goes. And the places of whoever it may meet.
    pub touch: Option<crate::contact::Touch>, /// What the blow under way has met. See `World::blow_met`.
    pub struck_by_blow: Vec<crate::contact::Struck>, /// Who was pushed in this step. See `World::felt`.
    pub felt_by: Vec<crate::felt::Felt>, pub spots: Vec<(gem_matter::V, bool)>,
    /// How much of what a creature's weapon has just struck was as hard as itself. Until when there is a charge in which cells.
    pub rung: f32, pub live: (f32, std::collections::BTreeSet<u32>),
    /// While a foot lands that does harm. See `crate::limbs`.
    pub fist: bool,
    /// Seconds for which two stuffs in the player have been at each other. See `crate::within`.
    pub brews: f32,
    /// Grains lying in each eighth of a tile, tiles where the wandering ones are (how many, what they come to), and scratch.
    pub heaps: Vec<u16>, pub crowd: Vec<ether::Crowd>, /// By tile: its place in `crowd` and one, and whether the player sees it (0 not asked, 1 no, 2 yes).
    pub spot: Vec<u16>, pub view: Vec<u8>, /// What the grains on their way to the purse come to.
    pub coming: f32, /// Cut off and still in the air.
    pub pieces: Vec<ether::Piece>, /// Grains that `minds` has just seen at the feet of whoever they are going to.
    pub feet: Vec<u32>, /// Fires put out in this step, and when steam may hiss again.
    pub doused: Vec<(i32, i32)>, pub sparks: Vec<((i32, i32), crate::blame::Spark)>, pub hiss_at: f32, /// The same for the creak of ice.
    pub frost_at: f32, /// The floor below, being drawn, and what it is drawn from.
    pub below: Below, pub beat: u32, pub sink: usize, pub pose: Vec<gem_matter::Part>, pub spare: [Vec<gem_matter::Part>; 2], pub cut: ether::Cutting,
    /// The poses of striking parts before this step.
    pub(crate) blows: crate::blows::Swings,
    /// Pillars a blast has taken the foot from, and where it was: they go over one a step.
    pub felled: Vec<(usize, (f32, f32))>, /// Until when what lies on the Crown is still what struck it.
    pub buried: f32, /// The shape of what is left of things that were cut into, and how much that was.
    /// How fast the player would go, and where, if nothing were in the way.
    pub wants: (f32, f32),
    pub(crate) stumps: Vec<(usize, u32, crate::shards::Slices)>,
    /// Where what lies about was a step ago, to be drawn from.
    pub(crate) trail: crate::shards::rubble::Trail,
    /// Who is alive, for those who act. The way to somewhere only one of them wants to go, and where that is.
    pub folk: Vec<crate::minds::Folk>, pub to_errand: Field, pub errand_key: (usize, u32),
    /// Spore caps that have not gone off, by thing. Cells with something of the dead in them, and what. Where what grows is
    /// light enough to see by: a place, and how much. Who has just been bitten, which way, and by whom; and whether that is going on.
    pub caps: Vec<usize>, pub rot: Vec<(u32, gem_matter::Stuff)>, pub glows: Vec<(f32, f32, f32)>, pub bitten: Vec<(u32, f32, u32)>, pub wild: bool,
    /// What is written down for whoever asks why. Nothing in a run: see `crate::why`.
    pub why: Option<Box<crate::why::Why>>,
    /// Rows of the bank as the lab would have them. None in a run.
    pub trial: Option<gem_matter::trial::Rows>,
    /// When it may be said again that balm is at work.
    pub soothes_at: f32, /// Where a jar of poison has burst in this step.
    pub bursts: Vec<(f32, f32)>,
    /// What the lab's own creature is. None in a run.
    pub draft: Option<&'static gem_matter::sheet::Sheet>, /// ...and its own room.
    pub room: Option<&'static crate::plans::Plan>,

    /// What is on its way to the store; walls that came down here; doors frozen shut, and until when; and what Draw has called.
    pub salvaging: crate::craft::Store, /// And what Mend has made that nobody has paid for, on this floor.
    pub owing: crate::craft::Owed, pub gaps: Vec<crate::building::Weak>, pub iced: Vec<(usize, f32)>, /// What has come down hard in this step: where, and how loud.
    pub jolts: Vec<(f32, f32, f32)>,
    /// The way each of those above is going: to where, and when that was worked out.
    pub rounds: Vec<((usize, u32), Field)>,
    /// Dart plates that somebody other than the player has trodden on.
    pub sprung: Vec<usize>,
    /// Darts in the air, and how many have come out for each plate.
    pub darts: Vec<crate::darts::Dart>,
    pub(crate) flying_shafts: Vec<crate::arsenal::FlyingShaft>,
    pub(crate) shaft_exits: Vec<crate::links::Goes>,
    /// What had come down onto this floor when it was opened, as a save says it.
    pub fell: String,
    /// Only for comparing: see `World::lab_falls_free`.
    pub falls_free: bool,
    /// How much rain has come down on those who burn.
    pub rained: f32,
    /// What came of nothing: see `crate::answers`.
    pub answers: crate::answers::Answers,
    /// The other places that are awake: see `crate::links`. While one of them is stepped there is nobody in it.
    pub links: crate::links::Links, pub nobody: bool, /// The noises of this step, for whoever is behind a hole.
    pub cries: Vec<Noise>,
    /// Surface excavation waiting for the offscreen step to return its peer floors.
    pub(crate) surface_cuts: Vec<crate::beds::SurfaceCut>,
    /// Surface tiles where a cut has reached a roof and the shaft can open once the peers return.
    pub(crate) surface_openings: Vec<usize>,
    /// Cave ceilings awaiting the floor above once the peers return.
    pub(crate) cave_openings: Vec<(crate::places::PlaceId, usize)>,
    /// Impacts on exposed bores awaiting the linked floors at the end of the step.
    pub(crate) bore_cuts: Vec<(crate::places::PlaceId, usize, crate::breach::BoreCut)>,
}
crate::pack::pack!(Hidden {
    rng, walk, thru, shun, deaf, dirty, rev, to_player, to_target, to_lure, to_nest, player_key, target_key, noises, stride, loud_at, struck, still, lamp_for,
    wards, warden, bought, heat_band, lab, books_used, draft_at, next_id, plate_under, door_shut_at, beat_t, same_side, lure_key, nest_rev, lore_seed, checkpoint,
    pitch, swing_tilt, stolen, pulled, told_husk, edge, told_dull, coming, pieces, doused, sparks, hiss_at, frost_at, beat, sink, to_errand, errand_key,
    caps, rot, glows, bitten, wild, rife, felled, stumps, salvaging, owing, gaps, iced, jolts, wants, sprung, darts, rained, buried, scent, soothes_at, bursts, commission, rounds, answers,
    drips, songs, reels_until, had, closes, force, fell, falls_free, fell_on, used, spans_ask, felt, rung, live, fist, brews, turn_at, told_pull, links,
} linked_shafts { flying_shafts } anew {
    shaft_exits: vec![],
    // Filled for each noise before anybody asks it. `World::save_again` gives it its size.
    ear: Field::default(),
    // Counted out of the grains that lie, by `World::save_again`.
    heaps: vec![],
    // `ether::minds` empties these and fills them in every step, before anybody reads them; `mobs_step` does so with `folk`.
    crowd: vec![], spot: vec![], view: vec![], feet: vec![], folk: vec![],
    // Scratch: whoever reads one of these has just written it.
    pose: vec![], spare: [vec![], vec![]], blows: Default::default(), cut: Default::default(), touch: None, struck_by_blow: vec![], felt_by: vec![], spots: vec![],
    // The floor below is its seed and nothing else, and is drawn again when it is wanted.
    below: Below(None),
    // The lab's, and the lab is not saved.
    why: None, trial: None, draft: None, room: None, unharmed: false,
    // Only for whoever draws what fell between two steps: what has no line in it is drawn where it is.
    trail: Default::default(), door_motion: Default::default(), delver_motion: Default::default(), mob_motion: Default::default(),
    // Between two steps the player is somewhere.
    nobody: false, cries: vec![], surface_cuts: vec![], surface_openings: vec![], cave_openings: vec![], bore_cuts: vec![],
});
/// A floor that is being drawn. A copy of the world draws its own.
#[derive(Default)]
pub struct Below(pub Option<(Next, Drawing)>);
/// By a thread of its own; or, where there are none, by the steps of the world, a breath in each.
pub enum Drawing { Beside(std::thread::JoinHandle<Ahead>), Between(std::sync::Mutex<gem_matter::slow::Slow<Ahead>>), Done(Box<Ahead>) }
impl Drawing {
    /// The floor itself, whenever it is asked for: it is waited for, so that everybody has the same answer at the same step.
    fn made(self) -> Option<Drawing> { self.done().map(|f| Drawing::Done(f.into())) }
    fn on(&mut self) { if let Drawing::Between(f) = self && let Some(f) = f.get_mut().ok().and_then(|f| f.step()) { *self = Drawing::Done(Box::new(f)); } }
    /// One worker per world. A second player near another exit must not start a second worker.
    fn ready(&self) -> bool { match self { Drawing::Beside(t) => t.is_finished(), Drawing::Done(_) => true, Drawing::Between(_) => false } }
    fn done(self) -> Option<Ahead> { match self { Drawing::Beside(t) => t.join().ok(), Drawing::Between(f) => f.into_inner().ok().map(|f| f.finish()), Drawing::Done(f) => Some(*f) } }
}
impl Clone for Below { fn clone(&self) -> Below { Below(None) } }
#[derive(Clone, Copy)]
pub struct Noise { pub x: f32, pub y: f32, pub r: f32, pub mine: bool, /// Not a sound: it is meant for the Warden, and nobody else takes any notice.
    pub alarm: bool }
crate::pack::pack!(Noise { x, y, r, mine, alarm });
#[derive(Clone, Default)]
pub struct WardenMind { pub lured_until: f32, pub scent_at: f32, pub learned: bool, pub wounds: i32, pub back_at: f32, pub beat_at: f32, pub search: f32, pub kept_out: bool, pub braced_until: f32, pub bit_until: f32, /// When it last struck home and how often running, and until when it has turned away.
    pub struck_at: f32, pub struck: i32, pub away_until: f32,
    pub knocks: crate::knocks::Knocks }
crate::pack::pack!(WardenMind { lured_until, scent_at, learned, wounds, back_at, beat_at, search, kept_out, braced_until, bit_until, struck_at, struck, away_until, knocks });

pub fn angle_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI { std::f32::consts::TAU - d } else { d }
}

/// How high the middle of what is low lies over its feet: a rat, a barrel.
const LOW_MIDDLE: f32 = 0.35;

impl Player {
    /// Somebody with what they start with.
    pub(crate) fn arriving(delver: Delver) -> Player {
        let d = delver.info();
        Player {
            lives: d.lives, max_lives: d.lives, gems: d.gems, items: d.items.to_vec(), slots: d.slots, relics: d.relics.to_vec(),
            weapons: vec![Weapon::Sword, Weapon::Pistol], charges: CHARGES_START, oil: OIL_START, lamp_up: true, raise: 1., face: std::f32::consts::FRAC_PI_2,
            known: if delver == Delver::Ratcatcher { Item::ALL.iter().copied().filter(|i| i.info().family == Family::Device).collect() } else { vec![] },
            gear: crate::gear::Gear::brought(&d.kit), craft: crate::craft::Craft::brought(&d.kit), ether: d.kit.ether,
            ..Default::default()
        }
    }
}
impl World {
    pub fn new(seed: u32, delver: Delver) -> World {
        World::knowing(seed, delver, None)
    }
    /// The same for somebody who has found odd places before: see `crate::odd`.
    pub fn knowing(seed: u32, delver: Delver, known: Option<crate::odd::Known>) -> World {
        // enter builds the actual floor after the run has its odds. Nobody visits the placeholder.
        let mut w = World::arriving(seed, delver, blank(seed, 1, 1, 1, vec![]));
        w.odds = crate::odd::Odds::begun(seed, known);
        w.enter(1);
        w
    }
    /// Somebody with what they start with, and a floor that is not set up yet.
    pub(crate) fn arriving(seed: u32, delver: Delver, floor: Floor) -> World {
        #[cfg(feature = "test-costs")]
        crate::test_costs::world();
        let player = Player::arriving(delver);
        let mut w = World { party: Default::default(),
            seed, cycle: 0, delver, floor, depth: 1, phase: Phase::Play, phase_t: 0., time: 0., dwell: 0.,
            player, grains: vec![], fires: vec![], pair: None, building: Default::default(), pools: Default::default(), caldera: Default::default(), icehouse: Default::default(), flesh: Default::default(), drift: Default::default(), props: vec![], lost: vec![], lying: vec![], bowled: vec![], stores: vec![], met: Default::default(), fallen: vec![], growth: Default::default(), roots: Default::default(), life: Default::default(), mobs: vec![], lights: vec![], secrets: Default::default(), hoard: vec![], wonder: None, odds: Default::default(), alarm: 0., heat: 0., warden_says: "", toll: 0, prompt: None, notice: String::new(), notice_at: -99.,
            codex: Default::default(),
            hems: Default::default(),
            streams: Default::default(),
            slab: Default::default(), mapped: false, lore: lore_for(seed), arena: None, boss: None, memory: None, stats: Stats::default(), ended_by: "", fate: Default::default(), deeds: vec![], events: vec![], rung: Default::default(), tread: Default::default(), traces: Default::default(), mire: Default::default(), smoke: Default::default(), haven: Default::default(), landing: Default::default(), ways: Default::default(), home: Default::default(), shown: Default::default(), sky: crate::sky::Sky::new(seed), stars: Default::default(), gathered: Default::default(), snow: Default::default(), lake: Default::default(), leaves: Default::default(), litter: Default::default(), green: Default::default(), flies: Default::default(), sim: Hidden::default(),
            clouds: Default::default(),
            asleep: Default::default(),
            jobs: Default::default(),
        };
        w.sim.lore_seed = seed;
        w.know(Item::Bomb);
        w
    }

    /// Opens a floor: fresh ground, the toll it will ask, and the alarm this delver brings with them.
    pub(crate) fn enter(&mut self, depth: u32) {
        self.folk_clocks();
        if self.walks_over(depth) { return; }
        let from = self.depth;
        self.links_sleep();
        self.satchel_goes_ahead(depth);
        self.leaves();
        self.arrives(from, depth);
    }
    /// The same for somebody who has left where they were already, `from` how deep. Where they have been before is as they left it.
    pub(crate) fn arrives(&mut self, from: u32, depth: u32) {
        self.depth = depth;
        self.each(|w| { w.player.arms.new_floor(); w.player.using = None; });
        if self.keeps_place(depth) && let Some(l) = self.wakes(crate::places::PlaceId::of(depth, self.cycle)) { return self.comes_back(l, from); }
        let mut known = None;
        let floor = if depth == 0 { Floor::land(self.sky.seed) } else if depth > FLOORS { Floor::crown_chamber(self.seed) } else {
            match self.sim.below.0.take() { Some((n, made)) if (n.seed, n.depth, n.cycle) == (self.seed, depth, self.cycle) => made.done(), _ => None }.map_or_else(|| Floor::generate(self.seed, depth, Options::default()), |a| { known = Some(a.known); a.floor })
        };
        self.opens(floor, known);
        self.wake_working_floors();
    }
    /// Sets the world up on a floor that is drawn.
    pub(crate) fn open(&mut self, floor: Floor) { self.opens(floor, None); }
    fn opens(&mut self, floor: Floor, known: Option<Known>) { self.party_home(); self.by(0, |w| w.opens_one(floor, known)); }
    fn opens_one(&mut self, floor: Floor, known: Option<Known>) {
        let depth = self.depth;
        // Put both sides of the last excavation in the same survey, whichever entrance is used.
        if self.breaks() && depth >= FLOORS && !self.sim.lab { self.lie_found(&floor); }
        let hollows = if self.breaks() && depth > 0 && depth < FLOORS && !self.sim.lab { self.hollows(&floor) } else { vec![] };
        let fell = if self.breaks() && depth > 1 && depth <= FLOORS && !self.sim.lab { self.fell_out(&floor) } else { vec![] };
        self.floor = self.cut_ways(floor);
        self.stands_locker();
        self.stands_hoist();
        self.stands_village_bell();
        self.floor.lays_inn();
        self.floor.place = crate::places::PlaceId::of(depth, self.cycle);
        self.sim.links.bind_floor(&mut self.floor);
        self.landing_dig();
        if depth > 0 { crate::support::rig(&mut self.floor); }
        let (crumbs, mut off) = self.floor.finds_out(known);
        self.building = crate::building::Building::of(&self.floor, self.building.rev);
        for d in &self.floor.doors { if d.kind == DoorKind::Crack || d.kind == DoorKind::Vault || d.kind == DoorKind::Door {
            let solid = if d.kind == DoorKind::Crack { SOLID } else { 0 };
            for (x, y) in d.tiles() { self.floor.flags[(y * self.floor.w + x) as usize] |= OPAQUE | solid; }
        } }
        // What was on its way arrives; what the Warden holds it goes on holding, for it goes down with you.
        self.purse_fills();
        let old = std::mem::take(&mut self.sim);
        let f = || Field::new(&self.floor);
        self.sim = Hidden {
            rng: Some(Rng::named(self.seed, &format!("play{depth}:{}", self.cycle))), dirty: true, books_used: old.books_used, lore_seed: old.lore_seed, stolen: old.stolen,
            to_player: f(), to_target: f(), to_lure: f(), to_nest: f(), ear: Field::plain(&self.floor), to_errand: f(), errand_key: (usize::MAX, 0), next_id: 1, door_shut_at: vec![0.; self.floor.doors.len()],
            player_key: (usize::MAX, 0), target_key: (usize::MAX, 0, false), why: old.why, trial: old.trial, lab: old.lab, unharmed: old.unharmed, falls_free: old.falls_free, draft: old.draft, room: old.room, closes: old.closes, links: old.links,
            surface_cuts: old.surface_cuts, surface_openings: old.surface_openings, cave_openings: old.cave_openings, bore_cuts: old.bore_cuts, shaft_exits: old.shaft_exits, ..Default::default()
        };
        // Sound goes over edges.
        self.sim.ear.feet = None;
        self.party_opens();
        self.each(|w| {
            w.sets_down(w.floor.start.0, w.floor.start.1);
            let p = &mut w.player;
            (p.keys, p.kits, p.ill, p.mends) = (0, KITS, 0., 0.);
        });
        self.toll = self.floor.toll;
        self.alarm = if depth > FLOORS || depth == 0 { 0. } else { (depth - 1) as f32 * 0.5 + self.delver.info().alarm };
        self.slate_follows();
        self.dwell = 0.;
        self.haven = Default::default();
        self.mapped = false;
        (self.arena, self.memory, self.boss, self.prompt) = (None, None, None, None);
        self.stats.floor_lamp = false;
        self.mobs.clear();
        self.grains.clear();
        // All there may ever be, now: growing it later would show.
        self.grains.reserve(crate::tuning::ether::GRAINS_MAX);
        self.sim.heaps.clear();
        self.fires.clear();
        self.props.clear();
        self.slab = self.slab.cleared();
        self.lost.clear();
        self.sim.darts.clear();
        self.lying.clear();
        self.bowled.clear();
        self.caldera = Default::default();
        self.icehouse = Default::default();
        self.lights.clear();
        self.pools = crate::wet::Pools::dry(&self.floor, self.pools.rev);
        // Before anybody asks what is wet: till then it is the water of the floor before.
        self.stream_opens();
        self.senses_open();
        self.weather_lays();
        self.stars_lay();
        self.gathered = Default::default();
        let wisps = self.floor.nature_wisps();
        for (i, s) in self.floor.spawns.clone().into_iter().enumerate() {
            // Further down more of them were gaoler's men.
            let clad = s.kind == MobKind::Bonehand && depth > 1 && (s.x as u32 * 7 + s.y as u32 * 13).wrapping_add(self.seed) % 6 < depth;
            // Some pools have a light over them, and those are cold.
            let kind = if wisps.contains(&i) { MobKind::Wisp } else { s.kind };
            self.spawn(kind, s.x, s.y).clad = clad;
            let shield = self.dealt_shield(clad, s.x, s.y);
            if let Some(m) = self.mobs.last_mut() { m.shield = shield; }
        }
        self.growth = crate::wet::Pools::dry(&self.floor, self.growth.rev);
        self.roots = Default::default();
        self.stores_fill();
        self.lay_out(crumbs);
        crate::icehouse::settle(self);
        self.landing_lays();
        self.picks_lay();
        self.growth_lay();
        self.hems_lay();
        self.climbs_lay();
        self.green_lay();
        self.flies_lay();
        self.appetite_people();
        self.life_lay();
        if depth > 0 {
            self.being_settle();
            self.pair_lays();
            self.lay_odd();
            self.lay_wonder(&mut off);
            self.hide_secrets();
            self.lay_hoard();
            self.first_settle();
            self.clear_landing();
        } else {
            (self.secrets, self.hoard, self.wonder, self.odds.here, self.pair) = (Default::default(), vec![], None, None, None);
            crate::prospect::weather(self);
            self.folk_settle();
            self.hooks_turn();
            self.house_wants();
        }
        self.support_settles();
        self.flow_stills();
        crate::icehouse::lay(self);
        crate::gullet::lay(self);
        crate::adrift::lay(self);
        crate::caldera::lay(self);
        self.ground_lay(&hollows);
        self.heaps_under(&fell);
        self.cages_lay(&mut off);
        // A wonder raised the roof or a cage opened an alcove. Lay those walls just once, before the chains and chips.
        if off.forgot() { self.floor.walls_follow(); }
        self.asks_lay();
        self.ropes_lay();
        self.machines_lay(off);
        let (tears, spoil) = self.torn_masonry();
        self.spent_masonry();
        self.roots_lay(&tears);
        if !spoil.is_empty() {
            for pile in spoil { self.pour(pile.stuff, pile.x, pile.y, pile.much); }
            self.heaps_rest();
            // What came out of the walls may lie on crumbs, and what that adds on the next tile's.
            for _ in 0..8 { self.crumbs_covered(true); }
        }
        self.roots_bedded();
        self.furnish_works();
        self.warden_gone_gives();
        if depth > FLOORS {
            let hp = BOSS_HP * power(self.cycle);
            let at = self.mobs.iter_mut().find(|m| m.kind == MobKind::Crown).map_or((13.5, 12.5), |m| { (m.hp, m.max_hp) = (hp, hp); (m.x, m.y) });
            self.boss = Some(Boss { hp, max: hp, x: at.0, y: at.1, beat: 0, warning: false, progress: 0., outer: false, radius: BOSS_RADIUS, crown: crate::crown::Crown::at(at.0, at.1) });
        }
        self.landing_opens();
        if depth > 0 { self.roosts_fill(); }
        // Arrive looking at something: whatever sits on the throne, or down the longest view there is.
        let (x, y) = self.floor.start;
        self.player.face = match &self.boss {
            None if depth == 0 => -std::f32::consts::FRAC_PI_2,
            Some(b) => (b.y - y).arctangent2(b.x - x),
            None if self.landing.on => self.landing_faces().unwrap_or(0.),
            None => self.long_view(x, y),
        };
        self.emit(Ev::FloorStart, self.player.x, self.player.y, depth as f32);
        self.rebuild();
        self.ground_lands();
        self.party_lands();
        self.party_lights();
        self.commission();
        // Last of all: what it is made of and the number it gets are nothing to anybody else.
        self.wrought_lays();
        self.write_checkpoint();
    }

    /// Drawing a floor takes several frames, so the next one is begun beside the game when the player finds the way down.
    /// A floor is its seed and options and nothing else: whether this is done, or when it is ready, changes nothing.
    fn look_below(&mut self) {
        let to = self.next_way();
        match (self.sim.below.0.take(), to) {
            (Some((n, d)), Some(to)) if n != to && d.ready() => match if n.is(&to) { d.done() } else { None } {
                // They come there another way than it seemed. The floor is the same, and is not drawn again.
                Some(a) => self.makes_ready(to, crate::ahead::readies(a.floor, to)),
                None => self.makes_ready(to, crate::ahead::draws(to)),
            },
            (Some((n, mut d)), _) => { d.on(); self.sim.below.0 = Some((n, d)); }
            (None, Some(to)) => self.makes_ready(to, crate::ahead::draws(to)),
            (None, None) => {}
        }
    }
    fn makes_ready(&mut self, of: Next, work: impl Future<Output = Ahead> + Send + 'static) {
        // On the web, or if the OS cannot spare a thread, make progress between steps.
        use gem_matter::slow::{Slow, now};
        let made = if cfg!(target_arch = "wasm32") {
            Drawing::Between(Slow::new(work).into())
        } else {
            std::thread::Builder::new().spawn(move || now(work))
                .map_or_else(|_| Drawing::Between(Slow::new(crate::ahead::draws(of)).into()), Drawing::Beside)
        };
        self.sim.below.0 = Some((of, made));
    }
    /// Finish just the work already started, without guessing another route.
    pub fn finish_ahead(&mut self) {
        if let Some((of, d)) = self.sim.below.0.take() { self.sim.below.0 = d.made().map(|d| (of, d)); }
    }
    /// The next floor down, as it will be.
    pub(crate) fn below(&mut self) -> Option<&Floor> {
        self.draws_below(false);
        self.finish_ahead();
        if let Some(f) = self.existing_floor(self.next_down(false)) { return Some(f); }
        match &self.sim.below.0 { Some((n, Drawing::Done(f))) if n.is(&self.next_down(false)) => Some(&f.floor), _ => None }
    }
    /// `stair`: for somebody who goes down by it, and not through the floor.
    pub(crate) fn draws_below(&mut self, stair: bool) {
        if self.depth >= FLOORS || self.sim.below.0.is_some() { return; }
        let of = self.next_down(stair);
        if self.existing_floor(of).is_none() { self.makes_ready(of, crate::ahead::draws(of)); }
    }

    pub(crate) fn spawn(&mut self, kind: MobKind, x: f32, y: f32) -> &mut Mob {
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        let face = self.rng().between(-3.1, 3.1);
        let m = self.mob_at(id, kind, x, y, face);
        self.mobs.push(m);
        self.mobs.last_mut().unwrap()
    }

    pub(crate) fn mob_at(&self, id: u32, kind: MobKind, x: f32, y: f32, face: f32) -> Mob {
        let hp = match kind { MobKind::Warden => WARDEN_HP, MobKind::Harrier => HARRIER_HP, MobKind::Bonehand => BONE_HP, MobKind::Husk => crate::tuning::ether::HUSK_HP, MobKind::Crown => BOSS_HP, k if crate::folk::is(k) => folk::HP, _ => crate::beings::nature(kind).map_or(1, |n| n.hp) } * power(self.cycle);
        let mode = match kind { k if crate::beings::nature(k).is_some_and(|n| n.sleeps) => Mode::Sleep, MobKind::Bonehand => Mode::Sleep, MobKind::Warden | MobKind::Rat | MobKind::Louse | MobKind::Stoat | MobKind::Olm | MobKind::Chiton | MobKind::Moth => Mode::Wander, MobKind::Harrier | MobKind::Cutpurse => Mode::Away, _ => Mode::Idle };
        let z = self.floor.ground_at(x, y);
        Mob {
            id, kind, x, y, px: x, py: y, h: 0., z, pz: z, vz: 0., stood: (x, y), face: if matches!(kind, MobKind::Keeper | MobKind::Crown) { 1.57 } else { face }, mode, t: 0., hp, max_hp: hp,
            moving: false, hurt_until: 0., since: 1., room: self.floor.room_of(x, y), gone: matches!(kind, MobKind::Harrier | MobKind::Cutpurse), v: if kind == MobKind::Sentry { face } else { 0. },
            clad: false, body: ether::Body::default(), was: Default::default(), tx: x, ty: y, timer: 0., wounds: 0, flag: false, wits: Default::default(),
            maw: vec![], fed: 0., lungs: Default::default(), slips: (0., 0.), flung: (0., 0.), drive: (0., 0.), limp: None, stuck: 0., rejoin: Default::default(), clump: None,
            shield: None, soul: crate::life::Soul { temper: crate::life::Temper::born(self.seed, self.depth, id), ..Default::default() },
        }
    }

    // ------------------------------------------------------------ small helpers
    pub(crate) fn rng(&mut self) -> &mut Rng { self.sim.rng.get_or_insert_with(|| Rng::new(1)) }
    pub(crate) fn gun_fired(&mut self, w: Weapon) {
        let p = &self.player;
        self.events.push(Event { kind: Ev::Shoot, x: p.x, y: p.y, n: w as usize as f32, cells: (self.seated() as u64) << 1 | p.weapon_hand().index() as u64, ..Default::default() });
    }

    pub(crate) fn emit(&mut self, kind: Ev, x: f32, y: f32, n: f32) { self.events.push(Event { kind, x, y, n, ..Default::default() }); }
    pub(crate) fn say(&mut self, text: impl Into<String>) {
        self.notice = text.into();
        self.notice_at = self.time;
        self.emit(Ev::Notice, self.player.x, self.player.y, 0.);
    }
    pub(crate) fn deed(&mut self, d: Deed) {
        if !self.deeds.contains(&d) { self.sky.heard(d); self.deeds.push(d); self.emit(Ev::DeedDone, self.player.x, self.player.y, d as usize as f32); }
    }
    pub(crate) fn noise(&mut self, x: f32, y: f32, r: f32, mine: bool) { let r = r * self.sky_hushes(x, y) * self.haven_hushes(x, y); self.sim.noises.push(Noise { x, y, r, mine, alarm: false }); if !self.sim.links.holes.is_empty() { self.sim.cries.push(Noise { x, y, r, mine, alarm: false }); } self.wonder_hums(r); }
    pub(crate) fn rouse(&mut self, by: f32) {
        // Nothing that is done in a haven is heard of.
        if by > 0. && self.in_haven(self.player.x, self.player.y) { return; }
        self.stirs(by);
    }
    /// The same wherever one is: a gem out of its place is missed through any door.
    pub(crate) fn stirs(&mut self, by: f32) {
        // Under the sky there is nobody to rouse.
        if self.is_above() { return; }
        let was = self.alarm;
        self.alarm = (self.alarm + by).clamp(0., ALARM_MAX);
        if self.alarm > was { self.emit(Ev::AlarmUp, self.player.x, self.player.y, self.alarm); }
        if was < ALARM_HUNTS && self.alarm >= ALARM_HUNTS { self.say("The Warden has your scent now."); }
    }
    pub(crate) fn band_of(&self, p: &Player) -> usize { if self.time < p.gloom_until { 4 } else { band_for(p.oil, p.lamp_up && p.raise >= 1.) } }
    pub fn band(&self) -> usize { self.band_of(&self.player) }
    pub fn sees_veins(&self) -> bool { self.band() >= 3 }
    pub fn sees_cracks(&self) -> bool { self.band() >= 4 }
    pub fn knows(&self, i: Item) -> bool { i == Item::ThrowingStar || self.player.known.contains(&i) }
    pub(crate) fn know(&mut self, i: Item) {
        if self.knows(i) { return; }
        self.player.known.push(i);
        if Item::ALL.iter().all(|i| matches!(i.info().family, Family::Device | Family::Bomb) || self.knows(*i)) { self.deed(Deed::EveryDraught); }
    }
    /// "a cursed cloudy potion", "a Wire Snare".
    pub fn name_of(&self, i: Item) -> String {
        let (word, bare) = (self.lore.charge[i as usize].word(), self.plain_name(i));
        if !word.is_empty() { return format!("a {word} {bare}"); }
        format!("{} {bare}", if bare.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
    }
    /// In as few words as tell it from the others: "cursed cloudy potion", "scroll KHOR VELUM".
    pub fn short_name(&self, i: Item) -> String {
        let (word, bare) = (self.lore.charge[i as usize].word(), self.plain_name(i).replacen("scroll marked ", "scroll ", 1));
        if word.is_empty() { bare } else { format!("{word} {bare}") }
    }
    /// The same after "your": "cloudy potion", "Wire Snare".
    pub fn plain_name(&self, i: Item) -> &str {
        if self.knows(i) { return i.info().name; }
        let look = &self.lore.unknown[i as usize];
        look.strip_prefix("an ").or_else(|| look.strip_prefix("a ")).unwrap_or(look)
    }
    /// What the floor makes of the time spent on it and of the noise. Noise shows at once in the alarm, so it is not quiet then.
    pub fn heat_name(&self) -> &'static str {
        let band = heat_band(self.heat);
        if band == 0 && self.alarm.round() >= 1. { "the floor is stirring" } else { HEAT_BANDS[band].1 }
    }
    pub(crate) fn free_near(&self, x: f32, y: f32) -> (f32, f32) {
        let (cx, cy) = (x.floor(), y.floor());
        for r in 0..5 { for dy in -r..=r { for dx in -r..=r {
            let (tx, ty) = (cx + dx as f32 + 0.5, cy + dy as f32 + 0.5);
            let i = self.floor.idx(tx, ty);
            if self.floor.tiles[i].open() && self.floor.flags[i] & SOLID == 0 && !self.floor.things.iter().any(|t| !t.gone && self.floor.idx(t.x, t.y) == i) { return (tx, ty); }
        } } }
        (x, y)
    }
    pub(crate) fn spot_in(&mut self, room: usize) -> (f32, f32) {
        let r = self.floor.rooms[room].clone();
        for _ in 0..40 {
            let (x, y) = (self.rng().int(r.x, r.x + r.w - 1) as f32 + 0.5, self.rng().int(r.y, r.y + r.h - 1) as f32 + 0.5);
            let i = self.floor.idx(x, y);
            if self.floor.room_at[i] == room as i16 && !self.sim.shun.get(i).copied().unwrap_or(false) && self.floor.flags[i] & SOLID == 0 { return (x, y); }
        }
        self.free_near(r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.)
    }

    pub(crate) fn walk_changed_at(&self, i: usize) -> bool {
        self.floor.tall && self.sim.to_player.feet.as_deref().is_none_or(|feet| feet.changed_at(&self.floor, i))
    }

    /// Recomputes where bodies and sound may go when something changes their routes.
    pub(crate) fn rebuild(&mut self) {
        let (f, s) = (&self.floor, &mut self.sim);
        s.spans_ask |= f.decks.iter().any(|d| matches!(d.span, crate::plot_work::SPAN | crate::plot_work::footbridge::SPAN)
            || crate::plot_work::shelter::roof_span(d.span));
        s.dirty = false;
        s.rev += 1;
        let n = f.tiles.len();
        for v in [&mut s.walk, &mut s.thru, &mut s.shun, &mut s.deaf] { v.resize(n, true); }
        for i in 0..n {
            let g = f.flags[i];
            s.walk[i] = g & SOLID != 0;
            s.deaf[i] = g & SOLID != 0 && g & OPAQUE != 0;
        }
        if f.tall { let feet = crate::heights::Feet::of(f); for to in [&mut s.to_player, &mut s.to_target, &mut s.to_lure, &mut s.to_nest, &mut s.to_errand].into_iter().chain(s.rounds.iter_mut().map(|r| &mut r.1)) { to.feet = feet.clone(); } }
        s.thru.copy_from_slice(&s.walk);
        for d in &f.doors { for (x, y) in d.tiles() {
            let i = (y * f.w + x) as usize;
            if d.locked { s.walk[i] = true; s.thru[i] = true; }
            if d.barred || d.grate_until > self.time || self.flesh.grips(d) { s.walk[i] = true; }
        } }
        crate::ground::holes(f, &mut s.walk, &mut s.thru);
        self.lake.ways(&mut s.walk, &mut s.thru);
        self.streams.ways(f, &mut s.walk, &mut s.thru);
        for (i, _) in &s.iced { for (x, y) in f.doors[*i].tiles() { s.walk[(y * f.w + x) as usize] = true; } }
        s.shun.copy_from_slice(&s.walk);
        for room in s.wards.iter().map(|w| w.0).chain(self.party.havens(&self.haven, self.floor.place).filter(|h| h.holds).map(|h| h.room as usize)) { for i in 0..n { if f.room_at[i] == room as i16 { s.shun[i] = true; } } }
        if s.warden.learned { for t in &f.things { if crate::traps::live(t) || t.kind == ThingKind::Vent && t.on || t.kind == ThingKind::Slab { s.shun[f.idx(t.x, t.y)] = true; } } }
    }

    pub(crate) fn unblock(&mut self, x: f32, y: f32) { self.solidify(x, y, false); }
    pub(crate) fn solidify(&mut self, x: f32, y: f32, on: bool) {
        let i = self.floor.idx(x, y);
        if on { self.floor.flags[i] |= SOLID } else { self.floor.flags[i] &= !(SOLID | ROUND) }
        self.sim.dirty = true;
    }

    // ------------------------------------------------------------ the step
    pub fn step(&mut self, input: &Input) { self.step_party(std::slice::from_ref(input)); }
    /// One step, with an input for each seat. Whoever gets none does nothing.
    pub fn step_party(&mut self, inputs: &[Input]) {
        let given = self.party_given(inputs);
        if !self.sim.links.others() {
            let mut goes = vec![];
            if self.phase == Phase::Play && !self.sim.flying_shafts.is_empty() { self.follow_flying_shafts(&mut goes); }
            self.steps(&given, Default::default());
            goes.append(&mut self.sim.shaft_exits);
            for g in goes { self.gives_over(g); }
        } else if self.party.alone() { self.steps_all(&given); } else { self.steps_apart(&given); }
        self.sit(0);
        self.send_surface_cuts();
    }
    pub(crate) fn steps(&mut self, given: &crate::party::Given, nearby: crate::links::NearbyFloors<'_>) {
        self.sim.cries.clear();
        self.sim.felt_by.clear();
        let input = &given.any;
        #[cfg(feature = "test-costs")]
        crate::test_costs::step();
        let input = &input.sane();
        let _rows = gem_matter::trial::read(self.sim.trial);
        self.shown();
        self.why_begin();
        let said = self.events.len();
        self.phase_t += DT;
        self.sim.door_motion.clear();
        self.sim.delver_motion.clear();
        self.sim.mob_motion.clear();
        match self.phase {
            Phase::Play => {}
            Phase::Descend => { if self.phase_t > 3.4 || self.landing.on && self.phase_t > crate::tuning::landing::DARK || self.phase_t > 0.8 && (input.use_ || input.attack) { self.phase = Phase::Play; self.phase_t = 0.; } return; }
            Phase::Crossroads | Phase::Won => return self.look_below(),
            _ => return,
        }
        let place = self.floor.which();
        self.starts_delver_paths();
        self.sim.mob_motion.begin();
        self.time += DT;
        if !self.landing_waits() { self.dwell += DT; }
        if self.depth == 0 { self.note_open(); }
        self.stats.seconds += DT;
        for k in 0..self.seats() {
            let input = &given.all[k];
            if !self.party_turn(k, input) { continue; }
            self.move_player(input);
            if !self.player.motion.swim && !self.player.climbing() {
                let from = (self.player.x, self.player.y, self.player.z);
                self.player_falls();
                self.fell_delver(from);
            }
            self.walks_down_gate();
            if self.phase != Phase::Play { return; }
            if k == 0 || self.sim.below.0.is_none() { self.look_below(); }
            self.fate_acts(true);
            self.sim.pitch = input.pitch.clamp(-1.3, 1.3);
            self.sim.pitch += self.player.wounds.waver(self.time);
            if !self.player.climbing() {
                let before = Input { aim: input.aim, pitch: input.pitch, ..Default::default() };
                let input = if input.loadout != 0 { self.loadout_control(input.loadout); &before } else { input };
                let input = self.item_step(input);
                let primary = input.combat && input.attack;
                let input = self.choose_weapon_hand(&input);
                let input = self.combat_input(input, primary);
                let hands = self.hands(&input);
                self.actions(&hands);
            } else { self.player.wield.set_lift(None); }
            self.torches_step();
            self.why_mark("you");
            self.power_button(input.power);
            self.fate_acts(false);
            if self.phase != Phase::Play { self.fate_step(); }
            if self.phase != Phase::Play { return; }
        }
        self.party_turned();
        self.sim.delver_motion.at_doors();
        self.doors();
        self.things(nearby);
        self.sits_back();
        self.support_step();
        self.decks_step();
        self.spans_step();
        self.frame_step();
        self.building_step(nearby);
        self.beds_step();
        self.seeps_step();
        self.walls_step();
        self.walls_burn();
        self.walls_dissolve();
        self.pools_bite();
        self.beams_burn();
        self.events_step();
        self.ground_step();
        if self.phase != Phase::Play { return; }
        self.cages_step();
        self.doors_burn();
        self.arena();
        self.memory();
        self.each(|w| { w.haven_step(); });
        self.landing_step();
        if self.sim.dirty { self.rebuild(); }
        self.each(|w| {
            let at = w.player_place();
            let key = (at, w.sim.rev);
            if key != w.sim.player_key {
                w.sim.player_key = key;
                let s = &mut w.sim;
                s.to_player.flood_from(at, &s.walk, nav::FAR - 1);
            }
        });
        self.why_mark("building");
        if !self.landing_waits() { self.mobs_step(); self.crumbs_kicked(); self.life_step(); self.mire_step(); }
        self.why_mark("creatures");
        self.ether_step();
        self.garden_work_step();
        self.why_mark("body heat");
        self.senses_step();
        self.clouds_step();
        self.poison_step();
        self.wilful_step();
        self.lode_step();
        self.void_step();
        self.boss();
        self.sits_back();
        self.hear();
        self.heat();
        self.party_lights();
        self.each(|w| { if w.lies_down() { return; } if w.phase == Phase::Play { let now = w.target().map(|t| t.1); let was = std::mem::replace(&mut w.prompt, now); w.satchel_warns(was.as_ref()); } });
        self.each(|w| { w.fate_step(); });
        self.each(World::uniques_step);
        self.lying_blades_dry();
        self.flakes_step(said);
        self.crumbs_covered(false);
        self.why_mark("the rest");
        self.why_end();
        if self.phase == Phase::Play && self.floor.which() == place {
            self.sim.door_motion.ends(place, self.time);
            self.ends_delver_paths(place);
            self.seals_forced_draw();
            self.sim.mob_motion.ends(place, self.time);
        }
    }

    fn move_player(&mut self, input: &Input) {
        let stays = Input { mx: 0., my: 0., jump: false, sprint: false, ..*input };
        let input = if self.roots_hold(input) { &stays } else { input };
        let (time, band) = (self.time, self.band());
        let held = self.root_drags(self.player.x, self.player.y);
        let holds = self.grips(self.player.x, self.player.y);
        let wades = self.mire_slows_me();
        let wet = self.player_place() < self.floor.tiles.len() && self.wades(self.player.x, self.player.y);
        let snow = self.snow_drags(self.player.x, self.player.y);
        use crate::tuning::traversal::*;
        let load = self.player.carry_class(self.arm_on_floor());
        let handling = load.gait(true) * self.player.wounds.gait(true);
        if self.starts_move(input, handling, holds) { return; }
        let surface = self.swim_floats(input, handling);
        let swimming = surface.is_some();
        let in_lake = swimming && self.floor.tile(self.player.x, self.player.y) == Tile::Water
            && self.deep_water(self.floor.idx(self.player.x, self.player.y));
        let current = if swimming {
            let (x, y) = self.current(self.player.x, self.player.y);
            let scale = SWIM_SPEED * handling * CURRENT_SHARE;
            let share = scale / x.hypotenuse(y).larger(scale);
            let (tow_x, tow_y) = self.towline_pull(input, handling);
            (x * share + tow_x, y * share + tow_y)
        } else { (0., 0.) };
        let p = &mut self.player;
        let before = p.act_t;
        if p.swing.hold > 0. { p.swing.hold -= DT; } else { p.act_t += DT; }
        let len = input.mx.hypotenuse(input.my);
        let (mut mx, mut my) = if len > 1. { (input.mx / len, input.my / len) } else { (input.mx, input.my) };
        let busy = matches!(p.act, Act::Attack | Act::Kick | Act::Parry | Act::Charge);
        let using = p.using.is_some();
        p.moving = len > 0.1;
        p.sprinting = p.moving && input.sprint && !busy && !using && !p.motion.low && p.motion.bend == 0. && !swimming;
        let mired = time < p.mire_until;
        let mut speed = (if p.sprinting { DASH } else { WALK }) * load.gait(p.sprinting);
        if time < p.swift_until { speed *= SWIFT; }
        if mired { speed *= MIRE; }
        if held && !mired { speed *= crate::tuning::changes::briar::DRAGS; }
        if p.act == Act::Kick { speed *= if p.act_t < p.kick_windup() { kick::STEPS_IN } else { kick::STANDS }; } else if busy { speed *= 0.5; }
        if using { speed *= crate::tuning::item_use::PACE; }
        if wet { speed *= 0.85; }
        speed *= snow;
        // Of a bad leg and a bad floor the worse one tells, not both.
        let (gait, ground) = (p.wounds.gait(p.sprinting), if mired { MIRE } else { 1. } * if wet { 0.85 } else { 1. } * snow);
        if gait < ground { speed *= gait / ground; }
        // What is carried tells too, but all of it together costs a sprint no more than mire does by itself: whoever runs gets away.
        if p.sprinting {
            let (laden, worse) = (load.gait(true), gait.smaller(ground));
            let least = MIRE.smaller(laden).smaller(worse);
            if laden * worse < least { speed *= least / (laden * worse); }
        }
        speed *= 1. - (1. - LOW_GAIT) * p.motion.bend;
        if swimming { speed = SWIM_SPEED * handling; }
        self.sim.wants = (mx * speed, my * speed);
        speed *= wades;
        if time < self.sim.reels_until { speed *= crate::tuning::falls::REELING; }
        let reels = time < self.sim.reels_until;
        let one_leg = p.act == Act::Kick && p.act_t >= p.kick_windup() || p.act == Act::Hurt && reels;
        // Nothing to push off from in the air, whatever lies under it.
        let grip = (FOOTING * DT * if swimming { SWIM_GRIP } else if p.vz != 0. { crate::tuning::falls::STEERS } else { holds } * if one_leg { kick::ON_ONE_LEG } else { 1. }).smaller(1.);
        if p.motion.slide {
            let fast = p.vx.hypotenuse(p.vy);
            let left = (fast - SLIDE_DRAG * holds * (2. - handling) * DT).larger(0.);
            let steer = SLIDE_STEER * DT;
            let (x, y) = (p.vx + (mx * fast - p.vx) * steer, p.vy + (my * fast - p.vy) * steer);
            let fraction = left / x.hypotenuse(y).larger(fast);
            (p.vx, p.vy) = (x * fraction, y * fraction);
        } else {
            let footwork = if swimming { (0., 0.) } else { p.swing_step_between(before, p.act_t) };
            let current = if footwork == (0., 0.) { current } else {
                let (s, c) = input.aim.unwrap_or(p.face).sine_cosine();
                let pace = handling * holds.smaller(1.) / DT;
                ((footwork.0 * c - footwork.1 * s) * pace, (footwork.0 * s + footwork.1 * c) * pace)
            };
            p.vx += (mx * speed + current.0 - p.vx) * grip;
            p.vy += (my * speed + current.1 - p.vy) * grip;
        }
        if p.moving && let Some(l) = crate::adrift::leans(&self.drift, &self.floor, p.x, p.y) { (p.vx, p.vy) = (p.vx + l.0 * speed * grip, p.vy + l.1 * speed * grip); }
        (mx, my) = (p.vx * DT, p.vy * DT);
        match input.aim { Some(a) if !p.motion.air_kick => p.face = a, None if p.moving && !busy => p.face = input.my.arctangent2(input.mx), _ => {} }
        if p.act == Act::Hurt && p.act_t < 0.18 && !reels { (mx, my, p.vx, p.vy) = (0., 0., 0., 0.); }
        // The body's width still meets the bank. In a deep lake tile the floor grid holds
        // the water's rim height, so the horizontal collision test goes at that height.
        let z = surface.map_or(p.z, |h| {
            let roof = self.floor.roof_over(p.x, p.y, p.z);
            let bank = if in_lake { h + crate::land::SUNK } else { h - SWIM_BANK };
            p.z.larger(bank.smaller(roof - p.headroom()))
        });
        (mx, my) = crate::wall_pose::wait_for_swing(&self.floor, &self.building.leaves, &self.sim.door_shut_at, time, p, mx, my);
        self.slide_player(z, mx, my, false);
        let p = &mut self.player;
        let gone = (p.x - p.px).hypotenuse(p.y - p.py);
        // Speed is what the walls allowed.
        (p.vx, p.vy) = ((p.x - p.px) / DT, (p.y - p.py) / DT);
        p.act = match p.act {
            Act::Attack if p.act_t < p.attack_pose_time() => Act::Attack,
            Act::Parry | Act::Charge => p.act,
            Act::Kick if p.act_t < kick::LASTS => Act::Kick,
            Act::Hurt if p.act_t < 0.28 => Act::Hurt,
            was => {
                let now = if !p.moving { Act::Idle } else if p.sprinting { Act::Run } else { Act::Walk };
                if was != now { p.act_t = 0.; }
                now
            }
        };
        if p.act != Act::Kick { p.motion.air_kick = false; }
        self.sim.still = if gone > 0.004 { 0. } else { self.sim.still + DT };

        // Feet.
        if p.vz == 0. && !p.motion.slide && !swimming { self.sim.stride += gone; }
        let (x, y, run, way) = (p.x, p.y, p.sprinting, p.vy.arctangent2(p.vx));
        let hush = (if mired { 0.2 } else { 1. }) * (1. - (1. - LOW_HUSH) * p.motion.bend);
        // Who weighs little steps further, and hardly to be heard.
        let step = self.step_weighs();
        if self.sim.stride > (if run { 1.25 } else { 0.9 }) / step.sqrt() {
            self.sim.stride = 0.;
            self.emit(if wet { Ev::Splash } else { Ev::Step }, x, y, run as u8 as f32);
            self.tread_mine();
            self.cold_step(x, y);
            if run { use crate::tuning::drifts::*; self.heaps_flung(x, y, KICK, KICKED, 1.6, Some(way)); }
            let r = if run { noise::SPRINT } else if wet { noise::SPLASH * 0.6 } else { noise::WALK };
            let soft = self.growth_hush(x, y) * self.green_hush(x, y);
            let gear = &self.player.gear;
            let (loud, plates) = (gear.loud() * self.player.limbs.loud(), gear.clink(self.player.arms.lining));
            if plates > 0 { self.events.push(Event { kind: Ev::Clink, x, y, n: run as u8 as f32, cells: plates, ..Default::default() }); }
            self.noise(x, y, r * hush * loud * soft * step, true);
        }

        if self.player.motion.slide { self.slide_meets(); }

        // The lamp.
        let gloomy = time < self.player.gloom_until;
        if input.lamp { self.tends_lantern(); }
        let p = &mut self.player;
        if p.lamp_up { p.raise = (p.raise + DT / RAISE_S).smaller(1.); self.sim.lamp_for += DT; if self.sim.lamp_for > 8. { self.stats.floor_lamp = true; } }
        if p.lamp_up && p.oil <= 0. { p.lamp_up = false; p.raise = 0.; self.say("The lantern is empty, and goes out."); }
        let lit = BANDS[band_for(self.player.oil, self.player.lamp_up && !gloomy)].sees * if self.player.lamp_up { self.lamp_wick().far } else { 1. };
        let p = &mut self.player;
        let goal = BANDS[4].sees + (lit - BANDS[4].sees) * p.raise;
        p.sees += (if gloomy { BANDS[4].sees } else { goal } - p.sees) * 0.15;
        let _ = band;

        // Rooms.
        let room = self.floor.room_of(x, y);
        if room != self.player.room {
            self.player.room = room;
            if room >= 0 { self.enter_room(room as usize); }
        }
    }

    pub(crate) fn tends_lantern(&mut self) {
        let (x, y) = (self.player.x, self.player.y);
        self.player.arms.shutter = false;
        if !self.player.lamp_hand_free() { self.say("The lantern's hand is occupied."); }
        else if self.time < self.player.gloom_until { self.say("The lantern will not catch. Find a lit brazier."); }
        else if self.player.lamp_up { self.player.lamp_up = false; self.player.raise = 0.; self.goes_out(x, y, 0.); }
        else if self.player.oil < RAISE_OIL { self.say("Too little in the lantern to raise it."); self.emit(Ev::Deny, x, y, 0.); }
        else { self.player.lamp_up = true; self.player.raise = 0.; self.player.oil -= RAISE_OIL; self.emit(Ev::LampUp, x, y, 0.); }
    }

    pub(crate) fn enter_room(&mut self, id: usize) {
        let first = !self.floor.rooms[id].visited;
        self.floor.rooms[id].visited = true;
        if self.player.lamp_up && self.dwell > 0.5 && self.depth > 0 { let takes = if first { OIL_NEW_ROOM } else { OIL_KNOWN_ROOM }; self.player.oil = (self.player.oil - takes / self.lamp_wick().lasts).larger(0.); }
        for l in self.floor.rooms[id].links.clone() { if self.floor.rooms[l].kind != RoomKind::Secret { self.floor.rooms[l].charted = true; } }
        if first && self.depth > 0 { self.stats.rooms += 1; }
        self.emit(Ev::EnterRoom, self.player.x, self.player.y, id as f32);
        if first && self.depth > 0 && self.floor.rooms[id].kind == RoomKind::Secret { self.deed(Deed::ThroughWall); }
        if first && self.dwell > 1. && self.depth > 0 { match self.floor.rooms[id].kind {
            RoomKind::Shop => self.say(match self.wanted() { Some(c) => format!("A man with a counter, this far down. He is short of {}.", c.stuff.row().name), None => "A man with a counter, this far down. He does not ask.".into() }),
            RoomKind::Arena => self.say("A plinth, and two gems on it. The floor around it is scored in circles."),
            RoomKind::Exit if self.depth == FLOORS => self.say("The last stair, and its Keeper. A bomb brings it to one knee."),
            RoomKind::Exit => self.say(format!("The way down. The door asks {} gems.", self.toll)),
            RoomKind::Vault => self.say("Nobody has been in here for a long time."),
            RoomKind::Secret => self.say("The map does not show this room."),
            _ => {
                // The first of its kind on the floor says what it was; after that one knows the look of it.
                let p = self.floor.site(id).purpose;
                let known = self.floor.rooms.iter().any(|r| r.id != id && r.visited && self.floor.site(r.id).purpose == p);
                if let Some(line) = self.works_line(id) { self.say(line); } else if let Some(m) = self.floor.made_of(id) { self.say(m.line()); } else if !known && !p.line().is_empty() { self.say(p.line()); }
            }
        } }
    }

    fn actions(&mut self, input: &Input) {
        let (x, y, time) = (self.player.x, self.player.y, self.time);
        if input.throw_arm {
            self.player.wield.set_lift(None);
            let e = self.throw_held_arm();
            if !e.is_empty() { self.say(e); self.emit(Ev::Deny, x, y, 0.); }
            return;
        }
        let (slow, sore) = (self.player.wounds.slowness(), self.player.wounds.soreness());
        // Swing and kick. The blow lands at the end of the windup.
        let free = !matches!(self.player.act, Act::Attack | Act::Kick | Act::Hurt);
        if free && (input.attack && time >= self.player.ready_at || input.kick && !self.player.motion.swim && time >= self.player.kick_at) {
            let kick = !(input.attack && time >= self.player.ready_at);
            if !kick && !self.player.arms.heavy() && self.player.weapon.info().balls > 0 && !self.player.supplied() {
                if self.player.charges > 0 { return self.wants_load(); }
                self.player.ready_at = time + 0.45;
                self.emit(Ev::DryFire, x, y, 0.);
                self.noise(x, y, noise::WALK, true);
                // An empty gun is a poor club: whatever has an edge comes to hand.
                let edge = self.player.weapons.iter().rev().copied().find(|w| w.info().balls == 0);
                if let Some(w) = edge { self.equip(w); }
                self.say("No powder left.");
                return;
            }
            if !kick && self.gland_hurled() { return; }
            let reach = if kick { kick::REACH } else { self.player.working_arm().reach };
            if input.aim.is_none() {
                // No pointer: turn to the nearest thing worth hitting.
                let near = self.mobs.iter().filter(|m| m.fightable()).map(|m| ((m.x - x).hypotenuse(m.y - y), (m.y - y).arctangent2(m.x - x))).filter(|m| m.0 < reach + 1.4 && angle_gap(m.1, self.player.face) < 2.2)
                    .chain(self.boss.iter().map(|b| ((b.x - x).hypotenuse(b.y - y), (b.y - y).arctangent2(b.x - x))).filter(|b| b.0 < reach + 2.4))
                    .min_by(|a, b| a.0.against(&b.0));
                if let Some((_, a)) = near { self.player.face = a; }
            }
            self.player.arms.steadied = !kick && !self.player.arms.heavy() && self.surveyor_rest();
            if kick && self.player.vz != 0. {
                let handling = self.player.carry_class(self.arm_on_floor()).gait(true) * self.player.wounds.gait(true);
                let p = &mut self.player;
                p.motion.air_kick = true;
                let (s, c) = p.face.sine_cosine();
                let forward = (p.vx * c + p.vy * s).larger(crate::tuning::traversal::AIR_KICK_SPEED * handling);
                (p.vx, p.vy) = (c * forward, s * forward);
                p.vz = p.vz.smaller(crate::tuning::traversal::AIR_KICK_RISE);
            }
            if !kick { self.blade_slops(); }
            let p = &mut self.player;
            let drawn = if !kick && input.combat {
                let ready = p.swing_times().0 * crate::tuning::guard::DRAWN;
                if p.arms.heavy() { ready } else { p.act_t.smaller(ready) }
            } else { 0. };
            p.act_t = drawn;
            self.sim.struck = false;
            self.sim.struck_by_blow.clear();
            p.swing = Default::default();
            if kick { p.arms.beat = 0; p.arms.taps = 0; p.arms.rang = false; p.act = Act::Kick; p.kick_at = time + p.kick_windup() + kick::RECOVERY * sore; }
            else { p.act = Act::Attack; p.ready_at = time + p.blow_takes(slow) - drawn; }
            if !kick { p.gear.loads_until = if p.weapon.info().balls > 0 { p.ready_at } else { 0. }; }
            if kick { self.emit(Ev::KickWindup, x, y, 0.); }
        }
        let p = &self.player;
        let due = match p.act { Act::Attack => p.act_t >= p.swing_times().0, Act::Kick => p.act_t >= p.kick_windup(), _ => false };
        if !self.sim.struck {
            if p.act == Act::Attack {
                if let Some(blow) = p.arms.hand_blow() {
                    if due { self.sim.struck = true; self.hand_strike(blow); }
                } else if let Some(hit) = self.swing_step(due || self.blade_comes()) { self.sim.struck = true; self.strike(hit); }
            } else if due { self.sim.struck = true; self.kicks(); }
        }

        if free && (input.next || input.prev) && !self.player.weapons.is_empty() {
            let p = &self.player;
            let hand = p.weapon_hand();
            let held = p.visible_weapon_in(hand);
            let (ws, n) = (&p.weapons, p.weapons.len());
            let dir = if input.next { 1 } else { n - 1 };
            let at = held.and_then(|w| ws.iter().position(|&a| a == w)).unwrap_or(if input.next { n - 1 } else { 0 });
            let grounded = self.arm_on_floor();
            if let Some(to) = (1..=n).map(|d| ws[(at + d * dir) % n]).find(|&w| Some(w) != held && Some(w) != grounded) {
                let other = hand.other();
                if self.player.visible_weapon_in(other) == Some(to) && self.can_move_weapon() {
                    self.select_weapon_hand(other);
                } else {
                    let into = if self.equip_refusal(hand, to).is_none() { hand } else { other };
                    let said = self.equip_in(into, to);
                    if said.is_empty() { self.select_weapon_hand(into); } else { self.say(said); }
                }
            }
        }
        if input.slot > 0 { let place = input.slot as usize - 1; let e = if input.toss { self.throw_item(place, input.toss_force) } else { self.use_item(place) }; if !e.is_empty() { self.say(e); self.emit(Ev::Deny, x, y, 0.); } }
        if input.bag { let e = self.satchel_moves(); if !e.is_empty() { self.say(e); self.emit(Ev::Deny, self.player.x, self.player.y, 0.); } }
        if input.mark && self.player.room >= 0 { let r = &mut self.floor.rooms[self.player.room as usize]; r.marked = !r.marked; }
        let onto = input.drop_key && self.slab_thrown();
        if input.drop_key && !onto && self.player.keys == 0 && !self.lays_hand_weapon() && !self.lays_torch() && !self.lay_shield() { self.lay_down(); }
        if input.drop_key && !onto && self.player.keys > 0 {
            self.player.keys -= 1;
            let (dx, dy) = self.free_near(x, y);
            let room = self.player.room.max(0) as usize;
            let i = self.set_down(ThingKind::Key, dx, dy, room);
            self.goods_fall(i, lying::FROM_HAND, gem_matter::V::default());
            self.emit(Ev::Key, x, y, 0.);
        }
        if input.bar { self.bar(); }
        let target = (input.use_ || self.player.wield.lift().is_some()).then(|| self.target()).flatten();
        if self.lift_floor_weapon(input, target.as_ref()) { return; }
        if input.use_ {
            let had_signs = self.home.road;
            if let Some((what, prompt)) = target {
                if prompt.ok { self.use_target(what); } else { self.emit(Ev::Deny, x, y, 0.); }
            }
            if self.is_above() && self.home.road {
                self.stands_hoist();
                if !had_signs { self.east_lays(); }
            }
        }
    }

    pub(crate) fn special_stroke(&self) -> bool {
        let p = &self.player;
        p.weapon.uses_shafts() || p.arms.casting || p.arms.beat >= 2 || p.arms.heavy() || p.arms.quick || p.weapon as usize > Weapon::Found as usize && p.weapon.info().balls == 0 || p.weapon.info().balls == 0 && (self.rune_armed() || self.enchant_ready() || p.loot.get(p.weapon).is_some())
    }
    pub(crate) fn strike(&mut self, edge: EdgeStrike) {
        let p = &self.player;
        if p.weapon == Weapon::Crossbow && !p.crossbow_loaded() { return; }
        if p.weapon.uses_shafts() { return self.loose_shaft(false); }
        if p.arms.casting { self.cast_spell(); return; }
        if self.special_stroke() || p.found().is_some_and(|k| k.thrusts()) || p.weapon == Weapon::Spear && p.gear.blades[p.weapon as usize].broke == crate::snaps::Broke::No { return self.weapon_stroke(); }
        if p.weapon.info().balls > 0 { return self.shoot(); }
        let (x, y, face, w) = (p.x, p.y, p.face, p.working_arm());
        let arc = w.arc;
        let (reach, damage) = self.with_what_is_left(w.reach, w.damage + self.cuts());
        let weapon = self.player.gear.like(self.player.weapon);
        self.events.push(Event::swing(self.seated(), x, y, weapon, false, false));
        self.noise(x, y, w.noise.smaller(noise::SWING), true);
        // Right to left and down, never twice the same.
        self.sim.swing_tilt = -0.5 + self.rng().between(-0.4, 0.4);
        let thrust = self.player.thrusts();
        if !thrust && !self.player.points_first() && self.catches_swing(arc) { return; }
        let lit = self.blade_sears();
        let mut fire = false;
        let mut mobs = std::mem::take(&mut self.mobs);
        let mut any = false;
        let mut heard = 0f32;
        self.bare();
        for m in mobs.iter_mut().filter(|m| m.fightable()) {
            let (dx, dy) = (m.x - x, m.y - y);
            let touch = match edge {
                EdgeStrike::Body(id, t) if id == m.id => Some(t),
                EdgeStrike::Clear if !Self::met_by_grain(m) && self.in_reach(m, reach, arc) => {
                    if self.behind_cover(m, None) { continue; }
                    None
                }
                EdgeStrike::Legacy if self.in_reach(m, reach, arc) => {
                    let touch = self.touch_of(m, reach);
                    if matches!(touch, Some(None)) || self.behind_cover(m, touch.as_ref().and_then(Option::as_ref)) { continue; }
                    touch.flatten()
                }
                _ => continue,
            };
            any = true;
            // Something so big is struck where one looks, and not in the middle.
            let a = if gem_matter::bulky(m.figure()) { face } else { dy.arctangent2(dx) };
            // An edge sweeps across all of it; a point goes where it is pointed.
            let cut = self.aimed_at(if thrust { face } else { a }, thrust, m.z);
            let cut = if let Some(t) = &touch { self.cuts_from(m, t) } else { cut };
            self.sim.touch = touch;
            let met = self.met(m, damage, &cut);
            let first = self.events.len();
            self.wound_melee(m, damage, a, 0.35 * self.heft(), cut);
            let stopped = self.sim.touch.take().map_or(0., |t| t.stopped);
            let stopped = if self.events[first..].iter().any(|e| e.kind == Ev::Blocked) { stopped.larger(crate::tuning::contact::GUARD_REBUFF) } else { stopped };
            self.tells_body(m, touch, met, self.events[first..].iter().any(|e| e.kind == Ev::Blocked));
            heard = heard.larger(self.blow_heard(met, stopped));
            self.sticks(m, met.force, stopped);
            self.coat_lands(m, lit);
            if !ether::parts(m.kind) { self.rang(m.figure()); }
            self.charge_climbs(m);
            self.codex_struck(m);
            fire |= m.burning();
            if lit { self.kindle(m, 0.9); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        // Furniture breaks, and what is in it falls out. A flame does not stop a blade.
        let (mut stopped, mut body) = (any, any);
        let mut thing = false;
        let digs = self.digs_down(reach);
        for i in 0..self.floor.things.len() {
            let exact = match edge {
                EdgeStrike::Body(..) => break,
                EdgeStrike::Prop(id, t) if id == i => Some(t),
                EdgeStrike::Prop(..) => continue,
                EdgeStrike::Clear if self.edge_prop(&self.floor.things[i]) => continue,
                _ => None,
            };
            if crate::elder::is_elder(self.floor.things[i].kind) { if self.elder_struck(i, face, reach.smaller(2.), damage, thrust, lit) { (any, stopped, body, thing) = (true, true, true, true); } continue; }
            let t = &self.floor.things[i];
            let flame = is_alight(t);
            let (tx, ty, hangs) = (t.x, t.y, !is_breakable(t.kind) && !crate::perches::is_perch(t.kind));
            if t.gone || !(flame || takes_blows(t.kind) && !in_stone(t.kind) || lit && ether::flammable(t.kind)) || !self.level_with_thing(t) { continue; }
            let (dx, dy) = (t.x - x, t.y - y);
            let a = exact.map_or_else(|| dy.arctangent2(dx), |t| (t.at.1 - y).arctangent2(t.at.0 - x));
            if exact.is_none() && (dx.hypotenuse(dy) - 0.3 >= reach.smaller(2.) || angle_gap(a, face) >= arc.to_radians() || digs.is_some_and(|far| self.beside_the_pit(far, dx, dy))) { continue; }
            (any, thing) = (true, true);
            // Aimed at what bears a flame, it cuts that. A blow that goes by at any other height goes through the fire.
            let bears = flame && self.below_flame(i, dx.hypotenuse(dy));
            stopped |= !flame || bears;
            if flame && !bears { fire = true; }
            else if !flame && lit && (self.ignite_by(tx, ty, 0., crate::blame::Spark::You) || hangs) {}
            // What does not take fire is struck like anything else.
            else {
                let z = self.floor.foot_of(&self.floor.things[i]);
                let cut = exact.as_ref().map_or_else(|| self.aimed_at(a, thrust, z), |t| self.edge_cut(z, t));
                self.lets_out();
                self.chip_by_hand(i, damage, a, cut);
                self.checks_prop(i);
            }
        }
        if !any && self.goods_struck(reach, false) { (any, stopped) = (true, true); }
        // What lies there is cut where it is looked at.
        if !any && let Some(hit) = self.shard_ahead(face, reach.smaller(crate::tuning::building::WALL_REACH)) {
            let cut = self.aimed(face, thrust);
            self.shard_cut(hit.piece, damage, face, cut, hit.grain);
            (any, stopped) = (true, true);
        }
        if !stopped && self.trap_struck(damage, reach, arc.to_radians(), thrust) { (any, stopped) = (true, true); }
        if !stopped && self.grown_struck(reach, damage, thrust, lit) { (any, stopped) = (true, true); }
        if !stopped && self.ice_hewn(reach) { (any, stopped) = (true, true); }
        if !stopped && self.ground_hewn(damage, reach) { (any, stopped) = (true, true); }
        if !stopped && self.hew(damage, reach.smaller(WALL_REACH), thrust) { (any, stopped) = (true, true); }
        { self.growth_cut(reach, arc.to_radians()); self.green_cut(reach, arc.to_radians()); }
        // Only what goes into a body and into nothing else may be quiet.
        if any { self.noise(x, y, if heard > 0. && !thing { heard } else { noise::HIT }, true); }
        if stopped && !body { self.player.arms.rings(); }
        self.wear(any);
        if fire { self.light_blade(0.8); }
        self.swept(reach, arc.to_radians(), any);
    }

    /// What grows over a wall is met before the wall is. And a rope over everybody's head, by whoever looks up at it.
    pub(crate) fn grown_struck(&mut self, reach: f32, damage: i32, thrust: bool, lit: bool) -> bool {
        let face = self.player.face;
        let cut = self.aimed(face, thrust);
        if let Some((i, k, _)) = self.root_ahead(face, reach.smaller(crate::tuning::building::WALL_REACH), crate::tuning::roots::NEAR) { self.root_struck(i, k, damage, face, cut, lit); return true; }
        if let Some((i, _)) = self.rope_ahead(face, reach, crate::tuning::ropes::BLADE) { self.chip(i, damage, face, cut); return true; }
        false
    }

    /// One charge, `balls` straight lines. A ball stops in the first thing it meets: a body, a barrel, a wall.
    fn shoot(&mut self) {
        let p = &mut self.player;
        let (x, y, face, w) = (p.x, p.y, p.face, p.working_arm());
        // No powder: it is loaded with what is in the purse.
        if !p.supplied() { return self.emit(Ev::DryFire, x, y, 0.); }
        let gun = p.weapon;
        let ether = p.ether_round();
        if self.rune_armed() && (ether || w.balls > 1 || gun == Weapon::Ram) { return self.say("Disarm the rune or take a single powder shot."); }
        if gun == Weapon::Caster { return self.loose_shaft(true); }
        if gun == Weapon::Ram { return self.send_stone(); }
        let rune = match self.arm_shot() { Ok(r) => r, Err(e) => return self.say(e) };
        let spread = self.shot_strays();
        let p = &mut self.player;
        if gun == Weapon::Bailiff {
            p.arms.loaded -= 1;
            if p.arms.loaded == 0 { p.ready_at += arms::LAST_LOAD * p.handling().recovery; p.gear.loads_until = p.ready_at; }
        }
        else if !ether { p.charges -= 1; } else { p.ether -= crate::tuning::ether::ETHER_SHOT; self.emit(Ev::EtherShot, x, y, crate::tuning::ether::ETHER_SHOT); }
        self.gun_fired(self.player.weapon);
        self.noise(x, y, w.noise, true);
        self.gas_muzzle();
        if !ether { self.powder_smokes(face, if w.balls > 1 { 1.7 } else { 1. }); }
        // Where the charge comes down is settled before the ball has killed whoever stands there.
        let charge = ether.then(|| self.comes_down(x, y, face));
        let mut contact = None;
        let mut mobs = std::mem::take(&mut self.mobs);
        for pellet in 0..w.balls {
            let a = face + (self.rng().unit() - self.rng().unit()) * spread.to_radians();
            let (ball_line::Ball { x, y, a, reach, flown, bent }, hit) = self.ball_line(x, y, a, w.reach, &mobs);
            let (dx, dy) = (a.cosine(), a.sine());
            let (tall, tilt) = (self.floor.tall, self.sim.pitch.tangent());
            let LineOfFire { eye, flat, block, line, far, mob, mob_cut, thing, mound, shard, roof, stop, contact: at, root, rope, floor } = hit;
            let shot = |world: &World, ground| {
                let mut cut = world.aimed_at(a, true, ground);
                if bent && let Cut::Ball { ref mut eye, .. } = cut {
                    (eye.0, eye.1) = (x, y);
                    eye.2 += tilt * flown;
                }
                cut
            };
            if rune.is_some() && pellet == w.balls / 2 { contact = Some(at); }
            if root.is_none() && rope.is_none() && let Some(d) = mound.filter(|d| *d <= stop) { self.flies_off(gem_matter::Stuff::Earth, crate::flakes::colour(gem_matter::Stuff::Earth), 26, (x + dx * d, y + dy * d, 0.02), Some(a + std::f32::consts::PI), 1.4, 1.6); self.events.push(Event { kind: Ev::Puff, x: x + dx * d, y: y + dy * d, n: 1., h: 0.02, ..Default::default() }); continue; }
            // Whoever is behind a piece has it in front of them.
            if root.is_none() && rope.is_none() && let Some(hit) = shard {
                let d = hit.along;
                let (u, v) = (x + dx * d, y + dy * d);
                let h = if hit.grain.is_some() { eye + tilt * d - self.floor.ground_at(u, v) }
                    else { self.player.eyes() - 0.1 + tilt * (flown + d) };
                self.events.push(Event { kind: Ev::Puff, x: u, y: v, n: 1., h: h.clamp(0.05, 2.5), ..Default::default() });
                let cut = if hit.grain.is_some() { Cut::Ball { eye: V(u, v, h), dir: V(dx, dy, tilt).norm() } }
                    else { shot(self, self.player.z) };
                self.shard_cut(hit.piece, w.damage, a, cut, hit.grain);
                continue;
            }
            let clear = mob.is_none() && thing.is_none();
            let root = if !bent && clear { self.root_ahead(a, far + 0.15, 0.04) } else { root };
            if let Some((i, k, d)) = root { let h = (self.player.eyes() - 0.1 + tilt * (flown + d)).clamp(0.05, 2.9); self.events.push(Event { kind: Ev::Puff, x: x + dx * d, y: y + dy * d, n: 1., h, ..Default::default() }); let cut = shot(self, self.player.z); self.root_struck(i, k, w.damage, a, cut, false); continue; }
            let rope = if !bent && clear { self.rope_ahead(a, far / self.sim.pitch.cosine(), crate::tuning::ropes::BALL).map(|r| r.0) } else { rope };
            if let Some(i) = rope { let cut = shot(self, self.player.z); self.chip(i, w.damage, a, cut); continue; }
            if let Some(hit) = roof {
                self.roof_shot(hit, V(dx, dy, tilt).norm(), w.damage);
                let (u, v) = (x + dx * hit.along, y + dy * hit.along);
                let h = eye + tilt * hit.along - self.floor.ground_at(u, v);
                self.events.push(Event { kind: Ev::Puff, x: u, y: v, n: 1., h: h.larger(0.02), ..Default::default() });
                continue;
            }
            if clear {
                // A trap or slab can give way under a straight shot. Keep the usual
                // checks against the changed floor. A bent shot ends at its contact.
                if bent {
                    if let Some((fx, fy)) = floor {
                        if let Some(i) = self.trap_at(fx, fy) { let cut = shot(self, self.player.z); self.chip(i, w.damage, a, cut); }
                        self.ground_hewn_at(fx, fy, w.damage);
                    }
                } else {
                    if let Some(i) = self.floor_ahead(reach).and_then(|(x, y)| self.trap_at(x, y)) { let cut = self.aimed(a, true); self.chip(i, w.damage, a, cut); }
                    self.ground_hewn(w.damage, reach);
                }
                if let Some((fx, fy)) = if bent { floor } else { self.floor_ahead(reach) } {
                    self.shatter(fx, fy, crate::tuning::heat::BALL_CRACKS);
                    self.goods_shot(fx, fy, a);
                    if bent { continue; }
                }
            }
            if ether && mob.is_some_and(|i| self.prism_drinks(&mobs[i])) { continue; }
            if let Some(i) = mob { let cut = mob_cut.unwrap_or_else(|| shot(self, mobs[i].z)); self.wound_from_player(&mut mobs[i], w.damage, a, if w.balls > 1 { 0.14 } else { 0.4 }, cut); }
            else if let Some(i) = thing { if takes_blows(self.floor.things[i].kind) && !is_alight(&self.floor.things[i]) { let cut = shot(self, self.floor.foot_of(&self.floor.things[i])); self.lets_out(); self.chip(i, w.damage, a, cut); } else { self.spill(i, a); } }
            // The ground, or the side of something higher: only what is marked on a wall is.
            else if tall && line < flat - 0.01 { let h = (eye + tilt * line - self.floor.ground_at(x + dx * (line - 0.02), y + dy * (line - 0.02))).larger(0.02); self.events.push(Event { kind: Ev::Puff, x: x + dx * (line - 0.02), y: y + dy * (line - 0.02), n: 1., h, ..Default::default() }); }
            else if far < reach { if let Some((_, n, k)) = block.filter(|b| b.0 == far) { self.wall_harm(n, k, w.damage as f32, f32::MAX, (dx * 0.6, dy * 0.6)); } else if let Some(m) = crate::building::meets_at(&self.floor, x, y, a, far) {
                let (h, hx, hy) = ((self.player.eyes() - 0.1 + tilt * (flown + far)).clamp(0.05, 2.5), x + dx * (far - 0.05), y + dy * (far - 0.05));
                let of = self.floor.shows_at(hx, hy, self.floor.ground_at(hx, hy) + h, crate::building::SIDES[m.side as usize]);
                self.codex_saw(of, crate::codex::Trait::Ball, hx, hy);
                self.mar(m, h, w.damage as f32);
            } else if let Some(i) = self.door_at_hit(x, y, a, far) { let cut = shot(self, self.player.z); self.batter(i, w.damage, a, cut); } let n = 1. + self.rng().unit() * 0.7; let (hx, hy, h) = (x + dx * (far - 0.06), y + dy * (far - 0.06), (self.player.eyes() - 0.1 + tilt * (flown + far)).clamp(0.05, 2.5)); self.events.push(Event { kind: Ev::Puff, x: hx, y: hy, n, h, ..Default::default() }); }
            if let Some(i) = mob { self.codex_struck(&mobs[i]); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        if let (Some(r), Some((x, y))) = (rune, contact) { self.shot_rune(r, x, y); }
        self.player.kick(crate::tuning::loot::KICK);
        if let Some((x, y)) = charge { self.being_charged(x, y); self.arc(x, y); }
    }
    /// One electrical discharge on the sight line even for a spread. The warning uses the same first surface.
    pub(crate) fn comes_down(&self, x: f32, y: f32, face: f32) -> (f32, f32) {
        let (_, l) = self.ball_line(x, y, face, self.player.working_arm().reach, &self.mobs);
        if l.root.is_some() || l.rope.is_some() { return l.contact; }
        // Whom it meets it goes into, and not only as far as their skin: the ball has pushed them back before it is let out.
        l.mob.map_or(l.contact, |i| (self.mobs[i].x, self.mobs[i].y))
    }

    pub(crate) fn add_charges(&mut self, n: i32) {
        let got = n.smaller(CHARGES_MAX - self.player.charges - self.player.arms.loaded as i32);
        if got > 0 { self.player.charges += got; self.emit(Ev::Charges, self.player.x, self.player.y, got as f32); }
    }

    pub(crate) fn smash(&mut self, i: usize) { self.smashed(i, None); }
    /// The same, away from `by`.
    pub(crate) fn smashed(&mut self, i: usize, by: Option<(f32, f32)>) {
        let t = &self.floor.things[i];
        if self.floor.courtyard_ward(t.x, t.y) { return; }
        if self.floor.things[i].kind == ThingKind::Sluice { return self.store_opens(i, true); }
        if self.floor.things[i].kind == ThingKind::Wonder && self.wonder_struck(i, false) { return; }
        if self.floor.things[i].gone { return; }
        if crate::perches::is_perch(self.floor.things[i].kind) && is_alight(&self.floor.things[i]) { let t = &self.floor.things[i]; let a = by.map_or(t.face, |b| (t.y - b.1).arctangent2(t.x - b.0)); return self.spill(i, a); }
        self.snow_drops(i);
        let t = &mut self.floor.things[i];
        t.gone = true;
        let (x, y) = (t.x, t.y);
        let of = match t.kind { ThingKind::Barrel => gem_matter::Figure::Barrel, ThingKind::Crate => gem_matter::Figure::Crate, ThingKind::Table => gem_matter::Figure::Table, ThingKind::Shelf => gem_matter::Figure::Shelf, ThingKind::Tub => crate::props::tub(t), ThingKind::Cask => gem_matter::Figure::Cask, ThingKind::Sac => gem_matter::Figure::Sac, ThingKind::Sporecap => gem_matter::Figure::Sporecap,
            ThingKind::Jar => crate::props::jar(t), ThingKind::Lodestone => gem_matter::Figure::Lodestone, ThingKind::Lamp => gem_matter::Figure::Lamp,
            _ => crate::props::stance(t).map_or(gem_matter::Figure::Urn, |s| s.0) };
        let lit = t.kind == ThingKind::Lamppost && std::mem::take(&mut t.on);
        let of = if t.kind == ThingKind::Bars { crate::cages::made(t) } else { of };
        if t.solid { self.solidify(x, y, false); }
        // As it is, not as it was drawn: a crate that has gone to ice breaks as ice.
        let id = self.floor.things[i].id;
        let stuff = self.props.iter().find(|p| p.thing == id).map_or_else(|| crate::groan::mostly(of), |p| p.body.mostly(of));
        crate::icehouse::broke(self, i);
        self.falls_apart(i, by);
        self.spill_out(i);
        if self.floor.things[i].kind == ThingKind::Wallbow { self.bow_spills(i); }
        if self.floor.things[i].kind == ThingKind::Pipe { self.pipe_bursts(i); }
        if self.floor.things[i].kind == ThingKind::Hatch { self.hatch_opens(i); }
        // The oil goes where the lantern goes.
        if lit { self.ignite_by(x, y, crate::tuning::ether::SPILL_BURNS, crate::blame::Spark::You); }
        self.events.push(Event { kind: Ev::Smash, x, y, n: 2. + stuff as usize as f32, cells: of as u64 + 1, ..Default::default() });
        self.noise(x, y, noise::SMASH, true);
        self.gives_out(i);
        crate::adrift::broke(self, i);
    }
    /// Whatever there may be in one of its kind besides what runs, where it is.
    pub(crate) fn gives_out(&mut self, i: usize) {
        let (x, y, room, kind) = { let t = &self.floor.things[i]; (t.x, t.y, t.room, t.kind) };
        if kind == ThingKind::Cage { self.cellar_prize(i); }
        if kind == ThingKind::Coffer { self.coffer_bursts(i, false); }
        if !matches!(kind, ThingKind::Barrel | ThingKind::Crate | ThingKind::Urn) || crate::adrift::remade(&self.floor.things[i]) { return; }
        let r = self.rng().unit();
        let depth = self.depth;
        let from = self.floor.things.len();
        if r < 0.1 { self.floor.add_thing(ThingKind::Gem, x, y, room); }
        else if r < 0.24 { let item = roll_item(self.rng(), depth); self.floor.add_thing(ThingKind::Drop, x, y, room).n = item as i32; }
        else if r < 0.4 { let n = self.rng().int(1, 3); self.floor.add_thing(ThingKind::Charges, x, y, room).n = n; }
        else if r < 0.5 { self.lamp_takes(gem_matter::Stuff::Oil, 8.); self.say("Lamp oil, most of it on the floor. You keep the rest."); }
        for i in from..self.floor.things.len() { self.goods_fall(i, lying::FROM_BOX, gem_matter::V::default()); }
        if self.time < self.player.mire_until { self.player.mire_until -= MIRE_S / 3.; }
    }

    /// Takes lives, unless something hit you a moment ago.
    /// (fx, fy) is where it came from.
    #[allow(dead_code)] // Everything here says what it is; this is for what comes next.
    pub(crate) fn hurt(&mut self, by: &'static str, fx: f32, fy: f32) { self.struck(by, fx, fy, crate::wounds::Strike::default()); }
    /// The same, and what it was that hit: past what is held in front, then past the plates, and what is left is a wound.
    /// Says whether it got as far as the player.
    pub(crate) fn struck(&mut self, by: &'static str, fx: f32, fy: f32, s: crate::wounds::Strike) -> bool {
        if self.time < self.player.safe_until || self.lies_down() || self.phase != Phase::Play || self.spared() { return false; }
        if self.shielded(&s, fx, fy) { return false; }
        let n = self.turned_aside(power(self.cycle).smaller(self.player.lives), fx, fy);
        if n > 0 { self.bleeds_out(n, fx, fy); }
        self.lose(n, by, s.stuff, fx, fy);
        self.wounded(&s, n, fx, fy);
        self.satchel_shaken(s.force.weight, fx, fy);
        true
    }
    /// The same from something that does a second thing to whoever it hits.
    pub(crate) fn struck_and(&mut self, by: &'static str, fx: f32, fy: f32, s: crate::wounds::Strike, a: crate::wounds::Ail, much: f32) {
        if self.struck(by, fx, fy, s) { self.ails(a, much); }
    }
    /// Something heavy came down on the player. One fall is one heart, however much of it there is.
    pub(crate) fn felled_on(&mut self, by: &'static str, fx: f32, fy: f32, s: crate::wounds::Strike) {
        if self.time < self.player.safe_until || self.lies_down() || self.time < self.sim.fell_on || self.phase != Phase::Play || self.spared() { return; }
        self.sim.fell_on = self.time + crate::tuning::building::ONE_FALL;
        if self.shielded(&s, fx, fy) { return; }
        let n = self.turned_aside(1.smaller(self.player.lives), fx, fy);
        self.lose(n, by, s.stuff, fx, fy);
        self.wounded(&s, n, fx, fy);
    }
    /// The same from what iron does not stop.
    pub(crate) fn sear(&mut self, by: &'static str, fx: f32, fy: f32) {
        if self.time < self.player.safe_until || self.lies_down() || self.phase != Phase::Play || self.spared() { return; }
        self.fate.seared = true;
        self.lose(power(self.cycle).smaller(self.player.lives), by, gem_matter::Stuff::Ash, fx, fy);
        self.ails(crate::wounds::Ail::Burn, crate::tuning::wounds::FIRE_BURNS);
        self.limbs_scorched();
    }
    /// By how one came down. Neither iron nor having just been hurt helps.
    pub(crate) fn falls_hard(&mut self, hearts: i32) { if self.phase == Phase::Play { let n = hearts.smaller(self.player.lives); self.lose(n, "a long fall", gem_matter::Stuff::Stone, self.player.x, self.player.y); } }
    /// `by` is how it is told, and `of` the stuff that did it.
    pub(crate) fn lose(&mut self, n: i32, by: &'static str, of: gem_matter::Stuff, fx: f32, fy: f32) {
        if self.spared() { return; }
        self.fate_lost(n, by, fx, fy);
        if self.player.act == Act::Kick { self.caught_kicking(fx, fy); }
        let p = &mut self.player;
        p.using = None;
        p.lives -= n;
        p.safe_until = self.time + HURT_GRACE;
        (p.act, p.act_t) = (Act::Hurt, 0.);
        let (x, y) = (p.x, p.y);
        self.stats.lives_lost += n;
        if n > 0 { self.emit(Ev::Hurt, fx, fy, self.player.lives as f32); }
        if self.player.lives <= 0 {
            (self.player.act, self.player.act_t) = (Act::Dead, 0.);
            self.emit(Ev::Die, x, y, 0.);
            if self.party_falls() { return; }
            self.emit(Ev::Lose, x, y, 0.);
            self.ended_by = by;
            (self.phase, self.phase_t) = (Phase::Lost, 0.);
            self.home_hears(crate::home::Fate::Lost, Some(of));
        }
    }

    // ------------------------------------------------------------ using things
    /// Whether what Use would act on is a place to work the edge at, and if so whether it is coals.
    pub(crate) fn at_bench(&self) -> Option<bool> {
        let Target::Thing(i) = self.target()?.0 else { return None };
        match &self.floor.things[i] { t if t.on && t.kind == ThingKind::Brazier => Some(true), t if t.kind == ThingKind::Anvil || t.on && t.kind == ThingKind::Forge => Some(false), _ => None }
    }
    pub(crate) fn is_forge(&self, t: Target) -> bool { matches!(t, Target::Thing(i) if self.floor.things[i].kind == ThingKind::Forge) }
    /// Something has been gathered, though not enough: that is worth a look.
    fn little_kept(&self) -> Option<String> { (self.player.weapon.info().balls == 0).then(|| self.player.craft.store.all().next())?.map(|_| BARE_BENCH.into()) }
    /// The coals the player looks at go out.
    /// The live coals the player looks at: a lit brazier's, or a forge's.
    pub(crate) fn hot_bench(&self) -> Option<usize> { let Target::Thing(i) = self.target()?.0 else { return None }; let t = &self.floor.things[i]; (t.on && matches!(t.kind, ThingKind::Brazier | ThingKind::Forge)).then_some(i) }
    pub(crate) fn snuff(&mut self) {
        let Some((Target::Thing(i), _)) = self.target() else { return };
        (self.floor.things[i].on, self.floor.things[i].state) = (false, 0);
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        self.goes_out(x, y, 1.);
    }
    /// A flame has been put out, and its wick or its coals smoke.
    pub(crate) fn goes_out(&mut self, x: f32, y: f32, n: f32) { self.emit(Ev::LampDown, x, y, n); self.billow(gem_matter::Stuff::Ash, gem_matter::V(x, y, 0.9), crate::tuning::flakes::WICK * (1. + n), 1., gem_matter::V(0., 0., 0.5)); }
    /// How far from the middle of what lies there the sight passes, in tiles, if that is near enough to be looking at it and nothing one
    /// would have to walk round lies between.
    fn sights_on(&self, at: V, d: f32, off: f32) -> Option<f32> {
        if d > SIGHT_REACH { return None; }
        let p = &self.player;
        let rise = at.2 - p.z - p.eyes();
        let miss = (d * off).hypotenuse(d.hypotenuse(rise) * (self.sim.pitch - rise.arctangent2(d)));
        if miss > SIGHT_NEAR { return None; }
        let (from, to) = (self.floor.idx(p.x, p.y), self.floor.idx(at.0, at.1));
        let shut = (1..8).any(|k| { let u = k as f32 / 8.; let i = self.floor.idx(p.x + (at.0 - p.x) * u, p.y + (at.1 - p.y) * u); i != from && i != to && self.sim.walk[i] });
        (!shut && clear(&self.floor, p.x, p.y, at.0, at.1, false)).then_some(miss)
    }
    fn sights_on_thing(&self, t: &Thing, d: f32, off: f32) -> Option<f32> {
        if t.solid || d > SIGHT_REACH { return None; }
        let at = self.goods_lie(t.id)?.1;
        self.sights_on(V(t.x, t.y, self.floor.ground_at(t.x, t.y) + at.2), d, off)
    }
    /// The thing Use would act on, and what the prompt says about it.
    pub(crate) fn target(&self) -> Option<(Target, Prompt)> {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        // What is looked at wins; what is behind is not on offer unless it is underfoot.
        let turn = |tx: f32, ty: f32, d: f32| if d < 0.55 { 0. } else { angle_gap((ty - y).arctangent2(tx - x), face) };
        let mut best: Option<(f32, Target, Prompt)> = None;
        let mut offer = |d: f32, t: Target, text: String, px: f32, py: f32, ok: bool| {
            if best.as_ref().is_none_or(|b| d < b.0) { best = Some((d, t, Prompt { text, x: px, y: py, ok })); }
        };
        // Whoever stands on the inn hearth and looks at somebody means them and not the fire underfoot.
        let faces_somebody = self.mobs.iter().any(|m| {
            let d = (m.x - x).hypotenuse(m.y - y);
            crate::folk::is(m.kind) && d <= folk::TALKS && turn(m.x, m.y, d) <= 0.8 && self.folk_offers(m).is_some()
        });
        for t in &self.floor.things {
            let d = (t.x - x).hypotenuse(t.y - y);
            if faces_somebody && d < 0.55 && self.floor.is_inn_hearth(t) { continue; }
            if t.gone || d > SIGHT_REACH || !self.level_with_thing(t) { continue; }
            // Of what stands close together in a satchel, the one that is looked at.
            if t.kind == ThingKind::Drop && self.satchel_at(t.x, t.y).is_some() { continue; }
            // Loose things win over furniture at the same distance.
            let reach = if t.solid { USE_REACH + 0.15 } else if t.kind == ThingKind::Stairs { 1.6 } else { USE_REACH - 0.2 };
            let off = turn(t.x, t.y, d);
            // What lies under the sight itself comes before whatever is only near.
            if let Some(miss) = self.sights_on_thing(t, d, off) {
                if let Some((text, ok)) = self.describe(t) { offer(miss - USE_REACH, Target::Thing(t.id), text, t.x, t.y, ok); }
                continue;
            }
            // Many hang side by side, and only the one that is looked at is told of.
            if d > reach || off > if t.kind == ThingKind::Hook { 0.12 } else if t.kind == ThingKind::Keepsake { 0.45 } else { 1.1 } { continue; }
            // What has nothing to do but be looked at stands behind everything else.
            if let Some((text, ok)) = self.describe(t) { offer(d + off * 1.4 - if t.solid { 0. } else { 0.3 } + if text == BARE_BENCH { 9. } else if text == crate::machines::LAY_IN { -1. } else { 0. }, Target::Thing(t.id), text, t.x, t.y, ok); }
        }
        if let Some(t) = self.satchel_points().map(|k| &self.floor.things[k]) && let Some((text, ok)) = self.describe(t) { offer(-1., Target::Thing(t.id), text, t.x, t.y, ok); }
        for m in self.mobs.iter().filter(|m| crate::folk::is(m.kind)) {
            let d = (m.x - x).hypotenuse(m.y - y);
            let off = turn(m.x, m.y, d);
            if d > folk::TALKS || off > 0.8 { continue; }
            if let Some((text, ok)) = self.folk_offers(m) { offer(d + off * 1.4 - 0.3, Target::Folk(m.id), text, m.x, m.y, ok); }
        }
        for l in &self.lost {
            let d = (l.at.0 - x).hypotenuse(l.at.1 - y);
            let off = turn(l.at.0, l.at.1, d);
            let sight = if self.level_with(l.at.0, l.at.1) { self.sights_on(l.at, d, off).map(|miss| miss - USE_REACH) } else { continue };
            if sight.is_none() && (d > USE_REACH || off > 1.1) { continue; }
            let order = sight.unwrap_or(d + off * 1.4 - 0.3);
            if let Some(text) = self.offers_suit(l).or_else(|| self.offers_dart(l)) { offer(order, Target::Suit(l.id), text.into(), l.at.0, l.at.1, true); }
            if self.recoverable_arrow(l) && self.player.arms.arrows < u8::MAX && nav::clear(&self.floor, x, y, l.at.0, l.at.1, false) {
                offer(order, Target::Arrow(l.id), "Recover shaft".into(), l.at.0, l.at.1, true);
            }
        }
        for (i, dr) in self.floor.doors.iter().enumerate() {
            let c = dr.center();
            let d = (c.0 - x).hypotenuse(c.1 - y);
            let off = turn(c.0, c.1, d);
            if d > 1.7 || off > 1.2 || dr.kind == DoorKind::Crack { continue; }
            if self.landing.on && i == self.landing.above { offer(d + off * 1.4, Target::Door(i), "It fell shut behind you. There is no way back up".into(), c.0, c.1, false); }
            else if dr.locked {
                let wire = self.player.items.contains(&Item::Snare) && self.knows(Item::Snare);
                let (text, ok) = if self.player.keys > 0 { ("Unlock the vault", true) } else if wire { ("Work the lock with your snare wire", true) } else { ("Locked. An iron key would do it, or a bomb", false) };
                offer(d + off * 1.4, Target::Door(i), text.into(), c.0, c.1, ok);
            } else if dr.barred { offer(d + off * 1.4, Target::Door(i), "Take the planks down".into(), c.0, c.1, true); }
            else if self.iced(i) { offer(d + off * 1.4, Target::Door(i), "Frozen into its frame. A blow would free it".into(), c.0, c.1, false); }
            else if dr.grate_until > self.time {
                let bomb = self.player.items.contains(&Item::Bomb);
                offer(d + off * 1.4, Target::Door(i), if bomb { "Jam the grate open with a bomb" } else { "The grate is down. It goes up again by itself" }.into(), c.0, c.1, bomb);
            }
        }
        // A weapon on the floor stands behind all that, unless it is what one looks down at.
        if let Some(p) = self.hang_line() { let d = (p.x - x).hypotenuse(p.y - y); offer(d - 0.6, Target::Wall, p.text, p.x, p.y, true); }
        let piece = self.offers_piece();
        if let Some((d, true, id, p)) = &piece { offer(*d, Target::Piece(*id), p.text.clone(), p.x, p.y, p.ok); }
        if let Some((d, t, p)) = self.aid_offers() { offer(d, t, p.text, p.x, p.y, p.ok); }
        // Whatever a wound can be bound with comes after everything else there is to do here.
        best.map(|b| (b.1, b.2)).or_else(|| self.treatment().map(|(t, p)| (Target::Wound(t), p))).or_else(|| piece.map(|(_, _, id, p)| (Target::Piece(id), p))).or_else(|| self.west_offer()).or_else(|| self.offers_scoop()).or_else(|| self.offers_snow().map(|p| (Target::Snow, p))).or_else(|| self.plot_offer())
    }

    fn describe(&self, t: &Thing) -> Option<(String, bool)> {
        use ThingKind::*;
        let p = &self.player;
        let after = |cost: i32| if self.toll > 0 && p.gems - cost < self.toll && p.gems >= self.toll { " (leaves you short for the door)" } else { "" };
        let full = p.items.len() >= p.slots;
        if let Some(says) = self.house_says(t) { return Some((says.into(), false)); }
        if crate::hoist::is_handle(t) { return self.hoist_line(t); }
        if crate::east::is_survey_mark(t) { return self.east_line(t); }
        if crate::festival::is_bell(t) { return self.village_bell_line(t); }
        if crate::festival::watch::is_star_chart(t) { return self.star_chart_line(t); }
        if crate::towline::is_anchor(t) {
            let (text, ok) = self.towline_label(t);
            return Some((text.into(), ok));
        }
        if crate::west::is_windfall(t) { return Some(self.windfall_line(t)); }
        if crate::west::is_brushwood(t) { return self.brushwood_line(t); }
        if crate::west::is_saw(t) { return Some(self.saw_line(t)); }
        if t.kind == Post && let Some(line) = self.meadow_sewing_line(t) { return Some(line); }
        Some(match t.kind {
            Gem => ("Take the gem".into(), true),
            Vein if self.sees_veins() => ("Pry the gem out of the rock".into(), true),
            Key => ("Take the iron key".into(), true),
            Drop if self.foreign_satchel_at(t.x, t.y) => ("Look through the satchel to ask".into(), self.guest_pack().is_some()),
            Drop if self.satchel_at(t.x, t.y).is_some() && self.satchel_wants(t).is_none() => (format!("Take the {}", self.short_name(Item::from_index(t.n as usize)?)), !full),
            Drop => { let it = self.name_of(Item::from_index(t.n as usize)?); if let Some((_, back)) = self.satchel_wants(t) { (format!("Take the {}\nfor the {}", self.short_name(Item::from_index(t.n as usize)?), self.short_name(back)), true) } else { (format!("Take {it}"), !full) } }
            Satchel if self.satchel_owner(t.id) != Some(self.seated()) => ("Somebody else's satchel".into(), false),
            Torch => self.torch_offer(),
            Satchel => (if p.wears_satchel() { "You have a satchel on your back" } else { "Put the satchel on your back" }.into(), !p.wears_satchel()),
            Chest if crate::locker::is_locker(t) => ("Open the keeper’s locker".into(), true),
            Chest if !t.on => ("Open the chest".into(), true),
            Slab if crate::ground::open(t) => (if self.satchel_left().is_some() { format!("Let yourself drop{}", crate::bags::WITHOUT) } else { "Let yourself drop. It will hurt".into() }, true),
            Bars if crate::cages::behind(t, p.x, p.y) => ("Heave the bars up".into(), true),
            Bars => self.offers_vein(t)?,
            Brazier if self.floor.is_inn_hearth(t) => ("Warm yourself at the inn hearth".into(), true),
            Bench if self.floor.is_inn_seat(t) => ("A bench by the inn hearth".into(), false),
            Brazier if t.on => match self.forge() { Some((what, n)) => (format!("Mend {what} at the brazier ({n} ether)"), true), None if self.sears_here() => (crate::wounds::SEAR_IN_COALS.into(), true), None => (self.offers_edge(true).or_else(|| self.offers_coals()).unwrap_or_else(|| if is_kept_fire(t) { "Snuff the brazier" } else { "Trim the fire" }.into()), true) },
            Forge if t.on => match self.offers_mould() { Some((text, true)) => (text, true), short => self.offers_edge(false).or_else(|| self.offers_coals()).or_else(|| (!is_kept_fire(t)).then(|| "Trim the fire".into())).map(|e| (e, true)).or(short).or_else(|| Some((self.little_kept()?, true)))? },
            Cauldron if t.on && !is_kept_fire(t) => ("Trim the fire".into(), true),
            Tub if self.dips_hot(t).is_some() => (format!("Dip the blade in the {}", self.dips_hot(t)?.row().name), true),
            Anvil => (self.offers_edge(false).or_else(|| self.little_kept())?, true),
            Bench => self.slab_says()?,
            Lamppost => self.road_line(t)?,
            Trellis | Herbs => self.garden_work_line(t)?,
            Brazier => ("Light the brazier".into(), true),
            Font | Forge if self.hearth_line(t).is_some() => return self.hearth_line(t),
            Scuttle => (if t.n > 0 { "Coal, enough for one fire" } else { "The scuttle is empty" }.into(), false),
            Font if !t.on => if p.lives < p.max_lives || p.wounds.any() { ("Drink from the font".into(), true) } else { ("The font is full. So are you".into(), false) },
            Lectern if !t.on && t.puzzle == Puzzle::Memory => ("Touch the lectern and watch the plates".into(), self.memory.as_ref().is_none_or(|m| !m.playing)),
            Lectern if !t.on && t.puzzle == Puzzle::Ledger => {
                let sum = self.ledger_sum(t.room);
                (format!("The slate says {}. The plates say {sum}", t.n), sum == t.n)
            }
            Plinth if !t.on => (format!("Lift the {} gems", t.n), true),
            Writing => ("Read the wall".into(), true),
            Keepsake => { let d = Deed::from_index(t.n as usize)?.info(); (format!("{}. {}", d.0, d.1), false) }
            Hook => (self.hook_says(t)?, false),
            Sluice => return self.store_line(t),
            Coffer => return self.coffer_line(t),
            Nest => if t.n > 0 { (format!("Take back {} stolen gem{}", t.n, if t.n > 1 { "s" } else { "" }), true) } else { return None },
            Rattle => ("Pick up the loose iron".into(), !full),
            Cart if crate::worksite::is_cart(t) => self.worksite_line(t),
            Wallbow | Sinker | Line | Lever | Spikes | Cleat | Chime | Pipe | Hatch | Cart => (self.machine_line(t)?.into(), true),
            Dart if crate::traps::spare(t) => ("Take the wire out of it".into(), !full),
            Stairs if self.depth == 0 => ("Go down".into(), true),
            Stairs if t.n >= crate::ways::UP => ("Go up".into(), true),
            Stairs if t.on => ("The stair is open".into(), false),
            Stairs => { let (text, ok) = self.door_says(); (if ok && self.satchel_left().is_some() { text + crate::bags::WITHOUT } else { text }, ok) }
            Stand => {
                let (name, price) = self.goods(t)?;
                let deal = self.can_trade_key(price);
                if let Some(why) = self.weapon_on(t).and_then(|weapon| self.pickup_hand(weapon).err()) {
                    return Some((why, false));
                }
                let line = if deal { format!("Your iron key, and we are square: {name}") } else { format!("{price} gem{}{}: {name}", if price > 1 { "s" } else { "" }, after(price)) };
                (line, deal || p.gems >= price)
            }
            Shopkeeper => self.counter(match self.service() {
                Some(Service::Powder(p)) => Some(self.powder_says(p)),
                Some(Service::Name(i)) => Some((format!("Have him name your {} ({NAME_PRICE} gem)", self.plain_name(i)), p.gems >= NAME_PRICE)),
                Some(Service::Lift(i)) => Some((format!("Have him lift the curse from your {} ({LIFT_PRICE} gems)", self.plain_name(i)), p.gems >= LIFT_PRICE)),
                Some(Service::Mend(what)) => Some((format!("Have him mend {what} ({} gem{})", self.mend_price(), if self.mend_price() > 1 { "s" } else { "" }), p.gems >= self.mend_price())),
                None => None,
            }),
            _ => return None,
        })
    }

    /// Says so, if there is no room for one more thing.
    pub(crate) fn satchel_full(&mut self) -> bool {
        let full = self.player.items.len() >= self.player.slots;
        if full { self.say("Your satchel is full."); }
        full
    }

    fn can_trade_key(&self, price: i32) -> bool { self.player.gems < price && self.player.keys > 0 && !self.sim.books_used && Pair::BooksBalance.held(&self.player.relics) }

    /// What a stand holds and what it costs, or None once it is bare. The interface and the renderer ask too.
    pub fn goods(&self, t: &Thing) -> Option<(String, i32)> {
        if t.on { return None; }
        Some(match t.goods {
            Goods::Relic(_) => { let r = self.relic_on(t)?.info(); (format!("{}. {}", r.name, r.blurb), r.price) }
            Goods::Bomb => ("Black powder bomb".into(), BOMB_PRICE),
            Goods::Oil => (format!("Oil{}, and {CHARGES_BOX} shots of powder and ball", if self.player.gear.cracked { ", a new glass" } else { "" }), OIL_PRICE),
            Goods::Weapon => { let w = self.weapon_on(t)?; let m = self.stock_make(w); (format!("{} · {}.", m.name(w), w.info().name), w.info().price) }
            Goods::None => return None,
        })
    }
    pub fn relic_on(&self, t: &Thing) -> Option<Relic> {
        let Goods::Relic(n) = t.goods else { return None };
        // Offers are fixed by what was held at the door, so buying one never reshuffles the rest.
        let mut order = Relic::ALL.to_vec();
        Rng::named(self.seed, &format!("shop{}", self.depth)).shuffle(&mut order);
        order.retain(|r| !self.player.relics.contains(r) || self.floor.things.iter().any(|t| t.goods != Goods::None && t.on && t.n == *r as i32 + 1));
        if n == 2 && !self.player.relics.contains(&Relic::Cant) { return None; }
        order.get(n as usize).copied()
    }
    pub fn weapon_on(&self, t: &Thing) -> Option<Weapon> {
        if t.goods != Goods::Weapon { return None; }
        // The big gun first, or second; then whatever edge he has.
        let all = [Weapon::Blunderbuss, Weapon::Axe, Weapon::Spear];
        let k = (self.seed as usize + self.depth as usize) % 2;
        [all[k], all[1 - k], all[2]].into_iter().find(|w| !self.player.weapons.contains(w))
    }
    fn service(&self) -> Option<Service> {
        let p = &self.player;
        // Whoever has a Keeper in the way needs that first; whoever cannot pay for it yet is told so when there is nothing else.
        let powder = self.powder();
        powder.filter(|p| p.ready()).map(Service::Powder)
            .or_else(|| p.items.iter().copied().find(|i| !self.knows(*i)).map(Service::Name))
            .or_else(|| p.items.iter().copied().find(|i| self.lore.charge[*i as usize] == Charge::Cursed).map(Service::Lift))
            .or_else(|| self.mending().map(|m| Service::Mend(m.0)))
            .or_else(|| powder.map(Service::Powder))
    }

    /// Whether there is something he does that can be paid for.
    fn serves(&self) -> bool { self.service().is_some_and(|s| self.player.gems >= match s { Service::Name(_) => NAME_PRICE, Service::Lift(_) => LIFT_PRICE, Service::Mend(_) => gear::MEND_PRICE, Service::Powder(p) => return p.ready() }) }

    pub(crate) fn take_gems(&mut self, n: i32, x: f32, y: f32) {
        self.player.gems += n;
        self.stats.taken += n;
        self.taken(gem_matter::Figure::Gem, x, y);
        self.emit(Ev::Gem, x, y, n as f32);
        self.noise(x, y, noise::GEM, true);
        self.stirs(self.delver.info().gem_alarm);
    }
    /// Into the satchel, and said.
    pub(crate) fn takes(&mut self, item: Item) { self.give(item); let n = self.name_of(item); self.say(format!("You take {n}.")); }
    pub(crate) fn give(&mut self, item: Item) {
        let (x, y) = (self.player.x, self.player.y);
        if self.player.items.len() < self.player.slots { self.player.put_in(item); self.emit(Ev::ItemGet, x, y, item as usize as f32); }
        else {
            let (dx, dy) = self.free_near(x, y);
            let room = self.player.room.max(0) as usize;
            let t = self.floor.add_thing(ThingKind::Drop, dx, dy, room);
            t.n = item as i32;
            let i = t.id;
            self.goods_fall(i, lying::FROM_HAND, gem_matter::V::default());
        }
    }

    pub(crate) fn use_target(&mut self, what: Target) {
        use ThingKind::*;
        let i = match what { Target::Door(i) => return self.use_door(i), Target::Suit(id) => return self.put_on(id), Target::Arrow(id) => return self.take_arrow(id), Target::Wound(t) => return self.treat(t), Target::Wall => return self.hangs_it(), Target::Piece(id) => return self.take_up(id), Target::Scoop => return self.scoop(), Target::Bridge(i) => return self.west_build(i), Target::Plot(i) => return self.plot_work(i), Target::Snow => return self.snow_pressed(), Target::Seat(k) => return self.aid_gives(k), Target::Folk(id) => return self.folk_asked(id), Target::Thing(i) => i };
        let t = self.floor.things[i].clone();
        if crate::west::is_windfall(&t) { return self.fit_timber_saw(i); }
        if crate::west::is_brushwood(&t) { return self.pull_brushwood(&t); }
        if crate::west::is_saw(&t) { return self.use_timber_saw(i); }
        if crate::hoist::is_handle(&t) { return self.use_hoist(&t); }
        if crate::east::is_survey_mark(&t) { return self.east_used(&t); }
        if crate::festival::is_bell(&t) { return self.ring_village_bell(&t); }
        if crate::festival::watch::is_star_chart(&t) { return self.use_star_chart(&t); }
        if crate::towline::is_anchor(&t) { return self.read_towline(&t); }
        if t.kind == Post && self.meadow_sew(&t) { return; }
        let (x, y) = (t.x, t.y);
        match t.kind {
            Sluice => self.wheel_used(i),
            Coffer => self.coffer_use(i),
            Gem => {
                self.floor.things[i].gone = true;
                self.take_gems(1, x, y);
                if self.floor.rooms[t.room].kind == RoomKind::Trap && !self.floor.rooms[t.room].felt { self.floor.rooms[t.room].felt = true; self.drop_grate(t.room); }
            }
            Vein => { self.floor.things[i].gone = true; self.shed_shards(x, y); self.emit(Ev::Vein, x, y, 0.); self.noise(x, y, noise::HIT, true); self.take_gems(1, x, y); }
            Key => { self.floor.things[i].gone = true; self.player.keys += 1; self.emit(Ev::Key, x, y, 0.); self.say("An iron key. It opens a vault, somewhere on this floor."); }
            Torch => self.take_wall_torch(i),
            Satchel => { let e = self.satchel_on(i); if !e.is_empty() { self.say(e); } }
            // What goes in for it may have been given its very number: that is not gone.
            Drop if self.foreign_satchel_at(x, y) => self.say("That belongs to another delver."),
            Drop => { if !self.satchel_trades(i) { self.floor.things[i].gone = true; } if let Some(item) = Item::from_index(t.n as usize) { self.takes(item); } }
            Chest if crate::locker::is_locker(&t) => {},
            Chest => {
                self.floor.things[i].on = true;
                self.emit(Ev::Chest, x, y, 0.);
                let (seed, depth, cycle) = (self.seed, self.depth, self.cycle);
                let mut rng = Rng::named(seed, &format!("chest{depth}:{i}:{cycle}"));
                let first = roll_item(&mut rng, depth);
                let mut found = vec![first];
                if self.player.relics.contains(&Relic::Chit) || self.band() == 2 && rng.chance(0.25) { found.push(roll_item(&mut rng, depth)); }
                // Bonus stock has its own roll, so the medicines and usual weapon finds keep their seeds.
                if depth >= 2 && Rng::named(seed, &format!("chest-star/{depth}/{i}/{cycle}")).chance(0.15) {
                    found.push(Item::ThrowingStar);
                }
                let names: Vec<String> = found.iter().map(|&i| self.name_of(i)).collect();
                for item in found { self.give(item); }
                let least = self.full_count().map(|s| s.row().name);
                let powder = rng.int(2, 4);
                self.add_charges(powder);
                let mut names = names.join(", ");
                let preferred = rng.chance(arms::CACHE).then(|| *rng.pick(&Weapon::ALL[Weapon::Maul as usize..=Weapon::Caster as usize]));
                if let Some(name) = self.chest_arm(i, preferred) { names.push_str(", "); names.push_str(&name); }
                if let Some(name) = self.unique_out_of(i) { names.push_str(", "); names.push_str(&name); }
                self.say(match least { Some(s) => format!("Inside: {names}, some powder, and {s} enough for an edge."), None => format!("Inside: {names}, and some powder.") });
            }
            Brazier if self.floor.is_inn_hearth(&t) => self.inn_heard(),
            Brazier if t.on && self.forge().is_some() => { let (_, n) = self.forge().expect("just asked"); self.mend_at(n); }
            Brazier if t.on && self.sears_here() => { self.treat(crate::wounds::Treatment::Sear); self.sees_to_fire(); }
            Brazier if t.on && self.offers_edge(true).is_some() => self.bind_edge(),
            Tub => { self.bathes_in(i); }
            Bench => self.slab_takes(),
            Lamppost => self.mark_road(i),
            Trellis | Herbs => self.use_garden_work(i),
            Brazier if t.on && self.offers_coals().is_some() => self.hold_in_coals(),
            Forge if self.moulds().is_some_and(|m| m.3) => self.mould(),
            Forge if self.bindable().is_none() && self.offers_coals().is_some() => self.hold_in_coals(),
            // Trimmed: it stands up, and is the player's own.
            Brazier | Forge | Cauldron if is_hearth(&t) && !is_kept_fire(&t) && !(t.kind == Forge && self.offers_edge(false).is_some()) => { self.floor.things[i].state = TENDED; self.emit(Ev::LampUp, x, y, 1.); }
            Font | Forge if self.hearth_lit(i) => {}
            Forge | Anvil => self.bind_edge(),
            Cart if crate::worksite::is_cart(&t) => self.worksite_salvage(i),
            Wallbow | Sinker | Line | Lever | Spikes | Cleat | Chime | Pipe | Hatch | Cart => self.machine_used(i),
            Dart => if self.unwire(i) { self.give(Item::Snare); self.say("The wire that drew it, and the spring. It will make a snare."); }
            Brazier => {
                let lit = !t.on;
                (self.floor.things[i].on, self.floor.things[i].state) = (lit, if lit { TENDED } else { 0 });
                if lit { self.emit(Ev::LampUp, x, y, 1.); } else { self.goes_out(x, y, 1.); }
            }
            Font => {
                self.floor.things[i].on = true;
                self.player.lives = (self.player.lives + 1).smaller(self.player.max_lives);
                self.player.gloom_until = 0.;
                self.wounds_mend();
                self.emit(Ev::Heal, x, y, 1.);
                self.say("Cold, and older than the walls. One life back.");
            }
            Lectern if t.puzzle == Puzzle::Memory => {
                let n = if self.depth >= 3 { 5 } else { 4 };
                let mut order = vec![];
                while order.len() < n { let k = self.rng().int(0, 3); if order.last() != Some(&k) { order.push(k); } }
                self.memory = Some(Memory { room: t.room as i32, show: -1, playing: true, expect: 0, order, t: -0.5 });
                self.say("Walk the plates in the order they light.");
            }
            Lectern => { self.floor.things[i].on = true; self.reward(i, 2); }
            Plinth => {
                self.floor.things[i].on = true;
                self.take_gems(t.n, x, y);
                self.start_arena(i);
            }
            Writing => self.read_wall(i),
            Nest => {
                self.floor.things[i].n = 0;
                self.player.gems += t.n;
                self.taken(gem_matter::Figure::Gem, x, y);
                self.emit(Ev::Gem, x, y, t.n as f32);
                self.deed(Deed::Reclaimed);
                self.say("Yours again. It kept them very clean.");
            }
            Rattle => { self.floor.things[i].gone = true; self.give(Item::Rattle); }
            Slab => self.falls_through(),
            Bars if crate::cages::behind(&t, self.player.x, self.player.y) => self.cage_heave(i),
            Bars => self.opens_vein(i),
            Stairs if self.depth == 0 => self.yard_stair(t.n as usize),
            Stairs if t.n >= crate::ways::UP => self.go_up(t.n),
            Stairs => self.descend(Some(i)),
            Stand => self.buy(i),
            Shopkeeper if self.hands_over(self.serves()) => self.hand_over(),
            Shopkeeper => match self.service() {
                Some(Service::Powder(_)) => self.powder_sold(),
                Some(Service::Name(item)) => { self.spend(NAME_PRICE); self.know(item); let n = item.info().name; self.say(format!("He turns it over once. \u{201c}{n}.\u{201d}")); }
                Some(Service::Lift(item)) => { self.spend(LIFT_PRICE); let c = &mut self.lore.charge[item as usize]; *c = c.lifted(); self.say("The curse lets go of it."); }
                Some(Service::Mend(_)) => { let n = self.mend_price(); self.spend(n); self.mend_gear(); self.say("He mends it without looking up."); }
                None => {}
            },
            _ => {}
        }
    }

    pub(crate) fn spend(&mut self, n: i32) {
        self.player.gems -= n;
        self.stats.spent += n;
        self.emit(Ev::Buy, self.player.x, self.player.y, n as f32);
    }

    fn buy(&mut self, i: usize) {
        let t = self.floor.things[i].clone();
        let Some((_, price)) = self.goods(&t) else { return };
        if matches!(t.goods, Goods::Bomb) && self.satchel_full() { return; }
        let bought = if let Some(w) = self.weapon_on(&t) {
            let m = self.stock_make(w);
            if let Err(why) = self.receive_arm(w, m) { return self.say(why); }
            Some((w, m))
        } else { None };
        if self.can_trade_key(price) { self.player.keys -= 1; self.sim.books_used = true; self.emit(Ev::Buy, t.x, t.y, 0.); } else { self.spend(price); }
        let relic = self.relic_on(&t);
        self.floor.things[i].on = t.goods != Goods::Oil;
        match t.goods {
            Goods::Relic(_) => if let Some(r) = relic {
                self.floor.things[i].n = r as i32 + 1;
                self.player.relics.push(r);
                self.emit(Ev::RelicGet, t.x, t.y, r as usize as f32);
                let pair = Pair::ALL.iter().find(|p| p.of().contains(&r) && p.held(&self.player.relics));
                self.say(match pair { Some(p) => format!("{} makes a pair: {}. {}", r.info().name, p.name(), p.blurb()), None => format!("{}. {}", r.info().name, r.info().blurb) });
            },
            Goods::Bomb => { self.give(Item::Bomb); self.say("\u{201c}Three seconds. Do not stand and count.\u{201d}"); }
            Goods::Oil => { self.player.gear.cracked = false; self.lamp_takes(gem_matter::Stuff::Oil, OIL_MEASURE); self.add_charges(CHARGES_BOX); }
            Goods::Weapon => if let Some((w, m)) = bought { self.emit(Ev::WeaponGet, t.x, t.y, w as usize as f32); self.say(format!("{}. {}", m.name(w), w.info().blurb)); },
            Goods::None => {}
        }
    }

    fn use_door(&mut self, i: usize) {
        let d = &mut self.floor.doors[i];
        let (x, y) = d.center();
        if d.locked {
            d.locked = false;
            if self.player.keys > 0 { if !self.player.relics.contains(&Relic::Cut) { self.player.keys -= 1; } }
            else if let Some(k) = self.player.find(Item::Snare) { self.player.take_from(k); }
            self.emit(Ev::Unlock, x, y, 0.);
            self.noise(x, y, noise::DOOR, true);
        } else if d.barred { return self.unbar(i); }
        else if d.grate_until > self.time {
            let Some(k) = self.player.find(Item::Bomb) else { return };
            self.player.take_from(k);
            d.jammed = true;
            d.grate_until = 0.;
            self.emit(Ev::GrateLift, x, y, 0.);
        }
        self.sim.dirty = true;
    }

    /// The doorway that planks go across from here, and how far off it is: one that is looked at rather than one behind.
    fn doorway(&self) -> Option<(usize, f32)> {
        let (x, y) = (self.player.x, self.player.y);
        self.floor.doors.iter().enumerate().filter(|(_, d)| !matches!(d.kind, DoorKind::Crack | DoorKind::Arch) && !d.locked).filter_map(|(i, d)| {
            let (dx, dy) = (d.center().0 - x, d.center().1 - y);
            let dist = dx.hypotenuse(dy);
            let aside = angle_gap(dy.arctangent2(dx), self.player.face);
            // From further off as far as this side of the wall it is in.
            let far = || { let k = 1. - UNDER_LINTEL / dist; aside < BARS_ASIDE && dist < BARS_FAR && clear(&self.floor, x, y, x + dx * k, y + dy * k, false) };
            // Whoever has just stepped out of one means that one, whichever way they face.
            let turn = if dist < BARS_LEFT { 0. } else { aside * BARS_TURN };
            (dist < BARS_NEAR || far()).then_some((i, dist, dist + turn))
        }).min_by(|a, b| a.2.against(&b.2)).map(|(i, dist, _)| (i, dist))
    }
    /// What Use may do as well for whoever plays with fewer buttons: bar the doorway that is looked at, where there is nothing else to use.
    pub fn bars_ahead(&self) -> Option<Prompt> {
        if self.prompt.is_some() || self.player.kits == 0 || self.share_waiting().is_some() { return None; }
        let (i, dist) = self.doorway()?;
        let (x, y) = self.floor.doors[i].center();
        let aside = angle_gap((y - self.player.y).arctangent2(x - self.player.x), self.player.face);
        (!self.floor.doors[i].barred && dist >= UNDER_LINTEL && aside < BARS_ASIDE).then(|| Prompt { text: "Bar the door".into(), x, y, ok: true })
    }
    /// Whether somebody stands in the very doorway they could bar, and has to step out of it before the planks go up.
    pub fn in_the_way(&self) -> bool { self.player.kits > 0 && self.doorway().is_some_and(|(i, dist)| dist < UNDER_LINTEL && !self.floor.doors[i].barred) }
    /// Planks across the doorway ahead, or the nearest. They come down again by Use, and not by a second press in a fright.
    pub(crate) fn bar(&mut self) {
        let Some((i, dist)) = self.doorway() else { return self.say("There is no doorway here to bar.") };
        let (cx, cy) = self.floor.doors[i].center();
        let d = &mut self.floor.doors[i];
        if d.barred { return self.say("The planks are up. Use the door to take them down."); }
        if self.player.kits == 0 { return self.say("You have no planks left. Take some down."); }
        if dist < UNDER_LINTEL { return self.say("Step out of the doorway, and it is barred behind you."); }
        if self.mobs.iter().any(|m| m.walks() && !m.gone && (m.x - cx).hypotenuse(m.y - cy) < 0.9) { return self.say("Something is in the doorway."); }
        d.barred = true;
        self.player.kits -= 1;
        self.emit(Ev::Bar, cx, cy, 0.);
        self.noise(cx, cy, noise::BAR, true);
        self.sim.dirty = true;
    }
    /// And down again. Loud either way.
    fn unbar(&mut self, i: usize) {
        let d = &mut self.floor.doors[i];
        let (cx, cy) = d.center();
        d.barred = false;
        self.player.kits += 1;
        self.emit(Ev::Unbar, cx, cy, 0.);
        self.noise(cx, cy, noise::BAR, true);
        self.sim.dirty = true;
    }

    /// Two gems beside a finished puzzle.
    fn reward(&mut self, i: usize, n: i32) {
        let t = self.floor.things[i].clone();
        for _ in 0..n { let (x, y) = self.free_near(t.x, t.y + 1.); self.floor.add_thing(ThingKind::Gem, x, y, t.room); }
        self.emit(Ev::PuzzleWon, t.x, t.y, n as f32);
        self.say(format!("Right. The floor gives up {n} gems."));
    }

    fn ledger_sum(&self, room: usize) -> i32 { self.floor.things.iter().filter(|t| t.room == room && t.kind == ThingKind::Plate && t.puzzle == Puzzle::Ledger && t.on).map(|t| t.n).sum() }

    // ------------------------------------------------------------ going down, and out
    pub(crate) fn descend(&mut self, stair: Option<usize>) {
        if stair.is_some_and(|i| self.floor.things[i].on) { return; }
        let linked = stair.filter(|_| self.breaks() && self.depth <= FLOORS);
        // Whoever has gone ahead is followed down, and nobody opens the way further from somebody who is still above.
        if linked.is_some() && (self.party_waits_below() || !self.all_here()) { return; }
        if let Some(i) = linked {
            if !self.stair_shaft(i) { return self.say("There is no clear way down at this stair."); }
        } else if self.party_waits_below() || !self.party_leaves() { return; }
        let (x, y) = (self.player.x, self.player.y);
        if self.depth == FLOORS { self.deed(Deed::Slipped); }
        if heat_band(self.heat) == 4 { self.deed(Deed::LastBreath); }
        if !self.stats.floor_lamp && self.depth > 0 { self.deed(Deed::DarkRunner); }
        self.door_takes();
        self.emit(Ev::Descend, x, y, self.depth as f32);
        if linked.is_some() {
            let (to, owed) = (crate::places::PlaceId::of(self.depth + 1, self.cycle), self.player.owed);
            self.place_within(to, |w| w.slate_hears(owed));
            if self.depth == FLOORS { (self.phase, self.phase_t) = (Phase::Crossroads, 0.); }
            else { self.say("The stair is open. Step down into the shaft."); }
            return;
        }
        self.phase_t = 0.;
        if self.depth < FLOORS {
            let (from, due) = (self.depth, self.landing_due());
            self.links_sleep();
            self.satchel_goes_ahead(from + 1);
            self.leaves();
            self.landing = due;
            self.arrives(from, from + 1);
            self.phase = Phase::Descend;
        }
        else { self.phase = Phase::Crossroads; }
    }
    /// At the crossroads: into the last chamber.
    pub fn face_crown(&mut self) {
        if self.phase != Phase::Crossroads { return; }
        if self.breaks() && self.depth == FLOORS {
            (self.phase, self.phase_t) = (Phase::Play, 0.);
            self.say("Step down into the Crown Chamber.");
            return;
        }
        self.enter(FLOORS + 1);
        (self.phase, self.phase_t) = (Phase::Descend, 0.);
    }
    /// At the crossroads: up and out with what you have.
    pub fn climb_out(&mut self) { if self.phase == Phase::Crossroads { self.win(); } }
    pub(crate) fn win(&mut self) {
        (self.phase, self.phase_t) = (Phase::Won, 0.);
        self.slate_settles();
        self.home_hears(crate::home::Fate::Out, None);
        self.deed(Deed::Escape);
        if self.player.gems >= 15 { self.deed(Deed::Haul); }
        if self.stats.lives_lost == 0 { self.deed(Deed::Unspent); }
        self.emit(Ev::Win, self.player.x, self.player.y, self.player.gems as f32);
    }
    /// The seed and the number of the dungeon after this one.
    pub(crate) fn goes_again(&self) -> (u32, u32) { let next = self.cycle + 1; (self.seed.wrapping_mul(1664525).wrapping_add(1013904223 + next), next) }
    /// At the crossroads or after winning: fresh floors, twice the danger, everything you carry.
    pub fn continue_cycle(&mut self) {
        if !matches!(self.phase, Phase::Crossroads | Phase::Won) { return; }
        (self.seed, self.cycle) = self.goes_again();
        self.odds.again(self.seed);
        // What fell in the last dungeon does not lie in this one.
        self.fallen.clear();
        self.enter(1);
        (self.phase, self.phase_t) = (Phase::Descend, 0.);
    }

    // ------------------------------------------------------------ satchel
    pub fn swap(&mut self, a: usize, b: usize) { self.player.trade(a, b); }
    pub fn equip(&mut self, w: Weapon) -> String {
        let hand = crate::wield::Hand::Right;
        if self.player.weapons.contains(&w) && self.arm_on_floor() != Some(w) { self.make_weapon_room(hand, w); }
        let said = self.equip_from(hand, w, None);
        if said.is_empty() { self.select_weapon_hand(hand); }
        said
    }
    /// It is in hand now, blow or no blow: what was there may have been laid down or broken in the middle of one.
    pub(crate) fn draws(&mut self, w: Weapon) {
        self.draws_from(w, self.player.draw_mount(w));
    }

    pub(crate) fn draws_from(&mut self, w: Weapon, from: crate::wield::DrawFrom) {
        let hand = self.player.weapon_hand();
        let was = self.player.visible_weapon_in(hand);
        self.draw_ready(w);
        self.show_draw(hand, w, from, was);
    }

    pub(crate) fn draw_ready(&mut self, w: Weapon) {
        if matches!(self.player.act, Act::Parry | Act::Charge) { self.player.act = Act::Idle; }
        self.clear_other_weapon(w);
        self.player.arms.clear_grip();
        self.player.draw_weapon(w);
        self.player.ready_at = self.player.ready_at.larger(self.time + arms::RECOVER);
    }
    /// Name three unknown kinds at once. All right and they are known; any wrong and none settle, and you are not told which.
    pub fn guess(&mut self, names: &[(Item, Item)]) -> String {
        if names.len() != 3 || names.iter().any(|n| self.knows(n.0)) { return "Name three kinds you do not know.".into(); }
        if names.iter().any(|n| n.0 != n.1) { return "Something there is wrong. Nothing settles.".into(); }
        for n in names { self.know(n.0); }
        String::new()
    }

    /// What can be taken up and set down for ever goes where one of its kind was that has been taken up since: those have a `state`
    /// of 1. The list of things would grow by one each time else, and every step goes through it.
    pub(crate) fn set_down(&mut self, kind: ThingKind, x: f32, y: f32, room: usize) -> usize {
        if let Some(t) = self.floor.things.iter_mut().find(|t| t.gone && t.kind == kind && t.state == 1) { (t.x, t.y, t.room, t.gone) = (x, y, room, false); return t.id; }
        let t = self.floor.add_thing(kind, x, y, room);
        t.state = 1;
        t.id
    }

    // ------------------------------------------------------------ what the floor does
    fn doors(&mut self) {
        let time = self.time;
        for i in 0..self.floor.doors.len() {
            let d = &self.floor.doors[i];
            let (cx, cy) = d.center();
            let room = d.room as i32;
            let seen = self.anybody(|p| (cx - p.x).hypotenuse(cy - p.y) < 14. && p.room == room);
            self.floor.doors[i].seen |= seen;
            self.turns_to(cx, cy);
            let (px, py) = (self.player.x, self.player.y);
            let d = &self.floor.doors[i];
            if d.grate_until > 0. && time >= d.grate_until { self.floor.doors[i].grate_until = 0.; self.sim.dirty = true; self.emit(Ev::GrateLift, cx, cy, 0.); }
            let d = &self.floor.doors[i];
            if d.kind == DoorKind::Crack {
                // A draft: something for the player to notice, never a marker.
                let near = d.open == 0. && (cx - px).hypotenuse(cy - py) < 3.;
                if near && time > self.sim.draft_at {
                    self.sim.draft_at = time + 7.;
                    self.emit(Ev::Draft, cx, cy, 0.);
                    if !self.floor.rooms[self.floor.doors[i].room].felt { self.say("A draft, out of a wall."); }
                    let r = self.floor.doors[i].room;
                    if self.floor.rooms[r].kind != RoomKind::Trap { self.floor.rooms[r].felt = true; }
                }
                continue;
            }
            // A leaf that has fallen in goes no further.
            let hangs = !d.broken || self.building.leaves.iter().any(|l| l.door == i);
            let whole = if d.open > 0. && hangs { crate::doors::goes_to(&self.floor, d) } else { 1. };
            if d.locked || d.broken && d.open >= whole { continue; }
            // One that folds stays back until nobody is where it swings: coming round again it would shut them in.
            let clear = gem_matter::doors::DOOR_W + PLAYER_R;
            let (near, theirs) = if whole > 1. { (clear, clear) } else { (1.3, 1.2) };
            let mine = (cx - px).hypotenuse(cy - py) < near
                || crate::doors::opens_ahead(&self.floor, d, &self.player);
            let want = d.broken || !d.barred && !self.iced(i) && (mine || !self.party.havens(&self.haven, self.floor.place).any(|h| h.holds && d.room as i32 == h.room) && self.mobs.iter().any(|m| m.walks() && !m.gone && !crate::appetite::small(m.kind) && m.mode != Mode::Sleep && m.mode != Mode::Dead && (m.x - cx).hypotenuse(m.y - cy) < theirs));
            let want = self.gullet_door(i, want);
            if want { self.sim.door_shut_at[i] = time + 0.6; }
            let opens = want || !self.floor.doors[i].barred && time < self.sim.door_shut_at[i];
            let was = self.floor.doors[i].open;
            if was == 0. && opens && !self.floor.doors[i].broken { self.floor.doors[i].away = crate::doors::opens_to(&self.floor, &self.floor.doors[i], mine.then_some((px, py))); }
            let goal = if opens { crate::doors::goes_to(&self.floor, &self.floor.doors[i]) } else { 0. };
            let speed = if self.floor.doors[i].broken { crate::tuning::building::DOOR_KICK_SWING } else { crate::tuning::building::DOOR_OPEN_SPEED };
            let next = was + (goal - was).clamp(-5. * DT, speed * DT);
            let accepted = if next == was { was } else { self.leaf_clearance(i, next) };
            let d = &mut self.floor.doors[i];
            d.open = accepted;
            self.sim.door_motion.records(i, was, d);
            let (a, b) = (was > 0.5, d.open > 0.5);
            if a != b {
                for (x, y) in d.tiles() { let k = (y * self.floor.w + x) as usize; if b { self.floor.flags[k] &= !OPAQUE } else { self.floor.flags[k] |= OPAQUE } }
                self.emit(if b { Ev::DoorOpen } else { Ev::DoorShut }, cx, cy, 0.);
                if b && mine { let r = if self.player.sprinting { noise::DOOR * 2. } else { noise::DOOR }; self.noise(cx, cy, r, true); }
            }
        }
    }

    fn drop_grate(&mut self, room: usize) {
        let (x, y, time) = (self.player.x, self.player.y, self.time);
        let near = self.floor.doors.iter().enumerate().filter(|(_, d)| d.room == room && d.kind == DoorKind::Door && !d.barred && !d.jammed).map(|(i, d)| (i, (d.center().0 - x).hypotenuse(d.center().1 - y))).filter(|d| d.1 > 1.).min_by(|a, b| a.1.against(&b.1));
        let doors = self.floor.doors.iter().filter(|d| d.room == room).count();
        if let Some((i, _)) = near {
            let (cx, cy) = self.floor.doors[i].center();
            self.floor.doors[i].grate_until = time + if doors > 1 { GRATE_S } else { GRATE_S * 0.4 };
            self.floor.doors[i].hits = 0;
            self.sim.dirty = true;
            self.emit(Ev::GrateDrop, cx, cy, 0.);
            self.noise(cx, cy, noise::GRATE, false);
            self.say("A grate drops across the door you were going to use.");
        }
    }

    /// Everything on the floor with a clock or a trigger.
    fn things(&mut self, nearby: crate::links::NearbyFloors<'_>) {
        use ThingKind::*;
        let time = self.time;
        if self.sim.wards.iter().any(|w| w.1 < time) { self.sim.wards.retain(|w| w.1 >= time); self.sim.dirty = true; for t in &mut self.floor.things { if t.kind == Ward { t.gone = true; } } }
        let mut plate = None;
        for i in 0..self.floor.things.len() {
            self.turns_to_thing(i);
            let t = &self.floor.things[i];
            if t.gone { continue; }
            let (x, y) = (t.x, t.y);
            // Whoever is on another level is not on it, nor within reach. The height there is dear: only what is near asks for it.
            let near = |w: &World| (w.player.x - x).hypotenuse(w.player.y - y) < 0.75 && w.level_with(x, y);
            match t.kind {
                Charges => if self.player.charges < CHARGES_MAX - self.player.arms.loaded as i32 && near(self) { let n = t.n; self.floor.things[i].gone = true; self.add_charges(n); }
                Slip => if near(self) { self.reads_slip(i); }
                Spikes | Flag | Dart | Line => self.trap_step(i),
                Wallbow => self.bow_step(i),
                Lever => self.lever_step(i),
                Cleat => self.cleat_step(i),
                Chime => self.chime_step(i),
                Pendulum => self.blade_step(i),
                Pipe => self.pipe_step(i),
                Grate => self.grate_step(i),
                Hatch => self.hatch_step(i),
                Cart => self.cart_step(i),
                Sluice => self.gate_step(i),
                Bomb if t.on => {
                    let t = &mut self.floor.things[i];
                    let was = t.t;
                    t.t -= DT;
                    if t.t <= 0. {
                        t.gone = true;
                        let (trap, reach) = (t.n == 1, crate::might::blast_reach(t));
                        let h = self.bomb_height(i);
                        self.explosion((x, y, h), reach, trap, nearby);
                    }
                    else if (was * 2.).floor() != (t.t * 2.).floor() { let n = t.t; self.emit(Ev::BombTick, x, y, n); }
                }
                Snare if self.pull_ends(i).is_some() => self.wire_step(i),
                Snare => {
                    let caught = self.mobs.iter().position(|m| m.grounded() && !crate::appetite::small(m.kind) && (m.x - x).hypotenuse(m.y - y) < 0.7 && self.mob_treads(m, x, y));
                    if let Some(k) = caught {
                        self.floor.things[i].gone = true;
                        self.emit(Ev::SnareSprung, x, y, 0.);
                        let mut m = self.mobs.swap_remove(k);
                        match m.kind {
                            MobKind::Warden => { self.deed(Deed::Wirework); self.sim.warden.wounds += 1; m.set(Mode::Stagger); m.timer = SNARE_HOLD; self.emit(Ev::WardenStagger, x, y, 0.); }
                            _ => { let hp = m.hp; self.wound(&mut m, hp, 0., 0., Cut::Ball { eye: gem_matter::V(x, y, 0.1), dir: gem_matter::V(1., 0., 0.) }); }
                        }
                        self.mobs.push(m);
                    }
                }
                Brazier if t.on && time < self.player.gloom_until && (self.player.x - x).hypotenuse(self.player.y - y) < 2.5 => { self.player.gloom_until = 0.; self.say("The light finds you again."); }
                Plate if (self.player.x - x).abs() < 0.5 && (self.player.y - y).abs() < 0.5 => plate = Some(i),
                _ => {}
            }
        }
        self.darts_step();
        self.each(|w| { let plate = w.plate_here(plate); if plate != w.sim.plate_under { w.sim.plate_under = plate; if let Some(i) = plate { w.tread(i); } } });
    }

    pub(crate) fn tread(&mut self, i: usize) {
        let t = self.floor.things[i].clone();
        let solved = self.floor.things.iter().any(|l| l.kind == ThingKind::Lectern && l.room == t.room && l.on);
        if solved { return; }
        self.emit(Ev::Plate, t.x, t.y, t.n as f32);
        if t.puzzle == Puzzle::None && self.floor.made_of(t.room) == Some(crate::made::Made::Cellar) {
            self.strip_pulse(t.x, t.y);
            return;
        }
        if t.puzzle == Puzzle::Ledger { self.floor.things[i].on = !t.on; return; }
        let Some(m) = &mut self.memory else { return };
        if m.playing || m.room != t.room as i32 { return; }
        if m.order[m.expect] == t.n {
            m.expect += 1;
            let done = m.expect == m.order.len();
            self.floor.things[i].on = true;
            self.emit(Ev::PlateGood, t.x, t.y, t.n as f32);
            if done {
                self.memory = None;
                let l = self.floor.things.iter().position(|l| l.kind == ThingKind::Lectern && l.room == t.room).unwrap_or(i);
                self.floor.things[l].on = true;
                self.reward(l, 2);
            }
        } else {
            self.memory = None;
            self.emit(Ev::PlateBad, t.x, t.y, t.n as f32);
            self.noise(t.x, t.y, noise::SMASH, true);
            self.rouse(0.5);
            self.say("Wrong. The floor heard it, too.");
        }
    }

    fn memory(&mut self) {
        let room = self.memory.as_ref().map(|m| m.room).filter(|r| self.anybody(|p| p.room == *r)).unwrap_or(self.player.room);
        let Some(m) = &mut self.memory else { return };
        if room >= 0 && room != m.room { self.memory = None; return; }
        if !m.playing { return; }
        m.t += DT;
        let k = (m.t / 0.75).floor();
        let was = m.show;
        if m.t >= 0. {
            if k as usize >= m.order.len() { m.playing = false; m.show = -1; }
            else { m.show = if m.t - k * 0.75 < 0.55 { m.order[k as usize] } else { -1 }; }
        }
        let (show, room) = (m.show, m.room);
        if show != was && show >= 0 {
            for t in &mut self.floor.things { if t.kind == ThingKind::Plate && t.room as i32 == room { t.on = false; } }
            if let Some(t) = self.floor.things.iter().find(|t| t.kind == ThingKind::Plate && t.room as i32 == room && t.n == show) { let (x, y) = (t.x, t.y); self.emit(Ev::Plate, x, y, show as f32); }
        }
    }

    #[cfg(test)]
    pub(crate) fn boom(&mut self, x: f32, y: f32) { self.explosion((x, y, 0.3), BOMB_RADIUS, false, Default::default()); }
    fn explosion(&mut self, (x, y, h): (f32, f32, f32), reach: f32, trap: bool, nearby: crate::links::NearbyFloors<'_>) {
        if self.floor.courtyard_ward(x, y) { return; }
        self.emit(Ev::Boom, x, y, reach);
        self.bomb_smokes(x, y);
        self.shatter(x, y, reach);
        self.chars(x, y, reach * 0.6, 255.);
        self.noise(x, y, noise::BOMB, false);
        let up = |w: &World, bx: f32, by: f32| if w.floor.tall { w.floor.ground_at(bx, by) - w.floor.ground_at(x, y) } else { 0. };
        let hits = |w: &World, bx: f32, by: f32| !w.floor.courtyard_ward(bx, by) && (bx - x).hypotenuse(by - y).hypotenuse(up(w, bx, by)) < reach && clear(&w.floor, x, y, bx, by, true);
        self.each(|w| { if hits(w, w.player.x, w.player.y) { w.struck_and(if trap { "a bomb from a wall bow" } else { "your own bomb" }, x, y, crate::wounds::Strike::BLAST, crate::wounds::Ail::Burn, crate::tuning::wounds::FLASH_BURNS); } });
        let room = self.floor.room_of(x, y);
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut() {
            // Heard anywhere in its room, and felt from the doorway, which is no room's.
            if m.kind == MobKind::Keeper && (room >= 0 && m.room == room || hits(self, m.x, m.y)) && m.mode != Mode::Kneel { m.set(Mode::Kneel); self.emit(Ev::KeeperKneels, m.x, m.y, 0.); self.say("The Keeper goes to one knee. Past it, now."); }
            if m.gone || m.mode == Mode::Dead || !hits(self, m.x, m.y) { continue; }
            match m.kind {
                MobKind::Warden => { self.deed(Deed::Bombed); self.rout(m); }
                MobKind::Harrier => self.harrier_loses_lift(m),
                MobKind::Crown => {}
                _ if m.fightable() || m.kind == MobKind::Rat => { let hp = m.hp; self.wound(m, hp, (m.y - y).arctangent2(m.x - x), 1.5, Cut::Ball { eye: gem_matter::V(x, y, 0.3), dir: gem_matter::V(1., 0., 0.) }); }
                _ => {}
            }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        self.crown_blasted(x, y, reach);
        let push = self.shove(x, y, reach);
        self.shards_blown(&push);
        self.root_blown(x, y, reach);
        let blast_height = self.floor.ground_at(x, y) + h;
        self.ground_blown(&push, true);
        self.blast_terrain(&push, blast_height, nearby);
        self.ropes_blown(x, y, reach);
        self.frame_shaken(x, y, frame::BLAST_FAR, frame::BLAST_SHAKES);
        self.beds_shaken(x, y, frame::BLAST_FAR);
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if self.floor.courtyard_ward(t.x, t.y) { continue; }
            if crate::elder::is_elder(t.kind) { if !t.gone { self.elder_blown(i, x, y, reach); } continue; }
            if t.gone || push.on(t.x, t.y).is_none() { continue; }
            if t.kind == ThingKind::Coffer { self.coffer_bursts(i, true); self.smashed(i, Some((x, y))); }
            else if crate::perches::is_perch(t.kind) { let a = (t.y - y).arctangent2(t.x - x); if is_alight(t) { self.spill(i, a); } else { self.perch_goes(i, a); } }
            else if is_breakable(t.kind) || t.kind == ThingKind::Boards { self.smashed(i, Some((x, y))); }
            else if holds_roof(t.kind) || in_stone(t.kind) {
                if is_set(t.kind) { self.torn_out(i, crate::tuning::secrets::BOMB); continue; }
                let roof = holds_roof(t.kind);
                if !self.blasted(i, (x, y)) { continue; }
                // What nothing rests on is no longer that thing at once, and gives up what was in it.
                if roof { if !self.sim.felled.iter().any(|f| f.0 == i) { self.give_way(i); } } else { if self.sim.felled.last().is_some_and(|f| f.0 == i) { self.sim.felled.pop(); self.undermined(i, Some((x, y))); } self.leaves_stump(i); self.smash(i); }
            }
            else if t.kind == ThingKind::Flag && t.state < 2 { let t = &mut self.floor.things[i]; (t.state, t.t, t.on) = (2, 0., true); }
            else if t.kind == ThingKind::Bomb && t.on && t.t > 0.12 { self.floor.things[i].t = 0.12; }
        }
        for i in 0..self.floor.doors.len() {
            let (cx, cy) = self.floor.doors[i].center();
            if (cx - x).hypotenuse(cy - y) > reach + 0.6 { continue; }
            self.crack_opens(i);
            let d = &mut self.floor.doors[i];
            // Behind the door above there is only the stair, and that is for the other floor.
            if d.locked && !(self.landing.on && i == self.landing.above) { d.locked = false; self.emit(Ev::Unlock, cx, cy, 0.); }
            self.floor.doors[i].grate_until = 0.;
            self.floor.doors[i].barred = false;
            if (cx - x).hypotenuse(cy - y) < DOOR_BLAST * (reach / BOMB_RADIUS) { self.burst(i, (cy - y).arctangent2(cx - x)); }
        }
        // Doors have gone and walls opened since, and what was behind them does not feel this one.
        self.blast(&push, blast_height);
        self.snow_flung(x, y, reach, 1., 6.);
        self.heaps_flung(x, y, reach, crate::tuning::drifts::BLOWN, 6., None);
        self.litter_flung(&push, 5.);
        self.traps_blown(&push);
        self.sim.dirty = true;
    }

    /// A cracked way through comes down, if that is what it is and it still stands.
    pub(crate) fn crack_opens(&mut self, i: usize) -> bool {
        let d = &mut self.floor.doors[i];
        if d.kind != DoorKind::Crack || d.open != 0. { return false; }
        let (cx, cy) = d.center();
        (d.open, d.seen) = (1., true);
        for (tx, ty) in self.floor.doors[i].tiles() { self.floor.open_up(tx, ty, -1, 0.); }
        self.emit(Ev::WallOpen, cx, cy, 0.);
        let secret = [self.floor.doors[i].room, self.floor.doors[i].other].iter().any(|r| self.floor.rooms[*r].kind == RoomKind::Secret);
        self.say(if secret { "The wall comes down. There was a room behind it." } else { "The wall comes down. There is a way through behind it." });
        true
    }

    fn start_arena(&mut self, plinth: usize) {
        let t = self.floor.things[plinth].clone();
        let r = self.floor.rooms[t.room].clone();
        let outer = (r.w.smaller(r.h + 2) as f32 / 2.).larger(5.);
        let away = (self.player.y - t.y).arctangent2(self.player.x - t.x);
        self.arena = Some(Arena { x: t.x, y: t.y, from: self.time + ARENA_WINDUP, until: self.time + ARENA_WINDUP + ARENA_S, angle: away + std::f32::consts::PI / ARENA_ARMS as f32, arms: ARENA_ARMS, inner: 0.9, outer, room: t.room as i32 });
        for d in self.floor.doors.iter_mut().filter(|d| d.room == t.room && d.kind == DoorKind::Door && !d.jammed) { d.grate_until = self.time + ARENA_WINDUP + ARENA_S; }
        self.sim.dirty = true;
        self.emit(Ev::ArenaStart, t.x, t.y, 0.);
        self.noise(t.x, t.y, noise::GRATE, false);
        self.say("Grates drop over the doors. They lift when it stops turning.");
    }

    fn arena(&mut self) {
        let Some(a) = &mut self.arena else { return };
        if self.time > a.until { let (x, y) = (a.x, a.y); self.arena = None; if self.boss.is_none() { self.emit(Ev::ArenaEnd, x, y, 0.); } return; }
        if self.time < a.from { return; }
        a.angle += ARENA_SPIN * DT;
        self.each(|w| {
            let Some(a) = w.arena.clone().filter(|a| w.arms_reach(a.room)) else { return };
            let (dx, dy) = (w.player.x - a.x, w.player.y - a.y);
            let d = dx.hypotenuse(dy);
            let hit = d > a.inner && d < a.outer && (0..a.arms).any(|k| {
                let g = angle_gap(dy.arctangent2(dx), a.angle + k as f32 * std::f32::consts::TAU / a.arms as f32);
                g < 1.5 && d * g.sine() < PLAYER_R + 0.12
            });
            let from = (a.x, a.y);
            if hit { w.struck(if w.boss.is_some() { "the Crown Warden's fire" } else { "the spiked bars" }, from.0, from.1, crate::wounds::Strike::SWEEP); }
        });
    }

    fn heat(&mut self) {
        if self.depth > FLOORS || self.depth == 0 || self.sim.lab { self.heat = 0.; return; }
        self.heat = heat_for(self.dwell, self.alarm, self.depth);
        let band = heat_band(self.heat);
        if band > self.sim.heat_band { self.sim.heat_band = band; self.emit(Ev::HeatUp, self.player.x, self.player.y, band as f32); }
        // What heat buys, each once a floor.
        for (k, (at, from)) in [(1., 2), (6., 2), (8., 1)].into_iter().enumerate() {
            if self.sim.bought[k] || self.heat < at || self.depth < from { continue; }
            self.sim.bought[k] = true;
            match k {
                0 => { self.spawn(MobKind::Cutpurse, 1.5, 1.5).timer = 12.; }
                1 => { self.spawn(MobKind::Harrier, 1.5, 1.5).timer = 3.; self.say("Something is up in the dark above you."); }
                _ => {
                    let (x, y) = self.far_room();
                    self.spawn(MobKind::Reaper, x, y);
                    self.emit(Ev::ReaperComes, x, y, 0.);
                    self.say("Something follows you now. It cannot bear to be looked at.");
                }
            }
        }
    }

    /// A free spot in the room furthest from the player on foot.
    pub(crate) fn far_room(&mut self) -> (f32, f32) {
        let far = self.floor.rooms.iter().filter(|r| !matches!(r.kind, RoomKind::Secret | RoomKind::Vault | RoomKind::Shop | RoomKind::Landing)).max_by_key(|r| self.party_far((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32) as i32).map_or(0, |r| r.id);
        self.spot_in(far)
    }

    /// The lights the rules and the renderer share.
    pub(crate) fn light_up(&mut self) {
        // Where nobody is, whoever looks in looks through a hole.
        let (px, py) = if self.sim.nobody { self.links().hole_in(self.floor.place) } else { None }.unwrap_or((self.player.x, self.player.y));
        let time = self.time;
        let mut out = std::mem::take(&mut self.lights);
        out.clear();
        if self.player.sees > 2.2 { out.push(Light { x: px, y: py, h: 0.9, radius: self.player.sees, kind: LightKind::Lamp }); }
        for k in 0..self.seats() { self.seat(k).torch_lights(&mut out); }
        // Below, walls end what one sees long before that. In open country a fire is seen from as far off as things are drawn.
        let (wide, deep) = if self.floor.is_land() { (60., 60.) } else { LIGHTS };
        let near = |x: f32, y: f32| (x - px).abs() < wide && (y - py).abs() < deep;
        for t in &self.floor.things {
            if t.gone || !near(t.x, t.y) { continue; }
            let (h, radius, kind) = match t.kind {
                ThingKind::Vent if t.state == 2 => (0.6, 3.6, LightKind::Fire),
                ThingKind::Lode if t.on => (1.1, 5., LightKind::Ward),
                ThingKind::Gland if t.on => (0.7, 3.8 + 0.9 * crate::gullet::pulse(t).map_or(0., |p| p.1), LightKind::Heart),
                ThingKind::Icefast => (0.8, 2.2, LightKind::Wisp),
                ThingKind::Bulge => (0.7, 2.6 + 0.7 * t.state as f32, LightKind::Brazier),
                ThingKind::Brazier | ThingKind::Forge if t.on => (0.9, 6.5, LightKind::Brazier),
                ThingKind::Cauldron if t.on => (0.4, 5., LightKind::Fire),
                ThingKind::Sac => { let Some(r) = crate::shine::sac_light(self.prop(t.id)) else { continue }; (0.6, r, LightKind::Sac) }
                ThingKind::Torch => (1.5, 5.2, LightKind::Torch),
                ThingKind::Stairs if t.n >= crate::ways::UP => (1.7, 6., LightKind::Day),
                ThingKind::Lamppost => { if let Some(l) = self.road_light(t) { out.push(l); } continue; }
                ThingKind::Hook if t.on && t.v == 1 => (1.7, 3.2, LightKind::Glass),
                ThingKind::Lamp if t.on => (2.2, 5.2, LightKind::Torch),
                ThingKind::Shopkeeper => (1.4, 6., LightKind::Shop),
                ThingKind::Font if is_hearth(t) => (0.35, 5.5, LightKind::Brazier),
                ThingKind::Font if !t.on => (0.8, 3.6, LightKind::Font),
                ThingKind::Ward => (0.4, 5., LightKind::Ward),
                ThingKind::Glim => { let Some(r) = self.glim_light(t) else { continue }; (1.6, r, LightKind::Glim) }
                ThingKind::Bomb if t.on => (self.bomb_height(t.id), 2.4, LightKind::Bomb),
                _ => continue,
            };
            // Torches hang on a wall face; their light starts just in front of it.
            let off = if matches!(t.kind, ThingKind::Torch | ThingKind::Stairs | ThingKind::Glim) { let o = t.out(); (o.0 * 0.25, o.1 * 0.25) } else { (0., 0.) };
            out.push(Light { x: t.x + off.0, y: t.y + off.1, h, radius, kind });
        }
        // The nearest few flames speak for the rest.
        let mut fires: Vec<(f32, &Fire)> = self.fires.iter().map(|f| ((f.x as f32 + 0.5 - px).hypotenuse(f.y as f32 + 0.5 - py), f)).filter(|f| f.0 < 24.).collect();
        fires.sort_by(|a, b| a.0.against(&b.0));
        out.extend(fires.iter().take(6).map(|(_, f)| Light { x: f.x as f32 + 0.5, y: f.y as f32 + 0.5, h: 0.8, radius: 2. + 4. * f.heat, kind: LightKind::Fire }));
        for m in &self.mobs {
            if m.gone || m.mode == Mode::Dead || !near(m.x, m.y) { continue; }
            let Some((h, radius, kind)) = self.procession_light(m).or_else(|| crate::shine::own_light(m)) else { continue };
            out.push(Light { x: m.x, y: m.y, h, radius, kind });
        }
        self.growth_lights(&mut out);
        self.root_lights(&mut out);
        // How lit the delver is: their own lamp, and whatever else reaches them.
        let lamp = if self.player.lamp_up && time >= self.player.gloom_until { 0.35 + 0.5 * (self.player.sees / BANDS[0].sees) } else { 0.1 };
        let around = out.iter().filter(|l| !matches!(l.kind, LightKind::Lamp | LightKind::Warden | LightKind::Moth)).map(|l| (l, (l.x - px).hypotenuse(l.y - py))).filter(|(l, d)| *d < l.radius && clear(&self.floor, l.x, l.y, px, py, true)).map(|(l, d)| 1. - d / l.radius).fold(self.sky_lights(px, py), Alike::larger);
        // Somebody overgrown who keeps still is one more thing with moss on it. Their own lamp gives them away as ever.
        let around = if self.player.moving { around } else { around * (1. - self.player.limbs.hides()) };
        self.player.exposure = (lamp + around * 0.7).clamp(0., 1.);
        self.lights = out;
    }
}

/// What Use says of a forge or an anvil when there is nothing to work there with.
const BARE_BENCH: &str = "See what an edge could be made of here";
#[derive(Clone, Copy)]
pub(crate) enum Target { Thing(usize), Door(usize), /// By id, in `lost`.
    Suit(u32), Arrow(u32),
    Wound(crate::wounds::Treatment), /// One of those above, by id.
    Folk(u32), /// By id, in `lost`.
    Piece(u32), /// Fills the lantern with what is underfoot.
    Scoop, /// Presses a ball out of the snow that is looked at.
    Snow, /// One of the party, who lies there.
    Seat(usize), /// Hangs on it what is in the hand.
    Wall, /// The old boards at an empty bridge seat.
    Bridge(usize),
    Plot(usize),
}
#[derive(Clone, Copy)]
enum Service { Name(Item), Lift(Item), Mend(&'static str),
    Powder(crate::passage::Powder) }

impl Door {
    /// All of the doorway, however broad.
    pub fn tiles(&self) -> impl Iterator<Item = (i32, i32)> + Clone + use<> { let (x, y, across) = (self.x, self.y, self.across); (0..self.wide).map(move |k| if across { (x, y + k) } else { (x + k, y) }) }
}

impl Mob {
    pub fn set(&mut self, mode: Mode) {
        if self.mode == mode { return; }
        self.leave(self.act());
        (self.mode, self.t) = (mode, 0.);
        // Whoever draws back begins another blow, and that has met nobody yet.
        if mode == Mode::Windup { self.wits.landed = false; }
    }
    /// It was seen doing `did`, and now does something else. What it had hardly begun was never seen.
    pub(crate) fn leave(&mut self, did: (gem_matter::Act, f32)) { if self.since >= 0.06 { self.was = did; } self.since = 0.; }
    /// Knocked back into the start of its stagger, whatever it was at.
    pub fn reel(&mut self, long: f32) { self.leave(self.act()); self.mode = Mode::Stagger; self.t = 0.; self.timer = long; }
    /// Too big for what falls or flies to fell it as it does the others.
    pub(crate) fn vast(&self) -> bool { matches!(self.kind, MobKind::Warden | MobKind::Crown) }
    /// Can be struck: whatever comes apart, and the Keeper.
    pub fn fightable(&self) -> bool { !self.gone && self.mode != Mode::Dead && !self.ducks() && (crate::ether::parts(self.kind) || self.kind == MobKind::Keeper) }
    /// Opens doors and blocks doorways.
    pub fn walks(&self) -> bool { crate::beings::made(self.kind) || crate::folk::is(self.kind) || matches!(self.kind, MobKind::Warden | MobKind::Bonehand | MobKind::Cutpurse | MobKind::Rat | MobKind::Husk | MobKind::Louse | MobKind::Stoat | MobKind::Olm | MobKind::Chiton) }
    /// Can put weight on a surface, for things that bite feet. The floor is asked separately.
    pub fn grounded(&self) -> bool {
        !self.gone && !self.falling() && !self.flies() && self.h <= crate::tuning::falls::SETTLES
            && !matches!(self.mode, Mode::Dead | Mode::Sleep)
            && (self.walks() || self.kind == MobKind::Harrier && self.h == 0.)
    }
}

#[test]
fn arriving_once_opens_the_same_world() {
    // Match the old two-floor start byte for byte, including the first simulation step.
    for seed in [0, 7, 0x9e37_79b1, u32::MAX] {
        let delver = Delver::ALL[seed as usize % Delver::ALL.len()];
        let mut old = World::arriving(seed, delver, Floor::generate(seed, 1, Options::default()));
        old.odds = crate::odd::Odds::begun(seed, None);
        old.enter(1);
        let mut now = World::new(seed, delver);
        for _ in 0..2 {
            let save = old.save_exact();
            assert!(!save.is_empty());
            assert!(save == now.save_exact(), "first difference at seed {seed}");
            assert_eq!(crate::tape::sums(&old), crate::tape::sums(&now));
            old.step(&Input::default());
            now.step(&Input::default());
        }
    }
}
