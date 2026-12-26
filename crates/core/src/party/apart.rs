//! A party in more than one place. Whoever goes through a hole is in the place under it from then on, and whoever does not stays
//! above: each place goes on by the same rules with those who are in it, and to them the others are not here (`World::left`). Sitting
//! somebody down lays the place they are in, and what is common to all of them goes along: the gems, the clock and what is known.
//!
//! They can always meet again. Nobody leaves for a floor that is not awake yet without everybody who stands; whoever is above goes after
//! the others through the hole, or by the stair, which asks nothing twice and comes out where they are.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::places::Lifted;
use crate::tuning::{FLOORS, KITS};

/// What a party keeps about a place, while another is laid.
#[derive(Clone, Default)]
pub(super) struct Aside { pub place: PlaceId, pub after: Vec<After>, pub lamps: Vec<(usize, u8)> }

impl World {
    /// Which place somebody is in.
    pub fn at(&self, k: usize) -> PlaceId { if self.party.alone() || k == self.seated() { self.floor.place } else { self.party.out[k].place } }
    /// Has a life left and is in the game, wherever they are.
    pub fn up(&self, k: usize) -> bool { k < self.seats() && !self.quit(k) && self.seat(k).stands() }
    /// Those who are in another place than the one that is here, with where that is.
    pub fn elsewhere(&self) -> impl Iterator<Item = (usize, PlaceId)> + '_ { (0..self.seats()).filter(|k| !self.quit(*k)).map(|k| (k, self.at(k))).filter(|a| a.1 != self.floor.place) }

    /// Sits down somebody who is in another place, and lays that.
    pub(super) fn sits_there(&mut self, k: usize) {
        let (was, here, there) = (self.seated(), self.floor.place, self.party.out[k].place);
        self.party_says(k, there);
        self.changes(was);
        self.party.out[was].place = here;
        self.lays(there, (0, 0));
        self.changes(k);
        self.party.seated = k as u8;
    }
    /// Lays another place that is awake, with nobody seated. The one that was here keeps so many keys and planks, and what lay ready in
    /// that one is given back: where somebody is, they have them.
    fn lays(&mut self, to: PlaceId, keeps: (i32, i32)) -> (i32, i32) {
        self.party_turns(to);
        self.nobody_sits();
        (self.player.keys, self.player.kits) = keeps;
        let mut awake = take(&mut self.sim.links.awake);
        let l = awake.iter_mut().find(|l| l.floor.place == to).expect("where somebody is, it is awake");
        l.text = Default::default();
        self.trades(l);
        awake.sort_by_key(|l| l.floor.place);
        self.sim.links.awake = awake;
        (take(&mut self.player.keys), take(&mut self.player.kits))
    }
    /// The seat holds what it does for somebody who has just come. What was in it before lies in no place, or two machines would differ in
    /// that by who looked at which.
    fn nobody_sits(&mut self) {
        self.new_own().swap(&mut self.sim);
        let Air { me, warned, tells, told } = Air::default();
        (self.smoke.me, self.smoke.warned, self.smoke.tells, self.smoke.told) = (me, warned, tells, told);
        (self.haven, self.green.under, self.prompt) = (Haven::default(), usize::MAX, None);
    }
    /// What is kept about the place that is here changes places with what is kept about that one.
    pub(crate) fn party_turns(&mut self, to: PlaceId) {
        if self.party.alone() { return; }
        let from = self.floor.place;
        let p = &mut self.party;
        let now = p.aside.iter().position(|a| a.place == to).map(|i| p.aside.remove(i)).unwrap_or_default();
        let was = Aside { place: from, after: std::mem::replace(&mut p.after, now.after), lamps: std::mem::replace(&mut p.lamps, now.lamps) };
        p.aside.push(was);
        p.aside.sort_by_key(|a| a.place);
    }

