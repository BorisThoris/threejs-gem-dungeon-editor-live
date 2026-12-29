//! Orra puts loose stock back into empty places in a fitted coat.

mod weaving;
pub(crate) use weaving::reed_weave_cost;

use crate::arsenal::outfit::{QUIET_NAME, QUIET_WATCH, ROOT, SUITS};
use crate::craft::Store;
use crate::gear::{coat_grain, coat_material, lining};
use crate::state::{Ev, Player, World};
use gem_matter::{Figure, Stuff, plan};

pub(crate) struct Patch {
    name: &'static str,
    gaps: Store,
    price: Store,
    slots: Vec<(usize, Stuff)>,
}

impl Patch {
    pub(crate) fn damaged(p: &Player) -> bool {
        p.arms.lining != 0 && p.gear.plates.as_ref().is_some_and(|(f, b)| *f == Figure::Ironhand && b.worn < b.clad)
    }

    pub(crate) fn offer(p: &Player) -> Option<Self> {
        if !Self::damaged(p) || p.arms.lining == ROOT { return None; }
        let cut = p.arms.lining;
        let name = if cut == QUIET_WATCH { QUIET_NAME } else { SUITS.get(cut.checked_sub(1)? as usize)?.0 };
        let (f, body) = p.gear.plates.as_ref()?;
        if cut != lining(*f, body) { return None; }
        let mut job = Self { name, gaps: Store::default(), price: Store::default(), slots: Vec::new() };
        for (i, slot) in plan(*f).slots.iter().enumerate() {
            if !slot.worn || body.skin[i].held { continue; }
            let stuff = coat_material(cut, i).expect("fitted coat slot");
            job.gaps.add(stuff, 1);
            if job.price.of(stuff) < p.craft.store.of(stuff) {
                job.price.add(stuff, 1);
                job.slots.push((i, stuff));
            }
        }
        Some(job)
    }

    pub(crate) fn words(&self) -> (String, bool) {
        if self.slots.is_empty() {
            let needs = self.gaps.all().map(|(s, _)| s.row().name).collect::<Vec<_>>().join(" or ");
            return (format!("Patch the {}\nBring loose {needs}.", self.name), false);
        }
        let price = self.price.all().map(|(s, n)| format!("{n} {}", s.row().name)).collect::<Vec<_>>().join(" and ");
        (format!("Patch the {}\nOrra fits {} grains for {price}.", self.name, self.slots.len()), true)
    }

