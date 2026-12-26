//! Which hand holds each weapon. The active hand lends its weapon and recovery clock to the stroke rules.

use crate::{Act, Input, Player, Weapon, World};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hand {
    #[default] Right,
    Left,
}
crate::pack::pack_enum!(Hand { Right, Left });

impl Hand {
    pub fn other(self) -> Self {
        match self { Self::Right => Self::Left, Self::Left => Self::Right }
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Wield {
    /// The weapon in the hand that is not running the current stroke.
    spare: Option<Weapon>,
    active: Hand,
    spare_ready: f32,
    spare_loads_until: f32,
}
crate::pack::pack!(Wield { spare, active, spare_ready, spare_loads_until });

impl Weapon {
    /// Arms whose draw, swing or firing mechanism needs both hands.
    pub fn needs_both_hands(self) -> bool {
        matches!(self, Self::Blunderbuss | Self::Maul | Self::Greatsword | Self::Bow | Self::Surveyor | Self::Ram | Self::Caster)
    }
}

impl Player {
    pub fn weapon_in(&self, hand: Hand) -> Option<Weapon> {
        if self.wield.active == hand { Some(self.weapon) } else { self.wield.spare }
    }

    pub fn weapon_hand(&self) -> Hand { self.wield.active }

    pub(crate) fn wield_sane(&self) -> bool {
        self.wield.spare.is_none_or(|w| w != self.weapon && self.weapons.contains(&w))
            && [self.wield.spare_ready, self.wield.spare_loads_until].iter().all(|v| v.is_finite() && *v >= 0.)
    }

    pub(crate) fn wield_checkpoint(&self) -> Option<String> {
        let w = &self.wield;
        if w.active == Hand::Right && w.spare.is_none() { return None; }
        Some(format!("{},{}", (w.active == Hand::Left) as u8, w.spare.map_or(String::new(), |s| (s as usize).to_string())))
    }

    pub(crate) fn read_wield_checkpoint(&mut self, text: &str) -> Option<()> {
        let (hand, spare) = text.split_once(',')?;
        self.wield.active = match hand { "0" => Hand::Right, "1" => Hand::Left, _ => return None };
        self.wield.spare = if spare.is_empty() { None } else { Some(Weapon::from_index(spare.parse().ok()?)?) };
        self.wield_sane().then_some(())
    }
}

impl World {
    pub(crate) fn clear_other_weapon(&mut self, w: Weapon) {
        if self.player.wield.spare == Some(w) { self.player.wield.spare = None; }
    }

    /// Assign a weapon already carried. One physical weapon can only occupy one hand.
    pub fn equip_in(&mut self, hand: Hand, weapon: Weapon) -> String {
        if !self.player.weapons.contains(&weapon) { return "You do not have that.".into(); }
        if self.player.weapon_in(hand) == Some(weapon) { return String::new(); }
        if matches!(self.player.act, Act::Attack | Act::Kick) && !self.sim.struck { return "Finish the blow first.".into(); }
        let p = &mut self.player;
        if p.weapon_in(hand.other()) == Some(weapon) {
            // Moving one of the held weapons trades the hands, including an empty one.
            p.wield.active = p.wield.active.other();
        } else if p.weapon_hand() == hand {
            self.draws(weapon);
        } else {
            p.wield.spare = Some(weapon);
            p.wield.spare_ready = self.time;
            p.wield.spare_loads_until = 0.;
        }
        let p = &mut self.player;
        if p.weapon_in(Hand::Left).is_some() && p.lamp_up { (p.lamp_up, p.raise) = (false, 0.); }
        String::new()
    }

    /// The existing stroke code reads the weapon that actually took the input. An occupied pair
    /// stays readied while alternating attacks. Taking up a two-handed weapon still takes a draw.
    pub(crate) fn choose_weapon_hand(&mut self, input: &Input) -> Input {
        let hand = if input.attack { Hand::Right } else if input.offhand { Hand::Left } else { return *input };
        if self.player.weapon_hand() == hand { return Input { attack: true, ..*input }; }
        let p = &mut self.player;
        let Some(next) = p.wield.spare else { return Input { attack: false, ..*input } };
        if matches!(p.act, Act::Attack | Act::Kick | Act::Hurt) || p.arms.draw > 0. {
            return Input { attack: false, ..*input };
        }
        if self.time < p.wield.spare_ready { return Input { attack: false, ..*input }; }

        let needs_draw = p.weapon.needs_both_hands() || next.needs_both_hands();
        p.wield.spare = Some(std::mem::replace(&mut p.weapon, next));
        p.wield.active = hand;
        std::mem::swap(&mut p.ready_at, &mut p.wield.spare_ready);
        std::mem::swap(&mut p.gear.loads_until, &mut p.wield.spare_loads_until);
        p.arms.clear_grip();
        if needs_draw {
            self.draws(next);
            return Input { attack: false, ..*input };
        }
        Input { attack: true, ..*input }
    }
}
