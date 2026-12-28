//! The place above: that it can be walked, that the yard looks shut and is not, and that every way down goes down.

use gem_core::land::*;
use gem_core::map::*;
use gem_core::tuning::DT;
use gem_core::*;

#[path = "land/worksite.rs"] mod worksite;

fn id(f: &Floor, p: (f32, f32)) -> usize { f.idx(p.0, p.1) }
/// Everywhere feet can go from the start, with these things and walls out of the way: a gap is as high as the yard, as the game leaves it.
fn walked(f: &Floor, without: &[(f32, f32)]) -> Vec<u16> {
    let mut f = f.clone();
    for p in without { let i = id(&f, *p); f.flags[i] = 0; if !f.tiles[i].open() { (f.tiles[i], f.ground[i]) = (Tile::Floor, YARD_H); } }
    f.steps(f.start)
}
fn stones() -> Vec<(f32, f32)> { CRACKED.iter().map(|c| (c.0 as f32 + 0.5, c.1 as f32 + 0.5)).collect() }

/// The posts under the roof of the fitting arcade. Those of the inn stand in the same yard and bear nothing of it.
fn arcade_posts(f: &Floor) -> Vec<usize> {
    let ((west, north), (east, south)) = gem_core::courtyard_ward::INN_BOUNDS;
    let inn = |t: &Thing| (west..east).contains(&(t.x as i32)) && (north..south).contains(&(t.y as i32));
    f.things.iter().enumerate().filter(|(_, t)| t.kind == ThingKind::Post && t.room == Spot::Yard as usize && !inn(t)).map(|(i, _)| i).collect()
}

#[test]
fn the_wood_leaves_a_dry_trail_to_the_fallen_branches() {
    use gem_core::heights::{Go, WAYS};
    use gem_core::road_orders::Project;
    for seed in [0, 5, 7, 9, 13, 24, 61, 72] {
        let home = home::Home { road: true, ..Default::default() };
        let mut w = World::above_as(seed, Delver::Vagrant, 7, home, Default::default());
        let (x, y) = w.project_brief(Project::Brushwood).and_then(|b| b.at).unwrap_or_else(|| panic!("no brushwood on seed {seed}"));
        let f = &w.floor;
        let i = f.idx(x, y);
        let trail = f.steps(gem_core::garden::GATE);
        assert_eq!(f.soil[i], Soil::Wood);
        assert_eq!(f.flags[i] & SOLID, 0, "seed {seed}: the branches block a step");
        assert!(!w.watery(x, y), "seed {seed}: the brushwood is in the water");
        assert!(WAYS.into_iter().map(|(a, b)| f.idx(x + a as f32, y + b as f32)).any(|j| {
            f.soil[j] == Soil::Path && trail[j] < u16::MAX && f.feet(j, i) == Go::Walk
        }), "seed {seed}: no walk from the trail to {x},{y}");
        w.finish_ahead();
    }
}

#[test]
fn the_ground_is_ground() {
    let cut = ravine::Cut::new(LAND);
    let f = Floor::land(LAND);
    let w = f.w as usize;
    for i in 0..f.tiles.len() {
        assert!((LOWEST..=HIGHEST).contains(&f.ground[i]), "{} at {},{}", f.ground[i], i % w, i / w);
        if f.tiles[i] == Tile::Wall { assert!(f.ceil[i] <= HIGHEST + 0.001 && f.ceil[i] >= f.ground[i]); }
        if !f.tiles[i].open() { continue; }
        assert!(f.ceil[i] >= SKY || f.ceil[i] - f.ground[i] > 2. && f.over[i] > f.ceil[i], "no roof over {},{}", i % w, i / w);
        for j in [i + 1, i + w] {
            let at = |i: usize| ((i % w) as i32, (i / w) as i32);
            if f.tiles[j].open() && !cut.breaks(at(i), at(j)) && !country::worn(at(i), at(j)) && !country::worn(at(j), at(i)) { assert!((f.ground[i] - f.ground[j]).abs() <= SLOPE + 0.002, "steep at {},{}", i % w, i / w); }
            if f.tiles[i] == Tile::Water && f.tiles[j] == Tile::Water { assert_eq!(f.ground[i], f.ground[j]); }
        }
    }
    for r in &f.rooms { assert!(r.w > 0, "{} is nowhere", r.name); }
}

#[test]
fn a_bomb_breaks_the_yard_wall_into_its_stones() {
    let mut w = World::lab_land(LAND);
    let (x, y) = (47, 48);
    let at = (x as f32 + 0.5, y as f32 + 0.5);
    let i = id(&w.floor, at);
    assert_eq!(w.floor.tiles[i], Tile::Wall);
    assert!(w.building.weak_at(x, y).is_none());
    let piece = w.floor.stands_at([at.0, at.1, YARD_H + 1.]).unwrap().0;
    assert!(!piece.id.ground() && piece.of == gem_matter::Stuff::Stone, "the yard's wall is laid stone");
    let above = gem_core::bond::stones(&w.floor, x, y).iter().map(|s| s.to[2]).max().unwrap() as f32 * gem_matter::GRAIN + 0.04;
    assert!(w.floor.stands_at([at.0, at.1, above]).is_none());
    assert!(w.wall_gives(x, y));
    let mut old = w.clone();
    old.floor.walls.plots.clear();
    old.floor.walls.may.fill(None);
    let restored = World::save_unpack(&old.save_pack()).0.expect("older surface save");
    assert_eq!(restored.floor.stands_at(piece.mid()).unwrap().0, piece);
    for _ in 0..3 {
        w.lab_bomb(x as f32 + 1.3, at.1);
        for _ in 0..60 { w.step(&Input::default()); }
        if w.floor.tiles[i].open() { break; }
    }
    let wall = w.floor.walls.at(x, y);
    assert!(w.floor.tiles[i].open() && wall.is_some(), "a breach remains in the wall, tile {:?}, ground {:?}, pieces {:?}", w.floor.tiles[i], w.floor.walls.may[i], wall.map(|wall| w.floor.walls.left(wall).map(|b| (b.from, b.to)).collect::<Vec<_>>()));
    assert!(w.lost.iter().any(|b| b.figure == gem_matter::Figure::Block), "what came out is a block");
    let restored = World::save_unpack(&w.save_pack()).0.expect("broken surface wall is saved");
    assert!(restored.floor.tiles[i].open() && restored.floor.walls.at(x, y).is_some());
}

#[test]
fn the_seed_builds_bays_into_the_yard_perimeter() {
    let (left, north, wide, deep) = YARD;
    let mut plans = std::collections::BTreeSet::new();
    for seed in 0..24 {
        let w = World::lab_land(seed);
        let f = &w.floor;
        let walk = f.steps(f.start);
        let bays: Vec<_> = (0..f.tiles.len()).filter(|&i| {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            f.room_at[i] == Spot::Yard as i16 && f.tiles[i].open()
                && (!(left..left + wide).contains(&x) || y >= north + deep) && f.ceil[i] >= SKY
        }).collect();
        let shut: Vec<_> = bays.iter().filter(|&&i| walk[i] == u16::MAX).map(|&i| (i as i32 % f.w, i as i32 / f.w)).collect();
        assert!(bays.len() >= 6 && shut.is_empty(), "seed {seed}: {} bays, unreachable at {shut:?}", bays.len());
        for &i in &bays {
            let (mut x, mut y) = (i as i32 % f.w, i as i32 / f.w);
            if x < left { x -= 1; } else if x >= left + wide { x += 1; } else { y += 1; }
            assert!(f.yard_wall(x, y), "seed {seed}: missing wall at {x},{y}");
            let stone = f.stands_at([x as f32 + 0.5, y as f32 + 0.5, YARD_H + 1.]).expect("the bay has a physical rim").0;
            assert_eq!(stone.of, gem_matter::Stuff::Stone);
            assert!(!stone.id.ground());
        }
        for (x, y) in CRACKED {
            assert!(f.yard_wall(x, y));
            assert!(w.building.weak_at(x, y).is_some());
        }
        let walls: Vec<_> = (north - 2..=north + deep + 1).flat_map(|y| (left - 2..=left + wide + 1).map(move |x| (x, y)))
            .filter(|&(x, y)| f.yard_wall(x, y)).collect();
        plans.insert((bays, walls));
    }
    assert!(plans.len() >= 10, "only {} perimeter plans", plans.len());
}

