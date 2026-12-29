//! Two delvers can trade handfuls in the courtyard ward. Until they agree, each keeps what they brought.

use crate::craft::Store;
use crate::party::PARTY_MAX;
use crate::tuning::{craft::STORE_HOLDS, party::{BARTER_AT, BARTER_FOR}};
use crate::{Act, World};
use gem_matter::same::Same;
use gem_matter::Stuff;

/// The tally stone stands apart from the socket and its landing stones.
pub const BARTER_COUNTER: (f32, f32) = (60.5, 51.5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack { pub stuff: Stuff, pub grains: u16 }
crate::pack::pack!(Stack { stuff, grains });

impl Stack {
    fn sane(self) -> bool { (1..=STORE_HOLDS).contains(&self.grains) && self.stuff.hone().is_some() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barter { Offer(usize, Stack, Stack), Answer(u32, bool), Withdraw(u32) }

impl Barter {
    pub(crate) fn text(self) -> String {
        match self {
            Self::Offer(to, give, take) => format!("offer {to} {} {} {} {}", give.stuff as usize, give.grains, take.stuff as usize, take.grains),
            Self::Answer(id, yes) => format!("answer {id} {}", yes as u8),
            Self::Withdraw(id) => format!("withdraw {id}"),
        }
    }

    pub(crate) fn read(s: &str) -> Option<Self> {
        let words: Vec<_> = s.split(' ').collect();
        let stack = |stuff: &str, grains: &str| Some(Stack { stuff: *Stuff::ALL.get(stuff.parse::<usize>().ok()?)?, grains: grains.parse().ok()? });
        Some(match words[..] {
            ["offer", to, give, more, take, less] => Self::Offer(to.parse().ok()?, stack(give, more)?, stack(take, less)?),
            ["answer", id, yes] => Self::Answer(id.parse().ok()?, match yes { "1" => true, "0" => false, _ => return None }),
            ["withdraw", id] => Self::Withdraw(id.parse().ok()?),
            _ => return None,
        })
    }
}

/// Fixed terms for the recipient to accept, in the proposer’s order.
#[derive(Clone, Copy, Debug)]
pub struct Offer { pub id: u32, pub from: usize, pub to: usize, pub give: Stack, pub take: Stack, until: f32 }
crate::pack::pack!(Offer { id, from, to, give, take, until });

impl Offer {
    fn involves(self, seat: usize) -> bool { self.from == seat || self.to == seat }
    fn sane(self) -> bool { self.give.sane() && self.take.sane() && self.give.stuff != self.take.stuff && self.until.is_finite() && self.until >= 0. }
}

#[derive(Clone, Default)]
pub(crate) struct Barters { serial: u32, pending: Vec<Offer> }
crate::pack::pack!(Barters { serial, pending });

impl Barters {
    pub(crate) fn clear(&mut self) { self.pending.clear(); }
    pub(crate) fn remove(&mut self, seat: usize) { self.pending.retain(|p| !p.involves(seat)); }
    pub(crate) fn written(&self) -> bool { self.serial != 0 }
    pub(crate) fn sane(&self, seats: usize) -> bool {
        if self.pending.len() > seats / 2 { return false; }
        let mut used = [false; PARTY_MAX];
        let mut last = 0;
        for o in &self.pending {
            if o.id <= last || o.id > self.serial || o.from >= seats || o.to >= seats || o.from == o.to || !o.sane() { return false; }
            if used[o.from] || used[o.to] { return false; }
            used[o.from] = true;
            used[o.to] = true;
            last = o.id;
        }
        true
    }
}

impl World {
    /// There is a place to write a tally under this delver's eye.
    pub fn looking_at_barter_counter(&self, face: f32) -> bool {
        if !self.on_courtyard() || !self.at_barter_counter(self.seated()) { return false; }
        let p = &self.player;
        let (dx, dy) = (BARTER_COUNTER.0 - p.x, BARTER_COUNTER.1 - p.y);
        dx.hypotenuse(dy) < 0.4 || crate::sim::angle_gap(dy.arctangent2(dx), face) < 0.48
    }

    /// Whether a proposal could be made to the other seat from here.
    pub fn can_barter_with(&self, to: usize) -> bool { self.barter_near(self.seated(), to) }

    /// The offer that involves the seated one, if there still is one.
    pub fn barter_offer(&self) -> Option<Offer> {
        self.party.barter.pending.iter().copied().find(|o| o.involves(self.seated()) && self.barter_stands(*o))
    }

    fn at_barter_counter(&self, seat: usize) -> bool {
        if !self.stands(seat) { return false; }
        let p = self.seat(seat);
        let (x, y) = BARTER_COUNTER;
        self.floor.courtyard_ward(p.x, p.y) && !matches!(p.act, Act::Attack | Act::Kick)
            && (p.x - x).hypotenuse(p.y - y) <= BARTER_AT && crate::nav::clear(&self.floor, p.x, p.y, x, y, false)
    }

    fn barter_near(&self, a: usize, b: usize) -> bool { self.on_courtyard() && self.can_share(a, b) && self.at_barter_counter(a) && self.at_barter_counter(b) }

    fn barter_stands(&self, o: Offer) -> bool { self.time < o.until && self.barter_near(o.from, o.to) }

    pub(crate) fn barter_step(&mut self) {
        if self.party.barter.pending.is_empty() { return; }
        let mut pending = std::mem::take(&mut self.party.barter.pending);
        // Each place where somebody is steps by itself. What two agree on elsewhere is looked at there.
        let here = self.floor.place;
        pending.retain(|&o| self.at(o.from) != here && self.at(o.to) != here || self.barter_stands(o));
        self.party.barter.pending = pending;
    }

    /// Makes or answers a proposal at a party step. What was agreed never changes while it waits.
    pub fn barter(&mut self, action: Barter) -> bool {
        self.barter_step();
        let me = self.seated();
        match action {
            Barter::Offer(to, give, take) => {
                let Some(id) = self.party.barter.serial.checked_add(1) else { return false };
                let offer = Offer { id, from: me, to, give, take, until: self.time + BARTER_FOR };
                if !offer.sane() || !self.barter_stands(offer) || self.barter_stores(offer).is_none() { return false; }
                let pending = &mut self.party.barter.pending;
                if pending.iter().any(|o| o.from != me && (o.involves(me) || o.involves(to))) { return false; }
                if pending.iter().any(|o| o.from == me && o.to == to && o.give == give && o.take == take) { return true; }
                pending.retain(|o| o.from != me);
                pending.push(offer);
                self.party.barter.serial = id;
                true
            }
            Barter::Withdraw(id) => {
                let Some(i) = self.party.barter.pending.iter().position(|o| o.id == id && o.from == me) else { return false };
                self.party.barter.pending.remove(i);
                true
            }
            Barter::Answer(id, yes) => {
                let Some(i) = self.party.barter.pending.iter().position(|o| o.id == id && o.to == me) else { return false };
                let o = self.party.barter.pending.remove(i);
                if !yes { return true; }
                let Some((from, to)) = self.barter_stores(o) else { return false };
                let Some((receiver, owner)) = self.pair_of(o.to, o.from) else { return false };
                (receiver.craft.store, owner.craft.store) = (to, from);
                self.by(o.from, |w| w.say(format!("Exchanged {} grains of {} for {} grains of {}.", o.give.grains, o.give.stuff.row().name, o.take.grains, o.take.stuff.row().name)));
                self.say(format!("Exchanged {} grains of {} for {} grains of {}.", o.take.grains, o.take.stuff.row().name, o.give.grains, o.give.stuff.row().name));
                self.write_checkpoint();
                true
            }
        }
    }

    /// Each can pay and hold what they would get. Nothing in either purse changes while that is asked.
    fn barter_stores(&self, o: Offer) -> Option<(Store, Store)> {
        let mut from = self.seat(o.from).craft.store.clone();
        let mut to = self.seat(o.to).craft.store.clone();
        if !from.spend(o.give.stuff, o.give.grains) || !to.spend(o.take.stuff, o.take.grains)
            || from.room(o.take.stuff) < o.take.grains || to.room(o.give.stuff) < o.give.grains { return None; }
        from.add(o.take.stuff, o.take.grains);
        to.add(o.give.stuff, o.give.grains);
        Some((from, to))
    }
}
