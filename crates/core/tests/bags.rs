//! The satchel comes off the back, stands open with what was in it, and goes on again.

use gem_core::map::*;
use gem_core::*;

const ALL: [Item; 9] = [Item::Healing, Item::Bomb, Item::Snare, Item::Rattle, Item::Bomb, Item::Mapping, Item::Healing, Item::Rattle, Item::Gloom];
fn lab(items: &[Item]) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.items, w.player.gaps, w.player.slots) = (items.to_vec(), 0, 16);
    stand(&mut w, 6.5, 7.5);
    look(&mut w, 0., 0.);
    w
}
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
fn step(w: &mut World, i: Input) { w.step(&i); w.audit().unwrap(); }
fn look(w: &mut World, aim: f32, pitch: f32) { step(w, Input { aim: Some(aim), pitch, ..Default::default() }); }
/// Looks at a thing on the floor, or in the satchel.
fn at(w: &mut World, i: usize) -> Input {
    let (_, m, _) = w.goods_lie(i).unwrap();
    let (dx, dy) = (m.0 - w.player.x, m.1 - w.player.y);
    Input { aim: Some(dy.atan2(dx)), pitch: ((m.2 - 1.35) / dx.hypot(dy)).atan(), ..Default::default() }
}
fn bag(w: &mut World) { step(w, Input { aim: Some(w.player.face), bag: true, ..Default::default() }); }
fn places(w: &World) -> Vec<Option<Item>> { (0..16).map(|k| w.player.at(k)).collect() }
fn satchel(w: &World) -> usize { w.floor.things.iter().find(|t| t.kind == ThingKind::Satchel && !t.gone).expect("a satchel").id }

#[test]
fn off_and_on_again_everything_is_in_its_place() {
    let mut w = lab(&ALL);
    // One place in the belt and one in the satchel are empty.
    for k in [2, 6] { step(&mut w, Input { aim: Some(std::f32::consts::PI), pitch: 0.2, slot: k + 1, toss: true, ..Default::default() }); }
    look(&mut w, 0., 0.);
    let had = places(&w);
    bag(&mut w);
    assert!(!w.player.wears_satchel() && w.player.slots == 4 && w.player.items.len() == 3, "the belt stays");
    let i = satchel(&w);
    assert_eq!(w.satchel_holds(i).len(), 4);
    for _ in 0..300 { look(&mut w, 0., -0.7); }
    assert_eq!(w.satchel_holds(i).len(), 4, "it all stays where it was put");
    bag(&mut w);
    assert!(w.player.wears_satchel() && places(&w) == had, "{:?} was {had:?}", places(&w));
    assert!(!w.floor.things.iter().any(|t| t.kind == ThingKind::Satchel && !t.gone));
}
#[test]
fn what_one_points_at_is_taken_out_and_the_belt_goes_in() {
    let mut w = lab(&ALL);
    step(&mut w, Input { aim: Some(0.), pitch: 0.2, slot: 1, toss: true, ..Default::default() });
    bag(&mut w);
    let i = satchel(&w);
    for (k, _) in w.satchel_holds(i) {
        let see = at(&mut w, k);
        step(&mut w, see);
        let item = Item::from_index(w.floor.things[k].n as usize).unwrap();
        let said = w.prompt.clone().expect("something to do");
        assert!(said.ok && (said.x, said.y) == (w.floor.things[k].x, w.floor.things[k].y), "{item:?}: {}", said.text);
        let many = w.satchel_holds(i).len();
        step(&mut w, Input { use_: true, ..see });
        assert!(w.player.at(0) == Some(item) && w.satchel_holds(i).len() == many - 1, "{item:?} is on the belt");
        // Back in, where one looks.
        step(&mut w, Input { slot: 1, toss: true, ..see });
        assert!(w.player.at(0).is_none() && w.satchel_holds(i).len() == many, "{item:?} is in the satchel again");
    }
    bag(&mut w);
    assert_eq!(w.player.items.len(), ALL.len() - 1);
}
/// Looked over, it is no more in the way than anything else that lies there: what is thrown flies on.
#[test]
fn past_an_open_satchel_it_is_thrown() {
    let mut w = lab(&ALL);
    bag(&mut w);
    let i = satchel(&w);
    let many = w.satchel_holds(i).len();
    let see = Input { aim: Some(0.), pitch: -(1.35f32 / 3.5).atan(), ..Default::default() };
    step(&mut w, see);
    assert!(!w.goes_in());
    step(&mut w, Input { slot: 2, toss: true, ..see });
    for _ in 0..180 { step(&mut w, see); }
    let far = w.floor.things.iter().filter(|t| t.kind == ThingKind::Drop && !t.gone && t.n == Item::Bomb as i32).map(|t| t.x - w.player.x).fold(0., f32::max);
    assert!(w.player.items.len() == 3 && w.satchel_holds(i).len() == many && far > 2.5, "it came down {far} off");
}
/// A deliberate throw lights the fuse on the physical bomb and the fuse survives a save in flight.
#[test]
fn a_thrown_bomb_keeps_its_fuse_and_bursts_where_it_lands() {
    let mut w = lab(&[Item::Bomb]);
    let from = (w.player.x, w.player.y);
    step(&mut w, Input { aim: Some(0.), slot: 1, toss: true, toss_force: 2, ..Default::default() });
    let bomb = w.floor.things.iter().find(|t| t.kind == ThingKind::Bomb && t.on && !t.gone).unwrap().id;
    assert!(w.player.at(0).is_none() && w.goes(bomb));
    let fuse = w.floor.things[bomb].t;
    let (back, _) = World::save_unpack(&w.save_pack());
    let mut w = back.expect("a save with a bomb in flight");
    assert!(w.goes(bomb) && w.floor.things[bomb].t == fuse);
    stand(&mut w, 3.5, 10.5);
    let mut boom = None;
    for _ in 0..240 {
        w.events.clear();
        step(&mut w, Input::default());
        if let Some(e) = w.events.iter().find(|e| e.kind == Ev::Boom) { boom = Some((e.x, e.y)); break; }
    }
    let at = boom.expect("the saved fuse burned to the end");
    let t = &w.floor.things[bomb];
    assert!(t.gone && at == (t.x, t.y) && at.0 - from.0 > 1., "released at {from:?}, burst at {at:?}");
}

