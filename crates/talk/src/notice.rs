//! What Nine and Four can have noticed, read from the `World` after each step, and what of it is worth a word.
//!
//! Where the player is they know only as the guards know it: from their `Mark`, which has a place, a time and a sense. Of
//! their own bodies they know what they feel, of each other's what they see. Nothing is written back: who listens changes
//! nothing in the run. It goes by the steps of the world and not by frames, so the words are the same on every screen.

use crate::facts::*;
use crate::murmur;
use crate::rules::Reading;
use crate::talk::{Line, Said, Talk};
use gem_core::life::senses::{Mark, Of, Sense};
use gem_core::map::{DoorKind, MobKind, OPAQUE, ThingKind};
use gem_core::nav::{FAR, Field, clear};
use gem_core::rng::Rng;
use gem_core::{Ev, Mob, Mode, Phase, Weapon, World};
use gem_matter::{Can, Stuff, Zone};

/// Tiles, by the way sound goes, from which the player still hears them; how far apart two of them can talk; and how near the
/// Warden has to be, out of sight, for the small talk to stop.
const EARSHOT: u16 = 24;
const TOGETHER: f32 = 9.;
const WARDEN_NEAR: f32 = 13.;
/// Seconds between one bit of small talk and the next, at least and at most, and how many there are on a floor.
const APART: (f32, f32) = (16., 38.);
const CHATS: u32 = 9;
/// A thing is named that stands this near to where somebody was seen.
const BY: f32 = 2.2;
/// Whoever has had nothing to go by for so long has calmed down.
const CALM: f64 = 9.;
const PAIR: [Who; 2] = [Who::Nine, Who::Four];
/// Others of theirs, in the order in which they come to be missed.
const OTHERS: [&str; 3] = ["Seven", "Two", "Eleven"];

/// How somebody was at the last step.
#[derive(Clone, Copy)]
struct Was { mode: Mode, arms: i32, legs: i32, burns: bool, hurt: f32, mark: f32, saw: f64, sees: bool, heard: f64, dead: bool }
impl Was { fn new() -> Was { Was { mode: Mode::Idle, arms: 2, legs: 2, burns: false, hurt: 0., mark: 0., saw: -99., sees: false, heard: -99., dead: false } } }

/// Listens to the two of them for the player. One for a run.
pub struct Ears { pub talk: Talk, floor: (u32, u32, u32), was: [Was; 2], walk: Field, deaf: Vec<bool>, steps: u32, hears: bool, chat: f64, chats: u32,
    /// What comes to somebody's mind only after a while: when, and until when it is still worth it.
    later: Vec<(f64, f64, &'static str)>, smelt: Vec<Stuff>,
    /// The syllables that begin in this step, as a note, a voice and how it is said; and up to when they have been given out.
    pub voice: Vec<Syllable>, given: f64 }
#[derive(Clone, Copy, Debug)]
pub struct Syllable { pub note: f32, pub x: f32, pub y: f32, pub reading: Reading, pub who: Who, pub piece: u32 }

fn fights(m: &Mob) -> bool { matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack | Mode::Stagger | Mode::Rise) }
fn stuff(s: Stuff) -> Option<&'static str> { Some(match s { Stuff::Water => "water", Stuff::Oil => "oil", Stuff::Slag => "slag", Stuff::Blood => "blood", Stuff::Ice => "ice", _ => return None }) }
/// What somebody has in mind of the player. Bonehands have no mark of their own yet (ether/living brings it): until then it is
/// what their eyes would tell them now, or, when one starts up and sees nobody, that it heard something.
fn mark(w: &World, m: &Mob, was: Mode) -> Option<Mark> {
    let p = &w.player;
    let of = |by, sure| Mark { x: p.x, y: p.y, at: w.time, by, of: Of::You, id: 0, sure };
    m.soul.mark.filter(|q| q.at > 0.).or_else(|| w.notices(m, &w.as_quarry()).filter(|n| n.0 == Sense::Sight).map(|n| of(n.0, n.1))).or_else(|| (was == Mode::Idle && (fights(m) || m.mode == Mode::Seek)).then(|| of(Sense::Ear, 0.5)))
}
/// What the player is by, if it has a name that can be said.
fn by(w: &World, x: f32, y: f32) -> Option<&'static str> {
    let far = |a: f32, b: f32| (a - x).hypot(b - y);
    let things = w.floor.things.iter().filter(|t| !t.gone).filter_map(|t| Some((far(t.x, t.y), match t.kind { ThingKind::Barrel => "barrel", ThingKind::Crate => "crate", ThingKind::Pillar => "pillar", ThingKind::Brazier => "brazier", ThingKind::Chest => "chest", ThingKind::Stairs => "stair", _ => return None })));
    let doors = w.floor.doors.iter().filter_map(|d| { let c = d.center(); Some((far(c.0, c.1), match d.kind { DoorKind::Door | DoorKind::Vault => "door", DoorKind::Arch => "arch", DoorKind::Crack => return None })) });
    things.chain(doors).filter(|t| t.0 < BY).min_by(|a, b| a.0.total_cmp(&b.0)).map(|t| t.1)
}