#[test]
fn the_seed_builds_the_gatehouse_and_lean_to_around_their_routes() {
    let (mut gates, mut stores) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for seed in 0..24 {
        let w = World::above(seed, Delver::ALL[0]);
        let f = &w.floor;
        let stair = f.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 0).unwrap();
        let tile = f.idx(stair.x, stair.y);
        assert!(f.steps(f.start)[tile] < u16::MAX, "seed {seed}: the gate stair is walled off");
        let way = walked(f, &STACKED);
        assert!(way[f.idx(60.5, 59.5)] < u16::MAX && way[f.idx(57.5, 61.5)] < u16::MAX, "seed {seed}: the lean-to does not lead out");
        let front = STACKED[0].1.floor() as i32;
        let (left, right) = (STACKED[0].0.floor() as i32 - 1, STACKED[1].0.floor() as i32 + 1);
        let timber_at_door = |floor: &Floor| {
            let post_top = floor.ceil_at(STACKED[0].0, STACKED[0].1) + 0.45;
            let mut jambs = 0;
            for x in [left, right] {
                let i = (front * floor.w + x) as usize;
                if floor.tiles[i] != Tile::Wall { continue; }
                let p = floor.stands_at([x as f32 + 0.5, front as f32 + 0.5, floor.ceil[i] - 0.25])
                    .expect("the generated wall has physical pieces").0;
                // The yard wall can meet the door on the side without a timber jamb.
                let timber = (floor.ceil[i] - post_top).abs() < 0.01;
                let material = if timber { gem_matter::Stuff::Wood } else { gem_matter::Stuff::Stone };
                assert_eq!((floor.faced(i), p.of), (material, material), "seed {seed}: the front of the lean-to at {x},{front}");
                jambs += timber as usize;
            }
            assert!(jambs > 0, "seed {seed}: the door has a jamb");
        };
        timber_at_door(f);
        if seed == 0 { timber_at_door(&World::resume(&w.save_exact()).expect("the generated yard can be reloaded").floor); }
        for (spot, layouts, stuff) in [(Spot::Gate, &mut gates, gem_matter::Stuff::Stone), (Spot::Store, &mut stores, gem_matter::Stuff::Wood)] {
            let tiles: Vec<_> = (0..f.tiles.len()).filter(|&i| f.room_at[i] == spot as i16 && f.ceil[i] < SKY).collect();
            assert!(!tiles.is_empty(), "seed {seed}: no roof for {spot:?}");
            let i = tiles[tiles.len() / 2];
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            let p = f.stands_at([x, y, f.ceil[i] + 0.1]).expect("a material roof").0;
            assert_eq!(p.of, stuff, "seed {seed}: {spot:?} roof");
            let shares = w.roof_shares(x, y);
            assert_eq!(shares.len(), tiles.len());
            assert!(shares.iter().all(|(_, share)| *share <= 1.));
            let row = i / f.w as usize;
            let wall = tiles.iter().rev().copied().find(|j| j / f.w as usize == row).unwrap() + 1;
            assert_eq!(f.tiles[wall], Tile::Wall);
            let x = (wall % f.w as usize) as f32 + 0.5;
            let support = f.stands_at([x, y, f.ceil[i] - 0.2]).expect("a material support").0;
            assert_eq!(support.of, stuff, "seed {seed}: {spot:?} wall");
            layouts.insert(tiles);
        }
    }
    assert!(gates.len() >= 6 && stores.len() >= 6, "{} gatehouses and {} lean-tos", gates.len(), stores.len());
}

#[test]
fn outdoor_caps_use_their_laid_material_and_height() {
    use gem_core::lie::{Stands, Whole};
    use gem_core::tuning::lie::CELLS;
    use gem_matter::{GRAIN, Stuff};

    for (seed, spot, stuff) in [0, 5, LAND].into_iter().flat_map(|seed| [
        (seed, Spot::Gate, Stuff::Stone), (seed, Spot::Store, Stuff::Wood), (seed, Spot::GardenGate, Stuff::Stone),
    ]) {
        let f = Floor::land(seed);
        let world = Whole::new(seed, &f);
        let caps = (0..f.tiles.len()).filter(|&i| f.cap_shaped(i) && f.room_at[i] == spot as i16
            && (spot != Spot::Gate || i as i32 / f.w == YARD.1 - 1));
        let (mut low, mut high, mut within_tile) = (f32::MAX, f32::MIN, 0);
        for i in caps {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let pieces = f.roof_pieces(x, y);
            let (mut here_low, mut here_high) = (f32::MAX, f32::MIN);
            for b in 0..CELLS { for a in 0..CELLS {
                let [u, v] = [(x * CELLS + a) as f32, (y * CELLS + b) as f32].map(|p| (p + 0.5) / CELLS as f32);
                let cap = pieces.iter().find(|p| p.from[2] == f.ceil[i] && p.holds([u, v, f.ceil[i]])).expect("material laid over the level soffit");
                let z = cap.to[2];
                assert_eq!(f.stands_at([u, v, z - GRAIN * 0.5]).unwrap().0.of, stuff);
                assert!(f.stands_at([u, v, z + GRAIN * 0.5]).is_none(), "seed {seed}: air at the weathered top");
                assert!(gem_core::nav::sees(&f, (u, v, z + GRAIN), (u, v, z + GRAIN * 2.), false));
                assert!(!gem_core::nav::sees(&f, (u, v, z + GRAIN), (u, v, z - GRAIN), false));
                let survey = (z * CELLS as f32 - 0.5).ceil() as i32;
                let (u, v) = (x * CELLS + a, y * CELLS + b);
                assert_eq!(world.stands(u, v, survey - 1), Stands::Built(f.place));
                assert_eq!(world.stands(u, v, survey), Stands::Air(f.place));
                here_low = here_low.min(z);
                here_high = here_high.max(z);
            } }
            let volume = f.stands_in([x as f32, y as f32, here_low + GRAIN * 0.25],
                [x as f32 + 1., y as f32 + 1., here_high + GRAIN], true);
            assert!(volume.pieces.iter().all(|p| !p.id.ground()), "air between cap heights contains no backing rock");
            assert_eq!(volume.pieces.iter().map(|p| p.to[2]).fold(here_low, f32::max), here_high);
            low = low.min(here_low);
            high = high.max(here_high);
            let relief = if spot == Spot::Gate { 2. } else { 1.5 };
            within_tile += usize::from(here_high - here_low > relief * GRAIN);
        }
        if spot == Spot::Gate { assert!(high - low >= 0.5, "seed {seed}: the roof has a ridge"); }
        assert!(within_tile > 0, "seed {seed} {spot:?}: the roof has relief within a tile");
    }
}

#[test]
fn walking_down_the_gate_treads_enters_the_dungeon() {
    for seed in [0, 5, LAND] {
        let mut w = World::above(seed, Delver::ALL[0]);
        let x = START.0;
        w.lab_stand(x, YARD.1 as f32 + 0.5);
        let mut low = w.player.z;
        let mut found_steps = false;
        for _ in 0..240 {
            w.step(&Input { my: -1., ..Default::default() });
            if w.depth != 0 { break; }
            low = low.min(w.player.z);
            let f = &w.floor;
            let (x, y) = (w.player.x, w.player.y);
            if f.steps_in(f.idx(x, y)).is_some() {
                found_steps = true;
                let top = f.bare_at(x, y);
                assert_eq!(f.stands_at([x, y, top - 0.04]).unwrap().0.of, gem_matter::Stuff::Stone);
            }
        }
        assert!(found_steps && low <= YARD_H - 0.5, "seed {seed}: the approach has physical treads");
        assert_eq!(w.depth, 1, "seed {seed}: walking reaches the first floor");
        assert_eq!(w.ways.dives, 1);
    }
}

#[test]
fn the_seed_lays_out_the_fitting_arcade() {
    let survey = |seed| {
        let w = World::lab_land(seed);
        let f = &w.floor;
        let (x, y) = f.fitting_stand();
        let counter = f.fitting_counter();
        assert_ne!(counter, (x, y));
        let fitter = w.mobs.iter().find(|m| m.kind == MobKind::Outfitter).expect("a place for Marek");
        assert_eq!((fitter.x, fitter.y), (x, y));
        assert!(f.steps(f.start)[f.idx(x, y)] < u16::MAX, "seed {seed}: no way to Marek");
        assert!(!f.under_sky(counter.0, counter.1));
        let mut posts: Vec<_> = arcade_posts(f).into_iter().map(|i| {
            let t = &f.things[i];
            assert_eq!(f.ceil_at(t.x, t.y), f.ceil_at(x, y));
            f.idx(t.x, t.y)
        }).collect();
        posts.sort_unstable();
        assert_eq!(posts.len(), 4);
        (f.idx(counter.0, counter.1), posts)
    };
    let layouts: std::collections::BTreeSet<_> = (0..24).map(survey).collect();
    assert!(layouts.len() >= 8, "only {} layouts", layouts.len());
    assert_eq!(survey(LAND), survey(LAND));
}

