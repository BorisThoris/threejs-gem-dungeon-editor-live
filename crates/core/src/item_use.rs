//! The belt holds an item until the moment the hands actually use it.

use gem_matter::same::Alike;
use crate::{Act, Ev, Input, Item, Phase, World};
use crate::data::{Charge, Family};
use crate::map::{RoomKind, ThingKind};
use crate::tuning::{item_use::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemUse {
    pub item: Item,
    pub slot: u8,
    pub ticks: u8,
}
crate::pack::pack!(ItemUse { item, slot, ticks });

impl ItemUse {
    fn timing(self) -> (u8, u8) {
        match self.item.info().family { Family::Potion => DRINK, Family::Scroll => READ, Family::Device => SET, Family::Bomb => LIGHT, Family::Throw => THROW }
    }
    pub fn spent(self) -> bool { self.ticks >= self.timing().0 }
    pub fn progress(self) -> f32 { self.ticks as f32 / self.timing().0 as f32 }
    pub fn recovery(self) -> f32 { self.ticks.saturating_sub(self.timing().0) as f32 / (self.timing().1 - self.timing().0) as f32 }
    pub fn verb(self) -> &'static str { match self.item.info().family { Family::Potion => "Drinking", Family::Scroll => "Reading", Family::Device => "Setting", Family::Bomb => "Lighting", Family::Throw => "Throwing" } }
    pub(crate) fn sane(self) -> bool { self.slot < 16 && self.ticks < self.timing().1 }
}

impl World {
    /// Start with the item still in its place. The same action comes from the belt and from an open satchel.
    pub fn use_item(&mut self, i: usize) -> String {
        if self.phase != Phase::Play { return String::new(); }
        let p = &self.player;
        if p.using.is_some() { return "Already using an item.".into(); }
        if matches!(p.act, Act::Attack | Act::Kick | Act::Hurt | Act::Dead) || p.arms.load > 0. || (p.arms.draw > 0. && !p.crossbow_loaded()) || p.arms.wedged || p.craft.held > 0. {
            return "Your hands are busy.".into();
        }
        let Some(item) = p.at(i).filter(|_| i < 16) else { return "That slot is empty.".into() };
        if let Some(why) = self.item_refusal(item) { return why.into(); }
        let (x, y) = (p.x, p.y);
        self.player.wield.clear_attack();
        self.player.arms.clear_grip();
        self.player.using = Some(ItemUse { item, slot: i as u8, ticks: 0 });
        self.emit(Ev::ItemReady, x, y, item as usize as f32);
        String::new()
    }

    fn item_refusal(&self, item: Item) -> Option<&'static str> {
        let p = &self.player;
        if item == Item::Wardstone && p.room < 0 { return Some("A ward stone wants a room around it."); }
        if item == Item::Healing && self.knows(item) && p.lives == p.max_lives
            && crate::wounds::Ail::ALL.iter().all(|&a| p.wounds.of(a) == 0.) { return Some("You are already well."); }
        None
    }

    /// The hands can stop before the effect, or finish once it has happened.
    pub(crate) fn item_step(&mut self, input: &Input) -> Input {
        let Some(mut work) = self.player.using.take() else { return *input };
        if matches!(self.player.act, Act::Hurt | Act::Dead) { return *input; }
        if !work.spent() && (input.attack || input.offhand || input.kick || input.heavy || input.power || input.bag || input.toss) {
            self.say("Item use cancelled.");
            return *input;
        }
        let was_spent = work.spent();
        work.ticks += 1;
        if !was_spent && work.spent() {
            if self.player.at(work.slot as usize) != Some(work.item) { return *input; }
            if let Some(why) = self.item_refusal(work.item) { self.say(why); self.emit(Ev::Deny, self.player.x, self.player.y, 0.); return *input; }
            self.apply_item(work.slot as usize, work.item);
        }
        if work.ticks >= work.timing().1 { return *input; }
        self.player.using = Some(work);
        Input { mx: input.mx, my: input.my, aim: input.aim, pitch: input.pitch, ..Default::default() }
    }

    fn apply_item(&mut self, i: usize, item: Item) {
        if item == Item::ThrowingStar {
            // The aimed cast owns the removal as well as the flight.
            self.throw_item(i, 2);
            return;
        }
        let (x, y, time) = (self.player.x, self.player.y, self.time);
        let charge = self.lore.charge[item as usize];
        let room = self.player.room;
        self.player.take_from(i);
        let new = !self.knows(item);
        self.know(item);
        let info = item.info();
        match info.family {
            Family::Potion => self.emit(Ev::Drink, x, y, item as usize as f32),
            Family::Scroll => self.emit(Ev::Read, x, y, item as usize as f32),
            _ => {}
        }
        if new { self.say(format!("It was a {}. {}", info.name, info.blurb)); }
        let lasts = |s: f32| time + s * if info.cruel { 2. - charge.scale() } else { charge.scale() };
        match item {
            Item::Healing => {
                let n = if charge == Charge::Blessed { 2 } else { 1 };
                self.player.lives = (self.player.lives + n).smaller(self.player.max_lives);
                self.wounds_mend();
                self.emit(Ev::Heal, x, y, n as f32);
            }
            Item::Swiftness => { self.player.swift_until = lasts(SWIFT_S); self.player.mire_until = 0.; }
            Item::Mire => { self.player.mire_until = lasts(MIRE_S); self.player.swift_until = 0.; }
            Item::Gloom => { self.player.gloom_until = lasts(GLOOM_S); self.player.lamp_up = false; self.player.raise = 0.; }
            Item::Mapping => { self.mapped = true; for r in &mut self.floor.rooms { if r.kind != RoomKind::Secret { r.charted = true; } } }
            Item::Dread => { self.rouse(2.); self.lure_far(ECHO_S * 0.7); }
            Item::Echoes => self.lure_far(ECHO_S * charge.scale()),
            Item::Banish => { self.rouse(-3. * charge.scale()); self.banish_warden(); }
            Item::Avarice => { let n = match charge { Charge::Blessed => 3, Charge::Plain => 2, Charge::Cursed => 1 }; self.player.gems += n; self.stats.taken += n; self.emit(Ev::Gem, x, y, n as f32); self.rouse(2.); }
            Item::Snare => { let id = self.lay_item(ThingKind::Snare); self.emit(Ev::SnareSet, x, y, id as f32); if self.wire_pulls(id) { self.say("The wire runs to the bow."); } }
            Item::Rattle => { self.set_down(ThingKind::Rattle, x, y, self.player.room.max(0) as usize); self.emit(Ev::Rattle, x, y, 0.); self.noise(x, y, noise::RATTLE, false); self.rouse(1.); }
            Item::Wardstone => {
                self.lay_item(ThingKind::Ward);
                self.sim.wards.clear();
                self.sim.wards.push((room as usize, time + WARD_S * charge.scale()));
                self.sim.dirty = true;
                self.emit(Ev::WardSet, x, y, 0.);
            }
            Item::Bomb => { let id = self.lay_item(ThingKind::Bomb); self.floor.things[id].on = true; self.floor.things[id].t = BOMB_FUSE; self.emit(Ev::BombLit, x, y, 0.); }
            Item::ThrowingStar => {},
        }
        if charge == Charge::Cursed { self.noise(x, y, noise::SPRINT, true); }
    }
    fn lay_item(&mut self, kind: ThingKind) -> usize { let (x, y, r) = (self.player.x, self.player.y, self.player.room.max(0) as usize); self.floor.add_thing(kind, x, y, r).id }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, map::ThingKind};

    fn belt() -> World {
        let mut w = World::new(5, Delver::Vagrant);
        w.mobs.clear();
        w.player.items = vec![Item::Healing, Item::Mapping, Item::Snare, Item::Bomb];
        w.player.lives = w.player.max_lives - 1;
        w
    }
    fn tick(w: &mut World, input: Input) { w.events.clear(); w.step(&input); }
    fn wait(w: &mut World, n: u8) { for _ in 0..n { tick(w, Input::default()); } }

    #[test]
    fn the_effect_waits_for_the_hands_and_survives_a_save() {
        let mut w = belt();
        tick(&mut w, Input { slot: 1, ..Input::default() });
        wait(&mut w, DRINK.0 - 1);
        assert_eq!(w.player.at(0), Some(Item::Healing));
        assert_eq!(w.player.lives, w.player.max_lives - 1);
        let mut back = World::save_unpack(&w.save_pack()).0.expect("the wind-up is kept");
        assert_eq!(back.player.using, w.player.using);
        wait(&mut back, 1);
        assert_eq!(back.player.lives, back.player.max_lives);
        assert_eq!((back.player.at(0), back.player.at(1)), (None, Some(Item::Mapping)));
        assert_eq!(back.events.iter().filter(|e| e.kind == Ev::Heal).count(), 1);
        let mut back = World::save_unpack(&back.save_pack()).0.expect("the recovery is kept");
        wait(&mut back, DRINK.1);
        assert_eq!(back.player.using, None);
        assert_eq!(back.player.at(1), Some(Item::Mapping));
        assert!(!back.events.iter().any(|e| e.kind == Ev::Heal));
    }

    #[test]
    fn moving_the_item_or_kicking_before_the_effect_keeps_it() {
        let mut w = belt();
        tick(&mut w, Input { slot: 1, ..Input::default() });
        wait(&mut w, 7);
        tick(&mut w, Input { kick: true, ..Input::default() });
        assert_eq!((w.player.using, w.player.at(0)), (None, Some(Item::Healing)));
        wait(&mut w, 60);
        tick(&mut w, Input { slot: 1, ..Input::default() });
        w.swap(0, 3);
        assert_eq!((w.player.using, w.player.at(3)), (None, Some(Item::Healing)));
        wait(&mut w, DRINK.1);
        assert_eq!(w.player.lives, w.player.max_lives - 1);
    }

    #[test]
    fn scrolls_and_devices_commit_on_their_own_beats() {
        let mut w = belt();
        for (slot, (effect, end), event) in [(2, READ, Ev::Read), (3, SET, Ev::SnareSet), (4, LIGHT, Ev::BombLit)] {
            tick(&mut w, Input { slot, ..Input::default() });
            wait(&mut w, effect - 1);
            assert!(w.player.at(slot as usize - 1).is_some());
            wait(&mut w, 1);
            assert_eq!(w.player.at(slot as usize - 1), None);
            assert!(w.events.iter().any(|e| e.kind == event), "slot {slot}");
            wait(&mut w, end - effect);
        }
        assert!(w.mapped);
        assert!(w.floor.things.iter().any(|t| t.kind == ThingKind::Bomb && t.on && !t.gone));
    }

    #[test]
    fn each_seat_keeps_its_own_item_in_its_own_hands() {
        let mut w = World::party(5, &[Delver::Vagrant, Delver::Robber]);
        w.mobs.clear();
        w.by(1, |w| {
            w.player.items = vec![Item::Healing];
            w.player.gaps = 0;
            w.player.lives = w.player.max_lives - 1;
        });
        w.step_party(&[Input::default(), Input { slot: 1, ..Input::default() }]);
        assert!(w.seat(0).using.is_none() && w.seat(1).using.is_some());
        let mut w = World::party_unpack(&w.party_pack()).expect("both seats come back");
        wait(&mut w, DRINK.0);
        assert!(w.seat(0).using.is_none() && w.seat(1).using.is_some_and(|u| u.spent()));
        assert_eq!(w.seat(1).lives, w.seat(1).max_lives);
        assert_eq!(w.seat(1).at(0), None);
    }

    #[test]
    fn a_hit_before_a_draught_stays_the_hand() {
        let mut w = belt();
        w.know(Item::Healing);
        w.player.lives = w.player.max_lives;
        assert_eq!(w.use_item(0), "You are already well.");
        w.player.lives -= 1;
        tick(&mut w, Input { slot: 1, ..Input::default() });
        wait(&mut w, DRINK.0 - 1);
        w.lose(1, "a blow", gem_matter::Stuff::Iron, w.player.x, w.player.y);
        assert_eq!((w.player.using, w.player.at(0)), (None, Some(Item::Healing)));
        wait(&mut w, DRINK.1);
        assert_eq!(w.player.lives, w.player.max_lives - 2);
    }

}
