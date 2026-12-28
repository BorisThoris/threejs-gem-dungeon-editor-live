//! Warmth: iron that glows, water that sets, and what comes of either.

use gem_core::map::Tile;
use gem_core::*;
use gem_matter::{Stuff, bank};

fn room() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn step(w: &mut World) { w.player.lives = 9; w.step(&Input { aim: Some(w.player.face), ..Default::default() }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w); } }
/// The same, with everybody kept where they are.
fn pin(w: &mut World, s: f32) {
    let at: Vec<_> = w.mobs.iter().map(|m| (m.id, m.x, m.y)).collect();
    for _ in 0..(s * 60.) as u32 {
        for m in &mut w.mobs { if m.mode != Mode::Dead { m.set(Mode::Stagger); m.timer = 9.; if let Some(p) = at.iter().find(|p| p.0 == m.id) { (m.x, m.y) = (p.1, p.2); } } }
        step(w);
    }
}
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn deep(w: &World, s: Stuff) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| c.deep).sum() }
/// Nothing, once he has come apart.
fn iron(w: &World) -> u8 { w.mobs.iter().take(1).flat_map(|m| &m.body.skin).filter(|s| s.held && s.stuff == Stuff::Iron).map(|s| s.heat).max().unwrap_or(0) }
fn brittle(w: &World) -> usize { w.mobs[0].body.skin.iter().filter(|s| s.held && s.frail > 0).count() }
/// A guard who cannot die of it, and has stood in a fire so long.
fn roasted(secs: f32) -> World {
    let mut w = room();
    w.lab_guard(9.5, 7.5, true);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (90, 90);
    w.lab_light(9.5, 7.5);
    pin(&mut w, secs);
    w
}
/// Water frozen under a light, which is then gone.
fn frozen() -> World {
    let mut w = room();
    w.lab_pour(Stuff::Water, 9.5, 7.5);
    w.lab_wisp(9.5, 7.5);
    pin(&mut w, 4.);
    w.mobs.clear();
    w
}
fn look_down(w: &mut World, x: f32, y: f32, pitch: f32) { (w.player.x, w.player.y, w.player.px, w.player.py, w.player.face) = (x, y, x, y, 0.); w.step(&Input { aim: Some(0.), pitch, ..Default::default() }); }

#[test]
fn iron_in_a_fire_glows_and_cools_when_it_is_out() {
    let mut w = roasted(4.);
    let hot = iron(&w);
    assert!((bank::SHINES..=bank::ALIGHT).contains(&hot), "{hot}");
    w.fires.clear();
    w.mobs[0].body.skin.iter().for_each(|s| assert!(s.stuff != Stuff::Iron || s.heat <= bank::ALIGHT));
    (w.mobs[0].x, w.mobs[0].y) = (5.5, 7.5);
    pin(&mut w, 25.);
    assert!(iron(&w) < hot / 2, "{} of {hot}", iron(&w));
}

#[test]
fn his_own_armour_hurts_him_after_the_fire() {
    let hurt = |clad: bool| {
        let mut w = room();
        w.lab_guard(9.5, 7.5, clad);
        (w.mobs[0].hp, w.mobs[0].max_hp) = (90, 90);
        w.lab_light(9.5, 7.5);
        pin(&mut w, 2.5);
        // Out of it, and with nothing on him burning.
        w.fires.clear();
        for s in &mut w.mobs[0].body.skin { if s.heat > bank::ALIGHT { s.heat = 0; } }
        w.mobs[0].body.hot = 0;
        (w.mobs[0].x, w.mobs[0].y) = (5.5, 7.5);
        let had = w.mobs[0].hp;
        pin(&mut w, 0.5);
        w.fires.clear();
        pin(&mut w, 4.);
        (had - w.mobs[0].hp, w.mobs[0].body.warm)
    };
    let (clad, bare) = (hurt(true), hurt(false));
    assert!(clad.0 > 0, "{clad:?}");
    assert_eq!(bare.0, 0, "what is only in his hand does him none");
}

#[test]
fn water_takes_the_heat_with_steam_and_leaves_iron_brittle_for_a_while() {
    let mut w = roasted(4.);
    w.fires.clear();
    w.events.clear();
    (w.mobs[0].x, w.mobs[0].y) = (9.5, 5.5);
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 5.5); }
    let had = deep(&w, Stuff::Water);
    pin(&mut w, 0.5);
    assert!(saw(&w, Ev::Quench) && iron(&w) == 0 && brittle(&w) > 100, "{} {}", iron(&w), brittle(&w));
    assert!(deep(&w, Stuff::Water) < had - 0.1, "some of it went up");
    pin(&mut w, 25.);
    assert_eq!(brittle(&w), 0, "it gets over it");
}

