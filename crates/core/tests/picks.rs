//! What digs, and what comes of it.

use gem_core::paving::TILE;
use gem_core::map::*;
use gem_core::*;
use gem_core::tuning::EYE_H;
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
    (w.player.x, w.player.y) = (4.5, 8.5);
    w.step(&Input { aim: Some(0.), pitch: -1.1, attack: true, ..Default::default() });
    go(&mut w, &Input { aim: Some(0.), pitch: -1.1, ..Default::default() }, 0.8);
    assert!(w.notice.contains("rock under this"), "{}", w.notice);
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
