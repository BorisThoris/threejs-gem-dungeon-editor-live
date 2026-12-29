//! Spikes, dart plates and false flags are made of something, and can be dealt with like anything that is.

use gem_core::ether::{Body, Grain, Mind};
use gem_core::map::*;
use gem_core::traps::{DEAD, live, works};
use gem_core::*;
use gem_matter::{Stuff, Zone, plan};

/// Where the trap is in the lab, and where somebody stands to hit it.
const AT: (f32, f32) = (9.5, 7.5);
const DOWN: f32 = -0.8;

fn room(kind: ThingKind) -> (World, usize) {
    let mut w = World::lab(5);
    w.mobs.clear();
    let i = w.floor.add_thing(kind, AT.0, AT.1, 0).id;
    if kind == ThingKind::Dart { assert!(w.machine_for(i), "no wall to shoot from"); }
    put(&mut w, 3.5, 10.5);
    // Nobody can be hurt in the first moments of a run.
    w.player.safe_until = 0.;
    (w, i)
}
fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
/// The books of everything, and those of the bodies in the floor.
fn sound(w: &World) {
    w.audit().unwrap();
    for p in &w.props { assert_eq!(p.body.left as usize, p.body.skin.iter().filter(|s| s.held).count()); }
}
fn step(w: &mut World, i: &Input) { w.player.lives = 9; w.step(i); sound(w); }
/// Time goes by, with everybody kept where they are. Says what was heard of a kind.
fn pin(w: &mut World, s: f32, e: Ev) -> usize {
    let at: Vec<_> = w.mobs.iter().map(|m| (m.id, m.x, m.y)).collect();
    let mut n = 0;
    for _ in 0..(s * 60.) as u32 {
        for m in &mut w.mobs { if m.mode != Mode::Dead { m.set(Mode::Stagger); m.timer = 9.; if let Some(p) = at.iter().find(|p| p.0 == m.id) { (m.x, m.y) = (p.1, p.2); } } }
        w.events.clear();
        let a = w.player.face;
        step(w, &Input { aim: Some(a), ..Default::default() });
        n += w.events.iter().filter(|x| x.kind == e).count();
    }
    n
}
/// Until whatever is coming down has come down: a pillar, a wall or the roof over it that falls on somebody says nothing about a trap.
fn settle(w: &mut World) {
    for _ in 0..60 { if w.building.falls.is_empty() && w.floor.walls.quiet() && w.building.frames.iter().all(|f| f.still) && w.lost.iter().all(|l| l.rests) { return; } pin(w, 0.5, Ev::RoofFall); }
}
fn dead(w: &World, id: u32) -> bool { w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.gone || m.mode == Mode::Dead) }
fn guard(w: &mut World, x: f32, y: f32) -> u32 { w.lab_guard(x, y, false) }
/// Down in front of it from the west, looking at it.
fn before(w: &mut World, with: Weapon) { put(w, AT.0 - 1.2, AT.1); w.player.face = 0.; w.player.weapon = with; }
fn blow(w: &mut World, pitch: f32) {
    let a = w.player.face;
    (w.player.ready_at, w.player.charges) = (0., 12);
    step(w, &Input { aim: Some(a), pitch, attack: true, ..Default::default() });
    for _ in 0..70 { step(w, &Input { aim: Some(a), pitch, ..Default::default() }); }
}
/// Hits it until it is dead; says how many blows that took.
fn hack(w: &mut World, i: usize, most: usize) -> Option<usize> { (1..=most).find(|_| { blow(w, DOWN); w.floor.things[i].state == DEAD }) }
/// So many loose grains of a stuff over a tile, worth nothing to anybody.
fn heap(w: &mut World, s: Stuff, x: f32, y: f32, n: usize) {
    for k in 0..n { let mut g: Grain = w.grain_for_tools(s); (g.x, g.y, g.h) = (x + (k % 8) as f32 * 0.09 - 0.31, y + (k / 8 % 8) as f32 * 0.09 - 0.31, 0.1); w.grains.push(g); }
}
fn body(w: &World, i: usize) -> &Body { &w.prop(i).unwrap().body }

// ---------------------------------------------------------------- as it was
#[test]
fn a_trap_nobody_has_touched_does_what_it_always_did() {
    for kind in [ThingKind::Spikes, ThingKind::Flag, ThingKind::Dart] {
        let (mut w, i) = room(kind);
        let g = guard(&mut w, AT.0, AT.1);
        assert_eq!(pin(&mut w, 0.3, Ev::Kill), 0, "{kind:?} warns first");
        // A dart is on its way for a moment.
        pin(&mut w, if kind == ThingKind::Dart { 0.6 } else { 0.4 }, Ev::Kill);
        assert!(dead(&w, g), "{kind:?}");
        assert!(w.prop(i).is_none(), "{kind:?} has no body of its own until somebody needs one");
        // And again, over what is left of the first.
        pin(&mut w, 5., Ev::Kill);
        let g = guard(&mut w, AT.0, AT.1);
        pin(&mut w, 1.6, Ev::Kill);
        assert!(dead(&w, g), "{kind:?} is not stopped by one corpse");
    }
}
#[test]
fn the_warden_is_routed_by_two_bites_of_the_same_spikes() {
    let (mut w, _) = room(ThingKind::Spikes);
    w.lab_beast(MobKind::Warden, AT.0, AT.1);
    let mut fled = false;
    for _ in 0..60 * 6 {
        let m = &mut w.mobs[0];
        if m.mode == Mode::Flee { fled = true; break; }
        (m.x, m.y) = AT;
        step(&mut w, &Input::default());
    }
    assert!(fled && w.deeds.contains(&Deed::Routed));
}

