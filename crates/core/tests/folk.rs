//! Those who live above: that they have somewhere to be at every hour and get there, that they deal in stuffs, that they can be
//! hurt, fall or die, and that what they remember is written down and read back.

use gem_core::folk::{Does, PEOPLE};
use gem_core::home::{Fate, Home, Last, Regard};
use gem_core::map::*;
use gem_core::*;
use gem_matter::Stuff;

fn above() -> World { let mut w = World::above(7, Delver::ALL[0]); w.events.clear(); w }
fn of(w: &World, k: MobKind) -> &Mob { w.mobs.iter().find(|m| m.kind == k).unwrap_or_else(|| panic!("no {k:?}")) }
/// In front of somebody, looking at them.
fn before(w: &mut World, k: MobKind) {
    let (x, y, face) = { let m = of(w, k); (m.x, m.y, m.face) };
    let at = (0..16).map(|i| face + i as f32 * 0.4).map(|a| (x + a.cos() * 1.1, y + a.sin() * 1.1)).find(|p| { let i = w.floor.idx(p.0, p.1); w.floor.tiles[i].open() && w.floor.flags[i] & SOLID == 0 }).expect("room to stand");
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face) = (at.0, at.1, at.0, at.1, (y - at.1).atan2(x - at.0));
}
fn idle(w: &mut World, n: usize) { for _ in 0..n { let aim = Some(w.player.face); w.step(&Input { aim, ..Default::default() }); } }
fn ask(w: &mut World) -> String { let aim = Some(w.player.face); idle(w, 2); w.step(&Input { aim, use_: true, ..Default::default() }); w.notice.clone() }

#[test]
fn everybody_has_somewhere_to_be_at_every_hour() {
    let f = Floor::land(land::LAND);
    for p in &PEOPLE {
        for t in p.day {
            let i = f.idx(t.at.0, t.at.1);
            assert!(f.tiles[i].open() && f.flags[i] & SOLID == 0, "{} stands in something at {:?}", p.name, t.at);
            let d = f.steps(p.day[0].at);
            assert!(d[i] < u16::MAX, "{} cannot get to {:?} with every way out of the yard shut", p.name, t.at);
        }
        for h in 0..48 { p.at(h as f32 / 2.); }
        assert!(p.day.iter().any(|t| t.does == Does::Sleeps), "{} never sleeps", p.name);
    }
    assert_eq!(PEOPLE[0].at(2.).does, Does::Sleeps);
    let keys: Vec<_> = PEOPLE.iter().map(|p| p.key).collect();
    // These are in people's saves.
    assert_eq!(keys, ["smith", "lamplighter", "watcher"]);
}

#[test]
fn they_walk_to_where_the_hour_has_them() {
    let mut w = above();
    let hour = w.hour();
    for p in &PEOPLE {
        let other = p.day.iter().max_by(|a, b| { let d = |t: &folk::Turn| { let n = p.at(hour).at; (t.at.0 - n.0).hypot(t.at.1 - n.1) }; d(a).total_cmp(&d(b)) }).unwrap();
        let m = w.mobs.iter_mut().find(|m| m.kind == p.kind).unwrap();
        (m.x, m.y) = other.at;
    }
    idle(&mut w, 60 * 90);
    for p in &PEOPLE {
        let (m, t) = (of(&w, p.kind), p.at(hour));
        assert!((m.x - t.at.0).hypot(m.y - t.at.1) < 0.6, "{} is at {},{} and not at {:?}", p.name, m.x, m.y, t.at);
        assert!(t.does != Does::Works || m.mode == Mode::Kneel, "{} does {:?}", p.name, m.mode);
    }
    assert!(w.stats.kills == 0 && w.stats.lives_lost == 0);
}

#[test]
fn iron_goes_back_on_the_edge_as_iron() {
    let mut w = above();
    w.player.gear.dull[0] = 0.5;
    before(&mut w, MobKind::Smith);
    assert!(ask(&mut w).contains("Orra"), "{}", w.notice);
    assert!(w.home.folk[0].met);
    ask(&mut w);
    assert!(w.player.gear.dull[0] == 0.5 && w.notice.contains("60 grains of iron"), "for nothing: {}", w.notice);
    w.lab_store(Stuff::Iron, 100);
    ask(&mut w);
    assert_eq!((w.player.gear.dull[0], w.player.craft.store.of(Stuff::Iron)), (0., 40), "{}", w.notice);
    assert!(w.home.folk[0].dealt);
    let again = World::resume(w.checkpoint()).unwrap();
    assert_eq!((again.player.gear.dull[0], again.player.craft.store.of(Stuff::Iron)), (0., 40), "paid for and not had, or had and not paid for");
}

#[test]
fn a_fatal_blow_ends_the_smiths_day_and_is_remembered() {
    let mut w = above();
    // In the evening she stands by her door. By day the ward about the crossing stones covers her at work.
    w.sky.fix(Some(gem_core::sky::Weather { hour: 21., warm: 12., ..Default::default() }));
    let at = PEOPLE[0].at(21.).at;
    assert!(!w.floor.courtyard_ward(at.0, at.1));
    let m = w.mobs.iter_mut().find(|m| m.kind == MobKind::Smith).unwrap();
    (m.x, m.y) = at;
    idle(&mut w, 2);
    before(&mut w, MobKind::Smith);
    for k in 0..60 * 20 {
        let m = of(&w, MobKind::Smith);
        if m.mode == Mode::Dead { break; }
        let aim = Some((m.y - w.player.y).atan2(m.x - w.player.x));
        if k % 120 == 0 { before(&mut w, MobKind::Smith); }
        w.step(&Input { attack: k % 10 == 0, aim, ..Default::default() });
    }
    let m = of(&w, MobKind::Smith);
    assert_eq!((m.mode, m.hp, w.stats.kills), (Mode::Dead, 0, 0));
    assert_ne!(m.body.rev, 0);
    assert_eq!(m.body.left, 0, "the body belongs to the remains now");
    let id = m.id;
    assert!(w.lost.iter().any(|l| l.owner == id) || !w.grains.is_empty(), "the body has gone missing");
    let mut resumed = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!((of(&resumed, MobKind::Smith).mode, of(&resumed, MobKind::Smith).id), (Mode::Dead, id));
    before(&mut resumed, MobKind::Smith);
    idle(&mut resumed, 120);
    assert!(resumed.prompt.as_ref().is_none_or(|p| !p.text.contains("Orra") && !p.text.contains("smith")), "{:?}", resumed.prompt);
    assert_eq!(w.home.folk[0].sore, tuning::folk::SORE_MOST);
    assert_eq!(w.home.folk[2].sore, 0, "seen through a wall");
    let mut w = World::above_as(8, Delver::ALL[0], 0, Home::from_text(&w.home.to_text()), Default::default());
    assert_eq!(of(&w, MobKind::Smith).body.left, 0, "a new body has not been touched");
    w.home.folk[0].met = true;
    before(&mut w, MobKind::Smith);
    idle(&mut w, 2);
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok), "{:?}", w.prompt);
}

#[test]
fn the_ether_plane_returns_the_dead_then_their_anger_wears_off() {
    use gem_core::tuning::folk::{ANGRY_FOR, RETURNS_IN};
    use gem_matter::Zone;

    let mut w = above();
    w.sky.fix(Some(gem_core::sky::Weather { hour: 12., warm: 12., ..Default::default() }));
    let kind = MobKind::Smith;
    let m = w.mobs.iter_mut().find(|m| m.kind == kind).unwrap();
    let id = m.id;
    m.strip(&[Zone::Torso]);
    idle(&mut w, 1);
    let at = w.time;
    assert_eq!(of(&w, kind).mode, Mode::Dead);
    let mut w = World::resume(&w.save_exact()).unwrap();
    w.time = at + RETURNS_IN - 1.;
    idle(&mut w, 1);
    assert_eq!(of(&w, kind).mode, Mode::Dead, "a save must keep the wait");
    w.time = at + RETURNS_IN;
    w.events.clear();
    idle(&mut w, 1);
    let m = of(&w, kind);
    assert_eq!((m.id, m.hp, m.whole()), (id, m.max_hp, true));
    assert_ne!(m.mode, Mode::Dead);
    assert_eq!(w.mobs.iter().filter(|m| m.kind == kind).count(), 1);
    assert!(w.events.iter().any(|e| e.kind == Ev::Knit && e.mob == Some(kind)));
    let at = w.time;
    w.audit().unwrap();

    let mut w = World::resume(&w.save_exact()).unwrap();
    w.time = at + ANGRY_FOR - 1.;
    before(&mut w, kind);
    idle(&mut w, 2);
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("still angry")), "{:?}", w.prompt);
    w.time = at + ANGRY_FOR;
    before(&mut w, kind);
    idle(&mut w, 2);
    assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Speak to")), "{:?}", w.prompt);
}

#[test]
fn a_trip_underground_cannot_skip_the_courtyards_wait() {
    use gem_core::tuning::folk::{ANGRY_FOR, RETURNS_IN};
    use gem_matter::Zone;

    let mut w = above();
    w.sky.fix(Some(gem_core::sky::Weather { hour: 12., warm: 12., ..Default::default() }));
    let kind = MobKind::Outfitter;
    w.mobs.iter_mut().find(|m| m.kind == kind).unwrap().strip(&[Zone::Torso]);
    idle(&mut w, 1);
    let at = w.time;
    assert_eq!(of(&w, kind).mode, Mode::Dead);
    w.lab_under();
    assert_eq!(w.depth, 1);
    let mut w = World::resume(&w.save_exact()).unwrap();
    w.lab_up();
    assert_eq!(w.depth, 0);
    assert_eq!(of(&w, kind).mode, Mode::Dead, "a quick trip brought Marek back");

    w.lab_under();
    w.time = at + RETURNS_IN + ANGRY_FOR + 1.;
    w.lab_up();
    let m = of(&w, kind);
    assert!(m.hp == m.max_hp && m.whole() && m.v <= w.time, "Marek stayed dead or angry underground: {m:?}");
}

