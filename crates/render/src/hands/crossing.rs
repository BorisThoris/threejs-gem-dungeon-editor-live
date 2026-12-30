//! A weapon that is held in one stroke and goes on in another is carried across, so that it is never in two places from one
//! frame to the next. Only the picture: the rules have each stroke where it is.

use gem_core::{Act, Player, tuning::guard::DRAWN};
use gem_matter::{Act as Do, Figure, Part, R, V, hands, lerp, smooth};

/// How long a weapon takes to the other stroke, in seconds.
pub(super) const CROSSES: f32 = 0.12;

/// From which stroke to which a held weapon goes, since when and for how long, and how much of the way was behind it at the start.
/// `before`: the stroke it was still leaving when it set out, and how far it was from there.
#[derive(Clone, Copy)]
pub(super) struct Crossing { from: Do, to: Do, at: f32, lasts: f32, begins: f32, before: Option<(Do, f32)> }

/// The stroke a weapon leaves, how far it is from there, 0 to 1, and what it had not quite left before.
#[derive(Clone, Copy, Debug)]
pub(super) struct Way { from: Do, share: f32, before: Option<(Do, f32)> }

/// Whether two strokes hold the weapon in the same place at this moment, so that there is nothing to cross. Where a cast has the
/// staff is up to the spell.
fn alike(f: Figure, a: Do, b: Do, u: f32) -> bool {
    if a == Do::Cast || b == Do::Cast { return false; }
    let ((a, r), (b, q)) = (hands::grip(f, a, u), hands::grip(f, b, u));
    (a - b).len() + (r.0 - q.0).len() + (r.2 - q.2).len() < 1e-3
}

impl Crossing {
    fn there(act: Do, time: f32) -> Self { Crossing { from: act, to: act, at: time, lasts: CROSSES, begins: 0., before: None } }

    fn share(self, time: f32) -> f32 { lerp(self.begins, 1., smooth(0., 1., (time - self.at) / self.lasts)) }

    /// Where it is, as long as it is under way.
    pub fn under_way(self, time: f32) -> Option<Way> {
        let share = self.share(time);
        (self.from != self.to && share < 1.).then_some(Way { from: self.from, share, before: self.before })
    }

    /// On to `act`. One who turns back half way goes back from there, and so does one who goes on to something else.
    fn goes(self, act: Do, time: f32, at: f32, lasts: f32) -> Self {
        if act == self.to { return self; }
        let way = self.under_way(time);
        if act == self.from && self.before.is_none() { return Crossing { from: self.to, to: act, at, lasts, begins: 1. - self.share(time), before: None }; }
        Crossing { from: self.to, to: act, at, lasts, begins: 0., before: way.map(|w| (w.from, w.share)) }
    }

    /// The same, but there in `left` seconds at the latest.
    fn within(self, time: f32, left: f32) -> Self {
        let left = left.max(0.02);
        // Asked in every frame, it sets the end once: that one is the same moment again, but for the rounding.
        if self.at + self.lasts <= time + left + 2e-3 { self } else { Crossing { at: time, lasts: left, begins: self.share(time), ..self } }
    }

    /// What becomes of `was` in this frame, which draws `u` of `act`. `age`: how long the weapon has been held back, or its blow has lasted.
    pub fn follow(was: Option<Self>, p: &Player, f: Figure, (act, u): (Do, f32), (time, age): (f32, f32)) -> Option<Self> {
        let was = was.map(|was| if was.to != act && was.under_way(time).is_none() && alike(f, was.to, act, u) { Self::there(act, time) } else { was });
        match p.act {
            Act::Charge => Some(match was {
                Some(was) => {
                    // The full weight comes at an age and not at a frame. Who changes sides later than that has only just done so.
                    let late = age - p.charge_time();
                    let due = if was.to == Do::Attack && (0. ..0.05).contains(&late) { time - late } else { time };
                    was.goes(act, time, due, CROSSES)
                }
                None => Self::there(act, time),
            }),
            // Who lets go on the way is there well before the blow lands.
            Act::Attack => was.filter(|was| was.to != act || was.under_way(time).is_some()).map(|was| {
                let wind = p.swing_times().0;
                was.goes(act, time, time, CROSSES).within(time, wind - age - wind * (1. - DRAWN) * 0.4)
            }),
            _ => None,
        }
    }
}

/// The age of a blow as it is drawn. One that was held back further than its draw goes begins a tick of the rules before the end of
/// that, and the picture waits there instead of going back. `let_go`: how much of the windup is behind it.
pub(super) fn goes_on(let_go: &mut f32, p: &Player, age: f32) -> f32 {
    match p.act {
        Act::Charge => { *let_go = super::charge_pose(p, age).1 / super::BLOW_LANDS; age }
        Act::Attack => {
            let from = *let_go * p.swing_times().0;
            if age >= from { *let_go = 0.; }
            age.max(from)
        }
        _ => { *let_go = 0.; age }
    }
}

