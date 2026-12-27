//! The room with slag behind its rock: played as a player would, over several floors.

use gem_core::made::Made;
use gem_core::map::*;
use gem_core::tuning::caldera as own;
use gem_core::*;
use gem_matter::{Stuff, bank};

const SEEDS: u32 = 400;
fn generated(seed: u32) -> impl Iterator<Item = Floor> {
    (1..=tuning::FLOORS).map(move |d| Floor::generate(seed.wrapping_mul(0x9e37_79b1), d, Options::default()))
        .filter(|f| f.made.iter().any(|m| m.what == Made::Caldera))
}
/// Retain the seed and depth, not hundreds of generated floors. The route and dormancy checks use their original prefixes.
fn floors(n: usize) -> impl Iterator<Item = Floor> {
    gem_asked::seeds(SEEDS).flat_map(generated).take(n)
}
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(&Input { aim: Some(0.), ..Default::default() }); } w.audit().unwrap(); }
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
fn all(w: &World, k: ThingKind) -> Vec<usize> { (0..w.floor.things.len()).filter(|&i| w.floor.things[i].kind == k && !w.floor.things[i].gone).collect() }
fn at(w: &World, i: usize) -> (f32, f32) { (w.floor.things[i].x, w.floor.things[i].y) }
/// In this room: a floor may have a smithy as well.
fn deep(w: &World, s: Stuff) -> f32 { let r = w.floor.made.iter().find(|m| m.what == Made::Caldera).unwrap().room as i32; w.pools.cells.iter().filter(|c| c.stuff == s && { let (x, y) = w.pools.spot(c.at); w.floor.room_of(x, y) == r }).map(|c| c.deep).sum() }
/// A few of them, with nobody else in, a moment after coming in, when things can hurt.
fn rooms() -> impl Iterator<Item = World> { gem_asked::seeds(6).map(|s| { let mut w = World::lab_room(s * 31, Made::Caldera); w.mobs.clear(); wait(&mut w, 1.6); w.events.clear(); w }) }
/// Steps on for so long or until it is so, and says what happened and when. Whoever plays is not to die of it.
fn watch(w: &mut World, s: f32, mut done: impl FnMut(&World) -> bool) -> Vec<(f32, Event)> {
    let mut seen = vec![];
    for _ in 0..(s * 60.) as u32 {
        w.events.clear();
        w.player.lives = w.player.lives.max(3);
        w.step(&Input { aim: Some(0.), ..Default::default() });
        seen.extend(w.events.iter().map(|e| (w.time, e.clone())));
        if done(w) { break; }
    }
    seen
}
/// Water in the throat of the first vent.
fn stop(w: &mut World) -> usize { let v = all(w, ThingKind::Vent)[0]; let (x, y) = at(w, v); for _ in 0..3 { w.lab_pour(Stuff::Water, x, y); } v }
/// The rock goes, and what comes out of it has gone hard.
fn open(w: &mut World) { let (x, y) = at(w, all(w, ThingKind::Bulge)[0]); w.lab_bomb(x, y); watch(w, 25., |w| w.caldera.open && deep(w, Stuff::Slag) == 0.); assert_eq!(deep(w, Stuff::Slag), 0.); }

#[test]
fn it_is_common_enough() {
    if !gem_asked::all("frequency of Calderas over 400 seeds at every depth") { return; }
    let n: usize = gem_asked::map(0..SEEDS, |seed| generated(seed).count()).into_iter().sum();
    println!("{n} of {} floors", SEEDS * tuning::FLOORS);
    assert!(n >= 40, "{n}");
}

/// Each in its turn, always with the same warning, and off the doorsteps.
#[test]
fn the_vents_warn_and_then_blow_in_turns() {
    for mut w in rooms() {
        let vents: Vec<_> = all(&w, ThingKind::Vent).into_iter().map(|i| at(&w, i)).collect();
        assert_eq!(vents.len(), own::VENTS);
        for v in &vents { for d in &w.floor.doors { let c = d.center(); assert!((c.0 - v.0).hypot(c.1 - v.1) > 1.5); } }
        let seen = watch(&mut w, 40., |_| false);
        let jets: Vec<_> = seen.iter().filter(|e| e.1.kind == Ev::Jet).collect();
        assert!(jets.len() >= 8, "{}", jets.len());
        for j in &jets[1..] { assert!(seen.iter().any(|e| e.1.kind == Ev::Rumble && (e.1.x, e.1.y) == (j.1.x, j.1.y) && (j.0 - e.0 - own::WARNS).abs() < 0.05), "no warning"); }
        let every = own::RESTS + own::WARNS + own::BLOWS;
        for p in jets.windows(2) { assert!((p[0].1.x, p[0].1.y) != (p[1].1.x, p[1].1.y) && (p[1].0 - p[0].0 - every).abs() < 0.1, "out of turn"); }
    }
}

