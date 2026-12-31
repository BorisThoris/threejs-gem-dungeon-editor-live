//! Where a grain of somebody's arm lies on it: how far down from the shoulder, and how far round. Whatever is told of a place on an arm
//! is told in this, so that it is the same place on every figure, on the fine arm before the eye and on the mesh over it.

use crate::same::{Alike, Same};
use crate::{Act, Figure, V, Zone, moves, plan, pose};
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// `i`: which grain. `along`: 0 at the fingertips, 1 at the wrist, 2 at the elbow, 3 at the shoulder. `round`: in turns, 0 to 1, with 0
/// on the back of the hand.
#[derive(Clone, Copy, Debug)]
pub struct On { pub i: usize, pub along: f32, pub round: f32 }
/// The grains on the outside of a part, how long it is and how far it is round it, in tiles.
#[derive(Default, Debug)]
pub struct Stretch { pub grains: Vec<On>, pub long: f32, pub girth: f32 }

/// A place on an arm. On a finger: which, from 0 at the forefinger to 3 at the little finger and 4 for the thumb; how far down from its tip, with 1
/// just behind its knuckle; and how far round from the nail. Anywhere else: so far along and round as in `On`. Round goes towards the little
/// finger on the right hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where { Finger(u8, f32, f32), Arm(f32, f32) }
/// How far along the hand each finger ends, and how far round from the back of the hand it is. A hand of grains has no fingers.
const FINGERS: [(f32, f32); 5] = [(0.55, -0.17), (0.52, -0.07), (0.53, 0.07), (0.57, 0.17), (0.75, -0.25)];
impl Where {
    /// The same along and round, on the right arm or the left.
    pub fn spot(self, right: bool) -> (f32, f32) {
        let (along, round) = match self {
            Where::Arm(along, round) => (along, round),
            Where::Finger(n, down, _) => { let (along, round) = FINGERS[n as usize % 5]; (along * down, round) }
        };
        (along, if right { round } else { -round })
    }
}

/// The hand, the forearm and the upper arm of a delver on that side, `ArmL` or `ArmR`. All three are empty if it has no such arm.
pub fn arm(f: Figure, zone: Zone) -> &'static [Stretch; 3] {
    type Arms = [OnceLock<[Stretch; 3]>; 2];
    static ALL: [[Arms; 2]; Figure::ALL.len()] = [const { [const { [const { OnceLock::new() }; 2] }; 2] }; Figure::ALL.len()];
    // The arm before the eye is another one for each delver.
    let (who, own) = if f == Figure::OwnLimbs { (moves::own_class(), 1) } else { (f, 0) };
    ALL[who as usize][own][usize::from(zone == Zone::ArmR)].get_or_init(|| lies(f, zone))
}

fn lies(f: Figure, zone: Zone) -> [Stretch; 3] {
    let slots = &plan(f).slots;
    let of: Vec<usize> = (0..slots.len()).filter(|&i| slots[i].zone == zone && !slots[i].core).collect();
    let mut ids: Vec<u16> = of.iter().map(|&i| slots[i].part).collect();
    ids.sort_unstable();
    ids.dedup();
    let [upper, lower, hand] = ids[..] else { return Default::default(); };
    let mut parts = vec![];
    pose(f, Act::Idle, 0., &mut parts);
    let out = V(0., if zone == Zone::ArmL { -1. } else { 1. }, 0.);
    let on = |id: u16| of.iter().copied().filter(move |&i| slots[i].part == id);
    // The arm of the near view is folded double and the forearm lies within the upper arm but for the elbow, so the grains round
    // both are in one place. Half a turn further on, or the marks would be the same on either side of the elbow.
    let folded = on(lower).count() * 3 < on(upper).count();
    [(hand, 0., 0.), (if folded { upper } else { lower }, 1., 0.), (upper, 2., 0.5)].map(|(id, from, turned)| {
        let turn = parts[id as usize].turn;
        // The hand goes on the way its forearm came.
        let mut down = turn.back(parts[if id == hand { lower } else { id } as usize].turn.2.norm()).norm();
        let back = turn.back(out);
        let back = (back - down * back.dot(down)).norm();
        if folded && from == 1. { down = down * -1.; }
        let side = back.cross(down);
        let (low, high) = on(id).map(|i| slots[i].at.dot(down)).fold((f32::INFINITY, f32::NEG_INFINITY), |e, z| (e.0.smaller(z), e.1.larger(z)));
        let wide = on(id).map(|i| slots[i].at.dot(side).hypotenuse(slots[i].at.dot(back))).sum::<f32>() / on(id).count().larger(1) as f32;
        let grains = on(id).map(|i| {
            let at = slots[i].at;
            let round = at.dot(side).arctangent2(at.dot(back)) / TAU + turned;
            On { i, along: from + ((high - at.dot(down)) / (high - low).larger(0.001)).smaller(0.9999), round: round - round.floor() }
        }).collect();
        Stretch { grains, long: high - low, girth: wide * TAU }
    })
}
