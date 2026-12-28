//! Bare hands use their own reach and timing, and share the boot's rules for pushing weight.

use crate::{Act, Input, Player, World, ether::Cut, kick::{self, Meets}, tuning::{fists::*, noise}, wield::Hand};
use gem_matter::same::{Alike, Same};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blow { Punch, Power, Shove }

impl Blow {
    pub fn times(self) -> (f32, f32) { let (a, b, ..) = self.measures(); (a, b) }
    pub(crate) fn impact_speed(self) -> f32 { self.measures().4 }

    fn measures(self) -> (f32, f32, f32, i32, f32) {
        match self { Self::Punch => PUNCH, Self::Power => POWER, Self::Shove => SHOVE }
    }
}

impl Player {
    pub fn unarmed(&self) -> bool { Hand::ALL.into_iter().all(|side| self.weapon_in(side).is_none()) }

    pub fn free_fist(&self, hand: Hand) -> bool {
        self.held_clear(hand) && !(hand == self.lamp_hand() && self.lamp_up)
            && !(self.gear.shield_in(hand).is_some() && self.shield_free(hand))
    }

    pub fn fist_hand(&self) -> Option<Hand> {
        Hand::ALL.into_iter().find(|&hand| self.free_fist(hand))
    }

    /// The hand that began this punch. Old saves used the first available hand.
    pub fn striking_fist(&self) -> Option<Hand> {
        matches!(self.arms.hand_blow(), Some(Blow::Punch | Blow::Power))
            .then(|| self.arms.punch_hand().or_else(|| self.fist_hand())).flatten()
    }

    pub fn fist_charge(&self) -> Option<f32> {
        (self.act == Act::Charge && self.arms.hand_blow() == Some(Blow::Punch))
            .then(|| (self.act_t / CHARGE).clamp(0., 1.))
    }
}

impl World {
    pub(crate) fn fists_input(&mut self, mut input: Input, primary: bool) -> Input {
        let guard = input.combat && !primary && !input.attack && !input.offhand;
        let cancel = input.kick || input.next || input.prev || input.bag || input.use_ || input.use_held
            || input.drop_key || input.throw_arm || input.lamp || input.slot != 0
            || self.player.using.is_some() || self.player.motion.swim;
        let shield = guard && !cancel && !matches!(self.player.act, Act::Attack | Act::Kick | Act::Hurt | Act::Dead)
            && self.bring_up_shields();

        let p = &mut self.player;
        let down = [input.attack, input.offhand];
        let held = [primary && input.attack, input.offhand_draw && input.offhand];
        let pressed = Hand::ALL.map(|hand| {
            p.held_clear(hand) && p.wield.fist_pressed(hand, down[hand.index()])
        });
        let fresh = Hand::ALL.into_iter().find(|&hand| pressed[hand.index()] && p.free_fist(hand));
        let push = guard && !shield && !p.arms.held;
        let power = input.heavy && !p.arms.held;
        (p.arms.pressed, p.arms.held) = (input.attack, guard || input.heavy);
        (input.attack, input.heavy, input.offhand, input.offhand_draw) = (false, false, false, false);

        let release = if p.act == Act::Charge {
            let from = p.striking_fist().filter(|&hand| !cancel && !guard && p.free_fist(hand) && !down[hand.other().index()]);
            if from.is_some_and(|hand| held[hand.index()]) { return input; }
            p.act = Act::Idle;
            from.map(|hand| (if p.act_t >= CHARGE { Blow::Power } else { Blow::Punch }, hand))
        } else { None };
        if cancel || !matches!(p.act, Act::Idle | Act::Walk | Act::Run) || self.time < p.ready_at {
            return input;
        }

        let action = if push { p.fist_hand().map(|hand| (Blow::Shove, hand)) }
            else if power { p.fist_hand().map(|hand| (Blow::Power, hand)) }
            else { release.or_else(|| fresh.map(|hand| (Blow::Punch, hand))) };
        let Some((blow, hand)) = action else { return input; };
        p.arms.set_hand_blow(blow, hand);
        if release.is_none() && blow == Blow::Punch && held[hand.index()] {
            (p.act, p.act_t) = (Act::Charge, 0.);
            return input;
        }
        let (wind, recovery) = blow.times();
        (p.act, p.act_t, p.ready_at) = (Act::Attack, 0., self.time + wind + recovery * p.wounds.slowness());
        p.swing = Default::default();
        self.sim.struck = false;
        input
    }

    pub(crate) fn hand_strike(&mut self, blow: Blow) {
        let p = &self.player;
        let hand = if blow == Blow::Shove { p.fist_hand() } else { p.striking_fist() };
        if !hand.is_some_and(|hand| p.free_fist(hand)) || self.under_courtyard_ward() { return; }
        let (_, _, reach, damage, speed) = blow.measures();
        let (x, y) = (self.player.x, self.player.y);
        let mine = self.weight_behind();
        self.noise(x, y, noise::SWING, true);
        let touched = self.hand_meets(reach, ARC);
        self.sim.fist = true;
        match touched {
            Meets::Mob(i) => {
                let mut mobs = std::mem::take(&mut self.mobs);
                let m = &mut mobs[i];
                let aim = (m.y - y).arctangent2(m.x - x);
                let push = self.shared(speed, mine, m, aim).0;
                let cut = if damage > 0 { self.punches(aim, m.z) } else { Cut::None };
                self.sends_off(m, damage, aim, push, cut, true);
                mobs.append(&mut self.mobs);
                self.mobs = mobs;
            }
            Meets::Friend(k) if blow == Blow::Shove => {
                let q = self.seat(k);
                let aim = (q.y - y).arctangent2(q.x - x);
                let (push, _) = kick::shares(speed, mine, self.delver_heft(k));
                self.by(k, |w| {
                    w.player_sent(aim, push);
                    w.player.sent_by_friend = true;
                });
            }
            Meets::Thing(i) => {
                let t = &self.floor.things[i];
                let (dx, dy) = (t.x - x, t.y - y);
                let aim = dy.arctangent2(dx);
                if blow == Blow::Shove {
                    let its = self.thing_weighs(i);
                    let high = (self.player.eyes() + self.sim.pitch.tangent() * dx.hypotenuse(dy) - HIGH).larger(0.);
                    self.push_thing(i, aim, speed * mine / (1. + mine / its), high);
                } else if crate::map::is_breakable(t.kind) {
                    let cut = self.punches(aim, self.floor.foot_of(t));
                    self.chip(i, damage, aim, cut);
                }
            }
            _ => {}
        }
        self.sim.fist = false;
        if touched != Meets::Rest { self.noise(x, y, noise::HIT, true); }
    }
}