/// Goes down by the front stair.
fn dive(w: &mut World) {
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 0).unwrap().clone();
    let p = &mut w.player;
    (p.x, p.y, p.face) = (t.x, t.y + 1.2, -std::f32::consts::FRAC_PI_2);
    for n in 0..240 { let aim = Some(-std::f32::consts::FRAC_PI_2); w.step(&Input { aim, use_: n % 6 == 3, ..Default::default() }); if w.depth == 1 { return; } }
    panic!("still above: {:?}", w.prompt);
}

/// To death, on the last life.
fn burn(w: &mut World) {
    w.player.lives = 1;
    for _ in 0..60 * 6 { w.step(&Input::default()); }
    for _ in 0..60 * 60 { if w.phase != Phase::Play { break; } w.player.lives = 1; let (x, y) = (w.player.x, w.player.y); w.lab_light(x, y); w.step(&Input::default()); }
}

/// A descent before funding the road still uses the delver's starting loadout.
#[test]
fn everybody_goes_down_with_what_they_always_had() {
    let mut w = above();
    w.lab_store(Stuff::Iron, 300);
    w.player.items.push(Item::Rattle);
    w.player.oil = 1.;
    w.player.gear.dull[0] = 0.7;
    w.player.gear.cracked = true;
    w.home.folk[0].sore = 2;
    dive(&mut w);
    let new = World::new(7, Delver::ALL[0]);
    assert_eq!((w.player.gems, w.player.gear.dull, &w.player.items, w.player.craft.store.of(Stuff::Iron)), (new.player.gems, new.player.gear.dull, &new.player.items, 0));
    // A step or two by its light has been taken.
    assert!(w.player.oil > new.player.oil - 1. && !w.player.gear.cracked, "{}", w.player.oil);
    assert_eq!(w.home.folk[0].sore, 1, "it wears off by the dive");
}

/// What somebody up here was paid for is still so at the foot of the stairs, with or without the window closed in between.
#[test]
fn what_was_mended_above_is_mended_below() {
    let robber = *Delver::ALL.iter().find(|d| d.info().kit.cracked).unwrap();
    for again in [false, true] {
        let mut w = World::above(7, robber);
        assert!(w.player.gear.cracked);
        w.home.folk[2].met = true;
        let clear = Stuff::ALL.into_iter().find(|s| s.hone().is_some_and(|h| h.shatters)).unwrap();
        w.lab_store(clear, 300);
        (w.player.oil, w.player.gear.bound.edges[0]) = (tuning::OIL_MAX, Some(gem_core::craft::Edge { stuff: Stuff::Bone, left: 200 }));
        before(&mut w, MobKind::Watcher);
        ask(&mut w);
        assert!(!w.player.gear.cracked, "{}", w.notice);
        let edge = w.player.gear.bound.edges[0];
        if again { w = World::resume(w.checkpoint()).unwrap(); }
        assert!(!w.player.gear.cracked, "cracked again by closing the window");
        dive(&mut w);
        assert!(!w.player.gear.cracked && w.player.oil > tuning::OIL_MAX - 1., "again: {again}, {}", w.player.oil);
        assert_eq!(w.player.gear.bound.edges[0], edge);
    }
}

#[test]
fn the_last_dive_is_spoken_of_once() {
    let mut w = above();
    w.home.folk[0].met = true;
    w.home.last = Some(Last { fate: Fate::Lost, depth: 2, who: Delver::ALL[1] });
    before(&mut w, MobKind::Smith);
    assert!(ask(&mut w).contains("second floor"), "{}", w.notice);
    assert!(!ask(&mut w).contains("second floor"), "{}", w.notice);
}

#[test]
fn a_death_below_is_heard_of_above() {
    let mut w = above();
    dive(&mut w);
    burn(&mut w);
    assert_eq!(w.phase, Phase::Lost);
    assert_eq!(w.home.last, Some(Last { fate: Fate::Lost, depth: 1, who: Delver::ALL[0] }));
    // Where there is no above nobody hears of anything.
    assert_eq!(World::new(3, Delver::ALL[0]).home, Home::default());
}

#[test]
fn what_is_remembered_is_read_back() {
    let mut h = Home::default();
    assert_eq!(h.to_text(), "above1");
    h.folk[1] = Regard { met: true, told: false, dealt: true, sore: 2 };
    h.folk[2] = Regard { met: true, told: true, dealt: false, sore: 0 };
    h.last = Some(Last { fate: Fate::Back, depth: 1, who: Delver::ALL[3] });
    assert_eq!(h.to_text(), "above1 folk=lamplighter:5:2,watcher:3:0 last=back:1:3");
    assert_eq!(Home::from_text(&h.to_text()), h);
}

/// Saves from before there was an above, from another version, and from nobody at all.
#[test]
fn old_saves_and_strange_ones_load() {
    for s in ["", "  ", "above2 folk=smith:1:1", "rubbish", "above1 folk= last=", "above1 folk=smith,smith:x:1,nobody:1:1,:: last=lost:x:0", "above1 last=lost:1:99", "above1 =,= x"] { assert_eq!(Home::from_text(s), Home::default(), "{s:?}"); }
    let h = Home::from_text("above1 later=thing folk=dragon:7:9,smith:255:900 last=out:77:0");
    assert_eq!((h.folk[0], h.last.unwrap().depth), (Regard { met: true, told: true, dealt: true, sore: tuning::folk::SORE_MOST }, tuning::FLOORS + 1));
    // A run and records as the game before the surface wrote them, to the letter.
    let run = include_str!("saves/run-before-above.txt");
    let w = World::resume(run).expect("an old run loads");
    assert!(w.depth == 2 && !w.ways.above && w.home == Home::default() && w.mobs.iter().all(|m| !folk::is(m.kind)));
    // Everything in it is still so; what has come since is written after it.
    assert!(w.checkpoint().starts_with(run.trim()), "{}\n{run}", w.checkpoint());
    let old = Records::from_text(include_str!("saves/records-before-above.txt"));
    assert_eq!((old.runs, old.escapes, old.open), (12, 3, 0));
    let purse = World::resume(include_str!("saves/run-of-the-build-before.txt")).expect("old solo run with salvage loads");
    assert_eq!(purse.player.craft.store.of(Stuff::Iron), 40);
    assert_eq!(purse.player.craft.store.of(Stuff::Bone), 10);
    assert!(!purse.checkpoint().contains(" jobs="));
    assert!(!purse.bench_choices().iter().any(|r| r.1 == "Specialist work"));
}

