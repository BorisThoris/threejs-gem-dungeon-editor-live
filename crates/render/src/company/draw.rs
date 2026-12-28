//! Where the hands and weapons travel while somebody else changes what they hold.

use gem_core::wield::{DrawFrom, Hand, WeaponDraw};
use gem_core::{Event, Weapon};
use gem_matter::{V, aim, moves::Grip};

#[derive(Default)]
pub(super) struct Draws {
    by: [Option<Transfer>; 2],
    pub stows: crate::stow::Stows,
}

#[derive(Clone, Copy)]
struct Transfer {
    draw: WeaponDraw,
    time: f32,
    floor: Option<Grip>,
}

#[derive(Clone, Copy)]
pub(super) enum Reach {
    Place(DrawFrom, f32),
    Between { from: Option<DrawFrom>, to: DrawFrom, u: f32 },
    Pass { from: Hand, to: Hand, u: f32, high: bool },
    Meet { from: Hand, u: f32 },
}

#[derive(Clone, Copy)]
pub(super) struct Moving {
    pub weapon: Option<Weapon>,
    pub reach: Reach,
    pub fixed: Option<DrawFrom>,
    pub putting: Option<DrawFrom>,
    pub floor: Option<Grip>,
}

impl Moving {
    /// The incoming weapon waits on the floor while the outgoing weapon is still in the hand.
    pub fn floor_during_stow(self) -> Option<Grip> { self.floor.filter(|_| self.putting.is_some()) }

    pub fn heavy_lift(self) -> Option<(Weapon, f32)> {
        self.floor?;
        let Reach::Place(DrawFrom::Floor, down) = self.reach else { return None };
        let weapon = self.weapon.filter(|w| matches!(w, Weapon::Greatsword | Weapon::Maul))?;
        Some((weapon, 1. - down))
    }
}

pub(super) fn in_body(grip: Grip, origin: V, face: f32) -> Grip {
    let turn = gem_matter::yaw(-face);
    Grip { at: turn.go(grip.at - origin), turn: turn.then(grip.turn) }
}

#[derive(Clone, Copy)]
pub(super) struct Mounts {
    pub hip: Grip,
    pub satchel: Grip,
    pub shoulder: Grip,
}

impl Mounts {
    pub fn new(bob: f32, bag: V, wearing: bool) -> Self {
        let hip = Grip { at: V(-0.10, 0.32, 0.82 + bob), turn: aim(V(-0.20, 0.04, -1.), V(-1., 0., 0.)) };
        let satchel = Grip { at: bag + V(-0.15, -0.23, 0.38), turn: aim(V(0., 0.64, -1.), V(-1., 0., 0.)) };
        // The large arm crosses from the right shoulder past the left hip, over the leather and its own strap.
        let behind = if wearing { -0.40 } else { -0.10 };
        let shoulder = Grip { at: bag + V(behind, 0.28, 0.49), turn: aim(V(0., -0.74, -1.), V(0., 1., 0.)) };
        Self { hip, satchel, shoulder }
    }
}

fn smooth(t: f32) -> f32 { t * t * (3. - 2. * t) }

pub(super) fn carry(from: Grip, to: Grip, u: f32, rise: f32) -> Grip {
    let t = smooth(u);
    Grip { at: from.at.lerp(to.at, t) + V(0.26, 0., rise) * (4. * t * (1. - t)),
        turn: from.turn.blend(to.turn, t) }
}

