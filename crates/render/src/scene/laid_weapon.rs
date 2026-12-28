//! Present a loose weapon at its release grip until it joins the interpolated world pose.

use super::LOST;
use crate::{grains::Grains, level::Level};
use gem_core::{World, lost::Lost, takes::floor_grip, wield::WeaponLay};
use gem_matter::{Part, R, V, aim, moves::Grip};

const WITHDRAW: f32 = 0.14;

#[derive(Clone, Copy)]
pub(crate) struct Transfer {
    pub lay: WeaponLay,
    pub from: Grip,
    age: f32,
    section: R,
    foreground: bool,
}

impl Transfer {
    pub fn new(lay: WeaponLay, from: Grip) -> Self { Self { lay, from, age: 0., section: R::ID, foreground: false } }

    pub fn with_section(mut self, section: R) -> Self {
        self.section = section;
        self.foreground = true;
        self
    }

    fn duration(self) -> f32 { if self.lay.weapon.needs_both_hands() { 0.48 } else { 0.36 } }

    fn loose(self, world: &World) -> Option<&Lost> {
        world.lost.iter().find(|l| l.id == self.lay.loose && l.figure == self.lay.weapon.figure() && !l.parts.is_empty())
    }

    pub fn step(&mut self, world: &World, dt: f32) -> bool {
        self.age += dt;
        self.age < self.duration() + WITHDRAW && self.loose(world).is_some()
    }

    pub fn live(self, world: &World) -> bool { self.loose(world).is_some() }

    pub fn hidden(self) -> Option<u32> { (self.age < self.duration()).then_some(self.lay.loose) }

    pub fn progress(self) -> f32 { (self.age / self.duration()).clamp(0., 1.) }

    pub fn withdrawal(self) -> f32 { smooth((self.age - self.duration()) / WITHDRAW) }

    fn grip(self, floor: Grip) -> Grip {
        let down = smooth(self.progress());
        let at = self.from.at.lerp(floor.at, down) + V(0., 0., 0.44 * down * (1. - down));
        let roll = self.from.turn.blend(floor.turn, down);
        let direction = roll.2 + V(0., 0., 2.8 * down * (1. - down));
        Grip { at, turn: aim(direction, roll.0) }
    }

    /// The caller hides the normal loose rendering only when this owns the current prop.
    pub fn frame<'a>(self, world: &'a World, level: &Level, alpha: f32, parts: &mut Vec<Part>) -> Option<Frame<'a>> {
        let loose = self.loose(world)?;
        world.lost_parts(loose, alpha, parts);
        let ground = level.ground_at(loose.at.0, loose.at.1);
        let floor = floor_grip(loose.figure, parts, ground)?;
        let t = smooth(self.progress());
        let R(x, y, z) = self.section;
        let section = R(x.lerp(R::ID.0, t), y.lerp(R::ID.1, t), z.lerp(R::ID.2, t));
        let depth = if self.foreground { 0.02 + 0.98 * smooth((self.progress() - 0.18) / 0.82) } else { 1. };
        let mut frame = Frame { loose, ground, floor, grip: self.grip(floor), section, depth, carrying: self.hidden().is_some() };
        if frame.carrying {
            frame.keep_above_floor(level, parts, smooth(self.progress() * 5.));
        }
        Some(frame)
    }
}

pub(crate) struct Frame<'a> {
    loose: &'a Lost,
    ground: f32,
    pub floor: Grip,
    pub grip: Grip,
    section: R,
    depth: f32,
    carrying: bool,
}

impl Frame<'_> {
    fn turn(&self) -> R {
        let rotate = |v| self.grip.turn.go(self.section.go(self.floor.turn.back(v)));
        R(rotate(R::ID.0), rotate(R::ID.1), rotate(R::ID.2))
    }

    fn keep_above_floor(&mut self, level: &Level, parts: &[Part], weight: f32) {
        let turn = self.turn();
        let ground = |p: V| level.ground_at(p.0, p.1);
        let mut lift: f32 = 0.;
        // The point must clear the floor as the blade rolls onto its flat. Permit the same
        // small overlap the physical body already has where it finally settles.
        let slots = &gem_matter::plan(self.loose.figure).slots;
        for (slot, grain) in slots.iter().zip(&self.loose.body.skin).step_by(12) {
            if !grain.held { continue; }
            let at = parts[slot.part as usize].put(slot.at) + V(0., 0., self.ground);
            let swung = self.grip.at + turn.go(at - self.floor.at);
            let settled = (at.2 - ground(at)).min(0.);
            lift = lift.max(ground(swung) + settled - swung.2);
        }
        self.grip.at.2 += lift.min(0.18) * weight;
    }

    pub fn draw(self, parts: &mut [Part], out: &mut Grains) -> Option<u32> {
        if !self.carrying { return None; }
        let turn = self.turn();
        for p in &mut *parts {
            p.at = self.grip.at + turn.go(p.at + V(0., 0., self.ground) - self.floor.at);
            p.turn = turn.then(p.turn);
        }
        let l = self.loose;
        if !out.loose_weapon(l.figure, &l.body, parts, 0., self.depth) {
            out.body(LOST | l.id, l.figure, &l.body, 0., 0., 0., |out, _| {
                out.clear();
                out.extend_from_slice(parts);
            });
        }
        if let Some(fitting) = l.attachment() {
            out.world_fitting(fitting, self.grip.at, turn.then(self.floor.turn));
        }
        Some(l.id)
    }
}

fn smooth(t: f32) -> f32 { gem_matter::smooth(0., 1., t) }

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Delver, Weapon, wield::Hand};

    #[test]
    fn placement_tracks_the_same_loose_weapon_from_the_releasing_seat_to_the_floor() {
        for hand in Hand::ALL {
            let mut world = World::lab(7);
            let seat = world.joins(Delver::Robber).unwrap();
            world.sit(seat);
            world.player.weapons = vec![Weapon::Sword, Weapon::Greatsword];
            assert!(world.equip_in(hand, Weapon::Greatsword).is_empty());
            world.events.clear();
            assert!(world.lay_arm(Weapon::Greatsword));
            let id = world.lost.last().unwrap().id;
            world.sit(0);
            world.hears(0);
            let lay = world.events.iter().find_map(|e| e.weapon_lay()).unwrap();
            assert_eq!(lay, WeaponLay { seat, hand, weapon: Weapon::Greatsword, loose: id });

            let lost = world.lost.last().unwrap();
            let floor = floor_grip(lost.figure, &lost.parts, world.floor.ground_at(lost.at.0, lost.at.1)).unwrap();
            let from = Grip { at: floor.at + V(0., 0.34, 1.), turn: R::ID };
            let mut transfer = Transfer::new(lay, from);
            assert_eq!(transfer.hidden(), Some(id));
            assert_eq!(transfer.grip(floor).at, from.at);
            let release = transfer.duration();
            assert!(transfer.step(&world, release * 0.5));
            let down = transfer.grip(floor).at.2;
            assert!(floor.at.2 < down && down < from.at.2);
            assert!(transfer.step(&world, release * 0.5));
            assert_eq!(transfer.hidden(), None);
            assert!((transfer.grip(floor).at - floor.at).len() < 0.001);
            world.lost.clear();
            assert!(!transfer.step(&world, 0.));
        }
    }
}
