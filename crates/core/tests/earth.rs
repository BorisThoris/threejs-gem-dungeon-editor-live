//! Earth against the yard: that one can walk up it, that it lies on the wall, and that it is in nobody's way.

use gem_core::land::*;
use gem_core::map::*;

fn ground(f: &Floor, x: i32, y: i32) -> f32 { f.ground[(y * f.w + x) as usize] }

#[test]
fn a_bank_can_be_walked_up() {
    let f = Floor::land(LAND);
    for y in 30..70 { println!("{y} {}", (38..78).map(|x| { let i = (y * f.w + x) as usize; if f.tiles[i].open() { format!("{:4}", (f.ground[i] * 100.).round()) } else { format!(" {:3}", (f.ceil[i] * 10.).round()) } }).collect::<String>()); }
    let mut d = f.clone();
    // As a wall that comes down leaves it: open, and as high as the yard.
    for c in CRACKED { let i = (c.1 * f.w + c.0) as usize; (d.tiles[i], d.flags[i], d.ground[i]) = (Tile::Floor, 0, YARD_H); }
    let d = d.steps(START);
    // The foot of the wall: covered to the south, the west and the north, most there; in the east as much as the dry stones hold.
    let south = |x| (YARD.1 + YARD.3..f.h).find(|&y| f.tiles[(y * f.w + x) as usize].open() && f.room_at[(y * f.w + x) as usize] != Spot::Yard as i16).unwrap();
    for (x, y, least) in [(51, south(51), 0.9), (53, south(53), 0.4), (45, 45, 0.3), (45, 56, 0.4), (62, 41, 1.2), (56, 36, 2.), (66, 45, 0.6), (67, 46, 0.6)] {
        assert!(ground(&f, x, y) - YARD_H >= least, "only {} at {x},{y}", ground(&f, x, y) - YARD_H);
        assert!(d[(y * f.w + x) as usize] < u16::MAX, "nobody gets to {x},{y}");
    }
}

#[test]
fn every_way_out_is_level() {
    let f = Floor::land(LAND);
    let (cracks, statue) = (CRACKED.map(|c| vec![(c.0 - 1, c.1), (c.0 - 2, c.1)]), (STATUE.0 as i32, STATUE.1 as i32));
    let store: Vec<_> = (56..=60).rev().map(|x| (x, STACKED[0].1 as i32 + 2)).collect();
    for way in cracks.into_iter().chain([vec![(statue.0 + 1, statue.1), (statue.0 + 2, statue.1)], store]) {
        let mut last = YARD_H;
        for (x, y) in way { assert!(f.tiles[(y * f.w + x) as usize].open(), "closed at {x},{y}"); let g = ground(&f, x, y); assert!((g - last).abs() <= SLOPE && (g - YARD_H).abs() < 0.45, "{last} to {g} at {x},{y}"); last = g; }
    }
}

/// From inside it is still a wall: nobody climbs what is higher than the hands reach. And its tops break within a tile, not from one to the next.
#[test]
fn the_yards_wall_is_worn_and_still_a_wall() {
    let f = Floor::land(LAND);
    let (mut rim, mut broken, mut all, mut twice, mut last) = (0, 0, 0, 0, None);
    for y in 40..60 { for x in 44..68 {
        if f.yard_wall(x, y) {
            rim += 1;
            assert!(f.rubble_top(x, y).is_some(), "uncapped at {x},{y}");
        }
        let Some(r) = f.rubble_top(x, y) else { continue };
        let t = f.ceil[(y * f.w + x) as usize] - YARD_H;
        assert!((t >= 1.5 || !f.yard_wall(x, y)) && r.iter().flatten().all(|h| *h >= 0.) && r.iter().flatten().any(|h| *h == 0.), "{t} at {x},{y}: {r:?}");
        all += 1;
        broken += (r.iter().flatten().any(|h| *h > 0.1)) as i32;
        twice += (last == Some(r)) as i32;
        last = Some(r);
    } }
    assert!(all > rim && rim > 0 && broken * 10 > all * 7 && twice < 3, "{broken} of {all} broken, {twice} like the one before");
    // Two thick on every side, and one at the cracked stones.
    for (x, y) in [(48, 56), (46, 45), (65, 45), (48, 42)] { assert!(f.yard_wall(x, y), "{x},{y}"); }
    for c in CRACKED { assert!(f.tiles[(c.1 * f.w + c.0 - 1) as usize].open() && f.tiles[(c.1 * f.w + c.0 + 1) as usize].open()); }
}