/// A Warden that was after nobody walks on when they let go of it. One that was after somebody still is.
#[test]
fn spikes_do_not_tell_the_warden_where_you_are() {
    for (was, then) in [(Mode::Wander, Mode::Wander), (Mode::Chase, Mode::Seek)] {
        let (mut w, _) = room(ThingKind::Spikes);
        w.lab_beast(MobKind::Warden, AT.0, AT.1);
        // It has its back to whoever is there.
        for _ in 0..120 {
            if w.mobs[0].mode == Mode::Stagger { break; }
            let m = &mut w.mobs[0];
            if m.mode != was { m.set(was); }
            (m.x, m.y, m.face, m.tx, m.ty, m.timer) = (AT.0, AT.1, (AT.1 - 10.5).atan2(AT.0 - 3.5), AT.0, AT.1, 9.);
            step(&mut w, &Input::default());
        }
        assert_eq!(w.mobs[0].mode, Mode::Stagger, "{was:?}: not bitten");
        for _ in 0..240 { if w.mobs[0].mode != Mode::Stagger { break; } step(&mut w, &Input::default()); }
        assert_eq!(w.mobs[0].mode, then, "after {was:?}");
    }
}

/// Teeth that are in somebody do nothing more to them until they are out, whoever it is.
#[test]
fn whoever_stands_still_on_spikes_is_bitten_once_and_then_let_go() {
    let (mut w, i) = room(ThingKind::Spikes);
    put(&mut w, AT.0, AT.1);
    assert_eq!(pin(&mut w, 3.2, Ev::Hurt), 1);
    assert_eq!((w.floor.things[i].state, w.floor.things[i].on), (2, true), "they are still in");
    assert_eq!(pin(&mut w, 0.3, Ev::SpikesArm), 1, "worked loose, and set off again by the same feet");
    assert_eq!(w.trap_underfoot().map(|t| t.id), Some(i));
    assert_eq!(pin(&mut w, 3., Ev::Hurt), 1);
    let (mut w, _) = room(ThingKind::Spikes);
    w.lab_beast(MobKind::Warden, AT.0, AT.1);
    assert_eq!(pin(&mut w, 3.2, Ev::WardenStagger), 1);
    // A pit with teeth in it is no worse.
    let (mut w, _) = room(ThingKind::Flag);
    put(&mut w, AT.0, AT.1);
    assert_eq!(pin(&mut w, 3.2, Ev::Hurt), 1);
}
/// Teeth that come up while nothing can hurt somebody have not gone in, and do not count as if they had.
#[test]
fn spikes_wait_for_whoever_cannot_be_hurt_yet() {
    let (mut w, i) = room(ThingKind::Spikes);
    put(&mut w, AT.0, AT.1);
    w.player.safe_until = w.time + 1.5;
    assert_eq!(pin(&mut w, 0.6, Ev::Hurt), 0);
    assert_eq!((w.floor.things[i].state, w.floor.things[i].on), (2, false), "up, and in nobody");
    assert_eq!(pin(&mut w, 0.8, Ev::Hurt), 0);
    assert_eq!(pin(&mut w, 1.5, Ev::Hurt), 1);
    assert!(w.floor.things[i].on, "now they are in");
}
#[test]
fn whoever_gets_off_spikes_is_rid_of_them_and_they_take_the_next() {
    let (mut w, i) = room(ThingKind::Spikes);
    put(&mut w, AT.0, AT.1);
    assert_eq!(pin(&mut w, 0.5, Ev::Hurt), 1);
    assert!(w.notice.starts_with("Keep moving"), "{}", w.notice);
    put(&mut w, 3.5, 10.5);
    assert_eq!(pin(&mut w, 0.1, Ev::Hurt), 0);
    assert!(w.trap_underfoot().is_none() && !w.floor.things[i].on);
    let g = guard(&mut w, AT.0, AT.1);
    pin(&mut w, 0.1, Ev::Kill);
    assert!(dead(&w, g), "they are out, and he walks into them");
}
#[test]
fn whoever_does_not_stop_on_spikes_is_not_bitten() {
    let (mut w, _) = room(ThingKind::Spikes);
    put(&mut w, AT.0 - 1.5, AT.1);
    let (mut armed, mut hurt) = (0, 0);
    for _ in 0..90 {
        w.events.clear();
        step(&mut w, &Input { mx: 1., aim: Some(0.), ..Default::default() });
        for e in &w.events { armed += (e.kind == Ev::SpikesArm) as u32; hurt += (e.kind == Ev::Hurt) as u32; }
    }
    assert!(w.player.x > AT.0 + 0.6 && (armed, hurt) == (1, 0), "at {}, {armed} armed, {hurt} hurt", w.player.x);
}

