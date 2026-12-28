//! The delver steps into a committed blow. The pose, collision, and view share the swing clock.

use gem_matter::same::Alike;
use crate::{Act, Player, Weapon, contact::LANDS, wield::Hand};
use gem_matter::{Act as Motion, hands::TURN_SPAN, smooth};
use std::f32::consts::TAU;

impl Player {
    fn body_beat(&self, t: f32) -> f32 {
        let (wind, back) = self.swing_times();
        if t < wind { t / wind * LANDS }
        else { (LANDS + (t - wind) / back.larger(0.1) * (1. - LANDS)).smaller(1.) }
    }

    fn swing_side(&self) -> f32 { if self.weapon_hand() == Hand::Left { -1. } else { 1. } }

    /// Where the swing is drawn, given the time since the last step. Hold the pose on contact.
    pub fn swing_view_age(&self, since: f32) -> f32 {
        let age = self.act_t;
        if self.swing.hold > 0. { return age; }
        let at = (age + since - crate::tuning::DT).clamp(0., age);
        if self.swing.met > 0. && self.swing.met <= age { at.larger(self.swing.met) } else { at }
    }

    /// The rendered heading between simulation ticks, holding at the beat of contact.
    pub fn swing_view_heading(&self, alpha: f32) -> f32 {
        self.swing_heading(self.swing_view_age(alpha * crate::tuning::DT))
    }

    /// The heading of the body relative to the aim at this beat. The hand still
    /// traces its strike from the aim so that turning the body never doubles the arc.
    pub fn swing_heading(&self, t: f32) -> f32 {
        if self.act != Act::Attack || !matches!(self.weapon, Weapon::Greatsword | Weapon::Maul) { return 0.; }
        let motion = self.blow_motion(self.weapon);
        let phase = self.body_beat(t);
        let touched = self.swing.bounces() && t > self.swing.met;
        let before = if touched { self.body_beat(self.swing.met) } else { phase };
        let side = self.swing_side();

        if motion == Motion::Dive {
            // The edge leads the turn. The torso follows just behind, keeping the
            // edge visible as it passes in front rather than pinning it to the view.
            let turn = smooth(TURN_SPAN.0 + 0.08, TURN_SPAN.1 - 0.024, before);
            let settle = if touched { smooth(before, 1., phase) } else { 0. };
            return -side * TAU * (turn + (turn.round() - turn) * settle);
        }
        let swing = match (self.weapon, motion) {
            (Weapon::Greatsword, Motion::Open | Motion::Charge) => 0.25,
            (Weapon::Maul, Motion::Open | Motion::Charge | Motion::Reap | Motion::Fell) => 0.12,
            (_, Motion::Stir) => -0.17,
            _ => return 0.,
        };
        let windup = smooth(0., 0.24, before) * (1. - smooth(0.25, 0.43, before));
        let release = smooth(0.28, 0.58, before) * (1. - smooth(0.62, 1., before));
        // The hands pull away first. The heavier shoulders follow them off the stopped edge.
        let (wind, recover) = self.swing_times();
        let held = self.swing.rebound_left(t, wind, recover).map_or(1., |left| left * left);
        side * swing * (release - 0.55 * windup) * held
    }

    /// A step into the release measured forward and across the planted feet.
    pub(crate) fn swing_step_between(&self, was: f32, now: f32) -> (f32, f32) {
        if self.act != Act::Attack || !matches!(self.weapon, Weapon::Greatsword | Weapon::Maul)
            || self.motion.slide || self.motion.swim || self.vz != 0. || self.swing.bounces()
        { return (0., 0.); }
        let (forward, side, plant) = match (self.weapon, self.blow_motion(self.weapon)) {
            (_, Motion::Dive) => (0.18, 0.13, (0.55, 0.82)),
            (Weapon::Greatsword, Motion::Open | Motion::Charge) => (0.20, 0.12, (0.20, 0.66)),
            (Weapon::Maul, Motion::Charge | Motion::Reap) => (0.14, 0.05, (0.20, 0.62)),
            // Keep the feet under the raised head until it clears the roof check.
            (Weapon::Maul, Motion::Open | Motion::Fell) => (0.12, 0., (0.44, 0.68)),
            (_, Motion::Stir) => (0.06, -0.09, (0.24, 0.60)),
            _ => return (0., 0.),
        };
        let step = |at| {
            let u = self.body_beat(at);
            (smooth(plant.0, plant.1, u), smooth(0.18, 0.55, u) * (1. - smooth(0.62, 0.96, u)))
        };
        let (a, x) = step(was);
        let (b, y) = step(now);
        (forward * (b - a), side * self.swing_side() * (y - x))
    }
}