impl Reach {
    pub fn grip(self, hand: Hand, ready: [Grip; 2], mounts: Mounts, floor: Option<Grip>) -> Grip {
        let own = ready[hand.other().index()];
        let (goal, t, arc) = match self {
            Self::Place(place, t) => {
                let side = if hand == Hand::Right { 1. } else { -1. };
                let (goal, arc) = match place {
                    DrawFrom::Hip => (mounts.hip, V(0.13, 0.13, 0.12)),
                    DrawFrom::Back => (mounts.satchel, V(0.07, -0.12, 0.48)),
                    DrawFrom::Shoulder => (mounts.shoulder, V(0.19, 0.16, 0.45)),
                    DrawFrom::Floor => (
                        floor.unwrap_or_else(|| Grip { at: V(0.49, side * 0.20, 0.33), turn: aim(V(1., 0., -0.24), V(0., 0., 1.)) }),
                        V(0.13, 0., 0.07),
                    ),
                    _ => (Grip { at: V(0.03, side * 0.33, mounts.hip.at.2 - 0.12), turn: mounts.hip.turn }, V(0.13, side * 0.11, 0.)),
                };
                if t == 1. { return goal; }
                (goal, smooth(t), arc)
            }
            Self::Between { from, to, u } => {
                let t = smooth(u);
                let from = from.map_or(own, |place| Self::Place(place, 1.).grip(hand, ready, mounts, floor));
                let to = Self::Place(to, 1.).grip(hand, ready, mounts, floor);
                return Grip { at: from.at.lerp(to.at, t) + V(0.16, 0., 0.) * (4. * t * (1. - t)),
                    turn: from.turn.blend(to.turn, t) };
            }
            Self::Meet { from, u } => {
                let to = from.other();
                let middle = Self::Pass { from, to, u: 0.5, high: true }.grip(hand, ready, mounts, floor);
                let t = smooth(if hand == from { 2. * (1. - u) } else { 2. * u });
                return Grip { at: own.at.lerp(middle.at, t), turn: own.turn.blend(middle.turn, t) };
            }
            Self::Pass { from, to, u, high } => {
                let (start, end) = (ready[from.other().index()], ready[to.other().index()]);
                return carry(start, end, u, if high { 0.11 } else { -0.07 });
            }
        };
        Grip { at: own.at.lerp(goal.at, t) + arc * (4. * t * (1. - t)), turn: own.turn.blend(goal.turn, t) }
    }

    pub fn bending(self) -> f32 {
        match self {
            Self::Place(DrawFrom::Floor, down) => smooth(down),
            Self::Between { to: DrawFrom::Floor, u, .. } => smooth(u),
            _ => 0.,
        }
    }
}

impl Draws {
    pub fn step(&mut self, w: [Option<Weapon>; 2], events: &[Event], seat: usize, dt: f32, show: [bool; 2]) {
        let can_show = |draw: WeaponDraw| show[draw.hand.index()] && (draw.from != DrawFrom::OtherHand || show[draw.hand.other().index()]);
        for slot in &mut self.by {
            if let Some(Transfer { draw, time: age, .. }) = slot {
                *age += dt;
                if !can_show(*draw) || w[draw.hand.index()] != Some(draw.weapon) || *age >= draw.ready_time() { *slot = None; }
            }
        }
        let draws = events.iter().filter_map(|e| e.weapon_draw()).filter(|d| d.seat == seat && can_show(*d) && w[d.hand.index()] == Some(d.weapon));
        for draw in draws {
            if draw.from == DrawFrom::OtherHand || self.by.iter().flatten().any(|d| d.draw.from == DrawFrom::OtherHand) {
                self.by = Default::default();
            }
            let floor = if draw.from == DrawFrom::Floor {
                events.iter().rev().filter_map(|e| e.floor_pickup())
                    .find(|p| p.seat == seat && p.hand == draw.hand && p.weapon == draw.weapon)
                    .map(|p| p.grip)
            } else { None };
            self.by[draw.hand.index()] = Some(Transfer { draw, time: 0., floor });
        }
    }

    pub fn moving(&self, hand: Hand) -> Option<Moving> {
        if let Some(Transfer { draw, time: age, .. }) = self.by.iter().flatten().find(|d| d.draw.from == DrawFrom::OtherHand) {
            let from = draw.hand.other();
            let u = (age / draw.ready_time()).min(1.);
            let Some((weapon, pass_from)) = draw.passing(hand, u) else {
                return Some(Moving { weapon: None, reach: Reach::Meet { from, u }, fixed: None, putting: None, floor: None });
            };
            let reach = Reach::Pass { from: pass_from, to: pass_from.other(), u, high: pass_from == from };
            return Some(Moving { weapon: Some(weapon), reach, fixed: None, putting: None, floor: None });
        }
        let Some(Transfer { draw, time: mut t, floor }) = self.by[hand.index()] else {
            let (stow, t) = self.stows.frame(hand)?;
            return Some(Moving { weapon: Some(stow.weapon), reach: Reach::Place(stow.to, t), fixed: None, putting: Some(stow.to), floor: None });
        };
        let stowed = draw.stowing();
        if let Some((weapon, to)) = stowed {
            let end = to.travel_time();
            if t < end {
                return Some(Moving { weapon: Some(weapon), reach: Reach::Place(to, t / end), fixed: None, putting: Some(to), floor });
            }
            t -= end;
        }
        let reach = draw.reach_time();
        if t < reach {
            let from = stowed.map(|(_, to)| to);
            let fixed = (draw.from != DrawFrom::Carried).then_some(draw.from);
            return Some(Moving { weapon: fixed.map(|_| draw.weapon), reach: Reach::Between { from, to: draw.from, u: t / reach }, fixed, putting: None, floor });
        }
        let down = 1. - ((t - reach) / draw.from.travel_time()).min(1.);
        Some(Moving { weapon: Some(draw.weapon), reach: Reach::Place(draw.from, down), fixed: None, putting: None, floor })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Delver, World};
    use gem_matter::{Figure, moves::{self, Moves}};

