//! Sealed lockers by the courtyard gate. The doors are ordinary chests. The keeper
//! records what is behind each seal, including the actual grains of looted armour.
use gem_matter::same::Same;
use crate::{Act, Item, Phase, Weapon, World};
use crate::ether::Body;
use crate::gear::ironwork::Fitting;
use crate::make::Make;
use crate::map::{Thing, ThingKind, SOLID};
use crate::nav::clear;
use crate::pack::{In, Out, Pack};
use crate::takes::{Piece, Wear};
use gem_matter::Figure;

const MARK: i32 = -353;
const SPACE: usize = 24;
const REACH: f32 = 2.;
const MAX_ENTRY: usize = 192 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Locker {
    Supply(usize, Item),
    Find(Weapon, u32),
    Arm(Weapon),
    Plates,
    Shield,
    Take(u32),
}
crate::pack::pack_enum!(Locker { Supply(at, item), Find(weapon, mark), Arm(weapon), Plates, Shield, Take(id) });
impl Locker {
    pub fn text(self) -> String { encode(&self) }
    pub fn read(s: &str) -> Option<Self> { decode(s, 64) }
}

enum Parcel {
    Supply(Item),
    Find(Weapon, Make),
    Arm(Weapon, Wear, Fitting),
    Loose(Piece, Wear),
    Plates(u8, (Figure, Body)),
    Shield(Option<Body>),
}
crate::pack::pack_enum!(Parcel { Supply(item), Find(weapon, make), Arm(weapon, wear, fitting), Loose(piece, wear), Plates(lining, suit), Shield(body) });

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
        (v.seals.len() <= SPACE * crate::party::PARTY_MAX && v.seals.iter().all(|(seat, id, data)| {
            *seat < crate::party::PARTY_MAX && *id > 0 && *id <= v.serial && data.len() <= MAX_ENTRY
        })).then_some(v)
    }
    pub(crate) fn written(&self) -> bool { self.serial != 0 }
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
        if p.gear.plates.is_some() { rows.push((Locker::Plates, format!("{} armour", p.gear.armour_weight().name()))); }
        if p.gear.shield.is_some() { rows.push((Locker::Shield, "Shield".into())); }
        rows
    }

    pub fn locker_contents(&self) -> Vec<(Locker, String)> {
        self.home.lockers.seals.iter().filter(|(seat, _, _)| *seat == self.seated()).filter_map(|(_, id, data)| {
            let parcel: Parcel = decode(data, MAX_ENTRY)?;
            let name = match parcel {
                Parcel::Supply(i) => self.short_name(i),
                Parcel::Find(w,m) => m.name(w),
                Parcel::Arm(w, wear, _) => wear.made.map_or_else(|| w.info().name.into(), |m| m.name(w)),
                Parcel::Loose(p, _) => p.is.name.into(),
                Parcel::Plates(_, _) => "Suit of plates".into(),
                Parcel::Shield(_) => "Shield".into(),
            };
            Some((Locker::Take(*id), name))
        }).collect()
    }

    pub fn use_locker(&mut self, action: Locker) -> bool {
        if !self.locker_near() || matches!(self.player.act, Act::Kick | Act::Attack) { return false; }
        let owner = self.seated();
        if let Locker::Take(id) = action {
            let Some(k) = self.home.lockers.seals.iter().position(|(s,n,_)| *s == owner && *n == id) else { return false };
            let Some(parcel): Option<Parcel> = decode(&self.home.lockers.seals[k].2, MAX_ENTRY) else { return false };
            if !self.take_parcel(parcel) { return false; }
            self.home.lockers.seals.remove(k);
        } else {
            if self.home.lockers.serial == u32::MAX || self.home.lockers.seals.iter().filter(|(s,_,_)| *s == owner).count() >= SPACE { return false; }
            let Some(parcel) = self.make_parcel(action) else { return false };
            let text = encode(&parcel);
            if text.len() > MAX_ENTRY { self.take_parcel(parcel); return false; }
            self.home.lockers.serial += 1;
            let id = self.home.lockers.serial;
            self.home.lockers.seals.push((owner,id,text));
        }
        // The fallback save includes both sides of the transfer, even if the exact save runs out of space.
        self.write_checkpoint();
        true
    }

    fn make_parcel(&mut self, action: Locker) -> Option<Parcel> {
        match action {
            Locker::Supply(slot,i) if self.player.at(slot) == Some(i) => Some(Parcel::Supply(self.player.take_from(slot)?)),
            Locker::Find(w, mark) => self.player.loot.unpack_find(w, mark).map(|m| Parcel::Find(w,m)),
            Locker::Arm(w) if self.player.weapons.contains(&w) && self.player.weapons.iter().any(|a| *a != w && Some(*a) != self.arm_on_floor()) && Some(w) != self.arm_on_floor() => {
                if w == Weapon::Found { let (p, wear) = self.unhands()?; return Some(Parcel::Loose(p,wear)); }
                if w == Weapon::Staff && self.planted_staff().is_some() { return None; }
                self.clear_other_weapon(w);
                let grounded = self.arm_on_floor();
                self.player.weapons.retain(|a| *a != w);
                if self.player.weapon == w && let Some(&next) = self.player.weapons.iter().find(|a| Some(**a) != grounded) { self.draws(next); }
                let p = &mut self.player;
                let k = w as usize;
                let gear = &mut p.gear;
                let wear = Wear { dull: std::mem::take(&mut gear.dull[k]), blade: std::mem::take(&mut gear.blades[k]),
                    temper: std::mem::take(&mut gear.irons.temper[k]), edge: gear.bound.edges[k].take(),
                    coat: gear.bound.coats[k].take(), made: p.loot.take(w), laid: true };
                Some(Parcel::Arm(w, wear, std::mem::take(&mut gear.fittings[k])))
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
            Parcel::Arm(w, wear, fitting) if w != Weapon::Found && !p.weapons.contains(&w) => {
                p.weapons.push(w);
                let k = w as usize;
                let g = &mut p.gear;
                (g.dull[k], g.blades[k], g.irons.temper[k], g.bound.edges[k], g.bound.coats[k], g.fittings[k])
                    = (wear.dull, wear.blade, wear.temper, wear.edge, wear.coat, fitting);
                if let Some(m) = wear.made { crate::loot::Loot::put(&mut p.loot, w, m); }
            }
            Parcel::Loose(piece, wear) if p.gear.piece.is_none() => self.into_hand(piece,wear,None),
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
}
