//! How things get to the player's ears: by the ways there are, and by what stands in them.

use gem_audio::held::Hum;
use gem_audio::{Ears, listen};
use gem_core::map::{Biome, DoorKind, OPAQUE};
use gem_core::{Delver, LightKind, View, World, tuning::DT};

fn ears(w: &World) -> Ears { let mut e = Ears::default(); listen(w, View::default(), &mut e, DT); e }

#[test]
fn a_shut_door_dulls_what_is_behind_it_and_the_doorway_is_where_it_comes_from() {
    let mut w = World::lab_door(3, Biome::Timber);
    let me = (w.player.x, w.player.y);
    let far = |c: (f32, f32)| (c.0 - me.0).hypot(c.1 - me.1);
    let k = (0..w.floor.doors.len()).filter(|k| w.floor.doors[*k].kind == DoorKind::Door).min_by(|a, b| far(w.floor.doors[*a].center()).total_cmp(&far(w.floor.doors[*b].center()))).unwrap();
    // As far behind it as the player is before it.
    let c = w.floor.doors[k].center();
    let there = (c.0 * 2. - me.0, c.1 * 2. - me.1);
    let shut = ears(&w).hear(&w.floor, there.0, there.1, 7.);
    let tiles: Vec<_> = w.floor.doors[k].tiles().collect();
    for (x, y) in tiles { let i = (y * w.floor.w + x) as usize; w.floor.flags[i] &= !OPAQUE; }
    w.floor.doors[k].open = 1.;
    let open = ears(&w).hear(&w.floor, there.0, there.1, 7.);
    assert!(shut.gain < open.gain * 0.9 && shut.cut < open.cut * 0.6, "shut {shut:?}, open {open:?}");
}

/// What goes on sounding comes by the same way as a single noise, and silence lends it nothing.
#[test]
fn a_fire_behind_a_shut_door_is_as_dull_as_any_noise_there() {
    let mut w = World::lab_door(3, Biome::Timber);
    let me = (w.player.x, w.player.y);
    let far = |c: (f32, f32)| (c.0 - me.0).hypot(c.1 - me.1);
    let c = w.floor.doors.iter().filter(|d| d.kind == DoorKind::Door).map(|d| d.center()).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap();
    let mut lamp = *w.lights.first().unwrap();
    (lamp.kind, lamp.x, lamp.y) = (LightKind::Brazier, c.0 * 2. - me.0, c.1 * 2. - me.1);
    w.lights = vec![lamp];
    let mut e = Ears::default();
    let fire = listen(&w, View::default(), &mut e, DT).held[Hum::Fire as usize];
    let one = e.hear(&w.floor, lamp.x, lamp.y, 2.6);
    assert!(fire.gain > 0. && one.cut < 6000. && fire.cut <= one.cut, "{fire:?} {one:?}");
}

/// A pillar that is struck, a wall that is hollow: no sound goes into them, and yet they are heard.
#[test]
fn what_is_in_a_wall_is_heard_from_beside_it() {
    let (mut many, mut faint) = (0, 0);
    for seed in 1..=6 {
        let w = World::new(seed, Delver::ALL[0]);
        let (f, e) = (&w.floor, ears(&w));
        for y in 1..f.h - 1 { for x in 1..f.w - 1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = (px - w.player.x).hypot(py - w.player.y);
            let beside = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().filter(|o| f.tile(px + o.0, py + o.1).open()).map(|o| e.hear(f, px + o.0, py + o.1, 7.).gain).fold(0., f32::max);
            if d > 8. || f.tile(px, py).open() || beside < 0.2 { continue; }
            many += 1;
            faint += (e.hear(f, px, py, 7.).gain < beside * 0.4) as u32;
        } }
    }
    // Between two specks there is a place here and there that is seen through a gap and not reached straight.
    assert!(many > 20 && faint * 50 <= many, "{faint} of {many}");
}

/// The player's own noises are not late, and what is far is.
#[test]
fn what_is_far_takes_its_time() {
    let w = World::new(1, Delver::ALL[0]);
    let e = ears(&w);
    assert!(e.hear(&w.floor, w.player.x, w.player.y, 7.).late < 0.005);
    let late = w.floor.rooms.iter().map(|r| e.hear(&w.floor, r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2., 24.).late).fold(0., f32::max);
    assert!((0.05..0.6).contains(&late), "{late}");
}
