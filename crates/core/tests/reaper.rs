//! What comes when you stay: running buys time from it, and leaving is the answer.

use gem_core::map::*;
use gem_core::nav::{FAR, Field};
use gem_core::tuning::*;
use gem_core::*;

/// Round and round in an empty room at a sprint.
#[test]
fn whoever_only_runs_is_caught() {
    let mut w = World::lab(5);
    // They carry what somebody sets out with, and not all that lies ready in the lab.
    w.player.weapons = World::new(5, Delver::ALL[0]).player.weapons;
    w.mobs.clear();
    let (cx, cy, r) = (9.5, 7., 3.);
    (w.player.x, w.player.y) = (cx + r, cy);
    w.lab_beast(MobKind::Reaper, cx - r, cy);
    let had = w.player.lives;
    let mut caught = None;
    for n in 0..(180. / DT) as u32 {
        let (dx, dy) = (w.player.x - cx, w.player.y - cy);
        // Along the ring, and back onto it.
        let a = dy.atan2(dx) + std::f32::consts::FRAC_PI_2 + (dx.hypot(dy) - r) * 0.8;
        w.step(&Input { mx: a.cos(), my: a.sin(), sprint: true, ..Default::default() });
        w.events.clear();
        if w.player.lives < had { caught = Some(n as f32 * DT); break; }
    }
    let at = caught.expect("it runs for three minutes and nothing comes of it");
    println!("caught after {at:.0} s");
    assert!((40. ..=150.).contains(&at), "caught after {at:.0} s: running should buy time, and not for ever");
}

/// From the way in to the stair of real floors, the moment it comes.
#[test]
fn whoever_heads_for_the_stair_at_once_gets_there() {
    let mut met = 0;
    for seed in gem_asked::seeds(24) {
        let mut w = World::new(seed * 7919 + 5, Delver::ALL[0]);
        w.mobs.clear();
        for t in &mut w.floor.things { if matches!(t.kind, ThingKind::Spikes | ThingKind::Dart | ThingKind::Flag) { t.gone = true; } }
        w.dwell = 60. * 60.;
        let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).map(|t| (t.x, t.y)).unwrap();
        let mut shut: Vec<bool> = w.floor.flags.iter().map(|f| f & SOLID != 0).collect();
        for d in w.floor.doors.iter().filter(|d| d.locked) { for t in d.tiles() { shut[(t.1 * w.floor.w + t.0) as usize] = true; } }
        let mut to = Field::new(&w.floor);
        to.flood(s.0, s.1, &shut, FAR - 1);
        let mut n = 0;
        while (w.player.x - s.0).hypot(w.player.y - s.1) > 1.5 && w.phase == Phase::Play && n < 60 * 60 {
            // Only the Reaper: the thief and the Harrier come with the same heat.
            w.mobs.retain(|m| m.kind == MobKind::Reaper);
            let at = to.step(w.player.x, w.player.y, false).unwrap_or(s);
            let a = (at.1 - w.player.y).atan2(at.0 - w.player.x);
            w.step(&Input { mx: a.cos(), my: a.sin(), sprint: true, ..Default::default() });
            w.events.clear();
            n += 1;
        }
        assert!(w.mobs.iter().any(|m| m.kind == MobKind::Reaper), "seed {seed}: it never came");
        assert!((w.player.x - s.0).hypot(w.player.y - s.1) <= 1.5 && w.player.lives > 0, "seed {seed}: {} lives, at {:.1},{:.1} after {:.0} s, the stair is at {s:?}", w.player.lives, w.player.x, w.player.y, n as f32 * DT);
        met += (w.player.lives < Delver::ALL[0].info().lives) as u32;
    }
    println!("{met} of 24 met it on the way");
}

/// Nor does it help to turn back whenever it is ahead.
#[test]
fn whoever_runs_in_a_ring_is_fetched_as_well() {
    // An empty piece of floor, five tiles across.
    let (mut w, at) = (0..200).find_map(|n| {
        let w = World::new(n * 7919 + 5, Delver::ALL[0]);
        let f = &w.floor;
        let free = |x: i32, y: i32| { let k = (y * f.w + x) as usize; f.tiles[k] == Tile::Floor && f.flags[k] & SOLID == 0 && !f.things.iter().any(|t| !t.gone && (t.x as i32, t.y as i32) == (x, y)) };
        let at = (4..f.h - 4).flat_map(|y| (4..f.w - 4).map(move |x| (x, y))).find(|(x, y)| (-3..=3).all(|j| (-3..=3).all(|i| free(x + i, y + j))))?;
        Some((w, (at.0 as f32 + 0.5, at.1 as f32 + 0.5)))
    }).expect("there is such a place");
    w.player.gems = 0;
    (w.player.x, w.player.y) = (at.0 + 2.6, at.1);
    let mut way = 1.;
    w.player.safe_until = 0.;
    let (mut came, mut struck) = (None, 0);
    for n in 0..60 * 60 * 30 {
        if w.phase != Phase::Play { break; }
        // Nobody else is asked: what is fast or walks can be fought, and this cannot.
        w.mobs.retain(|m| m.kind == MobKind::Reaper);
        if came.is_none() && !w.mobs.is_empty() { came = Some(n / 60); }
        let (dx, dy) = (w.player.x - at.0, w.player.y - at.1);
        let a = dy.atan2(dx);
        // Whichever way round leads away from it.
        if let Some(m) = w.mobs.first() { let (ax, ay) = (w.player.x - m.x, w.player.y - m.y); if ax.hypot(ay) < 4. { let along = -a.sin() * ax + a.cos() * ay; if along * way < -0.3 { way = -way; } } }
        let a = a + 0.4 * way;
        let (tx, ty) = (at.0 + a.cos() * 2.6 - w.player.x, at.1 + a.sin() * 2.6 - w.player.y);
        let d = tx.hypot(ty);
        w.step(&Input { mx: tx / d, my: ty / d, sprint: true, ..Default::default() });
        struck += w.events.iter().filter(|e| e.kind == Ev::ReaperStrikes).count();
        w.events.clear();
    }
    println!("the Reaper came after {came:?} s, struck {struck} times; lives {}, {:?}", w.player.lives, w.phase);
    assert!(came.is_some());
    assert_eq!(w.phase, Phase::Lost, "half an hour in a ring; the Reaper came after {came:?} s and struck {struck} times");
}

/// It has no feet: where the ground drops away inside a wall it goes on, and does not fall there for good.
#[test]
fn it_comes_through_a_wall_that_stands_on_a_step() {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.floor.tall = true;
    w.floor.ceil.fill(8.);
    let f = &mut w.floor;
    for y in 0..f.h { for x in 0..f.w {
        let k = (y * f.w + x) as usize;
        if x < 7 { f.ground[k] = 0.6; }
        if x == 6 || x == 7 { f.tiles[k] = Tile::Wall; f.flags[k] |= SOLID | OPAQUE; }
    } }
    (w.player.x, w.player.y, w.player.z) = (12.5, 6.5, 0.);
    let id = w.lab_beast(MobKind::Reaper, 4.5, 6.5);
    w.mobs.iter_mut().find(|m| m.id == id).unwrap().z = 0.6;
    let mut least = f32::MAX;
    for _ in 0..(20. / DT) as u32 {
        w.player.lives = 3;
        w.step(&Input::default());
        w.events.clear();
        let m = w.mobs.iter().find(|m| m.id == id).unwrap();
        least = least.min((m.x - w.player.x).hypot(m.y - w.player.y));
    }
    assert!(least < 1.5, "it came no nearer than {least}");
}
