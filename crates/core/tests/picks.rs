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
    let i = Input { aim: Some(0.), pitch: ((z - EYE_H) / far).atan(), ..Default::default() };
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
    // It is there for whoever comes back for it, long after, if nobody else has. Out of what is left of him a Husk would stand up, and
    // that takes a pick that lies about.
    (w.player.x, w.player.y) = (15., 10.);
    for _ in 0..150 * 60 { w.mobs.clear(); w.step(&up); }
    w.mobs.clear();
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
    for n in gem_asked::seeds(12) {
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
    if gem_asked::all("how many there are of all the seeds") { assert!(dug > 300 && deep > 60, "{dug} {deep}"); }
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

#[test]
fn a_maul_can_break_into_the_generated_paving() {
    use gem_matter::breaks::Breaks;
    let mut w = World::new(seed(3), Delver::ALL[0]);
    w.mobs.clear();
    let (x, y) = (0..64).find_map(|n| {
        let (x, y) = stands_on(n, &w)?;
        let (p, _) = w.floor.stands_at([x + 1., y, -gem_matter::GRAIN / 2.])?;
        (p.kind == gem_core::pieces::Kind::Laid && matches!(p.of.breaks(), Breaks::Blocks | Breaks::Shatters)).then_some((x, y))
    }).expect("a clear approach to generated stone paving");
    w.lab_stand(x, y);
    w.player.weapons.push(Weapon::Maul);
    w.equip(Weapon::Maul);
    assert_eq!(w.digs(), 0., "the maul has no digging point");
    down(&mut w, 1.);
    let cut = |w: &World| slab(w, x + 1., y).map_or(0., |t| t.t);
    assert!(cut(&w) > 0., "the hammer should leave a cut in the floor: {}", w.notice);
    assert!(w.floor.paving_cuts().any(|(i, roof, _)| i == w.floor.idx(x + 1., y) && !roof));
    let back = World::save_unpack(&w.save_pack()).0.expect("the cracked paving saves");
    assert_eq!(cut(&back), cut(&w));
}

#[test]
fn an_axe_can_cut_a_generated_roof_beam() {
    use gem_core::beams::Beams;
    use gem_matter::{GRAIN, Stuff};
    let (mut w, [x, y], [tx, ty], face, pitch) = (0..12).find_map(|n| {
        let f = Floor::generate(seed(n), n % 3 + 1, Options::default());
        let target = f.rooms.iter().filter(|r| r.biome == Biome::Timber).find_map(|room| {
            let beams = Beams::of(&f, room.id);
            beams.spars.iter().filter(|s| s.of == Stuff::Wood).find_map(|s| {
                (s.from + TILE..s.to - 2).step_by(4).find_map(|i| {
                    let mut to = [s.at as f32 * GRAIN; 2];
                    to[s.along] = (i as f32 + 0.5) * GRAIN;
                    let mut from = to;
                    from[s.along] -= 1.;
                    let open = |[x, y]: [f32; 2]| {
                        let j = f.idx(x, y);
                        f.tiles[j] == Tile::Floor && f.room_at[j] == room.id as i16 && f.flags[j] & SOLID == 0
                    };
                    let ground = f.ground_at(from[0], from[1]);
                    let top = f.ceil_at(to[0], to[1]);
                    let rise = top - ground - EYE_H + 0.1;
                    if !open(from) || !open(to) || !(0.3..1.7).contains(&rise) || f.ceil_at(from[0], from[1]) != top { return None; }
                    if f.things.iter().any(|t| !t.gone && (t.x - to[0]).hypot(t.y - to[1]) < 1.2) { return None; }
                    let face = if s.along == 0 { 0. } else { std::f32::consts::FRAC_PI_2 };
                    Some((from, to, face, rise.atan()))
                })
            })
        });
        target.map(|(from, to, face, pitch)| (World::lab_on(f), from, to, face, pitch))
    }).expect("a reachable timber beam in a generated room");
    assert_eq!(w.beam_over(tx, ty), Some((Stuff::Wood, 1.)));
    w.mobs.clear();
    w.lab_stand(x, y);
    w.player.weapons.push(Weapon::Axe);
    w.equip(Weapon::Axe);
    assert_eq!(w.digs(), 0., "the axe has no digging point");
    let aim = Input { aim: Some(face), pitch, ..Default::default() };
    w.player.ready_at = 0.;
    w.step(&Input { attack: true, ..aim });
    go(&mut w, &aim, 0.9);
    let beam = w.beam_over(tx, ty);
    assert!(beam.is_some_and(|(of, left)| of == Stuff::Wood && left < 1.), "the axe should cut the beam: {beam:?}");
    let mut back = World::save_unpack(&w.save_pack()).0.expect("the worn beam saves");
    assert_eq!(back.beam_over(tx, ty), beam);
}

/// A roof picked at gives in the end, and not at the first blow.
#[test]
fn a_roof_is_picked_down() {
    let mut fell = 0;
    for n in gem_asked::seeds(12) {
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
    if gem_asked::all("how many there are of all the seeds") { assert!(fell >= 3, "{fell}"); }
}

#[test]
fn one_lies_in_a_mine() {
    let (mut mines, mut picks, mut floors) = (0, 0, 0);
    for n in gem_asked::seeds(40) { for depth in 1..=3 {
        let w = World::lab_on(Floor::generate(seed(n), depth, Options::default()));
        let lie: Vec<_> = w.lost.iter().filter(|l| l.figure == Figure::WPick).collect();
        for l in &lie { assert!(w.floor.tile(l.at.0, l.at.1).open() && w.would_do(l)); }
        let has = w.floor.rooms.iter().any(|r| w.floor.site(r.id).purpose == gem_core::place::Purpose::Mine);
        assert!(!has || !lie.is_empty(), "seed {n} depth {depth}: a mine without a pick");
        (mines, picks, floors) = (mines + has as u32, picks + lie.len(), floors + 1);
    } }
    println!("{picks} picks on {floors} floors, {mines} with a mine");
    if gem_asked::all("how many there are of all the seeds") { assert!(mines > 5); }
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
/// Two strikes in each stretch remove real ground and leave the same soil somewhere else.
#[test]
fn the_pick_cuts_a_walkable_trench_and_moves_its_soil() {
    use gem_matter::Stuff;
    let mut w = World::lab_glade(3, sky::Weather { hour: 12., warm: 14., ..Default::default() });
    w.lab_pick();
    w.lab_stand(22.5, 32.5);
    let at = [(23.5, 32.5), (24.5, 32.5), (25.5, 32.5)];
    let of = at.map(|(x, y)| w.floor.idx(x, y));
    let before = of.map(|i| w.floor.ground[i]);
    let soil = w.pools.all_of(Stuff::Earth);
    for ((x, y), i) in at.into_iter().zip(of) {
        let start = w.floor.ground[i];
        for strike in 0..2 {
            let far = x - w.player.x;
            let base = w.floor.ground[i];
            let pitch = ((w.floor.ground_at(x, y) - w.player.z - EYE_H + 0.1) / far).atan();
            let aim = Input { aim: Some(0.), pitch, ..Default::default() };
            w.step(&Input { attack: true, ..aim });
            go(&mut w, &aim, 0.8);
            assert!(w.floor.ground[i] < base - 0.03, "strike {strike} at {x},{y}: {}", w.notice);
        }
        assert!(w.floor.ground[i] < start - 0.1);
        for _ in 0..90 {
            if w.player.x >= x - 0.05 { break; }
            w.step(&Input { aim: Some(0.), mx: 0.4, ..Default::default() });
        }
        assert!((w.player.x - x).abs() < 0.1, "cannot walk into the cut at {x},{y}: {}", w.player.x);
    }
    let removed = before.into_iter().zip(of).map(|(old, i)| old - w.floor.ground[i]).sum::<f32>();
    let cells = gem_core::tuning::wet::CELLS.pow(2) as f32;
    assert!((w.pools.all_of(Stuff::Earth) - soil - removed * cells).abs() < 0.001);
    let again = World::save_unpack(&w.save_pack()).0.expect("a save");
    assert_eq!(of.map(|i| again.floor.ground[i]), of.map(|i| w.floor.ground[i]));
    w.audit().unwrap();
}

#[test]
fn a_pick_excavates_rock_on_the_deepest_floor() {
    use gem_core::land::Soil;
    use gem_matter::bank::crumbles;
    let (mut w, x, y, tile, spoil) = (0..12).find_map(|seed| {
        let w = World::lab_on(Floor::generate(seed, FLOORS, Options::default()));
        let f = &w.floor;
        (0..f.tiles.len()).find_map(|i| {
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            if x < 2. || f.soil.get(i) != Some(&Soil::Rock) || f.rooms.get(f.room_at[i] as usize).is_some_and(|r| r.kind != RoomKind::Normal) { return None; }
            let dry = |x| {
                let i = f.idx(x, y);
                f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 && f.deck_over(i).is_none() && f.lining_at(i).is_none()
                    && !w.watery(x, y) && w.pools.at(x, y).is_none() && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)
            };
            if !dry(x) || !dry(x - 1.) || (f.ground_at(x, y) - f.ground_at(x - 1., y)).abs() > 0.1 { return None; }
            let top = f.bed(i);
            let of = f.rock_at(x, y, top - 0.005);
            let spoil = crumbles(of)?;
            (of == f.rock_at(x, y, top - gem_core::tuning::picks::AT_MOST)).then_some((x, y, i, spoil))
        }).map(|(x, y, i, spoil)| (w, x, y, i, spoil))
    }).expect("dry, diggable rock in a generated cave");
    w.lab_stand(x - 1., y);
    w.lab_pick();
    let before = w.floor.bed(tile);
    let loose = w.pools.all_of(spoil);
    let pitch = (w.floor.ground_at(x, y) - w.player.z - EYE_H + 0.1).atan();
    let aim = Input { aim: Some(0.), pitch, ..Default::default() };
    w.mobs.clear();
    w.step(&Input { attack: true, ..aim });
    go(&mut w, &aim, 0.8);
    let opened = before - w.floor.bed(tile);
    assert!(opened > 0., "seed {}: {}", w.seed, w.notice);
    let cells = gem_core::tuning::wet::CELLS.pow(2) as f32;
    let high = gem_core::tuning::heaps::HIGH;
    assert!((w.pools.all_of(spoil) - loose - opened * cells / high).abs() < 0.001);
    assert!(w.links().holes.is_empty());
    let back = World::save_unpack(&w.save_pack()).0.expect("the excavation can be loaded");
    assert_eq!(back.floor.bed(tile), w.floor.bed(tile));
    assert_eq!(back.pools.all_of(spoil), w.pools.all_of(spoil));
    assert_eq!(back.audit(), Ok(()));
}

/// Somewhere on a real floor with level ground before it, and nothing on that.
fn stands_on(n: u32, w: &World) -> Option<(f32, f32)> {
    let f = &w.floor;
    let lies = |x: i32, y: i32| w.lost.iter().any(|l| (l.at.0 - x as f32 - 0.5).abs() < 1.5 && (l.at.1 - y as f32 - 0.5).abs() < 1.5);
    let free = |x: i32, y: i32| !lies(x, y) && { let i = (y * f.w + x) as usize; f.tiles[i] == Tile::Floor && f.lining_at(i).is_none() && f.room_at[i] >= 0 && f.rooms[f.room_at[i] as usize].kind == RoomKind::Normal && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && f.ground[i] == 0. && w.pools.at(x as f32 + 0.5, y as f32 + 0.5).is_none() && !f.things.iter().any(|t| !t.gone && (t.x - x as f32 - 0.5).hypot(t.y - y as f32 - 0.5) < 1.2) };
    let all: Vec<(i32, i32)> = (3..f.h - 3).flat_map(|y| (3..f.w - 3).map(move |x| (x, y))).filter(|p| (0..3).all(|k| free(p.0 + k, p.1))).collect();
    (!all.is_empty()).then(|| all[n as usize * 7919 % all.len()]).map(|p| (p.0 as f32 + 0.5, p.1 as f32 + 0.5))
}

/// Through the floor, in as many blows as a wall of the same would take, with a warning; and whoever goes down it is on their
/// feet below, and can go on from there.
#[test]
fn a_floor_is_dug_through() {
    let (mut through, mut refused, mut iron) = (0, 0, 0);
    for n in gem_asked::seeds(40) {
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
        if w.notice.contains("rings on iron") {
            iron += 1;
            for _ in 0..12 { down(&mut w, 1.); }
            let protected = slab(&w, x + 1., y).unwrap();
            assert_eq!(protected.t, gem_core::tuning::picks::HALF_WAY, "seed {n}: the blow crossed the lining");
            assert_eq!(protected.state, 0);
            continue;
        }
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
    if gem_asked::all("how many there are of all the seeds") { assert!(through >= 20, "{through}"); }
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

/// The anchor is still set in the wall and ordinary ground on the final floor has nowhere to go.
#[test]
fn some_ground_was_laid_to_stay() {
    let w = World::new(seed(1), Delver::ALL[0]);
    let stair = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).unwrap();
    let (dx, dy) = stair.out();
    let (x, y) = ((stair.x - dx * 0.5).floor() as i32, (stair.y - dy * 0.5).floor() as i32);
    assert!(!w.wall_gives(x, y));
    let mut w = World::lab_on(Floor::generate(seed(2), FLOORS, Options::default()));
    w.depth = FLOORS;
    w.mobs.clear();
    w.lab_pick();
    let (x, y) = stands_on(2, &w).unwrap();
    (w.player.x, w.player.y) = (x, y);
    // The flag that lies on it chips first, and nothing is said of what is under it before a blow gets there.
    for _ in 0..12 { down(&mut w, 1.); if w.notice.contains("nothing but rock") { break; } }
    assert!(w.notice.contains("nothing but rock"), "{}", w.notice);
    assert!(slab(&w, x + 1., y).is_none(), "somebody has begun to dig there");
}

#[test]
fn the_same_pick_and_bomb_cut_iron_less_than_ordinary_ground() {
    use gem_matter::Stuff;
    let mut w = World::new(seed(1), Delver::ALL[0]);
    w.mobs.clear();
    w.lab_pick();
    let dry = |w: &World, x, y| {
        let i = w.floor.idx(x, y);
        w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0 && w.pools.at(x, y).is_none()
    };
    let (near, x, y) = (2..w.floor.h - 2).flat_map(|y| (2..w.floor.w - 2).map(move |x| (x as f32 + 0.5, y as f32 + 0.5))).find_map(|(x, y)| {
        let i = w.floor.idx(x, y);
        (w.floor.lining_at(i) == Some(Stuff::Iron) && dry(&w, x, y) && dry(&w, x - 1., y) && w.floor.ground_at(x - 1., y) == w.floor.ground[i]).then_some((i, x, y))
    }).expect("a dry, level landing beside a stair");
    let (a, b) = stands_on(0, &w).expect("ordinary dry ground");
    assert_eq!(w.underfoot(x, y).stuff, Stuff::Iron);
    assert_eq!(w.floor.faced(near), Stuff::Iron);
    let at = &w.floor;
    assert!(!at.things.iter().any(|t| t.kind == ThingKind::Slab && at.lining_at(at.idx(t.x, t.y)).is_some()), "thin ground generated in the lining");
    let strike = |w: &mut World, x, y| {
        w.lab_stand(x - 1., y);
        down(w, 1.);
        slab(w, x, y).unwrap_or_else(|| panic!("no cut at ({x}, {y}): {}", w.notice)).t
    };
    let blast = |w: &mut World, x, y| {
        w.lab_stand(x, y);
        (w.player.items, w.player.gaps, w.player.lives, w.player.max_lives) = (vec![Item::Bomb], 0, 99, 99);
        // The hands take a moment to light it.
        w.step(&Input { slot: 1, ..Default::default() });
        for _ in 0..gem_core::tuning::item_use::LIGHT.0 { w.step(&Input::default()); }
        assert!(w.events.iter().any(|e| e.kind == Ev::BombLit));
        for _ in 0..260 {
            w.step(&Input::default());
            if w.events.iter().any(|e| e.kind == Ev::Boom && w.floor.idx(e.x, e.y) == w.floor.idx(x, y)) { return slab(w, x, y).unwrap().t; }
        }
        panic!("no blast at ({x}, {y})");
    };
    let mut ordinary = w.clone();
    let iron_pick = strike(&mut w, x, y);
    let plain_pick = strike(&mut ordinary, a + 1., b);
    assert!(iron_pick > 0. && iron_pick < plain_pick, "{iron_pick} versus {plain_pick}");
    let iron_cut = blast(&mut w, x, y);
    let plain_cut = blast(&mut ordinary, a + 1., b);
    println!("iron {iron_pick:.4} after pick, {iron_cut:.4} after bomb, ordinary {plain_pick:.4} and {plain_cut:.4}");
    assert!(iron_cut > iron_pick, "iron was unaffected at {iron_pick}");
    assert!(iron_cut - iron_pick < plain_cut - plain_pick, "{iron_cut} - {iron_pick} versus {plain_cut} - {plain_pick}");

    let saved = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!(saved.save_differs(&w), None);
    assert_eq!(saved.floor.lining_at(near), Some(Stuff::Iron));
    assert_eq!(slab(&saved, x, y).unwrap().t, iron_cut);
}

/// A hole half dug is half dug after a save.
#[test]
fn a_pit_is_kept() {
    let (mut w, x, y) = (0..40).find_map(|n| {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        w.mobs.clear();
        w.lab_pick();
        let (x, y) = stands_on(n, &w)?;
        // The three east-west tiles are level. A step to the north or south can also
        // prevent the notch from sinking, even when the point has worn the slab.
        let at = w.floor.idx(x + 1., y);
        let width = w.floor.w as usize;
        if [at - width, at + width].iter().any(|&j| w.floor.tiles[j].open() && w.floor.ground[j] != w.floor.ground[at]) { return None; }
        (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y);
        for _ in 0..6 { down(&mut w, 1.); (w.player.x, w.player.y) = (x, y); }
        slab(&w, x + 1., y)?;
        Some((w, x, y))
    }).unwrap();
    let mut again = World::save_unpack(&w.save_pack()).0.expect("a save");
    let (a, b) = (slab(&w, x + 1., y).unwrap(), slab(&again, x + 1., y).unwrap());
    println!("{} {} {} {}", a.t, b.t, w.floor.ground_at(x + 1., y), again.floor.ground_at(x + 1., y));
    assert!(a.t > 0.2 && a.t == b.t && w.floor.ground_at(x + 1., y) < 0. && w.floor.ground_at(x + 1., y) == again.floor.ground_at(x + 1., y));
    down(&mut w, 1.);
    down(&mut again, 1.);
    assert_eq!(slab(&w, x + 1., y).unwrap().t, slab(&again, x + 1., y).unwrap().t);
}

/// Nothing but the pick, from the first floor to the last, with everybody there who is there: it can be done, it takes blows for
/// every floor, and wherever it ends one can still go on. What that is worth is asked by `--example falls -- 60 pick`.
#[test]
fn all_the_way_down_with_a_pick() {
    let (mut down, mut blows, runs) = (0, 0, 8);
    for n in 0..runs {
        let mut w = World::new(seed(n), Delver::ALL[0]);
        w.lab_pick();
        let mut d = gem_core::play::dig::Digger::new(false);
        while w.depth < FLOORS && !matches!(w.phase, Phase::Lost | Phase::Won) && w.time < 600. {
            let (i, depth) = (d.play(&w), w.depth);
            w.step(&i);
            w.events.clear();
            if w.depth > depth { w.way_on().unwrap(); w.audit().unwrap(); }
        }
        println!("seed {n}: {:?} floor {} after {:.0} s in all, {} blows, {} places that did not give, {:.2} dull, {} hearts, owes {} of {}, {}", w.phase, w.depth, w.stats.seconds, d.blows, d.refused, w.player.gear.dull[Weapon::Found as usize], w.player.lives, w.player.owed, w.toll, w.ended_by);
        if w.depth == FLOORS { (down, blows) = (down + 1, blows + d.blows); }
    }
    assert!(down * 4 >= runs * 3, "only {down} of {runs} got down");
    assert!(blows >= down * 2 * 6, "{blows} blows for {down} times two floors");
}

/// Bile lowers bare rock that it eats by no more than one can step out of, and only where the ground is anybody's.
#[test]
fn bile_makes_a_hollow_only_where_the_ground_may_be_opened() {
    use gem_matter::{GRAIN, Stuff};
    // A place in a cave that is a little lower than all about it, so that what is poured there stays there.
    let (f, i) = (1..=FLOORS).flat_map(|depth| (0..60).map(move |seed| (depth, seed))).find_map(|(depth, seed)| {
        let mut f = Floor::cavern(seed);
        f.depth = depth;
        let w = f.w as usize;
        let i = (0..f.tiles.len()).find(|&i| {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            f.tiles[i] == Tile::Floor && f.soil.get(i) == Some(&land::Soil::Rock)
                && [i - 1, i + 1, i - w, i + w].iter().all(|&j| f.tiles[j] == Tile::Floor && (0. ..0.13).contains(&(f.ground[j] - f.ground[i])))
                && (0..8).all(|k| gem_matter::bank::eats(Stuff::Bile, f.rock_at(x, y, f.ground_at(x, y) - 0.05 * k as f32 - 0.01)))
                && !f.things.iter().any(|t| (t.x - x).hypot(t.y - y) < 2.)
        })?;
        Some((f, i))
    }).expect("no cave has a hollow in what bile eats");
    let sinks = |on: Stuff, kind: RoomKind| {
        let mut w = World::lab_on(f.clone());
        w.mobs.clear();
        w.floor.rooms[0].kind = kind;
        let wide = w.floor.w as usize;
        let slabs = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).count();
        let (was, thin) = (w.floor.ground.clone(), slabs(&w));
        let (x, y) = ((i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5);
        for k in 0..30 { w.player.lives = 9; if k % 3 == 0 { w.lab_pour(on, x, y); } go(&mut w, &Input::default(), 1.); w.audit().unwrap(); }
        // What stood there as a wall is eaten as well, and that is another matter.
        for (j, was) in was.iter().enumerate().filter(|(j, _)| f.tiles[*j].open()) {
            let sunk = was - w.floor.ground[j];
            assert!((-0.001..=STEP + 0.001).contains(&sunk), "{on:?} took {sunk} off tile {j}");
            if sunk > 0.001 { for n in [j - 1, j + 1, j - wide, j + wide] { assert!(!f.tiles[n].open() || w.floor.ground[n] - w.floor.ground[j] <= STEP + 0.002, "nobody steps out of tile {j}"); } }
        }
        assert_eq!(slabs(&w), thin, "it is a hollow and no shaft");
        println!("{on:?} in a room that is {kind:?}: {} lower", was[i] - w.floor.ground[i]);
        was[i] - w.floor.ground[i]
    };
    assert!(sinks(Stuff::Bile, RoomKind::Normal) > GRAIN * 1.5);
    assert_eq!((sinks(Stuff::Water, RoomKind::Normal), sinks(Stuff::Bile, RoomKind::Vault)), (0., 0.));
}
