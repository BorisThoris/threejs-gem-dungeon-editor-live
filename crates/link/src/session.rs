//! A party on up to four machines that all work out the same world.
//!
//! **Whose word counts.** For every seat there is one stream: an `Item` for each step. What the host's stream says is what
//! happened, and everybody else has theirs from the host. A machine takes a step as soon as it has what all the others do in it;
//! its own input it knows already, so between two an input is late by one way and not by there and back. Only the host ever says
//! that somebody stands still. If that was wrong, because they had only not been heard, it tells them from which step on their
//! inputs count again; they have then gone on in a world that did not happen, and get another.
//!
//! **One way in.** The host saves its world after a step and sends that in pieces. Whoever gets it reads it, takes the steps
//! since then as quickly as they can, and says so when they are near; then the host names the step from which they count. That is
//! how somebody new comes in, how one who was away comes back, and how two worlds that have parted are one again.
//!
//! **When the host is gone** the lowest seat that still plays goes on in its place, and says how far it had each seat. Whoever
//! had come further with what only the old host knew gets a save. Reigns are counted, so that nobody takes an old one's word.
//!
//! Call `turn` sixty times a second, or `pace` times that. It takes no step while something is missing: see `waits`.

mod gauge;
mod guest;
mod host;
mod door;
mod stream;

use crate::bytes::sum;
use crate::item::{self, Item, Note};
use crate::line::{Line, Peer};
use crate::packet::{self, Got, Packet, Piece, Said, Sits, State, Turn, Why};
use crate::party::Party;
use crate::tuning::*;
use crate::SEATS;
use gauge::Gauge;
use host::stands_for;
use gem_core::tape::{Between, EVERY};
use gem_core::{Delver, Event, Input};
use std::collections::VecDeque;
use std::rc::Rc;
use stream::Stream;
use door::Door;
pub use door::CourtyardKnock;

/// What the shell may want to tell the player.
#[derive(Clone, PartialEq, Debug)]
pub enum Told { /// Somebody has a seat, and is on their way.
    Knocked(usize), /// And is there now, or there again.
    Came(usize), Back(usize), /// They are not heard any more, and stand still; and are gone for good.
    Away(usize), Went(usize),
    /// Two machines had not worked out the same: whose was not the host's, the last step at which both were alike, the one at
    /// which they were not, and what was different, if this is the machine it happened to.
    Parted { seat: usize, from: u32, to: u32, parts: Vec<&'static str> }, /// It has the host's world now.
    Mended(usize), /// Somebody else orders things from now on, maybe this machine.
    Reigns(usize), /// This machine is no longer in the party. What world it has is its own.
    Out(Why),
    /// The courtyard owner has the request and can answer it now.
    WaitingForHost }

/// Whom a host lets in, and when.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Opens { /// When the party has just come to a floor.
    #[default] Stairs, Always, Never,
    /// There is a place for a guest to arrive above.
    Courtyard,
    /// A guest also needs the courtyard owner's word.
    CourtyardKnock }
impl Opens {
    fn courtyard(self) -> bool { matches!(self, Self::Courtyard | Self::CourtyardKnock) }
}

/// Who is playing here.
#[derive(Clone, Debug)]
pub struct Me { pub name: String, pub delver: Delver, /// Only this machine knows it: by it somebody who comes back is known again.
    pub key: u64, /// See `crate::rules`.
    pub rules: u64, /// See `crate::dice`.
    pub dice: u64 }

/// What a turn has done.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Went { pub steps: u32, /// It is another world than before: nothing in it has moved here, it has only been put there.
    pub anew: bool }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage { /// Asking to be let in: since when, when last, and with what cookie.
    Knocks { since: Option<u64>, last: u64, cookie: u64 }, Party, Out }

