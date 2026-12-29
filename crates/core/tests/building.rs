//! The building is made of something, and stays the way it was left.

use gem_core::building::{SIDES, Weak, weak_spots};
use gem_core::map::*;
use gem_core::tuning::{FLOORS, building::*};
use gem_core::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }

#[test]
fn a_maul_takes_grains_out_of_a_sound_wall() {
    use gem_matter::GRAIN;
    let mut w = World::new(0, Delver::ALL[0]);
    let (x, y) = (42, 12);
    let (px, py) = (42.5, 13.5);
    assert!(w.wall_gives(x, y) && w.building.weak_at(x, y).is_none());
    w.lab_stand(px, py);
    w.player.weapons.push(Weapon::Maul);
    w.equip(Weapon::Maul);
    let h = w.floor.ground_at(px, py) + gem_core::tuning::EYE_H;
    let struck = [px, y as f32 + 1. - GRAIN * 0.5, h];
    let beside = [px, struck[1], h + GRAIN * 8.];
    let of = w.floor.stands_at(struck).unwrap().0.of;
    let holds = w.floor.stands_at(beside).unwrap().0.id;
    let angle = -std::f32::consts::FRAC_PI_2;
    let aim = Some(angle);
    go(&mut w, &Input { aim, ..Default::default() }, 0.92);
    w.step(&Input { aim, attack: true, ..Default::default() });
    for _ in 0..42 {
        if w.floor.stands_at(struck).is_none() { break; }
        go(&mut w, &Input { aim, ..Default::default() }, 1.5 / 60.);
    }
    assert!(w.floor.stands_at(struck).is_none(), "seed 0, the struck grain is air");
    assert_eq!(w.floor.stands_at(beside).unwrap().0.id, holds, "the same stone stands beside the chip");
    let ahead = gem_core::masonry::stops(&w.floor, px, py, h, 0., angle, 1.).unwrap().0;
    assert!(ahead > 0.5 + GRAIN, "the ray goes into the hole before it hits stone, at {ahead}");
    let ray_x = px + GRAIN * 0.25;
    let depth = gem_core::masonry::stops(&w.floor, ray_x, py, h, 0., angle, 1.).unwrap().0;
    let sees = |w: &World, d| gem_core::nav::sees(&w.floor, (ray_x, py, h), (ray_x, py - d, h), false);
    assert!(depth > 0.5 + GRAIN && sees(&w, depth - GRAIN * 0.5) && !sees(&w, depth + GRAIN * 0.5), "sight and impacts agree on the bottom of the chip at {depth}");
    assert!(w.grains.iter().any(|g| g.stuff == of), "the struck material enters the room");
    let restored = World::save_unpack(&w.save_pack()).0.expect("a wall with a chip saves");
    assert!(restored.floor.stands_at(struck).is_none());
    assert_eq!(restored.floor.stands_at(beside).unwrap().0.id, holds);
    assert!(sees(&restored, depth - GRAIN * 0.5) && !sees(&restored, depth + GRAIN * 0.5));
}