impl Ears {
    /// `run` counts the runs of this player, and `said` is what they have heard in the earlier ones.
    pub fn new(seed: u32, run: u32, said: Said) -> Ears {
        Ears { talk: Talk::new(seed, run, said), floor: (0, u32::MAX, 0), was: [Was::new(); 2], walk: Field::default(), deaf: vec![], steps: 0, hears: false, chat: 0., chats: 0, later: vec![], smelt: vec![], voice: vec![], given: -1. }
    }
    /// Whose line it is, and where they are, if somebody is speaking.
    pub fn now(&self, w: &World) -> Option<(&Line, (f32, f32))> {
        let l = self.talk.now.as_ref().filter(|l| (w.time as f64) < l.end + 0.9)?;
        let m = w.mobs.iter().find(|m| Some(m.id) == w.pair.map(|p| p[PAIR.iter().position(|q| *q == l.who).unwrap_or(0)]))?;
        Some((l, (m.x, m.y)))
    }

    /// After each step of the world, before its events are taken away.
    pub fn step(&mut self, w: &World) {
        self.voice.clear();
        self.listens(w);
        let t = w.time as f64;
        if let Some((l, (x, y))) = self.now(w) {
            let new: Vec<Syllable> = murmur::beats(l).into_iter().filter(|b| b.at <= t && b.at > self.given).filter_map(|b| { let (piece, _) = l.piece_at(b.at)?; Some(Syllable { note: b.note, x, y, reading: l.reading, who: l.who, piece: gem_core::rng::hash(piece) }) }).collect();
            self.voice = new;
        }
        self.given = t;
    }
    fn listens(&mut self, w: &World) {
        let t = w.time as f64;
        let key = (w.seed, w.depth, w.cycle);
        if key != self.floor {
            self.talk.stop(t);
            (self.floor, self.was, self.later, self.chats, self.hears, self.steps, self.smelt) = (key, [Was::new(); 2], vec![], 0, false, 0, vec![]);
            self.talk.folk = PAIR.map(Speaker::new).into();
            self.walk = Field::new(&w.floor);
        }
        let Some(ids) = w.pair.filter(|_| w.phase == Phase::Play) else { return };
        let who: [Option<&Mob>; 2] = ids.map(|id| w.mobs.iter().find(|m| m.id == id && !m.gone && m.mode != Mode::Dead));
        self.steps += 1;
        // Come back to a floor where one of them had fallen already: that is no news.
        if self.steps == 1 { for k in 0..2 { if who[k].is_none() { self.was[k].dead = true; self.talk.folk[1 - k].learns(Fact::MeAlone, Val::Yes, t, Sense::Sight); } } }
        let (px, py) = (w.player.x, w.player.y);
        if self.steps % 20 == 1 {
            let had = self.hears;
            self.deaf.clear();
            // A shut door keeps nobody from hearing them: they are at it before one comes in.
            self.deaf.extend(w.floor.flags.iter().zip(&w.floor.door_at).map(|(g, d)| g & OPAQUE != 0 && *d < 0));
            self.walk.flood(px, py, &self.deaf, EARSHOT);
            let mut any = false;
            for (k, m) in who.iter().enumerate() {
                // Without a jaw there is nothing to say it with, and what is out of earshot is not said for anybody.
                let can = m.is_some_and(|m| m.can(Can::Talk) > 0.3 && self.walk.at(m.x, m.y) != FAR);
                any |= can;
                self.talk.folk[k].learns(Fact::MeDown, (!can).into(), t, Sense::Touch);
            }
            self.hears = any;
            if any && !had { self.chat = self.chat.max(t + 1.); }
            if had && !any { self.talk.stop(t); }
            self.surroundings(w, who, t);
        }
        self.talk.upto(t);
        let mut cues: Vec<&'static str> = vec![];
        for k in 0..2 { if let Some(m) = who[k] { self.body(w, m, k, who[1 - k], t, &mut cues); } }
        for k in 0..2 { if who[k].is_none() && !self.was[k].dead { self.falls(w, k, ids[k], who[1 - k], t, &mut cues); } }
        for k in 0..2 { if let Some(m) = who[k] { self.senses(w, m, k, who[1 - k], t, &mut cues); } }
        self.sounds(w, who, t, &mut cues);
        let up = who.iter().flatten().any(|m| fights(m));
        for i in (0..self.later.len()).rev() {
            let (at, until, on) = self.later[i];
            if t < at { continue; }
            if !up { cues.push(on); }
            if !up || t > until { self.later.remove(i); }
        }
        if !self.hears { return; }
        for on in cues { self.talk.cue(t, on); }
        self.chats(who, t);
    }

