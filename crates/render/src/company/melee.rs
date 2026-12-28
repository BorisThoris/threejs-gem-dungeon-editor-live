//! What a companion's weapon and its support hand do through the swing.

use gem_core::{Act, Player, Weapon, wield::Hand};
use gem_matter::{Act as Motion, Figure, R, V, moves::{self, Grip, Moves}, smooth, yaw};
use crate::hands::{BLOW_LANDS, charge_pose, stroke_phase};

/// Carry the heavy weapon through its authored arc, in the aim frame while the torso turns under it.
fn long_grip(p: &Player, who: Figure, hand: Hand, pose: &Moves, (age, body_turn): (f32, f32)) -> Option<Grip> {
    let drawing = p.act == Act::Charge;
    let (act, phase) = if drawing { charge_pose(p, age.min(p.act_t)) }
        else if p.weapon == Weapon::Maul && p.arms.wedged { (Motion::Kneel, 1.) }
        else { stroke(p, age)? };
    let f = p.gear.like(p.weapon).arm();
    let (home, _) = gem_matter::hands::grip(f, Motion::Idle, 0.);
    let (at, turn) = gem_matter::hands::grip(f, act, phase);
    let side = if hand == Hand::Left { -1. } else { 1. };
    let mirror = |v: V| V(v.0, v.1 * side, v.2);

    let rest = Moves { does: moves::Does::Nothing, ..*pose };
    let anchor = moves::hand_grips(who, &rest)[hand.other().index()];
    let center = V(anchor.at.0 * 0.20, 0., anchor.at.2);
    let pull = mirror(at - home) * 0.64;
    let ease = if act == Motion::Kneel { 1. } else { smooth(0., 0.18, phase) * (1. - smooth(0.82, 1., phase)) };
    let lean = if drawing { (0., 0.) } else { p.swing.lean };
    let aim = yaw(lean.0 * ease - body_turn);
    let turn = aim.then(gem_matter::pitch(-pose.pitch - lean.1 * ease))
        .then(R(mirror(turn.0), mirror(turn.1) * side, mirror(turn.2)));
    Some(Grip { at: center + aim.go(anchor.at - center + pull), turn: anchor.turn.blend(turn, ease) })
}

fn stroke(p: &Player, age: f32) -> Option<(Motion, f32)> {
    let (wind, recover) = p.swing_times();
    if age >= wind + recover || matches!(p.act, Act::Parry | Act::Kick | Act::Hurt | Act::Dead) { return None; }
    let phase = p.swing.rebound(age, wind, recover, BLOW_LANDS).unwrap_or_else(|| stroke_phase(age, wind, recover));
    Some((p.blow_motion(p.weapon), phase))
}

pub(super) fn claimed(p: &Player, hand: Hand) -> bool {
    p.visible_weapon_in(hand).is_some_and(Weapon::needs_both_hands)
        && (p.arms.draw > 0. || p.weapon == Weapon::Crossbow && p.arms.load > 0.
            || matches!(p.act, Act::Attack | Act::Charge | Act::Parry))
}

/// Bring the free hand onto the same handle. When it had a lantern, the lantern hangs at the hip.
pub(super) fn brace(p: &Player, who: Figure, hand: Hand, pose: &mut Moves, brace: &mut f32, dt: f32, beat: (f32, f32), counter: Option<(f32, f32)>) {
    let long = p.visible_weapon_in(hand).filter(|w| matches!(w, Weapon::Greatsword | Weapon::Maul));
    let reaching = pose.reach.iter().any(Option::is_some);
    let using = !reaching && !p.climbing() && !p.motion.swim && !matches!(p.act, Act::Dead | Act::Kick | Act::Hurt);
    let guarding = pose.does == moves::Does::Guard;
    let ready = long.is_some() && using && (!p.rests_two_handed_weapon() || guarding);
    let next = if ready { 1. } else { 0. };
    super::near(brace, next, dt * if ready { 8. } else { 6. });
    if !using || long.is_none() && counter.is_none() { return; }
    let lead = hand.other().index();
    let grips = moves::hand_grips(who, pose);
    let stroke = long.filter(|_| *brace > 0. && !guarding).and_then(|_| long_grip(p, who, hand, pose, beat));
    let mut grip = stroke.unwrap_or(grips[lead]);
    if let Some((raise, share)) = counter {
        let guard = Moves { does: moves::Does::Guard, u: raise, left: hand == Hand::Left, ..*pose };
        let from = moves::hand_grips(who, &guard)[lead];
        grip = Grip { at: grip.at.lerp(from.at, share), turn: grip.turn.blend(from.turn, share) };
    }
    if stroke.is_some() || counter.is_some() {
        pose.reach[lead] = Some(grip);
    }
    if let Some(weapon) = long.filter(|_| *brace > 0.) {
        support_at(p, weapon, hand, pose, grips[hand.index()], grip, smooth(0., 1., *brace));
    }
}