#[test]
fn a_powder_ball_leaves_a_saved_cut_in_a_laid_wall() {
    use gem_core::tuning::EYE_H;
    use gem_matter::{GRAIN, bank};
    let mut w = World::new(0, Delver::ALL[0]);
    let (x, y) = (42, 12);
    let (px, py) = (42.5, 13.5);
    w.lab_stand(px, py);
    w.mobs.clear();
    assert!(w.wall_gives(x, y) && w.building.weak_at(x, y).is_none());
    assert!(!w.floor.wild(x, y + 1), "the shot meets masonry off a built room");
    let h = w.floor.ground_at(px, py) + EYE_H - 0.1;
    let face = y as f32 + 1.;
    let samples: Vec<_> = (-3..=3).flat_map(|i| (-3..=3).map(move |j| {
        [px + (i as f32 + 0.5) * GRAIN, face - GRAIN * 0.5, h + j as f32 * GRAIN]
    })).filter(|p| w.floor.stands_at(*p).is_some_and(|(piece, _)| {
        piece.kind == gem_core::pieces::Kind::Laid && bank::brittle(piece.of)
    })).collect();
    assert!(!samples.is_empty(), "seed 0, laid stone at {x},{y}");
    let behind = [px, face - 0.5, h];
    let backed = w.floor.stands_at(behind).unwrap().0.id;
    if !w.player.weapons.contains(&Weapon::Pistol) { w.player.weapons.push(Weapon::Pistol); }
    assert!(w.equip(Weapon::Pistol).is_empty());
    w.player.charges = 6;
    w.player.ready_at = 0.;
    let input = Input { aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() };
    w.step(&Input { attack: true, ..input });
    for _ in 0..24 {
        if saw(&w, Ev::Shoot) { break; }
        w.step(&input);
    }
    assert_eq!(w.player.charges, 5);
    assert!(w.events.iter().any(|e| e.kind == Ev::Puff && (e.x - px).abs() < 0.1 && (e.y - face).abs() < 0.1));
    let missing = |w: &World| samples.iter().copied().filter(|&p| w.floor.stands_at(p).is_none()).collect::<Vec<_>>();
    let cut = missing(&w);
    assert!(!cut.is_empty(), "a shot leaves air at the face of the laid wall at {x},{y}");
    let restored = World::resume(&w.save_exact()).expect("the laid wall saves after the shot");
    assert_eq!(missing(&restored), cut);
    for w in [&w, &restored] {
        assert!(!w.building.marked.iter().any(|m| (m.x, m.y) == (x, y)));
        assert_eq!(w.floor.stands_at(behind).unwrap().0.id, backed);
    }
}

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
    for n in gem_asked::seeds(300) { for depth in 1..=FLOORS {
        let mut f = Floor::generate(seed(n), depth, Options { tally: n % 3 == 0, hoard: n % 5 == 0 });
        let at = format!("seed {} depth {depth}", seed(n));
        let was = f.tiles.clone();
        let mut gates = vec![false; f.tiles.len()];
        for d in f.doors.iter().filter(|d| !matches!(d.kind, DoorKind::Door | DoorKind::Arch)) {
            for (x, y) in d.tiles() { gates[(y * f.w + x) as usize] = true; }
        }
        let a = walk(&f, f.start, |i| gates[i]);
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
        let b = walk(&f, f.start, |i| gates[i]);
        for i in 0..a.len() { assert!(a[i] == b[i] || was[i] == Tile::Wall, "{},{} is behind something, and a wall lets you round it; {at}", i as i32 % f.w, i as i32 / f.w); }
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
        for y in -1..=1 { for x in -1..=1 { let p = (sx + x as f32, sy + y as f32); assert_eq!(f.tile(p.0, p.1), was[f.idx(p.0, p.1)], "the stair's own wall; {at}"); } }
        // Nothing opens onto the dark outside.
        for i in 0..f.tiles.len() { if f.tiles[i].open() { for d in [1, -1, f.w, -f.w, f.w + 1, f.w - 1, 1 - f.w, -f.w - 1] { assert!(f.tiles[(i as i32 + d) as usize] != Tile::Void, "{at}"); } } }
    } }
    println!("{:.2} tiles a floor, {bare} of {floors} floors with none", places as f32 / floors as f32);
    if !gem_asked::all("fraction of bare floors among 300 seeds") { return; }
    assert!(bare * 5 < floors, "{bare} of {floors} floors have nothing to break");
}

