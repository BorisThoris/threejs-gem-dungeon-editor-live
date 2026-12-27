//! Both handles of the cellar hoist. The village holds one parcel and each new receipt replaces the one before it.

use crate::craft::{Craft, Store};
use crate::map::{SOLID, Thing, ThingKind};
use crate::save::get;
use crate::tuning::{USE_REACH, hoist::*, noise};
use crate::ways::{DEEP, UP};
use crate::{Ev, Phase, World};
use gem_matter::Stuff;
use gem_matter::same::{Alike, Same};

pub(crate) const CELLAR: usize = 2;
const MARK: i32 = -741;
const FOR_WOOD: u16 = 2;
const FOR_IRON: u16 = 4;

pub fn is_handle(t: &Thing) -> bool { t.kind == ThingKind::Lever && t.n == MARK }

/// The number of the latest receipt. No receipt is issued twice, even if the village and run were saved separately.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hoist { number: u32, parcel: Option<Stuff> }

impl Hoist {
    pub fn ready(self) -> bool { self.number != 0 }
    pub fn parcel(self) -> Option<Stuff> { self.parcel }
    pub fn newer(self, other: Self) -> Self {
        if other.number > self.number { other } else { self }
    }
    pub(crate) fn read(s: &str) -> Option<Self> {
        let (number, parcel) = s.split_once(':')?;
        let number = number.parse::<u32>().ok()?;
        let parcel = match parcel {
            "empty" if number % 2 == 1 => None,
            "iron" if number > 0 && number % 2 == 0 => Some(Stuff::Iron),
            "wood" if number > 0 && number % 2 == 0 => Some(Stuff::Wood),
            _ => return None,
        };
        Some(Self { number, parcel })
    }
    pub(crate) fn words(self) -> String {
        if !self.ready() { return String::new(); }
        let parcel = match self.parcel {
            Some(Stuff::Iron) => "iron",
            Some(Stuff::Wood) => "wood",
            _ => "empty",
        };
        format!(" hoist={}:{parcel}", self.number)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Quote { pub cargo: Stuff, pub pay: Stuff, pub earns: u16 }

#[derive(Clone, Copy)]
enum Work { Restore, Send(Stuff), Take(Stuff), Deliver(Quote) }

impl Work {
    fn stock(self) -> [(Stuff, i32); 2] {
        let (iron, wood) = match self {
            Self::Restore => (-(IRON as i32), 0),
            Self::Send(Stuff::Iron) => (-(LOAD as i32), -(FEE as i32)),
            Self::Send(_) => (0, -((LOAD + FEE) as i32)),
            Self::Take(Stuff::Iron) => (LOAD as i32, 0),
            Self::Take(_) => (0, LOAD as i32),
            Self::Deliver(quote) if quote.cargo == Stuff::Iron => (LOAD as i32, quote.earns as i32),
            Self::Deliver(quote) => (quote.earns as i32, LOAD as i32),
        };
        [(Stuff::Iron, iron), (Stuff::Wood, wood)]
    }
}

fn balance(stuff: Stuff) -> &'static str { if stuff == Stuff::Iron { "hoist_iron" } else { "hoist_wood" } }

/// The part of the store that would remain if the floor itself were written down as it began.
fn starting_store(s: &str, stuff: Stuff) -> u16 {
    if let Some(n) = get(s, balance(stuff)).and_then(|n| n.parse().ok()) { return n; }
    let stock = Craft::from_text(get(s, "store"), None).store.of(stuff);
    if stuff == Stuff::Wood { get(s, "road_wood").and_then(|n| n.parse::<u16>().ok()).map_or(stock, |cap| stock.smaller(cap)) }
    else { stock }
}

/// Put the new floor-start balances in place before applying any further losses in the checkpoint.
pub(crate) fn restore_stock(store: &mut Store, text: &str) {
    for s in [Stuff::Iron, Stuff::Wood] {
        let Some(n) = get(text, balance(s)).and_then(|n| n.parse::<u16>().ok()) else { continue };
        store.spend(s, store.of(s));
        store.add(s, n);
    }
}

impl World {
    /// One offer belongs to each pair of empty and loaded receipts. It changes only when that basket is emptied.
    pub(crate) fn freight_quote(&self) -> Option<Quote> {
        let hoist = self.home.hoist;
        if !self.ways.above || !self.home.road || self.seats() != 1 || self.party.road_work.is_some()
            || !hoist.ready() || hoist.number == u32::MAX { return None; }
        Some(if (hoist.number - 1) / 2 % 2 == 0 {
            Quote { cargo: Stuff::Wood, pay: Stuff::Iron, earns: FOR_WOOD }
        } else {
            Quote { cargo: Stuff::Iron, pay: Stuff::Wood, earns: FOR_IRON }
        })
    }

    /// The stair can move with the seed. Pick a clear spot beside that stair, away from its route.
    pub(crate) fn stands_hoist(&mut self) {
        if !self.ways.above || !self.home.road || self.floor.things.iter().any(is_handle) { return; }
        let f = &self.floor;
        let stair = if f.is_country() { CELLAR as i32 }
            else if self.depth == DEEP[CELLAR] && self.ways.by as usize == CELLAR { UP + CELLAR as i32 }
            else { return };
        let Some(t) = f.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == stair && !t.gone) else { return };
        let (sx, sy) = (t.x, t.y);
        let out = t.out();
        let tile = |x: f32, y: f32| (x.floor() + 0.5, y.floor() + 0.5);
        let foot = if f.is_country() { tile(sx, sy) } else { tile(sx + out.0 * 1.48, sy + out.1 * 1.48) };
        let open = |x: f32, y: f32| {
            let i = f.idx(x, y);
            f.tiles[i].open() && f.flags[i] & SOLID == 0 && f.room_at[i] >= 0 && f.door_at[i] < 0
                && f.ground_at(x, y) - f.ground_at(foot.0, foot.1) < crate::heights::CLIMB
                && f.ground_at(foot.0, foot.1) - f.ground_at(x, y) < crate::heights::CLIMB
                && f.things.iter().all(|other| other.gone || (other.x - x).hypotenuse(other.y - y) >= ROOM)
        };
        let sides = [out, (-out.1, out.0), (out.1, -out.0), (-out.0, -out.1)];
        for (u, v) in sides.into_iter().skip(1).chain([out]) {
            for reach in NEAR {
                let (x, y) = (foot.0 + u * reach, foot.1 + v * reach);
                if !open(x, y) || !crate::nav::clear(f, foot.0, foot.1, x, y, true) { continue; }
                let room = f.room_of(x, y) as usize;
                let t = self.floor.add_thing(ThingKind::Lever, x, y, room);
                (t.n, t.face) = (MARK, (-v).arctangent2(-u));
                return;
            }
        }
    }

    /// The shell needs a copy for a sale only if the player is close enough to work the handle on this step.
    pub fn near_hoist(&self) -> bool {
        self.ways.above && self.phase == Phase::Play && self.seats() == 1
            && self.floor.things.iter().any(|t| is_handle(t) && !t.gone
                && (self.player.x - t.x).hypotenuse(self.player.y - t.y) < USE_REACH + REACH_MARGIN)
    }

    fn hoist_offer(&self, t: &Thing) -> (String, Option<Work>) {
        let store = &self.player.craft.store;
        let (iron, wood) = (store.of(Stuff::Iron), store.of(Stuff::Wood));
        let hoist = self.home.hoist;
        if self.seats() != 1 { return ("The hoist takes a single keeper".into(), None); }
        if !self.has_arm(t.id) { return ("The hoist handle has broken".into(), None); }
        if hoist.number == u32::MAX { return ("The keeper's tally is full".into(), None); }
        // Standing uses the same freight service. A crouched delver may take the quote on the board.
        let quote = if self.player.motion.bend >= 0.5 { self.freight_quote() } else { None };
        if self.is_above() {
            if let Some(s) = hoist.parcel() {
                let name = s.row().name;
                if let Some(q) = quote {
                    if q.cargo != s { return ("That cargo is for ordinary freight. Stand to empty the basket.".into(), None); }
                    let pay = q.pay.row().name;
                    if store.room(s) < LOAD || store.room(q.pay) < q.earns {
                        return (format!("Commission waiting\nMake room for {LOAD} {name} and {} {pay}", q.earns), None);
                    }
                    return (format!("Complete freight commission\nTake {LOAD} {name} and {} {pay} for the haul", q.earns), Some(Work::Deliver(q)));
                }
                return if store.room(s) < LOAD { (format!("Parcel waiting\nMake room for {LOAD} {name}"), None) }
                    else { (format!("Take {LOAD} {name} from the hoist"), Some(Work::Take(s))) };
            }
            if hoist.ready() { return ("The cellar hoist\nThe basket is empty".into(), None); }
            return (format!("Restore the cellar hoist\n{iron}/{IRON} iron"), (iron >= IRON).then_some(Work::Restore));
        }
        if !hoist.ready() { return ("The cellar hoist\nMend the upper handle first".into(), None); }
        if hoist.parcel().is_some() { return ("The basket is still loaded above".into(), None); }
        if let Some(q) = quote {
            let (name, pay) = (q.cargo.row().name, q.pay.row().name);
            let paid = if q.cargo == Stuff::Wood { wood >= LOAD + FEE } else { iron >= LOAD && wood >= FEE };
            if !paid {
                let stock = if q.cargo == Stuff::Wood { format!("{wood}/{} wood including the lift", LOAD + FEE) }
                    else { format!("{iron}/{LOAD} iron and {wood}/{FEE} wood") };
                return (format!("Freight commission needs supplies\n{stock}"), None);
            }
            return (format!("Send {LOAD} {name} for the commission\nSpend {FEE} wood for the lift and earn {} {pay} above", q.earns), Some(Work::Send(q.cargo)));
        }
        let stuff = if iron >= LOAD && wood >= FEE { Stuff::Iron }
            else if wood >= LOAD + FEE { Stuff::Wood }
            else { return (format!("Send {LOAD} iron or wood up\nRequires {FEE} wood for the lift"), None); };
        (format!("Send {LOAD} {} up\nSpend {FEE} wood to raise it", stuff.row().name), Some(Work::Send(stuff)))
    }

    pub(crate) fn hoist_line(&self, t: &Thing) -> Option<(String, bool)> {
        if !self.ways.above || !self.home.road { return None; }
        let (line, work) = self.hoist_offer(t);
        Some((line, work.is_some()))
    }

    pub(crate) fn use_hoist(&mut self, t: &Thing) {
        if !self.ways.above || !self.home.road || t.gone { return; }
        let Some(work) = self.hoist_offer(t).1 else { return };
        let mut balances = [(Stuff::Iron, 0), (Stuff::Wood, 0)];
        for ((stuff, change), entry) in work.stock().into_iter().zip(&mut balances) {
            let store = &mut self.player.craft.store;
            let start = starting_store(&self.sim.checkpoint, stuff);
            if change < 0 { let paid = store.spend(stuff, (-change) as u16); debug_assert!(paid); }
            else { store.add(stuff, change as u16); }
            // Of what was won on this floor, only a deliberate delivery comes back with a floor restart.
            *entry = (stuff, (start as i32 + change).max(0).smaller(store.of(stuff) as i32) as u16);
        }
        let mut line = self.sim.checkpoint.split_whitespace().filter(|w| !w.starts_with("hoist=")
            && !w.starts_with("hoist_iron=") && !w.starts_with("hoist_wood=")).collect::<Vec<_>>().join(" ");
        self.home.hoist = Hoist { number: self.home.hoist.number + 1, parcel: match work { Work::Send(s) => Some(s), _ => None } };
        if !line.is_empty() {
            use std::fmt::Write;
            line += &self.home.hoist.words();
            for (s, n) in balances { let _ = write!(line, " {}={n}", balance(s)); }
            self.sim.checkpoint = line;
        }
        self.floor.things[t.id].state ^= 1;
        match work {
            Work::Restore => { self.emit(Ev::Buy, t.x, t.y, 0.); self.say("New iron pins take the weight. The hoist is ready."); }
            Work::Send(_) => {
                self.emit(Ev::Toll, t.x, t.y, 1.);
                self.noise(t.x, t.y, noise::CHIME, true);
                self.say("The bell rings. The parcel is waiting by the upper handle.");
            }
            Work::Take(_) => { self.emit(Ev::Buy, t.x, t.y, 0.); self.say("You empty the basket."); }
            Work::Deliver(q) => {
                self.emit(Ev::Buy, t.x, t.y, 0.);
                self.say(format!("Commission delivered. You take {LOAD} {} and {} {} for the haul.", q.cargo.row().name, q.earns, q.pay.row().name));
            }
        }
    }

    /// A receipt from this run or a later village ledger can update the basket without resetting the floor.
    pub(crate) fn mark_hoist(&mut self, hoist: Hoist) {
        self.home.hoist = if self.ways.above { hoist } else { Hoist::default() };
        let text = &self.sim.checkpoint;
        if text.is_empty() || get(text, "hoist").and_then(Hoist::read).unwrap_or_default() == self.home.hoist { return; }
        let mut line = text.split_whitespace().filter(|w| !w.starts_with("hoist=")).collect::<Vec<_>>().join(" ");
        line += &self.home.hoist.words();
        self.party_checkpoint(line);
    }

    /// Clearing the village discards the cargo receipt. What was already spent stays spent.
    pub fn forget_hoist(&mut self) { self.mark_hoist(Hoist::default()); }
}
