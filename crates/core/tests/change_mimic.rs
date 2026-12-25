//! The mimic: that it can be told from a crate, that it only moves unseen and can be heard, and the ways there are to end it.

use gem_core::beings::{OWN, TREADS, WAKES, nature};
use gem_core::map::{Floor, MobKind, Options, ThingKind};
use gem_core::tuning::changes::mimic::*;
use gem_core::*;
use gem_matter::{Stuff, Zone};

const AT: (f32, f32) = (9.5, 6.);
const DOWN: f32 = std::f32::consts::FRAC_PI_2;
const UP: f32 = -DOWN;

/// One in the lab, the player so far below it.
fn with(d: f32) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.floor.things.iter_mut().filter(|t| matches!(t.kind, ThingKind::Crate | ThingKind::Barrel | ThingKind::Table | ThingKind::Shelf)).for_each(|t| t.gone = true);
    w.lab_beast(MobKind::Mimic, AT.0, AT.1);
    (w.player.x, w.player.y) = (AT.0, AT.1 + d);
    w
}
fn step(w: &mut World, i: Input) { w.player.lives = 9; w.step(&i); w.audit().unwrap(); }
fn look(w: &mut World, s: f32, way: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input { aim: Some(way), ..Default::default() }); } }
fn says(w: &World, n: f32) -> usize { w.events.iter().filter(|e| e.kind == Ev::Clatter && e.n == n).count() }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
fn moved(w: &World) -> f32 { (w.mobs[0].x - AT.0).hypot(w.mobs[0].y - AT.1) }
/// Blows with this until it is down, it standing still for them. `shut`: the first one finds it shut.
fn blows(a: Weapon, d: f32, shut: bool) -> u32 {
    let mut w = with(3.);
    w.equip(a);
    look(&mut w, 1., UP);
    for n in 1..=40 {
        (w.player.x, w.player.y, w.player.ready_at, w.player.charges) = (AT.0, AT.1 + d, 0., 9);
        for k in 0..60 {
            let m = &mut w.mobs[0];
            if m.mode == Mode::Dead { return n; }
            (m.x, m.y) = AT;
            if n > 1 || !shut { m.set(Mode::Stagger); m.timer = 9.; }
            step(&mut w, Input { attack: k == 0, aim: Some(UP), pitch: -0.15, ..Default::default() });
        }
    }
    40
}

#[test]
#[ignore = "a measurement"]
fn how_many_blows() { for a in Weapon::MADE { let d = if a.info().balls > 0 { 3. } else { 1.2 }; println!("{a:?}: awake {}, shut {}", blows(*a, d, false), blows(*a, d, true)); } }

/// Looked at, it stays where it is for as long as you like. Behind your back it comes nearer, and knocks as it does.
#[test]
fn it_only_moves_behind_your_back_and_can_be_heard() {
    let mut seen = with(4.);
    look(&mut seen, 8., UP);
    assert!(moved(&seen) < 0.01 && says(&seen, TREADS) == 0 && seen.mobs[0].mode == Mode::Sleep);
    let mut unseen = with(4.);
    look(&mut unseen, 1.5, DOWN);
    assert!(moved(&unseen) > 0.5 && says(&unseen, TREADS) >= 2, "{} {}", moved(&unseen), says(&unseen, TREADS));
    // And turned to, it stops.
    look(&mut unseen, 0.5, UP);
    let at = moved(&unseen);
    look(&mut unseen, 2., UP);
    assert_eq!(moved(&unseen), at);
}

/// It opens for whoever comes close, and there is time to step back before it can bite.
#[test]
fn it_opens_close_to_and_says_so_before_it_bites() {
    let mut w = with(2.5);
    look(&mut w, 3., UP);
    assert_eq!(w.mobs[0].mode, Mode::Sleep);
    w.player.y = AT.1 + SPRINGS - 0.1;
    let (mut woke, mut hurt) = (None, None);
    for k in 0..60 * 8 {
        step(&mut w, Input { aim: Some(UP), ..Default::default() });
        if woke.is_none() && says(&w, WAKES) > 0 { woke = Some(k); }
        if hurt.is_none() && w.events.iter().any(|e| e.kind == Ev::Hurt) { hurt = Some(k); }
    }
    let (woke, hurt) = (woke.expect("it wakes"), hurt.expect("it bites"));
    assert!(woke <= 2 && hurt - woke > 60, "{woke} {hurt}");
}

/// A loud noise makes it jump, which no crate does, and after that it does not creep. A quiet one does nothing.
#[test]
fn a_loud_noise_gives_it_away() {
    let after = |loud: bool| {
        let mut w = with(5.);
        if loud { let i = w.floor.add_thing(ThingKind::Crate, 13.5, 6., 0).id; w.lab_break(i); }
        look(&mut w, 0.3, UP);
        let jumped = says(&w, OWN);
        look(&mut w, 2., DOWN);
        (jumped, w.mobs[0].mode == Mode::Sleep, moved(&w) > 0.3)
    };
    assert_eq!(after(true), (1, true, false));
    assert_eq!(after(false), (0, true, true));
}

