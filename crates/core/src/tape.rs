//! A run as what was done to it: how it began, and then everything from outside that writes a `World`, in order and at its
//! step. The rules are the same every time, so doing it all again is the same run: to film it, or to see where another build
//! parts from it. Nothing here reads a file or a clock.
//!
//! And the same on every machine: no rule asks for the machine's own `sin` or `atan2`, but for those of `gem_matter::same`. So a
//! tape made in the browser plays on a desk, and one from Windows on Linux: see `tests/same.rs`.

use gem_matter::same::Same;
use crate::craft::Work;
use crate::data::*;
use crate::ether::{Body, Grain};
use crate::home::Home;
use crate::house::Shown;
use crate::map::ThingKind;
use crate::state::*;
use crate::tuning::DT;
use crate::wounds::Bites;
use gem_matter::{Stuff, bank::Pairs};
use std::fmt::{Debug, Write};

pub mod party;
/// Steps between two marks: how finely a tape can say where it parts.
pub const EVERY: u32 = 60;
/// Goes up when `sums` counts anything otherwise: marks made by another count say nothing about this one's.
const COUNT: u32 = 5;

/// How a run began. These are not the same thing: a floor that is come back to is not quite one that was walked down to.
#[derive(Clone, PartialEq, Debug)]
pub enum Start { New { seed: u32, delver: Delver }, /// In the yard, with these ways out of it open: `Ways::open`.
    Above { seed: u32, delver: Delver, open: u8 }, /// By somebody who has found odd places before; in the yard if there is an `open`.
    Knowing { seed: u32, delver: Delver, open: Option<u8>, known: crate::odd::Known }, /// The text of `World::checkpoint`.
    From(String) }
impl Start {
    pub fn world(&self) -> Option<World> { self.world_as(Home::default(), Shown::default()) }
    /// The same, in a place above that has seen something already.
    pub fn world_as(&self, home: Home, shown: Shown) -> Option<World> { match self {
        Start::New { seed, delver } => Some(World::new(*seed, *delver)),
        Start::Above { seed, delver, open } => Some(World::above_as(*seed, *delver, *open, home, shown)),
        Start::From(text) => World::resume_as(text, home, shown),
        Start::Knowing { seed, delver, open: Some(open), known } => Some(World::raised(*seed, *delver, *open, Some(known.clone()), home, shown)),
        Start::Knowing { seed, delver, open: None, known } => Some(World::knowing(*seed, *delver, Some(known.clone()))),
    } }
}

/// What a menu does to the world, between two steps.
#[derive(Clone, PartialEq, Debug)]
pub enum Between { UseItem(usize), Swap(usize, usize), Equip(Weapon), EquipIn(crate::wield::Hand, Weapon), Guess(Vec<(Item, Item)>), FaceCrown, ClimbOut, ContinueCycle, /// How much of a wound the player is to feel.
    Wounds(Bites), /// What is done at a forge, an anvil or lit coals: `craft::Work`.
    Mend, Bind(Stuff), Glow, Snuff, Mould(Stuff), Heat, /// Places stay as they are left in this run: said once, before its first step.
    Stays, /// Another run at once, when this one is over, for all who are here.
    Anew(u32), /// Floors break open in this run onto what lies under them, and so places stay as well: said once, before its first step.
    Breaks, /// The run becomes the lab's two rooms, one under the other: only a tape for proving begins so.
    Two,
    Pack(usize, usize, usize, Item), ChooseFind(Weapon, u32), Share(crate::share::Share), Locker(crate::locker::Locker), ToLocker, Strap(Weapon), ReadySupport(crate::wield::Hand, crate::wield::Support), LayArm(Weapon), StowArm(Weapon), ThrowArm, Unarmed,
    SheathLoadout, AssignLoadout(crate::wield::Hand, Weapon), AssignBack(Weapon) }