    /// Small talk, when neither of them has anything better to do.
    fn chats(&mut self, who: [Option<&Mob>; 2], t: f64) {
        let [Some(a), Some(b)] = who else { return };
        let idle = |m: &Mob| matches!(m.mode, Mode::Idle | Mode::Wander);
        if t < self.chat || self.chats >= CHATS || !self.talk.quiet(t) || !idle(a) || !idle(b) || (a.x - b.x).hypot(a.y - b.y) > TOGETHER || self.was.iter().any(|w| w.sees) { return; }
        self.talk.cue(t, "quiet");
        self.chats += 1;
        self.chat = t + Rng::named(self.floor.0 ^ self.floor.1, &format!("chat{}", self.chats)).between(APART.0, APART.1) as f64;
    }

    /// What is about them, and what of the Warden they hear.
    fn surroundings(&mut self, w: &World, who: [Option<&Mob>; 2], t: f64) {
        let warden = w.mobs.iter().find(|m| m.kind == MobKind::Warden && !m.gone && m.mode != Mode::Dead);
        let (px, py) = (w.player.x, w.player.y);
        self.talk.small = !warden.is_some_and(|m| (m.x - px).hypot(m.y - py) < WARDEN_NEAR && !clear(&w.floor, px, py, m.x, m.y, false));
        // What Nine stands in: he leads, and Four looks at him.
        let floor = who[0].and_then(|m| w.pools.at(m.x, m.y)).and_then(|p| stuff(p.0));
        let missed = w.mobs.iter().filter(|m| m.kind == MobKind::Bonehand && m.mode == Mode::Dead && w.pair.is_some_and(|p| !p.contains(&m.id))).count();
        for (k, m) in who.iter().enumerate() {
            let Some(m) = m else { continue };
            let s = &mut self.talk.folk[k];
            let mut set = |f: Fact, v: Option<Val>, by: Sense| match v { None => s.forgets(f), v if v != s.val(f) => s.learns(f, v.unwrap(), t, by), _ => {} };
            set(Fact::WardenNear, Some(warden.is_some_and(|d| (d.x - m.x).hypot(d.y - m.y) < WARDEN_NEAR).into()), Sense::Ear);
            set(Fact::HereWall, Some(Val::W(if w.floor.built_at(w.floor.idx(m.x, m.y)) == gem_core::map::Biome::Timber { "wood" } else { "stone" })), Sense::Sight);
            set(Fact::HereFloor, floor.map(Val::W), Sense::Sight);
            set(Fact::MeWet, (w.tread.wet(m.id) > 0.).then_some(Val::W("water")), Sense::Touch);
            set(Fact::FriendGone, missed.checked_sub(1).map(|i| Val::W(OTHERS[i % OTHERS.len()])), Sense::Sight);
            let pool = w.pools.cells.iter().filter(|c| c.deep > 0.1 && matches!(c.stuff, Stuff::Water)).any(|c| { let p = w.pools.spot(c.at); (p.0 - m.x).hypot(p.1 - m.y) < 5. && clear(&w.floor, m.x, m.y, p.0, p.1, false) });
            set(Fact::HereWater, Some(pool.into()), Sense::Sight);
        }
        // Something new to smell, once for each thing.
        if let Some(m) = who[0] && let Some((s, n)) = w.pools.cells.iter().filter(|c| c.deep > 0.05 && matches!(c.stuff, Stuff::Blood | Stuff::Oil)).filter(|c| { let p = w.pools.spot(c.at); (p.0 - m.x).hypot(p.1 - m.y) < 6. }).find_map(|c| Some((c.stuff, stuff(c.stuff)?))) && !self.smelt.contains(&s) {
            self.smelt.push(s);
            for f in &mut self.talk.folk { f.learns(Fact::HereSmells, Val::W(n), t, Sense::Nose); }
            self.later.push((t + 2., t + 20., "smelt"));
        }
    }