/// A run's first floor that has a weak wall, and the player set down facing it from outside, with nobody about.
fn before_a_weak_wall(n: u32) -> Option<(World, Weak, (i32, i32))> {
    let mut w = World::new(seed(n), Delver::ALL[0]);
    w.mobs.clear();
    let weak = *w.building.weak.first()?;
    let s = SIDES.into_iter().find(|s| w.floor.tile((weak.x + s.0) as f32 + 0.5, (weak.y + s.1) as f32 + 0.5).open())?;
    (w.player.x, w.player.y) = (weak.x as f32 + 0.5 + s.0 as f32, weak.y as f32 + 0.5 + s.1 as f32);
    // Keep firm ground along the walk through the wall. A thin slab is tested on its own.
    for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Slab) {
        if [-2, -1, 0, 1, 2].into_iter().any(|k| (t.x.floor() as i32, t.y.floor() as i32) == (weak.x + k * s.0, weak.y + k * s.1)) { t.gone = true; }
    }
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
    let open = |w: &World| w.floor.tiles.iter().map(|t| t.open()).collect::<Vec<_>>();
    let was = open(&w);
    let bomb = w.floor.add_thing(ThingKind::Bomb, 2.6, 5.5, 0);
    (bomb.on, bomb.t) = (true, 0.05);
    go(&mut w, &Input::default(), 30.);
    assert!(w.building.rev > rev && deep(&w) > one * 5., "a bomb takes more than a blade");
    assert!(w.building.marked.iter().any(|m| (m.x, m.y) == (1, 8)), "and half a minute later it is all still there");
    // The floor under the blast is dug out, and that is a change to the map as well. No wall gives way, and no roof.
    assert!(open(&w) == was && w.building.fallen.is_empty(), "but a sound wall stands");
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
    for n in gem_asked::seeds(30).filter(|n| *n != 18).chain([18]) {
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
            assert_eq!(w.depth, 1, "seed {n}: the test still stands by the wall");
        }
        assert!(saw(&w, Ev::WallFall) && w.floor.opened == [i] && w.building.weak_at(weak.x, weak.y).is_none());
        // Clear any loose pieces and the next stone, then walk through. Keep steering back to the middle of the opening
        // as the falling pieces nudge the player aside.
        let progress = |w: &World| (w.player.x - x) * d.0 as f32 + (w.player.y - y) * d.1 as f32;
        for _ in 0..24 {
            if progress(&w) > 1.9 { break; }
            w.step(&Input { aim, attack: true, ..Default::default() });
            for _ in 0..42 {
                let aside = |on: i32, at: f32, was: f32| if on != 0 { on as f32 } else { ((was - at) * 5.).clamp(-1., 1.) };
                let i = Input { aim, mx: aside(d.0, w.player.x, x), my: aside(d.1, w.player.y, y), ..Default::default() };
                go(&mut w, &i, 1.5 / 60.);
            }
        }
        let gone = progress(&w);
        assert!(gone > 1.9, "seed {n}: only {gone} of the way through");
        assert!(gem_core::nav::clear(&w.floor, x, y, x + d.0 as f32 * 2., y + d.1 as f32 * 2., false), "seed {n}: the opened wall can be seen through");
        w.audit().unwrap();
    }
    if !gem_asked::all("weak walls in thirty runs") { return; }
    assert!(seen > 20, "{seen}");
}

/// Neither a wonder nor anything else that cannot be walked through is put before a wall that is cracked.
#[test]
fn nothing_stands_before_a_cracked_wall() {
    let mut walls = 0;
    for n in gem_asked::seeds(150) {
        let w = World::new(seed(n), Delver::ALL[0]);
        for k in &w.building.weak { for s in SIDES {
            let (x, y) = ((k.x + s.0) as f32 + 0.5, (k.y + s.1) as f32 + 0.5);
            if !w.floor.tile(x, y).open() { continue; }
            walls += 1;
            let there = w.floor.things.iter().find(|t| t.solid && !t.gone && (t.x - x).abs().max((t.y - y).abs()) < 0.5).map(|t| t.kind);
            assert_eq!(there, None, "seed {n}, before the wall at {} {}", k.x, k.y);
        } }
    }
    if !gem_asked::all("walls across 150 runs") { return; }
    assert!(walls > 300, "{walls}");
}

