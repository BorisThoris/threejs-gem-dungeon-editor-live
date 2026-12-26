//! The rocks a cave is cut into, and what each of them does that no other does: asked of the walls of real caverns.

use gem_core::map::*;
use gem_core::*;
use gem_matter::{Stuff, bank};

fn go(w: &mut World, i: &Input, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(i); w.audit().unwrap(); } }
fn before(of: Stuff) -> (World, i32, i32) {
    let (w, x, y) = World::lab_rock(of).unwrap_or_else(|| panic!("no cave has a wall of {of:?}"));
    let wall = w.floor.faced((y * w.floor.w + x) as usize);
    let (a, b) = (x as f32 - 0.05, y as f32 + 0.5);
    let at = w.floor.shows_at(a, b, w.floor.ground_at(a, b) + 1., (-1, 0));
    println!("seed {} depth {} at {x},{y}: wall {wall:?}, at hand {at:?}", w.floor.seed, w.floor.depth);
    assert_eq!((wall, at), (of, of));
    (w, x, y)
}
fn blow(w: &mut World, pitch: f32) { let i = Input { aim: Some(0.), pitch, ..Default::default() }; w.player.ready_at = 0.; w.step(&Input { attack: true, ..i }); go(w, &i, 0.9); }
/// All the harm there is in the walls, in whole blocks. One tile's blocks reach into the next.
fn harm(w: &World) -> f32 { w.floor.walls.of.iter().flat_map(|b| &b.blocks).map(|b| 1. - b.sound()).sum() }
/// How many blocks the first blow goes into, and in how many one is through the tile.
fn digs(of: Stuff) -> (usize, u32) {
    let (mut w, x, y) = before(of);
    blow(&mut w, 0.);
    let hurt = w.floor.walls.of.iter().flat_map(|b| &b.blocks).filter(|b| b.sound() < 1.).count();
    assert!(hurt > 0, "{of:?}: the blow did not meet it");
    let mut n = 1;
    while !w.floor.tile(x as f32 + 0.5, y as f32 + 0.5).open() {
        n += 1;
        assert!(n < 300, "{of:?} never gives");
        (w.player.x, w.player.y) = (x as f32 - 0.6, y as f32 + [0.25, 0.5, 0.75][n as usize % 3]);
        blow(&mut w, 0.4 - (n / 3 % 5) as f32 * 0.3);
    }
    (hurt, n)
}

#[test]
fn a_pick_goes_through_sandstone_and_turns_on_granite() {
    let n = [Stuff::Sandstone, Stuff::Limestone, Stuff::Granite].map(|s| digs(s).1);
    println!("sandstone, limestone, granite: through in {n:?} blows");
    assert!(n[0] < n[1] && n[1] < n[2], "{n:?}");
    // What comes down as crumbs is sand.
    assert_eq!((bank::crumbles(Stuff::Sandstone), bank::turns(Stuff::Granite), bank::turns(Stuff::Limestone)), (Some(Stuff::Sand), true, false));
}

#[test]
fn slate_comes_away_in_sheets() {
    let (slate, stone) = (digs(Stuff::Slate), digs(Stuff::Limestone));
    println!("slate {slate:?}, limestone {stone:?}");
    assert!(slate.0 > stone.0, "a blow goes into {} stones of slate and {} of limestone", slate.0, stone.0);
}

#[test]
fn iron_on_flint_lights_what_lies_at_its_foot() {
    let lit = |of: Stuff, oil: bool| { let (mut w, x, y) = before(of); if oil { w.lab_pour(Stuff::Oil, x as f32 - 0.4, y as f32 + 0.5); } for k in 0..6 { blow(&mut w, if k == 0 { -0.395 } else { 0.2 - k as f32 * 0.1 }); if !w.fires.is_empty() { return true; } } false };
    assert_eq!((lit(Stuff::Flint, true), lit(Stuff::Flint, false), lit(Stuff::Limestone, true)), (true, false, false));
}

#[test]
fn bile_eats_limestone_from_below_and_not_granite() {
    let eaten = |of: Stuff, s: Stuff| {
        let (mut w, x, y) = before(of);
        w.player.x -= 1.;
        for k in 0..60 { if k % 5 == 0 { w.lab_pour(s, x as f32 - 0.3, y as f32 + 0.5); } go(&mut w, &Input::default(), 1.); }
        println!("{s:?} on {of:?}: {} blocks' worth is gone after a minute", harm(&w));
        harm(&w) > 0.5
    };
    assert_eq!((eaten(Stuff::Limestone, Stuff::Bile), eaten(Stuff::Granite, Stuff::Bile), eaten(Stuff::Limestone, Stuff::Water)), (true, false, false));
}

