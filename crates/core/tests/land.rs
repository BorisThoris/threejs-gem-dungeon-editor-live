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

/// Goes by a stair, as somebody standing at it would.
fn take(w: &mut World, k: usize) {
    let t = w.floor.things[k].clone();
    let o = t.out();
    stand(w, (t.x + o.0 * 1.2, t.y + o.1 * 1.2), (t.x, t.y));
    let depth = w.depth;
    for n in 0..240 { w.step(&Input { aim: Some(w.player.face), use_: n % 6 == 3, ..Default::default() }); if w.depth != depth { return; } }
    panic!("the stair at {},{} on {depth} of {} does nothing: {:?}, {:?}", t.x, t.y, w.seed, w.prompt, w.player.act);
}
fn stair(w: &World, n: i32) -> usize { w.floor.things.iter().position(|t| t.kind == ThingKind::Stairs && t.n == n).unwrap_or_else(|| panic!("no stair {n} on {} of {}", w.depth, w.seed)) }

/// Down each way and up it again: it comes out where it went in, and there is a way to the toll from wherever it comes in.
#[test]
fn each_way_goes_both_ways() {
    use gem_core::ways::{DEEP, UP};
    let mut near = vec![];
    for seed in 1..=60 { for by in 0..WAYS.len() {
        let mut w = World::above(seed, Delver::ALL[0]);
        let k = stair(&w, by as i32);
        take(&mut w, k);
        assert_eq!(w.depth, DEEP[by]);
        let f = &w.floor;
        let steps = f.steps(w.floor.start);
        assert!(steps[id(f, f.exit)] < u16::MAX, "seed {seed} way {by}: no way on");
        if by > 0 {
            assert_ne!(f.rooms[f.room_of(f.start.0, f.start.1) as usize].kind, RoomKind::Start);
            let off = |m: &Mob| (m.x - f.start.0).hypot(m.y - f.start.1);
            if let Some(m) = w.mobs.iter().find(|m| m.fightable() && off(m) < 5.) { panic!("seed {seed} way {by}: a {:?} waits {:.1} from the stair", m.kind, off(m)); }
            near.extend(w.mobs.iter().filter(|m| m.kind == MobKind::Warden).map(|m| off(m) as i32));
        }
        let again = World::resume(w.checkpoint()).expect("loads");
        assert_eq!((again.floor.start, again.ways, again.floor.things.len()), (w.floor.start, w.ways, w.floor.things.len()));
        let k = stair(&w, UP + by as i32);
        w.player.gems = 3;
        take(&mut w, k);
        assert!(w.is_above() && (w.player.x - WAYS[by].0).hypot(w.player.y - WAYS[by].1) < 0.5 && w.phase == Phase::Descend);
        // A second time is another dungeon, with what one starts with.
        let k = stair(&w, 0);
        for _ in 0..240 { w.step(&Input::default()); }
        take(&mut w, k);
        assert!(w.seed != seed && w.player.gems == Delver::ALL[0].info().gems && w.ways.dives == 2);
    } }
    near.sort();
    println!("tiles from the back stair to the Warden: {near:?}");
    assert!(near[0] >= 12, "it is waiting at the back door: {near:?}");
}

/// What was opened stays open, through a dive and through a save.
#[test]
fn an_opened_wall_stays_open() {
    let mut w = above();
    stand(&mut w, (60.5, 56.4), STACKED[0]);
    let aim = Some(w.player.face);
    for k in 0..240 { w.step(&Input { attack: k % 10 == 0, aim, pitch: -0.25, ..Default::default() }); }
    let k = stair(&w, 1);
    take(&mut w, k);
    let mut w = World::resume(w.checkpoint()).unwrap();
    let k = stair(&w, gem_core::ways::UP + 1);
    take(&mut w, k);
    let d = w.floor.steps(START);
    assert!(d[id(&w.floor, WAYS[1])] < u16::MAX, "the crates are back: {:?}", w.ways);
}

/// A floor of a run that did not begin above is just what it was.
#[test]
fn no_stair_goes_up_where_there_is_no_above() {
    let w = World::new(5, Delver::ALL[0]);
    assert_eq!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Stairs).count(), 1);
    assert!(!w.checkpoint().contains("ways="));
}

#[test]
fn a_picture_of_it() {
    let f = Floor::land(LAND);
    for y in 0..f.h { println!("{}", (0..f.w).map(|x| { let i = (y * f.w + x) as usize; match f.tiles[i] { Tile::Void => ' ', Tile::Wall if f.soil[i] == Soil::Rock => '^', Tile::Wall => '#', Tile::Water => if f.flags[i] & SOLID != 0 { '=' } else { '~' }, _ if f.flags[i] & SOLID != 0 => 'o', _ if f.soil[i] == Soil::Path => ',', _ if f.ceil[i] < SKY => ':', _ => ['y', 'g', '.', 'w', 'f', 'l', 'v', 'm', 'c', 's'][f.room_at[i] as usize] } }).collect::<String>()); }
}

/// Whatever the statue breaks into, the way it stood in can be gone through.
#[test]
fn what_is_left_of_the_statue_is_not_in_the_way() {
    for seed in 1..=40 {
        let mut w = World::above(seed, Delver::ALL[0]);
        stand(&mut w, (63.4, 52.5), STATUE);
        let (aim, at) = (Some(w.player.face), w.floor.idx(STATUE.0, STATUE.1));
        for k in 0..60 * 120 { if w.floor.flags[at] & SOLID == 0 { break; } w.step(&Input { attack: k % 10 == 0, aim, pitch: -0.25, ..Default::default() }); }
        // Whoever walks there keeps to the middle: the gap is hardly wider than they are.
        for _ in 0..60 * 6 { if w.player.x > 65.5 { break; } w.step(&Input { mx: 1., my: (STATUE.1 - w.player.y).clamp(-0.5, 0.5), aim, ..Default::default() }); }
        assert!(w.player.x > 65.5, "seed {seed}: stuck at {},{}", w.player.x, w.player.y);
    }
}

/// Lanterns stand beside the road, throw their light on it, and burn at night only.
#[test]
fn a_lantern_stands_by_the_road_and_burns_at_night() {
    let mut w = World::lab_land(5);
    let posts: Vec<usize> = (0..w.floor.things.len()).filter(|&i| w.floor.things[i].kind == ThingKind::Lamppost).collect();
    assert_eq!(posts.len(), 2);
    for &i in &posts { let t = &w.floor.things[i]; assert!(w.floor.soil_at(t.x, t.y) != Soil::Path && w.floor.soil_at(t.x + t.face.cos(), t.y + t.face.sin()) == Soil::Path); }
    // South of the walled garden (y 59 to 67), so that whoever lights them can reach them.
    for &i in &posts { let t = &w.floor.things[i]; assert!(t.y >= 68., "{} {}", t.x, t.y); }
    let at = |hour: f32| gem_core::sky::Weather { hour, cloud: 0., rain: 0., snow: 0., mist: 0., wind: 0., warm: 10. };
    let (x, y) = (w.floor.things[posts[0]].x, w.floor.things[posts[0]].y);
    (w.player.x, w.player.y) = (x + 3., y);
    let shines = |w: &World| w.lights.iter().any(|l| l.kind == LightKind::Glass);
    w.sky.fix(Some(at(0.)));
    for _ in 0..60 { w.step(&Input::default()); }
    assert!(posts.iter().all(|&i| w.floor.things[i].on) && shines(&w));
    w.sky.fix(Some(at(12.)));
    for _ in 0..60 { w.step(&Input::default()); }
    assert!(posts.iter().all(|&i| !w.floor.things[i].on) && !shines(&w));
}
