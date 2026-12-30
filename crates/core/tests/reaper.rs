//! What comes behind the back of whoever stays. There is always something to be done about it: to look at it, or to walk on.

use gem_core::map::*;
use gem_core::tuning::*;
use gem_core::*;

/// Somebody in the middle of the lab, and it six tiles off to the west.
fn followed() -> World {
    let mut w = World::lab(5);
    // They carry what somebody sets out with, and not all that lies ready in the lab.
    w.player.weapons = World::new(5, Delver::ALL[0]).player.weapons;
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (11.5, 7.5, 11.5, 7.5);
    w.lab_beast(MobKind::Reaper, 5.5, 7.5);
    w
}
fn it(w: &World) -> Option<&Mob> { w.mobs.iter().find(|m| m.kind == MobKind::Reaper && !m.gone) }
/// Which way it is, and how far.
fn off(w: &World) -> Option<(f32, f32)> { it(w).map(|m| ((m.y - w.player.y).atan2(m.x - w.player.x), (m.x - w.player.x).hypot(m.y - w.player.y))) }
fn looks(a: f32) -> Input { Input { aim: Some(a), ..Default::default() } }
/// Whether it struck within so many seconds.
fn strikes(w: &mut World, secs: f32, mut plays: impl FnMut(&World) -> Input) -> bool {
    for _ in 0..(secs / DT) as u32 { let i = plays(w); w.step(&i); if w.events.iter().any(|e| e.kind == Ev::ReaperStrikes) { return true; } w.events.clear(); }
    false
}

#[test]
fn it_takes_whoever_never_turns_round() {
    let mut w = followed();
    let had = w.player.lives;
    assert!(strikes(&mut w, 20., |_| looks(0.)) && w.player.lives < had);
}
/// It may back into the rock before it has had enough, and comes once more.
#[test]
fn whoever_looks_at_it_drives_it_off_for_good() {
    let mut w = followed();
    assert!(!strikes(&mut w, 60., |w| looks(off(w).map_or(0., |o| o.0))));
    assert!(it(&w).is_none(), "it is still there");
}
/// An older save can have one that has been out for minutes. It opens, and one look does not rid anybody of it.
#[test]
fn one_that_had_been_out_for_long_bears_as_much_as_any() {
    let mut w = World::new(5, Delver::ALL[0]);
    w.mobs.clear();
    let (x, y) = (w.player.x + 1.5, w.player.y);
    let id = w.lab_beast(MobKind::Reaper, x, y);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    (m.mode, m.v) = (Mode::Chase, 90.);
    let mut w = World::resume(&w.save_exact()).expect("it opens");
    assert_eq!(it(&w).map(|m| m.v), Some(90.));
    let mut looked = 0.;
    while it(&w).is_some() && looked < 60. { let a = off(&w).unwrap().0; w.step(&looks(a)); w.events.clear(); looked += DT; }
    assert!((REAPER_BEARS - REAPER_FLINCHES - 0.1..60.).contains(&looked), "gone after {looked} s");
}
/// To turn round for half a second whenever it is close is enough, until it has had enough.
#[test]
fn a_glance_over_the_shoulder_does() {
    let mut w = followed();
    let mut till = 0.;
    assert!(!strikes(&mut w, 300., |w| {
        let o = off(w).unwrap_or((0., 99.));
        if o.1 < 2.5 { till = w.time + 0.5; }
        looks(if w.time < till { o.0 } else { 0. })
    }));
    assert!(it(&w).is_none(), "it is still there");
}
/// Whoever stands on a bridge does not see what is under it, and is not struck from there.
#[test]
fn it_does_not_strike_through_a_bridge() {
    let mut w = World::lab_levels(5);
    w.mobs.clear();
    let over = |w: &World, (x, y): (f32, f32)| w.floor.deck_over(w.floor.idx(x, y)).map(|k| w.floor.deck_faces(k).1);
    let at = (12.5, 10.5);
    let top = over(&w, at).expect("planks over the hollow");
    w.lab_stand(at.0, at.1);
    (w.player.z, w.player.pz) = (top, top);
    w.lab_beast(MobKind::Reaper, at.0 - 3., at.1);
    let mut near = f32::MAX;
    assert!(!strikes(&mut w, 20., |w| { near = near.min(off(w).map_or(f32::MAX, |o| o.1)); looks(0.) }), "it struck from {:?} up to {}", it(&w).map(|m| m.z), w.player.z);
    assert!(near < REAPER_TOUCH && (w.player.z - top).abs() < 0.1, "it came no nearer than {near}, and they stand at {}", w.player.z);
    // Down there with one, they are.
    w.mobs.clear();
    w.lab_stand(at.0, at.1);
    w.lab_beast(MobKind::Reaper, at.0 - 3., at.1);
    assert!(strikes(&mut w, 20., |_| looks(0.)), "it is at {:?}, and they at {:?}", it(&w).map(|m| (m.x, m.y, m.z, m.mode)), (w.player.x, w.player.y, w.player.z));
}

/// It has no feet: where the ground drops away inside a wall it goes on, and does not fall there for good.
#[test]
fn it_comes_through_a_wall_that_stands_on_a_step() {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.floor.tall = true;
    w.floor.ceil.fill(8.);
    let f = &mut w.floor;
    for y in 0..f.h { for x in 0..f.w {
        let k = (y * f.w + x) as usize;
        if x < 7 { f.ground[k] = 0.6; }
        if x == 6 || x == 7 { f.tiles[k] = Tile::Wall; f.flags[k] |= SOLID | OPAQUE; }
    } }
    (w.player.x, w.player.y, w.player.z) = (12.5, 6.5, 0.);
    let id = w.lab_beast(MobKind::Reaper, 4.5, 6.5);
    w.mobs.iter_mut().find(|m| m.id == id).unwrap().z = 0.6;
    let mut least = f32::MAX;
    for _ in 0..(20. / DT) as u32 {
        w.player.lives = 3;
        w.step(&Input::default());
        w.events.clear();
        let m = w.mobs.iter().find(|m| m.id == id).unwrap();
        least = least.min((m.x - w.player.x).hypot(m.y - w.player.y));
    }
    assert!(least < 1.5, "it came no nearer than {least}");
}
/// Whoever walks on is not caught.
#[test]
fn it_is_slower_than_a_walk() { const { assert!(REAPER_SPEED < WALK && REAPER_BACKS < WALK) } }
