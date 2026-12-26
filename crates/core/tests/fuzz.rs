//! A few seconds of `examples/fuzz.rs`, the same ones every time; and what the long runs of it have found, each as small as it goes.

#[allow(dead_code)]
#[path = "../examples/fuzz.rs"]
mod fuzz;

use fuzz::{Mode, Op, Play, Start, Watch, replay, run};
use gem_core::play::check;
use gem_core::*;

/// Some of every mode, and each of them the same when it is played again.
#[test]
fn nothing_breaks_in_a_few_seconds_of_anything() {
    let (mut refused, mut read, mut dug) = (0, 0, 0);
    for (mode, runs, long) in [(Mode::Mixed, 2, 6000), (Mode::Deep, 4, 4000), (Mode::Chaos, 4, 2500), (Mode::Odd, 4, 2500), (Mode::Habit, 6, 3000), (Mode::Lab, 8, 600), (Mode::Raw, 8, 600), (Mode::Break, 10, 1200), (Mode::Save, 60, 40), (Mode::Scene, 24, 40), (Mode::Dig, 4, 4000)] {
        for seed in gem_asked::seeds(runs) {
            let (_, _, seen, bad) = run(mode, seed, long, false, seed % 2 == 0);
            if let Some(b) = bad { panic!("{mode:?} {seed} at {}: {}. Reproduce with npm run test:repro -- {mode:?} {seed} {long}", b.at, b.what); }
            if mode == Mode::Dig { dug += seen.floors; }
            if mode == Mode::Save { if seen.refused { refused += 1 } else { read += 1 } }
        }
    }
    if !gem_asked::all("refused saves and floors dug across all fuzz modes") { return; }
    assert!(refused > 5 && read > 5, "saves that somebody has been at: {refused} refused and {read} read");
    assert!(dug > 0, "nobody with a pick got through a floor");
}

/// The numbers that say whether two worlds are the same tell them apart when they are not.
#[test]
fn a_difference_is_seen() {
    let from = Start::New(5, 0);
    let steps = |last: Input| { let mut p = Play::new(&from).unwrap(); for k in 0..90 { p.go(&Op::Step(if k == 60 { last } else { Input::default() })).unwrap(); } p.w };
    let (a, b) = (steps(Input::default()), steps(Input::default()));
    assert_eq!(check::differs(&a, &b), None);
    assert!(check::differs(&a, &steps(Input { attack: true, ..Input::default() })).is_some());
    let mut c = a.clone();
    c.stats.kills += 1;
    assert_eq!(check::differs(&a, &c), Some("run"));
    c.player.lives = c.player.max_lives + 1;
    assert!(check::step(&c).is_err());
    let _ = replay(&from, &[], Watch { twin: None, marks: false, soft: false });
}

/// Whatever flies goes through walls, but there is nothing past the last of them.
#[test]
fn what_flies_stays_over_the_floor() {
    let mut w = World::new(5, data::Delver::ALL[0]);
    let mut open: Vec<usize> = (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i].open()).collect();
    open.sort_by_key(|i| *i as i32 % w.floor.w);
    let at = ((open[0] as i32 % w.floor.w) as f32 + 0.5, (open[0] as i32 / w.floor.w) as f32 + 0.5);
    (w.player.x, w.player.y, w.player.lives, w.player.max_lives) = (at.0, at.1, 90, 90);
    for _ in 0..30 { let id = w.lab_beast(map::MobKind::Bats, at.0, at.1); w.mobs.iter_mut().find(|m| m.id == id).unwrap().v = 0.99; }
    for _ in 0..30 { w.lab_beast(map::MobKind::Harrier, at.0, at.1); }
    for _ in 0..400 { w.step(&Input::default()); check::step(&w).unwrap(); }
}

/// A stick or a mouse that says nothing sensible moves nobody and turns nobody.
#[test]
fn numbers_no_hand_makes_do_nothing() {
    for n in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
        for k in 0..4 {
            let mut w = World::new(5, data::Delver::ALL[0]);
            let mut i = Input { attack: true, use_: true, ..Input::default() };
            match k { 0 => i.mx = n, 1 => i.my = n, 2 => i.pitch = n, _ => i.aim = Some(n) }
            for _ in 0..90 { w.step(&i); }
            check::all(&w).unwrap_or_else(|e| panic!("{n} in {k}: {e}"));
        }
    }
}

/// A save that somebody has been at is refused, or is somebody who could be.
#[test]
fn a_save_makes_nobody_who_could_not_be() {
    let t = World::new(5, data::Delver::ALL[0]).checkpoint().to_string();
    for (key, to) in [("gems", "-3"), ("lives", "900"), ("max", "0"), ("seconds", "inf"), ("seconds", "NaN"), ("cycle", "4294967295"), ("weapons", "0,0,0,0,0,0,0,0,0,0,0,0,1,2,3,4,5,6"), ("relics", "1,1,1,1,1,1,1,1,1"), ("known", "2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2"), ("deeds", "0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0")] {
        let bad = fuzz::put(&t, key, to);
        assert_ne!(t, bad, "{key}");
        if let Some(w) = World::resume(&bad) { check::all(&w).and(check::room(&w)).unwrap_or_else(|e| panic!("{key}={to}: {e}")); assert!(w.cycle < 100_000, "{key}={to}"); }
    }
}

