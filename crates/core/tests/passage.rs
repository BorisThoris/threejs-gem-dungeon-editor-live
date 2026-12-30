//! Whatever is done to a floor, there is a way off it.

use gem_core::bot::Bot;
use gem_core::building::SIDES;
use gem_core::map::*;
use gem_core::nav::{FAR, Field};
use gem_core::passage::{Powder, Terms};
use gem_core::powers::Power;
use gem_core::tuning::*;
use gem_core::*;
use gem_matter::Stuff;
use std::sync::OnceLock;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
/// One step in which nothing can hurt: what is asked here is whether there is a way, not whether somebody survives it.
fn step(w: &mut World, i: Input) { w.player.safe_until = f32::MAX; w.step(&i); }
fn wait(w: &mut World, s: f32) { for k in 0..(s * 60.) as u32 { step(w, Input::default()); if k % 60 == 0 { sound(w); } } }
fn sound(w: &World) { if let Err(e) = w.audit() { panic!("{}: {e}", at(w)); } assert!(w.player.gems >= 0 && w.player.owed >= 0, "{}", at(w)); }
fn at(w: &World) -> String { format!("seed {} cycle {} floor {}", w.seed, w.cycle, w.depth) }
fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
fn find(w: &World, k: ThingKind) -> usize { w.floor.things.iter().position(|t| !t.gone && t.kind == k).unwrap_or_else(|| panic!("{}: no {k:?}", at(w))) }
fn stand(w: &World, g: Goods) -> usize { w.floor.things.iter().position(|t| t.goods == g).unwrap() }
/// Stands beside a thing and looks at it. Says whether it is what Use would act on.
fn beside(w: &mut World, i: usize) -> bool {
    let t = w.floor.things[i].clone();
    for d in [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
        let (x, y) = (t.x.floor() + 0.5 + d.0, t.y.floor() + 0.5 + d.1);
        let k = w.floor.idx(x, y);
        if !w.floor.tiles[k].open() || w.floor.flags[k] & SOLID != 0 { continue; }
        put(w, x, y);
        step(w, Input { aim: Some((t.y - y).atan2(t.x - x)), ..Default::default() });
        if w.prompt.as_ref().is_some_and(|p| (p.x, p.y) == (t.x, t.y)) { return true; }
    }
    false
}
fn says(w: &World) -> (String, bool) { w.prompt.as_ref().map_or_else(Default::default, |p| (p.text.clone(), p.ok)) }
fn press(w: &mut World) { let a = w.player.face; step(w, Input { use_: true, aim: Some(a), ..Default::default() }); }
fn uses(w: &mut World, i: usize) { assert!(beside(w, i), "{}: {:?} is not on offer, but {:?}", at(w), w.floor.things[i].kind, w.prompt); press(w); }
/// Through the dark between two floors.
fn arrive(w: &mut World) { for _ in 0..400 { if w.phase != Phase::Descend { break; } step(w, Input::default()); } }
/// A floor as somebody comes to it who has paid at every door.
fn on(seed: u32, cycle: u32, depth: u32) -> World {
    let mut w = World::new(seed, Delver::ALL[0]);
    for _ in 0..cycle { w.phase = Phase::Crossroads; w.continue_cycle(); arrive(&mut w); }
    while w.depth < depth { w.player.gems = w.toll; let i = find(&w, ThingKind::Stairs); uses(&mut w, i); arrive(&mut w); }
    (w.player.gems, w.player.max_lives, w.player.lives) = (0, 9, 9);
    w
}
/// Nobody here but whoever keeps the stair.
fn alone(mut w: World) -> World { w.mobs.retain(|m| m.kind == MobKind::Keeper); w }
/// Every gem that was to be had on the floor is gone, and none is in the purse.
fn spent(w: &mut World) {
    for t in &mut w.floor.things { match t.kind { ThingKind::Gem | ThingKind::Vein => t.gone = true, ThingKind::Nest => t.n = 0, ThingKind::Plinth | ThingKind::Lectern => t.on = true, _ => {} } }
    w.mobs.retain(|m| m.kind != MobKind::Cutpurse);
    w.player.gems = 0;
}
/// The bomb on the counter was bought, and went off somewhere else.
fn wasted(w: &mut World) {
    let i = stand(w, Goods::Bomb);
    w.floor.things[i].on = true;
    w.player.items.retain(|i| *i != Item::Bomb);
    for t in &mut w.floor.things { if t.kind == ThingKind::Drop && t.n == Item::Bomb as i32 { t.gone = true; } }
}

// ---------------------------------------------------------------- the question
#[test]
fn a_stair_walled_off_is_not_a_way_on() {
    for (n, depth) in gem_asked::seeds(12).map(|n| (n, n % 3 + 1)) {
        let mut w = on(seed(n), 0, depth);
        w.way_on().unwrap();
        let r = w.floor.exit_room;
        let tiles: Vec<usize> = w.floor.doors.iter().filter(|d| d.room == r || d.other == r).flat_map(|d| d.tiles()).map(|(x, y)| (y * w.floor.w + x) as usize).collect();
        // A bar, a grate and a shut door are not walls...
        for i in 0..w.floor.doors.len() { w.lab_bar(i, true, 20.); }
        w.way_on().unwrap();
        // ...and neither is a crate in the doorway, but stone is.
        for i in &tiles { w.floor.flags[*i] |= SOLID | OPAQUE; w.floor.tiles[*i] = Tile::Wall; }
        let no = w.way_on().expect_err("there is a wall in every doorway");
        assert!(no.contains("stair"), "{no}");
    }
}

