//! One to four players in one world. `World::player` is whoever is SEATED: everything that says `player` means them. The others
//! stand aside in here, each with all that is theirs alone, and sitting somebody down swaps them into the places where it has
//! always stood. With one player nothing is ever swapped, and nothing is worked out differently.
//!
//! Who has to be seated follows from the question. What somebody does: they are, in their turn. What a creature does: whoever
//! it has noticed (`turns_to_quarry`). What a thing does: the nearest to it (`turns_to`). What fire, water and falling stone
//! do: everybody, one after another (`each`). Whose machine it is only the shell asks, between two steps.
//!
//! The hooks into the other files are put there by `scripts/party.mjs`.

mod apart;
mod whole;

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::blind::Scent;
use crate::craft::Store;
use crate::data::*;
use crate::ether::{Grain, Mind};
use crate::fate::Fate;
use crate::haven::Haven;
use crate::home::Home;
use crate::house::Shown;
use crate::map::*;
use crate::nav::{self, Field, clear};
use crate::places::PlaceId;
use crate::sim::Hidden;
use crate::state::*;
use crate::tuning::ether::{BEAM_REACH, UNRAVEL_REACH};
use crate::tuning::party::*;
use crate::tuning::{BANDS, DT, HURT_GRACE};
use std::mem::{swap, take};

pub const PARTY_MAX: usize = 4;
/// Whether there can be more than one at all. In a browser there cannot, and it does not carry what that takes: with this known
/// while it is built, everything behind `alone` falls away.
pub const SEVERAL: bool = cfg!(not(all(target_arch = "wasm32", target_os = "unknown")));

/// What the rules keep about one body in `Hidden`, by the same names.
macro_rules! own { ($($f:ident: $t:ty),* $(,)?) => {
    #[derive(Clone, Default)]
    struct Own { $($f: $t),* }
    impl Own { fn swap(&mut self, s: &mut Hidden) { $(swap(&mut self.$f, &mut s.$f);)* } }
} }
own! {
    scent: Scent, to_player: Field, player_key: (usize, u32), stride: f32, loud_at: f32, struck: bool, still: f32, reels_until: f32, fell_on: f32, brews: f32, lamp_for: f32, draft_at: f32,
    plate_under: Option<usize>, pitch: f32, swing_tilt: f32, edge: Option<(f32, f32)>, told_dull: bool, view: Vec<u8>, coming: f32, wants: (f32, f32),
    salvaging: Store, soothes_at: f32,
}

/// Their lungs, when a cracked lantern was in air that burns, what their flame says of the air, and whether that has been told.
#[derive(Clone)]
struct Air { me: crate::smoke::Lungs, warned: f32, tells: f32, told: bool }
impl Default for Air { fn default() -> Air { Air { me: Default::default(), warned: f32::MAX, tells: 0., told: false } } }

/// Somebody who is not seated. The place of whoever is holds nothing of use.
#[derive(Clone, Default)]
struct Seat { player: Player, delver: Delver, prompt: Option<Prompt>, notice: String, notice_at: f32, fate: Fate, haven: Haven, under: usize, air: Air, own: Own, /// Where they are: see `apart`.
    place: PlaceId, /// Whose body has left the game. Their number is kept.
    gone: bool }

/// Whom a creature is after: its id, their seat, and until when it is not to be talked out of that.
#[derive(Clone, Copy, Debug)]
struct After { mob: u32, seat: u8, till: f32 }
/// What has reached somebody's purse in this step: how much, from where in all, and how many.
type Got = (f32, (f32, f32, f32), f32);

#[derive(Clone, Default)]
pub struct Party {
    /// None for a party of one; otherwise as many as there are, the seated one's place among them.
    out: Vec<Box<Seat>>, seated: u8, gone: bool, /// In order of `mob`.
    after: Vec<After>, /// The same of the other places somebody is in, and the lamps there.
    aside: Vec<apart::Aside>, /// Whoever pressed Use at a stair that a friend is at the foot of already: from where.
    stair: Option<PlaceId>, /// From which event on they are whose, and where.
    said: Vec<(usize, u8, PlaceId)>, /// Which of the lights are lamps in somebody's hand.
    lamps: Vec<(usize, u8)>, got: [Got; PARTY_MAX], /// Somebody is having their turn.
    turn: bool, /// Who has ever been here, a bit each.
    came: u8,
    pub(crate) hands: Vec<crate::share::HandOff>,
    pub(crate) share_mark: u32,
    pub(crate) road_work: Option<crate::road::RoadWork>,
    pub(crate) barter: crate::barter::Barters,
}
impl Party {
    /// Of all of them, the seated one's being `mine`.
    pub(crate) fn havens<'a>(&'a self, mine: &'a Haven, here: PlaceId) -> impl Iterator<Item = &'a Haven> { std::iter::once(mine).chain(self.out.iter().enumerate().filter(move |(k, s)| *k != self.seated as usize && !s.gone && s.place == here).map(|(_, s)| &s.haven)) }
    #[inline(always)]
    pub(crate) fn alone(&self) -> bool { !SEVERAL || self.out.is_empty() }
    /// What a grain on its way to the seated one says of whose it is: see `Grain::host`.
    #[inline(always)]
    pub(crate) fn hosts(&self) -> u32 { (self.seated as u32) << 1 }
    /// Who the seated one is to `Treads`.
    pub(crate) fn feet(&self) -> u32 { feet_of(self.seated as usize) }
}
/// The same of whoever sits there.
pub(crate) fn feet_of(seat: usize) -> u32 { if seat == 0 { 0 } else { u32::MAX - seat as u32 } }
/// Whether that number in `Treads` is a player's.
pub(crate) fn walks(who: u32) -> bool { who == 0 || who > u32::MAX - PARTY_MAX as u32 }

impl Player {
    /// Has a life left. Whoever has none lies there, and somebody else can bring them back.
    pub fn stands(&self) -> bool { self.lives > 0 }
}