// ---------------------------------------------------------------- broken
#[test]
fn spikes_and_plates_come_apart_under_a_blade_and_are_dead() {
    for kind in [ThingKind::Spikes, ThingKind::Dart, ThingKind::Flag] { for with in [Weapon::Sword, Weapon::Axe, Weapon::Pistol] {
        let (mut w, i) = room(kind);
        let f = if kind == ThingKind::Dart { gem_matter::Figure::DartPlate } else { gem_matter::Figure::Spikes };
        before(&mut w, with);
        let n = hack(&mut w, i, 30).unwrap_or_else(|| panic!("{with:?} never gets through {kind:?}: {:?}", w.prop(i).map(|p| (p.body.left, p.body.skin.len(), p.body.share(Zone::Held)))));
        let b = body(&w, i);
        println!("{kind:?} {with:?}: {n} blows; {} of {} left, {} teeth in the plan, {:.2} of them left", b.left, b.skin.len(), plan(f).slots.iter().filter(|s| s.zone == Zone::Held).count(), b.share(Zone::Held));
        assert!(n >= 2 || with == Weapon::Pistol, "{with:?} on {kind:?}: a trap is not a twig, though powder makes short work of it");
        assert!(!live(&w.floor.things[i]));
        assert!(kind == ThingKind::Dart || w.player.craft.store.of(Stuff::Iron) > 0, "its iron is kept like any other");
        let g = guard(&mut w, AT.0, AT.1);
        assert_eq!(pin(&mut w, 3., Ev::SpikesArm), 0);
        assert!(!dead(&w, g), "{kind:?} is dead and bites nobody");
    } }
}
#[test]
fn whoever_makes_a_dead_one_whole_has_a_trap_again() {
    let (mut w, i) = room(ThingKind::Spikes);
    before(&mut w, Weapon::Axe);
    hack(&mut w, i, 30).unwrap();
    w.lab_store(Stuff::Iron, 200);
    (w.player.ether, w.player.craft.power) = (50., gem_core::powers::Power::Mend);
    step(&mut w, &Input { aim: Some(0.), pitch: DOWN, power: true, ..Default::default() });
    step(&mut w, &Input { aim: Some(0.), pitch: DOWN, ..Default::default() });
    assert!(live(&w.floor.things[i]), "{}", w.notice);
    let g = guard(&mut w, AT.0, AT.1);
    pin(&mut w, 1., Ev::Kill);
    assert!(dead(&w, g));
}
#[test]
fn a_blade_reaches_the_floor_only_when_it_is_meant_to() {
    let (mut w, i) = room(ThingKind::Spikes);
    before(&mut w, Weapon::Sword);
    blow(&mut w, 0.);
    assert!(w.prop(i).is_none(), "looking ahead, a swing goes over it");
    // The same fight over a trap and over bare floor takes as many blows.
    let fight = |trap: bool| {
        let (mut w, i) = room(ThingKind::Spikes);
        w.floor.things[i].gone = !trap;
        before(&mut w, Weapon::Sword);
        let g = guard(&mut w, AT.0 - 0.1, AT.1 - 0.6);
        let mut n = 0;
        while !dead(&w, g) && n < 20 { let m = w.mobs.iter_mut().find(|m| m.id == g).unwrap(); (m.x, m.y) = (AT.0 - 0.1, AT.1 - 0.6); m.set(Mode::Stagger); m.timer = 9.; w.player.ready_at = 0.; put(&mut w, AT.0 - 1.2, AT.1); w.player.lives = 9; w.step(&Input { aim: Some(-0.4), pitch: DOWN, attack: true, ..Default::default() }); for _ in 0..30 { w.step(&Input { aim: Some(-0.4), ..Default::default() }); } n += 1; if w.prop(i).is_some() && !dead(&w, g) { panic!("the blow was for the guard"); } }
        n
    };
    assert_eq!(fight(true), fight(false));
}
#[test]
fn where_its_teeth_are_gone_it_bites_nobody() {
    let (mut w, i) = room(ThingKind::Spikes);
    before(&mut w, Weapon::Sword);
    let bitten = |w: &World, dx: f32| { let mut w = w.clone(); put(&mut w, 3.5, 10.5); let g = guard(&mut w, AT.0 + dx, AT.1); pin(&mut w, 0.8, Ev::Kill); dead(&w, g) };
    assert!(bitten(&w, -0.4) && bitten(&w, 0.4));
    let mut seen = false;
    // At the half that is nearer: a blow goes in where it is looked at, and one at the middle takes as much from both.
    let near = -(tuning::EYE_H / 0.9).atan();
    for _ in 0..30 { blow(&mut w, near); if w.floor.things[i].state == DEAD { break; } seen |= bitten(&w, -0.4) != bitten(&w, 0.4); }
    assert!(seen, "there is a time when one half of it is safe");
}
#[test]
fn a_bomb_and_a_falling_roof_break_what_is_under_them() {
    for kind in [ThingKind::Spikes, ThingKind::Flag, ThingKind::Dart] {
        let (mut w, i) = room(kind);
        w.lab_bomb(AT.0 + 0.8, AT.1);
        pin(&mut w, 1., Ev::Boom);
        assert_eq!(w.floor.things[i].state, DEAD, "{kind:?}: {:?}", w.prop(i).map(|p| (p.body.left, p.body.skin.len())));
        let (mut w, i) = room(kind);
        let k = w.lab_pillar(AT.0 + 1., AT.1);
        let cover = w.floor.ground_at(AT.0, AT.1);
        put(&mut w, AT.0 + 2.3, AT.1);
        (w.player.face, w.player.weapon) = (std::f32::consts::PI, Weapon::Axe);
        for _ in 0..40 { if w.building.falls.iter().any(|f| f.thing == k) { break; } blow(&mut w, 0.); }
        put(&mut w, 3.5, 10.5);
        pin(&mut w, 4., Ev::RoofFall);
        assert!(w.floor.things[k].gone);
        if kind == ThingKind::Flag {
            assert!(w.floor.things[i].state >= 2 && w.floor.ground_at(AT.0, AT.1) < cover, "the falling roof broke the cover");
        } else {
            assert!(w.prop(i).is_some_and(|p| (p.body.left as usize) < p.body.skin.len()), "{kind:?} was under it");
        }
    }
}