#[test]
fn what_can_still_be_had_is_counted_and_nothing_else_is() {
    let kinds = [ThingKind::Gem, ThingKind::Vein, ThingKind::Nest, ThingKind::Plinth, ThingKind::Lectern];
    let mut seen = [0; 5];
    let mut vaults = 0;
    for (n, depth) in gem_asked::seeds(24).map(|n| (n, n % 3 + 1)) {
        let full = alone(on(seed(n), 0, depth));
        let mut bare = full.clone();
        spent(&mut bare);
        assert_eq!((bare.gems_about(), bare.door_terms()), (0, Terms::Owes(bare.toll)), "{}", at(&bare));
        let hidden = |t: &Thing| matches!(full.floor.rooms[t.room].kind, RoomKind::Vault | RoomKind::Secret);
        for (k, kind) in kinds.iter().enumerate() {
            let Some(t) = full.floor.things.iter().find(|t| t.kind == *kind && !hidden(t)) else { continue };
            let mut w = bare.clone();
            w.floor.things[t.id] = t.clone();
            if *kind == ThingKind::Nest { w.floor.things[t.id].n = 2; }
            let left = w.gems_about();
            assert!(left > 0, "{}: a {kind:?} counts", at(&w));
            // Whoever can find what is missing pays, and is told that there is more.
            w.toll = left;
            let i = find(&w, ThingKind::Stairs);
            for m in &mut w.mobs { m.mode = Mode::Kneel; }
            assert!(beside(&mut w, i));
            let (text, ok) = says(&w);
            assert!(!ok && text.contains(&format!("{left} left")), "{}: {text}", at(&w));
            press(&mut w);
            assert!(w.depth == depth && w.phase == Phase::Play && w.player.owed == 0);
            seen[k] += 1;
        }
        // What is behind a lock is there for whoever has the key on them.
        let Some(t) = full.floor.things.iter().find(|t| t.kind == ThingKind::Gem && full.floor.rooms[t.room].kind == RoomKind::Vault) else { continue };
        let mut w = bare;
        w.floor.things[t.id].gone = false;
        assert_eq!(w.gems_about(), 0);
        w.player.keys = 1;
        assert_eq!(w.gems_about(), 1);
        vaults += 1;
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(seen.iter().all(|n| *n > 0) && vaults > 0, "{seen:?} {vaults}"); }
}

// ---------------------------------------------------------------- the slate
#[test]
fn whoever_has_spent_it_all_is_let_by_and_owes_the_rest() {
    let mut w = World::new(seed(3), Delver::ALL[0]);
    w = alone(w);
    // Everything there is, by hand...
    (w.player.lamp_up, w.player.raise) = (false, 0.);
    for t in &mut w.floor.things { if matches!(t.kind, ThingKind::Plinth | ThingKind::Lectern) { t.on = true; } }
    let gems: Vec<usize> = w.floor.things.iter().filter(|t| matches!(t.kind, ThingKind::Gem | ThingKind::Vein) && !matches!(w.floor.rooms[t.room].kind, RoomKind::Vault | RoomKind::Secret)).map(|t| t.id).collect();
    for i in gems { uses(&mut w, i); }
    assert!(w.player.gems >= w.toll + SPARE_GEMS);
    // ...and all of it over the counter.
    let oil = stand(&w, Goods::Oil);
    while w.player.gems > 0 { uses(&mut w, oil); }
    let stair = find(&w, ThingKind::Stairs);
    let mut payer = w.clone();
    payer.player.gems = payer.toll;
    uses(&mut payer, stair);
    assert!(beside(&mut w, stair));
    let (text, ok) = says(&w);
    assert!(ok && text.contains("owe 3"), "{text}");
    press(&mut w);
    assert_eq!((w.depth, w.player.gems, w.player.owed, w.toll), (2, 0, 3, toll_for(2) + 3));
    assert!(w.alarm > payer.alarm, "it is known below: {} and {}", w.alarm, payer.alarm);
    assert_eq!((payer.depth, payer.player.owed, payer.toll), (2, 0, toll_for(2)));
    // The next door has it back.
    arrive(&mut w);
    w.player.gems = 9;
    let stair = find(&w, ThingKind::Stairs);
    assert!(beside(&mut w, stair));
    assert!(says(&w).0.contains("Pay 8"), "{}", says(&w).0);
    press(&mut w);
    assert_eq!((w.depth, w.player.gems, w.player.owed, w.toll), (3, 1, 0, toll_for(3)));
}

#[test]
fn a_part_of_the_toll_is_taken_and_the_rest_written_down() {
    let mut w = alone(on(seed(8), 0, 2));
    spent(&mut w);
    w.player.gems = 2;
    let i = find(&w, ThingKind::Stairs);
    uses(&mut w, i);
    assert_eq!((w.depth, w.player.gems, w.player.owed), (3, 0, 3));
}

#[test]
fn what_is_owed_comes_off_the_haul_and_is_never_a_gain() {
    let out = |gems: i32, owed: i32| { let mut w = World::new(5, Delver::ALL[0]); w.phase = Phase::Crossroads; (w.player.gems, w.player.owed) = (gems, owed); w.climb_out(); assert_eq!(w.phase, Phase::Won); (w.player.gems, w.player.owed) };
    assert_eq!(out(12, 0), (12, 0));
    assert_eq!(out(12, 5), (7, 0));
    assert_eq!(out(3, 5), (0, 2));
    // Round again with some of it still owed: the first door down there asks.
    let mut w = World::new(5, Delver::ALL[0]);
    (w.phase, w.player.owed) = (Phase::Crossroads, 7);
    w.continue_cycle();
    assert_eq!((w.toll, w.player.owed), (toll_for(1) + 7, 7));
    // The more is owed, the more is awake; and nothing is asked where there is no door.
    let mut worse = World::new(5, Delver::ALL[0]);
    (worse.phase, worse.player.owed) = (Phase::Crossroads, 15);
    worse.continue_cycle();
    assert!(worse.alarm > w.alarm && worse.alarm <= ALARM_MAX);
    worse.phase = Phase::Crossroads;
    worse.face_crown();
    assert_eq!((worse.toll, worse.alarm, worse.player.owed), (0, 0., 15));
}