    fn mounts() -> Mounts {
        let bag = super::super::item::satchel(Figure::Vagrant, &Moves::default(), 0.);
        Mounts::new(0., bag, true)
    }

    fn shown(w: &World, seat: usize) -> [Option<Weapon>; 2] {
        Hand::ALL.map(|h| w.seat(seat).visible_weapon_in(h))
    }

    #[test]
    fn a_companion_puts_one_weapon_back_before_drawing_the_other() {
        let mut w = World::party(7, &Delver::ALL[..2]);
        w.sit(1);
        w.player.weapon = Weapon::Sword;
        w.player.weapons = vec![Weapon::Sword, Weapon::Axe];
        assert!(w.player.strap(Weapon::Axe));
        assert!(w.equip(Weapon::Axe).is_empty());
        w.sit(0);

        let visible = shown(&w, 1);
        assert_eq!(visible[Hand::Right.index()], Some(Weapon::Axe));
        assert_eq!(w.seat(1).slung_arms()[0], Some(Weapon::Sword));
        let mut anim = Draws::default();
        anim.step(visible, &w.events, 1, 0., [true; 2]);
        let old = anim.moving(Hand::Right).unwrap();
        assert_eq!((old.weapon, old.putting), (Some(Weapon::Sword), Some(DrawFrom::Hip)));
        anim.step(visible, &[], 1, 0.289, [true; 2]);
        let h = Hand::Right;
        let f = Figure::Vagrant;
        let pose = Moves::default();
        let ready = moves::hand_grips(f, &pose);
        let before = anim.moving(h).unwrap().reach.grip(h, ready, mounts(), None);
        anim.step(visible, &[], 1, 0.002, [true; 2]);
        let new = anim.moving(h).unwrap();
        let after = new.reach.grip(h, ready, mounts(), None);
        assert_eq!((new.weapon, new.putting), (Some(Weapon::Axe), None));
        assert!((before.at - after.at).len() < 0.005);
        assert!((mounts().hip.at - after.at).len() < 0.005);
        anim.step(visible, &[], 1, 0.3, [true; 2]);
        assert!(anim.moving(h).is_none());
    }

    #[test]
    fn a_companion_keeps_the_stowed_sword_in_the_hand_until_the_hip() {
        let mut w = World::party(7, &Delver::ALL[..2]);
        w.sit(1);
        w.player.weapons = vec![Weapon::Sword];
        let h = w.player.weapon_hand();
        assert!(w.stow_arm(Weapon::Sword));
        let mut anim = Draws::default();
        anim.stows.note(&w.events, 1);
        let half = DrawFrom::Hip.travel_time() * 0.5;
        anim.stows.step(&w.player, half, [true; 2]);
        let moving = anim.moving(h).unwrap();
        assert_eq!((moving.weapon, moving.putting), (Some(Weapon::Sword), Some(DrawFrom::Hip)));
        let ready = moves::hand_grips(Figure::Vagrant, &Moves::default());
        let at = moving.reach.grip(h, ready, mounts(), None).at;
        assert!((at - mounts().hip.at).len() > 0.05, "the sword is still travelling to the hip");
        assert!(anim.moving(h.other()).is_none());
        anim.stows.step(&w.player, half, [true; 2]);
        assert!(anim.moving(h).is_none());
        assert_eq!(w.player.slung_arms()[0], Some(Weapon::Sword));
    }

