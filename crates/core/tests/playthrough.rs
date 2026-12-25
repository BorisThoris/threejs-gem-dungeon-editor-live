//! Whole runs, played by the bot through the same inputs a person has.

use gem_core::bot::Bot;
use gem_core::tuning::*;
use gem_core::*;

/// Plays until the run ends, `minutes` of game time pass, or the crossroads are reached and `then` has had its say.
fn run(seed: u32, delver: Delver, greedy: bool, minutes: f32, crown: bool) -> World {
    let mut w = World::new(seed, delver);
    // `BITES=off|full` plays all of these with wounds as that setting has them, and not the light one.
    if let Ok(b) = std::env::var("BITES") { w.set_bites(*gem_core::wounds::Bites::ALL.iter().find(|k| k.word().eq_ignore_ascii_case(&b)).expect("off, light or full")); }
    let mut bot = Bot::new(greedy);
    let most = (minutes * 60. / DT) as u32;
    for _ in 0..most {
        let input = bot.play(&w);
        w.step(&input);
        check(&w);
        w.events.clear();
        match w.phase {
            Phase::Crossroads => if crown { w.face_crown() } else { w.climb_out() },
            Phase::Won | Phase::Lost => break,
            _ => {}
        }
    }
    w
}

/// Things that must be true on every step of every run.
fn check(w: &World) {
    // The books are dear, so not on every step.
    let r = if (w.time / DT) as u32 % 40 == 0 { play::check::all(w) } else { play::check::step(w) };
    if let Err(e) = r { panic!("seed {} floor {} at {:.1}: {e}", w.seed, w.depth, w.time); }
}

#[test]
fn the_dungeon_can_be_finished() {
    let runs = 60;
    // Whoever is free takes the next one: the runs are of very different lengths. No more threads than the tests were given.
    let given = std::env::var("RUST_TEST_THREADS").ok().and_then(|n| n.parse().ok()).unwrap_or(12);
    let next = std::sync::atomic::AtomicU32::new(0);
    let mut why: Vec<(u32, bool, bool, String)> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..std::thread::available_parallelism().map_or(4, |n| n.get()).min(given)).map(|_| s.spawn(|| {
            let mut why = vec![];
            loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= runs { return why; }
                let d = Delver::ALL[seed as usize % Delver::ALL.len()];
                let w = run(seed * 7919 + 5, d, seed % 2 == 0, 25., false);
                why.push((seed, w.phase == Phase::Won, w.depth > 1 || w.phase == Phase::Won, format!("{seed:>3} {:<11} {:?} depth {} gems {}/{} lives {} heat {:.1} {:.0}s kills {} rooms {} {}", d.info().name, w.phase, w.depth, w.player.gems, w.toll, w.player.lives, w.heat, w.stats.seconds, w.stats.kills, w.stats.rooms, w.ended_by)));
            }
        })).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    why.sort();
    for w in &why { println!("{}", w.3); }
    let (out, crossed) = (why.iter().filter(|w| w.1).count() as u32, why.iter().filter(|w| w.2).count() as u32);
    println!("escaped {out}/{runs}, past the first floor {crossed}/{runs}");
    assert!(crossed * 10 >= runs * 8, "only {crossed} of {runs} runs got off the first floor");
    assert!(out * 10 >= runs * 3, "only {out} of {runs} runs got out: too hard, or something is broken");
}

/// Whoever leaves the satchel standing where the run begins, and never takes it up again, can get out all the same.
#[test]
fn a_run_can_be_won_without_the_satchel() {
    let won = (0..16).filter(|seed| {
        let mut w = World::new(seed * 7919 + 5, Delver::ALL[*seed as usize % Delver::ALL.len()]);
        for k in 0..16 { if w.player.wears_satchel() { w.step(&Input { aim: Some(k as f32 * 0.4), bag: true, ..Default::default() }); } }
        assert!(!w.player.wears_satchel(), "{}", w.notice);
        let mut bot = Bot::new(false);
        for _ in 0..(25. * 60. / DT) as u32 {
            let input = Input { bag: false, ..bot.play(&w) };
            w.step(&input);
            check(&w);
            w.events.clear();
            match w.phase { Phase::Crossroads => w.climb_out(), Phase::Won | Phase::Lost => break, _ => {} }
        }
        println!("{seed} {:?} depth {} slots {} at {:.0}s", w.phase, w.depth, w.player.slots, w.time);
        assert!(w.player.slots == 4);
        w.phase == Phase::Won
    }).count();
    assert!(won >= 4, "{won} of 16");
}
#[test]
fn the_same_inputs_make_the_same_run() {
    let play = || { let w = run(4242, Delver::ALL[0], true, 4., false); (w.player.x.to_bits(), w.player.y.to_bits(), w.player.gems, w.alarm.to_bits(), w.player.ether.to_bits(), w.grains.len(), w.grains.iter().map(|g| g.x.to_bits().rotate_left(7) ^ g.y.to_bits() ^ g.h.to_bits().rotate_left(13)).fold(0, |a: u32, b| a.rotate_left(1) ^ b), w.mobs.iter().map(|m| m.x.to_bits() ^ m.y.to_bits()).fold(0, |a, b| a ^ b)) };
    assert_eq!(play(), play());
}