impl Between {
    pub fn on(&self, w: &mut World) {
        match self {
            Between::UseItem(i) => { w.use_item(*i); }
            Between::Swap(a, b) => w.swap(*a, *b),
            Between::Pack(i, a, b, held) => { w.move_in_pack(*i, *a, *b, *held); }
            Between::Equip(k) => { w.equip(*k); }
            Between::ChooseFind(who, mark) => { w.player.loot.choose(*who, *mark); }
            Between::Share(s) => { w.share(*s); }
            Between::Locker(a) => { w.use_locker(*a); }
            Between::ToLocker => w.return_to_locker(),
            Between::Strap(who) => { w.player.strap(*who); }
            Between::ThrowArm => { w.throw_held_arm(); }
            Between::Unarmed => { w.go_unarmed(); }
            Between::SheathLoadout => { let said = w.sheath_loadout(); w.loadout_notice(said); }
            Between::AssignLoadout(hand, weapon) => { let said = w.assign_loadout(*hand, *weapon); w.loadout_notice(said); }
            Between::AssignBack(weapon) => { let said = w.assign_back(*weapon); w.loadout_notice(said); }
            Between::StowArm(who) => { w.stow_arm(*who); }
            Between::LayArm(who) => { w.lay_arm(*who); }
            Between::EquipIn(hand, k) => { w.equip_in(*hand, *k); }
            Between::ReadySupport(hand, of) => { w.ready_support(*hand, *of); }
            Between::Guess(n) => { w.guess(n); }
            Between::FaceCrown => w.face_crown(),
            Between::ClimbOut => w.climb_out(),
            Between::ContinueCycle => w.continue_cycle(),
            Between::Wounds(b) => w.set_bites(*b),
            Between::Mend => { let mend = w.bench().and_then(|b| b.jobs.into_iter().map(|j| j.work).find(|k| matches!(k, Work::Mend { .. }))); if let Some(k) = mend { let _ = w.work_bench(k); } }
            Between::Bind(s) => { let _ = w.work_bench(Work::Bind(*s)); }
            Between::Glow => { let _ = w.work_bench(Work::Glow); }
            Between::Snuff => { let _ = w.work_bench(Work::Snuff); }
            Between::Mould(s) => { let _ = w.work_bench(Work::Mould(*s)); }
            Between::Heat => { let _ = w.work_bench(Work::Heat); }
            Between::Stays => w.set_stays(true),
            Between::Anew(seed) => w.party_anew(*seed),
            Between::Breaks => w.set_breaks(true),
            Between::Two => *w = World::lab_two(w.seed),
        }
    }
    fn write(&self, o: &mut String) {
        let _ = match self {
            Between::UseItem(i) => write!(o, "do use {i}"),
            Between::Pack(i, a, b, held) => write!(o, "do pack {i} {a} {b} {}", *held as usize),
            Between::Swap(a, b) => write!(o, "do swap {a} {b}"),
            Between::Locker(a) => write!(o, "do locker {}", a.text()),
            Between::ToLocker => write!(o, "do courtyard"),
            Between::Strap(w) => write!(o, "do strap {}", *w as usize),
            Between::ThrowArm => write!(o, "do throw-arm"),
            Between::Unarmed => write!(o, "do unarmed"),
            Between::SheathLoadout => write!(o, "do sheath"),
            Between::AssignLoadout(hand, w) => write!(o, "do assign {} {}", *hand as u8, *w as usize),
            Between::AssignBack(w) => write!(o, "do shoulder {}", *w as usize),
            Between::StowArm(w) => write!(o, "do stow {}", *w as usize),
            Between::LayArm(w) => write!(o, "do lay {}", *w as usize),
            Between::Share(s) => match s {
                crate::share::Share::Offer(to, slot, item) => write!(o, "do offer {to} {slot} {}", *item as usize),
                crate::share::Share::Request(bag, place, item) => write!(o, "do ask {bag} {place} {}", *item as usize),
                crate::share::Share::Answer(id, yes) => write!(o, "do answer {id} {}", *yes as u8),
                crate::share::Share::Barter(a) => write!(o, "do barter {}", a.text()),
            },
            Between::ChooseFind(w, mark) => write!(o, "do find {} {mark}", *w as usize),
            Between::Equip(k) => write!(o, "do equip {}", *k as usize),
            Between::EquipIn(hand, k) => write!(o, "do grip {} {}", (*hand == crate::wield::Hand::Left) as u8, *k as usize),
            Between::ReadySupport(hand, of) => write!(o, "do hold {} {of:?}", *hand as u8),
            Between::Guess(n) => write!(o, "do guess {}", n.iter().map(|(a, b)| format!("{}:{}", *a as usize, *b as usize)).collect::<Vec<_>>().join(",")),
            Between::FaceCrown => write!(o, "do crown"),
            Between::ClimbOut => write!(o, "do climb"),
            Between::ContinueCycle => write!(o, "do again"),
            Between::Wounds(b) => write!(o, "do wounds {}", *b as usize),
            Between::Mend => write!(o, "do mend"),
            Between::Bind(s) => write!(o, "do bind {s:?}"),
            Between::Glow => write!(o, "do glow"),
            Between::Snuff => write!(o, "do snuff"),
            Between::Mould(s) => write!(o, "do mould {s:?}"),
            Between::Heat => write!(o, "do heat"),
            Between::Stays => write!(o, "do stays"),
            Between::Anew(seed) => write!(o, "do anew {seed}"),
            Between::Breaks => write!(o, "do breaks"),
            Between::Two => write!(o, "do two"),
        };
    }
    fn read(s: &str) -> Option<Between> {
        let (what, of) = s.split_once(' ').unwrap_or((s, ""));
        let item = |n: &str| Item::from_index(n.parse().ok()?);
        Some(match what {
            "use" => Between::UseItem(of.parse().ok()?),
            "pack" => {
                let mut fields = of.split(' ');
                Between::Pack(fields.next()?.parse().ok()?, fields.next()?.parse().ok()?, fields.next()?.parse().ok()?, item(fields.next()?)?)
            }
            "swap" => { let (a, b) = of.split_once(' ')?; Between::Swap(a.parse().ok()?, b.parse().ok()?) }
            "locker" => Between::Locker(crate::locker::Locker::read(of)?),
            "courtyard" => Between::ToLocker,
            "strap" => Between::Strap(Weapon::from_index(of.parse().ok()?)?),
            "throw-arm" if of.is_empty() => Between::ThrowArm,
            "unarmed" if of.is_empty() => Between::Unarmed,
            "sheath" if of.is_empty() => Between::SheathLoadout,
            "shoulder" => Between::AssignBack(Weapon::from_index(of.parse().ok()?)?),
            "stow" => Between::StowArm(Weapon::from_index(of.parse().ok()?)?),
            "lay" => Between::LayArm(Weapon::from_index(of.parse().ok()?)?),
            "offer" | "ask" => {
                let mut fields = of.split(' ');
                let (to, place, item) = (fields.next()?.parse().ok()?, fields.next()?.parse().ok()?, item(fields.next()?)?);
                Between::Share(if what == "offer" { crate::share::Share::Offer(to, place, item) } else { crate::share::Share::Request(to, place, item) })
            }
            "answer" => { let (id, yes) = of.split_once(' ')?; Between::Share(crate::share::Share::Answer(id.parse().ok()?, yes == "1")) }
            "barter" => Between::Share(crate::share::Share::Barter(crate::barter::Barter::read(of)?)),
            "find" => { let (w, mark) = of.split_once(' ')?; Between::ChooseFind(Weapon::from_index(w.parse().ok()?)?, mark.parse().ok()?) }
            "equip" => Between::Equip(Weapon::from_index(of.parse().ok()?)?),
            "grip" | "assign" => {
                let (hand, k) = of.split_once(' ')?;
                let hand = match hand { "0" => crate::wield::Hand::Right, "1" => crate::wield::Hand::Left, _ => return None };
                let weapon = Weapon::from_index(k.parse().ok()?)?;
                if what == "grip" { Between::EquipIn(hand, weapon) } else { Between::AssignLoadout(hand, weapon) }
            }
            "hold" => {
                use crate::wield::{Hand, Support};
                let (h, of) = of.split_once(' ')?;
                let h = match h { "0" => Hand::Right, "1" => Hand::Left, _ => return None };
                let of = match of { "Shield" => Support::Shield, "Torch" => Support::Torch, "Lantern" => Support::Lantern, "Weapon" => Support::Weapon, _ => return None };
                Between::ReadySupport(h, of)
            }
            "guess" => Between::Guess(of.split(',').filter(|p| !p.is_empty()).map(|p| { let (a, b) = p.split_once(':')?; Some((item(a)?, item(b)?)) }).collect::<Option<_>>()?),
            "crown" => Between::FaceCrown,
            "climb" => Between::ClimbOut,
            "again" => Between::ContinueCycle,
            "wounds" => Between::Wounds(*Bites::ALL.get(of.parse::<usize>().ok()?)?),
            "mend" => Between::Mend,
            "bind" => Between::Bind(crate::craft::named(of)?),
            "glow" => Between::Glow,
            "snuff" => Between::Snuff,
            "mould" => Between::Mould(crate::craft::named(of)?),
            "heat" => Between::Heat,
            "stays" => Between::Stays,
            "anew" => Between::Anew(of.parse().ok()?),
            "breaks" => Between::Breaks,
            "two" => Between::Two,
            _ => return None,
        })
    }
    /// The words of it on a tape after `do `, for whoever sends it to somebody; and back, from anybody.
    pub fn text(&self) -> String { let mut o = String::new(); self.write(&mut o); o.split_off(3) }
    pub fn from_text(s: &str) -> Option<Between> { Between::read(s).filter(|b| b.text() == s) }
}

/// An `Input` to the bit, so that two can be told apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Given { mx: u32, my: u32, pitch: u32, aim: Option<u32>, /// The buttons, one bit each, and the belt slot above them.
    down: u64 }
impl From<&Input> for Given {
    fn from(i: &Input) -> Given {
        // Every field by name: a new one that is not on the tape would be a run that does not play back.
        let Input { mx, my, pitch, aim, sprint, attack, kick, use_, lamp, bar, mark, drop_key, next, prev, slot, toss, toss_force, bag, power, heavy, offhand, bench, combat, jump, low, offhand_draw, throw_arm, use_held, loadout } = *i;
        let loadout = if loadout <= 4 { loadout } else { 0 };
        let down = [sprint, attack, kick, use_, lamp, bar, mark, drop_key, next, prev, power, toss, bag, heavy, offhand, combat].iter().enumerate().fold(((slot & 63 | (toss_force & 3) << 6) as u64) << 16 | (bench as u64) << 24 | (jump as u64) << 32 | (low as u64) << 33 | (offhand_draw as u64) << 34 | (throw_arm as u64) << 35 | (use_held as u64) << 36 | (loadout as u64) << 37, |n, (k, on)| n | (*on as u64) << k);
        Given { mx: mx.to_bits(), my: my.to_bits(), pitch: pitch.to_bits(), aim: aim.map(f32::to_bits), down }
    }
}
impl Given {
    fn read_down(v: &str) -> Option<u64> { u64::from_str_radix(v, 16).ok().filter(|n| *n >> 37 <= 4) }
    pub fn input(&self) -> Input {
        let (f, d) = (f32::from_bits, |k: u32| self.down >> k & 1 == 1);
        Input { mx: f(self.mx), my: f(self.my), pitch: f(self.pitch), aim: self.aim.map(f), sprint: d(0), attack: d(1), kick: d(2), use_: d(3), lamp: d(4), bar: d(5), mark: d(6), drop_key: d(7), next: d(8), prev: d(9), power: d(10), toss: d(11), bag: d(12), heavy: d(13), offhand: d(14), combat: d(15), jump: d(32), low: d(33), offhand_draw: d(34), throw_arm: d(35), use_held: d(36), loadout: (self.down >> 37) as u8, bench: (self.down >> 24) as u8, slot: (self.down >> 16 & 63) as u8, toss_force: (self.down >> 22 & 3) as u8 }
    }
}