/// With a full belt one press still takes it, wherever on it the eyes are: what hung last goes in where it stood.
#[test]
fn a_full_belt_gives_one_thing_for_the_other() {
    let mut w = lab(&ALL);
    bag(&mut w);
    let i = satchel(&w);
    for (k, _) in w.satchel_holds(i) {
        let (_, m, _) = w.goods_lie(k).unwrap();
        // Its middle, and its left and right side as they are seen.
        for side in [-0.06, 0.06, 0.] {
            let (dx, dy) = (m.0 - w.player.x, m.1 - w.player.y);
            let far = dx.hypot(dy);
            step(&mut w, Input { aim: Some(dy.atan2(dx) + side / far), pitch: ((m.2 - 1.35) / far).atan(), ..Default::default() });
            let said = w.prompt.clone().expect("something to do");
            // What stands before it may be met first, but it is always one of them.
            assert!(said.ok && said.text.starts_with("Take ") && said.text.contains("\nfor the "), "{}", said.text);
        }
    }
    let k = w.satchel_holds(i)[0].0;
    let see = at(&mut w, k);
    step(&mut w, see);
    let (many, last, p) = (w.satchel_holds(i).len(), w.player.items.clone(), w.prompt.clone().unwrap());
    let taken = w.floor.things.iter().find(|t| t.kind == ThingKind::Drop && !t.gone && (t.x, t.y) == (p.x, p.y)).unwrap().n;
    step(&mut w, Input { use_: true, ..see });
    assert_eq!((w.satchel_holds(i).len(), w.player.items.len(), w.player.items.iter().any(|i| *i as i32 == taken)), (many, 4, true));
    // The last on the belt that is another thing than the one taken stands there instead.
    let back = *last.iter().rev().find(|i| **i as i32 != taken).unwrap();
    assert!(w.satchel_holds(i).iter().any(|h| w.floor.things[h.0].n == back as i32 && h.1 == 0));
}
/// Whatever it is, all of it is inside the leather, and still in the place it was put in.
#[test]
fn nothing_sticks_out_through_the_leather() {
    use gem_matter::{GRAIN, V, plan};
    for item in Item::ALL.iter().copied() {
        let mut w = lab(&[Item::Bomb, Item::Bomb, Item::Bomb, Item::Bomb, item, item, item, item, item, item, item, item, item, item, item, item]);
        bag(&mut w);
        let i = satchel(&w);
        assert_eq!(w.satchel_holds(i).iter().map(|h| h.1).collect::<Vec<_>>(), (0..12).collect::<Vec<_>>(), "{item:?}");
        let (_, at, turn) = w.goods_lie(i).unwrap();
        let foot = at - turn.go(gem_core::lying::side(gem_matter::Figure::Satchel).mid);
        for (k, _) in w.satchel_holds(i) {
            let (f, at, t) = w.goods_lie(k).unwrap();
            let mut parts = vec![];
            gem_core::lying::posed(f, at, t, &mut parts);
            for s in &plan(f).slots {
                let q = turn.back(parts[s.part as usize].put(s.at) - V(foot.0, foot.1, 0.));
                // Over the hem it may lean out.
                assert!(q.2 > 0.03 && (q.2 > 0.2 || q.0.abs() < 0.465 + GRAIN && q.1.abs() < 0.62 + GRAIN), "{item:?} at {q:?}");
            }
        }
    }
}
#[test]
fn the_world_goes_on_and_it_weighs_where_it_stands() {
    let mut w = lab(&ALL);
    let was = w.time;
    bag(&mut w);
    let i = satchel(&w);
    let (x, y) = (w.floor.things[i].x as i32, w.floor.things[i].y as i32);
    let heavy: f32 = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))).map(|(x, y)| w.weight_lying(x, y, 0., true)).sum();
    assert!(w.time > was && heavy > 1500., "a bomb, a rattle, a flask, two scrolls and the satchel weigh {heavy}");
}
#[test]
fn a_save_and_a_floor_begun_again_know_it() {
    let mut w = lab(&ALL);
    bag(&mut w);
    let mut again = World::save_unpack(&w.save_pack()).0.expect("a save");
    let i = satchel(&again);
    assert_eq!(again.satchel_holds(i).len(), 5);
    stand(&mut again, w.player.x, w.player.y);
    bag(&mut again);
    assert_eq!(places(&again)[..9], ALL.map(Some));
}
/// Whoever begins the floor again has what stood in the satchel, for it was not used.
#[test]
fn what_stands_in_it_is_not_spent() {
    let mut w = World::new(3, Delver::Vagrant);
    w.player.items = ALL.to_vec();
    w.lab_checkpoint();
    bag(&mut w);
    if w.player.wears_satchel() { panic!("{}", w.notice); }
    let again = World::resume(&w.checkpoint_now()).expect("a floor begun again");
    let mut had = again.player.items.clone();
    let mut all = ALL.to_vec();
    (had.sort_by_key(|i| *i as usize), all.sort_by_key(|i| *i as usize));
    assert!(again.player.slots == 16 && had == all, "{had:?}");
}
#[test]
fn it_is_not_set_down_into_a_wall_or_off_an_edge() {
    let mut w = lab(&ALL);
    let (mut off, mut kept) = (0, 0);
    for y in 1..w.floor.h - 1 { for x in 1..w.floor.w - 1 { for a in 0..8 {
        let k = (y * w.floor.w + x) as usize;
        if !w.floor.tiles[k].open() || w.floor.flags[k] & SOLID != 0 { continue; }
        stand(&mut w, x as f32 + 0.5, y as f32 + 0.5);
        look(&mut w, a as f32 * 0.785, 0.);
        bag(&mut w);
        if w.player.wears_satchel() { kept += 1; continue; }
        off += 1;
        let i = satchel(&w);
        for (t, _) in w.satchel_holds(i) { let t = &w.floor.things[t]; assert!(w.floor.tiles[w.floor.idx(t.x, t.y)].open()); }
        assert_eq!(w.satchel_holds(i).len(), 5, "at {x} {y}, {a}");
        bag(&mut w);
        assert_eq!(w.player.items.len(), ALL.len());
    } } }
    println!("{off} times off, {kept} times no room");
    assert!(off > kept * 4);
}
/// Two that are thrown one after the other meet in the air and come down into it: then they are in it, and stand there like the rest.
#[test]
fn what_falls_into_it_is_in_it() {
    let mut w = lab(&ALL);
    let had = w.player.items.len();
    for k in [2, 6] { step(&mut w, Input { aim: Some(0.), pitch: 0.2, slot: k + 1, toss: true, ..Default::default() }); }
    bag(&mut w);
    let i = satchel(&w);
    assert_eq!(w.satchel_holds(i).len(), 4);
    for _ in 0..300 { look(&mut w, 0., -0.7); }
    let mut places: Vec<usize> = w.satchel_holds(i).iter().map(|h| h.1).collect();
    places.dedup();
    assert_eq!(places.len(), 6, "each in a place of its own");
    bag(&mut w);
    assert!(w.player.wears_satchel() && w.player.items.len() == had, "nothing is lost");
}
fn spilt(w: &World, s: gem_matter::Stuff) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| c.deep).sum() }
/// Leather keeps no blast out. The flask is in sherds and what it held lies there; what is not glass is all there still.
#[test]
fn a_blast_breaks_a_flask_in_the_satchel_and_its_water_is_on_the_floor() {
    for (item, stuff) in [(Item::Healing, gem_matter::Stuff::Balm), (Item::Dread, gem_matter::Stuff::Venom)] {
        let mut w = lab(&[Item::Rattle, Item::Rattle, Item::Rattle, Item::Rattle, item, Item::Snare]);
        bag(&mut w);
        let i = satchel(&w);
        let (flask, snare) = (w.satchel_holds(i)[0].0, w.satchel_holds(i)[1].0);
        let (x, y) = (w.floor.things[flask].x, w.floor.things[flask].y);
        assert_eq!(spilt(&w, stuff), 0.);
        w.player.safe_until = 1e9;
        { let b = w.floor.add_thing(ThingKind::Bomb, x + 0.5, y, 0); (b.on, b.t) = (true, 0.01); }
        let mut most = 0f32;
        for _ in 0..60 { look(&mut w, 0., -0.7); most = most.max(spilt(&w, stuff)); }
        assert!(w.floor.things[flask].gone, "{item:?} stood through a blast half a tile off");
        assert!(most > 0.5, "{most} of {stuff:?} ran out of {item:?}");
        assert!(!w.floor.things[snare].gone, "iron does not break");
    }
}
/// Let down by hand, laid in the satchel or tossed to a place that is looked at, it is whole and dry outside.
#[test]
fn a_flask_set_down_with_care_stays_whole() {
    for far in [0.8f32, 2., 3.5, 5.] {
        let mut w = lab(&[Item::Healing]);
        let see = Input { aim: Some(0.), pitch: -(1.35f32 / far).atan(), ..Default::default() };
        step(&mut w, see);
        step(&mut w, Input { slot: 1, toss: true, ..see });
        for _ in 0..240 { step(&mut w, see); }
        assert!(w.player.items.is_empty() && drops(&w) == 1 && spilt(&w, gem_matter::Stuff::Balm) == 0., "tossed {far} off");
    }
    let mut w = lab(&[Item::Rattle, Item::Rattle, Item::Rattle, Item::Rattle, Item::Healing]);
    let had = places(&w);
    bag(&mut w);
    for _ in 0..120 { look(&mut w, 0., -0.7); }
    bag(&mut w);
    assert!(places(&w) == had && spilt(&w, gem_matter::Stuff::Balm) == 0.);
}
/// Flung down as fast as anything falls in here, some do not stand that: it hangs on how each turns as it lands.
#[test]
fn a_flask_that_comes_down_hard_breaks() {
    let mut w = lab(&[]);
    let all: Vec<usize> = (0..6).map(|k| w.lab_goods(ThingKind::Drop, 9.5 + (k % 2) as f32, 5.5 + (k / 2) as f32, 1.2, gem_matter::V(0., 0., -9.))).collect();
    let mut most = 0f32;
    for _ in 0..60 { look(&mut w, 0., 0.); most = most.max(spilt(&w, gem_matter::Stuff::Balm)); }
    assert!(all.iter().any(|i| w.floor.things[*i].gone) && most > 0.5, "{most} ran out");
}
fn drops(w: &World) -> usize { w.floor.things.iter().filter(|t| t.kind == ThingKind::Drop && !t.gone).count() }
/// A boot in an open satchel sends out what stands nearest to it. The rest stays, and so does the satchel.
#[test]
fn a_kick_empties_part_of_an_open_satchel_and_nothing_is_lost() {
    let mut w = lab(&ALL);
    bag(&mut w);
    let i = satchel(&w);
    let (had, many, stood) = (w.satchel_holds(i).len(), drops(&w), (w.floor.things[i].x, w.floor.things[i].y));
    for k in 0..600 { step(&mut w, Input { aim: Some(0.), kick: k == 0, ..Default::default() }); }
    let left = w.satchel_holds(i).len();
    assert!(0 < left && left < had, "{left} of {had} are still in it");
    assert!(drops(&w) == many && (w.floor.things[i].x, w.floor.things[i].y) == stood);
    assert!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Drop && !t.gone).all(|t| !w.goes(t.id) && w.floor.tile(t.x, t.y).open()), "each lies where it can be got at");
    bag(&mut w);
    assert!(w.player.wears_satchel() && w.player.items.len() == 4 + left);
}
/// Whoever sorts it beside a foe pays for that in more than hearts. Out of reach of it nothing happens to it.
#[test]
fn a_blow_taken_over_the_open_satchel_spills_it() {
    for (near, from) in [(true, (6.5, 8.5)), (false, (11.5, 7.5))] {
        let mut w = lab(&ALL);
        bag(&mut w);
        let i = satchel(&w);
        let (had, many, stood) = (w.satchel_holds(i).len(), drops(&w), (w.floor.things[i].x, w.floor.things[i].y));
        if !near { stand(&mut w, 12.5, 7.5); }
        let id = w.lab_guard(from.0, from.1, false);
        let to = (w.player.y - from.1).atan2(w.player.x - from.0);
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        m.face = to;
        m.set(Mode::Windup);
        // Nothing hurts whoever has just been set down.
        w.player.safe_until = 0.;
        let struck = (0..90).any(|_| { step(&mut w, Input::default()); w.events.iter().any(|e| e.kind == Ev::Hurt) });
        assert!(struck, "it never hit, near {near}");
        w.mobs.clear();
        let left = w.satchel_holds(i).len();
        assert!(if near { 0 < left && left < had } else { left == had }, "near {near}: {left} of {had} are still in it");
        for _ in 0..600 { step(&mut w, Input::default()); }
        assert!(drops(&w) == many && (w.floor.things[i].x, w.floor.things[i].y) == stood && !w.player.wears_satchel(), "near {near}");
        assert!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Drop && !t.gone).all(|t| !w.goes(t.id) && w.floor.tile(t.x, t.y).open()), "each lies where it can be got at");
    }
}
/// A blade or a boot in an open satchel shakes out some of it and a blast more, and nothing is lost but the flask that a blast breaks.
#[test]
fn a_blow_spares_it_and_a_blast_does_not_lose_anything() {
    let mut w = lab(&ALL);
    bag(&mut w);
    let i = satchel(&w);
    let (holds, many) = (w.satchel_holds(i), drops(&w));
    for pitch in [-0.9, -0.7, -0.5] { for kick in [false, true] {
        let mut w = lab(&ALL);
        bag(&mut w);
        let i = satchel(&w);
        for k in 0..400 { step(&mut w, Input { aim: Some(0.), pitch, attack: k == 0 && !kick, kick: k == 0 && kick, ..Default::default() }); }
        assert!(w.satchel_holds(i).len() < holds.len(), "looked down {pitch}, kicked {kick}: it all stayed in");
        assert_eq!(drops(&w), many, "looked down {pitch}, kicked {kick}");
    } }
    let glass: Vec<usize> = holds.iter().map(|h| h.0).filter(|k| w.floor.things[*k].n == Item::Healing as i32).collect();
    w.player.safe_until = 1e9;
    let (x, y) = (w.floor.things[i].x + 0.9, w.floor.things[i].y);
    { let b = w.floor.add_thing(ThingKind::Bomb, x, y, 0); (b.on, b.t) = (true, 0.01); }
    for _ in 0..400 { look(&mut w, 0., -0.7); }
    assert!(glass.len() == 1 && w.floor.things[glass[0]].gone, "the flask is broken");
    assert_eq!(drops(&w), many - 1, "and all the rest is there");
    assert!(w.satchel_holds(i).len() < holds.len() - 1, "the blast moves them");
    // Each stands in the leather, or lies on the floor and not over it.
    for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Drop && !t.gone) {
        let (f, m, turn) = w.goods_lie(t.id).expect("it lies");
        let mut parts = vec![];
        lying::posed(f, m, turn, &mut parts);
        let foot = gem_matter::plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at).2).fold(9., f32::min);
        let on = if w.satchel_at(t.x, t.y).is_some() { 0.06 } else { 0. };
        assert!((foot - on).abs() < 0.12, "{f:?} at {} {} is {foot} up", t.x, t.y);
    }
    let left = w.satchel_holds(i).len();
    bag(&mut w);
    assert!(w.player.wears_satchel() && w.player.items.len() == 4 + left);
}

