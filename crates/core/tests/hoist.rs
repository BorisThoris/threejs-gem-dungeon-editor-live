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
    pull_as(w, false);
}

fn pull_as(w: &mut World, low: bool) {
    let face = aim_at_handle(w);
    if w.player.motion.low != low {
        w.step(&Input { aim: Some(face), low: true, ..Default::default() });
        for _ in 0..24 { w.step(&Input { aim: Some(face), ..Default::default() }); }
    }
    assert_eq!(w.player.motion.bend, if low { 1. } else { 0. });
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

#[test]
fn each_freight_quote_pays_once_for_a_real_parcel() {
    let mut w = yard(7);
    w.lab_store(Stuff::Iron, IRON);
    pull(&mut w);
    assert!(w.road_commission().unwrap().contains("ship 12 wood"));
    let had = w.home.hoist;
    pull_as(&mut w, true);
    assert_eq!(w.home.hoist, had, "no cargo has arrived");
    take_stair(&mut w, 2, 2);

    // Both shipments can be afforded. The quote calls for wood, while ordinary freight prefers iron.
    w.player.craft.store = Default::default();
    w.lab_store(Stuff::Wood, LOAD + FEE);
    w.lab_store(Stuff::Iron, LOAD);
    w.lab_checkpoint();
    pull_as(&mut w, true);
    assert_eq!(w.home.hoist.parcel(), Some(Stuff::Wood));
    assert_eq!((of(&w, Stuff::Wood), of(&w, Stuff::Iron)), (0, LOAD));
    assert_eq!(bell(&w), 1);
    let packed = w.save_exact();
    for text in [w.checkpoint_now(), packed.clone()] {
        let kept = World::resume(&text).unwrap();
        assert_eq!(kept.home.hoist.parcel(), Some(Stuff::Wood));
        assert_eq!((of(&kept, Stuff::Wood), of(&kept, Stuff::Iron)), (0, LOAD));
    }
    let mut w = World::resume(&packed).unwrap();
    take_stair(&mut w, gem_core::ways::UP + 2, 0);
    assert!(w.road_commission().unwrap().contains("Crouch at the upper handle"));
    w.player.craft.store = Default::default();
    w.lab_store(Stuff::Iron, STORE_HOLDS - 1);
    pull_as(&mut w, true);
    assert_eq!(of(&w, Stuff::Iron), STORE_HOLDS - 1);
    assert_eq!(w.home.hoist.parcel(), Some(Stuff::Wood), "leave it in the basket until there is room for the pay");
    assert!(w.road_commission().unwrap().contains("Make room"));
    w.player.craft.store = Default::default();
    w.lab_checkpoint();
    let waiting = w.save_exact();
    pull_as(&mut w, true);
    assert_eq!((of(&w, Stuff::Wood), of(&w, Stuff::Iron)), (LOAD, 2));
    assert!(w.notice.contains("Commission delivered"));
    assert!(w.road_commission().unwrap().contains("ship 12 iron"));
    for text in [w.checkpoint_now(), w.save_exact()] {
        let mut kept = World::resume(&text).unwrap();
        pull_as(&mut kept, true);
        assert_eq!(kept.home.hoist.parcel(), None);
        assert_eq!((of(&kept, Stuff::Wood), of(&kept, Stuff::Iron)), (LOAD, 2));
        assert!(!kept.events.iter().any(|e| e.kind == Ev::Buy));
    }
    let mut old = World::resume_as(&waiting, w.home.clone(), Default::default()).unwrap();
    pull_as(&mut old, true);
    assert_eq!((of(&old, Stuff::Wood), of(&old, Stuff::Iron)), (0, 0), "an earlier picture cannot pay again");

    take_stair(&mut w, 2, 2);
    w.player.craft.store = Default::default();
    w.lab_store(Stuff::Iron, LOAD);
    w.lab_store(Stuff::Wood, FEE - 1);
    pull_as(&mut w, true);
    assert_eq!(w.home.hoist.parcel(), None);
    assert_eq!((of(&w, Stuff::Wood), of(&w, Stuff::Iron)), (FEE - 1, LOAD));
    w.lab_store(Stuff::Wood, 1);
    pull_as(&mut w, true);
    assert_eq!((of(&w, Stuff::Wood), of(&w, Stuff::Iron)), (0, 0));
    assert_eq!(w.home.hoist.parcel(), Some(Stuff::Iron));
    take_stair(&mut w, gem_core::ways::UP + 2, 0);
    w.player.craft.store = Default::default();
    w.lab_checkpoint();
    pull_as(&mut w, true);
    assert_eq!((of(&w, Stuff::Wood), of(&w, Stuff::Iron)), (4, LOAD));
    assert!(w.road_commission().unwrap().contains("ship 12 wood"));
    w.audit().unwrap();
}

#[test]
fn an_old_freight_receipt_waits_for_standing_use_and_a_shut_cellar_shows_why() {
    use gem_core::home::Home;
    let mut w = World::above_as(7, Delver::ALL[0], 7, Home::from_text("above1 road=1 hoist=2:iron"), Default::default());
    assert!(w.road_commission().unwrap().contains("ordinary iron parcel"));
    pull_as(&mut w, true);
    assert_eq!(w.home.hoist.parcel(), Some(Stuff::Iron));
    assert_eq!((of(&w, Stuff::Iron), of(&w, Stuff::Wood)), (0, 0));
    pull(&mut w);
    assert_eq!(w.home.hoist.parcel(), None);
    assert_eq!((of(&w, Stuff::Iron), of(&w, Stuff::Wood)), (LOAD, 0));
    let mut ordinary = World::above_as(7, Delver::ALL[0], 7, Home::from_text("above1 road=1 hoist=2:wood"), Default::default());
    pull(&mut ordinary);
    assert_eq!(ordinary.home.hoist.parcel(), None);
    assert_eq!((of(&ordinary, Stuff::Iron), of(&ordinary, Stuff::Wood)), (0, LOAD), "standing Use stays ordinary even for the quoted cargo");
    let mut shut = World::above_as(7, Delver::ALL[0], 0, w.home.clone(), Default::default());
    assert!(shut.road_commission().unwrap().contains("Open the cellar stair"));
    let handle = shut.floor.things.iter().find(|t| is_handle(t)).unwrap().id;
    shut.lab_break(handle);
    assert!(shut.road_commission().unwrap().contains("handle is broken"));
    let mut room = World::shared_yard(7, Delver::ALL[0]);
    room.home = w.home.clone();
    assert!(room.road_commission().is_none(), "one seat in a hosted yard is still a shared yard");
}
