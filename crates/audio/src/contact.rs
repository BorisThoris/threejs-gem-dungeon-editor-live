//! Two bodies meet, and it is heard as short recordings of such meetings, put together anew each time. The world says who meets
//! what: what they are of, how heavy, how fast, how big the foot is and how it rolls, where on the piece the blow lands and what
//! lies on the floor. Recordings of the pair of stuffs that is nearest are the body of the sound, read slower for what is big and
//! brighter for what is hard and quick. Behind them, quietly, the piece answers at its own notes, set going by the same recording.
//!
//! What has no recording near enough is left to the recipes in `touch`.

use crate::clips::{Clip, Head, PLAY, Play};
use crate::dsp::{BLOCK, Buf, Dice, Pass, Svf, exp2};
use crate::patches::Kit;
use crate::touch::{State, Touch, as_is, runs};
use crate::voice::{Bus, HERE, Past, Place};
use gem_core::bulk::{Bulk, CUTS};
use gem_core::tread::Sole;
use gem_core::{Ev, Event, World};
use gem_matter::Stuff;
use gem_matter::ring::{Ring, Timbre};

/// How two bodies meet: a foot comes down, one strikes the other, one is drawn over the other, or one goes into what runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Step, Hit, Scuff, Wade }
impl Way { pub const ALL: [Way; 4] = [Way::Step, Way::Hit, Way::Scuff, Way::Wade]; }
/// What somebody with a microphone would call a stuff.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort { Stone, Wood, Iron, Glass, Bone, Flesh, Cloth, Earth, Leaf, Water }
impl Sort {
    pub const ALL: [Sort; 10] = [Sort::Stone, Sort::Wood, Sort::Iron, Sort::Glass, Sort::Bone, Sort::Flesh, Sort::Cloth, Sort::Earth, Sort::Leaf, Sort::Water];
    pub fn of(s: Stuff) -> Sort { if runs(s) { Sort::Water } else if gem_matter::bank::rests(s).is_some() { Sort::Earth } else { Sort::ringing(s.ring()) } }
    fn ringing(r: Ring) -> Sort {
        match r.timbre {
            Timbre::Bell | Timbre::Iron => Sort::Iron, Timbre::Crystal | Timbre::Glass => Sort::Glass, Timbre::Wood => Sort::Wood, Timbre::Bone => Sort::Bone,
            Timbre::Stone => if r.hard < 0.45 { Sort::Earth } else { Sort::Stone },
            Timbre::Skin => if r.grit > 0.65 { Sort::Leaf } else if r.grit > 0.25 { Sort::Cloth } else { Sort::Flesh },
        }
    }
    /// How hard it is, how much it rings, how loose it lies and how wet it is, 0 to 1 each.
    fn like(self) -> [f32; 4] {
        match self {
            Sort::Stone => [0.9, 0.3, 0.3, 0.], Sort::Wood => [0.55, 0.35, 0.1, 0.], Sort::Iron => [1., 0.95, 0., 0.], Sort::Glass => [0.95, 0.8, 0.35, 0.], Sort::Bone => [0.65, 0.3, 0.15, 0.],
            Sort::Flesh => [0.15, 0., 0., 0.25], Sort::Cloth => [0.05, 0., 0.3, 0.], Sort::Earth => [0.2, 0., 0.8, 0.05], Sort::Leaf => [0.05, 0., 0.9, 0.], Sort::Water => [0., 0., 0., 1.],
        }
    }
    /// How unlike two of them are: 0 is the same.
    fn unlike(self, o: Sort) -> f32 { self.like().iter().zip(o.like()).map(|(a, b)| (a - b) * (a - b)).sum() }
    /// The same of what strikes: how much that rings itself is another matter.
    fn strikes_unlike(self, o: Sort) -> f32 { self.unlike(o) - (self.like()[1] - o.like()[1]).powi(2) }
}

/// One recording of one meeting, as loud as any other: how hard it was is said beside it, 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Take { pub way: Way, pub on: Sort, pub by: Sort, pub force: f32, pub clip: Clip }

