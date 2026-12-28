//! Which weapons are within reach of either hand and the shoulder strap. The weapons themselves stay in the delver's kit.

use super::{DrawFrom, FloorPickup, Hand};
use crate::{Ev, Player, Weapon, World};
use gem_matter::{V, same::Alike};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoadSlot { Left, Back, Right }

impl LoadSlot {
    const fn hand(hand: Hand) -> Self { match hand { Hand::Left => Self::Left, Hand::Right => Self::Right } }
    const fn index(self) -> usize { self as usize }
}

impl Player {
    /// What this button would bring out, or what is already in its hand.
    pub fn loadout_weapon(&self, slot: LoadSlot) -> Option<Weapon> {
        let held = match slot {
            LoadSlot::Back => None,
            LoadSlot::Left => self.weapon_in(Hand::Left),
            LoadSlot::Right => self.weapon_in(Hand::Right),
        };
        held.filter(|&w| !self.fits_back(w)).or_else(|| {
            self.wield.active.quick[slot.index()].filter(|w| self.weapons.contains(w))
        }).or_else(|| (slot == LoadSlot::Back).then(|| Hand::ALL.into_iter()
            .filter_map(|side| self.weapon_in(side)).find(|&w| self.fits_back(w))).flatten())
    }

    /// What is secured diagonally behind the shoulders, apart from the satchel.
    pub fn back_weapon(&self) -> Option<Weapon> {
        self.wield.active.quick[LoadSlot::Back.index()].filter(|&w| self.weapons.contains(&w) && !self.arm_assigned(w))
    }

    /// A named polearm or oversized frame, or a solid find with as much reach as a pole.
    pub fn fits_back(&self, weapon: Weapon) -> bool {
        if weapon != Weapon::Found { return weapon.sling().is_none(); }
        self.gear.piece.as_ref().is_some_and(|p| p.holds.is_none() && p.is.reach >= crate::tuning::takes::ARM + crate::tuning::takes::POLE)
    }

    pub(crate) fn forget_loadout(&mut self, weapon: Weapon) {
        for w in &mut self.wield.active.quick { if *w == Some(weapon) { *w = None; } }
    }

    pub(crate) fn has_loadout(&self) -> bool { self.wield.active.quick.iter().any(Option::is_some) }

    pub(crate) fn loadout_sane(&self) -> bool {
        let quick = self.wield.active.quick;
        quick.iter().enumerate().all(|(k, w)| w.is_none_or(|w| {
            self.weapons.contains(&w) && !quick[..k].contains(&Some(w)) && self.fits_back(w) == (k == LoadSlot::Back.index())
        }))
    }
}

#[derive(Clone, Copy)]
struct Parking {
    quick: [Option<Weapon>; 3],
    hands: [Option<Weapon>; 2],
}

impl Parking {
    fn for_player(p: &Player) -> Self {
        Self { quick: p.wield.active.quick, hands: [None; 2] }
    }

    fn put(&mut self, slot: LoadSlot, weapon: Weapon) {
        for w in &mut self.quick { if *w == Some(weapon) { *w = None; } }
        self.quick[slot.index()] = Some(weapon);
    }

    /// All the old grips have somewhere to go before any of them move.
    fn park(&mut self, w: &World, side: Hand, weapon: Weapon, keep: bool) -> Result<(), &'static str> {
        let p = &w.player;
        if weapon == Weapon::Staff && w.planted_staff().is_some() { return Err("Take up the planted staff first."); }
        if p.fits_back(weapon) {
            let slot = LoadSlot::Back;
            if self.quick[slot.index()].is_some_and(|old| old != weapon) { return Err("The shoulder strap is full."); }
            self.put(slot, weapon);
        } else {
            let slot = LoadSlot::hand(side);
            if keep { self.put(slot, weapon); }
            if !p.wears_satchel() && !(weapon.sling() == Some(0) || keep && weapon == Weapon::Found && p.gear.piece.as_ref().is_some_and(|p| p.holds.is_none())) {
                return Err("Put on your satchel before stowing that weapon.");
            }
        }
        self.hands[side.index()] = Some(weapon);
        Ok(())
    }

    fn apply(self, w: &mut World, drawing: Option<(Hand, Weapon)>) -> (f32, Option<(Weapon, DrawFrom)>) {
        w.player.wield.active.quick = self.quick;
        w.player.wield.set_lift(None);
        let shown = Hand::ALL.map(|side| self.hands[side.index()].filter(|&weapon| w.player.visible_weapon_in(side) == Some(weapon)));
        for side in Hand::ALL {
            if let Some(weapon) = self.hands[side.index()] { w.clear_weapon_in(side, weapon); }
        }
        let [hip, strap] = w.player.slung_without(drawing.map(|d| d.1));
        let back = w.player.back_weapon();
        let (mut takes, mut stowed) = (0., None);
        for side in Hand::ALL {
            let Some(weapon) = shown[side.index()] else { continue };
            let to = if Some(weapon) == back { DrawFrom::Shoulder }
                else if Some(weapon) == hip { DrawFrom::Hip }
                else if Some(weapon) == strap { DrawFrom::Back }
                else { DrawFrom::Carried };
            if drawing.is_some_and(|d| d.0 == side) { stowed = Some((weapon, to)); }
            else { takes = takes.larger(w.show_stow(side, weapon, to)); }
        }
        (takes, stowed)
    }
}