#[test]
fn specialists_keep_paid_work_and_hand_out_one_item_per_order() {
    use gem_core::sky::Weather;
    use gem_core::tuning::village_jobs::{MAP_STONE, RATTLE_WOOD, SNARE_IRON, WORK_TICKS};
    use gem_core::village_jobs::{COLLECT, LAST, RESERVE};

    let fair = Weather { hour: 10.5, warm: 14., ..Default::default() };
    let mut w = World::above_as(7, Delver::ALL[0], 7, Home { road: true, ..Default::default() }, Default::default());
    w.sky.fix(Some(fair));
    let at_station = |w: &mut World, kind| {
        before(w, kind);
        w.lab_stand(w.player.x, w.player.y);
    };
    let command = |w: &mut World, id| { w.step(&Input { aim: Some(w.player.face), bench: id, ..Default::default() }); };
    let note = |w: &World, id| w.bench_choices().into_iter().find(|r| r.0 == id).map(|r| (r.3, r.4)).unwrap();
    let item_count = |w: &World, item| w.player.items.iter().filter(|&&s| s == item).count();
    let words = |s: &str| s.split_whitespace().find_map(|s| s.strip_prefix("jobs_now="))
        .or_else(|| s.split_whitespace().find_map(|s| s.strip_prefix("jobs="))).unwrap().to_string();
    let ready = |w: &World, id| w.bench_choices().into_iter().any(|r| r.0 == id && r.2.starts_with("Collect"));
    let orders = [
        (MobKind::Smith, Stuff::Iron, SNARE_IRON, Item::Snare),
        (MobKind::Lamplighter, Stuff::Wood, RATTLE_WOOD, Item::Rattle),
        (MobKind::Watcher, Stuff::Stone, MAP_STONE, Item::Mapping),
    ];
    let starts = orders.map(|(_, _, _, item)| item_count(&w, item));
    w.lab_store(Stuff::Iron, SNARE_IRON - 1);
    command(&mut w, RESERVE);
    assert_eq!(w.player.craft.store.of(Stuff::Iron), SNARE_IRON - 1);
    assert!(note(&w, RESERVE).0.contains("yard anvil"));
    at_station(&mut w, MobKind::Smith);
    command(&mut w, RESERVE);
    assert!(w.notice.contains("Bring 1 more iron"), "{}", w.notice);
    w.lab_store(Stuff::Iron, SNARE_IRON + 1);
    w.lab_store(Stuff::Wood, RATTLE_WOOD);
    w.lab_store(Stuff::Stone, MAP_STONE);
    for (i, (kind, stuff, takes, item)) in orders.into_iter().enumerate() {
        let (reserve, collect) = (RESERVE + i as u8, COLLECT + i as u8);
        at_station(&mut w, kind);
        let before = w.player.craft.store.of(stuff);
        assert!(note(&w, reserve).1, "{kind:?}: {:?}", note(&w, reserve));
        command(&mut w, reserve);
        command(&mut w, reserve);
        command(&mut w, collect);
        assert_eq!(w.player.craft.store.of(stuff), before - takes, "{kind:?}");
        assert_eq!(item_count(&w, item), starts[i]);
    }

    let (x, y) = w.floor.start;
    w.lab_stand(x, y);
    idle(&mut w, 75);
    w.finish_ahead();
    let floor = w.checkpoint_now();
    let exact = w.save_exact();
    let live = words(&exact);
    assert!(exact.contains(" jobs_now=") && words(&floor) != live, "the workers actually used some of their shift");
    let mut w = World::resume(&exact).expect("the exact timer and receipt are checksummed together");
    assert_eq!(words(&w.save_exact()), live);
    let short = World::resume(&floor).expect("a short save keeps the debit");
    assert_eq!(words(&short.checkpoint_now()), words(&floor));
    assert_eq!(short.player.craft.store.of(Stuff::Iron), SNARE_IRON);
    assert_eq!(short.player.craft.store.of(Stuff::Wood), 0);
    assert_eq!(short.player.craft.store.of(Stuff::Stone), 0);
    assert!(World::resume(&format!("{floor} jobs=smith:1:0")).is_none(), "duplicate receipts cannot be collected");
    let mut hosted = World::shared_yard(7, Delver::ALL[0]);
    hosted.set_road(true);
    for seats in 1..=if gem_core::party::SEVERAL { 2 } else { 1 } {
        if seats == 2 { assert!(hosted.joins(Delver::ALL[1]).is_some()); }
        hosted.lab_store(Stuff::Iron, SNARE_IRON);
        at_station(&mut hosted, MobKind::Smith);
        let kept = hosted.player.craft.store.of(Stuff::Iron);
        command(&mut hosted, RESERVE);
        assert_eq!(hosted.player.craft.store.of(Stuff::Iron), kept);
        assert!(!hosted.bench_choices().iter().any(|r| r.1 == "Specialist work"));
        assert!(!hosted.save_exact().contains(" jobs="));
        hosted.finish_ahead();
    }

    w.sky.fix(Some(Weather { hour: 2., ..fair }));
    assert!(note(&w, COLLECT).0.contains("off shift"));
    idle(&mut w, 2);
    w.finish_ahead();
    assert_eq!(words(&w.save_exact()), live, "an off-shift worker does not spend the paid time");
    w.sky.fix(Some(fair));
    w.lab_under();
    w.phase = Phase::Play;
    idle(&mut w, 8);
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).expect("orders travel with the run, and the funded yard sleeps");
    w.lab_up();
    w.phase = Phase::Play;
    assert_eq!(words(&w.save_exact()), live, "the yard has done no work while sleeping");
    w.sky.fix(Some(fair));
    w.lab_stand(x, y);
    for _ in 0..WORK_TICKS / 15 {
        if ready(&w, LAST) && ready(&w, LAST - 1) && ready(&w, LAST - 2) { break; }
        idle(&mut w, 30);
    }
    for (i, (kind, _, _, item)) in orders.into_iter().enumerate() {
        let id = COLLECT + i as u8;
        w.lab_stand(x, y);
        command(&mut w, id);
        assert_eq!(item_count(&w, item), starts[i], "{kind:?} will not send an item to the gate");
        at_station(&mut w, kind);
        let count = w.player.items.len();
        w.player.items.resize(w.player.slots, Item::Bomb);
        command(&mut w, id);
        assert!(w.notice.contains("Make room in your satchel"), "{kind:?}: {}", w.notice);
        w.player.items.truncate(count);
        assert!(note(&w, id).1, "{kind:?}: {:?}", note(&w, id));
        command(&mut w, id);
        command(&mut w, id);
        assert_eq!(item_count(&w, item), starts[i] + 1, "{kind:?} delivers one item");
    }
    w.finish_ahead();
    for saved in [w.checkpoint_now(), w.save_exact()] {
        let mut back = World::resume(&saved).expect("the issued items and receipts are kept together");
        command(&mut back, COLLECT);
        command(&mut back, COLLECT + 1);
        command(&mut back, LAST);
        for (i, (_, _, _, item)) in orders.into_iter().enumerate() {
            assert_eq!(item_count(&back, item), starts[i] + 1);
        }
        // Put the snare on the fourth belt button and leave the first one free.
        back.swap(back.player.find(Item::Snare).unwrap(), 3);
        let belt = (0..4).map(|p| back.player.at(p)).collect::<Vec<_>>();
        back.lab_under();
        assert_eq!((0..4).map(|p| back.player.at(p)).collect::<Vec<_>>(), belt, "paid work takes the same belt places below");
        let seed = back.floor.seed;
        back.phase = Phase::Play;
        let snare_at = back.floor.things.len();
        back.step(&Input { slot: 4, ..Default::default() });
        idle(&mut back, tuning::item_use::SET.1 as usize);
        assert!(back.floor.things[snare_at..].iter().any(|t| t.kind == ThingKind::Snare && !t.gone));
        assert_eq!(item_count(&back, Item::Snare), starts[0]);
        back.lab_up();
        back.lab_under();
        assert_ne!(back.floor.seed, seed);
        assert!(back.player.at(3).is_none());
        assert_eq!(item_count(&back, Item::Snare), starts[0]);
        assert_eq!(item_count(&back, Item::Rattle), starts[1] + 1);
        assert_eq!(item_count(&back, Item::Mapping), starts[2] + 1);
        back.audit().unwrap();
        back.finish_ahead();
    }
    at_station(&mut w, MobKind::Smith);
    command(&mut w, RESERVE);
    assert_eq!(w.player.craft.store.of(Stuff::Iron), 0, "a later order costs more carried stock");
    assert_eq!(item_count(&w, Item::Snare), starts[0] + 1);
    w.audit().unwrap();
    w.finish_ahead();
}

#[test]
fn bram_pays_once_for_each_gathered_delivery_and_switches_materials() {
    use gem_core::garden::GATE;
    use gem_core::green::Sort;
    use gem_core::heights::{Go, WAYS};
    use gem_core::sky::Weather;
    use gem_core::tuning::{craft::STORE_HOLDS, village_jobs::{RATTLE_WOOD, SUPPLY_IRON, SUPPLY_LEAF, SUPPLY_WOOD, WORK_TICKS}};
    use gem_core::village_jobs::{COLLECT, COLLECT_SUPPLIES, DELIVER_SUPPLIES, RESERVE};

    let fair = Weather { hour: 10.5, warm: 14., ..Default::default() };
    let mut w = World::above_as(7, Delver::Vagrant, 7, Home { road: true, ..Default::default() }, Default::default());
    w.sky.fix(Some(fair));
    let stock = |w: &World, stuff| w.player.craft.store.of(stuff);
    let at_bram = |w: &mut World| { before(w, MobKind::Lamplighter); w.lab_stand(w.player.x, w.player.y); };
    let crouch = |w: &mut World| {
        w.step(&Input { aim: Some(w.player.face), low: true, ..Default::default() });
        idle(w, 24);
    };
    let command = |w: &mut World, id| { w.step(&Input { aim: Some(w.player.face), bench: id, ..Default::default() }); };
    let row = |w: &World, id| w.bench_choices().into_iter().find(|r| r.0 == id).unwrap();
    let leave_bram = |w: &mut World| { w.lab_stand(land::START.0, land::START.1); w.player.face = 0.; };
    let seconds = |w: &World| w.road_supplies_note(false).unwrap().split(" s of work left").next().unwrap().to_string();

    at_bram(&mut w);
    assert!(ask(&mut w).contains("Bram"), "{}", w.notice);
    assert!(w.prompt.as_ref().is_some_and(|p| p.text.contains("Crouch to ask about road supplies")), "{:?}", w.prompt);
    crouch(&mut w);
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Bring 48 more wood")), "{:?}", w.prompt);
    ask(&mut w);
    assert!(!row(&w, DELIVER_SUPPLIES).4);
    command(&mut w, DELIVER_SUPPLIES);
    assert_eq!(stock(&w, Stuff::Wood), 0);
    assert!(w.road_supplies_note(false).is_none());
    let (x, y) = (59.5, 56.5);
    w.lab_stand(x, y - 1.1);
    for n in 0..650 {
        w.step(&Input { aim: Some(std::f32::consts::FRAC_PI_2), pitch: -0.5, attack: n % 60 == 0, ..Default::default() });
        if stock(&w, Stuff::Wood) >= SUPPLY_WOOD { break; }
    }
    let wood = stock(&w, Stuff::Wood);
    assert!(wood >= SUPPLY_WOOD, "the yard crate supplied {wood} wood");
    // Nobody hands anything over in the middle of a blow.
    for _ in 0..60 { if w.player.act != Act::Attack { break; } idle(&mut w, 1); }
    let wood = stock(&w, Stuff::Wood);
    at_bram(&mut w);
    assert!(row(&w, DELIVER_SUPPLIES).4, "{:?}", row(&w, DELIVER_SUPPLIES));
    let mut rattle = w.clone();
    command(&mut rattle, RESERVE + 1);
    command(&mut rattle, DELIVER_SUPPLIES);
    assert_eq!(stock(&rattle, Stuff::Wood), wood - RATTLE_WOOD);
    assert!(!row(&rattle, DELIVER_SUPPLIES).4 && rattle.road_supplies_note(false).is_none());
    crouch(&mut rattle);
    assert!(rattle.prompt.as_ref().is_some_and(|p| !p.text.contains("Deliver wood for the road")), "{:?}", rattle.prompt);
    rattle.finish_ahead();
    ask(&mut w);
    assert_eq!(stock(&w, Stuff::Wood), wood, "standing Use is still ordinary conversation");
    crouch(&mut w);
    assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains("Deliver wood for the road")), "{:?}", w.prompt);
    assert!(ask(&mut w).contains("Bram takes 48 wood"), "{}", w.notice);
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Bram is sorting your payment")), "{:?}", w.prompt);
    command(&mut w, DELIVER_SUPPLIES);
    command(&mut w, RESERVE + 1);
    command(&mut w, COLLECT + 1);
    command(&mut w, COLLECT_SUPPLIES);
    assert_eq!(stock(&w, Stuff::Wood), wood - SUPPLY_WOOD);
    assert_eq!(stock(&w, Stuff::Iron), 0);
    assert!(!w.player.items.contains(&Item::Rattle));
    assert!(w.checkpoint().contains("supplies:wood-paid"));
    let short = World::resume(&w.checkpoint_now()).expect("the short save retains the paid timber order");
    assert_eq!(stock(&short, Stuff::Wood), wood - SUPPLY_WOOD);
    assert!(short.road_supplies_note(false).is_some());

    leave_bram(&mut w);
    let mut remaining = seconds(&w);
    idle(&mut w, 120);
    assert_ne!(seconds(&w), remaining);
    remaining = seconds(&w);
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    assert_eq!(seconds(&w), remaining);
    w.lab_under();
    w.phase = Phase::Play;
    idle(&mut w, WORK_TICKS as usize);
    w.lab_up();
    w.phase = Phase::Play;
    assert_eq!(seconds(&w), remaining, "Bram's station slept during the delve");
    leave_bram(&mut w);
    idle(&mut w, WORK_TICKS as usize + 8);
    at_bram(&mut w);
    assert!(row(&w, COLLECT_SUPPLIES).4, "{:?}", row(&w, COLLECT_SUPPLIES));
    let mut full = w.clone();
    full.lab_store(Stuff::Iron, STORE_HOLDS);
    crouch(&mut full);
    assert!(full.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Make room for 6 iron")), "{:?}", full.prompt);
    ask(&mut full);
    command(&mut full, COLLECT_SUPPLIES);
    assert_eq!(stock(&full, Stuff::Iron), STORE_HOLDS);
    assert!(full.road_supplies_note(false).unwrap().contains("Make room"));
    full.finish_ahead();
    command(&mut w, COLLECT_SUPPLIES);
    command(&mut w, COLLECT_SUPPLIES);
    assert_eq!(stock(&w, Stuff::Iron), SUPPLY_IRON);
    assert!(w.road_supplies_note(true).unwrap().contains(&format!("{SUPPLY_LEAF} leaf")));

    let dry = w.floor.steps(GATE);
    let middle = |i: usize| (i as i32 % land::W, i as i32 / land::W);
    let at = |i| { let (x, y) = middle(i); (x as f32 + 0.5, y as f32 + 0.5) };
    let mut reeds: Vec<_> = w.green.tufts.iter().enumerate().filter(|&(i, tuft)| {
        let (x, y) = at(i);
        tuft.sort == Sort::Reed && tuft.high > 0.7 && w.floor.room_at[i] == land::Spot::Marsh as i16
            && dry[i] < u16::MAX && w.floor.tiles[i] == Tile::Floor && !w.watery(x, y)
    }).map(|(i, _)| i).collect();
    reeds.sort_by_key(|&i| (dry[i], i));
    for i in reeds.into_iter().take(12) {
        let (x, y) = at(i);
        let Some(from) = WAYS.into_iter().map(|(a, b)| w.floor.idx(x + a as f32, y + b as f32))
            .filter(|&j| dry[j] < u16::MAX && w.floor.tiles[j] == Tile::Floor
            && w.floor.feet(j, i) == Go::Walk).min_by_key(|&j| dry[j]) else { continue };
        let (a, b) = at(from);
        w.lab_stand(a, b);
        let aim = Some((y - b).atan2(x - a));
        for n in 0..48 { w.step(&Input { aim, pitch: -0.5, attack: n == 0, ..Default::default() }); }
        w.lab_stand(x, y);
        idle(&mut w, 120);
        if stock(&w, Stuff::Leaf) >= SUPPLY_LEAF { break; }
    }
    let leaf = stock(&w, Stuff::Leaf);
    assert!(leaf >= SUPPLY_LEAF, "the Shore gave {leaf} leaf");
    at_bram(&mut w);
    command(&mut w, DELIVER_SUPPLIES);
    assert_eq!(stock(&w, Stuff::Leaf), leaf - SUPPLY_LEAF);
    leave_bram(&mut w);
    idle(&mut w, WORK_TICKS as usize + 8);
    at_bram(&mut w);
    crouch(&mut w);
    assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains("Collect 6 iron from Bram")), "{:?}", w.prompt);
    assert!(ask(&mut w).contains("Bram gives you 6 iron"), "{}", w.notice);
    command(&mut w, COLLECT_SUPPLIES);
    assert_eq!(stock(&w, Stuff::Iron), 2 * SUPPLY_IRON);
    assert!(w.road_supplies_note(true).unwrap().contains(&format!("{SUPPLY_WOOD} wood")));
    for text in [w.checkpoint_now(), w.save_exact()] {
        let mut back = World::resume(&text).unwrap();
        command(&mut back, COLLECT_SUPPLIES);
        assert_eq!(stock(&back, Stuff::Iron), 2 * SUPPLY_IRON);
        back.finish_ahead();
    }
    println!("The crate gave {wood} wood and the Shore gave {leaf} leaf. The two deliveries paid {} iron.", 2 * SUPPLY_IRON);
    w.audit().unwrap();
    w.finish_ahead();
}