pub(super) fn brace_lift(p: &Player, who: Figure, hand: Hand, pose: &mut Moves, brace: &mut f32, (weapon, lift): (Weapon, f32)) {
    let Some(grip) = pose.reach[hand.other().index()] else { return };
    let free = moves::hand_grips(who, pose)[hand.index()];
    *brace = smooth(0.10, 0.72, lift);
    support_at(p, weapon, hand, pose, free, grip, *brace);
}

fn support_at(p: &Player, weapon: Weapon, hand: Hand, pose: &mut Moves, free: Grip, grip: Grip, take: f32) {
    let side = if hand == Hand::Right { -1. } else { 1. };
    let (at, turn) = gem_matter::hands::long_support(weapon.arm(), grip.at, grip.turn, side);
    let support = hand.index();
    pose.reach[support] = Some(Grip { at: free.at.lerp(at, take), turn: free.turn.blend(turn, take) });
    pose.guard[support] *= 1. - take;
    if p.lamp_hand() == hand.other() { pose.lamp_hip = take; }
}

/// The chain uses the same authored beat as the close view, including when a surface throws the stroke back.
pub(super) fn flail(p: &Player, age: f32) -> (Motion, f32) {
    if p.act == Act::Charge { charge_pose(p, p.act_t) }
    else { stroke(p, age).unwrap_or((Motion::Idle, 0.)) }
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
                brace(&w.player, f, h, &mut pose, &mut bracing, 1., (99., 0.), None);
                assert_eq!(pose.lamp_hip, 1.);
                let mut parts = vec![];
                let [lead, support] = [h.other().index(), h.index()];
                let hands = moves::stand(f, &pose, &mut parts);
                let at = hands[lead].at - hands[lead].turn.2 * 0.245;
                assert!((hands[support].at - at).len() < 0.001, "{h:?} {does:?}");
            }
        }
    }

    #[test]
    fn a_companions_support_hand_meets_the_haft_during_a_floor_lift() {
        let w = World::lab(7);
        let f = Figure::Courier;
        for hand in Hand::ALL {
            for weapon in [Weapon::Greatsword, Weapon::Maul] {
                let mut pose = Moves { left_ready: hand == Hand::Left, ..Default::default() };
                let [lead, support] = [hand.other().index(), hand.index()];
                let ready = moves::hand_grips(f, &pose);
                let grip = Grip { at: V(0.35, 0., 0.60), turn: yaw(0.65) };
                pose.reach[lead] = Some(grip);
                let mut brace = 0.;
                brace_lift(&w.player, f, hand, &mut pose, &mut brace, (weapon, 0.));
                assert_eq!(pose.reach[support], Some(ready[support]));
                brace_lift(&w.player, f, hand, &mut pose, &mut brace, (weapon, 0.8));
                let [socket, _] = gem_matter::hands::long_grips(weapon.arm());
                assert_eq!(pose.reach[lead], Some(grip));
                assert_eq!(brace, 1.);
                assert!((pose.reach[support].unwrap().at - grip.at - grip.turn.2 * socket).len() < 0.001);
            }
        }
    }

    #[test]
    fn both_maul_hands_follow_the_charged_edge_through_a_rebound() {
        for hand in Hand::ALL {
            let mut w = World::lab(7);
            w.mobs.clear();
            w.player.weapons.push(Weapon::Maul);
            assert!(w.equip(Weapon::Maul).is_empty());
            assert!(w.equip_in(hand, Weapon::Maul).is_empty());
            while w.time < w.player.ready_at { w.step(&Input::default()); }
            let charge = Input { attack: hand == Hand::Right, combat: hand == Hand::Right,
                offhand: hand == Hand::Left, offhand_draw: hand == Hand::Left, ..Default::default() };
            for _ in 0..(w.player.charge_time() / gem_core::tuning::DT).ceil() as usize + 3 { w.step(&charge); }
            w.step(&Input::default());
            assert!(w.player.arms.charged(), "{hand:?}");
            let f = Figure::Pilgrim;
            let (wind, recover) = w.player.swing_times();
            let look = |p: &Player, age: f32| {
                let (does, u) = seen::does(p, age);
                let mut pose = Moves { does, u, left: hand == Hand::Left, left_ready: hand == Hand::Left, ..Default::default() };
                brace(p, f, hand, &mut pose, &mut 1., 1. / 60., (age, p.swing_heading(age)), None);
                pose.reach[hand.other().index()].expect("the lead palm follows the weapon")
            };
            let at = look(&w.player, wind);
            let (_, authored) = gem_matter::hands::grip(Figure::ArmMaul, Motion::Charge, BLOW_LANDS);
            assert!((at.turn.2.0 - authored.2.0).abs() < 0.08 && at.turn.2.2.abs() < 0.4,
                "{hand:?}: the charged head sweeps forward at chest height: {:?}", at.turn.2);
            w.player.swing.met = wind;
            w.player.swing.back = 1.;
            let after = look(&w.player, wind + recover * 0.5);
            let ready = moves::hand_grips(f, &Moves { left_ready: hand == Hand::Left, ..Default::default() })[hand.other().index()];
            assert!((after.at - ready.at).len() < (at.at - ready.at).len(), "{hand:?}: the lead hand returns before the recovery ends");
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