/// Another machine, and what it has said last.
struct Seat {
    sits: Sits, heard: u64, last: u32, patience: f32, acks: [u32; SEATS], /// From which step on its inputs count, 0 for not now.
    since: u32, /// Its world is no good, or it has none: it needs a save.
    needs: bool, lost: bool, offer: Option<Offer>, rested: u64, /// The last step at which it was the same as here.
    alike: u32, mark: Option<(u32, u32)>, spare: Option<i32>, usual: Option<f32>, since_away: u64, /// When this attempt to join began.
    knocks_at: u64, /// Nothing has been heard of it since this host took over.
    fresh: bool,
}
impl Seat {
    fn new(sits: Sits, now: u64) -> Seat {
        Seat { sits, heard: now, last: 0, patience: PATIENCE, acks: [0; SEATS], since: 0, needs: true, lost: true, offer: None, rested: 0, alike: 0, mark: None, spare: None, usual: None, since_away: now, knocks_at: now, fresh: true }
    }
}
/// A save on its way to somebody.
struct Offer { id: u32, step: u32, bytes: Rc<Vec<u8>>, sum: u64, got: Got, /// When each piece was last sent, in turns.
    sent: Vec<u32> }
/// The same at the other end.
struct Load { id: u32, step: u32, sum: u64, bytes: Vec<u8>, has: Vec<bool>, first: usize }

