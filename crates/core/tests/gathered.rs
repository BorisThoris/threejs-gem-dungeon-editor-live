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
    let (x, y) = (w.player.x + 2., w.player.y);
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
