//! A run on tape is that run.

use gem_core::bot::Bot;
use gem_core::map::Tile;
use gem_core::tape::{Between, EVERY, Entry, Given, Player, Recorder, Start, Tape};
use gem_core::*;

/// The bot plays from `start`, and some things are done in its satchel on the way.
fn record(start: Start, steps: u32) -> (Tape, World) {
    let (main, _, w) = record_with_prefix(start, steps, None);
    (main, w)
}
fn record_with_prefix(start: Start, steps: u32, prefix: Option<u32>) -> (Tape, Option<Tape>, World) {
    let mut w = start.world().unwrap();
    let mut short = prefix.map(|_| Recorder::new(start.clone(), &w).unwrap());
    let mut r = Recorder::new(start, &w).unwrap();
    let mut bot = Bot::new(true);
    for n in 0..steps {
        let does = match n { 200 => Some(Between::Swap(0, 1)), 205 => Some(Between::Equip(Weapon::Pistol)), 400 => Some(Between::UseItem(0)), _ if w.phase == Phase::Crossroads => Some(Between::FaceCrown), _ => None };
        if let Some(b) = does {
            b.on(&mut w);
            if let Some(s) = &mut short && Some(n) < prefix { s.between(b.clone(), &w); }
            r.between(b, &w);
        }
        let i = bot.play(&w);
        w.step(&i);
        w.events.clear();
        r.step(&i, None, &w);
        if let Some(s) = &mut short && Some(n) < prefix {
            s.step(&i, None, &w);
            if Some(n+1) == prefix { s.close(&w); }
        }
    }
    r.close(&w);
    (r.tape().clone(), short.map(|s| s.tape().clone()), w)
}
/// The corruption checks alter different parts of the same original run.
fn original() -> &'static (Tape, Tape) {
    static RUNS: std::sync::OnceLock<(Tape, Tape)> = std::sync::OnceLock::new();
    RUNS.get_or_init(|| {
        let (long, short, _) = record_with_prefix(RUN, 1500, Some(700));
        (long, short.unwrap())
    })
}
fn play(t: &Tape) -> (World, Player) {
    let (mut w, mut p) = Player::new(t).unwrap();
    while p.step(&mut w) { w.events.clear(); }
    (w, p)
}
/// Told apart by other means than the tape's own.
fn state(w: &World) -> String {
    let p = &w.player;
    format!("{:?}", (w.depth, w.time, w.alarm, w.heat, (p.x, p.y, p.vx, p.vy, p.face, p.oil, p.ether, p.gems, p.lives, &p.items, p.weapon), w.mobs.iter().map(|m| (m.id, m.x, m.y, m.face, m.hp, m.mode)).collect::<Vec<_>>(), &w.grains, &w.fires, &w.floor.things, &w.floor.doors))
}
const RUN: Start = Start::New { seed: 4242, delver: Delver::Ratcatcher };

#[test]
fn a_run_played_back_is_that_run() {
    let (t, w) = record(RUN, 60 * 100 + 17);
    let (again, p) = play(&t);
    assert_eq!((p.parted(), p.at()), (None, t.steps()));
    assert_eq!(state(&again), state(&w));
    let text = t.to_text();
    println!("{} bytes for {} steps", text.len(), t.steps());
    let read = Tape::from_text(&text).expect("its own text");
    assert!(read == t);
    let (again, p) = play(&read);
    assert!(p.parted().is_none());
    assert_eq!(state(&again), state(&w));
}

/// The setting is not a button, and decides as much: turned in the middle of a run, and never said by an old tape.
#[test]
fn how_much_wounds_bite_is_on_the_tape() {
    use gem_core::wounds::{Ail, Bites};
    let play_with = |bites: [Bites; 2]| {
        let mut w = RUN.world().unwrap();
        let mut r = Recorder::new(RUN, &w).unwrap();
        for n in 0..240 { w.set_bites(bites[(n >= 120) as usize]); let i = Input { mx: 1., sprint: true, ..Default::default() }; w.step(&i); w.events.clear(); r.step(&i, None, &w); }
        r.close(&w);
        r.tape().clone()
    };
    let turned = play_with([Bites::Light, Bites::Full]);
    assert_eq!(turned.entries.iter().filter(|e| matches!(e, Entry::Between(Between::Wounds(_)))).count(), 2);
    let (w, p) = play(&Tape::from_text(&turned.to_text()).unwrap());
    assert_eq!((w.player.wounds.bites, p.parted()), (Bites::Full, None));
    let off = play_with([Bites::Off; 2]);
    assert!(!off.to_text().contains("wounds "), "what an old tape looks like");
    let (w, p) = play(&off);
    assert_eq!((w.player.wounds.bites, p.parted()), (Bites::Off, None));
    // Whoever comes back hurt is hurt on the tape as well.
    let hurt = RUN.world().unwrap().checkpoint().replace("wounds=0,0,0,0,0,0", "wounds=0.8,0,0,0,0.5,0");
    let (t, w) = record(Start::From(hurt), 300);
    assert!(w.player.wounds.of(Ail::Leg) > 0., "{:?}", w.player.wounds);
    let (again, p) = play(&t);
    assert_eq!((again.player.wounds.of(Ail::Leg), p.parted()), (w.player.wounds.of(Ail::Leg), None));
}