/// The house stands up as more is known, can be gone into at every stage, and nothing in it is worth anything below.
#[test]
fn a_ruin_becomes_a_house() {
    use gem_core::house::*;
    let r = |n: usize, deeds: &[Deed]| { let mut r = Records::default(); r.learnt.stuffs = Stuff::ALL.to_vec(); r.learnt.met = gem_matter::bank::MEETINGS[..n].iter().map(|m| (m.0, m.1)).collect(); r.deeds = deeds.to_vec(); Shown::of(&r) };
    let up = |s: Shown| World::above_as(7, Delver::ALL[0], 7, Home::default(), s);
    let inside = (HOUSE.0 as f32 + 2.5, HOUSE.1 as f32 + 2.5);
    for (n, stage) in [(0, 0), (2, 0), (3, 1), (9, 2), (15, 2), (16, 3), (gem_matter::bank::MEETINGS.len(), 3)] {
        let w = up(r(n, Deed::ALL));
        assert_eq!(w.shown.stage(), stage);
        let f = &w.floor;
        assert!(f.steps(land::START)[f.idx(inside.0, inside.1)] < u16::MAX, "nobody gets in with {n} known");
        assert_eq!(!f.under_sky(inside.0, inside.1), stage == 3);
        let (hung, was) = (f.things.iter().filter(|t| t.kind == ThingKind::Keepsake).count(), if stage > 1 { Deed::ALL.len() } else { 0 });
        assert_eq!(hung, was);
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Keepsake) { assert!(f.tile(t.x, t.y).open() && { let o = t.out(); !f.tile(t.x - o.0 * 0.3, t.y - o.1 * 0.3).open() }, "{} hangs in the air", t.n); assert_eq!(f.keepsake_lies(t), gem_matter::props::LEDGE); }
    }
    assert_eq!(up(r(16, &[Deed::Haul])).floor.things.iter().filter(|t| t.kind == ThingKind::Keepsake).count(), 1);
    // Each is another thing, small enough to have been carried, with room round it.
    let all: Vec<_> = Deed::ALL.iter().enumerate().map(|(k, d)| (keepsake(*d), stands(k))).collect();
    let mut wrong = vec![];
    for (k, (f, p)) in all.iter().enumerate() {
        let size = |f: gem_matter::Figure| { let s = gem_matter::plan(f).size; (s.0 * SMALL, s.1 * SMALL) };
        let (wide, high) = size(*f);
        if !(wide < 0.34 && high < 0.34) { wrong.push(format!("{f:?} is {wide} by {high}")); }
        for (g, q) in &all[..k] {
            let w = size(*g).0;
            assert!(f != g, "{f:?} twice");
            let aside = (p.0 - q.0).hypot(p.1 - q.1);
            if aside <= (wide + w) / 2. { wrong.push(format!("{f:?} and {g:?} touch: {aside} aside")); }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Looked at, it says what it is for, and cannot be had.
    let mut w = up(r(16, &[Deed::Haul]));
    let k = w.floor.things.iter().find(|t| t.kind == ThingKind::Keepsake).unwrap().clone();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face) = (k.x, k.y + 0.8, k.x, k.y + 0.8, -std::f32::consts::FRAC_PI_2);
    idle(&mut w, 2);
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Worth the Walk")), "{:?}", w.prompt);
    // With its ledge gone it lies on the floor under it.
    let mut fell = up(r(16, &[Deed::Haul]));
    let ledges: Vec<_> = fell.floor.things.iter().filter(|t| t.kind == ThingKind::Ledge).map(|t| t.id).collect();
    assert_eq!(ledges.len(), 1, "a ledge is up with nothing on it");
    fell.smash_for_tools(ledges[0]);
    assert!(fell.floor.keepsake_lies(&fell.floor.things[k.id]) < 0.1);
    // From the door, looking in, nothing beside the door is told of.
    let mut all = up(r(16, Deed::ALL));
    let p = &mut all.player;
    (p.x, p.y, p.px, p.py, p.face) = (93.2, 80.2, 93.2, 80.2, -std::f32::consts::FRAC_PI_2);
    idle(&mut all, 2);
    assert!(all.prompt.is_none(), "{:?}", all.prompt);
    let had = (w.player.items.clone(), w.player.gems);
    dive(&mut w);
    assert_eq!((w.player.items.clone(), w.player.gems), had);
}