/// Found out and struck while it is shut, it takes far fewer blows.
#[test]
fn whoever_strikes_first_has_the_better_of_it() {
    let (awake, shut) = (blows(Weapon::Sword, 1.2, false), blows(Weapon::Sword, 1.2, true));
    assert!(shut < awake && awake <= 8, "{shut} against {awake}");
}

/// It is wood, and burns; it gets up for that. What it comes to is gone after a time, as all the dead are.
#[test]
fn fire_wakes_it_and_ends_it() {
    let after = |lit: bool| { let mut w = with(5.); if lit { w.lab_light(AT.0, AT.1); } look(&mut w, 0.6, UP); let shut = w.mobs[0].mode == Mode::Sleep; for _ in 0..60 * 20 { (w.player.x, w.player.y) = (3.5, 11.); step(&mut w, Input { aim: Some(DOWN), ..Default::default() }); } (shut, w.mobs.first().map_or(0, |m| m.hp)) };
    let (lit, not) = (after(true), after(false));
    assert!(!lit.0 && lit.1 < nature(MobKind::Mimic).unwrap().hp, "{lit:?}");
    assert_eq!(not, (true, nature(MobKind::Mimic).unwrap().hp));
}

/// With boards gone it goes for the nearest furniture and patches itself with that; what was in the crate is on the floor, and
/// no ether is made. Where there is none it stays as it is.
#[test]
fn it_mends_with_furniture_and_starves_without() {
    let mends = |kind: Option<ThingKind>| {
        let mut w = with(5.);
        w.mobs[0].strip(&[Zone::LegL]);
        let i = kind.map(|k| w.lab_rest(k, 13.5, 6.));
        (w.player.x, w.player.y) = (3.5, 11.);
        w.mobs[0].set(Mode::Chase);
        let had = all(&w);
        let was = w.mobs[0].body.share(Zone::LegL);
        for _ in 0..60 * 9 { w.mobs[0].timer = 9.; step(&mut w, Input { aim: Some(UP), ..Default::default() }); }
        assert!((all(&w) - had).abs() < 0.5, "{had} {}", all(&w));
        (w.mobs[0].body.share(Zone::LegL) > was + 0.3, i.is_some_and(|i| w.floor.things[i].gone))
    };
    assert_eq!(mends(Some(ThingKind::Crate)), (true, true));
    assert_eq!(mends(Some(ThingKind::Table)), (true, true));
    assert_eq!(mends(Some(ThingKind::Rubble)), (false, false), "stone is no use to it");
    assert_eq!(mends(None), (false, false));
}

/// What it had swallowed is there when it is down.
#[test]
fn it_leaves_what_it_had_swallowed() {
    let mut w = with(3.);
    let drops = |w: &World| w.floor.things.iter().filter(|t| !t.gone && t.kind == ThingKind::Drop).count();
    let had = drops(&w);
    w.lab_bomb(AT.0, AT.1);
    look(&mut w, 0.1, UP);
    for _ in 0..12 { if w.mobs[0].mode == Mode::Dead { break; } w.lab_bomb(w.mobs[0].x, w.mobs[0].y); (w.player.x, w.player.y) = (3.5, 11.); look(&mut w, 0.6, UP); }
    assert_eq!(w.mobs[0].mode, Mode::Dead);
    look(&mut w, 0.5, UP);
    assert_eq!(drops(&w), had + 1, "one, and once");
}

/// On real floors: square to the walls, where a crate stands askew; not everywhere, and never on top of anything.
#[test]
#[ignore = "it is not in `changes::KINDS` yet"]
fn it_stands_square_where_it_is_found() {
    let mut n = 0;
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let w = World::lab_on(Floor::generate(seed * 7919, depth, Options::default()));
        for m in w.mobs.iter().filter(|m| m.kind == MobKind::Mimic) {
            n += 1;
            let k = m.face / DOWN;
            assert!((k - k.round()).abs() < 1e-3 && m.mode == Mode::Sleep);
            assert!(!w.floor.things.iter().any(|t| !t.gone && (t.x - m.x).hypot(t.y - m.y) < 0.5));
        }
    } }
    println!("mimics on 180 floors: {n}");
    if gem_asked::all("how many there are of all the seeds") { assert!((20..=150).contains(&n), "{n}"); }
}
/// Its boards are wood to everything that asks, and what is in them is not.
#[test]
fn it_is_wood_outside_and_flesh_within() {
    let w = with(5.);
    let p = gem_matter::plan(w.mobs[0].figure());
    let of = |s: Stuff| p.slots.iter().filter(|k| k.stuff == s).count();
    assert!(of(Stuff::Wood) > of(Stuff::Flesh) && of(Stuff::Flesh) > 100);
}
