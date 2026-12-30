//! What the hands of whoever goes down are in: what is worn over the arms, or their own if nothing is. It is read off the suit as it is
//! now, for the hands before the eye and for those that somebody else sees.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::gear::Gear;
use crate::tuning::seen::{GLOVE_HOLDS, GLOVE_LIGHT, RINGS};
use gem_matter::looks::shown;
use gem_matter::{Act, Figure, Stuff, V, Zone, along, plan, pose};
use std::sync::OnceLock;

/// `rgb` and `gloss`, 0 to 15: what it is seen in on the whole. `left`: how much of what is worn there is still there, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glove { pub stuff: Stuff, pub rgb: [u8; 3], pub gloss: u8, pub left: f32 }

impl Glove {
    /// Whether it is as hard as what blades are made of.
    pub fn hard(&self) -> bool { crate::gear::turns(self.stuff) }
}

/// Which parts of a worn figure's plates are on its left arm, and which on its right.
pub fn over_arms(f: Figure) -> &'static [Vec<u16>; 2] {
    static ALL: [OnceLock<[Vec<u16>; 2]>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let (p, mut parts) = (plan(f), vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        let mut on: [Vec<u16>; 2] = Default::default();
        for id in 0..p.parts as u16 {
            let (sum, n) = p.slots.iter().filter(|s| s.part == id && s.plate()).fold((V::default(), 0.), |e, s| (e.0 + parts[id as usize].put(s.at), e.1 + 1.));
            if n == 0. { continue; }
            // It is on the arm if there is an arm in the middle of it.
            let middle = sum * (1. / n);
            let far = |s: &gem_matter::Slot| (parts[s.part as usize].put(s.at) - middle).len();
            let under = p.slots.iter().filter(|s| !s.worn && !matches!(s.zone, Zone::Held | Zone::Loose)).min_by(|a, b| far(a).against(&far(b)));
            match under.map(|s| s.zone) { Some(Zone::ArmL) => on[0].push(id), Some(Zone::ArmR) => on[1].push(id), _ => {} }
        }
        on
    })
}

/// None if nothing is worn on that arm, or too little of it is left to have a glove to it. `side`: 0 left, 1 right.
pub fn glove(g: &Gear, side: usize) -> Option<Glove> {
    let (f, b) = g.plates.as_ref()?;
    let (p, parts) = (plan(*f), &over_arms(*f)[side]);
    let (mut sum, mut held, mut all, mut of) = ([0u32; 4], 0u32, 0u32, [0u32; Stuff::ALL.len()]);
    for (i, s) in p.slots.iter().enumerate().filter(|(_, s)| s.plate() && parts.contains(&s.part)) {
        all += 1;
        let k = b.skin.get(i)?;
        if !k.held { continue; }
        held += 1;
        of[k.stuff as usize] += 1;
        let ([r, g, b], gloss) = shown(k.stuff, k.rgb, &b.state(i), s.at, i);
        for (to, by) in sum.iter_mut().zip([r, g, b, gloss]) { *to += by as u32; }
    }
    let left = held as f32 / all.larger(1) as f32;
    if left < GLOVE_HOLDS { return None; }
    let [r, g, b, gloss] = sum.map(|v| (v / held) as u8);
    let stuff = Stuff::ALL.into_iter().rev().max_by_key(|s| of[*s as usize])?;
    let rgb = if crate::gear::turns(stuff) { [r, g, b].map(|c| (c as f32 * RINGS) as u8) } else { [r, g, b] };
    Some(Glove { stuff, rgb, gloss, left })
}

impl crate::World {
    /// A suit of that cut on the player, as `outfit::uniform` counts them, with so much of it left, for the lab and for tests.
    pub fn lab_cut(&mut self, cut: u8, left: f32) {
        self.lab_gear(0., true, false);
        self.player.arms.lining = cut;
        self.player.clothe();
        let Some((f, b)) = self.player.gear.plates.as_mut() else { return };
        let worn = crate::gear::flakes(*f);
        for &i in &worn[(worn.len() as f32 * left.clamp(0., 1.)).ceil() as usize..] { b.drop(&plan(*f).slots[i], i); }
    }
}

/// Puts them on a delver's body, over the hands and under what lies on those. What is something else by now stays as it is.
pub(crate) fn put_on(b: &mut Body, f: Figure, g: &Gear) {
    for (side, zone) in [Zone::ArmL, Zone::ArmR].into_iter().enumerate() {
        let Some(glove) = glove(g, side) else { continue };
        let (slots, hand) = (&plan(f).slots, &along::arm(f, zone)[0].grains);
        let light = |rgb: [u8; 3]| rgb.iter().map(|c| *c as f32).sum::<f32>();
        let mean = (hand.iter().map(|h| light(slots[h.i].rgb)).sum::<f32>() / hand.len().larger(1) as f32).larger(1.);
        for h in hand {
            let (slot, k) = (&slots[h.i], &mut b.skin[h.i]);
            if !k.held || k.stuff != slot.stuff || k.rgb != slot.rgb { continue; }
            // The light and dark of the hand is still in it.
            let lit = (light(slot.rgb) / mean).clamp(GLOVE_LIGHT.0, GLOVE_LIGHT.1);
            (k.stuff, k.rgb) = (glove.stuff, glove.rgb.map(|c| (c as f32 * lit).smaller(255.) as u8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;
    use crate::seen::{body, figure};

    #[test]
    fn a_glove_is_of_what_is_worn_over_the_arm_and_a_friend_sees_it() {
        let mut w = World::lab(5);
        assert_eq!([0, 1].map(|side| glove(&w.player.gear, side)), [None; 2]);
        let f = figure(w.delver);
        let of = |w: &World, side: usize| {
            let b = body(w.delver, &w.player, 0);
            let hand = &along::arm(f, [Zone::ArmL, Zone::ArmR][side])[0].grains;
            hand.iter().map(|h| b.skin[h.i].stuff).fold([0; Stuff::ALL.len()], |mut n, s| { n[s as usize] += 1; n })
        };
        let bare = of(&w, 1);
        w.lab_gear(0., true, false);
        for side in 0..2 {
            let g = glove(&w.player.gear, side).expect("a whole suit has a glove to it");
            assert_eq!((g.stuff, g.left), (Stuff::Iron, 1.));
            assert!(of(&w, side)[Stuff::Iron as usize] > 20, "{:?}", of(&w, side));
        }
        // Cut to another stuff it is of that, and with most of it gone the hand is as it was.
        crate::gear::clothe(&mut w.player.gear.plates.as_mut().unwrap().1, Stuff::Leaf);
        assert_eq!(glove(&w.player.gear, 1).map(|g| g.stuff), Some(Stuff::Leaf));
        let (suit, b) = w.player.gear.plates.as_mut().unwrap();
        for (i, s) in plan(*suit).slots.iter().enumerate() { if !i.is_multiple_of(4) { b.drop(s, i); } }
        assert_eq!((glove(&w.player.gear, 1), of(&w, 1)), (None, bare));
    }
}