/// Bombs and blows anywhere at all: only what was cracked, has a hollow behind it, or may be opened (see `masonry`) ever does.
#[test]
fn nothing_else_ever_opens() {
    for n in gem_asked::seeds(40) {
        let mut w = World::new(seed(n) ^ 77, Delver::ALL[n as usize % Delver::ALL.len()]);
        // With nothing but rock under it: elsewhere so many bombs drop the player to the next floor, and these are the walls of this one.
        w.depth = FLOORS;
        let was = w.floor.tiles.clone();
        let weak: Vec<usize> = w.building.weak.iter().map(|k| (k.y * w.floor.w + k.x) as usize).collect();
        let may = w.floor.walls.may.clone();
        let hollow: Vec<usize> = w.secrets.hollows.iter().flat_map(|h| h.cells.iter().chain([&h.seam])).map(|c| (c.1 * w.floor.w + c.0) as usize).collect();
        let open: Vec<usize> = (0..was.len()).filter(|i| was[*i].open()).collect();
        for k in 0..open.len() / 3 {
            let i = open[(k * 7919 + n as usize) % open.len()];
            let b = w.floor.add_thing(ThingKind::Bomb, (i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5, 0);
            (b.on, b.t) = (true, 0.01);
            if k % 8 == 0 { w.player.lives = 9; w.player.gems = 0; w.step(&Input::default()); w.events.clear(); }
        }
        // A third of the floor may miss one of them: those get a bomb of their own.
        for _ in 0..4 {
            for i in weak.iter().filter(|i| !w.floor.tiles[**i].open()).copied().collect::<Vec<_>>() {
                for d in gem_core::building::SIDES {
                    let (x, y) = ((i as i32 % w.floor.w + d.0) as f32 + 0.5, (i as i32 / w.floor.w + d.1) as f32 + 0.5);
                    if w.floor.tile(x, y).open() { w.lab_bomb(x, y); }
                }
            }
            for _ in 0..30 { w.player.lives = 9; w.player.gems = 0; w.step(&Input::default()); w.events.clear(); }
        }
        for i in 0..was.len() { assert!(w.floor.tiles[i] == was[i] || !w.floor.tiles[i].open() && !was[i].open() || weak.contains(&i) || hollow.contains(&i) || may[i].is_some(), "seed {n}: {i} opened"); }
        // Those that had too little of it get theirs from right beside them.
        for _ in 0..4 { for i in weak.iter().map(|i| *i as i32) { for j in [i - 1, i + 1, i - w.floor.w, i + w.floor.w] {
            if w.floor.tiles[i as usize].open() || !w.floor.tiles[j as usize].open() { continue; }
            let b = w.floor.add_thing(ThingKind::Bomb, (j % w.floor.w) as f32 + 0.5, (j / w.floor.w) as f32 + 0.5, 0);
            (b.on, b.t) = (true, 0.01);
            w.player.lives = 9;
            w.step(&Input::default());
        } } }
        for i in 0..was.len() { assert!(w.floor.tiles[i] == was[i] || !w.floor.tiles[i].open() && !was[i].open() || weak.contains(&i) || hollow.contains(&i) || may[i].is_some(), "seed {n}: {i} opened"); }
        assert!(weak.iter().all(|i| w.floor.tiles[*i].open()), "and every one of those can");
        w.audit().unwrap();
    }
}

fn pillar(x: f32, y: f32) -> (World, usize) { let mut w = World::lab(5); w.mobs.clear(); let i = w.lab_pillar(x, y); w.step(&Input::default()); w.events.clear(); (w, i) }
/// Strikes east until the pillar in front has had enough; how many blows that was.
fn fell(w: &mut World) -> usize {
    for n in 1..40 {
        w.step(&Input { aim: Some(0.), attack: true, ..Default::default() });
        if saw(w, Ev::PillarGives) { return n; }
        go_with(w, &Input { aim: Some(0.), ..Default::default() }, 1.);
        if saw(w, Ev::PillarGives) { return n; }
    }
    panic!("it never gave");
}
/// As `go`, with whoever is there left there; stops when a pillar gives.
fn go_with(w: &mut World, i: &Input, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(i); if saw(w, Ev::PillarGives) { return; } } }

/// Whichever comes down before all the others.
fn first(w: &World) -> gem_core::building::Fall { *w.building.falls.iter().min_by(|a, b| a.at.total_cmp(&b.at)).unwrap() }