// ------------------------------------------------------------ and the stair
/// Before the stair down, looking at it, with gems for the door.
fn at_the_stair(w: &mut World) -> Input {
    let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < 8 && !t.gone).expect("a stair").clone();
    w.mobs.clear();
    w.player.gems = w.toll;
    let (dx, dy) = s.out();
    // Approach the cut from its front. A nearby cleat can own the prompt
    // when the first open tile is beside the stair instead of in front of it.
    for fore in [0.85, 1.15, 1.45] {
        for side in [0., -0.3, 0.3] {
            let at = (s.x + fore * dx - side * dy, s.y + fore * dy + side * dx);
            let tile = w.floor.idx(at.0, at.1);
            if w.floor.tiles[tile] != Tile::Floor || w.floor.flags[tile] & SOLID != 0 { continue; }
            w.player.room = w.floor.room_of(at.0, at.1);
            w.lab_stand(at.0, at.1);
            for pitch in [-0.4, -0.2, 0.] {
                let input = Input { aim: Some((s.y - at.1).atan2(s.x - at.0)), pitch, ..Default::default() };
                step(w, input);
                if w.prompt.as_ref().is_some_and(|p| p.ok && p.text.to_ascii_lowercase().contains("go down")) {
                    return input;
                }
            }
        }
    }
    panic!("cannot look at the stair on seed {} at {},{}: {:?}", w.seed, s.x, s.y, w.prompt);
}
/// Off, before the stair, wherever there is room.
fn without_it(w: &mut World) {
    let (x, y) = w.floor.start;
    stand(w, x, y);
    for k in 0..16 { if w.player.wears_satchel() { look(w, k as f32 * 0.4, 0.); bag(w); } }
    assert!(!w.player.wears_satchel(), "{}", w.notice);
}
#[test]
fn the_stair_says_so_once_and_it_stands_by_the_next_one() {
    for seed in [3, 8, 21] {
        let mut w = World::new(seed, Delver::Vagrant);
        (w.player.items, w.player.gaps) = (ALL.to_vec(), 0);
        w.player.weapons.push(Weapon::Bow);
        at_the_stair(&mut w);
        assert!(!w.prompt.as_ref().unwrap().text.contains("satchel"), "nothing to be said while it is worn");
        without_it(&mut w);
        let kept: Vec<Option<Item>> = places(&w)[..4].to_vec();
        let i = satchel(&w);
        assert_eq!(w.satchel_arm(i), Some(Weapon::Bow));
        let stood: Vec<(Item, usize)> = w.satchel_holds(i).into_iter().map(|(t, k)| (Item::from_index(w.floor.things[t].n as usize).unwrap(), k)).collect();
        w.events.clear();
        let see = at_the_stair(&mut w);
        let warned = |w: &World| w.events.iter().filter(|e| e.kind == Ev::Satchel && e.n == 3.).count();
        assert!(w.prompt.as_ref().unwrap().text.ends_with(", without your satchel") && w.notice.contains("satchel") && warned(&w) == 1, "{:?} {}", w.prompt, w.notice);
        for _ in 0..60 { step(&mut w, see); }
        assert_eq!(warned(&w), 1, "once is enough");
        step(&mut w, Input { use_: true, ..see });
        assert_eq!(w.depth, 2);
        // A save, and the floor begun again, know of it too.
        for w in [World::resume(w.checkpoint()).expect("begun again"), World::save_unpack(&w.save_pack()).0.expect("a save"), w] {
            let i = satchel(&w);
            assert_eq!(w.satchel_arm(i), Some(Weapon::Bow));
            let (t, s) = (&w.floor.things[i], w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < 8).unwrap());
            assert!((t.x - s.x).hypot(t.y - s.y) < 6., "seed {seed}: {} {} and the stair {} {}", t.x, t.y, s.x, s.y);
            let now: Vec<(Item, usize)> = w.satchel_holds(i).into_iter().map(|(t, k)| (Item::from_index(w.floor.things[t].n as usize).unwrap(), k)).collect();
            assert!(now == stood && !w.player.wears_satchel() && places(&w)[..4] == kept[..], "seed {seed}: {now:?}, it was {stood:?}");
            w.audit().unwrap();
        }
    }
}
/// Where places stay as they were left it is left like everything else.
#[test]
fn where_places_stay_it_stays() {
    let mut w = World::new(3, Delver::Vagrant);
    w.ways.above = true;
    w.set_stays(true);
    (w.player.items, w.player.gaps) = (ALL.to_vec(), 0);
    without_it(&mut w);
    let i = satchel(&w);
    let at = (w.floor.things[i].x, w.floor.things[i].y);
    w.lab_goes(2);
    assert!(!w.floor.things.iter().any(|t| t.kind == ThingKind::Satchel));
    w.lab_goes(1);
    let i = satchel(&w);
    assert!((w.floor.things[i].x, w.floor.things[i].y) == at && w.satchel_holds(i).len() == 5);
}

