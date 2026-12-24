//! What came off the walls lies at their feet, and is real as soon as somebody throws it about.

use gem_core::crumbs::{Crumbs, crumbles};
use gem_core::map::{Floor, Tile};
use gem_core::tuning::drifts::HAND;
use gem_core::tuning::wet::CELLS;
use gem_core::*;
use gem_matter::Stuff;
use gem_matter::bank::rests;

/// A floor whose walls are laid, stone by stone: what is off them lies below.
fn built(seed: u32, depth: u32) -> Floor { let mut f = Floor::generate(seed, depth, Default::default()); f.walls.plots = gem_core::bond::plots(&f); f }
fn floor(seed: u32) -> World { let mut w = World::lab_on(Floor::generate(seed, 1, Default::default())); w.mobs.clear(); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
/// All there is of it in the cells and in the air, in full cells.
fn all(w: &World, s: Stuff) -> f32 { w.pools.all_of(s) + w.grains.iter().filter(|g| g.stuff == s && g.worth <= 0.).count() as f32 * tuning::wet::DROP }
/// How much of it lies on a tile that nobody has touched.
fn untouched(w: &World, tile: u32) -> f32 { w.floor.crumbs.on(tile as usize).map_or(0., |s| { let mut n = 0.; for y in 0..CELLS { for x in 0..CELLS { n += [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|c| s.at(x + c.0, y + c.1)).sum::<f32>() / 4.; } } n }) }

#[test]
fn it_lies_at_the_foot_of_walls_and_nowhere_it_must_not() {
    let (mut most, mut tiles, mut cells, mut took) = (0, 0, 0, std::time::Duration::ZERO);
    let mut by = std::collections::BTreeMap::new();
    for seed in 1..25 { for depth in 1..4 {
        let f = built(seed, depth);
        let t = std::time::Instant::now();
        let c = Crumbs::of(&f);
        took += t.elapsed();
        cells += c.lie.iter().map(|s| (0..CELLS * CELLS).filter(|k| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|c| s.at(k % CELLS + c.0, k / CELLS + c.1)).sum::<f32>() / 4. >= tuning::heaps::LEAST).count()).sum::<usize>();
        assert!(c.lie.len() > 40, "seed {seed} depth {depth}: {}", c.lie.len());
        (most, tiles) = (most.max(c.lie.len()), tiles + c.lie.len());
        for s in &c.lie {
            let i = s.tile as usize;
            assert!(f.tiles[i] == Tile::Floor && f.door_at[i] < 0 && f.steps_in(i).is_none(), "seed {seed} at {i}");
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            assert!((-1..=1).any(|b| (-1..=1).any(|a| !f.tiles[((y + b) * f.w + x + a) as usize].open())), "seed {seed}: no wall by {x},{y}");
            // No steeper than it rests.
            for v in 0..=CELLS { for u in 0..CELLS { for (a, b) in [((u, v), (u + 1, v)), ((v, u), (v, u + 1))] { assert!((s.at(a.0, a.1) - s.at(b.0, b.1)).abs() * CELLS as f32 <= rests(s.of).unwrap(), "seed {seed} at {x},{y}"); } } }
            let high = (0..=CELLS).flat_map(|v| (0..=CELLS).map(move |u| (u, v))).map(|c| s.at(c.0, c.1)).fold(0., f32::max);
            assert!(high <= HAND);
            let k = by.entry(format!("{:?} {:?}", f.faced(i), s.of)).or_insert((0, 0.)); (k.0, k.1) = (k.0 + 1, k.1 + high);
        }
    } }
    for (k, (n, h)) in by { println!("{k}: {n} tiles, {:.3} high", h / n as f32); }
    println!("{most} tiles at most, {} on a floor; {:.1} cells to a tile; {:?} a floor", tiles / 72, cells as f32 / tiles as f32, took / 72);
}