#[test]
fn the_arcade_ridge_is_laid_above_a_level_soffit() {
    use gem_core::pieces::Kind;
    use gem_matter::GRAIN;

    for seed in [LAND, 5, 7] {
        let f = Floor::land(seed);
        let (x, y) = f.fitting_stand();
        let tile = id(&f, (x, y));
        let soffit = f.ceil[tile];
        let mut tops = std::collections::BTreeSet::new();
        for t in (0..f.tiles.len()).filter(|&t| f.room_at[t] == Spot::Yard as i16 && f.ceil[t] == soffit) {
            let (x, y) = (t as i32 % f.w, t as i32 / f.w);
            let [u, v] = [x as f32 + 0.5, y as f32 + 0.5];
            let top = f.over[t];
            tops.insert(((top - soffit) / GRAIN).round() as i32);
            assert!(soffit - f.ground[t] >= 2.4, "seed {seed}: the cap must leave the approach clear");
            let below = [u, v, top - GRAIN * 0.5];
            let above = [u, v, top + GRAIN * 0.5];
            let piece = f.stands_at(below).expect("a laid cap at its top").0;
            assert_eq!(piece.kind, Kind::Laid);
            assert_eq!(piece.to[2], top);
            assert!(f.stands_at(above).is_none());
            assert!(f.roof_pieces(x, y).iter().filter(|p| p.from[2] >= soffit).all(|p|
                p.from[0] >= u - 0.501 && p.to[0] <= u + 0.501 && p.from[1] >= v - 0.501 && p.to[1] <= v + 0.501));
        }
        assert_eq!(tops, [15, 19, 22, 24].into_iter().collect(), "seed {seed}");
    }
}

#[test]
fn the_arcade_roof_falls_when_its_posts_are_gone() {
    let mut w = World::lab_land(LAND);
    let at = w.floor.fitting_stand();
    let tile = id(&w.floor, at);
    let roof = w.floor.ceil[tile];
    let posts = arcade_posts(&w.floor);
    assert_eq!(posts.len(), 4);
    for _ in 0..180 { w.step(&Input::default()); }
    assert!(w.roof_shares(at.0, at.1).iter().all(|(_, share)| *share <= 1.));
    assert!(!w.floor.under_sky(at.0, at.1));
    let point = [at.0, at.1, roof + 0.04];
    let slab = w.floor.stands_at(point).expect("material under the roof surface").0;
    assert_eq!(slab.kind, gem_core::pieces::Kind::Laid);
    let crown = w.floor.over[tile];
    assert_eq!(w.floor.stands_at([at.0, at.1, crown - 0.02]).unwrap().0.id, slab.id);
    assert!(w.floor.stands_at([at.0, at.1, crown + 0.02]).is_none());
    assert!(w.floor.laid(START.0 as i32, START.1 as i32, true).is_none(), "the open yard has no roof");
    for i in posts { w.lab_give(i); }
    let mut fell = false;
    for _ in 0..900 {
        w.step(&Input::default());
        fell |= w.events.iter().any(|e| e.kind == Ev::RoofFall);
        w.events.clear();
    }
    assert!(fell && w.floor.under_sky(at.0, at.1), "the middle of the arcade hangs over empty air");
    assert_eq!(w.floor.roof_was(tile), roof);
    assert!(w.floor.stands_at([at.0, at.1, roof + 0.04]).is_none());
    let restored = World::save_unpack(&w.save_pack()).0.expect("collapsed arcade is saved");
    assert!(restored.floor.under_sky(at.0, at.1));
}

#[test]
fn the_generated_arcade_passes_load_before_the_shared_span_falls() {
    use gem_core::support::Load;

    let mut w = World::above(LAND, Delver::ALL[0]);
    (w.player.lives, w.player.max_lives) = (9, 9);
    let mut posts: Vec<_> = arcade_posts(&w.floor).into_iter()
        .map(|i| (w.floor.things[i].x, w.floor.things[i].y, i)).collect();
    posts.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    let [(west, north, first), (east, _, second), (_, south, back), (_, _, _)] =
        posts.try_into().expect("four corner posts in the generated fitting arcade");
    let span = (west + 1., north);
    let tile = id(&w.floor, span);
    let roof = w.floor.ceil[tile];
    let point = [span.0, span.1, roof + 0.04];
    let slab = w.floor.stands_at(point).expect("a laid slab between the two north posts").0;
    assert_eq!(slab.kind, gem_core::pieces::Kind::Laid);
    for x in west as i32..=east as i32 {
        assert!(w.floor.stands_at([x as f32 + 0.5, north, point[2]])
            .is_some_and(|(s, _)| s.kind == gem_core::pieces::Kind::Laid), "continuous span at {x}");
    }

    let cut = |w: &mut World, post: usize, dx: f32, aim: f32| {
        let t = &w.floor.things[post];
        let (x, y) = (t.x + dx, t.y);
        assert!(w.floor.tile(x, y).open() && w.floor.flags[w.floor.idx(x, y)] & SOLID == 0);
        w.lab_stand(x, y);
        let mut chipped = false;
        for k in 0..60 * 32 {
            w.step(&Input { aim: Some(aim), pitch: -0.4, attack: k % 60 == 0, ..Default::default() });
            chipped |= w.prop(post).is_some_and(|p| p.body.left < p.body.skin.len() as u32);
            if w.floor.things[post].gone { break; }
        }
        assert!(chipped && w.floor.things[post].gone, "live blade cuts through post {post}");
        assert_eq!(w.roof_on(post), 0.);
        let (x, y) = w.floor.start;
        w.lab_stand(x, y);
    };
    let check_span = |w: &World| {
        assert!(!w.building.fallen.contains(&tile));
        assert_eq!(w.floor.stands_at(point).map(|(s, _)| s.id), Some(slab.id));
    };
    let base = w.roof_on(second);
    assert!(w.roof_on(first) > 0. && base > 0.);
    cut(&mut w, first, 1.2, std::f32::consts::PI);
    for _ in 0..60 * 8 { w.step(&Input::default()); }
    check_span(&w);
    let asked = w.roof_on(second);
    assert!(asked > base + 0.05, "the second support takes load from the first: {base} to {asked}");
    assert!(!w.building.falls.iter().any(|f| f.load == Load::Bay(tile)));

    cut(&mut w, second, 1.2, std::f32::consts::PI);
    let warned = |w: &World| w.building.falls.iter().find(|f| f.load == Load::Bay(tile) && !f.loose).map(|f| f.at);
    for _ in 0..60 * 12 {
        if warned(&w).is_some() { break; }
        w.step(&Input::default());
    }
    let at = warned(&w).expect("the shared bay warns after its second post is cut");
    check_span(&w);
    let mut resumed = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!(warned(&resumed), Some(at));
    check_span(&resumed);
    assert!(resumed.floor.things[first].gone && resumed.floor.things[second].gone);
    for world in [&mut w, &mut resumed] {
        for _ in 0..60 * 12 { world.step(&Input::default()); }
        assert!(world.building.fallen.contains(&tile));
        assert!(world.floor.under_sky(span.0, span.1));
        assert!(world.floor.stands_at(point).is_none());
        assert_eq!(world.floor.roof_was(tile), roof);
        assert!(!world.floor.under_sky(span.0, south));
        assert!(world.roof_on(back) > 0.);
    }
    assert_eq!(resumed.building.fallen, w.building.fallen);
}

