//! Every try answers, and says no more than is so.

use gem_core::answers::{alone, pair};
use gem_core::craft::Coat;
use gem_core::learn::Learnt;
use gem_core::map::ThingKind;
use gem_core::*;
use gem_matter::{Stuff, bank::MEETINGS};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
fn empty() -> World { let mut w = World::lab(5); w.mobs.clear(); at(&mut w, 9.5, 8.5); w }
fn at(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
fn step(w: &mut World, i: Input) { w.player.lives = 9; w.step(&Input { aim: Some(UP), ..i }); w.audit().unwrap(); }
/// The pitch that looks at the floor so far off.
fn down(d: f32) -> f32 { -((tuning::EYE_H - 0.1) / d).atan() }
fn swing(w: &mut World, pitch: f32) { w.events.clear(); for k in 0..80 { step(w, Input { attack: k == 0, pitch, ..Default::default() }); } }
fn many(w: &World, e: Ev) -> usize { w.events.iter().filter(|x| x.kind == e).count() }
fn known(w: &World) -> Learnt { let mut l = Learnt::default(); l.watch(w); l }

#[test]
fn a_bone_edge_in_blood_rings_every_time_and_is_said_once() {
    let mut w = empty();
    w.lab_edge(Stuff::Bone);
    w.lab_pour(Stuff::Blood, 9.5, 7.3);
    swing(&mut w, down(1.2));
    assert_eq!((many(&w, Ev::Idle), many(&w, Ev::Nearly), many(&w, Ev::Notice)), (1, 0, 1), "{}", w.notice);
    assert_eq!(w.notice, "Bone and blood leave each other alone.");
    assert_eq!(known(&w).still, [pair(Stuff::Blood, Stuff::Bone)]);
    w.notice.clear();
    swing(&mut w, down(1.2));
    assert_eq!((many(&w, Ev::Idle), many(&w, Ev::Notice)), (1, 0));
}

/// Hot, blood would do something to it: so cold it is too cold, and not idle.
#[test]
fn cold_iron_in_blood_is_too_cold() {
    let mut w = empty();
    w.lab_pour(Stuff::Blood, 9.5, 7.3);
    swing(&mut w, down(1.2));
    assert_eq!((many(&w, Ev::Idle), many(&w, Ev::Nearly), &*w.notice), (0, 1, "The iron is cold, and the blood only runs off it."));
}

#[test]
fn cold_iron_in_water_says_what_it_wanted_and_is_no_news_for_the_handbook() {
    let mut w = empty();
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 7.3); }
    swing(&mut w, down(1.2));
    assert_eq!((many(&w, Ev::Idle), many(&w, Ev::Nearly), many(&w, Ev::Quench)), (0, 1, 0), "{}", w.notice);
    assert!(w.notice.contains("cold"), "{}", w.notice);
    assert!(known(&w).still.is_empty() && known(&w).met.is_empty());
    // With fire on it it does what the bank says, and that is no try for nothing.
    w.lab_blade();
    swing(&mut w, down(1.2));
    assert_eq!((many(&w, Ev::Quench) > 0, many(&w, Ev::Nearly)), (true, 0));
}

#[test]
fn bile_on_bare_bone_is_answered_and_on_plate_it_is_not_idle() {
    for clad in [false, true] {
        let mut w = empty();
        w.lab_guard(9.5, 7.2, clad);
        let m = w.mobs.last_mut().unwrap();
        (m.hp, m.max_hp, m.timer) = (40, 40, 99.);
        m.set(Mode::Stagger);
        if !clad { m.strip(&[gem_matter::Zone::Held]); }
        w.player.gear.bound.coats[0] = Some(Coat { stuff: Stuff::Bile, left: 3 });
        swing(&mut w, 0.);
        assert_eq!(many(&w, Ev::Idle), !clad as usize, "clad {clad}: {}", w.notice);
        assert_eq!(known(&w).still.len(), !clad as usize);
    }
}