/// Some heavier moves are made of another weapon's stroke and begin and end where that one rests. They leave from this weapon's
/// own rest and come home to it, and are what they are for as long as the edge can touch somebody.
pub(super) fn homing(f: Figure, act: Do, u: f32) -> Option<Way> {
    if act != Do::Open || alike(f, act, Do::Idle, 0.) { return None; }
    let share = smooth(0., 2. / 7., u) * (1. - smooth(5. / 7., 1., u));
    (share < 1.).then_some(Way { from: Do::Idle, share, before: None })
}

/// The grip on the way to where it would be without that. `u`: the moment of the stroke it leaves.
pub(super) fn grip(f: Figure, way: Way, u: f32, (at, turn): (V, R)) -> (V, R) {
    let (mut was, mut turned) = hands::grip(f, way.from, u);
    if let Some((before, share)) = way.before {
        let (a, r) = hands::grip(f, before, u);
        (was, turned) = (a.lerp(was, share), r.blend(turned, share));
    }
    (was.lerp(at, way.share), turned.blend(turn, way.share))
}

/// The arm with it. Its elbow goes the same way.
pub(super) fn pose(f: Figure, (way, left): (Way, f32), act: Do, u: f32, grip: (V, R), out: &mut Vec<Part>) {
    hands::recrossed(f, ((way.from, left), way.share, way.before), act, u, grip, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::{BLOW_LANDS, charge_pose, power, stroke_phase};
    use gem_core::{Input, Weapon, World, tuning::DT, wield::Hand};

    /// Looks this often between two ticks.
    const LOOKS: usize = 8;

    /// What `Hands::hold` draws of a blow without a sight, a wall or a catch: every part of the weapon and both cuffs, and which way they point.
    /// `began`: when its last blow did, as the picture goes on to the end of that. `full`: for how long it has had its full weight.
    struct Seen { crossing: Option<Crossing>, was: Option<Vec<V>>, steps: Vec<Vec<f32>>, began: f32, let_go: f32, full: f32, held: Vec<usize> }
    impl Seen {
        fn new(weapon: Weapon) -> Self {
            let mut held: Vec<usize> = gem_matter::plan(weapon.arm()).slots.iter().filter(|s| s.zone == gem_matter::Zone::Held).map(|s| s.part as usize).collect();
            held.dedup();
            Seen { held, crossing: None, was: None, steps: vec![], began: -99., let_go: 0., full: 0. }
        }
        fn look(&mut self, p: &Player, time: f32, since: f32) {
            let (f, age) = (p.weapon.arm(), goes_on(&mut self.let_go, p, p.swing_view_age(since)));
            let time = time + since;
            if p.act == Act::Attack { self.began = time - age; }
            let ((wind, recover), t) = (p.swing_times(), time - self.began);
            let (act, u) = match p.act {
                Act::Charge => charge_pose(p, age),
                Act::Parry => (Do::Carry, p.parry_raise_at(age)),
                _ if t < wind + recover => (p.blow_motion(p.weapon), stroke_phase(t, wind, recover)),
                _ => (Do::Idle, 0.),
            };
            self.crossing = Crossing::follow(self.crossing, p, f, (act, u), (time, age));
            let mut parts = vec![];
            let left = u;
            let u = if matches!(act, Do::Cast) { power::gathers(p, f, act, u, t - wind, recover) } else { u };
            let mut at = power::staff(f, act, u, p.craft.spell).unwrap_or_else(|| hands::grip(f, act, u));
            let way = self.crossing.and_then(|c| c.under_way(time)).or_else(|| homing(f, act, u));
            let (from, to) = hands::live_span(act);
            // Who lets go in the moment after the full weight is still crossing when the edge comes down, but never when it lands.
            if p.act == Act::Charge { self.full = age - p.charge_time(); }
            let from = if p.arms.charged() && self.full < CROSSES { BLOW_LANDS } else { from };
            assert!(way.is_none() || p.act == Act::Charge || act == Do::Cast || u < from || u > to, "{:?} is still on its way at {u:.3} of {act:?}, where its edge can touch somebody", p.weapon);
            if let Some(c) = way {
                at = grip(f, c, left, at);
                pose(f, (c, left), act, u, at, &mut parts);
            } else if act == Do::Cast { hands::regripped(f, act, u, at, &mut parts); } else { gem_matter::pose(f, act, u, &mut parts); }
            // The gloves turn on the handle by themselves, the maul's in no time, and are not asked for.
            let limbs = hands::limb_anchors(f).into_iter().flatten().map(|(_, cuff)| cuff);
            let now: Vec<V> = self.held.iter().copied().chain(limbs).flat_map(|i| { let p = &parts[i]; [p.at, p.at + p.turn.2 * 0.5] }).collect();
            if let Some(was) = &self.was { self.steps.push(was.iter().zip(&now).map(|(a, b)| (*a - *b).len()).collect()); }
            self.was = Some(now);
        }
        /// One tick, and every look until the next.
        fn step(&mut self, w: &mut World, input: &Input) {
            w.step(input);
            for i in 0..LOOKS { self.look(&w.player, w.time, DT * i as f32 / LOOKS as f32); }
        }
        /// However fast a stroke is, the step before or the one after is nearly as long. A leap stands alone.
        fn leap(&self) -> Option<f32> {
            self.steps.windows(3).flat_map(|s| s[1].iter().enumerate().filter(|&(i, gap)| *gap > 0.03 + 2. * s[0][i].max(s[2][i])).map(|(_, gap)| *gap)).reduce(f32::max)
        }
    }

    /// The weapons that are drawn back and parry, each in both hands.
    fn armed(mut each: impl FnMut(World, Hand, Weapon)) {
        for &weapon in Weapon::ALL.iter().filter(|&&w| w != Weapon::Found) { for hand in Hand::ALL {
            let mut w = World::lab(5);
            w.mobs.clear();
            if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
            if hand == Hand::Left && w.player.weapon != weapon { w.equip_in(hand, w.player.weapon); }
            w.equip_in(hand, weapon);
            while w.time < w.player.ready_at { w.step(&Input::default()); }
            if w.player.weapon != weapon || w.player.weapon_hand() != hand || !w.player.can_parry() { continue; }
            each(w, hand, weapon);
        } }
    }

    #[test]
    fn no_weapon_leaps_when_it_is_held_back_or_let_go() {
        let mut tried = vec![];
        armed(|w, hand, weapon| {
            tried.push(weapon);
            let hold = Input { attack: hand == Hand::Right, combat: hand == Hand::Right, offhand: hand == Hand::Left, offhand_draw: hand == Hand::Left, ..Default::default() };
            for held in [0.05, 0.31, 0.72, 0.95, 1.12, 1.6] {
                let mut w = w.clone();
                let mut seen = Seen::new(weapon);
                seen.step(&mut w, &hold);
                assert_eq!(w.player.act, Act::Charge);
                let limit = w.player.charge_time() * held;
                while w.player.act_t < limit { seen.step(&mut w, &hold); }
                seen.step(&mut w, &Input::default());
                assert_eq!(w.player.act, Act::Attack);
                // Close before the full weight the two ticks in between may just make it one.
                if !(0.8..1.).contains(&held) { assert_eq!(w.player.arms.charged(), held >= 1., "{hand:?} {weapon:?} held back to {held:.2}"); }
                for _ in 0..90 { seen.step(&mut w, &Input::default()); }
                assert_eq!(seen.leap(), None, "{hand:?} {weapon:?} leaps, held back to {held:.2}");
            }
        });
        for weapon in [Weapon::Sword, Weapon::Axe, Weapon::Flail, Weapon::Staff, Weapon::Bill, Weapon::Pick, Weapon::Knife, Weapon::Spear, Weapon::Greatsword, Weapon::Maul] {
            assert_eq!(tried.iter().filter(|w| **w == weapon).count(), 2, "{weapon:?} was not tried in both hands");
        }
    }

    #[test]
    fn no_weapon_leaps_into_or_out_of_its_heavier_move() {
        armed(|mut w, hand, weapon| {
            let mut seen = Seen::new(weapon);
            let guard = Input { combat: true, ..Default::default() };
            // The guard itself is quicker than anything here, and is left out.
            while w.player.act != Act::Attack { w.step(&guard); assert!(w.time < 60., "{hand:?} {weapon:?} never makes its heavier move"); }
            assert_eq!(w.player.blow_motion(weapon), Do::Open);
            let mut idle = w.player.clone();
            idle.act = Act::Idle;
            for _ in 0..2 { seen.look(&idle, w.time, 0.); }
            seen.look(&w.player, w.time, 0.);
            for _ in 0..90 { seen.step(&mut w, &Input::default()); }
            assert_eq!(seen.leap(), None, "{hand:?} {weapon:?} leaps");
        });
    }

    #[test]
    fn who_turns_back_half_way_goes_back_from_there() {
        let half = Crossing { from: Do::Attack, to: Do::Charge, at: 0., lasts: CROSSES, begins: 0., before: None };
        let back = half.goes(Do::Attack, CROSSES * 0.5, CROSSES * 0.5, 0.03);
        assert!((back.under_way(CROSSES * 0.5).unwrap().share - 0.5).abs() < 1e-4);
        assert!(back.under_way(CROSSES * 0.5 + 0.0301).is_none());
    }
}