#[test]
fn a_pillar_warns_and_then_brings_the_roof_down() {
    // Whoever walks away when it warns is not under it.
    for stay in [true, false] {
        let (mut w, i) = pillar(8.5, 7.5);
        (w.player.x, w.player.y) = (7.3, 7.5);
        let blows = fell(&mut w);
        assert!((6..=16).contains(&blows), "{blows} blows with a sword");
        let (lives, had) = (w.player.lives, w.time);
        assert!(w.floor.things[i].gone, "it is down, and the roof has that much more to bear");
        // It takes a moment until all of the roof has felt that.
        while w.building.falls.is_empty() { w.step(&Input::default()); }
        let had = had.max(w.time);
        let f = first(&w);
        let warned_tiles: Vec<_> = w.building.falls.iter().filter_map(|f| {
            if let gem_core::support::Load::Bay(tile) = f.load { Some(tile) } else { None }
        }).collect();
        if stay { (w.player.x, w.player.y) = (f.x, f.y); }
        while !saw(&w, Ev::RoofFall) { w.step(&Input { aim: Some(std::f32::consts::PI), mx: if stay { 0. } else { -1. }, ..Default::default() }); }
        let warned = w.time - had;
        assert!((ROOF_WARNS - 0.05..=ROOF_WARNS + 2.6).contains(&warned), "{warned} s");
        assert_eq!(w.player.lives, lives - stay as i32, "stay: {stay}");
        assert!(f.at - w.time < 2.6);
        go(&mut w, &Input::default(), 6.);
        assert!(warned_tiles.iter().any(|tile| w.building.fallen.contains(tile) && w.floor.ceil[*tile] > w.floor.roof_was(*tile)),
            "a bay that warned has opened, warned {warned_tiles:?}, fallen {:?}", w.building.fallen);
        assert!(w.floor.things[i].gone && w.floor.flags[w.floor.idx(8.5, 7.5)] & SOLID == 0 && w.building.falls.is_empty());
        w.step(&Input::default());
        w.audit().unwrap();
    }
}

#[test]
fn a_roof_falls_on_whoever_is_under_it() {
    let (mut w, _) = pillar(8.5, 7.5);
    w.lab_guard(9.6, 7.5, false);
    w.lab_guard(13.5, 7.5, false);
    w.floor.add_thing(ThingKind::Urn, 8.5, 6.5, 0);
    let urn = w.floor.things.len() - 1;
    let hp: Vec<i32> = w.mobs.iter().map(|m| m.hp).collect();
    (w.player.x, w.player.y) = (3.5, 10.5);
    // A bomb by it does in one what a blade does in ten; the guards are out of its sight until then.
    w.floor.things[urn].solid = true;
    for m in &mut w.mobs { m.set(Mode::Sleep); }
    let b = w.floor.add_thing(ThingKind::Bomb, 7.5, 7.5, 0);
    (b.on, b.t) = (true, 0.01);
    w.mobs[0].x = 12.;
    for _ in 0..3 { w.step(&Input::default()); }
    assert!(saw(&w, Ev::PillarGives));
    while w.building.falls.is_empty() { w.step(&Input::default()); for m in &mut w.mobs { m.set(Mode::Sleep); } }
    // Under whichever is the next to come.
    while !saw(&w, Ev::RoofFall) { if !w.building.falls.is_empty() { let f = first(&w); (w.mobs[0].x, w.mobs[0].y) = (f.x, f.y); } w.step(&Input::default()); for m in &mut w.mobs { m.set(Mode::Sleep); } }
    assert!(w.mobs[0].hp < hp[0] || w.mobs[0].mode == Mode::Dead, "{:?}", w.mobs[0]);
    assert_eq!(w.mobs[1].hp, hp[1], "and nobody else");
}

/// A pillar's fall only ever makes more room: whatever could be walked to can be still.
#[test]
fn every_pillar_can_go() {
    for n in gem_asked::seeds(12) { for depth in 1..=FLOORS {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        while w.depth < depth { let text = w.checkpoint().replace(&format!("depth={}", w.depth), &format!("depth={}", w.depth + 1)); w = World::resume(&text).unwrap(); }
        let free = |w: &World| w.floor.reachable(true).iter().filter(|r| **r).count();
        let had = free(&w);
        let all: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Pillar).map(|t| (t.x, t.y)).collect();
        w.mobs.clear();
        for (x, y) in &all { let b = w.floor.add_thing(ThingKind::Bomb, *x, *y, 0); (b.on, b.t) = (true, 0.01); }
        // One roof comes down in a step, and here every one of the floor is to.
        go(&mut w, &Input::default(), ROOF_WARNS + 0.5 + all.len() as f32 / 60.);
        assert!(w.floor.things.iter().all(|t| t.kind != ThingKind::Pillar || t.gone), "seed {n}");
        assert!(free(&w) >= had, "seed {n}: rubble is in the way");
        w.audit().unwrap();
    } }
}

