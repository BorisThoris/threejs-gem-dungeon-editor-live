//! The room between two floors: what it is, what is done in it, and that nothing is lost or given twice on the way through.

use gem_core::map::*;
use gem_core::tuning::{haven::TAKES, landing::*};
use gem_core::*;
use gem_matter::Stuff;

fn step(w: &mut World, i: Input) { w.step(&i); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
/// Down the stair of the floor one is on, as whoever has walked to it would go.
fn down(w: &mut World) {
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).unwrap().clone();
    let o = t.out();
    put(w, t.x + o.0 * 0.6, t.y + o.1 * 0.6);
    w.player.face = (-o.1).atan2(-o.0);
    let was = w.depth;
    step(w, Input::default());
    step(w, Input { use_: true, ..Default::default() });
    assert_eq!(w.depth, was + 1, "seed {}: {:?}", w.seed, w.prompt);
}
fn arrive(w: &mut World) { for _ in 0..400 { if w.phase != Phase::Descend { return; } step(w, Input::default()); } panic!("still on the stair") }
fn seeds(n: u32) -> impl Iterator<Item = World> { (0..n).map(|s| { let mut w = World::new(s.wrapping_mul(0x9e37_79b1), Delver::ALL[0]); w.mobs.clear(); w.player.gems = 9; w }) }
/// The first `n` that come down on a landing: not every floor has room for one, and which do changes whenever floors are drawn anew.
fn landed(n: usize) -> impl Iterator<Item = World> { found(n, |w| { down(w); arrive(w); }) }
/// The first `n` that are on a landing after `f`.
fn found(n: usize, f: impl Fn(&mut World)) -> impl Iterator<Item = World> {
    let all: Vec<_> = seeds(60).map(|mut w| { f(&mut w); w }).filter(|w| w.landing.on).take(n).collect();
    assert_eq!(all.len(), n, "too few landings");
    all.into_iter()
}
fn at(w: &World, k: ThingKind) -> usize { w.floor.things.iter().position(|t| t.kind == k && t.room == w.landing.room).unwrap() }
/// In front of a thing, looking at it.
fn before(w: &mut World, i: usize) {
    let (x, y, f) = { let t = &w.floor.things[i]; (t.x, t.y, t.face) };
    put(w, x + f.cos(), y + f.sin());
    w.player.face = (-f.sin()).atan2(-f.cos());
    step(w, Input::default());
}
fn uses(w: &mut World, k: ThingKind) { let i = at(w, k); before(w, i); assert!(w.prompt.as_ref().is_some_and(|p| p.ok), "{k:?}: {:?}", w.prompt); step(w, Input { use_: true, ..Default::default() }); step(w, Input::default()); }
/// Walks through the middle of the lower door, from inside: whoever stands in the doorway holds the leaf.
fn leaves(w: &mut World) {
    let d = &w.floor.doors[w.landing.below];
    let ((x, y), across, from) = (d.center(), d.across, w.floor.start);
    let (dx, dy) = if across { ((from.0 - x).signum(), 0.) } else { (0., (from.1 - y).signum()) };
    put(w, x + dx * 1.6, y + dy * 1.6);
    for _ in 0..60 { step(w, Input { mx: -dx, my: -dy, ..Default::default() }); if !w.landing_waits() { return; } }
    panic!("seed {}: the door does not open", w.seed);
}

/// On four floors of five there is a place for one, and it is sound: a shut door at either end, everything in it within reach, room for four.
#[test]
fn there_is_one_and_it_is_whole() {
    let mut none = 0;
    for mut w in gem_asked::seeds(40).flat_map(|s| seeds(s + 1).skip(s as usize)) { for _ in 0..2 {
        down(&mut w);
        arrive(&mut w);
        if !w.landing.on { none += 1; continue; }
        let (l, f) = (w.landing, &w.floor);
        let at = format!("seed {} floor {}", w.seed, w.depth);
        assert_eq!(f.room_of(w.player.x, w.player.y), l.room as i32, "{at}");
        assert!(f.doors[l.above].locked && !f.doors[l.below].locked, "{at}");
        let steps = f.steps(f.start);
        assert!(steps[f.idx(l.under.0, l.under.1)] < u16::MAX && steps[f.idx(f.exit.0, f.exit.1)] < u16::MAX, "{at}: no way on");
        let free = (0..f.tiles.len()).filter(|&i| f.room_at[i] == l.room as i16 && f.flags[i] & SOLID == 0 && f.door_at[i] < 0).count();
        assert!(free >= 24, "{at}: {free} tiles to stand on");
        for t in f.things.iter().filter(|t| t.room == l.room && t.solid) {
            let front = f.idx(t.x + t.face.cos(), t.y + t.face.sin());
            assert!(steps[front] < u16::MAX && f.room_at[front] == l.room as i16, "{at}: {:?} cannot be walked up to", t.kind);
        }
        // Nothing opens into it but its own two doors.
        for i in (0..f.tiles.len()).filter(|&i| f.room_at[i] == l.room as i16 && f.door_at[i] < 0) { for n in [i + 1, i - 1, i + f.w as usize, i - f.w as usize] {
            assert!(!f.tiles[n].open() || f.room_at[n] == l.room as i16 || [l.above, l.below].contains(&(f.door_at[n] as usize)), "{at}: a hole in the wall");
        } }
        let asks = w.asks(l.room);
        assert!(asks.shut && asks.dry && asks.empty && !asks.lit, "{at}: {asks:?}");
        w.mobs.clear();
        w.player.gems = 9;
    } }
    println!("no landing on {none} of 80");
    // Known to be too many: 16 when this was written, and 4 was hoped for. There the card is shown as before.
    if gem_asked::all("how many there are of 80 floors") { assert!(none <= 16, "no landing on {none} of 80"); }
}

