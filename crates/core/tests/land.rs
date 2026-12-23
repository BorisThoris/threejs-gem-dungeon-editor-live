//! The place above: that it can be walked, that the yard looks shut and is not, and that every way down goes down.

use gem_core::land::*;
use gem_core::map::*;
use gem_core::tuning::DT;
use gem_core::*;

fn id(f: &Floor, p: (f32, f32)) -> usize { f.idx(p.0, p.1) }
/// Everywhere feet can go from the start, with these things and walls out of the way.
fn walked(f: &Floor, without: &[(f32, f32)]) -> Vec<u16> {
    let mut f = f.clone();
    for p in without { let i = id(&f, *p); f.flags[i] = 0; f.tiles[i] = Tile::Floor; }
    f.steps(f.start)
}
fn stones() -> Vec<(f32, f32)> { CRACKED.iter().map(|c| (c.0 as f32 + 0.5, c.1 as f32 + 0.5)).collect() }

#[test]
fn the_ground_is_ground() {
    let f = Floor::land(LAND);
    let w = f.w as usize;
    for i in 0..f.tiles.len() {
        assert!((LOWEST..=HIGHEST).contains(&f.ground[i]), "{} at {},{}", f.ground[i], i % w, i / w);
        if f.tiles[i] == Tile::Wall { assert!(f.ceil[i] <= HIGHEST + 0.001 && f.ceil[i] >= f.ground[i]); }
        if !f.tiles[i].open() { continue; }
        assert!(f.ceil[i] >= SKY || f.ceil[i] - f.ground[i] > 2. && f.over[i] > f.ceil[i], "no roof over {},{}", i % w, i / w);
        for j in [i + 1, i + w] {
            if f.tiles[j].open() { assert!((f.ground[i] - f.ground[j]).abs() <= SLOPE + 0.002, "steep at {},{}", i % w, i / w); }
            if f.tiles[i] == Tile::Water && f.tiles[j] == Tile::Water { assert_eq!(f.ground[i], f.ground[j]); }
        }
    }
    for r in &f.rooms { assert!(r.w > 0, "{} is nowhere", r.name); }
}

#[test]
fn the_yard_is_shut_and_has_three_ways_out() {
    let f = Floor::land(LAND);
    let out = (40.5, 50.5);
    let shut = walked(&f, &[]);
    assert_eq!(shut[id(&f, out)], u16::MAX);
    assert!(shut[id(&f, WAYS[0])] < 20, "the way down is {} steps off", shut[id(&f, WAYS[0])]);
    for way in [stones()[..1].to_vec(), vec![STACKED[0]], vec![STATUE]] {
        let d = walked(&f, &way);
        for r in &f.rooms { assert!((0..f.tiles.len()).any(|i| f.room_at[i] == r.id as i16 && d[i] < u16::MAX), "{way:?} does not lead to {}", r.name); }
        let lost = (0..f.tiles.len()).filter(|&i| f.tiles[i].open() && f.flags[i] & SOLID == 0 && d[i] == u16::MAX).count();
        let all = d.iter().filter(|d| **d < u16::MAX).count();
        assert!(all > 4000 && lost * 100 < all, "{lost} tiles cannot be got to, of {all}");
        println!("{way:?}: {all} tiles; to the second way down {} steps; furthest {}", d[id(&f, WAYS[1])], d.iter().filter(|d| **d < u16::MAX).max().unwrap());
    }
}

fn above() -> World { let mut w = World::above(7, Delver::ALL[0]); w.events.clear(); w }
fn stand(w: &mut World, at: (f32, f32), to: (f32, f32)) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (at.0, at.1, at.0, at.1); p.face = (to.1 - at.1).atan2(to.0 - at.0); }

#[test]
fn a_run_is_begun_in_a_few_strides() {
    let mut w = above();
    for k in 0..240 {
        w.step(&Input { my: -1., aim: Some(-std::f32::consts::FRAC_PI_2), use_: k % 6 == 0 && w.prompt.as_ref().is_some_and(|p| p.ok), ..Default::default() });
        if w.depth == 1 { println!("down in {:.1} s", k as f32 * DT); return; }
    }
    panic!("still above at {},{}: {:?}", w.player.x, w.player.y, w.prompt);
}

/// What anybody has from the first minute is enough: a blade, and patience.
#[test]
fn a_blade_opens_each_way_out() {
    let ways = [((48.5, 49.5), stones()[0], (45.5, 49.5)), ((60.5, 56.4), STACKED[0], (60.5, 59.5)), ((63.4, 52.5), STATUE, (66.5, 52.5))];
    for (from, at, beyond) in ways {
        let mut w = above();
        stand(&mut w, from, at);
        let aim = Some(w.player.face);
        let mut took = None;
        for k in 0..60 * 60 {
            w.step(&Input { attack: k % 10 == 0, aim, pitch: -0.25, ..Default::default() });
            let i = w.floor.idx(at.0, at.1);
            if w.floor.flags[i] & SOLID == 0 { took = Some(k as f32 * DT); break; }
        }
        println!("{at:?} opens after {took:?} s");
        assert!(took.is_some(), "{at:?} holds");
        for _ in 0..240 { w.step(&Input { mx: aim.unwrap().cos(), my: aim.unwrap().sin(), aim, ..Default::default() }); if (w.player.x - beyond.0).hypot(w.player.y - beyond.1) < 0.8 { break; } }
        assert!((w.player.x - beyond.0).hypot(w.player.y - beyond.1) < 1.5, "stuck at {},{}", w.player.x, w.player.y);
    }
}

#[test]
fn nothing_hurries_or_hunts_up_here() {
    let mut w = above();
    for _ in 0..60 * 120 { w.step(&Input::default()); }
    assert!(w.heat == 0. && w.alarm == 0. && w.toll == 0 && w.phase == Phase::Play && w.stats.lives_lost == 0);
    assert!(!w.mobs.iter().any(|m| matches!(m.kind, MobKind::Warden | MobKind::Harrier | MobKind::Cutpurse | MobKind::Reaper)));
    let again = World::resume(w.checkpoint()).expect("a save from up here loads");
    assert!(again.is_above());
    assert!(w.floor.under_sky(START.0, START.1) && !w.floor.under_sky(WAYS[0].0, WAYS[0].1) && !World::new(3, Delver::ALL[0]).floor.under_sky(20., 20.));
}

#[test]
fn a_picture_of_it() {
    let f = Floor::land(LAND);
    for y in 0..f.h { println!("{}", (0..f.w).map(|x| { let i = (y * f.w + x) as usize; match f.tiles[i] { Tile::Void => ' ', Tile::Wall if f.soil[i] == Soil::Rock => '^', Tile::Wall => '#', Tile::Water => if f.flags[i] & SOLID != 0 { '=' } else { '~' }, _ if f.flags[i] & SOLID != 0 => 'o', _ if f.ceil[i] < SKY => ':', _ => ['y', 'g', '.', 'w', 'f', 'l', 'v', 'm', 'c', 's'][f.room_at[i] as usize] } }).collect::<String>()); }
}
