//! Walls come apart in blocks, and what is left of them bears what it can.

use gem_core::building::SIDES;
use gem_core::map::*;
use gem_core::masonry::may_open;
use gem_core::tuning::{FLOORS, EYE_H};
use gem_core::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn go(w: &mut World, i: &Input, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(i); } }
fn held(w: &World, x: i32, y: i32) -> u32 { w.floor.walls.at(x, y).map_or(99, |b| b.stand().count() as u32) }
/// Of all walls: the stones that are out, or are to go in the next step.
fn out(w: &World) -> Vec<(i32, i32, u16)> { let mut all: Vec<_> = w.floor.walls.of.iter().flat_map(|t| t.blocks.iter().filter(|b| !b.there || b.sound() <= 0.).map(|b| (t.x, t.y, b.key))).collect(); all.sort(); all }
fn open(w: &World, x: i32, y: i32) -> bool { w.floor.tile(x as f32 + 0.5, y as f32 + 0.5).open() }

#[test]
fn cave_blocks_keep_their_own_bed() {
    let mut f = World::lab_walls(5, Biome::Stone, 1).floor;
    f.soil = vec![gem_core::land::Soil::Rock; f.tiles.len()];
    let mut w = World::lab_on(f);
    let cave = w.floor.stands_in([7., 7., 0.], [8., 8., 2.], false);
    let blocks: Vec<_> = cave.pieces.iter().filter(|p| {
        let [x, y, _] = p.mid();
        !p.id.ground() && x.floor() == 7. && y.floor() == 7.
    }).map(|p| {
        let [x, y, h] = p.mid();
        (p, w.floor.rock_at(x, y, h))
    }).collect();
    let &(flint, bed) = blocks.iter().find(|b| b.1 == gem_matter::Stuff::Flint).expect("flint band");
    assert!(blocks.iter().any(|b| b.1 == gem_matter::Stuff::Lime), "lime in the same tile");
    w.lab_blocks_out(7, 7, 9., 10.);
    let wall = w.floor.walls.at(7, 7).unwrap();
    for (p, bed) in blocks {
        let kept = wall.blocks.iter().find(|b| b.from.map(|v| v as f32 * gem_matter::GRAIN) == p.from).unwrap();
        assert_eq!((p.of, kept.of), (bed, bed), "bed of the block at {:?}", p.mid());
    }
    let restored = World::save_unpack(&w.save_pack()).0.expect("mixed beds survive the save");
    assert_eq!(restored.floor.stands_at(flint.mid()).unwrap().0.of, bed);
}

fn walk(f: &Floor, from: (f32, f32), not: &[usize]) -> Vec<bool> {
    let mut out = vec![false; f.tiles.len()];
    let mut q = vec![f.idx(from.0, from.1)];
    out[q[0]] = true;
    while let Some(i) = q.pop() { for d in [1, -1, f.w, -f.w] { let n = (i as i32 + d) as usize; if !out[n] && f.tiles[n].open() && !not.contains(&n) { out[n] = true; q.push(n); } } }
    out
}

/// Every wall that may be opened, open, all at once: the worst there can be.
#[test]
fn no_wall_that_opens_is_a_way_past_anything() {
    let (mut all, mut some, mut floors) = (0, 0, 0);
    for n in gem_asked::seeds(150) { for depth in 1..=FLOORS {
        let mut f = Floor::generate(seed(n), depth, Options { tally: n % 3 == 0, hoard: n % 5 == 0 });
        let at = format!("seed {} depth {depth}", seed(n));
        let (was, may) = (f.clone(), may_open(&f));
        for (i, ground) in may.iter().enumerate().filter_map(|(i, g)| g.map(|g| (i, g))) {
            assert_eq!(was.tiles[i], Tile::Wall, "{at}");
            assert!([1, -1, was.w, -was.w].iter().any(|d| was.tiles[(i as i32 + d) as usize].open()), "{i} is a second tile into the rock; {at}");
            gem_core::masonry::walled_about(&mut f, i as i32 % was.w, i as i32 / was.w);
            (f.tiles[i], f.ground[i], f.ceil[i], f.flags[i]) = (Tile::Floor, ground, ground + DOOR_H, 0);
            some += 1;
        }
        all += was.tiles.iter().filter(|t| **t == Tile::Wall).count();
        floors += 1;
        f.spawns.retain(|s| s.kind != MobKind::Bonehand);
        f.things.retain(|t| !gem_core::masonry::falls_off(t.kind));
        if let Err(e) = f.audit() { panic!("{at}: {e}"); }
        let gates: Vec<usize> = f.doors.iter().filter(|d| !matches!(d.kind, DoorKind::Door | DoorKind::Arch)).flat_map(|d| d.tiles()).map(|(x, y)| (y * f.w + x) as usize).collect();
        let (a, b) = (walk(&was, f.start, &gates), walk(&f, f.start, &gates));
        for i in 0..a.len() { assert!(a[i] == b[i] || !was.tiles[i].open(), "{i} is behind something; {at}"); }
        for r in f.rooms.iter().filter(|r| matches!(r.kind, RoomKind::Vault | RoomKind::Arena | RoomKind::Trap)) {
            let own: Vec<usize> = f.doors.iter().filter(|d| d.room == r.id).flat_map(|d| d.tiles()).map(|(x, y)| (y * f.w + x) as usize).collect();
            let Some(i) = (0..f.tiles.len()).find(|i| f.room_at[*i] == r.id as i16 && f.tiles[*i].open() && !own.contains(i)) else { continue };
            let inside = walk(&f, ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5), &own);
            assert!((0..inside.len()).all(|i| !inside[i] || f.room_at[i] == r.id as i16), "{:?} leaks; {at}", r.kind);
        }
    } }
    println!("{:.1} tiles of wall a floor may be opened, of {:.1}", some as f32 / floors as f32, all as f32 / floors as f32);
    assert!(some > floors * 100, "there is little to break: {some} on {floors}");
}