#[test]
fn the_hand_moves_real_things_between_the_belt_and_the_open_leather() {
    use gem_core::tape::Between;
    let mut w = lab(&ALL);
    bag(&mut w);
    let i = w.open_pack().unwrap();
    let move_it = |w: &mut World, from, to, item| {
        let act = Between::Pack(i, from, to, item);
        let read = Between::from_text(&act.text()).unwrap();
        assert_eq!(act, read);
        read.on(w);
        w.audit().unwrap();
    };
    let there = |w: &World, slot| w.satchel_holds(i).into_iter().find(|h| h.1 + 4 == slot).map(|h| h.0);
    move_it(&mut w, 0, 15, ALL[0]);
    let k = there(&w, 15).unwrap();
    assert_eq!((w.player.at(0), w.floor.things[k].n), (None, ALL[0] as i32));
    move_it(&mut w, 15, 5, ALL[0]);
    assert_eq!(there(&w, 5), Some(k));
    move_it(&mut w, 5, 2, ALL[0]);
    assert_eq!(w.player.at(2), Some(ALL[0]));
    assert_eq!(w.floor.things[there(&w, 5).unwrap()].n, ALL[2] as i32);
    move_it(&mut w, 15, 0, ALL[5]);
    assert_eq!(w.player.at(0), Some(ALL[5]));
    assert!(!w.move_in_pack(i, 0, 9, ALL[0]));
    assert!(!w.move_in_pack(i, 1, usize::MAX, ALL[1]));
    stand(&mut w, 12.5, 7.5);
    assert!(!w.move_in_pack(i, 1, 9, ALL[1]));
    stand(&mut w, 6.5, 7.5);
    bag(&mut w);
    let mut want = ALL;
    want.swap(0, 5);
    want.swap(2, 5);
    assert_eq!(w.player.items, want);
}

