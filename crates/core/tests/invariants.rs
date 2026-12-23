//! Promises the numbers and the generator make, held across many seeds.
use gem_core::map::Floor;
use gem_core::tuning::*;

#[test]
fn every_floor_keeps_its_promises() {
    for seed in 0..400 { for depth in 1..=FLOORS { Floor::generate(seed * 7919, depth).audit().unwrap(); } }
}

#[test]
fn a_seed_is_a_dungeon() {
    let (a, b) = (Floor::generate(42, 2), Floor::generate(42, 2));
    assert_eq!(a.tiles, b.tiles);
    assert_eq!(a.things.len(), b.things.len());
    assert_ne!(a.tiles, Floor::generate(43, 2).tiles);
}

#[test]
fn a_sprint_always_gets_away_and_a_walk_never_catches_a_thief() {
    for pace in [1., SWIFT, MIRE] { assert!(DASH * pace >= warden_speed(ALARM_MAX) * ESCAPE_MARGIN); }
    assert!(WALK < warden_speed(ALARM_MAX) && WALK > warden_speed(ALARM_HUNTS));
    assert!(WALK < THIEF_SPEED && THIEF_SPEED < DASH);
    assert!(WALK < REAPER_SPEED && REAPER_SPEED < DASH);
}
