//! A leaf on its way across the doorway meets what stands in its swing.

use gem_core::doors::placement;
use gem_core::map::{Biome, MobKind, OPAQUE};
use gem_core::{Input, World};
use gem_matter::{V, yaw};

fn step(w: &mut World, ticks: usize) {
    for _ in 0..ticks {
        w.step(&Input::default());
    }
}

#[test]
fn a_closing_wooden_leaf_waits_for_a_rat_in_its_swing() {
    let mut setup = World::lab(5);
    setup.floor.rooms[0].biome = Biome::Timber;
    setup.lab_leaf(9., 7.);
    setup.floor.doors[0].barred = false;
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (5.5, 8.5, 5.5, 8.5);
    w.floor.doors[0].open = 1.;
    for (x, y) in w.floor.doors[0].tiles() {
        w.floor.flags[(y * w.floor.w + x) as usize] &= !OPAQUE;
    }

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