#[test]
fn brittle_iron_breaks_where_sound_iron_holds() {
    let left = |frail: u8| {
        let mut w = roasted(1.);
        w.fires.clear();
        let b = &mut w.mobs[0].body;
        for s in &mut b.skin { (s.heat, s.frail) = (0, if s.stuff == Stuff::Iron { frail } else { 0 }); }
        (b.warm, b.hot) = (1, 0);
        (w.player.x, w.player.y, w.player.face) = (8.3, 7.5, 0.);
        for _ in 0..3 { w.player.ready_at = 0.; w.step(&Input { aim: Some(0.), attack: true, ..Default::default() }); pin(&mut w, 1.); }
        w.mobs[0].armour()
    };
    let (sound, brittle) = (left(0), left(100));
    assert!(sound < 1. && brittle < sound - 0.02, "{sound} {brittle}");
}

#[test]
fn hot_iron_lights_the_oil_it_stands_in() {
    let lit = |hot: bool| {
        let mut w = roasted(4.);
        w.fires.clear();
        for s in &mut w.mobs[0].body.skin { if !hot || s.heat > bank::ALIGHT { s.heat = 0; } }
        w.mobs[0].body.hot = 0;
        (w.mobs[0].x, w.mobs[0].y) = (6.5, 7.5);
        w.lab_pour(Stuff::Oil, 6.5, 7.5);
        pin(&mut w, 1.);
        !w.fires.is_empty()
    };
    assert!(lit(true) && !lit(false));
}

#[test]
fn a_blade_through_fire_keeps_its_heat_after_the_flames() {
    let burns = |later: f32| {
        let mut w = room();
        w.lab_blade();
        assert!(saw(&w, Ev::BladeLit));
        wait(&mut w, tuning::ether::BLADE_BURNS + later);
        assert!(w.player.blade_lit_until < w.time);
        let c = lab::CRATE;
        (w.player.x, w.player.y, w.player.face, w.player.ready_at) = (c.0 + 1.2, c.1, std::f32::consts::PI, 0.);
        w.step(&Input { attack: true, aim: Some(std::f32::consts::PI), ..Default::default() });
        wait(&mut w, 0.6);
        !w.fires.is_empty()
    };
    assert!(burns(1.), "still hot");
    assert!(!burns(tuning::heat::BLADE_COOLS), "cold");
}

#[test]
fn water_sets_under_a_cold_light_and_there_is_as_much_of_it() {
    let mut w = room();
    w.lab_pour(Stuff::Water, 9.5, 7.5);
    w.lab_wisp(9.5, 7.5);
    for _ in 0..240 {
        // It dries, but never grows, and none goes missing when it turns.
        let had = deep(&w, Stuff::Water) + deep(&w, Stuff::Ice);
        pin(&mut w, 1. / 60.);
        let now = deep(&w, Stuff::Water) + deep(&w, Stuff::Ice);
        assert!(now <= had + 1e-4 && had - now < 0.05, "{had} {now}");
    }
    assert!(saw(&w, Ev::Freeze) && deep(&w, Stuff::Ice) > 3., "{}", deep(&w, Stuff::Ice));
}

#[test]
fn ice_thaws_slowly_in_air_and_soon_by_a_fire() {
    let thaws = |fire: bool| {
        let mut w = frozen();
        let had = deep(&w, Stuff::Ice);
        assert!(had > 3.);
        for s in 0..90 { if fire { w.lab_light(11.5, 7.5); } wait(&mut w, 1.); if deep(&w, Stuff::Ice) < had / 2. { return s; } }
        90
    };
    let (air, fire) = (thaws(false), thaws(true));
    assert!(fire < 15 && air > 20 && air < 90, "{fire} {air}");
}

#[test]
fn a_foot_slides_on_ice() {
    let slid = |ice: bool| {
        let mut w = if ice { frozen() } else { room() };
        (w.player.x, w.player.y, w.player.px, w.player.py) = (8.6, 7.5, 8.6, 7.5);
        for _ in 0..12 { w.step(&Input { aim: Some(0.), mx: 1., ..Default::default() }); }
        let x = w.player.x;
        for _ in 0..12 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
        w.player.x - x
    };
    assert!(slid(true) > slid(false) + 0.05, "{} {}", slid(true), slid(false));
}