    #[test]
    fn a_companion_can_keep_drawing_with_the_hand_that_is_free() {
        let mut w = World::lab(7);
        w.player.weapon = Weapon::Sword;
        w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
        assert!(w.player.strap(Weapon::Knife));
        assert!(w.equip_in(Hand::Left, Weapon::Knife).is_empty());
        let visible = shown(&w, 0);
        let draw = w.events.iter().find_map(|e| e.weapon_draw()).unwrap();
        let mut anim = Draws::default();
        let free = [false, true];
        anim.step(visible, &w.events, 0, 0., free);
        assert!(anim.moving(Hand::Right).is_none());
        assert_eq!(anim.moving(Hand::Left).unwrap().fixed, Some(DrawFrom::Hip));
        anim.step(visible, &[], 0, draw.reach_time() + 0.01, free);
        assert_eq!(anim.moving(Hand::Left).unwrap().fixed, None);
        anim.step(visible, &[], 0, draw.ready_time(), free);
        assert!(anim.moving(Hand::Left).is_none());
    }

    #[test]
    fn a_companion_passes_one_weapon_through_a_shared_grip() {
        let mut w = World::party(7, &Delver::ALL[..2]);
        w.sit(1);
        w.player.weapon = Weapon::Sword;
        w.player.weapons = vec![Weapon::Sword];
        assert!(w.equip_in(Hand::Left, Weapon::Sword).is_empty());
        w.sit(0);
        let visible = shown(&w, 1);
        let f = Figure::Pilgrim;
        let pose = Moves { left_ready: true, ..Default::default() };
        let ready = moves::hand_grips(f, &pose);
        let mut anim = Draws::default();
        anim.step(visible, &w.events, 1, 0., [true; 2]);
        assert_eq!(anim.moving(Hand::Right).unwrap().weapon, Some(Weapon::Sword));
        assert_eq!(anim.moving(Hand::Left).unwrap().weapon, None);
        anim.step(visible, &[], 1, 0.159, [true; 2]);
        let before = anim.moving(Hand::Right).unwrap().reach.grip(Hand::Right, ready, mounts(), None);
        anim.step(visible, &[], 1, 0.002, [true; 2]);
        let after = anim.moving(Hand::Left).unwrap().reach.grip(Hand::Left, ready, mounts(), None);
        assert_eq!(anim.moving(Hand::Left).unwrap().weapon, Some(Weapon::Sword));
        assert_eq!(anim.moving(Hand::Right).unwrap().weapon, None);
        assert!((before.at - after.at).len() < 0.02);
        let mut pose = pose;
        pose.reach[0] = Some(after);
        let posed = moves::stand(f, &pose, &mut Vec::new());
        assert!((posed[0].at - after.at).len() < 0.001);
        assert_eq!(posed[0].turn, after.turn);
        assert!((posed[1].at - ready[1].at).len() < 0.001);
        anim.step(visible, &[], 1, 0., [false; 2]);
        assert!(anim.moving(Hand::Left).is_none());
    }

    #[test]
    fn a_companion_reaches_to_the_back_before_the_weapon_moves() {
        let mut w = World::lab(7);
        w.player.weapons = vec![Weapon::Sword, Weapon::Bow];
        w.player.weapon = Weapon::Sword;
        assert!(w.player.strap(Weapon::Bow));
        assert!(w.equip_in(Hand::Left, Weapon::Bow).is_empty());
        let visible = shown(&w, 0);
        let mut anim = Draws::default();
        anim.step(visible, &w.events, 0, 0., [true; 2]);
        let h = Hand::Left;
        let f = Figure::Ratcatcher;
        let pose = Moves { left_ready: true, ..Default::default() };
        let ready = moves::hand_grips(f, &pose);
        let first = anim.moving(h).unwrap();
        assert_eq!(first.fixed, Some(DrawFrom::Back));
        assert!((first.reach.grip(h, ready, mounts(), None).at - ready[0].at).len() < 0.001);
        anim.step(visible, &[], 0, 0.254, [true; 2]);
        let last = anim.moving(h).unwrap();
        assert_eq!(last.fixed, None);
        assert!((last.reach.grip(h, ready, mounts(), None).at - mounts().satchel.at).len() < 0.01);
    }