#[test]
fn a_jet_hurts_whoever_is_on_it_and_nobody_beside_it() {
    for mut w in rooms() {
        let v = all(&w, ThingKind::Vent)[0];
        let (x, y) = at(&w, v);
        let warned = |w: &World| w.floor.things[v].state == 1;
        watch(&mut w, 20., warned);
        stand(&mut w, x, y);
        let had = w.player.lives;
        wait(&mut w, own::WARNS * 0.8);
        assert_eq!(w.player.lives, had, "it bites before it blows");
        wait(&mut w, own::BLOWS);
        assert_eq!(w.player.lives, had - 1);
        assert!((w.player.x - x).hypot(w.player.y - y) > own::WIDE * 0.9, "it threw nobody");
        // The next time, a step to the side is enough.
        watch(&mut w, 20., |w| w.floor.things[v].state == 0);
        watch(&mut w, 20., warned);
        let (sx, sy) = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().map(|d| (x + d.0, y + d.1)).find(|p| w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0 && w.floor.room_of(p.0, p.1) == w.floor.room_of(x, y)).unwrap();
        stand(&mut w, sx, sy);
        let had = w.player.lives;
        wait(&mut w, own::WARNS + own::BLOWS);
        assert_eq!(w.player.lives, had, "it reaches too far");
        // And one who sleeps on it.
        let id = w.lab_guard(x, y, false);
        let hp = w.mobs.iter().find(|m| m.id == id).unwrap().hp;
        watch(&mut w, 20., |w| w.floor.things[v].state == 2);
        wait(&mut w, 0.3);
        assert!(w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp), "it lets a creature be");
    }
}

/// Left alone it breathes for ever: walking through never brings it down.
#[test]
fn left_alone_the_rock_holds() {
    for mut w in rooms().take(3) {
        let mut most = 0f32;
        watch(&mut w, 240., |w| { most = most.max(w.caldera.press); false });
        assert!(!w.caldera.open && most < own::HARD, "{most}");
        // Other rooms have pools of their own.
        let n = w.pools.cells.iter().filter(|c| bank::sears(c.stuff)).count();
        assert!(w.fires.is_empty() && n < 100, "{n} cells of slag");
    }
}

#[test]
fn nothing_happens_in_one_that_nobody_has_seen() {
    for f in floors(12) {
        let r = f.made.iter().find(|m| m.what == Made::Caldera).unwrap().room;
        let mut w = World::lab_on(f);
        if w.floor.rooms[r].visited { continue; }
        w.mobs.clear();
        let (press, slag) = (w.caldera.press, deep(&w, Stuff::Slag));
        let seen = watch(&mut w, 20., |_| false);
        assert!(!w.floor.rooms[r].visited && w.caldera.press == press && deep(&w, Stuff::Slag) == slag);
        assert!(seen.iter().all(|e| !matches!(e.1.kind, Ev::Jet | Ev::Rumble | Ev::Breach)));
    }
}

/// Water in one of them: the pressure climbs, the rock says so for as long as it takes to get out of the way, and goes; and then
/// there is nothing left to breathe.
#[test]
fn a_vent_that_is_stopped_brings_the_rock_down_and_that_silences_them_all() {
    for mut w in rooms() {
        let v = stop(&mut w);
        wait(&mut w, 0.5);
        assert_eq!(w.floor.things[v].state, 3, "water does not stop it");
        let press = w.caldera.press;
        let seen = watch(&mut w, 60., |w| w.caldera.open);
        assert!(w.caldera.open, "it held at {} from {press}", w.caldera.press);
        let b = all(&w, ThingKind::Bulge);
        assert!(b.is_empty());
        let gone = seen.iter().find(|e| e.1.kind == Ev::Breach).unwrap().0;
        assert!(seen.iter().any(|e| e.1.kind == Ev::Rumble && (gone - e.0 - own::GIVES).abs() < 0.1), "no warning");
        let after = watch(&mut w, 30., |_| false);
        assert!(after.iter().all(|e| !matches!(e.1.kind, Ev::Jet | Ev::Rumble)), "they still breathe");
    }
}