#[test]
fn standing_water_bears_weight_when_it_is_frozen_over_and_is_water_again() {
    let mut w = room();
    let i = w.floor.idx(9.5, 7.5);
    w.floor.tiles[i] = Tile::Water;
    assert!(w.wades(9.5, 7.5));
    w.lab_wisp(9.5, 7.5);
    pin(&mut w, 1.);
    assert!(!w.wades(9.5, 7.5) && deep(&w, Stuff::Ice) > 1.);
    w.mobs.clear();
    // Somebody crosses it dry.
    w.events.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (8.7, 7.5, 8.7, 7.5);
    for _ in 0..30 { w.step(&Input { aim: Some(0.), mx: 1., ..Default::default() }); }
    assert!(w.player.x > 9.2 && !saw(&w, Ev::Splash));
    for _ in 0..80 { wait(&mut w, 1.); }
    assert!(w.wades(9.5, 7.5) && w.pools.cells.is_empty(), "{:?}", w.pools.cells.len());
}

#[test]
fn ice_breaks_under_a_blow_and_all_of_it_is_still_there() {
    let mut w = frozen();
    let all = |w: &World| deep(w, Stuff::Ice) + deep(w, Stuff::Water) + w.grains.iter().filter(|g| matches!(g.stuff, Stuff::Ice | Stuff::Water)).count() as f32 * tuning::wet::DROP;
    look_down(&mut w, 8.6, 7.5, -0.9);
    let had = all(&w);
    w.player.ready_at = 0.;
    w.events.clear();
    let mut flew = 0;
    for k in 0..30 { w.step(&Input { attack: k == 0, aim: Some(0.), pitch: -0.9, ..Default::default() }); flew = flew.max(w.grains.iter().filter(|g| g.stuff == Stuff::Ice).count()); assert!((all(&w) - had).abs() < 0.06, "{had} {}", all(&w)); }
    assert!(saw(&w, Ev::IceBreaks) && flew > 3, "{flew}");
    wait(&mut w, 3.);
    assert!((all(&w) - had).abs() < 0.15, "{had} {}", all(&w));
}

#[test]
fn a_charge_does_not_run_through_ice() {
    let hit = |ice: bool| {
        let mut w = if ice { frozen() } else { let mut w = room(); w.lab_pour(Stuff::Water, 9.5, 7.5); w };
        w.lab_guard(9.5, 7.5, false);
        (w.mobs[0].hp, w.mobs[0].max_hp) = (90, 90);
        (w.player.x, w.player.y, w.player.face, w.player.charges, w.player.ether) = (6.5, 7.5, 0., 0, 90.);
        w.equip(Weapon::Pistol);
        w.player.ready_at = 0.;
        w.events.clear();
        w.step(&Input { attack: true, aim: Some(0.), ..Default::default() });
        pin(&mut w, 0.3);
        saw(&w, Ev::Arc)
    };
    assert!(hit(false) && !hit(true));
}

#[test]
fn the_same_fire_does_the_same_twice() {
    let run = || { let w = roasted(6.); (w.mobs[0].hp, w.mobs[0].body.left, w.mobs[0].body.skin.iter().map(|s| s.heat as u32).sum::<u32>(), w.grains.len()) };
    assert_eq!(run(), run());
}

#[test]
fn a_hot_guard_on_thin_ice_leaves_water_and_not_a_puddle_on_it() {
    let mut w = roasted(3.);
    w.fires.clear();
    for y in 0..3 { for x in 0..3 { let i = w.floor.idx(5.5 + x as f32, 6.5 + y as f32); w.floor.tiles[i] = Tile::Water; } }
    w.lab_wisp(6.5, 7.5);
    // Heat from under his feet and cold from over his head, one against the other; `pin` audits every step.
    for _ in 0..8 {
        for s in w.mobs[0].body.skin.iter_mut().filter(|s| s.held && s.stuff == Stuff::Iron) { s.heat = bank::ALIGHT; }
        w.mobs[0].body.warm = 1;
        (w.mobs[0].x, w.mobs[0].y) = (6.5, 7.5);
        pin(&mut w, 0.5);
    }
    assert!(deep(&w, Stuff::Ice) > 0. && deep(&w, Stuff::Water) == 0.);
}

#[test]
fn slag_heats_what_stands_in_it_from_the_feet() {
    let mut w = room();
    w.lab_guard(9.5, 7.5, true);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (90, 90);
    for _ in 0..2 { w.lab_pour(Stuff::Slag, 9.5, 7.5); }
    // Before anything has had time to catch.
    pin(&mut w, 0.5);
    assert!(iron(&w) > 0, "{}", iron(&w));
}

