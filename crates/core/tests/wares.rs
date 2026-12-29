//! What relics, delvers and the man with the counter do with matter, each beside the same thing without it.

use gem_core::map::{Biome, MobKind, RoomKind, ThingKind, Tile};
use gem_core::powers::Power;
use gem_core::tuning::{FLOORS, craft::*, wares::*};
use gem_core::*;
use gem_matter::Stuff;

const UP: f32 = -std::f32::consts::FRAC_PI_2;
fn step(w: &mut World, i: Input) { (w.player.lives, w.player.max_lives) = (9, 9); w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn at(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether + w.player.gear.worth() }
/// The lab with nobody in it, and these in the bag.
fn with(r: &[Relic]) -> World { let mut w = World::lab(5); w.mobs.clear(); at(&mut w, 9.5, 8.5); w.player.relics = r.to_vec(); w }
fn hold(w: &mut World) { for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead) { m.set(Mode::Stagger); m.timer = 9.; } }
fn guard(w: &mut World, x: f32, y: f32, clad: bool) { w.lab_guard(x, y, clad); let m = w.mobs.last_mut().unwrap(); (m.hp, m.max_hp) = (40, 40); }
/// One swing, or one kick. Whoever is there stands still for it.
fn swing(w: &mut World, a: f32) { for k in 0..80 { hold(w); step(w, Input { attack: k == 0, aim: Some(a), ..Default::default() }); } }
fn kick(w: &mut World, a: f32) { for k in 0..95 { step(w, Input { kick: k == 0, aim: Some(a), ..Default::default() }); } }
fn cells(w: &World, s: Stuff) -> usize { w.pools.cells.iter().filter(|c| c.stuff == s).count() }
fn brittle(w: &World) -> usize { w.mobs[0].body.skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron && s.frail > 0).count() }
/// As near the wall ahead as a blade needs.
fn to_wall(w: &mut World) { let d = nav::ray(&w.floor, 9.5, 8.5, UP, 20.); at(w, 9.5, 8.5 - d + 0.7); }

// ------------------------------------------------------------ the boot
#[test]
fn a_kick_with_the_boot_is_cold_and_a_kick_is_not() {
    for (relics, cold) in [(&[Relic::Glove][..], true), (&[], false)] {
        // Fire.
        let mut w = with(relics);
        w.lab_light(9.5, 7.5);
        wait(&mut w, 0.5);
        kick(&mut w, UP);
        assert_eq!(w.fires.is_empty(), cold, "fire, {relics:?}");
        // Water on the floor, and water that stands.
        let mut w = with(relics);
        w.lab_pour(Stuff::Water, 9.5, 7.4);
        kick(&mut w, UP);
        assert_eq!(cells(&w, Stuff::Ice) > 5, cold, "a pool, {relics:?}");
        let mut w = with(relics);
        for x in 8..11 { for y in 5..8 { let i = w.floor.idx(x as f32, y as f32); w.floor.tiles[i] = Tile::Water; } }
        at(&mut w, 9.5, 8.3);
        kick(&mut w, UP);
        assert_eq!(w.wades(9.5, 7.5), !cold, "deep water, {relics:?}");
        // Iron, and what glows.
        let mut w = with(relics);
        guard(&mut w, 9.5, 7.3, true);
        kick(&mut w, UP);
        assert_eq!(brittle(&w) > 50, cold, "iron, {relics:?}");
        let mut w = with(relics);
        w.lab_pour(Stuff::Slag, 9.5, 7.2);
        kick(&mut w, UP);
        assert_eq!(cells(&w, Stuff::Slag) == 0, cold, "slag, {relics:?}");
        // A fuse.
        let mut w = with(relics);
        w.lab_bomb(9.5, 7.2);
        kick(&mut w, UP);
        wait(&mut w, 3.);
        assert_eq!(!saw(&w, Ev::Boom), cold, "a fuse, {relics:?}");
    }
}
#[test]
fn the_boot_reaches_as_far_as_a_leg_and_no_further() {
    let mut w = with(&[Relic::Glove]);
    w.lab_light(9.5, 4.5);
    w.lab_pour(Stuff::Water, 6.5, 8.5);
    wait(&mut w, 0.3);
    kick(&mut w, UP);
    assert!(!w.fires.is_empty() && cells(&w, Stuff::Ice) == 0);
    // Nor through a wall, nor at a door across the room.
    let mut w = World::lab_door(1, Biome::Timber);
    w.player.relics = vec![Relic::Glove];
    let a = w.player.face;
    let (x, y) = (w.player.x, w.player.y);
    at(&mut w, x - a.cos() * 1.5, y - a.sin() * 1.5);
    kick(&mut w, a);
    assert!((0..w.floor.doors.len()).all(|i| !w.iced(i)));
}
/// Water from wall to wall for eight tiles, and the way across it.
fn over_water(relics: &[Relic]) -> World {
    let mut w = with(relics);
    for x in 6..14 { for y in 3..14 { let i = w.floor.idx(x as f32, y as f32); if w.floor.tiles[i].open() { w.floor.tiles[i] = Tile::Water; } } }
    w
}
#[test]
fn water_freezes_under_the_boot_and_whoever_wears_it_slides() {
    let go = |w: &mut World| {
        for _ in 0..50 { step(w, Input { mx: 0., my: -1., ..Default::default() }); }
        let from = w.player.y;
        for _ in 0..40 { step(w, Input::default()); }
        from - w.player.y
    };
    let (mut cold, mut plain) = (over_water(&[Relic::Glove]), over_water(&[]));
    let (slid, stopped) = (go(&mut cold), go(&mut plain));
    assert!(cells(&cold, Stuff::Ice) > 20 && !cold.wades(cold.player.x, cold.player.y));
    assert!(cells(&plain, Stuff::Ice) == 0 && plain.wades(plain.player.x, plain.player.y));
    assert!(slid > stopped * 2.5, "{slid} tiles on the ice, {stopped} in the water");
    // On dry stone there is nothing to freeze and nothing to slide on.
    let (mut dry, mut bare) = (with(&[Relic::Glove]), with(&[]));
    assert_eq!(go(&mut dry), go(&mut bare));
    assert!(dry.pools.cells.is_empty());
}

