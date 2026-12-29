//! Sealed lockers by the courtyard gate. The doors are ordinary chests. The keeper
//! records what is behind each seal, including the actual grains of looted armour.
use gem_matter::same::{Alike, Same};
use crate::{Act, Item, Phase, Weapon, World};
use crate::arsenal::outfit::{QUIET_NAME, QUIET_WATCH, REED, REED_NAME, ROOT, ROOT_NAME, WATCH, WATCH_NAME};
use crate::ether::Body;
use crate::gear::ironwork::Fitting;
use crate::make::Make;
use crate::map::{Thing, ThingKind, SOLID};
use crate::nav::clear;
use crate::pack::{In, Out, Pack};
use crate::takes::{Piece, Wear};
use crate::tuning::craft::STORE_HOLDS;
use gem_matter::{Figure, Stuff};

const MARK: i32 = -353;
const SPACE: usize = 24;
const REACH: f32 = 2.;
const MAX_ENTRY: usize = 192 * 1024;
/// A kind of stuff and its count fit in a few letters. Large bodies need not be read to find a pile.
const MAX_STOCK_ENTRY: usize = 24;

fn coat_label(cut: u8) -> Option<&'static str> {
    match cut { QUIET_WATCH => Some(QUIET_NAME), REED => Some(REED_NAME), WATCH => Some(WATCH_NAME), ROOT => Some(ROOT_NAME), _ => None }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Locker {
    Supply(usize, Item),
    Find(Weapon, u32),
    Arm(Weapon),
    Plates,
    Shield,
    Take(u32),
    StowStock(Stuff, u16, u32),
    PackStock(u32),
}
crate::pack::pack_enum!(Locker { Supply(at, item), Find(weapon, mark), Arm(weapon), Plates, Shield, Take(id), StowStock(stuff, count, serial), PackStock(id) });
impl Locker {
    pub fn text(self) -> String { encode(&self) }
    pub fn read(s: &str) -> Option<Self> { decode(s, 64) }
}

enum Parcel {
    Supply(Item),
    Find(Weapon, Make),
    Arm(Weapon, Wear, Fitting),
    Loose(Box<Piece>, Wear),
    Plates(u8, (Figure, Body)),
    Shield(Option<Body>),
    Stock(Stuff, u16),
    PackedStock(Stuff, u16),
    /// No parcel, but a line in the keeper's book: an outfit the seat had off the counter in this run, and the seed it came with.
    Outfit(u8, u32),
}
crate::pack::pack_enum!(Parcel { Supply(item), Find(weapon, make), Arm(weapon, wear, fitting), Loose(piece, wear), Plates(lining, suit), Shield(body), Stock(stuff, count), PackedStock(stuff, count), Outfit(kit, seed) });

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Lockers { serial: u32, seals: Vec<(usize, u32, String)> }
crate::pack::pack!(Lockers { serial, seals });

fn encode<T: Pack>(t: &T) -> String {
    let mut out = Out(vec![], None);
    t.put(&mut out);
    crate::writing::letters(&out.0)
}
fn decode<T: Pack>(s: &str, limit: usize) -> Option<T> {
    if s.len() > limit { return None; }
    let bytes = crate::writing::bytes(s)?;
    let mut input = In::new(&bytes);
    T::get(&mut input).filter(|_| input.left.is_empty() && !input.other)
}

impl Lockers {
    pub(crate) fn text(&self) -> String { encode(self) }
    pub(crate) fn read(s: &str) -> Option<Self> {
        let v: Self = decode(s, MAX_ENTRY * SPACE * crate::party::PARTY_MAX)?;
        (v.seals.iter().filter(|s| s.1 > 0).count() <= SPACE * crate::party::PARTY_MAX && v.seals.iter().all(|(seat, id, data)| {
            *seat < crate::party::PARTY_MAX && (*id > 0 || matches!(decode(data, MAX_STOCK_ENTRY), Some(Parcel::Outfit(20..=30, _)))) && *id <= v.serial && data.len() <= MAX_ENTRY
        })).then_some(v)
    }
    /// Whether anything was ever put away; and whether there is anything to save, which may be only a line in the book.
    pub(crate) fn opened(&self) -> bool { self.serial != 0 }
    pub(crate) fn written(&self) -> bool { self.opened() || !self.seals.is_empty() }

