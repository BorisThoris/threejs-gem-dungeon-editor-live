//! What a thing does when it is swung or thrust, out of its shape and what it is made of. Nothing here knows a sword by name:
//! what is flat and thin has an edge, what narrows has a point, and what has neither lands with its weight.

use crate::same::Same;
use crate::same::Alike;
use crate::{Plan, Stuff, V};

/// What a blow is made of. `edge`, `point` and `blunt` are shares and come to 1; `weight` is that of its head against a
/// sword's blade; how hard it is swung is the damage of whoever swings it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Force { pub edge: f32, pub point: f32, pub blunt: f32, pub weight: f32 }
impl Default for Force { fn default() -> Force { Force::EDGE } }
impl Force {
    pub const EDGE: Force = Force { edge: 1., point: 0., blunt: 0., weight: 1. };
    /// A ball, a dart, a spike.
    pub const POINT: Force = Force { edge: 0., point: 1., blunt: 0., weight: 0.6 };
    /// A fist, a fall, a stone.
    pub const BLUNT: Force = Force { edge: 0., point: 0., blunt: 1., weight: 1.5 };
    /// The same with only so much of its sharpness left, 0 to 1: the rest lands all the same, and lands blunt.
    pub fn dulled(self, keen: f32) -> Force { let k = keen.clamp(0., 1.); Force { edge: self.edge * k, point: self.point * k, blunt: self.blunt + (self.edge + self.point) * (1. - k), ..self } }
    /// How much of it lands as weight and not as an edge or a point.
    pub fn heft(self) -> f32 { self.blunt * self.weight }
}

/// What the held places of a blueprint do together. `thrust`: end first, and not from the side. None if there is nothing there.
pub fn force(p: &Plan, held: impl Fn(usize) -> Option<Stuff>, thrust: bool) -> Option<Force> {
    // The head of it is the part with the most weight in it, and the rest only holds that. Grains are its skin: what is thick
    // weighs more than what is thin.
    let mut parts = vec![(0f32, [f32::MAX; 3], [f32::MIN; 3]); p.parts];
    for (i, s) in p.slots.iter().enumerate() {
        let Some(stuff) = held(i) else { continue };
        let w = stuff.weighs() / Stuff::Iron.weighs() * p.grain * p.grain;
        let q = &mut parts[s.part as usize];
        q.0 += w;
        for (k, v) in [s.at.0, s.at.1, s.at.2].into_iter().enumerate() { q.1[k] = q.1[k].smaller(v); q.2[k] = q.2[k].larger(v); }
    }
    let (head, q) = parts.iter().enumerate().max_by(|a, b| a.1.0.against(&b.1.0).then(b.0.cmp(&a.0))).filter(|q| q.1.0 > 0.)?;
    let mut axes: [(f32, usize); 3] = std::array::from_fn(|k| (q.2[k] - q.1[k] + p.grain, k));
    axes.sort_by(|a, b| a.0.against(&b.0));
    let [(thin, _), (wide, across), (long, along)] = axes;
    let get = |v: V, k: usize| [v.0, v.1, v.2][k];
    // Flat, it has an edge. Narrower at an end than it is wide, it has a point.
    let flat = ((0.65 - thin / wide) / 0.3).clamp(0., 1.);
    let width = |far: bool| {
        let (mut a, mut b) = (f32::MAX, f32::MIN);
        for (_, s) in p.slots.iter().enumerate().filter(|(i, s)| s.part as usize == head && held(*i).is_some()) {
            let u = (get(s.at, along) - q.1[along]) / long;
            if if far { u > 0.88 } else { u < 0.12 } { let v = get(s.at, across); (a, b) = (a.smaller(v), b.larger(v)); }
        }
        (b - a).larger(0.) + p.grain
    };
    let tip = ((1. - width(true).smaller(width(false)) / wide) / 0.4).clamp(0., 1.);
    let (edge, point) = if thrust { ((1. - tip) * flat * 0.5, tip) } else { (flat, (1. - flat) * tip) };
    Some(Force { edge, point, blunt: 1. - edge - point, weight: q.0 * thin / SWORD })
}
/// The weight of the player's sword by the same reckoning.
const SWORD: f32 = 0.0074;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Figure, Zone, plan};

    #[test]
    fn shape_says_what_a_weapon_does() {
        let of = |f: Figure, thrust| { let p = plan(f); let k = force(p, |i| (p.slots[i].zone == Zone::Held).then(|| p.slots[i].stuff), thrust).unwrap(); println!("{f:?} {k:?}"); assert!((k.edge + k.point + k.blunt - 1.).abs() < 1e-4 && k.weight > 0.); k };
        let (sword, spear, axe) = (of(Figure::ArmSword, false), of(Figure::ArmSpear, true), of(Figure::ArmAxe, false));
        for f in [Figure::Ironhand, Figure::Warden, Figure::Bonehand, Figure::Husk] { of(f, false); }
        assert!(sword.edge > 0.8 && (sword.weight - 1.).abs() < 0.1, "{sword:?}");
        assert!(spear.point > 0.6, "{spear:?}");
        assert!(axe.edge > 0.8 && axe.weight > spear.weight, "{axe:?}");
        let hammer = of(Figure::ArmMaul, true);
        let edge = of(Figure::ArmGreatsword, false);
        let point = of(Figure::ArmGreatsword, true);
        for f in [Figure::ArmBill, Figure::ArmKnife, Figure::ArmPick, Figure::ArmStaff, Figure::ArmFlail] { of(f, true); }
        assert!(hammer.blunt > 0.6 && hammer.weight > sword.weight, "{hammer:?}");
        assert!(edge.edge > 0.7 && point.point > 0.5, "{edge:?} {point:?}");
        // A leg off a table has neither edge nor point.
        let p = plan(Figure::Table);
        let leg = (0..p.parts as u16).filter_map(|k| { let n = p.slots.iter().filter(|s| s.part == k).count(); (60..400).contains(&n).then(|| force(p, |i| (p.slots[i].part == k).then(|| p.slots[i].stuff), false).unwrap()) }).max_by(|a, b| a.blunt.against(&b.blunt)).unwrap();
        assert!(leg.blunt > 0.6, "{leg:?}");
        let blunt = sword.dulled(0.5);
        assert!((blunt.edge + blunt.point + blunt.blunt - 1.).abs() < 1e-4 && blunt.heft() > sword.heft());
    }
}
