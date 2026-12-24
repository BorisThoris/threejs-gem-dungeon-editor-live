//! Sand lies as steeply as the water in it lets it, fills what it is poured into, and none of it is ever lost.

use gem_core::map::{Floor, Tile};
use gem_core::sands::full;
use gem_core::tuning::heaps::{HEAPS_MAX, UNITS};
use gem_core::tuning::wet::{CELLS, POOLS_MAX};
use gem_core::*;
use gem_matter::{Figure, Stuff};

fn bare() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
/// Of what heaps not one unit is over or short, and every cell has a whole number of them.
fn adds_up(w: &World, s: Stuff) {
    assert_eq!(w.pools.over(s), 0., "{s:?}");
    assert!(w.pools.cells.iter().filter(|c| c.stuff == s).all(|c| (c.deep * UNITS).fract() == 0.), "{s:?} in parts of a unit");
    assert!(w.pools.over(Stuff::Water).abs() < 0.05 + w.pools.owed(Stuff::Water) as f64 * 0.001, "{} of water over", w.pools.over(Stuff::Water));
}
fn top(w: &World) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand).map(|c| c.deep).fold(0., f32::max) }
fn heap(w: &mut World, pours: usize, x: f32, y: f32) { for _ in 0..pours { w.lab_pour(Stuff::Sand, x, y); wait(w, 0.5); } wait(w, 8.); }

#[test]
fn damp_sand_stands_steeper_than_dry_and_drowned_sand_lies_nearly_level() {
    let steep = |water: f32| {
        let mut w = bare();
        heap(&mut w, 4, 9.5, 6.5);
        // Water wells up all under it, and a drop of it is not a flood.
        if water > 0. { for at in w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand).map(|c| w.pools.spot(c.at)).collect::<Vec<_>>() { w.lab_spring(at.0, at.1, water); } }
        wait(&mut w, 10.);
        for _ in 0..4 { w.lab_pour(Stuff::Sand, 9.5, 6.5); wait(&mut w, 0.5); }
        wait(&mut w, 10.);
        adds_up(&w, Stuff::Sand);
        let on = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand);
        println!("{water} a second: {:.2} high on {} cells, {:.2} full, {} awake", top(&w), on.clone().count(), on.clone().map(full).sum::<f32>() / on.count() as f32, w.pools.awake());
        let beside = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1.1 / CELLS as f32;
        let on: Vec<_> = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand).map(|c| (w.pools.spot(c.at), c.deep)).collect();
        on.iter().flat_map(|a| on.iter().filter(|b| beside(a.0, b.0)).map(|b| (a.1 - b.1) * CELLS as f32)).fold(0., f32::max)
    };
    let (dry, damp, drowned) = (steep(0.), steep(0.003), steep(0.6));
    assert!(damp > dry * 1.2 && drowned < dry * 0.5, "dry {dry}, damp {damp}, drowned {drowned}");
}

#[test]
fn sand_that_goes_on_running_fills_a_room_up_to_its_roof() {
    let mut w = bare();
    let was = w.pools.cells.len();
    for k in 0..700 { w.lab_pour(Stuff::Sand, 9.5, 6.5); wait(&mut w, 0.1); if k % 100 == 0 { println!("{k}: {:.2} high, {} cells, {} awake", top(&w), w.pools.cells.len(), w.pools.awake()); } }
    wait(&mut w, 20.);
    println!("{:.2} high, {} cells, {} of it, {} awake", top(&w), w.pools.cells.len(), w.pools.all_of(Stuff::Sand), w.pools.awake());
    adds_up(&w, Stuff::Sand);
    assert!(top(&w) > 1.5 && w.pools.cells.len() > was + 400);
    for c in &w.pools.cells { let (x, y) = w.pools.spot(c.at); assert!(c.deep <= w.floor.ceil_at(x, y) - w.floor.bare_at(x, y) + 1e-3); }
}

/// What heaps takes no room from what runs.
#[test]
fn a_floor_full_of_sand_still_gets_wet() {
    let mut w = World::lab_on(Floor::generate(5, 2, Default::default()));
    w.mobs.clear();
    let open: Vec<(f32, f32)> = (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i] == Tile::Floor).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).collect();
    for (x, y) in &open { w.lab_pour(Stuff::Sand, *x, *y); w.lab_pour(Stuff::Sand, *x, *y); }
    let heaped = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand).count();
    println!("{heaped} cells of sand");
    assert!(heaped > POOLS_MAX && heaped <= HEAPS_MAX);
    let (x, y) = *open.last().unwrap();
    w.lab_pour(Stuff::Oil, x, y);
    assert!(w.pools.all_of(Stuff::Oil) > 5.9);
    w.audit().unwrap();
    adds_up(&w, Stuff::Sand);
    // Once it lies, it asks for nothing.
    wait(&mut w, 40.);
    adds_up(&w, Stuff::Sand);
    let lies = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand).map(|c| (c.at, c.deep.to_bits())).collect::<std::collections::BTreeMap<_, _>>();
    let was = lies(&w);
    println!("{} awake", w.pools.awake());
    wait(&mut w, 2.);
    let is = lies(&w);
    let moved: Vec<_> = was.iter().filter(|c| is.get(c.0) != Some(c.1)).map(|c| (w.pools.spot(*c.0), f32::from_bits(*c.1), is.get(c.0).map(|d| f32::from_bits(*d)))).collect();
    assert!(moved.is_empty() && was.len() == is.len(), "{} of them: {moved:?}", moved.len());
}