impl World {
    fn loadout_check(&self) -> Result<(), &'static str> {
        if self.can_move_weapon() && !self.player.climbing() && !self.player.motion.swim { Ok(()) }
        else { Err("Finish what your hands are doing first.") }
    }

    /// Where all that is in the hands would go, or why it cannot.
    fn parks_all(&self) -> Result<Parking, &'static str> {
        self.loadout_check()?;
        let mut park = Parking::for_player(&self.player);
        for side in Hand::ALL {
            if let Some(weapon) = self.player.weapon_in(side) { park.park(self, side, weapon, true)?; }
        }
        Ok(park)
    }

    /// Whether the weapon in hand is the last of the row, or the first for whoever goes `back` through it, and all that is held can be put
    /// away. With fewer buttons the hands are emptied there, before the row begins again.
    pub fn at_last_weapon(&self, back: bool) -> bool {
        let (p, grounded) = (&self.player, self.arm_on_floor());
        let mut row = p.weapons.iter().copied().filter(|&w| Some(w) != grounded);
        let end = if back { row.next() } else { row.next_back() };
        end.is_some() && end == p.visible_weapon_in(p.weapon_hand()) && self.parks_all().is_ok()
    }

    /// Put both weapons away as one operation. All remain part of the kit.
    pub fn sheath_loadout(&mut self) -> String {
        let change = (|| {
            let park = self.parks_all()?;
            let (takes, _) = park.apply(self, None);
            self.empty_weapon_hand();
            if self.player.fist_hand().is_none() {
                if self.player.lamp_hand() == Hand::Right { (self.player.lamp_up, self.player.raise) = (false, 0.); }
                self.clear_support(Hand::Right);
            }
            self.player.ready_at = self.player.ready_at.larger(self.time + takes);
            Ok(())
        })();
        change.err().unwrap_or("").into()
    }

    /// From the satchel, assign the chosen weapon to this hand. Its former neighbour is put away first.
    pub fn assign_loadout(&mut self, hand: Hand, weapon: Weapon) -> String {
        self.draw_loadout(hand, weapon).err().unwrap_or("").into()
    }

    /// Put this carried weapon on the shoulder strap, if that place is free.
    pub fn assign_back(&mut self, weapon: Weapon) -> String {
        let change = (|| {
            self.loadout_check()?;
            let p = &self.player;
            if !p.weapons.contains(&weapon) || self.arm_on_floor() == Some(weapon) { return Err("You do not carry that weapon."); }
            if !p.fits_back(weapon) { return Err("This weapon does not fit the shoulder strap."); }
            if weapon == Weapon::Staff && self.planted_staff().is_some() { return Err("Take up the planted staff first."); }
            let mut park = Parking::for_player(p);
            if park.quick[LoadSlot::Back.index()].is_some_and(|old| old != weapon) { return Err("The shoulder strap is full."); }
            if let Some(side) = Hand::ALL.into_iter().find(|&h| p.weapon_in(h) == Some(weapon)) { park.park(self, side, weapon, true)?; }
            else { park.put(LoadSlot::Back, weapon); }
            let (takes, _) = park.apply(self, None);
            self.player.ready_at = self.player.ready_at.larger(self.time + takes);
            Ok(())
        })();
        change.err().unwrap_or("").into()
    }

    fn draw_loadout(&mut self, hand: Hand, weapon: Weapon) -> Result<(), &'static str> {
        self.loadout_check()?;
        let p = &self.player;
        if !p.weapons.contains(&weapon) { return Err("You do not carry that weapon."); }
        if weapon == Weapon::Staff && self.planted_staff().is_some() { return Err("Take up the planted staff first."); }
        let mut floor = None;
        let from = if self.arm_on_floor() == Some(weapon) {
            let id = self.open_pack().filter(|&i| self.satchel_arm(i) == Some(weapon)).ok_or("Get closer to your satchel first.")?;
            let (_, mid, turn) = self.goods_lie(id).ok_or("The satchel is moving.")?;
            let grip = crate::bags::satchel_arm_grip(mid + V(0., 0., self.floor.ground_at(mid.0, mid.1)), turn);
            floor = Some((id, grip));
            DrawFrom::Floor
        } else if p.weapon_in(hand.other()) == Some(weapon) { DrawFrom::OtherHand }
        else { p.draw_mount(weapon) };
        let big = p.fits_back(weapon);
        let mut park = Parking::for_player(p);
        if big && park.quick[LoadSlot::Back.index()] == Some(weapon) { park.quick[LoadSlot::Back.index()] = None; }
        if let Some(old) = p.weapon_in(hand).filter(|&w| w != weapon) { park.park(self, hand, old, big)?; }
        let other = hand.other();
        if let Some(old) = p.weapon_in(other).filter(|&w| w != weapon && (big || weapon.needs_both_hands() || w.needs_both_hands() || p.fits_back(w))) {
            park.park(self, other, old, true)?;
        }
        if big {
            if park.quick[LoadSlot::Back.index()].is_none() { park.put(LoadSlot::Back, weapon); }
        } else { park.put(LoadSlot::hand(hand), weapon); }

        let (takes, stowed) = park.apply(self, Some((hand, weapon)));
        if let Some((id, _)) = floor { self.floor.things[id].v = 0; }
        let draw = self.equip_ready(hand, weapon, Some(from), stowed);
        if big || weapon.needs_both_hands() || self.player.visible_weapon_in(hand.other()).is_none() || floor.is_some() {
            self.select_weapon_hand(hand);
        }
        if let Some((_, grip)) = floor { self.events.push(FloorPickup { seat: self.seated(), hand, weapon, grip }.event()); }
        let ready = self.time + takes.larger(draw.map_or(0., |draw| draw.ready_time()));
        if self.player.weapon_hand() == hand || takes > 0. {
            self.player.ready_at = self.player.ready_at.larger(ready);
        }
        if self.player.weapon_hand() != hand {
            self.player.wield.spare_ready = self.player.wield.spare_ready.larger(ready);
        }
        Ok(())
    }

    fn toggle_side(&mut self, hand: Hand) -> Result<(), &'static str> {
        self.loadout_check()?;
        let p = &self.player;
        if let Some(weapon) = p.visible_weapon_in(hand) {
            if p.fits_back(weapon) { return Err("Use the back slot to stow this weapon."); }
            let mut park = Parking::for_player(p);
            park.park(self, hand, weapon, true)?;
            let (takes, _) = park.apply(self, None);
            if hand == self.player.weapon_hand() {
                self.player.ready_at = self.player.ready_at.larger(self.time + takes);
            } else {
                self.player.wield.spare_ready = self.player.wield.spare_ready.larger(self.time + takes);
            }
            return Ok(());
        }
        let weapon = p.loadout_weapon(LoadSlot::hand(hand)).ok_or("Assign a weapon to this hand from the satchel first.")?;
        self.draw_loadout(hand, weapon)
    }

    fn toggle_back(&mut self) -> String {
        let p = &self.player;
        if let Some(weapon) = p.back_weapon() {
            let hand = Hand::ALL.into_iter().find(|&h| p.weapon_in(h).is_some_and(|w| p.fits_back(w))).unwrap_or(Hand::Right);
            return self.assign_loadout(hand, weapon);
        }
        match p.loadout_weapon(LoadSlot::Back) {
            Some(weapon) => self.assign_back(weapon),
            None => "Assign an oversized weapon to the back from the satchel first.".into(),
        }
    }

    pub(crate) fn loadout_control(&mut self, command: u8) {
        let said = match command {
            1 => self.toggle_side(Hand::Left).err().unwrap_or("").into(),
            2 => self.toggle_back(),
            3 => self.toggle_side(Hand::Right).err().unwrap_or("").into(),
            4 => self.sheath_loadout(),
            _ => return,
        };
        self.loadout_notice(said);
    }

    pub(crate) fn loadout_notice(&mut self, said: String) {
        if said.is_empty() { return; }
        self.say(said);
        self.emit(Ev::Deny, self.player.x, self.player.y, 0.);
    }
}
