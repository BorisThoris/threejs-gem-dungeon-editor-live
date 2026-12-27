//! How a companion changes hands with one shield or torch.

use super::draw;
use crate::camera::V3;
use gem_core::{Event, Light, Player, wield::{Hand, Support, SupportPass}};
use gem_matter::{Figure, R, V, moves::{self, Grip, Moves}, smooth};

#[derive(Clone, Copy)]
pub(super) struct Held {
    pub of: Support,
    pub grip: Grip,
    pub shield_turn: R,
}

#[derive(Clone, Copy)]
struct Passing {
    pass: SupportPass,
    from: Held,
    age: f32,
}

pub(super) struct Passes {
    passing: Option<Passing>,
    pub held: [Option<Held>; 2],
    keys: [u8; 2],
}

impl Default for Passes {
    fn default() -> Self { Self { passing: None, held: [None; 2], keys: [0, 1] } }
}

pub(super) struct Frame {
    pub to: Hand,
    pub held: Held,
    pub palms: [Option<Grip>; 2],
}

/// Where the light of a torch stands when the hand carrying it is in view.
#[derive(Clone, Copy)]
pub(crate) struct Fire {
    pub light: Light,
    pub at: V3,
    pub key: u64,
}

impl Fire {
    pub fn is(self, light: &Light) -> bool {
        (light.kind, light.x, light.y, light.h) == (self.light.kind, self.light.x, self.light.y, self.light.h)
    }
}

pub(super) fn torch_grip(hand: Hand, mut grip: Grip) -> Grip {
    let side = if hand == Hand::Right { 1. } else { -1. };
    grip.turn = gem_matter::aim(V(0.18, side * 0.14, 1.), V(-1., 0., 0.));
    grip
}

impl Passes {
    pub fn step(&mut self, p: &Player, events: &[Event], seat: usize, dt: f32, free: bool) {
        let last = std::mem::take(&mut self.held);
        let visible = |d: SupportPass| match d.of {
            Support::Shield => p.shield_selected(d.hand) && p.gear.shield_in(d.hand).is_some(),
            Support::Torch => p.torch_held(d.hand).is_some(),
            _ => false,
        };
        self.passing = self.passing.take().and_then(|mut moving| {
            moving.age += dt;
            (free && moving.age < moving.pass.duration() && visible(moving.pass)).then_some(moving)
        });
        for pass in events.iter().filter_map(|e| e.support_pass()).filter(|d| d.seat == seat) {
            let from = pass.hand.other().index();
            if pass.of == Support::Torch { self.keys.swap(from, pass.hand.index()); }
            self.passing = last[from].filter(|held| free && held.of == pass.of && visible(pass))
                .map(|from| Passing { pass, from, age: 0. });
        }
    }

    pub fn torch_key(&self, seat: u32, hand: Hand) -> u64 {
        // Separate from furniture, floor fires and the flames used only to light the room.
        (1 << 61) | u64::from(seat) << 1 | u64::from(self.keys[hand.index()])
    }

    pub fn frame(&self, p: &Player, who: Figure, pose: &Moves) -> Option<Frame> {
        let moving = self.passing?;
        let rest = moves::hand_grips(who, pose);
        let to = moving.pass.hand;
        let of = moving.pass.of;
        let start = moving.from.grip;
        let end = rest[to.other().index()];
        let end = if of == Support::Torch { torch_grip(to, end) } else { end };
        let u = (moving.age / moving.pass.duration()).clamp(0., 1.);
        let at = if of == Support::Shield { -0.16 } else { -0.07 };
        let grip = draw::carry(start, end, u, at);
        let catch = smooth(0., 0.5, u);
        let release = smooth(0.5, 1., u);
        let palms = [Hand::Left, Hand::Right].map(|hand| {
            let rest = rest[hand.other().index()];
            let rest = if of == Support::Torch { torch_grip(hand, rest) } else { rest };
            let (take, space) = if hand == to { (catch, (1. - release) * catch) }
                else { (1. - release, catch * (1. - release)) };
            let side = if hand == Hand::Left { -1. } else { 1. };
            let at = grip.at + V(-0.02, side * 0.065, -0.08) * space;
            Some(Grip { at: rest.at.lerp(at, take), turn: rest.turn.blend(grip.turn, take) })
        });
        let shield_turn = if of == Support::Shield {
            moving.from.shield_turn.blend(crate::shield::facing(to, p.gear.shield_raise(to), 0.), smooth(0., 1., u))
        } else { R::ID };
        Some(Frame { to, held: Held { of, grip, shield_turn }, palms })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Delver, Input, World, map::ThingKind, tape::Between};

