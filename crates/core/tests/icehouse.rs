//! Sleepers and things in blocks of ice, on a skin of ice over water.

use gem_core::made::Made;
use gem_core::map::*;
use gem_core::*;
use gem_matter::Stuff;

const SEEDS: u32 = 8;
type P = (f32, f32);
// The lab searches as many as 600 floors. Remember just the seed for the next law.
fn world(s: u32) -> World {
    use std::sync::OnceLock;
    static ROOMS: [OnceLock<u32>; SEEDS as usize] = [const { OnceLock::new() }; SEEDS as usize];
    let room = &ROOMS[s as usize];
    let w = World::lab_room(room.get().copied().unwrap_or(s * 100), Made::Icehouse);
    let _ = room.set(w.floor.seed);
    w
}
fn worlds() -> impl Iterator<Item = World> { (0..SEEDS).map(world) }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn room(w: &World) -> usize { w.floor.made.iter().find(|m| m.what == Made::Icehouse).unwrap().room }
/// Steps on, the player standing where they are.
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(&Input { aim: Some(w.player.face), ..Default::default() }); w.audit().unwrap(); } }
fn stand(w: &mut World, p: P) { let z = w.floor.ground_at(p.0, p.1); let q = &mut w.player; (q.z, q.pz, q.vz, q.stood) = (z, z, 0., p); (q.x, q.y, q.px, q.py, q.vx, q.vy) = (p.0, p.1, p.0, p.1, 0., 0.); }
/// Walks there in a straight line, for so long at most. Whether they arrived.
fn walk(w: &mut World, to: P, s: f32, sprint: bool) -> bool {
    for _ in 0..(s * 60.) as u32 {
        let (dx, dy) = (to.0 - w.player.x, to.1 - w.player.y);
        let d = dx.hypot(dy);
        if d < 0.15 { return true; }
        w.step(&Input { mx: dx / d, my: dy / d, sprint, ..Default::default() });
        w.audit().unwrap();
    }
    false
}
fn act(w: &mut World, weapon: Weapon, at: P, pitch: f32) {
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    w.equip(weapon);
    (w.player.ready_at, w.player.charges) = (0., 5);
    let aim = Some((at.1 - w.player.y).atan2(at.0 - w.player.x));
    w.step(&Input { attack: true, aim, pitch, ..Default::default() });
    for _ in 0..40 { w.step(&Input { aim, pitch, ..Default::default() }); w.audit().unwrap(); }
}
fn blocks(w: &World) -> Vec<usize> { w.floor.things.iter().enumerate().filter(|(_, t)| t.kind == ThingKind::Icefast && !t.gone).map(|t| t.0).collect() }
/// A block with somebody in it, and who.
fn held(w: &World) -> (usize, u32) { blocks(w).into_iter().find(|&i| w.floor.things[i].n > 0).map(|i| (i, w.floor.things[i].n as u32 - 1)).expect("somebody is in the ice") }
fn at(w: &World, i: usize) -> P { (w.floor.things[i].x, w.floor.things[i].y) }
fn mob(w: &World, id: u32) -> &Mob { w.mobs.iter().find(|m| m.id == id).unwrap() }
/// A swing at the ice underfoot, whichever way nothing else is in its way.
fn crack(w: &mut World, p: P) { stand(w, p); for k in 0..8 { let a = k as f32 * std::f32::consts::FRAC_PI_4; if !w.wades(p.0, p.1) { act(w, Weapon::Sword, (p.0 + a.cos() * 0.3, p.1 + a.sin() * 0.3), -1.2); } } }
fn iced(w: &World) -> Vec<P> { (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Water && w.floor.room_at[i] == room(w) as i16).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).filter(|p| w.pools.at(p.0, p.1).is_some_and(|c| c.0 == Stuff::Ice)).collect() }
fn sunk(w: &World) -> usize { w.floor.things.iter().position(|t| t.kind == ThingKind::Sunk).expect("something is under it") }
fn dry(w: &World, p: P) -> bool { let i = w.floor.idx(p.0, p.1); w.floor.room_at[i] == room(w) as i16 && w.floor.flags[i] & SOLID == 0 && w.floor.tiles[i] == Tile::Floor && !w.floor.things.iter().any(|t| !t.gone && is_trap(t.kind) && w.floor.idx(t.x, t.y) == i) }
/// Goes there a tile at a time, over dry floor and, if they may be `wet`, water.
fn go(w: &mut World, to: P, wet: bool) -> bool { path(w, to, wet).is_some_and(|p| p.into_iter().all(|p| walk(w, p, 5., false))) }
/// Just inside each door of the room.
fn ways(w: &World) -> Vec<P> { let r = room(w); w.floor.doors.iter().filter(|d| d.kind == DoorKind::Door && (d.room == r || d.other == r)).filter_map(|d| { let (x, y) = d.center(); [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].map(|o| ((x + o.0).floor() + 0.5, (y + o.1).floor() + 0.5)).into_iter().find(|p| dry(w, *p)) }).collect() }
fn path(w: &World, to: P, wet: bool) -> Option<Vec<P>> {
    let mid = |i: usize| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5);
    let ok = |i: usize| { let p = mid(i); dry(w, p) || wet && w.floor.tiles[i] == Tile::Water && w.floor.flags[i] & SOLID == 0 };
    let (s, e) = (w.floor.idx(w.player.x, w.player.y), w.floor.idx(to.0, to.1));
    let mut from = vec![usize::MAX; w.floor.tiles.len()];
    let mut q = std::collections::VecDeque::from([s]);
    from[s] = s;
    while let Some(i) = q.pop_front() { for d in [1, -1, w.floor.w, -w.floor.w] { let n = (i as i32 + d) as usize; if from[n] == usize::MAX && ok(n) { from[n] = i; q.push_back(n); } } }
    if from[e] == usize::MAX { return None; }
    let mut path = vec![e];
    while *path.last().unwrap() != s { path.push(from[*path.last().unwrap()]); }
    Some(path.into_iter().rev().map(mid).collect())
}
/// Dry floor `from` to `to` tiles away with nothing between.
fn beside(w: &World, p: P, from: f32, to: f32) -> Option<P> { all_beside(w, p, from, to).first().copied() }
fn all_beside(w: &World, p: P, from: f32, to: f32) -> Vec<P> {
    let mut all: Vec<(f32, P)> = (0..w.floor.tiles.len()).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).filter(|q| dry(w, *q) && nav::clear(&w.floor, q.0, q.1, p.0, p.1, false)).map(|q| ((q.0 - p.0).hypot(q.1 - p.1), q)).filter(|q| q.0 >= from && q.0 <= to).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|q| q.1).collect()
}
/// Every block of it gone, whoever was in them too.
fn no_blocks(w: &mut World) { w.mobs.clear(); let me = (w.player.x, w.player.y); for i in blocks(w) { let b = at(w, i); for p in all_beside(w, b, 0.9, 2.) { for _ in 0..4 { if !w.floor.things[i].gone { stand(w, p); act(w, Weapon::Axe, b, 0.); } } } assert!(w.floor.things[i].gone, "seed {} block {b:?} from {:?}, {:?} left, lives {}", w.floor.seed, all_beside(w, b, 0.9, 2.), w.prop(i).map(|p| p.body.left), w.player.lives); } stand(w, me); }