/// Where the eyes were after a step: mostly it follows from the rest, and then only how it does is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look { /// Where the step was aimed, or where they were when it was not.
    Aim, /// After the player's face, as `follow` turns.
    Face, /// Neither, so here it is: a thumb's blow was bent a little, say. Yaw and pitch, as bits.
    At(u32, u32) }
/// The bot snaps; a head does not. One step of turning after a face.
pub fn follow(v: View, face: f32) -> View {
    use std::f32::consts::{PI, TAU};
    let off = (face - v.yaw + 3. * PI).rem_euclid(TAU) - PI;
    View { yaw: (v.yaw + off * (1. - (-9. * DT).exponential())).rem_euclid(TAU), pitch: v.pitch * 0.95 }
}
/// The view as it goes along, and the floor it is on: a new one starts looking where its first room opens.
#[derive(Clone, Copy)]
struct Eyes { view: View, floor: (u32, u32) }
impl Eyes {
    fn of(w: &World) -> Eyes { Eyes { view: View { yaw: w.player.face, pitch: 0. }, floor: (w.depth, w.cycle) } }
    fn between(self, w: &World) -> Eyes { if self.floor == (w.depth, w.cycle) { self } else { Eyes::of(w) } }
    fn step(self, w: &World, g: &Given, look: Look) -> Eyes {
        let mut e = self.between(w);
        match (look, g.aim) {
            (Look::Aim, Some(a)) if e.floor == self.floor => e.view = View { yaw: f32::from_bits(a), pitch: f32::from_bits(g.pitch) },
            (Look::Aim, _) => {}
            (Look::Face, _) => e.view = follow(e.view, w.player.face),
            (Look::At(yaw, pitch), _) => e.view = View { yaw: f32::from_bits(yaw), pitch: f32::from_bits(pitch) },
        }
        e
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Entry { /// So many steps alike.
    Steps { n: u32, given: Given, look: Look }, Between(Between), /// What `sums` came to here, one for each of `Tape::parts`.
    Mark(Vec<u32>) }

/// How a run began and all that was done to it since.
#[derive(Clone, PartialEq, Debug)]
pub struct Tape { pub start: Start, /// What the place above had seen by then. Nothing is said of it where there was nothing.
    pub home: Home, pub shown: Shown, /// Which count its marks were made by, and the names of the parts.
    count: u32, pub parts: Vec<String>, pub entries: Vec<Entry> }

/// Two runs were still alike after step `from`, and not after step `to`. A tape parted at step 0 was never the same world:
/// another floor is drawn from the seed, or other things are put on it.
#[derive(Clone, PartialEq, Debug)]
pub struct Parted { pub from: u32, pub to: u32, /// What was not the same any more, by the names `sums` has for it.
    pub parts: Vec<String> }

/// Where two tapes are not the same.
#[derive(Clone, PartialEq, Debug)]
pub struct Differs { pub start: bool, /// The first step that was given something else, or was led up to otherwise; counted from 1. The view does not count.
    pub input: Option<u32>, pub parted: Option<Parted>, /// Their marks were made by the same count. Without that `parted` knows nothing.
    pub told: bool }

const HEAD: &str = "tape1";

impl Tape {
    pub fn steps(&self) -> u32 { self.entries.iter().map(|e| if let Entry::Steps { n, .. } = e { *n } else { 0 }).fold(0, u32::saturating_add) }
    /// One thing to a line. A step says only what is not as in the one before it, floats as their bits, and the last line is how
    /// many steps there are and a sum over all the text before it.
    pub fn to_text(&self) -> String {
        let mut o = format!("{HEAD}\n");
        let _ = match &self.start { Start::New { seed, delver } => writeln!(o, "new {seed} {}", *delver as usize), Start::Above { seed, delver, open } => writeln!(o, "above {seed} {} {open}", *delver as usize), Start::From(text) => writeln!(o, "from {text}"),
            Start::Knowing { seed, delver, open, known } => writeln!(o, "knowing {seed} {} {} {}", *delver as usize, open.map_or("-".into(), |n| n.to_string()), known.to_text()) };
        if (&self.home, &self.shown) != (&Home::default(), &Shown::default()) {
            let deeds: Vec<String> = self.shown.deeds.iter().map(|d| (*d as usize).to_string()).collect();
            let _ = writeln!(o, "above1 meetings={} deeds={} | {}", self.shown.meetings, deeds.join(","), self.home.to_text());
        }
        let _ = writeln!(o, "marks {} {}", self.count, self.parts.join("|"));
        let (mut was, mut saw) = (Given::default(), Look::Aim);
        for e in &self.entries {
            match e {
                Entry::Steps { n, given: g, look } => {
                    let _ = write!(o, "{n}");
                    for (k, now, old) in [('x', g.mx, was.mx), ('y', g.my, was.my), ('p', g.pitch, was.pitch)] { if now != old { let _ = write!(o, " {k}{now:x}"); } }
                    if g.down != was.down { let _ = write!(o, " d{:x}", g.down); }
                    if g.aim != was.aim { let _ = match g.aim { Some(a) => write!(o, " a{a:x}"), None => write!(o, " a-") }; }
                    if *look != saw { let _ = match look { Look::Aim => write!(o, " va"), Look::Face => write!(o, " vf"), Look::At(y, p) => write!(o, " v{y:x},{p:x}") }; }
                    (was, saw) = (*g, *look);
                }
                Entry::Between(b) => b.write(&mut o),
                Entry::Mark(m) => { o.push('='); for s in m { let _ = write!(o, " {s:x}"); } }
            }
            o.push('\n');
        }
        let sum = o.bytes().fold(Sum::new(), |mut h, b| { h.n(b as u64); h }).0;
        let _ = writeln!(o, "end {} {sum:016x}", self.steps());
        o
    }
    /// All of it or nothing: None when it is cut short, damaged or from another version.
    pub fn from_text(text: &str) -> Option<Tape> {
        let bits = |s: &str| u32::from_str_radix(s, 16).ok();
        let mut lines = text.lines();
        if lines.next()? != HEAD { return None; }
        let start = match lines.next()?.split_once(' ')? {
            ("new", s) => { let (seed, d) = s.split_once(' ')?; Start::New { seed: seed.parse().ok()?, delver: Delver::from_index(d.parse().ok()?)? } }
            ("above", s) => { let v: Vec<&str> = s.split(' ').collect(); let [seed, d, open] = v[..] else { return None }; Start::Above { seed: seed.parse().ok()?, delver: Delver::from_index(d.parse().ok()?)?, open: open.parse().ok()? } }
            ("knowing", s) => { let v: Vec<&str> = s.split(' ').collect(); let [seed, d, open, known] = v[..] else { return None }; Start::Knowing { seed: seed.parse().ok()?, delver: Delver::from_index(d.parse().ok()?)?, open: if open == "-" { None } else { Some(open.parse().ok()?) }, known: crate::odd::Known::from_text(known)? } }
            ("from", s) => Start::From(s.into()),
            _ => return None,
        };
        let mut line = lines.next()?;
        let (mut home, mut shown) = (Home::default(), Shown::default());
        if line.starts_with("above1 ") {
            let (s, h) = line.split_once(" | ")?;
            home = Home::from_text(h);
            for (k, v) in s.split(' ').filter_map(|w| w.split_once('=')) { match k {
                "meetings" => shown.meetings = v.parse().ok()?,
                "deeds" => shown.deeds = v.split(',').filter_map(|d| Deed::from_index(d.parse().ok()?)).collect(),
                _ => return None,
            } }
            line = lines.next()?;
        }
        let (count, parts) = line.strip_prefix("marks ")?.split_once(' ')?;
        let mut t = Tape { start, home, shown, count: count.parse().ok()?, parts: parts.split('|').map(String::from).collect(), entries: vec![] };
        let (mut g, mut look) = (Given::default(), Look::Aim);
        for l in lines {
            t.entries.push(if let Some(s) = l.strip_prefix("do ") { Entry::Between(Between::read(s)?) } else if let Some(s) = l.strip_prefix('=') {
                Entry::Mark(s.split_whitespace().map(bits).collect::<Option<Vec<_>>>().filter(|m| m.len() == t.parts.len())?)
            } else if l.starts_with("end ") { break } else {
                let mut words = l.split(' ');
                let n = words.next()?.parse().ok().filter(|n| *n > 0)?;
                for w in words {
                    let (k, v) = w.split_at_checked(1)?;
                    match (k, v) {
                        ("x", v) => g.mx = bits(v)?, ("y", v) => g.my = bits(v)?, ("p", v) => g.pitch = bits(v)?, ("d", v) => g.down = Given::read_down(v)?,
                        ("a", "-") => g.aim = None, ("a", v) => g.aim = Some(bits(v)?),
                        ("v", "a") => look = Look::Aim, ("v", "f") => look = Look::Face, ("v", v) => { let (y, p) = v.split_once(',')?; look = Look::At(bits(y)?, bits(p)?); }
                        _ => return None,
                    }
                }
                Entry::Steps { n, given: g, look }
            });
        }
        // Whatever is not exactly what this tape would be written as, its last line too, is not this tape.
        (t.to_text() == text).then_some(t)
    }
    /// All that was done, step by step, and how many steps had been taken by then.
    fn done(&self) -> impl Iterator<Item = (u32, Result<&Given, &Between>)> {
        let mut at = 0u32;
        self.entries.iter().flat_map(|e| { let (n, what) = match e { Entry::Steps { n, given, .. } => (*n, Some(Ok(given))), Entry::Between(b) => (1, Some(Err(b))), Entry::Mark(_) => (0, None) }; (0..n).filter_map(move |_| what) })
            .map(move |what| { let was = at; at += what.is_ok() as u32; (was, what) })
    }
    fn marks(&self) -> impl Iterator<Item = (u32, &[u32])> {
        let mut at = 0u32;
        self.entries.iter().filter_map(move |e| match e { Entry::Steps { n, .. } => { at = at.saturating_add(*n); None } Entry::Mark(m) => Some((at, &m[..])), _ => None })
    }
    /// Where two tapes first differ in what was done, and where in what came of it, without playing either.
    pub fn differs(&self, o: &Tape) -> Differs {
        let (mut a, mut b) = (self.done(), o.done());
        let input = loop { match (a.next(), b.next()) { (None, None) => break None, (x, y) if x == y => {} (x, y) => break x.into_iter().chain(y).map(|k| k.0 + 1).min() } };
        let told = (self.count, &self.parts) == (o.count, &o.parts);
        let (mut from, mut parted) = (0, None);
        if told { for ((at, a), (_, b)) in self.marks().zip(o.marks()).take_while(|(a, b)| a.0 == b.0) {
            if a != b { parted = Some(Parted { from, to: at, parts: unlike(&self.parts, a, b) }); break; }
            from = at;
        } }
        Differs { start: self.start != o.start, input, parted, told }
    }
}
fn unlike(names: &[String], a: &[u32], b: &[u32]) -> Vec<String> { names.iter().zip(a.iter().zip(b)).filter(|(_, (a, b))| a != b).map(|(n, _)| n.clone()).collect() }

/// What a tape means that says nothing of wounds: one from before there were any still plays.
const UNSAID: Bites = Bites::Off;

/// Writes a tape while a run is played. It reads the world and never touches it.
pub struct Recorder { tape: Tape, at: u32, eyes: Eyes, bites: Bites, stays: bool, breaks: bool }
impl Recorder {
    /// `w` is what `start` has just made, before its first step. None in the lab, which writes the world in too many ways.
    pub fn new(start: Start, w: &World) -> Option<Recorder> {
        if w.sim.lab { return None; }
        let mut r = Recorder { tape: Tape { start, home: w.home.clone(), shown: w.shown.clone(), count: COUNT, parts: sums(w).iter().map(|s| s.0.into()).collect(), entries: vec![] }, at: 0, eyes: Eyes::of(w), bites: UNSAID, stays: false, breaks: false };
        r.mark(w);
        Some(r)
    }
    fn mark(&mut self, w: &World) { self.tape.entries.push(Entry::Mark(marked(w))); }
    /// After every step: what it was given, and where the eyes were then. Without a view they follow the player's face.
    pub fn step(&mut self, input: &Input, view: Option<View>, w: &World) {
        // The shell says this before a step and no menu does, so here is where it is seen.
        let bites = w.player.wounds.bites;
        if bites != self.bites { self.bites = bites; self.tape.entries.push(Entry::Between(Between::Wounds(bites))); }
        if w.ways.stays && !std::mem::replace(&mut self.stays, true) { self.tape.entries.push(Entry::Between(Between::Stays)); }
        if w.breaks() && !std::mem::replace(&mut self.breaks, true) { self.tape.entries.push(Entry::Between(Between::Breaks)); }
        let given = Given::from(input);
        let bits = |v: View| (v.yaw.to_bits(), v.pitch.to_bits());
        let last = self.tape.entries.iter().rev().find_map(|e| if let Entry::Steps { look, .. } = e { Some(*look) } else { None }).unwrap_or(Look::Aim);
        let look = view.map_or(Look::Face, |v| [last, Look::Aim, Look::Face].into_iter().find(|l| bits(self.eyes.step(w, &given, *l).view) == bits(v)).unwrap_or(Look::At(bits(v).0, bits(v).1)));
        self.eyes = self.eyes.step(w, &given, look);
        match self.tape.entries.last_mut() { Some(Entry::Steps { n, given: g, look: l }) if (*g, *l) == (given, look) => *n += 1, _ => self.tape.entries.push(Entry::Steps { n: 1, given, look }) }
        self.at += 1;
        if self.at.is_multiple_of(EVERY) { self.mark(w); }
    }
    /// After something was done between two steps.
    pub fn between(&mut self, what: Between, w: &World) {
        self.tape.entries.push(Entry::Between(what));
        self.eyes = self.eyes.between(w);
    }
    /// Marks where the run stands now, so that its last steps are held to it too. It may go on after that.
    pub fn close(&mut self, w: &World) { if !matches!(self.tape.entries.last(), Some(Entry::Mark(_))) { self.mark(w); } }
    pub fn tape(&self) -> &Tape { &self.tape }
}

/// Does it all again, to a world that nobody else may touch meanwhile.
pub struct Player { tape: Tape, next: usize, /// Of the steps alike at `next`, how many are done.
    done: u32, at: u32, eyes: Eyes, from: u32, parted: Option<Parted> }
impl Player {
    /// None when it does not begin with anything this build can make a world of.
    pub fn new(tape: &Tape) -> Option<(World, Player)> {
        let mut w = tape.start.world_as(tape.home.clone(), tape.shown.clone())?;
        // Its floors are others from the start.
        if tape.entries.contains(&Entry::Between(Between::Breaks)) { w.set_breaks(true); }
        let mut p = Player { tape: tape.clone(), next: 0, done: 0, at: 0, eyes: Eyes::of(&w), from: 0, parted: None };
        p.check(&w);
        w.set_bites(tape.entries.iter().find_map(|e| if let Entry::Between(Between::Wounds(b)) = e { Some(*b) } else { None }).unwrap_or(UNSAID));
        if tape.entries.contains(&Entry::Between(Between::Stays)) { w.set_stays(true); }
        Some((w, p))
    }
    /// Whatever lay between, and then one step. False when there was no step left; what still lay there is done all the same.
    /// `World::events` is the caller's to drain.
    pub fn step(&mut self, w: &mut World) -> bool {
        self.check(w);
        while let Some(Entry::Between(b)) = self.tape.entries.get(self.next) {
            b.on(w);
            self.eyes = self.eyes.between(w);
            self.next += 1;
            self.check(w);
        }
        let Some(Entry::Steps { n, given, look }) = self.tape.entries.get(self.next) else { return false };
        w.step(&given.input());
        self.eyes = self.eyes.step(w, given, *look);
        self.at += 1;
        self.done += 1;
        if self.done >= *n { (self.done, self.next) = (0, self.next + 1); }
        self.check(w);
        true
    }
    /// Holds the world to the marks that lie here.
    fn check(&mut self, w: &World) {
        while let Some(Entry::Mark(m)) = self.tape.entries.get(self.next) {
            if self.parted.is_none() && self.tells() {
                let now = marked(w);
                if now == *m { self.from = self.at; } else { self.parted = Some(Parted { from: self.from, to: self.at, parts: unlike(&self.tape.parts, m, &now) }); }
            }
            self.next += 1;
        }
    }
    /// Where the player was looking after the last step.
    pub fn view(&self) -> View { self.eyes.view }
    /// How many steps have been taken.
    pub fn at(&self) -> u32 { self.at }
    /// The first stretch in which this world went another way than the one on the tape, as far as has been played.
    pub fn parted(&self) -> Option<&Parted> { self.parted.as_ref() }
    /// Whether the marks were made by the count this build makes. If not, `parted` never says anything.
    pub fn tells(&self) -> bool { self.tape.count == COUNT }
}

fn marked(w: &World) -> Vec<u32> { sums(w).iter().map(|s| (s.1 ^ s.1 >> 32) as u32).collect() }

struct Sum(u64);
impl Sum {
    fn new() -> Sum { Sum(0xcbf2_9ce4_8422_2325) }
    fn n(&mut self, v: u64) { self.0 = (self.0 ^ v).wrapping_mul(0x100_0000_01b3).rotate_left(23); }
    /// A set of meetings. Those that a tape from before knew by their places in the table are a bit each, as they were there, so that it
    /// still holds; any other is its number.
    fn set(&mut self, v: &Pairs) {
        const { assert!(gem_matter::bank::PLACED <= 64) };
        self.n(v.list().iter().filter_map(|p| p.place()).fold(0u64, |bits, n| bits | 1 << n));
        for p in v.list().iter().filter(|p| p.place().is_none()) { self.n(p.number() as u64); }
    }
    fn i(&mut self, v: &[i32]) { for v in v { self.n(*v as u32 as u64); } }
    /// A place in a list. `usize::MAX` stands for none, and that is a smaller number in a browser.
    fn at(&mut self, v: usize) { self.n(v as u32 as u64); }
    fn u(&mut self, v: &[usize]) { self.n(v.len() as u64); for v in v { self.at(*v); } }
    fn b(&mut self, v: &[bool]) { for v in v { self.n(*v as u64); } }
    /// What is no number is one thing, whatever its bits: they are up to the processor.
    fn f(&mut self, v: &[f32]) { for v in v { self.n(if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() } as u64); } }
    /// Names and small things only: it is slow, and whatever has fields changes its text when it gets another.
    fn t(&mut self, v: &dyn Debug) { let _ = write!(self, "{v:?};"); }
    fn body(&mut self, b: &Body) {
        self.n(b.skin.len() as u64);
        for s in &b.skin { self.n(s.stuff as u64 | (s.held as u64) << 8 | (s.heat as u64) << 16 | (s.frail as u64) << 24 | (s.worth.to_bits() as u64) << 32); }
        self.f(&[b.leak, b.spent, b.roast]);
        self.i(&[b.left as i32, b.worn as i32, b.hot as i32, b.warm as i32]);
        for d in b.damps() { self.f(&[d.wet, d.cold, d.share]); self.n(d.of as u64 | (d.with as u64) << 8); }
        // Only what there is of it, as below.
        if b.ill > 0. || b.sick != 0. || b.drawn { self.f(&[b.ill, b.sick]); self.b(&[b.drawn]); }
    }
    fn grain(&mut self, g: &Grain) { self.f(&[g.x, g.y, g.h, g.vx, g.vy, g.vh, g.heat, g.t, g.worth]); self.n(g.stuff as u64 | (g.mind as u64) << 8 | (g.pinned as u64) << 16 | (g.iron as u64) << 17 | (g.claimed() as u64) << 18); }
}
impl Write for Sum { fn write_str(&mut self, s: &str) -> std::fmt::Result { for b in s.bytes() { self.n(b as u64); } Ok(()) } }

/// A number for every part of the world that decides how it goes on, by name. Field by field, so that a build in which
/// something has got a new field can still be held to a tape from before it.
///
/// Not in it, because nothing follows from them: words (`notice`, `prompt`, `lore.unknown`), `events` and what `rung` with them, `lights` and `tread`, what was seen to happen (`codex`), colours, `rev`s,
/// the places that sleep, for all of them was counted while somebody was there, and `Ways::stays`, which the tape itself says,
/// what is worked out afresh from the rest (the fields that lead somewhere, `Below`) and room to work in. Not in it, because
/// they are private to their modules: which body a grain is climbing onto, how pieces and lost weapons tumble (a piece is only counted), how
/// fast furniture sinks, which way round a creature circles, oil about to drip, what the player let loose a moment ago (`fate`), whether a door's leaf is lit, and the place at
/// which pools, growth and marks go on. Those show in what is here as soon as they do anything, so at worst a parting is named a mark late.
/// What stands in the world, as numbers. Of a party, of everybody in it: see `party::sums`.
pub fn sums(w: &World) -> Vec<(&'static str, u64)> { crate::party::sums(w, sums_one) }
fn sums_one(w: &World) -> Vec<(&'static str, u64)> {
    let part = |name: &'static str, go: &dyn Fn(&mut Sum)| { let mut h = Sum::new(); go(&mut h); (name, h.0) };
    // Every field by name, so that a new one has to be thought of here. Those with an underscore are left out for the reasons above.
    let World { party: _, seed: _, cycle: _, delver: _, floor: f, depth: _, phase: _, phase_t: _, time: _, dwell: _, grains: _, fires: _, building: _, pair, pools: _, caldera, icehouse, flesh, drift, props: _, lost: _, lying: _, bowled, stores, met: _, fallen, growth: _, roots, life, sky, stars, gathered: _, snow: _, lake: _, leaves: _, litter: _, green, haven, landing, home, shown: _, player: p, mobs: _,
        clouds,
        hems,
        streams,
        jobs,
        lights: _, alarm: _, heat: _, warden_says: _, toll: _, prompt: _, secrets, hoard, wonder, odds, notice: _, notice_at: _, mapped: _, lore: _, arena: _, boss: _, memory: _, stats: _, ended_by: _, fate, deeds: _, events: _, rung: _, tread: _, traces, mire: _, smoke, codex: _, ways, flies, sim: s, slab, asleep: _ } = w;
    vec![
        part("run", &|h| {
            h.i(&[w.seed as i32, w.cycle as i32, w.depth as i32, w.delver as i32, w.phase as i32, w.toll, w.stats.taken, w.stats.spent, w.stats.lives_lost, w.stats.kills, w.stats.rooms]);
            h.f(&[w.phase_t, w.time, w.dwell, w.alarm, w.heat, w.stats.seconds]);
            h.b(&[w.mapped, w.stats.floor_lamp, ways.above]);
            h.i(&[ways.by as i32, ways.dives as i32, ways.open as i32]);
            h.set(&w.met);
            for a in &streams.adrift { h.i(&[a.stuff as i32, a.on as i32, a.lit as i32]); h.f(&[a.much, a.along]); }
            for id in pair.iter().flatten() { h.n(*id as u64); }
            // Only when there is something, so that a tape from before anybody lived above still holds.
            if *home != Home::default() { h.t(home); }
            for c in w.lore.written_charge() { h.n(*c as u64); }
            for d in &w.deeds { h.n(*d as u64); }
            // What has been tried is not paid for again. How lives went is only told.
            if !fate.tried.is_empty() { h.set(&fate.tried); }
        }),
        part("flies", &|h| for s in &flies.swarms { h.f(&[s.x, s.y, s.r, s.high, s.out, s.shy]); h.n(s.many as u64); }),
        // The next two throws of a copy stand for the dice.
        part("dice", &|h| if let Some(mut r) = s.rng.clone() { h.i(&[r.next() as i32, r.next() as i32]); }),
        part("player", &|h| {
            h.f(&[p.x, p.y, p.vx, p.vy, p.face, p.act_t, p.ready_at, p.kick_at, p.safe_until, p.ether, p.blade_lit_until, p.oil, p.raise, p.sees, p.swift_until, p.mire_until, p.gloom_until, p.exposure]);
            h.b(&[p.moving, p.sprinting, p.lamp_up, p.gear.cracked, p.sent_by_friend]); h.n(p.gear.fuel as u64); h.f(&p.gear.blaze.left); h.n(p.gear.blaze.lit as u64);
            h.i(&[p.act as i32, p.weapon as i32, p.lives, p.max_lives, p.gems, p.keys, p.kits, p.charges, p.slots as i32, p.room]);
            h.u(&p.weapons.iter().map(|k| *k as usize).collect::<Vec<_>>());
            for of in [&p.items, &p.known] { h.u(&of.iter().map(|k| *k as usize).collect::<Vec<_>>()); } h.n(p.gaps as u64);
            let mut motion = p.motion;
            if p.vz == 0. { motion.grace = 0.; }
            if motion != Default::default() { h.t(&motion); }
            if let Some(u) = p.using { h.i(&[u.item as i32, u.slot as i32, u.ticks as i32]); }
            h.u(&p.relics.iter().map(|k| *k as usize).collect::<Vec<_>>());
            h.f(&p.gear.dull[..Weapon::MADE.len()]);
            // Only of whoever has taken something up, so that a tape from before anybody could still holds.
            if let Some(k) = &p.gear.piece { h.n(k.figure as u64); h.f(&p.gear.dull[Weapon::MADE.len()..=Weapon::Found as usize]); h.body(&k.body); }
            let extra = Weapon::Found as usize + 1;
            for (i, f) in p.gear.fittings.iter().enumerate() { if *f != Default::default() { h.i(&[i as i32, *f as i32]); } }
            let slots = if p.gear.dull[Weapon::Crossbow as usize] == 0. { crate::arms_slots::LEGACY } else { Weapon::ALL.len() };
            let dull = &p.gear.dull[extra..slots];
            if dull.iter().any(|d| *d != 0.) { h.f(dull); }
            if p.wield != Default::default() {
                use crate::pack::Pack;
                let mut out = crate::pack::Out::default();
                p.wield.put(&mut out);
                for byte in out.0 { h.n(byte as u64); }
            }
            if p.loot != Default::default() {
                let mut out = crate::pack::Out::default();
                p.loot.put_for_tape(&mut out);
                for byte in out.0 { h.n(byte as u64); }
            }
            if p.arms.counts() || p.craft.working.active() || p.craft.spell != Default::default() {
                use crate::pack::Pack;
                let mut out = crate::pack::Out::default();
                p.arms.put_for_tape(&mut out); p.craft.spell.put(&mut out); p.craft.working.put(&mut out);
                // Only while there is something to gather for, so that a tape from before still holds.
                if !p.craft.working.gathers() { out.0.pop(); }
                for byte in out.0 { h.n(byte as u64); }
            }
            for (i, t) in p.gear.torches.iter().enumerate() { if let Some(t) = t { h.n(i as u64); h.f(&[t.left]); h.b(&[t.lit]); h.body(&t.piece.body); } }
            if let Some(b) = &p.gear.shield_right { h.body(b); h.f(&[p.gear.raise_right]); }
            if let Some((of, b)) = &p.gear.plates { h.n(*of as u64); h.body(b); }
            for (k, e) in p.gear.bound.edges.iter().enumerate() { if let Some(e) = e { h.i(&[k as i32, e.stuff as i32, e.left as i32]); } }
            for (k, c) in p.gear.bound.coats.iter().enumerate() { if let Some(c) = c { h.i(&[k as i32, c.stuff as i32, c.left as i32]); } }
            // Only once there is any, so that a tape from before there was still holds.
            let irons = &p.gear.irons;
            if *irons != crate::temper::Irons::default() {
                let at = Weapon::Crossbow as usize;
                let slots = if irons.heat[at] == 0. && irons.temper[at] == Default::default() { at } else { Weapon::ALL.len() };
                h.f(&irons.heat[..slots]);
                h.u(&irons.temper[..slots].iter().map(|t| t.word() as usize).collect::<Vec<_>>());
                h.b(&[irons.held.is_some()]);
            }
            for (of, n) in p.craft.store.all() { h.i(&[of as i32, n as i32]); }
            h.n(p.craft.power as u64); h.f(&[p.craft.held]); h.b(&[p.craft.turned]);
            // Only what there is of it, so that a tape from before there were debts still holds.
            if p.owed > 0 { h.i(&[p.owed]); }
            if p.swing != crate::contact::Swing::default() { h.f(&[p.swing.lean.0, p.swing.lean.1, p.swing.hold, p.swing.back, p.swing.met]); }
            if p.ill > 0. || p.mends > 0. { h.f(&[p.ill, p.mends]); }
            if p.starved > 0. { h.f(&[p.starved]); }
            if !p.wounds.whole() { h.f(&p.wounds.told_by()); }
            for (s, n) in slab.heaps.iter().flatten() { h.i(&[*s as i32, *n as i32]); }
            for (at, l) in p.limbs.all() { h.i(&[at as i32, l.stuff as i32, l.left as i32]); h.f(&[l.heat, l.frail]); }
        }),
        part("creatures", &|h| for m in &w.mobs {
            h.i(&[m.id as i32, m.kind as i32, m.mode as i32, m.hp, m.max_hp, m.room, m.wounds]);
            h.f(&[m.x, m.y, m.h, m.face, m.t, m.hurt_until, m.v, m.since, m.tx, m.ty, m.timer, m.fed]);
            h.b(&[m.moving, m.gone, m.clad, m.flag]);
            if m.drive != (0., 0.) { h.f(&[m.drive.0, m.drive.1]); }
            if let Some(to) = m.rejoin.to { h.f(&[to.0, to.1, m.rejoin.touched]); }
            if let Some(l) = m.limp.as_ref().filter(|l| l.round != 0.) { h.f(&[l.round]); }
            if let Some(c) = &m.clump { h.f(&[c.root.0, c.root.1]); for l in &c.lumps { h.f(&[l.at.0, l.at.1, l.v.0, l.v.1]); } }
            let k = &m.wits;
            h.t(&(k.by, k.want, k.sap));
            h.t(&(k.heard, k.wants));
            // Only of whoever goes by it, so that a tape from before they searched still holds.
            if m.blind() { h.t(&k.gropes); }
            h.b(&[k.landed, k.ran, k.icy, k.stiff, k.mixed]);
            h.f(&[k.wore, k.dares_at, k.still_until, k.chill, k.looks_at, k.hungry_at, k.bites_at, k.squeals_at, k.full_until]);
            h.body(&m.body);
            for g in &m.maw { h.grain(g); }
            // Only what there is of it, as everywhere here.
            if m.lungs.has() { m.lungs.decides(&mut |v| h.n(v)); }
        }),
        part("air", &|h| smoke.decides(|v| h.n(v))),
        part("floor", &|h| {
            h.i(&[f.seed as i32, f.w, f.h, f.toll, f.free_gems, f.exit_room as i32]);
            h.f(&[f.start.0, f.start.1, f.exit.0, f.exit.1]);
            for (t, g) in f.tiles.iter().zip(&f.flags) { h.n((*t as u64) << 8 | *g as u64); }
            h.u(&f.opened);
            // Only where there is one, so that a tape from before there were any still holds.
            if landing.on { h.t(landing); }
            for r in &f.rooms { h.i(&[r.kind as i32, r.x, r.y, r.w, r.h]); h.b(&[r.visited, r.charted, r.marked, r.felt]); }
        }),
        // Where the ground of one place comes up in another.
        part("hems", &|h| {
            for (i, of, n) in &hems.seeps { h.i(&[*i as i32, *of as i32]); h.f(&[*n]); }
            for (x, y) in &hems.steams { h.f(&[*x, *y]); }
        }),
        part("doors", &|h| {
            for d in &f.doors { h.i(&[d.kind as i32, d.x, d.y, d.hits]); h.f(&[d.open, d.grate_until]); h.b(&[d.locked, d.barred, d.jammed, d.seen, d.broken]); }
            for l in &w.building.leaves { h.n(l.door as u64); h.body(&l.body); }
            h.f(&s.door_shut_at);
            for (i, until) in &s.iced { h.n(*i as u64); h.f(&[*until]); }
        }),
        part("things", &|h| {
            for t in &f.things { h.i(&[t.kind as i32, t.room as i32, crate::scrawl::told(t) as i32, t.n]); h.f(&[t.x, t.y, t.t, t.face]); h.b(&[t.solid, t.on, t.gone]); h.t(&t.goods); h.n(t.puzzle as u64); }
            for k in fallen { h.t(k); }
            for t in f.things.iter().filter(|t| t.kind == ThingKind::Satchel && t.v != 0) { h.u(&[t.id, t.v as usize]); }
        }),
        part("walls", &|h| {
            for m in &w.building.marked { h.i(&[m.x, m.y]); for c in &m.chips { h.n(c.side as u64); h.f(&[c.along, c.h, c.r]); } }
            for k in w.building.weak.iter().chain(&s.gaps) { h.i(&[k.x, k.y, k.room as i32]); h.f(&[k.ground, k.left]); }
            for k in &w.building.falls { h.at(k.thing); h.f(&[k.x, k.y, k.at]); }
            for i in &w.building.held { h.n(*i as u64); }
            h.n(w.building.rests.len() as u64);
            for k in &f.walls.of { h.i(&[k.x, k.y]); k.told(|n| h.n(n)); }
            for g in f.walls.removed_grains() { h.i(g); }
            for (tile, roof, columns) in f.paving_cuts() { h.at(tile); h.b(&[roof]); for g in columns { h.i(g); } }
            for (tile, columns) in f.roof_top_cuts() { h.at(tile); h.t(&"roof top"); for g in columns { h.i(g); } }
            for (tile, grains) in f.roof_grain_cuts() { h.at(tile); h.t(&"roof grains"); for g in grains { h.i(g); } }
            for (tile, columns) in f.support_cuts() { h.at(tile); h.t(&"detached support"); for g in columns { h.i(g); } }
            h.f(&[s.fell_on]);
            for (who, gone, t) in &s.used { h.n(*who as u64); h.f(&[*gone, *t]); }
        }),
        part("stores", &|h| for k in stores { h.u(&[k.gate, k.stuff as usize]); h.f(&[k.left, k.from.unwrap_or(-1.)]); }),
        part("secrets", &|h| {
            for k in &secrets.hollows { h.b(&[k.open]); }
            for k in &secrets.stowed { h.u(&[k.thing]); }
            for k in &secrets.seams { h.u(&[k.thing]); h.f(&[k.left]); }
            for k in &secrets.frozen { h.f(&[k.at.0, k.at.1]); }
            if let Some(m) = &secrets.mouth { h.i(&[m.seam.0, m.seam.1]); h.u(&[m.likes as usize, m.had as usize]); h.f(&[m.purse]); }
        }),
        part("hoard", &|h| {
            for c in hoard { h.u(&[c.thing, c.whose as usize]); h.t(&c.holds); h.b(&[c.known]); }
            if let Some(m) = wonder { h.u(&[m.what as usize, m.room]); h.f(&[m.at.0, m.at.1, m.since, m.dark, m.hums]); h.i(&[m.rung as i32]); h.b(&[m.seen, m.read]); }
            if odds.draw.what.is_some() || odds.known.is_some() || odds.gift != Default::default() { h.t(odds); }
        }),
        part("furniture", &|h| for k in &w.props { h.at(k.thing); h.n(k.holds.map_or(0, |s| s as u64 + 1)); h.f(&[k.left, k.hole.0, k.hole.1, k.sunk]); h.body(&k.body); }),
        part("lost", &|h| { for l in &w.lost { h.i(&[l.id as i32, l.owner as i32, l.figure as i32]); h.b(&[l.rests, l.suit.is_some()]); h.f(&[l.at.0, l.at.1, l.at.2, l.v.0, l.v.1, l.v.2, l.spin.0, l.spin.1, l.spin.2, l.t, l.suit.unwrap_or(0.)]); for q in &l.parts { h.f(&[q.at.0, q.at.1, q.at.2]); } if let Some(k) = &l.shard { h.f(&[k.mass]); h.b(&[k.rooted]); h.n(k.of as u64); h.n(k.goods.map_or(0, |i| i as u64 + 1)); } if let Some(k) = &l.wear { h.t(k); } h.body(&l.body); } for b in bowled { h.i(&[b.thing as i32, b.id as i32]); h.f(&[b.left]); } }),
        part("lying", &|h| for l in &w.lying { h.at(l.thing); h.f(&[l.h, l.turn.0.0, l.turn.0.1, l.turn.0.2, l.turn.1.0, l.turn.1.1, l.turn.1.2]); h.b(&[l.perched]); }),
        part("grains", &|h| { for g in &w.grains { h.grain(g); } h.n(s.pieces.len() as u64); for (i, k) in s.heaps.iter().enumerate().filter(|k| *k.1 > 0) { h.n((i as u64) << 16 | *k as u64); } }),
        part("fires", &|h| { for k in &w.fires { h.i(&[k.x, k.y]); h.f(&[k.heat, k.fuel]); } for (at, by) in &s.sparks { h.i(&[at.0, at.1, *by as i32]); } for at in &s.doused { h.i(&[at.0, at.1]); } }),
        part("pools", &|h| {
            for c in &w.pools.cells { h.n((c.at as u64) << 8 | c.stuff as u64); h.f(&[c.deep, c.warm]); }
            h.f(&icehouse.told());
            h.f(&flesh.told());
            h.f(&drift.told());
            if caldera.room.is_some() { h.f(&caldera.told()); }
        }),
        part("growth", &|h| {
            for c in &w.growth.cells { h.n((c.at as u64) << 8 | c.stuff as u64); h.f(&[c.deep, c.warm]); }
            h.u(&s.caps);
            for (at, of) in &s.rot { h.n((*at as u64) << 8 | *of as u64); }
            for g in &s.glows { h.f(&[g.0, g.1, g.2]); }
            for (who, way, _) in &s.bitten { h.n(*who as u64); h.f(&[*way]); }
            h.b(&[s.wild]);
        }),
        part("life", &|h| {
            h.t(&life.climes);
            for m in &w.mobs { h.n(m.id as u64); h.t(&m.soul); }
        }),
        part("weather", &|h| if sky.on { h.n(sky.seed as u64); h.n(sky.clock.to_bits()); h.n(sky.ahead.to_bits()); h.n(sky.out.to_bits()); h.f(&[sky.soaked, sky.lying]); { let k = &sky.heavens; for q in k.high.iter().chain(&k.hem) { h.n(*q as u64); } for l in &k.laden { h.n(l.0 as u64); h.f(&[l.1]); } for g in &k.gone { h.n(*g as u64); } } h.t(&sky.fixed); for s in &w.lake.sheets { h.f(&[s.thick, s.cracked]); } if stars.had > 0 { h.n(stars.had as u64); } if let Some(s) = w.star_at() { h.f(&[s.0, s.1, s.2]); } }),
        part("snow", &|h| if sky.on { h.n(w.snow.all); h.f(&[w.snow.peak]); for r in &w.snow.roofs.all { h.n(r.tile as u64); for f in r.on { h.n(crate::snow::shown(f) as u64); } } for l in &w.snow.loads { h.n(l.id as u64); h.n(crate::snow::shown(l.on) as u64); } for c in &w.snow.caps { h.n(c.thing as u64); h.n(crate::snow::shown(c.on) as u64); } }),
        part("litter", &|h| if sky.on { h.n(w.litter.all); }),
        part("clouds", &|h| { for g in &clouds.grains { h.n(*g as u64); } for l in &clouds.load { h.n(*l as u64); } for c in clouds.charge.iter().chain(&clouds.warm) { h.n(*c as u64); } h.n(clouds.air as u64); h.f(&[clouds.waits()]); h.f(&[clouds.drift.0, clouds.drift.1]); }),
        part("green", &|h| { for t in &green.tufts { h.n(t.sort as u64); h.f(&[t.high, t.full, t.worn, t.burnt]); } for t in &green.touched { h.n(t.tile as u64); h.n(t.cut); h.n(t.flat); h.n(t.gone); h.n(t.black); } }),
        part("roots", &|h| for r in &roots.runs {
            h.i(&[r.f as i32, r.room as i32, r.grips as i32]); h.b(&[r.gone]);
            for b in &r.way { h.f(&[b.at.0, b.at.1, b.at.2, b.thick]); }
            h.f(&r.sap); h.f(&r.bad); h.f(&r.cold); h.f(&[r.sway.0, r.sway.1]); h.n(r.swollen() as u64);
            h.body(&r.body);
        }),
        // A wall is as damp as the floor before it, and what has frozen or burnt there gets at its joints.
        part("traces", &|h| traces.told(|n| h.n(n))),
        part("trials", &|h| {
            if let Some(a) = &w.arena { h.f(&[a.x, a.y, a.from, a.until, a.angle, a.inner, a.outer]); h.i(&[a.arms as i32, a.room]); }
            if let Some(m) = &w.memory { h.i(&[m.room, m.show, m.expect as i32]); h.i(&m.order); h.f(&[m.t]); h.b(&[m.playing]); }
            if let Some(b) = &w.boss { h.i(&[b.hp, b.max, b.beat]); h.f(&[b.x, b.y, b.progress, b.radius]); h.b(&[b.warning, b.outer]); let c = &b.crown; h.n(c.by as u64); h.f(&[c.to, c.fed]); h.u(&[c.runs, c.dam.map_or(0, |d| d + 1)]); }
        }),
        part("the haven", &|h| h.t(haven)),
        part("the Warden's mind", &|h| { let m = &s.warden; h.f(&[m.lured_until, m.scent_at, m.back_at, m.beat_at, m.search, m.braced_until, m.bit_until, s.stolen, s.pulled]); h.b(&[m.learned, m.kept_out]); h.i(&[m.wounds]); }),
        part("the rest", &|h| {
            if home.lockers.written() { let _ = h.write_str(&home.lockers.text()); }
            if *jobs != Default::default() { let _ = h.write_str(&jobs.words("jobs")); }
            if home.return_at.iter().any(Option::is_some) { h.t(&home.return_at); }
            for v in [&s.walk, &s.thru, &s.shun, &s.deaf] { h.b(v); }
            for n in &s.noises { h.f(&[n.x, n.y, n.r]); h.b(&[n.mine, n.alarm]); }
            for (room, until) in &s.wards { h.n(*room as u64); h.f(&[*until]); }
            h.f(&[s.stride, s.loud_at, s.still, s.lamp_for, s.draft_at, s.beat_t, s.pitch, s.swing_tilt, s.coming, s.hiss_at, s.frost_at]);
            h.b(&[s.dirty, s.struck, s.books_used, s.told_husk, s.told_dull]); h.b(&s.bought);
            h.i(&[s.heat_band as i32, s.next_id as i32, s.same_side as i32, s.lore_seed as i32, s.beat as i32, s.sink as i32]);
            h.t(&(s.plate_under, s.edge));
            for (of, n) in s.salvaging.all() { h.i(&[of as i32, n as i32]); }
            for d in &s.darts { h.f(&d.sums()); }
            for shaft in &s.flying_shafts { h.t(shaft); }
            for n in s.owing.iter() { h.n(*n as u64); }
            // What the shopkeeper is short of says what he pays for later.
            if let Some(c) = &s.commission { h.i(&[c.stuff as i32, c.grains as i32, c.gems]); h.b(&[c.paid]); }
            // And all there is of the other places that are awake, if there are any.
            s.links.told(|n| h.n(n));
        }),
    ]
}