#[test]
fn the_village_and_tower_have_their_built_material() {
    for seed in [LAND, 7] {
        let w = World::above(seed, Delver::ALL[0]);
        let again = World::resume(&w.save_exact()).expect("the built yard can be saved");
        for (f, stage) in [(&w.floor, "fresh"), (&again.floor, "reloaded")] {
            let mut village = 0;
            let mut tower = 0;
            for i in (0..f.tiles.len()).filter(|i| f.tiles[*i] == Tile::Wall && f.soil[*i] == Soil::Built) {
                let (x, y) = (i as i32 % f.w, i as i32 / f.w);
                let high = f.ceil[i] - 0.25;
                let p = f.stands_at([x as f32 + 0.5, y as f32 + 0.5, high]).expect("solid wall near the crown").0;
                let s = gem_core::bond::stones(f, x, y).into_iter().find(|s| s.from.map(|v| v as f32 * gem_matter::GRAIN) == p.from && s.to.map(|v| v as f32 * gem_matter::GRAIN) == p.to).expect("wall is a laid block");
                let of = f.faced((s.y * f.w + s.x) as usize);
                assert!(!p.id.ground() && p.of == of, "{stage} wall {x} {y} of seed {seed} at {high} should be {of:?}: {p:?}");
                village += (p.of == gem_matter::Stuff::Wood && y > 60) as usize;
                tower += (high > 10.) as usize;
            }
            assert!(village > 10 && tower > 10, "{stage} seed {seed}: {village} timber walls and {tower} tall walls");
        }
    }
}

/// It is deep enough to walk under a bridge, both sides are level where one would rest, and from all of its floor one can walk out.
#[test]
fn nobody_who_falls_into_the_ravine_stays_there() {
    let mut crossings = std::collections::BTreeSet::new();
    for seed in gem_asked::seeds(64).chain([LAND, 1, 7, 189]) {
        let cut = ravine::Cut::new(seed);
        crossings.insert((cut.run[2].0 as i32, cut.run[2].1 as i32));
        passes(seed, &cut);
    }
    assert!(crossings.len() > 1, "all bridges at {crossings:?}");
}

fn passes(seed: u32, cut: &ravine::Cut) {
    use gem_core::heights::Go;
    let f = Floor::land(seed);
    let w = f.w as usize;
    let deep: Vec<usize> = (0..f.tiles.len()).filter(|&i| f.tiles[i].open() && cut.floor((i % w) as i32, (i / w) as i32).is_some()).collect();
    let mut seen = vec![false; f.tiles.len()];
    let (x, y) = cut.run[4];
    let meadow = id(&f, (x, y + 3.));
    let outside = walked(&f, &[STATUE]);
    assert!(outside[meadow] < u16::MAX, "seed {seed}: blocked mouth at {x},{y}");
    let mut to = vec![meadow];
    while let Some(i) = to.pop() {
        if std::mem::replace(&mut seen[i], true) { continue; }
        for j in [i + 1, i - 1, i + w, i - w] { if f.tiles[j].open() && f.flags[j] & SOLID == 0 && (f.ground[j] - f.ground[i]).abs() <= SLOPE + 0.002 && f.feet(j, i) == Go::Walk { to.push(j); } }
    }
    for &i in &deep { assert!(seen[i] || f.flags[i] & SOLID != 0, "no way out of {},{}", i % w, i / w); }
    assert!(deep.len() > 40 && !f.decks.is_empty() && f.unborne().is_empty(), "seed {seed}: unsupported crossing");
    let ((_, top, _, bottom), high) = (cut.heads(), cut.high);
    for y in top as i32..bottom as i32 {
        let floor: Vec<i32> = (0..f.w).filter(|&x| cut.floor(x, y).is_some()).collect();
        let from = (y * f.w + floor[0] - 1) as usize;
        let to = (y * f.w + floor[floor.len() - 1] + 1) as usize;
        assert!(outside[from] < u16::MAX && outside[to] < u16::MAX, "seed {seed}: blocked approach");
        let mut last = from;
        for i in from + 1..=to {
            let at = if i == to { i } else { f.tiles.len() + f.deck_over(i).expect("a board over the cut") };
            assert!(f.feet(last, at) == Go::Walk && f.feet(at, last) == Go::Walk, "seed {seed}: no crossing at {},{y}, {} vs {high}", i % w, f.ground[i]);
            last = at;
        }
        for x in [floor[0] - 1, floor[floor.len() - 1] + 1] { assert!((f.ground[id(&f, (x as f32, y as f32))] - high).abs() < 0.35, "{x},{y} is no place for a bridge: {}", f.ground[id(&f, (x as f32, y as f32))]); }
        for x in floor { assert!(high - f.ground[id(&f, (x as f32, y as f32))] > 2.45, "too low under a bridge at {x},{y}"); }
    }
}

/// Off its rim one falls and is hurt no more than by a storey; up its side nobody gets; along its floor one walks out.
#[test]
fn off_the_rim_is_a_fall_and_the_way_out_is_on_foot() {
    let go = |w: &mut World, to: (f32, f32), secs: f32| for _ in 0..(secs / DT) as i32 {
        let (dx, dy) = (to.0 - w.player.x, to.1 - w.player.y);
        if dx.hypot(dy) < 0.3 { break; }
        let a = dy.atan2(dx);
        w.step(&Input { mx: a.cos(), my: a.sin(), aim: Some(a), ..Default::default() });
    };
    let mut w = above();
    w.mobs.clear();
    let lives = w.player.lives;
    let cut = ravine::Cut::new(w.seed);
    let (x, cross) = cut.run[2];
    let y = cross + 1.;
    let deep = |w: &World| cut.floor(w.player.x.floor() as i32, w.player.y.floor() as i32).is_some();
    stand(&mut w, (x - 3., cross), (x + 3., cross));
    for _ in 0..30 { w.step(&Input::default()); }
    go(&mut w, (x + 3., cross), 4.);
    assert!(w.player.x > x + 2. && w.player.z > cut.high - 0.6, "fell off the bridge at {},{}", w.player.x, w.player.y);
    stand(&mut w, (x - 3., y), (x, y));
    for _ in 0..30 { w.step(&Input::default()); }
    let rim = w.player.z;
    let mut air = 0.;
    for _ in 0..(3. / DT) as i32 {
        w.step(&Input { mx: 1., aim: Some(0.), ..Default::default() });
        if w.player.z > w.floor.ground_at(w.player.x, w.player.y) + 0.1 { air += DT; }
        if deep(&w) && air > 0. && w.player.vz == 0. { break; }
    }
    println!("from {rim} to {} in {air} s, {} of {lives} lives left", w.player.z, w.player.lives);
    assert!(deep(&w) && air > 0.3 && rim - w.player.z > 2.2, "no fall: {} at {},{}", w.player.z, w.player.x, w.player.y);
    assert_eq!(w.player.lives, lives);
    for x in [x - 5., x + 5.] { go(&mut w, (x, y), 2.5); assert!(deep(&w), "climbed out at {},{}", w.player.x, w.player.y); }
    let end = cut.run[4];
    for to in [(x, y), cut.run[3], end, (end.0, end.1 + 3.)] { go(&mut w, to, 6.); }
    assert!(!deep(&w) && w.player.y > end.1 + 2., "still in there, at {},{}", w.player.x, w.player.y);
}

#[test]
fn the_yard_is_shut_and_has_three_ways_out() {
    let f = Floor::land(LAND);
    let out = (40.5, 50.5);
    let shut = walked(&f, &[]);
    assert_eq!(shut[id(&f, out)], u16::MAX);
    assert!(shut[id(&f, WAYS[0])] < 20, "the way down is {} steps off", shut[id(&f, WAYS[0])]);
    for way in [stones()[..1].to_vec(), vec![STACKED[0]], vec![STATUE]] {
        let d = walked(&f, &way);
        for r in &f.rooms { assert!((0..f.tiles.len()).any(|i| f.room_at[i] == r.id as i16 && d[i] < u16::MAX), "{way:?} does not lead to {}", r.name); }
        let lost = (0..f.tiles.len()).filter(|&i| f.tiles[i].open() && f.flags[i] & SOLID == 0 && d[i] == u16::MAX).count();
        let all = d.iter().filter(|d| **d < u16::MAX).count();
        assert!(all > 4000 && lost * 100 < all, "{lost} tiles cannot be got to, of {all}");
        println!("{way:?}: {all} tiles; to the second way down {} steps; furthest {}", d[id(&f, ways(f.seed)[1])], d.iter().filter(|d| **d < u16::MAX).max().unwrap());
    }
}