/// By hand: a hole to look through first, and to shoot through; then a way through; and what is over it stays, for one tile.
#[test]
fn a_hole_is_cut_by_hand() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    (w.player.x, w.player.y) = (6.3, 8.5);
    let (aim, eye) = (Some(0.), (5.5, 8.4));
    let sees = |w: &World| nav::clear(&w.floor, eye.0, eye.1, 9.5, 8.4, false);
    let (mut looked, mut blows) = (None, 0);
    while !open(&w, 7, 8) {
        blows += 1;
        assert!(blows < 90, "{} blocks left", held(&w, 7, 8));
        // Up and down, and from side to side.
        (w.player.x, w.player.y) = (6.3, if blows % 4 < 2 { 8.25 } else { 8.75 });
        let pitch = (([1.25f32, 1., 0.65, 0.25][blows % 7 % 4] - EYE_H) / 0.7).atan();
        w.step(&Input { aim, attack: true, pitch, ..Default::default() });
        go(&mut w, &Input { aim, pitch, ..Default::default() }, 0.6);
        if blows % 5 == 0 { println!("blow {blows}: {:?} open {} flags {} sees {}", w.floor.walls.at(7, 8).map(|b| b.stand().count()), open(&w, 7, 8), w.floor.flags[(8 * w.floor.w + 7) as usize], sees(&w)); }
        if looked.is_none() && sees(&w) { looked = Some(blows); assert!(!open(&w, 7, 8), "seen through before it can be walked through"); }
    }
    println!("seen through after {looked:?} blows, walked through after {blows}");
    assert!(looked.is_some_and(|l| l + 3 < blows));
    go(&mut w, &Input::default(), 4.);
    assert!(held(&w, 7, 8) >= 2, "what is over it lies on what is beside it");
    (w.player.x, w.player.y) = (6.3, 8.5);
    println!("in the way: {:?}", w.lost.iter().map(|l| (l.at, l.body.left)).collect::<Vec<_>>());
    go(&mut w, &Input { aim, mx: 1., ..Default::default() }, 4.);
    assert!(w.player.x > 8.2, "through at {}", w.player.x);
    w.audit().unwrap();
}

#[test]
fn a_ball_goes_through_a_hole_and_not_through_what_is_beside_it() {
    let shot = |hole: (f32, f32)| {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        w.lab_blocks_out(7, 8, hole.0, hole.1);
        go(&mut w, &Input::default(), 1.);
        w.lab_guard(10.5, 8.5, false);
        // On its feet: who sleeps lies lower than the hole.
        for m in &mut w.mobs { m.set(Mode::Idle); }
        (w.player.x, w.player.y, w.player.weapon) = (4.5, 8.5, Weapon::Pistol);
        let (hp, had) = (w.mobs[0].hp, w.mobs[0].body.left);
        assert_eq!(gem_core::masonry::room_in(&w.floor, 7.3, 8.3).map(|r| (r.0 <= hole.0 + 0.01, r.1 >= hole.1 - 0.01)), Some((true, true)));
        w.step(&Input { aim: Some(0.), attack: true, ..Default::default() });
        for _ in 0..4 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
        assert!(!open(&w, 7, 8));
        w.mobs[0].hp < hp || w.mobs[0].mode == Mode::Dead || w.mobs[0].body.left < had && had > 0
    };
    let h = EYE_H - 0.1;
    assert!(shot((h - 0.3, h + 0.3)), "through the hole");
    assert!(!shot((0., 0.5)), "and not over one that is low");
}

/// What is over a gap hangs on what is beside it, as far as its stuff bears that.
#[test]
fn a_wall_without_a_foot_comes_down_if_it_is_wide_enough() {
    let left = |biome, wide: i32| {
        let mut w = World::lab_walls(5, biome, 1);
        for y in 8..8 + wide { w.lab_blocks_out(7, y, 0., 1.); }
        let had: u32 = (8..8 + wide).map(|y| w.floor.walls.at(7, y).unwrap().stand().filter(|b| b.1.sound() > 0.).count() as u32).sum();
        go(&mut w, &Input::default(), 8.);
        let now: u32 = (8..8 + wide).map(|y| held(&w, 7, y)).sum();
        println!("{biome:?} {wide} wide: {now} of {had}, asked {:.2}", w.floor.walls.of.iter().map(|w| w.hangs().0).fold(0., f32::max));
        (now, had)
    };
    let (a, b) = left(Biome::Stone, 1);
    assert_eq!(a, b, "one tile stands");
    let (a, b) = left(Biome::Stone, 3);
    assert!(a * 2 < b, "three do not: {a} of {b}");
    let (a, b) = left(Biome::Timber, 3);
    assert_eq!(a, b, "timber does");
}

#[test]
fn a_bomb_blows_a_hole_and_the_pieces_lie_there() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    (w.player.x, w.player.y) = (3.5, 3.5);
    let b = w.floor.add_thing(ThingKind::Bomb, 6.5, 8.5, 0);
    (b.on, b.t) = (true, 0.01);
    go(&mut w, &Input::default(), 0.5);
    assert!(open(&w, 7, 8) && w.events.iter().any(|e| e.kind == Ev::WallFall), "{} blocks left", held(&w, 7, 8));
    let far = w.lost.iter().filter(|l| l.figure == gem_matter::Figure::Block && l.at.0 > 7.6).count();
    assert!(far >= 2, "away from the blast: {:?}", w.lost.iter().map(|l| l.at).collect::<Vec<_>>());
    let mut still = None;
    for n in 0..60 * 30 { w.step(&Input::default()); if w.floor.walls.quiet() && w.lost.iter().all(|l| l.rests) { still.get_or_insert(n as f32 / 60.); } else { still = None; } }
    println!("all of it at rest after {still:?} s");
    assert!(still.is_some_and(|s| s < 15.), "and it all comes to rest: {still:?}, {:?}", w.lost.iter().filter(|l| !l.rests).map(|l| (l.figure, l.at, l.v)).collect::<Vec<_>>());
    assert!(w.floor.reachable(true)[w.floor.idx(7.5, 8.5)]);
    w.audit().unwrap();
}