#[test]
fn it_is_the_same_every_time_and_comes_out_of_a_save_as_it_was() {
    let mut w = floor(7);
    let lies = w.floor.crumbs.lie.clone();
    // A world of its own: chains are laid in a floor after it is drawn, and nothing lies over those.
    assert_eq!(lies, Crumbs::of(&floor(7).floor).lie);
    wait(&mut w, 1.);
    assert_eq!(lies, w.floor.crumbs.lie, "nobody has touched it");
    // Some of it is gone, and what is left is what a save has.
    let s = w.floor.crumbs.lie[0].tile as i32;
    w.lab_bomb((s % w.floor.w) as f32 + 0.5, (s / w.floor.w) as f32 + 0.5);
    wait(&mut w, 4.);
    assert!(w.floor.crumbs.lie.len() < lies.len());
    let r = World::save_unpack(&w.save_pack()).0.expect("it reads what it wrote");
    assert!(r.floor.crumbs.lie == w.floor.crumbs.lie && w.save_differs(&r).is_none(), "{:?}", w.save_differs(&r));
    assert!(crumbles(Stuff::Wood).is_none() && crumbles(Stuff::Stone) == Some(Stuff::Gravel) && crumbles(Stuff::Earth) == Some(Stuff::Earth));
}

#[test]
fn a_blast_throws_it_about_and_none_of_it_is_lost() {
    let mut thrown = 0;
    for seed in [2, 5, 7, 12, 23] {
        let mut w = floor(seed);
        // Where there is most of it.
        let s = *w.floor.crumbs.lie.iter().max_by(|a, b| untouched(&w, a.tile).total_cmp(&untouched(&w, b.tile))).unwrap();
        let (x, y) = ((s.tile as i32 % w.floor.w) as f32 + 0.5, (s.tile as i32 / w.floor.w) as f32 + 0.5);
        let sum = |w: &World| [Stuff::Gravel, Stuff::Earth].map(|k| all(w, k) + w.floor.crumbs.lie.iter().filter(|s| s.of == k).map(|s| untouched(w, s.tile)).sum::<f32>());
        let (was, tiles) = (sum(&w), w.floor.crumbs.lie.len());
        w.lab_bomb(x, y);
        for _ in 0..600 { w.player.lives = 9; w.step(&Input::default()); if w.floor.crumbs.lie.len() < tiles { break; } }
        assert!(w.floor.crumbs.on(s.tile as usize).is_none() && w.floor.crumbs.lie.len() < tiles, "seed {seed}: it lies as it lay");
        thrown += w.grains.iter().filter(|g| rests(g.stuff).is_some()).count();
        wait(&mut w, 4.);
        let is = sum(&w);
        println!("seed {seed}: {} tiles real, {was:?} was, {is:?} is, {} cells", tiles - w.floor.crumbs.lie.len(), w.pools.cells.len());
        for k in 0..2 { assert!((is[k] - was[k]).abs() < 0.3 + was[k] * 0.01, "seed {seed}: {was:?} was there, {is:?} is"); }
    }
    assert!(thrown > 10, "{thrown}");
}

#[test]
fn whoever_runs_through_it_kicks_it_on_and_whoever_walks_does_not() {
    for run in [false, true] {
        let mut kicked = 0;
        for seed in [2, 5, 7, 12, 23] {
            let mut w = floor(seed);
            let f = &w.floor;
            // Four tiles along a wall to the north, with something lying there.
            let Some(s) = f.crumbs.lie.iter().map(|s| s.tile as usize).find(|i| (0..5).all(|k| f.tiles[i + k] == Tile::Floor && !f.tiles[i + k - f.w as usize].open() && f.crumbs.on(i + k).is_some() && !f.things.iter().any(|t| f.idx(t.x, t.y) == i + k))) else { continue };
            let tiles = f.crumbs.lie.len();
            let (x, y) = ((s as i32 % f.w) as f32 + 0.5, (s as i32 / f.w) as f32 + 0.36);
            w.lab_stand(x, y);
            for _ in 0..(if run { 60 } else { 100 }) { w.player.lives = 9; w.step(&Input { mx: 1., sprint: run, ..Default::default() }); w.audit().unwrap(); }
            kicked += tiles - w.floor.crumbs.lie.len();
        }
        println!("run {run}: {kicked} tiles");
        assert_eq!(kicked > 0, run);
    }
}