    /// The seated one goes over into another place that is awake, and everybody else stays. Says how far it is from the one's measure to
    /// the other's. Keys and planks belong to a place: whoever still is there has them, or they lie ready for whoever comes back.
    pub(crate) fn party_moves(&mut self, to: PlaceId) -> Option<[f32; 3]> {
        let (me, from) = (self.seated(), self.floor.place);
        if !self.links().awake().any(|p| p == to) { return None; }
        let by = crate::links::off(&self.links().lie(from), &self.links().lie(to));
        self.party_fills(me);
        self.party.after.retain(|a| a.seat as usize != me);
        let first = !(0..self.seats()).any(|k| k != me && !self.quit(k) && self.at(k) == to);
        let mut has = (take(&mut self.player.keys), if first { take(&mut self.player.kits) } else { 0 });
        if let Some(k) = (0..self.seats()).filter(|k| *k != me && !self.left(*k)).min_by_key(|k| !self.stands(*k)) {
            let p = &mut self.party.out[k].player;
            (p.keys, p.kits) = (p.keys + has.0, p.kits + has.1);
            has = (0, 0);
        }
        self.changes(me);
        let lay = self.lays(to, has);
        self.changes(me);
        if first { (self.player.keys, self.player.kits) = lay; }
        self.party_says(me, to);
        // Their eyes, their breath and their feet go on; what they knew of the place they were in is of no use in this one.
        let s = &self.sim;
        let goes = Own { stride: s.stride, loud_at: s.loud_at, struck: s.struck, still: s.still, reels_until: s.reels_until, fell_on: s.fell_on, brews: s.brews, pitch: s.pitch, swing_tilt: s.swing_tilt,
            told_dull: s.told_dull, wants: s.wants, soothes_at: s.soothes_at, ..self.new_own() };
        self.nobody_sits();
        { goes }.swap(&mut self.sim);
        Some(by)
    }
    /// What was on its way to one of them here arrives.
    fn party_fills(&mut self, who: usize) {
        let mut k = 0;
        while k < self.grains.len() {
            let g = self.grains[k];
            if g.mind != Mind::Reel || (g.host >> 1) as usize != who { k += 1; continue; }
            self.salvage(g.stuff);
            self.player.ether = (self.player.ether + g.worth).smaller(crate::tuning::ether::ETHER_MAX);
            self.grains.swap_remove(k);
        }
    }

    // ------------------------------------------------------------ a step
    /// `World::steps_all` for several: every place in the order of their names, with those who are in it.
    pub(crate) fn steps_apart(&mut self, given: &Given) {
        self.sim.links.beyond.clear();
        self.party.stair = None;
        self.sits_up();
        // In front of a card there is one clock for all.
        if self.phase != Phase::Play { return self.steps_here(given); }
        let (time, seconds, phase_t) = (self.time, self.stats.seconds, self.phase_t);
        let mut all: Vec<PlaceId> = self.links().awake().chain([self.floor.place]).collect();
        all.sort_unstable();
        let near = all.iter().filter(|id| (0..self.seats()).any(|k| self.up(k) && self.at(k) == **id)).count() > 1
            || (0..self.seats()).any(|k| self.up(k) && { let p = self.seat(k); self.links().near(self.at(k), p.x, p.y) });
        let (mut goes, mut cries) = (vec![], vec![]);
        for id in all {
            (self.time, self.stats.seconds, self.phase_t) = (time, seconds, phase_t);
            if let Some(k) = (0..self.seats()).find(|k| self.up(*k) && self.at(*k) == id) {
                self.sit(k);
                self.steps_here(given);
                if self.phase != Phase::Play { break; }
                if near { self.lets_through(&mut goes); cries.extend(take(&mut self.sim.cries).into_iter().map(|n| (id, n))); }
            } else if near { self.steps_empty(id, given, &mut goes, &mut cries); }
        }
        for g in goes { self.gives_over(g); }
        if self.phase != Phase::Play { return; }
        (self.time, self.stats.seconds, self.phase_t) = (time + DT, seconds + DT, phase_t + DT);
        self.sim.links.still = !near;
        self.cries_through(cries);
        if near { self.air_goes_through(); }
        for k in 0..self.seats() { if !self.quit(k) { self.sit(k); self.player_goes_through(); } }
        if let Some(from) = self.party.stair.take() { self.party_walks(from); }
    }
    fn steps_here(&mut self, given: &Given) {
        self.sim.links.here = true;
        self.steps(given);
        self.sim.links.here = false;
    }
    fn lets_through(&mut self, goes: &mut Vec<crate::links::Goes>) {
        let links = take(&mut self.sim.links);
        self.goes_through(&links, goes);
        self.sim.links = links;
    }
    /// The first who stands, wherever that is.
    fn sits_up(&mut self) { if let Some(k) = (0..self.seats()).find(|k| self.up(*k)) { self.sit(k); } }
    /// A place where nobody stands goes on as one does that nobody is in. Whoever lies there looks about.
    fn steps_empty(&mut self, id: PlaceId, given: &Given, goes: &mut Vec<crate::links::Goes>, cries: &mut Vec<(PlaceId, crate::sim::Noise)>) {
        let lie: Vec<usize> = (0..self.seats()).filter(|k| !self.quit(*k) && self.at(*k) == id).collect();
        for k in &lie { self.sit(*k); self.lies_there(&given.all[*k]); }
        self.sits_up();
        let mut awake = take(&mut self.sim.links.awake);
        let (links, party) = (take(&mut self.sim.links), take(&mut self.party));
        self.sim.links = links.known();
        let mut said = vec![];
        if let Some(l) = awake.iter_mut().find(|l| l.floor.place == id) {
            let dwell = l.dwell;
            if links.still { l.sky.follows(&self.sky); }
            let ((), events) = self.goes_into(l, |w| { w.step(&Input::default()); w.goes_through(&links, goes); cries.extend(take(&mut w.sim.cries).into_iter().map(|n| (id, n))); });
            l.dwell = dwell;
            said = events;
        }
        (self.sim.links, self.party) = (links, party);
        self.sim.links.awake = awake;
        self.sim.links.beyond.extend(said.into_iter().map(|e| (id, e)));
        if let Some(k) = lie.first() { self.by(*k, World::party_lights); }
    }