    /// The outfits a seat had in this run before the one it has now, and the seeds they came with. What is only written down has no number.
    pub(crate) fn outfits(&self, owner: usize) -> impl Iterator<Item = (u8, u32)> + '_ {
        self.seals.iter().filter(move |s| s.0 == owner && s.1 == 0).filter_map(|s| match decode(&s.2, MAX_STOCK_ENTRY)? { Parcel::Outfit(kit, seed) => Some((kit, seed)), _ => None })
    }
    pub(crate) fn notes_outfit(&mut self, owner: usize, kit: u8, seed: u32) {
        if !self.outfits(owner).any(|o| o == (kit, seed)) { self.seals.push((owner, 0, encode(&Parcel::Outfit(kit, seed)))); }
    }
    /// A run begins at the gate, and everybody comes with what they are given there.
    pub(crate) fn forgets_outfits(&mut self) { self.seals.retain(|s| s.1 > 0); }

    pub(crate) fn has_packed_stock(&self) -> bool {
        self.seals.iter().any(|(_, _, text)| matches!(decode(text, MAX_STOCK_ENTRY), Some(Parcel::PackedStock(..))))
    }

    fn stock(&self, owner: usize, stuff: Stuff) -> Option<(usize, u16)> {
        self.seals.iter().enumerate().find_map(|(i, (seat, _, text))| {
            if *seat != owner { return None; }
            match decode(text, MAX_STOCK_ENTRY)? {
                Parcel::Stock(s, count) if s == stuff => Some((i, count)),
                _ => None,
            }
        })
    }

    fn has_room(&self, owner: usize) -> bool { self.seals.iter().filter(|(seat, id, _)| *seat == owner && *id > 0).count() < SPACE }

    /// A changed pile takes a new seal, so the old claim cannot take from it again.
    fn seal(&mut self, owner: usize, at: Option<usize>, text: String) {
        self.serial += 1;
        let seal = (owner, self.serial, text);
        if let Some(i) = at { self.seals[i] = seal; }
        else { self.seals.push(seal); }
    }
    pub(crate) fn clear_seat(&mut self, seat: usize) { self.seals.retain(|(k, _, _)| *k != seat); }
    pub(crate) fn keep_owner(&mut self) { self.seals.retain(|(k, _, _)| *k == 0); }
}

pub(crate) fn is_locker(t: &Thing) -> bool { t.kind == ThingKind::Chest && t.n == MARK }