/// What everybody was given for one step.
pub(crate) struct Given { pub all: [Input; PARTY_MAX], /// What moves on a screen that is everybody's.
    pub any: Input }
/// Where the players look, for the grains. Nobody in it for a party of one.
pub(crate) struct Eyes([Eye; PARTY_MAX], usize);
#[derive(Clone, Copy, Default)]
struct Eye { seat: usize, x: f32, y: f32, look: (f32, f32), beam: f32, up: bool }
pub(crate) type Looks = (f32, f32, (f32, f32), f32);

impl World {
    /// A run for one to four. The first is the host: the alarm goes by what they are.
    pub fn party(seed: u32, delvers: &[Delver]) -> World {
        let mut w = World::new(seed, delvers.first().copied().unwrap_or(Delver::ALL[0]));
        for d in delvers.iter().skip(1) { w.joins(*d); }
        if !w.party.alone() { w.write_checkpoint(); }
        w
    }

    /// Their run is over, and all who are still here begin another, each at the seat they had. Nothing happens while it goes on:
    /// whoever asks for it a moment after somebody else has asked does not take the new one away again.
    pub fn party_anew(&mut self, seed: u32) {
        if !matches!(self.phase, Phase::Won | Phase::Lost) { return; }
        let who: Vec<Option<Delver>> = (0..self.seats()).map(|k| (!self.quit(k)).then(|| self.who(k))).collect();
        let delver = who[0].unwrap_or(self.who(0));
        let mut w = if self.ways.above { World::above_as(seed, delver, 0, Home { road: self.home.road, ..Default::default() }, Default::default()) } else { World::new(seed, delver) };
        w.set_breaks(self.breaks());
        w.home.lockers = std::mem::take(&mut self.home.lockers);
        w.home.lockers.forgets_outfits();
        w.party.road_work = self.party.road_work.map(|mut work| { work.finished_at = None; work });
        for (k, d) in who.iter().enumerate().skip(1) { if let Some(d) = d { w.joins_at(k, *d); } }
        if who[0].is_none() { w.quits(0); }
        if !w.party.alone() { w.write_checkpoint(); }
        *self = w;
    }

