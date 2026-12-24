//! What pours heaps up, slides where it is too steep, and none of it is lost.

use gem_core::map::Tile;
use gem_core::tuning::{heaps::HIGH, wet::CELLS};
use gem_core::*;
use gem_matter::{Stuff, bank::rests};

const HEAPS: [Stuff; 3] = [Stuff::Sand, Stuff::Gravel, Stuff::Earth];
fn bare() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn balanced(w: &World, s: Stuff) { let (is, owed) = (w.pools.all_of(s), w.pools.owed(s)); assert!((is - owed).abs() < 0.02 + owed * 0.001, "{s:?}: {is} there, {owed} in the books"); }
/// The steepest there is between two cells side by side that both have some, and how high and how wide the whole is, in tiles.
fn shape(w: &World, s: Stuff) -> (f32, f32, f32) {
    let on: Vec<_> = w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| (w.pools.spot(c.at), c.deep * HIGH)).collect();
    let beside = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1.1 / CELLS as f32;
    let steep = on.iter().flat_map(|a| on.iter().filter(|b| beside(a.0, b.0)).map(|b| (a.1 - b.1) * CELLS as f32)).fold(0., f32::max);
    let wide = on.iter().map(|a| a.0.0).fold(f32::MIN, f32::max) - on.iter().map(|a| a.0.0).fold(f32::MAX, f32::min);
    (steep, on.iter().map(|a| a.1).fold(0., f32::max), wide)
}

#[test]
fn a_heap_lies_as_steep_as_its_stuff_rests_and_no_steeper() {
    let mut high = vec![];
    for s in HEAPS {
        let mut w = bare();
        for _ in 0..2 { w.lab_pour(s, 9.5, 6.5); wait(&mut w, 1.); }
        wait(&mut w, 12.);
        let (steep, top, wide) = shape(&w, s);
        println!("{s:?}: {steep:.2} steep, {top:.2} high, {wide:.2} wide, {} awake, {:.1} of it", w.pools.awake(), w.pools.all_of(s));
        assert!(steep <= rests(s).unwrap() + 0.05 && steep > rests(s).unwrap() * 0.7, "{s:?} lies at {steep}");
        assert_eq!(w.pools.awake(), 0, "{s:?} comes to rest");
        balanced(&w, s);
        high.push(top);
    }
    assert!(high[0] < high[1] && high[1] < high[2], "sand lies flattest and earth steepest: {high:?}");
}

#[test]
fn a_heap_falls_over_the_edge_of_a_floor_and_does_not_climb_it() {
    for (from, falls) in [(8.8, true), (10.6, false)] {
        let mut w = bare();
        for y in 3..11 { for x in 9..14 { let i = w.floor.idx(x as f32 + 1., y as f32); if w.floor.tiles[i] == Tile::Floor { w.floor.ground[i] = -1.; } } }
        for _ in 0..4 { w.lab_pour(Stuff::Sand, from, 6.5); wait(&mut w, 1.); }
        wait(&mut w, 10.);
        let (up, down) = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand).fold((0., 0.), |a, c| { let p = w.pools.spot(c.at); if w.floor.bare_at(p.0, p.1) < -0.5 { (a.0, a.1 + c.deep) } else { (a.0 + c.deep, a.1) } });
        println!("from {from}: {up} above, {down} below");
        assert!(if falls { down > 0.5 && up > 0.5 } else { up == 0. && down > 1. }, "from {from}: {up} above, {down} below");
        balanced(&w, Stuff::Sand);
    }
}

/// Earth that gets wet at its foot runs out wide, and sand holds together.
#[test]
fn water_makes_earth_slump_and_not_sand() {
    let wide = |s: Stuff, wet: bool| {
        let mut w = bare();
        for _ in 0..2 { w.lab_pour(s, 9.5, 6.5); wait(&mut w, 1.); }
        wait(&mut w, 8.);
        for k in 0..12 { if wet { let a = k as f32 * 0.52; w.lab_pour(Stuff::Water, 9.5 + a.cos() * 1.3, 6.5 + a.sin() * 1.3); } wait(&mut w, 0.5); }
        wait(&mut w, 4.);
        balanced(&w, s);
        shape(&w, s).1
    };
    let (dry, wet) = (wide(Stuff::Earth, false), wide(Stuff::Earth, true));
    println!("earth {dry:.2} high dry and {wet:.2} wet");
    assert!(wet < dry * 0.85, "{dry} {wet}");
    let (dry, wet) = (wide(Stuff::Sand, false), wide(Stuff::Sand, true));
    assert!(wet > dry * 0.95, "{dry} {wet}");
}

