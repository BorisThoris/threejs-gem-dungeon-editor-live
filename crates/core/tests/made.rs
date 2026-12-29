//! Rooms made of something: that they are fair wherever the generator puts them, and that each can be beaten with what is in it.

use gem_core::made::Made;
use gem_core::map::*;
use gem_core::*;
use gem_matter::{Stuff, bank};

const SEEDS: u32 = 400;
fn floor(seed: u32, depth: u32) -> Floor {
    Floor::generate(seed.wrapping_mul(0x9e37_79b1), depth, Options::default())
}
fn floors() -> impl Iterator<Item = Floor> { gem_asked::seeds(SEEDS).flat_map(|s| (1..=tuning::FLOORS).map(move |d| floor(s, d))) }
fn opened(f: &Floor) -> World { World::lab_on(f.clone()) }
fn deep(w: &World, s: Stuff) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| c.deep).sum() }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
/// Steps on, the player standing where they are.
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
fn thing(w: &World, k: ThingKind) -> usize { w.floor.things.iter().position(|t| t.kind == k && !t.gone).unwrap() }
/// The room itself with nobody in it, a moment after coming in, when things can hurt; and what the kind is about: the first of its lies.
fn room(what: Made) -> (World, (f32, f32)) { let mut w = World::lab_room(5, what); w.mobs.clear(); wait(&mut w, 1.6); w.events.clear(); let l = w.floor.made.iter().find(|m| m.what == what).unwrap().lies.first().map_or((0., 0.), |l| (l.x, l.y)); (w, l) }
/// How much whoever stands there loses over so long.
fn costs(w: &mut World, x: f32, y: f32, s: f32) -> i32 { stand(w, x, y); let had = w.player.lives; wait(w, s); had - w.player.lives }

#[test]
fn every_kind_turns_up_and_never_too_many() {
    let mut n = [0; Made::ALL.len()];
    for f in floors() {
        assert!(f.made.len() <= tuning::made::MOST[f.depth as usize - 1]);
        for m in &f.made {
            n[Made::ALL.iter().position(|k| *k == m.what).unwrap()] += 1;
            assert!(f.rooms[m.room].kind == RoomKind::Normal && f.rooms[m.room].dist >= tuning::made::FROM, "seed {} depth {}", f.seed, f.depth);
            assert!(m.lies.len() <= 3 && f.spawns.iter().filter(|s| s.room == m.room && s.kind == MobKind::Bonehand).count() > 1);
            assert!(m.smith.is_none_or(|i| f.spawns[i].room == m.room && f.spawns[i].kind == MobKind::Bonehand));
        }
    }
    println!("{:?}", Made::ALL.map(|m| m.name()).into_iter().zip(n).collect::<Vec<_>>());
    if gem_asked::all("a share of 400 seeds") { assert!(n.iter().all(|&n| n >= SEEDS as usize / 20), "{n:?}"); }
}

/// Nothing lies on a doorstep or out of the room, there is not much of it, and all anybody wants can be had with dry feet.
#[test]
fn the_way_on_is_always_open_and_the_door_is_fair() {
    gem_asked::map(gem_asked::seeds(SEEDS), |seed| {
        for depth in 1..=tuning::FLOORS {
            let f = floor(seed, depth);
            check_room_routes(&f);
        }
    });
}