/// What the house still wants can be seen in it and is said of that thing: a basket without coals, then a shelf with one thing on it for
/// each meeting of two stuffs that somebody saw. A number is never said.
#[test]
fn what_the_house_wants_is_a_thing_that_is_empty() {
    use gem_core::house::*;
    let up = |n: usize| World::above_as(7, Delver::ALL[0], 7, Home::default(), Shown { meetings: n, deeds: vec![] });
    let of = |w: &World, k: ThingKind| w.floor.things.iter().find(|t| t.kind == k && t.x > HOUSE.0 as f32 && t.y > HOUSE.1 as f32).map(|t| t.id);
    let left = |w: &World, k: ThingKind| of(w, k).map(|i| w.prop(i).map_or(1., |p| p.body.left as f32 / p.body.skin.len() as f32));
    let fire = |n: usize| { let w = up(n); let t = &w.floor.things[of(&w, ThingKind::Brazier).unwrap()]; (no_coals(t), t.on) };
    assert_eq!([fire(0), fire(2), fire(3), fire(16)], [(true, false), (true, false), (false, true), (false, true)]);
    // One that was put out by hand is not one that wants for coals.
    { let mut w = up(3); let i = of(&w, ThingKind::Brazier).unwrap(); for _ in 0..2 { w.lab_use(i); } assert!(!w.floor.things[i].on && !no_coals(&w.floor.things[i])); }
    let shelf: Vec<f32> = (3..16).map(|n| left(&up(n), ThingKind::Shelf).unwrap()).collect();
    assert!(shelf.windows(2).all(|c| c[0] < c[1]) && shelf[0] > 0.2 && shelf[12] == 1., "{shelf:?}");
    assert!(left(&up(2), ThingKind::Shelf).is_none(), "a shelf on no wall");
    for n in [3, 9, 16] {
        let w = up(n);
        let t = &w.floor.things[of(&w, ThingKind::Shelf).unwrap()];
        assert!(w.floor.ceil[w.floor.idx(t.x - 0.5, t.y)] > w.floor.ground_at(t.x, t.y) + 1.7, "it hangs in the air at {n}");
    }
    let says = |n: usize, k: ThingKind| {
        let mut w = up(n);
        let t = w.floor.things[of(&w, k).unwrap()].clone();
        let o = if k == ThingKind::Shelf { (0.8, 0.) } else { (0., -0.9) };
        let p = &mut w.player;
        (p.x, p.y, p.face) = (t.x + o.0, t.y + o.1, (-o.1).atan2(-o.0));
        (p.px, p.py) = (p.x, p.y);
        idle(&mut w, 2);
        w.prompt.map(|p| (p.text, p.ok))
    };
    for (n, k) in [(0, ThingKind::Brazier), (3, ThingKind::Shelf), (9, ThingKind::Shelf), (15, ThingKind::Shelf)] {
        let (text, ok) = says(n, k).unwrap_or_else(|| panic!("nothing is said of it at {n}"));
        assert!(!ok && !text.chars().any(|c| c.is_ascii_digit()), "{text}");
    }
    assert!(says(16, ThingKind::Shelf).is_none(), "it wants something still");
}

/// What stood on a ledge that has burnt lies on the floor under it, and what stands on one that has not stays up. Who comes up
/// again finds the house as it was. How far the fire goes is for the laws of fire to say.
#[test]
fn a_fire_in_the_bed_brings_ledges_down_and_loses_no_keepsake() {
    let shown = house::Shown { meetings: 20, deeds: Deed::ALL.to_vec() };
    let mut w = World::above_as(7, Delver::ALL[0], 7, Home::default(), shown);
    let up = |w: &World, k| w.floor.things.iter().filter(|t| t.kind == k && !t.gone).count();
    let bed = w.floor.things.iter().find(|t| t.kind == ThingKind::Bed && (t.x as i32) > house::HOUSE.0).unwrap().clone();
    let (ledges, kept) = (up(&w, ThingKind::Ledge), up(&w, ThingKind::Keepsake));
    (w.player.x, w.player.y, w.player.px, w.player.py) = (93.5, 84.5, 93.5, 84.5);
    w.lab_light(bed.x, bed.y);
    idle(&mut w, 60 * 25);
    assert!(w.floor.things[bed.id].gone && ledges == 8, "{ledges}");
    assert!(up(&w, ThingKind::Ledge) < ledges && up(&w, ThingKind::Keepsake) == kept, "{} ledges", up(&w, ThingKind::Ledge));
    for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Keepsake) {
        let held = w.floor.things.iter().any(|l| l.kind == ThingKind::Ledge && !l.gone && l.n == t.n / house::ABREAST as i32);
        assert_eq!(w.floor.keepsake_lies(t) < 0.1, !held, "keepsake {}", t.n);
    }
    let again = World::above_as(7, Delver::ALL[0], 7, w.home, w.shown.clone());
    assert_eq!(up(&again, ThingKind::Ledge), 8);
}

/// It is warm in there while he is up, and what is seen from outside is that fire and no other.
#[test]
fn the_window_of_the_lamplighter_is_lit_by_his_fire() {
    let mut w = World::above_as(7, Delver::ALL[0], 7, Home::default(), Default::default());
    let f = &w.floor;
    let (hearth, sill) = (house::HEARTH, house::WINDOW);
    let sees = |w: &World| gem_core::nav::clear(&w.floor, 75.5, sill.1 as f32 + 0.5, hearth.0, hearth.1, false);
    assert!(sees(&w), "the fire is not to be seen from outside");
    assert!(!f.under_sky(82.5, 73.5), "no roof");
    assert!(f.steps(land::START)[f.idx(82.5, 73.5)] < u16::MAX, "no way in");
    // Not by the window.
    let past = f.steps((sill.0 as f32 - 0.5, sill.1 as f32 + 0.5))[f.idx(sill.0 as f32 + 1.5, sill.1 as f32 + 0.5)];
    assert!(past > 6, "in by the window in {past} steps");
    let lit = |w: &World| w.floor.things.iter().find(|t| t.kind == ThingKind::Brazier && (t.x, t.y) == hearth).expect("he has a fire").on;
    let mut seen = vec![];
    for (hour, on) in [(18., false), (21., true), (1., false), (21., true)] {
        w.sky.fix(Some(gem_core::sky::Weather { hour, warm: 12., ..Default::default() }));
        for _ in 0..240 { idle(&mut w, 60); if lit(&w) == on && of(&w, MobKind::Lamplighter).mode != Mode::Idle || lit(&w) && on { break; } }
        seen.push((hour, lit(&w), on));
    }
    assert!(seen.iter().all(|s| s.1 == s.2), "{seen:?}");
}

/// Nobody else lights the road. Who sits hurt by the wayside lights nothing either.
#[test]
fn the_road_is_dark_when_the_lamplighter_is_hurt() {
    for hurt in [false, true] {
        let mut w = above();
        let posts = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Lamppost && t.on).count();
        assert_eq!(posts(&w), 0, "lit by day");
        if hurt { w.mobs.iter_mut().find(|m| m.kind == MobKind::Lamplighter).unwrap().set(Mode::Down); }
        w.sky.fix(Some(gem_core::sky::Weather { hour: 19., warm: 12., ..Default::default() }));
        idle(&mut w, 60 * 90);
        assert_eq!(posts(&w), if hurt { 0 } else { 2 }, "hurt: {hurt}");
    }
}

/// One hook for each who went down: a lamp that burns for whoever came back, and for whoever did not a bare one on a board of the
/// stuff that ended them. It is there again from a line of text, no more than nine of it, and it gives the next one nothing.
#[test]
fn a_hook_by_the_gate_remembers_what_ended_whoever_went_down() {
    use gem_core::hooks::HOOKS;
    let up = |h: &Home| World::above_as(5, Delver::ALL[0], 0, Home::from_text(&h.to_text()), Default::default());
    let hung = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Hook && !t.gone).map(|t| t.on).collect::<Vec<_>>();
    let mut w = up(&Home::default());
    assert!(hung(&w).is_empty(), "a hook for nobody");
    // Burnt on the first floor.
    dive(&mut w);
    burn(&mut w);
    assert_eq!(w.phase, Phase::Lost);
    assert_eq!(w.home.gone.last().map(|g| (g.end.fate, g.end.depth, g.by)), Some((Fate::Lost, 1, Some(Stuff::Ash))));
    // Up by the stair, down again and lost: that is one of them, and one hook.
    let mut w = up(&w.home);
    dive(&mut w);
    w.lab_up();
    assert_eq!(hung(&w), [false, true]);
    w.phase = Phase::Play;
    dive(&mut w);
    burn(&mut w);
    let w = up(&w.home);
    assert_eq!(hung(&w), [false, false]);
    let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Hook).unwrap();
    let of = |s: Stuff| w.prop(i).unwrap().body.skin.iter().filter(|k| k.stuff == s).count();
    assert!(of(Stuff::Ash) > 50 && of(Stuff::Wood) == 0 && of(Stuff::Iron) > 0, "{} of ash, {} of wood", of(Stuff::Ash), of(Stuff::Wood));
    assert_eq!((w.player.lives, &w.player.items), (World::above(5, Delver::ALL[0]).player.lives, &World::above(5, Delver::ALL[0]).player.items));
    // The oldest comes down for the newest, also out of a text somebody has written.
    let mut h = w.home.clone();
    for k in 0..12 { h.gone.push(gem_core::home::Gone { end: Last { fate: Fate::Out, depth: k, who: Delver::ALL[0] }, by: None }); }
    let w = up(&h);
    assert_eq!((hung(&w).len(), w.home.gone[0].end.depth), (HOOKS, 3));
    for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Hook) { assert!(w.floor.tile(t.x, t.y).open() && !w.floor.tile(t.x, t.y - 0.1).open(), "{} hangs in the air", t.n); }
    for s in Stuff::ALL { let g = gem_core::home::Gone { end: Last { fate: Fate::Lost, depth: 2, who: Delver::ALL[4] }, by: Some(s) }; let h = Home { gone: vec![g], ..Default::default() }; assert_eq!(Home::from_text(&h.to_text()), h); }
}

#[test]
fn memorial_hooks_use_the_generated_stone_and_drop_with_it() {
    use gem_core::home::Gone;
    use gem_core::hooks::HOOKS;
    use gem_matter::{GRAIN, MEMORIAL_HOOK_HEIGHT};
    let gone = Gone { end: Last { fate: Fate::Back, depth: 1, who: Delver::ALL[0] }, by: None };
    let home = Home { gone: vec![gone; HOOKS], ..Default::default() };
    for seed in [0, 5, 7, 9] {
        let w = World::above_as(seed, Delver::ALL[0], 0, home.clone(), Default::default());
        let hooks: Vec<_> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Hook).collect();
        assert_eq!(hooks.len(), HOOKS, "seed {seed} has room for the whole row");
        for t in hooks {
            let back = t.y - 2. * GRAIN;
            let z = w.floor.ground_at(t.x, t.y) + MEMORIAL_HOOK_HEIGHT;
            let stone = w.floor.stands_at([t.x, back, z]).expect("the board has stone behind it").0;
            assert_eq!(stone.of, Stuff::Stone, "seed {seed}, hook {}", t.n);
        }
    }

    let mut w = World::above_as(5, Delver::ALL[0], 0, home, Default::default());
    let hook = w.floor.things.iter().find(|t| t.kind == ThingKind::Hook).unwrap();
    let id = hook.id;
    let backing = [hook.x, hook.y - 2. * GRAIN, w.floor.ground_at(hook.x, hook.y) + MEMORIAL_HOOK_HEIGHT];
    let wall = w.floor.idx(backing[0], backing[1]);
    let load = gem_core::support::Load::Hangs(id);
    assert!(w.building.rests.iter().any(|r| r.load == load && matches!(r.on, gem_core::support::On::Wall(i, _) if i == wall)),
        "the board registers its mounting wall");
    w.lab_block_out(backing);
    for _ in 0..360 {
        w.step(&Input::default());
        if w.floor.things[id].gone { break; }
    }
    assert!(w.floor.stands_at(backing).is_none(), "the mounting stone is gone");
    assert_eq!(w.floor.tile(backing[0], backing[1]), Tile::Wall, "the wall still stands");
    assert!(w.floor.things[id].gone, "the board drops when its mounting stone comes down");
    let restored = World::resume(&w.save_exact()).expect("the wall cut and fallen board can be saved");
    assert!(restored.floor.things[id].gone);
}

