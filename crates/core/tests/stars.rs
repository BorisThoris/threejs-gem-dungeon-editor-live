//! Falling stars: where they go, when one comes down, and what it is then.

use gem_core::stars::comes_down;
use gem_core::traces::Trace;
use gem_core::*;
use gem_matter::Figure;

const NIGHT: f64 = 12. / 24.;
/// So many days after a first noon, by the hour and not by the clock: nights go faster.
fn at(sky: &mut sky::Sky, days: f64) { sky.out = sky.out.max(0.); sky.wait_till(12.); sky.ahead += days.floor() * tuning::sky::DAY; sky.wait_till(((12. + days.fract() * 24.) % 24.) as f32); }
/// Up in the open, `days` after the first noon.
fn above(seed: u32, days: f64) -> World {
    let mut w = World::lab_land(seed);
    w.mobs.clear();
    at(&mut w.sky, days);
    w
}
/// In the yard, north of the ward: on the paving of the crossing stones nothing chars and nothing is spilt.
fn open_yard(w: &World) -> (f32, f32) { let at = (w.player.x + 3., w.player.y - 7.); assert!(!w.floor.courtyard_ward(at.0, at.1)); at }
fn star(w: &World) -> Option<&lost::Lost> { w.lost.iter().find(|l| l.figure == Figure::Fallen) }
fn hot(l: &lost::Lost) -> usize { l.body.skin.iter().filter(|s| s.held && s.heat > 120).count() }

#[test]
fn they_all_go_out_at_one_place() {
    let mut w = above(5, 0.33);
    let mut seen = vec![];
    for _ in 0..(tuning::sky::DAY * 0.4 * 60.) as usize {
        w.player.lives = 9;
        w.step(&Input::default());
        assert!(w.falling().len() <= tuning::stars::AT_ONCE);
        for f in w.falling().iter().filter(|f| !f.real) { if seen.last() != Some(&f.from) && !seen.contains(&f.from) { seen.push(f.from); } let e = w.empty_sky(); assert!((f.to.0 - e[0]).abs() < 1e-3 && (f.to.2 - e[2]).abs() < 1e-3); assert!((0. ..=1.).contains(&f.t)); }
    }
    println!("{} of them", seen.len());
    assert!(seen.len() >= 10, "{}", seen.len());
}

#[test]
fn it_comes_down_on_some_nights_and_not_on_the_first() {
    if !gem_asked::all("a share of 600 nights") { return; }
    let mut all = 0;
    for seed in 0..60 { assert!(!comes_down(seed, 1)); all += (2..12).filter(|n| comes_down(seed, *n)).count(); }
    assert!((120..280).contains(&all), "{all} in 600 nights");
}

#[test]
fn it_lies_there_hot_and_the_ground_is_black() {
    let mut w = above(5, NIGHT);
    let (x, y) = open_yard(&w);
    w.lab_star(x, y);
    for _ in 0..(tuning::stars::COMES * 60.) as usize + 8 { w.step(&Input::default()); }
    let l = star(&w).expect("it lies there");
    assert!(l.rests && (l.at.0 - x).abs() < 0.2);
    let was = hot(l);
    assert!(was > l.body.skin.len() / 2, "{was}");
    assert!(w.traces.at(Trace::Char, x, y) > 120, "{}", w.traces.at(Trace::Char, x, y));
    // Left alone it is cold after a while, whole, and nothing in it is brittle.
    let whole = l.body.left;
    for _ in 0..60 * 90 { w.player.lives = 9; w.step(&Input::default()); }
    let l = star(&w).expect("it stays");
    assert!(hot(l) == 0 && l.body.left == whole && l.body.skin.iter().all(|s| s.frail == 0), "{} hot", hot(l));
}

#[test]
fn water_makes_it_brittle() {
    let mut w = above(5, NIGHT);
    let (x, y) = open_yard(&w);
    w.lab_star(x, y);
    for _ in 0..(tuning::stars::COMES * 60.) as usize + 8 { w.step(&Input::default()); }
    for _ in 0..3 { w.lab_pour(gem_matter::Stuff::Water, x, y); for _ in 0..20 { w.step(&Input::default()); } }
    let l = star(&w).expect("it lies there yet");
    assert!(l.body.skin.iter().filter(|s| s.frail > 0).count() > l.body.skin.len() / 3);
}

#[test]
fn one_that_fell_while_nobody_looked_lies_there_cold() {
    let seed = (0..200).find(|s| comes_down(*s, 2) && !comes_down(*s, 3)).unwrap();
    let lay = |had: u32| {
        let mut w = World::lab_land(seed);
        w.sky = sky::Sky::new(seed);
        at(&mut w.sky, 2.02);
        w.stars.had = had;
        w.lab_land_again();
        w
    };
    let w = lay(0);
    assert!(hot(star(&w).expect("it is there")) == 0);
    assert!(star(&lay(2)).is_none(), "and once it was taken it is gone");
}
