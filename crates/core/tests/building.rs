//! The building is made of something, and stays the way it was left.

use gem_core::building::{SIDES, Weak, weak_spots};
use gem_core::map::*;
use gem_core::tuning::{FLOORS, building::*};
use gem_core::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
/// Everywhere that can be walked to from a place without going through any tile `not` says no to.
fn walk(f: &Floor, from: (f32, f32), not: impl Fn(usize) -> bool) -> Vec<bool> {
    let mut out = vec![false; f.tiles.len()];
    let mut q = vec![f.idx(from.0, from.1)];
    out[q[0]] = true;
    while let Some(i) = q.pop() { for d in [1, -1, f.w, -f.w] {
        let n = (i as i32 + d) as usize;
        if !out[n] && f.tiles[n].open() && !not(n) { out[n] = true; q.push(n); }
    } }
    out
}

/// Every wall that can come down, down, on as many floors as there is time for. All of them at once is the worst there can
/// be: fewer open less.
#[test]
fn no_wall_that_falls_is_a_way_past_anything() {
    let (mut places, mut bare, mut floors) = (0, 0, 0);
    for n in 0..300 { for depth in 1..=FLOORS {
        let mut f = Floor::generate(seed(n), depth, Options { tally: n % 3 == 0, hoard: n % 5 == 0 });
        let at = format!("seed {} depth {depth}", seed(n));
        let was = f.clone();
        let weak = weak_spots(&f);
        assert_eq!(weak, weak_spots(&f), "the same walls every time");
        places += weak.len();
        floors += 1;
        bare += weak.is_empty() as u32;
        for w in &weak {
            assert!(w.x > 1 && w.y > 1 && w.x < f.w - 2 && w.y < f.h - 2, "the edge of the floor; {at}");
            let i = (w.y * f.w + w.x) as usize;
            assert_eq!(f.tiles[i], Tile::Wall, "{at}");
            (f.tiles[i], f.room_at[i], f.ground[i], f.ceil[i], f.flags[i]) = (Tile::Floor, w.room, w.ground, w.ground + DOOR_H, 0);
        }
        // Who can be seen from the way in is a promise about arriving; a gap somebody made is their own look-out.
        f.spawns.retain(|s| s.kind != MobKind::Bonehand);
        if let Err(e) = f.audit() { panic!("{at}: {e}"); }
        // Whatever is behind a lock or a hidden wall is behind it still...
        let tiles = |d: &Door| d.tiles().map(|(x, y)| (y * f.w + x) as usize);
        let gates: Vec<usize> = f.doors.iter().filter(|d| d.kind != DoorKind::Door).flat_map(tiles).collect();
        let (a, b) = (walk(&was, f.start, |i| gates.contains(&i)), walk(&f, f.start, |i| gates.contains(&i)));
        for i in 0..a.len() { assert!(a[i] == b[i] || was.tiles[i] == Tile::Wall, "{},{} is behind something, and a wall lets you round it; {at}", i as i32 % f.w, i as i32 / f.w); }
        // ...and a room whose doors can drop is as shut as it was when they do.
        for r in f.rooms.iter().filter(|r| matches!(r.kind, RoomKind::Vault | RoomKind::Arena | RoomKind::Trap)) {
            let own: Vec<usize> = f.doors.iter().filter(|d| d.room == r.id).flat_map(tiles).collect();
            let from = (0..f.tiles.len()).find(|i| f.room_at[*i] == r.id as i16 && f.tiles[*i].open()).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).unwrap();
            let inside = walk(&f, from, |i| own.contains(&i));
            assert!((0..inside.len()).all(|i| !inside[i] || f.room_at[i] == r.id as i16), "{:?} leaks; {at}", r.kind);
        }
        // The way on is where it was, on a wall that stands.
        let stair = f.things.iter().find(|t| t.kind == ThingKind::Stairs).unwrap();
        let (sx, sy) = (stair.x - stair.out().0 * 0.6, stair.y - stair.out().1 * 0.6);
        for y in -1..=1 { for x in -1..=1 { let p = (sx + x as f32, sy + y as f32); assert_eq!(f.tile(p.0, p.1), was.tile(p.0, p.1), "the stair's own wall; {at}"); } }
        // Nothing opens onto the dark outside.
        for i in 0..f.tiles.len() { if f.tiles[i].open() { for d in [1, -1, f.w, -f.w, f.w + 1, f.w - 1, 1 - f.w, -f.w - 1] { assert!(f.tiles[(i as i32 + d) as usize] != Tile::Void, "{at}"); } } }
    } }
    println!("{:.2} tiles a floor, {bare} of {floors} floors with none", places as f32 / floors as f32);
    assert!(bare * 5 < floors, "{bare} of {floors} floors have nothing to break");
}

/// A run's first floor that has a weak wall, and the player set down facing it from outside, with nobody about.
fn before_a_weak_wall(n: u32) -> Option<(World, Weak, (i32, i32))> {
    let mut w = World::new(seed(n), Delver::ALL[0]);
    w.mobs.clear();
    let weak = *w.building.weak.first()?;
    let s = SIDES.into_iter().find(|s| w.floor.tile((weak.x + s.0) as f32 + 0.5, (weak.y + s.1) as f32 + 0.5).open())?;
    (w.player.x, w.player.y) = (weak.x as f32 + 0.5 + s.0 as f32, weak.y as f32 + 0.5 + s.1 as f32);
    Some((w, weak, (-s.0, -s.1)))
}
fn go(w: &mut World, i: &Input, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.mobs.clear(); w.step(i); } }
fn facing(d: (i32, i32)) -> f32 { (d.1 as f32).atan2(d.0 as f32) }