#[test]
fn cycling_weapons_leaves_the_arm_on_the_grounded_bag() {
    let mut w = lab(&ALL);
    let (held, back, hip) = (Weapon::Spear, Weapon::Bow, Weapon::Pistol);
    w.player.weapon = held;
    w.player.weapons = vec![held, back, hip];
    assert_eq!(held.sling(), None);
    assert_eq!(w.player.slung_arms(), [Some(hip), Some(back)]);
    let heavy = w.player.carried_kg(None);
    bag(&mut w);
    let i = satchel(&w);
    assert_eq!(w.satchel_arm(i), Some(back));
    assert!(heavy - w.player.carried_kg(w.arm_on_floor()) >= back.carry_kg());
    assert_eq!(w.player.weapon, held);
    assert!(!w.equip(back).is_empty());
    step(&mut w, Input { next: true, ..Default::default() });
    assert_eq!(w.player.weapon, hip);
    let mut w = World::save_unpack(&w.save_pack()).0.expect("the grounded satchel saves");
    assert_eq!(w.arm_on_floor(), Some(back));
    bag(&mut w);
    assert!(w.equip(back).is_empty());
    assert_eq!(w.player.weapon, back);
}

#[test]
fn the_weapon_can_be_drawn_into_either_hand_while_the_satchel_stays_open() {
    use gem_core::wield::{DrawFrom, Hand};
    for hand in Hand::ALL {
        let mut w = lab(&ALL);
        let (old, arm) = (Weapon::Sword, Weapon::Bow);
        w.player.weapon = old;
        w.player.weapons = vec![old, arm];
        assert!(w.player.strap(arm));
        bag(&mut w);
        let i = w.open_pack().unwrap();
        let pockets = w.satchel_holds(i);
        stand(&mut w, 12.5, 7.5);
        assert!(!w.equip_in(hand, arm).is_empty());
        assert_eq!(w.satchel_arm(i), Some(arm));
        stand(&mut w, 6.5, 7.5);
        w.events.clear();
        let said = w.equip_in(hand, arm);
        assert!(said.is_empty(), "{hand:?}: {said}");
        assert_eq!(w.player.weapon_hand(), hand);
        assert_eq!(w.player.visible_weapon_in(hand), Some(arm));
        assert_eq!(w.satchel_arm(i), None);
        assert_eq!(w.open_pack(), Some(i));
        assert_eq!(w.satchel_holds(i), pockets);
        let draws = w.events.iter().filter_map(|e| e.weapon_draw()).collect::<Vec<_>>();
        let take = w.events.iter().filter_map(|e| e.floor_pickup()).collect::<Vec<_>>();
        assert_eq!(draws.len(), 1);
        assert_eq!((draws[0].hand, draws[0].weapon, draws[0].from), (hand, arm, DrawFrom::Floor));
        assert_eq!(take.len(), 1);
        assert_eq!((take[0].seat, take[0].hand, take[0].weapon), (0, hand, arm));
        let copy = World::save_unpack(&w.save_pack()).0.expect("the open satchel saves after the draw");
        assert_eq!(copy.satchel_arm(i), None);
        assert_eq!(copy.player.visible_weapon_in(hand), Some(arm));
        assert_eq!(copy.satchel_holds(i), pockets);
        w.audit().unwrap();
    }
}

