//! Both lamps serve the same road. The signs belong to the village, the wood to the traveller.

use crate::{Ev, Phase, World, map::{Thing, ThingKind}, tuning::road::WOOD};
use gem_matter::{Stuff, same::{Alike, Same}};

/// A hosted yard belongs to its founding body in seat zero. A new body in that seat cannot inherit it.
/// This follows the party's world, including when another machine takes over the session.
#[derive(Clone, Copy)]
pub(crate) struct RoadWork { pub wood: u16, pub founder: bool, pub finished_at: Option<u32> }
crate::pack::pack!(RoadWork { wood, founder, finished_at });

impl World {
    /// Begin a hosted expedition. Its material and projects live with the room.
    pub fn shared_yard(seed: u32, delver: crate::Delver) -> World {
        let mut w = World::above(seed, delver);
        w.party.road_work = Some(RoadWork { wood: 0, founder: true, finished_at: None });
        w
    }

    /// Somebody has come into a yard that was one traveller's. What is left to do on its road is everybody's now.
    pub(crate) fn shares_road(&mut self) {
        if !self.has_courtyard() || self.party.road_work.is_some() { return; }
        self.party.road_work = Some(RoadWork { wood: if self.home.road { WOOD } else { 0 }, founder: true, finished_at: None });
    }

    fn on_the_road(&self) -> bool { self.ways.above && self.floor.is_country() && (self.party.road_work.is_some() || self.seats() == 1) }
    fn tends_road(&self, work: RoadWork) -> bool { work.founder && self.seated() == 0 }

    /// The nearest standing lamp where a traveller carrying wood can pay for signs.
    pub fn lamp_for_signs(&self) -> Option<&Thing> {
        if self.phase != Phase::Play || self.home.road || self.player.craft.store.of(Stuff::Wood) == 0 || !self.on_the_road() { return None; }
        let p = &self.player;
        let distance = |t: &Thing| { let (dx, dy) = (t.x - p.x, t.y - p.y); dx * dx + dy * dy };
        self.floor.things.iter().filter(|t| t.kind == ThingKind::Lamppost && !t.gone)
            .min_by(|a, b| distance(a).against(&distance(b)))
    }

    pub(crate) fn road_line(&self, post: &Thing) -> Option<(String, bool)> {
        if !self.on_the_road() { return None; }
        if let Some(work) = self.party.road_work {
            if self.home.road {
                return Some(if self.tends_road(work) { self.shutter_line(post) } else { ("The signs are up. The founder tends the shutter".into(), false) });
            }
            let n = self.player.craft.store.of(Stuff::Wood).smaller(WOOD - work.wood);
            let choice = if n > 0 { format!("Give {n} wood") } else { "Try the yard crates".into() };
            return Some((format!("Shared signs: {}/{WOOD} wood\n{choice}", work.wood), n > 0));
        }
        if self.home.road { return Some(self.shutter_line(post)); }
        let n = self.player.craft.store.of(Stuff::Wood);
        Some(if n < WOOD { (format!("Signs for the cave and cellar\n{n}/{WOOD} wood. Try the yard crates"), false) }
            else { (format!("Mark cave and cellar on the map\nSpend {WOOD} wood for both signs"), true) })
    }

    pub(crate) fn mark_road(&mut self, i: usize) {
        if !self.on_the_road() { return; }
        if let Some(mut work) = self.party.road_work {
            if self.home.road {
                if self.tends_road(work) && work.finished_at != Some(self.time.to_bits()) { self.turn_shutter(i); }
                return;
            }
            let n = self.player.craft.store.of(Stuff::Wood).smaller(WOOD - work.wood);
            if n == 0 || !self.player.craft.store.spend(Stuff::Wood, n) { return; }
            work.wood += n;
            let ready = work.wood == WOOD;
            if ready { work.finished_at = Some(self.time.to_bits()); }
            self.party.road_work = Some(work);
            if ready { self.raises_road(i); } else { self.say(format!("You give {n} wood. The signs have {}/{WOOD}.", work.wood)); }
            return;
        }
        if self.home.road { return self.turn_shutter(i); }
        if !self.player.craft.store.spend(Stuff::Wood, WOOD) { return; }
        self.raises_road(i);
    }

    fn raises_road(&mut self, i: usize) {
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        self.set_road(true);
        self.stands_worksite();
        self.stands_windfall();
        self.emit(Ev::Buy, x, y, 0.);
        self.say("Both signs are up. The cave and cellar are on your map.");
    }

    /// The shell could not put the payment on disk. This is called in the same frame as the purchase.
    pub fn refund_road(&mut self) {
        if !self.home.road { return; }
        self.set_road(false);
        self.withdraw_worksite();
        self.withdraw_windfall();
        self.player.craft.store.add(Stuff::Wood, WOOD);
        self.say("No room to save the signs. You keep the wood.");
    }
}
