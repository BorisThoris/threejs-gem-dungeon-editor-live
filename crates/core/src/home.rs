//! What the place above remembers from one dive to the next. The rules of it are in `docs/ETHER.md` §9: only what differs from
//! how the land is drawn, by names that are never used for anything else, and never more than there are things to name. The shell
//! keeps it as a line of text of its own, beside the run and the records.

use gem_matter::same::Alike;
use crate::data::Delver;
use crate::folk::PEOPLE;
use crate::hooks::HOOKS;
use crate::state::*;
use crate::tuning::folk::SORE_MOST;
use gem_matter::Stuff;

/// How a dive ended, as those above see it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fate { /// Did not come up.
    Lost, /// Came up with the toll paid.
    Out, /// Came back up a stair.
    Back }
crate::pack::pack_enum!(Fate { Lost, Out, Back });
impl Fate {
    const ALL: [(Fate, &'static str); 3] = [(Fate::Lost, "lost"), (Fate::Out, "out"), (Fate::Back, "back")];
}
/// Who went down last, how far, and what came of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Last { pub fate: Fate, pub depth: u32, pub who: Delver }
crate::pack::pack!(Last { fate, depth, who });
/// One who went down, for whom a hook is kept: see `hooks`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Gone { pub end: Last, /// What ended them, if they were lost.
    pub by: Option<Stuff> }
crate::pack::pack!(Gone { end, by });
/// Words of the text are parted by spaces, and a stuff may have two of them.
fn key(s: Stuff) -> String { s.row().name.replace(' ', "_") }

/// What one of the people knows of whoever goes down.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Regard { /// They have spoken.
    pub met: bool, /// They have said what they had to say of the last dive.
    pub told: bool, /// They have had something of each other. This does not wear off.
    pub dealt: bool, /// Dives until it is forgotten that they were hurt.
    pub sore: u8 }
crate::pack::pack!(Regard { met, told, dealt, sore });

#[derive(Clone, PartialEq, Eq, Default)]
pub struct Home { /// In the order of `PEOPLE`; written down by their names.
    pub folk: [Regard; PEOPLE.len()], pub last: Option<Last>, /// The oldest first, and no more than there are hooks.
    pub gone: Vec<Gone>, /// What of the walls below has been read.
    pub read: crate::scrawl::Read, pub lockers: crate::locker::Lockers,
    /// The courtyard clocks while nobody is there, in the order of the townsfolk and then the outfitter.
    pub return_at: [Option<u32>; PEOPLE.len() + 1],
    /// Bram has put up the wooden signs.
    pub road: bool,
    /// The receipt for the cellar hoist.
    pub hoist: crate::hoist::Hoist }
crate::pack::pack!(Home { folk, last, gone, read } anew { lockers: Default::default(), return_at: Default::default(), road: false, hoist: Default::default() });

// Tape marks take Home by its Debug text. Until the signs go up, keep every word of that text.
impl std::fmt::Debug for Home {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { folk, last, gone, read, lockers, return_at, road, hoist } = self;
        let mut d = f.debug_struct("Home");
        d.field("folk", folk).field("last", last).field("gone", gone).field("read", read).field("lockers", lockers).field("return_at", return_at);
        if *road { d.field("road", road); }
        if hoist.ready() { d.field("hoist", hoist); }
        d.finish()
    }
}

impl Last {
    /// In words, how far they got.
    pub fn floor(&self) -> &'static str { ["the first floor", "the second floor", "the third floor", "the last room"][(self.depth.clamp(1, 4) - 1) as usize] }
    fn to_text(self) -> String { format!("{}:{}:{}", Fate::ALL.iter().find(|f| f.0 == self.fate).expect("all are there").1, self.depth, self.who as usize) }
    fn from_text(s: &str) -> Option<Last> {
        let p: Vec<&str> = s.split(':').collect();
        let [fate, depth, who] = p[..] else { return None };
        Some(Last { fate: Fate::ALL.iter().find(|f| f.1 == fate)?.0, depth: depth.parse::<u32>().ok()?.smaller(crate::tuning::FLOORS + 1), who: Delver::from_index(who.parse().ok()?)? })
    }
}