#[test]
fn a_heap_on_a_fire_puts_it_out_without_steam_and_stays() {
    for s in HEAPS {
        let mut w = bare();
        w.lab_light(9.5, 6.5);
        wait(&mut w, 0.5);
        assert_eq!(w.fires.len(), 1);
        w.lab_pour(s, 9.5, 6.5);
        wait(&mut w, 1.);
        assert!(w.fires.iter().all(|f| f.fuel <= 0.), "{s:?}: {:?}", w.fires);
        balanced(&w, s);
        assert!(w.pools.all_of(s) > 5.9);
    }
}

/// Whoever walks over one gets over it, and out of it again.
#[test]
fn nobody_is_held_by_a_heap() {
    let mut w = bare();
    for _ in 0..5 { w.lab_pour(Stuff::Earth, 9.5, 6.5); wait(&mut w, 1.); }
    (w.player.x, w.player.y) = (9.5, 9.);
    for _ in 0..150 { w.player.lives = 9; w.step(&Input { my: -1., aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() }); }
    assert!(w.player.y < 4.5, "at {}", w.player.y);
}

/// Nothing says so anywhere: the fire makes the hole, the barrel runs out of it, and what runs out lies on the fire.
#[test]
fn a_barrel_of_sand_that_burns_puts_the_fire_out() {
    let mut w = bare();
    let i = w.floor.things.iter().position(|t| t.kind == map::ThingKind::Barrel).expect("a barrel in the lab");
    w.floor.things[i].n = props::barrel_of(Stuff::Sand);
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    let mut out = 0.;
    for _ in 0..40 { if w.pools.all_of(Stuff::Sand) < 1. { w.lab_light(x, y); } wait(&mut w, 0.5); out = w.pools.all_of(Stuff::Sand); }
    println!("{out} of sand, {} fires", w.fires.len());
    assert!(out > 20. && w.pools.on(x as i32, y as i32, |s| s == Stuff::Sand) > 3. && w.fires.iter().all(|f| f.fuel <= 0.));
    balanced(&w, Stuff::Sand);
}

#[test]
fn the_yard_has_its_heaps_and_they_lie_still() {
    let mut w = World::above(3, Delver::ALL[0]);
    for (s, _, _, much) in land::HEAPS { assert!((w.pools.all_of(s) - much).abs() < 0.1, "{s:?} {}", w.pools.all_of(s)); }
    wait(&mut w, 15.);
    for (s, _, _, much) in land::HEAPS { println!("{s:?} {:?}", shape(&w, s)); assert!((w.pools.all_of(s) - much).abs() < 0.2, "{s:?} {}", w.pools.all_of(s)); }
    assert_eq!(w.pools.awake(), 0);
}

/// What a hand can be laid on is there for everybody: feet go up it, a line stops in it, and over it one sees.
#[test]
fn a_heap_bears_feet_and_stops_what_flies_into_it() {
    let mut w = bare();
    w.floor.tall = true;
    for _ in 0..5 { w.lab_pour(Stuff::Earth, 9.5, 6.5); wait(&mut w, 1.); }
    wait(&mut w, 8.);
    let g = w.floor.bare_at(9.5, 6.5);
    let top = w.floor.ground_at(9.5, 6.5) - g;
    assert!(top > 0.4 && (top - w.heaped(9.5, 6.5)).abs() < 0.15, "{top} high, and {} of it there", w.heaped(9.5, 6.5));
    let line = |z: f32| nav::sees(&w.floor, (9.5, 9.8, g + z), (9.5, 3.8, g + z), false);
    assert!(!line(top * 0.6) && line(top + 0.1), "{top} high");
    assert!(nav::flight(&w.floor, (9.5, 9.8, g + top * 0.6), -std::f32::consts::FRAC_PI_2, 0., 6.) < 3.4);
    (w.player.x, w.player.y) = (9.5, 9.5);
    let mut high = 0f32;
    for _ in 0..150 { w.player.lives = 9; w.step(&Input { my: -1., aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() }); assert!((w.player.z - w.floor.ground_at(w.player.x, w.player.y)).abs() < 0.3); high = high.max(w.player.z - g); }
    assert!(high > top * 0.8 && w.player.y < 5., "up to {high} of {top}, at {}", w.player.y);
}