/// Wherever it is built there is somebody in the ice, and what lies in the tarn lies under it.
#[test]
fn it_is_laid_as_it_is_meant() {
    let (n, open) = gem_asked::map(gem_asked::seeds(200), |s| {
        let (mut n, mut open) = (0, vec![]);
        for d in 1..=tuning::FLOORS {
            let f = Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Options::default());
            if !f.made.iter().any(|m| m.what == Made::Icehouse) { continue; }
            let w = World::lab_on(f);
            n += 1;
            let (_, id) = held(&w);
            assert!(blocks(&w).len() > 1 && w.icehouse_held(id) && blocks(&w).iter().all(|&i| w.floor.things[i].n == 0 || mob(&w, w.floor.things[i].n as u32 - 1).gone));
            let p = at(&w, sunk(&w));
            // Nor does anything burn so near that it would not stay so, in the room or behind its wall.
            for i in iced(&w) { assert!(!w.floor.things.iter().any(|t| is_alight(t) && (t.x - i.0).hypot(t.y - i.1) < tuning::heat::THAWS), "seed {s} depth {d}: a light by {i:?}"); }
            if iced(&w).len() < tuning::icehouse::TARN.0 || !iced(&w).contains(&p) {
                // Whatever has a say in it, for each tile of water there.
                let least = |of: Vec<P>, q: P| of.into_iter().map(|o| (o.0 - q.0).hypot(o.1 - q.1)).fold(99., f32::min);
                for i in (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Water && w.floor.room_at[i] == room(&w) as i16) {
                    let q = ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5);
                    println!("  {q:?} frozen {} block {:.2} door {:.2} light {:.2} sunk {:.2}", iced(&w).contains(&q), least(blocks(&w).iter().map(|&b| at(&w, b)).collect(), q), least(w.floor.doors.iter().map(|d| d.center()).collect(), q), least(w.floor.things.iter().filter(|t| is_alight(t)).map(|t| (t.x, t.y)).collect(), q), least(vec![p], q));
                } open.push((s, d, iced(&w).len(), p)); }
        }
        (n, open)
    }).into_iter().fold((0, vec![]), |(n, mut bad), (m, more)| { bad.extend(more); (n + m, bad) });
    println!("{n} of them, open: {open:?}");
    for f in [gem_matter::Figure::Bonehand, gem_matter::Figure::Ironhand, gem_matter::Figure::Warden, gem_matter::Figure::Rat] { println!("{f:?} weighs {}", gem_matter::plan(f).slots.iter().map(|s| s.stuff.weighs()).sum::<f32>() / tuning::icehouse::GRAINS); }
    assert!(open.is_empty(), "{open:?} of {n}");
    if gem_asked::all("the frequency of icehouses across 200 seeds") { assert!(n > 5, "{n} of them"); }
}