/// All that have been recorded, unpacked the first time anybody asks: that is before anything is played.
pub fn recorded() -> &'static [Take] {
    static ALL: std::sync::OnceLock<Vec<Take>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| unpack(BANK))
}
/// Cut out of what others have recorded and given away: `contacts/contacts.tsv` says which stretch is what, and `SOURCES.md` whose.
const BANK: &[u8] = include_bytes!("../contacts/contacts.bank");
/// Unpacks what `scripts/bake-contacts.py` has packed: nothing at all if it is anything else.
pub fn unpack(bytes: &[u8]) -> Vec<Take> {
    const ROW: usize = 16;
    let long = |at: usize| bytes.get(at..at + 4).and_then(|b| b.try_into().ok()).map_or(0, u32::from_le_bytes) as usize;
    if bytes.get(..4) != Some(b"CLIP") { return vec![]; }
    (0..long(4).min(bytes.len() / ROW)).filter_map(|i| {
        let row = 8 + i * ROW;
        let b = bytes.get(row..row + ROW)?;
        let (rate, from, n) = (long(row + 4) as f32, long(row + 8), long(row + 12));
        let of: Vec<i16> = bytes.get(from..from.checked_add(n)?)?.iter().map(|u| louder(*u)).collect();
        if of.is_empty() || !(4000. ..=192_000.).contains(&rate) { return None; }
        // They are kept for as long as the game runs.
        Some(Take { way: *Way::ALL.get(b[0] as usize)?, on: *Sort::ALL.get(b[1] as usize)?, by: *Sort::ALL.get(b[2] as usize)?, force: b[3] as f32 / 255., clip: Clip { of: Vec::leak(of), rate } })
    }).collect()
}
/// One byte of G.711 as a sample.
fn louder(u: u8) -> i16 { let u = !u; let t = (((u as i32 & 15) << 3) + 132) << (u >> 4 & 7); (if u & 128 != 0 { 132 - t } else { t - 132 }) as i16 }

/// So many notes a piece answers with.
const NOTES: usize = 6;
/// What a piece answers with: Hz, how loud against the loudest, and seconds to a thousandth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece { pub notes: [(f32, f32, f32); NOTES] }
/// Free at both ends: how often a bar swings along its length for each way it can bend, against the first; and a lump of something.
const BAR: [f32; NOTES] = [1., 2.757, 5.404, 8.933, 13.34, 18.64];
const LUMP: [f32; NOTES] = [1., 1.47, 2.09, 2.56, 3.2, 4.1];
/// What is lower no small speaker gives, and higher there is only hiss.
const HEARD: (f32, f32) = (60., 9000.);
/// Seconds a note lasts: what holds the piece takes from all of them alike, and its stuff more from the high ones.
fn lasts(own: f32, held: f32, f: f32) -> f32 {
    let bears = (0.15 + 0.75 * (own / 450.).min(1.).sqrt()) * (1. - 0.7 * held);
    1. / (1. / bears + f / (2.2 * own.max(0.5)))
}
impl Piece {
    /// Something of that stuff and size nobody has measured. `rim`: 0 it is met in its middle, 1 at its edge.
    pub fn plain(t: Touch, rim: f32) -> Piece {
        let r = as_is(t);
        let f = r.pitch * exp2(1.2 - 2.4 * t.size) * match t.state { State::Cracked => 0.94, State::Hollow => 0.72, _ => 1. };
        let own = r.own * if t.state == State::Cracked { 0.4 } else { 1. };
        let ways = if matches!(r.timbre, Timbre::Stone | Timbre::Skin) { LUMP } else { BAR };
        // Its middle stands still for every other one, and nothing does at its edge.
        let notes = std::array::from_fn(|i| { let f = f * ways[i]; (f, exp2(-0.6 * i as f32) * if i % 2 == 1 { rim } else { 0.75 + 0.25 * rim }, lasts(own, 0., f)) });
        Piece { notes }.within()
    }
    /// One whose grains have been counted. It bends like a bar as thick, as heavy and as stiff in every slice as it is there.
    pub fn measured(b: &Bulk) -> Piece {
        let [long, wide, thick] = b.size.map(|s| s.max(0.01));
        // An arm of any stuff, two grains thick, rings at the note the stuff has.
        const ARM: (f32, f32) = (0.9, 2. * gem_matter::GRAIN);
        const FIRST: f32 = 22.373;
        let arm = FIRST * ARM.1 / 12f32.sqrt() / (ARM.0 * ARM.0);
        let own = 1. / b.loses.max(1e-4);
        let far = (b.at * 2. - 1.).abs();
        let slope = |i: usize| (i as f32 + 1.5) * std::f32::consts::PI;
        // Its slices, each by how far it moves and how sharply it is bent there.
        let bends = |i: usize, edge: bool| {
            let (mut moved, mut stiff) = (0f32, 0f32);
            for (k, c) in b.cuts.iter().enumerate() {
                let x = (k as f32 + 0.5) / CUTS as f32 - 0.5;
                let bent = if i.is_multiple_of(2) { (slope(i) * x).cos() } else { (slope(i) * x).sin() };
                let ends = (4. * x * x).powi(3);
                moved += c.weighs * (bent * bent + ends);
                stiff += if edge { c.edge } else { c.flat } * bent * bent * (1. - ends);
            }
            gem_core::tuning::bulk::STONE * FIRST * BAR[i] * (stiff / moved.max(1e-9)).sqrt() / (long * long) / arm
        };
        let note = { let (mut sum, mut all) = (0., 0.); for (s, share) in b.of { let w = s.heft() * share; sum += w * s.ring().pitch * s.ring().pitch; all += w; } (sum / f32::max(all, 1e-6)).sqrt() };
        // What is short and thick does not bend, it shears.
        let shears = 0.55 * note * ARM.0 * ARM.0 / (1.028 * ARM.1) / (2. * long);
        let both = |f: f32, i: usize| { let s = shears * (i + 1) as f32; f * s / (f * f + s * s).sqrt().max(1e-9) };
        // How much each of them has to do with where it was met.
        let there = |i: usize| { let x = (b.at - 0.5) * slope(i); (if i.is_multiple_of(2) { x.cos() } else { x.sin() }).abs().max(far.powi(4)) };
        let mut notes = [(0., 0., 0.1); NOTES];
        for i in 0..3 { notes[i] = (both(bends(i, false), i), there(i) * 0.8f32.powi(i as i32), 0.); }
        notes[3] = (both(bends(0, true), 0), 0.5 * there(0), 0.);
        // Twisted, it stands still along its middle.
        notes[4] = (shears * (2. * thick / wide).min(0.92), 0.6 * (b.across * 2. - 1.).abs(), 0.);
        notes[5] = (shears * 2. * (long / wide).max(1.), 0.35, 0.);
        for n in &mut notes {
            // What is smaller than the wave it makes hardly moves the air.
            let k = n.0 * (long * wide).sqrt() * 3. / 343.;
            *n = (n.0, n.1 * (0.12 + 0.88 * k * k / (1. + k * k)), lasts(own, b.held, n.0));
        }
        Piece { notes }.within()
    }
    /// Nothing is left that cannot be heard, and the loudest of them is 1.
    fn within(mut self) -> Piece {
        for n in &mut self.notes { if !(HEARD.0..=HEARD.1).contains(&n.0) { *n = (HEARD.0, 0., 0.02); } }
        let top = self.notes.iter().fold(1e-6f32, |a, n| a.max(n.1));
        for n in &mut self.notes { n.1 /= top; }
        self
    }
}