// ---------------------------------------------------------------- held
#[test]
fn a_load_of_stone_holds_it_down_until_it_is_gone() {
    for kind in [ThingKind::Spikes, ThingKind::Flag, ThingKind::Dart] {
        let (mut w, i) = room(kind);
        heap(&mut w, Stuff::Stone, AT.0, AT.1, 60);
        pin(&mut w, 1., Ev::Kill);
        let g = guard(&mut w, AT.0, AT.1);
        assert_eq!(pin(&mut w, 4., Ev::TrapJams), 1, "{kind:?} says so, once");
        assert!(!dead(&w, g) && w.floor.things[i].on, "{kind:?} strains");
        pin(&mut w, 30., Ev::Kill);
        // Whoever stands on a plate that is down holds it there as well as the stone did: it takes a step.
        if kind == ThingKind::Dart {
            assert!(!dead(&w, g));
            w.mobs.iter_mut().find(|m| m.id == g).unwrap().y -= 1.;
            pin(&mut w, 2.5, Ev::Kill);
            w.mobs.iter_mut().find(|m| m.id == g).unwrap().y += 1.;
            pin(&mut w, 1., Ev::Kill);
        }
        assert!(dead(&w, g), "{kind:?} goes off when the stone has gone to dust");
    }
}
#[test]
fn a_heap_of_iron_or_a_suit_of_it_jams_it_and_crumbs_do_not() {
    let jams = |lay: &dyn Fn(&mut World)| {
        let (mut w, _) = room(ThingKind::Spikes);
        lay(&mut w);
        pin(&mut w, 1.2, Ev::Kill);
        println!("{} lies there", w.weight_lying(9, 7, 0., false));
        let g = guard(&mut w, AT.0, AT.1);
        pin(&mut w, 1., Ev::Kill);
        !dead(&w, g)
    };
    let suit = |w: &mut World| { w.lab_gear(0., true, false); put(w, AT.0 + 0.9, AT.1); step(w, &Input { aim: Some(std::f32::consts::PI), drop_key: true, ..Default::default() }); pin(w, 1., Ev::Kill); put(w, 3.5, 10.5); };
    assert!(jams(&|w| heap(w, Stuff::Iron, AT.0, AT.1, 60)));
    assert!(jams(&suit));
    assert!(!jams(&|w| heap(w, Stuff::Iron, AT.0, AT.1, 6)));
    assert!(!jams(&|w| heap(w, Stuff::Stone, AT.0, AT.1, 12)));
}
#[test]
fn a_false_flag_that_is_filled_in_is_floor() {
    let (mut w, i) = room(ThingKind::Flag);
    let covered = w.floor.bare_at(AT.0, AT.1);
    before(&mut w, Weapon::Sword);
    blow(&mut w, DOWN);
    assert_eq!(w.floor.things[i].state, 2, "a blow brings its cover down");
    let pit = w.floor.bare_at(AT.0, AT.1);
    assert!((covered - pit - gem_core::traps::FLAG_DEPTH).abs() < 0.001);
    put(&mut w, 3.5, 10.5);
    heap(&mut w, Stuff::Stone, AT.0, AT.1, 60);
    pin(&mut w, 1., Ev::Kill);
    let g = guard(&mut w, AT.0, AT.1);
    assert_eq!(pin(&mut w, 5., Ev::TrapJams), 1);
    assert!(!dead(&w, g));
}
#[test]
fn the_recess_left_by_a_flag_survives_an_exact_save() {
    let mut w = World::new(5, gem_core::data::Delver::ALL[0]);
    w.mobs.clear();
    let (x, y) = (w.player.x.floor() + 0.5, w.player.y.floor() + 0.5);
    w.lab_stand(x, y);
    let at = w.floor.bare_at(x, y);
    let room = w.floor.room_of(x, y) as usize;
    let id = w.floor.add_thing(ThingKind::Flag, x, y, room).id;
    w.player.safe_until = w.time + 20.;
    for _ in 0..180 {
        w.step(&Input::default());
        if w.floor.things[id].state >= 2 { break; }
    }
    let lower = w.floor.bare_at(x, y);
    assert!((at - lower - gem_core::traps::FLAG_DEPTH).abs() < 0.001);
    let restored = World::resume(&w.save_exact()).expect("the same broken cover");
    assert_eq!(restored.floor.bare_at(x, y), lower);
    assert_eq!(restored.floor.things[id].state, 2);
}

