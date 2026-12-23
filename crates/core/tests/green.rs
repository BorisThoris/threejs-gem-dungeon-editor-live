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
/// What is the biggest piece of a tree that lies about, and where its middle is.
fn trunk(w: &World) -> Option<(usize, f32, f32, f32)> { w.lost.iter().filter(|l| gem_matter::green::is_tree(l.figure)).map(|l| (l.body.left as usize, l.at.0, l.at.1, l.at.2)).max_by_key(|l| l.0) }
#[test]
fn a_thick_tree_takes_more_blows_than_a_slim_one() {
    let blows = |kind| {
        let mut w = World::lab_glade(1, FAIR);
        w.floor.add_thing(kind, 22.5, 26.5, 0).solid = true;
        let mut n = 0;
        while trunk(&w).is_none_or(|t| t.0 < 300) && n < 60 {
            (w.player.x, w.player.y, w.player.face, w.player.lives) = (22.5, 27.7, -std::f32::consts::FRAC_PI_2, 9);
            w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
            run(&mut w, 1.2, Input::default()); n += 1;
        }
        n
    };
    use gem_core::map::ThingKind::{Birch, Oak};
    let (oak, birch) = (blows(Oak), blows(Birch));
    println!("oak {oak}, birch {birch}");
    assert!((4..=12).contains(&oak) && (2..=6).contains(&birch), "oak {oak}, birch {birch}");
}
#[test]
fn a_tree_that_is_cut_goes_over_and_leaves_its_stump() {
    for (seed, blade) in [(1, true), (2, true), (3, false)] {
        let (mut w, i) = before_a_tree(seed);
        let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
        w.player.weapon = if blade { Weapon::ALL[0] } else { *Weapon::ALL.iter().find(|k| k.info().balls > 0).unwrap() };
        w.player.charges = 99;
        let mut blows = 0;
        while trunk(&w).is_none_or(|t| t.0 < 500) && blows < 60 {
            assert!(!w.floor.things[i].gone, "it stands until it goes over");
            w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
            run(&mut w, 1.2, Input::default());
            (w.player.x, w.player.y, w.player.face, w.player.charges) = (x, y + 1.2, -std::f32::consts::FRAC_PI_2, 99); blows += 1;
        }
        let whole = gem_matter::plan(gem_core::props::stance(&w.floor.things[i]).unwrap().0).slots.len();
        println!("{:?}: {blows} blows, {:?} of {whole}", w.player.weapon, trunk(&w));
        assert!((1..=24).contains(&blows), "{blows} blows");
        run(&mut w, 6., Input::default());
        let (n, tx, ty, h) = trunk(&w).expect("it lies there");
        println!("lies: {:?}", trunk(&w));
        assert!(ty < y - 0.5 && h < 1.2, "it fell away from the blow: {}, {} and {h} high", tx - x, ty - y);
        assert!(n > whole / 8, "{n} of {whole}");
        assert!(w.lost.iter().any(|l| gem_matter::green::is_tree(l.figure) && (l.at.0 - x).hypot(l.at.1 - y) < 0.4 && l.at.2 < 0.5) || !w.floor.things[i].gone, "its stump stands");
        // It goes with the blow, away from whoever struck it; a bough of an oak may still reach them.
        assert!(ty < y - 0.3 && w.player.lives >= 8, "{ty} from {y}, {} lives", w.player.lives);
    }
}
#[test]
fn a_slope_draws_a_falling_tree_down_it() {
    // The same tree cut the same way, on the level and with the ground rising to the east of it: which way its trunk lies.
    let falls = |rise: f32| {
        let (mut w, i) = before_a_tree(1);
        let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
        let up = w.floor.idx(x + 1., y);
        w.floor.ground[up] += rise;
        w.player.weapon = Weapon::ALL[0];
        for _ in 0..60 {
            if trunk(&w).is_some_and(|t| t.0 >= 500) { break; }
            w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
            run(&mut w, 1.2, Input::default());
            (w.player.x, w.player.y, w.player.face) = (x, y + 1.2, -std::f32::consts::FRAC_PI_2);
        }
        run(&mut w, 6., Input::default());
        let (_, tx, ty, _) = trunk(&w).expect("it lies there");
        println!("rise {rise}: {}, {}", tx - x, ty - y);
        (tx - x, ty - y)
    };
    let (flat, slope) = (falls(0.), falls(0.8));
    assert!(slope.0 < flat.0 - 0.3 && slope.0 < -0.3, "{flat:?}, {slope:?}");
}
#[test]
fn grass_is_higher_where_it_is_damp() {
    let w = World::lab_land(7);
    let mean = |lo: f32, hi: f32| { let all: Vec<f32> = w.green.tufts.iter().filter(|t| t.sort == Sort::Grass && (lo..hi).contains(&t.damp)).map(|t| t.full).collect(); assert!(all.len() > 30, "{} from {lo} to {hi}", all.len()); all.iter().sum::<f32>() / all.len() as f32 };
    let (dry, damp) = (mean(0., 0.3), mean(0.6, 1.1));
    println!("dry {dry:.2}, damp {damp:.2}");
    assert!(damp > dry + 0.15);
}
#[test]
fn who_stands_under_it_is_hurt() {
    let (mut w, i) = before_a_tree(1);
    w.player.y += 0.6;
    // Whoever has only just come is left alone for a moment.
    run(&mut w, 5., Input::default());
    w.lab_fell(i, std::f32::consts::FRAC_PI_2);
    run(&mut w, 4., Input::default());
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
    run(&mut w, 60., Input::default());
    println!("{:?} gone {} and {:?}", w.floor.things[i].kind, w.floor.things[i].gone, trunk(&w));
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

/// Whoever cuts at a bough has that bough, and the tree stands.
#[test]
fn a_bough_comes_off_by_itself() {
    let (mut w, i) = before_a_tree(1);
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    let mut first = None;
    for n in 0..40 {
        // High on it, where the first boughs leave the trunk.
        (w.player.x, w.player.y, w.player.lives) = (x, y + 1.2, 9);
        w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), pitch: 0.85, ..Default::default() });
        run(&mut w, 1.2, Input { pitch: 0.85, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
        if let Some(t) = trunk(&w) { first = Some((n + 1, t, w.floor.things[i].gone)); break; }
    }
    println!("first off: {first:?}, strain {}", w.prop(i).map_or(0., |p| p.strain));
    let (_, piece, gone) = first.expect("something came off it");
    assert!(piece.0 >= 40 && !gone, "{piece:?}");
}