// ------------------------------------------------------------ the pommel
#[test]
fn the_pommel_lights_what_will_burn_where_iron_is_struck() {
    for (relics, sparks) in [(&[Relic::Flint][..], true), (&[], false)] {
        let mut w = with(relics);
        guard(&mut w, 9.5, 7.3, true);
        w.lab_pour(Stuff::Oil, 9.5, 7.4);
        swing(&mut w, UP);
        assert!(saw(&w, Ev::Ignite), "iron on iron needs no pommel, {relics:?}");
        // Plain stone gives iron no spark that lasts, and there the pommel does it. The oil you stand in is oil.
        let mut w = with(relics);
        to_wall(&mut w);
        let (x, y) = (w.player.x, w.player.y);
        w.lab_pour(Stuff::Oil, x, y + 0.2);
        swing(&mut w, UP);
        assert_eq!(saw(&w, Ev::Ignite), sparks, "under your own feet, {relics:?}");
    }
}
#[test]
fn a_spark_needs_iron_and_something_to_burn() {
    // Bone is not hard enough.
    let mut w = with(&[Relic::Flint]);
    guard(&mut w, 9.5, 7.3, false);
    w.mobs[0].strip(&[gem_matter::Zone::Held, gem_matter::Zone::Head]);
    w.lab_pour(Stuff::Oil, 9.5, 7.4);
    swing(&mut w, UP);
    assert!(!saw(&w, Ev::Ignite), "bone struck a spark");
    // Bare stone does not burn, nor does water.
    for wet in [false, true] {
        let mut w = with(&[Relic::Flint]);
        to_wall(&mut w);
        if wet { let (x, y) = (w.player.x, w.player.y); w.lab_pour(Stuff::Water, x, y); }
        swing(&mut w, UP);
        assert!(!saw(&w, Ev::Ignite) && w.fires.is_empty(), "wet: {wet}");
    }
}