#[test]
fn ice_holds_it_and_a_thaw_lets_it_go() {
    for kind in [ThingKind::Spikes, ThingKind::Dart] {
        let (mut w, _) = room(kind);
        for _ in 0..3 { w.lab_pour(Stuff::Water, AT.0, AT.1); }
        let c = w.lab_wisp(AT.0, AT.1);
        pin(&mut w, 5., Ev::Freeze);
        w.mobs.retain(|m| m.id != c);
        let g = guard(&mut w, AT.0, AT.1);
        assert_eq!(pin(&mut w, 2., Ev::TrapJams), 1, "{kind:?}: {:?}", w.pools.on(9, 7, |s| s == Stuff::Ice));
        assert!(!dead(&w, g));
        // In the air down there it does not last.
        let mut secs = 0;
        while !dead(&w, g) && secs < 240 { pin(&mut w, 1., Ev::Kill); secs += 1; }
        println!("{kind:?} held by ice for {secs} s");
        assert!(dead(&w, g), "{kind:?}: {:?}", w.pools.on(9, 7, |s| s == Stuff::Ice));
    }
}
#[test]
fn slag_that_has_set_on_it_holds_it() {
    let (mut w, _) = room(ThingKind::Spikes);
    for _ in 0..3 { w.lab_pour(Stuff::Slag, AT.0, AT.1); }
    for _ in 0..4 { w.lab_pour(Stuff::Water, AT.0, AT.1); }
    pin(&mut w, 1.5, Ev::Quench);
    let g = guard(&mut w, AT.0, AT.1);
    let lie: f32 = w.grains.iter().filter(|g| g.mind == Mind::Lie && (g.x as i32, g.y as i32) == (9, 7)).map(|g| g.stuff.row().edge).sum();
    assert_eq!(pin(&mut w, 2., Ev::TrapJams), 1, "{lie} lies there");
    assert!(!dead(&w, g));
}

// ---------------------------------------------------------------- eaten, burnt
#[test]
fn bile_eats_spikes_and_fire_and_water_make_them_brittle() {
    let (mut w, i) = room(ThingKind::Spikes);
    let mut secs = 0;
    while live(&w.floor.things[i]) && secs < 90 { if secs % 5 == 0 { w.lab_pour(Stuff::Bile, AT.0, AT.1); } pin(&mut w, 1., Ev::Kill); secs += 1; }
    println!("eaten in {secs} s");
    assert!((4..90).contains(&secs), "slowly, but it does: {secs}");

    let blows = |quenched: bool| {
        let (mut w, i) = room(ThingKind::Spikes);
        if quenched {
            for _ in 0..3 { w.lab_light(AT.0, AT.1); pin(&mut w, 5., Ev::Ignite); }
            assert!(w.prop(i).is_some_and(|p| p.body.skin.iter().any(|s| s.heat > 100)), "it has taken the heat");
            w.fires.clear();
            for _ in 0..2 { w.lab_pour(Stuff::Water, AT.0, AT.1); }
            pin(&mut w, 0.6, Ev::Quench);
            assert!(body(&w, i).skin.iter().any(|s| s.frail > 0), "and lost it all at once");
        }
        before(&mut w, Weapon::Sword);
        hack(&mut w, i, 30).unwrap()
    };
    let (cold, sharp) = (blows(false), blows(true));
    assert!(sharp < cold, "{sharp} blows, and {cold} for one that was never hot");
}

#[test]
fn a_spoonful_of_bile_does_not_eat_a_whole_trap() {
    use gem_core::flow::Why;
    let (mut w, i) = room(ThingKind::Spikes);
    for (a, b) in [(-0.1, -0.1), (0.1, -0.1), (-0.1, 0.1), (0.1, 0.1)] { let mut g = w.grain_for_tools(Stuff::Bile); (g.x, g.y, g.h) = (AT.0 + a, AT.1 + b, 0.05); w.grains.push(g); }
    pin(&mut w, 30., Ev::Kill);
    let lost = body(&w, i).skin.len() - body(&w, i).left as usize;
    let used = w.pools.gone(Stuff::Bile, Why::Used);
    println!("{lost} grains for {used} cells of bile");
    assert!(lost > 0 && live(&w.floor.things[i]), "{lost} are gone");
    assert!(used > 0. && used <= 4. * tuning::wet::DROP * 1.01, "{used} was spent on them");
}