/// With a bare blade, from in front of it: and there is time to get out of the way.
#[test]
fn a_blade_brings_it_down() {
    for mut w in rooms() {
        let i = all(&w, ThingKind::Bulge)[0];
        let ((x, y), o) = (at(&w, i), w.floor.things[i].out());
        let mut blows = 0;
        while !w.floor.things[i].gone && w.caldera.press < 1. && blows < 40 {
            // Not in what it weeps: to the side of that.
            stand(&mut w, x + o.0 * 0.3 + o.1 * 1.1, y + o.1 * 0.3 + o.0 * 1.1);
            w.player.lives = 3;
            w.player.ready_at = 0.;
            let aim = Some((y - w.player.y).atan2(x - w.player.x));
            w.step(&Input { attack: true, aim, ..Default::default() });
            for _ in 0..30 { w.step(&Input { aim, ..Default::default() }); }
            blows += 1;
        }
        println!("{blows} blows");
        assert!((3..=16).contains(&blows), "{blows}");
        watch(&mut w, 8., |w| w.caldera.open);
        assert!(w.caldera.open);
    }
}

/// Wherever it is, and with every tile its slag ever burned a wall: from every door to every other, and to all that is worth having.
#[test]
fn every_way_stays_open_while_it_runs_and_the_crust_bears_a_foot() {
    for f in floors(40) { passage(f); }
}

/// A flying piece of the shell used to spill slag one cell past the left bank 4.73 seconds after entering this room.
#[test]
fn the_banks_hold_when_a_stream_fills_its_tile() {
    passage(Floor::generate(2_471_588_027, 3, Options::default()));
}

