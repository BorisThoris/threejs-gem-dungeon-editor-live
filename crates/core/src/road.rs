//! Both lamps serve the same road. The signs belong to the village, the wood to the traveller.

use crate::{Ev, World, map::Thing, tuning::road::WOOD};
use gem_matter::Stuff;

impl World {
    fn on_the_road(&self) -> bool { self.ways.above && self.floor.is_country() && self.seats() == 1 }

    pub(crate) fn road_line(&self, post: &Thing) -> Option<(String, bool)> {
        if !self.on_the_road() { return None; }
        if self.home.road { return Some(self.shutter_line(post)); }
        let n = self.player.craft.store.of(Stuff::Wood);
        Some(if n < WOOD { (format!("Signs for the cave and cellar\n{n}/{WOOD} wood. Try the yard crates"), false) }
            else { (format!("Mark cave and cellar on the map\nSpend {WOOD} wood for both signs"), true) })
    }

    pub(crate) fn mark_road(&mut self, i: usize) {
        if !self.on_the_road() { return; }
        if self.home.road { return self.turn_shutter(i); }
        if !self.player.craft.store.spend(Stuff::Wood, WOOD) { return; }
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        self.set_road(true);
        self.stands_worksite();
        self.emit(Ev::Buy, x, y, 0.);
        self.say("Both signs are up. The cave and cellar are on your map.");
    }

    /// The shell could not put the payment on disk. This is called in the same frame as the purchase.
    pub fn refund_road(&mut self) {
        if !self.home.road { return; }
        self.set_road(false);
        self.withdraw_worksite();
        self.player.craft.store.add(Stuff::Wood, WOOD);
        self.say("No room to save the signs. You keep the wood.");
    }
}