/// Whoever was lost lies on that floor the next time, once: as the stuff that ended them leaves somebody, with nothing to be had, and not
/// where they are in the way.
#[test]
fn the_last_one_lost_lies_where_they_got_to() {
    use gem_core::{home::Gone, secrets::Tale};
    let after = |fate: Fate, depth: u32, by: Stuff, seed: u32| {
        let home = Home { gone: vec![Gone { end: Last { fate, depth, who: Delver::ALL[1] }, by: Some(by) }], ..Default::default() };
        let mut w = World::above_as(seed, Delver::ALL[0], 0, home, Default::default());
        dive(&mut w);
        w
    };
    let found = |w: &World| w.secrets.scenes.iter().find(|s| s.tale == Tale::Followed).map(|s| (s.clone(), w.lost.iter().find(|l| Some(l.id) == s.lost).unwrap().clone()));
    let mut left = vec![];
    for (k, by) in [Stuff::Iron, Stuff::Ash, Stuff::Bile, Stuff::Venom].into_iter().enumerate() {
        for seed in 1..6 {
            let mut w = after(Fate::Lost, 1, by, seed * 10 + k as u32);
            let (s, l) = found(&w).unwrap_or_else(|| panic!("nobody lies on seed {seed} of {by:?}"));
            assert!(l.figure == gem_matter::Figure::Robber && l.body.skin.iter().all(|s| s.worth == 0.), "worth something");
            let slots = &gem_matter::plan(l.figure).slots;
            for (g, at) in l.body.skin.iter().zip(slots).filter(|(g, _)| g.held) { let p = l.parts[at.part as usize].put(at.at); assert!(w.floor.tile(p.0, p.1).open(), "{by:?} on seed {seed}: {:?} is in a wall at {p:?}", g.stuff); }
            if seed == 1 { left.push((l.body.left as f32 / slots.len() as f32, (0..slots.len()).filter(|i| l.body.stain(*i).char > 150).count())); }
            // Out of the way of everything, for a minute and a half, and then somebody comes in.
            for _ in 0..90 * 60 { w.player.lives = 3; w.step(&Input::default()); if w.phase != Phase::Play { break; } }
            assert!(w.floor.rooms[s.room].visited || found(&w).is_some(), "gone before it was seen");
        }
    }
    assert!(left[0] == (1., 0) && left[1].1 > 1000 && left[2].0 < 1., "{left:?}");
    assert!(found(&after(Fate::Lost, 2, Stuff::Iron, 3)).is_none(), "on another floor");
    assert!(found(&after(Fate::Out, 1, Stuff::Iron, 3)).is_none(), "they came back");
}

/// Somebody says what the board by the gate has turned to, and what the bank would do about it.
#[test]
fn people_speak_of_what_ended_the_last_one() {
    use gem_core::home::Gone;
    let mut heard = std::collections::BTreeSet::new();
    for by in [Stuff::Ash, Stuff::Venom, Stuff::Bile, Stuff::Iron, Stuff::Stone, Stuff::Bone] {
        let end = Last { fate: Fate::Lost, depth: 2, who: Delver::ALL[0] };
        let mut home = Home { last: Some(end), gone: vec![Gone { end, by: Some(by) }], ..Default::default() };
        home.folk[0].met = true;
        let mut w = World::above_as(7, Delver::ALL[0], 7, home, Default::default());
        before(&mut w, PEOPLE[0].kind);
        ask(&mut w);
        assert!(w.notice.contains(&format!("gone to {}", by.row().name)) && w.notice.len() < 260, "{by:?}: {}", w.notice);
        println!("{}", w.notice);
        heard.insert(w.notice.clone());
    }
    assert_eq!(heard.len(), 6);
    assert!(heard.iter().any(|l| l.contains("where the water is")) && heard.iter().any(|l| l.contains("balm")));
}

/// What they say for themselves grows with the dives they know of, and nothing of it is said before.
#[test]
fn they_say_more_to_whoever_has_been_down_oftener() {
    let last = Last { fate: Fate::Out, depth: 2, who: Delver::ALL[0] };
    for (k, p) in PEOPLE.iter().enumerate() {
        assert!(!p.later.is_empty() && p.later.iter().all(|l| l.0 <= hooks::HOOKS), "{} never says it", p.name);
        for dives in [0, 1, 2, hooks::HOOKS] {
            let mut w = above();
            w.home.gone = vec![home::Gone { end: last, by: None }; dives];
            w.home.folk[k] = Regard { met: true, told: true, ..Default::default() };
            // At noon all of them are up.
            w.sky.fix(Some(gem_core::sky::Weather { hour: 12., warm: 12., ..Default::default() }));
            let mut said = std::collections::BTreeSet::new();
            for _ in 0..12 { before(&mut w, p.kind); said.insert(ask(&mut w)); w.time += 7.; }
            for l in p.later { assert_eq!(said.contains(l.1), dives >= l.0, "{} after {dives}: {said:?}", p.name); }
        }
    }
}

#[test]
fn the_road_signs_stay_up_but_the_wood_is_gone() {
    let mut w = above();
    w.lab_store(Stuff::Wood, 36);
    w.lab_checkpoint();
    let before = w.checkpoint().to_owned();
    let old = w.save_exact();
    let gems = w.player.gems;
    w.player.gems += 2;
    w.player.craft.store = Default::default();
    w.set_road(true);
    let paid = w.checkpoint().to_owned();
    w.set_road(true);
    assert_eq!(w.checkpoint(), paid);
    for text in [paid, w.checkpoint_now(), w.save_exact()] {
        let saved = World::resume_as(&text, Home::default(), Default::default()).unwrap();
        assert!(saved.home.road);
        assert_eq!(saved.player.craft.store.of(Stuff::Wood), 0);
        assert_eq!(saved.player.gems, if text.starts_with("gem1 ") { gems } else { gems + 2 });
    }
    let newer = World::resume_as(&old, w.home.clone(), Default::default()).unwrap();
    assert!(World::save_unpack(&newer.save_pack()).0.unwrap().home.road);
    w.set_road(false);
    assert!(!w.home.road);
    assert_eq!(w.checkpoint(), before);
}

#[test]
fn the_road_is_remembered_on_either_machine_and_on_tape() {
    let old = Home::from_text("above1");
    assert_eq!(old.to_text(), "above1");
    assert!(!Home::from_text("above1 road=bad").road);
    let paid = Home { road: true, ..Default::default() };
    assert_eq!(Home::from_text(&paid.to_text()), paid);
    assert!(merge::home(&old, &paid).road && merge::home(&paid, &old).road);
    let start = tape::Start::Above { seed: 7, delver: Delver::ALL[0], open: 0 };
    let w = start.world_as(paid, Default::default()).unwrap();
    let rec = tape::Recorder::new(start, &w).unwrap();
    let tape = tape::Tape::from_text(&rec.tape().to_text()).unwrap();
    let (again, player) = tape::Player::new(&tape).unwrap();
    assert!(again.home.road && player.parted().is_none());
}

#[test]
fn only_the_one_who_paid_for_the_road_loses_wood() {
    let mut w = above();
    assert_eq!(w.joins(Delver::ALL[1]), Some(1));
    w.lab_store(Stuff::Wood, 42);
    w.by(1, |w| w.lab_store(Stuff::Wood, 36));
    w.lab_checkpoint();
    let first = w.player.craft.store.of(Stuff::Wood);
    w.by(1, |w| { w.player.craft.store = Default::default(); w.set_road(true); });
    let r = World::resume(w.checkpoint()).unwrap();
    assert!(r.home.road);
    assert_eq!((r.seat(0).craft.store.of(Stuff::Wood), r.seat(1).craft.store.of(Stuff::Wood)), (first, 0));
    let mut again = World::party_unpack(&w.party_pack()).unwrap();
    assert!(again.home.road);
    again.phase = Phase::Lost;
    again.party_anew(8);
    assert!(again.home.road);
}

