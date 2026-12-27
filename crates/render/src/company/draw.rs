//! Where the hands and weapons travel while somebody else changes what they hold.

use gem_core::wield::{DrawFrom, Hand, WeaponDraw};
use gem_core::{Event, Weapon};
use gem_matter::{V, aim, moves::Grip};

#[derive(Default)]
pub(super) struct Draws {
    by: [Option<Transfer>; 2],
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
}

pub(super) fn in_body(grip: Grip, origin: V, face: f32) -> Grip {
    let turn = gem_matter::yaw(-face);
    Grip { at: turn.go(grip.at - origin), turn: turn.then(grip.turn) }
}

pub(super) fn mount(slot: usize, bob: f32) -> Grip {
    let (at, direction) = if slot == 0 { (V(-0.10, 0.32, 0.82), V(-0.20, 0.04, -1.)) }
        else { (V(-0.46, -0.23, 1.36), V(0., 0.64, -1.)) };
    Grip { at: at + V(0., 0., bob), turn: aim(direction, V(-1., 0., 0.)) }
}

fn smooth(t: f32) -> f32 { t * t * (3. - 2. * t) }

impl Reach {
    pub fn grip(self, hand: Hand, ready: [Grip; 2], bob: f32, floor: Option<Grip>) -> Grip {
        let own = ready[hand.other().index()];
        let (goal, t, arc) = match self {
            Self::Place(place, t) => {
                let side = if hand == Hand::Right { 1. } else { -1. };
                let (goal, arc) = match place {
                    DrawFrom::Hip => (mount(0, bob), V(0.13, 0.13, 0.12)),
                    DrawFrom::Back => (mount(1, bob), V(0.07, -0.12, 0.48)),
                    DrawFrom::Floor => (
                        floor.unwrap_or_else(|| Grip { at: V(0.49, side * 0.20, 0.33), turn: aim(V(1., 0., -0.24), V(0., 0., 1.)) }),
                        V(0.13, 0., 0.07),
                    ),
                    _ => (Grip { at: V(0.03, side * 0.33, 0.70 + bob), turn: mount(0, bob).turn }, V(0.13, side * 0.11, 0.)),
                };
                (goal, smooth(t), arc)
            }
            Self::Between { from, to, u } => {
                let t = smooth(u);
                let from = from.map_or(own, |place| Self::Place(place, 1.).grip(hand, ready, bob, floor));
                let to = Self::Place(to, 1.).grip(hand, ready, bob, floor);
                return Grip { at: from.at.lerp(to.at, t) + V(0.16, 0., 0.) * (4. * t * (1. - t)),
                    turn: from.turn.blend(to.turn, t) };
            }
            Self::Meet { from, u } => {
                let to = from.other();
                let middle = Self::Pass { from, to, u: 0.5, high: true }.grip(hand, ready, bob, floor);
                let t = smooth(if hand == from { 2. * (1. - u) } else { 2. * u });
                return Grip { at: own.at.lerp(middle.at, t), turn: own.turn.blend(middle.turn, t) };
            }
            Self::Pass { from, to, u, high } => {
                let (start, end) = (ready[from.other().index()], ready[to.other().index()]);
                let t = smooth(u);
                let rise = if high { 0.11 } else { -0.07 };
                return Grip {
                    at: start.at.lerp(end.at, t) + V(0.26, 0., rise) * (4. * t * (1. - t)),
                    turn: start.turn.blend(end.turn, t),
                };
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

fn time(from: DrawFrom) -> f32 {
    match from {
        DrawFrom::Back => 0.46,
        DrawFrom::Floor => 0.38,
        DrawFrom::OtherHand => 0.32,
        _ => 0.29,
    }
}

fn stowing(draw: WeaponDraw) -> Option<(Weapon, DrawFrom)> {
    draw.stowed.filter(|(_, to)| !matches!(to, DrawFrom::Floor | DrawFrom::OtherHand))
}

fn reaching(draw: WeaponDraw) -> f32 {
    if draw.from == DrawFrom::OtherHand || stowing(draw).is_some_and(|(_, to)| to == draw.from) { 0. }
    else { time(draw.from) * 0.55 }
}

impl Draws {
    pub fn step(&mut self, w: [Option<Weapon>; 2], events: &[Event], seat: usize, dt: f32, show: bool) {
        if !show {
            self.by = Default::default();
            return;
        }
        for slot in &mut self.by {
            if let Some(Transfer { draw, time: age, .. }) = slot {
                *age += dt;
                if w[draw.hand.index()] != Some(draw.weapon) || *age >= time(draw.from) + reaching(*draw) + stowing(*draw).map_or(0., |(_, to)| time(to)) { *slot = None; }
            }
        }
        let draws = events.iter().filter_map(|e| e.weapon_draw()).filter(|d| d.seat == seat && w[d.hand.index()] == Some(d.weapon));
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
            let u = (age / time(draw.from)).min(1.);
            let belongs = if u < 0.5 { from } else { draw.hand };
            let (weapon, pass_from) = if hand == belongs { (draw.weapon, from) }
                else if let Some((w, DrawFrom::OtherHand)) = draw.stowed { (w, draw.hand) }
                else { return Some(Moving { weapon: None, reach: Reach::Meet { from, u }, fixed: None, putting: None, floor: None }); };
            let reach = Reach::Pass { from: pass_from, to: pass_from.other(), u, high: pass_from == from };
            return Some(Moving { weapon: Some(weapon), reach, fixed: None, putting: None, floor: None });
        }
        let Transfer { draw, time: mut t, floor } = self.by[hand.index()]?;
        let stowed = stowing(draw);
        if let Some((weapon, to)) = stowed {
            let end = time(to);
            if t < end {
                return Some(Moving { weapon: Some(weapon), reach: Reach::Place(to, t / end), fixed: None, putting: Some(to), floor });
            }
            t -= end;
        }
        let reach = reaching(draw);
        if t < reach {
            let from = stowed.map(|(_, to)| to);
            let fixed = (draw.from != DrawFrom::Carried).then_some(draw.from);
            return Some(Moving { weapon: fixed.map(|_| draw.weapon), reach: Reach::Between { from, to: draw.from, u: t / reach }, fixed, putting: None, floor });
        }
        let down = 1. - ((t - reach) / time(draw.from)).min(1.);
        Some(Moving { weapon: Some(draw.weapon), reach: Reach::Place(draw.from, down), fixed: None, putting: None, floor })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Delver, World};
    use gem_matter::{Figure, moves::{self, Moves}};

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
        anim.step(visible, &w.events, 1, 0., true);
        let old = anim.moving(Hand::Right).unwrap();
        assert_eq!((old.weapon, old.putting), (Some(Weapon::Sword), Some(DrawFrom::Hip)));
        anim.step(visible, &[], 1, 0.289, true);
        let h = Hand::Right;
        let f = Figure::Vagrant;
        let pose = Moves::default();
        let ready = moves::hand_grips(f, &pose);
        let before = anim.moving(h).unwrap().reach.grip(h, ready, 0., None);
        anim.step(visible, &[], 1, 0.002, true);
        let new = anim.moving(h).unwrap();
        let after = new.reach.grip(h, ready, 0., None);
        assert_eq!((new.weapon, new.putting), (Some(Weapon::Axe), None));
        assert!((before.at - after.at).len() < 0.005);
        assert!((mount(0, 0.).at - after.at).len() < 0.005);
        anim.step(visible, &[], 1, 0.3, true);
        assert!(anim.moving(h).is_none());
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
        anim.step(visible, &w.events, 1, 0., true);
        assert_eq!(anim.moving(Hand::Right).unwrap().weapon, Some(Weapon::Sword));
        assert_eq!(anim.moving(Hand::Left).unwrap().weapon, None);
        anim.step(visible, &[], 1, 0.159, true);
        let before = anim.moving(Hand::Right).unwrap().reach.grip(Hand::Right, ready, 0., None);
        anim.step(visible, &[], 1, 0.002, true);
        let after = anim.moving(Hand::Left).unwrap().reach.grip(Hand::Left, ready, 0., None);
        assert_eq!(anim.moving(Hand::Left).unwrap().weapon, Some(Weapon::Sword));
        assert_eq!(anim.moving(Hand::Right).unwrap().weapon, None);
        assert!((before.at - after.at).len() < 0.02);
        let mut pose = pose;
        pose.reach[0] = Some(after);
        let posed = moves::stand(f, &pose, &mut Vec::new());
        assert!((posed[0].at - after.at).len() < 0.001);
        assert_eq!(posed[0].turn, after.turn);
        assert!((posed[1].at - ready[1].at).len() < 0.001);
        anim.step(visible, &[], 1, 0., false);
        assert!(anim.moving(Hand::Left).is_none());
    }

    #[test]
    fn a_companion_reaches_to_the_back_before_the_weapon_moves() {
        let mut w = World::lab(7);
        w.player.weapons = vec![Weapon::Sword, Weapon::Greatsword];
        w.player.weapon = Weapon::Sword;
        assert!(w.player.strap(Weapon::Greatsword));
        assert!(w.equip_in(Hand::Left, Weapon::Greatsword).is_empty());
        let visible = shown(&w, 0);
        let mut anim = Draws::default();
        anim.step(visible, &w.events, 0, 0., true);
        let h = Hand::Left;
        let f = Figure::Ratcatcher;
        let pose = Moves { left_ready: true, ..Default::default() };
        let ready = moves::hand_grips(f, &pose);
        let first = anim.moving(h).unwrap();
        assert_eq!(first.fixed, Some(DrawFrom::Back));
        assert!((first.reach.grip(h, ready, 0., None).at - ready[0].at).len() < 0.001);
        anim.step(visible, &[], 0, 0.254, true);
        let last = anim.moving(h).unwrap();
        assert_eq!(last.fixed, None);
        assert!((last.reach.grip(h, ready, 0., None).at - mount(1, 0.).at).len() < 0.01);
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
        anim.step(visible, &w.events, 0, 0., true);
        let h = Hand::Right;
        assert!(anim.moving(h).is_none());
        anim.step(visible, &w.events, seat, 0., true);
        let stowing = anim.moving(h).unwrap();
        assert_eq!(stowing.weapon, Some(Weapon::Sword));
        let waiting = stowing.floor_during_stow().unwrap();
        let putting = time(stowing.putting.unwrap());
        anim.step(visible, &[], seat, putting - 0.01, true);
        assert_eq!(anim.moving(h).unwrap().floor_during_stow(), Some(waiting));
        anim.step(visible, &[], seat, 0.215, true);
        let reaching = anim.moving(h).unwrap();
        let from = reaching.floor.unwrap();
        assert_eq!(from, waiting);
        assert_eq!(reaching.floor_during_stow(), None);
        assert_eq!(reaching.fixed, Some(DrawFrom::Floor));
        let reference = moves::hand_grips(Figure::Vagrant, &Moves::default());
        let mut posed = Vec::new();
        for (origin, face) in [(V(5., 8., 0.), -0.6), (V(5.1, 7.9, 0.1), -0.5)] {
            let floor = in_body(from, origin, face);
            let fixed = Reach::Place(DrawFrom::Floor, 1.).grip(h, reference, 0., Some(floor));
            moves::hold(Weapon::Greatsword.figure(), &fixed, &mut posed);
            let turn = gem_matter::yaw(face);
            assert!((origin + turn.go(posed[0].at) - before.at).len() < 0.015);
            assert!(turn.go(posed[0].turn.2).norm().dot(before.turn.2.norm()) > 0.999);
        }
        let floor = in_body(from, V(5., 8., 0.), -0.6);
        anim.step(visible, &[], seat, 0.006, true);
        let lifting = anim.moving(h).unwrap();
        assert_eq!(lifting.floor_during_stow(), None);
        assert_eq!(lifting.fixed, None);
        let grip = lifting.reach.grip(h, reference, 0., Some(floor));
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
        anim.step(visible, &w.events, 0, 0., true);
        let h = Hand::Right;
        let old = anim.moving(h).unwrap();
        let putting = old.putting.map_or(0., time);
        anim.step(visible, &[], 0, putting + 0.205, true);
        let down = anim.moving(h).unwrap();
        assert_eq!((down.weapon, down.fixed), (Some(Weapon::Greatsword), Some(DrawFrom::Floor)));
        assert!(down.reach.bending() > 0.95);
        anim.step(visible, &[], 0, 0.19, true);
        let rising = anim.moving(h).unwrap();
        assert_eq!((rising.weapon, rising.fixed), (Some(Weapon::Greatsword), None));
        assert!(rising.reach.bending() < 0.60);
        anim.step(visible, &[], 0, 0.30, true);
        assert!(anim.moving(h).is_none());
    }
}
