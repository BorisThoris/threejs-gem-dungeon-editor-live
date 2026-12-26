//! Sand gone quick under somebody: how fast it takes them, how long they have, and that there is always a way out.

use gem_core::map::MobKind;
use gem_core::*;
use gem_core::tries::{Aim, Put};
use gem_matter::{Figure, Stuff, V};

/// A pit five tiles wide and two deep, full of sand up to near its rim, and water that wells up under all of it. The player beside it.
fn pit() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (3.5, 10.5);
    w.lab_pit(7, 4, 5, 5, 2.);
    while w.floor.ground_at(9.5, 6.5) < -0.35 { for y in 0..5 { for x in 0..5 { w.lab_pour(Stuff::Sand, 7.5 + x as f32, 4.5 + y as f32); } } go(&mut w, 0.5, (0., 0.), false); }
    for k in 0..100 { w.lab_spring(7.25 + (k % 10) as f32 * 0.5, 4.25 + (k / 10) as f32 * 0.5, 0.3); }
    for _ in 0..90 { go(&mut w, 1., (0., 0.), false); if w.quick(9.5, 6.5) > 1.3 { break; } }
    println!("quick {:.2} deep, its top at {:.2}", w.quick(9.5, 6.5), w.floor.ground_at(9.5, 6.5));
    assert!(w.quick(9.5, 6.5) > 1.3, "deep enough to go under in");
    w
}
fn go(w: &mut World, s: f32, way: (f32, f32), sprint: bool) { for _ in 0..(s * 60.) as u32 { w.step(&Input { mx: way.0, my: way.1, sprint, aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn in_it(w: &mut World) { (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 6.5, 9.5, 6.5); go(w, 0.1, (0., 0.), false); }

#[test]
fn whoever_struggles_has_twenty_seconds_and_whoever_keeps_still_has_all_day() {
    let mut w = pit();
    in_it(&mut w);
    let had = w.player.lives;
    let mut t = 0.;
    // Runs to and fro where they are: in short turns, for who runs a second one way before it has them is out of it.
    while w.player.lives == had && t < 90. { for way in [1., -1., -1., 1.] { go(&mut w, 0.125, (way, 0.), true); } t += 0.5; assert!((7.5..11.5).contains(&w.player.x), "out of it at {}", w.player.x); if t % 4. == 0. { println!("{t}: {:.2} deep at {:.2}", w.mire.me(), w.player.x); } }
    assert!((20. ..45.).contains(&t), "it hurt after {t} s");
    let low = w.mire.me();
    go(&mut w, 20., (0., 0.), false);
    let up = w.mire.me();
    println!("{low} deep, and {up} after a rest");
    // With the mouth free by as much as the rule says, and that is up to the chest.
    assert!(up < low - tuning::mire::SPARE && up > 0.6, "{low} and then {up}");
    let lives = w.player.lives;
    go(&mut w, 120., (0., 0.), false);
    assert_eq!((w.player.lives, (w.mire.me() - up).abs() < 0.02), (lives, true));
    // The same from the first, with nobody moving at all.
    let mut w = pit();
    in_it(&mut w);
    go(&mut w, 120., (0., 0.), false);
    assert_eq!(w.player.lives, had);
    assert!(w.mire.me() > 0.6, "{}", w.mire.me());
}

/// Some steps and a rest lead out of the middle of it without harm, whatever somebody has on. Says after how long.
fn leads_out(mut w: World) -> f32 {
    in_it(&mut w);
    go(&mut w, 20., (0., 0.), false);
    let (had, mut t) = (w.player.lives, 0.);
    while w.floor.tile(w.player.x, w.player.y) != gem_core::map::Tile::Void && w.player.x > 6.8 && t < 400. { go(&mut w, 5., (-1., 0.), false); go(&mut w, 3., (0., 0.), false); t += 8.; }
    println!("out after {t} s, at {:.2}", w.player.x);
    assert!(w.player.x <= 6.8 && w.player.lives == had, "{:.2} after {t} s", w.player.x);
    go(&mut w, 3., (0., 0.), false);
    assert_eq!(w.mire.me(), 0.);
    t
}
#[test]
fn some_steps_and_a_rest_lead_out_of_the_middle_of_it_without_harm() { leads_out(pit()); }

/// Hung with the heaviest suit there is and every weapon they lie lower, and it still lets them go.
#[test]
fn it_holds_nobody_for_good_in_full_plates() {
    let iron = |f: Figure| gem_matter::plan(f).slots.iter().filter(|s| s.worn).map(|s| s.stuff.weighs()).sum::<f32>();
    let suit = Figure::ALL.into_iter().max_by(|a, b| iron(*a).total_cmp(&iron(*b))).expect("somebody wears iron");
    let mut w = pit();
    let bare = w.player.heft(w.delver);
    w.lab_suit(suit);
    w.player.weapons = Weapon::ALL.to_vec();
    println!("{suit:?}: {:.0} instead of {bare:.0}", w.player.heft(w.delver));
    assert!(w.player.heft(w.delver) > 1.2 * bare);
    println!("out after {} s", leads_out(w));
}

/// What one cannot get to but through quicksand, of all that is wanted on a floor; and how many tiles have some. A tile that has any
/// counts for no way at all.
fn behind(w: &World) -> (Vec<(map::ThingKind, f32, f32)>, usize) {
    let f = &w.floor;
    let holds: Vec<bool> = (0..f.tiles.len()).map(|i| (0..16).any(|k| w.quick((i as i32 % f.w) as f32 + 0.125 + (k % 4) as f32 * 0.25, (i as i32 / f.w) as f32 + 0.125 + (k / 4) as f32 * 0.25) > 0.)).collect();
    let walk = |shut: &[bool]| {
        let (mut seen, mut next) = (vec![false; f.tiles.len()], vec![f.idx(f.start.0, f.start.1)]);
        while let Some(i) = next.pop() { if std::mem::replace(&mut seen[i], true) { continue; } next.extend([1, -1, f.w, -f.w].map(|d| (i as i32 + d) as usize).into_iter().filter(|j| f.tiles[*j].open() && !shut[*j])); }
        seen
    };
    let (all, dry) = (walk(&vec![false; f.tiles.len()]), walk(&holds));
    let wanted = f.things.iter().filter(|t| !t.gone && matches!(t.kind, map::ThingKind::Gem | map::ThingKind::Key | map::ThingKind::Chest | map::ThingKind::Stairs));
    (wanted.filter(|t| { let i = f.idx(t.x, t.y); all[i] && !dry[i] }).map(|t| (t.kind, t.x, t.y)).collect(), holds.iter().filter(|h| **h).count())
}
/// No drawn floor has a spring today, so none has quicksand by itself: this is for the day one does.
#[test]
fn it_lies_across_no_only_way() {
    // A gem in the middle of a pit of it is found.
    let mut w = pit();
    w.floor.add_thing(map::ThingKind::Gem, 9.5, 6.5, 0);
    assert!(behind(&w).0.iter().any(|t| (t.1, t.2) == (9.5, 6.5)));
    let quick = gem_asked::map(gem_asked::among(0..40), |s| (1..5).map(|d| {
        let mut w = World::lab_on(map::Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Default::default()));
        w.player.safe_until = f32::MAX;
        for _ in 0..600 { w.step(&Input::default()); }
        let (lost, n) = behind(&w);
        assert!(lost.is_empty(), "seed {s} floor {d}: behind quicksand lie {lost:?}");
        n
    }).sum::<usize>());
    println!("tiles with quicksand on them, by seed: {quick:?}");
}