// ---------------------------------------------------------------- the dart
/// The plate trodden on by nobody in particular, and the dart at the end of its way.
fn loose(w: &mut World, i: usize) { let t = &mut w.floor.things[i]; (t.state, t.t) = (1, 0.); pin(w, 1., Ev::Dart); pin(w, 1., Ev::Kill); }
#[test]
fn a_dart_stops_in_the_first_it_meets() {
    // It comes from the east here: both walls are as far, and nothing stands on either side.
    let (mut w, i) = room(ThingKind::Dart);
    let (a, b) = (guard(&mut w, 12.5, AT.1), guard(&mut w, 6.5, AT.1));
    loose(&mut w, i);
    assert_eq!((dead(&w, a), dead(&w, b)), (true, false), "one stands in front of the other");
    pin(&mut w, 5., Ev::Kill);
    loose(&mut w, i);
    assert!(dead(&w, b), "and has nobody in front of him now");
}
#[test]
fn a_shut_door_and_furniture_are_cover_from_it() {
    let (mut w, i) = room(ThingKind::Dart);
    let g = guard(&mut w, 4.5, AT.1);
    let k = w.floor.idx(6.5, AT.1);
    // As a shut door leaves its tile.
    w.floor.flags[k] |= OPAQUE;
    loose(&mut w, i);
    assert!(!dead(&w, g), "behind a door");
    w.floor.flags[k] &= !OPAQUE;
    let c = w.lab_pillar(6.5, AT.1);
    pin(&mut w, 5., Ev::Kill);
    loose(&mut w, i);
    assert!(!dead(&w, g), "behind a pillar");
    assert!(w.prop(c).is_some_and(|p| (p.body.left as usize) < p.body.skin.len()), "which has a mark of it");
    w.floor.things[c].gone = true;
    w.floor.flags[k] &= !(SOLID | ROUND);
    pin(&mut w, 5., Ev::Kill);
    loose(&mut w, i);
    assert!(dead(&w, g), "behind nothing");
}
#[test]
fn a_dart_through_a_fire_carries_it() {
    let burnt = |fire: bool| {
        let (mut w, i) = room(ThingKind::Dart);
        w.lab_pour(Stuff::Oil, 5.5, AT.1);
        guard(&mut w, 5.5, AT.1);
        if fire { w.lab_light(13.5, AT.1); pin(&mut w, 0.8, Ev::Ignite); }
        loose(&mut w, i);
        w.fires.iter().any(|f| (f.x, f.y) == (5, 7))
    };
    assert!(burnt(true), "the oil he stood in is alight");
    assert!(!burnt(false));
}

// ---------------------------------------------------------------- turned on others
#[test]
fn a_guard_pushed_onto_spikes_is_bitten() {
    let (mut w, _) = room(ThingKind::Spikes);
    w.player.face = 0.;
    let x = 6.25;
    let g = guard(&mut w, x, AT.1);
    put(&mut w, x - 1.1, AT.1);
    { let m = w.mobs.last_mut().unwrap(); m.set(Mode::Stagger); m.timer = 0.3; }
    step(&mut w, &Input { aim: Some(0.), kick: true, ..Default::default() });
    for _ in 0..60 { step(&mut w, &Input { aim: Some(0.), ..Default::default() }); }
    assert!(dead(&w, g), "from {x}, to {:?}", w.mobs.iter().map(|m| (m.x, m.y)).collect::<Vec<_>>());
}
#[test]
fn the_last_line_says_who_set_the_dart_off() {
    let ends = |theirs: bool| {
        let (mut w, _) = room(ThingKind::Dart);
        if theirs { guard(&mut w, AT.0, AT.1); put(&mut w, 12.5, AT.1); } else { put(&mut w, AT.0, AT.1); }
        for _ in 0..60 { for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = AT; } (w.player.lives, w.player.safe_until) = (1, 0.); w.step(&Input::default()); if w.phase == Phase::Lost { break; } }
        assert_eq!(w.phase, Phase::Lost);
        w.ended_by
    };
    assert_eq!(ends(false), "a dart out of the wall");
    assert_eq!(ends(true), "a dart that something else set off");
}
#[test]
fn the_wire_comes_out_of_a_dead_plate_once() {
    let (mut w, i) = room(ThingKind::Dart);
    // Beside the row, or the dart has them, and lies at their feet.
    let to = std::f32::consts::FRAC_PI_2;
    before(&mut w, Weapon::Axe);
    put(&mut w, AT.0, AT.1 - 0.9);
    w.player.face = to;
    let offered = |w: &World| w.prompt.as_ref().is_some_and(|p| p.text == "Take the wire out of it");
    step(&mut w, &Input { aim: Some(to), ..Default::default() });
    assert!(!offered(&w), "not while it is set");
    heap(&mut w, Stuff::Stone, AT.0, AT.1, 60);
    // Somebody with room for more stone would have it all up again at a look.
    w.lab_store(Stuff::Stone, 9999);
    pin(&mut w, 0.5, Ev::Kill);
    w.floor.things[i].state = 1;
    // The bow has to be drawn again before it strains at it.
    pin(&mut w, 3., Ev::TrapJams);
    assert!(offered(&w), "held down, it can be taken apart");
    w.player.items.clear();
    for _ in 0..3 { step(&mut w, &Input { aim: Some(to), use_: true, ..Default::default() }); step(&mut w, &Input { aim: Some(to), ..Default::default() }); }
    assert_eq!(w.player.items.iter().filter(|k| **k == Item::Snare).count(), 1);
    assert!(!offered(&w) && !live(&w.floor.things[i]));
    // Whole or not, it is a stone in the floor from now on.
    let g = guard(&mut w, AT.0, AT.1);
    pin(&mut w, 30., Ev::Dart);
    assert!(!dead(&w, g) && works(gem_matter::Figure::DartPlate, &Body::default()));
}