#[test]
fn the_grounded_satchel_keeps_its_weapon_until_the_chosen_hand_can_draw_it() {
    use gem_core::wield::{DrawFrom, Hand};

    let mut w = lab(&ALL);
    let (old, arm) = (Weapon::Sword, Weapon::Bow);
    w.player.weapon = old;
    w.player.weapons = vec![old, arm];
    bag(&mut w);
    let i = w.open_pack().unwrap();
    let pockets = w.satchel_holds(i);
    let burden = w.player.carried_kg(w.arm_on_floor());
    stand(&mut w, 12.5, 7.5);
    assert_eq!(w.assign_loadout(Hand::Left, arm), "Get closer to your satchel first.");
    assert_eq!(w.satchel_arm(i), Some(arm));
    assert_eq!(w.player.weapon_in(Hand::Right), Some(old));

    stand(&mut w, 6.5, 7.5);
    w.events.clear();
    assert!(w.assign_loadout(Hand::Left, arm).is_empty());
    assert_eq!(w.player.visible_weapon_in(Hand::Left), Some(arm));
    assert_eq!(w.player.weapon_in(Hand::Right), None);
    assert_eq!(w.satchel_arm(i), None);
    assert_eq!(w.satchel_holds(i), pockets);
    assert!((w.player.carried_kg(w.arm_on_floor()) - burden - arm.carry_kg()).abs() < 0.0001);
    assert!(w.events.iter().any(|e| e.weapon_draw().is_some_and(|e| e.from == DrawFrom::Floor)));
    assert!(w.events.iter().any(|e| e.floor_pickup().is_some_and(|e| e.hand == Hand::Left)));
    w.audit().unwrap();
}
