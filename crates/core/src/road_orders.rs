//! A record of which ways have brought a delver home, and what work is available on the road.

use gem_matter::Stuff;
use crate::{Ev, Phase, Records, World, land::Spot, map::Tile, tuning::hoist::IRON};

pub const ENTRANCES: [&str; 3] = ["Front stair", "Cave", "Cellar"];

impl Records {
    pub fn came_back_by(&self, stair: usize) -> bool {
        stair < ENTRANCES.len() && self.road_returns & (1 << stair) != 0
    }

    /// The change of floor belongs to the step just taken, including a return to a sleeping yard.
    pub fn note_road_return(&mut self, from: u32, w: &World) -> bool {
        let stair = w.ways.by as usize;
        if from == 0 || !w.is_above() || w.phase != Phase::Descend || !w.home.road || !w.ways.above
            || stair >= ENTRANCES.len() || self.came_back_by(stair) { return false; }
        self.road_returns |= 1 << stair;
        true
    }

    pub fn note_lake_break(&mut self, w: &World) -> bool {
        if self.lake_practice || !w.home.road || !w.is_above() || !w.floor.is_country() { return false; }
        let tile = w.floor.idx(w.player.x, w.player.y);
        if w.floor.room_at[tile] != Spot::Lake as i16
            || !w.events.iter().any(|e| e.kind == Ev::IceBreaks && tile == w.floor.idx(e.x, e.y)) { return false; }
        self.lake_practice = true;
        true
    }

    pub fn can_practise_ice(&self, w: &World) -> bool {
        self.lake_practice && w.home.road && w.ways.above && w.floor.is_country()
            && w.seats() == 1 && w.phase == Phase::Play
            && w.floor.tiles[w.floor.idx(w.player.x, w.player.y)] != Tile::Water
    }
}
pub enum Builder { Done, HasIron, OldCart, NeedIron }
pub enum Heist { NeedHoist, Send, Collect(Stuff) }

impl World {
    pub fn road_builder(&self) -> Builder {
        if self.home.hoist.ready() { Builder::Done }
        else if self.player.craft.store.of(Stuff::Iron) >= IRON { Builder::HasIron }
        else if self.floor.things.iter().any(|t| crate::worksite::is_cart(t) && !t.gone) { Builder::OldCart }
        else { Builder::NeedIron }
    }

    pub fn road_heist(&self) -> Heist {
        let hoist = self.home.hoist;
        if let Some(stuff) = hoist.parcel() { Heist::Collect(stuff) }
        else if hoist.ready() { Heist::Send }
        else { Heist::NeedHoist }
    }
}
