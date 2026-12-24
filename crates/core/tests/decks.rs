//! Decks: a bridge and a balcony one walks on and under.

use gem_core::heights::*;
use gem_core::levels::SUNK;
use gem_core::map::*;
use gem_core::nav;
use gem_core::state::*;
use gem_core::tuning::*;
use gem_core::World;
use std::f32::consts::FRAC_PI_2;

fn at(x: f32, y: f32) -> (f32, f32) { (x + 2., y + 2.) }
fn hall() -> World { let mut w = World::lab_levels(7); w.player.safe_until = 0.; w }
fn stand(w: &mut World, p: (f32, f32)) { w.lab_stand(p.0, p.1); }
fn walk(w: &mut World, angle: f32, secs: f32) { let i = Input { mx: angle.cos(), my: angle.sin(), aim: Some(angle), ..Default::default() }; for _ in 0..(secs / DT) as i32 { w.step(&i); } }
fn wait(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as i32 { w.step(&Input::default()); } }
/// Out on the planks from the west gallery, as far as `x`.
fn out_on(w: &mut World, x: f32) {
    stand(w, at(1.5, 8.5));
    for _ in 0..600 { if w.player.x >= at(x, 0.).0 { return; } walk(w, 0., DT * 1.5); }
    panic!("never got to {x}: {} {}", w.player.x - 2., w.player.z);
}

#[test]
fn one_walks_over_it_and_under_it() {
    let mut w = hall();
    out_on(&mut w, 16.5);
    assert_eq!(w.player.z, STOREY, "over the hollow to the rock");
    let mut w = hall();
    stand(&mut w, at(4.5, 6.5));
    let mut most = 0f32;
    for _ in 0..150 { walk(&mut w, FRAC_PI_2, DT * 1.5); most = most.max(w.player.z); }
    assert!(w.player.y > at(0., 10.).1 && most == 0., "under it on the ground: {} {most}", w.player.y - 2.);
}

#[test]
fn off_its_side_one_falls_and_past_it_one_looks() {
    let mut w = hall();
    out_on(&mut w, 11.5);
    walk(&mut w, FRAC_PI_2, 0.6);
    wait(&mut w, 1.5);
    assert_eq!(w.player.z, -SUNK, "off the side into the hollow");
    let f = &hall().floor;
    let (p, z) = (|x, y, z| { let q = at(x, y); (q.0, q.1, z) }, STOREY + 1.2);
    assert!(!nav::sees(f, p(9.5, 8.5, z), p(9.5, 8.6, -0.5), false), "not through the planks");
    assert!(!nav::sees(f, p(9.5, 8.6, -0.5), p(9.5, 8.5, z), false), "nor up through them");
    assert!(nav::sees(f, p(9.5, 8.9, z), p(9.5, 12.5, -0.5), false), "past the side");
    assert!(nav::sees(f, p(9.5, 7.2, -0.5), p(9.5, 10.5, -0.5), false), "and along under it");
}

#[test]
fn what_carries_it_goes_and_so_does_the_rest_and_whoever_is_on_it() {
    // Cut through where both sides are short enough to hold by one end: planks held so for the whole length would break off.
    let (a, b) = (at(12.5, 8.5), at(15.5, 8.5));
    let mut w = hall();
    out_on(&mut w, 13.6);
    let all = w.floor.decks.len();
    w.lab_undeck(a.0, a.1);
    wait(&mut w, 3.);
    assert_eq!((w.floor.decks.len(), w.player.z), (all - 1, STOREY), "the rock still holds this end, and the gallery the other");
    w.lab_undeck(b.0, b.1);
    wait(&mut w, 4.);
    assert_eq!(w.floor.decks.len(), all - 4, "all on this side is gone");
    assert_eq!((w.player.z, w.player.vz), (-SUNK, 0.), "and one is down with it");
    assert_eq!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Boards && !t.gone).count(), 9, "no planks hang in the air");
}

#[test]
fn planks_that_are_gone_bear_nobody() {
    let mut w = hall();
    out_on(&mut w, 9.5);
    let here = w.floor.idx(w.player.x, w.player.y);
    let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Boards && w.floor.idx(t.x, t.y) == here).unwrap();
    w.floor.things[i].gone = true;
    wait(&mut w, 4.);
    assert!(w.floor.deck_over(here).is_none());
    assert_eq!((w.player.z, w.floor.ground[here]), (-SUNK, -SUNK), "down, and no hole in the ground under it");
}

#[test]
fn creatures_come_over_it_and_do_not_reach_through_it() {
    let mut w = hall();
    out_on(&mut w, 16.8);
    let (x, y) = at(1.5, 5.5);
    let id = w.lab_guard(x, y, false);
    let mut came = false;
    let mut way = vec![];
    for k in 0..60 * 20 {
        w.player.lives = 9;
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        if matches!(m.mode, Mode::Sleep | Mode::Idle | Mode::Wander) { m.set(Mode::Chase); m.timer = 6.; }
        w.step(&Input::default());
        let m = w.mobs.iter().find(|m| m.id == id).unwrap();
        if k % 60 == 0 { way.push(format!("{:.1},{:.1},{:.2} {:?}", m.x - 2., m.y - 2., m.z, m.mode)); }
        if m.z == STOREY && (m.x - w.player.x).hypot(m.y - w.player.y) < 2. { came = true; break; }
    }
    assert!(came, "over the planks: {way:?}");
    // One under the balcony, one on it: neither gets at the other.
    let mut w = hall();
    stand(&mut w, at(10.5, 3.5));
    let lives = w.player.lives;
    let (x, y) = at(10.5, 2.5);
    let id = w.lab_guard(x, y, false);
    for _ in 0..30 { let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); (m.x, m.y, m.z) = (w.player.x, w.player.y - 0.4, STOREY); m.set(Mode::Chase); m.timer = 6.; w.step(&Input::default()); }
    assert_eq!(w.player.lives, lives);
}

#[test]
fn a_deck_is_between_the_roof_and_who_is_under_it() {
    let f = hall().floor;
    let (x, y) = at(10.5, 3.5);
    assert!(f.sheltered(x, y, 0.) && !f.sheltered(x, y, STOREY));
    let (x, y) = at(10.5, 5.5);
    assert!(!f.sheltered(x, y, 0.));
}

#[test]
fn a_floor_without_any_has_no_lists() {
    let f = Floor::generate(11, 2, Default::default());
    assert!(f.decks.is_empty() && f.deck_at.is_empty() && f.rafts.is_empty() && !f.tall);
}
