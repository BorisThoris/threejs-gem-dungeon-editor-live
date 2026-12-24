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
        let (up, down) = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand).fold((0., 0.), |a, c| { let p = w.pools.spot(c.at); if w.floor.ground_at(p.0, p.1) < -0.5 { (a.0, a.1 + c.deep) } else { (a.0 + c.deep, a.1) } });
        println!("from {from}: {up} above, {down} below");
        assert!(if falls { down > 0.5 && up > 0.5 } else { up == 0. && down > 1. }, "from {from}: {up} above, {down} below");
        balanced(&w, Stuff::Sand);
    }
}
