//! Earth against the yard: that one can walk up it, that it lies on the wall, and that it is in nobody's way.

use gem_core::earth::*;
use gem_core::land::*;
use gem_core::map::*;

fn ground(f: &Floor, x: i32, y: i32) -> f32 { f.ground[(y * f.w + x) as usize] }

#[test]
fn a_bank_can_be_walked_up() {
    let f = Floor::land(LAND);
    for y in 30..70 { println!("{y} {}", (38..78).map(|x| { let i = (y * f.w + x) as usize; if f.tiles[i].open() { format!("{:4}", (f.ground[i] * 100.).round()) } else { format!(" {:3}", (f.ceil[i] * 10.).round()) } }).collect::<String>()); }
    let mut d = f.clone();
    for c in CRACKED { let i = (c.1 * f.w + c.0) as usize; (d.tiles[i], d.flags[i]) = (Tile::Floor, 0); }
    let d = d.steps(START);
    // The foot of the wall: covered on every side, most to the north. In the north-east there is nothing to speak of: the lake is nine tiles off, and no slope one can walk goes higher in that, and to be got to on foot.
    for (x, y, least) in [(51, 58, 0.9), (53, 58, 0.4), (46, 45, 0.4), (46, 55, 0.4), (65, 56, 0.4), (62, 42, 1.2), (56, 36, 2.)] {
        assert!(ground(&f, x, y) - YARD_H >= least, "only {} at {x},{y}", ground(&f, x, y) - YARD_H);
        assert!(d[(y * f.w + x) as usize] < u16::MAX, "nobody gets to {x},{y}");
    }
}

#[test]
fn every_way_out_is_level() {
    let f = Floor::land(LAND);
    let (cracks, statue) = (CRACKED.map(|c| vec![(c.0 - 1, c.1), (c.0 - 2, c.1)]), (STATUE.0 as i32, STATUE.1 as i32));
    let store = vec![(58, 60), (57, 60), (56, 60)];
    for way in cracks.into_iter().chain([vec![(statue.0 + 1, statue.1), (statue.0 + 2, statue.1)], store]) {
        let mut last = YARD_H;
        for (x, y) in way { let g = ground(&f, x, y); assert!((g - last).abs() <= SLOPE && (g - YARD_H).abs() < 0.45, "{last} to {g} at {x},{y}"); last = g; }
    }
}

/// From inside it is still a wall: nobody climbs what is higher than the hands reach.
#[test]
fn the_yards_wall_is_worn_and_still_a_wall() {
    let f = Floor::land(LAND);
    let (x0, y0, w, h) = YARD;
    let mut tops = std::collections::BTreeSet::new();
    for x in x0 - 1..=x0 + w { let i = ((y0 + h) * f.w + x) as usize; if !f.tiles[i].open() { let t = f.ceil[i] - YARD_H; assert!(t >= 1.5, "{t} at {x}"); tops.insert((t * 100.) as i32); } }
    assert!(tops.len() >= 5, "{tops:?}");
}