/// One block out of a wall never brings any more down, whatever wall that is; nor does a whole course out of a tile that has
/// wall on both sides. Two such tiles side by side, or the end of a wall, are another matter: that is a foot gone.
#[test]
fn a_wall_that_has_lost_one_block_stands() {
    for n in gem_asked::seeds(12) {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        w.mobs.clear();
        // Some walls are torn before anybody comes.
        let torn = out(&w).len();
        let may: Vec<(i32, i32)> = (0..w.floor.tiles.len()).map(|i| (i as i32 % w.floor.w, i as i32 / w.floor.w)).filter(|p| w.wall_gives(p.0, p.1) && w.building.weak_at(p.0, p.1).is_none() && SIDES.iter().any(|s| open(&w, p.0 + s.0, p.1 + s.1))).step_by(5).collect();
        let mut one = w.clone();
        // The one that lies at a man's chest, on whichever side.
        for (i, p) in may.iter().enumerate() { one.lab_block_out([p.0 as f32 + 0.25 + 0.5 * (i % 2) as f32, p.1 as f32 + 0.25 + 0.5 * (i / 2 % 2) as f32, 1.2]); }
        let had = out(&one);
        assert!((had.len() - torn) * 3 > may.len() * 2, "{} of {}, and {torn} before", had.len() - torn, may.len());
        go(&mut one, &Input::default(), 6.);
        assert_eq!(out(&one), had, "one block each, seed {n}");
        let mut apart: Vec<(i32, i32)> = vec![];
        for p in &may {
            let between = [(1, 0), (0, 1)].iter().any(|s| !open(&w, p.0 + s.0, p.1 + s.1) && !open(&w, p.0 - s.0, p.1 - s.1));
            if between && apart.iter().all(|q| (q.0 - p.0).abs().max((q.1 - p.1).abs()) > 3) { apart.push(*p); }
        }
        assert!(apart.len() > 15, "{} of {}", apart.len(), may.len());
        for p in &apart { w.lab_blocks_out(p.0, p.1, 1.1, 1.4); }
        let had = out(&w);
        go(&mut w, &Input::default(), 6.);
        assert_eq!(out(&w), had, "a course each, seed {n}");
        w.audit().unwrap();
    }
}

#[test]
fn it_is_the_same_every_time_and_can_be_written_down() {
    let run = || {
        let mut w = World::lab_walls(5, Biome::Stone, 2);
        for (x, y) in [(6.5, 8.5), (6.5, 4.5)] { let b = w.floor.add_thing(ThingKind::Bomb, x, y, 0); (b.on, b.t) = (true, 0.01); go(&mut w, &Input::default(), 3.); }
        w
    };
    let (a, b) = (run(), run());
    let blocks = |w: &World| out(w);
    assert!(!blocks(&a).is_empty());
    assert_eq!(blocks(&a), blocks(&b));
    assert_eq!(a.lost.iter().map(|l| (l.id, l.at)).collect::<Vec<_>>(), b.lost.iter().map(|l| (l.id, l.at)).collect::<Vec<_>>());
}

/// What the worst of it costs, against a floor where nothing happens.
#[test]
fn what_it_costs() {
    if !gem_asked::clock() { return; }
    let took = |bombs: usize, walled: bool| {
        let mut w = if walled { World::lab_walls(5, Biome::Stone, 2) } else { let mut w = World::lab(5); w.mobs.clear(); w };
        go(&mut w, &Input::default(), 0.5);
        for k in 0..bombs { let b = w.floor.add_thing(ThingKind::Bomb, if k % 2 == 0 { 6.5 } else { 9.5 }, 2.6 + 2.4 * (k / 2) as f32, 0); (b.on, b.t) = (true, 0.01); }
        let mut all = vec![];
        for _ in 0..600 { let t = std::time::Instant::now(); w.player.lives = 9; w.step(&Input::default()); all.push(t.elapsed().as_secs_f32() * 1000.); }
        let rest = all[540..].iter().sum::<f32>() / 60.;
        all.sort_by(f32::total_cmp);
        (all[300], all[594], all[599], rest)
    };
    for (what, bombs, walled) in [("nothing", 0, true), ("one bomb and no wall", 1, false), ("one bomb by a wall", 1, true), ("eight and no wall", 8, false), ("eight along a wall", 8, true)] { println!("ms a step (middle, 99 in 100, worst, once it lies): {what} {:.3?}", took(bombs, walled)); }
}

/// The roof lies on the walls too: where some are gone it hangs further, and what is left of them has more to bear.
#[test]
fn a_roof_feels_it_when_the_wall_under_it_goes() {
    // Of the bay beside (7, 8): with some wall gone far from it, and with that beside it gone.
    let share = |gone: std::ops::RangeInclusive<i32>| {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        for y in gone.clone() { w.lab_blocks_out(7, y, -1., 9.); }
        go(&mut w, &Input::default(), 6.);
        for y in gone { assert!(open(&w, 7, y) && held(&w, 7, y) == 0); }
        let i = (8 * w.floor.w + 6) as usize;
        let b = w.building.frames.iter().flat_map(|f| &f.bays).find(|b| b.tile == i).expect("the roof has been told");
        if b.gone { 9. } else { b.share() }
    };
    let (was, is) = (share(2..=2), share(7..=9));
    println!("asked of the bay beside the wall {was:.2}, and beside the gap {is:.2}");
    assert!(is > was * 1.1);
}

/// Aimed at the floor in front of a wall a blow goes to the floor, and at the foot of the wall to that.
#[test]
fn a_blow_goes_where_it_is_aimed() {
    let marks = |pitch: f32, x: f32| {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        (w.player.x, w.player.y) = (x, 8.5);
        w.step(&Input { aim: Some(0.), pitch, attack: true, ..Default::default() });
        go(&mut w, &Input { aim: Some(0.), pitch, ..Default::default() }, 0.6);
        w.floor.walls.at(7, 8).is_some()
    };
    assert!(marks(0., 6.) && marks(-0.7, 6.2), "the wall, and its foot");
    assert!(!marks(-1.1, 5.6), "the floor lies nearer");
}

