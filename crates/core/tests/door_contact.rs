//! A leaf on its way across the doorway meets what is in its path.

use gem_core::doors::placement;
use gem_core::map::{Biome, DOOR_H, MobKind, OPAQUE};
use gem_core::{Input, World};
use gem_matter::{V, plan, yaw};

fn step(w: &mut World, ticks: usize) {
    for _ in 0..ticks {
        w.step(&Input::default());
    }
}

fn open_leaf(biome: Biome) -> World {
    let mut setup = World::lab(5);
    setup.floor.rooms[0].biome = biome;
    setup.lab_leaf(9., 7.);
    setup.floor.doors[0].barred = false;
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (5.5, 8.5, 5.5, 8.5);
    w.floor.doors[0].open = 1.;
    for (x, y) in w.floor.doors[0].tiles() {
        w.floor.flags[(y * w.floor.w + x) as usize] &= !OPAQUE;
    }
    w
}

#[test]
fn a_closing_wooden_leaf_waits_for_a_rat_in_its_swing() {
    let mut w = open_leaf(Biome::Timber);
    let mut clear = w.clone();
    step(&mut clear, 24);
    assert_eq!(clear.floor.doors[0].open, 0., "the clear leaf closes under the same conditions");

    // The free end of the actual leaf crosses here halfway through the swing.
    let door = &w.floor.doors[0];
    let (at, face) = placement(&w.floor, door, 0.52);
    let rat = at + yaw(face).go(V(0., -0.76, 0.));
    let (cx, cy) = door.center();
    let reach = (rat.0 - cx).hypot(rat.1 - cy);
    assert!(reach > 1.2, "the rat is {reach} from the doorway center");
    w.lab_beast(MobKind::Rat, rat.0, rat.1);
    // Keep the rat's pose still while the hinge is the only thing moving.
    w.mobs[0].stuck = 9.;

    step(&mut w, 24);
    let stopped = w.floor.doors[0].open;
    assert!((0.3..0.9).contains(&stopped), "the leaf travels and stops at the rat, open {stopped}");
    step(&mut w, 24);
    let held = w.floor.doors[0].open;
    assert!((held - stopped).abs() < 0.02, "the leaf moved from {stopped} to {held} at contact");
    assert_eq!((w.mobs[0].x, w.mobs[0].y, w.mobs[0].t), (rat.0, rat.1, 0.), "the rat held its pose");

    let mob = &mut w.mobs[0];
    (mob.x, mob.y, mob.px, mob.py) = (6.5, 7.5, 6.5, 7.5);
    step(&mut w, 24);
    assert_eq!(w.floor.doors[0].open, 0., "the leaf closes when the rat is clear");
}

fn waits_for_rat(mut w: World, x: f32, y: f32) {
    w.lab_beast(MobKind::Rat, x, y);
    w.mobs[0].stuck = 9.;

    step(&mut w, 24);
    let stopped = w.floor.doors[0].open;
    assert!((0.02..0.97).contains(&stopped), "the leaf travels and stops at the rat, open {stopped}");
    step(&mut w, 24);
    let held = w.floor.doors[0].open;
    assert!((held - stopped).abs() < 0.02, "the leaf moved from {stopped} to {held} at contact");

    let mob = &mut w.mobs[0];
    (mob.x, mob.y, mob.px, mob.py) = (6.5, 7.5, 6.5, 7.5);
    step(&mut w, 24);
    assert_eq!(w.floor.doors[0].open, 0., "the leaf closes when the rat is clear");
}

#[test]
fn a_sliding_leaf_waits_for_a_rat_in_its_track() {
    let w = open_leaf(Biome::Ember);
    let (x, y) = w.floor.doors[0].center();
    waits_for_rat(w, x, y + 0.25);
}

#[test]
fn a_lifting_leaf_waits_for_a_rat_under_it_on_raised_ground() {
    let mut w = open_leaf(Biome::Cistern);
    w.floor.ground.fill(1.25);
    w.floor.ceil.fill(6.);
    let (x, y) = w.floor.doors[0].center();
    assert_eq!(w.floor.ground_at(x, y), 1.25);
    waits_for_rat(w, x, y);
}

#[test]
fn a_moth_above_the_lintel_leaves_a_lifting_leaf_clear() {
    let mut w = open_leaf(Biome::Cistern);
    let (x, y) = w.floor.doors[0].center();
    // Give the moth open air above the doorway, where the gate's raised boards are hidden.
    w.floor.ceil.fill(6.);
    w.lab_beast(MobKind::Moth, x, y);
    (w.mobs[0].h, w.mobs[0].stuck) = (DOOR_H + 0.5, 9.);
    let m = &w.mobs[0];
    let mut parts = vec![];
    m.stand(1., &mut parts, &mut Default::default());
    let low = plan(m.figure()).slots.iter().map(|s| parts[s.part as usize].put(s.at).2).fold(f32::MAX, f32::min);
    assert!((DOOR_H..DOOR_H + 1.).contains(&low), "the moth's lowest grain is at {low}");

    step(&mut w, 24);
    assert_eq!(w.floor.doors[0].open, 0., "the raised part above the lintel cannot stop the leaf");
    assert_eq!((w.mobs[0].x, w.mobs[0].y, w.mobs[0].h), (x, y, DOOR_H + 0.5), "the moth stayed above the gate");
}

#[test]
fn the_door_bracket_is_only_for_the_latest_step_here() {
    let mut w = open_leaf(Biome::Timber);
    assert_eq!(w.door_open_before_step(0), None);
    step(&mut w, 1);
    let at = w.floor.doors[0].open;
    assert!(at < 1.);
    assert_eq!(w.door_open_before_step(0), Some(1.));
    step(&mut w, 1);
    assert_eq!(w.door_open_before_step(0), Some(at));

    let mut restored = World::save_unpack(&w.save_pack()).0.expect("the packed room resumes");
    let at = w.floor.doors[0].open;
    assert_eq!(restored.floor.doors[0].open, at);
    assert_eq!(restored.door_open_before_step(0), None);
    step(&mut restored, 1);
    assert_eq!(restored.door_open_before_step(0), Some(at));

    let mut edited = w.clone();
    edited.floor.doors[0].open = 0.3;
    assert_eq!(edited.door_open_before_step(0), None);

    let mut held = w.clone();
    held.phase = gem_core::Phase::Descend;
    held.phase_t = 3.4;
    let time = held.time;
    step(&mut held, 1);
    assert!(held.phase == gem_core::Phase::Play && held.time == time);
    assert_eq!(held.door_open_before_step(0), None);

    w.lab_lifts();
    assert_eq!(w.floor.doors[0].open, at);
    assert_eq!(w.door_open_before_step(0), None);
}
