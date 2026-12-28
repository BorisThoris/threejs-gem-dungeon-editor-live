//! What a thing does when it is swung or thrust, out of its shape and what it is made of. Nothing here knows a sword by name:
//! what is flat and thin has an edge, what is longer than it is thick and narrows has a point, and what has neither lands with its weight.

use crate::same::Same;
use crate::same::Alike;
use crate::{GRAIN, Part, Plan, R, Stuff, V, bank::fibrous};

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
    // Flat, it has an edge. Narrower at an end than it is wide, it has a point. A ball narrows as well, but it is as thick as it is long.
    let flat = ((0.65 - thin / wide) / 0.3).clamp(0., 1.);
    let width = |far: bool| {
        let (mut a, mut b) = (f32::MAX, f32::MIN);
        for (_, s) in p.slots.iter().enumerate().filter(|(i, s)| s.part as usize == head && held(*i).is_some()) {
            let u = (get(s.at, along) - q.1[along]) / long;
            if if far { u > 0.88 } else { u < 0.12 } { let v = get(s.at, across); (a, b) = (a.smaller(v), b.larger(v)); }
        }
        (b - a).larger(0.) + p.grain
    };
    let slim = ((long / thin - ROUND) / 0.4).clamp(0., 1.);
    let tip = slim * ((1. - width(true).smaller(width(false)) / wide) / 0.4).clamp(0., 1.);
    let (edge, point) = if thrust { ((1. - tip) * flat * 0.5, tip) } else { (flat, (1. - flat) * tip) };
    Some(Force { edge, point, blunt: 1. - edge - point, weight: q.0 * thin / SWORD })
}
/// The weight of the player's sword by the same reckoning.
const SWORD: f32 = 0.0074;
/// How many times as long as it is thick a thing may be and still be round.
const ROUND: f32 = 1.2;

