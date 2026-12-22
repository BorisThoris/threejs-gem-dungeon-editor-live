//! What comes of one stuff meeting another. The table is `gem_matter::bank`; these are the rules around it.

use gem_core::*;
use gem_matter::Stuff;

fn room() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn deep(w: &World, s: Stuff) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| c.deep).sum() }
fn burning(w: &World) -> usize { w.fires.iter().filter(|f| f.heat > 0.2).count() }

#[test]
fn what_is_poured_is_all_there_and_spreads_round() {
    let mut w = room();
    w.lab_pour(Stuff::Water, 9.5, 7.5);
    let got = deep(&w, Stuff::Water);
    assert!((got - 6.).abs() < 0.01, "{got}");
    let far = w.pools.cells.iter().map(|c| { let p = w.pools.spot(c.at); (p.0 - 9.5).hypot(p.1 - 7.5) }).fold(0., f32::max);
    assert!(far < 1.6, "{far}");
    wait(&mut w, 1.);
    assert!(deep(&w, Stuff::Water) < got, "and dries");
}

#[test]
fn it_stays_inside_the_walls() {
    let mut w = room();
    for _ in 0..30 { w.lab_pour(Stuff::Oil, 2.1, 2.1); }
    assert!(w.pools.cells.iter().all(|c| { let p = w.pools.spot(c.at); w.floor.tile(p.0, p.1).open() }));
    assert!(w.pools.cells.len() > 100);
}

#[test]
fn water_puts_out_what_oil_carries() {
    let mut w = room();
    for x in 0..5 { w.lab_pour(Stuff::Oil, 8.5 + x as f32, 7.5); }
    let had = deep(&w, Stuff::Oil);
    w.lab_light(8.5, 7.5);
    wait(&mut w, 3.);
    assert!(burning(&w) >= 4, "fire runs along oil: {}", burning(&w));
    for x in 0..6 { for y in 0..3 { w.lab_pour(Stuff::Water, 7.5 + x as f32, 6.5 + y as f32); w.lab_pour(Stuff::Water, 7.5 + x as f32, 6.5 + y as f32); } }
    let before = burning(&w);
    wait(&mut w, 0.5);
    assert!(saw(&w, Ev::Quench) && burning(&w) < before, "{} of {before} still burn", burning(&w));
    wait(&mut w, 20.);
    assert_eq!(burning(&w), 0);
    assert!(deep(&w, Stuff::Oil) < had, "and what burnt is gone");
}

#[test]
fn slag_and_water_make_stone() {
    let mut w = room();
    w.lab_pour(Stuff::Water, 9.5, 7.5);
    let had = deep(&w, Stuff::Water);
    w.lab_pour(Stuff::Slag, 9.5, 7.5);
    assert!(deep(&w, Stuff::Water) < had && w.grains.iter().any(|g| g.stuff == Stuff::Stone) && saw(&w, Ev::Quench));
}

#[test]
fn bile_eats_the_iron_off_a_guard_and_nothing_goes_missing() {
    let mut w = room();
    w.lab_guard(9.5, 7.5, true);
    w.mobs[0].set(Mode::Stagger);
    let worth = |w: &World| w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether;
    let had = worth(&w);
    for _ in 0..16 { w.lab_pour(Stuff::Bile, 9.5, 7.5); w.mobs[0].set(Mode::Stagger); (w.mobs[0].x, w.mobs[0].y) = (9.5, 7.5); wait(&mut w, 0.25); }
    assert!(w.mobs[0].armour() < 0.98 && w.mobs[0].armour() > 0., "{}", w.mobs[0].armour());
    assert!((worth(&w) - had).abs() < 0.5);
}

#[test]
fn standing_in_water_puts_a_burning_body_out() {
    let burnt = |wet: bool| {
        let mut w = room();
        w.lab_guard(9.5, 7.5, false);
        w.lab_light(9.5, 7.5);
        for k in 0..120 { w.mobs[0].set(Mode::Stagger); (w.mobs[0].x, w.mobs[0].y) = (9.5, 7.5); if wet && k == 60 { for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 7.5); } } w.step(&Input::default()); }
        w.mobs[0].body.hot
    };
    assert!(burnt(false) > 0, "it burns");
    assert_eq!(burnt(true), 0);
}
