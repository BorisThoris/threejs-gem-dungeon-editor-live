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
    assert!(w.pools.awake() <= 20, "and there is hardly anything left to look at: {}", w.pools.awake());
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
    was.sort_unstable();
    is.sort_unstable();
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
    // He stands on it for two seconds and is none the worse; on slag nobody has cooled he is.
    let burns = |w: &mut World| { (w.player.x, w.player.y, w.player.lives, w.player.safe_until) = (9.5, 7.5, 9, 0.); for _ in 0..120 { (w.player.x, w.player.y) = (9.5, 7.5); w.step(&Input::default()); } 9 - w.player.lives };
    assert_eq!(burns(&mut w), 0, "{:?}", w.pools.at(9.5, 7.5));
    let mut hot = World::lab(5);
    hot.mobs.clear();
    for _ in 0..4 { hot.lab_pour(Stuff::Slag, 9.5, 7.5); }
    assert!(burns(&mut hot) > 0);
}

/// However little of the one meets the other, and whatever lies over them: as much crust is there as was spent of either.
#[test]
fn slag_and_water_are_spent_only_where_a_crust_comes_of_it() {
    for (first, then) in [(Stuff::Water, Stuff::Slag), (Stuff::Slag, Stuff::Water)] { for over in [None, Some(Stuff::Oil)] { for much in [0.02, 0.2, 3.] {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_pour(first, 9.5, 7.5);
        if let Some(s) = over { w.lab_pour(s, 9.5, 7.5); }
        w.lab_strew(then, 9.5, 7.5, much);
        let (slag, water, crust) = (w.pools.gone(Stuff::Slag, Why::Set), w.pools.gone(Stuff::Water, Why::Set), w.pools.all_of(Stuff::Clinker));
        let what = format!("{much} of {then:?} on {first:?} under {over:?}: {slag} and {water} spent, {crust} of crust");
        assert!((slag - water).abs() < 1e-3 && (slag - crust).abs() < 1e-3, "{what}");
        assert!(over.is_some() || much < 0.1 || crust > 0.1, "{what}");
        w.audit().unwrap();
        balanced(&w);
    } } }
}

/// What is left of the deeper of them is under the crust, and so is what lay over or under the one that is spent.
#[test]
fn a_crust_lies_over_what_is_left_under_it() {
    let at = |w: &World| { let (x, y) = (9.6, 7.6); let c = w.pools.cells.iter().find(|c| { let p = w.pools.spot(c.at); (p.0 - x).abs() < 0.125 && (p.1 - y).abs() < 0.125 }).expect("something lies there"); (c.stuff, c.under.map(|u| u.0)) };
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_pour(Stuff::Water, 9.6, 7.6);
    let mut oily = w.clone();
    w.lab_strew(Stuff::Slag, 9.6, 7.6, 0.2);
    assert_eq!(at(&w), (Stuff::Clinker, Some(Stuff::Water)));
    oily.lab_pour(Stuff::Oil, 9.6, 7.6);
    assert_eq!(at(&oily), (Stuff::Oil, Some(Stuff::Water)));
    oily.lab_strew(Stuff::Slag, 9.6, 7.6, 3.);
    assert_eq!(at(&oily), (Stuff::Clinker, Some(Stuff::Oil)));
    for w in [&w, &oily] { w.audit().unwrap(); balanced(w); }
}

