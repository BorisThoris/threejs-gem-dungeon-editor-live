//! What runs, runs down, and none of it is lost on the way.

use gem_core::flow::Why;
use gem_core::map::Tile;
use gem_core::*;
use gem_matter::Stuff;

/// The lab with a hollow two steps deep in the middle of it, where there is nothing to stand in the way.
fn sunk() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (3.5, 10.5);
    for y in 4..10 { for x in 7..13 { let i = w.floor.idx(x as f32, y as f32); let rim = (x - 7).min(12 - x).min(y - 4).min(9 - y); w.floor.ground[i] = -0.25 * (rim + 1).min(2) as f32; } }
    w
}
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn low(w: &World, s: Stuff) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == s || c.under.is_some_and(|u| u.0 == s)).filter(|c| { let p = w.pools.spot(c.at); w.floor.ground_at(p.0, p.1) < -0.4 }).map(|c| if c.stuff == s { c.deep } else { c.under.unwrap().1 }).sum() }
/// What there is of everything is what came, less what the books say has gone.
fn balanced(w: &World) {
    for s in Stuff::ALL { let (is, owed) = (w.pools.all_of(s), w.pools.owed(s)); assert!((is - owed).abs() < 0.02 + owed.abs() * 0.001, "{s:?}: {is} there, {owed} in the books"); }
}

#[test]
fn it_runs_to_the_bottom_and_settles() {
    let mut w = sunk();
    for _ in 0..4 { w.lab_pour(Stuff::Water, 5.5, 6.5); }
    assert_eq!(low(&w, Stuff::Water), 0.);
    wait(&mut w, 6.);
    let (all, down) = (w.pools.all_of(Stuff::Water), low(&w, Stuff::Water));
    assert!(down > all * 0.8, "{down} of {all} got there");
    wait(&mut w, 2.);
    assert_eq!(w.pools.awake(), w.pools.awake().min(20), "and there is hardly anything left to look at");
    balanced(&w);
    assert_eq!(w.pools.gone(Stuff::Water, Why::Lost), 0.);
}

#[test]
fn on_the_level_it_lies_as_it_was_poured() {
    let mut w = World::lab(5);
    w.lab_pour(Stuff::Oil, 9.5, 7.5);
    let mut was: Vec<u32> = w.pools.cells.iter().map(|c| c.at).collect();
    wait(&mut w, 3.);
    let mut is: Vec<u32> = w.pools.cells.iter().map(|c| c.at).collect();
    (was.sort_unstable(), is.sort_unstable());
    assert!(was == is && w.pools.awake() < 4);
}

#[test]
fn thick_stuff_takes_longer() {
    let after = |s: Stuff| { let mut w = sunk(); for _ in 0..4 { w.lab_pour(s, 5.5, 6.5); } wait(&mut w, 2.); low(&w, s) / w.pools.all_of(s) };
    let (water, oil, tallow) = (after(Stuff::Water), after(Stuff::Oil), after(Stuff::Tallow));
    assert!(water > oil && oil > tallow, "{water} {oil} {tallow}");
}

#[test]
fn oil_lies_on_water_and_burns_there() {
    let mut w = sunk();
    for _ in 0..10 { w.lab_pour(Stuff::Water, 9.5, 6.5); }
    let had = w.pools.cells.len();
    for _ in 0..2 { w.lab_pour(Stuff::Oil, 9.5, 6.5); }
    wait(&mut w, 2.);
    let on = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Oil && c.under.is_some_and(|u| u.0 == Stuff::Water)).count();
    assert!(on(&w) > 60, "{} cells of it, over {had} of water", on(&w));
    balanced(&w);
    let (oil, water) = (w.pools.all_of(Stuff::Oil), w.pools.all_of(Stuff::Water));
    w.lab_light(9.5, 6.5);
    wait(&mut w, 0.7);
    assert!(w.fires.iter().filter(|f| f.heat > 0.2).count() >= 3, "it burns on the water: {}", w.fires.len());
    wait(&mut w, 8.);
    assert!(w.pools.all_of(Stuff::Oil) < oil * 0.4 && w.pools.all_of(Stuff::Water) > water * 0.4, "and the water is still there");
    balanced(&w);
}

#[test]
fn bile_fouls_the_water_it_comes_to() {
    let mut w = World::lab(5);
    w.mobs.clear();
    for x in 0..8 { w.lab_pour(Stuff::Water, 7.5 + x as f32 * 0.5, 7.5); }
    for _ in 0..2 { w.lab_pour(Stuff::Bile, 7.5, 7.5); }
    wait(&mut w, 4.);
    let far = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Bile).map(|c| w.pools.spot(c.at).0).fold(0., f32::max);
    assert!(far > 9.5, "it got to {far}");
    balanced(&w);
}

/// Water on slag is a way over it, and slag goes round what has set.
#[test]
fn a_crust_bears_a_foot() {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (6.5, 7.5);
    for _ in 0..4 { w.lab_pour(Stuff::Slag, 9.5, 7.5); }
    for _ in 0..12 { w.lab_pour(Stuff::Water, 9.5, 7.5); }
    assert!(w.pools.at(9.5, 7.5).is_some_and(|p| p.0 == Stuff::Clinker), "{:?}", w.pools.at(9.5, 7.5));
    assert!(saw(&w, Ev::Quench));
    balanced(&w);
}

/// Everything at once, on slopes, on real floors: what is there is what the books say.
#[test]
fn nothing_goes_missing_on_any_floor() {
    for seed in 0..24 {
        let mut w = World::new(seed * 77 + 3, Delver::ALL[0]);
        w.mobs.clear();
        let at: Vec<(f32, f32)> = (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i] == Tile::Floor && w.floor.room_at[*i] >= 0).step_by(37).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).collect();
        for (k, p) in at.iter().enumerate() { let s = [Stuff::Water, Stuff::Oil, Stuff::Slag, Stuff::Bile, Stuff::Blood, Stuff::Water, Stuff::Tallow][k % 7]; w.lab_pour(s, p.0, p.1); if k % 3 == 0 { w.lab_pour(Stuff::Water, p.0, p.1); } }
        for k in 0..600 {
            (w.player.lives, w.player.safe_until) = (9, f32::MAX);
            w.step(&Input::default());
            if k % 60 == 0 { w.audit().unwrap(); balanced(&w); }
        }
        // And it never ran through what is shut.
        for d in w.floor.doors.iter().filter(|d| d.kind != gem_core::map::DoorKind::Door && d.open == 0.) { for (x, y) in d.tiles() { assert!(w.pools.on(x, y, |_| true) == 0.); } }
    }
}