/// Behind a wall with nothing behind it is rock. It is out of reach until the wall is open, and then it is wall like any other:
/// a way goes on for whoever digs on. That it goes past nothing is in `tests/picks.rs`.
#[test]
fn behind_a_niche_the_rock_goes_on() {
    let (mut dug, mut on) = (0, 0);
    for n in gem_asked::seeds(8) {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        w.mobs.clear();
        let (f, may) = (w.floor.clone(), w.floor.walls.may.clone());
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let Some((x, y, s)) = (0..may.len()).filter(|i| may[*i].is_some()).map(|i| (i as i32 % f.w, i as i32 / f.w)).filter(|p| w.wall_gives(p.0, p.1) && w.building.weak_at(p.0, p.1).is_none())
            .find_map(|(x, y)| SIDES.into_iter().find(|s| f.tiles[id(x + s.0, y + s.1)] == Tile::Void && f.tiles[id(x - s.0, y - s.1)].open()).map(|s| (x, y, s))) else { continue };
        assert!(!w.wall_gives(x + s.0, y + s.1), "from here nobody gets at it");
        w.lab_blocks_out(x, y, -1., 9.);
        go(&mut w, &Input::default(), 5.);
        assert!(open(&w, x, y), "seed {n}");
        dug += 1;
        assert_eq!(w.floor.tile((x + s.0) as f32 + 0.5, (y + s.1) as f32 + 0.5), Tile::Wall, "rock has a face now");
        if !w.wall_gives(x + s.0, y + s.1) { continue; }
        w.lab_blocks_out(x + s.0, y + s.1, -1., 9.);
        go(&mut w, &Input::default(), 5.);
        assert!(open(&w, x + s.0, y + s.1), "seed {n}");
        on += 1;
        w.audit().unwrap();
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(dug >= 6 && on >= 4, "{dug} dug, {on} went on"); }
}

/// A niche is work, and loud: what it takes by hand, and with a bomb.
#[test]
fn a_niche_is_not_free_cover() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (from, mut blows) = (w.time, 0);
    while !open(&w, 7, 8) {
        blows += 1;
        assert!(blows < 90);
        (w.player.x, w.player.y) = (6.3, if blows % 4 < 2 { 8.25 } else { 8.75 });
        let i = Input { aim: Some(0.), attack: true, pitch: [0f32, -0.35, -0.7, -0.95][blows % 7 % 4], ..Default::default() };
        w.step(&i);
        go(&mut w, &Input { attack: false, ..i }, 0.6);
    }
    let took = w.time - from;
    println!("by sword {took:.0} s and {blows} blows, each heard {} tiles off; a bomb {} tiles, once; {:.2} of the edge is gone", gem_core::tuning::noise::HIT, gem_core::tuning::noise::BOMB, w.player.gear.dull[Weapon::Sword as usize]);
    assert!(took > 15. && w.player.gear.dull[Weapon::Sword as usize] > 0.3);
    // And somebody asleep in the room does not sleep through it.
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    w.lab_guard(2.5, 4.5, false);
    w.mobs[0].set(Mode::Sleep);
    let mut blow = |x: f32, y: f32| {
        (w.player.x, w.player.y) = (x, y);
        w.step(&Input { aim: Some(0.), attack: true, ..Default::default() });
        go(&mut w, &Input { aim: Some(0.), ..Default::default() }, 0.6);
        w.mobs[0].mode != Mode::Sleep
    };
    // Four tiles off both times, but here it meets nothing.
    assert!(!(0..3).any(|_| blow(2.5, 8.5)), "a swing alone woke him");
    assert!((0..3).any(|_| blow(6.3, 4.5)), "slept through it");
}

/// A hundred tiles open on one floor: what is kept of them, and what a step costs once they lie still.
#[test]
fn a_hundred_open_walls_are_cheap_to_keep() {
    let mut w = World::new(seed(3), Delver::ALL[0]);
    w.mobs.clear();
    let save = w.checkpoint().len();
    let may: Vec<(i32, i32)> = (0..w.floor.tiles.len()).map(|i| (i as i32 % w.floor.w, i as i32 / w.floor.w)).filter(|p| w.wall_gives(p.0, p.1) && w.building.weak_at(p.0, p.1).is_none() && SIDES.iter().any(|s| open(&w, p.0 + s.0, p.1 + s.1))).take(100).collect();
    let idle = { let t = std::time::Instant::now(); go(&mut w, &Input::default(), 5.); t.elapsed().as_secs_f32() * 1000. / 300. };
    for p in &may { w.lab_blocks_out(p.0, p.1, -1., 9.); go(&mut w, &Input::default(), 0.1); }
    go(&mut w, &Input::default(), 20.);
    let after = { let t = std::time::Instant::now(); go(&mut w, &Input::default(), 5.); t.elapsed().as_secs_f32() * 1000. / 300. };
    assert_eq!(may.len(), 100);
    assert!(may.iter().all(|p| open(&w, p.0, p.1)));
    let (bytes, tiles) = w.floor.walls.weighs();
    println!("{tiles} tiles in {bytes} bytes; {idle:.3} ms a step before, {after:.3} after; the save is {save} bytes, and {} now", w.checkpoint().len());
    assert!(bytes < 600_000 && w.checkpoint().len() == save);
    // Laid roof keeps its body until its grains find somewhere to settle. All else gives way to the budget.
    let lie = w.lost.iter().filter(|l| l.shard.is_some() && l.figure != gem_matter::Figure::RoofTile).count();
    assert!(lie <= gem_core::tuning::shards::MOST, "{lie}");
}

/// Nobody wrote this: a torch on a wall comes down with the wall, and what is spilled at its foot burns.
#[test]
fn a_wall_that_goes_can_set_a_room_on_fire() {
    let burns = |oil: bool| {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        let t = w.floor.add_thing(ThingKind::Torch, 6.92, 9.5, 0);
        (t.face, t.on) = (std::f32::consts::PI, true);
        if oil { for y in 0..3 { w.lab_pour(gem_matter::Stuff::Oil, 6.4, 8.8 + 0.6 * y as f32); } }
        go(&mut w, &Input::default(), 0.5);
        assert!(w.fires.is_empty(), "it hangs there and does nothing");
        w.lab_blocks_out(7, 9, -1., 9.);
        let mut most = 0;
        for _ in 0..180 { w.player.lives = 9; w.step(&Input::default()); most = most.max(w.fires.len()); }
        assert!(open(&w, 7, 9));
        most
    };
    let (dry, oil) = (burns(false), burns(true));
    println!("fires at most: {dry} on bare stone, {oil} with oil at its foot");
    assert!(oil > dry + 1);
}

