//! Present a catch before yielding into the recovery.

use crate::{camera::Camera, grains::Grains};
use gem_core::{Weapon, make::Make};
use gem_matter::{Act, Figure, Part, R, V};
use super::Fit;

pub(crate) const RECOVER: f32 = 0.23;

pub(crate) fn catch(age: f32) -> (f32, f32) {
    let cross = 1. - super::smooth((age - 0.060) / 0.160);
    let yield_back = super::smooth(age / 0.035) * (1. - super::smooth((age - 0.035) / 0.105));
    (cross, yield_back)
}

/// Leave the caught pose during the windup, before the edge can touch anything.
pub(crate) fn riposte(since_catch: f32, age: f32, wind: f32) -> Option<(f32, f32, f32)> {
    let opening = age / (wind * 0.60);
    if !(0. ..RECOVER).contains(&since_catch) || !(0. ..1.).contains(&opening) { return None; }
    let (guard, jolt) = catch(since_catch);
    (guard > 0.).then(|| (guard, jolt, 1. - super::smooth(opening)))
}

/// Place the catch cue on the visible blade or haft, using the same fitted grip as the arm. `held`: that grip, if it is not the pose's own.
pub(super) fn contact(f: Figure, w: Weapon, u: f32, held: Option<(V, R)>, shift: V, (cam, fit): (&Camera, Fit), left: bool, side: f32, made: Option<Make>) -> Option<V> {
    let reach = match w {
        Weapon::Found => return None,
        Weapon::Knife => 0.30,
        Weapon::Greatsword => 0.54,
        Weapon::Maul | Weapon::Bill | Weapon::Staff | Weapon::Spear => 0.52,
        Weapon::Flail | Weapon::Pick | Weapon::Axe => 0.41,
        _ => 0.48,
    };
    let (at, turn) = held.unwrap_or_else(|| gem_matter::hands::grip(f, Act::Carry, u));
    let along = (reach - side * if left { -0.07 } else { 0.07 }) * gem_core::make::proportions(w, made).0;
    let point = Part { at: at + turn.2 * along, turn };
    Some(Grains::fitted_part(fit, point, shift, cam, left).at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Input, Mode, World, tuning::DT, wield::Hand};
    use gem_matter::hands::{grip, melee_grip};
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn a_real_parry_opens_the_counter_at_the_crossed_grip() {
        for weapon in [Weapon::Sword, Weapon::Greatsword, Weapon::Maul] {
            for hand in Hand::ALL {
                let mut w = World::lab(5);
                w.mobs.clear();
                if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
                if hand == Hand::Left { assert!(w.equip_in(hand, w.player.weapon).is_empty()); }
                assert!(w.equip_in(hand, weapon).is_empty());
                let step = |w: &mut World, input| w.step(&Input { aim: Some(-FRAC_PI_2), pitch: -0.15, ..input });
                while w.time < w.player.ready_at { step(&mut w, Input::default()); }
                w.lab_stand(9.5, 8.6);
                let id = w.lab_guard(9.5, 7.35, false);
                let foe = w.mobs.iter_mut().find(|mob| mob.id == id).unwrap();
                foe.face = FRAC_PI_2;
                foe.set(Mode::Windup);
                for _ in 0..24 { step(&mut w, Input::default()); }
                let mut caught = None;
                for _ in 0..10 {
                    step(&mut w, Input { combat: true, ..Default::default() });
                    if w.events.iter().any(|e| e.parry() == Some((w.seated(), hand, weapon))) {
                        caught = Some(w.time);
                        break;
                    }
                }
                let caught = caught.unwrap_or_else(|| panic!("{hand:?} {weapon:?} did not catch the guard"));
                step(&mut w, Input::default());
                step(&mut w, Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, ..Default::default() });
                assert!(w.player.arms.quick, "{hand:?} {weapon:?} did not answer with a quick strike");
                let wind = w.player.swing_times().0;
                let (raise, _, share) = riposte(w.time - caught, w.player.act_t, wind).unwrap();
                let f = weapon.arm();
                let pose = w.player.blow_motion(weapon);
                let crossed = grip(f, Act::Carry, raise);
                assert_eq!(melee_grip(f, pose, 0., Some((raise, share))), crossed);
                assert!((grip(f, pose, 0.).0 - crossed.0).len() > 0.10);
                // The old catch must not pull the grip back during the contact or its rebound.
                assert!(riposte(w.time - caught, wind * (2. / 3.), wind).is_none());
                assert!(riposte(RECOVER + DT, 0., wind).is_none());
            }
        }
    }
}
