//! Draw back a blow, take the weight of an incoming edge, or commit to the weapon's own stroke.

use gem_matter::same::{Alike, Same};
use super::*;
use crate::{sim::angle_gap, tuning::guard::*};
use std::f32::consts::{PI, TAU};

/// Where a held blow comes from, as the player sees it, with either hand. `Own`: they have not said, and the weapon goes its usual way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side { #[default] Own, Left, Right, Above }
crate::pack::pack_enum!(Side { Own, Left, Right, Above });

/// The side a blow is held back to, and which way one looked when it was drawn: round and up, in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drawn { pub side: Side, pub face: f32, pub pitch: f32 }
crate::pack::pack!(Drawn { side, face, pitch });

impl Drawn {
    /// A clear turn of the view since it was drawn says where the blow comes from, and without one the step does.
    fn reads(&mut self, input: &Input, face: f32) {
        let turned = input.aim.map_or(0., |aim| (aim - self.face + PI).rem_euclid(TAU) - PI);
        let (aside, up) = (turned.abs() / TURNED, (input.pitch - self.pitch) / RAISED);
        self.side = if up >= 1. && up > aside { Side::Above }
            else if aside >= 1. { if turned < 0. { Side::Left } else { Side::Right } }
            else { stepped(input, input.aim.unwrap_or(face)) };
    }
}
/// The side a step goes to, for somebody who looks along `face`.
fn stepped(input: &Input, face: f32) -> Side {
    let (s, c) = face.sine_cosine();
    let (ahead, right) = (input.mx * c + input.my * s, input.my * c - input.mx * s);
    let step = ahead.hypotenuse(right);
    if step < STEPPED { Side::Own }
    else if right.abs() >= step * SIDELONG { if right < 0. { Side::Left } else { Side::Right } }
    else if ahead > 0. { Side::Above }
    else { Side::Own }
}

impl Weapon {
    pub(crate) fn supports_parry(self) -> bool { self.info().balls == 0 && !self.uses_shafts() }
}

impl Player {
    pub fn charge_time(&self) -> f32 { CHARGE + self.working_arm().windup * WEIGHT }

    /// How far the guard rises during the same parry window in either view.
    pub fn parry_raise_at(&self, age: f32) -> f32 {
        gem_matter::smooth(0., OPENS, age) * (1. - gem_matter::smooth(CLOSES, SPECIAL, age))
    }

    /// Whether what is in hand can be held back to more than one side.
    fn takes_sides(&self) -> bool { matches!(self.gear.like(self.weapon), Sword | Maul) }

    /// How a held blow goes from the side it is drawn back to. The left hand does what the right one does, mirrored.
    /// With a weapon in each hand, each comes from its own side unless another was chosen.
    pub fn held_motion(&self) -> gem_matter::Act {
        use gem_matter::Act;
        if !self.takes_sides() { return Act::Charge; }
        let side = match (self.arms.drawn.side, self.weapon_hand()) {
            (Side::Own, crate::wield::Hand::Right) if self.pair_of_blades() => Side::Right,
            (Side::Own, crate::wield::Hand::Left) if self.pair_of_blades() => Side::Left,
            (side, _) => side,
        };
        let across = match side {
            Side::Own => return Act::Charge,
            Side::Above => return Act::Fell,
            Side::Left => self.weapon_hand() == crate::wield::Hand::Right,
            Side::Right => self.weapon_hand() == crate::wield::Hand::Left,
        };
        // Unasked, a maul comes down from the shoulder before it goes across. Asked for that side, it goes level.
        if !across { Act::Reap } else if self.gear.like(self.weapon) == Maul { Act::Stir } else { Act::Charge }
    }

    pub fn can_parry(&self) -> bool {
        self.visible_weapon_in(self.weapon_hand()).is_some_and(Weapon::supports_parry)
            && !self.arms.wedged && self.using.is_none()
    }
}

impl World {
    /// A right-button tap opens a brief defense. Holding past it commits to the weapon's heavier move.
    /// With a shield the button brings up its boards. Each weapon hand releases its own drawn blow. Two that are drawn together
    /// strike one after the other, and anything else in the other hand calls the drawn blow off.
    pub(crate) fn combat_input(&mut self, mut input: Input, primary: bool) -> Input {
        if self.player.unarmed() { return self.fists_input(input, primary); }
        if primary && !input.attack { input.combat = false; }
        let right = input.combat && !primary && !input.attack && !input.offhand;
        let offhand = input.offhand && input.offhand_draw;
        let cancel = input.kick || input.next || input.prev || input.use_ || input.bag || input.slot != 0;
        if self.player.act == Act::Charge {
            let p = &mut self.player;
            let left = p.weapon_hand() == crate::wield::Hand::Left;
            let right_held = primary && input.attack;
            let (held, other) = if left { (offhand, right_held) } else { (right_held, offhand) };
            let both = p.pair_of_blades() && (p.wield.owes_blow() || held && other);
            let cancel = cancel || !(both && other) && if left { input.attack || input.offhand && !offhand } else { input.offhand };
            if held && !cancel && p.can_parry() {
                if p.takes_sides() { let face = p.face; p.arms.drawn.reads(&input, face); }
                if both { p.draws_beside(other, self.time); }
                input.attack = false;
                return input;
            }
            p.act = Act::Idle;
            input.attack = !cancel && !right && p.can_parry();
            input.heavy = input.attack && p.act_t >= p.charge_time();
            input.combat = input.attack;
            if input.attack && both { p.follows_lead(self.time); } else { p.wield.clear_attack(); }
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
        let beside = offhand && self.player.pair_of_blades();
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
            && if self.player.weapon_hand() == crate::wield::Hand::Left { offhand } else { primary && (!input.offhand || beside) } {
            let p = &mut self.player;
            if p.can_parry() && self.time >= p.ready_at && p.arms.counter <= self.time {
                (p.act, p.act_t) = (Act::Charge, 0.);
                p.arms.drawn = Drawn { side: Side::Own, face: input.aim.unwrap_or(p.face), pitch: input.pitch };
                p.wield.clear_attack();
                if beside && p.weapon_hand() == crate::wield::Hand::Right { p.draws_beside(true, self.time); }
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