// ------------------------------------------------------------ what strikes fire by itself
#[test]
fn iron_on_iron_lights_oil_and_bone_on_iron_does_not() {
    for (edge, lit) in [(None, true), (Some(Stuff::Bone), false), (Some(Stuff::Wood), false)] {
        let mut w = with(&[]);
        guard(&mut w, 9.5, 7.3, true);
        if let Some(s) = edge { w.lab_edge(s); }
        w.lab_pour(Stuff::Oil, 9.5, 7.4);
        swing(&mut w, UP);
        assert!(saw(&w, Ev::Clang), "{edge:?}: it met no plate");
        assert_eq!(saw(&w, Ev::Ignite), lit, "an edge of {edge:?} on plate");
    }
}
#[test]
fn two_blades_that_meet_over_oil_light_it_and_two_sticks_do_not() {
    for wood in [false, true] {
        let mut w = with(&[]);
        assert!(w.equip_in(gem_core::wield::Hand::Right, Weapon::Sword).is_empty());
        while w.time < w.player.ready_at { step(&mut w, Input::default()); }
        guard(&mut w, 9.5, 7.2, false);
        w.lab_pour(Stuff::Oil, 9.5, 7.85);
        if wood {
            w.lab_edge(Stuff::Wood);
            let m = &mut w.mobs[0];
            m.strip(&[]);
            let p = gem_matter::plan(m.figure()); for (s, k) in m.body.skin.iter_mut().zip(&p.slots) { if k.zone == gem_matter::Zone::Held { s.stuff = Stuff::Wood; } }
        }
        hold(&mut w);
        w.mobs[0].face = -UP;
        w.player.safe_until = 0.;
        step(&mut w, Input { combat: true, ..Default::default() });
        for _ in 0..5 { step(&mut w, Input::default()); }
        let m = &mut w.mobs[0];
        m.set(Mode::Windup);
        (m.t, m.since) = (9., 9.);
        step(&mut w, Input::default());
        let met = w.events.iter().find(|e| e.kind == Ev::Parried).copied().expect("it was not parried");
        wait(&mut w, 1.);
        assert_eq!((met.parry_sparks(), saw(&w, Ev::Ignite)), (!wood, !wood), "of wood: {wood}");
    }
}
#[test]
fn a_thousand_sparks_on_a_dry_floor_start_no_fire() {
    use gem_core::flakes::{Flakes, How};
    let (mut flew, mut hot) = (0, 0);
    for n in 0..100 {
        let mut w = with(&[]);
        guard(&mut w, 9.3 + n as f32 * 0.004, 7.3, true);
        for k in 0..80 {
            hold(&mut w);
            step(&mut w, Input { attack: k == 0, ..Default::default() });
            // What runs out of the guard would burn, and is wiped up: the floor stays dry.
            if cells(&w, Stuff::Tallow) > 0 { w.pools = { let mut o = with(&[]); o.pools.rev = w.pools.rev; o.pools }; }
            hot += w.grains.iter().any(|g| g.stuff == Stuff::Iron && g.heat > 0.5) as u32;
        }
        flew += w.events.iter().filter(|e| e.kind == Ev::Off).filter_map(|e| Flakes::of(e.cells)).filter(|f| f.how == How::Glowing).map(|f| f.lost).sum::<u32>();
        assert!(!saw(&w, Ev::Ignite) && w.fires.is_empty(), "after {flew} sparks");
        if flew >= 1000 { break; }
    }
    assert!(flew >= 1000 && hot > 0, "{flew} sparks, and hot ones were about in {hot} steps");
}

// ------------------------------------------------------------ the hook
#[test]
fn with_the_hook_an_edge_wears_half_as_fast_and_half_of_it_is_left_of_what_shatters() {
    let left = |relics: &[Relic], s: Stuff| { let mut w = with(relics); w.lab_edge(s); to_wall(&mut w); for _ in 0..3 { swing(&mut w, UP); if s == Stuff::Gem { break; } } w.player.gear.bound.edges[0].map_or(0, |e| e.left) };
    let (without, hook) = (EDGE_TAKES - left(&[], Stuff::Bone), EDGE_TAKES - left(&[Relic::Hook], Stuff::Bone));
    assert!(without > 20 && hook.abs_diff(without / 2) <= 3, "{without} worn off without it, {hook} with");
    assert_eq!((left(&[], Stuff::Gem), left(&[Relic::Hook], Stuff::Gem)), (0, EDGE_TAKES / 2));
}
#[test]
fn with_the_hook_a_wooden_edge_burns_twice_as_long() {
    let left = |relics: &[Relic]| { let mut w = with(relics); w.lab_edge(Stuff::Wood); w.lab_blade(); wait(&mut w, 8.); EDGE_TAKES - w.player.gear.bound.edges[0].unwrap().left };
    let (without, hook) = (left(&[]), left(&[Relic::Hook]));
    assert!(without > 40 && hook.abs_diff(without / 2) <= 1, "{without} and {hook}");
}
#[test]
fn with_the_hook_a_dip_does_for_twice_the_blows() {
    let blows = |relics: &[Relic]| { let mut w = with(relics); w.lab_pour(Stuff::Bile, 9.5, 7.3); for k in 0..80 { step(&mut w, Input { attack: k == 0, pitch: -0.9, ..Default::default() }); } w.player.gear.bound.coats[0].expect("dipped").left };
    assert_eq!((blows(&[]), blows(&[Relic::Hook])), (COAT_LASTS, COAT_LASTS * 2));
    // Oil flares once, and with the hook there is enough for another.
    let flares = |relics: &[Relic]| {
        let mut w = with(relics);
        w.lab_pour(Stuff::Oil, 9.5, 7.3);
        for k in 0..80 { step(&mut w, Input { attack: k == 0, pitch: -0.9, ..Default::default() }); }
        at(&mut w, 5.5, 5.5);
        let mut n = 0;
        while w.player.gear.bound.coats[0].is_some() && n < 9 { w.mobs.clear(); guard(&mut w, 5.5, 4.3, false); w.lab_blade(); swing(&mut w, UP); n += 1; }
        n
    };
    assert_eq!((flares(&[]), flares(&[Relic::Hook])), (1, 2));
}
/// Poison is counted: a blade holds twice as much of it with the hook, and all of that came off the floor.
#[test]
fn with_the_hook_a_blade_holds_more_poison_and_makes_none() {
    let dose = tuning::poison::COAT / COAT_LASTS as f32;
    let dips = |relics: &[Relic], pours: usize| {
        let mut w = with(relics);
        for _ in 0..pours { w.lab_pour(Stuff::Venom, 9.5, 7.3); }
        let lies = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Venom).map(|c| c.deep).sum::<f32>();
        let was = lies(&w);
        for k in 0..80 { step(&mut w, Input { attack: k == 0, pitch: -0.9, ..Default::default() }); }
        let left = w.player.gear.bound.coats[0].map_or(0, |c| c.left);
        assert!(left as f32 * dose <= was - lies(&w) + 0.01, "{left} blows of {dose} out of {}", was - lies(&w));
        left
    };
    assert_eq!((dips(&[], 6), dips(&[Relic::Hook], 6)), (COAT_LASTS, COAT_LASTS * 2));
}
#[test]
fn with_the_hook_a_mend_takes_half_the_iron_and_makes_none() {
    let mend = |relics: &[Relic]| {
        let mut w = with(relics);
        w.lab_gear(0.8, false, false);
        w.lab_store(Stuff::Iron, 200);
        (w.player.ether, w.player.craft.power) = (50., Power::Mend);
        for _ in 0..3 { step(&mut w, Input { power: true, pitch: 1.2, ..Default::default() }); }
        step(&mut w, Input { pitch: 1.2, ..Default::default() });
        assert_eq!(w.player.gear.dull[0], 0.);
        200 - w.player.craft.store.of(Stuff::Iron)
    };
    assert_eq!((mend(&[]), mend(&[Relic::Hook])), (MEND_TAKES / 2, MEND_TAKES / 4));
}

