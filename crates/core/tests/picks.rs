//! What digs, and what comes of it.

use gem_core::paving::TILE;
use gem_core::map::*;
use gem_core::*;
use gem_core::tuning::{EYE_H, FLOORS};
use gem_matter::Figure;

fn open(w: &World, x: i32, y: i32) -> bool { w.floor.tile(x as f32 + 0.5, y as f32 + 0.5).open() }
fn go(w: &mut World, i: &Input, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(i); } }
fn seed(n: u32) -> u32 { n.wrapping_mul(2_654_435_761) ^ 0x51 }
/// Wherever there is no wall, whatever stands there; not through a gate.
fn walk(f: &Floor, from: (f32, f32), gates: &[usize]) -> Vec<bool> {
    let mut seen = vec![false; f.tiles.len()];
    let mut next = vec![f.idx(from.0, from.1)];
    while let Some(i) = next.pop() {
        if std::mem::replace(&mut seen[i], true) { continue; }
        next.extend([1, -1, f.w, -f.w].map(|d| (i as i32 + d) as usize).into_iter().filter(|j| f.tiles[*j].open() && !gates.contains(j)));
    }
    seen
}
/// One blow, east, at so high a place on the wall before the player.
fn blow(w: &mut World, y: f32, z: f32) {
    w.player.y = y;
    let far = nav::ray(&w.floor, w.player.x, y, 0., 3.).min(1.);
    let i = Input { aim: Some(0.), pitch: ((z - EYE_H + 0.1) / far).atan(), ..Default::default() };
    w.player.ready_at = 0.;
    w.step(&Input { attack: true, ..i });
    go(w, &i, 0.9);
}
/// Through one tile, from the west, as anybody would: from the top down, now on one side and now on the other. Says in how many blows.
fn through(w: &mut World, x: i32, y: i32, most: u32) -> Option<u32> {
    for n in 0..most {
        if open(w, x, y) { return Some(n); }
        w.player.x = x as f32 - 0.6;
        // Where there is something left.
        let t = TILE as f32;
        let at = w.floor.walls.at(x, y).and_then(|b| w.floor.walls.left(b).map(|q| ((q.from[1] as f32 / t).max(y as f32), (q.to[1] as f32 / t).min(y as f32 + 1.), q.from[2] as f32 / t, q.to[2] as f32 / t))
            .filter(|q| q.1 - q.0 > 0.05 && q.3 > STEP + 0.05 && q.2 < 1.75).max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.total_cmp(&a.0))));
        let (y, z) = at.map_or((y as f32 + 0.25, 1.7), |q| ((q.0 + q.1) / 2., ((q.2 + q.3) / 2.).clamp(0.3, 1.7)));
        blow(w, y, z);
    }
    None
}
fn with_pick(biome: Biome, thick: i32) -> World { let mut w = World::lab_walls(5, biome, thick); w.lab_pick(); w }

#[test]
fn a_miner_drops_what_he_digs_with() {
    // Struck down, he leaves it on the floor, and it goes into the next hand that wants it.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_guard(9.5, 6.1, false);
    (w.player.x, w.player.y, w.player.safe_until) = (9.5, 7.2, f32::MAX);
    let up = Input { aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() };
    let mut n = 0;
    while !w.lost.iter().any(|l| w.would_do(l)) { n += 1; assert!(n < 3600, "nothing fell from his hand"); for m in &mut w.mobs { m.hp = 1; } w.step(&Input { attack: n % 60 == 1, ..up }); }
    go(&mut w, &up, 1.);
    // It is there for whoever comes back for it, long after.
    (w.player.x, w.player.y) = (15., 10.);
    go(&mut w, &up, 150.);
    let l = w.lost.iter().find(|l| w.would_do(l)).expect("what he held");
    assert_eq!(l.figure, Figure::Bonehand);
    (w.player.x, w.player.y) = (l.at.0, l.at.1 + 1.);
    for _ in 0..30 { w.step(&Input { pitch: -0.9, ..up }); }
    w.step(&Input { pitch: -0.9, use_: true, ..up });
    assert_eq!(w.player.holds().name, "A pick");
    assert!(w.digs() > 0.5);
    // What he holds and what lies in a mine are one thing.
    let of = |f: Figure| { let mut w = World::lab(5); w.mobs.clear(); w.lab_found(f, (0., 1.), w.player.x, w.player.y - 0.5); go(&mut w, &Input::default(), 1.); w.step(&Input { use_: true, ..Default::default() }); println!("{f:?}: {:?} {:?} digs {}", w.player.holds(), w.wields(), w.digs()); (w.player.holds().name, w.digs()) };
    let (his, lies) = (of(Figure::Bonehand), of(Figure::WPick));
    assert_eq!((his.0, lies.0), ("A pick", "A pick"));
    assert!(his.1 > 0.5 && (his.1 - lies.1).abs() < 0.3, "{his:?} {lies:?}");
    assert_eq!(of(Figure::WSword).1, 0.);
}