    /// What somebody feels of their own body, and the other one sees of it.
    fn body(&mut self, w: &World, m: &Mob, k: usize, friend: Option<&Mob>, t: f64, cues: &mut Vec<&'static str>) {
        let half = |z| (m.body.share(z) > 0.5) as i32;
        let (arms, legs, burns) = (half(Zone::ArmL) + half(Zone::ArmR), half(Zone::LegL) + half(Zone::LegR), m.burning());
        let was = self.was[k];
        let seen = friend.is_some_and(|f| !f.blind() && clear(&w.floor, f.x, f.y, m.x, m.y, false));
        let first = was.mark == 0. && self.talk.folk[k].val(Fact::MeArms).is_none();
        if first || arms != was.arms || legs != was.legs {
            self.talk.folk[k].learns(Fact::MeArms, Val::N(arms), t, Sense::Touch);
            self.talk.folk[k].learns(Fact::MeLegs, Val::N(legs), t, Sense::Touch);
            if seen || first { self.talk.folk[1 - k].learns(Fact::FriendArms, Val::N(arms), t, Sense::Sight); }
            if !first && (arms < was.arms || legs < was.legs) { cues.push("hurt"); }
        }
        let bare = m.disarmed();
        if seen && self.talk.folk[1 - k].val(Fact::FriendUnarmed) != Some(bare.into()) { self.talk.folk[1 - k].learns(Fact::FriendUnarmed, bare.into(), t, Sense::Sight); }
        if burns != was.burns {
            self.talk.folk[k].learns(Fact::MeBurning, burns.into(), t, Sense::Touch);
            if seen { self.talk.folk[1 - k].learns(Fact::FriendBurning, burns.into(), t, Sense::Sight); }
            cues.push(if burns { "hurt" } else { "eased" });
            // Whoever sees it may see water as well, a moment later.
            if burns && seen { self.later.push((t + 3., t + 5., "help")); }
        }
        // A blow stops the voice where it is.
        if m.hurt_until > was.hurt { self.talk.struck(t, PAIR[k]); }
        let q = &mut self.was[k];
        (q.arms, q.legs, q.burns, q.hurt) = (arms, legs, burns, m.hurt_until);
    }

    /// One of them is no more.
    fn falls(&mut self, w: &World, k: usize, id: u32, friend: Option<&Mob>, t: f64, cues: &mut Vec<&'static str>) {
        self.was[k].dead = true;
        self.talk.struck(t, PAIR[k]);
        self.talk.folk[k].learns(Fact::MeDown, Val::Yes, t, Sense::Touch);
        let (Some(f), Some(m)) = (friend, w.mobs.iter().find(|m| m.id == id)) else { return };
        if !clear(&w.floor, f.x, f.y, m.x, m.y, false) { return; }
        let s = &mut self.talk.folk[1 - k];
        s.learns(Fact::FriendFell, Val::W(PAIR[k].name()), t, Sense::Sight);
        s.learns(Fact::FriendBurning, Val::No, t, Sense::Sight);
        s.learns(Fact::MeAlone, Val::Yes, t, Sense::Sight);
        cues.push("fell");
        self.later.push((t + 3., t + 45., "after_fell"));
        self.later.push((t + 9., t + 60., "alone"));
    }