/// Now that nearly every wall opens, one that hides something is still told from the rest: it does not open, and it sounds hollow.
#[test]
fn what_refuses_because_of_a_hollow_sounds_hollow() {
    let (mut hollow, mut sound) = (0, 0);
    for n in gem_asked::seeds(40) {
        let whole = World::lab_on(Floor::generate(seed(n), n % 3 + 1, Options::default()));
        let f = &whole.floor;
        let near = |x: i32, y: i32| whole.secrets.hollows.iter().any(|h| (h.seam.0 - x).abs().max((h.seam.1 - y).abs()) <= 3);
        for i in 0..f.tiles.len() {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            if f.walls.may[i].is_none() || !near(x, y) || whole.building.weak_at(x, y).is_some() { continue; }
            let Some(s) = SIDES.iter().find(|s| { let k = f.idx((x + s.0) as f32 + 0.5, (y + s.1) as f32 + 0.5); f.tiles[k] == Tile::Floor && f.flags[k] & (SOLID | OPAQUE) == 0 && f.things.iter().all(|t| t.gone || (t.x - (x + s.0) as f32 - 0.5).hypot(t.y - (y + s.1) as f32 - 0.5) > 1.5) }) else { continue };
            let mut w = whole.clone();
            w.mobs.clear();
            let (px, py) = (x as f32 + 0.5 + s.0 as f32 * 1.1, y as f32 + 0.5 + s.1 as f32 * 1.1);
            let p = &mut w.player;
            (p.x, p.y, p.px, p.py, p.face) = (px, py, px, py, (-s.1 as f32).atan2(-s.0 as f32));
            let face = p.face;
            let mut rings = 0;
            w.step(&Input { aim: Some(face), attack: true, ..Default::default() });
            for _ in 0..40 { rings += w.events.iter().filter(|e| e.kind == Ev::Hollow).count(); w.step(&Input { aim: Some(face), ..Default::default() }); }
            assert_eq!(rings > 0, !w.wall_gives(x, y), "seed {n}: ({x}, {y}) from ({px}, {py})");
            if rings > 0 { hollow += 1 } else { sound += 1 }
        }
    }
    println!("struck near hollows: {hollow} sounded hollow and give nothing, {sound} sound and give");
    if gem_asked::all("how many there are of all the seeds") { assert!(hollow > 5 && sound > 5); }
}

/// One bomb beside a wall on a real floor: how much of the roof comes down with walls that open, and how much without.
#[test]
fn a_bomb_by_a_wall_is_no_landslide() {
    if !gem_asked::all("shares of 60 bombs") { return; }
    let mut fell = [vec![], vec![]];
    for n in 0..60u32 {
        let whole = World::lab_on(Floor::generate(seed(n), n % 3 + 1, Options::default()));
        let f = &whole.floor;
        let all: Vec<(f32, f32)> = (0..f.tiles.len()).filter(|i| f.walls.may[*i].is_some()).flat_map(|i| { let (x, y) = (i as i32 % f.w, i as i32 / f.w); SIDES.iter().map(move |s| ((x + s.0) as f32 + 0.5, (y + s.1) as f32 + 0.5)) }).filter(|p| { let k = f.idx(p.0, p.1); f.tiles[k] == Tile::Floor && f.flags[k] & (SOLID | OPAQUE) == 0 }).collect();
        for k in 0..2 {
            let at = all[(n as usize * 7919 + k * 104_729) % all.len()];
            for (open, fell) in fell.iter_mut().enumerate() {
                let mut w = whole.clone();
                w.mobs.clear();
                if open == 0 { w.floor.walls.may.fill(None); }
                w.lab_bomb(at.0, at.1);
                go(&mut w, &Input::default(), 20.);
                fell.push(w.building.fallen.len());
            }
        }
    }
    let said = fell.map(|mut f| { f.sort(); let n = f.len(); (f.iter().sum::<usize>() as f32 / n as f32, f[n / 2], f[n * 9 / 10], f[n - 1]) });
    println!("bays of roof a bomb by a wall brings down (mean, middle, nine in ten, worst): {:?} with walls that stand, {:?} with walls that open", said[0], said[1]);
    assert!(said[1].0 < 0.6 && said[1].1 == 0 && said[1].2 <= 2, "{said:?}");
}

/// What a wall is built of says how long somebody is at it.
#[test]
fn every_kind_of_wall_has_its_price() {
    // Blows that were really struck, each when the one before is over, from four beginnings: the middle of them.
    let price = |biome: Biome, with: Weapon| {
        let mut all = gem_asked::map(0..4, |way| {
            let mut w = World::lab_walls(5, biome, 1);
            w.player.weapon = with;
            let (from, mut blows) = (w.time, 0);
            while !open(&w, 7, 8) && blows < 100 {
                blows += 1;
                let k = blows + way as usize;
                (w.player.x, w.player.y) = (6.3, if k % 4 < 2 { 8.25 } else { 8.75 });
                let i = Input { aim: Some(0.), attack: true, pitch: [0f32, -0.35, -0.7, -0.95][k % 7 % 4], ..Default::default() };
                w.step(&i);
                while w.time <= w.player.ready_at || w.player.act == Act::Attack { go(&mut w, &Input { attack: false, ..i }, 1. / 60.); }
            }
            (blows, w.time - from)
        });
        all.sort_by_key(|a| a.0);
        println!("{biome:?}, {with:?}: {all:?}");
        all[2]
    };
    let all: Vec<(Biome, (usize, f32))> = [Biome::Timber, Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone].into_iter().map(|b| (b, price(b, Weapon::Sword))).collect();
    let of = |b: Biome| all.iter().find(|a| a.0 == b).unwrap().1;
    assert!(all.iter().all(|a| a.1.0 >= 8), "a door is quicker: {all:?}");
    assert!((9..=14).contains(&of(Biome::Timber).0) && of(Biome::Timber).0 as f32 <= of(Biome::Stone).0 as f32 * 0.65, "a blade goes through wood long before stone breaks: {all:?}");
    // Brick is sooner broken than stone, and no softer than timber.
    for b in [Biome::Cistern, Biome::Ember] { let k = of(b).0 as f32 / of(Biome::Stone).0 as f32; assert!(k < 0.95 && of(b).0 > of(Biome::Timber).0, "{b:?} {k}: {all:?}"); }
    for b in [Biome::Stone, Biome::Timber, Biome::Cistern] {
        let axe = price(b, Weapon::Axe);
        assert!(axe.0 < of(b).0, "{b:?}: {axe:?} by axe, {:?} by sword", of(b));
    }
}