// ---------------------------------------------------------------- where they really are
/// Until no blade swings any more.
fn hangs_still(w: &mut World) { for _ in 0..40 { if !w.floor.things.iter().any(|t| t.kind == ThingKind::Pendulum && !t.gone && t.state == 1) { return; } pin(w, 0.5, Ev::Kill); } panic!("a blade never came to rest"); }
/// All the traps of a floor at once, each with somebody set down on it: a world for every one of them would take a quarter of an
/// hour. Every third is tried with a blade as well.
#[test]
fn every_trap_on_a_real_floor_can_be_dealt_with_in_two_ways() {
    let mut count = [0usize; 4];
    let mut kinds = vec![];
    // Three independent floors at each depth. Reduce in seed order so the same failure is reported first.
    let floors = gem_asked::map(0..9, |n| {
        let mut count = [0usize; 4];
        let mut kinds = vec![];
        let mut whole = World::lab_on(Floor::generate(n.wrapping_mul(0x9e37_79b1), n % 3 + 1, Options::default()));
        whole.mobs.clear();
        // A plate that only rings, or lets something run, hurts nobody by itself: `machines` asks what those do.
        let hurts = |t: &Thing| !whole.pull_ends(t.id).is_some_and(|e| matches!(whole.floor.things[e].kind, ThingKind::Chime | ThingKind::Pipe));
        let traps: Vec<(usize, f32, f32, ThingKind)> = whole.floor.things.iter().filter(|t| !t.gone && live(t) && hurts(t)).map(|t| (t.id, t.x, t.y, t.kind)).collect();
        // Who is still on his feet after standing on it.
        let stood = |w: &mut World| -> Vec<bool> {
            put(w, whole.player.x, whole.player.y);
            w.fires.clear();
            // Two may stand in the way of one dart: those plates are tried one by one.
            let alone = |t: &(usize, f32, f32, ThingKind)| t.3 == ThingKind::Dart;
            let was = w.clone();
            let on: Vec<Option<u32>> = traps.iter().map(|t| (!alone(t)).then(|| guard(w, t.1, t.2))).collect();
            pin(w, 1.2, Ev::Kill);
            traps.iter().zip(on).map(|(t, g)| match g {
                Some(g) => !dead(w, g),
                None => {
                    let mut w = was.clone();
                    let g = guard(&mut w, t.1, t.2);
                    // A bomb is still ticking or a stone still rolling when a dart would have struck.
                    let wait = match w.pull_ends(t.0).map(|b| w.floor.things[b].v) {
                        Some(casts::POWDER) => 1.2 + tuning::BOMB_FUSE,
                        Some(casts::STONE) => 2.5,
                        _ => 1.2,
                    };
                    pin(&mut w, wait, Ev::Kill);
                    !dead(&w, g)
                }
            }).collect()
        };
        let bare = stood(&mut whole.clone());
        // Stone fires the bows too. After the last fuse burns, falling counterweights and broken bows
        // can still strike a guard on a different plate. Let them land as in the bomb trial.
        let stone = { let mut w = whole.clone(); for t in &traps { heap(&mut w, Stuff::Stone, t.1, t.2, 60); } pin(&mut w, 2. + tuning::BOMB_FUSE, Ev::Kill); settle(&mut w); hangs_still(&mut w); stood(&mut w) };
        // A bomb fells pillars too: nobody is set down until those have landed.
        let bomb = { let mut w = whole.clone(); for t in &traps { w.lab_bomb(t.1 + 0.2, t.2); } pin(&mut w, 4.5, Ev::Boom); settle(&mut w); hangs_still(&mut w); let up = stood(&mut w); traps.iter().zip(up).map(|(t, up)| up && w.floor.things[t.0].state == DEAD).collect::<Vec<_>>() };
        for t in traps.iter().step_by(3) {
            // With a sword that is whole: one that has to do for all of them snaps on the way.
            let mut w = whole.clone();
            // From wherever there is to stand.
            let k = [(-1.2, 0.), (1.2, 0.), (0., -1.2), (0., 1.2)].into_iter().map(|o: (f32, f32)| (t.1 + o.0, t.2 + o.1)).find(|p| { let k = w.floor.idx(p.0, p.1); w.floor.tiles[k] == Tile::Floor && w.floor.flags[k] & (SOLID | OPAQUE) == 0 });
            let Some(p) = k else { continue };
            w.player.face = (t.2 - p.1).atan2(t.1 - p.0);
            count[3] += (0..12).any(|_| { put(&mut w, p.0, p.1); blow(&mut w, DOWN); w.floor.things[t.0].state == DEAD }) as usize;
        }
        for (k, t) in traps.iter().enumerate() {
            assert!(!bare[k], "seed {n}: {t:?} was harmless as it stood");
            assert!(stone[k] && bomb[k], "seed {n}: {t:?}: stone {}, bomb {}", stone[k], bomb[k]);
            count[0] += 1;
            if !kinds.contains(&t.3) { kinds.push(t.3); }
            count[1] += stone[k] as usize;
            count[2] += bomb[k] as usize;
        }
        (count, kinds)
    });
    for (counts, seen) in floors {
        for (total, n) in count.iter_mut().zip(counts) { *total += n; }
        for kind in seen { if !kinds.contains(&kind) { kinds.push(kind); } }
    }
    println!("{} traps: {} held by stone, {} broken by a bomb, {} by blade of the third that was tried", count[0], count[1], count[2], count[3]);
    assert!(count[0] > 300 && kinds.len() == 3 && count[3] * 3 > count[0] * 9 / 10);
}

