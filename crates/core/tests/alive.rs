//! The dungeon with nobody in it: something goes on there all the same, and what looks at it sees what is there and no more.

use gem_core::map::MobKind;
use gem_core::watch::{Seen, Watch, leave};
use gem_core::*;
use gem_matter::Stuff;

/// The lab, with the watcher told that the player is somewhere else.
fn seen(w: &mut World, secs: f32) -> Vec<watch::Kind> { let mut v = Watch::new(); leave(w, secs, &mut |w| { let mut o = w.clone(); o.player.room = -1; v.look(&o); }); v.kinds(0) }

#[test]
fn an_empty_room_has_nothing_to_show() {
    let mut w = World::lab(5);
    w.mobs.clear();
    assert_eq!(seen(&mut w, 20.), vec![]);
}
#[test]
fn a_hunt_and_a_meal_are_seen() {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (3.5, 10.5);
    for _ in 0..8 { w.lab_pour(Stuff::Flesh, 12.5, 7.); }
    for x in [9.5, 10.5, 13.5] { w.lab_beast(MobKind::Rat, x, 7.); }
    let k = seen(&mut w, 6.);
    assert!(k.contains(&(Seen::Eats, Some(MobKind::Rat))), "{k:?}");
    w.lab_beast(MobKind::Stoat, 15.5, 4.5);
    let k = seen(&mut w, 25.);
    assert!(k.contains(&(Seen::Dies, Some(MobKind::Rat))) && k.contains(&(Seen::Runs, Some(MobKind::Rat))), "{k:?}");
}
