//! A sign is paid for once. A half-written picture from before the sale must never give back the wood.

use super::*;

pub(super) fn write_hoist(store: &Store, w: &World) -> Option<String> {
    let exact = w.save_exact();
    if !exact.is_empty() && store.put("run", &exact) { return Some(exact); }
    let floor = w.checkpoint_now();
    (!floor.is_empty() && store.put("run", &floor)).then_some(floor)
}

impl Game {
    pub(super) fn keep_home(&mut self) {
        let Some(w) = &mut self.world else { return };
        if self.lab || !w.ways.above || w.home == self.home { return; }
        if w.home.road && !self.home.road {
            self.writes = None;
            let mut receipt = w.save_exact();
            if receipt.is_empty() || !self.store.put("run", &receipt) {
                receipt = w.checkpoint_now();
                if receipt.is_empty() || !self.store.put("run", &receipt) {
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
        if !self.store.put("above", &self.home.to_text()) && (self.home.road || self.home.hoist.ready()) {
            self.ui.say("The work is saved with this run. No room to write the village record.");
        }
    }

    /// The title can clear records while a run waits on disk. Strip its receipt too, or the next
    /// start would take it for an interrupted sale. Keep the rest of that run, including the debit.
    pub(super) fn clear_records(&mut self) {
        if self.home.road || self.home.hoist.ready() {
            if let Some(mut w) = World::resume(&self.saved).filter(|w| w.home.road || w.home.hoist.ready()) {
                w.set_road(false);
                w.forget_hoist();
                let cleared = w.save_exact();
                if cleared.is_empty() || !self.store.put("run", &cleared) {
                    self.ui.say("Could not clear the village work from the saved run. Records kept.");
                    return;
                }
                self.saved = cleared;
            }
            self.writes = None;
        }
        if !self.store.put("above", "") || !self.store.put("records", "") {
            self.ui.say("Could not clear all the records.");
            return;
        }
        self.records = Records::default();
        self.home = Default::default();
        if let Some(w) = &mut self.world { w.set_road(false); w.forget_hoist(); w.home = Default::default(); }
    }
}