fn passage(f: Floor) {
    let mut most = 0;
    let r = f.made.iter().find(|m| m.what == Made::Caldera).unwrap().room;
    let what = format!("seed {} depth {} room {r}", f.seed, f.depth);
    let mut w = World::lab_on(f);
    w.mobs.clear();
    let c = w.floor.rooms[r].clone();
    w.floor.rooms[r].visited = true;
    let b = all(&w, ThingKind::Bulge).into_iter().find(|&i| w.floor.things[i].room == r).unwrap();
    let foot = reach(&w, b);
    // By itself, with somebody out of the way in there: a bomb would light things of its own.
    let (bx, by) = at(&w, b);
    let vents = all(&w, ThingKind::Vent);
    let i = (0..w.floor.tiles.len()).filter(|&i| w.floor.room_at[i] == r as i16 && w.floor.flags[i] & SOLID == 0 && w.floor.tiles[i] == Tile::Floor).map(|i| ((i as i32 % w.floor.w), (i as i32 / w.floor.w))).filter(|p| !foot.contains(p) && vents.iter().all(|&v| { let (a, b) = at(&w, v); (a - p.0 as f32 - 0.5).hypot(b - p.1 as f32 - 0.5) > 1.2 })).max_by_key(|p| ((p.0 as f32 - bx).hypot(p.1 as f32 - by) * 10.) as i32).unwrap();
    stand(&mut w, i.0 as f32 + 0.5, i.1 as f32 + 0.5);
    w.caldera.press = 1.;
    let mut bad = vec![false; w.floor.tiles.len()];
    watch(&mut w, 25., |w| {
        most = most.max(w.pools.cells.iter().filter(|c| { let p = w.pools.spot(c.at); w.floor.room_of(p.0, p.1) == r as i32 }).count());
        for c in w.pools.cells.iter().filter(|c| bank::sears(c.stuff)) {
            let (x, y) = w.pools.spot(c.at);
            if w.floor.room_of(x, y) != r as i32 && w.floor.made_of(w.floor.room_of(x, y).max(0) as usize).is_some_and(|m| m == Made::Smithy) { continue; }
            assert!(w.floor.room_of(x, y) == r as i32 && foot.contains(&(x as i32, y as i32)), "{:?} at {x} {y}, further than it was laid out for; {what}", c.stuff);
            bad[w.floor.idx(x, y)] = true;
        }
        w.caldera.open && deep(w, Stuff::Slag) == 0.
    });
    assert!(w.caldera.open && bad.iter().filter(|b| **b).count() >= 4, "nothing came; {what} {c:?}");
    assert!(w.fires.iter().all(|t| w.floor.room_at[w.floor.idx(t.x as f32, t.y as f32)] != r as i16), "it set the room alight; {what} {:?}", w.fires.iter().map(|t| (t.x, t.y, w.floor.things.iter().filter(|o| (o.x as i32, o.y as i32) == (t.x, t.y)).map(|o| o.kind).collect::<Vec<_>>())).collect::<Vec<_>>());
    let f = &w.floor;
    let clear = |i: usize| f.room_at[i] == r as i16 && f.flags[i] & SOLID == 0 && !bad[i] && f.tiles[i] != Tile::Water && !f.things.iter().any(|t| t.kind == ThingKind::Vent && t.on && !t.gone && f.idx(t.x, t.y) == i);
    let ways: Vec<usize> = f.doors.iter().filter(|d| d.kind != DoorKind::Crack).filter_map(|d| { let (x, y) = d.center(); [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().map(|(a, b)| f.idx(x + a, y + b)).find(|&i| clear(i)) }).collect();
    let (mut seen, mut q) = (vec![false; f.tiles.len()], vec![ways[0]]);
    seen[ways[0]] = true;
    while let Some(i) = q.pop() { for d in [1, -1, f.w, -f.w] { let n = (i as i32 + d) as usize; if n < seen.len() && !seen[n] && clear(n) { seen[n] = true; q.push(n); } } }
    assert!(ways.iter().all(|&i| seen[i]), "a door cut off; {what}");
    for t in f.things.iter().filter(|t| t.room == r && matches!(t.kind, ThingKind::Gem | ThingKind::Key | ThingKind::Chest)) {
        let i = f.idx(t.x, t.y) as i32;
        assert!([0, 1, -1, f.w, -f.w].iter().any(|d| seen[(i + d) as usize]), "{:?} out of reach; {what}", t.kind);
    }
    // And over the crust, which costs nothing.
    assert!(deep(&w, Stuff::Clinker) > 1., "no crust; {what}");
    let crust: Vec<(f32, f32)> = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Clinker).map(|c| w.pools.spot(c.at)).collect();
    let had = w.player.lives;
    for p in crust.iter().step_by(9) { stand(&mut w, p.0, p.1); wait(&mut w, 0.2); }
    assert_eq!(w.player.lives, had, "{what}");
    println!("{most} cells at most");
    assert!(most < 400, "{most}");
    for s in [Stuff::Slag, Stuff::Clinker] {
        let (is, owed) = (w.pools.all_of(s), w.pools.owed(s));
        assert!((is - owed).abs() < 0.02 + owed.abs() * 0.001, "{s:?}: {is} there, {owed} in the books; {what}");
    }
}
fn reach(w: &World, i: usize) -> Vec<(i32, i32)> { gem_core::caldera::reach_of(&w.floor.things[i]).collect() }

/// Nobody has to stand by a vent to stop it: the tub that stands next to one will do, from across the room.
#[test]
fn a_tub_broken_beside_a_vent_stops_it() {
    let (mut n, mut did) = (0, 0);
    for mut w in rooms() {
        n += 1;
        let near = |w: &World, t: usize| all(w, ThingKind::Vent).into_iter().any(|v| { let (a, b) = (at(w, v), at(w, t)); (a.0 - b.0).hypot(a.1 - b.1) < 1.1 });
        let t = all(&w, ThingKind::Tub).into_iter().find(|&t| near(&w, t)).expect("a tub beside a vent");
        let (x, y) = at(&w, t);
        w.lab_bomb(x, y);
        w.caldera.press = 0.3;
        watch(&mut w, 6., |_| false);
        did += (all(&w, ThingKind::Vent).iter().any(|&v| w.floor.things[v].state == 3) || w.caldera.open) as u32;
    }
    assert!(did == n, "{did} of {n}");
}