#[test]
fn a_run_that_was_come_back_to_plays_back() {
    let mut w = World::new(31, Delver::ALL[1]);
    w.player.gems = 9;
    w.player.oil = 0.1 + 0.2;
    // What the checkpoint of a floor further down would be.
    let text = w.checkpoint().replace("depth=1", "depth=2").replace(" oil=", " was=").replace("gem1 ", &format!("gem1 oil={} ", w.player.oil));
    let (t, w) = record(Start::From(text), 900);
    assert_eq!(w.depth, 2);
    let (again, p) = play(&Tape::from_text(&t.to_text()).unwrap());
    assert!(p.parted().is_none());
    assert_eq!(state(&again), state(&w));
    assert!(Player::new(&{ let mut t = t; t.start = Start::From("rubbish".into()); t }).is_none());
}

/// Somebody walks to the nearest brazier, lights it if it is out, mends, binds and puts it out: that is on the tape as well.
#[test]
fn what_is_done_at_the_coals_plays_back() {
    use gem_core::map::{SOLID, ThingKind};
    use gem_core::nav::Field;
    use gem_matter::Stuff;
    let mut done = 0;
    // Three are enough. A straight walk is not one of them where an open door's leaf is in the way.
    for seed in 0..40 {
        let w = World::new(seed, Delver::ALL[0]);
        // A blunt blade, ether to mend it with, and stone for an edge and more.
        let dull: Vec<&str> = (0..Weapon::ALL.len()).map(|k| if k == w.player.weapon as usize { "0.5" } else { "0" }).collect();
        let text: Vec<String> = w.checkpoint().split(' ').map(|f| match f.split_once('=') { Some(("dull", _)) => format!("dull={}", dull.join(",")), Some(("ether", _)) => "ether=90".into(), Some(("store", _)) => "store=Stone:400".into(), _ => f.into() }).collect();
        let start = Start::From(text.join(" "));
        let mut w = start.world().unwrap();
        assert!(w.mending().is_some_and(|m| m.1 <= 90) && w.player.craft.store.of(Stuff::Stone) == 400);
        let mut r = Recorder::new(start, &w).unwrap();
        let walk = w.floor.steps(w.floor.start);
        let near = |t: &map::Thing| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|d| walk[w.floor.idx(t.x + d.0 as f32, t.y + d.1 as f32)]).min().unwrap();
        let Some(at) = w.floor.things.iter().filter(|t| t.kind == ThingKind::Brazier).min_by_key(|t| near(t)).map(|t| (t.x, t.y)) else { continue };
        let (mut to, solid) = (Field::new(&w.floor), w.floor.flags.iter().map(|f| f & SOLID != 0).collect::<Vec<_>>());
        to.flood(at.0, at.1, &solid, u16::MAX - 1);
        let mut left = vec![Between::Snuff, Between::Bind(Stuff::Stone), Between::Glow, Between::Mend];
        for n in 0..60 * 40 {
            if w.bench().is_some_and(|b| b.coals) && let Some(b) = left.pop() {
                let was = (w.player.ether, w.player.gear.bound.clone(), format!("{:?}", w.player.gear.irons), w.floor.things.iter().filter(|t| t.on).count());
                b.on(&mut w);
                assert!(was != (w.player.ether, w.player.gear.bound.clone(), format!("{:?}", w.player.gear.irons), w.floor.things.iter().filter(|t| t.on).count()), "seed {seed}: {b:?} did nothing");
                r.between(b, &w);
            }
            let p = &w.player;
            let mut i = Input { aim: Some((at.1 - p.y).atan2(at.0 - p.x)), ..Input::default() };
            if left.is_empty() { if n % 60 == 59 { break; } }
            else if (at.0 - p.x).hypot(at.1 - p.y) < 1.2 { i.use_ = n % 10 == 0 && w.prompt.as_ref().is_some_and(|q| q.text.starts_with("Light")); }
            else if let Some(s) = to.step(p.x, p.y, false) { let d = (s.0 - p.x).hypot(s.1 - p.y).max(0.01); (i.mx, i.my) = ((s.0 - p.x) / d, (s.1 - p.y) / d); }
            w.step(&i);
            w.events.clear();
            r.step(&i, None, &w);
            if w.phase != Phase::Play { break; }
        }
        if !left.is_empty() { continue; }
        r.close(&w);
        let t = Tape::from_text(&r.tape().to_text()).expect("its own text");
        assert!(t == *r.tape());
        let (again, p) = play(&t);
        assert_eq!((p.parted(), state(&again)), (None, state(&w)), "seed {seed}");
        // Left off the tape, any one of them makes it another run.
        for gone in [Between::Mend, Between::Bind(Stuff::Stone), Between::Snuff] {
            let mut t = t.clone();
            t.entries.retain(|e| *e != Entry::Between(gone.clone()));
            assert!(play(&t).1.parted().is_some(), "seed {seed}: nobody misses {gone:?}");
        }
        done += 1;
        if done == 3 { return; }
    }
    panic!("only {done} runs worked at the coals");
}