    // ------------------------------------------------------------ who is who
    /// How many places there are, those of whoever has left among them.
    #[inline(always)]
    pub fn seats(&self) -> usize { if self.party.alone() { 1 } else { self.party.out.len() } }
    /// Whose place `player` is now. After every step it is 0.
    #[inline(always)]
    pub fn seated(&self) -> usize { self.party.seated as usize }
    /// Makes somebody `player`. It changes nothing but that; what all have in common goes along: the gems and what is owed at
    /// the door, what is known, and what has been tried.
    #[inline(always)]
    pub fn sit(&mut self, k: usize) { if !self.party.alone() && k != self.party.seated as usize && k < self.party.out.len() { self.sits(k); } }
    fn sits(&mut self, k: usize) {
        if self.party.out[k].place != self.floor.place { return self.sits_there(k); }
        self.party_says(k, self.floor.place);
        self.changes(k);
        let was = std::mem::replace(&mut self.party.seated, k as u8) as usize;
        self.party.out.swap(was, k);
    }
    /// Whatever is told from now on is told of them, and there.
    fn party_says(&mut self, k: usize, at: PlaceId) {
        let n = self.events.len();
        if self.party.said.last().is_none_or(|s| s.0 > n) { self.party.said.clear(); self.party.said.push((0, self.party.seated, self.floor.place)); }
        match self.party.said.last_mut() { Some(s) if s.0 == n => (s.1, s.2) = (k as u8, at), _ => self.party.said.push((n, k as u8, at)) }
    }
    /// What is here changes places with what lies at `k`.
    fn changes(&mut self, k: usize) {
        let World { player, delver, prompt, notice, notice_at, fate, haven, green, smoke, sim, party, .. } = self;
        let Party { out, gone, .. } = party;
        let s = &mut *out[k];
        s.player.gems = player.gems;
        s.player.owed = player.owed;
        swap(&mut s.player.known, &mut player.known);
        s.fate.tried.clone_from(&fate.tried);
        swap(&mut s.player, player);
        swap(&mut s.delver, delver);
        swap(&mut s.prompt, prompt);
        swap(&mut s.notice, notice);
        swap(&mut s.notice_at, notice_at);
        swap(&mut s.fate, fate);
        swap(&mut s.haven, haven);
        swap(&mut s.under, &mut green.under);
        swap(&mut s.gone, gone);
        swap(&mut s.air.me, &mut smoke.me);
        swap(&mut s.air.warned, &mut smoke.warned);
        swap(&mut s.air.tells, &mut smoke.tells);
        swap(&mut s.air.told, &mut smoke.told);
        s.own.swap(sim);
    }
    /// Does something as somebody, and then whoever was seated is again.
    #[inline(always)]
    pub fn by<R>(&mut self, k: usize, go: impl FnOnce(&mut World) -> R) -> R {
        if self.party.alone() { return go(self); }
        let was = self.seated();
        self.sit(k);
        let r = go(self);
        self.sit(was);
        r
    }
    /// Somebody as they are, without sitting them down. The gems that count are the seated one's.
    pub fn seat(&self, k: usize) -> &Player { if self.party.alone() || k == self.seated() { &self.player } else { &self.party.out[k].player } }
    /// How far up or down somebody looks.
    pub fn nods(&self, k: usize) -> f32 { if self.party.alone() || k == self.seated() { self.sim.pitch } else { self.party.out[k].own.pitch } }
    pub fn who(&self, k: usize) -> Delver { if self.party.alone() || k == self.seated() { self.delver } else { self.party.out[k].delver } }
    /// Two of them at once. They have to be two. The first is seated by it and stays so: the gems that count are theirs.
    pub fn pair_of(&mut self, a: usize, b: usize) -> Option<(&mut Player, &mut Player)> {
        if a == b || a.larger(b) >= self.seats() { return None; }
        self.sit(a);
        let at = a;
        let (low, high) = self.party.out.split_at_mut(a.larger(b));
        let (l, h) = (&mut low[a.smaller(b)].player, &mut high[0].player);
        let (l, h) = if a.smaller(b) == at { (&mut self.player, h) } else if a.larger(b) == at { (l, &mut self.player) } else { (l, h) };
        Some(if a < b { (l, h) } else { (h, l) })
    }
    /// Is not here, whether they are in another place or have left the game: nobody here waits for them, and nothing is after them.
    pub fn left(&self, k: usize) -> bool { self.quit(k) || self.at(k) != self.floor.place }
    /// Has left the game.
    pub fn quit(&self, k: usize) -> bool { if self.party.alone() || k == self.seated() { self.party.gone } else { self.party.out[k].gone } }
    /// Everybody who is here, with the number of their seat; also whoever lies there.
    pub fn everybody(&self) -> impl Iterator<Item = (usize, &Player)> { (0..self.seats()).filter(|k| !self.left(*k)).map(|k| (k, self.seat(k))) }
    pub fn stands(&self, k: usize) -> bool { k < self.seats() && !self.left(k) && self.seat(k).stands() }
    pub(crate) fn anybody(&self, is: impl Fn(&Player) -> bool) -> bool { self.everybody().any(|p| is(p.1)) }
    /// The seated one lies there while others go on.
    #[inline(always)]
    pub fn lies_down(&self) -> bool { !self.party.alone() && (self.player.lives <= 0 || self.party.gone) }
    /// Whose `events[i]` is: it happened to them, by them or near them. Good until the events are drained.
    pub fn whose(&self, i: usize) -> usize { self.told_by(i).0 }
    fn told_by(&self, i: usize) -> (usize, PlaceId) { self.party.said.iter().rev().find(|s| s.0 <= i).map_or((0, self.floor.place), |s| (s.1 as usize, s.2)) }
    /// The same for all of them.
    pub fn owners(&self) -> Vec<u8> { (0..self.events.len()).map(|i| self.whose(i) as u8).collect() }
    /// Leaves in `events` what somebody hears of them: all that is their own, and of the others' what goes past their own hands and purse.
    /// What is told in another place is for whoever listens at a hole: see `World::heard_through`.
    pub fn hears(&mut self, seat: usize) {
        if self.party.alone() { return; }
        let here = self.at(seat);
        let whose: Vec<(usize, PlaceId)> = (0..self.events.len()).map(|i| self.told_by(i)).collect();
        let (mut i, mut far) = (0, vec![]);
        self.events.retain(|e| {
            let (who, at) = whose[i];
            i += 1;
            let all = crate::seen::heard(e.kind);
            if who != seat && at != here && all { far.push((at, *e)); }
            who == seat || at == here && (all || e.floor_pickup().is_some())
        });
        // Whoever lies where nobody stands hears what goes on there all the same.
        let (mine, others): (Vec<_>, Vec<_>) = take(&mut self.sim.links.beyond).into_iter().partition(|b| b.0 == here);
        self.events.extend(mine.into_iter().map(|b| b.1));
        self.sim.links.beyond = others;
        self.sim.links.beyond.append(&mut far);
        self.party.said = vec![(0, seat as u8, here)];
    }
    /// Whether what sweeps through a room can meet the seated one. Whoever is alone is in there, or it would not turn; one of several
    /// may stand behind the wall.
    pub(crate) fn arms_reach(&self, room: i32) -> bool { self.party.alone() || self.player.room == room }
    /// Whose lamp that light is, if it is one that somebody carries.
    pub fn lamp_of(&self, light: usize) -> Option<usize> {
        if self.party.alone() { return self.lights.get(light).filter(|l| l.kind == LightKind::Lamp).map(|_| 0); }
        self.party.lamps.iter().find(|l| l.0 == light).map(|l| l.1 as usize)
    }

