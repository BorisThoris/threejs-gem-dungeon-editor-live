//! The bag and the finds move in the picture. The world still owns every transfer.
use crate::{camera::Camera, grains::Grains, hands::Hands, level::Level};
use gem_core::{Act, Phase, World, ether::Body, lying, tuning::bags::{BOTTOM, EACH, WIDE, DEEP}};
use gem_matter::{Figure, R, V, aim, pitch, plan, roll, yaw};

use gem_ui::PUT_ON;
const SETTLE: f32 = 0.32;
const DRAW_LOOK: (f32, f32) = (0.18, 0.64);
type Pocket = Option<(usize, Figure, V)>;

#[derive(Clone, Copy)]
struct Bag {
    id: usize,
    mid: V,
    turn: R,
    face: f32,
    pockets: [Pocket; WIDE * DEEP],
    arm: Option<gem_core::Weapon>,
}

impl Bag {
    fn read(w: &World, id: usize) -> Option<Self> {
        let (_, mid, turn) = w.goods_lie(id)?;
        let mut pockets = [None; WIDE * DEEP];
        for (body, place) in w.satchel_holds(id) {
            let Some((what, _, _)) = w.goods_lie(body) else { continue };
            let Some((x, y)) = w.satchel_spot(id, place) else { continue };
            pockets[place] = Some((body, what, V(x, y, BOTTOM + 0.09)));
        }
        Some(Self { id, mid, turn, face: w.floor.things[id].face, pockets, arm: w.satchel_arm(id) })
    }
}

struct Carry {
    bag: Bag,
    age: f32,
    lifting: bool,
    looked: bool,
}

impl Carry {
    fn progress(&self) -> f32 {
        if self.lifting { ease((self.age - 0.15) / (PUT_ON - 0.15)) }
        else { 1. - ease(self.age / 0.42) }
    }
}

#[derive(Clone, Copy)]
struct Settle { body: usize, from: V, place: V, age: f32 }

#[derive(Default)]
pub(crate) struct PackMotion {
    worn: Option<bool>,
    beside: Option<Bag>,
    looked: bool,
    carry: Option<Carry>,
    drawing: Option<(usize, f32)>,
    drops: Vec<Settle>,
}

fn ease(t: f32) -> f32 { let t = t.clamp(0., 1.); t * t * (3. - 2. * t) }

impl PackMotion {
    pub fn follow(&mut self, w: Option<&World>, focus: Option<(usize, f32)>, reset: bool, dt: f32) {
        let Some(w) = w.filter(|w| !reset && w.phase == Phase::Play && w.player.act != Act::Dead) else {
            *self = Self::default();
            return;
        };
        let worn = w.player.wears_satchel();
        let before = self.worn.replace(worn);
        let bag = if let Some((i, _)) = focus { Bag::read(w, i) }
            else if worn { None }
            else { w.open_pack().and_then(|i| Bag::read(w, i)) };
        if let Some((id, age)) = self.drawing {
            self.drawing = (age + dt < DRAW_LOOK.1 && bag.is_some_and(|b| b.id == id)).then_some((id, age + dt));
        }
        if self.looked && focus.is_none() && let (Some(old), Some(new)) = (self.beside, bag)
            && old.id == new.id && old.arm == Some(w.player.weapon) && new.arm.is_none()
        {
            // The hand's reach stays in view as the open pack controls go away.
            self.drawing = Some((new.id, 0.));
            self.carry = None;
        }
        if let Some(carry) = self.carry.as_mut() {
            carry.age += dt;
            let done = if carry.lifting { carry.age >= PUT_ON } else {
                carry.age >= gem_ui::SET_DOWN || w.goods_lie(carry.bag.id).is_none()
            };
            if done || matches!(w.player.act, Act::Attack | Act::Kick) { self.carry = None; }
        }
        if before == Some(true) && !worn && let Some(bag) = bag {
            self.carry = Some(Carry { bag, age: 0., lifting: false, looked: focus.is_some() });
        }
        if before == Some(false) && worn && let Some(bag) = self.beside {
            self.carry = Some(Carry { bag, age: 0., lifting: true, looked: self.looked });
        }
        self.drops.retain_mut(|d| { d.age += dt; d.age < SETTLE && self.looked && focus.is_some() });
        if self.looked && focus.is_some() && let (Some(old), Some(new)) = (self.beside, bag) && old.id == new.id {
            for (j, &(body, _, place)) in new.pockets.iter().enumerate().filter_map(|(j, q)| Some((j, q.as_ref()?))) {
                if old.pockets[j].is_some_and(|p| p.0 == body) { continue; }
                let entry = place + new.turn.go(V(0.10, 0., 0.));
                let from = old.pockets.iter().flatten().find(|p| p.0 == body).map_or(entry, |p| p.2);
                // Interrupted moves continue from the visible pose.
                let from = self.drops.iter().find(|d| d.body == body).map_or(from, |d| settled(d).0);
                self.drops.retain(|d| d.body != body);
                self.drops.push(Settle { body, from, place, age: 0. });
            }
        }
        self.beside = bag;
        self.looked = focus.is_some();
    }