    // ------------------------------------------------------------ apart, and together again
    /// Somebody has come down through a hole. `new`: nobody had been there before them.
    pub(crate) fn party_fell(&mut self, from: PlaceId, new: bool) {
        if self.party.alone() { return; }
        // What the door up there asked came down with whoever fell, and it asks nobody for it again.
        if new { self.place_within(from, |w| w.toll = 0); }
        let (here, who) = (self.floor.place, self.delver.info().name);
        if here < from { return; }
        self.tells_apart(|at| if at == from { format!("The {who} is on the floor below. The hole is open: you can follow.") } else { String::new() });
        if (0..self.seats()).any(|k| self.up(k) && self.at(k) == from) {
            let more = "The others can follow you through the hole, or by the stair.";
            let text = if self.notice_at == self.time && !self.notice.is_empty() { format!("{} {more}", self.notice) } else { more.into() };
            self.say(text);
        }
    }
    /// Says something to everybody who stands in another place, by which one that is. Nothing is said where there is nothing to say.
    pub(super) fn tells_apart(&mut self, what: impl Fn(PlaceId) -> String) {
        let (time, me, here) = (self.time, self.seated(), self.floor.place);
        for (k, s) in self.party.out.iter_mut().enumerate() {
            if k == me || s.gone || s.place == here || !s.player.stands() { continue; }
            let text = what(s.place);
            if !text.is_empty() { (s.notice, s.notice_at) = (text, time); }
        }
    }
    /// Whether everybody who stands is in this place; whoever asks is told who is not, and where.
    pub(super) fn all_here(&mut self) -> bool {
        let Some((k, at)) = self.elsewhere().find(|(k, _)| self.up(*k)) else { return true };
        let (who, way) = (self.who(k).info().name, if at < self.floor.place { "above" } else { "below" });
        self.say(format!("The {who} is on the floor {way}. This stair waits for everybody."));
        false
    }
    /// Whether a friend is at the foot of this stair already: then it is walked down at the end of the step, by all who are here.
    pub(crate) fn party_waits_below(&mut self) -> bool {
        if self.party.alone() || self.depth >= FLOORS { return false; }
        let to = PlaceId::of(self.depth + 1, self.cycle);
        if !self.elsewhere().any(|a| a.1 == to) { return false; }
        let at = (self.player.x, self.player.y);
        if self.everybody().filter(|p| p.1.stands()).all(|p| (p.1.x - at.0).hypotenuse(p.1.y - at.1) < WAITS) { self.party.stair = Some(self.floor.place); } else { self.not_alone(); }
        true
    }
    /// Down the stair to where a friend is, without a card, for that one goes on meanwhile.
    fn party_walks(&mut self, from: PlaceId) {
        let all: Vec<usize> = (0..self.seats()).filter(|k| !self.quit(*k) && self.at(*k) == from).collect();
        let Some(first) = all.iter().copied().find(|k| self.up(*k)) else { return };
        self.sit(first);
        let (depth, to) = (self.depth, PlaceId::of(self.depth + 1, self.cycle));
        let owes = if self.toll > 0 { self.door_takes(); self.player.owed > 0 } else { false };
        let mut foot = None;
        for k in std::iter::once(first).chain(all.into_iter().filter(|k| *k != first)) {
            self.sit(k);
            if self.party_moves(to).is_none() { return; }
            let (x, y, face) = match foot { Some(f) => f, None => self.comes_in(depth) };
            self.sets_down(x, y);
            self.player.face = face;
            if foot.is_some() { self.lands_by(k, (x, y), face); }
            foot = Some((x, y, face));
            if !self.player.stands() { self.aid_wakes_one(k); }
        }
        if owes { self.slate_follows(); }
        self.party_lights();
        self.write_checkpoint();
    }
    /// Whoever leaves the game leaves from beside the others, so that no place stays laid that nobody is in.
    pub(super) fn party_drawn_in(&mut self, k: usize) {
        let Some(to) = (0..self.seats()).find(|o| *o != k && self.up(*o)).map(|o| self.at(o)) else { return };
        if to != self.at(k) { self.by(k, |w| { w.party_moves(to); let (x, y) = w.floor.start; w.sets_down(x, y); }); }
    }
    /// All go on from here together. Whoever lay in another place is found below with the rest; the keys they had stay where they were.
    pub(crate) fn party_gathers(&mut self) {
        if self.party.alone() { return; }
        let (me, here) = (self.seated(), self.floor.place);
        for (_, s) in self.party.out.iter_mut().enumerate().filter(|(k, s)| *k != me && s.place != here) {
            if let Some(l) = self.sim.links.awake.iter_mut().find(|l| l.floor.place == s.place) { leaves_keys(l, &mut s.player); }
            s.place = here;
        }
        self.party.aside.clear();
        if self.ways.stays { self.sit(0); }
    }
    /// Whoever is seated has the keys and the planks of all, for the place that is left keeps what they have.
    pub(crate) fn party_puts_down(&mut self) {
        if self.party.alone() { return; }
        let me = self.seated();
        for (_, s) in self.party.out.iter_mut().enumerate().filter(|(k, _)| *k != me) {
            self.player.keys += take(&mut s.player.keys);
            self.player.kits += take(&mut s.player.kits);
        }
    }
    /// In a place that somebody has been in before: the others beside the first, and the light of all their lamps.
    pub(crate) fn party_settles(&mut self) {
        if self.party.alone() { return self.light_up(); }
        self.party_lands();
        for k in 1..self.seats() { self.by(k, |w| { let p = &mut w.player; (p.keys, p.kits, p.ill, p.mends) = (0, KITS, 0., 0.); }); }
        self.party_lights();
    }

    /// Whether whoever is seated could go after the others who are on the floor below, as things stand; and if not, why. It looks over the
    /// whole floor, so it is for asking now and then.
    pub fn way_after(&self) -> Result<(), String> {
        let (from, below) = (self.floor.place, PlaceId::of(self.depth + 1, self.cycle));
        let reach = self.passage_reach();
        let lie = self.links().lie(from);
        let beside = |x: i32, y: i32| [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| self.floor.inside(x + d.0, y + d.1) && reach[((y + d.1) * self.floor.w + x + d.0) as usize]);
        if self.links().holes.iter().filter(|h| h.over == from && h.under == below).any(|h| h.tiles().any(|(x, y)| { let (x, y) = lie.under(x, y); beside(x, y) })) { return Ok(()); }
        self.way_on().map_err(|e| format!("no hole can be walked to, and {e}"))
    }
}
fn leaves_keys(l: &mut Lifted, p: &mut Player) { (l.own.keys, l.own.kits) = (l.own.keys + take(&mut p.keys), l.own.kits + take(&mut p.kits)); }
