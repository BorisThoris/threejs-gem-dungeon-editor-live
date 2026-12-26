//! Where each thing lies in the satchel, so that a button keeps its meaning. `Player::items` is what is carried, in order;
//! `Player::gaps` marks the places among them that were emptied, and stay so until something new is put there.

use gem_matter::same::Alike;
use crate::data::Item;
use crate::state::Player;

impl Player {
    fn gap(&self, place: usize) -> bool { place < 32 && self.gaps >> place & 1 == 1 }
    fn index(&self, place: usize) -> Option<usize> { if self.gap(place) || place >= 32 + self.items.len() { return None; } let k = (0..place).filter(|p| !self.gap(*p)).count(); (k < self.items.len()).then_some(k) }
    /// The place of the `k`th thing carried.
    pub fn place(&self, k: usize) -> usize { (0..).filter(|p| !self.gap(*p)).nth(k).unwrap() }
    /// What lies in a place. The first four are the belt.
    pub fn at(&self, place: usize) -> Option<Item> { self.index(place).map(|k| self.items[k]) }
    /// The first place that holds one of these.
    pub fn find(&self, item: Item) -> Option<usize> { self.items.iter().position(|i| *i == item).map(|k| self.place(k)) }
    /// How many places there are to show.
    pub fn places(&self) -> usize { if self.items.is_empty() { self.slots } else { self.slots.larger(self.place(self.items.len() - 1) + 1) } }

    pub(crate) fn take_from(&mut self, place: usize) -> Option<Item> {
        let item = self.items.remove(self.index(place)?);
        if self.using.is_some_and(|u| !u.spent() && u.slot as usize == place) { self.using = None; }
        if place < 32 { self.gaps |= 1 << place; }
        self.tidy_gaps();
        Some(item)
    }
    /// Into the first empty place. Whether there is room is for whoever gives it to ask.
    pub(crate) fn put_in(&mut self, item: Item) {
        let place = (0..).find(|p| self.at(*p).is_none()).unwrap();
        let k = (0..place).filter(|p| !self.gap(*p)).count();
        self.items.insert(k, item);
        if place < 32 { self.gaps &= !(1 << place); }
    }
    /// Two places change what they hold; one of them may be empty.
    pub(crate) fn trade(&mut self, a: usize, b: usize) {
        let n = self.places();
        if a >= n || b >= n || a == b { return; }
        if self.using.is_some_and(|u| !u.spent() && [a, b].contains(&(u.slot as usize))) { self.using = None; }
        let mut all: Vec<Option<Item>> = (0..n).map(|p| self.at(p)).collect();
        all.swap(a, b);
        self.gaps = all.iter().enumerate().take(32).filter(|(_, i)| i.is_none()).fold(0, |g, (p, _)| g | 1 << p);
        self.items = all.into_iter().flatten().collect();
        self.tidy_gaps();
    }
    /// These in these places and nothing else, where there are so many places.
    pub(crate) fn carries(&mut self, all: impl Iterator<Item = (usize, Item)>, slots: usize) {
        self.using = None;
        let mut all: Vec<(usize, Item)> = all.collect();
        all.sort_by_key(|a| a.0);
        self.gaps = (0..32).filter(|p| all.iter().all(|a| a.0 != *p)).fold(0, |g, p| g | 1 << p);
        self.items = all.into_iter().map(|a| a.1).collect();
        self.slots = slots;
        self.tidy_gaps();
    }
    /// Past the last thing everything is empty anyway.
    pub(crate) fn tidy_gaps(&mut self) { let end = if self.items.is_empty() { 0 } else { self.place(self.items.len() - 1) }; if end < 32 { self.gaps &= (1 << end) - 1; } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    /// Four bombs, and a press of each button in turn: a stranger got two away, and then was told the belt was empty.
    #[test]
    fn a_button_keeps_its_meaning_until_something_new_is_put_there() {
        let mut w = World::lab(5);
        (w.player.items, w.player.slots) = (vec![Item::Bomb, Item::Bomb, Item::Snare, Item::Bomb, Item::Rattle], 8);
        let use_at = |w: &mut World, place| {
            assert_eq!(w.use_item(place), "");
            for _ in 0..crate::tuning::item_use::LIGHT.1 { w.step(&crate::Input::default()); }
        };
        w.mobs.clear();
        use_at(&mut w, 0);
        assert_eq!([0, 1, 2, 3, 4].map(|p| w.player.at(p)), [None, Some(Item::Bomb), Some(Item::Snare), Some(Item::Bomb), Some(Item::Rattle)]);
        assert!(!w.use_item(0).is_empty());
        for p in [1, 3] { use_at(&mut w, p); }
        assert_eq!((w.player.items.clone(), w.player.find(Item::Rattle)), (vec![Item::Snare, Item::Rattle], Some(4)));
        // What is new goes to the first empty place, and moves nothing.
        w.player.put_in(Item::Gloom);
        assert_eq!([0, 1, 2, 3, 4].map(|p| w.player.at(p)), [Some(Item::Gloom), None, Some(Item::Snare), None, Some(Item::Rattle)]);
        // By hand, into an empty place and onto a full one.
        w.swap(4, 1);
        w.swap(0, 2);
        assert_eq!([0, 1, 2, 3, 4].map(|p| w.player.at(p)), [Some(Item::Snare), Some(Item::Rattle), Some(Item::Gloom), None, None]);
        assert_eq!(w.player.gaps, 0);
    }

    #[test]
    fn a_save_keeps_the_places() {
        let mut w = World::new(7, crate::Delver::Vagrant);
        (w.player.items, w.player.gaps) = (vec![Item::Bomb, Item::Snare], 0b101);
        w.write_checkpoint();
        let p = World::resume(w.checkpoint()).unwrap().player;
        assert_eq!((p.at(0), p.at(1), p.at(2), p.at(3)), (None, Some(Item::Bomb), None, Some(Item::Snare)));
    }
}