#[test]
fn the_open_yard_routes_stay_clear_as_the_walls_weather() {
    use gem_core::{bond::{TILE, Yard}, heights::Go};
    use gem_matter::GRAIN;

    for seed in [0, 5, LAND] {
        let w = World::above_with(seed, Delver::ALL[0], 7);
        let loaded = World::resume(&w.save_exact()).expect("the open yard can be reloaded");
        assert_eq!(loaded.save_differs(&w), None, "seed {seed}: the opened yard resumes exactly");

        for w in [&w, &loaded] {
            let f = &w.floor;
            let steps = f.steps(f.start);
            assert_eq!(w.ways.open, 7, "seed {seed}: all three yard openings are kept");
            for at in ways(seed) {
                assert!(steps[id(f, at)] < u16::MAX, "seed {seed}: no route to {at:?}");
            }

            let mut yard = Yard::new(f);
            for (x, y) in CRACKED {
                let i = (y * f.w + x) as usize;
                assert_eq!((f.tiles[i], f.flags[i] & (SOLID | OPAQUE), f.built_in(x, y)), (Tile::Floor, 0, None), "seed {seed}: the gap at {x},{y}");
                assert!(steps[i] < u16::MAX, "seed {seed}: no access to the gap at {x},{y}");
                assert_eq!((f.feet(i + 1, i), f.feet(i, i - 1)), (Go::Walk, Go::Walk), "seed {seed}: cannot walk through {x},{y}");
                assert!(nav::clear(f, x as f32 + 1.5, y as f32 + 0.5, x as f32 - 0.5, y as f32 + 0.5, true),
                    "seed {seed}: masonry across the line through {x},{y}");

                let (from, to) = ([x as f32, y as f32, YARD_H + GRAIN], [x as f32 + 1., y as f32 + 1., HIGHEST]);
                let standing = f.stands_in(from, to, false);
                assert!(standing.pieces.is_empty(), "seed {seed}: standing masonry at {x},{y}: {:?}", standing.pieces);
                let overlaps = |lo: [i32; 3], hi: [i32; 3]| {
                    let tile = [x * TILE, y * TILE];
                    hi[2] as f32 * GRAIN > from[2] && (0..2).all(|k| lo[k] < tile[k] + TILE && hi[k] > tile[k])
                };
                for (dx, dy) in [(-1, 0), (0, -1), (0, 0), (0, 1), (1, 0)] {
                    for stone in yard.reach(x + dx, y + dy) {
                        assert!(!overlaps(stone.from, stone.to), "seed {seed}: a laid block reaches into {x},{y}: {stone:?}");
                    }
                }
                for wall in &f.walls.of { for block in wall.blocks.iter().filter(|b| b.there) {
                    assert!(!overlaps(block.from.map(i32::from), block.to.map(i32::from)),
                        "seed {seed}: weathered wall at {},{} reaches into {x},{y}", wall.x, wall.y);
                } }
            }
        }
    }
}

fn above() -> World { let mut w = World::above(7, Delver::ALL[0]); w.events.clear(); w }
fn stand(w: &mut World, at: (f32, f32), to: (f32, f32)) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (at.0, at.1, at.0, at.1); p.face = (to.1 - at.1).atan2(to.0 - at.0); }

/// Towards it from where they stand now: what falls may have pushed them aside.
fn facing(w: &World, to: (f32, f32)) -> Option<f32> { Some((to.1 - w.player.y).atan2(to.0 - w.player.x)) }

#[test]
fn the_hollow_behind_the_fall_is_dry_and_can_be_walked_to() {
    let f = Floor::land(LAND);
    let d = walked(&f, &[STATUE]);
    let river = gem_core::stream::course(&f, &f.springs[0], &vec![0.; f.tiles.len()]);
    let stands = river.iter().filter(|r| r.pool && !r.top).map(|r| r.z).fold(f32::MIN, f32::max);
    for y in 13..=14 { for x in 73..=80 {
        let i = id(&f, (x as f32 + 0.5, y as f32 + 0.5));
        assert!(country::behind(x, y) && f.ceil[i] < SKY && f.over[i] > f.ceil[i], "no roof at {x},{y}");
        assert!(d[i] < u16::MAX, "no way to {x},{y}");
        assert!((f.ground[i] - country::BEHIND_H).abs() < 0.2 && f.ground[i] > stands + 0.1, "{} at {x},{y}, the water stands at {stands}", f.ground[i]);
    } }
    // The stream's bed goes nowhere uphill.
    let n = 200; let mut last = f32::MAX;
    for k in 0..=n {
        let t = k as f32 / n as f32 * 3.; let i = (t as usize).min(2); let path = country::stream(f.seed); let (a, b) = (path[i + 2], path[i + 3]);
        let g = f.ground[id(&f, (a.0 + (b.0 - a.0) * (t - i as f32), a.1 + (b.1 - a.1) * (t - i as f32)))];
        if k > 75 { assert!(g <= last + 0.05, "uphill at {k}: {last} to {g}"); }
        last = last.min(g).max(if k <= 75 { g } else { f32::MIN });
    }
}

#[test]
fn a_run_is_begun_in_a_few_strides() {
    let mut w = above();
    for k in 0..240 {
        w.step(&Input { my: -1., aim: Some(-std::f32::consts::FRAC_PI_2), use_: k % 6 == 0 && w.prompt.as_ref().is_some_and(|p| p.ok), ..Default::default() });
        if w.depth == 1 { println!("down in {:.1} s", k as f32 * DT); return; }
    }
    panic!("still above at {},{}: {:?}", w.player.x, w.player.y, w.prompt);
}

/// Looks up and down a crate close by, once in two seconds. A cut above it leaves it whole, and one that goes where the last went
/// meets nothing.
fn down_a_crate(k: i32) -> f32 { -0.9 + 0.4 * (1f32 - (k % 120) as f32 / 60.).abs() }

/// What anybody has from the first minute is enough: a blade, and patience. What breaks differs from seed to seed, and so does
/// what is left lying in the gap.
#[test]
fn a_blade_opens_each_way_out() {
    let ways = [((48.5, 49.5), stones()[0], (45.5, 49.5)), ((60.5, 56.4), STACKED[0], (60.5, 59.5)), ((63.4, 52.5), STATUE, (66.5, 52.5))];
    let mut stuck = vec![];
    for (from, at, beyond) in ways {
        let mut took = vec![];
        for seed in gem_asked::among(1..41) {
            let mut w = World::above(seed, Delver::ALL[0]);
            w.events.clear();
            stand(&mut w, from, at);
            let way = w.player.face;
            let i = w.floor.idx(at.0, at.1);
            let mut k = 0;
            while w.floor.flags[i] & SOLID != 0 && k < 60 * 60 { let (aim, pitch) = (facing(&w, at), if at == STACKED[0] { down_a_crate(k) } else { -0.25 }); w.step(&Input { attack: k % 10 == 0, aim, pitch, ..Default::default() }); w.events.clear(); k += 1; }
            if k == 60 * 60 { stuck.push(format!("seed {seed}: {at:?} holds")); continue; }
            took.push(k as f32 * DT);
            let off = |w: &World| (w.player.x - beyond.0).hypot(w.player.y - beyond.1);
            // Six seconds: a stump has to be leaned on before it gives, and the slowest took 4.4.
            // Straight on, and back to the middle of the gap when something pushes them out of it, as anybody would.
            let (c, n) = (way.cos(), way.sin());
            for _ in 0..360 {
                let aside = ((at.1 - w.player.y) * c - (at.0 - w.player.x) * n).clamp(-0.5, 0.5);
                w.step(&Input { mx: c - n * aside, my: n + c * aside, aim: Some(way), ..Default::default() });
                w.events.clear();
                if off(&w) < 0.8 { break; }
            }
            if off(&w) >= 1.5 { stuck.push(format!("seed {seed}: {at:?} is open, but stuck at {:.2},{:.2}", w.player.x, w.player.y)); }
        }
        took.sort_by(f32::total_cmp);
        println!("{at:?} opens after {:?} to {:?} s, on {} of 40 seeds", took.first(), took.last(), took.len());
    }
    assert!(stuck.is_empty(), "{} of 120:\n{}", stuck.len(), stuck.join("\n"));
}

#[test]
fn nothing_hurries_or_hunts_up_here() {
    let mut w = above();
    for _ in 0..60 * 120 { w.step(&Input::default()); }
    assert!(w.heat == 0. && w.alarm == 0. && w.toll == 0 && w.phase == Phase::Play && w.stats.lives_lost == 0);
    assert!(!w.mobs.iter().any(|m| matches!(m.kind, MobKind::Warden | MobKind::Harrier | MobKind::Cutpurse | MobKind::Reaper)));
    let again = World::resume(w.checkpoint()).expect("a save from up here loads");
    assert!(again.is_above());
    assert!(w.floor.under_sky(START.0, START.1) && !w.floor.under_sky(WAYS[0].0, WAYS[0].1) && !World::new(3, Delver::ALL[0]).floor.under_sky(20., 20.));
}