    /// What somebody has noticed of the player, by their own mark.
    fn senses(&mut self, w: &World, m: &Mob, k: usize, friend: Option<&Mob>, t: f64, cues: &mut Vec<&'static str>) {
        let (was, p) = (self.was[k], &w.player);
        let mark = mark(w, m, was.mode);
        let sees = fights(m) && mark.is_some_and(|q| q.of == Of::You && q.by == Sense::Sight && w.time - q.at < 0.2);
        let s = &mut self.talk.folk[k];
        if sees && !was.sees && t - was.saw > 6. {
            let q = mark.unwrap();
            let back = friend.filter(|f| { let a = (p.y - f.y).atan2(p.x - f.x) - f.face; (p.x - f.x).hypot(p.y - f.y) < 3. && a.cos() < -0.2 && !fights(f) });
            match if back.is_some() { Some("you") } else { by(w, q.x, q.y) } { Some(n) => s.learns(Fact::YouAt, Val::W(n), t, q.by), None => s.forgets(Fact::YouAt) }
            s.learns(Fact::YouSeen, Val::Yes, t, q.by);
            s.learns(Fact::YouLamp, p.lamp_up.into(), t, q.by);
            s.learns(Fact::YouHearts, Val::N(p.lives), t, q.by);
            s.learns(Fact::YouFire, (p.blade_lit_until > w.time).into(), t, q.by);
            if p.weapon == Weapon::Axe { s.learns(Fact::YouWeapon, Val::W("axe"), t, q.by); } else { s.forgets(Fact::YouWeapon); }
            cues.push("saw");
        } else if !sees && t - was.saw < 4. && s.holds(Fact::YouLamp) && !p.lamp_up {
            s.learns(Fact::YouLamp, Val::No, t, Sense::Sight);
            if !fights(m) || mark.is_none_or(|q| q.by != Sense::Sight) { cues.push("dark"); }
        }
        if let Some(q) = mark && q.at > was.mark && matches!(q.by, Sense::Ear | Sense::Foot) && !sees && t - was.heard > 8. && t - was.saw > 6. {
            // What it sounded like says what was trodden in.
            let trod = Some(()).filter(|_| p.moving && (q.x - p.x).hypot(q.y - p.y) < 2.).and_then(|_| w.pools.at(p.x, p.y)).and_then(|p| stuff(p.0));
            s.learns(Fact::YouNoise, Val::Yes, t, q.by);
            match trod { Some(n) => s.learns(Fact::YouStep, Val::W(n), t, q.by), None => s.forgets(Fact::YouStep) }
            cues.push("heard");
            self.was[k].heard = t;
        }
        // It has been where that was, and found nobody.
        if matches!(was.mode, Mode::Seek | Mode::Chase) && matches!(m.mode, Mode::Wander | Mode::Idle) { cues.push("looked"); }
        let last = was.saw.max(self.was[k].heard);
        let s = &mut self.talk.folk[k];
        if !fights(m) && m.mode != Mode::Seek && t - last > CALM { for f in [Fact::YouAt, Fact::YouStep, Fact::YouNoise, Fact::YouSeen, Fact::YouLamp, Fact::YouFire, Fact::YouEmpty] { s.forgets(f); } }
        let q = &mut self.was[k];
        (q.mode, q.sees) = (m.mode, sees);
        if sees { q.saw = t; }
        if let Some(k) = mark { q.mark = k.at; }
    }

    /// What is to be heard by everybody.
    fn sounds(&mut self, w: &World, who: [Option<&Mob>; 2], t: f64, cues: &mut Vec<&'static str>) {
        for e in &w.events {
            let near = |far: f32| who.map(|m| m.is_some_and(|m| (m.x - e.x).hypot(m.y - e.y) < far));
            match e.kind {
                Ev::DryFire => { let near = near(8.); for k in 0..2 { if near[k] { self.talk.folk[k].learns(Fact::YouEmpty, Val::Yes, t, Sense::Ear); } } if near.contains(&true) { cues.push("heard"); } }
                Ev::Shoot | Ev::Charges => for s in &mut self.talk.folk { s.forgets(Fact::YouEmpty); },
                // The whole count, and it goes through the whole floor.
                Ev::Knock if e.n as u64 == e.cells => {
                    for s in &mut self.talk.folk { for f in [Fact::WardenKnocks, Fact::YouGems] { if e.cells <= 9 { s.learns(f, Val::N(e.cells as i32), t, Sense::Ear); } else { s.forgets(f); } } }
                    self.chat = self.chat.min(t + 1.2);
                }
                Ev::Answers => { cues.push("answered"); self.chat = self.chat.min(t + 1.2); }
                Ev::Groan if near(8.) != [false; 2] => if let Some(n) = by(w, e.x, e.y).filter(|n| matches!(*n, "pillar" | "arch")) { for s in &mut self.talk.folk { s.learns(Fact::HereGroans, Val::W(n), t, Sense::Ear); } },
                _ => {}
            }
        }
    }
}