/// What the world came to at a step.
struct Mark { step: u32, all: u32, parts: Vec<(&'static str, u32)> }

pub struct Session<W> {
    me: usize, host: usize, reign: u8, secret: u64, who: Me, stage: Stage, /// Where the host is, before there is a seat for it.
    to: Peer, pub opens: Opens, /// Time stands still, as long as nobody else is there.
    pub rests: bool, ready: bool,
    seats: [Option<Seat>; SEATS], streams: [Stream; SEATS],
    now: u64, was: u64, turns: u32, no: u32, /// Steps taken, and the one this world was read after.
    cur: u32, base: u32,
    delay: u32, hold: Input, combat_held: Option<bool>, offhand_held: bool, todo: VecDeque<Between>, gauge: Gauge, /// How much lies ready with everybody, by the host's word.
    usual: Option<f32>, calm: u32, calm_for: u32, grown: u32, shrunk: Option<u32>,
    since: u32, lost: bool, load: Option<Load>, got: Got, fails: u32, /// How far the host is.
    far: u32, /// The last step of this machine's own that the host has.
    acked: u32, came_at: u64, bye: bool, /// Turns in which everybody is still to be told who is there.
    rolls: u32, saves: u32, marks: VecDeque<Mark>, waits: Option<(u64, u8)>, told: Vec<Told>,
    room: Vec<u8>, wrong: Option<W>, events: Vec<Event>,
    door: Door, knocking_at: Option<u64>, waiting_for_host: bool,
}

impl<W: Party> Session<W> {
    fn begin(who: Me, me: usize, stage: Stage) -> Session<W> {
        Session { me, host: 0, reign: 0, secret: 0, who, stage, to: Peer::default(), opens: Opens::default(), rests: false, ready: false, seats: [const { None }; SEATS], streams: Default::default(), now: 0, was: 0, turns: 0, no: 0, cur: 0, base: 0,
            delay: DELAY, hold: Input::default(), combat_held: None, offhand_held: false, todo: VecDeque::new(), gauge: Gauge::default(), usual: None, calm: 0, calm_for: CALM, grown: 0, shrunk: None, since: 0, lost: false, load: None, got: Got::default(), fails: 0, far: 0, acked: 0, came_at: 0, bye: false, rolls: 0, saves: 0,
            marks: VecDeque::new(), waits: None, told: vec![], room: vec![], wrong: None, events: vec![],
            door: Door::default(), knocking_at: None, waiting_for_host: false }
    }
    /// The first of a party, in a world that has them at seat 0 and nobody else.
    pub fn host(who: Me) -> Session<W> {
        let mut s = Session::begin(who, 0, Stage::Party);
        s.secret = sum(s.who.dice, b"party") | 1;
        s
    }
    /// Somebody who wants to join the party of whoever is at `to`. There is no world until one has come from there.
    pub fn guest(who: Me, to: Peer) -> Session<W> {
        let mut s = Session::begin(who, 0, Stage::Knocks { since: None, last: 0, cookie: 0 });
        (s.to, s.lost) = (to, true);
        s
    }

    /// A guest who needs the courtyard owner's word first.
    pub fn courtyard_guest(who: Me, to: Peer) -> Session<W> {
        let attempt = who.dice.max(1);
        let mut s = Self::guest(who, to);
        s.knocking_at = Some(attempt);
        s.opens = Opens::Never;
        s
    }

    /// The guests still waiting for the owner. None of them has a seat yet.
    pub fn courtyard_knocks(&self) -> impl Iterator<Item = &CourtyardKnock> {
        let open = self.reigns() && self.opens == Opens::CourtyardKnock;
        self.door.waiting(self.now).filter(move |_| open)
    }

    pub fn answer_courtyard(&mut self, id: u64, allow: bool) -> bool {
        self.reigns() && self.opens == Opens::CourtyardKnock && self.door.answers(id, allow, self.now)
    }

    /// Tell the waiting guests before the lobby is left and the line is put down.
    pub fn cancel_courtyard_knocks(&mut self, line: &mut dyn Line) {
        self.door.shuts(Why::Shut, line);
    }

    /// One turn: hears what has come, takes the steps that can be taken, and says what there is to say. `now` is in milliseconds
    /// from whenever, and never goes back. `given` counts a little later.
    pub fn turn(&mut self, now: u64, line: &mut dyn Line, world: &mut Option<W>, given: &Input) -> Went {
        (self.was, self.now) = (if self.turns == 0 { now } else { self.now }, now.max(self.now));
        self.turns = self.turns.wrapping_add(1);
        self.hold = merged(&self.hold, given);
        self.combat_held = given.combat.then_some(given.attack);
        self.offhand_held = given.offhand && given.offhand_draw;
        line.now(self.now);
        if self.reigns() { self.courtyard_door(world.as_ref(), line); }
        let mut went = Went::default();
        let mut room = std::mem::take(&mut self.room);
        for _ in 0..HEARS {
            let Some(from) = line.hear(&mut room) else { break };
            if let Some(p) = Packet::read(&room) { self.hears(from, p, line, world, &mut went); }
        }
        self.room = room;
        match self.stage {
            Stage::Knocks { since, last, cookie } => return self.knocks(since, last, cookie, line),
            Stage::Out => return went,
            Stage::Party => {}
        }
        if self.reigns() { self.host_turn(world, line); } else { self.guest_turn(world); }
        if self.stage != Stage::Party { return went; }
        // Whoever never asks is not told everything.
        if self.told.len() > TELLS { self.told.drain(..TELLS / 2); }
        self.steps(world, &mut went, line);
        if self.stage == Stage::Party { self.speaks(line); }
        went
    }

    fn hears(&mut self, from: Peer, p: Packet, line: &mut dyn Line, world: &mut Option<W>, went: &mut Went) {
        match (self.stage, p) {
            (Stage::Party, Packet::Knock { rules, key, cookie, delver, name }) if self.reigns() => {
                self.knocked(from, None, rules, key, cookie, delver, name, world.as_ref(), line);
            }
            (Stage::Party, Packet::KnockAt { attempt, rules, key, cookie, delver, name }) if self.reigns() && attempt != 0 => {
                self.knocked(from, Some(attempt), rules, key, cookie, delver, name, world.as_ref(), line);
            }
            (Stage::Knocks { .. }, p) if from == self.to => self.answered(p),
            (Stage::Party, Packet::Party { secret, seat, reign, said }) if secret == self.secret && seat != self.me => {
                match said {
                    Said::Roll(all, forks) => self.rolled(from, seat, reign, all, forks),
                    Said::Bye(Some(why)) if self.host == SEATS && from == self.to && reign == self.reign => self.out(why),
                    // Whoever is spoken to like this has no seat any more, and does not know it yet.
                    _ if self.reigns() && reign == self.reign && !self.seats[seat].as_ref().is_some_and(|s| s.sits.peer == from) => { if !matches!(said, Said::Bye(_)) { let bye = self.party(Said::Bye(Some(Why::SentOff))); line.send(from, &bye); } }
                    _ if reign != self.reign || !self.seats[seat].as_ref().is_some_and(|s| s.sits.peer == from) => {}
                    Said::Turn(t) => if self.reigns() { self.guest_said(seat, t, world.as_ref(), line) } else if seat == self.host { self.host_said(t) },
                    Said::Piece(p) => if seat == self.host { self.piece(p, world, went) },
                    Said::Bye(w) => if self.reigns() { self.goes(seat) } else if seat == self.host { match w { Some(w) => self.out(w), None => self.bye = true } },
                }
            }
            _ => {}
        }
    }

    /// Takes the steps everything is there for.
    fn steps(&mut self, world: &mut Option<W>, went: &mut Went, line: &mut dyn Line) {
        if self.reigns() && self.rests && self.alone() { self.waits = None; self.gauge = Gauge::default(); return; }
        let Some(w) = world else { return };
        self.gives();
        if self.lost { self.waits = None; return; }
        let ready = self.lie_ready();
        self.gauge.take(ready.map(|n| n - 1));
        let missing = self.missing();
        self.waits = (missing != 0).then(|| (self.waits.map_or(self.now, |w| w.0), missing));
        // Whoever orders it all is never behind.
        let most = match ready.unwrap_or(0) { _ if self.reigns() => 1, n if n > FAR as i32 => RUSH, n if n > self.delay as i32 + 2 => HURRY, _ => 1 };
        for _ in 0..most {
            if self.missing() != 0 { break; }
            self.step(w, line);
            went.steps += 1;
            if self.stage != Stage::Party { break; }
            self.gives();
        }
    }
    /// Puts what the player does behind what they have done, as far ahead as it takes to get there. Whatever is pressed while there
    /// is no room for it waits for the next.
    fn gives(&mut self) {
        if !self.reigns_at() && !self.counts() { return; }
        let mine = &mut self.streams[self.me];
        while mine.last() < self.cur + self.delay {
            let n = self.todo.len().min(DOES);
            let mut input = self.hold;
            if !input.combat && let Some(attack) = self.combat_held { (input.combat, input.attack) = (true, attack); }
            if self.offhand_held { (input.offhand, input.offhand_draw) = (true, true); }
            mine.push(Item { held: (&input).into(), does: self.todo.drain(..n).collect(), note: Note::Plays });
            // Presses are consumed once; a button still down is sampled separately each step.
            let Input { mx, my, pitch, aim, sprint, power, use_held, .. } = self.hold;
            self.hold = Input { mx, my, pitch, aim, sprint, power, use_held, ..Input::default() };
        }
    }
    fn reigns_at(&self) -> bool { self.me == self.host }
    /// Whether the next thing this machine's player does will have happened.
    fn counts(&self) -> bool { self.since != 0 && self.streams[self.me].last() + 1 >= self.since }
    /// How many steps of all the others lie ready. None for whoever is alone.
    fn lie_ready(&self) -> Option<i32> {
        (0..SEATS).filter(|k| *k != self.me && (!self.reigns() || self.seats[*k].as_ref().is_some_and(|s| s.sits.state == State::Plays))).map(|k| self.streams[k].last() as i32 - self.cur as i32).min()
    }
    /// The seats whose next step is not known, a bit each.
    fn missing(&self) -> u8 { (0..SEATS).filter(|k| self.streams[*k].last() <= self.cur).fold(0, |n, k| n | 1 << k) }

    fn step(&mut self, w: &mut W, line: &mut dyn Line) {
        let at = self.cur + 1;
        let mut given = [Input::default(); SEATS];
        let mut crossed = [true; SEATS];
        for (k, crossed) in crossed.iter_mut().enumerate() {
            let Some(i) = self.streams[k].at(at) else { continue };
            match i.note {
                Note::Comes(d) => w.comes(k, d),
                Note::Goes => w.goes(k),
                Note::Crosses(d) => {
                    *crossed = w.crosses(k, d);
                    if *crossed {
                        if self.reigns() { self.told.push(Told::Came(k)); }
                    } else {
                        if self.reigns() {
                            if let Some(s) = &mut self.seats[k] { s.sits.body = false; }
                            self.refuses(k, Why::Courtyard, line);
                        } else if k == self.me { self.out(Why::Courtyard); }
                    }
                }
                _ => {}
            }
        }
        for k in 0..SEATS {
            if !crossed[k] { continue; }
            let Some(i) = self.streams[k].at(at) else { continue };
            for b in &i.does { w.does(k, b); }
            given[k] = i.held.input();
        }
        // What a choice has made to be heard is taken out before the step, which begins with nothing on every machine.
        w.heard(self.me, &mut self.events);
        w.step(&given);
        w.heard(self.me, &mut self.events);
        // A shell that never asks has no use for them.
        if self.events.len() > HEARD { self.events.drain(..HEARD / 2); }
        self.cur = at;
        if at.is_multiple_of(EVERY) {
            let parts: Vec<(&'static str, u32)> = w.sums().into_iter().map(|(n, s)| (n, (s ^ s >> 32) as u32)).collect();
            let all = parts.iter().fold(0u64, |h, p| sum(h, &p.1.to_le_bytes()));
            // One that was made in a world that is no more is not this one's.
            self.marks.retain(|m| m.step < at);
            self.marks.push_back(Mark { step: at, all: (all ^ all >> 32) as u32, parts });
            if self.marks.len() > MARKS { self.marks.pop_front(); }
        }
        for s in &mut self.streams { s.forget(at.saturating_sub(KEPT as u32)); }
    }

    // ------------------------------------------------------------ saying it
    fn from(&self) -> packet::From { packet::From { secret: self.secret, seat: self.me, reign: self.reign } }
    fn party(&self, said: Said) -> Vec<u8> { Packet::Party { secret: self.secret, seat: self.me, reign: self.reign, said }.write() }
    fn speaks(&mut self, line: &mut dyn Line) {
        self.no += 1;
        // Now and then as it is, and at once for a few turns when something has changed.
        let roll = self.rolls > 0 || self.turns.is_multiple_of(ROLL);
        self.rolls = self.rolls.saturating_sub(1);
        if self.reigns() { self.host_speaks(roll, line); } else { self.guest_speaks(line); }
    }
    /// What is the same in all that is said now.
    fn saying(&self) -> Turn {
        Turn { no: self.no, cur: self.cur, acks: std::array::from_fn(|k| self.streams[k].last()), base: self.base, spare: self.gauge.least().unwrap_or(127).clamp(-100, 127) as i8, usual: gauge::pack(self.gauge.usual()), delay: self.delay as u8, ..Turn::default() }
    }

    // ------------------------------------------------------------ for the shell
    /// Before there is a world: who one wants to be, and whether it may begin. The host begins by handing `turn` a world.
    pub fn ready(&mut self, delver: Delver, ready: bool) { if self.base == 0 && self.cur == 0 { (self.who.delver, self.ready, self.rolls) = (delver, ready, 3); } }
    pub fn is_ready(&self, seat: usize) -> bool { if seat == self.me { self.ready } else { self.seats.get(seat).and_then(|s| s.as_ref()).is_some_and(|s| s.sits.ready) } }
    /// Something chosen in a menu. It counts when an input given now would. False if it cannot go along.
    pub fn does(&mut self, what: Between) -> bool {
        let ok = self.plays() && self.todo.len() < 4 * DOES && item::fits(&what);
        if ok { self.todo.push_back(what); }
        ok
    }
    /// What there is to tell, once.
    pub fn told(&mut self) -> Vec<Told> { std::mem::take(&mut self.told) }
    /// What has been seen and heard here in all the steps since this was last asked, once.
    pub fn events(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }
    /// Whoever sits at a seat. For one's own seat, once there is one, too.
    pub fn who(&self, seat: usize) -> Option<(&str, Delver, State)> {
        if self.stage != Stage::Party { return None; }
        if seat == self.me { return Some((&self.who.name, self.who.delver, if self.plays() { State::Plays } else if self.base == 0 { State::Coming } else { State::Away })); }
        self.seats.get(seat)?.as_ref().map(|s| (&s.sits.name[..], s.sits.delver, s.sits.state))
    }
    /// Where whoever sits there is to be found. None for one's own seat.
    pub fn whereabouts(&self, seat: usize) -> Option<Peer> { self.seats.get(seat)?.as_ref().map(|s| s.sits.peer) }
    pub fn seat(&self) -> usize { self.me }
    pub fn host_seat(&self) -> usize { self.host }
    /// Whether this machine orders things.
    pub fn reigns(&self) -> bool { self.stage == Stage::Party && self.reigns_at() }
    /// In the party, with inputs that count.
    pub fn plays(&self) -> bool { self.stage == Stage::Party && !self.lost && (self.reigns_at() || self.counts()) }
    pub fn alone(&self) -> bool { self.seats.iter().all(|s| s.is_none()) }
    pub fn is_out(&self) -> bool { self.stage == Stage::Out }
    /// Steps taken since the party began.
    pub fn at(&self) -> u32 { self.cur }
    /// What the world came to here at the last step that was summed up, and which that was. The same everywhere, if all is well.
    pub fn mark(&self) -> Option<(u32, u32)> { self.marks.back().map(|m| (m.step, m.all)) }
    /// Steps between giving an input and its counting.
    pub fn delay(&self) -> u32 { self.delay }
    /// Everything stands still because these seats, a bit each, are not heard, for so many milliseconds.
    pub fn waits(&self) -> Option<(u8, u64)> { self.waits.map(|(since, who)| (who, self.now - since)) }
    /// The world that went wrong here and was replaced, with all it knows of how it came to that: for whoever looks for the fault.
    /// The last one is kept until it is asked for.
    pub fn went_wrong(&mut self) -> Option<W> { self.wrong.take() }
    /// How much of the save that brings the world is here, 0 to 1. None when none is on its way.
    pub fn loads(&self) -> Option<f32> { self.load.as_ref().map(|l| l.has.iter().filter(|h| **h).count() as f32 / l.has.len().max(1) as f32) }
    /// How fast the shell's clock should go, about 1: so nobody runs ahead of the others and has to stop for them.
    pub fn pace(&self) -> f32 {
        let (Some(mine), Some(all)) = (self.gauge.usual(), self.usual) else { return 1. };
        1. + ((mine - all) * PACE_PER).max(-PACE_MOST).min(PACE_MOST)
    }
    /// Steps and bytes of saves that are kept, over all seats: neither may ever grow without end.
    pub fn keeps(&self) -> (usize, usize) { (self.streams.iter().map(|s| (s.last() + 1 - s.first()) as usize).sum(), self.load.as_ref().map_or(0, |l| l.bytes.len()) + self.seats.iter().flatten().filter_map(|s| s.offer.as_ref()).map(|o| o.bytes.len()).sum::<usize>()) }
    /// Says goodbye. The party goes on without this machine, and this one's world stays as it is.
    pub fn leave(&mut self, line: &mut dyn Line) {
        if self.stage == Stage::Party {
            let bye = self.party(Said::Bye(None));
            // More than once: nobody will ask for it again.
            for _ in 0..3 { for (k, s) in self.seats.iter().enumerate() { if let Some(s) = s && (self.reigns() || k == self.host) { line.send(s.sits.peer, &bye); } } }
        }
        self.stage = Stage::Out;
    }
    fn out(&mut self, w: Why) { if self.stage != Stage::Out { self.stage = Stage::Out; self.told.push(Told::Out(w)); } }
}

/// The newest of what is held down, and every press that has not been given yet.
fn merged(a: &Input, b: &Input) -> Input {
    // Every field by name: a new one that is not here would be a press that is lost.
    let Input { mx, my, pitch, aim, sprint, attack, kick, use_, lamp, bar, mark, drop_key, bag, next, prev, slot, toss, toss_force, power, heavy, offhand, bench, combat, jump, low, offhand_draw, throw_arm, use_held, loadout } = *b;
    // A slot and whether what is in it is thrown are one press.
    let (slot, toss, toss_force) = if slot > 0 { (slot, toss, toss_force) } else { (a.slot, a.toss, a.toss_force) };
    let loadout = if loadout != 0 { loadout } else { a.loadout };
    Input { mx, my, pitch, aim, sprint, power, use_held, slot, toss, toss_force, loadout, combat: a.combat | combat, jump: a.jump | jump, low: a.low | low, bench: if bench > 0 { bench } else { a.bench }, heavy: a.heavy | heavy, attack: if combat { attack } else { a.attack | attack }, offhand: a.offhand | offhand, offhand_draw: a.offhand_draw | offhand_draw, throw_arm: a.throw_arm | throw_arm, kick: a.kick | kick, use_: a.use_ | use_, lamp: a.lamp | lamp, bar: a.bar | bar, mark: a.mark | mark, drop_key: a.drop_key | drop_key, bag: a.bag | bag, next: a.next | next, prev: a.prev | prev }
}

#[cfg(test)]
mod pending_presses {
    use super::*;
    use crate::item::Held;

    #[test]
    fn a_throw_keeps_its_force_and_belt_slot_until_sent() {
        let cast = Input { slot: 3, toss: true, toss_force: 2, ..Default::default() };
        let latest = Input { mx: 0.5, ..Default::default() };
        let held = Held::from(&merged(&cast, &latest));
        let got = Held::from_text(&held.text()).unwrap().input();
        assert!(got.slot == 3 && got.toss && got.toss_force == 2);
        let used = Input { slot: 1, ..Default::default() };
        let got = merged(&got, &used);
        assert!(got.slot == 1 && !got.toss && got.toss_force == 0);
    }

    #[test]
    fn a_quick_loadout_press_survives_frames_before_the_next_step() {
        let back = Input { loadout: 2, ..Default::default() };
        let latest = Input { slot: 1, ..Default::default() };
        let together = merged(&back, &latest);
        assert_eq!((together.loadout, together.slot), (2, 1));
        assert_eq!(merged(&together, &Input { loadout: 4, ..Default::default() }).loadout, 4);
    }

    #[test]
    fn a_left_hand_stays_drawn_when_one_frame_gives_several_steps() {
        struct Quiet;
        impl Line for Quiet {
            fn send(&mut self, _: Peer, _: &[u8]) {}
            fn hear(&mut self, _: &mut Vec<u8>) -> Option<Peer> { None }
        }
        let mut s = Session::<crate::world::Together>::host(Me { name: String::new(), delver: Delver::ALL[0], key: 1, rules: 7, dice: 9 });
        s.turn(1, &mut Quiet, &mut None, &Input { offhand: true, offhand_draw: true, ..Default::default() });
        s.gives();
        let given = s.streams[s.me].last();
        assert!(given > 1, "one frame gives {given} steps");
        for n in 1..=given {
            let input = s.streams[s.me].at(n).unwrap().held.input();
            assert!(input.offhand && input.offhand_draw, "step {n} of {given} let the hand go");
        }
        s.cur += 1;
        s.turn(2, &mut Quiet, &mut None, &Input::default());
        s.gives();
        assert!(!s.streams[s.me].at(given + 1).unwrap().held.input().offhand, "a button let go stays down");
    }
}