/// Goes by a stair, as somebody standing at it would.
fn take(w: &mut World, k: usize) {
    let t = w.floor.things[k].clone();
    let o = t.out();
    stand(w, (t.x + o.0 * 1.2, t.y + o.1 * 1.2), (t.x, t.y));
    let depth = w.depth;
    for n in 0..240 { w.step(&Input { aim: Some(w.player.face), use_: n % 6 == 3, ..Default::default() }); if w.depth != depth { return; } }
    panic!("the stair at {},{} on {depth} of {} does nothing: {:?}, {:?}", t.x, t.y, w.seed, w.prompt, w.player.act);
}
fn stair(w: &World, n: i32) -> usize { w.floor.things.iter().position(|t| t.kind == ThingKind::Stairs && t.n == n).unwrap_or_else(|| panic!("no stair {n} on {} of {}", w.depth, w.seed)) }

/// Down each way and up it again: it comes out where it went in, and there is a way to the toll from wherever it comes in.
#[test]
fn each_way_goes_both_ways() {
    use gem_core::ways::{DEEP, UP};
    let mut near = vec![];
    for seed in gem_asked::among(1..61) { for by in 0..WAYS.len() {
        let mut w = World::above(seed, Delver::ALL[0]);
        let k = stair(&w, by as i32);
        take(&mut w, k);
        assert_eq!(w.depth, DEEP[by]);
        let f = &w.floor;
        let steps = f.steps(w.floor.start);
        assert!(steps[id(f, f.exit)] < u16::MAX, "seed {seed} way {by}: no way on");
        if by > 0 {
            assert_ne!(f.rooms[f.room_of(f.start.0, f.start.1) as usize].kind, RoomKind::Start);
            let off = |m: &Mob| (m.x - f.start.0).hypot(m.y - f.start.1);
            if let Some(m) = w.mobs.iter().find(|m| m.fightable() && off(m) < 5.) { panic!("seed {seed} way {by}: a {:?} waits {:.1} from the stair", m.kind, off(m)); }
            near.extend(w.mobs.iter().filter(|m| m.kind == MobKind::Warden).map(|m| off(m) as i32));
        }
        let again = World::resume(w.checkpoint()).expect("loads");
        assert_eq!((again.floor.start, again.ways, again.floor.things.len()), (w.floor.start, w.ways, w.floor.things.len()));
        let k = stair(&w, UP + by as i32);
        w.player.gems = 3;
        take(&mut w, k);
        assert!(w.is_above() && (w.player.x - ways(seed)[by].0).hypot(w.player.y - ways(seed)[by].1) < 0.5 && w.phase == Phase::Descend);
        // A second time is another dungeon, with what one starts with.
        let k = stair(&w, 0);
        for _ in 0..240 { w.step(&Input::default()); }
        take(&mut w, k);
        assert!(w.seed != seed && w.player.gems == Delver::ALL[0].info().gems && w.ways.dives == 2);
    } }
    near.sort();
    println!("tiles from the back stair to the Warden: {near:?}");
    if gem_asked::all("how many there are of all the seeds") { assert!(near[0] >= 12, "it is waiting at the back door: {near:?}"); }
}

/// What was opened stays open, through a dive and through a save.
#[test]
fn an_opened_wall_stays_open() {
    let mut w = above();
    stand(&mut w, (60.5, 56.4), STACKED[0]);
    let aim = Some(w.player.face);
    for k in 0..240 { w.step(&Input { attack: k % 10 == 0, aim, pitch: down_a_crate(k), ..Default::default() }); }
    let k = stair(&w, 1);
    take(&mut w, k);
    let mut w = World::resume(w.checkpoint()).unwrap();
    let k = stair(&w, gem_core::ways::UP + 1);
    take(&mut w, k);
    let d = w.floor.steps(START);
    assert!(d[id(&w.floor, ways(w.floor.seed)[1])] < u16::MAX, "the crates are back: {:?}", w.ways);
}

/// A floor of a run that did not begin above is just what it was.
#[test]
fn no_stair_goes_up_where_there_is_no_above() {
    let w = World::new(5, Delver::ALL[0]);
    assert_eq!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Stairs).count(), 1);
    assert!(!w.checkpoint().contains("ways="));
}

#[test]
fn a_picture_of_it() {
    let f = Floor::land(LAND);
    for y in 0..f.h { println!("{}", (0..f.w).map(|x| { let i = (y * f.w + x) as usize; match f.tiles[i] { Tile::Void => ' ', Tile::Wall if f.soil[i] == Soil::Rock => '^', Tile::Wall => '#', Tile::Water => if f.flags[i] & SOLID != 0 { '=' } else { '~' }, _ if f.flags[i] & SOLID != 0 => 'o', _ if f.soil[i] == Soil::Path => ',', _ if f.ceil[i] < SKY => ':', _ => ['y', 'g', '.', 'w', 'f', 'l', 'v', 'm', 'c', 's', 'a'][f.room_at[i] as usize] } }).collect::<String>()); }
}

/// Whatever the statue breaks into, the way it stood in can be gone through.
#[test]
fn what_is_left_of_the_statue_is_not_in_the_way() {
    for seed in gem_asked::among(1..41) {
        let mut w = World::above(seed, Delver::ALL[0]);
        stand(&mut w, (63.4, 52.5), STATUE);
        let (aim, at) = (Some(w.player.face), w.floor.idx(STATUE.0, STATUE.1));
        for k in 0..60 * 120 { if w.floor.flags[at] & SOLID == 0 { break; } let aim = facing(&w, STATUE); w.step(&Input { attack: k % 10 == 0, aim, pitch: -0.25, ..Default::default() }); }
        // Whoever walks there keeps to the middle: the gap is hardly wider than they are.
        for _ in 0..60 * 6 { if w.player.x > 65.5 { break; } w.step(&Input { mx: 1., my: (STATUE.1 - w.player.y).clamp(-0.5, 0.5), aim, ..Default::default() }); }
        assert!(w.player.x > 65.5, "seed {seed}: stuck at {},{}", w.player.x, w.player.y);
    }
}

/// A lit bomb, a scream of iron: down there the Warden would have the scent. Up here there is no Warden to have it.
#[test]
fn no_noise_rouses_anything_above_ground() {
    let mut w = above();
    w.player.items = vec![Item::Dread, Item::Rattle];
    for place in 0..2 {
        assert!(w.use_item(place).is_empty());
        for _ in 0..tuning::item_use::DRINK.1 { w.step(&Input::default()); }
    }
    assert!(w.player.items.is_empty() && w.alarm == 0., "{}", w.alarm);
    assert!(!w.notice.contains("Warden has your scent"), "{}", w.notice);
}

/// Lanterns stand beside the road, throw their light on it, and burn at night only: somebody comes and sees to them.
#[test]
fn a_lantern_stands_by_the_road_and_burns_at_night() {
    let mut w = World::lab_land(5);
    let posts: Vec<usize> = (0..w.floor.things.len()).filter(|&i| w.floor.things[i].kind == ThingKind::Lamppost).collect();
    assert_eq!(posts.len(), 2);
    for &i in &posts { let t = &w.floor.things[i]; assert!(w.floor.soil_at(t.x, t.y) != Soil::Path && w.floor.soil_at(t.x + t.face.cos(), t.y + t.face.sin()) == Soil::Path); }
    // South of the walled garden (y 59 to 67), so that whoever lights them can reach them.
    for &i in &posts { let t = &w.floor.things[i]; assert!(t.y >= 68., "{} {}", t.x, t.y); }
    let at = |hour: f32| gem_core::sky::Weather { hour, cloud: 0., rain: 0., snow: 0., mist: 0., wind: 0., warm: 10. };
    let (x, y) = (w.floor.things[posts[0]].x, w.floor.things[posts[0]].y);
    // Not looking his way: who is looked at stops and looks back.
    (w.player.x, w.player.y, w.player.face) = (x + 3., y, std::f32::consts::FRAC_PI_2);
    let shines = |w: &World| w.lights.iter().any(|l| l.kind == LightKind::Glass);
    w.sky.fix(Some(at(19.)));
    let until = |w: &mut World, on: bool| for _ in 0..60 * 90 { if posts.iter().all(|&i| w.floor.things[i].on == on) { break; } w.step(&Input::default()); };
    until(&mut w, true);
    w.step(&Input::default());
    assert!(posts.iter().all(|&i| w.floor.things[i].on) && shines(&w));
    w.sky.fix(Some(at(12.)));
    until(&mut w, false);
    w.step(&Input::default());
    assert!(posts.iter().all(|&i| !w.floor.things[i].on) && !shines(&w));
}