/// A foot as it comes down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot { /// Tiles from heel to toe, how much of that stands on the ground, and how many points of it side by side.
    pub long: f32, pub covers: f32, pub points: u8, /// It runs, and it is the left one.
    pub run: bool, pub left: bool }
/// Two bodies that meet, and all that is known of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact { pub touch: Touch, pub foot: Option<Foot>, pub piece: Option<Piece>, /// How near the rim of what is struck: 0 its middle, 1 its edge.
    pub rim: f32, /// What else lies there, and how much of it, 0 to 1.
    pub over: Option<(Stuff, f32)> }
impl Contact {
    /// As much as a touch says by itself.
    pub fn of(touch: Touch) -> Contact { Contact { touch, foot: None, piece: None, rim: 0.5, over: None } }
    /// Somebody comes down on their sole.
    pub fn step(touch: Touch, s: Sole, run: bool, left: bool) -> Contact {
        let force = touch.force * (0.7 + 0.3 * weighty(s.weighs));
        Contact { foot: Some(Foot { long: s.long, covers: s.covers, points: s.points, run, left }), ..Contact::of(Touch { by: s.of, force, ..touch }) }
    }
    /// The same for those whose number says nothing of what met what: then the piece that rang does, if there is one.
    pub fn heard(w: &World, e: &Event, touch: Option<f32>) -> Option<Contact> {
        let of = |b: &Bulk| Touch { on: b.of[0].0, by: Stuff::Iron, size: crate::touch::size(b.size[0]), force: e.n.clamp(0., 1.), ..Touch::default() };
        let touch = match touch { _ if matches!(e.kind, Ev::Drip | Ev::Sings | Ev::Idle | Ev::Groan) => None, Some(n) => Some(Touch::of(n)), None if e.kind == Ev::Clang => w.rung.of(e).map(of), None => None };
        touch.map(|t| Contact::told(w, e, t))
    }
    /// What the world knows of what an event tells of.
    pub fn told(w: &World, e: &Event, touch: Touch) -> Contact {
        let steps = |s: Sole, run, left| Contact { over: lies(w, e.x, e.y), ..Contact::step(touch, s, run, left) };
        match e.kind {
            Ev::Step | Ev::Splash | Ev::Land | Ev::Jump => { let (s, left) = w.my_sole(); steps(s, e.kind != Ev::Jump && touch.force > 0.8, left) }
            Ev::Tread | Ev::WardenStep => w.mobs.iter().find(|m| m.id as u64 == e.cells).map_or(Contact::of(touch), |m| { let left = w.tread.left(m.id); steps(m.sole(left), touch.force > 0.55, left) }),
            _ => {
                let over = if e.kind == Ev::PieceDown { lies(w, e.x, e.y) } else { None };
                match w.rung.of(e) { Some(b) => Contact { piece: Some(Piece::measured(b)), rim: b.rim(), over, ..Contact::of(touch) }, None => Contact { over, ..Contact::of(touch) } }
            }
        }
    }
}
/// What the recipes ask first, before they make a sound of their own. Each says whether it has been heard.
impl Kit<'_> {
    /// What the world has said of what is played now.
    pub(crate) fn told(&self) -> Option<Touch> { self.hands.as_ref()?.told.map(|c| c.touch) }
    /// Of the same stuff it is the same piece, whatever else is asked of it.
    fn known(c: &Contacts, t: Touch) -> Contact { c.told.filter(|c| c.touch.on == t.on && (c.touch.size - t.size).abs() < 0.3).map_or(Contact::of(t), |c| Contact { touch: t, ..c }) }
    pub(crate) fn steps(&mut self, t: Touch) -> bool { let (late, at) = (self.late, self.at); self.hands.as_mut().is_some_and(|c| { let step = c.told.filter(|c| c.foot.is_some()).unwrap_or(Contact::of(t)); c.step(&step, 1., late, at) }) }
    pub(crate) fn strikes(&mut self, t: Touch, g: f32, wait: f32, falls: bool) -> bool { let (late, at) = (self.late + wait, self.at); self.hands.as_mut().is_some_and(|c| { let known = Self::known(c, t); c.strike(&known, g, late, at, falls) }) }
    pub(crate) fn drawn(&mut self, t: Touch, g: f32, secs: f32) -> bool { let (late, at) = (self.late, self.at); self.hands.as_mut().is_some_and(|c| c.scrape(&Contact::of(t), g, secs, late, at)) }
}
/// How heavy somebody of that weight is for the ear, in grains of stone: a rat next to nothing, the Warden all there is.
fn weighty(weighs: f32) -> f32 { ((weighs.max(1.) / 60.).log2() / 9.7).clamp(0., 1.) }
/// What lies loose on the floor there, and how much of the floor it covers.
fn lies(w: &World, x: f32, y: f32) -> Option<(Stuff, f32)> {
    let g = w.underfoot(x, y);
    if g.wet.is_some() { return Some((g.stuff, 0.35)); }
    let mut n = [0u16; Stuff::ALL.len()];
    for g in w.grains.iter().filter(|g| g.mind == gem_core::ether::Mind::Lie && (g.x - x).abs() < NEAR && (g.y - y).abs() < NEAR) { n[g.stuff as usize] = n[g.stuff as usize].saturating_add(1); }
    let most = Stuff::ALL.into_iter().max_by_key(|s| n[*s as usize]).filter(|s| n[*s as usize] > 0);
    let leaves = w.litter.at(x, y).deep;
    match most { Some(s) => Some((s, (n[s as usize] as f32 / FULL).min(1.))), None => (leaves > 0).then_some((Stuff::Leaf, (leaves as f32 / 64.).min(1.))) }
}
/// How far round a foot, in tiles, and how many grains there are all it can stand on.
const NEAR: f32 = 0.2;
const FULL: f32 = 40.;