/// 256 of something is not none of it.
#[test]
fn a_coat_out_of_a_save_has_something_left() {
    let t = World::new(5, data::Delver::ALL[0]).checkpoint().to_string();
    let w = World::resume(&fuzz::put(&t, "coats", "0:Oil:256")).expect("it can be read");
    let whole = w.checkpoint().split("coats=0:Oil:").nth(1).and_then(|c| c.split(' ').next()?.parse::<i32>().ok());
    assert!(whole.is_some_and(|n| (1..256).contains(&n)), "{whole:?}: {}", w.checkpoint());
}

/// Nothing is poured into a wall.
#[test]
fn what_is_poured_by_a_wall_lies_in_front_of_it() {
    let mut w = World::lab(5);
    for s in gem_matter::Stuff::ALL { w.lab_do(|w| w.lab_pour(s, 2.05, 2.05)); }
    check::all(&w).unwrap();
}

/// The lab's line says what there is, and the same line comes of it.
fn line(w: &World, at: scene::Place) -> World {
    let t = w.lab_text(5, at);
    let (v, ..) = World::lab_read(&t).unwrap_or_else(|| panic!("it can be read: {t}"));
    check::all(&v).unwrap();
    let u = v.lab_text(5, at);
    if let Some((a, b)) = t.split(' ').zip(u.split(' ')).find(|k| !fuzz::alike(k.0, k.1)) { panic!("{at:?}: {a:.200} comes back as {b:.200}"); }
    assert_eq!(t.split(' ').count(), u.split(' ').count(), "{at:?}");
    v
}
#[test]
fn the_dust_of_a_room_is_there_once() { for at in scene::Place::ALL { line(&World::lab_at(5, at), at); } }
#[test]
fn one_that_is_awake_stays_awake_in_the_labs_line() {
    let mut w = World::lab(5);
    for k in tries::MOBS { w.mobs.clear(); let id = w.lab_beast(k, 8.5, 6.5); let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); if m.mode == gem_core::Mode::Sleep { m.mode = gem_core::Mode::Chase; } line(&w, scene::Place::Own); }
}
#[test]
fn whatever_is_put_down_is_in_the_labs_line() {
    use map::ThingKind::*;
    let mut w = World::lab(5);
    for k in [Key, Rattle, Ward, Snare, Bomb, Drop, Charges, Gem, Nest, Rubble, Slip] { w.floor.add_thing(k, 8.5, 6.5, 0); }
    let v = line(&w, scene::Place::Own);
    assert_eq!(v.floor.things.len(), w.floor.things.len());
}
#[test]
fn a_wall_that_was_blown_in_is_open_in_the_labs_line() {
    let (at, mut w, c) = scene::Place::ALL.into_iter().find_map(|at| { let w = World::lab_at(5, at); let c = w.floor.doors.iter().find(|d| d.kind == map::DoorKind::Crack)?.center(); Some((at, w, c)) }).expect("a crack somewhere");
    w.lab_do(|w| w.lab_bomb(c.0, c.1));
    for _ in 0..40 { w.step(&Input::default()); }
    let d = |w: &World| w.floor.doors.iter().find(|d| d.center() == c).unwrap().open;
    assert_eq!(d(&w), 1.);
    assert_eq!(d(&line(&w, at)), 1.);
}
#[test]
fn nobody_in_the_labs_line_has_more_life_than_there_is() {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(map::MobKind::Rat, 8.5, 6.5);
    let t = w.lab_text(5, scene::Place::Own);
    let bad = t.replace(",1,1,0,0,whole", ",7,1,0,0,whole");
    assert_ne!(t, bad);
    if let Some((v, ..)) = World::lab_read(&bad) { check::all(&v).unwrap(); }
}

/// What says that a floor cannot be left any more says so when it is so, and not before.
#[test]
fn a_floor_that_cannot_be_left_is_noticed() {
    let mut w = World::new(5, data::Delver::ALL[0]);
    assert_eq!(fuzz::way_on(&w), Ok(()));
    for t in &mut w.floor.things { if matches!(t.kind, map::ThingKind::Gem | map::ThingKind::Vein | map::ThingKind::Nest | map::ThingKind::Plinth | map::ThingKind::Lectern) { t.gone = true; } }
    assert!(fuzz::way_on(&w).unwrap_err().contains("toll"));
}

/// A key that is set down and taken up all day is one thing on the floor, and not a thousand.
#[test]
fn a_key_set_down_again_takes_no_more_room() {
    let mut w = World::lab(5);
    (w.player.keys, w.player.items) = (1, vec![data::Item::Rattle]);
    w.mobs.clear();
    w.player.safe_until = f32::MAX;
    let had = w.floor.things.len();
    for k in 0..60 {
        w.step(&Input { drop_key: true, ..Input::default() });
        assert!(w.use_item(0).is_empty());
        for _ in 0..tuning::item_use::SET.1 { w.step(&Input::default()); }
        assert_eq!((w.player.keys, w.player.items.len()), (0, 0), "{k}");
        for t in w.floor.things.iter_mut().filter(|t| !t.gone && matches!(t.kind, map::ThingKind::Key | map::ThingKind::Rattle)) { t.gone = true; }
        (w.player.keys, w.player.items) = (1, vec![data::Item::Rattle]);
    }
    assert_eq!(w.floor.things.len(), had + 2);
    check::all(&w).unwrap();
}

/// A place no belt has is empty, and is not looked for one by one: that took for ever.
#[test]
fn a_place_no_belt_has_is_empty() {
    let mut w = World::lab(5);
    (w.player.items, w.player.slots) = (vec![data::Item::Rattle; 3], 8);
    for p in [3, 40, 1 << 40, usize::MAX] { assert!(!w.use_item(p).is_empty()); }
    assert_eq!(w.player.items.len(), 3);
    assert_eq!(w.use_item(2), "");
}
