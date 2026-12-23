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
    for t in &mut w.floor.things { t.gone = true; }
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
    proves("shoved", stage, &[Piece::Burn], 12., |w, _| w.mobs.iter().any(|m| m.burning()));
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
    let has = [Piece::Break];
    let mut w = bare();
    stands(&mut w, 4.5, 10.5);
    w.lab_pillar(5.5, 7.5);
    w.lab_guard(15.5, 4.5, true);
    let mut bot = Bot::with(true, &has);
    let (mut all, mut woke) = (vec![], false);
    for n in 0..45 * 60 {
        // They sleep until it is ready for them.
        if n == 20 * 60 { assert!(!saw(&all, Ev::PillarGives), "too soon"); let m = &mut w.mobs[0]; assert_eq!(m.mode, Mode::Sleep); m.set(Mode::Rise); woke = true; }
        let i = bot.play(&w);
        if std::env::var_os("TELL").is_some() && n % 60 == 0 { println!("{:5.1} at {:.1},{:.1} foes {:?} stands {:?} wants {}", w.time, w.player.x, w.player.y, w.mobs.iter().map(|m| (m.mode, m.x, m.y, m.hp)).collect::<Vec<_>>(), w.props.iter().map(|p| p.body.left as f32 / p.body.skin.len() as f32).collect::<Vec<_>>(), bot.goal_text(&w)); }
        w.step(&i);
        check::step(&w).unwrap();
        all.append(&mut w.events);
    }
    assert!(woke);
    let k = all.iter().position(|e| e.kind == Ev::RoofFall).unwrap_or_else(|| panic!("it stands; {:.1},{:.1} {:?}", w.player.x, w.player.y, w.mobs.iter().map(|m| (m.mode, m.x, m.y, m.hp)).collect::<Vec<_>>()));
    assert!(all[k..].iter().any(|e| e.kind == Ev::Hit && e.n >= 6.), "on nobody");
    assert!(w.stats.lives_lost <= 1 && w.ended_by.is_empty(), "{} {}", w.stats.lives_lost, w.ended_by);
}