#[test]
fn a_checkpoint_brings_back_the_same_floor() {
    // The first of a few runs that gets down a stair.
    let w = (77..97).find_map(|seed| {
        let (mut w, mut bot) = (World::new(seed, Delver::ALL[2]), Bot::new(false));
        while w.phase != Phase::Lost && w.depth == 1 && w.time < 900. { let i = bot.play(&w); w.step(&i); w.events.clear(); }
        (w.depth == 2 && w.phase != Phase::Lost).then_some(w)
    }).expect("somebody gets that far");
    let r = World::resume(w.checkpoint()).expect("a save it wrote itself");
    assert_eq!((r.depth, r.seed, r.toll, r.floor.tiles.clone(), &r.player.items, &r.player.relics), (w.depth, w.seed, w.toll, w.floor.tiles.clone(), &w.player.items, &w.player.relics));
    assert_eq!(r.checkpoint(), w.checkpoint());
    for junk in ["", "gem1 ", "gem1 seed=1 depth=99", "gem1 seed=x cycle=0 depth=1", "nonsense=4"] { assert!(World::resume(junk).is_none(), "{junk:?} should not load"); }
}

#[test]
fn the_crown_can_be_taken() {
    let mut won = 0;
    for seed in 0..12 {
        let mut w = World::new(seed, Delver::ALL[0]);
        w.phase = Phase::Crossroads;
        w.player.weapon = Weapon::Axe;
        w.player.weapons.push(Weapon::Axe);
        w.face_crown();
        let mut bot = Bot::new(true);
        for _ in 0..60 * 240 { let i = bot.play(&w); w.step(&i); check(&w); w.events.clear(); if matches!(w.phase, Phase::Won | Phase::Lost) { break; } }
        println!("{seed}: {:?} after {:.0}s, lives {}", w.phase, w.time, w.player.lives);
        assert!(w.phase != Phase::Play, "the duel must end");
        won += (w.phase == Phase::Won) as u32;
    }
    assert!(won >= 4, "the bot beat the Crown Warden {won} times in 12");
}

#[test]
fn the_crown_keeps_time() {
    let mut w = World::new(3, Delver::ALL[0]);
    w.phase = Phase::Crossroads;
    w.face_crown();
    let crown = |w: &World| w.mobs.iter().find(|m| m.kind == gem_core::map::MobKind::Crown).map(|m| (m.mode, m.t)).unwrap();
    for _ in 0..600 {
        let (mode, t) = crown(&w);
        w.step(&Input::default());
        let now = crown(&w);
        assert!(now.0 != mode || (now.1 - t - DT).abs() < 1e-3 || now.1 <= DT, "{t} went to {} in one step", now.1);
        if w.phase != Phase::Play { break; }
    }
}

#[test]
#[ignore = "a measurement, not a check: cargo test --release -- --ignored --nocapture how_long"]
fn how_long_a_step_takes() {
    // Figures are sampled behind the title screen, so that is not part of a step.
    while !gem_matter::warm(std::time::Duration::MAX) {}
    // Per step: how long, when, how many grains were free, and whether it opened a floor. The same run several times over, and
    // of each step the quickest, so that what else the machine is doing does not count.
    let play = || {
        let mut w = World::new(9, Delver::ALL[0]);
        let mut bot = Bot::new(true);
        let mut t: Vec<(f32, f32, usize, &str)> = vec![];
        while t.len() < 60 * 60 * 5 {
            let i = bot.play(&w);
            let (floor, at) = ((w.cycle, w.depth), std::time::Instant::now());
            w.step(&i);
            let us = at.elapsed().as_secs_f32() * 1e6;
            let saw = |e: Ev| w.events.iter().any(|x| x.kind == e);
            let what = if floor != (w.cycle, w.depth) { "a new floor" } else if w.events.iter().filter(|e| e.kind == Ev::Shed).count() > 1 { "blows" } else if saw(Ev::Shed) { "a blow" } else if w.mobs.iter().any(|m| m.burning()) { "a body on fire" } else if saw(Ev::Smash) { "something smashed" } else { "" };
            t.push((us, t.len() as f32 * DT, w.grains.len(), what));
            w.events.clear();
            w.player.lives = 3;
            if w.phase == Phase::Crossroads { w.continue_cycle(); }
        }
        t
    };
    let mut t = play();
    let once = t.iter().map(|t| t.0 as f64).sum::<f64>() / t.len() as f64;
    for _ in 0..4 { for (a, b) in t.iter_mut().zip(play()) { assert_eq!((a.2, a.3), (b.2, b.3)); a.0 = a.0.min(b.0); } }
    let n = t.len();
    println!("{n} steps: {once:.1} us each the first time, {:.1} at best, {} free grains on average", t.iter().map(|t| t.0 as f64).sum::<f64>() / n as f64, t.iter().map(|t| t.2).sum::<usize>() / n);
    t.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("median {:.0}, 99th {:.0}, worst {:.0} us", t[n / 2].0, t[n / 100].0, t[0].0);
    for t in &t[..14] { println!("  {:7.0} us at {:.2} s, {} grains {}", t.0, t.1, t.2, t.3); }
}
