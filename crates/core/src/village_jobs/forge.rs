//! Orra fits the first Watch plates to the chest. More iron can fill the rest of the same coat.

use crate::arsenal::outfit::{QUIET_WATCH, WATCH};
use crate::gear::{coat_material, suit};
use crate::tuning::gear::WATCH_PLATES;
use crate::{Ev, World};
use gem_matter::{Figure, Stuff, plan};

pub const FORGE_WATCH: u8 = 122;
const SMITH: usize = 0;

impl World {
    fn can_forge_watch(&self) -> Result<(), String> {
        self.at_village_job(SMITH)?;
        if self.player.gear.plates.is_some() { return Err("Lay down or store the armour you are wearing first.".into()); }
        if self.player.craft.store.of(Stuff::Iron) < WATCH_PLATES { return Err("Look for iron at the old cart and the foothill prospect.".into()); }
        Ok(())
    }

    pub(super) fn watch_forge_choice(&self) -> (u8, &'static str, String, String, bool) {
        let iron = self.player.craft.store.of(Stuff::Iron);
        let can = self.can_forge_watch();
        let note = can.as_ref().err().map_or("Starts with chest plates. Crouch at Orra with more iron to add coverage.", String::as_str);
        (FORGE_WATCH, "Specialist work", "Forge a Watch coat with Orra".into(), format!("{iron}/{WATCH_PLATES} loose iron. {note}"), can.is_ok())
    }

    pub(super) fn forge_watch(&mut self) {
        if let Err(why) = self.can_forge_watch() { return self.say(why); }
        let f = Figure::Ironhand;
        let mut coat = suit(f);
        let mut left = WATCH_PLATES;
        for (i, slot) in plan(f).slots.iter().enumerate().filter(|(_, s)| s.worn) {
            if left > 0 && coat_material(QUIET_WATCH, i) == Some(Stuff::Iron) { left -= 1; }
            else { coat.drop(slot, i); }
        }
        if left != 0 || !self.stock_used(Stuff::Iron, WATCH_PLATES) { return; }
        self.player.gear.plates = Some((f, coat));
        self.player.arms.lining = WATCH;
        self.player.clothe();
        self.home.folk[SMITH].dealt = true;
        self.write_checkpoint();
        self.emit(Ev::Whet, self.player.x, self.player.y, 0.);
        self.say("Orra fits the first plates of your Watch coat. Bring more iron to fill the gaps.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input};

    #[test]
    fn the_first_watch_plates_turn_a_blow_and_shed_what_was_paid() {
        let home = crate::home::Home { road: true, ..Default::default() };
        let mut w = World::above_as(7, Delver::Vagrant, 7, home, Default::default());
        w.sky.fix(Some(crate::sky::Weather { hour: 10.5, warm: 14., ..Default::default() }));
        w.lab_stand(61.5, 49.6);
        w.lab_store(Stuff::Iron, WATCH_PLATES);
        w.step(&Input { bench: FORGE_WATCH, ..Default::default() });
        assert!(w.player.gear.plates.is_some(), "{}", w.notice);
        assert_eq!(w.player.craft.store.of(Stuff::Iron), 0);
        let sheds = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Iron).count();
        let before = sheds(&w);
        assert_eq!(w.turned_aside(1, w.player.x + 1., w.player.y), 0);
        assert!(w.player.gear.plates.is_none());
        assert_eq!(sheds(&w) - before, usize::from(WATCH_PLATES));
        w.audit().unwrap();
    }
}