// ------------------------------------------------------------ pairs
#[test]
fn cold_iron_splits_what_the_cold_has_hold_of() {
    let worn = |relics: &[Relic], cold: bool| {
        let mut w = with(relics);
        guard(&mut w, 9.5, 7.3, true);
        let (had, tried) = (all(&w), w.fate.tries());
        if cold { kick(&mut w, UP); }
        // Wherever he was thrown to.
        w.mobs[0].x = 9.5; w.mobs[0].y = 7.3;
        hold(&mut w);
        swing(&mut w, UP);
        // Sparks off his plates are a find, and that is paid for.
        let paid = (w.fate.tries() - tried) as f32 * tuning::fate::PAYS;
        assert!((all(&w) - paid - had).abs() < 0.05, "ether is only moved: {had} then {}, and {paid} for what was found", all(&w));
        // The iron; what is quilted under it is not brittle.
        w.mobs[0].body.plated
    };
    let (both, boot) = (worn(&[Relic::Glove, Relic::Flint], true), worn(&[Relic::Glove], true));
    let (warm, plain) = (worn(&[Relic::Glove, Relic::Flint], false), worn(&[], false));
    assert_eq!(both, 0, "every brittle plate");
    assert!(boot > 100 && warm > 100 && warm.abs_diff(plain) < 60, "boot alone leaves {boot}, a warm guard keeps {warm} of {plain}");
}
#[test]
fn cold_iron_breaks_a_frozen_door_down() {
    for (relics, down) in [(&[Relic::Glove, Relic::Flint][..], true), (&[Relic::Glove], false)] {
        let mut w = World::lab_door(1, Biome::Timber);
        w.player.relics = relics.to_vec();
        w.mobs.clear();
        let a = w.player.face;
        kick(&mut w, a);
        let i = (0..w.floor.doors.len()).find(|i| w.iced(*i)).expect("kicked, it is frozen shut");
        // A guard in the way of the blade, for the iron.
        let c = w.floor.doors[i].center();
        guard(&mut w, c.0 - a.cos() * 0.8, c.1 - a.sin() * 0.8, true);
        at(&mut w, c.0 - a.cos() * 1.9, c.1 - a.sin() * 1.9);
        swing(&mut w, a);
        assert_eq!(w.floor.doors[i].broken, down, "{relics:?}");
    }
}
#[test]
fn the_full_count_puts_an_edge_of_what_you_lack_in_every_chest() {
    let open = |relics: &[Relic]| {
        let mut w = with(relics);
        for s in [Stuff::Iron, Stuff::Bone, Stuff::Wood, Stuff::Gem] { w.lab_store(s, 50); }
        w.floor.add_thing(ThingKind::Chest, 9.5, 7.6, 0);
        step(&mut w, Input::default());
        step(&mut w, Input { use_: true, ..Default::default() });
        assert!(saw(&w, Ev::Chest));
        (w.player.craft.store.of(Stuff::Stone), w.player.craft.store.all().map(|s| s.1).sum::<u16>())
    };
    assert_eq!(open(&[Relic::Chit, Relic::Hook]), (EDGE_TAKES, 200 + EDGE_TAKES));
    assert_eq!((open(&[Relic::Chit]), open(&[Relic::Hook])), ((0, 200), (0, 200)));
}
#[test]
fn every_relic_has_one_pair_and_a_shop_can_sell_each() {
    for r in Relic::ALL { assert_eq!(Pair::ALL.iter().filter(|p| p.of().contains(r)).count(), 1, "{r:?}"); assert!((0..40).any(|s| data::shop_relics(s, 1, &[]).contains(r)), "{r:?}"); }
}
/// What the lost relics showed is there for anybody who puts the lantern out.
#[test]
fn cracks_and_veins_show_in_the_dark_to_somebody_with_no_relics() {
    let mut w = with(&[]);
    let mut seen = vec![];
    for (oil, up) in [(90., true), (30., true), (12., true), (12., false)] { (w.player.oil, w.player.lamp_up, w.player.raise) = (oil, up, 1.); seen.push((w.band(), w.sees_veins(), w.sees_cracks())); }
    assert!(!seen[0].1 && !seen[0].2, "{seen:?}");
    assert!(seen.iter().any(|s| s.1) && seen[3].2, "{seen:?}");
}