#[test]
fn a_debt_is_kept_in_the_save_and_an_old_save_has_none() {
    let mut w = alone(on(seed(4), 0, 1));
    spent(&mut w);
    let i = find(&w, ThingKind::Stairs);
    uses(&mut w, i);
    assert_eq!(w.player.owed, 3);
    let r = World::resume(w.checkpoint()).expect("its own save");
    assert_eq!((r.player.owed, r.toll, r.alarm, r.checkpoint()), (3, w.toll, w.alarm, w.checkpoint()));
    let old = w.checkpoint().replace(" owed=3", "");
    assert_ne!(old, w.checkpoint());
    let r = World::resume(&old).expect("an old save");
    assert_eq!((r.player.owed, r.toll), (0, toll_for(2)));
    assert_eq!(World::resume(&w.checkpoint().replace(" owed=3", " owed=-9")).expect("a bent one").player.owed, 0);
}

// ---------------------------------------------------------------- the Keeper
/// Whether it is on one knee after a bomb at `at`, with itself at `k` and the player where they came in.
fn kneels(w: &World, k: (f32, f32), at: (f32, f32)) -> bool {
    let mut w = w.clone();
    if w.landing.on { w.landing.left = true; }
    let m = w.mobs.iter_mut().find(|m| m.kind == MobKind::Keeper).unwrap();
    (m.x, m.y, m.px, m.py) = (k.0, k.1, k.0, k.1);
    step(&mut w, Input::default());
    w.lab_bomb(at.0, at.1);
    wait(&mut w, 0.5);
    !w.stair_kept()
}
#[test]
fn a_bomb_in_the_doorway_brings_the_keeper_to_one_knee() {
    let (mut near, mut off) = (0, 0);
    for n in gem_asked::seeds(12) {
        let w = alone(on(seed(n + 700), 0, FLOORS));
        let f = &w.floor;
        let free = |i: &usize| f.tiles[*i].open() && f.flags[*i] & SOLID == 0;
        let mid = |i: usize| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
        let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
        let level = |a: (f32, f32), b: (f32, f32)| (f.ground_at(a.0, a.1) - f.ground_at(b.0, b.1)).abs() < 0.3;
        let its: Vec<_> = (0..f.tiles.len()).filter(free).filter(|i| f.room_at[*i] as usize == f.exit_room).map(mid).collect();
        let no_room: Vec<_> = (0..f.tiles.len()).filter(free).filter(|i| f.room_at[*i] < 0).map(mid).collect();
        let pair = |least: f32, most: f32, seen: bool| no_room.iter().flat_map(|b| its.iter().map(move |k| (*k, *b)))
            .find(|(k, b)| (least..most).contains(&far(*k, *b)) && level(*k, *b) && gem_core::nav::clear(f, b.0, b.1, k.0, k.1, true) == seen);
        if let Some((k, b)) = pair(1.5, BOMB_RADIUS - 0.4, true) { near += 1; assert!(kneels(&w, k, b), "{}: the Keeper at {k:?}, the bomb at {b:?}", at(&w)); }
        if let Some((k, b)) = pair(BOMB_RADIUS + 0.4, BOMB_RADIUS + 3., true) { off += 1; assert!(!kneels(&w, k, b), "{}: the Keeper at {k:?}, the bomb out of reach at {b:?}", at(&w)); }
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(near >= 6 && off >= 6, "{near} and {off} floors with such a doorway"); }
}
#[test]
fn a_wasted_bomb_is_not_the_end() {
    let mut w = alone(on(seed(6), 0, 3));
    spent(&mut w);
    wasted(&mut w);
    let him = find(&w, ThingKind::Shopkeeper);
    let was = w.alarm;
    assert!(beside(&mut w, him));
    let (text, ok) = says(&w);
    assert!(ok && text.contains("you owe"), "{text}");
    press(&mut w);
    assert_eq!((w.player.items.iter().filter(|i| **i == Item::Bomb).count(), w.player.owed, w.toll), (1, BOMB_PRICE, toll_for(3) + BOMB_PRICE));
    assert!(w.alarm > was);
    // One is enough, and there is no second while it is in the satchel.
    assert_eq!(w.powder(), None);
    let (x, y) = w.floor.exit;
    put(&mut w, x, y);
    step(&mut w, Input::default());
    let slot = w.player.find(Item::Bomb).unwrap() as u8 + 1;
    step(&mut w, Input { slot, ..Default::default() });
    // The hands are at it for a moment, and only then does the fuse burn.
    wait(&mut w, gem_core::tuning::item_use::LIGHT.1 as f32 * DT);
    assert!(w.player.find(Item::Bomb).is_none() && w.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Bomb && t.on), "it is not lit");
    assert_eq!(w.powder(), None, "it is lit");
    wait(&mut w, BOMB_FUSE + 0.1);
    assert!(!w.stair_kept(), "it kneels");
    let i = find(&w, ThingKind::Stairs);
    uses(&mut w, i);
    assert_eq!((w.phase, w.player.gems, w.player.owed), (Phase::Crossroads, 0, toll_for(3) + BOMB_PRICE));
}

