//! Bram turns supplies for the road into spare iron fittings. His work station holds one order at a time.

use crate::tuning::village_jobs::{SUPPLY_IRON, SUPPLY_LEAF, SUPPLY_WOOD, WORK_TICKS};
use crate::{Ev, Mob, World, folk::PEOPLE};
use gem_matter::Stuff;

pub const DELIVER_SUPPLIES: u8 = 123;
pub const COLLECT_SUPPLIES: u8 = 124;
pub(super) const BRAM: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Supply { #[default] Timber, TimberPaid, Reeds, ReedsPaid }

impl Supply {
    pub(super) fn active(self) -> bool { matches!(self, Self::TimberPaid | Self::ReedsPaid) }
    pub(super) fn words(self) -> Option<&'static str> {
        match self { Self::Timber => None, Self::TimberPaid => Some("wood-paid"), Self::Reeds => Some("leaf"), Self::ReedsPaid => Some("leaf-paid") }
    }
    pub(super) fn read(word: &str) -> Option<Self> {
        Some(match word { "wood-paid" => Self::TimberPaid, "leaf" => Self::Reeds, "leaf-paid" => Self::ReedsPaid, _ => return None })
    }
    fn quote(self) -> (Stuff, u16) {
        match self { Self::Timber | Self::TimberPaid => (Stuff::Wood, SUPPLY_WOOD), Self::Reeds | Self::ReedsPaid => (Stuff::Leaf, SUPPLY_LEAF) }
    }
}

impl World {
    fn supply_work(&self, collect: bool) -> Result<(), String> {
        let order = self.jobs.orders[BRAM];
        let supply = self.jobs.supplies;
        if collect {
            if !supply.active() || order.left != Some(0) { return Err("Bram has no building payment ready.".into()); }
            self.at_village_job(BRAM)?;
            if self.player.craft.store.room(Stuff::Iron) < SUPPLY_IRON { return Err(format!("Make room for {SUPPLY_IRON} iron.")); }
        } else {
            if order.left.is_some() { return Err("Bram already has an order at his station.".into()); }
            if order.number == u32::MAX { return Err("There is no room in the order book.".into()); }
            self.at_village_job(BRAM)?;
            let (stuff, price) = supply.quote();
            let held = self.player.craft.store.of(stuff);
            if held < price { return Err(format!("Bring {} more {}.", price - held, stuff.row().name)); }
        }
        Ok(())
    }

    pub(super) fn supply_choice(&self) -> (u8, &'static str, String, String, bool) {
        let supply = self.jobs.supplies;
        let (stuff, price) = supply.quote();
        let name = stuff.row().name;
        let (id, name, note, ok) = match self.jobs.orders[BRAM].left.filter(|_| supply.active()) {
            Some(left) if left > 0 => (COLLECT_SUPPLIES, "Bram is sorting your payment".into(), self.village_wait(BRAM, left), false),
            Some(_) => {
                let can = self.supply_work(true);
                let note = can.as_ref().err().map_or("Ready. Bram has your iron at his station.", String::as_str);
                (COLLECT_SUPPLIES, format!("Collect {SUPPLY_IRON} iron from Bram"), note.into(), can.is_ok())
            }
            None => {
                let can = self.supply_work(false);
                let held = self.player.craft.store.of(stuff);
                let why = can.as_ref().err().map_or("Come back to collect the iron when Bram has sorted the fittings.", String::as_str);
                (DELIVER_SUPPLIES, format!("Deliver {name} for the road"), format!("{held}/{price} loose {name} for {SUPPLY_IRON} iron. {why}"), can.is_ok())
            }
        };
        (id, "Specialist work", name, note, ok)
    }

    pub(crate) fn bram_takes_supplies(&self, m: &Mob) -> bool {
        m.kind == PEOPLE[BRAM].kind
            && (self.jobs.supplies.active() || self.jobs.orders[BRAM].left.is_none())
            && self.at_village_job(BRAM).is_ok()
    }

    pub(crate) fn bram_supplies_offer(&self) -> (String, bool) {
        let (_, _, title, note, ok) = self.supply_choice();
        (format!("{title}\n{note}"), ok)
    }

    pub(crate) fn trade_road_supplies(&mut self) {
        self.work_supplies(self.jobs.supplies.active());
    }

    pub fn road_supplies_note(&self, show_offer: bool) -> Option<String> {
        if !self.village_jobs_here() || !show_offer && !self.jobs.supplies.active() { return None; }
        let (stuff, price) = self.jobs.supplies.quote();
        let name = stuff.row().name;
        let order = self.jobs.orders[BRAM];
        Some(match order.left {
            Some(_) if !self.jobs.supplies.active() => "Clear Bram’s Rattle order to deliver supplies for the road.".into(),
            Some(0) if self.player.craft.store.room(Stuff::Iron) < SUPPLY_IRON => format!("Builder payment ready. Make room for {SUPPLY_IRON} iron."),
            Some(0) => format!("Crouch and Use at Bram’s station to collect {SUPPLY_IRON} iron."),
            Some(left) => self.village_wait(BRAM, left),
            None => format!("Bring Bram {price} {name} for {SUPPLY_IRON} iron. Crouch and Use at his station."),
        })
    }

    pub(super) fn work_supplies(&mut self, collect: bool) {
        if let Err(why) = self.supply_work(collect) { return self.say(why); }
        let supply = self.jobs.supplies;
        let words = if collect {
            self.player.craft.store.add(Stuff::Iron, SUPPLY_IRON);
            self.jobs.orders[BRAM].left = None;
            self.jobs.supplies = if supply == Supply::TimberPaid { Supply::Reeds } else { Supply::Timber };
            format!("Bram gives you {SUPPLY_IRON} iron in spare lamp fittings.")
        } else {
            let (stuff, price) = supply.quote();
            if !self.stock_used(stuff, price) { return; }
            let order = &mut self.jobs.orders[BRAM];
            order.number += 1;
            order.left = Some(WORK_TICKS);
            self.jobs.supplies = if supply == Supply::Timber { Supply::TimberPaid } else { Supply::ReedsPaid };
            format!("Bram takes {price} {} for the road. Come back for your iron.", stuff.row().name)
        };
        self.write_checkpoint();
        self.emit(Ev::Buy, self.player.x, self.player.y, 0.);
        self.say(words);
    }
}
