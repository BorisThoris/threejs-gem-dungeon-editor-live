//! How a test player goes about it: each habit is seen to be kept, and the plain player's own mistakes stay mended.

use gem_core::bot::Bot;
use gem_core::map::{DoorKind, MobKind, SOLID, ThingKind};
use gem_core::play::{Piece, check};
use gem_core::*;
use gem_matter::Figure;

fn empty() -> World { let mut w = World::lab(5); w.mobs.clear(); w.player.items.clear(); at(&mut w, 9.5, 9.5); w }
fn at(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
/// Plays so many seconds and shows every step to `see`, with what was asked for.
fn plays(w: &mut World, b: &mut Bot, secs: f32, mut see: impl FnMut(&World, &Input)) {
    for _ in 0..(secs * 60.) as u32 { let i = b.play(w); w.step(&i); check::step(w).unwrap(); see(w, &i); w.events.clear(); }
    w.audit().unwrap();
}

// ---------------------------------------------------------------- the plain player
/// It once stood in front of the Keeper for twenty minutes, with the bomb in the tenth place or after.
#[test]
fn a_bomb_is_used_from_the_bottom_of_a_full_bag() {
    let mut w = empty();
    w.floor.add_thing(ThingKind::Stairs, 9.5, 2.5, 0);
    w.lab_beast(MobKind::Keeper, 9.5, 4.);
    w.player.items = vec![Item::Rattle; 14];
    w.player.items.push(Item::Bomb);
    w.player.slots = 16;
    let mut laid = false;
    plays(&mut w, &mut Bot::new(true), 20., |w, _| laid |= w.floor.things.iter().any(|t| t.kind == ThingKind::Bomb));
    assert!(laid, "at {:.1},{:.1}", w.player.x, w.player.y);
}
/// Two suits of different cut, both poor: it once changed from one into the other for as long as it was let.
#[test]
fn it_does_not_change_plates_for_ever() {
    let worn = { let mut w = empty(); w.lab_gear(0., true, false); w.player.gear.plates.as_ref().unwrap().0 };
    let other = Figure::ALL.iter().copied().find(|f| *f != worn && empty().lab_suit(*f, 0.4, 9.5, 7.5)).expect("somebody else wears plates");
    let mut w = empty();
    assert!(w.lab_suit(worn, 0.4, 6.5, 7.5) && w.lab_suit(other, 0.4, 12.5, 7.5));
    let (mut had, mut changes) = (None, 0);
    plays(&mut w, &mut Bot::new(true), 40., |w, _| { let f = w.player.gear.plates.as_ref().map(|p| p.0); if f != had { changes += 1; had = f; } });
    assert!((1..=2).contains(&changes), "{changes} times");
}

// ---------------------------------------------------------------- habits
#[test]
fn in_the_dark_it_puts_the_lamp_away_and_does_not_run() {
    let mut w = empty();
    w.floor.add_thing(ThingKind::Gem, 3.5, 3.5, 0);
    w.player.lamp_up = true;
    let mut ran = 0;
    plays(&mut w, &mut Bot::with(true, &[Piece::Dark]), 6., |_, i| ran += i.sprint as u32);
    assert!(!w.player.lamp_up && ran == 0 && w.player.gems > 0, "lamp {}, ran {ran}, gems {}", w.player.lamp_up, w.player.gems);
}
#[test]
fn it_goes_up_to_somebody_only_if_it_likes_a_fight() {
    let left = |b: &mut Bot| {
        let mut w = empty();
        w.lab_guard(4.5, 3.5, false);
        // Up, and minding its own business.
        w.mobs[0].set(Mode::Idle);
        plays(&mut w, b, 25., |_, _| {});
        w.mobs.iter().filter(|m| m.mode != Mode::Dead).count()
    };
    assert_eq!(left(&mut Bot::with(true, &[Piece::Hunt])), 0);
}
#[test]
fn it_drinks_when_it_is_hurt() {
    let mut w = empty();
    w.player.known.push(Item::Healing);
    w.player.items = vec![Item::Healing];
    w.player.lives = 6;
    plays(&mut w, &mut Bot::with(true, &[Piece::Belt]), 3., |_, _| {});
    assert!(w.player.lives > 6 && w.player.items.is_empty(), "{} lives, {:?}", w.player.lives, w.player.items);
}
/// The nearest it comes to a guard who stands between it and a gem, on its way there. What it does about him afterwards is no matter:
/// it may go back to one who is dead.
#[test]
fn whoever_shuns_company_goes_round_it() {
    let near = |p: &[Piece]| {
        let mut w = empty();
        at(&mut w, 9.5, 10.5);
        w.floor.add_thing(ThingKind::Gem, 9.5, 2.6, 0);
        w.lab_guard(9.9, 6.5, true);
        let mut d = f32::MAX;
        plays(&mut w, &mut Bot::with(true, p), 6., |w, _| if w.player.gems == 0 && let Some(m) = w.mobs.first() { d = d.min((m.x - w.player.x).hypot(m.y - w.player.y)); });
        assert!(w.player.gems > 0, "{p:?} never got the gem");
        d
    };
    let (plain, shy) = (near(&[]), near(&[Piece::Shun]));
    assert!(shy > plain, "{shy} against {plain}");
}
/// The Warden comes through a door after somebody with planks.
#[test]
fn it_bars_a_door_behind_it() {
    let mut barred = 0;
    for seed in gem_asked::seeds(12) {
        let mut w = World::new(seed * 7919 + 5, Delver::ALL[0]);
        w.mobs.clear();
        w.player.kits = 3;
        let Some((x, y, gx, gy)) = w.floor.doors.iter().filter(|d| d.kind == DoorKind::Door && !d.locked).find_map(|d| {
            let (x, y) = d.center();
            let (a, b) = if d.across { ((x + 1.3, y), (x - 3., y)) } else { ((x, y + 1.3), (x, y - 3.)) };
            let free = |p: (f32, f32)| w.floor.tile(p.0, p.1).open() && w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0;
            (free(a) && free(b)).then_some((a.0, a.1, b.0, b.1))
        }) else { continue };
        at(&mut w, x, y);
        w.lab_beast(MobKind::Warden, gx, gy);
        w.mobs[0].set(Mode::Chase);
        // The Warden may have it down again before the time is up.
        let mut shut = false;
        plays(&mut w, &mut Bot::with(true, &[Piece::Bar]), 4., |w, _| shut |= w.floor.doors.iter().any(|d| d.barred));
        barred += shut as u32;
    }
    println!("barred in {barred} of 12");
    if gem_asked::all("how many there are of all the seeds") { assert!(barred >= 3, "{barred}"); }
}