#[test]
fn the_held_sleep_through_anything_and_cannot_be_hurt() {
    gem_asked::map(gem_asked::seeds(SEEDS), |s| {
        let mut w = world(s);
        let (i, id) = held(&w);
        let b = at(&w, i);
        let ids: Vec<u32> = blocks(&w).iter().filter(|&&i| w.floor.things[i].n > 0).map(|&i| w.floor.things[i].n as u32 - 1).collect();
        w.mobs.retain(|m| ids.contains(&m.id));
        assert!(!ids.is_empty() && w.mobs.len() == ids.len() && ids.iter().all(|id| w.icehouse_held(*id)));
        let hp = mob(&w, id).hp;
        // A ball at the one in it is a ball in the ice, from wherever nothing else is in the way.
        for p in all_beside(&w, b, 1.4, 4.) { if w.prop(i).is_none() { stand(&mut w, p); act(&mut w, Weapon::Pistol, b, 0.); } }
        assert!(w.prop(i).is_some(), "seed {}: the block takes it", w.floor.seed);
        wait(&mut w, 3.);
        assert!(w.mobs.iter().all(|m| m.gone && m.mode == Mode::Sleep) && mob(&w, id).hp == hp && !saw(&w, Ev::BoneRise));
    });
}

#[test]
fn broken_out_they_are_awake_and_brittle() {
    let mut bare = 0;
    for mut w in worlds() {
        let (i, id) = held(&w);
        // Plates are not made brittle by a night in the ice: quenched they are, and that is asked elsewhere.
        if mob(&w, id).clad { continue; }
        bare += 1;
        let b = at(&w, i);
        w.mobs.retain(|m| m.id == id);
        let p = beside(&w, b, 0.9, 1.9).unwrap();
        stand(&mut w, p);
        // Strike with the same sword at the instant of release, before flying pieces can hit
        // either body. The time it takes a delver to recover from a swing is tested elsewhere.
        w.equip(Weapon::Sword);
        let mut n = 0;
        while !w.floor.things[i].gone {
            let aim = Some((b.1 - w.player.y).atan2(b.0 - w.player.x));
            w.player.ready_at = 0.;
            for k in 0..41 {
                w.step(&Input { attack: k == 0, aim, ..Default::default() });
                w.audit().unwrap();
                if saw(&w, Ev::Thawed) && w.floor.things[i].gone { break; }
            }
            n += 1;
            assert!(n < 12, "a bare blade opens it");
        }
        assert!(n > 1 && saw(&w, Ev::Thawed) && !w.icehouse_held(id), "seed {}: {n}", w.floor.seed);
        assert!(!mob(&w, id).gone && mob(&w, id).mode != Mode::Sleep);
        let hp = mob(&w, id).hp;
        for pitch in [0., -0.35, -0.65, -0.85] {
            if mob(&w, id).hp < hp || mob(&w, id).mode == Mode::Dead { break; }
            let m = (mob(&w, id).x, mob(&w, id).y);
            w.lab_strikes((w.player.x, w.player.y), m, pitch, false);
        }
        assert_eq!(mob(&w, id).mode, Mode::Dead, "seed {}: {:?} {hp} {}", w.floor.seed, mob(&w, id).kind, mob(&w, id).hp);
    }
    assert!(bare as u32 * 2 >= SEEDS, "{bare} of them wear nothing");
}

