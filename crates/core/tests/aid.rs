//! What one of a party does for another.

use gem_core::aid::*;
use gem_core::tuning::{aid::GEM_WORTH, ether::ETHER_MAX};
use gem_core::*;

/// Two in an empty lab, face to face; the second has no life left.
fn two(lives: i32, gems: i32, ether: f32) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    assert_eq!(w.joins(Delver::Robber), Some(1));
    puts(&mut w, 0, 8.5, 7.5, 0.);
    puts(&mut w, 1, 9.5, 7.5, std::f32::consts::PI);
    w.by(0, |w| { let p = &mut w.player; (p.lives, p.max_lives, p.gems, p.ether) = (lives, 5, gems, 0.); });
    w.by(1, |w| { let p = &mut w.player; (p.lives, p.max_lives, p.ether, p.act, p.act_t) = (0, 5, ether, Act::Dead, 0.); });
    w
}
fn puts(w: &mut World, k: usize, x: f32, y: f32, face: f32) { w.by(k, |w| { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.face, p.safe_until) = (x, y, x, y, face, 0.); }); }
fn uses(w: &mut World) { w.step_party(&[Input { use_: true, ..Default::default() }, Input::default()]); }
/// All the ether there is in the two of them.
fn all(w: &World) -> f32 { (0..2).map(|k| w.seat(k).lives as f32 * ETHER_MAX + w.seat(k).ether).sum::<f32>() + w.player.gems as f32 * GEM_WORTH }

#[test]
fn a_life_given_brings_a_friend_back_and_costs_the_giver_one() {
    let mut w = two(3, 0, 0.);
    uses(&mut w);
    assert_eq!((w.seat(0).lives, w.seat(1).lives, w.seat(1).ether, w.seat(1).act), (2, 1, 0., Act::Idle));
    assert!(w.seat(1).safe_until > w.time);
}
#[test]
fn gems_fill_the_wound_until_it_is_a_life() {
    let mut w = two(1, 3, 0.);
    uses(&mut w);
    assert_eq!((w.seat(1).lives, w.player.gems), (0, 2));
    uses(&mut w);
    assert_eq!((w.seat(1).lives, w.player.gems, w.seat(0).lives), (1, 1, 1));
}
#[test]
fn no_ether_is_made_or_lost_whatever_is_in_the_purse() {
    for had in [0, 1, 49, 50, 51, 73, 98] { for (lives, gems) in [(1, 0), (1, 1), (2, 0), (3, 4)] {
        let mut w = two(lives, gems, had as f32);
        let before = all(&w);
        for _ in 0..4 { uses(&mut w); assert!((all(&w) - before).abs() < 0.05, "{had} {lives} {gems}: {before} then {}", all(&w)); }
        assert!(w.seat(0).lives > 0 && w.player.gems >= 0);
        assert_eq!(w.stands(1), lives > 1 || had as f32 + gems as f32 * GEM_WORTH >= ETHER_MAX - 0.01, "{had} {lives} {gems}");
    } }
}
/// They come down side by side under a hole, or before a wall that somebody has written on.
#[test]
fn whoever_lies_there_goes_before_all_else_there_is_to_do() {
    for kind in [map::ThingKind::Writing, map::ThingKind::Stairs, map::ThingKind::Chest] {
        let mut w = two(3, 0, 0.);
        w.floor.add_thing(kind, 8.9, 7.5, 0);
        w.step_party(&[Input::default(), Input::default()]);
        let said = w.prompt.clone().expect("something to do");
        assert!(said.ok && said.text.contains("lives"), "{kind:?}: {}", said.text);
        uses(&mut w);
        assert!(w.stands(1), "{kind:?}");
    }
}
#[test]
fn whoever_is_out_of_reach_or_behind_one_gets_nothing() {
    for (x, face) in [(9.5, std::f32::consts::PI), (12.5, 0.)] {
        let mut w = two(3, 4, 0.);
        puts(&mut w, 0, 8.5, 7.5, face);
        puts(&mut w, 1, x, 7.5, 0.);
        uses(&mut w);
        assert_eq!((w.seat(1).lives, w.seat(1).ether, w.player.gems, w.seat(0).lives), (0, 0., 4, 3));
    }
}
#[test]
fn the_stair_waits_for_whoever_stands_and_whoever_lies_wakes_below() {
    let mut w = World::party(11, &[Delver::Vagrant, Delver::Robber]);
    let s = w.floor.things.iter().find(|t| t.kind == map::ThingKind::Stairs && !t.gone).map(|t| (t.x, t.y)).unwrap();
    w.mobs.clear();
    w.player.gems = w.toll;
    puts(&mut w, 0, s.0, s.1, 0.);
    puts(&mut w, 1, s.0 + 9., s.1, 0.);
    uses(&mut w);
    assert_eq!(w.depth, 1, "one who stands is not there yet");
    w.by(1, |w| { let p = &mut w.player; (p.lives, p.ether, p.act) = (0, 60., Act::Dead); });
    uses(&mut w);
    assert_eq!((w.depth, w.seat(1).lives, w.seat(1).act, w.player.owed), (2, 1, Act::Idle, 1));
    assert_eq!(w.toll, w.floor.toll + 1);
}
#[test]
fn no_more_is_owed_for_a_life_than_is_wanting_to_it() {
    let p = World::lab(6).player;
    for had in 0..100 {
        let mut p = p.clone();
        (p.lives, p.gems, p.owed, p.ether) = (0, 4, 0, had as f32);
        let owes = wakes_below(&mut p);
        assert_eq!((p.lives, p.owed, p.gems), (1, owes, 4));
        assert!((ETHER_MAX + p.ether - had as f32 - owes as f32 * GEM_WORTH).abs() < 1e-3 && (0. ..GEM_WORTH).contains(&p.ether), "{had} {}", p.ether);
        assert_eq!(wakes_below(&mut p), 0);
    }
}
