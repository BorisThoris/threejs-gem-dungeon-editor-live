//! An ordinary Use at either cellar landing moves one sealed parcel, through the same save as the hand that paid.

use gem_core::hoist::is_handle;
use gem_core::tuning::{craft::STORE_HOLDS, hoist::*};
use gem_core::{Delver, Ev, Input, Phase, World};
use gem_matter::{Stuff, same::Same};

fn yard(seed: u32) -> World {
    let home = gem_core::home::Home { road: true, ..Default::default() };
    World::above_as(seed, Delver::ALL[0], 7, home, Default::default())
}

fn aim_at_handle(w: &mut World) -> f32 {
    let handle = w.floor.things.iter().find(|t| is_handle(t) && !t.gone).expect("a handle stands beside this end");
    let (x, y) = (handle.x, handle.y);
    let (dx, dy) = handle.out();
    w.player.x = x + dx * 0.9;
    w.player.y = y + dy * 0.9;
    w.player.face = (-dy).arctangent2(-dx);
    w.player.px = w.player.x;
    w.player.py = w.player.y;
    w.player.z = w.floor.ground_at(w.player.x, w.player.y);
    w.player.vz = 0.;
    w.player.face
}

fn pull(w: &mut World) {
    let face = aim_at_handle(w);
    w.events.clear();
    let depth = w.depth;
    w.step(&Input { aim: Some(face), use_: true, ..Default::default() });
    w.finish_ahead();
    assert_eq!(w.depth, depth, "a hand at the handle uses the stair instead");
}

fn of(w: &World, stuff: Stuff) -> u16 { w.player.craft.store.of(stuff) }

fn bell(w: &World) -> usize {
    let h = w.floor.things.iter().find(|t| is_handle(t)).unwrap();
    w.events.iter().filter(|e| e.kind == Ev::Toll && (e.x, e.y) == (h.x, h.y)).count()
}

fn take_stair(w: &mut World, number: i32, depth: u32) {
    use gem_core::map::ThingKind;
    let stair = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == number && !t.gone).unwrap();
    let (a, b) = stair.out();
    let (x, y) = (stair.x + 1.2 * a, stair.y + 1.2 * b);
    (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y);
    w.player.z = w.floor.ground_at(x, y);
    w.player.face = (-b).arctangent2(-a);
    for n in 0..240 {
        w.step(&Input { aim: Some(w.player.face), use_: n % 6 == 3, ..Default::default() });
        if w.depth == depth { break; }
    }
    assert_eq!(w.depth, depth, "cellar stair {number} was unusable: {:?}", w.prompt);
    w.phase = Phase::Play;
    w.finish_ahead();
}