/// A blade out of the fire goes through it like any other, and leaves it warmer.
#[test]
fn a_hot_blade_opens_it_no_later_than_a_cold_one() {
    let blows = |hot: bool| worlds().map(|mut w| {
        let (i, id) = held(&w);
        let b = at(&w, i);
        w.mobs.retain(|m| m.id == id);
        let p = beside(&w, b, 0.9, 1.9).unwrap();
        stand(&mut w, p);
        (1..20).find(|_| { if hot { w.player.blade_lit_until = w.time + 5.; } act(&mut w, Weapon::Sword, b, 0.); w.floor.things[i].gone }).expect("it opens")
    }).collect::<Vec<i32>>();
    let (hot, cold) = (blows(true), blows(false));
    println!("blows hot {hot:?} cold {cold:?}");
    assert!(hot.iter().sum::<i32>() < cold.iter().sum::<i32>() && hot.iter().zip(&cold).all(|(h, c)| h <= c), "hot {hot:?} cold {cold:?}");
}

#[test]
fn a_blast_goes_through_the_ice_and_who_is_in_it() {
    gem_asked::map(gem_asked::seeds(SEEDS), |s| {
        let mut w = world(s);
        let (i, id) = held(&w);
        let b = at(&w, i);
        let far = beside(&w, b, 4., 9.).unwrap();
        stand(&mut w, far);
        w.lab_bomb(b.0 + 0.7, b.1);
        wait(&mut w, 1.);
        assert!(w.floor.things[i].gone && mob(&w, id).mode == Mode::Dead, "seed {}", w.floor.seed);
    });
}

#[test]
fn warmth_lets_them_out_slow_and_in_a_puddle() {
    let mut n = 0;
    for mut w in worlds() {
        let (i, id) = held(&w);
        let b = at(&w, i);
        w.mobs.retain(|m| m.id == id);
        let far = beside(&w, b, 3.5, 9.).unwrap();
        stand(&mut w, far);
        // A mound of earth can smother the fire. Start it on clear stone.
        let f = all_beside(&w, b, 0.9, 1.1).into_iter().find(|p| w.pools.at(p.0, p.1).is_none()).unwrap();
        let mut t = 0;
        while !w.floor.things[i].gone { w.player.lives = 9; w.lab_light(f.0, f.1); wait(&mut w, 0.5); t += 1; assert!(t < 60, "a fire beside it is enough {} {b:?} fire {f:?} lit {} pool {:?}", w.floor.seed,w.fires.len(),w.pools.at(f.0,f.1)); }
        // Unless the fire found more to burn.
        assert!(t > 6 || w.fires.len() > 1, "seed {}: and takes a while: {t}", w.floor.seed);
        // On that tile and those about it: floors are not level.
        let about = |w: &World| (-2..=2).flat_map(|j| (-2..=2).map(move |i| (b.0 + i as f32, b.1 + j as f32))).filter(|p| w.floor.tile(p.0, p.1) == Tile::Floor).map(|p| w.pools.on(p.0 as i32, p.1 as i32, |s| matches!(s, Stuff::Water | Stuff::Ice))).sum::<f32>();
        assert!(about(&w) > 0.5, "seed {}: {}", w.floor.seed, about(&w));
        w.fires.clear();
        // Coming on, at half the pace of one that was never cold.
        let pace = |w: &mut World, id: u32| { let mut all = vec![]; for _ in 0..150 { w.player.lives = 9; w.step(&Input::default()); let m = mob(w, id); if m.mode == Mode::Chase { all.push((m.x - m.px).hypot(m.y - m.py) * 60.); } } all.retain(|v| *v > 0.1); all.sort_by(f32::total_cmp); all.get(all.len() / 2).copied().unwrap_or(0.) };
        let slow = pace(&mut w, id);
        // The same one, when the cold has gone out of it.
        for _ in 0..(tuning::icehouse::SLOW * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); }
        let m = (mob(&w, id).x, mob(&w, id).y);
        let away = all_beside(&w, m, 3., 9.).last().copied().unwrap();
        stand(&mut w, away);
        let warm = pace(&mut w, id);
        // Unless it went through the tarn on its way, and is cold from that.
        if saw(&w, Ev::IceGives) { continue; }
        n += 1;
        assert!(slow > 0.5 && slow < warm * 0.6, "seed {}: {slow}, and then {warm}", w.floor.seed);
    }
    println!("compared {n}");
    assert!(n * 2 >= SEEDS, "{n} of them to compare");
}

