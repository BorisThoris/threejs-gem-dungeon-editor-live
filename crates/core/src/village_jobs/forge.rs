//! Orra fits the first plates to a coat. More material can fill the gaps at the same anvil.

use crate::arsenal::outfit::{KILN, MIRROR, QUIET_WATCH, WATCH};
use crate::ether::Body;
use crate::gear::{coat_material, suit, suit_with};
use crate::tuning::gear::{KILN_FIRST_PLATES, KILN_TILES, MIRROR_FIRST_PLATES, MIRROR_SPARES, WATCH_PLATES};
use crate::{Ev, World};
use gem_matter::{Figure, Stuff, plan};
use std::sync::OnceLock;

pub const FORGE_WATCH: u8 = 122;
pub const FIT_KILN: u8 = 125;
pub const FIT_MIRROR: u8 = 126;
const SMITH: usize = 0;
const FIGURE: Figure = Figure::Ironhand;

fn kiln_stone() -> u16 {
    static COST: OnceLock<u16> = OnceLock::new();
    *COST.get_or_init(|| suit_with(FIGURE, KILN_FIRST_PLATES).worn as u16)
}

fn mirror_stone() -> u16 {
    static COST: OnceLock<u16> = OnceLock::new();
    *COST.get_or_init(|| suit_with(FIGURE, MIRROR_FIRST_PLATES).worn as u16)
}

impl World {
    fn can_fit_at_anvil(&self) -> Result<(), String> {
        self.at_village_job(SMITH)?;
        if self.player.gear.plates.is_some() { return Err("Lay down or store the armour you are wearing first.".into()); }
        Ok(())
    }

    fn can_forge_watch(&self) -> Result<(), String> {
        self.can_fit_at_anvil()?;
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
        let mut coat = suit(FIGURE);
        let mut left = WATCH_PLATES;
        for (i, slot) in plan(FIGURE).slots.iter().enumerate().filter(|(_, s)| s.worn) {
            if left > 0 && coat_material(QUIET_WATCH, i) == Some(Stuff::Iron) { left -= 1; }
            else { coat.drop(slot, i); }
        }
        if left != 0 || !self.stock_used(Stuff::Iron, WATCH_PLATES) { return; }
        self.fit_coat(WATCH, coat, "Orra fits the first plates of your Watch coat. Bring more iron to fill the gaps.");
    }

    fn can_fit_kiln(&self) -> Result<(), String> {
        self.can_fit_at_anvil()?;
        if self.player.craft.store.of(Stuff::Stone) < kiln_stone() { return Err("Gather stone chips from a yard statue or from below. Marek’s Quarry hand carries a maul.".into()); }
        Ok(())
    }

    pub(super) fn kiln_fit_choice(&self) -> (u8, &'static str, String, String, bool) {
        let (stone, cost) = (self.player.craft.store.of(Stuff::Stone), kiln_stone());
        let can = self.can_fit_kiln();
        let mut note = format!("{stone}/{cost} loose stone. ");
        match &can {
            Ok(()) => note.push_str(&format!("Bring {KILN_TILES} more stone to bed its tiles against burns.")),
            Err(why) => note.push_str(why),
        }
        (FIT_KILN, "Specialist work", "Fit a Kiln apron with Orra".into(), note, can.is_ok())
    }

    pub(super) fn fit_kiln(&mut self) {
        if let Err(why) = self.can_fit_kiln() { return self.say(why); }
        if !self.stock_used(Stuff::Stone, kiln_stone()) { return; }
        self.fit_coat(KILN, suit_with(FIGURE, KILN_FIRST_PLATES), "Orra fits a Kiln apron. Ask her to bed its tiles against burns.");
    }

    fn can_fit_mirror(&self) -> Result<(), String> {
        self.can_fit_at_anvil()?;
        if self.player.craft.store.of(Stuff::Lightstone) < mirror_stone() {
            return Err("Follow Ilse’s cave mark for loose light stone, or bring some from below.".into());
        }
        Ok(())
    }