/// Everything at once, on slopes, on real floors: what is there is what the books say.
#[test]
fn nothing_goes_missing_on_any_floor() {
    for seed in gem_asked::seeds(24) {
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

/// Along a flood goes what floats on it and what lies loose and is light; what is heavy stays where it is.
#[test]
fn a_flood_carries_oil_and_ash_and_leaves_iron() {
    let mut w = sunk();
    let lay = |w: &mut World, s: Stuff| for k in 0..40 { let mut g = w.grain_for_tools(s); (g.x, g.y, g.h, g.vx, g.vy, g.vh, g.mind) = (6.1 + (k % 8) as f32 * 0.1, 6.1 + (k / 8) as f32 * 0.15, 0.1, 0., 0., 0., ether::Mind::Fly); w.grains.push(g); };
    for s in [Stuff::Ash, Stuff::Wood, Stuff::Iron] { lay(&mut w, s); }
    wait(&mut w, 1.);
    let east = |w: &World, s: Stuff| { let g: Vec<f32> = w.grains.iter().filter(|g| g.stuff == s && g.mind == ether::Mind::Lie).map(|g| g.x).collect(); g.iter().sum::<f32>() / g.len() as f32 };
    let was = [Stuff::Ash, Stuff::Wood, Stuff::Iron].map(|s| east(&w, s));
    w.lab_pour(Stuff::Oil, 6.5, 6.5);
    for _ in 0..8 { w.lab_pour(Stuff::Water, 5.5, 6.5); wait(&mut w, 0.5); }
    wait(&mut w, 2.);
    let is = [Stuff::Ash, Stuff::Wood, Stuff::Iron].map(|s| east(&w, s));
    println!("from {was:?} to {is:?}; {} of {} oil low", low(&w, Stuff::Oil), w.pools.all_of(Stuff::Oil));
    assert!(is[0] > was[0] + 0.8 && is[1] > was[1] + 0.8, "{was:?} {is:?}");
    assert!((is[2] - was[2]).abs() < 0.05, "iron stays: {was:?} {is:?}");
    assert!(low(&w, Stuff::Oil) > w.pools.all_of(Stuff::Oil) * 0.5);
    balanced(&w);
}

/// A shot of ether into the shallow end finds who stands in the deep, once water joins the two, and through oil on top of it.
#[test]
fn a_charge_runs_down_a_flood() {
    let shot = |flood: bool| {
        let mut w = sunk();
        if flood { for _ in 0..12 { w.lab_pour(Stuff::Water, 5.5, 6.5); wait(&mut w, 0.25); } w.lab_pour(Stuff::Oil, 9.5, 6.5); wait(&mut w, 1.); }
        let id = w.lab_guard(9.5, 6.5, true);
        let hold = |w: &mut World| for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = (9.5, 6.5); };
        // Down at the floor in front of him, from the dry, with no powder.
        (w.player.x, w.player.y, w.player.charges, w.player.ether) = (5.5, 9.0, 0, 90.);
        w.equip(Weapon::Pistol);
        let hp = w.mobs[0].hp;
        let north = Some(-std::f32::consts::FRAC_PI_2);
        for _ in 0..60 { hold(&mut w); w.step(&Input { aim: north, ..Default::default() }); }
        for k in 0..40 { hold(&mut w); w.step(&Input { aim: north, pitch: -0.42, attack: k == 0, ..Default::default() }); w.audit().unwrap(); }
        (saw(&w, Ev::Arc), w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp))
    };
    assert_eq!(shot(true), (true, true));
    assert_eq!(shot(false), (false, false), "and not without it");
}

/// A run of slag one cell wide is stepped over, wherever on it the foot comes down; a broad one is not.
#[test]
fn a_narrow_run_of_slag_is_stepped_over() {
    let hurt = |wide: i32| {
        let mut w = World::lab(5);
        w.mobs.clear();
        for i in 0..wide { for j in 0..16 {
            let spot = (5.125 + i as f32 * 0.25, 5.125 + j as f32 * 0.25);
            w.lab_paint(Some(Stuff::Slag), 0.05, false, &tries::Aim { eye: gem_matter::V(5., 5., 1.), dir: gem_matter::V(0., 0., -1.), spot, room: Some(spot) }).unwrap();
        } }
        assert_eq!(w.pools.cells.len() as i32, wide * 16);
        let mut lost = 0;
        for k in 0..90 { let p = &mut w.player; (p.x, p.y, p.lives, p.safe_until) = (5.125 + (wide / 2) as f32 * 0.25, 6. + k as f32 / 60., 9, 0.); w.step(&Input { aim: Some(0.), ..Default::default() }); lost += 9 - w.player.lives; }
        assert!(w.pools.at(5.125, 7.).is_some_and(|c| c.1 > 0.6), "still hot");
        lost
    };
    assert_eq!(hurt(1), 0);
    assert!(hurt(6) > 0);
}
