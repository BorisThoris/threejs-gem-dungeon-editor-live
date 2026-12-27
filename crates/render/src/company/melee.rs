//! What a companion's weapon and its support hand do through the swing.

use gem_core::{Act, Player, Weapon, wield::Hand};
use gem_matter::{Act as Motion, Figure, moves::{self, Grip, Moves}};

pub(super) fn claimed(p: &Player, hand: Hand) -> bool {
    p.visible_weapon_in(hand).is_some_and(Weapon::needs_both_hands)
        && (p.arms.draw > 0. || p.weapon == Weapon::Crossbow && p.arms.load > 0.
            || matches!(p.act, Act::Attack | Act::Charge | Act::Parry))
}

/// Bring the free hand onto the same handle. When it had a lantern, the lantern hangs at the hip.
pub(super) fn brace(p: &Player, who: Figure, hand: Hand, pose: &mut Moves, brace: &mut f32, dt: f32) {
    let long = matches!(p.visible_weapon_in(hand), Some(Weapon::Greatsword | Weapon::Maul));
    let reaching = pose.reach.iter().any(Option::is_some);
    let using = !reaching && !p.climbing() && !p.motion.swim && !matches!(p.act, Act::Dead | Act::Kick | Act::Hurt);
    let ready = long && using && !p.rests_two_handed_weapon();
    let next = if ready { 1. } else { 0. };
    super::near(brace, next, dt * if ready { 8. } else { 6. });
    if *brace == 0. || !long || !using { return; }
    let take = gem_matter::smooth(0., 1., *brace);
    let [lead, support] = [hand.other().index(), hand.index()];
    let grips = moves::hand_grips(who, pose);
    let Grip { at, turn } = grips[lead];
    let side = if hand == Hand::Right { -1. } else { 1. };
    pose.reach[support] = Some(Grip { at: grips[support].at.lerp(at - turn.2 * gem_matter::hands::SUPPORT_GAP, take),
        turn: grips[support].turn.blend(turn.then(gem_matter::yaw(side * 0.56)), take) });
    pose.guard[support] *= 1. - take;
    if p.lamp_hand() == hand.other() { pose.lamp_hip = take; }
}

/// The chain uses the same authored beat as the close view, including when a surface throws the stroke back.
pub(super) fn flail(p: &Player, age: f32) -> (Motion, f32) {
    if p.act == Act::Charge {
        let hold = gem_matter::smooth(0., p.charge_time(), p.act_t);
        return (Motion::Charge, hold * gem_core::tuning::guard::DRAWN * 3. / 7.);
    }
    let (wind, recover) = p.swing_times();
    if age >= wind + recover || matches!(p.act, Act::Parry | Act::Kick | Act::Hurt | Act::Dead) { return (Motion::Idle, 0.); }
    let lands = 3. / 7.;
    let phase = p.swing.rebound(age, wind, recover, lands).unwrap_or_else(||
        if age < wind { age / wind * lands } else { lands + (age - wind) / recover * (1. - lands) });
    (p.blow_motion(p.weapon), phase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Input, World, seen};
    use gem_matter::V;

    #[test]
    fn both_companion_hands_meet_the_same_handle_during_the_windup_and_guard() {
        for h in Hand::ALL {
            for guard in [false, true] {
                let mut w = World::lab(7);
                w.player.weapons.push(Weapon::Greatsword);
                assert!(w.ready_support(h.other(), gem_core::wield::Support::Lantern).is_empty());
                if h == Hand::Left { assert!(w.equip_in(h, Weapon::Sword).is_empty()); }
                assert!(w.equip_in(h, Weapon::Greatsword).is_empty());
                w.mobs.clear();
                while w.time < w.player.ready_at { w.step(&Input::default()); }
                assert_eq!(w.player.weapon_hand(), h);
                let input = Input { attack: !guard && h == Hand::Right, combat: guard || h == Hand::Right,
                    offhand: !guard && h == Hand::Left, offhand_draw: !guard && h == Hand::Left, ..Input::default() };
                for _ in 0..7 { w.step(&input); }
                assert_eq!(w.player.act, if guard { Act::Parry } else { Act::Charge }, "{h:?}");
                assert!(claimed(&w.player, h));
                let (does, u) = seen::does(&w.player, 99.);
                assert_eq!(does, if guard { moves::Does::Guard } else { moves::Does::Wind });
                assert!(u > 0.);
                let f = Figure::Courier;
                let mut pose = Moves { does, u, left: h == Hand::Left, left_ready: h == Hand::Left,
                    lamp: 1., lamp_right: h == Hand::Left, ..Default::default() };
                let mut bracing = 0.;
                brace(&w.player, f, h, &mut pose, &mut bracing, 1.);
                assert_eq!(pose.lamp_hip, 1.);
                let mut parts = vec![];
                let [lead, support] = [h.other().index(), h.index()];
                let hands = moves::stand(f, &pose, &mut parts);
                let at = hands[lead].at - hands[lead].turn.2 * gem_matter::hands::SUPPORT_GAP;
                assert!((hands[support].at - at).len() < 0.001, "{h:?} {does:?}");
            }
        }
    }

    #[test]
    fn every_flail_link_follows_the_world_grip_and_retracts_after_contact() {
        let mut w = World::lab(7);
        w.player.weapons.push(Weapon::Flail);
        assert!(w.equip(Weapon::Flail).is_empty());
        w.mobs.clear();
        while w.time < w.player.ready_at { w.step(&Input::default()); }
        w.step(&Input { attack: true, ..Input::default() });
        assert_eq!(w.player.act, Act::Attack);
        let (wind, _) = w.player.swing_times();
        let by = Grip { at: V(0.33, -0.26, 1.18), turn: gem_matter::aim(V(0.7, 0.2, 0.5), V(-1., 0., 0.)) };
        let mut rest = vec![];
        let mut stroke = vec![];
        let f = Figure::WFlail;
        moves::hold(f, &by, &mut rest);
        let (act, phase) = flail(&w.player, wind);
        moves::hold_during(f, &by, act, phase, &mut stroke);
        assert_eq!(stroke.len(), rest.len());
        let parts = stroke.iter().zip(&rest).map(|(a, b)| (a.at - b.at).len()).collect::<Vec<_>>();
        let moving = parts.iter().filter(|&&d| d > 0.008).count();
        assert!(moving >= 7, "only {moving} articulated parts moved");
        w.player.swing.met = wind;
        w.player.swing.back = 1.;
        let (act, phase) = flail(&w.player, wind + 0.10);
        moves::hold_during(f, &by, act, phase, &mut stroke);
        let retained = stroke.iter().zip(&rest).map(|(a, b)| (a.at - b.at).len()).sum::<f32>();
        assert!(retained < parts.iter().sum::<f32>(), "the links return with the rebound");
    }
}