#[test]
fn ice_melts_into_as_much_water() {
    let mut w = frozen();
    let had = deep(&w, Stuff::Ice) + deep(&w, Stuff::Water);
    let mut least = had;
    for _ in 0..600 {
        w.lab_light(11.5, 7.5);
        let was = deep(&w, Stuff::Ice) + deep(&w, Stuff::Water);
        wait(&mut w, 1. / 60.);
        least = deep(&w, Stuff::Ice) + deep(&w, Stuff::Water);
        // Water dries; nothing goes in one step because it turned.
        assert!(least <= was + 1e-4 && was - least < 0.05, "{was} {least}");
        if deep(&w, Stuff::Ice) == 0. { break; }
    }
    assert!(least > had * 0.5 && deep(&w, Stuff::Water) > had * 0.4, "{had} {least}");
}

#[test]
fn slag_on_ice_sets_to_stone() {
    let mut w = frozen();
    let had = deep(&w, Stuff::Ice);
    w.lab_pour(Stuff::Slag, 9.5, 7.5);
    assert!(deep(&w, Stuff::Ice) < had && w.grains.iter().any(|g| g.stuff == Stuff::Stone));
}

#[test]
fn a_swing_through_fire_lights_the_blade_and_water_puts_it_out() {
    let mut w = room();
    w.lab_light(9.5, 7.5);
    wait(&mut w, 0.5);
    let swing = |w: &mut World, x: f32, pitch: f32| {
        (w.player.x, w.player.y, w.player.face, w.player.ready_at) = (x, 7.5, 0., 0.);
        for k in 0..40 { w.player.lives = 9; w.step(&Input { attack: k == 0, aim: Some(0.), pitch, ..Default::default() }); }
    };
    swing(&mut w, 8.4, 0.);
    assert_eq!(w.player.blade_heat(w.time), 1.);
    w.fires.clear();
    for _ in 0..3 { w.lab_pour(Stuff::Water, 7., 7.5); }
    swing(&mut w, 6.1, -0.9);
    assert!(w.player.blade_heat(w.time) == 0. && saw(&w, Ev::Quench));
}

#[test]
fn on_floors_as_they_are_dug_some_pools_have_a_cold_light_over_them() {
    let (mut lit, mut toads) = (0, 0);
    for seed in gem_asked::seeds(60) {
        let mut w = World::new(seed, Delver::ALL[0]);
        toads += w.mobs.iter().filter(|m| m.kind == map::MobKind::Toad).count();
        let Some(m) = w.mobs.iter().find(|m| m.kind == map::MobKind::Wisp) else { continue };
        let (x, y) = (m.x, m.y);
        assert_eq!(w.floor.tile(x, y), Tile::Water, "seed {seed}");
        for _ in 0..120 { step(&mut w); }
        assert!(!w.wades(x, y) && deep(&w, Stuff::Ice) > 0., "seed {seed}");
        lit += 1;
    }
    println!("{lit} floors of 60 have one, and there are {toads} toads");
    if gem_asked::all("how many there are of all the seeds") { assert!(lit > 3 && toads > lit); }
}

/// It is in crumbs then, and there is as much of it.
#[test]
fn a_hot_chip_of_stone_cracks_in_water_and_a_cold_one_does_not() {
    for (heat, cracks) in [(0.7, true), (0., false)] {
        let mut w = room();
        for _ in 0..3 { w.lab_pour(Stuff::Water, 9.6, 7.6); }
        let mut g = w.grain_for_tools(Stuff::Stone);
        (g.x, g.y, g.h, g.heat, g.worth) = (9.6, 7.6, 0.1, heat, -1.);
        w.grains.push(g);
        wait(&mut w, 0.5);
        let of = |s: Stuff| w.grains.iter().filter(|g| g.stuff == s && (g.x - 9.6).hypot(g.y - 7.6) < 1.).count();
        assert_eq!((of(Stuff::Stone), of(Stuff::Gravel)), if cracks { (0, 1) } else { (1, 0) }, "{heat}");
        assert_eq!(saw(&w, Ev::Quench), cracks, "it hisses");
    }
}

#[test]
fn a_hot_chip_cools_as_it_flies() {
    let mut w = room();
    let mut g = w.grain_for_tools(Stuff::Stone);
    (g.x, g.y, g.h, g.vh, g.heat) = (9.6, 7.6, 1., 3., 0.7);
    w.grains.push(g);
    wait(&mut w, 0.4);
    let g = w.grains.iter().find(|g| g.stuff == Stuff::Stone && g.heat > 0.).expect("it is still warm");
    assert!(g.mind == ether::Mind::Fly && g.heat < 0.69 && g.heat > 0.6, "{:?} at {}", g.mind, g.heat);
}
