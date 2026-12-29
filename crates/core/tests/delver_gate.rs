//! A lifting leaf stops a body coming from above or below.

use gem_core::doors::{hang_at, placement};
use gem_core::map::{Biome, DOOR_H};
use gem_core::tuning::wall_pose::SKIN;
use gem_core::{Input, World};
use gem_matter::plan;

fn gate() -> World {
    let mut setup = World::lab(5);
    setup.floor.rooms[0].biome = Biome::Cistern;
    setup.floor.ground.fill(0.);
    setup.floor.ceil.fill(5.);
    setup.lab_leaf(9., 7.);
    setup.floor.doors[0].barred = false;
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    let door = &w.floor.doors[0];
    let (x, y) = door.center();
    let lift = placement(&w.floor, door, 1.).0.2;
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.z, p.pz, p.vz, p.stood) = (x, y, x, y, 0., 0., 0., (x, y));
    let door = &mut w.floor.doors[0];
    door.open = (p.headroom() + 0.16) / lift;
    door.locked = true;
    w
}

fn steps(w: &mut World, ticks: usize) {
    for _ in 0..ticks { w.step(&Input::default()); }
}

fn jump(w: &mut World) -> f32 {
    w.step(&Input { jump: true, ..Input::default() });
    let mut high = w.player.z + w.player.headroom();
    for _ in 0..20 {
        w.step(&Input::default());
        high = high.max(w.player.z + w.player.headroom());
    }
    high
}

#[test]
fn a_jump_meets_the_underside_of_a_raised_leaf() {
    let mut w = gate();
    let d = &w.floor.doors[0];
    let (x, y) = d.center();
    let mut parts = vec![];
    let p = plan(hang_at(&w.floor, d, d.open, &mut parts));
    let underside = p.slots.iter().filter_map(|s| {
        let at = parts[s.part as usize].put(s.at);
        ((x - at.0).hypot(y - at.1) < 0.22).then_some(at.2 - p.grain * s.big * SKIN)
    }).fold(f32::MAX, f32::min);
    let head = w.player.headroom();
    assert!((head + 0.05..head + 0.23).contains(&underside), "the delver stands with the leaf's underside at {underside}");

    let high = jump(&mut w);
    assert!((underside - 0.035..underside + 0.01).contains(&high), "the jump reaches {high} below the leaf at {underside}");

    let mut clear = gate();
    clear.floor.doors[0].locked = false;
    clear.lab_off_hinges(0);
    let free = jump(&mut clear);
    assert!(free > underside + 0.25, "without the leaf there is room to jump to {free}");
}

#[test]
fn a_delver_can_land_on_a_raised_leaf_and_leap_from_it() {
    let mut w = gate();
    (w.player.z, w.player.pz, w.player.vz) = (DOOR_H + 0.32, DOOR_H + 0.32, -2.);
    steps(&mut w, 24);
    let held = w.player.z;
    assert!((DOOR_H - 0.06..DOOR_H + 0.01).contains(&held) && w.player.vz == 0., "the delver is held by the leaf at {held}, with speed {}", w.player.vz);
    steps(&mut w, 8);
    assert!((w.player.z - held).abs() < 0.002 && w.player.vz == 0., "the leaf still bears the delver, at {}", w.player.z);

    let mut clear = w.clone();
    clear.floor.doors[0].locked = false;
    clear.lab_off_hinges(0);
    steps(&mut clear, 12);
    assert!(clear.player.z < held - 0.1, "without the leaf the delver drops, to {}", clear.player.z);

    w.step(&Input { jump: true, ..Input::default() });
    assert!(w.player.z > held + 0.03 && w.player.vz > 0., "the delver can push off the leaf, at {} with speed {}", w.player.z, w.player.vz);
}