fn check_room_routes(f: &Floor) {
    if f.made.is_empty() { return; }
    let w = opened(f);
    let at = format!("seed {} depth {} {:?}", f.seed, f.depth, f.made.iter().map(|m| (m.what, m.room)).collect::<Vec<_>>());
    // The one it was meant for wears it, whoever else does.
    for m in &f.made { if let Some(i) = m.smith { assert!(w.mobs[i].kind == MobKind::Bonehand && w.mobs[i].clad && f.room_of(w.mobs[i].x, w.mobs[i].y) == m.room as i32, "{at}"); } }
    let torn: Vec<_> = gem_core::form::torn(&w.floor).into_iter().filter(|t| {
        let (dx, dy) = gem_core::building::SIDES[t.side];
        w.floor.walls.at(t.x - dx, t.y - dy).is_some_and(|wall| w.floor.walls.bitten(wall))
    }).collect();
    let debris = |c: &gem_core::wet::Cell| {
        let (x, y) = w.pools.spot(c.at);
        matches!(c.stuff, Stuff::Earth | Stuff::Gravel)
            || (gem_matter::bank::rests(c.stuff).is_some() && torn.iter().any(|t| (t.x as f32 + 0.5 - x).hypot(t.y as f32 + 0.5 - y) < 1.5)
                && !f.made.iter().any(|m| m.lies.iter().any(|l| l.stuff == c.stuff)))
    };
    let own = w.pools.cells.iter().filter(|c| !debris(c) && { let (x, y) = w.pools.spot(c.at); usize::try_from(f.room_of(x, y)).is_ok_and(|r| f.made_of(r).is_some()) }).count();
    assert!(own < 400, "{own} cells; {at}");
    let mut bad = vec![false; f.tiles.len()];
    for c in &w.pools.cells {
        let (x, y) = w.pools.spot(c.at);
        let r = f.room_of(x, y);
        // What came through a torn wall lies in any room, with what had come off that wall, and on no doorstep either.
        if debris(c) { for d in &f.doors { let (a, b) = d.center(); assert!((a - x).hypot(b - y) > 1., "earth on the doorstep; {at}"); } continue; }
        // Blood that tells of something is not theirs, nor is old ice.
        if w.secrets.frozen.iter().any(|z| z.room as i32 == r) && c.stuff == Stuff::Ice { continue; }
        if w.secrets.scenes.iter().any(|s| s.room as i32 == r) && f.made_of(r as usize).is_none() { continue; }
        // Where two kinds of place meet something comes up out of the ground by itself, and never in one of these rooms.
        if (r < 0 || f.made_of(r as usize).is_none()) && w.hems.seeps.iter().any(|s| ((s.0 as i32 % f.w) as f32 + 0.5 - x).hypot((s.0 as i32 / f.w) as f32 + 0.5 - y) < 1.5) { continue; }
        assert!(r >= 0 && f.made_of(r as usize).is_some(), "it ran out of the room; {at} {:?} at {x},{y}, torn {torn:?}", c.stuff);
        let i = f.idx(x, y);
        for d in &f.doors { let (a, b) = d.center(); assert!((a - x).hypot(b - y) > 1.5, "{:?} on the doorstep; {at}", c.stuff); }
        if bank::sears(c.stuff) { bad[i] = true; }
    }
    for m in f.made.iter().filter(|m| matches!(m.what, Made::Cistern | Made::Icehouse)) { for i in 0..f.tiles.len() { if f.room_at[i] == m.room as i16 && f.tiles[i] == Tile::Water { bad[i] = true; } } }
    // With every one of those a wall, from every door of the room to every other, and to what is worth having.
    let (mut seen, mut q) = (vec![false; f.tiles.len()], Vec::new());
    for m in &f.made {
        let clear = |i: usize| f.room_at[i] == m.room as i16 && f.flags[i] & SOLID == 0 && !bad[i];
        let ways: Vec<usize> = f.doors.iter().filter(|d| d.kind != DoorKind::Crack).filter_map(|d| { let (x, y) = d.center(); [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().map(|(a, b)| f.idx(x + a, y + b)).find(|&i| clear(i)) }).collect();
        let Some(&first) = ways.first() else { panic!("no dry door; {at}") };
        seen.fill(false);
        q.push(first);
        seen[first] = true;
        while let Some(i) = q.pop() { for d in [1, -1, f.w, -f.w] { let n = (i as i32 + d) as usize; if n < seen.len() && !seen[n] && clear(n) { seen[n] = true; q.push(n); } } }
        assert!(ways.iter().all(|&i| seen[i]), "a door cut off; {at}");
        for t in f.things.iter().filter(|t| t.room == m.room && matches!(t.kind, ThingKind::Gem | ThingKind::Key | ThingKind::Chest)) {
            let i = f.idx(t.x, t.y) as i32;
            assert!([0, 1, -1, f.w, -f.w].iter().any(|d| seen[(i + d) as usize]), "{:?} out of reach; {at}", t.kind);
        }
    }
}

/// What it costs is what lies there, and that stays bounded for as long as anybody stays.
#[test]
fn staying_in_one_does_not_fill_it() {
    for what in Made::ALL {
        let (mut w, _) = room(what);
        // What lies in the other rooms of that floor is not its doing.
        let r = w.floor.made.iter().find(|m| m.what == what).unwrap().room as i32;
        let own = |w: &World| w.pools.cells.iter().filter(|c| { let (x, y) = w.pools.spot(c.at); w.floor.room_of(x, y) == r }).count();
        let had = own(&w);
        for _ in 0..60 { w.player.lives = 9; wait(&mut w, 1.); }
        assert!(own(&w) <= had + had / 2 + 40 && own(&w) < 400, "{what:?}: {had} cells, then {}", own(&w));
        assert!(w.fires.is_empty(), "{what:?} set itself alight");
    }
}

#[test]
fn nothing_dries_before_it_is_seen() {
    let f = (0..SEEDS).flat_map(|s| (1..=tuning::FLOORS).map(move |d| Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Options::default()))).find(|f| f.made.iter().any(|m| m.what == Made::Kitchen)).unwrap();
    let mut w = opened(&f);
    w.mobs.clear();
    // In the kitchen: what was spilt in other rooms has its own to tell.
    let r = f.made.iter().find(|m| m.what == Made::Kitchen).unwrap().room as i32;
    let blood = |w: &World| w.pools.cells.iter().filter(|c| { let (x, y) = w.pools.spot(c.at); c.stuff == Stuff::Blood && w.floor.room_of(x, y) == r }).map(|c| c.deep).sum::<f32>();
    let had = blood(&w);
    assert!(had > 5.);
    for _ in 0..90 { w.player.lives = 9; wait(&mut w, 1.); }
    assert_eq!(blood(&w), had);
}