#[test]
fn powder_is_for_whoever_needs_it_and_paid_for_by_whoever_can() {
    let mut w = alone(on(seed(6), 0, 3));
    assert_eq!(w.powder(), None, "it is on the counter, and there are gems about");
    let mut poor = w.clone();
    spent(&mut poor);
    assert_eq!(poor.powder(), Some(Powder::Trusts(BOMB_PRICE)), "on the counter or not");
    poor.player.gems = 1;
    assert_eq!(poor.powder(), Some(Powder::Trusts(BOMB_PRICE - 1)));
    wasted(&mut w);
    assert_eq!(w.powder(), Some(Powder::Waits(BOMB_PRICE)), "go and find some");
    let him = find(&w, ThingKind::Shopkeeper);
    assert!(beside(&mut w, him) && !says(&w).1, "{:?}", says(&w));
    w.player.gems = 5;
    // Even with something in the satchel that he could put a name to.
    w.player.items = vec![Item::Healing];
    assert_eq!(w.powder(), Some(Powder::Sells));
    let mut full = w.clone();
    full.player.items = vec![Item::Healing; full.player.slots];
    uses(&mut full, him);
    assert_eq!((full.player.gems, full.player.items.contains(&Item::Bomb)), (5, false), "there is no room for it");
    let mut lies = w.clone();
    let (x, y) = lies.floor.start;
    lies.floor.add_thing(ThingKind::Drop, x, y, 0).n = Item::Bomb as i32;
    assert_eq!(lies.powder(), Some(Powder::Sells), "whoever pays may have another");
    spent(&mut lies);
    assert_eq!(lies.powder(), Some(Powder::Lies), "there is one lying about");
    lies.player.items.clear();
    assert!(beside(&mut lies, him) && !says(&lies).1 && says(&lies).0.contains("lying loose"), "{:?}", says(&lies));
    uses(&mut w, him);
    assert_eq!((w.player.gems, w.player.owed, w.player.items.contains(&Item::Bomb)), (5 - BOMB_PRICE, 0, true));
    let mut up = alone(on(seed(6), 0, 2));
    spent(&mut up);
    wasted(&mut up);
    assert_eq!(up.powder(), None, "nobody stands on this stair");
}

// ---------------------------------------------------------------- thieves
#[test]
fn a_thief_that_is_stunned_keeps_hold_of_the_gem() {
    let mut w = alone(on(seed(2), 0, 2));
    // Nothing moves until the door below the landing has been opened.
    let under = w.landing.under;
    assert!(!w.landing_waits() || walk_to(&mut w, under, 0.5) && !w.landing_waits(), "{}: off the landing", at(&w));
    spent(&mut w);
    w.player.gems = 1;
    let (x, y) = (w.player.x, w.player.y);
    w.lab_beast(MobKind::Cutpurse, x, y);
    let m = w.mobs.last_mut().unwrap();
    (m.gone, m.mode) = (false, Mode::Seek);
    for _ in 0..180 { if w.player.gems == 0 { break; } step(&mut w, Input::default()); }
    assert_eq!((w.player.gems, w.gems_about()), (0, 1), "it has it");
    w.mobs.iter_mut().find(|m| m.kind == MobKind::Cutpurse).unwrap().reel(0.5);
    step(&mut w, Input::default());
    assert_eq!(w.gems_about() + w.player.gems, 1, "and has it still");
}

// ---------------------------------------------------------------- the proof
type Wreck = (&'static str, fn(&mut World));
/// Ways to do the worst to a floor, by the rules' own hands. More go last.
const WRECKS: &[Wreck] = &[
    ("every door blown in", |w| { for i in 0..w.floor.doors.len() { let (x, y) = w.floor.doors[i].center(); w.lab_bomb(x, y); } }),
    ("every pillar and every cracked wall down", |w| {
        let mut all: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| !t.gone && holds_roof(t.kind)).map(|t| (t.x + 0.6, t.y)).collect();
        for k in &w.building.weak { for s in SIDES { let p = ((k.x + s.0) as f32 + 0.5, (k.y + s.1) as f32 + 0.5); if w.floor.tile(p.0, p.1).open() { all.push(p); } } }
        for p in all { w.lab_bomb(p.0, p.1); }
    }),
    ("everything smashed", |w| { let all: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| !t.gone && is_breakable(t.kind)).map(|t| (t.x, t.y)).collect(); for p in all { w.lab_bomb(p.0, p.1); } }),
    ("bombs at the foot of the stair", |w| { let (x, y) = w.floor.exit; for k in 0..4 { w.lab_bomb(x + 0.1 * k as f32, y); } }),
    ("fire wherever it takes", |w| {
        let mut all: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| !t.gone && is_breakable(t.kind)).map(|t| (t.x, t.y)).collect();
        all.extend(w.floor.doors.iter().flat_map(|d| d.tiles()).map(|(x, y)| (x as f32 + 0.5, y as f32 + 0.5)));
        for p in all { w.lab_light(p.0, p.1); }
    }),
    ("every stuff there is over every way in", |w| {
        let r = w.floor.exit_room;
        let mut all: Vec<(f32, f32)> = w.floor.doors.iter().filter(|d| d.kind == DoorKind::Door && (d.room == r || d.other == r)).map(|d| d.center()).collect();
        all.extend([w.floor.exit, (w.player.x, w.player.y)]);
        for p in all { for s in Stuff::ALL { w.lab_pour(s, p.0, p.1); } }
    }),
    ("slag on every doorstep", |w| { for i in 0..w.floor.doors.len() { let d = &w.floor.doors[i]; if d.kind == DoorKind::Door { let (x, y) = d.center(); for _ in 0..4 { w.lab_pour(Stuff::Slag, x, y); } } } }),
    ("creeper in every room", |w| { for i in 0..w.floor.rooms.len() { let (x, y) = w.floor.rooms[i].middle(); let (x, y) = (x as f32 + 0.5, y as f32 + 0.5); if w.floor.tile(x, y).open() { w.lab_pour(Stuff::Creeper, x, y); w.lab_pour(Stuff::Fungus, x, y); } } }),
    ("every door barred, and a grate behind it", |w| { for i in 0..w.floor.doors.len() { if w.floor.doors[i].kind == DoorKind::Door { w.lab_bar(i, true, GRATE_S); } } }),
    ("a door frozen shut", |w| {
        let r = w.floor.exit_room;
        let Some(d) = w.floor.doors.iter().find(|d| d.room == r || d.other == r).cloned() else { return };
        let ((x, y), was) = (d.center(), (w.player.x, w.player.y));
        let off = if d.across { (1.6, -0.5) } else { (-0.5, 1.6) };
        let from = (x + off.0, y + off.1);
        if !w.floor.tile(from.0, from.1).open() { return; }
        put(w, from.0, from.1);
        (w.player.craft.power, w.player.ether) = (Power::Set, 100.);
        let aim = Some((y - from.1).atan2(x - from.0));
        for k in 0..6 { step(w, Input { power: k < 3, aim, ..Default::default() }); }
        put(w, was.0, was.1);
    }),
    ("the keys thrown away and the purse picked", |w| { w.player.keys = 0; for t in &mut w.floor.things { if t.kind == ThingKind::Key { t.gone = true; } } w.player.gems = 0; let (x, y) = w.floor.start; w.lab_beast(MobKind::Cutpurse, x, y); }),
    ("every gem of the floor spent", spent),
    ("the bomb wasted", wasted),
    ("every thin floor fallen in", |w| { let all: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).collect(); for p in all { w.lab_bomb(p.0, p.1); } }),
    ("every pan and every barred place blown up", |w| { let all: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| !t.gone && matches!(t.kind, ThingKind::Bars | ThingKind::Scale)).map(|t| (t.x, t.y)).collect(); for p in all { w.lab_bomb(p.0, p.1); } }),
    ("every sluice opened", |w| { for i in 0..w.floor.things.len() { if w.floor.things[i].kind == ThingKind::Sluice && !w.floor.things[i].gone { w.lab_open(i); } } }),
];