#[test]
fn it_stays_frozen_by_itself_and_thaws_without_its_blocks() {
    gem_asked::map(gem_asked::seeds(SEEDS), |s| {
        let mut w = world(s);
        // Nobody but who is in the ice: rats would not let anybody stand here that long.
        w.mobs.retain(|m| m.gone);
        let had = iced(&w).len();
        assert!(had >= tuning::icehouse::TARN.0, "{had}");
        wait(&mut w, 70.);
        assert_eq!(iced(&w).len(), had, "seed {}", w.floor.seed);
        assert!(blocks(&w).len() > 1 && w.fires.is_empty());
        no_blocks(&mut w);
        wait(&mut w, 70.);
        assert_eq!(iced(&w).len(), 0, "seed {}", w.floor.seed);
        assert_eq!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Sunk).count(), 0, "and what was under it can be had");
    });
}

/// Walked, and run over, for as long as it takes to cross it several times; then warmed.
#[test]
fn cold_ice_bears_and_warm_ice_warns_before_it_gives() {
    gem_asked::map(gem_asked::seeds(SEEDS), |s| {
        let mut w = world(s);
        w.mobs.clear();
        wait(&mut w, 40.);
        let all = iced(&w);
        let mid = at(&w, sunk(&w));
        let over: Vec<P> = all.iter().copied().filter(|p| (p.0 - mid.0).abs() + (p.1 - mid.1).abs() < 1.1).collect();
        stand(&mut w, mid);
        w.events.clear();
        for p in over.iter().chain(&over) { assert!(walk(&mut w, *p, 3., false)); assert!(walk(&mut w, mid, 3., false)); }
        assert!(!saw(&w, Ev::IceGives) && iced(&w).len() == all.len(), "seed {}: cold ice bears a walk", w.floor.seed);
        no_blocks(&mut w);
        stand(&mut w, mid);
        w.events.clear();
        let lives = w.player.lives;
        let mut creaked = None;
        for k in 0..60 * 60 {
            wait(&mut w, 1. / 59.);
            let gives = |n: f32| w.events.iter().any(|e| e.kind == Ev::IceGives && e.n == n);
            if creaked.is_none() && gives(0.) { creaked = Some(k); }
            if gives(1.) { let c = creaked.expect("a warning first"); assert!(k - c > 30, "time to step off it: {}", k - c); break; }
            assert!(k < 60 * 60 - 1, "it gives in the end");
        }
        assert!(w.wades(w.player.x, w.player.y) && w.player.lives == lives);
        assert!(w.player.mire_until > w.time, "cold and slow");
    });
}

#[test]
fn whoever_falls_in_can_always_climb_out() {
    gem_asked::map(gem_asked::seeds(SEEDS), |s| {
        let mut w = world(s);
        w.mobs.clear();
        let mid = at(&w, sunk(&w));
        crack(&mut w, mid);
        assert!(w.wades(mid.0, mid.1), "seed {}: a blade opens it", w.floor.seed);
        let shore: Vec<P> = (0..w.floor.tiles.len()).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).filter(|p| dry(&w, *p) && (p.0 - mid.0).hypot(p.1 - mid.1) < 3.).collect();
        // Every shore that is not walled in by furniture, and a door of the room.
        let mut to: Vec<P> = shore.into_iter().filter(|p| path(&w, *p, true).is_some()).collect();
        to.extend(ways(&w));
        assert!(to.len() > 3, "seed {}: {to:?}", w.floor.seed);
        for to in to {
            let mut v = w.clone();
            v.player.mire_until = v.time + tuning::icehouse::CHILLED;
            let lives = v.player.lives;
            assert!(go(&mut v, to, true) && v.player.lives == lives, "seed {} to {to:?}", v.floor.seed);
        }
    });
}