#[test]
fn the_wall_top_is_stone_and_keeps_a_missing_block() {
    let mut w = gem_core::World::lab_land(LAND);
    let mut yard = gem_core::bond::Yard::whole(&w.floor);
    for y in 40..60 { for x in 44..69 {
        let all = yard.reach(x, y);
        for cap in all.iter().filter(|s| gem_core::bond::is_cap(s.key)) {
            assert!(!all.iter().filter(|s| !gem_core::bond::is_cap(s.key)).any(|s| (0..3).all(|k| cap.from[k] < s.to[k] && s.from[k] < cap.to[k])), "the coping overlaps the wall at {x},{y}");
        }
    } }
    let (x, y) = (47, 48);
    let top = w.floor.ceil_at(x as f32 + 0.5, y as f32 + 0.5);
    let cap = w.floor.coping(x, y).unwrap();
    let (a, b) = (0..4).flat_map(|b| (0..4).map(move |a| (a, b))).find(|&(a, b)| cap[b][a].is_some_and(|(lo, hi)| hi - lo >= 0.125)).unwrap();
    let (lo, hi) = cap[b][a].unwrap();
    let at = [x as f32 + (a as f32 + 0.5) / 4., y as f32 + (b as f32 + 0.5) / 4., (lo + hi) / 2.];
    let slab = w.floor.stands_at(at).expect("a visible stone at the top of the wall").0;
    assert_eq!(slab.of, gem_matter::Stuff::Stone);
    assert!(!slab.id.ground());
    let box_ = w.floor.stands_in(at.map(|v| v - 0.015), at.map(|v| v + 0.015), true);
    assert_eq!(box_.at(at), Some(&slab));
    assert_eq!(gem_core::bond::Yard::whole(&w.floor).reach(x, y), gem_core::bond::stones(&w.floor, x, y));
    println!("coping over a wall at {top}: {at:?}");
    w.lab_block_out(at);
    for _ in 0..90 { w.step(&gem_core::Input::default()); }
    assert!(w.floor.stands_at(at).is_none());
    assert_eq!(w.floor.tile(at[0], at[1]), Tile::Wall);
    assert!(w.lost.iter().any(|b| b.figure == gem_matter::Figure::Block));
    let back = gem_core::World::save_unpack(&w.save_pack()).0.expect("the broken wall top is saved");
    assert!(back.floor.stands_at(at).is_none());
}

/// Whoever comes out by the statue looks over the bank and its stones at the lake.
#[test]
fn the_lake_is_seen_from_the_statues_way() {
    let f = Floor::land(LAND);
    let (from, to) = ((66.2, 52.5), (82., 46.));
    let eye = f.ground_at(from.0, from.1) + 1.35;
    for k in 1..60 {
        let t = k as f32 / 60.;
        let i = f.idx(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        let top = if f.tiles[i].open() { f.ground[i] } else { f.ceil[i] };
        assert!(top < eye + (-0.3 - eye) * t, "{top} in the way at {k}");
    }
}

/// Moss is where the sun is not.
#[test]
fn moss_stands_before_walls_that_look_north() {
    let w = gem_core::World::above(7, gem_core::Delver::ALL[0]);
    let count = |a: i32, b: i32, y: f32| (a * 8..b * 8).filter(|k| w.grown(*k as f32 / 8., y) > 0.).count();
    let (shade, sun) = (count(48, 59, 55.8) + count(46, 51, 41.8) + count(61, 66, 41.8), count(48, 51, 44.2) + count(61, 64, 44.2) + count(48, 55, 58.2));
    println!("moss: {shade} in the shade, {sun} in the sun");
    assert!(shade > 20 && sun == 0, "{shade}, {sun}");
}