/// Asks from where the player is, and from another room of those that can be walked to.
fn asks(w: &mut World, after: &str) {
    if let Err(e) = w.way_on() { panic!("after {after}: {e}"); }
    let rooms = &w.floor.rooms;
    let r = &rooms[(w.time * 7.) as usize % rooms.len()];
    let (x, y) = r.middle();
    let i = (y * w.floor.w + x) as usize;
    if matches!(r.kind, RoomKind::Secret | RoomKind::Vault) || !w.floor.tiles[i].open() || w.floor.flags[i] & SOLID != 0 { return; }
    // way_on only reads the world. Lend it the other position, then restore every field put touches.
    let (x, y, name) = (x as f32 + 0.5, y as f32 + 0.5, r.name);
    let p = &w.player;
    let was = (p.x, p.y, p.px, p.py, p.vx, p.vy);
    put(w, x, y);
    let answer = w.way_on();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.vx, p.vy) = was;
    if let Err(e) = answer { panic!("after {after}, in {name}: {e}"); }
}
/// The same floors however many workers there are.
fn each<T: Send>(n: u32, f: impl Fn(u32, u32) -> T + Sync) -> Vec<T> {
    gem_asked::map(gem_asked::seeds(n * FLOORS), |k| f(k / FLOORS, k % FLOORS + 1))
}

#[test]
fn no_wreck_is_a_dead_end() {
    each(32, |n, depth| {
        let mut whole = on(seed(n + 100), n % 3, depth);
        asks(&mut whole, "nothing");
        // Each by itself, and then one on top of the other.
        for (name, wreck) in WRECKS { let mut w = whole.clone(); wreck(&mut w); wait(&mut w, 1.5); asks(&mut w, name); }
        let mut w = whole;
        for (name, wreck) in WRECKS { wreck(&mut w); asks(&mut w, name); wait(&mut w, 2.5); asks(&mut w, &format!("all of it up to {name}")); }
    });
}