#[test]
fn a_fire_takes_exposed_grains_from_generated_timber() {
    use gem_matter::{GRAIN, Stuff};
    let mut seen = 0;
    for seed in 0..24 {
        let mut w = World::lab_on(Floor::generate(seed, 1, Options::default()));
        w.mobs.clear();
        let Some((x, y, side, from)) = (0..w.floor.tiles.len()).find_map(|i| {
            let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
            if w.floor.tiles[i] != Tile::Wall || w.floor.faced(i) != Stuff::Wood || !w.wall_gives(x, y) { return None; }
            gem_core::building::SIDES.into_iter().find_map(|(dx, dy)| {
                let from = ((x + dx) as f32 + 0.5, (y + dy) as f32 + 0.5);
                (w.floor.tile(from.0, from.1).open() && w.floor.door_at[w.floor.idx(from.0, from.1)] < 0
                    && w.floor.ceil[i] > w.floor.ground_at(from.0, from.1) + 2.25).then_some((x, y, (dx, dy), from))
            })
        }) else { continue };
        let ground = w.floor.ground_at(from.0, from.1);
        let points: Vec<_> = (0..gem_core::bond::TILE).filter_map(|row| {
            let along = (row as f32 + 0.5) * GRAIN - 0.5;
            let face = 0.5 - GRAIN * 0.5;
            let (a, b) = (x as f32 + 0.5 + side.0 as f32 * face + side.1 as f32 * along, y as f32 + 0.5 + side.1 as f32 * face + side.0 as f32 * along);
            let low = [a, b, ground + 0.75];
            let high = [a, b, ground + 2.2];
            let p = w.floor.stands_at(low)?.0;
            let q = w.floor.stands_at(high)?.0;
            (p.of == Stuff::Wood).then_some((low, high, q.id))
        }).collect();
        assert!(!points.is_empty(), "seed {seed}: the wall has timber on its face");
        w.lab_light(from.0, from.1);
        for _ in 0..60 { w.step(&Input::default()); }
        w.audit().unwrap();
        let lost = |w: &World| points.iter().filter(|(p, ..)| w.floor.stands_at(*p).is_none()).count();
        let whole = |w: &World| points.iter().all(|(_, p, id)| w.floor.stands_at(*p).is_some_and(|p| p.0.id == *id));
        assert!(lost(&w) > 0 && whole(&w), "seed {seed} at {x},{y}: {} grains have gone below the intact timber", lost(&w));
        assert!(w.air_of(Stuff::Ash, from.0, from.1) > 0.);
        let restored = World::save_unpack(&w.save_pack()).0.expect("the charred wall saves");
        assert!(lost(&w) == lost(&restored) && whole(&restored));
        println!("seed {seed}: fire at {from:?} takes {} grains from ({x},{y})", lost(&w));
        seen += 1;
        if seen == 2 { break; }
    }
    assert_eq!(seen, 2, "two generated timber walls at an open floor");
}

/// Flames beside a wall eat it if it burns: through timber in the end, and never through stone.
#[test]
fn fire_goes_through_timber() {
    let left = |biome: Biome| {
        let mut w = World::lab_walls(5, biome, 1);
        w.player.x = 2.5;
        let whole = 24;
        for n in 0..60 * 40 {
            if n % 60 == 0 { w.lab_light(6.5, 8.5); }
            w.player.lives = 9;
            w.step(&Input::default());
            if open(&w, 7, 8) { println!("{biome:?}: through after {:.0} s", n as f32 / 60.); return 0; }
        }
        w.floor.walls.at(7, 8).map_or(whole, |b| b.stand().count())
    };
    assert_eq!(left(Biome::Timber), 0);
    assert!(left(Biome::Stone) > 20);
}

/// Whoever stands where a wall is about to come down is told in time, and loses one heart by it, however much of it there is.
#[test]
fn a_wall_says_so_before_it_drops_on_anybody() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    for y in 8..=10 { w.lab_blocks_out(7, y, -1., 1.9); }
    let (mut told, mut hit, mut signs) = (vec![], None, 0);
    for n in 0..60 * 12 {
        // Right under it, and in no hurry. On a heap it would go to dust, which hurts nobody.
        (w.player.x, w.player.y) = (7.5, 9.5);
        w.events.clear();
        w.step(&Input::default());
        if n < 20 { w.lost.clear(); }
        let said = w.events.iter().filter(|e| e.kind == Ev::Groan && (e.x - 7.5).hypot(e.y - 9.5) < 1.6).count();
        signs += said;
        if said > 0 { told.push(w.time); }
        if w.player.lives < 9 && hit.is_none() { hit = Some(w.time); }
    }
    println!("told at {told:?}, hit at {hit:?}, {signs} groans, lives {}", w.player.lives);
    let hit = hit.expect("it did come down");
    assert!(told.iter().any(|t| (0.8..2.).contains(&(hit - t))), "not long before, and long enough: {told:?}, {hit}");
    assert!((2..=12).contains(&signs), "it goes on saying so, and does not babble: {signs}");
    assert_eq!(w.player.lives, 8, "one fall, one heart");
}

/// What somebody knocks out of a wall does not cost them a heart.
#[test]
fn what_you_knock_out_yourself_does_not_hurt() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    for blows in 0..60 {
        (w.player.x, w.player.y) = (6.5, if blows % 4 < 2 { 8.25 } else { 8.75 });
        let i = Input { aim: Some(0.), attack: true, pitch: [0.5f32, 0., -0.35, -0.7][blows % 7 % 4], ..Default::default() };
        w.step(&i);
        for _ in 0..36 { w.step(&Input { attack: false, ..i }); }
        assert_eq!(w.player.lives, 9, "blow {blows}: {:?}", w.fate.losses.last().map(|l| l.by.clone()));
        if open(&w, 7, 8) { return; }
    }
    panic!("not through");
}

