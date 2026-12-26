//! Runs that can be neither won nor lost, or only lost: what the player's own hands can bring about. What is asked of each is
//! what ought to be so; `passage` has the rule for a floor, and here is what lies beside it.

use gem_core::map::*;
use gem_core::powers::Power;
use gem_core::tuning::*;
use gem_core::*;
use gem_matter::Zone;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
/// One step in which nothing can hurt: these ask whether there is a way, not whether somebody lives to take it.
fn step(w: &mut World, i: Input) { w.player.safe_until = f32::MAX; w.step(&i); w.events.clear(); }
fn find(w: &World, k: ThingKind) -> usize { w.floor.things.iter().position(|t| !t.gone && t.kind == k).unwrap_or_else(|| panic!("no {k:?}")) }
fn stand(w: &World, g: Goods) -> usize { w.floor.things.iter().position(|t| t.goods == g).unwrap() }
/// Stands beside a thing and looks at it, and hears what is offered.
fn offer(w: &mut World, i: usize) -> Option<(String, bool)> {
    let t = w.floor.things[i].clone();
    for d in [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
        let (x, y) = (t.x.floor() + 0.5 + d.0, t.y.floor() + 0.5 + d.1);
        let k = w.floor.idx(x, y);
        if !w.floor.tiles[k].open() || w.floor.flags[k] & SOLID != 0 { continue; }
        put(w, x, y);
        step(w, Input { aim: Some((t.y - y).atan2(t.x - x)), ..Default::default() });
        if let Some(p) = w.prompt.as_ref().filter(|p| (p.x, p.y) == (t.x, t.y)) { return Some((p.text.clone(), p.ok)); }
    }
    None
}
fn uses(w: &mut World, i: usize) {
    let o = offer(w, i);
    assert!(o.as_ref().is_some_and(|o| o.1), "{:?} is not to be used: {o:?}", w.floor.things[i].kind);
    let aim = Some(w.player.face);
    step(w, Input { use_: true, aim, ..Default::default() });
}
/// Every gem there is for certain, picked up by hand; what puzzles and the arena pay is taken as spent already.
fn gathers(w: &mut World) {
    // Veins are seen in the dark.
    (w.player.lamp_up, w.player.raise) = (false, 0.);
    for t in &mut w.floor.things { if matches!(t.kind, ThingKind::Plinth | ThingKind::Lectern) { t.on = true; } }
    let all: Vec<usize> = w.floor.things.iter().filter(|t| !t.gone && matches!(t.kind, ThingKind::Gem | ThingKind::Vein) && !matches!(w.floor.rooms[t.room].kind, RoomKind::Vault | RoomKind::Secret)).map(|t| t.id).collect();
    for i in all { if !w.floor.things[i].gone { uses(w, i); } }
}
/// A floor as somebody comes to it who has paid at every door, with nobody on it but whoever keeps the stair.
fn on(seed: u32, depth: u32) -> World {
    let mut w = World::new(seed, Delver::ALL[0]);
    while w.depth < depth {
        w.player.gems = w.toll;
        let i = find(&w, ThingKind::Stairs);
        uses(&mut w, i);
        for _ in 0..400 { if w.phase == Phase::Descend { step(&mut w, Input::default()); } }
    }
    w.mobs.retain(|m| m.kind == MobKind::Keeper);
    w
}
/// All of it over the counter, for oil.
fn spent() -> World {
    let mut w = on(seed(3), 1);
    gathers(&mut w);
    assert!(w.player.gems >= w.toll + SPARE_GEMS, "there was enough");
    let oil = stand(&w, Goods::Oil);
    while w.player.gems > 0 { uses(&mut w, oil); }
    w
}

// ---------------------------------------------------------------- floors
#[test]
fn whoever_spends_the_toll_can_still_leave() {
    let mut w = spent();
    let i = find(&w, ThingKind::Stairs);
    let o = offer(&mut w, i).unwrap();
    assert!(o.1, "nothing in the purse, no gem left on the floor, and the stair says: {}", o.0);
}