#[test]
fn poison_on_bare_bone_is_answered_and_a_rinse_is_not_a_try_for_nothing() {
    let mut w = empty();
    w.lab_guard(9.5, 7.2, false);
    let m = w.mobs.last_mut().unwrap();
    (m.hp, m.max_hp, m.timer) = (40, 40, 99.);
    m.set(Mode::Stagger);
    m.strip(&[gem_matter::Zone::Held]);
    w.player.gear.bound.coats[0] = Some(Coat { stuff: Stuff::Venom, left: 3 });
    swing(&mut w, 0.);
    assert_eq!((many(&w, Ev::Idle), known(&w).still), (1, vec![pair(Stuff::Venom, Stuff::Bone)]), "{}", w.notice);
    let mut w = empty();
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 7.3); }
    w.player.gear.bound.coats[0] = Some(Coat { stuff: Stuff::Venom, left: 3 });
    swing(&mut w, down(1.2));
    assert!(w.player.gear.bound.coats[0].is_none());
    assert_eq!((many(&w, Ev::Idle), many(&w, Ev::Nearly)), (0, 0), "{}", w.notice);
}

/// A dip that works, a blow at nothing, and whatever the dungeon does by itself are not tries.
#[test]
fn nothing_is_said_where_something_came_of_it_or_nobody_tried() {
    let mut w = empty();
    w.lab_pour(Stuff::Oil, 9.5, 7.3);
    swing(&mut w, down(1.2));
    assert!(w.player.gear.bound.coats[0].is_some());
    assert_eq!((many(&w, Ev::Idle), many(&w, Ev::Nearly)), (0, 0));
    let mut w = empty();
    swing(&mut w, 0.);
    // Two that have nothing to do with each other run together, and it was not the player.
    w.lab_pour(Stuff::Tallow, 9.5, 7.3);
    w.lab_pour(Stuff::Bile, 9.5, 7.3);
    for _ in 0..120 { step(&mut w, Input::default()); }
    assert_eq!((many(&w, Ev::Idle), many(&w, Ev::Nearly)), (0, 0));
}

#[test]
fn what_runs_from_a_barrel_the_player_holed_is_their_try() {
    let mut w = empty();
    let i = w.floor.things.iter().position(|t| !t.gone && t.kind == ThingKind::Barrel && props::holds(t) == Some(Stuff::Oil)).expect("an oil barrel");
    let (x, y) = { let t = &w.floor.things[i]; (t.x, t.y) };
    for d in [0.5, 1.] { w.lab_pour(Stuff::Bile, x, y + d); }
    at(&mut w, x, y + 1.3);
    assert!(alone(Stuff::Oil, Stuff::Bile));
    for _ in 0..3 { swing(&mut w, -0.3); if !known(&w).still.is_empty() { break; } }
    for _ in 0..300 { step(&mut w, Input::default()); }
    assert!(known(&w).still.contains(&pair(Stuff::Oil, Stuff::Bile)), "{:?}", known(&w).still);
}

#[test]
fn the_bank_has_the_last_word_on_what_leaves_what_alone() {
    for (a, b, _) in MEETINGS { assert!(!alone(a, b) && !alone(b, a), "{a:?} and {b:?}"); }
    for a in Stuff::ALL { assert!(!alone(a, a)); for b in Stuff::ALL { assert_eq!(alone(a, b), alone(b, a)); } }
    assert!(!alone(Stuff::Ember, Stuff::Wood) && !alone(Stuff::Slag, Stuff::Iron) && alone(Stuff::Bile, Stuff::Bone));
    // It is kept with the records, and what has since got a row is forgotten.
    let l = Learnt { still: vec![pair(Stuff::Bone, Stuff::Blood)], ..Default::default() };
    let r = Records { runs: 1, learnt: l, ..Default::default() };
    assert_eq!(Records::from_text(&r.to_text()), r);
    assert!(Records::from_text("rec1 runs=1 still=water+iron,cheese+iron").learnt.still.is_empty());
}