// What follows is done as a player would do it: with a blade, a shot and a kick.
/// Somewhere to stand `d` from there with nothing between, on the side `a` points away from if there is one.
fn before(w: &World, (x, y): (f32, f32), d: f32, ok: impl Fn(&World, f32, f32) -> bool) -> Option<(f32, f32)> {
    (0..32).map(|k| k as f32 * 0.19635).map(|a| (x + a.cos() * d, y + a.sin() * d)).find(|&(a, b)| { let i = w.floor.idx(a, b); w.floor.room_of(a, b) == w.floor.room_of(x, y) && w.floor.flags[i] & SOLID == 0 && nav::clear(&w.floor, a, b, x, y, false) && ok(w, a, b) })
}
fn act(w: &mut World, weapon: Weapon, kick: bool, at: (f32, f32), pitch: f32) {
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    w.equip(weapon);
    (w.player.ready_at, w.player.kick_at) = (0., 0.);
    let aim = Some((at.1 - w.player.y).atan2(at.0 - w.player.x));
    w.step(&Input { attack: !kick, kick, aim, pitch, ..Default::default() });
    for _ in 0..40 { w.step(&Input { aim, pitch, ..Default::default() }); }
}
/// How far down to look for the near side of something `r` from its middle to there, `d` off, 0.4 above the floor. A level blow goes over what is low.
fn down(d: f32, r: f32) -> f32 { ((0.4 - tuning::EYE_H) / (d - r)).atan() }
fn ether_shot(w: &mut World, at: (f32, f32), pitch: f32) { w.player.charges = 0; w.player.ether = 90.; act(w, Weapon::Pistol, false, at, pitch); }
fn at(w: &World, i: usize) -> (f32, f32) { (w.floor.things[i].x, w.floor.things[i].y) }
/// Pushes something over towards somewhere, from the far side of it as near as there is room. False if there is none.
fn push(w: &mut World, i: usize, to: (f32, f32)) -> bool {
    let t = at(w, i);
    let a = (to.1 - t.1).atan2(to.0 - t.0);
    let behind = |x: f32, y: f32| (x - t.0) * a.cos() + (y - t.1) * a.sin();
    let Some(p) = [-1.02, -0.95, -0.8].into_iter().find_map(|k| before(w, t, 1.05, |_, x, y| behind(x, y) < k)) else { return false };
    stand(w, p.0, p.1);
    act(w, Weapon::Sword, true, t, 0.);
    true
}
fn drench(w: &mut World, l: (f32, f32)) { for _ in 0..18 { w.lab_pour(Stuff::Water, l.0, l.1); } }