    // ------------------------------------------------------------ coming and going
    /// Somebody new, beside those who stand. None when the party is full.
    pub fn joins(&mut self, delver: Delver) -> Option<usize> { let k = (0..self.seats()).find(|k| self.quit(*k)).unwrap_or(self.seats()); self.joins_at(k, delver).then_some(k) }
    /// The same in a place of one's choosing, if nobody has it. Those between it and the last are empty then, as if somebody
    /// had left them.
    pub fn joins_at(&mut self, k: usize, delver: Delver) -> bool {
        if !self.joins_seat(k, delver, true) { return false; }
        self.lands_beside(k);
        self.party_lights();
        true
    }
    /// Somebody new comes through the socket to a free stone in the owner's courtyard.
    pub fn joins_courtyard(&mut self, k: usize, delver: Delver) -> bool {
        use crate::courtyard_ward::COURTYARD_SOCKET;
        let Some((x, y)) = self.courtyard_arrival() else { return false };
        if k == 0 || !self.joins_seat(k, delver, false) { return false; }
        self.home.lockers.clear_seat(k);
        self.bags_go_with(|seat| seat == k);
        self.by(k, |w| {
            w.sets_down(x, y);
            w.player.face = (COURTYARD_SOCKET.1 - y).arctangent2(COURTYARD_SOCKET.0 - x);
        });
        self.party_lights();
        self.write_checkpoint();
        true
    }
    /// A save of the owner's land and belongings, while the visit itself goes on.
    pub fn courtyard_owner_copy(&self) -> Option<World> {
        if !self.on_courtyard() || !self.stands(0) { return None; }
        let mut home = self.clone();
        home.sit(0);
        for k in 1..home.seats() { if !home.left(k) { home.quits(k); } }
        home.close_courtyard_party().then_some(home)
    }
    /// The owner keeps the courtyard and their own possessions when the others have gone.
    pub fn close_courtyard_party(&mut self) -> bool {
        if !self.has_courtyard() || self.left(0) || self.everybody().any(|(k, _)| k != 0) { return false; }
        self.sit(0);
        self.home_drawn_in();
        self.home.lockers.keep_owner();
        self.bags_go_with(|seat| seat != 0);
        self.party = Party::default();
        self.party_lights();
        self.write_checkpoint();
        true
    }
    fn joins_seat(&mut self, k: usize, delver: Delver, brings_gems: bool) -> bool {
        if !SEVERAL || k >= PARTY_MAX || k < self.seats() && !self.quit(k) { return false; }
        if self.party.alone() { self.party.out.push(Default::default()); self.party.came = 1; self.shares_road(); }
        while self.party.out.len() <= k { let s = Seat { gone: true, ..self.new_seat(delver) }; self.party.out.push(Box::new(s)); }
        let was = self.seated();
        // Whoever comes, comes to somebody who stands.
        self.sit((0..self.seats()).find(|o| *o != k && self.up(*o)).unwrap_or((k == 0) as usize));
        let s = self.new_seat(delver);
        // Nobody brings their gems twice.
        let brings = if brings_gems && self.party.came >> k & 1 == 0 { s.player.gems } else { 0 };
        self.party.came |= 1 << k;
        *self.party.out[k] = s;
        self.player.gems += brings;
        self.sit(was);
        true
    }
    fn new_seat(&self, delver: Delver) -> Seat { Seat { player: World::arriving(self.seed, delver, blank(0, 0, 1, 1, vec![])).player, delver, own: self.new_own(), under: usize::MAX, place: self.floor.place, ..Default::default() } }
    /// Gone for good, and the number with them, until somebody else takes it.
    pub fn quits(&mut self, k: usize) {
        if self.party.alone() || k >= self.seats() { return; }
        if k == 0 && let Some(work) = &mut self.party.road_work { work.founder = false; }
        self.party_drawn_in(k);
        self.by(k, |w| { w.party.gone = true; w.player.lamp_up = false; w.prompt = None; });
        self.party.after.retain(|a| a.seat as usize != k);
        self.party.barter.remove(k);
        self.home_drawn_in();
        if self.phase == Phase::Play && !(0..self.seats()).any(|k| self.up(k)) { self.ended_by = "nobody was left"; (self.phase, self.phase_t) = (Phase::Lost, 0.); self.home_hears(crate::home::Fate::Lost, None); }
    }
    /// Up again, with so many lives.
    pub fn raise(&mut self, k: usize, lives: i32) { if k < self.seats() { self.by(k, |w| { w.player.lives = lives.clamp(1, w.player.max_lives.max(1)); w.party_rises(); }); } }
    pub(crate) fn party_rises(&mut self) { if self.player.act == Act::Dead && self.player.lives > 0 { (self.player.act, self.player.act_t, self.player.safe_until) = (Act::Idle, 0., self.time + HURT_GRACE); } }
    /// Somebody has no life left. Whether the others go on without them.
    pub(crate) fn party_falls(&mut self) -> bool {
        let me = self.seated();
        if !(0..self.seats()).any(|k| k != me && self.up(k)) { return false; }
        (self.player.moving, self.player.sprinting, self.player.vx, self.player.vy, self.player.ill, self.prompt) = (false, false, 0., 0., 0., None);
        self.party.after.retain(|a| a.seat as usize != me);
        let who = self.delver.info().name;
        for k in 0..self.seats() { if k != me && self.stands(k) { self.by(k, |w| w.say(format!("The {who} is down. A gem in the wound, or a life of yours, brings them back."))); } }
        self.tells_apart(|_| format!("The {who} is down, and only whoever is there can help."));
        true
    }
    /// Whether the party may take the stair: whoever stands has to be at it.
    pub(crate) fn party_leaves(&mut self) -> bool {
        if self.party.alone() { return true; }
        let at = (self.player.x, self.player.y);
        let here = self.everybody().filter(|p| p.1.stands()).all(|p| (p.1.x - at.0).hypotenuse(p.1.y - at.1) < WAITS);
        if !here { self.not_alone(); return false; }
        self.all_here()
    }