/// Stair and biome access is a property of the generator, including the extreme seed values.
#[test]
fn the_country_is_born_from_its_seed() {
    let reference = Floor::land(LAND);
    let mut mouth_rows = std::collections::BTreeSet::new();
    let places = |f: &Floor, what: &dyn Fn(usize) -> bool| (0..f.tiles.len()).filter(|&i| what(i)).collect::<Vec<_>>();
    for seed in gem_asked::seeds(180).map(|k| k.wrapping_mul(0x9e37_79b9)).chain([0, 7, u32::MAX]) {
        let f = Floor::land(seed);
        let d = walked(&f, &STACKED);
        let mouth = cave_mouth(seed);
        mouth_rows.insert(mouth.1.floor() as i32);
        assert!(f.under_sky(mouth.0, mouth.1) && d[id(&f, mouth)] < u16::MAX, "seed {seed}: the cave mouth has no open approach at {mouth:?}");
        let mut heights = std::collections::BTreeSet::new();
        for i in places(&f, &|i| f.room_at[i] == Spot::Cave as i16) {
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            let roof = f.ceil[i];
            assert!(roof - f.ground[i] >= 2.1 && f.over[i] - roof >= 1.3, "seed {seed}: cave clearance or cover at {x},{y}");
            heights.insert((roof * 16.).round() as i32);
            let rock = f.stands_at([x, y, roof + 0.1]).expect("the cave has a physical rock cap").0;
            assert_eq!(rock.of, f.rock_at(x, y, roof + 0.1));
        }
        assert!(heights.len() > 2, "seed {seed}: the cave repeats stock roof heights: {heights:?}");
        for p in ways(seed) { assert_ne!(d[id(&f, p)], u16::MAX, "seed {seed}: no way to {p:?}"); }
        for r in &f.rooms { assert!((0..d.len()).any(|i| f.room_at[i] == r.id as i16 && d[i] < u16::MAX), "seed {seed}: no way to {}", r.name); }
        assert_eq!(f.things.iter().filter(|t| t.kind == ThingKind::Lamppost).count(), 2, "seed {seed}");
        for tile in [Tile::Void, Tile::Wall, Tile::Water] {
            assert_ne!(places(&f, &|i| f.tiles[i] == tile), places(&reference, &|i| reference.tiles[i] == tile), "seed {seed}: same {tile:?}");
        }
        assert_ne!(places(&f, &|i| f.soil[i] == Soil::Path), places(&reference, &|i| reference.soil[i] == Soil::Path), "seed {seed}: same roads");
        assert_ne!(places(&f, &|i| f.room_at[i] == Spot::Cave as i16), places(&reference, &|i| reference.room_at[i] == Spot::Cave as i16), "seed {seed}: same cave");
    }
    assert!(mouth_rows.len() > 1, "the surveyed cave mouths all end at the same row");
}

/// The dungeon changes between dives, but home and all the ways back to it keep their seed.
#[test]
fn returning_and_reloading_find_the_same_country() {
    let mut w = above();
    let first = w.floor.clone();
    for _ in 0..2 {
        w.lab_under();
        w = World::resume(w.checkpoint()).unwrap();
        w.lab_up();
        assert_eq!(w.floor.seed, first.seed);
        assert_eq!(w.floor.tiles, first.tiles);
        assert_eq!(w.floor.soil, first.soil);
        assert_eq!(w.floor.ground, first.ground);
    }
    assert_ne!(w.seed, first.seed);
}

#[test]
fn the_stream_and_the_trade_route_reach_their_destinations() {
    let mut broken = vec![];
    for seed in gem_asked::seeds(240).chain([0, 6, 7, 24, LAND, 69, 124, 140, u32::MAX]) {
        let w = World::above(seed, Delver::ALL[0]);
        let f = &w.floor;
        if w.streams.arrives(f) <= 0.1 {
            let ends: Vec<_> = w.streams.reaches.iter().filter(|r| r.to.is_none()).map(|r| (r.at as i32 % W, r.at as i32 / W, r.z)).collect();
            broken.push(format!("seed {seed}: no water reaches the lake, ends {ends:?}, {} reaches", w.streams.reaches.len()));
        }
        for p in &folk::PEOPLE {
            let path = f.steps(p.day[0].at);
            for t in p.day {
                let i = id(f, t.at);
                if !f.tiles[i].open() || f.flags[i] & SOLID != 0 || path[i] == u16::MAX { broken.push(format!("seed {seed}: {} cannot get to {:?}", p.name, t.at)); }
            }
        }
        let sill = house::WINDOW.1 as f32 + 0.5;
        let fire = house::HEARTH;
        if !nav::clear(f, 75.5, sill, fire.0, fire.1, false) { broken.push(format!("seed {seed}: no sight of the fire, street, sill and hearth at {:?}", (75..=81).map(|x| f.ground_at(x as f32 + 0.5, sill)).collect::<Vec<_>>())); }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

/// Where the river crosses the shelf it cuts a different channel in each hill.
/// Follow the water itself to the lake, and take the dry route behind its curtain.
#[test]
fn the_river_cuts_its_own_lip_above_the_hollow() {
    let (left, north, width, length) = country::SHELF;
    let edge = north + length - 1;
    let mut profiles = std::collections::BTreeSet::new();
    let mut divisions = std::collections::BTreeSet::new();
    for seed in gem_asked::seeds(64) {
        let w = World::lab_land(seed);
        let f = &w.floor;
        let steps = walked(f, &[STATUE]);
        let mut profile = vec![];
        for x in left..left + width {
            let at = (x as f32 + 0.5, edge as f32 + 0.5);
            let i = id(f, at);
            let top = if country::behind(x, edge) {
                assert!(steps[i] < u16::MAX && w.stream_deep(at.0, at.1) == 0., "seed {seed}: no dry route to {x}");
                f.over[i]
            } else { f.ceil[i] };
            assert_eq!(top, country::height(seed, x, edge, 0., 0.));
            profile.push((top * 100.).round() as i32);
        }
        let mut sheet: Vec<_> = w.streams.falls.iter().filter(|l| l.drop() > 12.).map(|l| l.x as i32).collect();
        sheet.sort_unstable();
        let gaps: Vec<_> = sheet.windows(2).filter(|p| p[1] > p[0] + 1).collect();
        assert!(sheet.len() >= 8 && gaps.len() == 1 && gaps[0][1] == gaps[0][0] + 2, "seed {seed}: {sheet:?}");
        assert!(w.streams.arrives(f) > 0.1, "seed {seed}: no water reaches the lake");
        assert!(profiles.insert(profile), "seed {seed}: the same lip again");
        divisions.insert(gaps[0][0] + 1);
    }
    assert!(divisions.len() > 1, "every river split at {divisions:?}");
}

/// A visitor who cleared the south way on an earlier dive still has a crate beside it.
#[test]
fn the_crates_pay_for_the_road_even_after_the_gap_is_open() {
    use gem_matter::Stuff;
    for (open, at) in [(0, STACKED[0]), (2, (59.5, 56.5))] {
        let mut w = World::above_with(7, Delver::ALL[0], open);
        assert!(w.floor.things.iter().any(|t| t.kind == ThingKind::Crate && !t.gone && (t.x, t.y) == at));
        w.lab_stand(at.0, at.1 - 1.1);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);
        assert!(w.lamp_for_signs().is_none());
        for k in 0..420 {
            let aim = facing(&w, at);
            w.step(&Input { attack: k < 240 && k % 60 == 0, aim, pitch: -0.5, ..Default::default() });
            w.events.clear();
            if w.player.craft.store.of(Stuff::Wood) >= tuning::road::WOOD { break; }
        }
        let wood = w.player.craft.store.of(Stuff::Wood);
        println!("seed 7, gap {open}, {wood} grains credited at {:.2} s", w.time);
        assert!(wood >= tuning::road::WOOD, "seed 7, gap {open}, crate at {at:?} gave {wood} wood");

        // A crate can pay for signs before it has opened a walk through the wall.
        if open == 0 {
            let crate_id = w.floor.things.iter().find(|t| t.kind == ThingKind::Crate && (t.x, t.y) == at).unwrap().id;
            for k in 0..16 * 60 {
                if w.floor.things[crate_id].gone { break; }
                w.step(&Input { attack: k % 60 == 0, aim: facing(&w, at), pitch: -0.5, ..Default::default() });
                w.events.clear();
            }
            assert!(w.floor.things[crate_id].gone, "the starter blade clears the gap");
        }
        let lamp = w.lamp_for_signs().expect("the timber points out a place to pay");
        let (lamp, (dx, dy)) = ((lamp.x, lamp.y), lamp.out());
        let approach = (lamp.0 + dx, lamp.1 + dy);
        let blocks = w.floor.flags.iter().map(|f| f & SOLID != 0).collect::<Vec<_>>();
        let mut path = nav::Field::new(&w.floor);
        path.flood(approach.0, approach.1, &blocks, nav::FAR - 1);
        assert_ne!(path.at(w.player.x, w.player.y), nav::FAR, "no walk to {lamp:?} with gap {open}");
        let clock = w.time;
        for _ in 0..(35. / DT) as usize {
            let p = &w.player;
            if (p.x - approach.0).hypot(p.y - approach.1) < 0.3 { break; }
            let place = w.floor.place(p.x, p.y, p.z);
            let to = path.step_from(place, false).map_or(approach, |(at, _)| at);
            let aim = (to.1 - p.y).atan2(to.0 - p.x);
            w.step(&Input { mx: aim.cos(), my: aim.sin(), aim: Some(aim), ..Default::default() });
            w.events.clear();
        }
        let aim = facing(&w, lamp);
        w.step(&Input { aim, ..Default::default() });
        assert_eq!(w.prompt.as_ref().map(|p| (p.x, p.y, p.ok)), Some((lamp.0, lamp.1, true)),
            "gap {open}: at {:.2},{:.2}, aimed at {lamp:?}: {:?}", w.player.x, w.player.y, w.prompt);
        println!("gap {open}: walked {:.1} seconds to the marked lamp at {lamp:?}", w.time - clock);
        let wood = w.player.craft.store.of(Stuff::Wood);
        w.step(&Input { aim, use_: true, ..Default::default() });
        assert!(w.home.road && w.lamp_for_signs().is_none());
        let saved = World::resume(&w.save_exact()).unwrap();
        assert!(saved.home.road);
        assert_eq!(saved.player.craft.store.of(Stuff::Wood), wood - tuning::road::WOOD);
        let mut trip = saved;
        let way = if open == 0 { 1 } else { 2 };
        let down = stair(&trip, way);
        take(&mut trip, down);
        assert!(trip.home.road && trip.depth == gem_core::ways::DEEP[way as usize]);
        let up = stair(&trip, gem_core::ways::UP + way);
        take(&mut trip, up);
        assert!(trip.is_above() && trip.home.road);
        trip.finish_ahead();
        w.finish_ahead();
        w.audit().unwrap();
    }
}

fn by_the_lamp(w: &mut World, post: usize) {
    let t = w.floor.things.iter().filter(|t| t.kind == ThingKind::Lamppost).nth(post).unwrap();
    let (x, y, (dx, dy)) = (t.x, t.y, t.out());
    stand(w, (x + dx, y + dy), (x, y));
    w.step(&Input { aim: Some(w.player.face), ..Default::default() });
}

#[test]
fn either_lamp_marks_the_road_once_and_only_for_wood() {
    use gem_matter::Stuff;
    let cost = tuning::road::WOOD;
    for first in 0..2 {
        let mut w = World::above(7, Delver::ALL[0]);
        let gems = w.player.gems;
        w.lab_store(Stuff::Wood, cost - 1);
        by_the_lamp(&mut w, first);
        let p = w.prompt.as_ref().unwrap();
        assert!(!p.ok && p.text.contains(&format!("{}/{cost}", cost - 1)), "{}", p.text);
        let press = |w: &mut World| w.step(&Input { aim: Some(w.player.face), use_: true, ..Default::default() });
        press(&mut w);
        assert!(!w.home.road && w.player.craft.store.of(Stuff::Wood) == cost - 1);
        w.lab_store(Stuff::Wood, 1);
        by_the_lamp(&mut w, first);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains(&format!("{cost} wood"))));
        press(&mut w);
        assert!(w.home.road);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);
        w.lab_store(Stuff::Wood, cost);
        by_the_lamp(&mut w, 1 - first);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains("shutter")));
        press(&mut w);
        assert_eq!(w.player.craft.store.of(Stuff::Wood), cost);
        assert_eq!(w.player.gems, gems);
        // The road is close enough to the stair to start a floor. Join that work before the test exits.
        w.finish_ahead();
        w.audit().unwrap();
    }
}