/// A pit three tiles wide and one deep, with sand in it up to a hand under its rim; and water that wells up all over its floor.
fn filled(w: &mut World) { w.lab_pit(8, 5, 3, 3, 1.); for _ in 0..5 { for (x, y) in [(8.8, 5.8), (10.2, 5.8), (8.8, 7.2), (10.2, 7.2)] { w.lab_pour(Stuff::Sand, x, y); } wait(w, 1.); } wait(w, 6.); }
fn wells(w: &mut World) { for k in 0..36 { w.lab_spring(8.25 + (k % 6) as f32 * 0.5, 5.25 + (k / 6) as f32 * 0.5, 0.3); } }

/// Nothing says so anywhere: water comes up under the sand in a pit, stands in it to its top, and nothing in it bears anything.
#[test]
fn sand_that_water_wells_up_in_is_quick() {
    let mut w = bare();
    filled(&mut w);
    assert_eq!(w.quick(9.5, 6.5), 0.);
    wells(&mut w);
    let mut after = None;
    for k in 0..60 { wait(&mut w, 1.); if w.quick(9.5, 6.5) > 0. { after = Some(k); break; } }
    println!("quick after {after:?} s, {:.2} deep, {:.2} of water", w.quick(9.5, 6.5), w.pools.all_of(Stuff::Water));
    assert!(after.is_some_and(|s| s >= 1) && w.quick(9.5, 6.5) > 0.4);
    adds_up(&w, Stuff::Sand);
}

/// Two pieces are laid on it while it still bears them. The stone goes down in it, and the wood stays where it is.
#[test]
fn a_stone_goes_down_in_quick_sand_and_wood_does_not() {
    let mut w = bare();
    filled(&mut w);
    let [stone, wood] = [(Figure::Plinth, 9.2), (Figure::Crate, 10.4)].map(|(f, x)| w.lab_piece(f, x, 6.5, 0.02));
    wait(&mut w, 6.);
    let high = |w: &World, id: u32| w.lost.iter().find(|l| l.id == id).map(|l| l.at.2 + w.floor.ground_at(l.at.0, l.at.1)).unwrap_or_else(|| panic!("{id} is there no more: {:?}", w.lost.iter().map(|l| (l.id, l.figure, l.at, l.t)).collect::<Vec<_>>()));
    let was = [stone, wood].map(|id| high(&w, id));
    wells(&mut w);
    let mut low = was[0];
    for k in 0..40 { wait(&mut w, 1.); let is = high(&w, stone); assert!(is < low + 0.05, "it came up again, from {low} to {is}"); low = low.min(is); if k % 5 == 0 { println!("{k}: stone at {:?}, {:.2}, wood {:.2}, quick {:.2}", w.lost.iter().find(|l| l.id == stone).map(|l| (l.at.0, l.at.1)).unwrap(), high(&w, stone), high(&w, wood), w.quick(9.5, 6.5)); } }
    let is = [stone, wood].map(|id| high(&w, id));
    assert!(was[0] - is[0] > 0.4 && was[1] - is[1] < 0.35, "{was:?} {is:?}");
    adds_up(&w, Stuff::Sand);
}

/// The water is between the lumps then, and not beside them.
#[test]
fn quicklime_boils_when_water_is_poured_on_it() {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (3.5, 10.5);
    for _ in 0..3 { w.lab_pour(Stuff::Quicklime, 9.5, 6.5); }
    wait(&mut w, 2.);
    let had = w.pools.all_of(Stuff::Quicklime);
    w.lab_pour(Stuff::Water, 9.5, 6.5);
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Quicklime && c.wet > 0.), "it went in");
    wait(&mut w, 6.);
    let left = w.pools.all_of(Stuff::Quicklime);
    println!("{had} of quicklime, {left} after it, {} of lime", w.pools.all_of(Stuff::Lime));
    assert!(left < had && w.pools.all_of(Stuff::Lime) > 0.);
    assert_eq!((w.pools.over(Stuff::Quicklime), w.pools.over(Stuff::Lime)), (0., 0.));
}
