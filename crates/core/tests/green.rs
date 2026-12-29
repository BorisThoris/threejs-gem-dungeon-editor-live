//! What is rooted in the open: grass that is mown, trodden, burnt and comes again, and trees that come down whole.
use gem_core::green::{Sort, is_tree};
use gem_core::map::{SOLID, ThingKind};
use gem_core::sky::Weather;
use gem_core::state::*;
use gem_core::{World, data::Weapon};

const FAIR: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: 14. };
fn run(w: &mut World, secs: f32, i: Input) { for _ in 0..(secs * 60.) as u32 { w.step(&i); w.audit().unwrap(); } }
fn grass(w: &World) -> f32 { (0..w.floor.h).flat_map(|y| (0..w.floor.w).map(move |x| (x, y))).map(|(x, y)| w.tuft(x as f32 + 0.5, y as f32 + 0.5).high).sum() }
/// A tree with the player two steps south of it, looking at it, and as much open ground behind it as asked: by more rock it would lean on that.
/// The ground a step to each side is open for as far as is asked at the least, for a tree does not come down in a straight line.
fn before_a_tree(seed: u32, room: std::ops::Range<i32>) -> (World, usize) {
    let mut w = World::lab_grove(seed, FAIR);
    let i = (0..w.floor.things.len()).find(|i| { let t = &w.floor.things[*i]; is_tree(t.kind) && t.y < 40. && room.contains(&(1..9).take_while(|k| w.floor.tile(t.x, t.y - *k as f32).open()).fold(0, |a, _| a + 1)) && (1..=room.start).all(|k| [-1., 1.].iter().all(|side| w.floor.tile(t.x + side, t.y - k as f32).open())) && gem_core::nav::clear(&w.floor, t.x, t.y + 0.8, t.x, t.y + 1.2, true) }).unwrap();
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    (w.player.x, w.player.y, w.player.face) = (x, y + 1.2, -std::f32::consts::FRAC_PI_2);
    (w, i)
}

