//! Sunlight that something clear draws together warms what it falls on, and does nothing else.

use gem_core::sky::Weather;
use gem_core::*;
use gem_matter::{Figure, Stuff};

const FAIR: Weather = Weather { hour: 12.5, cloud: 0., rain: 0., snow: 0., mist: 0., wind: 0., warm: 14. };
/// A gem on the ground by the player's feet, at noon.
fn above(sky: Weather, f: Figure) -> (World, f32, f32) {
    let mut w = World::lab_land(5);
    w.mobs.clear();
    w.lab_laws();
    w.sky.fix(Some(sky));
    // Nothing runs or burns in the ward of the inn, so it lies on the other side of the yard.
    let (x, y) = (w.player.x - 2., w.player.y);
    for d in [0., 1.5] { assert!(!w.floor.courtyard_ward(x + d, y + d)); }
    w.lab_piece(f, x, y, 0.);
    for _ in 0..90 { w.step(&Input::default()); }
    (w, x, y)
}
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); } }
/// Seconds until something burns, if it does in that time.
fn burns(w: &mut World, most: f32) -> Option<f32> { let t = w.time; while w.time - t < most { w.step(&Input::default()); if !w.fires.is_empty() { return Some(w.time - t); } } None }

#[test]
fn what_is_clear_draws_the_sun_together_and_stone_does_not() {
    let (w, x, y) = above(FAIR, Figure::Gem);
    let b = w.gathered.beams.first().copied().expect("a beam");
    println!("{b:?}");
    assert!(b.down && b.much > 0.3 && (b.to.0 - x).hypot(b.to.1 - y) < 1.5);
    assert!(above(FAIR, Figure::Fallen).0.gathered.beams.is_empty(), "too little of it is clear");
    for sky in [Weather { hour: 0., ..FAIR }, Weather { cloud: 1., rain: 1., hour: 7., ..FAIR }] { let (w, ..) = above(sky, Figure::Gem); assert!(w.gathered.beams.iter().all(|b| b.much < 0.2), "{:?}", w.gathered.beams); }
    // Nor where there is no sky.
    let mut w = World::lab(5);
    w.lab_piece(Figure::Gem, 8.5, 7.5, 0.);
    wait(&mut w, 1.);
    assert!(w.gathered.beams.is_empty());
}

#[test]
fn outside_the_lab_there_is_no_such_law() {
    let mut w = World::lab_land(5);
    w.sky.fix(Some(FAIR));
    w.lab_piece(Figure::Gem, w.player.x + 2., w.player.y, 0.);
    wait(&mut w, 12.);
    assert!(w.gathered.beams.is_empty() && w.fires.is_empty());
}

#[test]
fn it_lights_oil_and_not_at_once() {
    let (mut w, ..) = above(FAIR, Figure::Gem);
    let b = w.gathered.beams[0].to;
    w.lab_pour(Stuff::Oil, b.0, b.1);
    let t = burns(&mut w, 40.).expect("it takes fire");
    println!("after {t:.1} s");
    assert!(t > tuning::gathered::SMOULDERS, "{t}");
}

#[test]
fn it_melts_ice() {
    let (mut w, ..) = above(Weather { warm: -6., ..FAIR }, Figure::Gem);
    let b = w.gathered.beams[0].to;
    w.lab_pour(Stuff::Ice, b.0, b.1);
    w.lab_pour(Stuff::Ice, b.0 + 1.5, b.1 + 1.5);
    wait(&mut w, 25.);
    let is = |x: f32, y: f32| w.pools.at(x, y).map(|p| p.0);
    assert_ne!(is(b.0, b.1), Some(Stuff::Ice), "in the spot it has gone");
    assert_eq!(is(b.0 + 1.5, b.1 + 1.5), Some(Stuff::Ice), "and beside it it lies");
}

/// The walk over the land, held against one that goes a hair at a time: under the open sky, over steps in the ground, over the
/// tops of walls and off the edge of the map.
#[test]
fn light_goes_over_the_land_as_a_slow_walk_does() {
    use gem_core::lightway::Meets;
    use gem_core::map::OPAQUE;
    use gem_matter::V;
    const HAIR: f32 = 0.004;
    let w = World::lab_land(5);
    let f = &w.floor;
    let mut r = gem_core::rng::Rng::new(12);
    let (mut met, mut odd) = ([0; 4], vec![]);
    for _ in 0..4000 {
        let (x, y) = (r.between(0.5, f.w as f32 - 0.5), r.between(0.5, f.h as f32 - 0.5));
        let i = f.idx(x, y);
        if f.flags[i] & OPAQUE != 0 { continue; }
        let from = V(x, y, f.ground[i] + r.between(0.2, 1.5));
        if from.2 > f.ceil[i] { continue; }
        let way = V(r.between(-1., 1.), r.between(-1., 1.), r.between(-0.7, 0.7)).norm();
        let slow = (1..(16. / HAIR) as i32).map(|k| from + way * (k as f32 * HAIR)).find_map(|p| {
            if p.0 < 0. || p.1 < 0. || p.0 >= f.w as f32 || p.1 >= f.h as f32 { return Some((p, Meets::Nothing)); }
            let i = f.idx(p.0, p.1);
            if f.flags[i] & OPAQUE != 0 { return (p.2 < f.ceil[i]).then_some((p, Meets::Wall)); }
            if p.2 < f.ground[i] { return Some((p, Meets::Ground)); }
            (f.ceil[i] < gem_core::land::SKY && p.2 > f.ceil[i]).then_some((p, Meets::Roof))
        }).unwrap_or((from + way * 16., Meets::Nothing));
        let l = w.light_goes(from, way, 16.);
        met[l.meets as usize] += 1;
        // The side of a step counts as a wall there and as ground here.
        let same = l.meets == slow.1 || l.meets == Meets::Wall && slow.1 == Meets::Ground;
        if !same || (l.end - slow.0).len() > 0.06 { odd.push((from, way, l, slow)); }
    }
    println!("nothing, ground, wall, roof: {met:?}; {} odd ones", odd.len());
    for o in odd.iter().take(6) { println!("{o:?}"); }
    assert!(met[0] > 50 && met[1] > 50 && met[2] > 50);
    // One that only just grazes a corner may go either way.
    assert!(odd.len() < 12, "{}", odd.len());
}