#[test]
fn a_charge_in_the_cistern_finds_every_sleeper_and_you_if_you_are_in_it() {
    let mut w = World::lab_room(5, Made::Cistern);
    w.mobs.retain(|m| m.kind == MobKind::Bonehand && w.floor.tile(m.x, m.y) == Tile::Water);
    assert!(w.mobs.len() > 1);
    let first = (w.mobs[0].x, w.mobs[0].y);
    let dry = (3..9).find_map(|d| before(&w, first, d as f32, |w, x, y| w.floor.tile(x, y) != Tile::Water)).expect("a dry place to shoot from");
    stand(&mut w, dry.0, dry.1);
    let had: Vec<(u32, i32)> = w.mobs.iter().map(|m| (m.id, m.hp)).collect();
    let mine = w.player.lives;
    ether_shot(&mut w, first, 0.);
    assert!(saw(&w, Ev::Arc) && had.iter().all(|&(id, hp)| w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp)), "all of them");
    assert_eq!(w.player.lives, mine, "from the dry it is theirs alone");
    let (mut w, _) = room(Made::Cistern);
    stand(&mut w, first.0, first.1);
    let mine = w.player.lives;
    ether_shot(&mut w, dry, -1.2);
    assert!(w.player.lives < mine);
}

/// Over several of them: the fire that stands there is one that can be used.
#[test]
fn the_oil_store_goes_up_when_its_fire_is_pushed_over() {
    let (mut n, mut lit) = (0, 0);
    for seed in gem_asked::seeds(12) {
        let mut w = World::lab_room(seed * 100, Made::Oilstore);
        w.mobs.clear();
        let l = w.floor.made.iter().find(|m| m.what == Made::Oilstore).unwrap().lies.clone();
        let oil = l.last().unwrap();
        let near = |w: &World, i: usize| (w.floor.things[i].x - l[0].x).hypot(w.floor.things[i].y - l[0].y);
        let fire = (0..w.floor.things.len()).filter(|&i| w.floor.things[i].kind == ThingKind::Brazier && w.floor.things[i].on).min_by(|a, b| near(&w, *a).total_cmp(&near(&w, *b))).unwrap();
        if !push(&mut w, fire, (oil.x, oil.y)) { continue; }
        n += 1;
        let mut most = 0;
        for _ in 0..10 { w.player.lives = 9; wait(&mut w, 1.); most = most.max(w.fires.iter().filter(|f| (f.x as f32 + 0.5 - l[0].x).hypot(f.y as f32 + 0.5 - l[0].y) < 1.6).count()); }
        lit += (most > 1) as i32;
    }
    if gem_asked::all("a share of 12 seeds") { assert!(n >= 8 && lit * 2 > n, "{lit} of {n}"); }
}

