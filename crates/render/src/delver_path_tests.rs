//! The eye goes around the stone with the delver, even between steps.

use super::Camera;
use gem_core::map::{Biome, Floor, OPAQUE, SOLID, Tile};
use gem_core::nav::bumps_at;
use gem_core::tuning::{DT, FOOTING, PLAYER_R};
use gem_core::{Delver, Input, View, World};

fn same_place(at: (f32, f32), want: (f32, f32)) {
    assert!((at.0 - want.0).hypot(at.1 - want.1) < 1e-5, "at {at:?}, expected {want:?}");
}

#[test]
fn the_eye_follows_both_legs_of_a_step_around_the_corner() {
    let mut floor = Floor::lab(5);
    let obstacle = floor.idx(6.5, 6.5);
    floor.tiles[obstacle] = Tile::Wall;
    floor.flags[obstacle] = SOLID | OPAQUE;
    let blocked: Vec<_> = floor.flags.iter().map(|g| g & SOLID != 0).collect();
    let mut w = World::lab_on(floor);
    w.mobs.clear();

    let (from, elbow, to) = ((7.21, 7.35), (7.35, 7.35), (7.35, 7.21));
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.stood) = (from.0, from.1, from.0, from.1, from);
    // Give the delver the speed of a shove on dry ground, before foot grip slows it.
    let speed = 0.14 / (DT * (1. - FOOTING * DT));
    (p.vx, p.vy) = (speed, -speed);
    w.step(&Input::default());
    same_place((w.player.x, w.player.y), to);

    let stops = |(x, y)| bumps_at(&w.floor, (x, y, w.player.z), PLAYER_R, w.player.headroom(), &blocked);
    assert!(stops((7.28, 7.28)) && !stops(elbow), "the straight line crosses the blocked corner and the elbow clears it");

    let mut cam = Camera::default();
    for (alpha, want) in [(0., from), (0.25, (7.28, 7.35)), (0.5, elbow), (0.75, (7.35, 7.28)), (1., to)] {
        let drawn = w.drawn_delver_xy(w.seated(), alpha);
        same_place(drawn, want);
        assert!(!stops(drawn), "the picture meets stone at {drawn:?}, alpha {alpha}");
        cam.follow_at(&w, (drawn.0, drawn.1, 0.), None, View::default(), alpha, DT, false);
        same_place((cam.eye[0], cam.eye[1]), drawn);
    }
}

#[test]
fn the_eye_takes_the_accepted_legs_before_the_nearby_leaf_moves() {
    let mut setup = World::lab(5);
    setup.floor.rooms[0].biome = Biome::Timber;
    setup.floor.tall = true;
    setup.floor.ground.fill(0.);
    setup.floor.ceil.fill(5.);
    setup.lab_leaf(9., 7.);
    setup.floor.doors[0].barred = false;
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    let opening = 0.3;
    w.floor.doors[0].open = opening;
    let (cx, cy) = w.floor.doors[0].center();
    let (x, y, z) = (cx + 0.95, cy, 0.33);
    let p = &mut w.player;
    (p.x, p.y, p.z, p.px, p.py, p.pz, p.stood) = (x, y, z, x, y, z, (x, y));
    (p.vx, p.vy, p.vz) = (4., 3., -2.);
    w.step(&Input::default());

    let (end_x, end_y, end_z) = (w.player.x, w.player.y, w.player.z);
    let (dx, dy, dz) = (end_x - x, end_y - y, z - end_z);
    assert!(dx > 0. && dy > 0. && dz > 0., "the delver slides and falls: {dx}, {dy}, {dz}");
    let end_opening = w.floor.doors[0].open;
    assert!(end_opening > opening, "the leaf opens from {opening} to {end_opening}");
    let half_step = dx + dy + dz;
    let mut cam = Camera::default();
    for (alpha, want) in [
        (0., (x, y, z)),
        (dx * 0.25 / half_step, (x + dx * 0.5, y, z)),
        ((dx + dy * 0.5) * 0.5 / half_step, (end_x, y + dy * 0.5, z)),
        ((dx + dy + dz * 0.5) * 0.5 / half_step, (end_x, end_y, z - dz * 0.5)),
        (0.75, (end_x, end_y, end_z)),
    ] {
        let (drawn_x, drawn_y, height) = w.drawn_delver_at(0, alpha);
        same_place((drawn_x, drawn_y), (want.0, want.1));
        assert!((height.expect("the fall is tracked") - want.2).abs() < 1e-5, "the body height at {alpha} is {height:?}");
        cam.follow_at(&w, (drawn_x, drawn_y, 0.), height, View::default(), alpha, DT, false);
        same_place((cam.eye[0], cam.eye[1]), (want.0, want.1));
        assert!((cam.eye[2] - w.player.eyes() - want.2).abs() < 1e-5, "the eye height at {alpha} is {}", cam.eye[2]);
        let leaf = w.drawn_door_open(0, alpha);
        if alpha < 0.5 { assert_eq!(leaf, opening); }
        else { assert!(opening < leaf && leaf < end_opening); }
    }
}

#[test]
fn a_delver_taken_up_from_a_save_is_drawn_at_the_saved_place() {
    let mut w = World::new(7, Delver::ALL[0]);
    for _ in 0..8 { w.step(&Input { mx: 1., ..Input::default() }); }
    let (before, now) = ((w.player.px, w.player.py), (w.player.x, w.player.y));
    assert!((before.0 - now.0).hypot(before.1 - now.1) > 0.03, "the delver took a step before saving");
    same_place(w.drawn_delver_xy(0, 0.), before);

    let saved = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("the world reads back: {}", w.save_why_not()));
    for alpha in [0., 0.5, 1.] { same_place(saved.drawn_delver_xy(0, alpha), now); }
}
