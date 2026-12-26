//! How a weapon travels between a live grip and the place it is carried.

use gem_core::{Player, Weapon, wield::Hand};
use gem_matter::V;

#[derive(Clone, Copy, Default)]
enum Route { #[default] Low, Hip, Back, Floor }

impl Route {
    fn from_mounts(weapon: Weapon, mounts: [Option<Weapon>; 2]) -> Self {
        if mounts[0] == Some(weapon) { Self::Hip }
        else if mounts[1] == Some(weapon) { Self::Back }
        else { Self::Low }
    }

    fn pose(self, down: f32) -> (V, f32, f32) {
        let arc = 4. * down * (1. - down);
        let (shift, turn, tilt) = match self {
            Self::Low => (V(-0.19 * down, 0.26 * arc, -0.64 * down), 0.12 * arc, -0.17 * down),
            Self::Hip => (V(-0.28 * down, 0.50 * down + 0.19 * arc, -0.78 * down), 0.27 * down, -0.27 * down),
            Self::Back => (V(-0.43 * down, 0.56 * down + 0.20 * arc, 0.84 * down), 0.31 * down, 0.38 * down),
            Self::Floor => (V(0.13 * down, 0.12 * arc, -0.92 * down), 0.04 * down, -0.30 * down),
        };
        (shift, turn, tilt)
    }
}

#[derive(Default)]
pub(super) struct Motion {
    mounts: [Option<Weapon>; 2],
    shown: [Option<Weapon>; 2],
    chosen: Option<(Hand, Weapon)>,
    old_hand: Hand,
    draw: Route,
    leave: Route,
    other: (Route, f32),
}

impl Motion {
    /// Says whether this weapon was already visible in this hand on the last frame.
    pub(super) fn observe(&mut self, p: &Player, held: Option<Weapon>, from_floor: bool, off: Option<Weapon>, dt: f32) -> bool {
        let hand = p.weapon_hand();
        let wanted = p.weapon;
        let mounts = p.slung_arms();
        let seen = self.shown[hand.index()] == Some(wanted);
        let spare = hand.other().index();
        if let Some(w) = off {
            if self.shown[spare] != off {
                self.other = (Route::from_mounts(w, self.mounts), 0.);
            } else if self.chosen.is_some_and(|(h, _)| h.index() == spare) {
                self.other.1 = 1.;
            }
            self.other.1 = (self.other.1 + dt / 0.29).min(1.);
        }
        self.shown[spare] = off;
        self.shown[hand.index()] = p.visible_weapon_in(hand);
        if self.chosen != Some((hand, wanted)) || !seen && self.shown[hand.index()].is_some() {
            self.old_hand = self.chosen.map_or(hand, |(hand, _)| hand);
            self.chosen = Some((hand, wanted));
            self.draw = if from_floor { Route::Floor } else { Route::from_mounts(wanted, self.mounts) };
            self.leave = held.map_or(Route::Low, |w| {
                if p.weapons.contains(&w) { Route::from_mounts(w, mounts) } else { Route::Floor }
            });
        }
        self.mounts = mounts;
        seen
    }

    pub(super) fn off_frame(&self, hand: Hand) -> (V, f32, f32) {
        let (shift, turn, tilt) = self.other.0.pose(1. - super::smooth(self.other.1));
        (shift, if hand == Hand::Left { -turn } else { turn }, tilt)
    }

    pub(super) fn frame(&self, away: bool, hand: Hand, down: f32) -> (Hand, V, f32, f32) {
        let (route, hand) = if away { (self.leave, self.old_hand) } else { (self.draw, hand) };
        let (shift, turn, tilt) = route.pose(down);
        (hand, shift, if hand == Hand::Left { -turn } else { turn }, tilt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_back_and_the_hip_move_the_hand_in_opposite_directions() {
        let mounts = [Some(Weapon::Sword), Some(Weapon::Greatsword)];
        let hip = Route::from_mounts(Weapon::Sword, mounts);
        let back = Route::from_mounts(Weapon::Greatsword, mounts);
        assert!(hip.pose(0.65).0.2 < -0.4);
        assert!(back.pose(0.65).0.2 > 0.4);
        assert_eq!(hip.pose(0.).0, V::default());
        assert_eq!(back.pose(0.).0, V::default());
    }
}
