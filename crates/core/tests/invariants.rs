//! Promises the numbers and the generator make, held across many seeds.
use gem_core::map::{Floor, Options};
use gem_core::tuning::*;

#[test]
fn every_floor_keeps_its_promises() {
    for seed in gem_asked::seeds(400) { for depth in 1..=FLOORS { Floor::generate(seed * 7919, depth, Options { tally: seed % 3 == 0, hoard: seed % 5 == 0 }).audit().unwrap(); } }
}

#[test]
fn a_seed_is_a_dungeon() {
    let (a, b) = (Floor::generate(42, 2, Options::default()), Floor::generate(42, 2, Options::default()));
    assert_eq!(a.tiles, b.tiles);
    assert_eq!(a.things.len(), b.things.len());
    assert_ne!(a.tiles, Floor::generate(43, 2, Options::default()).tiles);
}

#[test]
fn a_sprint_always_gets_away_and_a_walk_never_catches_a_thief() {
    for pace in [1., SWIFT, MIRE] { assert!(DASH * pace >= warden_speed(ALARM_MAX) * ESCAPE_MARGIN); }
    // The worst leg there can be. Of it and a bad floor only the worse one tells.
    for pace in [1f32, SWIFT, MIRE] { assert!(DASH * pace.min(wounds::WORST_GAIT) >= warden_speed(ALARM_MAX) * ESCAPE_MARGIN); }
    const { assert!(1. - wounds::LIMP >= wounds::WORST_GAIT && THIEF_SPEED < DASH * wounds::WORST_GAIT && REAPER_SPEED < DASH * wounds::WORST_GAIT) };
    assert!(WALK < warden_speed(ALARM_MAX) && WALK > warden_speed(ALARM_HUNTS));
    const { assert!(WALK < THIEF_SPEED && THIEF_SPEED < DASH) };
    // The Reaper is outrun when it comes, and not for ever.
    assert!(WALK < reaper_speed(0.) && reaper_speed(REAPER_CLIMBS / 2.) < DASH && reaper_speed(REAPER_CLIMBS) > DASH && reaper_speed(1e4) < DASH * 1.1);
}