// ------------------------------------------------------------ delvers
#[test]
fn the_tomb_robber_brings_a_gemstone_edge_and_a_lantern_that_drips() {
    let (mut w, mut v) = (World::new(404, Delver::Robber), World::new(404, Delver::Vagrant));
    assert_eq!(w.player.gear.bound.edges[0].map(|e| (e.stuff, e.left)), Some((Stuff::Gem, EDGE_TAKES)));
    assert_eq!(w.player.craft.store.of(Stuff::Gem), EDGE_TAKES);
    assert!(v.player.gear.bound.edges[0].is_none() && v.player.craft.store.all().next().is_none());
    // The price of it: a floor awake, and oil on it instead of in the lantern.
    assert!(w.alarm > v.alarm && w.player.gems == 0);
    for w in [&mut w, &mut v] { w.mobs.clear(); wait(w, 20.); }
    assert!(w.player.oil < v.player.oil - 8., "{} against {}", w.player.oil, v.player.oil);
    assert!(cells(&w, Stuff::Oil) > cells(&v, Stuff::Oil), "and it lies where it was walked");
    // It cuts deeper, and goes to pieces on iron.
    let cut = |who: Delver| { let k = World::new(404, who); let mut w = with(&[]); w.player.gear = k.player.gear.clone(); guard(&mut w, 9.5, 7.3, false); w.mobs[0].strip(&[gem_matter::Zone::Held, gem_matter::Zone::Head]); swing(&mut w, UP); let hurt = 40 - w.mobs[0].hp; w.mobs.clear(); at(&mut w, 9.5, 8.5); to_wall(&mut w); swing(&mut w, UP); (hurt, w.player.gear.bound.edges[0].is_some()) };
    let (gem, iron) = (cut(Delver::Robber), cut(Delver::Vagrant));
    assert!(gem.0 > iron.0 && !gem.1, "{gem:?} {iron:?}");
}
#[test]
fn the_pilgrim_can_mend_from_the_first_step_and_wakes_the_floor_twice_over() {
    let kit = |who: Delver| { let w = World::new(404, who); (w.player.craft.power, w.player.lives, w.player.ether) };
    assert_eq!(kit(Delver::Pilgrim), (Power::Mend, 4, 40.));
    assert_eq!(kit(Delver::Vagrant), (Power::Set, 3, 0.));
    // Two mends can be paid for, and a third cannot.
    let k = World::new(404, Delver::Pilgrim).player;
    let mut w = with(&[]);
    (w.player.craft, w.player.ether) = (k.craft.clone(), k.ether);
    for n in 0..3 {
        w.lab_gear(0.8, false, false);
        for _ in 0..3 { step(&mut w, Input { power: true, pitch: 1.2, ..Default::default() }); }
        step(&mut w, Input { pitch: 1.2, ..Default::default() });
        assert_eq!(w.player.gear.dull[0] == 0., n < 2, "mend {n}, {} ether left", w.player.ether);
    }
    let gem = |who: Delver| { let mut w = World::new(404, who); w.mobs.clear(); let (x, y) = (w.player.x, w.player.y); w.floor.add_thing(ThingKind::Gem, x, y - 0.5, 0); let was = w.alarm; for k in 0..4 { step(&mut w, Input { use_: k == 1, ..Default::default() }); } w.alarm - was };
    assert!((gem(Delver::Pilgrim) - 2. * gem(Delver::Vagrant)).abs() < 0.05 && gem(Delver::Vagrant) > 0.5);
}
#[test]
fn the_others_bring_no_matter() {
    for who in [Delver::Vagrant, Delver::Ratcatcher, Delver::Courier] { let w = World::new(9, who); assert!(w.player.craft.store.all().next().is_none() && w.player.gear.bound == Default::default() && !w.player.gear.cracked && w.player.ether == 0. && w.player.craft.power == Power::Set, "{who:?}"); }
}

