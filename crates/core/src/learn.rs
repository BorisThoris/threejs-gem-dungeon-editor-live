//! What the player has found out: the stuffs they have laid eyes on, the ways two of them can meet that they have seen come
//! about, what else they have seen of stuffs and creatures (`crate::codex`), and the lines already said to them. It is kept with the machine's records and changes nothing in a run. What
//! there is to find out is never written here: that is the bank, whatever it holds.

use gem_matter::same::Same;
use crate::appetite::{APPETITES, Food};
use crate::codex::*;
use crate::ether::Mind;
use crate::gods::God;
use crate::map::MobKind;
use crate::nav::clear;
use crate::state::*;
use crate::tuning::{events::HEARS, learn::*};
use gem_matter::{Can, Meet, Stuff, bank::{MEETINGS, Pair}};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Learnt { pub stuffs: Vec<Stuff>, /// The two sides of a row of `MEETINGS`.
    pub met: Vec<(Stuff, Stuff)>, /// Lines that have been said, by names of the interface's own.
    pub told: Vec<String>, /// What has been seen of a stuff, and in what kinds of place it was.
    pub did: Vec<(Stuff, Trait)>, pub found: Vec<(Stuff, Place)>, /// What has been done to a creature, what one was seen to lose, and what it had for its dinner.
    pub beasts: Vec<(MobKind, Done)>, pub lost: Vec<(MobKind, Can)>, pub ate: Vec<(MobKind, Food)>, /// Pairs that were tried and leave each other alone, as `answers::pair` puts them.
    pub still: Vec<(Stuff, Stuff)>, /// Whose law has been seen to hold.
    pub gods: Vec<God>,
    /// Named workings whose strokes all took effect.
    pub patterns: u16 }

/// The name of a stuff as one word, for a save: rows may be put in another order, names stay.
pub(crate) fn word(s: Stuff) -> String { s.row().name.replace(' ', "_") }
pub(crate) fn stuff(w: &str) -> Option<Stuff> { Stuff::ALL.into_iter().find(|s| word(*s) == w) }