    #[test]
    fn the_shoulder_weapon_lies_across_the_back_clear_of_the_satchel_strap() {
        use std::collections::BTreeSet;
        let mounts = mounts();
        let Grip { at, turn } = mounts.shoulder;
        assert!(at.1 > 0. && turn.2.1 < -0.5 && turn.2.2 < -0.7);
        assert!(turn.1.0 > 0.99, "the broad face is visible from behind");
        let ready = moves::hand_grips(Figure::Vagrant, &Moves::default());
        for hand in Hand::ALL {
            assert_eq!(Reach::Place(DrawFrom::Shoulder, 1.).grip(hand, ready, mounts, None), mounts.shoulder);
        }

        let cells = |w: Weapon, grip| {
            let f = w.figure();
            let mut parts = Vec::new();
            moves::hold(f, &grip, &mut parts);
            gem_matter::plan(f).slots.iter().map(|s| {
                let V(x, y, z) = parts[s.part as usize].put(s.at);
                let grain = |k: f32| (k * 45. + 0.5).floor() as i32;
                (grain(x), grain(y), grain(z))
            }).collect::<BTreeSet<_>>()
        };
        let strap_arms: Vec<_> = Weapon::ALL.iter().copied().filter(|w| w.sling() == Some(1))
            .map(|w| (w, cells(w, mounts.satchel))).collect();
        assert!(strap_arms.len() >= 5);
        for &large in Weapon::ALL.iter().filter(|w| **w != Weapon::Found && w.sling().is_none()) {
            let large_cells = cells(large, mounts.shoulder);
            assert!(large_cells.len() > 100, "{large:?} is visible");
            for (strap, strap_cells) in &strap_arms {
                assert!(strap_cells.len() > 100, "{strap:?} is visible");
                assert!(strap_cells.is_disjoint(&large_cells), "{strap:?} and {large:?} share a place");
            }
        }
    }

    #[test]
    fn a_companion_stows_then_draws_the_same_arm_from_the_shoulder() {
        let mut w = World::lab(7);
        w.player.weapons = vec![Weapon::Greatsword, Weapon::Crossbow];
        w.player.weapon = Weapon::Greatsword;
        w.player.slots = 16;
        let hand = w.player.weapon_hand();
        assert!(w.assign_back(Weapon::Greatsword).is_empty());
        assert_eq!(w.player.back_weapon(), Some(Weapon::Greatsword));
        assert_eq!(w.player.slung_arms()[1], Some(Weapon::Crossbow));

        let mut anim = Draws::default();
        anim.stows.note(&w.events, 0);
        let half = DrawFrom::Shoulder.travel_time() * 0.5;
        anim.stows.step(&w.player, half, [true; 2]);
        let travel = anim.moving(hand).unwrap();
        assert_eq!((travel.weapon, travel.putting), (Some(Weapon::Greatsword), Some(DrawFrom::Shoulder)));
        anim.stows.step(&w.player, half, [true; 2]);
        assert!(anim.moving(hand).is_none());

        w.events.clear();
        assert!(w.assign_loadout(hand, Weapon::Greatsword).is_empty());
        assert_eq!(w.player.back_weapon(), None);
        assert_eq!(w.player.slung_arms()[1], Some(Weapon::Crossbow));
        let ready = shown(&w, 0);
        anim.step(ready, &w.events, 0, 0., [true; 2]);
        assert_eq!(anim.moving(hand).unwrap().fixed, Some(DrawFrom::Shoulder));
        let draw = w.events.iter().find_map(|e| e.weapon_draw()).unwrap();
        anim.step(ready, &[], 0, draw.reach_time() + 0.01, [true; 2]);
        let lifting = anim.moving(hand).unwrap();
        assert_eq!(lifting.weapon, Some(Weapon::Greatsword));
        assert_eq!(lifting.fixed, None);
        anim.step(ready, &[], 0, draw.ready_time(), [true; 2]);
        assert!(anim.moving(hand).is_none());
    }