#[test]
fn stone_comes_out_and_timber_does_not() {
    let blows = |biome, pick: bool, weapon| { let mut w = if pick { with_pick(biome, 1) } else { World::lab_walls(5, biome, 1) }; if !pick { w.equip(weapon); } let n = through(&mut w, 7, 8, 120); w.audit().unwrap(); println!("{biome:?} {} {n:?}, dull {}", w.player.holds().name, w.player.gear.dull[w.player.weapon as usize]); n };
    let (pick, sword) = (blows(Biome::Stone, true, Weapon::Sword).unwrap(), blows(Biome::Stone, false, Weapon::Sword).unwrap_or(120));
    assert!((8..=20).contains(&pick) && sword >= pick * 2, "{pick} against {sword}");
    let (pick, axe) = (blows(Biome::Timber, true, Weapon::Axe).unwrap_or(120), blows(Biome::Timber, false, Weapon::Axe).unwrap());
    assert!(pick > axe * 2, "{pick} against {axe}");
}

/// Three tiles of rock, dug and walked through, and all of it there again after a save.
#[test]
fn a_way_goes_on_and_is_kept() {
    let mut w = with_pick(Biome::Stone, 3);
    assert!(!w.wall_gives(8, 8), "nobody gets at the middle of it from here");
    let mut blows = vec![];
    for x in 7..10 {
        blows.push(through(&mut w, x, 8, 60).unwrap_or_else(|| panic!("stuck at {x}: {}", w.notice)));
        go(&mut w, &Input::default(), 2.);
        (w.player.x, w.player.y) = (x as f32 - 0.6, 8.5);
        go(&mut w, &Input { aim: Some(0.), mx: 1., ..Default::default() }, 1.5);
        assert!(w.player.x > x as f32 + 0.3, "cannot get into {x}: {}", w.player.x);
        w.audit().unwrap();
        if x == 8 {
            let again = World::save_unpack(&w.save_pack()).0.expect("a save");
            assert!(open(&again, 7, 8) && open(&again, 8, 8) && again.wall_gives(9, 8));
            w = again;
        }
    }
    println!("{blows:?} blows, {} of the point is gone", w.player.gear.dull[Weapon::Found as usize]);
    assert!(w.player.gear.dull[Weapon::Found as usize] < 0.8);
}