/// Whoever is in a hurry is through in five seconds.
#[test]
fn it_is_crossed_in_five_seconds() {
    for mut w in landed(6) {
        let (x, y) = w.landing.under;
        let mut to = nav::Field::new(&w.floor);
        let walk: Vec<bool> = w.floor.flags.iter().map(|f| f & SOLID != 0).collect();
        to.flood(x, y, &walk, nav::FAR - 1);
        let mut n = 0;
        while { let i = w.floor.idx(w.player.x, w.player.y); w.floor.room_at[i] == w.landing.room as i16 || w.floor.door_at[i] == w.landing.below as i16 } {
            let (x, y) = to.step(w.player.x, w.player.y, false).unwrap();
            let a = (y - w.player.y).atan2(x - w.player.x);
            step(&mut w, Input { mx: a.cos(), my: a.sin(), ..Default::default() });
            n += 1;
            assert!(n < 300, "seed {}: still at {:?}", w.seed, (w.player.x, w.player.y));
        }
        assert!(w.landing.left && w.notice.contains("The door here asks"), "{}", w.notice);
    }
}

/// Down there it is as if nobody had come, until the door is opened: then it is a floor like any other.
#[test]
fn nothing_counts_or_moves_until_the_door_is_opened() {
    for mut w in landed(4) {
        let (x, y) = w.landing.under;
        w.lab_beast(MobKind::Bonehand, x, y);
        for m in &mut w.mobs { (m.mode, m.timer, m.gone) = (Mode::Chase, 60., false); }
        let was: Vec<_> = w.mobs.iter().map(|m| (m.x, m.y)).collect();
        wait(&mut w, 20.);
        assert!(w.dwell == 0. && w.landing_waits() && w.player.lives == w.player.max_lives);
        assert_eq!(was, w.mobs.iter().map(|m| (m.x, m.y)).collect::<Vec<_>>());
        leaves(&mut w);
        wait(&mut w, 1.);
        assert!(w.dwell > 0.9 && was != w.mobs.iter().map(|m| (m.x, m.y)).collect::<Vec<_>>());
    }
}

/// One lot of coal, two hearths. Either of them makes the place safe by the rule that every room goes by.
#[test]
fn the_coal_is_burnt_for_one_thing() {
    for font in [true, false] { for mut w in landed(5) {
        w.player.lives = w.player.max_lives - 1;
        w.player.gear.dull[w.player.weapon as usize] = 1.;
        assert!(w.mending().is_some());
        let (one, other) = if font { (ThingKind::Font, ThingKind::Forge) } else { (ThingKind::Forge, ThingKind::Font) };
        uses(&mut w, one);
        assert_eq!(w.floor.things[at(&w, ThingKind::Scuttle)].n, 0);
        assert_eq!(w.mending().is_none(), !font);
        if font { uses(&mut w, ThingKind::Font); }
        assert_eq!(w.player.lives == w.player.max_lives, font);
        let i = at(&w, other);
        before(&mut w, i);
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok), "there is no more coal: {:?}", w.prompt);
        step(&mut w, Input { use_: true, ..Default::default() });
        assert!(!is_hearth(&w.floor.things[i]));
        assert!(w.asks(w.landing.room).all(), "seed {}: {:?}", w.seed, w.asks(w.landing.room));
        wait(&mut w, TAKES + 0.5);
        assert!(w.haven.holds && w.haven.room == w.landing.room as i32);
    } }
}