#[test]
fn a_run_begun_in_the_yard_plays_back() {
    let (t, w) = record(Start::Above { seed: 7, delver: Delver::ALL[0], open: 5 }, 600);
    assert!(w.ways.above && w.ways.open & 5 == 5);
    let read = Tape::from_text(&t.to_text()).unwrap();
    assert!(read == t);
    let (again, p) = play(&read);
    assert!(p.parted().is_none());
    assert_eq!((state(&again), again.ways), (state(&w), w.ways));
}

/// What the people remember and what hangs in the house goes with the tape: without it the run would begin in another yard.
#[test]
fn a_run_begun_where_somebody_has_lived_plays_back() {
    use gem_core::{Deed, home::Home, house::Shown};
    let (home, shown) = (Home::from_text("above1 folk=smith:3:1 last=lost:2:1"), Shown { meetings: 9, deeds: vec![Deed::Escape] });
    assert!(home != Home::default());
    let start = Start::Above { seed: 7, delver: Delver::ALL[0], open: 7 };
    let mut w = start.world_as(home.clone(), shown.clone()).unwrap();
    let mut r = Recorder::new(start, &w).unwrap();
    for k in 0..600 { let i = Input { mx: 1., attack: k % 20 == 0, ..Default::default() }; w.step(&i); w.events.clear(); r.step(&i, None, &w); }
    r.close(&w);
    let read = Tape::from_text(&r.tape().to_text()).unwrap();
    assert!((&read.home, &read.shown) == (&home, &shown));
    let (again, p) = play(&read);
    assert!(p.parted().is_none());
    assert_eq!((state(&again), again.home), (state(&w), w.home));
}

/// One step given something else is caught at the first mark after it, and not at one before.
#[test]
fn one_input_changed_is_caught_where_it_is() {
    let t = &original().0;
    for at in [130u32, 777, 1201] {
        let mut other = t.clone();
        // Which entry the step is in, and how many steps are before that.
        let mut n = 0;
        let k = other.entries.iter().position(|e| { let Entry::Steps { n: more, .. } = e else { return false }; if n + more >= at { return true; } n += more; false }).unwrap();
        let Entry::Steps { n: run, given, look } = other.entries[k].clone() else { unreachable!() };
        let was = given.input();
        let turned = Given::from(&Input { mx: -was.my, my: was.mx + 0.5, ..was });
        let piece = |n, given| Entry::Steps { n, given, look };
        other.entries.splice(k..=k, [piece(at - n - 1, given), piece(1, turned), piece(n + run - at, given)].into_iter().filter(|e| !matches!(e, Entry::Steps { n: 0, .. })));
        assert_eq!(other.steps(), t.steps());
        assert_eq!(t.differs(&other).input, Some(at));
        let (_, p) = play(&other);
        let d = p.parted().expect("it is another run");
        assert_eq!((d.from, d.to), ((at - 1) / EVERY * EVERY, at.div_ceil(EVERY) * EVERY), "changed at {at}: {d:?}");
        assert!(d.parts.iter().any(|n| n == "player"), "{d:?}");
    }
}

