//! Pass the same torch or shield across the view, where the second hand can reach its grip.

use super::{Do, Grains, Hands, floor::HandPose, pass::carry_along, smooth};
use crate::camera::Camera;
use gem_core::{Act, Event, Player, Weapon, wield::{Hand, Support, SupportPass}};
use gem_matter::{Figure, Part, V, aim, moves::Grip, pose};

pub(super) const TORCH_KEYS: [u64; 2] = [2, 3];

#[derive(Clone, Copy)]
pub(super) struct Passing {
    pass: SupportPass,
    up: f32,
    jolt: f32,
    age: f32,
}

impl Passing {
    fn hand(self) -> Hand {
        if self.age < self.pass.duration() * 0.5 { self.pass.hand.other() } else { self.pass.hand }
    }

    fn on(self, p: &Player) -> bool {
        matches!(p.act, Act::Idle | Act::Walk | Act::Run)
            && if self.pass.of == Support::Torch { p.torch_held(self.pass.hand).is_some() }
                else { p.shield_selected(self.pass.hand) }
    }
}

impl Hands {
    pub(super) fn note_support_pass(&mut self, seat: Option<usize>, events: &[Event]) {
        if self.support_pass.is_some_and(|p| Some(p.pass.seat) != seat) { self.support_pass = None; }
        for pass in events.iter().filter_map(|e| e.support_pass()).filter(|p| Some(p.seat) == seat) {
            let from = pass.hand.other().index();
            let up = if pass.of == Support::Torch {
                self.torch_key.swap(from, pass.hand.index());
                self.torch[from]
            } else { self.shield[from] };
            self.support_pass = (up > 0.).then_some(Passing { pass, up, jolt: self.jolt[from], age: 0. });
        }
    }

    pub(super) fn pass_support(&mut self, p: &Player, cam: &Camera, out: &mut Grains, shift: [V; 2],
        dt: f32, bled: u32, available: bool) -> Option<(Hand, Support)>
    {
        let moving = self.support_pass.take()?;
        let duration = moving.pass.duration();
        if !available || !moving.on(p) || moving.age >= duration { return None; }
        let to = moving.pass.hand;
        let from = to.other();
        let hand = moving.hand();
        let of = moving.pass.of;
        let shield = of == Support::Shield;
        let u = (moving.age / duration).min(1.);
        let wanted = if shield && p.shield_lowered(to) { 0.32 } else { 1. };
        let up = moving.up + (wanted - moving.up) * smooth(u);
        let f = if shield { Figure::ArmShield } else { Figure::ArmSword };
        let step = (self.still / gem_matter::span(f, Do::Idle).0.max(0.1)).fract();
        let base = if shield { shift[0] } else { shift[1] };
        let side_pose = |side: Hand| HandPose { f, act: Do::Idle, u: step, shift: base,
            left: if shield { side == Hand::Right } else { side == Hand::Left } };
        let start = side_pose(from);
        let end = side_pose(to);
        let raised = side_pose(hand);

        let mut parts = std::mem::take(&mut out.spare[0]);
        let native = if shield {
            gem_matter::hands::shield_deflect(up, moving.jolt.powi(2) * (1. - smooth(u)), &mut parts);
            let palm = gem_matter::hands::limb_anchors(f)[0].expect("shield palm").0;
            parts[palm]
        } else {
            pose(f, Do::Idle, step, &mut parts);
            let (at, turn) = gem_matter::hands::grip(f, Do::Idle, step);
            Part { at, turn }
        };
        let world = |end: HandPose| {
            let part = Grains::held_part(f, native, end.shift, cam, end.left);
            Grip { at: part.at, turn: aim(part.turn.2, part.turn.0) }
        };
        let [forward, over, rise] = [cam.fwd, cam.right, cam.up].map(|a| V(a[0], a[1], a[2]));
        let arc = forward * if shield { 0.26 } else { 0.18 } - rise * if shield { 0.30 } else { 0.11 };
        let grip = carry_along(world(start), world(end), u, arc);
        let edge = 1. - smooth(u.min(1. - u) * 8.);
        let carry = raised.carry(native, grip, cam, edge);
        let transform = |part: &mut Part| {
            part.at = carry.put(part.at);
            part.turn = carry.turn.then(part.turn);
        };
        for part in &mut parts { transform(part); }
        for (side, anchor) in gem_matter::hands::limb_anchors(f).into_iter().enumerate() {
            if let Some((palm, cuff)) = anchor {
                let wrist = parts[palm].at;
                let root = V(0.12, if side == 0 { -0.75 } else { 0.75 }, -1.60) - raised.shift;
                let direction = (root - wrist).norm();
                let cuff = &mut parts[cuff];
                cuff.at = (wrist + direction * 0.15).lerp(cuff.at, edge);
                cuff.turn.2 = direction.lerp(cuff.turn.2, edge).norm();
            }
        }
        if shield {
            self.shield[from.index()] = 0.;
            self.shield[to.index()] = up;
            self.torch[to.index()] = 0.;
            out.held_as_on(f, f, self.arm_in(f, None, p, bled, to), &parts, base, cam, 0., 0., raised.left);
        } else if let Some(torch) = p.torch_held(to) {
            self.torch[from.index()] = 0.;
            self.torch[to.index()] = up;
            self.shield[to.index()] = 0.;
            out.held_as_on(f, f, self.arm(f, Some(Weapon::Found), p, bled), &parts, base, cam, 0., 0., raised.left);
            let piece = &torch.piece;
            let mut torch_parts = gem_core::takes::in_grip(piece.figure, crate::weapon_mesh::torch_grip(),
                native.at, native.turn, super::NEARER);
            for part in &mut torch_parts { transform(part); }
            out.held_as_on(f, piece.figure, &piece.body, &torch_parts, base, cam, if torch.lit { 0.11 } else { 0. }, 0., raised.left);
            if torch.lit { self.torch_flame(to, piece.figure, cam, out, dt); }
        }
        if p.visible_weapon_in(hand.other()).is_none() {
            let empty = HandPose { f: Figure::ArmSword, act: Do::Idle, u: 0., shift: base, left: hand == Hand::Right };
            let rest = empty.world(cam);
            let reach = smooth(1. - 2. * (u - 0.5).abs());
            let side = if empty.left { -1. } else { 1. };
            let target = grip.at - rise * 0.09 + over * (side * 0.08) - forward * 0.045;
            let meet = Grip { at: (rest.at - rise * 0.48).lerp(target, reach), turn: rest.turn.blend(grip.turn, reach) };
            empty.at_grip(meet, cam, 0., 0., None, &mut parts);
            out.held_grip_limbs_open(empty.f, &parts, empty.shift, cam, empty.left, [0., 1. - reach * 0.65]);
        }
        out.spare[0] = parts;
        self.support_pass = Some(Passing { age: moving.age + dt, ..moving });
        Some((to, of))
    }

