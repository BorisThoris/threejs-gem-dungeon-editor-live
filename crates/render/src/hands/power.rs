//! Each verb has its own gesture, for the bare hand that works a power and for the hand that holds a staff.
//! This is only a picture. What a stroke does and where it lands is settled before anybody looks.

use super::fists::{Bare, guard};
use gem_core::{Act, Player, powers::{Carrier, Spell, Verb}, tuning::{DT, runes::GATHERS}, wield::Hand};
use gem_matter::{Act as Do, Figure, R, V, aim, hands::{grip, place}, lerp, smooth};

/// Seconds from the hand coming up until it is gone again.
pub(super) const LASTS: f32 = 0.36;
/// It is up by the first of these, and leaves from the second.
const UP: (f32, f32) = (0.08, 0.24);
/// Between these it makes its gesture.
const MOVES: (f32, f32) = (0.06, 0.20);
/// A hand that was not in sight comes up from here, and goes back there.
const BELOW: V = V(0.62, 0.34, -0.66);

/// The hand that is free to show a power, and how it is held so long after the work.
pub(super) fn bare(p: &Player, verb: Verb, age: f32) -> Option<(Hand, Bare)> {
    if !(0. ..LASTS).contains(&age) || p.climbing() || p.motion.swim || p.has_two_handed_weapon()
        || matches!(p.act, Act::Parry | Act::Kick | Act::Hurt | Act::Dead) || p.unarmed() && p.act == Act::Attack { return None; }
    let side = p.fist_hand()?;
    let (from, to) = gesture(verb)?;
    let ready = guard((0., 0., false));
    let rest = if p.unarmed() { ready } else { Bare { at: BELOW, ..ready } };
    let shown = smooth(0., UP.0, age) * (1. - smooth(UP.1, LASTS, age));
    Some((side, between(rest, between(from, to, smooth(MOVES.0, MOVES.1, age)), shown)))
}

fn between(a: Bare, b: Bare, k: f32) -> Bare { Bare { at: a.at.lerp(b.at, k), turn: a.turn.blend(b.turn, k), open: lerp(a.open, b.open, k) } }

/// Where a power begins and ends in a right hand. Only the first three are ever worked without a staff.
fn gesture(verb: Verb) -> Option<(Bare, Bare)> {
    let down = aim(V(0., -1., 0.), V(1., 0., -0.1));
    let up = aim(V(0., 1., 0.), V(1., 0., 0.25));
    let held = |at, turn: R, open| Bare { at, turn, open };
    Some(match verb {
        // The flat hand presses down what is to be still.
        Verb::Set => (held(V(0.84, 0.20, -0.06), down, 1.), held(V(0.90, 0.18, -0.30), down, 1.)),
        // It reaches out open, and comes back shut.
        Verb::Draw => (held(V(1.06, 0.15, -0.12), down, 1.), held(V(0.64, 0.25, -0.22), guard((0., 0., false)).turn, 0.)),
        // The palm is up, and the fingers close over what was apart.
        Verb::Mend => (held(V(0.84, 0.17, -0.20), up, 1.), held(V(0.82, 0.17, -0.14), up, 0.)),
        _ => return None,
    })
}

/// The grip is drawn at the first of these shares of a cast and lands at the second, as every blow does. It turns home at the third.
const BEATS: (f32, f32, f32) = (2. / 7., 3. / 7., 5. / 7.);

/// Seconds from the drawn staff to the end of its stroke, once it lets go.
const LETS_GO: f32 = 0.07;

/// How far a cast is, `since` its windup was over. The staff stays drawn while it gathers, and strikes as the first stroke lets go.
/// What is planted or armed needs no gathering, and keeps the time of a blow.
pub(super) fn gathers(p: &Player, f: Figure, act: Do, u: f32, since: f32, recover: f32) -> f32 {
    if f != Figure::ArmStaff || act != Do::Cast || !matches!(p.craft.spell.carrier, Carrier::Point | Carrier::Line) { return u; }
    if since < 0. { return u * BEATS.0 / BEATS.1; }
    let gone = since - GATHERS as f32 * DT;
    if gone <= 0. || matches!(p.gathering(), Some((_, _, false))) { return BEATS.0; }
    if gone < LETS_GO { return lerp(BEATS.0, BEATS.1, gone / LETS_GO); }
    let home = (recover - GATHERS as f32 * DT - LETS_GO).max(0.1);
    lerp(BEATS.1, 1., ((gone - LETS_GO) / home).min(1.))
}