    pub fn carrying(&self) -> bool { self.carry.is_some() }
    pub fn drawing_from(&self) -> Option<usize> { self.drawing.map(|(id, _)| id) }

    pub fn covers(&self, id: usize) -> bool {
        self.carry.as_ref().is_some_and(|c| c.bag.id == id || c.bag.pockets.iter().flatten().any(|p| p.0 == id))
    }

    pub fn look(&self, cam: &mut Camera, w: Option<&World>) {
        if let (Some(w), Some((id, age))) = (w, self.drawing) {
            cam.pack(w, id, 1. - ease((age - DRAW_LOOK.0) / (DRAW_LOOK.1 - DRAW_LOOK.0)));
        }
        let Some(c) = &self.carry else { return };
        if !c.lifting { return; }
        let b = &c.bag;
        let middle = b.mid - b.turn.go(lying::side(Figure::Satchel).mid);
        let focus = if c.looked { 1. } else { ease(c.age / 0.15) * 0.63 };
        cam.over_pack((middle.0, middle.1), b.face + std::f32::consts::PI, focus * (1. - ease((c.age - 0.24) / (PUT_ON - 0.24))));
    }

    pub fn pocket(&self, id: usize, at: V, face: f32, what: Figure) -> (V, R) {
        let (at, wobble) = self.drops.iter().find(|d| d.body == id).map_or((at, 0.), settled);
        (at, pocket_turn(face, what, wobble))
    }

    pub fn draw(&self, cam: &Camera, level: &Level, w: &World, hands: &mut Hands, out: &mut Grains) {
        let Some(c) = &self.carry else { return };
        let b = &c.bag;
        let lift = c.progress();
        let forward = -b.turn.go(V(1., 0., 0.));
        let ground = level.ground_at(b.mid.0, b.mid.1);
        let floor = b.mid + V(0., 0., ground);
        let across = b.turn.go(V(0., -1., 0.));
        let shoulder = if c.lifting { ease((lift - 0.62) / 0.38) } else { 0. };
        let mid = floor - forward * (0.09 * lift + 0.25 * shoulder)
            + across * (0.61 * shoulder) + V(0., 0., 0.70 * lift);
        let tip = b.turn.then(pitch(0.36 * lift)).then(roll(0.30 * shoulder));
        prop(out, Figure::Satchel, mid, tip);
        if let Some(arm) = b.arm { mounted_arm(out, arm, mid, tip, 0.); }
        // Keep the contents stuck to the leather as long as it is in the hands.
        for &(_, what, at) in b.pockets.iter().flatten() {
            let relative = b.turn.back(at + V(0., 0., ground) - floor);
            let R(x, y, z) = pocket_turn(b.face, what, 0.);
            let rot = tip.then(R(b.turn.back(x), b.turn.back(y), b.turn.back(z)));
            prop(out, what, mid + tip.go(relative), rot);
        }
        let reach = if c.lifting { ease(c.age / 0.15) } else { 1. - ease((c.age - 0.42) / 0.14) };
        let right = V(cam.right[0], cam.right[1], cam.right[2]);
        let centre = lying::side(Figure::Satchel).mid;
        for (side, what) in [(-1., Figure::ArmSatchelLeft), (1., Figure::ArmSatchelRight)] {
            let grip = mid + tip.go(V(0.37, -side * 0.52, 0.21) - centre);
            let hand = grip + (-forward * 0.68 + right * (side * 0.25) + V(0., 0., -0.12)) * (1. - reach);
            let turn = aim(V(0., 0., 1.), forward - right * (side * 0.24));
            let sleeve = V(0., 0., -0.27);
            let scale = 0.73;
            let turn = R((turn.0 + sleeve) * scale, turn.1 * scale, turn.2 * scale);
            let body = hands.arm(what, None, &w.player, 0);
            out.body(0xff00_0000 | what as u32, what, body, 0., 0., 0., |parts, _| {
                gem_matter::pose(what, gem_matter::Act::Idle, 0., parts);
                for part in parts { part.at = hand + turn.go(part.at); part.turn = turn.then(part.turn); }
            });
        }
    }
}