    #[test]
    fn a_companions_floor_pickup_uses_the_world_pose_until_contact() {
        let mut w = World::lab(7);
        let seat = w.joins(Delver::Robber).unwrap();
        w.sit(seat);
        w.player.weapons = vec![Weapon::Sword, Weapon::Greatsword];
        w.player.weapon = Weapon::Sword;
        w.player.face = 0.8;
        assert!(w.equip_in(Hand::Left, Weapon::Greatsword).is_empty());
        assert!(w.lay_arm(Weapon::Greatsword));
        let lost = w.lost.last().unwrap();
        let id = lost.id;
        let mut before = lost.parts[0];
        before.at.2 += w.floor.ground_at(lost.at.0, lost.at.1);
        w.player.face = -0.6;
        w.events.clear();
        w.lab_takes(id);
        w.events.push(Event { kind: gem_core::Ev::WeaponGet, ..Default::default() });
        w.sit(0);
        w.hears(0);
        assert!(w.events.iter().any(|e| e.floor_pickup().is_some_and(|pickup| pickup.seat == seat)));
        assert!(!w.events.iter().any(|e| e.kind == gem_core::Ev::WeaponGet && e.floor_pickup().is_none()));

        let visible = shown(&w, seat);
        let mut anim = Draws::default();
        anim.step(visible, &w.events, 0, 0., [true; 2]);
        let h = Hand::Right;
        assert!(anim.moving(h).is_none());
        anim.step(visible, &w.events, seat, 0., [true; 2]);
        let stowing = anim.moving(h).unwrap();
        assert_eq!(stowing.weapon, Some(Weapon::Sword));
        let waiting = stowing.floor_during_stow().unwrap();
        let putting = stowing.putting.unwrap().travel_time();
        anim.step(visible, &[], seat, putting - 0.01, [true; 2]);
        assert_eq!(anim.moving(h).unwrap().floor_during_stow(), Some(waiting));
        anim.step(visible, &[], seat, 0.215, [true; 2]);
        let reaching = anim.moving(h).unwrap();
        let from = reaching.floor.unwrap();
        assert_eq!(from, waiting);
        assert_eq!(reaching.floor_during_stow(), None);
        assert_eq!(reaching.fixed, Some(DrawFrom::Floor));
        let reference = moves::hand_grips(Figure::Vagrant, &Moves::default());
        let mut posed = Vec::new();
        for (origin, face) in [(V(5., 8., 0.), -0.6), (V(5.1, 7.9, 0.1), -0.5)] {
            let floor = in_body(from, origin, face);
            let fixed = Reach::Place(DrawFrom::Floor, 1.).grip(h, reference, mounts(), Some(floor));
            moves::hold(Weapon::Greatsword.figure(), &fixed, &mut posed);
            let turn = gem_matter::yaw(face);
            assert!((origin + turn.go(posed[0].at) - before.at).len() < 0.015);
            assert!(turn.go(posed[0].turn.2).norm().dot(before.turn.2.norm()) > 0.999);
        }
        let floor = in_body(from, V(5., 8., 0.), -0.6);
        anim.step(visible, &[], seat, 0.006, [true; 2]);
        let lifting = anim.moving(h).unwrap();
        assert_eq!(lifting.floor_during_stow(), None);
        assert_eq!(lifting.fixed, None);
        let grip = lifting.reach.grip(h, reference, mounts(), Some(floor));
        assert!((grip.at - floor.at).len() < 0.02);
        assert!(w.lost.iter().all(|l| l.id != id));
    }

    #[test]
    fn a_companion_bends_then_lifts_the_same_weapon_from_the_floor() {
        let mut w = World::lab(7);
        w.player.weapons = vec![Weapon::Sword, Weapon::Greatsword];
        w.player.weapon = Weapon::Sword;
        assert!(w.equip_in(Hand::Left, Weapon::Greatsword).is_empty());
        assert!(w.lay_arm(Weapon::Greatsword));
        let id = w.lost.last().unwrap().id;
        w.events.clear();
        w.lab_takes(id);
        assert!(w.lost.iter().all(|l| l.id != id));
        let visible = shown(&w, 0);
        let mut anim = Draws::default();
        anim.step(visible, &w.events, 0, 0., [true; 2]);
        let h = Hand::Right;
        let old = anim.moving(h).unwrap();
        let putting = old.putting.map_or(0., DrawFrom::travel_time);
        anim.step(visible, &[], 0, putting + 0.205, [true; 2]);
        let down = anim.moving(h).unwrap();
        assert_eq!((down.weapon, down.fixed), (Some(Weapon::Greatsword), Some(DrawFrom::Floor)));
        assert!(down.reach.bending() > 0.95);
        anim.step(visible, &[], 0, 0.19, [true; 2]);
        let rising = anim.moving(h).unwrap();
        assert_eq!((rising.weapon, rising.fixed), (Some(Weapon::Greatsword), None));
        assert!(rising.reach.bending() < 0.60);
        anim.step(visible, &[], 0, 0.30, [true; 2]);
        assert!(anim.moving(h).is_none());
    }
}