/// Recordings that are read for one meeting at once at the most: heel, sole, toe, three claws and what lies there.
const HEADS: usize = 7;
/// So many meetings are heard at once.
const MEET: usize = 16;
/// How far from what is wanted a recording may be before it is of something else.
const TOO_FAR: f32 = 0.8;
/// Struck by something that is no further from it than this, a recording will do as well.
const NEARLY: f32 = 0.15;
/// The answer of the piece against the recording that sets it going.
const QUIET: f32 = 0.2;
/// Softer than this is nothing.
const FAINT: f32 = 1e-4;
/// How loud a recording is against the recipes beside it.
const LOUD: f32 = 1.1;

#[derive(Clone, Copy)]
struct Read { head: Head, dull: Svf, on: bool }
/// All notes of a piece side by side, so that a machine that can works them out at once.
#[derive(Clone, Copy)]
struct Notes { a: [f32; NOTES], b: [f32; NOTES], a1: [f32; NOTES], a2: [f32; NOTES], a3: [f32; NOTES], loud: [f32; NOTES] }
impl Notes {
    const STILL: Notes = Notes { a: [0.; NOTES], b: [0.; NOTES], a1: [0.; NOTES], a2: [0.; NOTES], a3: [0.; NOTES], loud: [0.; NOTES] };
    /// The same filter as `Svf`, its band at one in the middle.
    fn set(&mut self, i: usize, f: f32, q: f32, loud: f32, sr: f32) {
        let x = std::f32::consts::PI * (f / sr).clamp(0.0002, 0.4);
        let (g, k) = (x * (15. - x * x) / (15. - 6. * x * x), 1. / q);
        self.a1[i] = 1. / (1. + g * (g + k));
        self.a2[i] = g * self.a1[i];
        self.a3[i] = g * self.a2[i];
        self.loud[i] = loud * k;
    }
    /// What sets them going, and what they add to it.
    fn run(&mut self, x: &mut Buf) {
        for x in x {
            let mut sum = 0.;
            for i in 0..NOTES {
                let v3 = *x + 1e-18 - self.b[i];
                let v1 = self.a1[i] * self.a[i] + self.a2[i] * v3;
                let v2 = self.b[i] + self.a2[i] * self.a[i] + self.a3[i] * v3;
                self.a[i] = 2. * v1 - self.a[i];
                self.b[i] = 2. * v2 - self.b[i];
                sum += v1 * self.loud[i];
            }
            *x += sum;
        }
    }
}
struct Meeting { heads: [Read; HEADS], n: usize, notes: Notes, /// Seconds for which it still rings once nothing is read any more.
    rings: f32, place: Place, walls: Svf, past: Past, side: f32, loud: f32, line: u8, on: bool, /// What it stood at when it had to give way, so that it does not stop with a click.
    left: f32, last: f32 }
