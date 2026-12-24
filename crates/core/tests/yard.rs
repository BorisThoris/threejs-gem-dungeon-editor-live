//! Whole runs that begin in the yard, through the same inputs a person has: out of it by each way, down, up again, down a second
//! time, and then the bot plays that dungeon to its end.

use gem_core::bot::Bot;
use gem_core::land::*;
use gem_core::map::*;
use gem_core::tuning::DT;
use gem_core::ways::{DEEP, UP};
use gem_core::*;

fn step(w: &mut World, i: &Input) {
    w.step(i);
    w.events.clear();
    let p = &w.player;
    assert!(w.floor.tile(p.x, p.y).open(), "seed {} floor {}: inside a wall at {},{}", w.seed, w.depth, p.x, p.y);
    if (w.time / DT) as u32 % 200 == 0 { if let Err(e) = w.audit() { panic!("seed {} floor {}: {e}", w.seed, w.depth); } }
}
/// Walks there, tile by tile. False if it takes too long, or something puts an end to it.
fn walk(w: &mut World, to: (f32, f32), near: f32) -> bool {
    let (depth, mut far) = (w.depth, w.floor.steps(to));
    for n in 0..(120. / DT) as u32 {
        let (x, y) = (w.player.x, w.player.y);
        if (x - to.0).hypot(y - to.1) < near { return true; }
        if w.depth != depth || matches!(w.phase, Phase::Won | Phase::Lost) { return false; }
        if n % 60 == 59 { far = w.floor.steps(to); }
        let (tx, ty) = (x as i32, y as i32);
        let at = |x: i32, y: i32| far[(y * w.floor.w + x) as usize];
        let next = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| (tx + d.0, ty + d.1)).into_iter()
            // As near as the other one, and up a bank that nobody climbs, is no way.
            .filter(|t| !w.floor.tall || w.floor.feet(w.floor.idx(x, y), (t.1 * w.floor.w + t.0) as usize) == heights::Go::Walk)
            .min_by_key(|t| at(t.0, t.1)).filter(|t| at(t.0, t.1) < at(tx, ty));
        let aim = next.map_or(to, |t| (t.0 as f32 + 0.5, t.1 as f32 + 0.5));
        let a = (aim.1 - y).atan2(aim.0 - x);
        step(w, &Input { mx: a.cos(), my: a.sin(), aim: Some(a), ..Default::default() });
    }
    false
}
/// To the stair with this number, and by it.
fn take(w: &mut World, n: i32) -> Result<(), String> {
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == n).ok_or(format!("no stair {n}"))?.clone();
    let (o, depth) = (t.out(), w.depth);
    if !walk(w, (t.x + o.0 * 1.2, t.y + o.1 * 1.2), 0.4) { return Err(format!("cannot walk to stair {n} on {depth}, stands at {:.1},{:.1} {:?} {}", w.player.x, w.player.y, w.phase, w.ended_by)); }
    let aim = Some((t.y - w.player.y).atan2(t.x - w.player.x));
    for k in 0..240 { step(w, &Input { aim, use_: k % 6 == 3, ..Default::default() }); if w.depth != depth { return Ok(()); } }
    Err(format!("stair {n} on {depth} does nothing: {:?}", w.prompt))
}
/// Breaks out of the yard with the blade one starts with.
fn out(w: &mut World, way: usize) -> Result<(), String> {
    let (from, at) = [((48.5, 49.5), (CRACKED[0].0 as f32 + 0.5, CRACKED[0].1 as f32 + 0.5)), ((60.5, 56.4), STACKED[0]), ((63.4, 52.5), STATUE)][way];
    if !walk(w, from, 0.3) { return Err(format!("cannot walk to way out {way}")); }
    let (aim, i) = (Some((at.1 - w.player.y).atan2(at.0 - w.player.x)), w.floor.idx(at.0, at.1));
    for k in 0..60 * 60 {
        if w.floor.flags[i] & SOLID == 0 { return Ok(()); }
        step(w, &Input { attack: k % 10 == 0, aim, pitch: -0.25, ..Default::default() });
    }
    Err(format!("way out {way} holds"))
}

#[test]
fn whole_runs_from_the_yard() { whole_runs(54, false); }

/// The same on floors that stay as they are left: whoever goes up and down again is on the same run, and on the same floor if it is as deep.
#[test]
fn whole_runs_on_floors_that_stay() { whole_runs(54, true); }

fn whole_runs(runs: u32, stays: bool) {
    let threads: Vec<_> = (0..4).map(|t| std::thread::spawn(move || (0..runs).filter(|s| s % 4 == t).map(|s| {
        let (way, first, second) = (s as usize % 3, s as usize / 3 % 3, s as usize / 9 % 3);
        let mut w = World::above(s * 7919 + 5, Delver::ALL[s as usize % Delver::ALL.len()]);
        let mut go = || -> Result<f32, String> {
            out(&mut w, way)?;
            w.set_stays(stays);
            take(&mut w, first as i32)?;
            let seed = w.seed;
            if w.depth != DEEP[first] { return Err("came out on another floor".into()); }
            take(&mut w, UP + first as i32)?;
            if !w.is_above() { return Err("went up and is not above".into()); }
            take(&mut w, second as i32)?;
            assert_eq!(w.seed == seed, stays, "seed {seed}");
            Ok(w.time)
        };
        let above = go().unwrap_or_else(|e| panic!("run {s}, out by {way}, down by {first} and then {second}: {e}"));
        assert!(w.ways.open >> way & 1 == 1 && w.ways.dives == 2);
        let mut bot = Bot::new(s % 2 == 0);
        for _ in 0..(25. * 60. / DT) as u32 {
            match w.phase { Phase::Crossroads => w.climb_out(), Phase::Won | Phase::Lost => break, _ => {} }
            let i = bot.play(&w);
            step(&mut w, &i);
        }
        println!("{s:>2} out by {way}, down by {first} and {second}, {above:.0} s before that: {:?} depth {} gems {}/{} {:.0} s {}", w.phase, w.depth, w.player.gems, w.toll, w.stats.seconds, w.ended_by);
        (second, w.phase == Phase::Won, w.phase == Phase::Lost)
    }).collect::<Vec<_>>())).collect();
    let all: Vec<_> = threads.into_iter().flat_map(|t| t.join().unwrap()).collect();
    for by in 0..WAYS.len() { println!("down by {by}: {} of {} got out", all.iter().filter(|r| r.0 == by && r.1).count(), all.iter().filter(|r| r.0 == by).count()); }
    assert!(all.iter().all(|r| r.1 || r.2), "a run neither won nor lost");
    assert!(all.iter().filter(|r| r.1).count() * 10 >= all.len() * 3, "too few got out");
}

/// What the yard costs somebody who does not care for it: from the first moment until floor one can be played.
#[test]
fn the_yard_costs_a_few_seconds() {
    let until = |mut w: World| { let mut k = 0; while w.depth != 1 || w.phase != Phase::Play {
        let ok = w.prompt.as_ref().is_some_and(|p| p.ok);
        step(&mut w, &Input { my: -1., aim: Some(-std::f32::consts::FRAC_PI_2), use_: ok && k % 6 == 0, ..Default::default() });
        k += 1;
        assert!(k < 60 * 60, "never got down");
    } k as f32 * DT };
    let (with, without) = (until(World::above(7, Delver::ALL[0])), until(World::new(7, Delver::ALL[0])));
    println!("floor one can be played after {with:.1} s from the yard, {without:.1} s without it");
    assert!(with - without < 6.);
}