fn door_ahead(w: &World) -> usize { let (x, y, a) = (w.player.x, w.player.y, w.player.face); w.floor.door_at[w.floor.idx(x + a.cos() * 1.8, y + a.sin() * 1.8)] as usize }

#[test]
fn the_leaf_moves_about_its_hinge_or_along_its_track() {
    use gem_core::doors::placement;
    use gem_matter::{V, yaw};
    let mut w = World::lab_door(3, Biome::Timber);
    let mut d = w.floor.doors[door_ahead(&w)].clone();
    for across in [false, true] {
        d.across = across;
        for biome in [Biome::Timber, Biome::Moss, Biome::Stone, Biome::Cistern, Biome::Ember, Biome::Bone] {
            w.floor.rooms[d.room].biome = biome;
            let (at, face) = placement(&w.floor, &d, 0.);
            let (open, turned) = placement(&w.floor, &d, 1.);
            let side = yaw(face).1;
            let pin = V(0., gem_matter::doors::DOOR_W / 2., 0.);
            match biome {
                Biome::Timber | Biome::Moss | Biome::Stone => {
                    let jamb = at + yaw(face).go(pin);
                    for amount in [0.25, 0.5, 0.75, 1.] {
                        let (swing, angle) = placement(&w.floor, &d, amount);
                        assert!((swing + yaw(angle).go(pin) - jamb).len() < 0.001, "the hinge moved on {biome:?}");
                    }
                    assert!(side.dot(yaw(turned).1).abs() < 0.001, "{biome:?} did not swing a quarter turn");
                }
                Biome::Cistern => assert_eq!((open - at, turned), (V(0., 0., DOOR_LIFTS), face)),
                Biome::Ember | Biome::Bone => {
                    assert_eq!(turned, face);
                    assert!((open - at - side * DOOR_SLIDES).len() < 0.001, "{biome:?} left its track");
                }
            }
        }
        d.kind = DoorKind::Vault;
        let (at, face) = placement(&w.floor, &d, 0.);
        let (open, turned) = placement(&w.floor, &d, 1.);
        assert_eq!(turned, face);
        assert!((open - at - yaw(face).1 * DOOR_SLIDES).len() < 0.001, "the vault leaf left its track");
        d.kind = DoorKind::Door;
    }
}

#[test]
fn a_door_falls_in_and_stays_that_way() {
    let blows = |biome| {
        let mut w = World::lab_door(3, biome);
        let (i, aim, at) = (door_ahead(&w), Some(w.player.face), (w.player.x, w.player.y));
        for n in 1..60 {
            w.step(&Input { aim, attack: true, ..Default::default() });
            go(&mut w, &Input { aim, ..Default::default() }, 0.8);
            if !w.floor.doors[i].broken { assert!(w.building.leaves.iter().any(|l| l.door == i), "it shows where it was hit"); continue; }
            assert!(saw(&w, Ev::DoorFall) && w.building.leaves.is_empty());
            // Out of it and away: nothing shuts, and it is seen through.
            (w.player.x, w.player.y) = w.floor.start;
            go(&mut w, &Input::default(), 3.);
            let c = w.floor.doors[i].center();
            assert!(w.floor.doors[i].open == 1. && gem_core::nav::clear(&w.floor, at.0, at.1, c.0 * 1.2 - at.0 * 0.2, c.1 * 1.2 - at.1 * 0.2, false));
            w.audit().unwrap();
            return n;
        }
        panic!("{biome:?} never fell")
    };
    let (wood, iron) = (blows(Biome::Timber), blows(Biome::Ember));
    println!("wood {wood}, iron {iron}");
    assert!((3..=8).contains(&wood) && iron > wood, "wood {wood}, iron {iron}");
}

