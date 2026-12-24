//! A place stays as it was left, for as long as the run lasts.

use gem_core::bot::Bot;
use gem_core::map::*;
use gem_core::places::PlaceId;
use gem_core::tape::{Player, Recorder, Start};
use gem_core::tuning::DT;
use gem_core::ways::UP;
use gem_core::*;

fn step(w: &mut World, i: &Input) { w.step(i); w.events.clear(); }
fn plays(w: &mut World, seconds: f32) {
    let mut bot = Bot::new(true);
    for _ in 0..(seconds / DT) as u32 { if matches!(w.phase, Phase::Won | Phase::Lost | Phase::Crossroads) { return; } let i = bot.play(w); step(w, &i); }
}
/// Waits until the card between two floors has gone.
fn arrives(w: &mut World) { for _ in 0..60 * 5 { if w.phase == Phase::Play { return; } step(w, &Input::default()); } panic!("still at {:?}", w.phase); }
/// By the stair with this number, without the walk to it, and until the card.
fn goes(w: &mut World, n: i32) {
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == n).unwrap_or_else(|| panic!("no stair {n} on floor {}", w.depth)).clone();
    let (o, depth) = (t.out(), w.depth);
    let p = &mut w.player;
    (p.x, p.y) = (t.x + o.0, t.y + o.1);
    (p.px, p.py, p.z) = (p.x, p.y, w.floor.ground_at(p.x, p.y));
    for k in 0..240 { step(w, &Input { aim: Some((-o.1).atan2(-o.0)), use_: k % 6 == 3, ..Default::default() }); if w.depth != depth { return; } }
    panic!("the stair {n} on {depth} does nothing: {:?}", w.prompt);
}
fn takes(w: &mut World, n: i32) { goes(w, n); arrives(w); }
fn begun(seed: u32, stays: bool) -> World { let mut w = World::above(seed, Delver::ALL[0]); w.set_stays(stays); w }
/// All of a floor that somebody could tell from how it was.
fn told(w: &World) -> String {
    let f = &w.floor;
    format!("{:?} {:?}", (f.which(), &f.tiles, &f.flags, &f.opened, f.things.iter().map(|t| (t.kind, t.gone, t.on, t.state)).collect::<Vec<_>>(), f.doors.iter().map(|d| (d.locked, d.barred, d.broken, d.hits)).collect::<Vec<_>>(),
        w.mobs.iter().map(|m| (m.id, m.kind, m.hp, m.x.to_bits(), m.y.to_bits(), m.mode)).collect::<Vec<_>>()), (w.grains.len(), &w.props.iter().map(|p| p.thing).collect::<Vec<_>>(), w.lost.iter().map(|l| (l.id, l.at.0.to_bits())).collect::<Vec<_>>(), w.toll, w.player.keys, w.dwell.to_bits()))
}

#[test]
fn a_floor_is_as_one_left_it() {
    for seed in 0..12 {
        let mut w = begun(seed, true);
        takes(&mut w, 0);
        plays(&mut w, 40.);
        if w.phase != Phase::Play || w.depth != 1 { continue; }
        let (was, had) = (told(&w), (w.player.gems, w.player.items.clone(), w.stats.kills, w.seed));
        w.lab_up();
        // Nothing has been done down there since, whatever was done above.
        arrives(&mut w);
        assert_eq!((w.depth, w.asleep.places().collect::<Vec<_>>()), (0, vec![PlaceId(1)]));
        for _ in 0..60 * 20 { step(&mut w, &Input::default()); }
        goes(&mut w, 0);
        assert_eq!(w.depth, 1);
        assert_eq!(told(&w), was, "seed {seed}");
        assert_eq!((w.player.gems, w.player.items.clone(), w.stats.kills, w.seed), had, "it is the same run");
        assert_eq!(w.audit(), Ok(()));
        arrives(&mut w);
        plays(&mut w, 30.);
        return;
    }
    panic!("no run lasted");
}

#[test]
fn a_floor_can_be_come_to_by_another_way() {
    let mut w = begun(4, true);
    for (down, depth) in [(0, 1), (1, 1), (2, 2), (1, 1), (2, 2)] {
        // Whatever shuts the way out of the yard is not what this is about: the stair is taken from beside it.
        let been = w.asleep.places().any(|p| p == PlaceId::of(depth, 0));
        takes(&mut w, down);
        assert_eq!(w.depth, depth);
        let (p, t) = (&w.player, w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == UP + down).expect("a stair up again"));
        // Whoever is new there and came by the gate stands where the floor begins.
        assert!((p.x - t.x).hypot(p.y - t.y) < 3. || !been && down == 0, "stands at the foot of the way it came by");
        assert_eq!(w.floor.things.iter().filter(|o| o.kind == ThingKind::Stairs && o.n == t.n).count(), 1);
        assert_eq!(w.audit(), Ok(()));
        for _ in 0..60 { step(&mut w, &Input::default()); }
        takes(&mut w, UP + down);
        assert!(w.is_above());
    }
    assert_eq!(w.asleep.places().count(), 2);
}

/// Whoever only goes down never comes back to anything, and so it makes no difference.
#[test]
fn who_never_comes_back_does_not_notice() {
    for seed in [2, 5] {
        let (mut a, mut b, mut bot) = (begun(seed, false), begun(seed, true), Bot::new(true));
        for n in 0..60 * 200 {
            let i = bot.play(&a);
            step(&mut a, &i);
            step(&mut b, &i);
            if n % 60 == 0 { assert_eq!(tape::sums(&a), tape::sums(&b), "seed {seed} step {n} on floor {}", a.depth); }
        }
        assert!(a.depth > 1, "seed {seed} only came to {}", a.depth);
    }
}

#[test]
fn the_next_run_finds_what_its_seed_makes() {
    let mut w = begun(6, true);
    takes(&mut w, 0);
    plays(&mut w, 20.);
    let fresh = { let mut w = begun(6, true); takes(&mut w, 0); told(&w) };
    let mut next = begun(6, true);
    takes(&mut next, 0);
    assert_eq!(told(&next), fresh);
    // Another cycle is another dungeon under the same land.
    w.lab_up();
    arrives(&mut w);
    assert_eq!(w.asleep.places().count(), 1);
    w.phase = Phase::Crossroads;
    w.continue_cycle();
    arrives(&mut w);
    assert_eq!((w.floor.place, w.asleep.places().collect::<Vec<_>>()), (PlaceId::of(1, 1), vec![PlaceId(0)]));
}

#[test]
fn a_tape_says_that_places_stay() {
    let start = Start::Above { seed: 11, delver: Delver::ALL[0], open: 0 };
    let mut w = start.world().unwrap();
    let mut r = Recorder::new(start, &w).unwrap();
    w.set_stays(true);
    let mut bot = Bot::new(true);
    for _ in 0..60 * 60 { let i = bot.play(&w); step(&mut w, &i); r.step(&i, None, &w); }
    r.close(&w);
    let t = tape::Tape::from_text(&r.tape().to_text()).expect("it reads back");
    let (mut again, mut p) = Player::new(&t).unwrap();
    while p.step(&mut again) { again.events.clear(); }
    assert_eq!((p.parted(), again.ways.stays), (None, true));
    assert_eq!(again.asleep.places().collect::<Vec<_>>(), w.asleep.places().collect::<Vec<_>>());
}