/// What the Keeper's stair and the shopkeeper say after the only bomb is gone.
fn after_the_bomb(w: &mut World) {
    let i = find(w, ThingKind::Shopkeeper);
    let sells = offer(w, i).is_some_and(|o| o.1 && o.0.to_lowercase().contains("bomb"));
    let i = find(w, ThingKind::Stairs);
    let stair = offer(w, i).unwrap();
    assert!(stair.1 || sells, "no bomb is to be had, and the stair says: {}", stair.0);
}
fn with_the_bomb() -> World {
    let mut w = on(seed(6), 3);
    w.player.items.clear();
    w.player.gems = w.toll + BOMB_PRICE;
    let i = stand(&w, Goods::Bomb);
    uses(&mut w, i);
    assert_eq!((w.player.gems, &w.player.items[..]), (w.toll, &[Item::Bomb][..]));
    w
}
#[test]
fn a_bomb_put_out_with_set_is_not_the_end() {
    let mut w = with_the_bomb();
    let (x, y) = w.floor.exit;
    put(&mut w, x, y);
    step(&mut w, Input::default());
    step(&mut w, Input { slot: 1, ..Default::default() });
    for _ in 0..tuning::item_use::LIGHT.1 { step(&mut w, Input::default()); }
    let bomb = find(&w, ThingKind::Bomb);
    // Looked at from as near as may be, and stilled.
    let b = (w.floor.things[bomb].x, w.floor.things[bomb].y);
    (w.player.ether, w.player.craft.power) = (100., Power::Set);
    let from = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().map(|d| (b.0 + d.0, b.1 + d.1)).find(|p| { let k = w.floor.idx(p.0, p.1); w.floor.tiles[k].open() && w.floor.flags[k] & SOLID == 0 }).unwrap();
    put(&mut w, from.0, from.1);
    let look = Input { aim: Some((b.1 - from.1).atan2(b.0 - from.0)), pitch: -0.9, ..Default::default() };
    for power in [false, true, false] { step(&mut w, Input { power, ..look }); }
    assert!(!w.floor.things[bomb].on && !w.floor.things[bomb].gone, "it is out");
    for _ in 0..600 { step(&mut w, Input::default()); }
    after_the_bomb(&mut w);
}
#[test]
fn a_bomb_that_goes_off_in_another_room_is_not_the_end() {
    let mut w = with_the_bomb();
    let (x, y) = w.floor.start;
    put(&mut w, x, y);
    step(&mut w, Input::default());
    step(&mut w, Input { slot: 1, ..Default::default() });
    for _ in 0..600 { step(&mut w, Input::default()); }
    after_the_bomb(&mut w);
}

/// Boards go from under a thief on its way home: it loses its feet, and what it carried must still be somewhere.
#[test]
fn a_thief_that_falls_does_not_swallow_the_gem() {
    let mut w = World::lab_room(3, gem_core::made::Made::ALL[0]);
    w.mobs.clear();
    let (x, y) = ((w.player.x + 2. * w.player.face.cos()).floor() + 0.5, (w.player.y + 2. * w.player.face.sin()).floor() + 0.5);
    assert!(w.floor.tile(x, y).open() && w.floor.flags[w.floor.idx(x, y)] & SOLID == 0);
    let boards = w.lab_rest(ThingKind::Boards, x, y);
    // It takes the one gem there is, by its own hand.
    let about = |w: &World| w.floor.things.iter().filter(|t| !t.gone).map(|t| match t.kind { ThingKind::Gem => 1, ThingKind::Nest => t.n, _ => 0 }).sum::<i32>() + w.player.gems;
    let was = about(&w);
    w.player.gems = 1;
    let (px, py) = (w.player.x, w.player.y);
    w.lab_beast(MobKind::Cutpurse, px, py);
    let m = w.mobs.last_mut().unwrap();
    (m.gone, m.mode) = (false, Mode::Seek);
    for _ in 0..180 { if w.player.gems == 0 { break; } step(&mut w, Input::default()); }
    assert_eq!((w.player.gems, about(&w)), (0, was), "it has it");
    w.lab_break(boards);
    for _ in 0..180 {
        let m = w.mobs.iter_mut().find(|m| m.kind == MobKind::Cutpurse).unwrap();
        if m.mode == Mode::Stagger { break; }
        (m.x, m.y, m.px, m.py) = (x, y, x, y);
        step(&mut w, Input::default());
    }
    let mode = |w: &World| w.mobs.iter().find(|m| m.kind == MobKind::Cutpurse).map(|m| m.mode);
    assert_eq!(mode(&w), Some(Mode::Stagger), "the boards went from under it");
    // Long enough to come round, and to be home with it if it still has it.
    for _ in 0..60 * 40 { if about(&w) > was { return; } step(&mut w, Input::default()); }
    panic!("the gem is not on the floor, not in the nest and not in the purse; the thief is at {:?}", mode(&w));
}