#[test]
fn a_door_burns_through() {
    let mut w = World::lab_door(3, Biome::Timber);
    let i = door_ahead(&w);
    let c = w.floor.doors[i].tiles().next().unwrap();
    // Too far off to raise it.
    (w.player.x, w.player.y) = w.floor.start;
    w.lab_light(c.0 as f32 + 0.5, c.1 as f32 + 0.5);
    let mut s = 0.;
    while !w.floor.doors[i].broken { go(&mut w, &Input::default(), 0.25); s += 0.25; assert!(s < 16., "{:?}", w.building.leaves.iter().map(|l| (l.body.left, l.body.skin.len())).collect::<Vec<_>>()); }
    println!("burnt through in {s}");
    assert!(s > 6., "a door is stouter than that: {s}");
    // Iron does not.
    let mut w = World::lab_door(3, Biome::Ember);
    let i = door_ahead(&w);
    let c = w.floor.doors[i].tiles().next().unwrap();
    (w.player.x, w.player.y) = w.floor.start;
    w.lab_light(c.0 as f32 + 0.5, c.1 as f32 + 0.5);
    go(&mut w, &Input::default(), 16.);
    assert!(!w.floor.doors[i].broken);
}

/// What shuts somebody in or out is not the leaf of a door, and does not go with it.
#[test]
fn a_broken_door_can_still_be_barred_and_grated() {
    for n in gem_asked::seeds(20) {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        w.mobs.clear();
        // Blows on the vault's door and on hidden walls: they are none the worse.
        for i in 0..w.floor.doors.len() {
            let d = w.floor.doors[i].clone();
            if matches!(d.kind, DoorKind::Door | DoorKind::Arch) { continue; }
            let c = d.center();
            for k in [-1.9, 1.9f32] {
                let p = if d.across { (c.0 + k, c.1 - 0.5) } else { (c.0 - 0.5, c.1 + k) };
                if !w.floor.tile(p.0, p.1).open() || w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID != 0 { continue; }
                let aim = Some(if d.across { if k > 0. { std::f32::consts::PI } else { 0. } } else { -k.signum() * std::f32::consts::FRAC_PI_2 });
                for _ in 0..12 { (w.player.x, w.player.y) = p; w.step(&Input { aim, attack: true, ..Default::default() }); go(&mut w, &Input { aim, ..Default::default() }, 0.7); }
            }
            assert!(!w.floor.doors[i].broken && w.floor.doors[i].locked == d.locked && w.floor.doors[i].open == 0., "seed {n}: {:?}", w.floor.doors[i]);
        }
        // A plain one gone, with a grate down in it: feet stop where they did.
        let Some(i) = w.floor.doors.iter().position(|d| d.kind == DoorKind::Door && d.across) else { continue };
        let (x, y) = w.floor.doors[i].center();
        let b = w.floor.add_thing(ThingKind::Bomb, x, y - 0.5, 0);
        (b.on, b.t) = (true, 0.01);
        w.step(&Input::default());
        assert!(w.floor.doors[i].broken, "seed {n}");
        for grate in [false, true] {
            w.lab_bar(i, !grate, if grate { 9. } else { 0. });
            (w.player.x, w.player.y) = (x - 1.5, y - 0.4);
            go(&mut w, &Input { mx: 1., aim: Some(0.), ..Default::default() }, 2.);
            assert!(w.player.x < x, "seed {n}: through it, grate {grate}");
        }
        w.lab_bar(i, false, 0.);
        go(&mut w, &Input { mx: 1., aim: Some(0.), ..Default::default() }, 2.);
        assert!(w.player.x > x, "seed {n}: and with nothing in it, there is a way");
    }
}

#[test]
fn a_charged_maul_bursts_a_plain_door_and_not_a_locked_one() {
    let bursts = |arm: Weapon, locked: bool| {
        let mut w = World::lab_door(3, Biome::Timber);
        w.player.weapons.push(arm);
        assert!(w.equip(arm).is_empty());
        let (i, a) = (door_ahead(&w), w.player.face);
        w.floor.doors[i].locked = locked;
        w.lab_stand(w.player.x + a.cos() * 0.4, w.player.y + a.sin() * 0.4);
        let still = Input { aim: Some(a), ..Default::default() };
        go(&mut w, &still, 0.8);
        let held = w.player.charge_time() + 0.05;
        go(&mut w, &Input { combat: true, attack: true, ..still }, held);
        w.step(&still);
        assert!(w.player.arms.charged(), "{arm:?} was drawn back");
        go(&mut w, &still, 0.6);
        assert_eq!(w.floor.doors[i].locked, locked);
        w.floor.doors[i].broken
    };
    assert!(bursts(Weapon::Maul, false), "the latch does not bear that");
    assert!(!bursts(Weapon::Maul, true), "what is locked wants its key");
    assert!(!bursts(Weapon::Knife, false), "a stab has no weight behind it");
}

