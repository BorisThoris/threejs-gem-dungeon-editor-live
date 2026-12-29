//! What a foot finds: the stuffs' grip, for the player and for creatures alike.

use gem_core::map::MobKind;
use gem_core::*;
use gem_matter::{Stuff, bank};

const POURED: [Option<Stuff>; 8] = [None, Some(Stuff::Oil), Some(Stuff::Tallow), Some(Stuff::Ice), Some(Stuff::Water), Some(Stuff::Blood), Some(Stuff::Bile), Some(Stuff::Clinker)];

/// A strip of it across the lab's floor.
fn strip(s: Option<Stuff>) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    if let Some(s) = s {
        for i in 0..9 { w.lab_pour(s, 6.5 + i as f32, 7.); }
        // One pour does not reach the next. In between there is dry floor, and that stops whoever slides.
        if bank::slick(s) { for i in 0..8 { w.lab_pour(s, 7. + i as f32, 7.); } }
    }
    w
}

/// Sprints over it, lets go, walks back: every step's place and speed, to the bit, summed; and how far it coasted.
fn runs(s: Option<Stuff>) -> (u64, f32) {
    let mut w = strip(s);
    (w.player.x, w.player.y) = (7., 7.);
    let (mut sum, mut from) = (0u64, 0.);
    for n in 0..200 {
        let mx = if n < 40 { 1. } else if n < 120 { 0. } else { -1. };
        if n == 40 { from = w.player.x; }
        w.step(&Input { mx, sprint: n < 40, aim: Some(0.), ..Default::default() });
        w.events.clear();
        let p = &w.player;
        for v in [p.x, p.y, p.vx, p.vy] { sum = sum.rotate_left(7) ^ v.to_bits() as u64; }
        if n == 119 { from = w.player.x - from; }
    }
    (sum, from)
}

/// A guard kept chasing on it: where it went, to the bit, and how often it went over.
fn chased(s: Option<Stuff>) -> (u64, u32) {
    let mut w = strip(s);
    let id = w.lab_beast(MobKind::Bonehand, 7., 7.);
    let (mut sum, mut falls, mut was) = (0u64, 0, Mode::Idle);
    for n in 0..1200 {
        (w.player.x, w.player.y, w.player.lives) = (if n / 150 % 2 == 0 { 14. } else { 7. }, 7., 3);
        w.player.safe_until = w.time + 1.;
        w.step(&Input::default());
        w.events.clear();
        let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) else { break };
        if m.mode == Mode::Stagger && was != Mode::Stagger { falls += 1; }
        if matches!(m.mode, Mode::Sleep | Mode::Idle) { m.set(Mode::Chase); m.timer = 6.; }
        was = m.mode;
        for v in [m.x, m.y, m.face] { sum = sum.rotate_left(7) ^ v.to_bits() as u64; }
    }
    (sum, falls)
}

#[test]
fn what_is_slick_is_slick_for_everybody() {
    let dry = runs(None);
    for s in POURED {
        let (me, guard) = (runs(s), chased(s));
        println!("GRIP {s:?} {me:?} {guard:?}");
        let slick = s.is_some_and(bank::slick);
        // On what holds, a run is the same run to the bit; on what does not, one goes on a good way after letting go.
        if slick { assert!(me.1 > dry.1 * 2.5, "{s:?}: {} against {}", me.1, dry.1); } else { assert_eq!(me, dry, "{s:?}"); }
        assert!(slick || guard.1 == 0, "{s:?} had a guard over");
        // Tallow heaps, and does not lie deep enough all along the strip.
        if matches!(s, Some(Stuff::Oil | Stuff::Ice)) { assert!(guard.1 > 3, "{s:?}: {guard:?}"); }
    }
}