    pub(super) fn mirror_fit_choice(&self) -> (u8, &'static str, String, String, bool) {
        let (carried, cost) = (self.player.craft.store.of(Stuff::Lightstone), mirror_stone());
        let can = self.can_fit_mirror();
        let note = can.as_ref().err().cloned().unwrap_or_else(|| format!("Bring {MIRROR_SPARES} more light stone to harden the plates in water. The hard face chips faster."));
        (FIT_MIRROR, "Specialist work", "Fit a Mirror harness with Orra".into(), format!("{carried}/{cost} light stone. {note}"), can.is_ok())
    }

    pub(super) fn fit_mirror(&mut self) {
        if let Err(why) = self.can_fit_mirror() { return self.say(why); }
        if !self.stock_used(Stuff::Lightstone, mirror_stone()) { return; }
        self.fit_coat(MIRROR, suit_with(FIGURE, MIRROR_FIRST_PLATES), "Orra fits a Mirror harness. Ask her to harden its face in water.");
    }

    fn fit_coat(&mut self, lining: u8, coat: Body, line: &'static str) {
        self.player.gear.plates = Some((FIGURE, coat));
        self.player.arms.lining = lining;
        self.player.clothe();
        self.home.folk[SMITH].dealt = true;
        self.write_checkpoint();
        self.emit(Ev::Whet, self.player.x, self.player.y, 0.);
        self.say(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input};

    #[test]
    fn orra_fits_and_beds_a_kiln_apron_from_the_yard_statue() {
        use crate::map::{MobKind, ThingKind};
        use crate::wounds::{Ail, Bites};
        use gem_matter::same::Same;
        let home = crate::home::Home { road: true, ..Default::default() };
        let mut w = World::above_as(7, Delver::Vagrant, 7, home, Default::default());
        w.sky.fix(Some(crate::sky::Weather { hour: 10.5, warm: 14., ..Default::default() }));
        let stone = |w: &World| w.player.craft.store.of(Stuff::Stone);
        let fit = |w: &mut World| w.step(&Input { bench: FIT_KILN, ..Default::default() });
        let coat = |w: &World| w.player.gear.plates.as_ref().unwrap().1.clone();
        let cost = kiln_stone();
        w.lab_stand(61.5, 49.6);
        fit(&mut w);
        assert!(w.player.gear.plates.is_none() && w.notice.contains("yard statue"), "{}", w.notice);
        assert_eq!(stone(&w), 0);

        let (x, y) = w.floor.fitting_stand();
        w.lab_stand(x + 1.6, y);
        w.step(&Input { bench: 28, ..Default::default() });
        assert_eq!(w.player.weapon, crate::Weapon::Maul);
        let statue = w.floor.things.iter().find(|t| t.kind == ThingKind::Statue && t.x < 52.).unwrap();
        let (x, y) = (statue.x, statue.y);
        w.lab_stand(x + 1.25, y);
        let aim = Input { aim: Some(std::f32::consts::PI), pitch: -0.2, ..Default::default() };
        let mut blows = 0;
        for _ in 0..12 {
            if stone(&w) >= cost + KILN_TILES + 1 { break; }
            w.step(&Input { attack: true, ..aim });
            blows += 1;
            for _ in 0..65 { w.step(&aim); }
        }
        let gathered = stone(&w);
        assert!(gathered >= cost + KILN_TILES + 1, "{gathered} stone from {blows} blows, need fit {cost} and bedding {KILN_TILES}; {}", w.notice);

        w.lab_stand(61.5, 49.6);
        assert!(w.kiln_fit_choice().4, "{:?}", w.kiln_fit_choice());
        fit(&mut w);
        assert!(w.player.gear.plates.is_some() && w.player.arms.lining == KILN, "{}", w.notice);
        assert_eq!(stone(&w), gathered - cost);
        let first = coat(&w);
        assert_eq!((first.plated, first.worn), (KILN_FIRST_PLATES, u32::from(cost)));
        assert!(first.skin.iter().filter(|s| s.held).all(|s| s.stuff == Stuff::Stone));
        fit(&mut w);
        assert_eq!(stone(&w), gathered - cost);
        assert_eq!(coat(&w).skin, first.skin);
        let mut plain = World::resume(&w.checkpoint_now()).expect("the fitted coat is on the checkpoint");
        assert_eq!(stone(&plain), gathered - cost);
        assert_eq!(coat(&plain).skin, first.skin);

        let smith = w.mobs.iter().find(|m| m.kind == MobKind::Smith && !m.gone).unwrap();
        let aim = Some((smith.y - w.player.y).arctangent2(smith.x - w.player.x));
        let ask = |w: &mut World| {
            w.step(&Input { aim, ..Default::default() });
            w.step(&Input { aim, use_: true, ..Default::default() });
        };
        ask(&mut w);
        ask(&mut w);
        assert_eq!(w.player.gear.armour_name(), Some("Seated Kiln apron"), "{}", w.notice);
        assert_eq!(stone(&w), gathered - cost - KILN_TILES);
        let seated = coat(&w);
        assert_eq!(seated.skin, first.skin);
        assert!(seated.finish.any() && seated.finish.fits(FIGURE, &seated));

        let mut repair = w.clone();
        let plan = plan(FIGURE);
        let body = &mut repair.player.gear.plates.as_mut().unwrap().1;
        let nick = plan.slots.iter().enumerate().find(|&(i, slot)| slot.plate() && body.finish.has(i)).unwrap().0;
        body.drop(&plan.slots[nick], nick);
        assert_eq!(body.worn, seated.worn - 1);
        let stock = stone(&repair);
        repair.step(&Input { aim, low: true, ..Default::default() });
        for _ in 0..24 { repair.step(&Input { aim, ..Default::default() }); }
        ask(&mut repair);
        assert!(repair.notice.contains("Orra patches the Kiln apron"), "{}", repair.notice);
        let patched = coat(&repair);
        assert_eq!(patched.worn, seated.worn - 1 + u32::from(stock - stone(&repair)));
        assert!(patched.worn >= seated.worn && !patched.finish.has(nick));
        assert!(patched.finish.fits(FIGURE, &patched));
        repair.finish_ahead();
        let repair = World::resume(&repair.save_exact()).unwrap();
        assert_eq!(coat(&repair).skin, patched.skin);
        assert_eq!(coat(&repair).finish, patched.finish);

        w.finish_ahead();
        let mut protected = World::resume(&w.save_exact()).unwrap();
        assert_eq!(coat(&protected).finish, seated.finish);
        for delver in [&mut protected, &mut plain] {
            delver.lab_under();
            delver.mobs.clear();
            delver.set_bites(Bites::Full);
            let (x, y) = delver.floor.start;
            for _ in 0..300 {
                if delver.phase == crate::Phase::Play { break; }
                delver.step(&Input::default());
            }
            assert_eq!(delver.phase, crate::Phase::Play);
            delver.lab_stand(x, y);
            delver.player.safe_until = delver.time;
            delver.lab_light(x, y);
            for _ in 0..18 { delver.step(&Input::default()); }
        }
        let bare = plain.player.wounds.of(Ail::Burn);
        let guarded = protected.player.wounds.of(Ail::Burn);
        assert!(guarded > 0. && guarded <= 0.9 * bare, "same fire: {bare:.3} on plain stone, {guarded:.3} with seated tiles");
        plain.finish_ahead();
        protected.lab_up();
        assert_eq!(protected.player.gear.armour_name(), Some("Seated Kiln apron"));
        protected.audit().unwrap();
        protected.finish_ahead();
        println!("Seed 7: {blows} blows yielded {gathered} stone. The fit cost {cost}, bedding took {KILN_TILES}. The same fire gave {bare:.3} burn plain and {guarded:.3} seated.");
    }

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