    pub(super) fn torch_flame(&mut self, side: Hand, f: Figure, cam: &Camera, out: &mut Grains, dt: f32) {
        use crate::flame::Source;
        let Some(&(part, _)) = gem_matter::light::bed(f).first() else { return };
        let mid = out.in_hand(gem_matter::plan(f).slots[part].part, gem_matter::plan(f).slots[part].at);
        let key = self.torch_key[side.index()];
        let fuel = gem_core::burning::Fuel { of: gem_matter::Stuff::Tallow, much: 0.8, wide: 0.06, on: Some(f) };
        self.blaze.burn(&Source { key, fuel, air: 1., at: [mid.0, mid.1, mid.2], bed: &[V::default()], draught: (0., 0.),
            restless: if cam.calm { 0.3 } else { 1. }, fine: 0.7, row: part, gives: &[] }, dt);
        self.blaze.draw(key, cam.eye, 0.7, &mut out.live);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Input, LightKind, World, map::ThingKind};

    #[test]
    fn a_torch_pass_keeps_one_flame_key_and_switches_visible_hands_once() {
        let mut world = World::lab(7);
        let hand = Hand::Right;
        let (x, y) = (world.player.x, world.player.y);
        world.floor.add_thing(ThingKind::Torch, x, y - 0.6, 0);
        let facing = Input { aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() };
        world.step(&facing);
        world.step(&Input { use_: true, ..facing });
        assert!(world.player.torch_held(hand.other()).is_some_and(|t| t.lit));
        world.events.clear();
        assert!(world.ready_torch_in(hand).is_empty());
        let expected = world.events.iter().find_map(|e| e.support_pass()).unwrap();
        let mut hands = Hands::default();
        hands.torch[hand.other().index()] = 1.;
        hands.note_support_pass(Some(1), &world.events);
        assert!(hands.support_pass.is_none());
        assert_eq!(hands.torch_key, TORCH_KEYS);
        hands.note_support_pass(Some(0), &world.events);
        let mut moving = hands.support_pass.unwrap();
        assert_eq!(moving.pass, expected);
        assert_eq!(moving.hand(), hand.other());
        assert_eq!(hands.torch_key[hand.index()], TORCH_KEYS[hand.other().index()]);
        moving.age = expected.duration() * 0.5;
        assert_eq!(moving.hand(), hand);
        assert!(moving.on(&world.player));
        world.step(&facing);
        assert_eq!(world.lights.iter().filter(|l| l.kind == LightKind::Torch).count(), 1);
    }
}