impl World {
    /// Put the keeper's chest beside the entrance, where gear can be packed before going down.
    pub(crate) fn stands_locker(&mut self) {
        if self.depth != 0 || !self.floor.is_land() || self.floor.things.iter().any(is_locker) { return; }
        let (x, y) = crate::land::START;
        let f = &self.floor;
        let at = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.), (1., 1.), (-1., -1.)].into_iter()
            .map(|(a, b)| (x + a, y + b))
            .find(|&(a, b)| f.tile(a,b).open() && f.flags[f.idx(a,b)] & SOLID == 0
                && (f.ground_at(a,b) - f.ground_at(x,y)).abs() < crate::heights::CLIMB
                && !f.things.iter().any(|t| !t.gone && (t.x-a).hypotenuse(t.y-b) < 0.84));
        if let Some((a,b)) = at {
            let room = f.room_of(a,b).max(0) as usize;
            let t = self.floor.add_thing(ThingKind::Chest, a, b, room);
            t.n = MARK;
        }
    }

    pub fn locker_near(&self) -> bool {
        if self.phase != Phase::Play || self.depth != 0 || !self.player.stands() { return false; }
        let (x, y) = (self.player.x, self.player.y);
        self.floor.things.iter().any(|t| is_locker(t) && !t.gone && (t.x-x).hypotenuse(t.y-y) < REACH
            && self.level_with(t.x, t.y) && clear(&self.floor, x, y, t.x, t.y, false))
    }

    pub fn looking_at_locker(&self) -> bool {
        self.locker_near() && self.prompt.as_ref().is_some_and(|p| self.floor.things.iter()
            .any(|t| is_locker(t) && !t.gone && (p.x - t.x).abs() < 0.08 && (p.y - t.y).abs() < 0.08))
    }

    pub fn locker_choices(&self) -> Vec<(Locker, String)> {
        let p = &self.player;
        let mut rows: Vec<_> = p.items.iter().copied().enumerate().map(|(i, item)| (Locker::Supply(p.place(i), item), self.short_name(item))).collect();
        rows.extend(p.loot.finds().map(|(w,m)| (Locker::Find(w,m.seed()), m.name(w))));
        if p.weapons.len() > 1 {
            rows.extend(p.weapons.iter().copied().map(|w| (Locker::Arm(w), p.loot.get(w).map_or_else(|| p.gear.info(w).name.into(), |m| m.name(w)))));
        }
        if p.gear.plates.is_some() {
            let name = p.gear.armour_name().or_else(|| coat_label(p.arms.lining));
            rows.push((Locker::Plates, name.map_or_else(|| format!("{} armour", p.gear.armour_weight().name()), str::to_owned)));
        }
        if p.gear.shield.is_some() { rows.push((Locker::Shield, "Shield".into())); }
        let owner = self.seated();
        let lockers = &self.home.lockers;
        if lockers.serial < u32::MAX {
            let space = lockers.has_room(owner);
            rows.extend(p.craft.store.all().filter_map(|(s, had)| {
                let pile = lockers.stock(owner, s);
                let n = had.smaller(STORE_HOLDS.saturating_sub(pile.map_or(0, |(_, count)| count))).smaller(self.stock_to_spare(s));
                (n > 0 && (space || pile.is_some())).then(|| (Locker::StowStock(s, n, lockers.serial), format!("Store {n} {}", s.row().name)))
            }));
        }
        // What the house gave is given to the next one again, and is not anybody's to put away.
        let keeps = self.keeps(rows.iter().map(|r| r.0));
        rows.into_iter().zip(keeps).filter_map(|(row, takes)| takes.then_some(row)).collect()
    }

    pub fn locker_contents(&self) -> Vec<(Locker, String)> {
        self.home.lockers.seals.iter().filter(|(seat, id, _)| *seat == self.seated() && *id > 0).filter_map(|(_, id, data)| {
            let parcel: Parcel = decode(data, MAX_ENTRY)?;
            let name = match parcel {
                Parcel::Supply(i) => self.short_name(i),
                Parcel::Find(w,m) => m.name(w),
                Parcel::Arm(w, wear, _) => wear.made.map_or_else(|| w.info().name.into(), |m| m.name(w)),
                Parcel::Loose(p, _) => p.is.name.into(),
                Parcel::Plates(cut, (_, b)) => b.finish.name().or_else(|| coat_label(cut)).unwrap_or("Suit of plates").into(),
                Parcel::Shield(_) => "Shield".into(),
                Parcel::Stock(s, count) => {
                    let name = s.row().name;
                    match self.player.craft.store.room(s).smaller(count) {
                        0 => format!("{count} {name} (pouch full)"),
                        fits if fits < count => format!("Take {fits} of {count} {name}"),
                        _ => format!("{count} {name}"),
                    }
                }
                Parcel::PackedStock(s, count) => format!("{count} {} packed for the next descent", s.row().name),
                Parcel::Outfit(..) => return None,
            };
            Some((Locker::Take(*id), name))
        }).collect()
    }

    pub fn locker_pack_choices(&self) -> impl Iterator<Item = (Locker, String)> + '_ {
        let owner = self.seated();
        self.home.lockers.seals.iter().filter(move |(seat, _, _)| *seat == owner).filter_map(|(_, id, data)| {
            let Parcel::Stock(s, count) = decode(data, MAX_STOCK_ENTRY)? else { return None };
            Some((Locker::PackStock(*id), format!("Pack {count} {} for the next descent", s.row().name)))
        })
    }

    pub fn use_locker(&mut self, action: Locker) -> bool {
        if !self.locker_near() || matches!(self.player.act, Act::Kick | Act::Attack) || !self.keeps([action])[0] { return false; }
        let owner = self.seated();
        if let Locker::StowStock(stuff, count, serial) = action {
            if !self.stow_stock(owner, stuff, count, serial) { return false; }
        } else if let Locker::PackStock(id) = action {
            let locker = &mut self.home.lockers;
            if locker.serial == u32::MAX { return false; }
            let Some(i) = locker.seals.iter().position(|(s, n, _)| *s == owner && *n == id) else { return false };
            let Some(Parcel::Stock(stuff, count)) = decode(&locker.seals[i].2, MAX_STOCK_ENTRY) else { return false };
            locker.seal(owner, Some(i), encode(&Parcel::PackedStock(stuff, count)));
        } else if let Locker::Take(id) = action {
            let Some(k) = self.home.lockers.seals.iter().position(|(s,n,_)| *s == owner && *n == id) else { return false };
            let Some(parcel): Option<Parcel> = decode(&self.home.lockers.seals[k].2, MAX_ENTRY) else { return false };
            match parcel {
                Parcel::Stock(s, n) => { if !self.take_stock(k, s, n, Parcel::Stock) { return false; } }
                Parcel::PackedStock(s, n) => { if !self.take_stock(k, s, n, Parcel::PackedStock) { return false; } }
                parcel => {
                    if !self.take_parcel(parcel) { return false; }
                    self.home.lockers.seals.remove(k);
                }
            }
        } else {
            if self.home.lockers.serial == u32::MAX || !self.home.lockers.has_room(owner) { return false; }
            let Some(parcel) = self.make_parcel(action) else { return false };
            let text = encode(&parcel);
            if text.len() > MAX_ENTRY { self.take_parcel(parcel); return false; }
            self.home.lockers.seal(owner, None, text);
        }
        // The fallback save includes both sides of the transfer, even if the exact save runs out of space.
        self.write_checkpoint();
        true
    }

    fn stow_stock(&mut self, owner: usize, stuff: Stuff, count: u16, serial: u32) -> bool {
        let spare = self.stock_to_spare(stuff);
        let locker = &mut self.home.lockers;
        if count == 0 || serial != locker.serial || serial == u32::MAX { return false; }
        let pile = locker.stock(owner, stuff);
        if pile.is_none() && !locker.has_room(owner) { return false; }
        let stored = pile.map_or(0, |(_, n)| n);
        let stock = &mut self.player.craft.store;
        let quoted = stock.of(stuff).smaller(STORE_HOLDS.saturating_sub(stored)).smaller(spare);
        if count != quoted || !stock.spend(stuff, count) { return false; }
        locker.seal(owner, pile.map(|(i, _)| i), encode(&Parcel::Stock(stuff, stored + count)));
        true
    }

    fn take_stock(&mut self, i: usize, stuff: Stuff, count: u16, rest: fn(Stuff, u16) -> Parcel) -> bool {
        let owner = self.seated();
        let stock = &mut self.player.craft.store;
        let fits = stock.room(stuff).smaller(count);
        let locker = &mut self.home.lockers;
        if fits == 0 || count > STORE_HOLDS || fits < count && locker.serial == u32::MAX { return false; }
        stock.add(stuff, fits);
        if fits == count { locker.seals.remove(i); }
        else { locker.seal(owner, Some(i), encode(&rest(stuff, count - fits))); }
        true
    }

    /// Once the expedition loadout is ready, open the bundles set aside for it. Any excess stays at the gate.
    pub(crate) fn load_packed_stock(&mut self) {
        if !self.player.stands() { return; }
        let owner = self.seated();
        for i in (0..self.home.lockers.seals.len()).rev() {
            let (seat, _, text) = &self.home.lockers.seals[i];
            if *seat != owner { continue; }
            if let Some(Parcel::PackedStock(s, count)) = decode(text, MAX_STOCK_ENTRY) {
                self.take_stock(i, s, count, Parcel::PackedStock);
            }
        }
    }

    fn make_parcel(&mut self, action: Locker) -> Option<Parcel> {
        match action {
            Locker::Supply(slot,i) if self.player.at(slot) == Some(i) => Some(Parcel::Supply(self.player.take_from(slot)?)),
            Locker::Find(w, mark) => self.player.loot.unpack_find(w, mark).map(|m| Parcel::Find(w,m)),
            Locker::Arm(Weapon::Found) => {
                let (p, wear) = self.unhands()?;
                Some(Parcel::Loose(Box::new(p), wear))
            }
            Locker::Arm(w) => {
                let (wear, fitting) = self.pack_arm(w)?;
                Some(Parcel::Arm(w, wear, fitting))
            }
            Locker::Plates => {
                let b = self.player.gear.plates.take()?;
                Some(Parcel::Plates(std::mem::take(&mut self.player.arms.lining), b))
            }
            Locker::Shield => Some(Parcel::Shield(Some(self.player.gear.shield.take()?))),
            _ => None,
        }
    }

    fn take_parcel(&mut self, parcel: Parcel) -> bool {
        let p = &mut self.player;
        match parcel {
            Parcel::Supply(i) if p.items.len() < p.slots => p.put_in(i),
            Parcel::Find(w,m) if m.sane(w) => return p.loot.add((w,m)),
            Parcel::Arm(w, wear, fitting) => return self.claim_arm(w, wear, fitting, crate::wield::DrawFrom::Carried).is_ok(),
            Parcel::Loose(piece, wear) if p.gear.piece.is_none() => {
                let Ok(hand) = self.pickup_hand(Weapon::Found) else { return false };
                self.into_hand(hand, *piece, wear, None);
            }
            Parcel::Plates(lining,b) if p.gear.plates.is_none() => { p.arms.lining = lining; p.gear.plates = Some(b); }
            Parcel::Shield(Some(b)) if p.gear.shield.is_none() => p.gear.shield = Some(b),
            _ => return false,
        }
        true
    }

    /// The haul goes back into daylight with whoever brought it up.
    pub fn return_to_locker(&mut self) {
        if self.phase != Phase::Won { return; }
        self.ways.above = true;
        self.enter(0);
        (self.phase, self.phase_t) = (Phase::Descend, 0.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input};

    fn stow(w: &World, stuff: Stuff) -> Locker {
        w.locker_choices().into_iter().map(|(what, _)| what)
            .find(|a| matches!(a, Locker::StowStock(s, _, _) if *s == stuff)).expect("loose stock on the Carried tab")
    }

    fn stored(w: &World, stuff: Stuff) -> (Locker, u16) {
        let (i, count) = w.home.lockers.stock(w.seated(), stuff).expect("a sealed stock pile");
        (Locker::Take(w.home.lockers.seals[i].1), count)
    }

    #[test]
    fn a_stock_pile_keeps_timbers_through_a_fresh_descent_and_a_partial_claim() {
        let mut w = World::above(7, Delver::ALL[0]);
        assert!(w.locker_near());
        w.lab_store(Stuff::Wood, 585);
        let put = stow(&w, Stuff::Wood);
        assert_eq!(Locker::read(&put.text()), Some(put));
        assert!(w.use_locker(put));
        let (old, n) = stored(&w, Stuff::Wood);
        assert_eq!((w.player.craft.store.of(Stuff::Wood), n), (0, 585));
        w.lab_store(Stuff::Wood, 100);
        assert!(!w.use_locker(put));
        assert!(w.use_locker(stow(&w, Stuff::Wood)));
        let (claim, n) = stored(&w, Stuff::Wood);
        assert_eq!((w.player.craft.store.of(Stuff::Wood), n, w.locker_contents().len()), (85, STORE_HOLDS, 1));
        assert!(!w.use_locker(old));

        w.lab_under();
        w.phase = Phase::Play;
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).expect("stock in the yard survives a save from below");
        w.lab_up();
        w.phase = Phase::Play;
        assert_eq!(stored(&w, Stuff::Wood), (claim, STORE_HOLDS));
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);
        w.lab_stand(crate::land::START.0, crate::land::START.1);
        assert!(w.locker_near());
        w.lab_store(Stuff::Wood, STORE_HOLDS - 138);
        assert_eq!(w.locker_contents()[0], (claim, "Take 138 of 600 wood".into()));
        assert!(w.use_locker(claim));
        let (remainder, n) = stored(&w, Stuff::Wood);
        assert_ne!(claim, remainder);
        assert_eq!((w.player.craft.store.of(Stuff::Wood), n), (STORE_HOLDS, STORE_HOLDS - 138));
        assert!(!w.use_locker(remainder), "a full pouch leaves the parcel intact");
        assert_eq!(stored(&w, Stuff::Wood), (remainder, n));
        assert!(w.player.craft.store.spend(Stuff::Wood, n));
        assert!(!w.use_locker(claim), "the pre-withdrawal row cannot take the remainder");
        w.finish_ahead();
        for tally in [w.checkpoint_now(), w.save_exact()] {
            let mut r = World::resume(&tally).unwrap();
            r.phase = Phase::Play;
            r.lab_stand(crate::land::START.0, crate::land::START.1);
            assert_eq!(r.player.craft.store.of(Stuff::Wood), 138);
            assert_eq!(stored(&r, Stuff::Wood), (remainder, n));
            assert!(r.use_locker(remainder));
            assert!(!r.use_locker(remainder));
            assert_eq!(r.player.craft.store.of(Stuff::Wood), STORE_HOLDS);
            assert!(r.locker_contents().is_empty());
            r.finish_ahead();
        }
    }

    #[test]
    fn stock_piles_belong_to_the_seat_that_stowed_them() {
        if !crate::party::SEVERAL { return; }
        let mut w = World::shared_yard(7, Delver::ALL[0]);
        assert!(w.joins(Delver::ALL[1]).is_some());
        w.lab_store(Stuff::Leaf, 12);
        assert!(w.use_locker(stow(&w, Stuff::Leaf)));
        let (first, _) = stored(&w, Stuff::Leaf);
        w.sit(1);
        w.lab_stand(crate::land::START.0, crate::land::START.1);
        assert!(w.locker_near());
        assert!(w.locker_contents().is_empty());
        assert!(!w.use_locker(first));
        let Locker::Take(id) = first else { unreachable!() };
        assert!(!w.use_locker(Locker::PackStock(id)));
        w.lab_store(Stuff::Leaf, 24);
        assert!(w.use_locker(stow(&w, Stuff::Leaf)));
        let (other, _) = stored(&w, Stuff::Leaf);
        w.sit(0);
        assert!(!w.use_locker(other));
        assert!(w.use_locker(first));
        assert_eq!(w.player.craft.store.of(Stuff::Leaf), 12);
        w.sit(1);
        assert!(w.use_locker(other));
        assert_eq!(w.player.craft.store.of(Stuff::Leaf), 24);
        w.sit(0);
        w.finish_ahead();
    }

    #[test]
    fn only_the_packed_stock_goes_down_and_any_excess_waits_at_the_gate() {
        let mut w = World::above(7, Delver::ALL[0]);
        for (s, n) in [(Stuff::Wood, 400), (Stuff::Wood, 350), (Stuff::Cloth, 12)] {
            w.lab_store(s, n);
            assert!(w.use_locker(stow(&w, s)));
            let Locker::Take(id) = stored(&w, s).0 else { unreachable!() };
            let action = Locker::PackStock(id);
            assert!(w.locker_pack_choices().any(|(a, _)| a == action));
            assert_eq!(Locker::read(&action.text()), Some(action));
            assert!(w.use_locker(action));
            assert!(!w.use_locker(action));
            assert!(!w.use_locker(Locker::Take(id)));
        }
        w.lab_store(Stuff::Leaf, 24);
        assert!(w.use_locker(stow(&w, Stuff::Leaf)));
        let (ordinary, _) = stored(&w, Stuff::Leaf);
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        w.lab_under();
        w.phase = Phase::Play;
        w.finish_ahead();
        let mut w = World::resume(&w.save_exact()).unwrap();
        assert_eq!(w.player.craft.store.of(Stuff::Cloth), 12);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), STORE_HOLDS);
        assert_eq!(w.player.craft.store.of(Stuff::Leaf), 0);
        assert_eq!(stored(&w, Stuff::Leaf), (ordinary, 24));
        assert_eq!(w.locker_contents().len(), 2);
        assert!(w.locker_contents().iter().any(|(_, words)| words == "150 wood packed for the next descent"));
        w.lab_up();
        w.phase = Phase::Play;
        w.set_stays(false);
        w.lab_under();
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 150);
        assert_eq!(w.player.craft.store.of(Stuff::Cloth), 0, "the used bundle is not issued again");
        assert_eq!(w.locker_contents(), [(ordinary, "24 leaf".into())]);
        w.finish_ahead();
    }

    #[test]
    fn extraction_and_a_sealed_locker_preserve_both_sides_of_a_transfer() {
        let mut w = World::above(7, Delver::ALL[0]);
        w.phase = Phase::Won;
        w.player.put_in(Item::Bomb);
        w.return_to_locker();
        w.phase = Phase::Play;
        assert!(w.locker_near(), "the chest must be reachable from the yard entrance");
        let slot = w.player.find(Item::Bomb).unwrap();
        assert!(w.use_locker(Locker::Supply(slot, Item::Bomb)));
        assert!(w.player.find(Item::Bomb).is_none());
        let sealed = w.locker_contents()[0].0;
        assert_eq!(Locker::read(&sealed.text()), Some(sealed));
        let home = crate::home::Home::from_text(&w.home.to_text());
        assert_eq!(home.lockers, w.home.lockers);
        let mut r = World::resume(&w.save_exact()).expect("both sides of the transfer were kept");
        assert!(r.player.find(Item::Bomb).is_none());
        assert_eq!(r.locker_contents()[0].0, sealed);
        assert!(r.use_locker(sealed));
        assert!(!r.use_locker(sealed));
        assert!(r.player.find(Item::Bomb).is_some());
        r.step(&Input::default());
        let newer = World::resume(&r.save_exact()).unwrap();
        assert!(newer.locker_contents().is_empty());
        assert!(newer.player.find(Item::Bomb).is_some());
    }

    /// Everything the keeper will take, put away.
    fn stows_all(w: &mut World) {
        let (x, y) = crate::land::START;
        w.phase = Phase::Play;
        w.lab_stand(x, y);
        assert!(w.locker_near());
        while let Some((what, _)) = w.locker_choices().into_iter().next() { assert!(w.use_locker(what), "{what:?} was offered"); }
    }
    fn takes_outfit(w: &mut World, kit: u8) { if kit != 0 { w.player.outfit(kit); w.kit_make(); } }
    fn everybody_in_everything() -> impl Iterator<Item = (Delver, u8)> { Delver::ALL.iter().flat_map(|&d| std::iter::once(0).chain(20..=30).map(move |kit| (d, kit))) }

    #[test]
    fn what_everybody_is_given_at_the_gate_does_not_pile_up_in_the_locker() {
        for (delver, kit) in everybody_in_everything() {
            let mut home = crate::home::Home::default();
            for seed in 0..3 {
                let mut w = World::above_as(seed, delver, 0, home, Default::default());
                takes_outfit(&mut w, kit);
                stows_all(&mut w);
                home = w.home.clone();
            }
            assert_eq!(home.lockers.seals.len(), 0, "{} with outfit {kit} left things of the house", delver.info().name);
        }
    }

    #[test]
    fn going_down_and_up_again_does_not_make_the_house_give_twice() {
        // Each delver bare and in plates, and one of them in everything the counter has.
        for (delver, kit) in everybody_in_everything().filter(|&(d, kit)| d == Delver::ALL[0] || matches!(kit, 0 | 25)) {
            let mut w = World::above(7, delver);
            takes_outfit(&mut w, kit);
            // Something of one's own, so that the whole loadout goes down as it is packed from then on.
            w.lab_store(Stuff::Wood, 5);
            stows_all(&mut w);
            for _ in 0..2 {
                w.lab_under();
                w.phase = Phase::Play;
                w.lab_up();
                // What was lent is remembered in either save.
                w.finish_ahead();
                w = World::resume(&w.save_exact()).unwrap();
                stows_all(&mut w);
            }
            assert_eq!(w.locker_contents().iter().map(|c| c.1.as_str()).collect::<Vec<_>>(), ["5 wood"], "{} with outfit {kit}", delver.info().name);
            w.finish_ahead();
        }
    }

    #[test]
    fn a_friend_cannot_put_away_for_you_what_the_house_gave() {
        if !crate::party::SEVERAL { return; }
        let mut w = World::shared_yard(7, Delver::ALL[0]);
        assert!(w.joins(Delver::Pilgrim).is_some());
        w.sit(1);
        takes_outfit(&mut w, 25);
        let (iron, shield) = (w.player.craft.store.of(Stuff::Iron), w.player.gear.shield.take());
        assert!(iron > 0 && shield.is_some() && w.player.craft.store.spend(Stuff::Iron, iron));
        w.sit(0);
        w.player.craft.store.add(Stuff::Iron, iron);
        w.player.gear.shield = shield;
        stows_all(&mut w);
        assert!(w.locker_contents().is_empty(), "{:?}", w.locker_contents());
        // Of ten grains more, ten are their own.
        w.lab_store(Stuff::Iron, 10);
        stows_all(&mut w);
        assert_eq!(w.locker_contents()[0].1, "10 iron");
        assert_eq!(w.player.craft.store.of(Stuff::Iron), iron);
    }
}
