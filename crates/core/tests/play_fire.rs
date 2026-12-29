//! What the pieces in `play::fire` do, each on a stage of its own and through `Input` alone.

use gem_core::bot::Bot;
use gem_core::map::*;
use gem_core::play::{Piece, check};
use gem_core::*;
use gem_matter::Stuff;

/// Everything that happened in so many seconds, and the world after it. It stops as soon as `done` says.
fn plays(mut w: World, has: &[Piece], secs: f32, done: impl Fn(&World, &[Event]) -> bool) -> (World, Vec<Event>, bool) {
    let (mut bot, mut all): (_, Vec<Event>) = (Bot::with(true, has), vec![]);
    for n in 0..(secs * 60.) as u32 {
        let i = bot.play(&w);
        if std::env::var_os("TELL").is_some() && n % 30 == 0 { println!("{:5.1} at {:.1},{:.1} {:?} lit {:.1} oil {} fires {:?} foes {:?} wants {}", w.time, w.player.x, w.player.y, w.player.weapon, w.player.blade_heat(w.time), w.pools.cells.len(), w.fires.iter().map(|f| (f.x, f.y)).collect::<Vec<_>>(), w.mobs.iter().map(|m| (m.mode, m.x, m.y, m.hp, m.burning())).collect::<Vec<_>>(), bot.goal_text(&w)); println!("      {:?}", all.iter().rev().take_while(|e: &&Event| e.h != -7.).map(|e| e.kind).filter(|k| !matches!(k, Ev::Step | Ev::Grain | Ev::Unravel | Ev::Shed)).take(12).collect::<Vec<_>>()); if let Some(e) = all.last_mut() { e.h = -7.; } }
        w.step(&i);
        let r = if n % 40 == 0 { check::all(&w) } else { check::step(&w) };
        if let Err(e) = r { panic!("at {:.2}: {e}", w.time); }
        all.append(&mut w.events);
        if done(&w, &all) { return (w, all, true); }
    }
    (w, all, false)
}
fn saw(e: &[Event], k: Ev) -> bool { e.iter().any(|x| x.kind == k) }
/// The lab with nothing in it but what is put there.
fn bare() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    // With what stood there goes what kept others out of its place: whoever is put there could not take a step.
    for t in &mut w.floor.things { t.gone = true; if t.solid { let i = (t.y as i32 * w.floor.w + t.x as i32) as usize; w.floor.flags[i] &= !(SOLID | ROUND); } }
    // Whoever is short of powder has to come nearer.
    w.player.charges = 0;
    w.player.weapons = vec![Weapon::Sword, Weapon::Pistol];
    w.lab_pillar(16.5, 2.5);
    w.step(&Input::default());
    w.events.clear();
    w
}
fn thing(w: &mut World, k: ThingKind, x: f32, y: f32) -> usize { let t = w.floor.add_thing(k, x, y, 0); t.on = true; let i = t.id; w.lab_pillar(16.5, 2.5); i }
/// Somebody who is up and has seen the player.
fn comes(w: &mut World, x: f32, y: f32) -> u32 { let id = w.lab_guard(x, y, false); let m = w.mobs.last_mut().unwrap(); m.set(Mode::Chase); m.timer = 9.; id }
fn stands(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
/// It happens with the piece, not without it, nobody is hurt by it, and it happens the same way twice.
fn proves(name: &str, stage: impl Fn() -> World, has: &[Piece], secs: f32, done: impl Fn(&World, &[Event]) -> bool + Copy) -> World {
    let (w, e, did) = plays(stage(), has, secs, done);
    let kinds: Vec<_> = e.iter().map(|e| e.kind).filter(|k| !matches!(k, Ev::Step | Ev::Grain | Ev::Swing)).collect();
    assert!(did, "{name}: not in {secs} s; at {:.1},{:.1} with {} lives and {:?}: {:?}", w.player.x, w.player.y, w.player.lives, w.mobs.iter().map(|m| (m.kind, m.mode, m.x, m.y, m.hp, m.burning())).collect::<Vec<_>>(), &kinds[..kinds.len().min(60)]);
    println!("{name}: in {:.1} s", w.dwell);
    assert_eq!(w.stats.lives_lost, 0, "{name}: hurt; {kinds:?}");
    let (again, _, _) = plays(stage(), has, secs, done);
    assert_eq!((w.time, w.player.x, w.player.y, w.grains.len()), (again.time, again.player.x, again.player.y, again.grains.len()), "{name}: the same again");
    assert!(!plays(stage(), &[], secs, done).2, "{name}: anybody does it");
    // And lives to tell of it.
    let (w, _, _) = plays(w, has, 8., |_, _| false);
    assert!(w.phase == Phase::Play && w.stats.lives_lost <= 1, "{name}: {} lives lost after, {}", w.stats.lives_lost, w.ended_by);
    w
}

#[test]
fn the_blade_goes_through_a_flame_before_a_fight() {
    for kind in [ThingKind::Brazier, ThingKind::Torch] {
        proves(&format!("{kind:?}"), || { let mut w = bare(); stands(&mut w, 9.5, 10.5); if kind == ThingKind::Torch { thing(&mut w, kind, 9.5, 11.9); let t = w.floor.things.iter_mut().rfind(|t| t.kind == kind).unwrap(); t.face = -std::f32::consts::FRAC_PI_2; } else { thing(&mut w, kind, 7.5, 10.5); } comes(&mut w, 9.5, 3.); w }, &[Piece::Torch], 4., |_, e| saw(e, Ev::BladeLit));
    }
}

#[test]
fn oil_is_spilt_and_lit_under_whoever_comes() {
    // A cask says what is in it. Somebody sleeps beyond it, and wakes at the noise.
    let stage = || { let mut w = bare(); stands(&mut w, 9.5, 10.5); thing(&mut w, ThingKind::Cask, 9.5, 7.5); thing(&mut w, ThingKind::Brazier, 6.5, 9.5); w.lab_guard(9.5, 3., false); w };
    proves("cask", stage, &[Piece::Torch, Piece::Burn], 20., |w, e| saw(e, Ev::Pour) && w.mobs.iter().any(|m| m.burning()) && !w.fires.is_empty());
}

#[test]
fn a_brazier_goes_over_onto_whoever_is_behind_it() {
    let stage = || { let mut w = bare(); stands(&mut w, 9.5, 9.5); thing(&mut w, ThingKind::Brazier, 9.5, 7.5); w.lab_pour(Stuff::Oil, 9.5, 5.5); w.lab_guard(9.5, 5.5, false); w };
    proves("kicked", stage, &[Piece::Burn], 12., |w, _| w.mobs.iter().any(|m| m.burning()));
    // Or by a ball, from across the room.
    let stage = || { let mut w = bare(); stands(&mut w, 9.5, 11.); w.player.charges = 3; thing(&mut w, ThingKind::Brazier, 9.5, 6.5); w.lab_pour(Stuff::Oil, 9.5, 5.); w.lab_guard(9.5, 4.5, false); w };
    proves("shot", stage, &[Piece::Burn], 8., |w, _| w.mobs.iter().any(|m| m.burning()));
}

/// Standing in it with fire about: the way out is taken, and nothing is lit from there.
#[test]
fn nobody_lights_what_they_stand_in() {
    let mut w = bare();
    stands(&mut w, 9.5, 8.5);
    for y in 0..3 { for x in 0..3 { w.lab_pour(Stuff::Oil, 8.5 + x as f32, 6.5 + y as f32); } }
    w.lab_blade();
    comes(&mut w, 9.5, 3.);
    let (w, e, _) = plays(w, &[Piece::Torch, Piece::Burn], 12., |_, _| false);
    assert!(saw(&e, Ev::Ignite), "it is lit in the end");
    assert_eq!(w.stats.lives_lost, 0, "{}", w.ended_by);
}

#[test]
fn a_tub_is_broken_over_a_fire() {
    let stage = || { let mut w = bare(); stands(&mut w, 9.5, 10.5); let t = thing(&mut w, ThingKind::Tub, 9.5, 7.5); w.floor.things[t].on = false; for x in 0..2 { w.lab_pour(Stuff::Oil, 9.5 + x as f32, 5.8); } w.lab_light(9.5, 5.5); w };
    proves("tub", stage, &[Piece::Flood], 4.5, |_, e| saw(e, Ev::Quench));
}

#[test]
fn a_charge_goes_into_the_wet_they_stand_in() {
    let stage = || { let mut w = bare(); stands(&mut w, 9.5, 10.5); w.player.ether = 40.; for y in 0..4 { w.lab_pour(Stuff::Water, 9., 4.5 + y as f32); w.lab_pour(Stuff::Water, 10., 4.5 + y as f32); } comes(&mut w, 9.5, 4.5); w };
    proves("charge", stage, &[Piece::Flood], 4., |_, e| saw(e, Ev::Arc) && saw(e, Ev::Hit));
}

#[test]
fn a_cracked_wall_comes_down() {
    let w = proves("wall", || World::lab_weak(0), &[Piece::Break], 40., |_, e| saw(e, Ev::WallFall));
    assert!(!w.floor.opened.is_empty());
}

/// The pillar is cut nearly through while nobody is up, and the rest of it when somebody is.
#[test]
fn a_roof_comes_down_on_whoever_is_led_under_it() {
    // From one place it is luck: a player who only pushed them away had them under one roof in ten.
    let from: Vec<(f32, f32, f32)> = (0..12).flat_map(|x| (0..4).map(move |k| (11.5 + x as f32 * 0.5, 3.5 + k as f32, [10.5, 9.5][x % 2]))).collect();
    let runs = gem_asked::map(0..from.len() as u32, |i| leads(from[i as usize]));
    let many = |is: fn(&Led) -> bool| runs.iter().filter(|r| is(r)).count();
    let (falls, hits, soon) = (many(|r| r.fell), many(|r| r.hit), many(|r| r.soon));
    println!("{hits} of {falls}, {soon} too soon");
    for r in runs.iter().filter(|r| !r.fell) { println!("it stands: {}", r.how); }
    assert!(falls >= 36, "it stands: {falls} of {} came down", from.len());
    assert!(hits * 4 >= falls, "on nobody: {hits} of {falls}");
    // Now and then it is cut too deep, and goes by itself.
    assert!(soon * 10 <= from.len(), "too soon: {soon}");
}
/// Whether the roof came down, on them, and before anybody was near the pillar.
#[derive(Default)]
struct Led { fell: bool, hit: bool, soon: bool, how: String }
/// The guard sleeps at the first two, the player begins at the height of the third.
fn leads((gx, gy, y): (f32, f32, f32)) -> Led {
    let mut w = bare();
    stands(&mut w, 4.5, y);
    w.lab_pillar(5.5, 7.5);
    w.lab_guard(gx, gy, true);
    let mut bot = Bot::with(true, &[Piece::Break]);
    let (mut all, mut led, had) = (vec![], Led::default(), w.building.fallen.len());
    for n in 0..45 * 60 {
        // They sleep until it is ready for them, unless they heard it.
        if n == 20 * 60 && w.mobs.first().is_some_and(|m| m.mode == Mode::Sleep) { w.mobs[0].set(Mode::Rise); }
        let i = bot.play(&w);
        w.step(&i);
        check::step(&w).unwrap();
        led.soon |= w.events.iter().any(|e| e.kind == Ev::PillarGives && (w.mobs[0].x - e.x).hypot(w.mobs[0].y - e.y) > 2.5);
        // Its stones strike on their way down, before the crash is heard.
        led.hit |= w.building.fallen.len() > had && w.events.iter().any(|e| e.kind == Ev::Hit && e.n >= 6.);
        all.append(&mut w.events);
    }
    assert!(w.stats.lives_lost <= 1 && w.ended_by.is_empty(), "{gx},{gy}: {} {}", w.stats.lives_lost, w.ended_by);
    led.fell = all.iter().any(|e| e.kind == Ev::RoofFall);
    let times = |k: Ev| all.iter().filter(|e| e.kind == k).count();
    led.how = format!("from {gx},{gy}: {} kicks, {} blows, {} wounds; {:?}", times(Ev::Kick), times(Ev::Swing), times(Ev::Hurt), w.mobs.first().map(|m| (m.x, m.y, m.mode, m.hp)));
    led
}

/// `SEED=7 STYLE=arsonist WITHOUT=burn cargo test ... one_run -- --ignored --nocapture`: the same run as the sweep's, told step by
/// step from `FROM` seconds on, or for the last twenty before it ends.
#[test]
#[ignore = "to look at one run"]
fn one_run() {
    let var = |k: &str| std::env::var(k).ok();
    let seed: u32 = var("SEED").map_or(0, |v| v.parse().unwrap());
    let style = var("STYLE").and_then(|s| gem_core::play::Style::named(&s)).unwrap_or(gem_core::play::Style::Arsonist);
    let without: Vec<Piece> = var("WITHOUT").map_or(vec![], |v| v.split(',').filter_map(Piece::named).collect());
    let with: Vec<Piece> = var("WITH").map_or(vec![], |v| v.split(',').filter_map(Piece::named).collect());
    let d = Delver::ALL[seed as usize % Delver::ALL.len()];
    let mut w = World::new(seed.wrapping_mul(7919).wrapping_add(5), d);
    let mut bot = gem_core::play::tally::player(style, &without, &with);
    let mut said = std::collections::VecDeque::new();
    let from: Option<f32> = var("FROM").map(|v| v.parse().unwrap());
    for n in 0..25 * 3600 {
        let i = bot.play(&w);
        let near: Vec<_> = w.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Dead && (m.x - w.player.x).hypot(m.y - w.player.y) < 7.).map(|m| format!("{:?} {:?} {:.1},{:.1} {}{}", m.kind, m.mode, m.x, m.y, m.hp, if m.burning() { " burns" } else { "" })).collect();
        let at = format!("{:6.1} f{} at {:.1},{:.1} {} lives {} powder {:?} hot {:.1} go {:.1},{:.1}{}{} fires {:?} {near:?} {}", w.time, w.depth, w.player.x, w.player.y, w.player.lives, w.player.charges, w.player.weapon, w.player.blade_heat(w.time), i.mx, i.my, if i.attack { " STRIKES" } else { "" }, if i.kick { " KICKS" } else { "" }, w.fires.iter().filter(|f| (f.x as f32 - w.player.x).hypot(f.y as f32 - w.player.y) < 5.).map(|f| (f.x, f.y)).collect::<Vec<_>>(), bot.goal_text(&w));
        w.step(&i);
        let kinds: Vec<_> = w.events.iter().map(|e| e.kind).filter(|k| !matches!(k, Ev::Step | Ev::Grain | Ev::Unravel | Ev::Clink | Ev::Shed)).collect();
        if n % 15 == 0 || !kinds.is_empty() { let line = format!("{at} {kinds:?}"); if let Some(f) = from { if w.stats.seconds > f && w.stats.seconds < f + 30. { println!("{line}"); } } else { said.push_back(line); if said.len() > 160 { said.pop_front(); } } }
        for e in &w.events { if matches!(e.kind, Ev::Hurt | Ev::Arc | Ev::RoofFall | Ev::WallFall | Ev::Quench) { println!("{:.1} s: {:?}, {} lives", w.stats.seconds, e.kind, w.player.lives); } }
        w.events.clear();
        match w.phase { Phase::Crossroads => w.climb_out(), Phase::Won | Phase::Lost => break, _ => {} }
    }
    for l in said { println!("{l}"); }
    println!("{:?} by {:?} on floor {} after {:.0} s", w.phase, w.ended_by, w.depth, w.stats.seconds);
}
/// What comes down at the other end of the floor is no reason to lower the blade: the fight goes as it would without.
#[test]
fn a_roof_far_off_stays_nobodys_hand() {
    let fight = |falls: bool| {
        let mut w = bare();
        stands(&mut w, 4.5, 10.5);
        comes(&mut w, 5.5, 10.5);
        w.lab_pillar(12.5, 5.5);
        if falls { w.lab_give(w.floor.things.iter().rposition(|t| t.kind == ThingKind::Pillar && !t.gone).expect("a pillar")); }
        let mut bot = Bot::with(true, &[Piece::Break]);
        let (mut did, mut due) = (vec![], false);
        for _ in 0..90 {
            let i = bot.play(&w);
            did.push((i.attack, i.kick, i.mx, i.my));
            w.step(&i);
            due |= !w.building.falls.is_empty();
            assert!(!saw(&w.events, Ev::RoofFall), "it has not come yet");
            w.events.clear();
        }
        assert_eq!(due, falls);
        did
    };
    let (with, without) = (fight(true), fight(false));
    assert!(without.iter().any(|i| i.0), "there is somebody to strike");
    assert_eq!(with, without);
}