/// A wall with a hole in it that will stand complains, less and less, and is still; until something more is asked of it.
#[test]
fn a_wall_that_stands_falls_quiet() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let said = |w: &mut World, s: f32| { let mut at = vec![]; for _ in 0..(s * 60.) as u32 { w.events.clear(); w.player.lives = 9; w.step(&Input::default()); at.extend(w.events.iter().filter(|e| e.kind == Ev::Groan).map(|_| w.time)); } at };
    w.lab_blocks_out(7, 8, -1., 1.9);
    let first = said(&mut w, 15.);
    let then = said(&mut w, 30.);
    println!("one tile: {first:?}, then {then:?}; {:?}", w.floor.walls.at(7, 8).map(|b| b.hangs()));
    assert!(held(&w, 7, 8) > 0, "it stands");
    assert!(first.len() <= 5 && then.is_empty());
    w.lab_blocks_out(7, 9, -1., 1.9);
    w.lab_blocks_out(7, 10, -1., 1.9);
    let more = said(&mut w, 15.);
    let end = said(&mut w, 30.);
    println!("three tiles: {more:?}, then {end:?}; left {} {} {}", held(&w, 7, 8), held(&w, 7, 9), held(&w, 7, 10));
    assert!(!more.is_empty() && more.len() <= 12 && end.is_empty());
}

/// What a save is asked before it is read must be true of all that can happen: a save that is refused is a run that is gone.
#[test]
fn walls_are_always_such_as_a_save_may_hold() {
    let good = |w: &World, at: &str| assert!(w.floor.walls.sane(w.floor.w, w.floor.h), "{at}");
    for n in gem_asked::seeds(12) {
        let mut w = World::new(seed(n) ^ 41, Delver::ALL[0]);
        good(&w, "nobody has touched them");
        let f = w.floor.clone();
        // Bombs at walls all over the floor, and a look at every step of what comes of them.
        let by: Vec<(f32, f32)> = (0..f.tiles.len()).filter(|i| f.walls.may[*i].is_some()).step_by(37).filter_map(|i| {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            SIDES.iter().map(|s| ((x + s.0) as f32 + 0.5, (y + s.1) as f32 + 0.5)).find(|p| f.tile(p.0, p.1).open())
        }).collect();
        for p in by.iter().take(24) {
            w.lab_bomb(p.0, p.1);
            for k in 0..12 { w.player.lives = 9; w.step(&Input::default()); w.events.clear(); good(&w, &format!("seed {n}, {k} steps after a bomb at {p:?}")); if w.depth != 1 { break; } }
        }
        assert!(w.depth != 1 || !w.floor.walls.of.is_empty(), "seed {n}: nothing was bitten");
    }
    // A wall whose foot is gone, till all of it lies.
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    w.lab_blocks_out(7, 8, 0., 0.5);
    for k in 0..400 { w.step(&Input::default()); w.events.clear(); good(&w, &format!("{k} steps after its foot went")); }
    // And one that is not of this floor is refused.
    assert!(!w.floor.walls.sane(w.floor.w + 1, w.floor.h));
}

/// A block shows how worn it is before it comes out, and whoever draws it is told when that changes, without laying out the floor again.
#[test]
fn a_block_is_seen_to_wear_before_it_goes() {
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (aim, mut seen) = (Some(0.), std::collections::BTreeSet::new());
    for blow in 0..60 {
        if open(&w, 7, 8) { break; }
        (w.player.x, w.player.y) = (6.3, if blow % 4 < 2 { 8.25 } else { 8.75 });
        let pitch = [0f32, -0.35, -0.7, -0.95][blow % 7 % 4];
        let how = |w: &World| -> Vec<Option<u8>> { w.floor.walls.at(7, 8).map_or(vec![], |t| t.blocks.iter().map(|b| b.there.then(|| b.worn())).collect()) };
        let (was, wears) = (how(&w), w.floor.walls.wears);
        w.step(&Input { aim, attack: true, pitch, ..Default::default() });
        go(&mut w, &Input { aim, pitch, ..Default::default() }, 0.6);
        let now = how(&w);
        if was.is_empty() { continue; }
        // Of those that are still there.
        let more: Vec<u8> = was.iter().zip(&now).filter_map(|(a, b)| a.zip(*b)).filter(|(a, b)| a != b).map(|(_, b)| b).collect();
        assert!(more.is_empty() || w.floor.walls.wears != wears, "blow {blow}: {more:?}, and nobody was told");
        seen.extend(more);
    }
    assert!(!seen.is_empty() && seen.iter().all(|k| (1..=8).contains(k)), "{seen:?}");
}

/// Whatever comes down because nothing holds it has groaned over the spot in time to get away, on whichever floor and however
/// the wall was hurt. What was beaten or blown out comes at once: that was a blow.
#[test]
fn no_block_falls_without_a_groan() {
    let (mut fell, mut least) = (0, f32::MAX);
    for n in gem_asked::seeds(24) {
        let mut w = World::new(seed(n) ^ 91, Delver::ALL[0]);
        let f = w.floor.clone();
        let by: Vec<(f32, f32)> = (0..f.tiles.len()).filter(|i| f.walls.may[*i].is_some()).step_by(29).filter_map(|i| {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            SIDES.iter().map(|s| ((x + s.0) as f32 + 0.5, (y + s.1) as f32 + 0.5)).find(|p| f.tile(p.0, p.1).open())
        }).collect();
        let mut groans: Vec<(f32, f32, f32)> = vec![];
        'floor: for (k, p) in by.iter().take(30).enumerate() {
            // Two beside each other now and then, for a wide gap.
            w.lab_bomb(p.0, p.1);
            if k % 3 == 0 { w.lab_bomb(p.0 + 0.3, p.1 + 0.3); }
            for _ in 0..90 {
                let was = w.floor.walls.clone();
                w.player.lives = 9;
                w.events.clear();
                w.step(&Input::default());
                if w.depth != 1 { break 'floor; }
                groans.extend(w.events.iter().filter(|e| e.kind == Ev::Groan).map(|e| (e.x, e.y, w.time)));
                if w.events.iter().any(|e| e.kind == Ev::Boom) { continue; }
                for (x, y, b) in out(&w) {
                    if was.at(x, y).and_then(|t| t.block(b)).is_none_or(|b| !b.there || b.worn() == 8) || w.floor.walls.at(x, y).unwrap().block(b).unwrap().there { continue; }
                    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                    let told = groans.iter().filter(|g| (g.0 - x).hypot(g.1 - y) < 2.5 && w.time - g.2 < 2.5).map(|g| w.time - g.2).fold(0., f32::max);
                    if told < 0.8 { println!("{:?}; groans {:?}; now {}", was.at(x as i32, y as i32).and_then(|t| t.block(b)), groans.iter().filter(|g| w.time - g.2 < 3.).collect::<Vec<_>>(), w.time); }
                    assert!(told >= 0.8, "seed {n}: a block at {x} {y} fell {told:.2} s after the first groan near it");
                    (fell, least) = (fell + 1, least.min(told));
                }
            }
        }
    }
    println!("{fell} blocks fell for want of a hold, told {least:.2} s before at the least");
    if gem_asked::all("how many there are of all the seeds") { assert!(fell > 50, "only {fell} fell"); }
}