/// Wood that was carried down feeds the other one.
#[test]
fn wood_carried_down_burns_as_well() {
    for mut w in landed(3) {
        w.player.lives = w.player.max_lives - 1;
        w.player.gear.dull[w.player.weapon as usize] = 1.;
        w.lab_store(Stuff::Wood, WOOD_TAKES);
        uses(&mut w, ThingKind::Forge);
        assert!(w.mending().is_none() && w.player.craft.store.of(Stuff::Wood) == WOOD_TAKES);
        uses(&mut w, ThingKind::Font);
        uses(&mut w, ThingKind::Font);
        assert!(w.player.lives == w.player.max_lives && w.player.craft.store.of(Stuff::Wood) == 0);
    }
}

/// The save is of the moment one came down: there is a landing again, with its coal, and nobody has more than they came with.
#[test]
fn it_is_there_again_after_a_save_and_gives_nothing_twice() {
    for mut w in found(5, |w| {
        w.player.lives = w.player.max_lives - 1;
        // Nothing is left to pay with.
        w.player.gems = 1;
        for t in &mut w.floor.things { if t.kind != ThingKind::Stairs { t.gone = true; } }
        w.toll = 9;
        down(w);
        arrive(w);
    }) {
        let (lives, toll, owed, start, tiles) = (w.player.lives, w.toll, w.player.owed, w.floor.start, w.floor.tiles.clone());
        assert!(owed > 0 && toll == w.floor.toll + owed, "a debt comes down by the stair");
        uses(&mut w, ThingKind::Font);
        uses(&mut w, ThingKind::Font);
        assert_eq!(w.player.lives, lives + 1);
        let mut again = World::resume(w.checkpoint()).expect("a save");
        assert!(again.landing.on && again.landing_waits() && again.floor.start == start && again.floor.tiles == tiles);
        assert_eq!((again.player.lives, again.toll, again.player.owed), (lives, toll, owed));
        assert_eq!(again.floor.things[at(&again, ThingKind::Scuttle)].n, 1);
        assert_eq!(again.checkpoint(), w.checkpoint());
        leaves(&mut again);
    }
}

/// Whoever falls, and whoever begins, has none; nor has a save from before there were any.
#[test]
fn only_the_stair_leads_to_one() {
    let w = World::new(5, Delver::ALL[0]);
    assert!(!w.landing.on && World::resume(w.checkpoint()).is_some_and(|w| !w.landing.on));
    let w = landed(3).next().unwrap();
    let old = w.checkpoint().replace(" landing=1", "");
    assert!(old != w.checkpoint() && World::resume(&old).is_some_and(|o| !o.landing.on && o.floor.start == w.landing.under));
}

/// What was after the player is heard at the door above, and does not come through it.
#[test]
fn whoever_follows_is_heard() {
    for after in [true, false] { for mut w in found(3, |w| {
        let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).unwrap().clone();
        let (o, side) = (t.out(), (t.out().1, t.out().0));
        if after {
            w.lab_beast(MobKind::Bonehand, t.x + o.0 * 2.5 + side.0, t.y + o.1 * 2.5 + side.1);
            for m in &mut w.mobs { (m.mode, m.gone) = (Mode::Chase, false); }
        }
        w.player.safe_until = f32::MAX;
        down(w);
        arrive(w);
    }) {
        w.events.clear();
        wait(&mut w, 6.);
        assert_eq!(w.events.iter().filter(|e| e.kind == Ev::BarHit).count(), if after { KNOCKS as usize } else { 0 });
        assert!(w.floor.doors[w.landing.above].locked && w.asks(w.landing.room).empty);
    } }
}

/// Neither blade nor powder makes a way back up.
#[test]
fn the_door_above_stays_shut() {
    for mut w in landed(3) {
        let (x, y) = w.floor.doors[w.landing.above].center();
        w.player.max_lives = 99;
        w.player.lives = 99;
        w.player.items = vec![Item::Bomb];
        let (sx, sy) = w.floor.start;
        put(&mut w, sx, sy);
        w.player.face = (y - sy).atan2(x - sx);
        step(&mut w, Input::default());
        assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("no way back")), "{:?}", w.prompt);
        for _ in 0..20 { step(&mut w, Input { attack: true, ..Default::default() }); wait(&mut w, 0.6); }
        w.use_item(0);
        wait(&mut w, 5.);
        let d = &w.floor.doors[w.landing.above];
        assert!(d.locked && !d.broken && d.open == 0.);
    }
}

#[test]
fn a_bot_burns_it_for_what_it_needs() {
    for mut w in landed(5) {
        w.player.lives = w.player.max_lives - 1;
        let mut bot = bot::Bot::default();
        let lives = w.player.lives;
        for _ in 0..60 * 40 { let i = bot.play(&w); step(&mut w, i); if !w.landing_waits() { break; } }
        assert!(!w.landing_waits() && w.player.lives == lives + 1, "seed {}: at {:?}, lives {}", w.seed, (w.player.x, w.player.y), w.player.lives);
    }
}