#[test]
fn orra_forges_and_extends_one_watch_coat_from_two_iron_worksites() {
    use gem_core::locker::Locker;
    use gem_core::secrets::Ore;
    use gem_core::sky::Weather;
    use gem_core::tuning::gear::WATCH_PLATES;
    use gem_core::village_jobs::FORGE_WATCH;

    let home = Home { road: true, ..Default::default() };
    let mut w = World::above_as(7, Delver::Vagrant, 7, home, Default::default());
    w.sky.fix(Some(Weather { hour: 10.5, warm: 14., ..Default::default() }));
    let iron = |w: &World| w.player.craft.store.of(Stuff::Iron);
    let offer = |w: &World| w.bench_choices().into_iter().find(|r| r.0 == FORGE_WATCH).unwrap();
    let forge = |w: &mut World| { w.step(&Input { aim: Some(w.player.face), bench: FORGE_WATCH, ..Default::default() }); };
    let coat = |w: &World| w.player.gear.plates.as_ref().unwrap().1.clone();
    assert!(!offer(&w).4, "the work goes to Orra's anvil");

    let (x, y) = w.worksite_at().expect("the cellar cart");
    w.lab_stand(x, y + 1.);
    w.player.face = -std::f32::consts::FRAC_PI_2;
    ask(&mut w);
    assert!(ask(&mut w).contains("iron is loose"), "{}", w.notice);
    idle(&mut w, 180);
    let cart = iron(&w);
    assert_eq!(cart, 22);
    before(&mut w, MobKind::Smith);
    w.lab_stand(w.player.x, w.player.y);
    assert!(ask(&mut w).contains("Orra"));
    assert!(!offer(&w).4 && offer(&w).3.contains(&format!("{cart}/{WATCH_PLATES}")));
    forge(&mut w);
    assert!(w.player.gear.plates.is_none());
    assert_eq!(iron(&w), cart);

    let ore = w.floor.things.iter().find(|t| t.kind == ThingKind::Ore && t.room == land::Spot::Foothills as usize && t.n == Ore::Iron as i32).unwrap();
    let (id, (dx, dy)) = (ore.id, ore.out());
    w.lab_stand(ore.x + dx * 0.75, ore.y + dy * 0.75);
    w.lab_pick();
    w.player.face = (-dy).atan2(-dx);
    let aim = Some(w.player.face);
    idle(&mut w, 65);
    for _ in 0..6 {
        if w.floor.things[id].gone { break; }
        w.step(&Input { aim, attack: true, ..Default::default() });
        idle(&mut w, 65);
    }
    idle(&mut w, 150);
    assert!(w.floor.things[id].gone);
    let total = iron(&w);
    assert_eq!(total, 37);

    before(&mut w, MobKind::Smith);
    w.lab_stand(w.player.x, w.player.y);
    assert!(offer(&w).4, "{:?}", offer(&w));
    forge(&mut w);
    assert_eq!(iron(&w), total - WATCH_PLATES);
    let first = coat(&w);
    assert_eq!((first.worn, first.plated), (u32::from(WATCH_PLATES), u32::from(WATCH_PLATES)));
    assert!(first.skin.iter().filter(|s| s.held).all(|s| s.stuff == Stuff::Iron && s.worth == 0.));
    assert!(w.player.gear.armour() > 0. && w.player.gear.armour() < 0.2);
    forge(&mut w);
    assert_eq!(iron(&w), total - WATCH_PLATES);
    assert_eq!(coat(&w).skin, first.skin);

    w.step(&Input { low: true, aim: Some(w.player.face), ..Default::default() });
    idle(&mut w, 24);
    assert!(ask(&mut w).contains("patches the Watch coat"), "{}", w.notice);
    assert_eq!(iron(&w), 0);
    let patched = coat(&w);
    assert_eq!(patched.worn, u32::from(total));
    assert!(first.skin.iter().zip(&patched.skin).all(|(was, is)| !was.held || was == is));

    w.finish_ahead();
    for text in [w.checkpoint_now(), w.save_exact()] {
        let mut back = World::resume(&text).expect("the plate positions and the payment are saved together");
        assert_eq!(iron(&back), 0);
        assert_eq!(coat(&back).skin, patched.skin);
        back.lab_under();
        let seed = back.floor.seed;
        assert_eq!(coat(&back).skin, patched.skin);
        back.lab_up();
        back.lab_under();
        assert_ne!(back.floor.seed, seed);
        assert_eq!(coat(&back).skin, patched.skin);
        back.audit().unwrap();
        back.finish_ahead();
    }
    w.lab_stand(land::START.0, land::START.1);
    assert!(w.locker_choices().iter().any(|(a, s)| *a == Locker::Plates && s == "Watch coat"));
    assert!(w.use_locker(Locker::Plates));
    let (seal, name) = w.locker_contents().into_iter().next().unwrap();
    assert_eq!(name, "Watch coat");
    assert!(w.use_locker(seal));
    assert_eq!(coat(&w).skin, patched.skin);
    println!("The cart gave {cart} iron and the prospect {}. Orra fitted {WATCH_PLATES} and patched in {} more.", total - cart, total - WATCH_PLATES);
    w.finish_ahead();
}

#[test]
fn orra_fits_one_quiet_watch_coat_with_salvaged_iron() {
    use gem_core::locker::Locker;
    use gem_core::tuning::gear::WATCH_IRON;
    let mut w = above();
    let (x, y) = w.floor.fitting_stand();
    w.lab_stand(x + 1.6, y);
    w.step(&Input { bench: 25, ..Default::default() });
    assert!(w.player.gear.plates.is_some(), "Marek offers the Bearer's Watch coat");
    let (mass, noise, coverage, gems) = (w.player.gear.plate_mass(), w.player.gear.loud(), w.player.gear.armour(), w.player.gems);
    before(&mut w, MobKind::Smith);
    assert!(ask(&mut w).contains("Orra"), "{}", w.notice);
    w.lab_store(Stuff::Iron, WATCH_IRON - 1);
    idle(&mut w, 2);
    let price = format!("{}/{WATCH_IRON} iron", WATCH_IRON - 1);
    assert!(w.prompt.as_ref().is_some_and(|p| p.text.contains(&price)), "{:?}", w.prompt);
    assert!(ask(&mut w).contains(&format!("{WATCH_IRON} iron")), "{}", w.notice);
    assert_eq!(w.player.craft.store.of(Stuff::Iron), WATCH_IRON - 1);
    assert_eq!(w.player.gear.armour_name(), None);
    w.lab_store(Stuff::Iron, 1 + WATCH_IRON);
    assert!(ask(&mut w).contains("Quiet Watch coat"), "{}", w.notice);
    let after = |w: &World| {
        assert_eq!(w.player.gear.armour_name(), Some("Quiet Watch coat"));
        assert_eq!(w.player.gear.armour(), coverage);
        assert!(w.player.gear.plate_mass() < mass && w.player.gear.loud() < noise,
            "quiet cut weighs {} kg of {mass} kg and carries {} of {noise}", w.player.gear.plate_mass(), w.player.gear.loud());
        w.audit().unwrap();
    };
    after(&w);
    assert_eq!(w.player.gems, gems);
    ask(&mut w);
    assert_eq!(w.player.craft.store.of(Stuff::Iron), WATCH_IRON, "Orra charges only once");
    w.finish_ahead();
    for save in [w.checkpoint_now(), w.save_exact()] {
        let back = World::resume(&save).expect("the fit and its payment are in the same save");
        after(&back);
        assert_eq!(back.player.craft.store.of(Stuff::Iron), WATCH_IRON);
    }

    let mut passage = w.clone();
    passage.lab_under();
    assert_eq!(passage.depth, 1);
    after(&passage);
    passage.lab_up();
    assert_eq!(passage.depth, 0);
    after(&passage);
    passage.finish_ahead();

    w.phase = Phase::Won;
    w.return_to_locker();
    w.phase = Phase::Play;
    assert!(w.use_locker(Locker::Plates));
    assert!(w.player.gear.plates.is_none());
    let (seal, name) = w.locker_contents().into_iter().next().unwrap();
    assert_eq!(name, "Quiet Watch coat");
    let mut back = World::resume(&w.save_exact()).unwrap();
    assert!(back.player.gear.plates.is_none());
    w.finish_ahead();
    let mut down = back.clone();
    down.lab_under();
    assert_eq!(down.depth, 1);
    assert!(down.player.gear.plates.is_none(), "the Bearer's coat is still sealed");
    assert_eq!(down.locker_contents().len(), 1);
    down.finish_ahead();
    assert!(back.use_locker(seal));
    assert!(back.locker_contents().is_empty() && !back.use_locker(seal));
    after(&back);
    back.finish_ahead();
}

// A new delver can gather the actual project payments on one visit, and the same cart cannot pay twice.
#[test]
fn the_road_cart_funds_either_village_project_but_not_both() {
    use gem_core::map::ThingKind;
    use gem_core::tuning::{gear::WATCH_IRON, hoist::IRON, road::WOOD};

    let mut w = World::above_with(7, Delver::ALL[0], 2);
    let at = (59.5, 56.5);
    w.lab_stand(at.0, at.1 - 1.1);
    for k in 0..420 {
        if w.player.craft.store.of(Stuff::Wood) >= WOOD { break; }
        w.step(&Input { aim: Some(std::f32::consts::FRAC_PI_2), pitch: -0.5, attack: k < 240 && k % 60 == 0, ..Default::default() });
    }
    assert!(w.player.craft.store.of(Stuff::Wood) >= WOOD);
    let look = |w: &mut World, from: (f32, f32), to: (f32, f32)| {
        w.lab_stand(from.0, from.1);
        w.player.face = (to.1 - from.1).atan2(to.0 - from.0);
    };
    let post = w.floor.things.iter().find(|t| t.kind == ThingKind::Lamppost).unwrap();
    let (to, (dx, dy)) = ((post.x, post.y), post.out());
    look(&mut w, (to.0 + dx, to.1 + dy), to);
    ask(&mut w);
    assert!(w.home.road);

    let (x, y) = w.worksite_at().expect("a cart on the cellar road");
    look(&mut w, (x, y + 1.), (x, y));
    let kits = w.player.kits;
    ask(&mut w);
    assert_eq!(w.player.kits, kits - 1);
    assert!(ask(&mut w).contains("iron is loose"));
    for _ in 0..180 {
        if w.player.craft.store.of(Stuff::Iron) == 22 { break; }
        idle(&mut w, 1);
    }
    w.finish_ahead();
    let iron = |w: &World| w.player.craft.store.of(Stuff::Iron);
    let haul = iron(&w);
    assert!(haul >= WATCH_IRON.max(IRON) && haul < WATCH_IRON + IRON, "first haul gave {haul} iron");
    let whole = w.save_exact();

    let to_hoist = |w: &mut World| {
        let handle = w.floor.things.iter().find(|t| gem_core::hoist::is_handle(t) && !t.gone).unwrap();
        let (to, (dx, dy)) = ((handle.x, handle.y), handle.out());
        look(w, (to.0 + dx * 0.9, to.1 + dy * 0.9), to);
    };
    to_hoist(&mut w);
    ask(&mut w);
    assert!(w.home.hoist.ready());
    assert_eq!(iron(&w), haul - IRON);
    w.finish_ahead();

    let mut w = World::resume(&whole).unwrap();
    let (x, y) = w.floor.fitting_stand();
    w.lab_stand(x + 1.6, y);
    w.step(&Input { bench: 25, ..Default::default() });
    before(&mut w, MobKind::Smith);
    assert!(ask(&mut w).contains("Orra"));
    assert!(ask(&mut w).contains("Quiet Watch coat"));
    assert!(w.player.gear.armour_name().is_some());
    assert_eq!(iron(&w), haul - WATCH_IRON);
    to_hoist(&mut w);
    ask(&mut w);
    assert!(!w.home.hoist.ready() && iron(&w) == haul - WATCH_IRON);
    w.finish_ahead();
}