// ---------------------------------------------------------------- whether it ends
/// Whoever cannot leave and stands still is fetched.
#[test]
fn whoever_stays_is_fetched() {
    let mut w = spent();
    w.player.safe_until = 0.;
    let mut n = 0;
    while w.phase == Phase::Play && n < 60 * 60 * 30 { w.step(&Input::default()); w.events.clear(); n += 1; }
    println!("over after {} s, by {}", n / 60, w.ended_by);
    assert_eq!(w.phase, Phase::Lost, "half an hour, and nothing came of it");
}
/// And so ought whoever goes round in a ring: the Reaper is slower than a sprint, and somebody who turns away from it in time is
/// not to be caught by it alone.
#[test]
fn whoever_runs_in_a_ring_is_fetched_as_well() {
    // An empty piece of floor, five tiles across.
    let (mut w, at) = (0..200).find_map(|n| {
        let w = World::new(seed(n), Delver::ALL[0]);
        let f = &w.floor;
        let free = |x: i32, y: i32| { let k = (y * f.w + x) as usize; f.tiles[k] == Tile::Floor && f.flags[k] & SOLID == 0 && !f.things.iter().any(|t| !t.gone && (t.x as i32, t.y as i32) == (x, y)) };
        let at = (4..f.h - 4).flat_map(|y| (4..f.w - 4).map(move |x| (x, y))).find(|(x, y)| (-3..=3).all(|j| (-3..=3).all(|i| free(x + i, y + j))))?;
        Some((w, (at.0 as f32 + 0.5, at.1 as f32 + 0.5)))
    }).expect("there is such a place");
    w.player.gems = 0;
    put(&mut w, at.0 + 2.6, at.1);
    let mut way = 1.;
    w.player.safe_until = 0.;
    let (mut came, mut struck) = (None, 0);
    for n in 0..60 * 60 * 30 {
        if w.phase != Phase::Play { break; }
        // Nobody else is asked: what is fast or walks can be fought, and this cannot.
        w.mobs.retain(|m| m.kind == MobKind::Reaper);
        if came.is_none() && !w.mobs.is_empty() { came = Some(n / 60); }
        let (dx, dy) = (w.player.x - at.0, w.player.y - at.1);
        let a = dy.atan2(dx);
        // Whichever way round leads away from it.
        if let Some(m) = w.mobs.first() { let (ax, ay) = (w.player.x - m.x, w.player.y - m.y); if ax.hypot(ay) < 4. { let along = -a.sin() * ax + a.cos() * ay; if along * way < -0.3 { way = -way; } } }
        let a = a + 0.4 * way;
        let (tx, ty) = (at.0 + a.cos() * 2.6 - w.player.x, at.1 + a.sin() * 2.6 - w.player.y);
        let d = tx.hypot(ty);
        w.step(&Input { mx: tx / d, my: ty / d, sprint: true, ..Default::default() });
        struck += w.events.iter().filter(|e| e.kind == Ev::ReaperStrikes).count();
        w.events.clear();
    }
    println!("the Reaper came after {came:?} s, struck {struck} times; lives {}, {:?}", w.player.lives, w.phase);
    assert!(came.is_some());
    assert_eq!(w.phase, Phase::Lost, "half an hour in a ring; the Reaper came after {came:?} s and struck {struck} times");
}

