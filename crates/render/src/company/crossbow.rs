//! The stock, both gloves, and the bolt use one frame in an observer's view.

use gem_core::{Act, Player, Weapon, wield::Hand};
use gem_matter::{Act as Motion, Figure, R, V, hands, moves::{self, Grip, Moves}};

pub(super) struct Crossbow {
    pub stock: Grip,
    pub bolt: Option<Grip>,
    pub motion: Motion,
    pub phase: f32,
}

pub(super) fn pose(p: &Player, who: Figure, hand: Hand, pose: &mut Moves, since_shot: f32) -> Option<Crossbow> {
    if p.visible_weapon_in(hand) != Some(Weapon::Crossbow) || p.rests_two_handed_weapon()
        || p.climbing() || p.motion.swim || matches!(p.act, Act::Dead | Act::Hurt | Act::Kick)
        || pose.reach.iter().any(Option::is_some)
    {
        return None;
    }
    let (motion, phase) = crate::hands::crossbow::phase(p, true, since_shot);
    let (trigger, brace, bolt) = hands::crossbow_grips(motion, phase);
    let directed = hands::crossbow_frame(motion, phase);
    let home = hands::crossbow_frame(Motion::Idle, 0.);
    let side = if hand == Hand::Left { -1. } else { 1. };
    let mirror = |v: V| V(v.0, side * v.1, v.2);
    let axes = |r: R| R(mirror(r.0), mirror(r.1) * side, mirror(r.2));
    let turn = axes(directed.turn);
    let lead = hand.other().index();
    let support = hand.index();
    let ready = moves::hand_grips(who, pose)[lead];
    let trigger_at = ready.at + V(0.14, 0.06 * side, 0.18) + mirror(directed.at - home.at);
    let stock = Grip { at: trigger_at - turn.go(mirror(trigger.at)), turn };
    let attach = |g: Grip| Grip { at: stock.at + turn.go(mirror(g.at)), turn: turn.then(axes(g.turn)) };
    pose.reach[lead] = Some(attach(trigger));
    pose.reach[support] = Some(attach(brace));
    pose.guard = [0.; 2];
    if p.lamp_hand() == hand.other() { pose.lamp_hip = 1.; }
    Some(Crossbow { stock, bolt: bolt.map(attach), motion, phase })
}