// ------------------------------------------------------------ a commission
/// In front of the counter on floor one, alone. The first seed whose man wants something that is not wood.
fn shop(seed: u32) -> World {
    let mut w = World::new(seed, Delver::Vagrant);
    w.mobs.clear();
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Shopkeeper).expect("a shop").clone();
    // Whichever side of him is floor.
    let a = (0..16).map(|k| k as f32 * std::f32::consts::TAU / 16.).find(|a| nav::ray(&w.floor, t.x, t.y, *a, 1.4) >= 1.3 && w.floor.tile(t.x + a.cos() * 1.1, t.y + a.sin() * 1.1).open()).expect("room in front of him");
    at(&mut w, t.x + a.cos() * 1.1, t.y + a.sin() * 1.1);
    // Nothing else within reach to be asked about.
    for o in &mut w.floor.things { if o.kind == ThingKind::Stand { o.gone = true; } }
    ask(&mut w, 0., false);
    w
}
fn ask(w: &mut World, pitch: f32, use_: bool) { let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Shopkeeper).unwrap(); let a = (t.y - w.player.y).atan2(t.x - w.player.x); step(w, Input { aim: Some(a), pitch, use_, ..Default::default() }); step(w, Input { aim: Some(a), pitch, ..Default::default() }); }
fn said(w: &World) -> (String, bool) { w.prompt.as_ref().map(|p| (p.text.clone(), p.ok)).unwrap_or_default() }