#[test]
fn the_tub_in_the_oil_store_puts_out_what_burns_beside_it() {
    let (mut w, _) = room(Made::Oilstore);
    let tub = thing(&w, ThingKind::Tub);
    let t = at(&w, tub);
    // A swing that starts in a wall is caught there: whoever strikes has room about them.
    let open = |w: &World, x: f32, y: f32| w.floor.tile(x, y).open() && w.floor.flags[w.floor.idx(x, y)] & SOLID == 0;
    let p = before(&w, t, 1.1, |w, x, y| (0..8).map(|k| k as f32 * std::f32::consts::FRAC_PI_4).all(|a| open(w, x + a.cos() * tuning::contact::SWING_ROOM, y + a.sin() * tuning::contact::SWING_ROOM))).unwrap();
    let f = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].map(|d| (t.0 + d.0, t.1 + d.1)).into_iter().find(|f| (f.0 - p.0).hypot(f.1 - p.1) > 1. && w.floor.flags[w.floor.idx(f.0, f.1)] & SOLID == 0).unwrap();
    stand(&mut w, p.0, p.1);
    w.lab_light(f.0, f.1);
    let lit = |w: &World| w.fires.iter().any(|o| (o.x, o.y) == (f.0 as i32, f.1 as i32));
    assert!(lit(&w));
    for _ in 0..4 { if !w.floor.things[tub].gone { act(&mut w, Weapon::Sword, false, t, down(1.1, 0.43)); } }
    assert!(w.floor.things[tub].gone && deep(&w, Stuff::Water) > 15. && !lit(&w), "{} {:?}", deep(&w, Stuff::Water), w.fires);
}

#[test]
fn slag_burns_whoever_stands_in_it_and_water_ends_the_forge() {
    let (mut w, l) = room(Made::Smithy);
    assert!(costs(&mut w, l.0, l.1, 1.) > 0);
    let (mut w, l) = room(Made::Smithy);
    let forge = thing(&w, ThingKind::Forge);
    wait(&mut w, 40.);
    assert!(w.floor.things[forge].on && deep(&w, Stuff::Slag) > 8., "it keeps running: {}", deep(&w, Stuff::Slag));
    drench(&mut w, l);
    wait(&mut w, 2.);
    assert!(!w.floor.things[forge].on && saw(&w, Ev::Quench));
    wait(&mut w, 30.);
    assert!(deep(&w, Stuff::Slag) < 0.5);
    assert_eq!(costs(&mut w, l.0, l.1, 1.), 0);
}

/// All the water there is to do it with is in the tub that stands there.
#[test]
fn the_tub_in_the_smithy_is_enough_to_put_the_forge_out() {
    let mut out = vec![];
    for seed in gem_asked::seeds(12) {
        let mut w = World::lab_room(seed * 100, Made::Smithy);
        w.mobs.clear();
        let r = w.floor.made.iter().find(|m| m.what == Made::Smithy).unwrap().room;
        let of = |w: &World, k| w.floor.things.iter().position(|t| t.kind == k && t.room == r).unwrap();
        let (tub, forge) = (of(&w, ThingKind::Tub), of(&w, ThingKind::Forge));
        let t = at(&w, tub);
        let p = before(&w, t, 1.1, |w, x, y| !w.pools.at(x, y).is_some_and(|c| bank::sears(c.0))).unwrap();
        stand(&mut w, p.0, p.1);
        for _ in 0..6 { if !w.floor.things[tub].gone { w.player.lives = 9; act(&mut w, Weapon::Sword, false, t, down(1.1, 0.43)); } }
        wait(&mut w, 2.);
        let f = at(&w, forge);
        out.push((!w.floor.things[forge].on, (f.0 - t.0).hypot(f.1 - t.1)));
    }
    assert!(out.iter().all(|o| o.0), "{out:?}");
}

