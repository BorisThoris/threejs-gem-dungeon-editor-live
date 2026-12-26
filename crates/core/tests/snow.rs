//! Snow as matter: it goes by the warmth where it is, whoever made that.
use gem_core::sky::Weather;
use gem_core::state::*;
use gem_core::{World, glade};
use gem_core::snow::Flakes;

const COLD: Weather = Weather { hour: 12., cloud: 0.5, rain: 0., snow: 0., mist: 0., wind: 1., warm: -5. };
const SNOWS: Weather = Weather { snow: 1., cloud: 1., ..COLD };
const THAW: Weather = Weather { warm: 5., ..COLD };
fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); w.audit().unwrap(); } }
fn deep(w: &World) -> usize { w.snow.cells.iter().filter(|c| c.deep > 0).count() }

#[test]
fn it_falls_lies_where_it_stays_and_thaws_in_islands() {
    let mut w = World::lab_glade(3, SNOWS);
    run(&mut w, 60.);
    let all = deep(&w);
    assert!(w.sky.lying > 0.4 && all > 10_000, "{} {all}", w.sky.lying);
    // None under a roof, and none on warm ground.
    for c in 0..w.snow.cells.len() { let p = w.pools.spot(c as u32); if w.floor.tile(p.0, p.1).open() && !w.floor.under_sky(p.0, p.1) { assert_eq!(w.snow.cells[c].deep, 0, "{p:?}"); } }
    w.sky.fix(Some(THAW));
    let mut t = 0.;
    while deep(&w) > all / 2 { run(&mut w, 2.); t += 2.; assert!(t < 300., "it never goes"); }
    // Torn, and wet where it has gone.
    let wet = w.snow.cells.iter().filter(|c| c.deep == 0 && c.wet > 40).count();
    assert!(deep(&w) > all / 4 && wet > 500, "{} of {all}, {wet} wet", deep(&w));
    assert!(w.sky.lying > 0.02);
    run(&mut w, 600.);
    assert_eq!((deep(&w), w.sky.lying), (0, 0.));
}
/// No rain falls, and there is water in the hollows all the same. It dries when the last snow has gone, and in frost there is none.
#[test]
fn what_melts_runs_together_in_the_hollows() {
    let stands = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == gem_matter::Stuff::Water && { let (x, y) = w.pools.spot(c.at); w.floor.under_sky(x, y) && w.floor.tile(x, y) != gem_core::map::Tile::Water }).count();
    let mut w = World::lab_glade(3, COLD);
    (w.player.x, w.player.y) = (4., 40.);
    w.lab_snow(0., 0.8, 0.8);
    let before = stands(&w);
    run(&mut w, 60.);
    assert_eq!(stands(&w), before, "in frost nothing runs");
    w.sky.fix(Some(THAW));
    let (mut most, mut t) = (0, 0.);
    while w.snow.all > 0 { run(&mut w, 5.); most = most.max(stands(&w)); t += 5.; assert!(t < 900., "it never goes"); }
    println!("{before} cells of water before, {most} at the most, gone after {t} s");
    assert!(most > before + 50, "{before} and then {most}");
    run(&mut w, 300.);
    assert!(stands(&w) <= before, "{}", stands(&w));
}
#[test]
fn a_fire_in_january_melts_its_ring_and_warm_ground_never_whitens() {
    let mut w = World::lab_glade(3, COLD);
    let d = glade::DELL;
    w.sky_warms(d.0 + 6., d.1, 2.5);
    (w.player.x, w.player.y) = (4., 40.);
    w.lab_snow(0., 0.6, 0.6);
    assert_eq!(w.snow.at(d.0 + 6., d.1).deep, 0);
    let (near, far) = (|w: &World| w.snow_at(d.0 + 1.2, d.1), |w: &World| w.snow_at(d.0 - 5., d.1));
    let was = (near(&w), far(&w));
    assert!(was.0 > 0.2 && was.1 > 0.2, "{was:?}");
    for _ in 0..20 { w.lab_light(d.0, d.1); run(&mut w, 2.); }
    assert!(near(&w) < was.0 * 0.4 && (far(&w) - was.1).abs() < 0.05, "{was:?} {} {}", near(&w), far(&w));
    // Out, and the melt sets. At five below a soaked cell takes thirty two seconds, and the ground has to cool first.
    w.fires.clear();
    let wet = |w: &World| (w.snow.cells.iter().filter(|c| c.wet > 0).count(), w.snow.cells.iter().map(|c| c.wet).max());
    let mut went = vec![wet(&w)];
    for _ in 0..6 { run(&mut w, 10.); went.push(wet(&w)); }
    println!("wet cells and the wettest, every ten seconds: {went:?}");
    assert!(went[0].0 > 0 && went[6].0 == 0, "{went:?}");
}
#[test]
fn feet_pack_it_and_frost_makes_glaze_of_what_was_wet() {
    let mut w = World::lab_glade(3, COLD);
    w.lab_snow(0., 0.7, 0.7);
    let (x, y) = (w.player.x, w.player.y);
    let was = w.snow.at(x, y);
    for _ in 0..240 { w.step(&Input { mx: 0., my: -1., ..Default::default() }); }
    let marks = w.snow.cells.iter().filter(|c| c.packed > 30).count();
    assert!(marks >= 4 && was.deep > 0, "{marks} marks");
    w.sky.fix(Some(THAW));
    run(&mut w, 45.);
    assert!(!w.snow.cells.iter().any(|c| c.packed >= 200) && w.snow.cells.iter().any(|c| c.wet > 100));
    w.sky.fix(Some(COLD));
    run(&mut w, 30.);
    let glaze = w.snow.cells.iter().filter(|c| c.deep > 0 && c.packed >= 200).count();
    assert!(glaze > 300, "{glaze}");
}
#[test]
fn it_is_the_same_twice_and_a_save_brings_it_back() {
    let go = || { let mut w = World::lab_glade(5, SNOWS); run(&mut w, 40.); w.sky.fix(Some(THAW)); run(&mut w, 20.); w };
    let (a, b) = (go(), go());
    assert_eq!(a.snow.cells, b.snow.cells);
    // The land itself: what a save says is one number, and the islands are where they were laid.
    let mut w = World::lab_land(7);
    w.lab_snow(0.5, 0.3, 0.8);
    let lying = w.snow.all as f32 / gem_core::tuning::snow::FULL / w.snow.cells.len() as f32;
    let bare = w.snow.cells.iter().filter(|c| c.deep == 0).count();
    println!("{} cells, {bare} bare, {lying:.3} deep, {} bytes", w.snow.cells.len(), w.snow.cells.len() * std::mem::size_of::<Flakes>());
    assert!(bare > w.snow.cells.len() / 5 && bare < w.snow.cells.len());
}
/// Nobody told a bomb what snow is, nor the snow what a fire is.
#[test]
fn a_bomb_tears_a_hole_and_what_flew_is_snow_again() {
    let mut w = World::lab_glade(3, COLD);
    w.lab_snow(0., 0.7, 0.7);
    let d = glade::DELL;
    (w.player.x, w.player.y) = (4., 40.);
    let (was, all, bare) = (w.snow.at(d.0, d.1), w.snow.all, deep(&w));
    w.lab_bomb(d.0, d.1);
    let mut most = 0;
    for _ in 0..90 { w.step(&Input::default()); w.audit().unwrap(); most = most.max(w.grains.iter().filter(|g| g.stuff == gem_matter::Stuff::Ice).count()); }
    run(&mut w, 6.);
    let left = w.snow.at(d.0, d.1);
    println!("{was:?} to {left:?}, {most} in the air, {all} deep in all and {} after, {bare} cells and {}", w.snow.all, deep(&w));
    assert!(most > 50 && left.deep < was.deep / 2);
    assert!(w.snow.all <= all && w.snow.all as f32 > all as f32 * 0.97, "{all} {}", w.snow.all);
    assert!(!w.grains.iter().any(|g| g.stuff == gem_matter::Stuff::Ice), "none is left lying as anything else");
}
/// Nothing under a roof knows of it, and nothing there costs anything.
#[test]
fn below_there_is_none() {
    let mut w = World::new(7, gem_core::data::Delver::ALL[0]);
    w.sky.fix(Some(SNOWS));
    run(&mut w, 5.);
    assert!(w.snow.cells.is_empty() && w.snow_at(w.player.x, w.player.y) == 0.);
}