#[test]
fn a_maul_takes_more_out_of_a_wall_than_a_knife() {
    use gem_matter::GRAIN;
    let took = |arm: Weapon| {
        let mut w = World::new(0, Delver::ALL[0]);
        let (px, py) = (42.5, 13.5);
        w.lab_stand(px, py);
        w.player.weapons.push(arm);
        w.equip(arm);
        let h = w.floor.ground_at(px, py) + w.player.eyes();
        let holds = |w: &World| {
            let mut n = 0;
            for i in -8..8 { for j in -8..8 { for k in 0..8 {
                let at = |k: i32| (k as f32 + 0.5) * GRAIN;
                n += w.floor.stands_at([px + at(i), 13. - at(k), h + at(j)]).is_some() as i32;
            } } }
            n
        };
        let still = Input { aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() };
        go(&mut w, &still, 0.92);
        let whole = holds(&w);
        w.step(&Input { attack: true, ..still });
        for _ in 0..42 { if holds(&w) < whole { break; } go(&mut w, &still, 1.5 / 60.); }
        whole - holds(&w)
    };
    let (maul, knife) = (took(Weapon::Maul), took(Weapon::Knife));
    assert!(maul > knife * 3, "{maul} grains and {knife}");
}

#[test]
fn a_maul_beats_dust_out_of_stone_and_a_knife_does_not() {
    let raised = |arm: Weapon| {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        w.player.weapons.push(arm);
        assert!(w.equip(arm).is_empty());
        w.lab_stand(6.3, 8.5);
        for n in 0..6 {
            let i = Input { aim: Some(0.), pitch: -0.08 * n as f32, ..Default::default() };
            w.step(&Input { attack: true, ..i });
            go(&mut w, &i, 2.);
        }
        w.smoke.came[gem_core::smoke::kind_of(gem_matter::Stuff::Stone).unwrap()]
    };
    let (maul, knife) = (raised(Weapon::Maul), raised(Weapon::Knife));
    println!("{maul} tilefuls of dust by a maul and {knife} by a knife");
    assert!(maul > 0.1 && maul > knife * 4., "{maul} and {knife}");
}

#[test]
fn a_door_with_a_hole_in_it_is_still_a_door() {
    let mut w = World::lab_door(3, Biome::Timber);
    w.player.weapons.push(Weapon::Maul);
    assert!(w.equip(Weapon::Maul).is_empty());
    let (i, a) = (door_ahead(&w), w.player.face);
    w.lab_stand(w.player.x + a.cos() * 0.4, w.player.y + a.sin() * 0.4);
    let (aim, at) = (Some(a), (w.player.x, w.player.y));
    go(&mut w, &Input { aim, ..Default::default() }, 0.8);
    w.step(&Input { aim, attack: true, ..Default::default() });
    go(&mut w, &Input { aim, ..Default::default() }, 0.8);
    assert_eq!(w.building.leaves.len(), 1);
    let leaf = &w.building.leaves[0];
    assert!(leaf.body.left < leaf.body.skin.len() as u32 && !w.floor.doors[i].broken);
    let c = w.floor.doors[i].center();
    let opaque = |w: &World| w.floor.flags[w.floor.idx(c.0 - 0.1, c.1 - 0.1)] & OPAQUE != 0;
    assert!(w.floor.doors[i].open == 0. && opaque(&w));
    (w.player.x, w.player.y) = (at.0 + (c.0 - at.0) * 0.5, at.1 + (c.1 - at.1) * 0.5);
    go(&mut w, &Input::default(), 1.5);
    assert!(w.floor.doors[i].open == 1. && !opaque(&w), "it opens for whoever comes");
    (w.player.x, w.player.y) = w.floor.start;
    go(&mut w, &Input::default(), 3.);
    assert!(w.floor.doors[i].open == 0. && opaque(&w) && w.building.leaves.len() == 1, "and shuts again, hole and all");
}