impl Learnt {
    /// Looks about once, after the steps of a frame. True when there was something new.
    pub fn watch(&mut self, w: &World) -> bool {
        let had = self.size();
        let patterns = self.patterns;
        self.patterns |= w.player.craft.working.learnt;
        self.codex_watch(w);
        for g in God::ALL { if !self.gods.contains(g) && (g.info().now)(w) { self.gods.push(*g); } }
        for &p in &w.sim.answers.still { if !self.still.contains(&p) { self.still.push(p); } }
        for Pair(a, b) in Pair::all() { if w.met.has(Pair(a, b)) && !self.met.contains(&(a, b)) {
            self.met.push((a, b));
            for s in [a, b] { self.see(s); }
        } }
        if self.stuffs.len() < Stuff::ALL.len() {
            // Another few of the many each time.
            let turn = (w.time * 60.) as usize % LOOKS;
            let at = |s: Stuff, x: f32, y: f32| (!self.stuffs.contains(&s) && w.beside(x, y)).then_some(s);
            let mut new: Vec<Stuff> = w.grains.iter().skip(turn).step_by(LOOKS).filter(|g| g.mind != Mind::Reel).filter_map(|g| at(g.stuff, g.x, g.y)).collect();
            new.extend(w.pools.cells.iter().skip(turn).step_by(LOOKS).filter_map(|c| { let (x, y) = w.pools.spot(c.at); at(c.stuff, x, y) }));
            new.extend(w.growth.cells.iter().skip(turn).step_by(LOOKS).filter_map(|c| { let (x, y) = w.growth.spot(c.at); at(c.stuff, x, y) }));
            new.extend(w.fires.iter().filter_map(|f| at(Stuff::Ember, f.x as f32 + 0.5, f.y as f32 + 0.5)));
            new.extend(w.smoke.tiles().iter().skip(turn).step_by(LOOKS).flat_map(|i| (0..crate::smoke::KINDS).filter(|k| w.smoke.of_kind(*k, *i as usize) > 0.05).map(move |k| (k, *i))).filter_map(|(k, i)| at(crate::smoke::HANGS[k], (i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)));
            if w.player.gems > 0 { new.push(Stuff::Gem); }
            if w.player.ether > 0. { new.push(Stuff::Ether); }
            for s in new { self.see(s); }
        }
        patterns != self.patterns || had != self.size()
    }
    /// How much there is of each kind of thing known. Nothing is ever forgotten, so what is new is at the end of each.
    pub fn size(&self) -> [usize; 9] { [self.stuffs.len(), self.met.len(), self.did.len(), self.found.len(), self.beasts.len(), self.lost.len(), self.ate.len(), self.still.len(), self.gods.len()] }
    fn see(&mut self, s: Stuff) { if !self.stuffs.contains(&s) { self.stuffs.push(s); } }
    pub fn told(&self, line: &str) -> bool { self.told.iter().any(|t| t == line) }

    pub(crate) fn to_text(&self) -> String {
        let list = |v: Vec<String>| v.join(",");
        let two = |v: Vec<(String, String)>| v.into_iter().map(|(a, b)| format!("{a}+{b}")).collect::<Vec<_>>().join(",");
        let codex = format!("did={} found={} beasts={} lost={} ate={}", two(self.did.iter().map(|d| (word(d.0), trait_word(d.1))).collect()), two(self.found.iter().map(|f| (word(f.0), place_word(f.1))).collect()),
            two(self.beasts.iter().map(|b| (beast_word(b.0), done_word(b.1))).collect()), two(self.lost.iter().map(|l| (beast_word(l.0), l.1.name().into())).collect()), two(self.ate.iter().map(|a| (beast_word(a.0), food_word(a.1))).collect()));
        let patterns = if self.patterns == 0 { String::new() } else { format!(" patterns={}", self.patterns) };
        format!("gods={} still={} stuffs={} met={} told={} {codex}{patterns}", list(self.gods.iter().map(|g| g.info().key.into()).collect()), two(self.still.iter().map(|(a, b)| (word(*a), word(*b))).collect()), list(self.stuffs.iter().map(|s| word(*s)).collect()), list(self.met.iter().map(|(a, b)| format!("{}+{}", word(*a), word(*b))).collect()), list(self.told.clone()))
    }
    /// `get` finds the value of a key. What a bank no longer has is forgotten.
    pub(crate) fn from_text<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Learnt {
        let words = |key: &str| get(key).unwrap_or("").split(',').filter(|w| !w.is_empty());
        let mut l = Learnt { patterns: get("patterns").and_then(|n| n.parse().ok()).unwrap_or_default(), ..Default::default() };
        for s in words("stuffs").filter_map(stuff) { l.see(s); }
        for m in words("met").filter_map(|m| { let (a, b) = m.split_once('+')?; Some((stuff(a)?, stuff(b)?)) }) { if MEETINGS.iter().any(|r| (r.0, r.1) == m) && !l.met.contains(&m) { l.met.push(m); } }
        fn all<T: PartialEq>(v: impl Iterator<Item = T>) -> Vec<T> { let mut l = vec![]; for n in v { if !l.contains(&n) { l.push(n); } } l }
        let two = |key: &str| get(key).unwrap_or("").split(',').filter_map(|w| w.split_once('+')).collect::<Vec<_>>();
        l.did = all(two("did").into_iter().filter_map(|(s, t)| Some((stuff(s)?, Trait::ALL.into_iter().find(|k| trait_word(*k) == t)?))).filter(|d| d.1.of(d.0)));
        l.found = all(two("found").into_iter().filter_map(|(s, p)| Some((stuff(s)?, Place::all().find(|k| place_word(*k) == p)?))));
        l.beasts = all(two("beasts").into_iter().filter_map(|(k, d)| Some((beast(k)?, Done::ALL.into_iter().find(|n| done_word(*n) == d)?))));
        l.lost = all(two("lost").into_iter().filter_map(|(k, c)| Some((beast(k)?, Can::ALL.into_iter().find(|n| n.name() == c)?))));
        l.ate = all(two("ate").into_iter().filter_map(|(k, f)| APPETITES.iter().find(|a| beast_word(a.who) == k && food_word(a.food) == f)).map(|a| (a.who, a.food)));
        l.gods = all(words("gods").filter_map(|k| God::ALL.iter().copied().find(|g| g.info().key == k)));
        // What the bank has since found something for is no longer true.
        for (a, b) in words("still").filter_map(|m| { let (a, b) = m.split_once('+')?; Some((stuff(a)?, stuff(b)?)) }) { let p = crate::answers::pair(a, b); if crate::answers::alone(a, b) && !l.still.contains(&p) { l.still.push(p); } }
        for t in words("told") { if !l.told(t) { l.told.push(t.into()); } }
        l
    }
}

impl World {
    /// Close enough to the player, and nothing in the way.
    pub fn beside(&self, x: f32, y: f32) -> bool { let p = &self.player; (x - p.x).hypotenuse(y - p.y) < NOTICES && clear(&self.floor, p.x, p.y, x, y, false) }
    /// Whether what happens there is any news to the player: it is in the same room, or near and only a door or a passage away.
    pub fn news(&self, x: f32, y: f32) -> bool {
        let (p, f) = (&self.player, &self.floor);
        let (here, there) = (f.room_of(p.x, p.y), f.room_of(x, y));
        here >= 0 && here == there || (x - p.x).hypotenuse(y - p.y) < HEARS && (here < 0 || there < 0 || f.rooms[here as usize].links.contains(&(there as usize)))
    }
    /// Two stuffs have done to each other what the bank says they do, here. Whoever makes that happen says so.
    pub(crate) fn came(&mut self, a: Stuff, b: Stuff, x: f32, y: f32) {
        let Some(p) = Pair::met(a, b) else { return };
        self.why_met(p);
        self.fate_met(p, x, y);
        if !self.met.has(p) && self.beside(x, y) { self.met.add(p); }
    }
    /// The same for fire and whatever lies on a tile that does `how` with it.
    pub(crate) fn came_to_fire(&mut self, how: Meet, tx: i32, ty: i32) { self.came_to(Stuff::Ember, how, tx, ty); }
    /// The same for slag, or whatever else is as hot.
    pub(crate) fn came_to(&mut self, hot: Stuff, how: Meet, tx: i32, ty: i32) {
        for (a, b, m) in MEETINGS { if m == how && b == hot && (self.pools.on(tx, ty, |s| s == a) > 0. || self.growth.on(tx, ty, |s| s == a) > 0. || a == Stuff::Water && self.watery(tx as f32 + 0.5, ty as f32 + 0.5)) { self.came(a, b, tx as f32 + 0.5, ty as f32 + 0.5); } }
    }
}
