//! What comes when you stay: running buys time from it, and leaving is the answer.

use gem_core::map::*;
use gem_core::nav::{FAR, Field};
use gem_core::tuning::*;
use gem_core::*;

/// Round and round in an empty room at a sprint.
#[test]
fn whoever_only_runs_is_caught() {
    let mut w = World::lab(5);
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
    for seed in 0..24 {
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