/// Somebody in iron, kept standing where the first of the room's pools is.
fn kept_in(what: Made, s: f32) -> (World, u32, i32, f32) {
    let mut w = World::lab_room(5, what);
    let l = w.floor.made.iter().find(|m| m.what == what).unwrap().lies[0];
    let id = w.mobs.iter().find(|m| m.clad).expect("somebody in iron").id;
    w.mobs.retain(|m| m.id == id);
    assert!(w.pools.cells.iter().filter(|c| c.stuff == l.stuff).map(|c| w.pools.spot(c.at)).any(|p| w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0), "somewhere to stand in it");
    let (hp, iron) = (w.mobs[0].hp, w.mobs[0].armour());
    // Beside what stands in the middle of it, as near as it runs to.
    let l = w.pools.cells.iter().filter(|c| c.stuff == l.stuff).map(|c| w.pools.spot(c.at)).filter(|p| w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0)
        .map(|p| (p, (p.0 - l.x).hypot(p.1 - l.y))).filter(|p| p.1 > 0.5).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|p| p.1 < 2.).expect("it lies about there").0;
    for _ in 0..(s * 60.) as u32 { w.player.lives = 9; let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) else { break }; if !m.fightable() { break; } m.set(Mode::Stagger); (m.x, m.y) = l; w.step(&Input::default()); }
    (w, id, hp, iron)
}
#[test]
fn the_smith_burns_in_his_own_slag() {
    let (w, id, hp, _) = kept_in(Made::Smithy, 6.);
    assert!(w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp || m.body.hot > 0));
}
#[test]
fn bile_in_the_nest_takes_the_iron_off_who_guards_it() {
    let (w, id, _, iron) = kept_in(Made::Nest, 8.);
    let left = w.mobs.iter().find(|m| m.id == id).map_or(0., |m| m.armour());
    assert!(left < iron, "{left} of {iron}");
}

#[test]
fn a_sac_goes_off_over_whoever_is_near_and_not_over_who_shot_it() {
    for (weapon, d, hurts) in [(Weapon::Sword, 1., true), (Weapon::Pistol, 3., false)] {
        let (mut w, l) = room(Made::Nest);
        let sac = w.floor.things.iter().position(|t| t.kind == ThingKind::Sac && (t.x, t.y) == l).unwrap();
        let p = before(&w, l, d, |_, _, _| true).unwrap();
        stand(&mut w, p.0, p.1);
        let mine = w.player.lives;
        for _ in 0..12 { if !w.floor.things[sac].gone { w.player.charges = 6; act(&mut w, weapon, false, l, down(d, 0.2)); } }
        assert!(w.floor.things[sac].gone);
        assert_eq!(w.player.lives < mine, hurts, "{weapon:?}");
    }
}

#[test]
fn a_cauldron_goes_the_way_it_is_pushed_and_burns_there() {
    let (mut w, _) = room(Made::Kitchen);
    let pot = thing(&w, ThingKind::Cauldron);
    let t = at(&w, pot);
    let a = (0..8).map(|k| k as f32 * std::f32::consts::FRAC_PI_4).find(|a| { let free = |d: f32| w.floor.flags[w.floor.idx(t.0 + a.cos() * d, t.1 + a.sin() * d)] & SOLID == 0; let (x, y) = (t.0 + a.cos() * 1.5, t.1 + a.sin() * 1.5); free(1.) && free(1.5) && push(&mut w, pot, (x, y)) }).unwrap();
    assert!(!w.floor.things[pot].on && deep(&w, Stuff::Tallow) > 20., "{}", deep(&w, Stuff::Tallow));
    wait(&mut w, 1.);
    assert!(w.fires.iter().any(|f| f.heat > 0.2 && (f.x as f32 + 0.5 - t.0) * a.cos() + (f.y as f32 + 0.5 - t.1) * a.sin() > 0.));
    assert_eq!(costs(&mut w, t.0 - a.cos() * 2., t.1 - a.sin() * 2., 1.), 0, "and not behind");
}

