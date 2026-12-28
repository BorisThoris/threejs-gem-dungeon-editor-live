//! Fittings travel on the weapon. A loose clapper goes into the satchel and is spent like any other rattle.
use gem_matter::same::Same;
use super::{Gear, Weapon, World, Ev, Stuff, Figure};
use crate::{Item, map::ThingKind, snaps::Broke, tuning::noise};
use Weapon::{Greatsword, Knife, Maul};
use Fitting::*;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum Fitting { #[default] Bare, Clapper, Shoe, Shears, Caught, Tollman, Slid, Jammed }
crate::pack::pack_enum!(Fitting { Bare, Clapper, Shoe, Shears, Caught, Tollman, Slid, Jammed });

struct Work { fit: Fitting, on: Weapon, name: &'static str, cost: u16, does: &'static str }
const WORK: [Work; 4] = [
    Work { fit: Clapper, on: Maul, name: "Sexton’s Key", cost: 36, does: "Rings on impact. Pull the clapper for a rattle." },
    Work { fit: Shoe, on: Maul, name: "Quarryman’s shoe", cost: 48, does: "Wider purchase on rubble. Slower to recover." },
    Work { fit: Shears, on: Knife, name: "Widow’s Shears", cost: 24, does: "Catch a floor chain. Strike it again to snip." },
    Work { fit: Tollman, on: Greatsword, name: "The Tollman", cost: 40, does: "A block slides the weight back. Faster, lighter blows." },
];
impl Fitting {
    pub(crate) fn attachment(self) -> Option<(Figure, bool)> {
        Some(match self {
            Bare => return None,
            Clapper => (Figure::Clapper, false),
            Shoe => (Figure::IronShoe, false),
            Shears | Caught => (Figure::Shears, self == Caught),
            Tollman | Slid | Jammed => (Figure::Rail, self != Tollman),
        })
    }

    fn kind(self) -> Self { match self { Caught => Shears, Slid | Jammed => Tollman, _ => self } }
    fn work(self) -> Option<&'static Work> { WORK.iter().find(|r| r.fit == self.kind()) }
    pub(crate) fn sane(self, w: Weapon, broke: Broke) -> bool { self.work().is_none_or(|r| r.on == w && broke == Broke::No) }
    pub(crate) fn read(w: Weapon, v: Option<&str>) -> Self {
        let fit = match v { Some("1") => Clapper, Some("2") => Shoe, Some("3") => Shears, Some("4") => Caught, Some("5") => Tollman, Some("6") => Slid, Some("7") => Jammed, _ => Bare };
        if fit.work().is_some_and(|r| r.on == w) { fit } else { Bare }
    }
}

impl Gear {
    fn fitting(&self, w: Weapon) -> Fitting { self.fittings[w as usize] }
    pub(crate) fn fitting_mass(&self) -> f32 {
        self.fittings.iter().filter_map(|fit| fit.work()).map(|r| r.cost as f32 * Stuff::Iron.weighs()).sum()
    }
    pub(crate) fn fittings_sane(&self) -> bool {
        self.fittings.iter().zip(Weapon::ALL).all(|(fit, &w)| fit.sane(w, self.blades[w as usize].broke))
    }
    pub(crate) fn fittings_left(&mut self, text: &str) {
        for (&w, entry) in Weapon::ALL.iter().zip(text.split(',')) {
            let now = Fitting::read(w, entry.split(':').nth(2));
            if now.kind() != self.fitting(w).kind() { self.fittings[w as usize] = Bare; }
            else if now == Jammed { self.fittings[w as usize] = Jammed; }
        }
    }
    pub fn attachment(&self, w: Weapon) -> Option<(Figure, bool)> { self.fitting(w).attachment() }
    pub(crate) fn leverage(&self, w: Weapon) -> f32 {
        match self.fitting(w) { Clapper => 1.15, Shoe => 1.22, Tollman => 1.18, Slid | Jammed => 0.75, Shears | Caught => 1.12, Bare => 1. }
    }
    pub(crate) fn purchase_reach(&self, w: Weapon) -> f32 { if self.fitting(w) == Shoe { 0.25 } else { 0. } }
    pub(crate) fn recovery(&self, w: Weapon) -> f32 { match self.fitting(w) { Slid | Jammed => 0.75, Shoe => 1.15, _ => 1. } }
    pub(crate) fn crossguard(&mut self) {
        if self.fitting(Greatsword) == Tollman { self.fittings[Greatsword as usize] = Slid; }
    }
}
impl World {
    pub(crate) fn fitting_choices(&self, rows: &mut Vec<(u8, &'static str, String, String, bool)>, shop: bool) {
        let p = &self.player;
        let w = p.weapon;
        let fit = p.gear.fitting(w);
        let held = p.craft.store.of(Stuff::Iron);
        if let Some(r) = fit.work() {
            if fit == Clapper { rows.push((69, "Gear", "Pull the clapper".into(), "Put the rattle in your satchel. The maul falls quiet.".into(), true)); }
            if matches!(fit, Slid | Jammed) { rows.push((70, "Gear", "Reset the Tollman".into(), if fit == Jammed { "Bent rail. Straighten at the counter for 8 iron." } else { "Slide the weight forward for leverage." }.into(), fit == Slid || shop && held >= 8)); }
            rows.push((71, "Gear", format!("Remove {}", r.name), format!("At the counter. Salvage {} iron.", r.cost / 2), shop));
            return;
        }
        for (i, r) in WORK.iter().enumerate().filter(|(_, r)| r.on == w) {
            rows.push((65 + i as u8, "Gear", r.name.into(), format!("{}  {held}/{} iron at the counter.", r.does, r.cost), shop && held >= r.cost && p.gear.blades[w as usize].broke == Broke::No));
        }
    }
    pub(crate) fn work_fitting(&mut self, n: u8, shop: bool) {
        let w = self.player.weapon;
        let fit = self.player.gear.fitting(w);
        let next = match n {
            65..=68 => {
                let r = &WORK[(n - 65) as usize];
                if !shop || r.on != w || fit != Bare || self.player.gear.blades[w as usize].broke != Broke::No || !self.stock_used(Stuff::Iron, r.cost) { return self.say("Take the whole weapon and the iron to the counter."); }
                self.say(r.name);
                r.fit
            }
            69 if fit == Clapper => { self.give(Item::Rattle); self.say("The clapper comes away. The hammer is quiet."); Bare }
            70 if fit == Slid || fit == Jammed && shop && self.stock_used(Stuff::Iron, 8) => { self.say("The weight slides forward."); Tollman }
            71 if shop && fit != Bare => {
                let n = fit.work().unwrap().cost / 2;
                let spare = n.saturating_sub(self.player.craft.store.room(Stuff::Iron));
                self.player.craft.store.add(Stuff::Iron, n);
                self.edge_dust(Stuff::Iron, spare, self.player.x, self.player.y, self.player.face);
                self.say("The fitting comes off as scrap.");
                Bare
            }
            _ => return self.say("The fitting stays where it is."),
        };
        self.player.gear.fittings[w as usize] = next;
        self.emit(Ev::Whet, self.player.x, self.player.y, 0.);
    }
    pub(crate) fn fitting_contact(&mut self, x: f32, y: f32, hard: bool) {
        let w = self.player.weapon;
        match self.player.gear.fitting(w) {
            Clapper => { self.emit(Ev::Rattle, x, y, 0.); self.noise(x, y, noise::RATTLE, false); }
            Slid if hard && self.player.gear.dull[w as usize] > 0.7 => {
                self.player.gear.fittings[w as usize] = Jammed;
                self.say("The rail bent. The weight stays by your hand.");
            }
            Caught => self.player.gear.fittings[w as usize] = Shears,
            _ => {}
        }
    }
    pub(crate) fn lose_fitting(&mut self, w: Weapon) {
        if let Some(r) = std::mem::take(&mut self.player.gear.fittings[w as usize]).work() {
            self.edge_dust(Stuff::Iron, r.cost, self.player.x, self.player.y, self.player.face);
        }
    }
    /// The line under the point must still be there and free of ice when the second blade closes.
    pub(crate) fn shears_line(&mut self, reach: f32) -> bool {
        let p = &self.player;
        if p.weapon != Knife || !matches!(p.gear.fitting(Knife), Shears | Caught) { return false; }
        let Some((x, y)) = self.floor_ahead(reach) else { return false };
        if self.pools.at(x, y).is_some_and(|(s, _)| s.row().warmth.melts.is_some()) { return false; }
        let Some(t) = self.floor.things.iter().find(|t| !t.gone && t.kind == ThingKind::Line && t.state != crate::traps::DEAD && (t.x - x).abs() < 0.5 && (t.y - y).abs() < 0.3) else { return false; };
        let (i, a) = (t.id, (t.y - p.y).arctangent2(t.x - p.x));
        if p.gear.fitting(Knife) == Shears || p.arms.anchor != i as u32 + 1 {
            self.player.arms.anchor = i as u32 + 1;
            self.player.gear.fittings[Knife as usize] = Caught;
            self.say("The jaws are open. Strike the chain again to close them.");
        } else {
            self.player.gear.fittings[Knife as usize] = Shears;
            self.player.arms.anchor = 0;
            self.bare();
            let cut = self.aimed(a, false);
            self.chip(i, Knife.info().damage * 4, a, cut);
            self.wear(true);
            self.rune_hit(x, y);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, tuning::EYE_H};

    #[test]
    fn one_clapper_cannot_be_both_a_rattle_and_a_hammer() {
        let mut w = World::new(11, Delver::ALL[0]);
        w.player.weapon = Maul;
        w.player.weapons.push(Maul);
        w.lab_store(Stuff::Iron, 36);
        let iron = w.player.craft.store.of(Stuff::Iron);
        let bare = w.wields().weight;
        w.work_fitting(65, false);
        assert_eq!(w.player.gear.fitting(Maul), Bare);
        w.work_fitting(65, true);
        w.work_fitting(65, true);
        assert_eq!(w.player.craft.store.of(Stuff::Iron), iron - 36);
        assert!(w.wields().weight > bare);
        assert_eq!(w.player.gear.fitting_mass(), 36. * Stuff::Iron.weighs());
        w.fitting_contact(w.player.x, w.player.y, true);
        assert!(w.events.iter().any(|e| e.kind == Ev::Rattle));
        w.write_checkpoint();
        assert_eq!(World::resume(w.checkpoint()).unwrap().player.gear.fitting(Maul), Clapper);
        assert_eq!(World::save_unpack(&w.save_pack()).0.unwrap().player.gear.fitting(Maul), Clapper);
        let count = |w: &World| w.player.items.iter().filter(|i| **i == Item::Rattle).count();
        let held = count(&w);
        for _ in 0..2 { w.work_fitting(69, false); }
        assert_eq!(count(&w), held + 1);
        assert_eq!(w.wields().weight, bare);
        assert_eq!(World::resume(&w.checkpoint_now()).unwrap().player.gear.fitting(Maul), Bare);
    }

    #[test]
    fn a_fitting_keeps_its_appearance_when_a_weapon_leaves_the_hand() {
        use crate::wield::Hand;
        for (weapon, fitting, look) in [
            (Maul, Clapper, (Figure::Clapper, false)),
            (Maul, Shoe, (Figure::IronShoe, false)),
            (Knife, Shears, (Figure::Shears, false)),
            (Knife, Caught, (Figure::Shears, true)),
            (Greatsword, Tollman, (Figure::Rail, false)),
            (Greatsword, Slid, (Figure::Rail, true)),
            (Greatsword, Jammed, (Figure::Rail, true)),
        ] {
            for thrown in [false, true] {
                let mut world = World::lab(7);
                world.player.weapons = vec![Weapon::Sword, weapon];
                assert!(world.equip_in(Hand::Right, weapon).is_empty());
                world.player.gear.fittings[weapon as usize] = fitting;
                assert_eq!(world.player.gear.attachment(weapon), Some(look));
                let loose = world.lost.len();
                if thrown { world.throw_held_arm(); }
                else { assert!(world.lay_arm(weapon)); }
                let arm = &world.lost[loose];
                assert_eq!(arm.figure, weapon.figure());
                assert_eq!(arm.attachment(), Some(look));
                assert_eq!(world.player.gear.attachment(weapon), None);
                world.lab_takes(arm.id);
                assert_eq!(world.player.gear.attachment(weapon), Some(look));
            }
        }
    }

    #[test]
    fn a_weight_near_the_grip_costs_leverage_and_a_jammed_one_needs_iron() {
        let mut w = World::lab(7);
        w.player.weapon = Greatsword;
        w.lab_store(Stuff::Iron, 40);
        w.work_fitting(68, true);
        let (weight, time) = (w.wields().weight, w.player.swing_times().1);
        w.player.gear.crossguard();
        assert!(w.wields().weight < weight && w.player.swing_times().1 < time);
        w.player.gear.dull[Greatsword as usize] = 0.8;
        w.fitting_contact(3., 4., true);
        w.work_fitting(70, false);
        assert_eq!(w.player.gear.fitting(Greatsword), Jammed);
        w.lab_store(Stuff::Iron, 8);
        w.work_fitting(70, true);
        assert_eq!(w.player.gear.fitting(Greatsword), Tollman);
    }

    #[test]
    fn catch_a_real_chain_then_close_the_jaws() {
        let mut w = World::lab(5);
        let plate = w.floor.add_thing(ThingKind::Dart, 9.5, 7.5, 0).id;
        assert!(w.machine_for(plate));
        let chain = w.floor.things.iter().find(|t| t.kind == ThingKind::Line && t.x == 11.5).unwrap();
        let i = chain.id;
        (w.player.x, w.player.y, w.player.face) = (chain.x, chain.y + 0.85, -std::f32::consts::FRAC_PI_2);
        w.sim.pitch = -((EYE_H - 0.1) / 0.85).arctangent();
        w.player.weapon = Knife;
        w.lab_store(Stuff::Iron, 24);
        w.work_fitting(67, true);
        assert!(w.shears_line(Knife.info().reach));
        assert_eq!(w.player.gear.fitting(Knife), Caught);
        assert!(w.shears_line(Knife.info().reach));
        assert_eq!(w.player.gear.fitting(Knife), Shears);
        assert!(w.floor.things[i].gone || w.floor.things[i].state == crate::traps::DEAD || w.prop(i).is_some_and(|p| p.body.left < p.body.skin.len() as u32));
    }
}
