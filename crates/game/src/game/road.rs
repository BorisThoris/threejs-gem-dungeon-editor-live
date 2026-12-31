//! A sign is paid for once. A half-written picture from before the sale must never give back the wood.

use super::*;

pub(super) fn write_hoist(store: &Store, key: &str, w: &World) -> Option<String> {
    let exact = w.save_exact();
    if !exact.is_empty() && store.put(key, &exact) { return Some(exact); }
    let floor = w.checkpoint_now();
    (!floor.is_empty() && store.put(key, &floor)).then_some(floor)
}

impl Game {
    pub(super) fn keep_home(&mut self) {
        let Some(w) = &mut self.world else { return };
        if self.lab || !w.ways.above || w.home == self.home { return; }
        if w.home.road && !self.home.road {
            self.writes = None;
            let mut receipt = w.save_exact();
            if receipt.is_empty() || !self.store.put(&self.worlds.run(), &receipt) {
                receipt = w.checkpoint_now();
                if receipt.is_empty() || !self.store.put(&self.worlds.run(), &receipt) {
                    w.refund_road();
                    self.events.retain(|e| e.kind != Ev::Buy);
                    // The disk refusing a payment isn't an input a tape could play back.
                    self.tape = None;
                    self.ui.say("No room to save the signs. You keep the wood.");
                    return;
                }
                self.ui.say("Only the start of the floor fits. The signs are paid for.");
            }
            self.saved = receipt;
        }
        self.home = w.home.clone();
        if !self.store.put(&self.worlds.above(), &self.home.to_text()) && (self.home.road || self.home.hoist.ready()) {
            self.ui.say("The work is saved with this run. No room to write the village record.");
        }
    }

    /// What was done is forgotten, and with `village` what was built above too, with its people and its locker. The run that waits stays.
    pub(super) fn clear_records(&mut self, village: bool) {
        if village && !self.clear_village() { return; }
        // How much of the waiting run is in the count already is no record, and stays known.
        let left = Records { counted: self.records.counted, ..Records::default() };
        if !self.store.put("records", &if left.counted == 0 { String::new() } else { left.to_text() }) { self.ui.say("Could not clear all the records."); return; }
        self.records = left;
    }
    /// The title can clear the village while a run waits on disk. Strip its receipt too, or the next
    /// start would take it for an interrupted sale. Keep the rest of that run, including the debit.
    fn clear_village(&mut self) -> bool {
        if self.home.road || self.home.hoist.ready() {
            if let Some(mut w) = World::resume(&self.saved).filter(|w| w.home.road || w.home.hoist.ready()) {
                w.set_road(false);
                w.forget_hoist();
                let cleared = w.save_exact();
                if cleared.is_empty() || !self.store.put(&self.worlds.run(), &cleared) {
                    self.ui.say("Could not clear the village work from the saved run. Records kept.");
                    return false;
                }
                self.saved = cleared;
            }
            self.writes = None;
        }
        if !self.store.put(&self.worlds.above(), "") { self.ui.say("Could not clear the village. Records kept."); return false; }
        self.home = Default::default();
        if let Some(w) = &mut self.world { w.set_road(false); w.forget_hoist(); w.home = Default::default(); }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::hoist::is_handle;
    use gem_core::tuning::hoist::LOAD;
    use gem_matter::Stuff;

    fn hands(input: Input) -> Hands<'static> {
        Hands {
            input, look: (0., 0.), press: Press::default(), device: Device::Keyboard, ui: (640., 360.),
            to_ui: &|x, y, _| (x, y), key_name: &|_| String::new(),
        }
    }

    fn step(g: &mut Game, input: Input) { g.step(DT, &hands(input)); }

    fn crouch_at_the_handle(g: &mut Game) {
        g.frame(0., &hands(Input::default()));
        assert!(g.playing());
        let w = g.world.as_mut().unwrap();
        let t = w.floor.things.iter().find(|t| is_handle(t) && !t.gone).unwrap();
        let (dx, dy) = t.out();
        let (at, face) = ((t.x + dx * 0.9, t.y + dy * 0.9), (-dy).atan2(-dx));
        w.lab_stand(at.0, at.1);
        (w.player.face, g.view.yaw) = (face, face);
        step(g, Input { low: true, ..Default::default() });
        for _ in 0..24 { step(g, Input::default()); }
        assert_eq!(g.world.as_ref().unwrap().player.motion.bend, 1.);
    }

    #[test]
    fn a_freight_bonus_and_empty_basket_share_one_receipt() {
        for fallback in [false, true] {
            use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
            let all = Rc::new(RefCell::new(BTreeMap::new()));
            let shelf = |limit| Store::Small(all.clone(), limit);
            let old_home = "above1 road=1 hoist=2:wood";
            shelf(usize::MAX).put("above", old_home);
            let open = || Game::new(&gem_art::Atlas::load(), shelf(usize::MAX));
            let mut g = open();
            g.hub = true;
            g.start(Delver::ALL[0], Some(7));
            crouch_at_the_handle(&mut g);
            let before = g.store.get("run");
            let w = g.world.as_mut().unwrap();
            w.finish_ahead();
            g.writes = w.save_begins();
            assert!(g.writes.is_some());
            let limit = if fallback { w.checkpoint_now().len() + 256 } else { usize::MAX };

            g.store = shelf(1);
            step(&mut g, Input { use_: true, ..Default::default() });
            let w = g.world.as_ref().unwrap();
            assert_eq!(w.home.hoist.parcel(), Some(Stuff::Wood));
            assert_eq!((w.player.craft.store.of(Stuff::Wood), w.player.craft.store.of(Stuff::Iron)), (0, 0));
            assert_eq!(g.store.get("run"), before);
            assert!(g.ui.says("Everything stays where it was"));

            g.store = shelf(limit);
            step(&mut g, Input { use_: true, ..Default::default() });
            assert!(g.writes.is_none(), "an older picture cannot be published after the receipt");
            let receipt = g.store.get("run");
            assert_eq!(receipt.starts_with("gem1 "), fallback);
            let mut saved = World::resume(&receipt).unwrap();
            assert_eq!(saved.home.hoist.parcel(), None);
            assert_eq!((saved.player.craft.store.of(Stuff::Wood), saved.player.craft.store.of(Stuff::Iron)), (LOAD, 2));
            saved.finish_ahead();
            g.store.put("above", old_home);
            let mut back = open();
            assert_eq!(back.home.hoist.parcel(), None, "the newer run receipt repairs the stale village record");
            back.act(Action::Resume);
            back.held = 0.;
            crouch_at_the_handle(&mut back);
            step(&mut back, Input { use_: true, ..Default::default() });
            let w = back.world.as_ref().unwrap();
            assert_eq!(w.home.hoist.parcel(), None);
            assert_eq!((w.player.craft.store.of(Stuff::Wood), w.player.craft.store.of(Stuff::Iron)), (LOAD, 2));
        }
    }
}
