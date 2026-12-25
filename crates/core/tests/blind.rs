//! Whoever has lost sight looks for people all the same: where they were, by touch, by smell, and along the walls.

use gem_core::map::{MobKind, Tile};
use gem_core::*;
use gem_matter::Zone;
use std::collections::HashSet;

const DOWN: f32 = std::f32::consts::FRAC_PI_2;
fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
fn step(w: &mut World) { w.player.lives = 9; w.step(&Input { aim: Some(DOWN), ..Default::default() }); w.audit().unwrap(); }
fn one(w: &World) -> &Mob { &w.mobs[0] }
fn far(w: &World, p: (f32, f32)) -> f32 { (one(w).x - p.0).hypot(one(w).y - p.1) }
fn hit(w: &World) -> bool { w.events.iter().any(|e| e.kind == Ev::Hurt) }

/// Somebody after the player, who was in front of it when it lost its head, and is then somewhere else.
fn blinded(kind: MobKind, then: (f32, f32)) -> World {
    let mut w = World::lab(5);
    (w.floor.things, w.floor.made) = Default::default();
    w.mobs.clear();
    w.lab_beast(kind, 9.5, 5.);
    let m = &mut w.mobs[0];
    (m.face, m.hp, m.max_hp, m.timer) = (DOWN, 9, 9, 6.);
    m.set(Mode::Chase);
    put(&mut w, 9.5, 9.5);
    for _ in 0..10 { step(&mut w); }
    w.mobs[0].strip(&[Zone::Head]);
    assert!(one(&w).blind());
    put(&mut w, then.0, then.1);
    w.events.clear();
    w
}

/// It goes to where they were and strikes at that, and whoever has slipped away is not hurt by it.
#[test]
fn it_looks_first_where_it_last_knew_somebody() {
    for kind in [MobKind::Bonehand, MobKind::Golem] {
        let mut w = blinded(kind, (15.5, 5.5));
        let mut struck = None;
        for _ in 0..60 * 12 { step(&mut w); if struck.is_none() && one(&w).mode == Mode::Windup { struck = Some(far(&w, (9.5, 9.5))); } if struck.is_some() && one(&w).mode == Mode::Chase { break; } }
        let d = struck.unwrap_or_else(|| panic!("{kind:?} never strikes"));
        assert!(d < 2., "{kind:?} strikes {d} from there");
        assert!(!hit(&w));
    }
}

/// Finding nobody, it feels its way along the walls for a while, and then lies down again like any that has lost somebody.
#[test]
fn it_goes_along_the_walls_and_gives_up() {
    let mut w = blinded(MobKind::Bonehand, (15.5, 5.5));
    let (mut tiles, mut by_wall, mut rests) = (HashSet::new(), HashSet::new(), None);
    for n in 0..60 * 90 {
        // Out of its reach, and never long in one place.
        let to = if far(&w, (3.5, 11.)) > far(&w, (15.5, 5.5)) { (3.5, 11.) } else { (15.5, 5.5) };
        if n % 90 == 0 { put(&mut w, to.0, to.1); }
        step(&mut w);
        let t = (one(&w).x as i32, one(&w).y as i32);
        tiles.insert(t);
        if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| !w.floor.tile((t.0 + d.0) as f32 + 0.5, (t.1 + d.1) as f32 + 0.5).open()) { by_wall.insert(t); }
        if one(&w).mode == Mode::Sleep { rests = Some(n / 60); break; }
    }
    println!("{} tiles, {} of them by a wall, at rest after {rests:?} s", tiles.len(), by_wall.len());
    assert!(by_wall.len() >= 6 && rests.is_some_and(|s| s > 15), "{} {} {rests:?}", tiles.len(), by_wall.len());
}

/// Whoever stays in one place is smelt after a time. In water they are not, nor if they keep moving.
#[test]
fn whoever_stays_put_is_smelt() {
    let found = |how: &str| {
        let mut w = blinded(MobKind::Bonehand, (15.5, 10.5));
        if how == "water" { let i = w.floor.idx(15.5, 10.5); w.floor.tiles[i] = Tile::Water; }
        for n in 0..60 * 25 {
            // Held where it is, so that it can only be the air that tells it. (Not where the lab's table was: nothing gets about there.)
            (w.mobs[0].x, w.mobs[0].y) = (13.5, 9.5);
            if how == "moves" && n % 90 == 0 { put(&mut w, 15.5, if n % 180 == 0 { 10.5 } else { 7.5 }); }
            w.mobs[0].wits.gropes.knew = None;
            if w.mobs[0].mode != Mode::Chase { w.mobs[0].set(Mode::Chase); }
            w.mobs[0].timer = 9.;
            step(&mut w);
            if let Some(at) = one(&w).wits.heard { println!("{how}: {at:?} after {} s", n / 60); return Some(n / 60); }
        }
        None
    };
    let still = found("still").expect("it smells them");
    assert!((10..=25).contains(&still), "{still} s");
    assert_eq!((found("water"), found("moves")), (None, None));
}

fn crown() -> World { let mut w = World::lab_crown(3, 0); while w.phase == Phase::Descend { step(&mut w); } w }
/// Without its head plate the Crown does not wait for ever: found by `stuck7`, where nobody was hurt in ten minutes.
#[test]
fn a_blind_crown_does_not_wait_for_ever() {
    let idle = |w: &mut World| { w.player.safe_until = 0.; let (mut n, was) = (0, w.player.lives); while w.phase == Phase::Play && w.player.lives == was && n < 60 * 60 * 10 { w.step(&Input::default()); w.events.clear(); n += 1; } n / 60 };
    let mut w = crown();
    put(&mut w, 13.5, 18.5);
    let sees = idle(&mut w);
    let mut took = vec![];
    for at in [(13.5, 18.5), (8.5, 17.5), (18.5, 9.5)] {
        let mut w = crown();
        put(&mut w, 13.5, 15.5);
        w.lab_unhang(Zone::Head);
        for _ in 0..60 * 20 { w.player.safe_until = f32::MAX; w.step(&Input::default()); w.events.clear(); }
        put(&mut w, at.0, at.1);
        assert!(w.mobs.iter().any(|m| m.kind == MobKind::Crown && m.blind()));
        took.push(idle(&mut w));
    }
    println!("struck after {sees} s with its eyes, without them after {took:?}");
    assert!(took.iter().all(|t| *t < 90), "{took:?}");
}
/// And it leaves its hearth for that, without ever standing in a wall.
#[test]
fn a_blind_crown_goes_about_the_room() {
    let mut w = crown();
    w.lab_unhang(Zone::Head);
    let of = |w: &World| { let m = w.mobs.iter().find(|m| m.kind == MobKind::Crown).unwrap(); (m.x, m.y) };
    let home = of(&w);
    let (mut most, mut tiles) = (0f32, HashSet::new());
    for n in 0..60 * 120 {
        // Wherever it is not.
        if n % 60 == 0 { let c = of(&w); put(&mut w, if c.0 > 13.5 { 7.5 } else { 19.5 }, if n % 120 == 0 { 9.5 } else { 17.5 }); }
        step(&mut w);
        let c = of(&w);
        assert!(w.floor.tile(c.0, c.1).open());
        most = most.max((c.0 - home.0).hypot(c.1 - home.1));
        tiles.insert((c.0 as i32, c.1 as i32));
    }
    println!("{most} from its hearth, {} tiles", tiles.len());
    assert!(most > 3. && tiles.len() > 15, "{most} {}", tiles.len());
}