    fn new_own(&self) -> Own { Own { to_player: Field::new(&self.floor), player_key: (usize::MAX, 0), view: vec![0; self.floor.tiles.len()], ..Default::default() } }
    /// On another floor nothing is left of what was kept about the others on the last one.
    pub(crate) fn party_opens(&mut self) {
        if self.party.alone() { return; }
        let here = self.floor.place;
        for s in &mut self.party.out { s.place = here; }
        self.party.aside.clear();
        self.aid_wakes();
        self.party.hands.clear();
        self.party.barter.clear();
        self.party.after.clear();
        for k in 0..self.party.out.len() { if k != self.seated() { let own = self.new_own(); let s = &mut self.party.out[k]; (s.own, s.haven, s.under, s.air, s.prompt) = (own, Haven::default(), usize::MAX, Air::default(), None); } }
    }
    pub(crate) fn not_alone(&mut self) { self.say("Not without the others."); }
    /// Everybody but the first beside the first, each on a tile of their own.
    pub(crate) fn party_lands(&mut self) { for k in 1..self.seats() { self.lands_beside(k); } }
    fn lands_beside(&mut self, k: usize) {
        let by = (0..self.seats()).find(|o| *o != k && self.stands(*o)).unwrap_or(0);
        let (at, face) = { let p = self.seat(by); ((p.x, p.y), p.face) };
        self.lands_by(k, at, face);
    }
    /// As near that point as there is room for them.
    fn lands_by(&mut self, k: usize, at: (f32, f32), face: f32) {
        let f = &self.floor;
        let free = |x: f32, y: f32| {
            let i = f.idx(x, y);
            f.tiles[i].open() && f.flags[i] & SOLID == 0 && clear(f, at.0, at.1, x, y, false) && !nav::bumps(f, x, y, crate::tuning::PLAYER_R, &self.sim.walk) && f.room_of(x, y) == f.room_of(at.0, at.1) && (f.ground_at(x, y) - f.ground_at(at.0, at.1)).abs() < crate::heights::CLIMB
                && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i) && !self.mobs.iter().any(|m| !m.gone && m.mode != Mode::Dead && (m.x - x).hypotenuse(m.y - y) < 0.8)
                && !self.everybody().any(|(o, p)| o != k && f.idx(p.x, p.y) == i)
        };
        let ring = |r: i32| (-r..=r).flat_map(move |b| (-r..=r).map(move |a| (a, b))).filter(move |(a, b)| a.abs().larger(b.abs()) == r);
        let to = (1..5).flat_map(ring).map(|(a, b)| (at.0.floor() + a as f32 + 0.5, at.1.floor() + b as f32 + 0.5)).find(|p| free(p.0, p.1)).unwrap_or(at);
        let (time, z) = (self.time, self.floor.ground_at(to.0, to.1));
        self.by(k, |w| { let p = &mut w.player; (p.z, p.pz, p.vz, p.stood) = (z, z, 0., to); (p.x, p.y, p.px, p.py, p.vx, p.vy, p.face, p.room, p.safe_until) = (to.0, to.1, to.0, to.1, 0., 0., face, -2, p.safe_until.larger(time + HURT_GRACE)); });
    }
    /// What was on its way to each of them arrives, before the floor is gone or whoever it was going to.
    pub(crate) fn party_home(&mut self) {
        if self.party.alone() { return; }
        let mut k = 0;
        while k < self.grains.len() {
            let g = self.grains[k];
            if g.mind != Mind::Reel { k += 1; continue; }
            self.by((g.host >> 1) as usize, |w| { w.salvage_drawn(&g); w.player.ether = (w.player.ether + g.worth).smaller(crate::tuning::ether::ETHER_MAX); });
            self.grains.swap_remove(k);
        }
    }
    /// Whoever has left gets nothing more: it falls where it is.
    fn home_drawn_in(&mut self) { for k in 0..self.grains.len() { let g = &self.grains[k]; if g.mind == Mind::Reel && self.left((g.host >> 1) as usize) { let g = &mut self.grains[k]; (g.mind, g.host, g.t, g.vx, g.vy, g.vh) = (Mind::Fly, 0, 0., 0., 0., 0.); } } }

    // ------------------------------------------------------------ whom it concerns
    /// Everybody in the game, one after another.
    #[inline(always)]
    pub(crate) fn each(&mut self, mut go: impl FnMut(&mut World)) {
        if self.party.alone() { return go(self); }
        let was = self.seated();
        for k in 0..self.seats() { if !self.left(k) { self.sit(k); go(self); } }
        self.sit(was);
    }
    /// For whom that holds, a bit each.
    pub(crate) fn those(&self, is: impl Fn(&Player) -> bool) -> u8 { self.everybody().filter(|p| is(p.1)).fold(0, |a, p| a | 1 << p.0) }
    pub(crate) fn each_of(&mut self, of: u8, mut go: impl FnMut(&mut World)) { for k in 0..self.seats() { if of >> k & 1 == 1 { self.by(k, &mut go); } } }
    /// Nobody in particular: the first who stands.
    #[inline(always)]
    pub(crate) fn sits_back(&mut self) { if !self.party.alone() { let k = (0..self.seats()).find(|k| self.stands(*k)).or_else(|| (0..self.seats()).find(|k| !self.left(*k))).unwrap_or(0); self.sit(k); } }
    /// Of those who stand the one for whom that is least, or whoever is seated.
    pub(crate) fn party_least(&self, of: impl Fn(&Player) -> Option<f32>) -> usize {
        if self.party.alone() { return 0; }
        self.everybody().filter(|p| p.1.stands()).filter_map(|(k, p)| Some((k, of(p)?))).min_by(|a, b| a.1.against(&b.1)).map_or(self.seated(), |a| a.0)
    }
    pub(crate) fn party_where(&self, is: impl Fn(&Player) -> bool) -> usize { self.party_least(|p| is(p).then_some(0.)) }
    /// Where they are; the places nobody has say where the first is.
    pub(crate) fn party_spots(&self) -> [(f32, f32); PARTY_MAX] {
        let mut at = [(self.player.x, self.player.y); PARTY_MAX];
        if !self.party.alone() { for (k, p) in self.everybody() { at[k] = (p.x, p.y); } }
        at
    }
    /// How far that is from the nearest of them, going along the walls.
    pub(crate) fn party_far(&self, x: f32, y: f32) -> f32 { self.everybody().map(|(_, p)| (x - p.x).abs() + (y - p.y).abs()).fold(f32::MAX, Alike::smaller) }
    /// How far that is from the nearest of them, as a bird flies.
    pub(crate) fn party_near(&self, x: f32, y: f32) -> f32 { self.everybody().map(|(_, p)| (x - p.x).hypotenuse(y - p.y)).fold(f32::MAX, Alike::smaller) }
    /// The first for whom that holds when they are seated, whoever is now before the others.
    pub(crate) fn party_first(&mut self, is: impl Fn(&World) -> bool) -> usize {
        let was = self.seated();
        if self.party.alone() || is(self) { return was; }
        (0..self.seats()).find(|k| *k != was && !self.left(*k) && self.by(*k, |w| is(w))).unwrap_or(was)
    }
    /// Whether the seated one is the first of those who are here: for what is done once, among what is done for each.
    #[inline(always)]
    pub(crate) fn party_leads(&self) -> bool { self.party.alone() || (0..self.seats()).find(|k| !self.left(*k)) == Some(self.seated()) }
    /// Who has something in them that a charge goes for, a bit each.
    pub(crate) fn party_draws(&mut self) -> u8 { let mut all = 0; self.each(|w| if w.draws_charge() { all |= 1 << w.seated(); }); all }
    /// The room each of them is in, as a haven.
    pub(crate) fn havens(&self) -> impl Iterator<Item = &Haven> { self.party.havens(&self.haven, self.floor.place) }
    /// Seats the nearest who stands.
    #[inline(always)]
    pub(crate) fn turns_to(&mut self, x: f32, y: f32) { if !self.party.alone() { let k = self.party_least(|p| Some((p.x - x).hypotenuse(p.y - y))); self.sit(k); } }
    #[inline(always)]
    pub(crate) fn turns_to_thing(&mut self, i: usize) { if !self.party.alone() { let t = &self.floor.things[i]; if !t.gone { let (x, y) = (t.x, t.y); self.turns_to(x, y); } } }
    /// Seats whom this one is after, or whom it might notice. Each goes by its own senses, and keeps to somebody until it has
    /// lost them or another is a good deal nearer.
    #[inline(always)]
    pub(crate) fn turns_to_quarry(&mut self, m: &Mob) { if !self.party.alone() { let k = self.quarry(m); self.sit(k); } }
    fn quarry(&mut self, m: &Mob) -> usize {
        let at = self.party.after.binary_search_by_key(&m.id, |a| a.mob);
        let had = at.ok().map(|i| self.party.after[i]).filter(|a| self.stands(a.seat as usize));
        if let Some(a) = had && (self.time < a.till || !self.sim.beat.wrapping_add(m.id).is_multiple_of(LOOKS)) { return a.seat as usize; }
        let busy = matches!(m.mode, Mode::Windup | Mode::Attack | Mode::Stagger | Mode::Dead);
        if let Some(a) = had && busy { return a.seat as usize; }
        let was = self.seated();
        let mut best: Option<(f32, usize)> = None;
        for k in 0..self.seats() {
            if !self.stands(k) { continue; }
            self.sit(k);
            let mine = had.is_some_and(|a| a.seat as usize == k);
            let notices = self.sees_player(m, true) && m.mode != Mode::Sleep || self.notices(m, &self.as_quarry()).is_some();
            // One that is after somebody goes over only to somebody it has noticed.
            if !notices && !mine && had.is_some() && m.mode == Mode::Chase { continue; }
            let far = self.to_player(m).0 * if notices { 1. } else { UNSEEN } * if mine { KEEPS_TO } else { 1. };
            if best.is_none_or(|b| far < b.0) { best = Some((far, k)); }
        }
        self.sit(was);
        let Some((_, k)) = best else { return was };
        self.is_after(m.id, k, 0.);
        k
    }
    fn is_after(&mut self, mob: u32, k: usize, till: f32) {
        let a = After { mob, seat: k as u8, till };
        match self.party.after.binary_search_by_key(&mob, |a| a.mob) { Ok(i) => self.party.after[i] = a, Err(i) => self.party.after.insert(i, a) }
    }
    /// Whom the first of that kind is after.
    pub(crate) fn party_after(&mut self, kind: MobKind) -> usize {
        if self.party.alone() { return 0; }
        let Some(m) = self.mobs.iter().find(|m| m.kind == kind && !m.gone) else { return self.seated() };
        let (id, x, y) = (m.id, m.x, m.y);
        self.party.after.iter().find(|a| a.mob == id && self.stands(a.seat as usize)).map_or_else(|| self.party_least(|p| Some((p.x - x).hypotenuse(p.y - y))), |a| a.seat as usize)
    }
    /// A blow has landed on it. Whoever struck it in their turn has its mind for a while.
    #[inline(always)]
    pub(crate) fn party_struck(&mut self, m: &Mob) { if self.party.turn { let (k, till) = (self.seated(), self.time + GRUDGE); self.is_after(m.id, k, till); } }

    // ------------------------------------------------------------ a step
    pub(crate) fn party_given(&mut self, inputs: &[Input]) -> Given {
        let mut g = Given { all: [Input::default(); PARTY_MAX], any: inputs.first().copied().unwrap_or_default() };
        self.party.turn = false;
        for (to, i) in g.all.iter_mut().zip(inputs) { *to = i.sane(); }
        if self.party.alone() { return g; }
        g.any.use_ = inputs.iter().any(|i| i.use_);
        g.any.attack = inputs.iter().any(|i| i.attack);
        let n = self.events.len();
        if n == 0 || self.party.said.last().is_none_or(|s| s.0 > n) { self.party.said.clear(); self.party.said.push((0, self.party.seated, self.floor.place)); }
        self.sits_back();
        g
    }
    /// Seats somebody for their turn, and says whether they have one.
    #[inline(always)]
    pub(crate) fn party_turn(&mut self, k: usize, i: &Input) -> bool {
        if self.party.alone() { return true; }
        if self.at(k) != self.floor.place { return false; }
        self.sit(k);
        self.party.turn = !self.lies_down();
        // What has left their hand flies on.
        if self.lies_down() { self.shafts_step(); }
        if self.lies_down() && !self.party.gone { self.lies_there(i); }
        !self.lies_down()
    }
    pub(crate) fn party_turned(&mut self) { self.party.turn = false; self.party_apart(); self.barter_step(); self.sits_back(); }
    /// Two do not stay in one place: they would see nothing but each other's coat. Round walls and never over an edge.
    fn party_apart(&mut self) {
        if self.party.alone() { return; }
        for a in 0..self.seats() { for b in a + 1..self.seats() {
            let (p, q) = (self.seat(a), self.seat(b));
            if !p.stands() || !q.stands() || p.climbing() || q.climbing() || (p.z - q.z).abs() > 1. { continue; }
            let (dx, dy) = (q.x - p.x, q.y - p.y);
            let d = dx.hypotenuse(dy);
            if d >= APART { continue; }
            // In the very same place either way is as good: slantwise, since a wall may be on one side.
            let (ux, uy) = if d > 1e-3 { (dx / d, dy / d) } else { (0.8, 0.6) };
            let by = ((APART - d) * 0.5).smaller(DRIFTS * DT);
            for (k, by) in [(a, -by), (b, by)] { self.by(k, |w| { w.slide_player(w.player.z, ux * by, uy * by, true); }); }
        } }
    }
    /// Whoever lies there can still look about.
    fn lies_there(&mut self, i: &Input) {
        let p = &mut self.player;
        (p.px, p.py, p.act_t) = (p.x, p.y, p.act_t + DT);
        (p.act, p.moving, p.sprinting, p.vx, p.vy) = (Act::Dead, false, false, 0., 0.);
        if let Some(a) = i.aim { p.face = a; }
        self.sim.pitch = i.pitch.clamp(-1.3, 1.3);
        self.player.room = self.floor.room_of(self.player.x, self.player.y);
    }
    /// The plate under the seated one. `found` is what a party of one has just found.
    pub(crate) fn plate_here(&self, found: Option<usize>) -> Option<usize> {
        if self.party.alone() { return found; }
        let p = &self.player;
        self.floor.things.iter().rposition(|t| !t.gone && t.kind == ThingKind::Plate && (p.x - t.x).abs() < 0.5 && (p.y - t.y).abs() < 0.5)
    }

    // ------------------------------------------------------------ grains and purses
    /// What is on its way to whom, and nothing seen yet in this step.
    pub(crate) fn party_counts(&mut self) {
        if self.party.alone() { return; }
        let mut on: [(f32, Store); PARTY_MAX] = Default::default();
        for g in self.grains.iter().filter(|g| g.mind == Mind::Reel) { let o = &mut on[(g.host >> 1) as usize % PARTY_MAX]; o.0 += g.worth; if let Some(s) = g.drawn_stock() { o.1.add(s, 1); } }
        self.party.got = Default::default();
        let n = self.floor.tiles.len();
        self.each(|w| { (w.sim.coming, w.sim.salvaging) = take(&mut on[w.seated()]); w.sim.view.clear(); w.sim.view.resize(n, 0); });
    }
    pub(crate) fn party_eyes(&self) -> Eyes {
        let mut e = Eyes(Default::default(), 0);
        if self.party.alone() { return e; }
        for (k, p) in self.everybody() {
            let beam = if p.lamp_up && p.raise > 0.8 { (p.sees * BEAM_REACH).smaller(14.) } else { 0. };
            e.0[k] = Eye { seat: k, x: p.x, y: p.y, look: (p.face.cosine(), p.face.sine()), beam, up: p.stands() };
            e.1 = e.1.larger(k + 1);
        }
        e
    }
    /// Whose eyes count for a grain: whoever it flies to, or the nearest. They are seated if anything may come of it.
    #[inline(always)]
    pub(crate) fn party_eye(&mut self, e: &Eyes, g: &Grain, or: Looks) -> Looks { if e.1 == 0 { or } else { self.eye_of(e, g, or) } }
    fn eye_of(&mut self, e: &Eyes, g: &Grain, or: Looks) -> Looks {
        let far = |o: &Eye| (o.x - g.x).raised(2) + (o.y - g.y).raised(2);
        let reels = g.mind == Mind::Reel;
        let Some(o) = (if reels { e.0.get((g.host >> 1) as usize).filter(|o| o.seat < e.1) } else { e.0[..e.1].iter().filter(|o| o.up).min_by(|a, b| far(a).against(&far(b))) }).copied() else { return or };
        if reels || far(&o) < o.beam.larger(UNRAVEL_REACH).raised(2) { self.sit(o.seat); }
        (o.x, o.y, o.look, o.beam)
    }
    /// One has arrived. What a party of one adds up itself: with several each has a purse.
    #[inline(always)]
    pub(crate) fn party_takes(&mut self, g: &Grain) -> f32 {
        if self.party.alone() { return g.worth; }
        let o = &mut self.party.got[self.party.seated as usize];
        *o = (o.0 + g.worth, (o.1.0 + g.x, o.1.1 + g.y, o.1.2 + g.h), o.2 + 1.);
        0.
    }
    pub(crate) fn party_got(&mut self) {
        if self.party.alone() { return; }
        self.each(|w| {
            let (worth, at, n) = take(&mut w.party.got[w.party.seated as usize]);
            if worth <= 0. { return; }
            w.add_ether(worth);
            w.events.push(Event { kind: Ev::Unravel, x: at.0 / n, y: at.1 / n, h: at.2 / n, n: worth, cells: n as u64, mob: None });
        });
        self.sits_back();
    }

    // ------------------------------------------------------------ light
    /// Every light that is near anybody, once; and how lit each of them is, by the lamps of the others too.
    pub(crate) fn party_lights(&mut self) {
        if self.party.alone() { return self.light_up(); }
        let (mut all, mut lamps): (Vec<Light>, Vec<(usize, u8)>) = (vec![], vec![]);
        self.each(|w| {
            w.light_up();
            for l in &w.lights {
                if l.kind == LightKind::Lamp { if !w.lies_down() || w.player.lamp_up { lamps.push((all.len(), w.party.seated)); all.push(*l); } }
                else if !all.iter().any(|o| o.kind == l.kind && (o.x, o.y, o.h) == (l.x, l.y, l.h)) { all.push(*l); }
            }
        });
        self.each(|w| for (i, whose) in &lamps {
            let (l, p) = (&all[*i], &w.player);
            let d = (l.x - p.x).hypotenuse(l.y - p.y);
            if *whose == w.party.seated || d >= l.radius || !clear(&w.floor, l.x, l.y, p.x, p.y, false) { continue; }
            w.player.exposure = w.player.exposure.larger(0.1 + 0.75 * (l.radius / BANDS[0].sees).smaller(1.) * (1. - d / l.radius));
        });
        (self.lights, self.party.lamps) = (all, lamps);
    }

    // ------------------------------------------------------------ the save
    /// The text of each of them, the others' behind the first one's: a word each, with `~` for every blank.
    pub(crate) fn party_writes(&mut self, one: fn(&mut World)) {
        if self.party.alone() { return one(self); }
        let mut all: Vec<(usize, bool, String)> = vec![];
        let (here, fell) = (self.floor.place, take(&mut self.sim.fell));
        for k in 0..self.seats() { self.by(k, |w| {
            // What fell is told of the place it fell in.
            let theirs = (w.floor.place != here).then(|| w.sim.fell.clone());
            w.sim.fell = crate::ground::told_by(theirs.as_ref().unwrap_or(&fell), k);
            one(w);
            all.push((k, w.party.gone, take(&mut w.sim.checkpoint)));
            if let Some(f) = theirs { w.sim.fell = f; }
        }); }
        self.sim.fell = fell;
        let came = self.party.came;
        let left = |k: usize| format!(" left={}", 2 - (came >> k & 1));
        let mut text = String::new();
        for (k, gone, t) in all { if k == 0 { text += &t; if gone { text += &left(k); } } else { text += &format!(" seat{k}={}{}", t.replace(' ', "~"), if gone { left(k).replace(' ', "~") } else { String::new() }); } }
        self.party_checkpoint(text);
    }
    /// It is asked wherever the first one is.
    pub(crate) fn party_checkpoint(&mut self, text: String) {
        let here = self.floor.place;
        for k in 0..self.seats() { if self.at(k) != here { self.by(k, |w| w.sim.checkpoint.clone_from(&text)); } }
        self.sim.checkpoint = text;
    }
}