impl Home {
    pub fn to_text(&self) -> String {
        let folk: Vec<String> = PEOPLE.iter().zip(&self.folk).filter(|(_, r)| **r != Regard::default()).map(|(p, r)| format!("{}:{}:{}", p.key, r.met as u8 | (r.told as u8) << 1 | (r.dealt as u8) << 2, r.sore)).collect();
        let mut o = String::from("above1");
        if !folk.is_empty() { o += &format!(" folk={}", folk.join(",")); }
        if let Some(l) = self.last { o += &format!(" last={}", l.to_text()); }
        let gone: Vec<String> = self.gone.iter().map(|g| format!("{}:{}", g.end.to_text(), g.by.map_or("-".into(), key))).collect();
        if !gone.is_empty() { o += &format!(" gone={}", gone.join(",")); }
        if self.read != Default::default() { o += &format!(" read={}", self.read.to_text()); }
        if self.lockers.written() { o += &format!(" locker={}", self.lockers.text()); }
        if self.road { o += " road=1"; }
        o += &self.hoist.words();
        o
    }
    /// Whatever is missing, or makes no sense, is as it was before anybody came.
    pub fn from_text(s: &str) -> Home {
        let mut h = Home::default();
        let mut words = s.split_whitespace();
        if words.next() != Some("above1") { return h; }
        for (k, v) in words.filter_map(|w| w.split_once('=')) {
            match k {
                "folk" => for p in v.split(',') {
                    let p: Vec<&str> = p.split(':').collect();
                    let [name, bits, sore] = p[..] else { continue };
                    let (Some(i), Ok(bits), Ok(sore)) = (PEOPLE.iter().position(|p| p.key == name), bits.parse::<u8>(), sore.parse::<u32>()) else { continue };
                    h.folk[i] = Regard { met: bits & 1 > 0, told: bits & 2 > 0, dealt: bits & 4 > 0, sore: sore.smaller(SORE_MOST as u32) as u8 };
                },
                "last" => h.last = Last::from_text(v).or(h.last),
                "locker" => h.lockers = crate::locker::Lockers::read(v).unwrap_or_default(),
                "road" => h.road |= v == "1",
                "hoist" => if let Some(hoist) = crate::hoist::Hoist::read(v) { h.hoist = h.hoist.newer(hoist); },
                "read" => h.read = crate::scrawl::Read::from_text(v),
                "gone" => {
                    h.gone = v.split(',').filter_map(|g| { let (end, by) = g.rsplit_once(':')?; Some(Gone { end: Last::from_text(end)?, by: Stuff::ALL.iter().copied().find(|s| key(*s) == by) }) }).collect();
                    h.gone.drain(..h.gone.len().saturating_sub(HOOKS));
                }
                _ => {}
            }
        }
        h
    }
    /// The courtyard clocks at the start of a floor, in the same time as the exact save.
    pub(crate) fn courtyard_text(&self, time: f32) -> Option<String> {
        if self.return_at.iter().all(Option::is_none) { return None; }
        let clocks = self.return_at.map(|n| n.map_or("-".into(), |n| format!("{n:x}")));
        Some(format!("{:x},{}", time.to_bits(), clocks.join(",")))
    }

    /// The same clocks, or the time that remains if just the start of the floor was read.
    pub(crate) fn read_courtyard(&mut self, text: &str, from: Option<f32>) {
        let Some((then, clocks)) = text.split_once(',') else { return };
        let Some(then) = u32::from_str_radix(then, 16).ok().map(f32::from_bits).filter(|n| n.is_finite()) else { return };
        for (clock, word) in self.return_at.iter_mut().zip(clocks.split(',')) {
            *clock = u32::from_str_radix(word, 16).ok().map(f32::from_bits).filter(|n| n.is_finite())
                .map(|n| from.map_or(n, |now| now + n - then)).filter(|n| n.is_finite()).map(f32::to_bits);
        }
    }

    /// Somebody goes down: a little more of what was done to them is forgotten.
    fn dives(&mut self) { for r in &mut self.folk { r.sore = r.sore.saturating_sub(1); } }
}

impl World {
    /// A dive is over, and `by` is what ended it if it ended badly. Where there is an above, it is noticed there.
    pub(crate) fn home_hears(&mut self, fate: Fate, by: Option<Stuff>) {
        if !self.ways.above { return; }
        let end = Last { fate, depth: self.depth, who: self.delver };
        self.home.last = Some(end);
        for r in &mut self.home.folk { r.told = false; }
        // Whoever came up a stair and went down again is still the same one, with the one hook.
        if self.ways.dives > 1 { self.home.gone.pop(); }
        if self.home.gone.len() >= HOOKS { self.home.gone.remove(0); }
        self.home.gone.push(Gone { end, by });
    }
    pub(crate) fn home_left(&mut self) { self.home.dives(); }
}
