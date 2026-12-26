//! Water that runs without end finds its own way, and what follows from where it is.
use gem_core::land::SKY;
use gem_core::map::*;
use gem_core::stream::{Reach, course};
use gem_core::{Input, World};
use gem_matter::Stuff;

fn wait(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); } }
fn tile(f: &Floor, r: &Reach) -> (i32, i32) { (r.at as i32 % f.w, r.at as i32 / f.w) }

#[test]
fn it_only_ever_goes_down_and_gets_out() {
    for seed in 0..5 {
        let w = World::lab_falls(seed);
        let (f, s) = (&w.floor, &w.streams);
        assert!(s.reaches.len() > 20 && s.falls.len() == 2, "{} reaches, {} falls", s.reaches.len(), s.falls.len());
        for (k, r) in s.reaches.iter().enumerate() {
            assert!(r.z > r.bed, "{r:?}");
            // Whoever follows it comes to the end of it.
            let (mut at, mut n) = (k, 0);
            while let Some(to) = s.reaches[at].to { assert!(s.reaches[to as usize].z <= s.reaches[at].z + 1e-4, "uphill at {:?}", tile(f, &s.reaches[at])); at = to as usize; n += 1; assert!(n < 500, "it goes round"); }
            let (x, y) = tile(f, &s.reaches[at]);
            assert!([(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| f.tiles[((y + d.1) * f.w + x + d.0) as usize] == Tile::Void), "ends at {x},{y}");
        }
        for l in &s.falls { assert!(l.drop() > 3. && s.deep(f, l.lands().0, l.lands().1) > 0., "{l:?} lands on dry ground"); }
    }
}

#[test]
fn it_keeps_no_cell_awake_and_is_the_same_every_time() {
    let mut w = World::lab_falls(1);
    let (before, rev) = (w.streams.reaches.clone(), w.streams.rev);
    wait(&mut w, 5.);
    assert_eq!((w.pools.cells.len(), w.pools.awake(), w.streams.rev), (0, 0, rev));
    assert_eq!(w.streams.reaches, before);
    assert_eq!(World::lab_falls(1).streams.reaches, before);
}

#[test]
fn a_dam_across_the_brook_sends_it_elsewhere_and_without_it_it_comes_back() {
    let mut w = World::lab_falls(1);
    let before = w.streams.reaches.clone();
    let r = *before.iter().filter(|r| !r.pool && !r.top).nth(4).unwrap();
    let (x, y) = tile(&w.floor, &r);
    let i = w.floor.add_thing(ThingKind::Crate, x as f32 + 0.5, y as f32 + 0.5, 0).id;
    wait(&mut w, 1.);
    assert_ne!(w.streams.reaches, before);
    assert!(w.streams.deep(&w.floor, x as f32 + 0.5, y as f32 + 0.5) == 0. || w.streams.reaches.iter().any(|r| r.pool && r.z > before.iter().filter(|r| r.pool).map(|r| r.z).fold(0., f32::max)));
    w.floor.things[i].gone = true;
    wait(&mut w, 1.);
    assert_eq!(w.streams.reaches, before);
}

#[test]
fn a_hollow_without_a_way_out_is_filled_to_no_more_than_its_rim() {
    let mut f = World::lab(1).floor;
    f.ground.fill(0.);
    for (x, y) in [(8, 6), (9, 6), (8, 7), (9, 7), (10, 7)] { let i = (y * f.w + x) as usize; f.ground[i] = -0.5; }
    let c = course(&f, &gem_core::stream::Spring { x: 8, y: 6, wide: 1, high: None, deep: gem_core::tuning::stream::STANDS }, &vec![0.; f.tiles.len()]);
    assert!(c.len() <= gem_core::tuning::stream::POOL && c.iter().all(|r| r.z <= gem_core::tuning::stream::STANDS + 1e-3));
    assert!(f.ceil.iter().all(|c| *c < SKY));
}

#[test]
fn a_course_at_its_search_limit_ends_on_a_reach_that_exists() {
    use gem_core::stream::Spring;
    use gem_core::tuning::stream::{LONGEST, STANDS};

    let mut f = Floor::lab(1);
    (f.w, f.h) = (LONGEST as i32 + 4, 3);
    let w = f.w as usize;
    f.tiles = vec![Tile::Wall; 3 * w];
    f.tiles[w + 1..2 * w - 1].fill(Tile::Floor);
    f.ground = (0..3 * w).map(|i| -(i as i32 % f.w) as f32 * 0.25).collect();
    let reaches = course(&f, &Spring { x: 1, y: 1, wide: 1, high: None, deep: STANDS }, &vec![0.; f.tiles.len()]);
    assert_eq!(reaches.len(), LONGEST);
    for (i, r) in reaches.iter().enumerate() {
        assert_eq!(r.at as usize, w + i + 1);
        assert_eq!(r.to, (i + 1 < reaches.len()).then_some(i as u32 + 1));
    }
    assert_eq!(reaches.last().unwrap().dir, (0., 0.));
}

#[test]
fn whoever_stands_behind_the_fall_is_not_seen_from_the_bank() {
    let w = World::lab_falls(1);
    let inside = (12.5, 9.);
    assert!(gem_core::nav::clear(&w.floor, inside.0, inside.1, 12.5, 16.5, false), "nothing solid is in the way");
    assert!(w.veiled(inside.0, inside.1, 12.5, 16.5) && w.veiled(13.4, 16.5, 13.4, 9.2));
    assert!(!w.veiled(9.5, 16.5, 11.5, 11.) && !w.veiled(12.5, 16.5, 12.5, 12.), "and in front of it one is");
    // One gets there and back: from the bank into the hollow without a step on anything solid.
    let steps = w.floor.steps((12.5, 18.5));
    assert!(steps[w.floor.idx(inside.0, inside.1)] < 40);
}

#[test]
fn it_is_water_to_whoever_steps_in() {
    let mut w = World::lab_falls(1);
    assert!(w.wades(12.5, 12.5) && !w.wades(12.5, 18.5));
    assert!(w.stream_deep(12.5, 12.5) > 0.4 && w.stream_deep(12.5, 18.5) == 0.);
    w.lab_pour(Stuff::Ice, 12.5, 12.5);
    wait(&mut w, 0.1);
    assert!(!w.wades(12.5, 12.5), "what lies on it bears a foot");
}

/// Below, it comes out of a wall and finds the pool of that room; and the floor keeps every promise it made without it.
#[test]
fn some_floors_below_have_a_brook_that_gets_to_its_pool() {
    let (mut n, mut wet, mut long) = (0, 0, vec![]);
    // This pool needs a channel shallower than the full cut to keep its bank walkable.
    const SHALLOW_BANK: u32 = 4;
    for seed in std::iter::once(SHALLOW_BANK).chain(gem_asked::seeds(40).filter(|&seed| seed != SHALLOW_BANK)) {
        let f = Floor::generate(seed, 1 + seed % 3, Options::default());
        f.audit().unwrap();
        wet += f.tiles.contains(&Tile::Water) as i32;
        let Some(s) = f.springs.first() else {
            assert_ne!(seed, SHALLOW_BANK, "the shallow bank can carry a brook");
            continue;
        };
        n += 1;
        let w = World::lab_on(f.clone());
        let (first, last) = (w.streams.reaches[0], w.streams.reaches.last().unwrap());
        assert!(first.top && w.streams.falls.len() == 1 && w.streams.falls[0].drop() > 1.8, "seed {seed}: {:?}", w.streams.falls);
        assert_eq!(tile(&f, &first), (s.x, s.y));
        let (x, y) = tile(&f, last);
        assert!([(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| f.tiles[((y + d.1) * f.w + x + d.0) as usize] == Tile::Water), "seed {seed} ends at {x},{y}");
        assert!(w.streams.arrives(&f) > 0.);
        long.push((seed, s.x, s.y, w.streams.reaches.len()));
    }
    if gem_asked::all("how many there are of all the seeds") { assert!((4..=36).contains(&n), "{n} of 40, {wet} have standing water: {long:?}"); }
    println!("{long:?}");
}

/// Over the dungeon it springs on the crag, falls past the hollow, and gets to the lake; and the path goes over it on stones.
#[test]
fn the_stream_on_the_land_falls_and_gets_to_the_lake() {
    let mut w = World::above(7, gem_core::Delver::ALL[0]);
    let f = w.floor.clone();
    let far = w.streams.falls.iter().map(|l| l.drop()).fold(0., f32::max);
    assert!(far > 12., "it falls {far}: {:?}", w.streams.falls);
    assert!(w.streams.arrives(&f) > 0.1, "{} gets there", w.streams.arrives(&f));
    let ends: Vec<_> = w.streams.reaches.iter().filter(|r| r.to.is_none()).map(|r| tile(&f, r)).collect();
    println!("{} tiles, to {ends:?}; pool of {}", w.streams.reaches.len(), w.streams.reaches.iter().filter(|r| r.pool).count());
    // It is one stream, not a flood.
    assert!((150..420).contains(&w.streams.reaches.len()), "{}", w.streams.reaches.len());
    let path: Vec<_> = w.streams.reaches.iter().filter(|r| !r.top && f.soil[r.at as usize] == gem_core::land::Soil::Path).map(|r| tile(&f, r)).collect();
    assert!(!path.is_empty(), "no path goes through it");
    for &(x, y) in &path {
        let dry = (0..16).filter(|k| !w.wades(x as f32 + (k % 4) as f32 * 0.25 + 0.125, y as f32 + (k / 4) as f32 * 0.25 + 0.125)).count();
        assert_eq!(dry, 6, "at {x},{y}");
    }
    println!("stones at {path:?}");
    // Nothing that grew stands in it.
    for t in w.floor.things.iter().filter(|t| gem_core::green::is_wood(t.kind)) { assert!(w.stream_deep(t.x, t.y) == 0., "{:?} in the water at {},{}", t.kind, t.x, t.y); }
    // From the bank before it nobody sees who stands behind the fall.
    let great = w.streams.falls.iter().filter(|l| l.drop() > 12.).count();
    assert!(great >= 8, "it is {great} broad");
    for from in [(77., 20.), (77., 22.), (76.5, 24.5)] { assert!(w.veiled(77.5, 13.6, from.0, from.1), "seen from {from:?}"); }
    // Stones are no dam: it goes on as before, now and when it has been looked at again.
    wait(&mut w, 2.);
    assert!(w.streams.arrives(&w.floor) > 0.1);
}