/// Reads what `party_writes` wrote, each with the reader for one. Everybody has from no lives to all of them, and one at least
/// has one, unless that seat is empty.
pub(crate) fn resumes(text: &str, home: Home, shown: Shown, one: fn(&str, Home, Shown) -> Option<World>) -> Option<World> {
    if !SEVERAL || !text.contains(" seat1=") { return one(text, home, shown); }
    let words: Vec<&str> = text.trim().split(' ').collect();
    let mut texts = vec![words.iter().filter(|w| !w.starts_with("seat")).copied().collect::<Vec<_>>().join(" ")];
    for k in 1..PARTY_MAX { match words.iter().find_map(|w| w.strip_prefix(&format!("seat{k}=")[..])) { Some(t) => texts.push(t.replace('~', " ")), None => break } }
    let mut all: Vec<(World, bool)> = vec![];
    let (mut stand, mut came) = (0, 0u8);
    for t in &texts {
        let word = |key: &str| t.split(' ').find_map(|w| w.strip_prefix(key));
        let (lives, gone) = (word("lives=")?.parse::<i32>().ok()?, word("left=").is_some());
        came |= ((word("left=") != Some("2")) as u8) << all.len();
        let t = if lives == 0 { t.replacen(" lives=0 ", " lives=1 ", 1) } else { t.clone() };
        let mut w = one(&t, home.clone(), shown.clone())?;
        if lives == 0 { (w.player.lives, w.player.act) = (0, Act::Dead); }
        if !(0..=w.player.max_lives).contains(&lives) { return None; }
        stand += (lives > 0 && !gone) as u32;
        all.push((w, gone));
    }
    if stand == 0 { return None; }
    let mut all = all.into_iter();
    let (mut w, gone) = all.next()?;
    w.party.gone = gone;
    let mut out: Vec<Box<Seat>> = vec![Default::default()];
    for (o, gone) in all { out.push(Box::new(Seat { own: w.new_own(), under: usize::MAX, player: o.player, delver: o.delver, fate: o.fate, gone, place: w.floor.place, ..Default::default() })); }
    (w.party.out, w.party.came) = (out, came);
    w.party_lands();
    w.party_lights();
    w.write_checkpoint();
    Some(w)
}