fn bites(w: &World) -> f32 { let g = &w.player.gear; g.bound.hone(w.player.weapon).map_or(g.keen(w.player.weapon), |h| h.bite) }
fn glazed(w: &World) -> bool { w.player.gear.bound.edges[w.player.weapon as usize].is_some_and(|e| e.stuff == Stuff::Fireglass) }
/// Water on what it weeps: a crust to walk on and a splinter of glass, that goes on the blade, cuts deeper than iron, and is gone.
#[test]
fn water_on_the_slag_makes_a_crust_and_glass_and_the_glass_wears_off() {
    for mut w in rooms() {
        let b = all(&w, ThingKind::Bulge)[0];
        let ((x, y), o) = (at(&w, b), w.floor.things[b].out());
        let l = (x + o.0, y + o.1);
        assert!(deep(&w, Stuff::Slag) > 2.);
        for _ in 0..18 { w.lab_pour(Stuff::Water, l.0, l.1); }
        wait(&mut w, 1.);
        assert!(deep(&w, Stuff::Clinker) > 1. && all(&w, ThingKind::Shard).len() <= own::GLASS_AT.len());
        assert_eq!(deep(&w, Stuff::Slag), 0., "it weeps on through the crust");
        let glass = all(&w, ThingKind::Shard)[0];
        let (had, iron) = (w.player.lives, bites(&w));
        let g = at(&w, glass);
        stand(&mut w, g.0, g.1);
        wait(&mut w, 0.5);
        assert_eq!(w.player.lives, had, "the crust burns");
        assert!(w.floor.things[glass].gone && glazed(&w));
        assert!(bites(&w) > iron * 1.3);
        // On something that does not mind.
        let mut blows = 0;
        let (px, py) = (w.player.x, w.player.y);
        let dull = w.player.gear.keen(w.player.weapon);
        while glazed(&w) && blows < 60 {
            w.mobs.clear();
            let id = w.lab_guard(px + 0.9, py, false);
            stand(&mut w, px, py);
            w.player.lives = 3;
            w.player.ready_at = 0.;
            w.step(&Input { attack: true, aim: Some(0.), ..Default::default() });
            for _ in 0..30 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
            assert!(w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < 99));
            if glazed(&w) { assert_eq!(w.player.gear.keen(w.player.weapon), dull, "the iron wears under the glass"); }
            blows += 1;
        }
        assert!((4..=30).contains(&blows), "{blows}");
        assert_eq!(bites(&w), w.player.gear.keen(w.player.weapon));
    }
}

/// Water on what has come out: the way over it is there at once.
#[test]
fn the_breach_can_be_put_out() {
    for mut w in rooms().take(3) {
        let b = all(&w, ThingKind::Bulge)[0];
        let ((x, y), o) = (at(&w, b), w.floor.things[b].out());
        w.lab_bomb(x, y);
        watch(&mut w, 8., |w| w.caldera.open);
        wait(&mut w, own::RUNS_FOR + 0.5);
        assert!(deep(&w, Stuff::Slag) > 10., "{}", deep(&w, Stuff::Slag));
        for k in 0..40 { let d = 0.7 + (k % 8) as f32 * 0.4; w.lab_pour(Stuff::Water, x + o.0 * d, y + o.1 * d); }
        for d in [1., 2.] { let p = w.pools.at(x + o.0 * d, y + o.1 * d); assert!(p.is_none_or(|p| !bank::sears(p.0)), "{p:?}"); }
    }
}

/// It has let go of its slag, and nothing of the room can go wrong any more: a minute later it is a room with a crust in it.
#[test]
fn it_ends() {
    let mut w = rooms().next().unwrap();
    open(&mut w);
    // Rubble from the bomb now shares the pool storage and keeps settling after the crust forms.
    let pools = |w: &World| w.pools.cells.iter().filter(|c| bank::rests(c.stuff).is_none()).count();
    let had = pools(&w);
    let crust = deep(&w, Stuff::Clinker);
    watch(&mut w, 60., |_| false);
    assert_eq!(deep(&w, Stuff::Slag), 0.);
    let left = deep(&w, Stuff::Clinker);
    assert!(left > 0. && left <= crust);
    assert!((w.pools.all_of(Stuff::Clinker) - w.pools.owed(Stuff::Clinker)).abs() < 0.02);
    assert!(pools(&w) <= had && w.caldera.press == 0. && w.fires.is_empty());
}

#[test]
fn the_next_jet_survives_a_save() {
    let mut w = rooms().next().unwrap();
    let seen = watch(&mut w, 10., |w| w.events.iter().any(|e| e.kind == Ev::Rumble));
    assert!(seen.iter().any(|e| e.1.kind == Ev::Rumble));
    let mut back = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    let jet = |w: &mut World| watch(w, 3., |w| w.events.iter().any(|e| e.kind == Ev::Jet)).into_iter().find(|e| e.1.kind == Ev::Jet).map(|(time, e)| (time, e.x, e.y)).unwrap();
    assert_eq!(jet(&mut w), jet(&mut back));
    assert_eq!(w.caldera.press, back.caldera.press);
}