/// Takes what lies there, from where they stand, as anybody would.
fn take(w: &mut World, p: P) -> bool {
    let n = w.player.items.len();
    let aim = Some((p.1 - w.player.y).atan2(p.0 - w.player.x));
    w.step(&Input { aim, ..Default::default() });
    w.step(&Input { use_: true, aim, ..Default::default() });
    w.player.items.len() > n
}
#[test]
fn what_is_under_it_is_got_with_a_blade_or_with_fire() {
    let (mut fires, mut n) = (0, 0);
    for mut w in worlds() {
        w.mobs.clear();
        (w.player.items, w.player.slots) = (vec![], 9);
        wait(&mut w, 1.);
        let s = sunk(&w);
        let p = at(&w, s);
        let item = w.floor.things[s].n;
        // Not through the ice.
        stand(&mut w, p);
        assert!(!take(&mut w, p));
        let mut v = w.clone();
        crack(&mut v, p);
        wait(&mut v, 0.5);
        assert!(take(&mut v, p) && v.player.items == vec![Item::from_index(item as usize).unwrap()], "seed {}: by blade, {:?} {:?} wades {} {:?}", v.floor.seed, v.floor.things[s], v.player.items, v.wades(p.0, p.1), v.pools.at(p.0, p.1));
        // The brazier that stands there, lit by hand.
        let Some(b) = w.floor.things.iter().find(|t| t.kind == ThingKind::Brazier && t.room == room(&w) && iced(&w).iter().any(|i| (i.0 - t.x).hypot(i.1 - t.y) < 1.5)).map(|t| (t.x, t.y)) else { continue };
        n += 1;
        let lit = |w: &World| w.floor.things.iter().any(|t| t.kind == ThingKind::Brazier && (t.x, t.y) == b && t.on);
        // From a side where nothing else is nearer to hand.
        for q in all_beside(&w, b, 0.9, 1.5) {
            if lit(&w) { break; }
            stand(&mut w, q);
            let aim = Some((b.1 - q.1).atan2(b.0 - q.0));
            w.step(&Input { aim, ..Default::default() });
            w.step(&Input { aim, use_: true, ..Default::default() });
        }
        assert!(lit(&w), "seed {}: it can be lit", w.floor.seed);
        let had = iced(&w).len();
        wait(&mut w, 60.);
        assert!(iced(&w).len() < had, "seed {}: the coals open the tarn", w.floor.seed);
        // It is weaker for it, and gives under whoever goes to the middle; or it is open there already.
        stand(&mut w, p);
        wait(&mut w, 8.);
        fires += take(&mut w, p) as i32;
    }
    println!("by fire {fires} of {n}");
    assert!(n * 2 > SEEDS as i32 && fires * 2 > n, "{fires} of {n} of {SEEDS}");
}

#[test]
fn whoever_follows_you_over_it_goes_through() {
    let (mut n, mut fell) = (0, 0);
    for mut w in worlds() {
        w.mobs.clear();
        // Longest way over it.
        let ice = iced(&w);
        let shore: Vec<P> = ice.iter().flat_map(|p| [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].map(|d| (p.0 + d.0, p.1 + d.1))).filter(|p| dry(&w, *p)).collect();
        let on = |a: P, b: P| { let l = (b.0 - a.0).hypot(b.1 - a.1); (0..(l * 10.) as i32).filter(|k| { let u = *k as f32 / (l * 10.); ice.contains(&((a.0 + (b.0 - a.0) * u).floor() + 0.5, (a.1 + (b.1 - a.1) * u).floor() + 0.5)) }).count() };
        let clear = |a: P, b: P| nav::clear(&w.floor, a.0, a.1, b.0, b.1, true);
        let Some((a, b)) = shore.iter().flat_map(|a| shore.iter().map(move |b| (*a, *b))).filter(|(a, b)| clear(*a, *b)).max_by_key(|(a, b)| on(*a, *b)) else { continue };
        if on(a, b) < 17 { continue; }
        n += 1;
        stand(&mut w, a);
        assert!(walk(&mut w, b, 6., false) && !saw(&w, Ev::IceGives), "seed {}: you went over", w.floor.seed);
        let id = w.lab_guard(a.0, a.1, true);
        w.mobs[0].set(Mode::Chase);
        w.mobs[0].timer = 9.;
        for _ in 0..240 { w.player.lives = 9; w.step(&Input::default()); if w.events.iter().any(|e| e.kind == Ev::IceGives && e.n == 1.) { break; } }
        if !w.wades(mob(&w, id).x, mob(&w, id).y) { continue; }
        fell += 1;
        assert!(w.events.iter().any(|e| e.kind == Ev::IceGives && e.n == 0.), "it creaks for them too");
        let there = (mob(&w, id).x, mob(&w, id).y);
        wait(&mut w, 3.);
        assert!((mob(&w, id).x - there.0).hypot(mob(&w, id).y - there.1) < 0.1, "and holds them for a while");
        // Out of its reach, so that it has to come.
        let far = all_beside(&w, there, 3., 9.).first().copied().unwrap_or(a);
        stand(&mut w, far);
        let mut most = 0f32;
        for _ in 0..900 { w.player.lives = 9; w.step(&Input::default()); most = most.max((mob(&w, id).x - there.0).hypot(mob(&w, id).y - there.1)); }
        assert!(most > 0.5, "but not for ever: seed {} {:?} {:?} for {a:?} from {there:?}, hp {} able {}", w.floor.seed, (mob(&w, id).x, mob(&w, id).y), mob(&w, id).mode, mob(&w, id).hp, mob(&w, id).grounded());
    }
    println!("fell {fell} of {n}");
    assert!(n * 2 >= SEEDS as i32 && fell * 4 >= n * 3, "{fell} of {n}");
}