#[test]
fn he_pays_once_a_floor_for_a_handful_of_what_he_is_short_of() {
    let mut w = shop(404);
    let c = w.wanted().expect("he wants something");
    let (text, ok) = said(&w);
    assert!(text.contains(c.stuff.row().name) && text.contains("wants") && !ok, "{text}");
    ask(&mut w, 0., true);
    assert_eq!((w.player.gems, w.wanted()), (0, Some(c)), "for nothing he gives nothing");
    w.lab_store(c.stuff, STORE_HOLDS);
    let alarm = w.alarm;
    ask(&mut w, 0., false);
    assert!(said(&w).1 && said(&w).0.starts_with("Give"), "{:?}", said(&w));
    ask(&mut w, 0., true);
    assert_eq!((w.player.gems, w.stats.taken, w.player.craft.store.of(c.stuff)), (PAYS, PAYS, STORE_HOLDS - ASKS));
    assert!(w.alarm <= alarm + 0.05, "nobody heard it");
    // Once.
    for _ in 0..5 { ask(&mut w, 0., true); ask(&mut w, -1., true); }
    assert_eq!((w.player.gems, w.wanted()), (PAYS, None));
    assert_eq!(said(&w), ("He has nothing to tell you".into(), false));
}
#[test]
fn a_commission_never_hides_what_else_he_does() {
    let mut w = shop(404);
    let c = w.wanted().unwrap();
    let what = c.stuff.row().name;
    w.player.items = vec![Item::Gloom];
    w.player.known.clear();
    w.player.gems = 1;
    // Nothing to hand over: he names things, and says what he would like.
    ask(&mut w, 0., false);
    let (t, ok) = said(&w);
    assert!(ok && t.starts_with("Have him name") && t.contains(what), "{t}");
    // Both: looking up is the one and looking down is the other, and either says so of the other.
    w.lab_store(c.stuff, ASKS);
    ask(&mut w, 0., false);
    let (t, ok) = said(&w);
    assert!(ok && t.starts_with("Have him name") && t.contains("Look down"), "{t}");
    ask(&mut w, -0.8, false);
    let (t, ok) = said(&w);
    assert!(ok && t.starts_with("Give him") && t.contains("Look up") && t.contains("Have him name"), "{t}");
    let mut other = w.clone();
    ask(&mut other, 0., true);
    assert!(other.knows(Item::Gloom) && other.player.gems == 0 && other.wanted().is_some());
    ask(&mut w, -0.8, true);
    assert!(!w.knows(Item::Gloom) && w.player.gems == 1 + PAYS && w.wanted().is_none());
    // With an empty purse there is only one thing to be had, wherever one looks.
    let mut w = shop(404);
    w.player.items = vec![Item::Gloom];
    w.player.known.clear();
    w.lab_store(c.stuff, ASKS);
    ask(&mut w, 0., false);
    assert!(said(&w).0.contains("After that: Have him name"), "{:?}", said(&w));
    ask(&mut w, 0., true);
    assert_eq!(w.player.gems, PAYS);
}
/// It is there to be had: whatever he asks for, on every floor of a hundred runs, was walked to and broken or killed for, and
/// there was enough of it.
#[test]
fn he_asks_only_for_what_the_floor_holds_and_a_store_takes() {
    let sum = std::sync::Mutex::new((0, 0, std::collections::BTreeMap::new(), vec![], vec![]));
    gem_asked::map(gem_asked::seeds(100), |seed| {
        let mut w = World::new(seed * 7919 + 5, Delver::Vagrant);
        for depth in 1..=FLOORS {
            if depth > 1 { let text = w.checkpoint().replace(&format!("depth={}", w.depth), &format!("depth={depth}")); w = World::resume(&text).unwrap(); }
            sum.lock().unwrap().1 += w.floor.things.iter().any(|t| t.kind == ThingKind::Shopkeeper) as u32;
            let Some(c) = w.wanted() else { continue };
            // The same dice, the same man.
            let again = World::resume(w.checkpoint()).unwrap().wanted();
            let got = gather(w.clone(), c.stuff);
            let mut n = sum.lock().unwrap();
            n.0 += 1;
            n.4.push((got, c.stuff.row().name, seed, depth));
            *n.2.entry(c.stuff.row().name).or_insert(0) += 1;
            if c.stuff.hone().is_none() || c.grains > STORE_HOLDS || c.gems != PAYS || again != Some(c) || got < c.grains { n.3.push(format!("seed {seed} floor {depth}: {got} grains of {}, {c:?}, {again:?}", c.stuff.row().name)); }
        }
    });
    let (asked, floors, kinds, wrong, mut least) = sum.into_inner().unwrap();
    println!("{asked} of {floors} shops asked: {kinds:?}");
    least.sort_unstable();
    println!("least gathered, of {} looked for: {:?}", ASKS * 2, &least[..least.len().min(12)]);
    assert!(wrong.is_empty(), "{} of {asked}: {wrong:#?}", wrong.len());
    if gem_asked::all("how often each kind is requested over 100 runs") { assert!(asked * 10 >= floors * 9 && kinds.len() >= 3, "{asked} of {floors}: {kinds:?}"); }
}
/// Walks about the floor breaking whatever has any of it, most first, until there is twice what he asks.
fn gather(mut w: World, s: Stuff) -> u16 {
    w.player.weapons.push(Weapon::Axe);
    w.equip(Weapon::Axe);
    w.mobs.retain(|m| m.kind != MobKind::Warden);
    // Nor does the ground give way: what is asked is what there is on this floor.
    for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Slab) { t.gone = true; }
    let walk = w.floor.reachable(false);
    let has = |f: gem_matter::Figure| gem_matter::plan(f).slots.iter().filter(|q| q.stuff == s).count();
    let mut places: Vec<(usize, f32, f32, bool)> = w.mobs.iter().filter(|m| m.fightable()).map(|m| (has(m.figure()), m.x, m.y, false))
        .chain(w.floor.things.iter().filter(|t| map::is_breakable(t.kind)).map(|t| (props::stance(t).map_or(0, |f| has(f.0)), t.x, t.y, false)))
        .chain(w.floor.things.iter().filter(|t| t.kind == ThingKind::Vein && s == Stuff::Gem).map(|t| (9999, t.x, t.y, true))).filter(|p| p.0 > 0).collect();
    places.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (_, x, y, vein) in places {
        let Some(a) = (0..16).map(|k| k as f32 * std::f32::consts::TAU / 16.).find(|a| { let (px, py) = (x + a.cos() * 0.9, y + a.sin() * 0.9); walk[w.floor.idx(px, py)] && nav::clear(&w.floor, px, py, x + a.cos() * 0.5, y + a.sin() * 0.5, false) }) else { continue };
        if vein { (w.player.lamp_up, w.player.raise) = (false, 0.); }
        for k in 0..240 {
            at(&mut w, x + a.cos() * 0.9, y + a.sin() * 0.9);
            w.player.safe_until = w.time + 1.;
            w.phase = Phase::Play;
            step(&mut w, Input { attack: !vein && k < 180 && k % 6 == 0, use_: vein && k == 3, aim: Some(a + std::f32::consts::PI), pitch: -0.3, ..Default::default() });
            if w.player.craft.store.of(s) >= ASKS * 2 { return w.player.craft.store.of(s); }
        }
        w.events.clear();
    }
    w.player.craft.store.of(s)
}
#[test]
fn he_says_what_he_is_short_of_when_you_walk_in() {
    let mut w = World::new(404, Delver::Vagrant);
    let c = w.wanted().unwrap();
    let r = w.floor.rooms.iter().find(|r| r.kind == RoomKind::Shop).unwrap().id;
    w.mobs.clear();
    wait(&mut w, 1.5);
    let (x, y) = (0..w.floor.w * w.floor.h).map(|i| ((i % w.floor.w) as f32 + 0.5, (i / w.floor.w) as f32 + 0.5)).find(|p| w.floor.room_of(p.0, p.1) == r as i32 && w.floor.tile(p.0, p.1) == Tile::Floor && w.floor.flags[w.floor.idx(p.0, p.1)] & map::SOLID == 0).unwrap();
    at(&mut w, x, y);
    wait(&mut w, 0.1);
    assert!(w.notice.contains(&format!("short of {}", c.stuff.row().name)), "{}", w.notice);
}