#[test]
fn the_road_shutter_turns_the_light_and_bram_can_still_tend_it() {
    use gem_matter::{Figure, Stuff, ROAD_HOOD, ROAD_WICK, plan};
    use gem_core::props::shutter_angle;

    let mut w = World::above(7, Delver::ALL[0]);
    let at = |hour| gem_core::sky::Weather { hour, cloud: 0., rain: 0., snow: 0., mist: 0., wind: 0., warm: 10. };
    let idx = w.floor.things.iter().find(|t| t.kind == ThingKind::Lamppost).unwrap().id;
    let post = w.floor.things[idx].clone();
    println!("seed 7 lamp at {},{} faces {:?}", post.x, post.y, post.out());
    let cellar = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 2).unwrap().clone();
    let pool = |w: &World| w.lights.iter().copied().find(|l| l.kind == LightKind::Glass && (l.x - post.x).hypot(l.y - post.y) < 3.);
    let press = |w: &mut World| w.step(&Input { aim: Some(w.player.face), use_: true, ..Default::default() });
    w.lab_store(Stuff::Wood, tuning::road::WOOD);
    by_the_lamp(&mut w, 0);
    press(&mut w);
    press(&mut w);
    assert!(shutter_angle(&w.floor.things[idx]).is_some());
    assert_eq!(w.floor.things[idx].face, post.face);
    assert!(pool(&w).is_none());
    assert_eq!(w.player.craft.store.of(Stuff::Wood), 0);

    let mut w = World::resume(&w.save_exact()).unwrap();
    assert!(shutter_angle(&w.floor.things[idx]).is_some());
    stand(&mut w, (post.x + 3., post.y), (post.x + 3., post.y + 1.));
    w.sky.fix(Some(at(19.)));
    for _ in 0..60 * 90 {
        w.step(&Input::default());
        if pool(&w).is_some() { break; }
    }
    let lit = pool(&w).expect("Bram reaches the turned shutter from the same road");
    assert_eq!(lit.radius, tuning::road::SCREEN_RADIUS);
    // Let Bram walk away after lighting it so the next Use reaches the shutter.
    for _ in 0..60 * 45 {
        if w.mobs.iter().filter(|m| m.kind == MobKind::Lamplighter).all(|m| (m.x - post.x).hypot(m.y - post.y) > 3.) { break; }
        w.step(&Input::default());
    }

    by_the_lamp(&mut w, 0);
    assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains("light the road")), "{:?}", w.prompt);
    press(&mut w);
    assert!(shutter_angle(&w.floor.things[idx]).is_none());
    let open = pool(&w).unwrap();
    assert_eq!(open.radius, tuning::road::LIGHT_RADIUS);
    let dot = (lit.x - open.x) * (cellar.x - post.x) + (lit.y - open.y) * (cellar.y - post.y);
    assert!(dot > 1., "the smaller pool should move towards the cellar, got {dot}");
    press(&mut w);

    let blueprint = plan(Figure::Lamppost);
    for part in [ROAD_HOOD, ROAD_WICK] { assert!(blueprint.slots.iter().any(|slot| slot.part == part)); }
    w.lab_lacks(idx, |i| blueprint.slots[i].part == ROAD_HOOD);
    w.step(&Input::default());
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("broken")));
    assert_eq!(pool(&w).unwrap().radius, tuning::road::LIGHT_RADIUS);
    w.lab_lacks(idx, |i| blueprint.slots[i].part == ROAD_WICK);
    w.step(&Input::default());
    assert!(pool(&w).is_none());

    stand(&mut w, (post.x + 3., post.y), (post.x + 3., post.y + 1.));
    w.sky.fix(Some(at(12.)));
    for _ in 0..60 * 90 {
        w.step(&Input::default());
        if !w.floor.things[idx].on { break; }
    }
    assert!(!w.floor.things[idx].on && pool(&w).is_none());
    w.finish_ahead();
}
