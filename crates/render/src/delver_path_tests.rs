//! The eye goes around the stone with the delver, even between steps.

use super::Camera;
use gem_core::map::{Floor, OPAQUE, SOLID, Tile};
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
        cam.follow_at(&w, (drawn.0, drawn.1, 0.), View::default(), alpha, DT, false);
        same_place((cam.eye[0], cam.eye[1]), drawn);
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
