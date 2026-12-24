//! Whoever is under something that a blast tips over hears it before it strikes, in time to step aside.
use gem_core::map::ThingKind;
use gem_core::state::*;
use gem_core::tuning::DT;
use gem_core::World;

/// What costs a heart has said so for this long.
const WARNS: f32 = 0.8;

/// A bomb on one side of it and the player on the other, who does not move. Seconds from the first groan and from the blast until it strikes.
fn struck(kind: ThingKind, blast: f32, stands: f32, turn: f32) -> Option<(f32, f32)> {
    let mut w = World::lab(5);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone = true; }
    let (x, y) = (9.5, 7.5);
    w.lab_rest(kind, x, y);
    w.step(&Input::default());
    let (c, s) = (turn.cos(), turn.sin());
    let at = (x + c * stands, y + s * stands);
    w.lab_bomb(x - c * blast, y - s * blast);
    let (mut boom, mut groan) = (None, None);
    for _ in 0..(6. / DT) as i32 {
        (w.player.x, w.player.y, w.player.safe_until) = (at.0, at.1, 0.);
        let lives = { w.player.lives = 9; w.player.lives };
        w.events.clear();
        w.step(&Input::default());
        for e in &w.events { if e.kind == Ev::Boom { boom = Some(w.time); } if e.kind == Ev::Groan && groan.is_none() { groan = Some(w.time); } }
        if w.player.lives < lives && (groan.map_or(0., |g| w.time - g) - 0.72f32).abs() < 0.01 { println!("BY {kind:?} {blast} {stands} {turn}: {:?}; {:?}; {:?}", w.fate.losses.last().map(|l| &l.by), w.events.iter().map(|e| (e.kind, e.h)).collect::<Vec<_>>(), w.lost.iter().filter(|l| l.shard.is_some() && (l.at.0 - at.0).hypot(l.at.1 - at.1) < 1.5).map(|l| (l.id, l.figure, l.body.left, l.at, l.v)).collect::<Vec<_>>()); }
        if w.player.lives < lives && w.events.iter().all(|e| e.kind != Ev::Boom) && let Some(b) = boom { return Some((groan.map_or(0., |g| w.time - g), w.time - b)); }
    }
    None
}

#[test]
fn what_a_blast_tips_groans_before_it_strikes() {
    let (mut n, mut least) = (0, f32::MAX);
    for kind in [ThingKind::Statue, ThingKind::Pillar] { for blast in [0.8, 1.4, 2., 2.8] { for stands in [0.8, 1., 1.3, 1.7, 2.1] { for turn in [0., 0.7, 1.571, 3.142, 4.4] {
        let Some((heard, after)) = struck(kind, blast, stands, turn) else { continue };
        n += 1;
        println!("ROW {kind:?} {blast} {stands} {heard:.2} {after:.2}");
        if heard < least { println!("{kind:?}, blast {blast} off, standing {stands} off, towards {turn}: {heard:.2} s after the groan, {after:.2} after the blast"); least = heard; }
    } } } }
    println!("{n} strikes, the shortest {least:.2} s after it was heard");
    assert!(n > 20 && least >= WARNS, "{n} {least}");
}

#[test]
fn zz_trace() {
    let mut w = World::lab(5);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone = true; }
    w.lab_rest(ThingKind::Pillar, 9.5, 7.5);
    w.step(&Input::default());
    let (c, s) = (4.4f32.cos(), 4.4f32.sin());
    w.lab_bomb(9.5 - c * 1.4, 7.5 - s * 1.4);
    for k in 0..90 { (w.player.x, w.player.y, w.player.lives) = (3.5, 3.5, 9); w.events.clear(); w.step(&Input::default());
        eprintln!("T {k} {:?} | {}", w.events.iter().map(|e| (e.kind, (e.h * 100.) as i32)).collect::<Vec<_>>(), w.lost.iter().filter(|l| l.shard.is_some()).map(|l| format!("{} n{} z{:.2} r{}", l.id, l.body.left, l.at.2, l.rests)).collect::<Vec<_>>().join("; ")); }
}