// ------------------------------------------------------------ kept
/// Pays and goes down: the next floor writes the next save.
fn go_down(w: &mut World) {
    w.player.gems = 99;
    let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).unwrap().clone();
    let (o, d) = (s.out(), w.depth);
    at(w, s.x + o.0 * 0.8, s.y + o.1 * 0.8);
    w.mobs.clear();
    let a = (-o.1).atan2(-o.0);
    for k in 0..6 { step(w, Input { aim: Some(a), use_: k == 5, ..Default::default() }); }
    assert_eq!(w.depth, d + 1, "{:?}", w.prompt);
}
#[test]
fn all_of_it_is_kept_and_an_old_save_still_loads() {
    let mut w = World::new(404, Delver::Robber);
    assert_eq!(World::resume(w.checkpoint()).unwrap().player.gear.bound, w.player.gear.bound);
    w.player.relics = vec![Relic::Hook, Relic::Glove, Relic::Flint];
    w.lab_edge(Stuff::Bile);
    w.player.gear.bound.coats[0].as_mut().unwrap().left = COAT_LASTS * 2;
    go_down(&mut w);
    let r = World::resume(w.checkpoint()).unwrap();
    assert_eq!(r.checkpoint(), w.checkpoint());
    assert_eq!((r.player.relics.clone(), r.player.gear.bound.clone(), r.player.gear.cracked, &r.player.craft.store, r.wanted()), (w.player.relics.clone(), w.player.gear.bound.clone(), true, &w.player.craft.store, w.wanted()));
    // He remembers that he has paid, if whoever saves says so.
    assert!(w.wanted().is_some());
    let paid = World::resume(&w.checkpoint().replace("paid=0", "paid=1")).unwrap();
    assert!(paid.wanted().is_none() && paid.checkpoint().contains("paid=1"));
}
/// A line as it was written before any of this, by a Pilgrim with the three relics that are gone. Their places have the new ones.
#[test]
fn a_save_from_before_the_new_relics_loads() {
    let old = "gem1 seed=404 cycle=0 depth=2 delver=4 lives=3 max=4 gems=5 oil=61.5 lamp=1 slots=16 weapon=0 weapons=0,3 items=1 known=2 relics=1,2,3 charge= deeds= taken=9 spent=3 lost=1 kills=4 rooms=12 seconds=200.5 lore=404 books=0 charges=6 ether=12.5 stolen=0 dull=0.2,0,0,0,0 plates=none cracked=0 edges=none coats=none store=Bone:77 power=0";
    let mut w = World::resume(old).expect("an old save");
    w.audit().unwrap();
    assert_eq!((w.depth, w.player.lives, w.player.gems, w.player.ether, w.player.craft.store.of(Stuff::Bone)), (2, 3, 5, 12.5, 77));
    assert_eq!(w.player.relics, vec![Relic::Hook, Relic::Glove, Relic::Flint]);
    // What a delver brings is brought once, and not again by loading.
    assert!(w.player.craft.power == Power::Set && w.player.craft.store.of(Stuff::Iron) == 0);
    assert!(w.wanted().is_some(), "the man on that floor asks all the same");
    for _ in 0..120 { step(&mut w, Input::default()); }
    // From before stores, edges and gear, too.
    let older = old.split(" dull=").next().unwrap();
    World::resume(older).expect("an older one").audit().unwrap();
}