/// Door to door on stone, over whatever ice lies there: nothing wakes, breaks or bites.
#[test]
fn the_dry_way_costs_nothing() {
    let mut n = 0;
    for mut w in worlds() {
        let ids: Vec<u32> = w.mobs.iter().filter(|m| m.gone).map(|m| m.id).collect();
        w.mobs.retain(|m| m.gone);
        // Some have no more than one door that is one.
        let ways = ways(&w);
        if ways.len() < 2 { continue; }
        n += 1;
        let (lives, had) = (w.player.lives, iced(&w).len());
        stand(&mut w, ways[0]);
        for to in &ways[1..] {
            assert!(go(&mut w, *to, false), "seed {}: no dry way", w.floor.seed);
        }
        assert!(w.player.lives == lives && iced(&w).len() == had && ids.iter().all(|id| w.icehouse_held(*id)), "seed {}", w.floor.seed);
    }
    assert!(n * 2 >= SEEDS, "{n} of them have two doors");
}

/// A scene of the lab gives everybody a new number, and whoever is in the ice is in it still.
#[test]
fn a_scene_keeps_them_in_the_ice() {
    let mut w = world(1);
    let n = w.mobs.iter().filter(|m| m.gone).count();
    wait(&mut w, 1.);
    let (mut v, ..) = World::lab_read(&w.lab_text(100, gem_core::scene::Place::Made(Made::Icehouse))).unwrap();
    wait(&mut v, 1.);
    assert!(n > 0 && v.mobs.iter().filter(|m| m.gone && v.icehouse_held(m.id)).count() == n && iced(&v).len() == iced(&w).len());
    // And a block that names nobody any more is only ice.
    v.mobs.clear();
    wait(&mut v, 1.);
    assert!(blocks(&v).iter().all(|&i| v.floor.things[i].n == 0));
}

#[test]
fn the_tarn_and_sleepers_survive_a_save() {
    let mut w = world(1);
    wait(&mut w, 1.);
    w.mobs.retain(|m| m.gone);
    let (b, id) = held(&w);
    let p = at(&w, sunk(&w));
    let mut back = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!(held(&back), (b, id));
    assert_eq!(iced(&w), iced(&back));
    for v in [&mut w, &mut back] {
        assert!(v.icehouse_held(id) && mob(v, id).gone);
        crack(v, p);
        wait(v, 0.5);
        assert!(v.wades(p.0, p.1), "seed {} p {p:?} player {:?} pool {:?}", v.floor.seed, (v.player.x, v.player.y, v.player.z),v.pools.at(p.0,p.1));
        for s in [Stuff::Ice, Stuff::Water] {
            let (is, owed) = (v.pools.all_of(s), v.pools.owed(s));
            assert!((is - owed).abs() < 0.02 + owed.abs() * 0.001, "{s:?}: {is} vs {owed}");
        }
    }
    assert_eq!(iced(&w), iced(&back));
}