/// However far somebody digs, on whatever floor: past no lock, into no shut room, and not out of the map.
#[test]
fn no_way_that_is_dug_leads_past_a_lock() {
    let (mut dug, mut deep) = (0, 0);
    for n in 0..12 {
        let mut w = World::lab_on(Floor::generate(seed(n), n % 3 + 1, Options::default()));
        w.mobs.clear();
        let was = w.floor.clone();
        let gates: Vec<usize> = was.doors.iter().filter(|d| !matches!(d.kind, DoorKind::Door | DoorKind::Arch)).flat_map(|d| d.tiles()).map(|(x, y)| (y * was.w + x) as usize).collect();
        let reach = walk(&was, was.start, &gates);
        let near = |w: &World| (0..was.tiles.len()).map(|i| (i as i32 % was.w, i as i32 / was.w)).filter(|p| was.tiles[(p.1 * was.w + p.0) as usize] != Tile::Floor && w.wall_gives(p.0, p.1)).collect::<Vec<_>>();
        for k in 0..60usize {
            let all = near(&w);
            // One way that goes on from where it is, and not sixty niches.
            let Some(p) = all.iter().copied().max_by_key(|p| (w.floor.opened.iter().rev().take(1).any(|i| (*i as i32 % was.w - p.0).abs() + (*i as i32 / was.w - p.1).abs() == 1), (p.0 as usize * 7919 + p.1 as usize * 104_729 + k) % 997)) else { break };
            w.lab_blocks_out(p.0, p.1, -1., 9.);
            go(&mut w, &Input::default(), 0.1);
            if !open(&w, p.0, p.1) { continue; }
            dug += 1;
            deep += [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().all(|d| !was.tiles[((p.1 + d.1) * was.w + p.0 + d.0) as usize].open()) as u32;
            assert!(p.0 > 1 && p.1 > 1 && p.0 < was.w - 2 && p.1 < was.h - 2);
        }
        let now = walk(&w.floor, was.start, &gates);
        for i in 0..was.tiles.len() { assert!(!now[i] || reach[i] || !was.tiles[i].open(), "seed {n}: {i} is behind something"); }
        w.audit().unwrap();
    }
    println!("{dug} tiles dug, {deep} of them behind another");
    assert!(dug > 300 && deep > 60, "{dug} {deep}");
}

#[test]
fn a_blow_that_does_nothing_says_so() {
    let mut w = with_pick(Biome::Stone, 1);
    w.floor.walls.may.fill(None);
    (w.player.x, w.player.y) = (6.4, 8.5);
    blow(&mut w, 8.5, 1.3);
    assert!(w.notice.contains("skids off"), "{}", w.notice);
}

#[test]
fn it_is_heard() {
    let mut w = with_pick(Biome::Stone, 1);
    w.lab_guard(2.5, 4.5, false);
    w.mobs[0].set(Mode::Sleep);
    w.player.x = 6.4;
    for _ in 0..3 { blow(&mut w, 4.5, 1.3); }
    assert!(w.mobs[0].mode != Mode::Sleep, "slept through it");
}

/// Between two rows of something it goes where one looks, and what stands there stays whole; what is in the way does not.
#[test]
fn a_blow_at_the_floor_does_not_sweep() {
    for (dx, dy, whole) in [(1., 1.2, true), (1., -1.2, true), (1., 0., false)] {
        let mut w = World::new(seed(3), Delver::ALL[0]);
        w.lab_pick();
        let (x, y) = stands_on(3, &w).unwrap();
        (w.player.x, w.player.y) = (x, y);
        w.floor.add_thing(ThingKind::Crate, x + dx, y + dy, 0);
        let left = |w: &World| { let i = w.floor.things.iter().rposition(|t| t.kind == ThingKind::Crate && t.x == x + dx && t.y == y + dy); i.map(|i| (w.floor.things[i].gone, w.prop(i).map(|p| p.body.left))) };
        down(&mut w, 1.);
        assert_eq!(left(&w).is_some_and(|l| !l.0 && l.1.is_none()), whole, "{dx} {dy}: {:?}", left(&w));
        assert_eq!(slab(&w, x + 1., y).is_some(), whole, "{dx} {dy}");
    }
}

/// Down as well as along; and it wears the point.
#[test]
fn a_floor_is_heard_too() {
    let mut w = World::new(seed(3), Delver::ALL[0]);
    w.lab_pick();
    let (x, y) = stands_on(3, &w).unwrap();
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.lives) = (x, y, 9);
    let id = w.lab_guard(x - 2., y, false);
    w.mobs[0].set(Mode::Sleep);
    for _ in 0..3 { w.player.ready_at = 0.; let i = Input { aim: Some(0.), pitch: -0.9, ..Default::default() }; w.step(&Input { attack: true, ..i }); go(&mut w, &i, 0.75); }
    assert!(w.mobs.iter().any(|m| m.id == id && m.mode != Mode::Sleep), "slept through it");
    assert!(w.player.gear.dull[Weapon::Found as usize] > 0.);
}

