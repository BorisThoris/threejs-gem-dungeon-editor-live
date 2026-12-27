//! A first layer of reed armour. Orra puts one paid grain into each occupied place of the coat.

use crate::arsenal::outfit::REED;
use crate::gear::suit_with;
use crate::{Ev, World};
use gem_matter::{Figure, Stuff};
use std::sync::OnceLock;

const FIRST_PLATES: u32 = 48;
const FIGURE: Figure = Figure::Ironhand;

pub(crate) fn reed_weave_cost() -> u16 {
    static STOCK: OnceLock<u16> = OnceLock::new();
    *STOCK.get_or_init(|| suit_with(FIGURE, FIRST_PLATES).worn as u16)
}

impl World {
    pub(crate) fn reed_weave_line(&self) -> Option<(String, bool)> {
        if self.player.gear.plates.is_some() || self.player.motion.bend < 0.5 { return None; }
        let price = reed_weave_cost();
        let held = self.player.craft.store.of(Stuff::Leaf);
        Some((format!("Weave a Reed mantle\n{held}/{price} loose leaf from the Shore. Bring more later for wider cover."), held >= price))
    }

    pub(crate) fn weave_reed_mantle(&mut self, smith: usize) {
        if !self.reed_weave_line().is_some_and(|(_, ok)| ok) || !self.stock_used(Stuff::Leaf, reed_weave_cost()) { return; }
        self.player.gear.plates = Some((FIGURE, suit_with(FIGURE, FIRST_PLATES)));
        self.player.arms.lining = REED;
        self.player.clothe();
        self.home.folk[smith].dealt = true;
        self.write_checkpoint();
        self.emit(Ev::Whet, self.player.x, self.player.y, 0.);
        self.say("Orra weaves a light Reed mantle. Bring more cuttings for wider cover.");
    }
}
