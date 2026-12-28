//! Draw back a blow, take the weight of an incoming edge, or commit to the weapon's own stroke.

use gem_matter::same::{Alike, Same};
use super::*;
use crate::{sim::angle_gap, tuning::guard::*};

impl Weapon {
    pub(crate) fn supports_parry(self) -> bool { self.info().balls == 0 && !self.uses_shafts() }
}

impl Player {
    pub fn charge_time(&self) -> f32 { CHARGE + self.working_arm().windup * WEIGHT }

    /// How far the guard rises during the same parry window in either view.
    pub fn parry_raise_at(&self, age: f32) -> f32 {
        gem_matter::smooth(0., OPENS, age) * (1. - gem_matter::smooth(CLOSES, SPECIAL, age))
    }

    pub fn can_parry(&self) -> bool {
        self.visible_weapon_in(self.weapon_hand()).is_some_and(Weapon::supports_parry)
            && !self.arms.wedged && self.using.is_none()
    }
}

impl World {
    /// A right-button tap opens a brief defense. Holding past it commits to the weapon's heavier move.
    /// With a shield the button brings up its boards. Each weapon hand releases its own drawn blow.
    pub(crate) fn combat_input(&mut self, mut input: Input, primary: bool) -> Input {
        if self.player.unarmed() { return self.fists_input(input, primary); }
        if primary && !input.attack { input.combat = false; }
        let right = input.combat && !primary && !input.attack && !input.offhand;
        let offhand = input.offhand && input.offhand_draw;
        let cancel = input.kick || input.next || input.prev || input.use_ || input.bag || input.slot != 0;
        if self.player.act == Act::Charge {
            let p = &mut self.player;
            let left = p.weapon_hand() == crate::wield::Hand::Left;
            let cancel = cancel || if left { input.attack || input.offhand && !offhand } else { input.offhand };
            let held = if left { offhand } else { primary && input.attack };
            if held && !cancel && p.can_parry() {
                input.attack = false;
                return input;
            }
            p.act = Act::Idle;
            input.attack = !cancel && !right && p.can_parry();
            input.heavy = input.attack && p.act_t >= p.charge_time();
            input.combat = input.attack;
            p.arms.held = false;
            return input;
        }
        if self.player.act == Act::Parry {
            let p = &mut self.player;
            if cancel || input.offhand || !p.can_parry() {
                p.act = Act::Idle;
                p.ready_at = p.ready_at.larger(self.time + RECOVERY);
            } else if right && p.act_t >= SPECIAL {
                p.act = Act::Idle;
                p.arms.held = false;
                input.heavy = true;
                input.combat = false;
                return input;
            } else {
                if p.act_t >= CLOSES && !right {
                    p.act = Act::Idle;
                    p.ready_at = p.ready_at.larger(self.time + RECOVERY);
                }
                input.attack = false;
                return input;
            }
        }
        let free = !matches!(self.player.act, Act::Attack | Act::Kick | Act::Hurt | Act::Dead);
        if right {
            if free && !cancel && !self.bring_up_shields() {
                let p = &mut self.player;
                p.use_exposed_guard(self.time);
                if p.can_parry() && self.time >= p.ready_at && !p.arms.held {
                    (p.act, p.act_t) = (Act::Parry, 0.);
                    (p.arms.queued, p.arms.primed, p.arms.taps) = (false, false, 0);
                } else if p.weapon.uses_shafts() || p.weapon.info().balls > 0 { input.heavy = true; }
            }
        } else if input.attack && !input.heavy && !cancel && free
            && if self.player.weapon_hand() == crate::wield::Hand::Left { offhand } else { primary && !input.offhand } {
            let p = &mut self.player;
            if p.can_parry() && self.time >= p.ready_at && p.arms.counter <= self.time {
                (p.act, p.act_t) = (Act::Charge, 0.);
                input.attack = false;
            }
        }
        // A primary tap that is already acting is a normal swing; only a release carries windup from the draw.
        if input.attack { input.combat = false; }
        input
    }

    /// The other blade has made it to the player. A trap, a claw or a blow from behind does not meet the guard.
    pub(crate) fn deflects(&mut self, m: &mut Mob) -> bool {
        let seat = self.seated();
        let p = &mut self.player;
        let yaw = (m.y - p.y).arctangent2(m.x - p.x);
        if p.act != Act::Parry || !(OPENS..CLOSES).contains(&p.act_t)
            || angle_gap(yaw, p.face) > FRONT || !p.can_parry() { return false; }
        (p.act, p.act_t) = (Act::Idle, 0.);
        p.arms.counter = self.time + RIPOSTE;
        p.arms.taps = 0;
        p.arms.beat = 0;
        m.set(Mode::Stagger);
        m.timer = STAGGER;
        let (x, y) = ((p.x + m.x) * 0.5, (p.y + m.y) * 0.5);
        let n = ((yaw - p.face + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) / FRONT;
        let cells = (seat as u64) << 9 | (p.weapon_hand().index() as u64) << 8 | p.weapon as u64;
        self.events.push(Event { kind: Ev::Parried, x, y, h: crate::tuning::EYE_H - 0.25, n: n.clamp(-1., 1.), cells, mob: None });
        self.noise(x, y, crate::tuning::noise::HIT, true);
        self.say("Parried. Strike back.");
        true
    }
}
