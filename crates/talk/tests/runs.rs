//! Whole runs by a bot, with somebody listening.

use gem_core::bot::Bot;
use gem_core::data::Delver;
use gem_core::{Mode, Phase, World};
use gem_talk::{Ears, Said, murmur};

/// The same seed and the same input give the same run, whether anybody listens or not. The listener cannot write to the world,
/// so this is about what it might make the world do by asking.
#[test]
fn whether_anybody_listens_changes_nothing() {
    let mut lines = 0;
    for seed in [2, 5, 11] {
        let start = || (World::new(seed, Delver::ALL[0]), Bot::new(true));
        let ((mut a, mut one), (mut b, mut two), mut ears) = (start(), start(), Ears::new(seed, 1, Said::default()));
        for step in 0..60 * 120 {
            let (i, j) = (one.play(&a), two.play(&b));
            (a.step(&i), b.step(&j));
            ears.step(&a);
            assert_eq!(a.events.len(), b.events.len(), "{seed} at {step}");
            if step % 60 == 0 { assert_eq!(gem_core::tape::sums(&a), gem_core::tape::sums(&b), "{seed} at {step}"); }
            (a.events.clear(), b.events.clear());
            if !matches!(a.phase, Phase::Play | Phase::Descend) { break; }
        }
        lines += ears.talk.done.len();
    }
    println!("{lines} lines");
}

/// The two of them on a floor, and the player by them with nothing on their mind.
fn beside(seed: u32) -> Option<World> {
    let mut w = World::new(seed, Delver::ALL[0]);
    w.pair?;
    let (x, y) = w.mobs.iter().find(|m| w.paired(m)).map(|m| (m.x, m.y))?;
    // Within hearing and out of their sight.
    let (deaf, mut walk) = (w.floor.flags.iter().map(|g| g & gem_core::map::OPAQUE != 0).collect::<Vec<_>>(), gem_core::nav::Field::new(&w.floor));
    walk.flood(x, y, &deaf, 9);
    let spot = (0..w.floor.w * w.floor.h).map(|i| ((i % w.floor.w) as f32 + 0.5, (i / w.floor.w) as f32 + 0.5)).filter(|p| { let d = (p.0 - x).hypot(p.1 - y); (3. ..8.).contains(&d) && walk.at(p.0, p.1) != gem_core::nav::FAR && w.floor.flags[w.floor.idx(p.0, p.1)] & gem_core::map::SOLID == 0 && w.floor.room_of(p.0, p.1) >= 0 })
        .find(|p| w.mobs.iter().filter(|m| w.paired(m)).all(|m| !gem_core::nav::clear(&w.floor, m.x, m.y, p.0, p.1, false)))?;
    (w.player.x, w.player.y) = spot;
    // Nobody else comes by.
    let two = w.pair?;
    w.mobs.retain(|m| two.contains(&m.id));
    Some(w)
}

#[test]
fn they_talk_when_nothing_happens_and_stop_when_they_are_gone() {
    let (seed, mut w) = (0..60).find_map(|s| Some((s, beside(s)?))).expect("a first floor with the two of them");
    let mut ears = Ears::new(seed, 1, Said::default());
    let mut notes = 0;
    for _ in 0..60 * 60 { w.step(&Default::default()); ears.step(&w); notes += ears.voice.len(); w.events.clear(); }
    assert!(w.mobs.iter().all(|m| m.mode == Mode::Idle));
    let said = ears.talk.done.len();
    assert!(said >= 6, "{said} lines in a minute");
    let beats: usize = ears.talk.done.iter().map(|l| murmur::beats(l).len()).sum();
    assert!(notes >= beats && notes < beats + 20, "{notes} syllables were heard, of {beats}");
    // One goes: the other asks after them, and is quiet in the end.
    let id = w.pair.unwrap()[0];
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.hp = 0;
    m.mode = Mode::Dead;
    for _ in 0..60 * 90 { w.step(&Default::default()); ears.step(&w); w.events.clear(); }
    let after: Vec<&str> = ears.talk.done[said..].iter().map(|l| l.text.as_str()).collect();
    assert!(after.contains(&"Nine?") && after.len() <= 5, "{after:?}");
    assert!(ears.now(&w).is_none());
}