// ---------------------------------------------------------------- the last fight
fn crown() -> World { let mut w = World::lab_crown(3, 0); while w.phase == Phase::Descend { step(&mut w, Input::default()); } w }
/// The worst that can be brought to it: a sword with no edge, no powder and no ether. Every blow is still felt, wherever it lands.
#[test]
fn a_blunt_sword_is_enough_for_the_crown() {
    let mut w = crown();
    w.lab_gear(9., false, true);
    (w.player.charges, w.player.ether, w.player.weapon) = (0, 0., Weapon::Sword);
    let (mut blows, mut least, mut n) = (0, i32::MAX, 0);
    while w.phase == Phase::Play && n < 60 * 60 * 10 {
        n += 1;
        let was = w.boss.as_ref().map_or(0, |b| b.hp);
        let (bx, by) = w.boss.as_ref().map_or((13.5, 12.5), |b| (b.x, b.y));
        let (dx, dy) = (bx - w.player.x, by - w.player.y);
        let d = dx.hypot(dy).max(0.01);
        let go = if d > 2. { 1. } else { 0. };
        w.player.safe_until = f32::MAX;
        w.step(&Input { mx: dx / d * go, my: dy / d * go, aim: Some(dy.atan2(dx)), pitch: [-0.4, 0., 0.3][n / 200 % 3], attack: true, ..Default::default() });
        let hit = w.events.iter().any(|e| e.kind == Ev::Hit);
        w.events.clear();
        let m = w.mobs.iter().find(|m| m.kind == MobKind::Crown);
        if let Some(m) = m && hit && was > 0 && m.hp < was { least = least.min(was - m.hp); }
        if hit { blows += 1; }
    }
    println!("{blows} blows, the least of them {least}, {} s", n / 60);
    assert_eq!(w.phase, Phase::Won);
}
/// Without its crown it goes by what it hears, and somebody who stands still is not heard. No Reaper comes there either.
#[test]
fn a_blind_crown_does_not_wait_for_ever() {
    // One hit is enough to know that it goes on. With its eyes it does not take long.
    let idle = |w: &mut World| { w.player.safe_until = 0.; let (was, mut n) = (w.player.lives, 0); while w.phase == Phase::Play && w.player.lives == was && n < 60 * 60 * 10 { w.step(&Input::default()); w.events.clear(); n += 1; } n / 60 };
    let mut w = crown();
    put(&mut w, 13.5, 18.5);
    let sees = idle(&mut w);
    assert!(sees < 60, "{sees} s");
    let mut w = crown();
    put(&mut w, 13.5, 18.5);
    w.lab_unhang(Zone::Head);
    // What was heard while that was done is over with.
    for _ in 0..60 * 20 { step(&mut w, Input::default()); }
    assert!(w.mobs.iter().any(|m| m.kind == MobKind::Crown && m.blind()));
    let blind = idle(&mut w);
    assert!(blind < 600, "ten minutes in one room with it, and neither has done a thing; with its eyes it struck after {sees} s");
}

// ---------------------------------------------------------------- going back to it
/// The save is the start of the floor: whoever comes back to one finds all of it there again.
#[test]
fn a_floor_come_back_to_is_whole() {
    let w = spent();
    let r = World::resume(w.checkpoint()).expect("its own save");
    let free = r.floor.things.iter().filter(|t| !t.gone && matches!(t.kind, ThingKind::Gem | ThingKind::Vein) && !matches!(r.floor.rooms[t.room].kind, RoomKind::Vault | RoomKind::Secret)).count() as i32;
    assert!(free + r.player.gems >= r.toll + SPARE_GEMS);
    let w = with_the_bomb();
    let mut r = World::resume(w.checkpoint()).expect("its own save");
    r.player.gems = BOMB_PRICE;
    let i = stand(&r, Goods::Bomb);
    assert!(offer(&mut r, i).is_some_and(|o| o.1), "the bomb is on the counter again");
}