/// Which pieces of a wall lie on nothing: neither on the ground nor on something that itself lies there.
fn in_the_air(w: &World) -> Vec<(f32, f32, f32)> {
    let all: Vec<(f32, f32, f32)> = w.lost.iter().filter(|l| l.figure == gem_matter::Figure::Block).map(|l| (l.at.0, l.at.1, l.at.2)).collect();
    let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    all.iter().copied().filter(|l| l.2 > 0.55 && !all.iter().any(|o| o.2 < l.2 - 0.1 && far((o.0, o.1), (l.0, l.1)) < 0.75)
        && !w.floor.things.iter().any(|t| t.solid && !t.gone && far((t.x, t.y), (l.0, l.1)) < 0.9)).collect()
}
/// Out of walls that are open on one side only, all over real floors: what was behind comes out the same way as what was before it.
#[test]
fn nothing_out_of_a_wall_hangs_in_the_air() {
    let (mut n, mut moving) = (0, 0);
    for s in gem_asked::seeds(10) { for (from, to) in [(0., 1.), (0.5, 1.5), (0.9, 1.9)] {
        let mut w = World::new(seed(s) ^ 6, Delver::ALL[0]);
        for m in &mut w.mobs { m.gone = true; }
        let f = w.floor.clone();
        let all: Vec<(i32, i32)> = (0..f.tiles.len()).filter(|i| f.walls.may[*i].is_some()).step_by(61).map(|i| (i as i32 % f.w, i as i32 / f.w)).collect();
        for c in all.chunks(6) {
            for (x, y) in c { w.lab_blocks_out(*x, *y, from, to); }
            go(&mut w, &Input::default(), 6.);
            if w.depth != 1 { break; }
            n += w.lost.len();
            moving += w.lost.iter().filter(|l| !l.rests).count();
            assert_eq!(in_the_air(&w), vec![], "seed {s}, out of {c:?} from {from} to {to}");
            w.lost.clear();
        }
    } }
    println!("{n} pieces, and all of them lie but {moving}");
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 300 && moving * 50 < n, "{moving} of {n} find no rest"); }
}
/// A piece that lay on another comes down when that is gone, whatever took it.
/// How high over the ground the lowest grain of a fallen piece is.
fn underside(l: &gem_core::lost::Lost) -> f32 {
    let p = gem_matter::plan(l.figure);
    (0..l.body.skin.len()).filter(|i| l.body.skin[*i].held && !p.slots[*i].thin).map(|i| l.parts[p.slots[i].part as usize].put(p.slots[i].at).2).fold(f32::MAX, f32::min)
}
#[test]
fn what_lay_on_a_piece_that_goes_comes_down() {
    let mut tried = 0;
    for s in gem_asked::seeds(6) { for biome in [Biome::Stone, Biome::Timber, Biome::Moss] { for (from, to) in [(0.5, 2.), (0.3, 1.2)] {
        let mut w = World::lab_walls(5 + s, biome, 1);
        w.lab_blocks_out(7, 8, from, to);
        go(&mut w, &Input::default(), 12.);
        // One that touches the floor nowhere, and all that lies lower beside it.
        let Some((id, at)) = w.lost.iter().filter(|l| l.rests && underside(l) > 0.1).max_by(|a, b| underside(a).total_cmp(&underside(b))).map(|l| (l.id, underside(l))) else { continue };
        w.lost.retain(|l| l.id == id);
        tried += 1;
        go(&mut w, &Input::default(), 2.);
        assert!(w.lost.iter().all(|l| underside(l) < 0.05), "{biome:?}: it lay at {at:.2} and is at {:?} with nothing under it", w.lost.iter().map(underside).collect::<Vec<_>>());
    } } }
    println!("{tried} lay on others");
    if gem_asked::all("how many there are of all the seeds") { assert!(tried > 0, "nothing ever lay on anything"); }
}

/// Whatever was done to a room after its walls were laid, a wonder put into it above all.
#[test]
fn walls_go_up_to_the_roof_there_is() {
    let (mut wonders, mut looked) = (0, 0);
    for n in 0..40 {
        let w = World::new(seed(n), Delver::ALL[0]);
        let f = &w.floor;
        wonders += w.wonder.is_some() as u32;
        for y in 0..f.h { for x in 0..f.w { for (dx, dy) in SIDES {
            let (i, p) = ((y * f.w + x) as usize, f.walls.plots.get(((y + dy) * f.w + x + dx) as usize));
            let Some(p) = p.filter(|p| f.tiles[i].open() && p.is == bond::Is::Wall) else { continue };
            assert!(p.hi as f32 >= (f.ceil[i] * bond::TILE as f32).round() && p.lo as f32 <= (f.ground[i] * bond::TILE as f32).round(), "seed {n} at {x} {y}: {p:?} for {} to {}", f.ground[i], f.ceil[i]);
            looked += 1;
        } } }
    }
    assert!(wonders > 2 && looked > 10_000, "{wonders} {looked}");
}