/// A roof picked at gives in the end, and not at the first blow.
#[test]
fn a_roof_is_picked_down() {
    let mut fell = 0;
    for n in 0..12u32 {
        let mut w = World::lab_on(Floor::generate(seed(n), n % 3 + 1, Options::default()));
        w.mobs.clear();
        w.lab_pick();
        // In the middle of a room whose roof stands on something.
        let Some(t) = w.floor.things.iter().find(|t| holds_roof(t.kind) && !t.gone && w.floor.tile(t.x + 1.5, t.y).open() && w.floor.tile(t.x + 2.5, t.y).open() && w.floor.ceil_at(t.x + 1.5, t.y) < 3.1).cloned() else { continue };
        let mut blows = 0;
        while w.building.fallen.is_empty() && blows < 60 {
            (w.player.x, w.player.y, w.player.lives) = (t.x + 1.5, t.y, 9);
            w.player.ready_at = 0.;
            w.step(&Input { aim: Some(0.), pitch: 1.2, attack: true, ..Default::default() });
            go(&mut w, &Input { aim: Some(0.), pitch: 1.2, ..Default::default() }, 0.9);
            blows += 1;
        }
        println!("roof {} over {}", w.floor.ceil_at(t.x + 1.5, t.y), w.floor.ground_at(t.x + 1.5, t.y));
        println!("seed {n}: {blows} blows, {} bays down; {}", w.building.fallen.len(), w.notice);
        assert!(blows > 3);
        fell += !w.building.fallen.is_empty() as u32;
    }
    assert!(fell >= 3, "{fell}");
}

#[test]
fn one_lies_in_a_mine() {
    let (mut mines, mut picks, mut floors) = (0, 0, 0);
    for n in 0..40 { for depth in 1..=3 {
        let w = World::lab_on(Floor::generate(seed(n), depth, Options::default()));
        let lie: Vec<_> = w.lost.iter().filter(|l| l.figure == Figure::WPick).collect();
        for l in &lie { assert!(w.floor.tile(l.at.0, l.at.1).open() && w.would_do(l)); }
        let has = w.floor.rooms.iter().any(|r| w.floor.site(r.id).purpose == gem_core::place::Purpose::Mine);
        assert!(!has || !lie.is_empty(), "seed {n} depth {depth}: a mine without a pick");
        (mines, picks, floors) = (mines + has as u32, picks + lie.len(), floors + 1);
    } }
    println!("{picks} picks on {floors} floors, {mines} with a mine");
    assert!(mines > 5);
}

fn slab(w: &World, x: f32, y: f32) -> Option<&Thing> { w.floor.things.iter().find(|t| t.kind == ThingKind::Slab && t.x == x && t.y == y) }
/// One blow at the floor, so far before the feet, looking east.
fn down(w: &mut World, far: f32) {
    let i = Input { aim: Some(0.), pitch: -((EYE_H - 0.1) / far).atan(), ..Default::default() };
    w.player.ready_at = 0.;
    w.player.lives = 9;
    w.mobs.clear();
    w.step(&Input { attack: true, ..i });
    go(w, &i, 0.75);
}
/// Somewhere on a real floor with level ground before it, and nothing on that.
fn stands_on(n: u32, w: &World) -> Option<(f32, f32)> {
    let f = &w.floor;
    let lies = |x: i32, y: i32| w.lost.iter().any(|l| (l.at.0 - x as f32 - 0.5).abs() < 1.5 && (l.at.1 - y as f32 - 0.5).abs() < 1.5);
    let free = |x: i32, y: i32| !lies(x, y) && { let i = (y * f.w + x) as usize; f.tiles[i] == Tile::Floor && f.room_at[i] >= 0 && f.rooms[f.room_at[i] as usize].kind == RoomKind::Normal && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && f.ground[i] == 0. && w.pools.at(x as f32 + 0.5, y as f32 + 0.5).is_none() && !f.things.iter().any(|t| !t.gone && (t.x - x as f32 - 0.5).hypot(t.y - y as f32 - 0.5) < 1.2) };
    let all: Vec<(i32, i32)> = (3..f.h - 3).flat_map(|y| (3..f.w - 3).map(move |x| (x, y))).filter(|p| (0..3).all(|k| free(p.0 + k, p.1))).collect();
    (!all.is_empty()).then(|| all[n as usize * 7919 % all.len()]).map(|p| (p.0 as f32 + 0.5, p.1 as f32 + 0.5))
}