#[test]
fn the_road_journal_keeps_real_returns_between_visits() {
    let mut record = Records::from_text("rec1");
    assert_eq!(record.road_returns, 0);
    let home = Home { road: true, ..Default::default() };
    let mut w = World::above_as(7, Delver::ALL[0], 7, home.clone(), Default::default());
    assert!(matches!(w.road_builder(), road_orders::Builder::OldCart));
    assert!(matches!(w.road_heist(), road_orders::Heist::NeedHoist));
    assert!(!record.note_road_return(0, &w));
    w.lab_under_by(1);
    let from = w.depth;
    assert!(!record.note_road_return(0, &w));
    w.lab_up();
    assert!(record.note_road_return(from, &w));
    assert!(record.came_back_by(1) && !record.came_back_by(2));
    assert!(!record.note_road_return(from, &w));
    w.finish_ahead();
    let record = Records::from_text(&record.to_text());

    let mut w = World::above_as(8, Delver::ALL[1], 7, home, Default::default());
    let mut other = Records::default();
    w.lab_under_by(2);
    let from = w.depth;
    w.lab_up();
    assert!(other.note_road_return(from, &w));
    let joined = merge::records(&Records::default(), &record, &other);
    assert!(!joined.came_back_by(0) && joined.came_back_by(1) && joined.came_back_by(2));
    w.finish_ahead();
}

#[test]
fn the_funded_yard_stays_through_fresh_dungeon_visits() {
    let home = Home { road: true, ..Default::default() };
    let mut w = World::above_as(7, Delver::ALL[0], 7, home, Default::default());
    let cart = w.worksite_at().expect("the funded road has a salvage cart");
    let i = w.floor.things.iter().find(|t| (t.x, t.y) == cart).unwrap().id;
    w.lab_break(i);
    assert!(w.floor.things[i].gone);

    w.lab_under();
    let first = w.floor.seed;
    assert!(!w.ways.stays);
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    w.lab_up();
    assert!(w.floor.things[i].gone, "the same cart is still dismantled");
    w.lab_under();
    assert_ne!(w.floor.seed, first, "another descent draws another dungeon");
    w.lab_up();
    assert!(w.floor.things[i].gone, "there is no new cart to farm");
    w.finish_ahead();
}

#[test]
fn orra_takes_real_oil_once_for_the_existing_fitted_coat() {
    use gem_core::locker::Locker;
    use gem_core::tuning::gear::{WATCH_BATH_OIL, WATCH_IRON};
    let mut w = World::above_as(7, Delver::ALL[0], 7, Home { road: true, ..Default::default() }, Default::default());
    let (x, y) = w.floor.fitting_stand();
    w.lab_stand(x + 1.6, y);
    w.step(&Input { bench: 25, ..Default::default() });
    assert!(w.player.gear.plates.is_some(), "Marek offers the Bearer's Watch coat");
    before(&mut w, MobKind::Smith);
    ask(&mut w);
    let oil = w.player.oil;
    ask(&mut w);
    assert_eq!(w.player.oil, oil, "Orra will not temper a field coat");
    w.lab_store(Stuff::Iron, WATCH_IRON);
    assert!(ask(&mut w).contains("fits the Quiet Watch"), "{}", w.notice);
    w.player.oil = WATCH_BATH_OIL - 1.;
    ask(&mut w);
    assert_eq!(w.player.oil, WATCH_BATH_OIL - 1.);
    assert_eq!(w.player.gear.armour_name(), Some("Quiet Watch coat"));
    w.player.oil = WATCH_BATH_OIL * 2.;
    w.player.gear.fuel = Stuff::Tallow;
    ask(&mut w);
    assert_eq!(w.player.oil, WATCH_BATH_OIL * 2., "the bath takes lamp oil");
    w.player.gear.fuel = Stuff::Oil;
    let (mass, noise, coverage, gems) = (w.player.gear.plate_mass(), w.player.gear.loud(), w.player.gear.armour(), w.player.gems);
    assert!(ask(&mut w).contains("oil-tempers the iron"), "{}", w.notice);
    let label = Some("Oil-tempered Quiet Watch");
    assert_eq!(w.player.gear.armour_name(), label);
    assert_eq!((w.player.gear.plate_mass(), w.player.gear.loud(), w.player.gear.armour(), w.player.gems), (mass, noise, coverage, gems));
    assert_eq!(w.player.oil, WATCH_BATH_OIL);
    ask(&mut w);
    assert_eq!(w.player.oil, WATCH_BATH_OIL, "the same plates cannot be treated twice");

    w.finish_ahead();
    for save in [w.checkpoint_now(), w.save_exact()] {
        let back = World::resume(&save).expect("the bath and oil are in the same record");
        assert_eq!(back.player.gear.armour_name(), label);
        assert_eq!((back.player.gear.plate_mass(), back.player.gear.loud(), back.player.gear.armour(), back.player.oil), (mass, noise, coverage, WATCH_BATH_OIL));
    }
    w.phase = Phase::Won;
    w.return_to_locker();
    w.phase = Phase::Play;
    assert!(w.use_locker(Locker::Plates));
    let (seal, name) = w.locker_contents().into_iter().next().unwrap();
    assert_eq!(Some(name.as_str()), label);
    assert!(w.player.gear.plates.is_none());
    let mut back = World::resume(&w.save_exact()).unwrap();
    assert!(back.use_locker(seal) && !back.use_locker(seal));
    assert_eq!(back.player.gear.armour_name(), label);
    assert_eq!((back.player.gear.plate_mass(), back.player.gear.loud(), back.player.gear.armour()), (mass, noise, coverage));
    back.audit().unwrap();
    back.finish_ahead();
}

#[test]
fn orra_treats_the_other_fits_and_signs_the_same_coat() {
    use gem_core::locker::Locker;
    use gem_core::tuning::gear::{COAT_SIGNING, KILN_TILES, MIRROR_SPARES, QUILT_TOGGLES, REED_SPLINTS};
    for (row, stuff, takes, worked, signed) in [
        (60, Stuff::Wood, QUILT_TOGGLES, "Buttoned Quilted jack", "Signed Quilted jack"),
        (62, Stuff::Bone, REED_SPLINTS, "Lashed Reed mantle", "Signed Reed mantle"),
        (63, Stuff::Stone, KILN_TILES, "Seated Kiln apron", "Signed Kiln apron"),
        (64, Stuff::Lightstone, MIRROR_SPARES, "Water-tempered Mirror harness", "Signed Mirror harness"),
    ] {
        let mut w = World::above_as(7, Delver::ALL[0], 7, Home { road: true, ..Default::default() }, Default::default());
        w.lab_store(stuff, takes - 1);
        let anvil = w.floor.things.iter().find(|t| t.kind == ThingKind::Anvil).unwrap();
        let (x, y) = (anvil.x, anvil.y);
        assert!((0..8).any(|i| {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let (px, py) = (x + a.cos() * 1.15, y + a.sin() * 1.15);
            let k = w.floor.idx(px, py);
            if !w.floor.tiles[k].open() || w.floor.flags[k] & SOLID != 0 { return false; }
            w.lab_stand(px, py);
            w.player.face = (y - py).atan2(x - px);
            w.bench().is_some()
        }), "there is a place to use the yard anvil");
        w.player.gems = 2 + COAT_SIGNING - 1;
        w.step(&Input { aim: Some(w.player.face), bench: row, ..Default::default() });
        assert!(w.player.gear.plates.is_some(), "the {worked} starts as a coat bought at the anvil");
        let (mass, coverage) = (w.player.gear.plate_mass(), w.player.gear.armour());
        assert_eq!(w.player.gems, COAT_SIGNING - 1);
        before(&mut w, MobKind::Smith);
        ask(&mut w);
        ask(&mut w);
        assert_eq!(w.player.craft.store.of(stuff), takes - 1);
        assert_eq!(w.player.gear.armour_name(), None);
        w.lab_store(stuff, 2);
        assert!(ask(&mut w).contains(worked), "{}", w.notice);
        assert_eq!(w.player.craft.store.of(stuff), 1);
        assert_eq!(w.player.gear.armour_name(), Some(worked));
        ask(&mut w);
        assert_eq!(w.player.gear.armour_name(), Some(worked));
        assert_eq!(w.player.gems, COAT_SIGNING - 1);
        w.player.gems += 1;
        assert!(ask(&mut w).contains(signed), "{}", w.notice);
        ask(&mut w);
        assert_eq!(w.player.gems, 0);
        assert_eq!(w.player.craft.store.of(stuff), 1);
        assert_eq!((w.player.gear.plate_mass(), w.player.gear.armour()), (mass, coverage));

        w.finish_ahead();
        for save in [w.checkpoint_now(), w.save_exact()] {
            let back = World::resume(&save).expect("the seal and its payment are in the same record");
            assert_eq!(back.player.gear.armour_name(), Some(signed));
            assert_eq!((back.player.gear.plate_mass(), back.player.gear.armour(), back.player.gems), (mass, coverage, 0));
            assert_eq!(back.player.craft.store.of(stuff), 1);
        }
        w.phase = Phase::Won;
        w.return_to_locker();
        w.phase = Phase::Play;
        assert!(w.use_locker(Locker::Plates));
        let (seal, name) = w.locker_contents().into_iter().next().unwrap();
        assert_eq!(name, signed);
        let mut back = World::resume(&w.save_exact()).unwrap();
        assert!(back.use_locker(seal) && !back.use_locker(seal));
        assert_eq!(back.player.gear.armour_name(), Some(signed));
        back.audit().unwrap();
        back.finish_ahead();
    }
}
