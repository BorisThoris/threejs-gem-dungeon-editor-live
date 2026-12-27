use gem_core::doors::DoorPose;
use gem_core::map::{Floor, TENDED, ThingKind};
use gem_core::tuning::DT;
use gem_core::{Input, Mode, View, World};
use gem_matter::V;

const START: (f32, f32) = (9.45, 7.5);
const FLUNG: f32 = 0.6;

pub fn stage() -> (World, View) {
    let mut floor = Floor::lab(5);
    floor.spawns.clear();
    floor.things.clear();
    let lamp = floor.add_thing(ThingKind::Brazier, 11.5, 6.3, 0);
    (lamp.on, lamp.state) = (true, TENDED);
    let mut world = World::lab_on(floor);
    let id = world.lab_guard(START.0, START.1, false);
    world.lab_shield(Some(id));
    let guard = &mut world.mobs[0];
    guard.set(Mode::Idle);
    (guard.timer, guard.face, guard.flung, guard.slips) = (0.4, 0., (FLUNG / DT, 0.), (0., -0.75));

    let (x, y): (f32, f32) = (11.4, 9.25);
    let view = View { yaw: (START.1 - y).atan2(START.0 + FLUNG * 0.65 - x), pitch: -0.25 };
    let p = &mut world.player;
    (p.x, p.y, p.px, p.py, p.face, p.stood) = (x, y, x, y, view.yaw, (x, y));
    (world, view)
}

fn root(world: &World) -> V {
    let guard = &world.mobs[0];
    V(guard.x, guard.y, world.floor.ground_at(guard.x, guard.y))
}

pub fn advance(world: &mut World) -> [V; 3] {
    let before = root(world);
    let mut launch_only = world.clone();
    launch_only.mobs[0].slips = (0., 0.);
    launch_only.step(&Input::default());
    world.step(&Input::default());
    let (elbow, after) = (root(&launch_only), root(world));
    assert!((elbow.0 - before.0 - FLUNG).abs() < 1e-4 && (elbow.1 - before.1).abs() < 1e-4,
        "seed 5, step 1: the launch alone goes east from {before:?} to {elbow:?}");
    assert!((after.0 - elbow.0).abs() < 1e-4 && (0.06..0.08).contains(&(elbow.1 - after.1)),
        "seed 5, step 1: grounded recoil adds a northward leg from {elbow:?} to {after:?}");
    assert!(world.mobs[0].shield.is_some(), "seed 5, step 1: the guard keeps the shield");
    [before, elbow, after]
}

pub fn check(world: &World, [before, elbow, after]: [V; 3]) -> [f32; 2] {
    let guard = &world.mobs[0];
    let mut end_body = Vec::new();
    let mut end_shield = Vec::new();
    let mut spare = Default::default();
    guard.stand_in(world, 1., &mut end_body, &mut spare);
    guard.stand_shield(world, 1., &mut end_shield, &mut spare);
    assert!(!end_body.is_empty() && !end_shield.is_empty());
    for (alpha, expected) in [(0., before), (1., after)] {
        let at = world.drawn_mob_at(guard, alpha).at;
        assert!((at - expected).len() < 1e-4, "seed 5, step 1, alpha {alpha}: expected {expected:?}, drew {at:?}");
    }

    let mut body = Vec::new();
    let mut shield = Vec::new();
    let (mut flying, mut recoiling) = (None, None);
    for i in 0..=512 {
        let alpha = i as f32 / 512.;
        let drawn = world.drawn_mob_at(guard, alpha);
        let at = drawn.at;
        if (before.0 + 0.02..elbow.0 - 0.02).contains(&at.0) {
            assert!((at.1 - before.1).abs() < 1e-4, "seed 5, step 1, alpha {alpha}: the recoil must wait for the launch at {at:?}");
            flying.get_or_insert(alpha);
        }
        if (after.1 + 0.015..elbow.1 - 0.015).contains(&at.1) {
            assert!((at.0 - elbow.0).abs() < 1e-4, "seed 5, step 1, alpha {alpha}: the recoil holds the accepted eastward position at {at:?}");
            let doors = |door: usize| {
                let d = &world.floor.doors[door];
                let (x, y) = d.center();
                DoorPose { open: world.drawn_door_open(door, alpha), ground: world.floor.ground_at(x, y), grate: 0. }
            };
            guard.stand_drawn(world, drawn, &doors, &mut body, &mut spare);
            guard.stand_shield_drawn(world, drawn, &doors, &mut shield, &mut spare);
            for (here, end) in [(&body, &end_body), (&shield, &end_shield)] {
                assert_eq!(here.len(), end.len());
                assert!(((here[0].at.1 - end[0].at.1) - (at.1 - after.1)).abs() < 1e-4,
                    "seed 5, step 1, alpha {alpha}: the fitted body and shield travel with the recoil");
            }
            recoiling.get_or_insert(alpha);
        }
    }
    [flying.expect("the launch has an interior frame"), recoiling.expect("the grounded recoil has an interior frame")]
}