/// Through the floor, in as many blows as a wall of the same would take, with a warning; and whoever goes down it is on their
/// feet below, and can go on from there.
#[test]
fn a_floor_is_dug_through() {
    let (mut through, mut refused, mut iron) = (0, 0, 0);
    for n in 0..40 {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        w.mobs.clear();
        w.lab_pick();
        let Some((x, y)) = stands_on(n, &w) else { continue };
        (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y);
        let depth = w.depth;
        let (mut blows, mut said) = (0, false);
        while slab(&w, x + 1., y).is_none_or(|t| t.state < 2) && blows < 40 {
            (w.player.x, w.player.y) = (x, y);
            down(&mut w, 1.);
            blows += 1;
            said |= w.notice.contains("hollow");
            if slab(&w, x + 1., y).is_none() { break; }
            if w.notice.contains("rings on iron") { break; }
            assert!(slab(&w, x + 1., y).is_none_or(|t| t.state < 2) || said, "seed {n}: nobody heard it coming");
        }
        if slab(&w, x + 1., y).is_none() { refused += 1; assert!(w.notice.contains("trodden") || w.notice.contains("laid to stay"), "{}", w.notice); continue; }
        if w.notice.contains("rings on iron") { iron += 1; for _ in 0..12 { down(&mut w, 1.); } assert!(slab(&w, x + 1., y).unwrap().state == 0); continue; }
        // Rock takes sixteen, and what is softer fewer.
        assert!((4..=20).contains(&blows), "seed {n}: {blows} blows");
        go(&mut w, &Input::default(), 1.5);
        assert_eq!(slab(&w, x + 1., y).unwrap().state, 3, "seed {n}");
        assert_eq!(w.depth, depth, "whoever stands beside it stays");
        w.audit().unwrap();
        let use_ = Input { aim: Some(0.), pitch: -0.8, use_: true, ..Default::default() };
        for _ in 0..90 { if w.depth > depth { break; } w.step(&Input { use_: false, ..use_ }); w.step(&use_); }
        assert_eq!(w.depth, depth + 1, "seed {n}: {:?}", w.prompt);
        assert!(w.player.owed > 0, "seed {n}: the toll is still asked for");
        println!("seed {n}: owes {} of {}, {blows} blows, {} dull", w.player.owed, w.toll, w.player.gear.dull[Weapon::Found as usize]);
        w.way_on().unwrap();
        w.audit().unwrap();
        through += 1;
    }
    println!("{through} through, {refused} refused, {iron} met by iron");
    assert!(through >= 20, "{through}");
}