#[test]
fn bile_reaches_limestone_in_a_wall_of_other_rock() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    w.lab_blocks_out(7, 8, 9., 10.);
    let wall = w.floor.walls.of.iter_mut().find(|w| (w.x, w.y) == (7, 8)).unwrap();
    let b = wall.blocks.iter_mut().find(|b| b.from[0] == 7 * gem_core::bond::TILE as i16 && b.span().0 < gem_core::tuning::masonry::LAPS).unwrap();
    let key = b.key;
    b.of = Stuff::Limestone;
    assert!(!bank::eats(Stuff::Bile, wall.of));
    (w.player.x, w.player.y) = (4.5, 4.5);
    w.lab_pour(Stuff::Bile, 6.7, 8.5);
    go(&mut w, &Input::default(), 2.);
    let wall = w.floor.walls.at(7, 8).unwrap();
    assert!(wall.blocks.iter().any(|b| b.key == key && b.sound() < 1.), "the pool touches limestone below a resistant bed");
    assert!(wall.blocks.iter().filter(|b| b.of == Stuff::Stone).all(|b| b.sound() == 1.));
}

#[test]
fn fire_reaches_coal_in_a_wall_of_other_rock() {
    let mut f = World::lab_walls(1, Biome::Stone, 1).floor;
    f.depth = 2;
    f.soil = vec![land::Soil::Rock; f.tiles.len()];
    let mut w = World::lab_on(f);
    w.mobs.clear();
    w.building.weak.clear();
    (w.player.x, w.player.y) = (4.5, 4.5);
    assert!(w.wall_gives(7, 8) && w.floor.walls.at(7, 8).is_none());
    assert_eq!(w.floor.faced((8 * w.floor.w + 7) as usize), Stuff::Slate);
    w.lab_pour(Stuff::Oil, 6.7, 8.5);
    w.lab_light_only(6.7, 8.5);
    assert!(w.fires.iter().any(|f| (f.x, f.y) == (6, 8)), "oil at the foot of the wall catches");
    go(&mut w, &Input::default(), 2.);
    let wall = w.floor.walls.at(7, 8).expect("coal is within the reach of the fire");
    assert!(wall.blocks.iter().any(|b| b.of == Stuff::Coal && b.sound() < 1.), "the exposed coal burns");
    assert!(wall.blocks.iter().filter(|b| b.of == Stuff::Slate).all(|b| b.sound() == 1.));
}

/// Lime is burnt in no fire but that of coal, and that goes on when oil is long out.
#[test]
fn coal_burns_long_and_hot() {
    let burns = |of: Stuff| {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.player.x, w.player.y) = (3.5, 10.5);
        w.lab_pour(Stuff::Quicklime, 10.7, 6.5);
        w.lab_pour(Stuff::Water, 10.7, 6.5);
        // What was slaked is wet, and wet it bakes no hotter than water boils.
        go(&mut w, &Input::default(), 70.);
        let lime = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Lime).count();
        let had = lime(&w);
        assert!(had > 0, "no lime was slaked");
        // A half-tile of fuel burns for its full time. A few grains burn out before lime reaches baking heat.
        for _ in 0..12 { w.lab_pour(of, 9.5, 6.5); }
        w.lab_light_only(9.5, 6.5);
        assert!(!w.fires.is_empty(), "{of:?} does not catch");
        let mut t = 0;
        while !w.fires.is_empty() && t < 200 { go(&mut w, &Input::default(), 1.); t += 1; }
        println!("{of:?}: {t} s, lime {had} -> {}", lime(&w));
        (t, lime(&w) < had)
    };
    let (oil, coal) = (burns(Stuff::Oil), burns(Stuff::Coal));
    assert!(coal.0 > 2 * oil.0 && coal.0 < 200 && coal.1 && !oil.1, "{oil:?} {coal:?}");
}

/// Every rock the hill is made of is met in the caves of somebody's run.
#[test]
fn the_caves_of_a_run_are_cut_into_all_of_them() {
    let mut met = std::collections::BTreeMap::new();
    for (s, d) in gem_asked::among(0..12).flat_map(|s| (1..4).map(move |d| (s, d))) {
        let f = Floor::generate(s, d, Default::default());
        for i in 0..f.tiles.len() { if f.soil.get(i) == Some(&land::Soil::Rock) { *met.entry((d, format!("{:?}", f.faced(i)))).or_insert(0) += 1; } }
    }
    println!("{met:?}");
    assert!(met.keys().map(|k| &k.1).collect::<std::collections::BTreeSet<_>>().len() >= 4, "{met:?}");
}