fn pocket_turn(face: f32, what: Figure, wobble: f32) -> R {
    let (width, height) = plan(what).size;
    let size = EACH * 0.74 / width.max(height).max(0.1);
    let tilt = if height > width * 0.8 { -1.05 } else { -0.15 };
    let rot = yaw(face - std::f32::consts::FRAC_PI_2).then(roll(tilt + wobble));
    R(rot.0 * size, rot.1 * size, rot.2 * size)
}

fn settled(d: &Settle) -> (V, f32) {
    let t = (d.age / SETTLE).clamp(0., 1.);
    let bounce = if t < 0.48 { 0.20 * (1. - (t / 0.48).powi(2)) }
        else { 0.045 * (std::f32::consts::PI * (t - 0.48) / 0.52).sin() * (1. - t) };
    (d.from.lerp(d.place, ease(t / 0.68)) + V(0., 0., bounce), (1. - t) * (t * 13.).cos() * 0.32)
}

fn prop(out: &mut Grains, what: Figure, mid: V, turn: R) {
    out.body(0, what, &Body::default(), 0., 0., 0., |parts, _| lying::posed(what, mid, turn, parts));
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Input, Item};

    #[test]
    fn the_pack_carries_its_finds_then_puts_each_one_back_in_its_place() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_stand(6.5, 7.5);
        w.player.items = vec![Item::Healing];
        w.player.gaps = 0;
        w.player.slots = 16;
        let bag = Input { aim: Some(0.), bag: true, ..Default::default() };
        let mut motion = PackMotion::default();
        motion.follow(Some(&w), None, false, 1. / 60.);
        w.step(&bag);
        let id = w.open_pack().unwrap();
        let focus = Some((id, 1.));
        motion.follow(Some(&w), focus, false, 1. / 60.);
        assert!(motion.covers(id));
        assert_eq!(motion.carry.as_ref().unwrap().progress(), 1.);
        motion.follow(Some(&w), focus, false, gem_ui::SET_DOWN);
        assert!(!motion.carrying());

        assert!(w.move_in_pack(id, 0, 7, Item::Healing));
        let body = w.satchel_holds(id)[0].0;
        motion.follow(Some(&w), focus, false, 1. / 60.);
        let first = motion.drops[0];
        assert_eq!(first.body, body);
        assert!(settled(&first).0.2 > first.place.2);
        motion.follow(Some(&w), focus, false, SETTLE);
        assert!(motion.drops.is_empty());

        w.step(&bag);
        assert!(w.player.wears_satchel());
        motion.follow(Some(&w), None, false, 1. / 60.);
        let carry = motion.carry.as_ref().unwrap();
        assert!(carry.lifting && carry.looked);
        assert_eq!(carry.progress(), 0.);
        assert!(motion.covers(body));
        motion.follow(Some(&w), None, false, PUT_ON);
        assert!(!motion.carrying());
        assert_eq!(w.player.at(7), Some(Item::Healing));
    }
}

/// Keep the arm just outside the side pockets as the bag moves.
pub(crate) fn mounted_arm(out: &mut Grains, arm: gem_core::Weapon, mid: V, turn: R, g: f32) {
    let grip = gem_core::bags::satchel_arm_grip(mid, turn);
    let figure = gem_core::seen::weapon(arm);
    out.body(0, figure, &Body::default(), g, 0., 0., |parts, _| gem_matter::moves::hold(figure, &grip, parts));
}