// ------------------------------------------------------------ on a frame that a weight throws up
fn rises(w: &mut World, i: &Input) -> usize { w.events.clear(); w.player.lives = 9; w.step(i); w.audit().unwrap(); w.events.iter().filter(|e| e.kind == Ev::SpikesUp).count() }
fn place(w: &mut World, x: f32, y: f32, face: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy, p.face) = (x, y, x, y, 0., 0., face); }
fn idle(w: &mut World, secs: f32) -> usize { let aim = Some(w.player.face); (0..(secs * 60.) as u32).map(|_| rises(w, &Input { aim, ..Default::default() })).sum() }
/// A frame in the lab, and its weight.
fn framed() -> (World, usize, usize) {
    let mut w = World::lab(5);
    w.mobs.clear();
    let i = w.floor.add_thing(ThingKind::Spikes, 9.5, 7.5, 0).id;
    assert!(w.frame_for(i), "there is a wall for it");
    let s = w.pull_ends(i).expect("a chain to its weight");
    (w, i, s)
}
/// Onto it for a moment, and off again.
fn over(w: &mut World) -> usize { place(w, 9.5, 7.5, 0.); let n = idle(w, 0.7); place(w, 9.5, 9.5, 0.); n + idle(w, 0.2) }
#[test]
fn a_frame_sinks_again_and_its_weight_has_four_throws() {
    let (mut w, i, s) = framed();
    for n in 1..=4 {
        assert_eq!(over(&mut w), 1, "throw {n}");
        idle(&mut w, 3.);
        assert_eq!((w.floor.things[i].state, w.floor.things[s].t), (0, n as f32 / 4.));
    }
    assert_eq!(over(&mut w), 0, "its weight is down");
    w.floor.things[s].t -= 0.25;
    assert_eq!(over(&mut w), 1, "wound up once, it goes once");
}
/// Whoever comes along after somebody else has set it off finds it as it was: he hears it, and is over it before it is up.
#[test]
fn what_somebody_else_set_off_does_not_wait_for_who_comes_later() {
    let (mut w, i, _) = framed();
    place(&mut w, 3.5, 11.5, 0.);
    guard(&mut w, 9.5, 7.5);
    for _ in 0..40 { for m in &mut w.mobs { m.set(Mode::Stagger); (m.x, m.y) = (9.5, 7.5); } rises(&mut w, &Input { aim: Some(0.), ..Default::default() }); }
    assert_eq!(w.floor.things[i].state, 2, "he set it off");
    w.mobs.clear();
    idle(&mut w, tuning::traps::HOLDS + 0.1);
    place(&mut w, 8., 7.5, 0.);
    w.player.safe_until = 0.;
    let mut hurt = 0;
    for _ in 0..60 { rises(&mut w, &Input { aim: Some(0.), mx: 1., ..Default::default() }); hurt += w.events.iter().filter(|e| e.kind == Ev::Hurt).count(); }
    assert!(w.player.x > 10.2 && hurt == 0, "{} hurt {hurt}", w.player.x);
}
#[test]
fn a_frame_whose_chain_is_cut_comes_down_and_is_walked_over() {
    let (mut w, i, _) = framed();
    assert_eq!(over(&mut w), 1);
    let k = w.floor.things[i].n as usize - 2;
    w.floor.things[k].state = DEAD;
    idle(&mut w, 1.5);
    assert_eq!(w.floor.things[i].state, 0);
    let lives = w.player.lives;
    assert_eq!((over(&mut w), w.player.lives), (0, lives));
}
/// Whoever is in it walks out of it, and has been bitten once.
#[test]
fn nobody_is_kept_in_a_frame() {
    let (mut w, i, _) = framed();
    place(&mut w, 9.5, 7.5, 0.);
    w.player.safe_until = 0.;
    let mut hurt = 0;
    for _ in 0..60 { rises(&mut w, &Input { aim: Some(0.), ..Default::default() }); hurt += w.events.iter().filter(|e| e.kind == Ev::Hurt).count(); }
    assert_eq!((hurt, w.floor.things[i].state), (1, 2));
    for _ in 0..90 { rises(&mut w, &Input { aim: Some(0.), mx: 1., ..Default::default() }); }
    assert!((w.player.x - 9.5).hypot(w.player.y - 7.5) > 1., "{} {}", w.player.x, w.player.y);
}
#[test]
fn most_spikes_on_a_floor_hang_on_a_weight() {
    let (mut with, mut without) = (0, 0);
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let w = World::lab_on(Floor::generate(seed * 7919 + 5, depth, Options::default()));
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Spikes && !t.gone) { if w.pull_ends(t.id).is_some() { with += 1; } else { assert_eq!(t.n, 0, "seed {seed} depth {depth}"); without += 1; } }
    } }
    println!("{with} on a weight, {without} on a spring");
    if gem_asked::all("two in three of all the spikes on 180 floors") { assert!(with > without * 2); }
}
