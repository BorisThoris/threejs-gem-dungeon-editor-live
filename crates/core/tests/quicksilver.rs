//! Quicksilver: a metal that runs. It lies under all else that does, takes gold out of whatever holds it, and is poison over a fire.

use gem_core::*;
use gem_matter::Stuff;

fn bare() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn step(w: &mut World) { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w); } }

#[test]
fn whatever_else_runs_lies_on_it_in_whichever_order_they_come() {
    for over in [Stuff::Water, Stuff::Blood, Stuff::Oil] { for first in [true, false] {
        let mut w = bare();
        let two = if first { [Stuff::Quicksilver, over] } else { [over, Stuff::Quicksilver] };
        for s in two { w.lab_pour(s, 9.5, 6.5); wait(&mut w, 1.); }
        let on = |a: Stuff, b: Stuff| w.pools.cells.iter().filter(|c| c.stuff == a && c.under.is_some_and(|u| u.0 == b)).count();
        assert!(on(over, Stuff::Quicksilver) > 3, "{over:?}, quicksilver first {first}: {}", on(over, Stuff::Quicksilver));
        assert_eq!(on(Stuff::Quicksilver, over), 0, "{over:?}");
    } }
}

#[test]
fn it_never_dries() {
    let mut w = bare();
    w.lab_pour(Stuff::Quicksilver, 9.5, 6.5);
    let was = w.pools.all_of(Stuff::Quicksilver);
    wait(&mut w, 120.);
    assert!((w.pools.all_of(Stuff::Quicksilver) - was).abs() < 0.02 * was, "{was} {}", w.pools.all_of(Stuff::Quicksilver));
}

/// As bile does to iron, and neither touches what is the other's.
#[test]
fn it_eats_the_gold_out_of_a_wall_and_leaves_the_iron() {
    for (ore, goes) in [("gold", true), ("iron", false)] {
        let (mut w, at) = World::lab_secret(2, ore);
        let i = w.secrets.seams.iter().map(|s| s.thing).find(|i| (w.floor.things[*i].x, w.floor.things[*i].y) == at).unwrap();
        let o = w.floor.things[i].out();
        for _ in 0..12 { w.lab_pour(Stuff::Quicksilver, at.0 + o.0 * 0.3, at.1 + o.1 * 0.3); wait(&mut w, 5.); if w.floor.things[i].gone { break; } }
        assert_eq!(w.floor.things[i].gone, goes, "{ore}");
    }
}

#[test]
fn over_a_fire_it_is_poison_in_the_air_and_cold_it_is_not() {
    for lit in [false, true] {
        let mut w = bare();
        w.lab_pour(Stuff::Quicksilver, 9.5, 6.5);
        let was = w.pools.all_of(Stuff::Quicksilver);
        let mut air = 0f32;
        for _ in 0..12 {
            if lit { w.lab_pour(Stuff::Oil, 9.5, 6.5); w.lab_light(9.5, 6.5); }
            wait(&mut w, 1.);
            air = air.max(w.air_of(Stuff::Venom, 9.5, 6.5));
        }
        let left = w.pools.all_of(Stuff::Quicksilver);
        println!("lit {lit}: {air} in the air, {left} left of {was}");
        assert_eq!(air > 0.05, lit, "{air}");
        assert_eq!(left < was - 0.05, lit, "{left} of {was}");
    }
}