/// The grip of a staff that is cast with. None leaves the hand to the jab, which is what a thrust looks like.
pub(super) fn staff(f: Figure, act: Do, u: f32, spell: Spell) -> Option<(V, R)> {
    if f != Figure::ArmStaff || act != Do::Cast { return None; }
    // Whatever it is to do later, a foot is planted now.
    let [drawn, lands] = sweep(if spell.carrier == Carrier::Foot { Verb::Set } else { spell.first })?;
    let hold = |(at, dir): (V, V)| (place(f) + at, aim(dir, V(0.3, 0.9, 0.)));
    let ((a, from), (b, to)) = (hold(drawn), hold(lands));
    let k = smooth(BEATS.0, BEATS.1, u);
    let (at, turn) = grip(f, act, u);
    let own = smooth(0., BEATS.0, u) * (1. - smooth(BEATS.2, 1., u));
    Some((at.lerp(a.lerp(b, k), own), turn.blend(from.blend(to, k), own)))
}

/// Where the grip is and which way the head points, drawn and at the end of the stroke.
fn sweep(verb: Verb) -> Option<[(V, V); 2]> {
    Some(match verb {
        // Lifted upright, and planted.
        Verb::Set => [(V(1.18, 0.34, -0.08), V(0.24, -0.16, 0.96)), (V(1.28, 0.30, -0.46), V(0.18, -0.12, 0.98))],
        // Held out over it, and hauled in.
        Verb::Draw => [(V(1.58, 0.26, -0.30), V(0.95, -0.22, 0.20)), (V(0.98, 0.46, -0.30), V(0.58, -0.30, 0.76))],
        // Lowered, and raised with what it mends.
        Verb::Mend => [(V(1.24, 0.32, -0.54), V(0.72, -0.30, 0.42)), (V(1.36, 0.26, -0.08), V(0.48, -0.32, 0.82))],
        // Swept across from the right.
        Verb::Stoke => [(V(1.14, 0.56, -0.34), V(0.70, 0.38, 0.60)), (V(1.42, 0.02, -0.26), V(0.80, -0.54, 0.24))],
        // Raised back over the shoulder, and rapped down.
        Verb::Loose => [(V(1.14, 0.46, 0.02), V(0.06, 0.04, 0.99)), (V(1.50, 0.24, -0.24), V(0.92, -0.26, -0.16))],
        Verb::Thrust => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Ev, Input, Weapon, World, powers::Power};

    #[test]
    fn a_bare_hand_shows_each_power_and_goes_away() {
        let mut seen: Vec<(V, f32)> = vec![];
        for (power, verb) in Power::ALL.into_iter().zip(Verb::ALL) {
            let mut w = World::lab(5);
            w.mobs.clear();
            (w.player.weapons, w.player.weapon, w.player.lamp_up, w.player.ether) = (vec![Weapon::Sword], Weapon::Sword, false, 50.);
            (w.player.x, w.player.y, w.player.face) = (9.5, 8.5, -std::f32::consts::FRAC_PI_2);
            w.player.craft.power = power;
            for s in [gem_matter::Stuff::Bone, gem_matter::Stuff::Iron] { w.lab_store(s, 600); }
            // A worn guard with a wound gives every power something to work on.
            w.lab_guard(9.5, 7., true);
            let m = w.mobs.last_mut().unwrap();
            m.body = gem_core::ether::Body::whole(m.figure());
            (m.hp, m.max_hp) = (39, 40);
            for (x, y) in [(8.3, 7.), (10.7, 7.), (8.7, 6.1), (10.3, 6.1)] { w.lab_pour(gem_matter::Stuff::Water, x, y); }
            w.events.clear();
            assert!(w.lab_work(), "{power:?}: {}", w.notice);
            assert!(w.events.iter().any(|e| e.kind == Ev::Worked && e.bare_power() == Some((w.seated(), verb))), "{power:?}");

            let mut hands = super::super::Hands::default();
            let mut out = crate::grains::Grains::default();
            let mut camera = crate::camera::Camera::default();
            camera.tan = (1., 9. / 16.);
            camera.follow(&w, 0., gem_core::View::default(), 0., DT, false);
            hands.hold(&w, &w.events, &camera, &mut out, (640., 360.), w.time, DT, false, false, None);
            let (shown, at) = hands.worked.expect("the hand has seen it");
            assert_eq!((shown, at), (verb, w.time));

            let (side, first) = bare(&w.player, verb, MOVES.0).expect("the left hand is free");
            assert_eq!(side, Hand::Left);
            let (_, last) = bare(&w.player, verb, MOVES.1).unwrap();
            assert!((last.at - first.at).len() > 0.05 || (last.open - first.open).abs() > 0.5, "{verb:?} does nothing");
            assert!(seen.iter().all(|(at, open)| (last.at - *at).len() > 0.05 || (last.open - open).abs() > 0.5), "{verb:?} looks like another");
            seen.push((last.at, last.open));
            assert!((bare(&w.player, verb, LASTS - 0.001).unwrap().1.at - BELOW).len() < 0.01, "{verb:?} has gone down again");
            assert!(bare(&w.player, verb, LASTS).is_none());

            w.player.act = Act::Parry;
            assert!(bare(&w.player, verb, MOVES.1).is_none(), "{verb:?} leaves the guard alone");
            w.player.act = Act::Idle;
            (w.player.weapons, w.player.weapon) = (vec![Weapon::Greatsword], Weapon::Greatsword);
            assert!(bare(&w.player, verb, MOVES.1).is_none(), "{verb:?}: both hands are full");
        }
    }

    #[test]
    fn the_staff_stays_drawn_while_it_gathers_and_then_lets_go() {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.player.weapons, w.player.weapon, w.player.lamp_up, w.player.ether) = (vec![Weapon::Staff], Weapon::Staff, false, 50.);
        // A pull over bare floor is only refused once it lets go.
        w.player.craft.spell = Spell { first: Verb::Draw, then: None, ..Spell::default() };
        for _ in 0..60 { w.step(&Input::default()); }
        let (mut drawn, mut last) = (0, 0f32);
        for k in 0..90 {
            w.step(&Input { attack: k == 0, ..Default::default() });
            if w.player.act != Act::Attack { continue; }
            let (wind, recover) = w.player.swing_times();
            let u = gathers(&w.player, Figure::ArmStaff, Do::Cast, super::super::stroke_phase(w.player.act_t, wind, recover), w.player.act_t - wind, recover);
            assert!(u >= last - 1e-4, "it goes back from {last} to {u}");
            if w.player.gathering().is_some() { drawn += 1; assert!((u - BEATS.0).abs() < 0.02, "{u}"); }
            last = u;
        }
        assert!(drawn + 1 >= GATHERS as i32 && last > 0.9, "{drawn} steps drawn, and {last} at the end");
    }

    #[test]
    fn a_staff_moves_its_own_way_for_every_verb_and_leaves_from_the_same_guard() {
        let f = Figure::ArmStaff;
        let shown = |first, u| staff(f, Do::Cast, u, Spell { carrier: Carrier::Point, first, ..Spell::default() }).unwrap_or_else(|| grip(f, Do::Cast, u));
        for (i, a) in Verb::ALL.into_iter().enumerate() {
            for u in [0., 1.] {
                let (at, turn) = grip(f, Do::Cast, u);
                let (own, way) = shown(a, u);
                assert!((own - at).len() < 1e-4 && (way.2 - turn.2).len() < 1e-4, "{a:?} at {u}");
            }
            for b in &Verb::ALL[i + 1..] {
                let ([p, q], [r, s]) = ([BEATS.0, BEATS.1].map(|u| shown(a, u)), [BEATS.0, BEATS.1].map(|u| shown(*b, u)));
                let moved = |x: (V, R), y: (V, R)| (x.0 - y.0).len() + (x.1.2 - y.1.2).len();
                assert!(moved(p, r) + moved(q, s) > 0.3, "{a:?} looks like {b:?}");
            }
        }
        assert!(staff(f, Do::Attack, 0.4, Spell::default()).is_none() && staff(Figure::ArmSpear, Do::Cast, 0.4, Spell::default()).is_none());
    }
}