/// What feet cannot go through: what is solid, what is locked, and a hole.
fn shuts(w: &World, shut: &mut Vec<bool>) {
    let f = &w.floor;
    shut.clear();
    shut.extend(f.flags.iter().map(|g| g & SOLID != 0));
    for d in f.doors.iter().filter(|d| d.locked) { for t in d.tiles() { shut[(t.1 * f.w + t.0) as usize] = true; } }
    for (x, y) in w.ways_down() { shut[f.idx(x, y)] = true; }
}
/// Where feet get to from where the player is.
fn feet(w: &World) -> Field {
    let (mut shut, mut from) = (Vec::new(), Field::new(&w.floor));
    shuts(w, &mut shut);
    from.flood(w.player.x, w.player.y, &shut, FAR - 1);
    from
}
/// How far to either side of where they were going somebody turns who does not get on, one after another.
const ASIDE: [f32; 4] = [1.2, -1.2, 2.4, -2.4];
/// Walks there as a person would, taking planks down and knocking ice off on the way, and round thin ground if there is a way round.
/// Stones that came down are on no map, and two of them can hold a foot between them: whoever has not got on for a second steps
/// aside for one, and from there goes round the place they could not get into, if there is a way round that.
fn walk_to(w: &mut World, to: (f32, f32), near: f32) -> bool {
    let here = w.floor.place;
    let mut way = Field::new(&w.floor);
    let mut stuck = 0;
    let (mut was, mut aside, mut balks) = ((w.player.x, w.player.y), None, Vec::<usize>::new());
    let (mut last, mut shut) = (Vec::new(), Vec::with_capacity(w.floor.flags.len()));
    for n in 0..60 * 90u32 {
        let (x, y) = (w.player.x, w.player.y);
        // Whoever falls through a hole on the way is off this floor, and what they went for is not on the next one.
        if w.floor.place != here { return false; }
        if (to.0 - x).hypot(to.1 - y) < near { return true; }
        if n % 15 == 0 {
            shuts(w, &mut shut);
            // The field and destination live for just this walk. Only the obstruction mask can change.
            if n == 0 || last != shut {
                let mut firm = shut.clone();
                for t in w.floor.things.iter().filter(|t| !t.gone && t.kind == ThingKind::Slab) { firm[w.floor.idx(t.x, t.y)] = true; }
                for i in &balks { firm[*i] = true; }
                way.flood(to.0, to.1, &firm, FAR - 1);
                if way.at(x, y) == FAR { way.flood(to.0, to.1, &shut, FAR - 1); }
                std::mem::swap(&mut last, &mut shut);
            }
            // What is left of the ground can go while they are on their way, and the only way with it.
            if way.at(x, y) == FAR && !last[w.floor.idx(x, y)] {
                let mut any = Field::new(&w.floor);
                any.flood(to.0, to.1, &last, FAR - 1);
                if any.at(x, y) == FAR { return false; }
            }
        }
        let next = way.step(x, y, false).unwrap_or(to);
        let held = w.floor.doors.iter().enumerate().filter(|(k, d)| d.barred || w.iced(*k)).map(|(k, d)| (d.center(), d.barred, k)).find(|(c, ..)| (c.0 - x).hypot(c.1 - y) < 1.6);
        let ahead = (next.1 - y).atan2(next.0 - x);
        if n % 60 == 0 {
            let stays = n > 0 && held.is_none() && (x - was.0).hypot(y - was.1) < 0.5;
            aside = stays.then(|| ahead + ASIDE[balks.len() % ASIDE.len()]);
            // An empty mask is none that was seen, so the way is looked for again.
            if stays { balks.push(w.floor.idx(next.0, next.1)); last.clear(); }
            was = (x, y);
        }
        let a = if let Some(a) = aside { a } else if stuck > 40 { n as f32 * 0.07 } else { ahead };
        let mut i = Input { mx: a.cos(), my: a.sin(), aim: Some(a), ..Default::default() };
        if let Some((c, barred, _)) = held { i.aim = Some((c.1 - y).atan2(c.0 - x)); if barred { i.use_ = n % 10 == 0; } else { i.attack = true; } }
        step(w, i);
        stuck = if (w.player.x - x).hypot(w.player.y - y) < 0.01 || stuck > 40 && stuck < 80 { stuck + 1 } else { 0 };
    }
    false
}
/// Walks to a thing and uses it. If the way there has gone meanwhile, that is no failure: whoever looks again finds what is left.
fn works(w: &mut World, i: usize) -> bool {
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    let from = (w.player.x, w.player.y);
    let depth = w.depth;
    if !walk_to(w, (x, y), if w.floor.things[i].solid { 1.2 } else { 0.9 }) { if w.depth != depth || fetch(w, |t| t.id == i).is_none() { return true; } println!("{}: no walk from {from:?} to {:?} at {x},{y} in {:?}: at {:.2},{:.2}; way {:?}, doors {:?}", at(w), w.floor.things[i].kind, w.floor.rooms[w.floor.things[i].room].kind, w.player.x, w.player.y, w.way_on(), w.floor.doors.iter().filter(|d| (d.center().0 - w.player.x).hypot(d.center().1 - w.player.y) < 3.).collect::<Vec<_>>()); return false; }
    let was = (w.player.gems, w.player.items.len(), w.phase, w.depth);
    for n in 0..240 {
        let aim = Some((y - w.player.y).atan2(x - w.player.x));
        step(w, Input { use_: n % 6 == 5, aim, ..Default::default() });
        if was != (w.player.gems, w.player.items.len(), w.phase, w.depth) { return true; }
    }
    println!("{}: {:?} at {x},{y} does not answer at {:.2},{:.2}: {:?}", at(w), w.floor.things[i].kind, w.player.x, w.player.y, w.prompt);
    false
}
/// The first of such things that can be walked to.
fn fetch(w: &World, is: impl Fn(&Thing) -> bool) -> Option<usize> {
    let from = feet(w);
    w.floor.things.iter().find(|t| !t.gone && is(t) && [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| from.at(t.x + d.0, t.y + d.1) < FAR)).map(|t| t.id)
}
/// Down the first hole whose edge can be walked to.
fn drops(w: &mut World) -> bool {
    let (from, depth, holes) = (feet(w), w.depth, w.ways_down().collect::<Vec<_>>());
    let edges = holes.iter().flat_map(|h| SIDES.map(|s| (*h, (h.0 + s.0 as f32, h.1 + s.1 as f32))));
    let Some((hole, edge)) = edges.into_iter().find(|(_, e)| !holes.contains(e) && from.at(e.0, e.1) < FAR) else { return false };
    if !walk_to(w, edge, 0.2) { return w.depth != depth; }
    for n in 0..240 {
        let aim = Some((hole.1 - w.player.y).atan2(hole.0 - w.player.x));
        step(w, Input { use_: n % 6 == 5, aim, ..Default::default() });
        if w.depth != depth { return true; }
    }
    println!("{}: nobody gets down the hole at {hole:?} from {:.2},{:.2}: {:?}", at(w), w.player.x, w.player.y, w.prompt);
    false
}
/// What is owed by whoever is off a floor that they were asked so much for: by the stair what they left `unpaid`, and after a fall all
/// of it, as far as the floor below and the purse have it.
fn owes(w: &World, asked: i32, unpaid: i32) -> i32 {
    if w.events.iter().any(|e| e.kind == Ev::Lands) { asked.min(w.floor.free_gems + w.player.gems - w.floor.toll).max(0) } else { unpaid }
}
/// Off the floor on foot, by nothing but `Input`: powder from the shopkeeper if it takes some, and the stair. Rubble may lie before that,
/// and then it is a hole.
fn leaves(w: &mut World, toll_first: bool) -> Result<(), String> {
    let depth = w.depth;
    w.events.clear();
    // Veins show in the dark.
    if w.player.lamp_up { step(w, Input { lamp: true, ..Default::default() }); }
    for _ in 0..80 {
        w.mobs.retain(|m| m.kind == MobKind::Keeper);
        if w.phase != Phase::Play || w.depth != depth { return Ok(()); }
        let gem = |w: &World| fetch(w, |t| matches!(t.kind, ThingKind::Gem | ThingKind::Vein) || t.kind == ThingKind::Nest && t.n > 0 || t.kind == ThingKind::Plinth && !t.on);
        // The toll first: nobody stays on one knee for as long as it takes to find it.
        let short = matches!(w.door_terms(), Terms::Short { .. });
        let did = if short && (toll_first || !w.stair_kept()) { gem(w).is_some_and(|i| works(w, i)) } else if w.stair_kept() {
            if let Some(k) = w.player.find(Item::Bomb) {
                let m = w.mobs.iter().find(|m| m.kind == MobKind::Keeper).map(|m| (m.x, m.y)).unwrap();
                let there = walk_to(w, m, 2.);
                step(w, Input { slot: k as u8 + 1, ..Default::default() });
                // The hands are at it for a moment, and only then does the fuse burn.
                wait(w, gem_core::tuning::item_use::LIGHT.1 as f32 * DT + BOMB_FUSE + 0.2);
                there
            } else { match w.powder() {
                Some(Powder::Sells | Powder::Trusts(_)) => { let i = find(w, ThingKind::Shopkeeper); works(w, i) }
                Some(Powder::Lies) => fetch(w, |t| t.kind == ThingKind::Drop && t.n == Item::Bomb as i32).is_some_and(|i| works(w, i)),
                _ if w.player.gems >= BOMB_PRICE => { let i = stand(w, Goods::Bomb); works(w, i) }
                _ => gem(w).is_some_and(|i| works(w, i)),
            } }
        } else {
            let i = find(w, ThingKind::Stairs);
            if fetch(w, |t| t.id == i).is_some() { works(w, i) } else { drops(w) }
        };
        if !did { return Err(format!("{}: stuck at {:.1},{:.1}, {:?}, {:?}, {:?}", at(w), w.player.x, w.player.y, w.door_terms(), w.powder(), w.prompt)); }
    }
    Err(format!("{}: still here", at(w)))
}