    /// The offer is read again on Use, with the current coat and the current stock.
    pub(crate) fn do_work(self, w: &mut World) {
        let count = self.slots.len();
        if count == 0 || self.price.all().any(|(s, n)| w.player.craft.store.of(s) < n) { return; }
        for (s, n) in self.price.all() { w.stock_used(s, n); }
        let (f, body) = w.player.gear.plates.as_mut().expect("Orra can see the fitted coat");
        let p = plan(*f);
        for (i, stuff) in self.slots {
            body.put(p, i, coat_grain(&p.slots[i], body.skin[i], stuff));
        }
        w.write_checkpoint();
        w.emit(Ev::Whet, w.player.x, w.player.y, 0.);
        w.say(format!("Orra patches the {} with {count} fresh grains.", self.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input};
    use crate::ether::{Grain, Mind};
    use crate::gear::Gear;
    use crate::tuning::craft::MEND_TAKES;

    fn fit(w: &mut World, cut: u8) {
        w.player.gear = Gear::worn_to(0., true, false);
        w.player.arms.lining = cut;
        w.player.clothe();
    }

    fn damage(w: &mut World, stuff: Stuff, n: usize) -> Vec<usize> {
        let (f, body) = w.player.gear.plates.as_mut().unwrap();
        let p = plan(*f);
        let gaps: Vec<_> = p.slots.iter().enumerate()
            .filter(|&(i, s)| s.plate() && body.skin[i].held && body.skin[i].stuff == stuff)
            .take(n).map(|(i, _)| i).collect();
        assert_eq!(gaps.len(), n);
        for &i in &gaps { body.drop(&p.slots[i], i); }
        gaps
    }

    #[test]
    fn orra_patches_only_the_material_you_brought() {
        let mut w = World::lab(7);
        fit(&mut w, QUIET_WATCH);
        let iron = damage(&mut w, Stuff::Iron, 91);
        let cloth = damage(&mut w, Stuff::Cloth, 1)[0];
        let (unpaid, ready) = Patch::offer(&w.player).unwrap().words();
        assert!(!ready && unpaid.contains("iron") && unpaid.contains("cloth"));
        w.lab_store(Stuff::Wood, 100);
        w.lab_store(Stuff::Iron, 90);
        Patch::offer(&w.player).unwrap().do_work(&mut w);
        let body = &w.player.gear.plates.as_ref().unwrap().1;
        assert!(iron[..90].iter().all(|&i| body.skin[i].held && body.skin[i].stuff == Stuff::Iron));
        assert!(!body.skin[iron[90]].held && !body.skin[cloth].held);
        assert_eq!(w.player.craft.store.of(Stuff::Iron), 0);
        w.lab_store(Stuff::Iron, 1);
        w.lab_store(Stuff::Cloth, 3);
        Patch::offer(&w.player).unwrap().do_work(&mut w);
        assert!(Patch::offer(&w.player).is_none());
        assert_eq!((w.player.craft.store.of(Stuff::Iron), w.player.craft.store.of(Stuff::Cloth)), (0, 2));
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 100);
        let saved = crate::craft::Craft::from_text(crate::save::get(w.checkpoint(), "store"), None);
        assert_eq!(saved.store, w.player.craft.store);
        w.audit().unwrap();
    }

    #[test]
    fn orra_and_mend_restore_the_material_of_each_uniform_cut() {
        for (i, &(_, stuff)) in SUITS.iter().enumerate() {
            let mut w = World::lab(7);
            w.mobs.clear();
            fit(&mut w, (i + 1) as u8);
            let gap = damage(&mut w, stuff, 2);
            // Count-only checkpoints can leave original skin under an absent grain.
            let (f, body) = w.player.gear.plates.as_mut().unwrap();
            for &i in &gap { body.skin[i].stuff = plan(*f).slots[i].stuff; }
            w.lab_store(stuff, 1);
            Patch::offer(&w.player).unwrap().do_work(&mut w);
            assert_eq!(w.player.craft.store.of(stuff), 0);
            w.lab_store(stuff, MEND_TAKES);
            w.player.ether = 50.;
            w.player.craft.power = crate::powers::Power::Mend;
            w.sim.pitch = 1.2;
            assert!(w.lab_work(), "{}", w.notice);
            let (f, body) = w.player.gear.plates.as_ref().unwrap();
            assert_eq!(lining(*f, body), (i + 1) as u8);
            assert!(gap.iter().all(|&i| body.skin[i].held && body.skin[i].stuff == stuff && !body.finish.has(i)));
            assert_eq!(w.player.craft.store.of(stuff), 0);
            w.audit().unwrap();
        }
    }

    #[test]
    fn cloth_scraps_are_stock_but_dust_and_living_cloth_are_not() {
        let mut w = World::above(7, Delver::ALL[0]);
        w.step(&Input::default());
        let (x, y) = (w.player.x, w.player.y);
        let at = (x, y, 0.3);
        let v = (0., 0., 0.);
        let scrap = Grain::chip(at, Mind::Fly, v, Stuff::Cloth, [150; 3]);
        w.free(scrap);
        w.free(scrap.worthy(0.));
        w.free(scrap.worthy(0.75));
        w.player.ether = 1.;
        assert_eq!(w.reel_in((x, y), 1.), 2);
        assert_eq!(w.sim.salvaging.of(Stuff::Cloth), 1);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.purse_fills();
        assert_eq!((w.player.craft.store.of(Stuff::Cloth), w.player.ether), (1, 1.75));
        assert!(Stuff::Cloth.hone().is_none());
        w.audit().unwrap();
        w.finish_ahead();
    }

    #[test]
    fn a_stopped_blow_sheds_real_scrap_cloth_from_the_quilted_jack() {
        let mut w = World::lab(7);
        fit(&mut w, 1);
        let x = w.player.x;
        let y = w.player.y;
        assert_eq!(w.turned_aside(1, x + 1., y), 0);
        assert!(w.grains.iter().any(|g| g.stuff == Stuff::Cloth && g.stays()));
    }
}