/// A barrel with nothing near it, a fire beside another, and a tree: where they stand in the glade, with snow on all of it.
fn stood(secs: f32) -> (World, [usize; 3]) {
    use gem_core::map::ThingKind;
    let mut w = World::lab_glade(3, COLD);
    let d = glade::DELL;
    (w.player.x, w.player.y) = (4., 40.);
    let far = w.floor.add_thing(ThingKind::Barrel, d.0 - 5., d.1, 0).id;
    let near = w.floor.add_thing(ThingKind::Barrel, d.0 + 1.2, d.1, 0).id;
    let tree = w.floor.add_thing(ThingKind::Oak, d.0 - 5., d.1 + 6., 0).id;
    w.lab_snow(0., 0.6, 0.6);
    run(&mut w, secs);
    (w, [far, near, tree])
}
/// All of it there is: on the ground, on what is not like the rest, and in the air.
fn all(w: &World) -> u64 { w.snow.all + 24 * w.grains.iter().filter(|g| g.stuff == gem_matter::Stuff::Ice).count() as u64 }

#[test]
fn it_lies_on_what_nobody_touched_and_is_kept_nowhere() {
    let (mut w, [far, near, tree]) = stood(6.);
    assert!(w.snow.caps.is_empty(), "{:?}", w.snow.caps);
    let on = [far, near, tree].map(|i| w.snow_on(i).deep);
    assert!(on.iter().all(|d| *d > 80), "{on:?}");
    // What comes later has none yet, and gets it as it falls.
    let late = w.floor.add_thing(gem_core::map::ThingKind::Crate, w.floor.things[far].x, w.floor.things[far].y - 2., 0).id;
    run(&mut w, 5.);
    assert_eq!(w.snow_on(late).deep, 0);
    w.sky.fix(Some(SNOWS));
    run(&mut w, 30.);
    assert!(w.snow_on(late).deep > 20, "{:?}", w.snow_on(late));
}
#[test]
fn a_fire_beside_a_barrel_bares_its_top_and_no_other() {
    let (mut w, [far, near, _]) = stood(1.);
    let was = w.snow_on(far).deep;
    let d = glade::DELL;
    for _ in 0..15 { w.lab_light(d.0, d.1); run(&mut w, 2.); }
    println!("{was}, by the fire {:?}, away from it {:?}, kept for {}", w.snow_on(near), w.snow_on(far), w.snow.caps.len());
    assert!(w.snow_on(near).deep < was / 3 && w.snow_on(far).deep.abs_diff(was) < 12);
    // It stays bare when the fire is out, until snow falls.
    w.fires.clear();
    run(&mut w, 20.);
    assert!(w.snow_on(near).deep < was / 3);
}
#[test]
fn a_blow_shakes_it_down_and_none_is_made_or_lost() {
    // A crate, for what runs out of a struck barrel takes the snow it runs over. And the same glade where nobody strikes anything.
    let go = || {
        let (mut w, [far, _, tree]) = stood(1.);
        let i = w.floor.add_thing(gem_core::map::ThingKind::Crate, w.floor.things[far].x, w.floor.things[far].y - 3., 0).id;
        w.lab_snow(0., 0.6, 0.6);
        (w, [i, tree])
    };
    let ((mut w, struck), (mut calm, _)) = (go(), go());
    let mut fell = 0;
    for i in struck {
        let (was, before) = (w.snow_on(i).deep, all(&w));
        w.lab_chip(i);
        let (left, flies) = (w.snow_on(i).deep, w.grains.iter().filter(|g| g.stuff == gem_matter::Stuff::Ice).count());
        fell += all(&w) - before;
        run(&mut w, 8.);
        run(&mut calm, 8.);
        println!("{was} to {left}, {flies} fly, {fell} came down in all, {} more lies than where nobody struck", all(&w) as i64 - all(&calm) as i64);
        assert!(left < was / 2 && flies > 0 && fell > 0);
        assert_eq!(all(&w), all(&calm) + fell);
    }
    // What was shaken off is off in a save as well, to the last bit.
    let back = World::save_unpack(&w.save_pack()).0.expect("a save that reads");
    assert!(!w.snow.caps.is_empty() && back.snow.caps == w.snow.caps, "{:?}", w.save_differs(&back));
    // Broken, it has none, and nobody remembers it.
    w.lab_break(struck[0]);
    run(&mut w, 6.);
    assert!(w.snow_on(struck[0]).deep == 0 && !w.snow.caps.iter().any(|c| c.thing == struck[0]));
}
/// What is left of one that burnt down stands bare in the ring of its fire, until snow falls on that as well.
#[test]
fn what_burns_down_is_not_white_again() {
    let mut w = World::lab_glade(3, COLD);
    let d = glade::DELL;
    (w.player.x, w.player.y) = (4., 40.);
    let i = w.floor.add_thing(gem_core::map::ThingKind::Crate, d.0, d.1, 0).id;
    w.lab_snow(0., 0.6, 0.6);
    let mut t = 0.;
    while !w.floor.things[i].gone { w.lab_light(d.0, d.1); run(&mut w, 1.); t += 1.; assert!(t < 90., "it never burns down"); }
    w.fires.clear();
    run(&mut w, 10.);
    assert!(w.sky.lying > 0.3 && w.snow_over(d.0, d.1) == 0., "{} {}", w.sky.lying, w.snow_over(d.0, d.1));
    w.sky.fix(Some(SNOWS));
    run(&mut w, 40.);
    assert!(w.snow_over(d.0, d.1) > 0.15, "{}", w.snow_over(d.0, d.1));
}
/// By the hand of the player, and not only by the lab's.
#[test]
fn a_sword_in_a_trunk_brings_it_down() {
    let mut w = World::lab_glade(3, COLD);
    let d = glade::DELL;
    let tree = w.floor.add_thing(gem_core::map::ThingKind::Pine, d.0, d.1, 0).id;
    w.lab_snow(0., 0.6, 0.6);
    w.equip(gem_core::Weapon::Sword);
    w.lab_stand(d.0, d.1 + 1.25);
    w.player.face = -std::f32::consts::FRAC_PI_2;
    let was = w.snow_on(tree).deep;
    for _ in 0..90 { w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() }); }
    assert!(w.snow_on(tree).deep < was / 2, "{was} {:?}, {:?}", w.snow_on(tree), w.prop(tree).map(|p| p.body.left));
}
/// Felled, a tree lets all of it go, and what is left where it stood is bare.
#[test]
fn a_tree_that_goes_over_lets_it_all_go() {
    let (mut w, [_, _, tree]) = stood(1.);
    assert!(w.snow_on(tree).deep > 80);
    let before = all(&w);
    w.lab_fell(tree, 0.);
    assert!(w.snow_on(tree).deep == 0 && all(&w) > before + 2000, "{:?}, {before} {}", w.snow_on(tree), all(&w));
    run(&mut w, 12.);
    let at = (w.floor.things[tree].x, w.floor.things[tree].y);
    assert_eq!(w.snow_over(at.0, at.1), 0., "{:?}", w.floor.things[tree].kind);
}
/// Nothing is remembered on the land for what only stands there, however far one walks; and what burns there is bare from the start.
#[test]
fn a_walk_over_the_land_leaves_nothing_to_remember() {
    let mut w = World::lab_land(7);
    w.sky.fix(Some(COLD));
    let there = w.floor.things.len();
    w.lab_snow(0., 0.7, 0.7);
    for k in 0..60 * 60 { let a = (k / 600) as f32; w.step(&Input { mx: a.sin(), my: -a.cos(), ..Default::default() }); }
    let caps: Vec<_> = w.snow.caps.iter().map(|c| w.floor.things[c.thing].kind).collect();
    println!("{there} things and {} after, kept for {}: {caps:?}", w.floor.things.len(), caps.len());
    assert!(there > 300 && caps.len() < 20, "{caps:?}");
}
#[test]
fn a_brazier_that_burns_is_never_white() {
    let mut w = World::lab_glade(3, COLD);
    let d = glade::DELL;
    let i = w.floor.add_thing(gem_core::map::ThingKind::Brazier, d.0, d.1, 0).id;
    w.floor.things[i].on = true;
    run(&mut w, 1.);
    w.lab_snow(0., 0.6, 0.6);
    assert_eq!(w.snow_on(i).deep, 0);
    run(&mut w, 10.);
    assert_eq!(w.snow_on(i).deep, 0);
}
/// The glade in the frost with so much snow on all of it, and the tile in the middle of its shed.
fn shed(lying: f32) -> (World, usize) {
    let mut w = World::lab_glade(3, COLD);
    (w.player.x, w.player.y) = (4., 40.);
    w.lab_snow(0., lying, lying);
    let i = w.floor.idx(glade::SHED.0, glade::SHED.1);
    (w, i)
}
fn on_roofs(w: &World) -> u64 { w.snow.roofs.all.iter().map(|r| r.deep() as u64).sum() }
#[test]
fn a_roof_has_its_own_and_the_floor_below_has_none() {
    let (mut w, i) = shed(0.6);
    run(&mut w, 5.);
    let s = glade::SHED;
    assert!((w.roof_snow(i) - 0.6).abs() < 0.12 && w.snow_at(s.0, s.1) == 0., "{}", w.roof_snow(i));
    // It falls there, and is kept in a save.
    w.sky.fix(Some(SNOWS));
    run(&mut w, 30.);
    assert!(w.roof_snow(i) > 0.75, "{}", w.roof_snow(i));
    let back = World::save_unpack(&w.save_pack()).0.expect("a save that reads");
    assert!(back.snow.roofs.all == w.snow.roofs.all && w.save_differs(&back).is_none());
    // Gone, it is kept nowhere, and the roof is as light as it was.
    w.sky.fix(Some(Weather { warm: 25., ..THAW }));
    let mut t = 0;
    while !w.snow.roofs.all.is_empty() { run(&mut w, 10.); t += 1; assert!(t < 60, "{}", w.roof_snow(i)); }
}
#[test]
fn a_fire_in_the_room_thaws_the_roof_over_it() {
    let (mut w, i) = shed(0.6);
    let s = glade::SHED;
    let far = w.floor.idx(12.5, 12.5);
    for _ in 0..20 { w.lab_light(s.0, s.1); run(&mut w, 2.); }
    println!("over the fire {}, over the corner {}", w.roof_snow(i), w.roof_snow(far));
    assert!(w.roof_snow(i) < 0.1 && w.roof_snow(far) > 0.5);
}
/// A sound roof bears a winter like any other. A rotten one stood until it snowed.
#[test]
fn a_deep_winter_brings_a_rotten_shed_down() {
    let s = glade::SHED;
    let down = |lying: f32, share: f32| { let (mut w, _) = shed(lying); w.lab_rots(s.0, s.1, share); run(&mut w, 25.); (w.building.fallen.len(), w) };
    let shares: Vec<_> = { let (mut w, _) = shed(0.); run(&mut w, 1.); w.roof_shares(s.0, s.1).iter().map(|b| b.1).collect() };
    println!("asked of the bays without snow: {:?}", shares.iter().fold(0f32, |a, b| a.max(*b)));
    assert_eq!((down(0., 0.47).0, down(1., 1.).0), (0, 0));
    let (n, w) = down(1., 0.47);
    println!("{n} bays came down");
    assert!(n > 0);
    let back = World::save_unpack(&w.save_pack()).0.expect("a save that reads");
    assert!(w.save_differs(&back).is_none() && back.floor.under_sky((w.building.fallen[0] as i32 % w.floor.w) as f32 + 0.5, (w.building.fallen[0] as i32 / w.floor.w) as f32 + 0.5));
    // Where one was, one sees the sky, and what lay on it lies in there. What the slab threw at the floor beside it has melted.
    let mean = |i: usize| (0..16).map(|k| w.snow_at((i as i32 % w.floor.w) as f32 + (k % 4) as f32 / 4. + 0.1, (i as i32 / w.floor.w) as f32 + (k / 4) as f32 / 4. + 0.1)).sum::<f32>() / 16.;
    for i in &w.building.fallen {
        println!("{} of what lay there lies in the hole", mean(*i));
        assert!(w.sky.over(*i) && w.roof_snow(*i) == 0. && mean(*i) > 0.05);
    }
    assert!(on_loose(&w) > 0, "and the rest on the slabs");
}
fn on_loose(w: &World) -> u64 { w.snow.loads.iter().map(|l| l.much() as u64).sum() }
/// In depths of a cell, as what is poured is as much ice as a crumb. What came in before the roof was open lies on under the sky;
/// only the pond has ice of its own.
fn in_rooms(w: &World) -> u64 { (w.pools.cells.iter().filter(|c| c.stuff == gem_matter::Stuff::Ice && { let (x, y) = w.pools.spot(c.at); w.floor.tile(x, y) != gem_core::map::Tile::Water }).map(|c| c.deep).sum::<f32>() / gem_core::tuning::wet::DROP * 24.).round() as u64 }
#[test]
fn what_lay_on_a_roof_comes_down_on_the_slab_and_goes_with_it() {
    let (mut w, _) = shed(1.);
    let s = glade::SHED;
    let before = w.snow.all + on_roofs(&w);
    w.lab_rots(s.0, s.1, 0.47);
    run(&mut w, 25.);
    assert!(!w.building.fallen.is_empty());
    let on: Vec<f32> = w.lost.iter().filter(|l| l.rests && l.shard.is_some()).map(|l| w.snow_loose(l.id)).collect();
    println!("on what is loose: {on:?}");
    assert!(on.iter().any(|d| *d > 0.2));
    let after = all(&w) + on_roofs(&w) + on_loose(&w) + in_rooms(&w);
    println!("{before} before, {after} after: {} on the loose, {} as ice in the room", on_loose(&w), in_rooms(&w));
    assert!(before.abs_diff(after) < 2, "none is made or lost, but for what comes of adding up fractions");
    let back = World::save_unpack(&w.save_pack()).0.expect("a save that reads");
    assert!(back.snow.loads == w.snow.loads && w.save_differs(&back).is_none());
    // More falls on it, and thaws.
    let was = on_loose(&w);
    w.sky.fix(Some(SNOWS));
    run(&mut w, 40.);
    assert!(on_loose(&w) > was, "{was} and then {}", on_loose(&w));
    w.sky.fix(Some(Weather { warm: 25., ..THAW }));
    run(&mut w, 200.);
    assert!(w.snow.loads.is_empty(), "{}", on_loose(&w));
}
#[test]
fn off_a_steep_roof_it_goes_at_once_and_all_of_it_is_there() {
    for lying in [0.6, 1.] {
        let (mut w, i) = shed(lying);
        let s = glade::SHED;
        let (ground, roofs) = (w.snow.all, on_roofs(&w));
        run(&mut w, 5.);
        assert_eq!((w.snow.all, on_roofs(&w)), (ground, roofs), "off a level one it does not");
        w.lab_leans(s.0, s.1, 0.8);
        run(&mut w, 60.);
        println!("{roofs} on the roof, then {}; {ground} on the ground, then {}", on_roofs(&w), w.snow.all);
        assert!(lying > 0.9 || w.roof_snow(i) < 0.1);
        assert_eq!(all(&w) + on_roofs(&w), ground + roofs);
    }
}
/// As deep as it goes and trodden to ice, which no weather does.
#[test]
fn every_roof_of_the_land_bears_the_most_there_can_be() {
    let mut w = World::lab_land(7);
    w.sky.fix(Some(COLD));
    w.lab_snow(0., 1., 1.);
    for r in &mut w.snow.roofs.all { for f in &mut r.on { (f.deep, f.packed) = (255, 255); } }
    run(&mut w, 30.);
    let most = w.snow.roofs.all.iter().map(|r| { let (x, y) = ((r.tile as i32 % w.floor.w) as f32 + 0.5, (r.tile as i32 / w.floor.w) as f32 + 0.5); w.roof_shares(x, y).iter().fold(0f32, |a, b| a.max(b.1)) }).fold(0f32, f32::max);
    println!("the most that is asked of a bay: {most}");
    let fallen: Vec<_> = w.building.fallen.iter().map(|&i| (i as i32 % w.floor.w, i as i32 / w.floor.w, w.floor.room_at[i])).collect();
    assert!(most < 1. && fallen.is_empty(), "load {most}, fallen roofs at {fallen:?}");
    let built = w.snow.roofs.all.iter().filter(|r| w.floor.soil[r.tile as usize] == gem_core::land::Soil::Built);
    println!("{} built, {} of them steep", built.clone().count(), built.filter(|r| w.floor.pitch(r.tile as usize).0 >= gem_core::tuning::snow::STEEP).count());
}
#[test]
fn a_winter_on_the_roofs_of_the_land_brings_nothing_down() {
    let mut w = World::lab_land(7);
    w.sky.fix(Some(COLD));
    let t = std::time::Instant::now();
    w.lab_snow(0., 1., 1.);
    let laid = t.elapsed();
    let (many, was) = (w.snow.roofs.all.len(), on_roofs(&w));
    run(&mut w, 30.);
    println!("{many} tiles of roof with snow, laid in {laid:?} with all the rest; {was} on them and {} after", on_roofs(&w));
    println!("{} came down and {} will", w.building.fallen.len(), w.building.falls.len());
    assert!(many > 100 && w.building.fallen.is_empty() && w.building.falls.is_empty());
    // A lantern under a low one thaws a little of it.
    assert!(on_roofs(&w) <= was && on_roofs(&w) > was * 99 / 100);
}