/// What runs in somebody's veins does them no harm on the floor.
#[test]
fn the_warden_can_stand_in_what_it_bleeds() {
    let mut w = World::lab(5);
    w.mobs.clear();
    stand(&mut w, 3.5, 10.5);
    let mut m = World::new(5, Delver::ALL[0]).mobs.into_iter().find(|m| m.kind == MobKind::Warden).unwrap();
    (m.x, m.y) = (9.5, 7.5);
    let had = m.hp;
    w.mobs.push(m);
    let mut hot = 0;
    for k in 0..600 {
        if k % 30 == 0 { w.lab_pour(Stuff::Slag, 9.5, 7.5); }
        let m = &mut w.mobs[0];
        (m.x, m.y) = (9.5, 7.5);
        m.set(Mode::Stagger);
        w.step(&Input::default());
        hot = hot.max(w.mobs[0].body.hot);
    }
    assert!(hot == 0 && w.mobs[0].hp == had, "{hot} alight, {} of {had}", w.mobs[0].hp);
}

/// How many sleepers a room had, and how many of them came to harm from one thing done in it.
fn harm(seed: u32, what: Made, deed: impl Fn(&mut World) -> bool) -> Option<(usize, usize)> {
    let mut w = World::lab_room(seed, what);
    w.mobs.retain(|m| m.kind == MobKind::Bonehand);
    let had: Vec<(u32, i32)> = w.mobs.iter().map(|m| (m.id, m.hp)).collect();
    if !deed(&mut w) { return None; }
    // Whoever did it stands there and does nothing more: they come, or they do not, and only the room can hurt them.
    let full = gem_asked::full();
    let mut hurt = vec![false; had.len()];
    for _ in 0..720 {
        w.player.lives = 9;
        w.step(&Input::default());
        for (h, (id, hp)) in hurt.iter_mut().zip(&had) {
            if !*h { *h = w.mobs.iter().find(|m| m.id == *id).is_none_or(|m| m.hp < *hp || m.body.hot > 0); }
        }
        // Once every sleeper was hurt, none can become "never hurt" later.
        if !full && hurt.iter().all(|h| *h) { break; }
    }
    Some((had.len(), hurt.iter().filter(|h| **h).count()))
}
/// Nobody, where those who would sleep there are of a kind that does not.
fn asleep_near(w: &World, p: (f32, f32)) -> Option<(f32, f32)> { w.mobs.iter().map(|m| (m.x, m.y)).min_by(|a, b| (a.0 - p.0).hypot(a.1 - p.1).total_cmp(&(b.0 - p.0).hypot(b.1 - p.1))) }
#[test]
fn one_push_in_the_kitchen_or_the_oil_store_reaches_who_sleeps_there() {
    let kitchen: Vec<_> = gem_asked::seeds(60).filter_map(|s| harm(s * 100, Made::Kitchen, |w| { let i = thing(w, ThingKind::Cauldron); let Some(to) = asleep_near(w, at(w, i)) else { return false }; push(w, i, to) })).collect();
    let store: Vec<_> = gem_asked::seeds(60).filter_map(|s| harm(s * 100, Made::Oilstore, |w| {
        let l = w.floor.made.iter().find(|m| m.what == Made::Oilstore).unwrap().lies.clone();
        let near = |w: &World, i: usize| { let p = at(w, i); (p.0 - l[0].x).hypot(p.1 - l[0].y) };
        let i = (0..w.floor.things.len()).filter(|&i| w.floor.things[i].kind == ThingKind::Brazier && w.floor.things[i].on).min_by(|a, b| near(w, *a).total_cmp(&near(w, *b))).unwrap();
        push(w, i, (l.last().unwrap().x, l.last().unwrap().y))
    })).collect();
    println!("kitchen {kitchen:?}\nstore {store:?}");
    if !gem_asked::all("the share of sleepers harmed across 60 kitchens and 60 stores") { return; }
    for of in [kitchen, store] { assert!(of.len() >= 27 && of.iter().filter(|h| h.1 > 0).count() * 2 > of.len(), "{of:?}"); }
}