/// Under one's own feet: it cracks, it can be stepped off, and who does not goes down.
#[test]
fn who_digs_under_themselves_goes_down_with_it() {
    for steps_off in [true, false] {
        let (mut w, x, y) = (0..40).find_map(|n| { let mut w = World::new(seed(n), Delver::ALL[0]); w.mobs.clear(); w.lab_pick(); let (x, y) = stands_on(n, &w)?; (w.player.x, w.player.y, w.player.px, w.player.py) = (x + 0.6, y, x + 0.6, y); down(&mut w, 0.7); slab(&w, x + 1., y)?; Some((w, x, y)) }).unwrap();
        let mut cracked = false;
        for _ in 0..40 {
            if w.depth > 1 { break; }
            let state = slab(&w, x + 1., y).unwrap().state;
            cracked |= state > 0;
            if state > 0 && steps_off { break; }
            (w.player.x, w.player.y) = (x + 0.6, y);
            down(&mut w, 0.7);
        }
        if steps_off { (w.player.x, w.player.y) = (x, y); go(&mut w, &Input::default(), 3.); assert_eq!(w.depth, 1); } else { assert_eq!(w.depth, 2); }
        assert!(cracked || !steps_off);
    }
}

/// Never where it would cut something off, by a stair, or in a room that shuts; and not on the last floor.
#[test]
fn some_ground_was_laid_to_stay() {
    let mut w = World::new(seed(1), Delver::ALL[0]);
    w.mobs.clear();
    w.lab_pick();
    let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).map(|t| { let o = t.out(); (t.x + o.0 * 1.2, t.y + o.1 * 1.2) }).unwrap();
    (w.player.x, w.player.y) = s;
    for _ in 0..4 { down(&mut w, 0.5); (w.player.x, w.player.y) = s; }
    assert!(w.floor.things.iter().all(|t| !gem_core::ground::dug(t)), "{}", w.notice);
    let mut w = World::lab_on(Floor::generate(seed(2), FLOORS, Options::default()));
    w.depth = FLOORS;
    w.mobs.clear();
    w.lab_pick();
    let (x, y) = stands_on(2, &w).unwrap();
    (w.player.x, w.player.y) = (x, y);
    down(&mut w, 1.);
    assert!(w.notice.contains("nothing but rock"), "{}", w.notice);
}

/// A hole half dug is half dug after a save.
#[test]
fn a_pit_is_kept() {
    let (mut w, x, y) = (0..40).find_map(|n| { let mut w = World::new(seed(n), Delver::ALL[0]); w.mobs.clear(); w.lab_pick(); let (x, y) = stands_on(n, &w)?; (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y); for _ in 0..6 { down(&mut w, 1.); (w.player.x, w.player.y) = (x, y); } slab(&w, x + 1., y)?; Some((w, x, y)) }).unwrap();
    let mut again = World::save_unpack(&w.save_pack()).0.expect("a save");
    let (a, b) = (slab(&w, x + 1., y).unwrap(), slab(&again, x + 1., y).unwrap());
    println!("{} {} {} {}", a.t, b.t, w.floor.ground_at(x + 1., y), again.floor.ground_at(x + 1., y));
    assert!(a.t > 0.2 && a.t == b.t && w.floor.ground_at(x + 1., y) < 0. && w.floor.ground_at(x + 1., y) == again.floor.ground_at(x + 1., y));
    down(&mut w, 1.);
    down(&mut again, 1.);
    assert_eq!(slab(&w, x + 1., y).unwrap().t, slab(&again, x + 1., y).unwrap().t);
}