#[test]
fn a_wall_keeps_its_marks() {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (3.2, 8.5);
    w.building.weak.clear();
    let west = Some(std::f32::consts::PI);
    w.step(&Input { aim: west, attack: true, ..Default::default() });
    go(&mut w, &Input { aim: west, ..Default::default() }, 1.);
    assert!(saw(&w, Ev::Chip), "stone comes out of it");
    let m = w.building.marked.first().expect("a blade that finds nobody finds the wall").clone();
    assert_eq!((m.x, m.y, m.chips.len(), m.chips[0].side), (1, 8, 1, 0));
    // A ball from across the room, and a bomb.
    w.player.weapon = Weapon::Pistol;
    w.player.x = 8.5;
    w.step(&Input { aim: west, attack: true, ..Default::default() });
    go(&mut w, &Input { aim: west, ..Default::default() }, 1.5);
    let deep = |w: &World| w.building.marked.iter().flat_map(|m| &m.chips).map(|c| c.r.powi(3)).sum::<f32>();
    let (rev, one) = (w.building.rev, deep(&w));
    assert!(one > m.chips[0].r.powi(3));
    let bomb = w.floor.add_thing(ThingKind::Bomb, 2.6, 5.5, 0);
    (bomb.on, bomb.t) = (true, 0.05);
    go(&mut w, &Input::default(), 30.);
    assert!(w.building.rev > rev && deep(&w) > one * 5., "a bomb takes more than a blade");
    assert!(w.building.marked.iter().any(|m| (m.x, m.y) == (1, 8)), "and half a minute later it is all still there");
    assert!(w.floor.opened.is_empty(), "but a sound wall stands");
}

#[test]
fn there_is_an_end_to_the_marks() {
    let mut w = World::lab(5);
    for k in 0..400 {
        w.mobs.clear();
        let b = w.floor.add_thing(ThingKind::Bomb, 2.6 + (k % 14) as f32, 2.6 + (k * 5 % 9) as f32, 0);
        (b.on, b.t) = (true, 0.01);
        w.player.lives = 9;
        w.step(&Input::default());
    }
    assert!(w.building.marked.len() <= MARKED_MAX && w.building.marked.iter().all(|m| m.chips.len() <= CHIPS_MAX && m.chips.iter().all(|c| c.r <= CHIP_MOST)));
}

#[test]
fn a_cracked_wall_comes_down_and_everybody_knows() {
    let mut seen = 0;
    for n in 0..30 {
        let Some((mut w, weak, d)) = before_a_weak_wall(n) else { continue };
        seen += 1;
        let aim = Some(facing(d));
        let (x, y) = (w.player.x, w.player.y);
        let i = (weak.y * w.floor.w + weak.x) as usize;
        for blow in 0.. {
            assert!(blow < 12, "six good blows with a sword, and a few for what stands about, seed {n}: {weak:?} {:?} {:?}", w.building.weak_at(weak.x, weak.y), w.floor.things.iter().filter(|t| (t.x - x).hypot(t.y - y) < 2.5).map(|t| (t.kind, t.x - x, t.y - y, t.gone)).collect::<Vec<_>>());
            if w.floor.tiles[i].open() { break; }
            (w.player.x, w.player.y) = (x, y);
            w.step(&Input { aim, attack: true, ..Default::default() });
            go(&mut w, &Input { aim, ..Default::default() }, 0.7);
        }
        assert!(saw(&w, Ev::WallFall) && w.floor.opened == [i] && w.building.weak_at(weak.x, weak.y).is_none());
        // The next stone behind it, if there is one, and then through.
        for _ in 0..12 { w.step(&Input { aim, attack: true, ..Default::default() }); go(&mut w, &Input { aim, mx: d.0 as f32, my: d.1 as f32, ..Default::default() }, 0.7); }
        let gone = (w.player.x - x) * d.0 as f32 + (w.player.y - y) * d.1 as f32;
        assert!(gone > 1.9, "seed {n}: only {gone} of the way through");
        assert!(gem_core::nav::clear(&w.floor, x, y, x + d.0 as f32 * 2., y + d.1 as f32 * 2., false), "and it can be seen through");
        w.audit().unwrap();
    }
    assert!(seen > 20, "{seen}");
}

/// Bombs and blows anywhere at all: only what was cracked ever opens.
#[test]
fn nothing_else_ever_opens() {
    for n in 0..40 {
        let mut w = World::new(seed(n) ^ 77, Delver::ALL[n as usize % Delver::ALL.len()]);
        let was = w.floor.tiles.clone();
        let weak: Vec<usize> = w.building.weak.iter().map(|k| (k.y * w.floor.w + k.x) as usize).collect();
        let open: Vec<usize> = (0..was.len()).filter(|i| was[*i].open()).collect();
        for k in 0..open.len() / 3 {
            let i = open[(k * 7919 + n as usize) % open.len()];
            let b = w.floor.add_thing(ThingKind::Bomb, (i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5, 0);
            (b.on, b.t) = (true, 0.01);
            if k % 8 == 0 { w.player.lives = 9; w.player.gems = 0; w.step(&Input::default()); w.events.clear(); }
        }
        for i in 0..was.len() { assert!(w.floor.tiles[i] == was[i] || weak.contains(&i), "seed {n}: {i} opened"); }
        assert!(weak.iter().all(|i| w.floor.tiles[*i].open()), "and every one of those can");
        w.audit().unwrap();
    }
}
