//! A run on tape is that run.

use gem_core::bot::Bot;
use gem_core::map::Tile;
use gem_core::tape::{Between, EVERY, Entry, Given, Player, Recorder, Start, Tape};
use gem_core::*;

/// The bot plays from `start`, and some things are done in its satchel on the way.
fn record(start: Start, steps: u32) -> (Tape, World) {
    let mut w = start.world().unwrap();
    let mut r = Recorder::new(start, &w).unwrap();
    let mut bot = Bot::new(true);
    for n in 0..steps {
        let does = match n { 200 => Some(Between::Swap(0, 1)), 205 => Some(Between::Equip(Weapon::Pistol)), 400 => Some(Between::UseItem(0)), _ if w.phase == Phase::Crossroads => Some(Between::FaceCrown), _ => None };
        if let Some(b) = does { b.on(&mut w); r.between(b, &w); }
        let i = bot.play(&w);
        w.step(&i);
        w.events.clear();
        r.step(&i, None, &w);
    }
    r.close(&w);
    (r.tape().clone(), w)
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

/// Mended, bound and put out at the first coals the bot comes by: that is on the tape as well.
#[test]
fn what_is_done_at_the_coals_plays_back() {
    use gem_core::craft::Work;
    use gem_matter::Stuff;
    let mut done = 0;
    for seed in 0..40 {
        let mut w = World::new(seed, Delver::ALL[0]);
        w.player.gear.dull[w.player.weapon as usize] = 0.5;
        w.player.ether = 90.;
        let text = w.checkpoint();
        assert!(text.contains(" store=none "));
        let start = Start::From(text.replace(" store=none ", " store=Stone:400 "));
        let mut w = start.world().unwrap();
        let mut r = Recorder::new(start, &w).unwrap();
        let (mut bot, mut left) = (Bot::new(true), vec![Between::Snuff, Between::Bind(Stuff::Stone), Between::Mend]);
        for _ in 0..60 * 60 {
            if let Some(b) = left.last().cloned() && w.bench().is_some_and(|k| k.coals && k.jobs.iter().any(|j| j.can.is_ok() && match (&b, j.work) { (Between::Mend, Work::Mend { .. }) | (Between::Snuff, Work::Snuff) => true, (Between::Bind(s), Work::Bind(o)) => *s == o, _ => false })) {
                b.on(&mut w);
                if b == Between::Bind(Stuff::Stone) { assert!(w.player.gear.bound.edges.iter().flatten().any(|e| e.stuff == Stuff::Stone), "seed {seed}"); }
                r.between(b, &w);
                left.pop();
            }
            let i = bot.play(&w);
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

/// One step given something else is caught at the first mark after it, and not at one before.
#[test]
fn one_input_changed_is_caught_where_it_is() {
    let (t, _) = record(RUN, 1500);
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
    let (t, _) = record(RUN, 700);
    let text = t.to_text();
    assert!(Tape::from_text(&text).is_some());
    for end in (0..text.len()).step_by(text.len() / 300 + 1).chain([text.len() - 1]) { assert!(Tape::from_text(&text[..end]).is_none(), "cut at {end}"); }
    for at in (0..text.len()).step_by(text.len() / 300 + 1) {
        let mut b = text.clone().into_bytes();
        b[at] = if b[at] == b'1' { b'2' } else { b'1' };
        assert!(Tape::from_text(std::str::from_utf8(&b).unwrap()).is_none(), "changed at {at}");
    }
    let lines: Vec<&str> = text.lines().collect();
    let without = |k: usize| lines.iter().enumerate().filter(|l| l.0 != k).map(|l| format!("{}\n", l.1)).collect::<String>();
    for k in 0..lines.len() { assert!(Tape::from_text(&without(k)).is_none(), "line {k} lost"); }
    for wrong in ["", "\n", "tape1", &text.replace('\n', "\r\n"), &text.replacen("tape1", "tape2", 1), &format!("{text}\n"), &format!("{text}{text}")] { assert!(Tape::from_text(wrong).is_none()); }
}

/// Whatever is different is seen, and under its own name.
#[test]
fn every_part_of_the_world_is_counted() {
    let base = || { let mut w = World::new(4242, Delver::ALL[0]); for _ in 0..30 { w.step(&Input::default()); } w };
    let seen = |w: &World| Recorder::new(RUN, w).unwrap().tape().clone();
    let was = seen(&base());
    let changes: [(&str, fn(&mut World)); 9] = [
        ("run", |w| w.alarm += 0.01), ("player", |w| w.player.gems += 1), ("creatures", |w| w.mobs[0].x += 1e-4), ("floor", |w| { let i = w.floor.tiles.iter().position(|t| *t == Tile::Floor).unwrap(); w.floor.tiles[i] = Tile::Water; }), ("doors", |w| w.floor.doors[0].hits += 1), ("things", |w| w.floor.things[3].gone ^= true),
        ("fires", |w| w.fires.push(Default::default())), ("walls", |w| w.building.marked.push(Default::default())), ("trials", |w| w.memory = Some(Memory { room: 1, show: 0, playing: true, expect: 0, order: vec![1], t: 0. })),
    ];
    for (name, change) in changes {
        let mut w = base();
        change(&mut w);
        assert_eq!(was.differs(&seen(&w)).parted.map(|p| p.parts), Some(vec![name.to_string()]), "{name}");
    }
}

#[test]
fn the_lab_is_not_recorded() { assert!(Recorder::new(RUN, &World::lab(5)).is_none()); }
