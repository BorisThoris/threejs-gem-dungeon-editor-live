//! Leave the whole run on the other side of the door. Practice owns no save slot, records, inspector or tape.
use super::*;
use gem_matter::Stuff;

impl Game {
    pub(super) fn visit_yard(&mut self) {
        if let Some(run) = self.waiting.take() {
            *self = *run;
            self.events.clear();
            self.asks.clear();
            self.asks.push(Ask::Settings);
            return;
        }
        // The others would go on without them.
        #[cfg(not(target_arch = "wasm32"))]
        if self.party.is_some() { return; }
        let Some(run) = self.world.as_ref().filter(|w| !self.lab && w.phase == Phase::Play && (w.outfitter() || self.records.can_practise_ice(w))) else { return };
        let mut w = World::lab(run.seed);
        w.lab_counterweight();
        w.floor.comes_after(&run.floor);
        w.lab_lamp((11.5, 6.5), (11.5, 2.1));
        w.lab_pour(Stuff::Water, 9.5, 7.5);
        for s in [Stuff::Wood, Stuff::Stone, Stuff::Iron, Stuff::Gem] { w.lab_store(s, 240); }
        let p = &mut w.player;
        p.weapons = Weapon::ALL.iter().copied().filter(|a| *a != Weapon::Found).collect();
        p.weapon = Weapon::Staff;
        for &a in &p.weapons {
            let seed = run.seed.wrapping_add((a as u32 + 1).wrapping_mul(0x9e37_79b9));
            p.loot.put(a, gem_core::make::Make::roll(seed, 6, a));
        }
        p.loot.offer = Some((Weapon::Staff, gem_core::make::Make::roll(run.seed ^ 0x7f4a_7c15, 9, Weapon::Staff)));
        p.craft.spell.first = gem_core::powers::Verb::Draw;
        p.craft.spell.then = Some(gem_core::powers::Verb::Set);
        p.arms.arrows = 12;
        p.arms.stone = true;
        p.arms.bulbs = [3; 3];
        p.kits = 3;
        p.gems = 5;
        p.ether = 80.;
        let mut trial = Game::from_ui(self.ui.for_practice(), Store::Nowhere);
        trial.settings = self.settings.clone();
        trial.lab_with(w);
        trial.ui.say("Aim at the spill and attack to draw water and freeze it. Pause to return.");
        let run = std::mem::replace(self, trial);
        self.waiting = Some(Box::new(run));
    }
}
