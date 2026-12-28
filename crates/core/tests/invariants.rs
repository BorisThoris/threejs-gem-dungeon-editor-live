//! Promises the numbers and the generator make, held across many seeds.
use gem_core::map::{Floor, Options, is_needed};
use gem_core::tuning::*;
use gem_core::{Input, World};
use gem_matter::Stuff;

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

/// Whatever is poured over it, chilled and then lit, is still there afterwards and can still be walked up to.
#[test]
fn nothing_poured_or_lit_takes_away_what_a_floor_needs() {
    let near = |f: &Floor, i: usize, ways: &[bool]| { let t = &f.things[i]; [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| ways[f.idx(t.x + d.0, t.y + d.1)]) };
    gem_asked::map(gem_asked::seeds(24), |seed| {
        let mut start = World::lab_on(Floor::generate(seed * 91 + 4, seed % FLOORS + 1, Options::default()));
        start.mobs.clear();
        let floor = start.floor.clone();
        let ways = floor.reachable(true);
        let needed: Vec<usize> = (0..floor.things.len()).filter(|&i| is_needed(floor.things[i].kind) && !floor.things[i].gone).collect();
        let lost = |w: &World| {
            let now = w.floor.reachable(true);
            needed.iter().copied().filter(|&i| { let (was, is) = (&floor.things[i], &w.floor.things[i]); is.gone || is.kind != was.kind || near(&floor, i, &ways) && !near(&w.floor, i, &now) }).collect::<Vec<_>>()
        };
        // What hangs in a wall is met from before it.
        let spots: Vec<(f32, f32)> = needed.iter().map(|&i| { let t = &floor.things[i]; if floor.tile(t.x, t.y).open() { (t.x, t.y) } else { let o = t.out(); (t.x + o.0, t.y + o.1) } }).collect();
        let play = |w: &mut World| for _ in 0..90 { (w.player.lives, w.player.safe_until) = (9, f32::MAX); w.step(&Input::default()); };
        for s in Stuff::ALL.into_iter().filter(|s| s.row().flow.is_some()) {
            let mut w = start.clone();
            for p in &spots { w.lab_pour(s, p.0, p.1); w.lab_wisp(p.0, p.1); }
            play(&mut w);
            w.mobs.clear();
            for p in &spots { w.lab_light(p.0, p.1); }
            play(&mut w);
            assert!(lost(&w).is_empty(), "seed {seed}, {s:?}: {:?}", lost(&w).iter().map(|&i| floor.things[i].kind).collect::<Vec<_>>());
        }
        // And it would be seen if one were.
        for &i in &needed { let mut w = start.clone(); w.floor.things[i].gone = true; assert_eq!(lost(&w), [i], "seed {seed}"); }
    });
}

#[test]
fn a_sprint_always_gets_away_and_a_walk_never_catches_a_thief() {
    for pace in [1., SWIFT, MIRE] { assert!(DASH * pace >= warden_speed(ALARM_MAX) * ESCAPE_MARGIN); }
    // The worst leg there can be. Of it and a bad floor only the worse one tells.
    for pace in [1f32, SWIFT, MIRE] { assert!(DASH * pace.min(wounds::WORST_GAIT) >= warden_speed(ALARM_MAX) * ESCAPE_MARGIN); }
    // Nor does what is carried, by itself or with either of them.
    for (_, run) in gear::LOAD_GAIT { assert!(DASH * run.min(MIRE) >= warden_speed(ALARM_MAX) * ESCAPE_MARGIN); }
    const { assert!(1. - wounds::LIMP >= wounds::WORST_GAIT && THIEF_SPEED < DASH * wounds::WORST_GAIT && REAPER_SPEED < DASH * wounds::WORST_GAIT) };
    assert!(WALK < warden_speed(ALARM_MAX) && WALK > warden_speed(ALARM_HUNTS));
    const { assert!(WALK < THIEF_SPEED && THIEF_SPEED < DASH) };
    // The Reaper is outrun when it comes, and not for ever.
    assert!(WALK < reaper_speed(0.) && reaper_speed(REAPER_CLIMBS / 2.) < DASH && reaper_speed(REAPER_CLIMBS) > DASH && reaper_speed(1e4) < DASH * 1.1);
}
