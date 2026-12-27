//! A leaf in the picture travels only as far as it did in the last step.

use super::Glide;
use gem_core::doors::placement;
use gem_core::map::{Biome, MobKind, OPAQUE};
use gem_core::World;
use gem_matter::{V, yaw};

fn open_leaf() -> World {
    let mut setup = World::lab(5);
    setup.floor.rooms[0].biome = Biome::Timber;
    setup.lab_leaf(9., 7.);
    setup.floor.doors[0].barred = false;
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    put_delver(&mut w, 5.5, 8.5);
    w.floor.doors[0].open = 1.;
    for (x, y) in w.floor.doors[0].tiles() {
        w.floor.flags[(y * w.floor.w + x) as usize] &= !OPAQUE;
    }
    w
}

fn put_delver(w: &mut World, x: f32, y: f32) {
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.vx, p.vy, p.stood) = (x, y, x, y, 0., 0., (x, y));
}

fn shown_between(glide: &mut Glide, w: &World, before: f32, after: f32) {
    for ahead in [0., 0.25, 0.5, 1., 0.5] {
        glide.follow(Some(w), ahead);
        let shown = glide.door(w, 0);
        let expected = before + (after - before) * ahead;
        assert!((shown - expected).abs() < 1e-6, "at {ahead} the leaf is {shown}, expected {expected} from {before} to {after}");
    }
}

#[test]
fn the_picture_does_not_close_a_leaf_that_the_last_step_held_still() {
    let mut w = open_leaf();
    let (at, face) = placement(&w.floor, &w.floor.doors[0], 0.52);
    let rat = at + yaw(face).go(V(0., -0.76, 0.));
    w.lab_beast(MobKind::Rat, rat.0, rat.1);
    w.mobs[0].stuck = 9.;

    for _ in 0..3 { w.step(&Default::default()); }
    let last_picture = w.floor.doors[0].open;
    let mut glide = Glide::default();
    glide.follow(Some(&w), 1.);

    for ticks in 1..=8 {
        let was = w.floor.doors[0].open;
        w.step(&Default::default());
        let now = w.floor.doors[0].open;
        if now == was {
            assert!(ticks >= 2 && now > 0.2 && last_picture - now > 0.05, "after {ticks} steps the leaf held at {now}, drawn at {last_picture} before");
            shown_between(&mut glide, &w, was, now);
            return;
        }
    }
    panic!("the leaf never came to rest at the rat");
}

#[test]
fn the_picture_opens_a_leaf_that_changed_direction_since_the_last_picture() {
    let mut w = open_leaf();
    for _ in 0..3 { w.step(&Default::default()); }
    let last_picture = w.floor.doors[0].open;
    let mut glide = Glide::default();
    glide.follow(Some(&w), 1.);

    for _ in 0..2 { w.step(&Default::default()); }
    let was = w.floor.doors[0].open;
    let (cx, cy) = w.floor.doors[0].center();
    put_delver(&mut w, cx + 1., cy);
    w.step(&Default::default());
    let now = w.floor.doors[0].open;
    assert!(was < now && now < last_picture, "the last step opened the leaf from {was} to {now}, but it was open {last_picture} in the last picture");
    shown_between(&mut glide, &w, was, now);
}
