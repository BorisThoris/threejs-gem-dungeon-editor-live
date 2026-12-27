//! Each companion's blade follows its own swing and return.

use gem_core::{Act, Player, Weapon, contact::Swing, seen, wield::Hand};
use gem_matter::{Act as Motion, Figure, moves::{self, Does, Moves}};
use crate::hands::{BLOW_LANDS, stroke_phase};

#[derive(Clone, Copy)]
struct Stroke {
    weapon: Weapon,
    does: Does,
    act: Motion,
    age: f32,
    times: (f32, f32),
    contact: Swing,
}

#[derive(Default)]
pub(super) struct Blades([Option<Stroke>; 2]);

impl Blades {
    pub fn reset(&mut self) { self.0 = [None; 2]; }

    pub fn pose(&mut self, p: &Player, who: Figure, pose: &mut Moves, age: f32, dt: f32) {
        let visible = Hand::ALL.map(|h| p.visible_weapon_in(h));
        if !visible.iter().all(|w| w.is_some_and(|w| !w.needs_both_hands() && p.gear.info(w).balls == 0))
            || matches!(p.act, Act::Dead | Act::Hurt | Act::Kick)
        {
            self.reset();
            return;
        }

        for (one, weapon) in self.0.iter_mut().zip(visible) {
            if let Some(stroke) = one {
                stroke.age += dt;
                if Some(stroke.weapon) != weapon || stroke.age >= stroke.times.0 + stroke.times.1 { *one = None; }
            }
        }
        let lead = p.weapon_hand();
        let other = lead.other();
        self.0[lead.index()] = matches!(pose.does, Does::Slash | Does::Chop | Does::Thrust | Does::Return | Does::Turn)
            .then(|| Stroke { weapon: p.weapon, does: pose.does, act: p.blow_motion(p.weapon), age,
                times: p.swing_times(), contact: p.swing });

        let index = other.other().index();
        if pose.reach[index].is_some() { return; }
        let mut rest = Moves { does: Does::Nothing, u: 0., left: other == Hand::Left, reach: [None; 2], ..*pose };
        if let Some(stroke) = self.0[other.index()] {
            (rest.does, rest.u) = (stroke.does, seen::edge_phase(stroke.age, stroke.times, &stroke.contact));
        }
        pose.reach[index] = Some(moves::hand_grips(who, &rest)[index]);
    }

    pub fn flail(&self, hand: Hand) -> (Motion, f32) {
        let Some(stroke) = self.0[hand.index()] else { return (Motion::Idle, 0.); };
        let (wind, recover) = stroke.times;
        (stroke.act, stroke.contact.rebound(stroke.age, wind, recover, BLOW_LANDS)
            .unwrap_or_else(|| stroke_phase(stroke.age, wind, recover)))
    }
}
