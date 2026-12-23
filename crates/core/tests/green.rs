//! What is rooted in the open: grass that is mown, trodden, burnt and comes again, and trees that come down whole.
use gem_core::green::{Sort, is_tree};
use gem_core::map::{SOLID, ThingKind};
use gem_core::sky::Weather;
use gem_core::state::*;
use gem_core::{World, data::Weapon};

const FAIR: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: 14. };
fn run(w: &mut World, secs: f32, i: Input) { for _ in 0..(secs * 60.) as u32 { w.step(&i); w.audit().unwrap(); } }
fn grass(w: &World) -> f32 { w.green.tufts.iter().map(|t| t.high).sum() }
/// A tree with the player two steps south of it, looking at it.
fn before_a_tree(seed: u32) -> (World, usize) {
    let mut w = World::lab_grove(seed, FAIR);
    let i = (0..w.floor.things.len()).find(|i| { let t = &w.floor.things[*i]; is_tree(t.kind) && t.y < 40. && gem_core::nav::clear(&w.floor, t.x, t.y + 0.8, t.x, t.y + 1.2, true) }).unwrap();
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    (w.player.x, w.player.y, w.player.face) = (x, y + 1.2, -std::f32::consts::FRAC_PI_2);
    (w, i)
}

#[test]
fn a_wood_stands_with_room_to_walk_in_it() {
    for seed in 0..6 {
        let w = World::lab_grove(seed, FAIR);
        let trees: Vec<_> = w.floor.things.iter().filter(|t| is_tree(t.kind)).collect();
        assert!((12..=64).contains(&trees.len()), "{} trees", trees.len());
        for (i, a) in trees.iter().enumerate() { for b in &trees[..i] { assert!((a.x - b.x).hypot(a.y - b.y) > 2.2); } }
        let n = |s| w.green.tufts.iter().filter(|t| t.sort == s).count();
        assert!(n(Sort::Grass) > 300 && n(Sort::Flowers) > 40 && n(Sort::Reed) > 5, "{} {} {}", n(Sort::Grass), n(Sort::Flowers), n(Sort::Reed));
        // Every open tile is walked to from where one stands.
        let far = w.floor.steps(w.floor.start);
        let shut = far.iter().enumerate().filter(|(i, d)| **d == u16::MAX && w.floor.tiles[*i] == gem_core::map::Tile::Floor && w.floor.flags[*i] & SOLID == 0).count();
        assert_eq!(shut, 0, "seed {seed}");
    }
}
#[test]
fn a_tree_takes_some_blows_and_then_falls_away_from_them_whole() {
    for (seed, blade) in [(1, true), (2, true), (3, false)] {
        let (mut w, i) = before_a_tree(seed);
        let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
        w.player.weapon = if blade { Weapon::ALL[0] } else { Weapon::ALL.into_iter().find(|k| k.info().balls > 0).unwrap() };
        w.player.charges = 99;
        let mut blows = 0;
        while w.floor.things[i].state == 0 && blows < 60 { w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() }); run(&mut w, 1.2, Input::default()); (w.player.x, w.player.y, w.player.face, w.player.charges) = (x, y + 1.2, -std::f32::consts::FRAC_PI_2, 99); blows += 1; }
        println!("{:?}: {blows} blows", w.player.weapon);
        assert!((3..=24).contains(&blows), "{blows} blows");
        assert!(w.floor.flags[w.floor.idx(x, y)] & SOLID != 0, "it still stands in the way");
        w.events.clear();
        run(&mut w, 2., Input::default());
        assert_eq!(w.floor.things[i].kind, ThingKind::Stump);
        assert!(w.floor.flags[w.floor.idx(x, y)] & SOLID == 0);
        let log = w.floor.things.iter().find(|t| t.kind == ThingKind::Log).expect("a log");
        assert!(log.y < y - 1., "it fell north");
        assert_eq!(w.player.lives, 9);
    }
}
#[test]
fn who_stands_under_it_is_hurt() {
    let (mut w, i) = before_a_tree(1);
    w.player.y += 0.6;
    w.lab_fell(i, std::f32::consts::FRAC_PI_2);
    run(&mut w, 2., Input::default());
    assert_eq!(w.player.lives, 8);
}
#[test]
fn grass_is_mown_and_trodden_and_grows_again() {
    let mut w = World::lab_glade(3, FAIR);
    let at = (0..w.green.tufts.len()).filter(|i| w.green.tufts[*i].high > 0.5 && w.green.tufts[*i + 1].high > 0.5 && w.green.tufts[*i - 1].high > 0.5).nth(3).unwrap();
    let (x, y) = ((at % w.floor.w as usize) as f32 + 0.5, (at / w.floor.w as usize) as f32 + 0.5);
    (w.player.x, w.player.y) = (x, y);
    let was = grass(&w);
    w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
    run(&mut w, 1., Input::default());
    let mown = grass(&w);
    assert!(mown < was - 0.8, "{was} to {mown}");
    // Up and down in the same place.
    for _ in 0..30 { for d in [1., -1.] { w.player.x += d; run(&mut w, 0.1, Input::default()); } }
    let path = w.tuft(x, y);
    assert!(path.worn > 0.5, "{path:?}");
    (w.player.x, w.player.y) = (4., 40.);
    run(&mut w, 560., Input::default());
    let again = w.tuft(x, y);
    assert!(again.worn < 0.05 && again.high > again.full * 0.9, "{again:?}");
}
#[test]
fn dry_grass_burns_with_the_wind_and_wet_grass_does_not() {
    let burnt = |seed, w: Weather, soaked: f32| { let mut g = World::lab_glade(seed, w); g.sky.soaked = soaked; (g.player.x, g.player.y) = (4., 40.); g.player.lives = 9; g.lab_light(22.5, 26.5); let mut most = 0; for _ in 0..60 { run(&mut g, 1., Input::default()); most = most.max(g.fires.len()); } (g.green.tufts.iter().filter(|t| t.burnt > 0.).count(), most) };
    let (mut calm, mut windy, mut wet) = (0, 0, 0);
    for seed in 0..6 {
        let (a, b, c) = (burnt(seed, FAIR, 0.), burnt(seed, Weather { wind: 6., ..FAIR }, 0.), burnt(seed, FAIR, 1.));
        println!("calm {a:?} windy {b:?} wet {c:?}");
        calm += a.0; windy += b.0; wet += c.0;
    }
    assert!(calm > 12 && windy > calm && wet <= 6, "{calm} {windy} {wet}");
    // A meadow does not all go at once, nor every time.
    assert!(calm < 6 * 400, "{calm}");
}
#[test]
fn a_tree_that_burns_leaves_a_black_stump_or_falls() {
    let (mut w, i) = before_a_tree(1);
    (w.player.x, w.player.y) = (22.5, 32.5);
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    w.lab_light(x, y);
    run(&mut w, 40., Input::default());
    assert_eq!(w.floor.things[i].kind, ThingKind::Stump);
}
#[test]
fn who_keeps_still_in_high_grass_is_hard_to_see() {
    let mut w = World::lab_glade(3, FAIR);
    let at = (0..w.green.tufts.len()).max_by(|a, b| w.green.tufts[*a].high.total_cmp(&w.green.tufts[*b].high)).unwrap();
    (w.player.x, w.player.y) = ((at % w.floor.w as usize) as f32 + 0.5, (at / w.floor.w as usize) as f32 + 0.5);
    assert!(w.green_hides(w.player.x, w.player.y) > 0.4);
    assert_eq!(w.green_hides(gem_core::glade::SHED.0, gem_core::glade::SHED.1), 0.);
}
#[test]
fn below_nothing_of_the_kind_grows() {
    let mut w = World::new(7, gem_core::data::Delver::ALL[0]);
    run(&mut w, 3., Input::default());
    assert!(w.green.tufts.is_empty() && !w.floor.things.iter().any(|t| gem_core::green::is_wood(t.kind)));
}