/// What can be asked of a weapon about its shape, whatever it is called. Lengths are in tiles, along the weapon from the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// From the hand to the end of it.
    pub long: f32,
    /// How much of the weight sits in the last third of that, 0 to 1.
    pub far: f32,
    /// Whether something thin stands out sideways there, to catch and pull with.
    pub hook: bool,
    /// Whether it is on a haft: enough of it is wood.
    pub haft: bool,
    /// How hard it is to swing: every grain by its weight against iron's, and by the square of how far it is from the wrist.
    pub swings: f32,
}
impl Shape {
    /// The held places of a blueprint as `parts` have them. `grip` is where the hand is, with the flat, the thickness and the length of
    /// the weapon, and a swing turns `wrist` behind it. None if nothing reaches past the hand.
    pub fn of(p: &Plan, parts: &[Part], held: impl Fn(usize) -> Option<Stuff>, grip: (V, R), wrist: f32) -> Option<Shape> {
        let all: Vec<(V, Stuff)> = p.slots.iter().enumerate().filter_map(|(i, s)| held(i).map(|of| (grip.1.back(parts[s.part as usize].put(s.at) - grip.0), of))).collect();
        let long = all.iter().map(|(at, _)| at.2).fold(0., Alike::larger);
        if long <= 0. { return None; }
        let weighs = |of: &mut dyn Iterator<Item = &(V, Stuff)>| of.map(|(_, of)| of.heft()).sum::<f32>();
        let end = |at: &V| at.2 > long * 2. / 3.;
        let out = |at: &V| at.0.hypotenuse(at.1);
        // What stands out furthest there, and how thick that is: the head of a hammer stands out too, and nothing hangs on it.
        let most = all.iter().filter(|(at, _)| end(at)).map(|(at, _)| out(at)).fold(0., Alike::larger);
        let (a, b) = all.iter().filter(|(at, _)| end(at) && out(at) > most * 0.75).fold((f32::MAX, f32::MIN), |(a, b), (at, _)| (a.smaller(at.1), b.larger(at.1)));
        let grain = (p.grain / GRAIN).raised(2) / Stuff::Iron.weighs();
        Some(Shape {
            long,
            far: weighs(&mut all.iter().filter(|(at, _)| end(at))) / weighs(&mut all.iter()),
            hook: most > STANDS_OUT && b - a < most * THIN,
            haft: all.iter().filter(|(_, of)| fibrous(*of)).count() * 10 > all.len(),
            swings: all.iter().map(|(at, of)| of.weighs() * grain * (at.2 + wrist).raised(2)).sum(),
        })
    }
}
/// How far off the length of a weapon a hook stands at least, in tiles, and how thick it may be for that.
const STANDS_OUT: f32 = 0.15;
const THIN: f32 = 0.4;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Act, Figure, Zone, hands, plan, pose};

    /// How far behind the fist a swing turns, in tiles.
    const WRIST: f32 = 0.35;
    const ARMS: [Figure; 10] = [Figure::ArmSword, Figure::ArmSpear, Figure::ArmAxe, Figure::ArmMaul, Figure::ArmGreatsword, Figure::ArmBill, Figure::ArmKnife, Figure::ArmPick, Figure::ArmStaff, Figure::ArmFlail];
    fn shape(f: Figure) -> Shape {
        let (p, mut parts) = (plan(f), vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        Shape::of(p, &parts, |i| (p.slots[i].zone == Zone::Held).then(|| p.slots[i].stuff), hands::grip(f, Act::Idle, 0.), WRIST).unwrap()
    }
    fn lands(f: Figure, thrust: bool) -> Force { let p = plan(f); force(p, |i| (p.slots[i].zone == Zone::Held).then(|| p.slots[i].stuff), thrust).unwrap() }

    #[test]
    fn a_ball_is_no_point_and_a_spear_is() {
        for thrust in [false, true] {
            let flail = lands(Figure::ArmFlail, thrust);
            assert!(flail.point < 0.1 && flail.blunt > 0.9, "the flail's ball, thrust {thrust}: {flail:?}");
        }
        for f in [Figure::ArmSpear, Figure::ArmGreatsword, Figure::ArmKnife, Figure::ArmBill] { let k = lands(f, true); assert!(k.point > 0.5, "{f:?} {k:?}"); }
        let pick = lands(Figure::ArmPick, false);
        assert!(pick.point > 0.5, "{pick:?}");
        // Whoever comes at the player with a blade still cuts with it.
        for f in [Figure::Ironhand, Figure::Husk, Figure::Warden] { let k = lands(f, false); assert!(k.edge > 0.5 && k.weight > 0., "{f:?} {k:?}"); }
    }

    #[test]
    fn what_has_a_hook_is_a_bill_or_a_pick_and_no_sword() {
        // The beard of an axe pulls as well. A flail catches with its chain, and that is no part of its shape.
        let hooks = [Figure::ArmBill, Figure::ArmPick, Figure::ArmAxe];
        for f in ARMS { let s = shape(f); println!("{f:?} {s:.2?}"); assert_eq!(s.hook, hooks.contains(&f), "{f:?} {s:?}"); }
    }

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
        // What the rules ask of a weapon by its name, asked of its shape.
        let hafted = [Figure::ArmSpear, Figure::ArmAxe, Figure::ArmMaul, Figure::ArmBill, Figure::ArmPick, Figure::ArmStaff, Figure::ArmFlail];
        let headed = [Figure::ArmAxe, Figure::ArmMaul, Figure::ArmPick];
        let all = ARMS.map(|f| (f, shape(f)));
        for (f, s) in all {
            assert_eq!(s.haft, hafted.contains(&f), "{f:?} {s:?}");
            assert!((0. ..=1.).contains(&s.far) && s.long > 0.3, "{f:?} {s:?}");
            if headed.contains(&f) { assert!(s.far > 0.5, "{f:?} has its weight at the end: {s:?}"); }
            if !s.haft { assert!(s.far < 0.4, "{f:?} has its weight at the hand: {s:?}"); }
        }
        let of_all = |f: Figure| all.iter().find(|a| a.0 == f).unwrap().1;
        let (knife, maul) = (of_all(Figure::ArmKnife), of_all(Figure::ArmMaul));
        for (f, s) in all {
            assert!(f == Figure::ArmKnife || s.swings > knife.swings, "{f:?} is lighter to swing than a knife: {s:?} {knife:?}");
            assert!(f == Figure::ArmMaul || s.swings < maul.swings, "{f:?} is harder to swing than a maul: {s:?} {maul:?}");
        }
        assert!(of_all(Figure::ArmSpear).long > of_all(Figure::ArmSword).long && of_all(Figure::ArmSword).long > knife.long);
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