impl Meeting {
    fn new() -> Meeting { Meeting { heads: [Read { head: Head::IDLE, dull: Svf::default(), on: false }; HEADS], n: 0, notes: Notes::STILL, rings: 0., place: HERE, walls: Svf::default(), past: [0.; 128], side: 0., loud: 0., line: 0, on: false, left: 0., last: 0. } }
}
/// All recordings there are, and all meetings that are heard.
pub struct Contacts { all: Vec<Meeting>, takes: &'static [Take], /// The last few that were taken, for each way of meeting.
    lately: [[u16; 3]; Way::ALL.len()], dice: Dice, sr: f32, /// What the world has said of the next one.
    pub told: Option<Contact>, /// And which faces it is thrown back by: see `Bus::nook`.
    pub line: u8 }

/// What is asked of the recordings: which, how hard, and how it is to be read.
#[derive(Clone, Copy)]
struct Want { way: Way, on: Sort, by: Sort, force: f32, play: Play, /// How much brighter than it was recorded, in octaves.
    bright: f32 }

impl Contacts {
    pub fn new(sr: f32, seed: u32, takes: &'static [Take]) -> Contacts { Contacts { all: (0..MEET).map(|_| Meeting::new()).collect(), takes, lately: [[u16::MAX; 3]; Way::ALL.len()], dice: Dice::new(seed), sr, told: None, line: 0 } }
    pub fn sounding(&self) -> usize { self.all.iter().filter(|m| m.on).count() }
    /// The recording that is nearest to that. What the two are of comes first; how hard it was, and that it is not one of the last
    /// that were heard, only says which of those it is.
    fn nearest(&mut self, way: Way, on: Sort, by: Sort, force: f32) -> Option<usize> {
        let apart = |t: &Take| {
            // A foot is a blow if nobody has recorded feet, but nothing else stands for anything else.
            let other = if t.way == way { 0. } else if way == Way::Step && t.way == Way::Hit { 0.2 } else { return f32::MAX };
            // What is struck is more than how hard and how wet it is: wood is not bone.
            other + t.on.unlike(on) + 0.5 * t.by.strikes_unlike(by) + if t.on != on { 0.35 } else { 0. } + if t.by != by { 0.05 } else { 0. }
        };
        let first = self.takes.iter().min_by(|a, b| apart(a).total_cmp(&apart(b))).filter(|t| apart(t) <= TOO_FAR)?;
        let (stuff, within) = (first.on, apart(first) + NEARLY);
        let lately = self.lately[way as usize];
        let mut best = None;
        for (i, t) in self.takes.iter().enumerate().filter(|(_, t)| t.on == stuff) {
            let far = apart(t);
            if far > within { continue; }
            let again = lately.iter().position(|l| *l as usize == i).map_or(0., |k| 1. / (1 + k) as f32);
            let far = far + 0.6 * (t.force - force).abs() + again + 0.12 * self.dice.unit();
            if best.is_none_or(|(b, _)| far < b) { best = Some((far, i)); }
        }
        let (_, i) = best?;
        self.lately[way as usize] = [i as u16, lately[0], lately[1]];
        Some(i)
    }
    /// Adds a recording to a meeting. Whether there was one.
    fn read(&mut self, m: usize, w: Want) -> bool {
        if w.play.gain < 0.004 || self.all[m].n >= HEADS { return false; }
        let Some(t) = self.nearest(w.way, w.on, w.by, w.force).map(|i| self.takes[i]) else { return false };
        // The force that it was recorded with is in it already: what is louder now is brighter, too.
        let corner = 9000. * exp2((w.bright + 2.2 * (w.force - t.force)).clamp(-4., 1.));
        let (speed, gain) = (w.play.speed * self.dice.jit(0.045), w.play.gain * self.dice.jit(0.1));
        let mut dull = Svf::default();
        dull.set(corner.min(18000.), 0.6, self.sr);
        let m = &mut self.all[m];
        m.heads[m.n] = Read { head: Head::new(t.clip, Play { speed, gain, ..w.play }, self.sr), dull, on: true };
        m.n += 1;
        true
    }
    /// Room for one so loud: one that is over, or else the softest.
    fn room(&mut self, at: Place, loud: f32) -> Option<usize> {
        let i = self.all.iter().position(|m| !m.on).unwrap_or_else(|| (0..MEET).min_by(|a, b| self.all[*a].loud.total_cmp(&self.all[*b].loud)).unwrap_or(0));
        if self.all[i].on && self.all[i].loud > loud { return None; }
        let m = &mut self.all[i];
        m.line = self.line;
        if !m.on { (m.past, m.side, m.left) = ([0.; 128], 0., 0.); m.walls.clear(); } else { m.left = m.last * (m.place.gain / at.gain.max(1e-3)).min(4.); }
        (m.n, m.rings, m.place, m.loud, m.on) = (0, 0., at, loud, false);
        Some(i)
    }
    /// The piece answers, `loud` against the recording.
    fn answers(&mut self, m: usize, p: Piece, loud: f32) {
        let m = &mut self.all[m];
        (m.rings, m.notes) = (0., Notes::STILL);
        for (i, (f, much, lasts)) in p.notes.into_iter().enumerate() {
            // A narrow one takes long to be set going by anything short: that is given back.
            let q = (std::f32::consts::PI * f * lasts / 6.91).clamp(1., 200.);
            m.notes.set(i, f, q, much * loud * (q * 160. / f).clamp(1., 8.), self.sr);
            if much > 0. { m.rings = m.rings.max(lasts); }
        }
    }

    /// A foot comes down. Whether there is anything to hear it by.
    pub fn step(&mut self, c: &Contact, g: f32, late: f32, at: Place) -> bool {
        if self.takes.is_empty() { return false; }
        let t = c.touch;
        let (on, by) = (Sort::of(t.on), Sort::of(t.by));
        let f = c.foot.unwrap_or(Foot { long: 0.3 * exp2(1.1 * (t.size - 0.45)), covers: 0.8, points: if t.by.ring().hard > 0.4 { 2 } else { 1 }, run: t.force > 0.8, left: false });
        // Big and heavy is slow and low, and the two feet of anybody are not the same.
        let side = if f.left { 1.03 } else { 0.98 };
        let speed = speed(t, 0.45) * side;
        let bright = bright(t, 0.5) + 0.8 * (0.7 - f.covers);
        let g = g * LOUD * (0.25 + 0.75 * t.force) * (0.55 + 0.6 * t.size);
        let Some(m) = self.room(at, g * at.gain) else { return true };
        let want = Want { way: Way::Step, on, by, force: t.force, play: Play { speed, gain: g, wait: late, fall: 0.03, ..PLAY }, bright };
        if t.state == State::Dragged {
            let long = 0.3 + 0.25 * t.size;
            if !self.read(m, Want { way: Way::Scuff, play: Play { gain: g, rise: 0.05, fall: long * 0.6, lasts: long, ..want.play }, ..want }) { return false; }
        } else {
            // The heel, the sole over the ground, and the toe: the time from one to the other goes by how long the foot is.
            let roll = ((0.015 + 0.36 * f.long) * if f.run { 0.45 } else { 1. } * self.dice.jit(0.18) / side).clamp(0.006, 0.2);
            let (heel, toe) = if f.run { (0.55, 1.) } else { (1., 0.55) };
            let two = roll > 0.02;
            let first = Play { gain: g * if two { heel } else { 1. }, lasts: if two { roll + 0.03 } else { 60. }, ..want.play };
            let wet = on == Sort::Water;
            if !self.read(m, Want { way: if wet { Way::Wade } else { Way::Step }, play: if wet { Play { lasts: 60., ..first } } else { first }, ..want }) { return false; }
            if two && !wet {
                self.read(m, Want { way: Way::Scuff, play: Play { gain: g * 0.14 * (0.4 + t.on.ring().grit), wait: late + roll * 0.25, rise: roll * 0.4, fall: roll * 0.5, lasts: roll, ..want.play }, ..want });
                self.read(m, Want { play: Play { gain: g * toe, wait: late + roll, speed: speed * 1.07, ..want.play }, bright: bright + 0.3, ..want });
            }
            // Claws and bare bones come down one by one.
            let hard = t.by.ring().hard;
            if hard > 0.4 && !wet { for i in 1..f.points.min(3) { let wait = late + roll + i as f32 * (0.005 + 0.014 * self.dice.unit()); self.read(m, Want { way: Way::Hit, play: Play { gain: g * 0.32 * hard, wait, speed: (speed * 1.35).min(2.5), ..want.play }, bright: bright + 0.5, ..want }); } }
        }
        if let Some((s, much)) = c.over { let s = Sort::of(s); if s != on { self.read(m, Want { way: if s == Sort::Water { Way::Wade } else { Way::Step }, on: s, play: Play { gain: g * 0.7 * much, wait: late + 0.006, ..want.play }, ..want }); } }
        self.answers(m, c.piece.unwrap_or_else(|| Piece::plain(Touch { size: 0.62 - 0.25 * (1. - t.size), ..t }, c.rim)), QUIET * 0.6 * stills(t));
        self.all[m].on = true;
        true
    }
    /// One strikes the other, `g` loud. `falls`: it comes down with all its weight, and on one end before the other.
    pub fn strike(&mut self, c: &Contact, g: f32, late: f32, at: Place, falls: bool) -> bool {
        if self.takes.is_empty() { return false; }
        let t = c.touch;
        let r = as_is(t);
        let (on, by) = (if t.state == State::Frozen { Sort::ringing(r) } else { Sort::of(t.on) }, Sort::of(t.by));
        let g = g * LOUD;
        let Some(m) = self.room(at, g * at.gain) else { return true };
        let want = Want { way: Way::Hit, on, by, force: t.force, play: Play { speed: speed(t, 0.45), gain: g, wait: late, fall: 0.02, ..PLAY }, bright: bright(t, c.rim) };
        if !self.read(m, Want { way: if on == Sort::Water { Way::Wade } else { Way::Hit }, ..want }) { return false; }
        // Both of them sound, and the harder what strikes the more of it.
        let hard = t.by.ring().hard;
        if hard > 0.45 && by != on && by != Sort::Water { self.read(m, Want { on: by, by: on, play: Play { gain: g * 0.35 * hard, wait: late + 0.001, speed: want.play.speed.max(1.), ..want.play }, ..want }); }
        let more = |s: &mut Self, w: Want, gain: f32, wait: f32, up: f32| s.read(m, Want { play: Play { gain: g * gain, wait: late + wait, speed: w.play.speed * up, ..w.play }, ..w });
        match t.state {
            // The other half of it.
            State::Cracked => { more(self, want, 0.5, 0.005, 1.09); }
            State::Soaked => { more(self, Want { way: Way::Wade, on: Sort::Water, ..want }, 0.35, 0.002, 1.2); }
            _ => {}
        }
        if falls && t.size > 0.3 { let wait = (0.05 + 0.13 * t.size) * self.dice.jit(0.25); more(self, want, 0.55, wait, 1.12); }
        // The flat of something big claps on the floor, and that is as high as of anything small: a small speaker has only that of it.
        let flat = t.size * t.size;
        if falls && flat > 0.3 { let up = speed(Touch { size: 0.35, ..t }, 0.45) / want.play.speed; more(self, want, 1.5 * flat, 0.002, up); }
        // Crumbs, and all that came down with it.
        let crumbs = r.grit * t.force * if t.state == State::Cracked { 1.6 } else { 1. };
        if on == Sort::Stone && crumbs > 0.12 { let wait = 0.01 + 0.03 * self.dice.unit(); more(self, Want { way: Way::Step, on: Sort::Earth, ..want }, 0.3 * crumbs, wait, 1.1); }
        if falls && t.mail > 0.2 { let wait = 0.02 + 0.03 * self.dice.unit(); more(self, want, 0.4 * t.mail, wait, 1.3); }
        if let Some((s, much)) = c.over { let s = Sort::of(s); if s != on { more(self, Want { way: if s == Sort::Water { Way::Wade } else { Way::Step }, on: s, ..want }, 0.5 * much, 0.004, 1.); } }
        self.answers(m, c.piece.unwrap_or_else(|| Piece::plain(t, c.rim)), QUIET * stills(t));
        self.all[m].on = true;
        true
    }
    /// One is drawn over the other for so long.
    pub fn scrape(&mut self, c: &Contact, g: f32, secs: f32, late: f32, at: Place) -> bool {
        if self.takes.is_empty() { return false; }
        let t = c.touch;
        let Some(m) = self.room(at, g * at.gain) else { return true };
        let play = Play { speed: speed(t, 0.45), gain: g * LOUD, wait: late, rise: secs * 0.2, fall: secs * 0.6, lasts: secs * 1.2, ..PLAY };
        if !self.read(m, Want { way: Way::Scuff, on: Sort::of(t.on), by: Sort::of(t.by), force: t.force, play, bright: bright(t, 0.5) }) { return false; }
        self.answers(m, Piece::plain(t, 0.5), QUIET * 0.5);
        self.all[m].on = true;
        true
    }

    pub fn run(&mut self, bus: &mut Bus) {
        let dt = BLOCK as f32 / self.sr;
        for m in self.all.iter_mut().filter(|m| m.on) {
            let mut b: Buf = [0.; BLOCK];
            let mut reads = false;
            for r in m.heads[..m.n].iter_mut().filter(|r| r.on) {
                reads = true;
                if r.head.waits() { continue; }
                let mut one: Buf = [0.; BLOCK];
                r.head.run(&mut one);
                r.dull.run(Pass::Low, &mut one);
                for (x, y) in b.iter_mut().zip(one) { *x += y; }
                r.on = !r.head.done();
            }
            if !reads { m.rings -= dt; }
            m.notes.run(&mut b);
            // Once it has rung out, or nobody hears it any more, what is left goes out within the block.
            let over = !reads && (m.rings <= 0. || b.iter().all(|x| x.abs() < FAINT));
            if over { for (i, x) in b.iter_mut().enumerate() { *x *= 1. - (i + 1) as f32 / BLOCK as f32; } }
            // One that had to give way goes on from where it stood.
            if m.left != 0. { for x in &mut b { *x += m.left; m.left *= 0.9; } if m.left.abs() < 1e-5 { m.left = 0.; } }
            m.last = b[BLOCK - 1];
            m.walls.set(m.place.cut.min(HERE.cut), 0.7, self.sr);
            m.walls.run(Pass::Low, &mut b);
            let gain = m.place.gain.min(1.5);
            bus.add(&b, &mut m.past, &mut m.side, gain, m.place.pan, m.place.wet);
            bus.nook(m.line, &b, gain, gain * m.place.wet);
            if over { m.on = false; }
        }
    }
}
/// How loud a piece answers: more if it is of what rings, and less if what is soft lies against it and stills it.
fn stills(t: Touch) -> f32 { (0.3 + 0.7 * t.by.ring().hard) * (0.8 + as_is(t).decay.min(1.2)) }
/// How fast what is of that size is read, against one of the size that was recorded: big is low.
fn speed(t: Touch, recorded: f32) -> f32 {
    let worn = match t.state { State::Cracked => 0.94, State::Hollow | State::Soaked => 0.85, State::Parched => 1.08, _ => 1. };
    (exp2(1.2 * (recorded - t.size)) * worn).clamp(0.5, 2.)
}
/// How much brighter than they were recorded, in octaves: by where it is met, by how big it is, and by the water in it. What gives way
/// and does not crumble has nothing high in it.
fn bright(t: Touch, rim: f32) -> f32 { let on = as_is(t); 1.2 * (rim - 0.5) + 0.8 * (0.45 - t.size) - 1.8 * (1. - on.hard) * (1. - on.grit) + match t.state { State::Cracked => -0.5, State::Soaked => -1.6, State::Frozen => 0.4, _ => 0. } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_recording_is_never_taken_twice_running() {
        let clip = Clip { of: &[1; 100], rate: 32000. };
        let takes: &'static [Take] = Vec::leak([(Sort::Stone, 0.4), (Sort::Stone, 0.6), (Sort::Wood, 0.5), (Sort::Flesh, 0.5)].map(|(on, force)| Take { way: Way::Hit, on, by: Sort::Iron, force, clip }).to_vec());
        let mut c = Contacts::new(48000., 1, takes);
        let mut last = usize::MAX;
        for i in 0..200 {
            let k = c.nearest(Way::Hit, Sort::Stone, Sort::Iron, 0.4).expect("there are two");
            assert!(k != last && k < 2, "{i}: {k} after {last}");
            last = k;
        }
        // The only one there is has to do, and what nobody has recorded is nothing.
        for _ in 0..3 { assert_eq!(c.nearest(Way::Hit, Sort::Flesh, Sort::Iron, 0.5), Some(3)); }
        assert!(c.nearest(Way::Scuff, Sort::Stone, Sort::Iron, 0.5).is_none() && c.nearest(Way::Hit, Sort::Water, Sort::Iron, 0.5).is_none());
    }

    #[test]
    fn every_stuff_is_of_some_sort_and_what_heaps_is_not_stone() {
        for (s, sort) in [(Stuff::Stone, Sort::Stone), (Stuff::Granite, Sort::Stone), (Stuff::Iron, Sort::Iron), (Stuff::Wood, Sort::Wood), (Stuff::Bone, Sort::Bone), (Stuff::Flesh, Sort::Flesh), (Stuff::Cloth, Sort::Cloth), (Stuff::Fireglass, Sort::Glass), (Stuff::Sand, Sort::Earth), (Stuff::Earth, Sort::Earth), (Stuff::Water, Sort::Water), (Stuff::Leaf, Sort::Leaf)] { assert_eq!(Sort::of(s), sort, "{s:?}"); }
    }

    #[test]
    fn a_short_piece_answers_higher_than_a_long_one_and_iron_goes_on() {
        let first = |s, long| Piece::measured(&Bulk { at: 0.02, ..Bulk::block(s, [long, 0.2, 0.08]) }).notes[0];
        for s in [Stuff::Stone, Stuff::Wood, Stuff::Iron, Stuff::Bone] { assert!(first(s, 0.5).0 > 1.8 * first(s, 1.).0, "{s:?}: {:?} {:?}", first(s, 0.5), first(s, 1.)); }
        assert!(first(Stuff::Iron, 0.8).2 > 2. * first(Stuff::Stone, 0.8).2 && first(Stuff::Stone, 0.8).2 < 0.36);
        for f in gem_matter::Figure::ALL { if let Some(b) = Bulk::whole(*f) { assert!(Piece::measured(&b).notes.iter().all(|n| n.0.is_finite() && (0. ..=1.).contains(&n.1) && n.2 > 0. && n.2 < 1.), "{f:?}"); } }
    }
}