    #[test]
    fn a_companion_passes_the_same_shield_through_the_middle() {
        let mut w = World::party(7, &Delver::ALL[..2]);
        let rest = moves::hand_grips(Figure::Pilgrim, &Moves::default());
        let mut passes = Passes::default();
        w.by(1, |w| w.player.weapons = vec![gem_core::Weapon::Sword]);
        for to in [Hand::Right, Hand::Left] {
            let from = to.other();
            w.events.clear();
            w.by(1, |w| {
                if w.player.gear.shield_in(from).is_none() { w.lab_shield(None); }
                assert!(w.ready_shield_in(from).is_empty());
                Between::ReadySupport(to, Support::Shield).on(w);
            });
            w.hears(0);
            let event = w.events.iter().find_map(|e| e.support_pass()).unwrap();
            assert_eq!(event.seat, 1);
            let grip = rest[from.other().index()];
            passes.held[from.index()] = Some(Held { of: Support::Shield, grip, shield_turn: R::ID });
            passes.step(w.seat(1), &w.events, 0, 0., true);
            assert!(passes.frame(w.seat(1), Figure::Pilgrim, &Moves::default()).is_none());
            passes.held[from.index()] = Some(Held { of: Support::Shield, grip, shield_turn: R::ID });
            passes.step(w.seat(1), &w.events, 1, 0., true);
            let start = passes.frame(w.seat(1), Figure::Pilgrim, &Moves::default()).unwrap();
            assert_eq!(start.to, to);
            assert!((start.held.grip.at - grip.at).len() < 0.001);
            passes.step(w.seat(1), &[], 1, event.duration() * 0.5, true);
            let middle = passes.frame(w.seat(1), Figure::Pilgrim, &Moves::default()).unwrap();
            assert!(middle.held.grip.at.0 > grip.at.0 + 0.1);
            assert!((middle.palms[0].unwrap().at - middle.palms[1].unwrap().at).len() > 0.1);
            passes.step(w.seat(1), &[], 1, event.duration(), true);
            assert!(passes.frame(w.seat(1), Figure::Pilgrim, &Moves::default()).is_none());
        }
    }

    #[test]
    fn a_companion_keeps_the_same_fire_when_a_torch_changes_hands() {
        let mut w = World::lab(7);
        let (x, y) = (w.player.x, w.player.y);
        w.floor.add_thing(ThingKind::Torch, x, y - 0.6, 0);
        let facing = Input { aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() };
        w.step(&facing);
        w.step(&Input { use_: true, ..facing });
        let mut passes = Passes::default();
        let key = passes.torch_key(0, Hand::Left);
        let rest = moves::hand_grips(Figure::Pilgrim, &Moves::default());
        passes.held[Hand::Left.index()] = Some(Held { of: Support::Torch, grip: rest[0], shield_turn: R::ID });
        w.events.clear();
        assert!(w.ready_torch_in(Hand::Right).is_empty());
        passes.step(&w.player, &w.events, 0, 0., true);
        let frame = passes.frame(&w.player, Figure::Pilgrim, &Moves::default()).unwrap();
        assert_eq!(frame.to, Hand::Right);
        assert!(w.player.torch_light(frame.to).is_some());
        assert_eq!(passes.torch_key(0, frame.to), key);
        assert_ne!(passes.torch_key(0, frame.to.other()), key);
        passes.step(&w.player, &[], 0, 1., false);
        assert!(passes.frame(&w.player, Figure::Pilgrim, &Moves::default()).is_none());
        assert_eq!(passes.torch_key(0, frame.to), key);
    }
}
