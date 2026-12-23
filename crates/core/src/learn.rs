//! What the player has found out: the stuffs they have laid eyes on, the ways two of them can meet that they have seen come
//! about, and the lines already said to them. It is kept with the machine's records and changes nothing in a run. What
//! there is to find out is never written here: that is the bank, whatever it holds.

use crate::ether::Mind;
use crate::map::Tile;
use crate::nav::clear;
use crate::state::*;
use crate::tuning::{events::HEARS, learn::*};
use gem_matter::{Meet, Stuff, bank::MEETINGS};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Learnt { pub stuffs: Vec<Stuff>, /// The two sides of a row of `MEETINGS`.
    pub met: Vec<(Stuff, Stuff)>, /// Lines that have been said, by names of the interface's own.
    pub told: Vec<String>, /// Pairs that were tried and leave each other alone, as `answers::pair` puts them.
    pub still: Vec<(Stuff, Stuff)> }

/// The name of a stuff as one word, for a save: rows may be put in another order, names stay.
pub(crate) fn word(s: Stuff) -> String { s.row().name.replace(' ', "_") }
pub(crate) fn stuff(w: &str) -> Option<Stuff> { Stuff::ALL.into_iter().find(|s| word(*s) == w) }

impl Learnt {
    /// Looks about once, after the steps of a frame. True when there was something new.
    pub fn watch(&mut self, w: &World) -> bool {
        let had = (self.stuffs.len(), self.met.len());
        let tried = self.still.len();
        for &p in &w.sim.answers.still { if !self.still.contains(&p) { self.still.push(p); } }
        for (i, (a, b, _)) in MEETINGS.iter().enumerate() { if w.met >> i & 1 == 1 && !self.met.contains(&(*a, *b)) {
            self.met.push((*a, *b));
            for s in [*a, *b] { self.see(s); }
        } }
        if self.stuffs.len() < Stuff::ALL.len() {
            // Another few of the many each time.
            let turn = (w.time * 60.) as usize % LOOKS;
            let at = |s: Stuff, x: f32, y: f32| (!self.stuffs.contains(&s) && w.beside(x, y)).then_some(s);
            let mut new: Vec<Stuff> = w.grains.iter().skip(turn).step_by(LOOKS).filter(|g| g.mind != Mind::Reel).filter_map(|g| at(g.stuff, g.x, g.y)).collect();
            new.extend(w.pools.cells.iter().skip(turn).step_by(LOOKS).filter_map(|c| { let (x, y) = w.pools.spot(c.at); at(c.stuff, x, y) }));
            new.extend(w.growth.cells.iter().skip(turn).step_by(LOOKS).filter_map(|c| { let (x, y) = w.growth.spot(c.at); at(c.stuff, x, y) }));
            new.extend(w.fires.iter().filter_map(|f| at(Stuff::Ember, f.x as f32 + 0.5, f.y as f32 + 0.5)));
            if w.player.gems > 0 { new.push(Stuff::Gem); }
            if w.player.ether > 0. { new.push(Stuff::Ether); }
            for s in new { self.see(s); }
        }
        had != (self.stuffs.len(), self.met.len()) || tried != self.still.len()
    }
    fn see(&mut self, s: Stuff) { if !self.stuffs.contains(&s) { self.stuffs.push(s); } }
    pub fn told(&self, line: &str) -> bool { self.told.iter().any(|t| t == line) }

    pub(crate) fn to_text(&self) -> String {
        let list = |v: Vec<String>| v.join(",");
        format!("still={} stuffs={} met={} told={}", list(self.still.iter().map(|(a, b)| format!("{}+{}", word(*a), word(*b))).collect()), list(self.stuffs.iter().map(|s| word(*s)).collect()), list(self.met.iter().map(|(a, b)| format!("{}+{}", word(*a), word(*b))).collect()), list(self.told.clone()))
    }
    /// `get` finds the value of a key. What a bank no longer has is forgotten.
    pub(crate) fn from_text<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Learnt {
        let words = |key: &str| get(key).unwrap_or("").split(',').filter(|w| !w.is_empty());
        let mut l = Learnt::default();
        for s in words("stuffs").filter_map(stuff) { l.see(s); }
        for m in words("met").filter_map(|m| { let (a, b) = m.split_once('+')?; Some((stuff(a)?, stuff(b)?)) }) { if MEETINGS.iter().any(|r| (r.0, r.1) == m) && !l.met.contains(&m) { l.met.push(m); } }
        // What the bank has since found something for is no longer true.
        for (a, b) in words("still").filter_map(|m| { let (a, b) = m.split_once('+')?; Some((stuff(a)?, stuff(b)?)) }) { let p = crate::answers::pair(a, b); if crate::answers::alone(a, b) && !l.still.contains(&p) { l.still.push(p); } }
        for t in words("told") { if !l.told(t) { l.told.push(t.into()); } }
        l
    }
}

impl World {
    /// Close enough to the player, and nothing in the way.
    pub fn beside(&self, x: f32, y: f32) -> bool { let p = &self.player; (x - p.x).hypot(y - p.y) < NOTICES && clear(&self.floor, p.x, p.y, x, y, false) }
    /// Whether what happens there is any news to the player: it is in the same room, or near and only a door or a passage away.
    pub fn news(&self, x: f32, y: f32) -> bool {
        let (p, f) = (&self.player, &self.floor);
        let (here, there) = (f.room_of(p.x, p.y), f.room_of(x, y));
        here >= 0 && here == there || (x - p.x).hypot(y - p.y) < HEARS && (here < 0 || there < 0 || f.rooms[here as usize].links.contains(&(there as usize)))
    }
    /// Two stuffs have done to each other what the bank says they do, here. Whoever makes that happen says so.
    pub(crate) fn came(&mut self, a: Stuff, b: Stuff, x: f32, y: f32) {
        let Some(i) = MEETINGS.iter().position(|m| (m.0, m.1) == (a, b) || (m.1, m.0) == (a, b)) else { return };
        self.why_met(i);
        self.fate_met(i, x, y);
        if self.met >> i & 1 == 0 && self.beside(x, y) { self.met |= 1 << i; }
    }
    /// The same for fire and whatever lies on a tile that does `how` with it.
    pub(crate) fn came_to_fire(&mut self, how: Meet, tx: i32, ty: i32) {
        for (a, b, m) in MEETINGS { if m == how && b == Stuff::Ember && (self.pools.on(tx, ty, |s| s == a) > 0. || self.growth.on(tx, ty, |s| s == a) > 0. || a == Stuff::Water && self.floor.tile(tx as f32, ty as f32) == Tile::Water) { self.came(a, b, tx as f32 + 0.5, ty as f32 + 0.5); } }
    }
}