#[test]
fn the_hoist_holds_one_paid_parcel_across_death_and_remembers_it_was_taken() {
    let mut w = yard(7);
    w.lab_store(Stuff::Iron, IRON - 1);
    pull(&mut w);
    assert!(!w.home.hoist.ready());
    assert_eq!(of(&w, Stuff::Iron), IRON - 1);
    w.lab_store(Stuff::Iron, 1);
    pull(&mut w);
    assert!(w.home.hoist.ready(), "{:?}", w.prompt);
    assert_eq!(of(&w, Stuff::Iron), 0);
    pull(&mut w);
    assert_eq!(of(&w, Stuff::Iron), 0);
    take_stair(&mut w, 2, 2);
    let (gems, weapons) = (w.player.gems, w.player.weapons.clone());
    w.lab_store(Stuff::Iron, LOAD);
    w.lab_store(Stuff::Wood, FEE - 1);
    pull(&mut w);
    assert_eq!(w.home.hoist.parcel(), None);
    assert_eq!(of(&w, Stuff::Iron), LOAD);
    assert_eq!(bell(&w), 0);
    w.lab_store(Stuff::Wood, 1);
    w.lab_checkpoint();
    pull(&mut w);
    assert_eq!(w.home.hoist.parcel(), Some(Stuff::Iron), "{:?}", w.prompt);
    assert_eq!((of(&w, Stuff::Iron), of(&w, Stuff::Wood)), (0, 0));
    assert_eq!(bell(&w), 1);
    assert_eq!((w.player.gems, &w.player.weapons), (gems, &weapons));
    pull(&mut w);
    assert_eq!(bell(&w), 0);
    for text in [w.checkpoint_now(), w.save_exact()] {
        let back = World::resume(&text).expect("the sender and receipt both survive");
        assert_eq!(back.home.hoist.parcel(), Some(Stuff::Iron));
        assert_eq!((of(&back, Stuff::Iron), of(&back, Stuff::Wood)), (0, 0));
    }

    let mut returner = World::resume(&w.save_exact()).unwrap();
    take_stair(&mut returner, gem_core::ways::UP + 2, 0);
    assert_eq!(returner.home.hoist.parcel(), Some(Stuff::Iron));
    pull(&mut returner);
    assert_eq!(of(&returner, Stuff::Iron), LOAD);

    // Only the village record survives when another delver takes the place of whoever is lost.
    let mut back = World::above_as(8, Delver::ALL[0], 7, w.home.clone(), Default::default());
    let sent = back.save_exact();
    back.lab_store(Stuff::Iron, STORE_HOLDS - LOAD + 1);
    pull(&mut back);
    assert_eq!(back.home.hoist.parcel(), Some(Stuff::Iron));
    assert_eq!(of(&back, Stuff::Iron), STORE_HOLDS - LOAD + 1);
    back.player.craft.store = Default::default();
    pull(&mut back);
    assert_eq!(back.home.hoist.parcel(), None);
    assert_eq!(of(&back, Stuff::Iron), LOAD);
    let fallback = World::resume(&back.checkpoint_now()).expect("the receipt and dropped-off stock fit the short save");
    assert_eq!(fallback.home.hoist.parcel(), None);
    assert_eq!(of(&fallback, Stuff::Iron), LOAD);
    let mut later = World::resume_as(&sent, back.home.clone(), Default::default()).expect("old run still opens");
    pull(&mut later);
    assert_eq!(later.home.hoist.parcel(), None);
    assert_eq!(of(&later, Stuff::Iron), 0);
    pull(&mut back);
    assert_eq!(of(&back, Stuff::Iron), LOAD);
    back.audit().unwrap();
}

#[test]
fn the_bell_reaches_sleepers_near_the_lower_handle() {
    let mut w = yard(7);
    w.lab_store(Stuff::Iron, IRON);
    pull(&mut w);
    take_stair(&mut w, 2, 2);
    aim_at_handle(&mut w);
    let handle = w.floor.things.iter().find(|t| is_handle(t)).unwrap();
    let distances = w.floor.steps((handle.x, handle.y));
    let spot = distances.iter().position(|d| *d == 4).unwrap() as i32;
    let far = distances.iter().position(|d| *d > 40 && *d < u16::MAX).unwrap() as i32;
    let at = |i| ((i % w.floor.w) as f32 + 0.5, (i / w.floor.w) as f32 + 0.5);
    let (near, away) = (at(spot), at(far));
    let id = w.lab_guard(near.0, near.1, false);
    let far = w.lab_guard(away.0, away.1, false);
    let watch = |w: &World| w.mobs.iter().find(|m| m.id == id).unwrap().mode;
    for m in w.mobs.iter_mut().filter(|m| m.id == id || m.id == far) { m.mode = gem_core::Mode::Sleep; }
    pull(&mut w);
    assert_eq!(watch(&w), gem_core::Mode::Sleep);
    w.lab_store(Stuff::Wood, LOAD + FEE);
    pull(&mut w);
    assert_eq!(w.home.hoist.parcel(), Some(Stuff::Wood), "{:?}", w.prompt);
    assert_eq!(of(&w, Stuff::Wood), 0);
    assert_ne!(watch(&w), gem_core::Mode::Sleep);
    assert_eq!(w.mobs.iter().find(|m| m.id == far).unwrap().mode, gem_core::Mode::Sleep);
}
