//! What the place above remembers from one dive to the next. The rules of it are in `docs/ETHER.md` §9: only what differs from
//! how the land is drawn, by names that are never used for anything else, and never more than there are things to name. The shell
//! keeps it as a line of text of its own, beside the run and the records.

use crate::data::Delver;
use crate::folk::PEOPLE;
use crate::state::*;
use crate::tuning::folk::SORE_MOST;

/// How a dive ended, as those above see it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fate { /// Did not come up.
    Lost, /// Came up with the toll paid.
    Out, /// Came back up a stair.
    Back }
impl Fate {
    const ALL: [(Fate, &'static str); 3] = [(Fate::Lost, "lost"), (Fate::Out, "out"), (Fate::Back, "back")];
}
/// Who went down last, how far, and what came of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Last { pub fate: Fate, pub depth: u32, pub who: Delver }

/// What one of the people knows of whoever goes down.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Regard { /// They have spoken.
    pub met: bool, /// They have said what they had to say of the last dive.
    pub told: bool, /// They have had something of each other. This does not wear off.
    pub dealt: bool, /// Dives until it is forgotten that they were hurt.
    pub sore: u8 }

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Home { /// In the order of `PEOPLE`; written down by their names.
    pub folk: [Regard; PEOPLE.len()], pub last: Option<Last> }

impl Home {
    pub fn to_text(&self) -> String {
        let folk: Vec<String> = PEOPLE.iter().zip(&self.folk).filter(|(_, r)| **r != Regard::default()).map(|(p, r)| format!("{}:{}:{}", p.key, r.met as u8 | (r.told as u8) << 1 | (r.dealt as u8) << 2, r.sore)).collect();
        let mut o = String::from("above1");
        if !folk.is_empty() { o += &format!(" folk={}", folk.join(",")); }
        if let Some(l) = self.last { o += &format!(" last={}:{}:{}", Fate::ALL.iter().find(|f| f.0 == l.fate).expect("all are there").1, l.depth, l.who as usize); }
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
                    h.folk[i] = Regard { met: bits & 1 > 0, told: bits & 2 > 0, dealt: bits & 4 > 0, sore: sore.min(SORE_MOST as u32) as u8 };
                },
                "last" => {
                    let p: Vec<&str> = v.split(':').collect();
                    let [fate, depth, who] = p[..] else { continue };
                    let who = who.parse().ok().and_then(Delver::from_index);
                    if let (Some(f), Ok(depth), Some(who)) = (Fate::ALL.iter().find(|f| f.1 == fate), depth.parse::<u32>(), who) { h.last = Some(Last { fate: f.0, depth: depth.min(crate::tuning::FLOORS + 1), who }); }
                }
                _ => {}
            }
        }
        h
    }
    /// Somebody goes down: a little more of what was done to them is forgotten.
    fn dives(&mut self) { for r in &mut self.folk { r.sore = r.sore.saturating_sub(1); } }
}

impl World {
    /// In the yard, in a place that has seen something already.
    pub fn above_as(seed: u32, delver: Delver, open: u8, home: Home) -> World { let mut w = World::above_with(seed, delver, open); w.home = home; w }
    /// A dive is over. Where there is an above, it is noticed there.
    pub(crate) fn home_hears(&mut self, fate: Fate) {
        if !self.ways.above { return; }
        self.home.last = Some(Last { fate, depth: self.depth, who: self.delver });
        for r in &mut self.home.folk { r.told = false; }
    }
    pub(crate) fn home_left(&mut self) { self.home.dives(); }
}