#[test]
fn a_damaged_tape_is_refused_whole() {
    let t = &original().1;
    let text = t.to_text();
    assert!(Tape::from_text(&text).is_some());
    for end in (0..text.len()).step_by(text.len() / 300 + 1).chain([text.len() - 1]) { assert!(Tape::from_text(&text[..end]).is_none(), "cut at {end}"); }
    let mut b = text.as_bytes().to_vec();
    for at in (0..text.len()).step_by(text.len() / 300 + 1) {
        let original = b[at];
        b[at] = if b[at] == b'1' { b'2' } else { b'1' };
        assert!(Tape::from_text(std::str::from_utf8(&b).unwrap()).is_none(), "changed at {at}");
        b[at] = original;
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut without = String::with_capacity(text.len());
    for k in 0..lines.len() {
        without.clear();
        for (i, line) in lines.iter().enumerate() { if i != k { without.push_str(line); without.push('\n'); } }
        assert!(Tape::from_text(&without).is_none(), "line {k} lost");
    }
    for wrong in ["", "\n", "tape1", &text.replace('\n', "\r\n"), &text.replacen("tape1", "tape2", 1), &format!("{text}\n"), &format!("{text}{text}")] { assert!(Tape::from_text(wrong).is_none()); }
}

/// Whatever is different is seen, and under its own name.
#[test]
fn every_part_of_the_world_is_counted() {
    let base = { let mut w = World::new(4242, Delver::ALL[0]); for _ in 0..30 { w.step(&Input::default()); } w };
    let seen = |w: &World| Recorder::new(RUN, w).unwrap().tape().clone();
    let was = seen(&base);
    let changes: [(&str, fn(&mut World)); 11] = [
        ("air", |w| { let (x, y) = (w.player.x, w.player.y); w.air_add(gem_matter::Stuff::Venom, x, y, 0.3); }),
        ("run", |w| w.alarm += 0.01), ("player", |w| w.player.gems += 1), ("creatures", |w| w.mobs[0].x += 1e-4), ("floor", |w| { let i = w.floor.tiles.iter().position(|t| *t == Tile::Floor).unwrap(); w.floor.tiles[i] = Tile::Water; }), ("doors", |w| w.floor.doors[0].hits += 1), ("things", |w| w.floor.things[3].gone ^= true),
        ("hems", |w| w.hems.seeps.push((1, gem_matter::Stuff::Water, 1.))), ("fires", |w| w.fires.push(Default::default())), ("walls", |w| w.building.marked.push(Default::default())), ("trials", |w| w.memory = Some(Memory { room: 1, show: 0, playing: true, expect: 0, order: vec![1], t: 0. })),
    ];
    for (name, change) in changes {
        let mut w = base.clone();
        change(&mut w);
        assert_eq!(was.differs(&seen(&w)).parted.map(|p| p.parts), Some(vec![name.to_string()]), "{name}");
    }
    // Which way one looked when a blow was drawn counts once a side is chosen, so a tape from before there were sides holds.
    use gem_core::arsenal::{Drawn, Side};
    for (side, parts) in [(Side::Own, None), (Side::Left, Some(vec!["player".to_string()]))] {
        let mut w = base.clone();
        w.player.arms.drawn = Drawn { side, face: 1., pitch: 0.2 };
        assert_eq!(was.differs(&seen(&w)).parted.map(|p| p.parts), parts, "{side:?}");
    }
}

#[test]
fn the_lab_is_not_recorded() { assert!(Recorder::new(RUN, &World::lab(5)).is_none()); }

#[test]
fn a_run_of_somebody_who_has_found_odd_places_plays_back() {
    let known = gem_core::odd::Known::from_text("queue+lake/lake/2").unwrap();
    for open in [None, Some(4)] {
        let start = Start::Knowing { seed: 77, delver: Delver::ALL[0], open, known: known.clone() };
        // It begins in the yard or on the first floor; the bot may be down the stair by the end.
        assert_eq!(start.world().unwrap().depth, open.is_none() as u32);
        let (t, w) = record(start, 300);
        assert_eq!(Tape::from_text(&t.to_text()), Some(t.clone()));
        assert_eq!(w.odds.known.as_ref().unwrap().met.len(), 2);
        let (mut again, mut p) = Player::new(&t).expect("it begins");
        while p.step(&mut again) { again.events.clear(); }
        assert_eq!((p.parted(), &again.odds.known), (None, &w.odds.known));
    }
}