/// With no gem and no bomb, off the floor on foot.
fn leaves_with_nothing(w: &mut World) {
    // Somebody may be holding what was thrown: they come away with nothing at all.
    spent(w);
    wasted(w);
    let asked = w.toll + if w.depth == FLOORS { BOMB_PRICE } else { 0 };
    if let Err(e) = leaves(w, true) { panic!("{e}"); }
    assert_eq!((w.player.gems, w.player.owed), (0, owes(w, asked, asked)), "{}", at(w));
}
/// As it was made there is always a way through, and it is the stair.
#[test]
fn whoever_is_left_with_nothing_walks_out_of_an_intact_floor() {
    each(4, |n, depth| {
        let mut w = on(seed(n + 300), n % 2, depth);
        let i = find(&w, ThingKind::Stairs);
        assert!(fetch(&w, |t| t.id == i).is_some(), "{}: no walk to the stair", at(&w));
        leaves_with_nothing(&mut w);
        assert!(!w.events.iter().any(|e| e.kind == Ev::Lands), "{}: fell", at(&w));
    });
}
#[test]
fn whoever_is_left_with_nothing_walks_out_of_a_wrecked_floor() {
    each(4, |n, depth| {
        let mut w = on(seed(n + 300), n % 2, depth);
        for (_, wreck) in WRECKS { wreck(&mut w); wait(&mut w, 1.); }
        leaves_with_nothing(&mut w);
    });
}

/// A floor with everything done to it that leaves the gems about. Two tests walk out of the same ones, and each is wrecked once.
fn ruins(n: u32, depth: u32) -> World {
    static ALL: [[OnceLock<World>; 4]; FLOORS as usize] = [const { [const { OnceLock::new() }; 4] }; FLOORS as usize];
    ALL[depth as usize - 1][n as usize].get_or_init(|| {
        let mut w = on(seed(n + 700), n % 2, depth);
        for (name, wreck) in WRECKS { if !["spent", "wasted"].iter().any(|k| name.contains(k)) { wreck(&mut w); wait(&mut w, 1.); } }
        w
    }).clone()
}

/// What is counted can be fetched: whoever is only short of what lies about pays in full at the stair.
#[test]
fn whoever_finds_enough_in_the_ruins_owes_nothing() {
    each(4, |n, depth| {
        let mut w = ruins(n, depth);
        let asked = w.toll;
        if let Err(e) = leaves(&mut w, true) { panic!("{e}"); }
        assert_eq!(w.player.owed, owes(&w, asked, 0), "{}", at(&w));
    });
}

/// The Keeper first and the gems after is the wrong way round, and dear, but it is a way.
#[test]
fn whoever_does_it_the_wrong_way_round_gets_out_as_well() {
    gem_asked::map(0..4, |n| if let Err(e) = leaves(&mut ruins(n, FLOORS), false) { panic!("{e}"); });
}

/// A wreck that does nothing proves nothing.
#[test]
fn every_wreck_does_what_it_says() {
    let mut did = vec![0; WRECKS.len()];
    for (n, depth) in (0..6).map(|n| (n, n % 3 + 1)) {
        let whole = on(seed(n + 100), 0, depth);
        for (k, (name, wreck)) in WRECKS.iter().enumerate() {
            let mut w = whole.clone();
            wreck(&mut w);
            let gone = |w: &World, is: fn(ThingKind) -> bool| w.floor.things.iter().filter(|t| t.gone && is(t.kind)).count();
            let some = match *name {
                "every door blown in" => { wait(&mut w, 1.); w.floor.doors.iter().filter(|d| d.kind == DoorKind::Door).all(|d| d.broken) && w.floor.doors.iter().all(|d| !d.locked) }
                "every pillar and every cracked wall down" => { wait(&mut w, 4.); !w.floor.opened.is_empty() || gone(&w, holds_roof) > 0 }
                "everything smashed" => { wait(&mut w, 1.); w.floor.things.iter().all(|t| t.gone || !is_breakable(t.kind)) }
                "fire wherever it takes" => w.fires.len() > 10,
                "every stuff there is over every way in" => w.pools.cells.iter().map(|c| c.stuff as usize).collect::<std::collections::BTreeSet<_>>().len() > 1,
                "slag on every doorstep" => w.pools.cells.iter().filter(|c| c.stuff == Stuff::Slag).count() > 50,
                "creeper in every room" => w.growth.cells.len() > 50,
                "every door barred, and a grate behind it" => { step(&mut w, Input::default()); w.floor.doors.iter().filter(|d| d.barred).count() > 5 }
                "a door frozen shut" => (0..w.floor.doors.len()).any(|i| w.iced(i)),
                "bombs at the foot of the stair" => { wait(&mut w, 1.); gone(&w, |k| k == ThingKind::Bomb) >= 4 }
                _ => true,
            };
            did[k] += some as u32;
        }
    }
    for (n, (name, _)) in did.iter().zip(WRECKS) { println!("{n} of 6: {name}"); }
    assert!(did.iter().all(|n| *n >= 2), "{did:?}");
}