#[test]
fn a_wood_stands_with_room_to_walk_in_it() {
    for seed in gem_asked::seeds(6) {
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
fn is_tree_piece(l: &gem_core::lost::Lost) -> bool { gem_matter::green::is_tree(l.figure) }
fn trunk(w: &World) -> Option<(usize, f32, f32, f32)> { w.lost.iter().filter(|l| gem_matter::green::is_tree(l.figure)).map(|l| (l.body.left as usize, l.at.0, l.at.1, l.at.2)).max_by_key(|l| l.0) }
/// With rock a few steps behind it a tree has nowhere to lie: it leans there, most of it in one piece.
#[test]
fn a_tree_felled_against_the_rock_leans_on_it() {
    let (mut w, i) = before_a_tree(4, 1..4);
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    w.lab_fell(i, -std::f32::consts::FRAC_PI_2);
    let whole = trunk(&w).expect("it goes over").0;
    // What trembles is given eight seconds, from when it broke off.
    run(&mut w, 14., Input::default());
    let (n, tx, ty, h) = trunk(&w).unwrap();
    println!("{n} of {whole}, {:.1} {:.1}, {h:.2} high", tx - x, ty - y);
    assert!(n * 2 > whole && h > 1.5 && ty < y, "{n} of {whole}, {h} high");
    assert!(w.lost.iter().filter(|l| is_tree_piece(l)).all(|l| l.rests), "all of it has come to rest");
}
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
        let (mut w, i) = before_a_tree(seed, 6..9);
        let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
        w.player.weapon = if blade { Weapon::ALL[0] } else { *Weapon::ALL.iter().find(|k| k.info().balls > 0).unwrap() };
        w.player.charges = gem_core::tuning::CHARGES_MAX;
        let mut blows = 0;
        while trunk(&w).is_none_or(|t| t.0 < 500) && blows < 60 {
            assert!(!w.floor.things[i].gone, "it stands until it goes over");
            w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
            run(&mut w, 1.2, Input::default());
            (w.player.x, w.player.y, w.player.face, w.player.charges) = (x, y + 1.2, -std::f32::consts::FRAC_PI_2, gem_core::tuning::CHARGES_MAX); blows += 1;
        }
        let whole = gem_matter::plan(gem_core::props::stance(&w.floor.things[i]).unwrap().0).slots.len();
        println!("{:?}: {blows} blows, {:?} of {whole}", w.player.weapon, trunk(&w));
        assert!((1..=24).contains(&blows), "{blows} blows");
        run(&mut w, 6., Input::default());
        let (n, tx, ty, h) = trunk(&w).expect("it lies there");
        println!("lies: {:?}", trunk(&w));
        assert!(ty < y - 0.5 && h < 1.2, "it fell away from the blow: {}, {} and {h} high", tx - x, ty - y);
        assert!(n > whole / 4, "{n} of {whole}");
        assert!(w.lost.iter().any(|l| gem_matter::green::is_tree(l.figure) && (l.at.0 - x).hypot(l.at.1 - y) < 0.4 && l.at.2 < 0.7) || !w.floor.things[i].gone, "its stump stands");
        // It goes with the blow, away from whoever struck it; a bough of an oak may still reach them.
        assert!(ty < y - 0.3 && w.player.lives >= 8, "{ty} from {y}, {} lives", w.player.lives);
    }
}
#[test]
fn a_slope_draws_a_falling_tree_down_it() {
    // The same tree cut the same way, on the level and with the ground rising to the east of it: which way its trunk lies.
    let falls = |rise: f32| {
        let (mut w, i) = before_a_tree(1, 0..9);
        let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
        let up = w.floor.idx(x + 1., y);
        w.floor.ground[up] += rise;
        w.player.weapon = Weapon::ALL[0];
        // At one height of the trunk, whatever height the eyes are at.
        let pitch = ((1.25 - gem_core::tuning::EYE_H) / 1.2).atan();
        for _ in 0..60 {
            if trunk(&w).is_some_and(|t| t.0 >= 500) { break; }
            w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), pitch, ..Default::default() });
            run(&mut w, 1.2, Input { pitch, ..Default::default() });
            (w.player.x, w.player.y, w.player.face) = (x, y + 1.2, -std::f32::consts::FRAC_PI_2);
        }
        run(&mut w, 6., Input::default());
        let (_, tx, ty, _) = trunk(&w).expect("it lies there");
        println!("rise {rise}: {}, {}", tx - x, ty - y);
        (tx - x, ty - y)
    };
    let (flat, slope) = (falls(0.), falls(0.8));
    // Which way it lies, not how far off: that is up to which of its boughs broke.
    let west = |p: (f32, f32)| -p.0 / p.0.hypot(p.1);
    assert!(west(slope) > west(flat) + 0.05 && slope.0 < -0.3, "{flat:?}, {slope:?}");
}
#[test]
fn no_tree_hides_the_stream_or_the_first_look_at_the_lake() {
    for seed in [1, 7, 61] {
        let w = World::lab_land(seed);
        let grown: Vec<_> = w.floor.things.iter().filter(|t| gem_core::green::is_tree(t.kind) || t.kind == ThingKind::Bush).map(|t| (t.x, t.y)).collect();
        assert!(grown.len() > 40, "{}", grown.len());
        for (x, y) in grown {
            assert!((x - 77.).hypot(y - 18.5) >= 5. && !((65. ..77.).contains(&x) && (49. ..56.).contains(&y)), "seed {seed}: {x} {y}");
            assert!(gem_core::country::STREAM.iter().all(|p| (p.0 - x).hypot(p.1 - y) >= 2.), "seed {seed}: {x} {y}");
        }
    }
}
#[test]
fn a_meadow_in_midwinter_is_low_and_pale_but_not_over_warm_ground() {
    let mut w = World::lab_glade(3, FAIR);
    let was = grass(&w);
    w.sky_warms(22.5, 26.5, 3.);
    w.lab_year(3.2);
    run(&mut w, 60., Input::default());
    assert!(w.green_fresh(10.5, 26.5) < 0.2 && w.green_fresh(22.5, 26.5) > 0.8 && grass(&w) < was * 0.8, "{} {} {was} to {}", w.green_fresh(10.5, 26.5), w.green_fresh(22.5, 26.5), grass(&w));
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
    let (mut w, i) = before_a_tree(1, 0..9);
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
    if !gem_asked::all("sums over 18 fires") { return; }
    let burnt = |seed, w: Weather, soaked: f32| { let mut g = World::lab_glade(seed, w); g.sky.soaked = soaked; (g.player.x, g.player.y) = (4., 40.); g.player.lives = 9; g.lab_light(22.5, 26.5); let mut most = 0; for _ in 0..60 { run(&mut g, 1., Input::default()); most = most.max(g.fires.len()); } (g.green.tufts.iter().filter(|t| t.burnt > 0.).count(), most) };
    let (mut calm, mut windy, mut wet) = (0, 0, 0);
    // How far one fire gets is luck; what wind does to it shows over many.
    for seed in 0..18 {
        let (a, b, c) = (burnt(seed, FAIR, 0.), burnt(seed, Weather { wind: 6., ..FAIR }, 0.), burnt(seed, FAIR, 1.));
        println!("calm {a:?} windy {b:?} wet {c:?}");
        calm += a.0; windy += b.0; wet += c.0;
    }
    assert!(calm > 36 && windy > calm && wet <= 18, "{calm} {windy} {wet}");
    // A meadow does not all go at once, nor every time.
    assert!(calm < 18 * 400, "{calm}");
}
#[test]
fn a_tree_that_burns_leaves_a_black_stump_or_falls() {
    let (mut w, i) = before_a_tree(1, 0..9);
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
    let mut came = 0;
    for seed in 1..=3 {
        let (mut w, i) = before_a_tree(seed, 0..9);
        let (f, face) = gem_core::props::stance(&w.floor.things[i]).unwrap();
        let (x, y, p) = (w.floor.things[i].x, w.floor.things[i].y, gem_matter::plan(f));
        // A place on the lowest thick bough, half a tile out from the trunk.
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let Some((bx, by, bz)) = p.slots.iter().filter(|s| s.part != 0 && !s.thin).map(|s| parts[s.part as usize].put(s.at)).filter(|q| (0.3..0.6).contains(&q.0.hypot(q.1)) && q.2 > 1.).min_by(|a, b| a.2.total_cmp(&b.2)).map(|q| (x + q.0 * face.cos() - q.1 * face.sin(), y + q.0 * face.sin() + q.1 * face.cos(), q.2)) else { continue };
        let out = (by - y).atan2(bx - x) + 1.2;
        let at = (bx + out.cos() * 0.9, by + out.sin() * 0.9);
        let aim = Input { aim: Some((by - at.1).atan2(bx - at.0)), pitch: ((bz - gem_core::tuning::EYE_H) / 0.9).atan(), ..Default::default() };
        for n in 0..12 {
            (w.player.x, w.player.y, w.player.lives) = (at.0, at.1, 9);
            w.step(&Input { attack: true, ..aim });
            run(&mut w, 1.2, aim);
            let Some(t) = trunk(&w) else { continue };
            println!("{f:?}: bough at {:.1} {:.1} {bz:.1}: {} grains off after {} blows, gone {}", bx - x, by - y, t.0, n + 1, w.floor.things[i].gone);
            assert!(!w.floor.things[i].gone, "the tree stands");
            came += 1;
            break;
        }
    }
    assert!(came >= 2, "{came} of three");
}
/// Whatever grows, once it is cut through it lies on the ground, not on the tips of its boughs, and most of its trunk is one
/// piece.
#[test]
fn every_tree_comes_down() {
    use gem_core::map::ThingKind::{Birch, Oak, Pine};
    let mut fine = true;
    for kind in [Birch, Oak, Pine] {
        let mut w = World::lab_glade(1, FAIR);
        let i = w.floor.add_thing(kind, 22.5, 26.5, 0).id;
        w.floor.things[i].solid = true;
        (w.player.x, w.player.y) = (30.5, 30.5);
        w.step(&Input::default());
        w.lab_fell(i, -std::f32::consts::FRAC_PI_2);
        // How much of the trunk proper is in one piece, boughs and leaves left out.
        let log = |w: &World| w.lost.iter().filter(|l| gem_matter::green::is_tree(l.figure)).map(|l| { let p = gem_matter::plan(l.figure); (l.body.skin.iter().zip(&p.slots).filter(|(k, s)| k.held && s.part == 0 && !s.thin).count(), l.at) }).max_by_key(|l| l.0);
        let whole = log(&w).map_or(0, |t| t.0);
        let (mut worst, mut when) = (0f64, 0);
        for k in 0..480 {
            let from = std::time::Instant::now();
            w.step(&Input::default());
            let ms = from.elapsed().as_secs_f64() * 1000.;
            if ms > worst { (worst, when) = (ms, k); }
        }
        let (left, at) = log(&w).expect("it lies there");
        let n = w.lost.iter().filter(|l| gem_matter::green::is_tree(l.figure)).count();
        let high = at.2 - w.floor.ground_at(at.0, at.1);
        println!("{kind:?}: {whole} of trunk go over, {left} lie in one piece among {n}, at {:.1} {:.1}, {high:.2} high; worst step {worst:.2} ms, the {when}th", at.0 - 22.5, at.1 - 26.5);
        fine &= high < 1. && left * 2 > whole;
    }
    assert!(fine, "see above");
}
/// By day the small things are where flowers are open, and gone with them.
#[test]
fn bees_go_where_the_flowers_are() {
    let at = |hour: f32| {
        let mut w = World::lab_land(7);
        w.sky.fix(Some(Weather { hour, cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 0.5, warm: 18. }));
        w
    };
    let all = |w: &World| (0..w.floor.h).flat_map(|y| (0..w.floor.w).map(move |x| (x, y))).map(|(x, y)| w.guests(x, y)).sum::<u32>();
    let mut w = at(12.);
    let (day, night) = (all(&w), all(&at(1.)));
    println!("{day} by day, {night} by night");
    assert!(day > 20 && night == 0);
    for t in &mut w.green.tufts { if t.sort == Sort::Flowers { t.high = 0.; } }
    assert!(all(&w) < day / 2);
}
/// A swing takes the blades it reaches and no others, a foot lays down those under it, and all of them stand again some day.
#[test]
fn a_blade_is_cut_by_itself() {
    let mut w = World::lab_glade(3, FAIR);
    let at = (0..w.green.tufts.len()).filter(|i| w.green.tufts[*i].high > 0.5 && w.green.tufts[*i + 1].high > 0.5 && w.green.tufts[*i - 1].high > 0.5).nth(3).unwrap();
    let wide = w.floor.w as usize;
    let (x, y) = ((at % wide) as f32 + 0.5, (at / wide) as f32 + 0.5);
    (w.player.x, w.player.y) = (x, y);
    w.step(&Input { attack: true, aim: Some(0.), ..Default::default() });
    run(&mut w, 1., Input::default());
    // Of the tile one stands on what is before one is gone, and what is behind one is not.
    let is = w.touched(at);
    let all = gem_core::blades::all(&w.green.tufts[at], w.floor.drift((at % wide) as i32, (at / wide) as i32));
    let (mut before, mut behind) = ((0, 0), (0, 0));
    for b in (0..64).filter(|b| all >> b & 1 == 1) {
        let p = gem_core::blades::stands(gem_core::blades::dice((at % wide) as i32, (at / wide) as i32, b));
        let cut = is.cut >> b & 1;
        if p.0 > 0.62 && (p.1 - 0.5).abs() < 0.2 { before = (before.0 + cut, before.1 + 1); } else if p.0 < 0.1 { behind = (behind.0 + cut, behind.1 + 1); }
    }
    println!("{before:?} before, {behind:?} behind, {} tiles touched", w.green.touched.len());
    assert!(before.1 > 0 && before.0 == before.1 && behind.1 > 0 && behind.0 == 0);
    // Whoever walks on leaves a track of blades that lie.
    run(&mut w, 1., Input { my: 1., ..Default::default() });
    assert!(w.green.touched.iter().any(|t| t.flat != 0));
    (w.player.x, w.player.y) = w.floor.start;
    run(&mut w, 200., Input::default());
    println!("{} tiles after a while", w.green.touched.len());
    assert!(w.touched(at).flat == 0 && w.touched(at).cut.count_ones() < is.cut.count_ones());
}
/// A fire goes through a tile blade by blade, and round what somebody has mown.
#[test]
fn a_fire_goes_from_blade_to_blade_and_leaves_what_is_mown() {
    let mut w = World::lab_glade(3, FAIR);
    let grown = |i: usize| w.green.tufts[i].high > 0.5 && w.green.tufts[i].sort == Sort::Grass;
    let at = (1..w.green.tufts.len() - 1).filter(|i| grown(*i) && grown(*i - 1) && grown(*i + 1)).nth(3).unwrap();
    let wide = w.floor.w as usize;
    let (tx, ty) = ((at % wide) as i32, (at / wide) as i32);
    let (x, y) = (tx as f32 + 0.5, ty as f32 + 0.5);
    // Some of it is cut by somebody who stands in it.
    (w.player.x, w.player.y) = (x, y);
    w.step(&Input { attack: true, aim: Some(0.), ..Default::default() });
    run(&mut w, 1., Input::default());
    let cut = w.touched(at).cut;
    (w.player.x, w.player.y) = w.floor.start;
    w.lab_light(x, y);
    let mut seen = vec![];
    for _ in 0..600 {
        let was = w.touched(at);
        w.step(&Input::default());
        let now = w.touched(at);
        // What has grown again meanwhile burns like any other.
        assert!(now.black & !was.black & was.cut == 0, "a blade burnt that was cut short");
        seen.push(now.black.count_ones());
    }
    let is = w.touched(at);
    let mut steps = seen.clone();
    steps.dedup();
    println!("cut {}, black by and by {steps:?}", cut.count_ones());
    assert!(cut != 0 && steps.len() > 3 && seen.windows(2).all(|s| s[0] <= s[1]));
    assert!(is.black != 0 && w.green.tufts[at].black != 0);
}
/// A path is where the feet were, and not the tiles they were on.
#[test]
fn a_path_is_as_narrow_as_the_feet_that_made_it() {
    let mut w = World::lab_glade(3, FAIR);
    let wide = w.floor.w as usize;
    let grown = |w: &World, i: usize| w.green.tufts[i].sort == Sort::Grass && w.green.tufts[i].high > 0.3;
    let at = (0..w.green.tufts.len() - 5).find(|i| (0..5).all(|k| grown(&w, i + k))).expect("five in a row");
    let (x, y) = ((at % wide) as f32 + 0.5, (at / wide) as f32 + 0.3);
    (w.player.x, w.player.y) = (x, y);
    for k in 0..24 {
        let to = if k % 2 == 0 { 1. } else { -1. };
        for _ in 0..70 { w.step(&Input { mx: to, aim: Some(if to > 0. { 0. } else { std::f32::consts::PI }), ..Default::default() }); w.player.y = y; }
        w.player.x = if to > 0. { x + 4. } else { x };
    }
    let (mut out, mut there) = ((0., 0), (0., 0));
    for k in 1..4 {
        let is = w.touched(at + k);
        for b in 0..34 {
            let p = gem_core::blades::stands(gem_core::blades::dice(((at + k) % wide) as i32, (at / wide) as i32, b));
            let off = (p.1 - 0.3).abs();
            if is.gone >> b & 1 == 1 { out = (out.0 + off, out.1 + 1); } else { there = (there.0 + off, there.1 + 1); }
        }
    }
    let (out, there) = ((out.0 / out.1.max(1) as f32, out.1), (there.0 / there.1.max(1) as f32, there.1));
    println!("gone {out:?}, still there {there:?}: how far from the way");
    assert!(out.1 > 8 && there.1 > 8 && out.0 < there.0 * 0.7);
}