/// Goes there on foot. False if somebody or something stops it.
fn walks(w: &mut World, to: usize) -> bool {
    let f = &w.floor;
    let mut from = vec![usize::MAX; f.tiles.len()];
    let start = f.idx(w.player.x, w.player.y);
    let mut q = std::collections::VecDeque::from([start]);
    from[start] = start;
    while let Some(i) = q.pop_front() { for d in [1, -1, f.w, -f.w] { let j = (i as i32 + d) as usize; if from[j] == usize::MAX && f.tiles[j].open() && f.flags[j] & SOLID == 0 && f.door_at[j] < 0 { from[j] = i; q.push_back(j); } } }
    if from[to] == usize::MAX { return false; }
    let mut way = vec![to];
    while way[way.len() - 1] != start { way.push(from[way[way.len() - 1]]); }
    let wide = f.w;
    for i in way.into_iter().rev() {
        let at = ((i as i32 % wide) as f32 + 0.5, (i as i32 / wide) as f32 + 0.5);
        for n in 0.. {
            let (dx, dy) = (at.0 - w.player.x, at.1 - w.player.y);
            if dx.hypot(dy) < 0.15 { break; }
            if n > 90 || w.phase != Phase::Play { return false; }
            let l = dx.hypot(dy);
            w.step(&Input { mx: dx / l, my: dy / l, aim: Some(dy.atan2(dx)), ..Default::default() });
        }
    }
    true
}
/// Nothing but the pick, from the first floor to the last, with everybody there who is there. What it costs is printed.
#[test]
fn all_the_way_down_with_a_pick() {
    let mut all = vec![];
    for n in 0..24 {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        w.lab_pick();
        let hearts = w.player.lives;
        let (mut blows, mut met, mut done) = (0, std::collections::BTreeSet::new(), true);
        let mut per = vec![];
        while w.depth < FLOORS && w.phase == Phase::Play {
            let (depth, since, was) = (w.depth, w.time, blows);
            // The nearest places first, as somebody would who has no wish to look about.
            let mut sites: Vec<usize> = (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i] == Tile::Floor && w.floor.flags[*i] & SOLID == 0).collect();
            let (px, py, wide) = (w.player.x, w.player.y, w.floor.w);
            let mid = move |i: usize| ((i as i32 % wide) as f32 + 0.5, (i as i32 / wide) as f32 + 0.5);
            sites.sort_by(|a, b| { let d = |i: usize| (mid(i).0 - px).hypot(mid(i).1 - py); d(*a).total_cmp(&d(*b)) });
            'site: for i in sites.into_iter().step_by(3).take(60) {
                if w.time - since > 240. || w.phase != Phase::Play { break; }
                if !walks(&mut w, i) { if w.phase != Phase::Play || w.depth != depth { break; } continue; }
                for a in [0f32, 1.5708, 3.1416, -1.5708] {
                    let i = Input { aim: Some(a), pitch: -((EYE_H - 0.1) / 1f32).atan(), ..Default::default() };
                    let (tx, ty) = ((w.player.x + a.cos()).floor() + 0.5, (w.player.y + a.sin()).floor() + 0.5);
                    let mut idle = 0;
                    while w.depth == depth && w.phase == Phase::Play && w.time - since < 240. {
                        let t = slab(&w, tx, ty).map_or(0., |t| t.t + t.state as f32);
                        if slab(&w, tx, ty).is_some_and(|t| t.state == 3) { w.step(&Input { mx: a.cos(), my: a.sin(), ..i }); idle += 1; if idle > 400 { break; } continue; }
                        let next = w.player.ready_at;
                        w.step(&Input { attack: true, ..i });
                        blows += (w.player.ready_at != next) as u32;
                        w.step(&i);
                        met.extend(w.mobs.iter().filter(|m| !m.gone && !matches!(m.mode, Mode::Sleep | Mode::Dead) && (m.x - w.player.x).hypot(m.y - w.player.y) < 2.).map(|m| (w.depth, m.id)));
                        idle = if slab(&w, tx, ty).map_or(0., |t| t.t + t.state as f32) > t { 0 } else { idle + 1 };
                        if idle > 100 { break; }
                    }
                    if w.depth != depth || w.phase != Phase::Play { break 'site; }
                }
            }
            per.push((w.time - since, blows - was));
            if w.depth == depth { done = false; break; }
            for _ in 0..1200 { if w.phase != Phase::Descend { break; } w.step(&Input { use_: true, ..Default::default() }); w.step(&Input::default()); }
        }
        println!("ZZ seed {n}: done {done} {:?} depth {} time {:.0} per floor {per:.0?} blows {blows}, dull {:.2}, hearts {} of {hearts}, met {}, alarm {:.1}, toll {} of which owed {}, gems {} with {} about", w.phase, w.depth, w.time, w.player.gear.dull[Weapon::Found as usize], w.player.lives, met.len(), w.alarm, w.toll, w.player.owed, w.player.gems, w.floor.free_gems);
        all.push(w);
    }
}