/// Nobody comes any more for whoever stands and waits, so the bot has to find its own way on: with gems, and with none.
#[test]
fn the_bot_asks_for_another_bomb_when_it_has_wasted_its_own() {
    for (n, gems) in gem_asked::seeds(4).flat_map(|n| [(n, toll_for(3) + BOMB_PRICE), (n, 0)]) {
        let mut w = alone(on(seed(n), 0, 3));
        spent(&mut w);
        wasted(&mut w);
        w.player.gems = gems;
        let mut bot = Bot::new(false);
        for _ in 0..60 * 60 * 5 {
            if w.phase != Phase::Play { break; }
            let i = bot.play(&w);
            step(&mut w, i);
            w.events.clear();
        }
        assert_eq!(w.phase, Phase::Crossroads, "{}: {} gems of {}, {:?}, {}", at(&w), w.player.gems, w.toll, w.player.items, bot.goal_text(&w));
    }
}
#[test]
fn the_bot_gets_out_of_wrecked_floors_too() {
    let alone = each(3, |n, depth| {
        let mut w = on(seed(n + 500), 0, depth);
        // It does not know about planks, nor about the slate: all but those.
        for (name, wreck) in WRECKS { if !["barred", "spent", "purse", "wasted"].iter().any(|k| name.contains(k)) { wreck(&mut w); wait(&mut w, 1.); } }
        let mut bot = Bot::new(false);
        for _ in 0..60 * 60 * 10 {
            if w.phase != Phase::Play || w.depth != depth { break; }
            w.mobs.retain(|m| m.kind == MobKind::Keeper);
            // It only knows the first nine places in a satchel; a person can turn theirs out.
            if let Some(k) = w.player.find(Item::Bomb) { w.swap(k, 0); }
            let i = bot.play(&w);
            step(&mut w, i);
            w.events.clear();
        }
        if w.phase != Phase::Play || w.depth != depth { return true; }
        // It knows neither holes nor the slate. Where rubble has left nothing else, somebody who knows them gets out from where it stands.
        let i = find(&w, ThingKind::Stairs);
        let lost = fetch(&w, |t| t.id == i).is_none() || matches!(w.door_terms(), Terms::Owes(_));
        assert!(lost, "{}: {} gems of {}, {:?}, {}, {:?}", at(&w), w.player.gems, w.toll, w.player.items, bot.goal_text(&w), w.way_on());
        if let Err(e) = leaves(&mut w, true) { panic!("{e}"); }
        false
    });
    assert!(alone.contains(&true), "it gets out of none by itself");
}

/// Corners that can only be walked to over a flag that falls and stays fallen.
#[test]
#[ignore = "a measurement: cargo test --release -p gem_core --test passage -- --ignored --nocapture"]
fn corners_behind_flags() {
    let (mut floors, mut tiles) = (0, 0);
    for n in 0..400 { for depth in 1..=FLOORS {
        let f = Floor::generate(seed(n), depth, Options::default());
        let flags: Vec<usize> = f.things.iter().filter(|t| t.kind == ThingKind::Flag).map(|t| f.idx(t.x, t.y)).collect();
        let mut been = vec![false; f.tiles.len()];
        let mut q = vec![f.idx(f.start.0, f.start.1)];
        been[q[0]] = true;
        while let Some(i) = q.pop() { for d in [1, -1, f.w, -f.w] { let k = (i as i32 + d) as usize; if !been[k] && f.flags[k] & SOLID == 0 && !flags.contains(&k) { been[k] = true; q.push(k); } } }
        let all = f.reachable(false);
        let left = (0..all.len()).filter(|i| all[*i] && !been[*i] && !flags.contains(i) && f.room_at[*i] >= 0 && !matches!(f.rooms[f.room_at[*i] as usize].kind, RoomKind::Vault | RoomKind::Secret)).count();
        if left > 0 { floors += 1; tiles += left; println!("seed {} floor {depth}: {left}", seed(n)); }
    } }
    println!("{floors} of 1200 floors, {tiles} tiles");
}

/// Runs as they are played, asked every ten seconds whether one could still get out. The first is the one of four hundred that
/// never ended: seventeen gems, a bomb, and the bot could not reach that far into its bag.
#[test]
fn no_run_that_is_played_is_ever_a_dead_end() {
    gem_asked::map([141, 8, 77, 203].into_iter().take(if gem_asked::full() { 4 } else { 1 }), |seed| {
        let (mut w, mut bot) = (World::new(seed * 7919 + 5, Delver::Robber), Bot::new(true));
        for n in 0..60 * 60 * 8u32 {
            w.step(&bot.play(&w));
            w.events.clear();
            if matches!(w.phase, Phase::Won | Phase::Lost | Phase::Crossroads) { break; }
            if n % 600 == 0 { w.way_on().unwrap_or_else(|e| panic!("after {} s: {e}", n / 60)); }
        }
    });
}
