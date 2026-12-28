//! What the house gives everybody at the gate: the delver's own kit and the outfit off the counter. It is given again to whoever
//! comes next, so the keeper seals none of it away. Of anything else there is the keeper takes what a party has beyond that.
use gem_matter::Stuff;
use gem_matter::same::Alike;
use crate::craft::Store;
use crate::locker::Locker;
use crate::rng::Rng;
use crate::state::*;
use crate::{Item, Weapon, World};

/// All that was given to a party, whoever has it now.
pub(crate) struct Lent { items: Vec<Item>, stock: [u32; Stuff::ALL.len()], arms: Vec<Weapon>, shields: usize, coats: Vec<u8>, /// Makes are told apart by their seeds.
    makes: Vec<u32> }

fn count<T: PartialEq>(all: &[T], one: &T) -> usize { all.iter().filter(|a| *a == one).count() }
/// Everything of a stuff somebody could put away: in the pouch, and on the edges of their blades.
fn has(p: &Player, s: Stuff) -> u32 { p.craft.store.of(s) as u32 + p.gear.bound.edges.iter().flatten().filter(|e| e.stuff == s).map(|e| e.left as u32).sum::<u32>() }
fn shields(p: &Player) -> usize { p.gear.shield.is_some() as usize + p.gear.shield_right.is_some() as usize }
/// The cut of the coat somebody wears, as long as nobody has worked on it.
fn plain_coat(p: &Player) -> Option<u8> { p.gear.plates.as_ref().filter(|(_, b)| !b.finish.any()).map(|_| p.arms.lining) }

impl Lent {
    /// Adds what is in one and not in the other.
    fn beyond(&mut self, given: &Player, before: &Player) {
        for &i in Item::ALL { for _ in count(&before.items, &i)..count(&given.items, &i) { self.items.push(i); } }
        for s in Stuff::ALL { self.stock[s as usize] += has(given, s).saturating_sub(has(before, s)); }
        self.arms.extend(given.weapons.iter().filter(|w| !before.weapons.contains(w)));
        self.shields += shields(given).saturating_sub(shields(before));
        if before.gear.plates.is_none() { self.coats.extend(plain_coat(given)); }
    }
}

impl World {
    fn lent(&self) -> Lent {
        let mut all = Lent { items: vec![], stock: Store::count(), arms: vec![], shields: 0, coats: vec![], makes: vec![] };
        for k in 0..self.seats() {
            let own = Player::arriving(self.who(k));
            all.beyond(&own, &Player::default());
            let now = self.seat(k).arms.kit;
            for (kit, seed) in (now != 0).then_some((now, self.seed)).into_iter().chain(self.home.lockers.outfits(k)) {
                let mut dressed = own.clone();
                dressed.outfit(kit);
                all.beyond(&dressed, &own);
                // The counter is open in the yard and on the first floor.
                all.makes.extend([0, 1].map(|depth| kit_mark(seed, 0, depth, kit)));
            }
        }
        all
    }
    fn party_has(&self, of: impl Fn(&Player) -> usize) -> usize { (0..self.seats()).map(|k| of(self.seat(k))).sum() }
    /// How much of a stuff the keeper may take from the seated one, before it would be what the house gave.
    pub(crate) fn stock_to_spare(&self, s: Stuff) -> u16 { self.spare_stock(&self.lent(), s) }
    fn spare_stock(&self, lent: &Lent, s: Stuff) -> u16 {
        let all: u32 = (0..self.seats()).map(|k| has(self.seat(k), s)).sum();
        all.saturating_sub(lent.stock[s as usize]).smaller(u16::MAX as u32) as u16
    }
    /// Which of these the keeper takes. Loose stock is asked for by the grain: see `stock_to_spare`.
    pub(crate) fn keeps(&self, what: impl IntoIterator<Item = Locker>) -> Vec<bool> {
        let lent = self.lent();
        what.into_iter().map(|a| self.keeper_takes(&lent, a)).collect()
    }
    fn keeper_takes(&self, lent: &Lent, what: Locker) -> bool {
        match what {
            Locker::Supply(_, i) => self.party_has(|p| count(&p.items, &i)) > count(&lent.items, &i),
            Locker::Find(_, seed) => !lent.makes.contains(&seed),
            Locker::Arm(Weapon::Found) => true,
            Locker::Arm(w) => {
                // An edge goes away with its blade.
                let edge = self.player.gear.bound.edges[w as usize].is_none_or(|e| self.spare_stock(lent, e.stuff) >= e.left);
                edge && match self.player.loot.get(w) {
                    Some(m) => !lent.makes.contains(&m.seed()),
                    None => self.party_has(|p| (p.weapons.contains(&w) && p.loot.get(w).is_none()) as usize) > count(&lent.arms, &w),
                }
            }
            Locker::Plates => plain_coat(&self.player).is_none_or(|cut| self.party_has(|p| (plain_coat(p) == Some(cut)) as usize) > count(&lent.coats, &cut)),
            Locker::Shield => self.party_has(shields) > lent.shields,
            Locker::Take(_) | Locker::StowStock(..) | Locker::PackStock(_) => true,
        }
    }
    /// Another run begins, and nobody asks any more which outfit one came with. What is left of it may still be about.
    pub(crate) fn notes_outfits(&mut self) {
        for k in 0..self.seats() {
            let kit = self.seat(k).arms.kit;
            if kit != 0 { self.home.lockers.notes_outfit(k, kit, self.seed); }
        }
    }
}

/// The seed of the weapon that comes with an outfit.
pub(crate) fn kit_mark(seed: u32, cycle: u32, depth: u32, kit: u8) -> u32 { Rng::named(seed, &format!("arms/{cycle}/{depth}/kit/{kit}")).next() }
