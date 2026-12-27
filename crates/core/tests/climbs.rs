//! What grows up a wall is there: it comes from the foot, and is cut, burnt and frozen where it is.

use gem_core::data::Delver;
use gem_core::map::Biome;
use gem_core::traces::Trace;
use gem_core::{Input, World};
use gem_matter::Stuff;

fn wait(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as usize { w.player.lives = 9; w.step(&Input::default()); } }
/// Creeper at the foot of the lab's wall, with water for it to live on, and time to climb.
fn grown() -> World {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    w.fires.clear();
    (w.player.x, w.player.y) = (3.5, 4.5);
    for y in [9., 9.5, 10.] { w.lab_pour(Stuff::Water, 6.7, y); w.lab_pour(Stuff::Creeper, 6.7, y); }
    wait(&mut w, 60.);
    w
}
/// How much grows on that wall from this height up.
fn over(w: &World, from: f32) -> f32 { w.traces.faces.green().filter(|(s, _)| s.up as f32 / 4. >= from).map(|(_, g)| g.1 as f32 / 255.).sum() }

#[test]
fn it_climbs_from_its_foot_and_withers_without_it() {
    let mut w = grown();
    let (low, high) = (over(&w, 0.), over(&w, 0.5));
    println!("{low:.1} of it, {high:.1} over half a tile up");
    assert!(low > 4. && high > 0.5 && high < low);
    assert_eq!(over(&w, 2.), 0.);
    assert!(w.climbing((7, 9), 2, 0.5, 0.1).is_some_and(|g| g.0 == Stuff::Creeper));
    // With its foot gone all of it goes, one cell after the other from below.
    w.lab_mow();
    wait(&mut w, 15.);
    let (now, up) = (over(&w, 0.), over(&w, 0.5));
    assert!(now < low * 0.7 && up > high * 0.9, "{now} {up}");
    wait(&mut w, 120.);
    assert_eq!(over(&w, 0.), 0.);
}

#[test]
fn fire_frost_and_a_blade_take_it() {
    let was = over(&grown(), 0.);
    let mut w = grown();
    w.lab_light(6.5, 9.5);
    wait(&mut w, 6.);
    let burnt = over(&w, 0.);
    assert!(w.traces.faces.all().any(|(s, l)| s.up >= 3 && l[Trace::Char as usize] > 60), "and leaves soot over it");
    let mut w = grown();
    for y in [9., 9.5, 10.] { w.lab_pour(Stuff::Ice, 6.7, y); }
    wait(&mut w, 8.);
    let frozen = over(&w, 0.);
    let mut w = grown();
    (w.player.x, w.player.y) = (6.2, 9.5);
    for k in 0..40 { w.player.lives = 9; w.step(&Input { attack: k == 5, aim: Some(0.), ..Input::default() }); }
    let cut = over(&w, 0.);
    println!("{was:.1}: burnt {burnt:.1}, frozen {frozen:.1}, cut {cut:.1}");
    assert!(burnt < was * 0.7 && frozen < was * 0.7 && cut < was * 0.8);
}

/// Floors where something grows have it on their walls from the first step, and the same every time.
#[test]
fn a_floor_begins_with_what_has_climbed() {
    let mut any = 0;
    for seed in 1..9 {
        let of = || { let w = World::new(seed, Delver::ALL[0]); w.traces.faces.green().map(|(s, g)| (*s, *g)).collect::<Vec<_>>() };
        let now = of();
        assert_eq!(now, of());
        any += now.len();
    }
    println!("{any} cells on eight floors");
    assert!(any > 50);
}

/// Whoever goes to and fro over a burnt place wears a way through the soot, and leaves black steps beyond it.
#[test]
fn feet_wear_a_way_through_soot() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    w.fires.clear();
    w.lab_light(4.5, 9.5);
    wait(&mut w, 12.);
    w.fires.clear();
    let on = |w: &World, x: f32| w.traces.at(Trace::Char, 4.5 + x, 9.6);
    let (way, by) = (on(&w, 0.), on(&w, 0.7));
    for k in 0..24 {
        let to = if k % 2 == 0 { 1.3 } else { -1.3 };
        (w.player.x, w.player.y) = (4.5, 9.5 - to);
        for _ in 0..50 { w.player.lives = 9; w.step(&Input { my: to.signum(), ..Input::default() }); }
    }
    println!("soot in the way {way} and then {}, beside it {by} and then {}; {} prints", on(&w, 0.), on(&w, 0.7), w.tread.prints.len());
    assert!(way > 120 && on(&w, 0.) < way / 2 && on(&w, 0.7) == by);
    assert!(w.tread.prints.iter().any(|p| p.stuff == Stuff::Ash));
}