/// What `sums` counts, for each of them. Of a party of one it is what it always was.
pub(crate) fn sums(w: &World, one: fn(&World) -> Vec<(&'static str, u64)>) -> Vec<(&'static str, u64)> {
    fn road(w: &World, all: &mut Vec<(&'static str, u64)>) {
        if let Some(work) = w.party.road_work {
            let mark = u64::from(work.wood) << 1 | u64::from(work.founder);
            all.push(("road work", u64::from(work.finished_at.unwrap_or_default()) << 32 | mark));
        }
    }
    if w.party.alone() { let mut all = one(w); road(w, &mut all); return all; }
    let mut c = w.clone();
    c.sit(0);
    let mut all = one(&c);
    let mix = |to: &mut u64, n: u64| *to = (*to ^ n).wrapping_mul(0x100_0000_01b3).rotate_left(23);
    for k in 1..c.seats() {
        c.sit(k);
        for (to, of) in all.iter_mut().zip(one(&c)) { if matches!(to.0, "player" | "air" | "the haven" | "the rest") { mix(&mut to.1, of.1); } }
    }
    for to in all.iter_mut().filter(|a| a.0 == "creatures") { for a in &w.party.after { mix(&mut to.1, (a.mob as u64) << 8 | a.seat as u64); mix(&mut to.1, a.till.to_bits() as u64); } }
    for to in all.iter_mut().filter(|a| a.0 == "player") { for k in 0..w.seats() { mix(&mut to.1, (w.who(k) as u64) << 1 | w.quit(k) as u64); if w.at(k) != w.at(0) { mix(&mut to.1, w.at(k).0 as u64); } } }
    if !w.party.hands.is_empty() || w.party.share_mark != 0 {
        let mut o = crate::pack::Out(vec![], None);
        crate::pack::Pack::put(&w.party.hands, &mut o);
        crate::pack::Pack::put(&w.party.share_mark, &mut o);
        let text = crate::writing::letters(&o.0);
        all.push(("handoffs", crate::writing::sum(&[&text])));
    }
    if w.party.barter.written() {
        let mut o = crate::pack::Out(vec![], None);
        crate::pack::Pack::put(&w.party.barter, &mut o);
        let text = crate::writing::letters(&o.0);
        all.push(("barter", crate::writing::sum(&[&text])));
    }
    for to in all.iter_mut().filter(|a| a.0 == "grains") { for g in w.grains.iter().filter(|g| g.mind == Mind::Reel) { mix(&mut to.1, g.host as u64); } }
    road(w, &mut all);
    all
}

