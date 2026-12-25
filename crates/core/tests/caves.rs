//! Places nobody built: how their ground lies, and what that does to what runs.

use gem_core::map::*;
use gem_core::*;
use gem_matter::Stuff;

fn caverns() -> impl Iterator<Item = Floor> { (0..120).map(Floor::cavern) }
fn open(f: &Floor) -> Vec<usize> { (0..f.tiles.len()).filter(|&i| f.tiles[i].open()).collect() }

#[test]
fn a_cavern_is_never_level_and_never_a_stair() {
    for f in caverns() {
        let all = open(&f);
        let (lo, hi) = all.iter().fold((9f32, -9f32), |(a, b), &i| (a.min(f.ground[i]), b.max(f.ground[i])));
        assert!(hi - lo >= 1.2, "seed {}: from {lo} to {hi}", f.seed);
        // Most tiles lie a little higher or lower than the next, few by a whole step of the old kind.
        let w = f.w as usize;
        let drops: Vec<f32> = all.iter().flat_map(|&i| [i + 1, i + w].map(|j| (i, j))).filter(|&(i, j)| f.tiles[j].open() && !(f.tiles[i] == Tile::Water && f.tiles[j] == Tile::Water)).map(|(i, j)| (f.ground[i] - f.ground[j]).abs()).collect();
        // A flight of steps is level or a whole step, and nothing between.
        let (level, slight) = (drops.iter().filter(|d| **d == 0.).count(), drops.iter().filter(|d| **d > 0. && **d < STEP).count());
        assert!(level * 3 < drops.len() && slight > drops.len() - level - slight, "seed {}: of {} pairs {level} are level and {slight} lean a little", f.seed, drops.len());
        assert!(drops.iter().all(|d| *d <= STEP), "seed {}: a step too high", f.seed);
    }
}

#[test]
fn a_cavern_keeps_the_promises_of_every_floor() {
    for f in caverns() {
        let reach = f.reachable(false);
        for i in open(&f) {
            let (g, c) = (f.ground[i], f.ceil[i]);
            assert!(g.abs() <= RELIEF && c - g >= 2.5 && c <= 6., "seed {}: {g} under {c}", f.seed);
            assert!(reach[i] || f.flags[i] & SOLID != 0, "seed {}: cut off", f.seed);
            for j in [i + 1, i + f.w as usize] { assert!(f.tiles[i] != Tile::Water || f.tiles[j] != Tile::Water || f.ground[j] == g, "sloping water"); }
            // Nothing lies lower than the water that would run into it.
            if f.tiles[i] == Tile::Water { assert!(open(&f).iter().all(|&j| f.ground[j] >= g), "seed {}: dry ground under the water", f.seed); }
        }
        assert!(f.flags[f.idx(f.start.0, f.start.1)] & SOLID == 0);
    }
}

#[test]
fn what_is_poured_on_the_shelf_ends_in_the_hollow() {
    // The dry ones: standing water swallows what comes to it.
    let (mut ran, mut tried) = (0, 0);
    for seed in [0, 3, 4, 5, 6, 9, 10, 11] {
        let mut w = World::lab_cave(Floor::cavern(seed));
        let f = &w.floor;
        let edge = open(f).into_iter().filter(|&i| f.flags[i] & SOLID == 0).max_by(|a, b| {
            // The highest place from which it is steep.
            let steep = |i: usize| [i + 1, i - 1, i + f.w as usize, i - f.w as usize].into_iter().filter(|&j| f.tiles[j].open()).map(|j| f.ground[i] - f.ground[j]).fold(0f32, f32::max);
            (f.ground[*a] + steep(*a)).total_cmp(&(f.ground[*b] + steep(*b)))
        }).unwrap();
        let (x, y, from) = ((edge as i32 % f.w) as f32 + 0.5, (edge as i32 / f.w) as f32 + 0.5, f.ground[edge]);
        for _ in 0..4 { w.lab_pour(Stuff::Water, x, y); }
        for _ in 0..60 * 20 { w.step(&Input::default()); w.events.clear(); }
        let (mut sum, mut much) = (0., 0.);
        for i in open(&w.floor) {
            let p = ((i as i32 % w.floor.w) as f32, (i as i32 / w.floor.w) as f32);
            for k in 0..16 { if let Some((_, deep)) = w.pools.at(p.0 + (k % 4) as f32 / 4. + 0.125, p.1 + (k / 4) as f32 / 4. + 0.125) { sum += deep * w.floor.ground[i]; much += deep; } }
        }
        tried += 1;
        println!("seed {seed}: poured at {from}, lies at {} ({much})", sum / much);
        ran += (much > 0. && sum / much < from - 0.5) as i32;
    }
    assert!(ran >= tried - 1, "only {ran} of {tried} ran down");
}

#[test]
fn a_ravine_is_walked_from_end_to_end_and_has_a_place_for_its_bridge() {
    // What may be walked from a tile to the next, up or down.
    const CLIMB: f32 = 0.4;
    for seed in gem_asked::seeds(120) {
        let (f, bridge) = Floor::ravine(seed);
        let w = f.w as usize;
        let all = open(&f);
        let walk = |from: usize| { let mut seen = vec![false; f.tiles.len()]; seen[from] = true; let mut q = vec![from]; while let Some(i) = q.pop() { for j in [i + 1, i - 1, i + w, i - w] { if f.tiles[j].open() && f.flags[j] & SOLID == 0 && !seen[j] && (f.ground[i] - f.ground[j]).abs() <= CLIMB { seen[j] = true; q.push(j); } } } seen };
        // The bridge is a short cut and nothing more: without one, every tile is come to on foot, the bottom among them, and left again.
        let seen = walk(f.idx(f.start.0, f.start.1));
        for &i in &all { assert!(seen[i] || f.flags[i] & SOLID != 0, "seed {seed}: {},{} at {} cannot be walked to", i % w, i / w, f.ground[i]); }
        let [a, b] = bridge.map(|(x, y)| (y * f.w + x) as usize);
        assert!(f.ground[a] == 0. && f.ground[b] == 0. && f.flags[a] | f.flags[b] == 0, "seed {seed}: a bearing is not level");
        let under: Vec<f32> = (a / w + 1..b / w).map(|y| f.ground[y * w + a % w]).collect();
        assert!((4..=8).contains(&under.len()) && under.iter().all(|g| *g <= -2.45), "seed {seed}: under the bridge {under:?}");
        // One can look into it: from the lip it goes down at once.
        assert!((f.ground[a] - f.ground[a + w]) > 2., "seed {seed}: no edge");
    }
}

/// Outside the four walls of the room it is part of.
fn behind(f: &Floor, i: usize) -> bool {
    let (m, x, y) = (&f.rooms[f.room_at[i] as usize], i as i32 % f.w, i as i32 / f.w);
    x < m.x || y < m.y || x >= m.x + m.w || y >= m.y + m.h
}

#[test]
fn a_cave_on_a_real_floor_lies_like_one_and_the_rooms_round_it_stay_built() {
    use gem_core::land::Soil;
    use gem_core::place::Shape;
    let (mut caves, mut lean) = (0, 0);
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let f = Floor::generate(seed, depth, Options::default());
        let w = f.w as usize;
        let cave = |r: usize| f.site(r).shape == Shape::Cave && matches!(f.rooms[r].kind, RoomKind::Normal | RoomKind::Treasure);
        for i in open(&f) {
            let rock = f.soil.get(i) == Some(&Soil::Rock);
            // A room is a cave or it is built; what rock there is about a built one lies behind its walls.
            if f.room_at[i] >= 0 { assert_eq!(rock, cave(f.room_at[i] as usize) || behind(&f, i), "seed {seed} depth {depth}: {},{}", i % w, i / w); }
            assert!(!rock || f.door_at[i] < 0, "a doorway nobody made");
            if f.door_at[i] >= 0 { assert_eq!(f.ground[i], 0., "a doorway off the level"); }
        }
        for r in 0..f.rooms.len() { if cave(r) {
            let g: Vec<f32> = open(&f).into_iter().filter(|&i| f.room_at[i] == r as i16).map(|i| f.ground[i]).collect();
            let (lo, hi) = g.iter().fold((9f32, -9f32), |(a, b), g| (a.min(*g), b.max(*g)));
            caves += 1;
            lean += (hi - lo >= 0.75) as usize;
        } }
    } }
    // Small ones between many doors have little room to lie high or low in.
    if gem_asked::all("how many there are of all the seeds") { assert!(caves >= 60 && lean * 10 >= caves * 8, "{lean} of {caves} caves have a high and a low"); }
}

#[test]
fn a_mason_stops_and_the_hill_goes_on() {
    let (mut floors, mut broken, mut lean, mut rock) = (0, 0, 0, 0);
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let f = Floor::generate(seed, depth, Options::default());
        rock += !f.soil.is_empty() as i32;
        let w = f.w as usize;
        let reach = f.reachable(true);
        let mut some = false;
        for r in 0..f.rooms.len() {
            let bay: Vec<usize> = open(&f).into_iter().filter(|&i| f.room_at[i] == r as i16 && behind(&f, i)).collect();
            if bay.is_empty() { continue; }
            // Broad enough to go in by, big enough to stand in, and not a hole in the next wall.
            let mouth = bay.iter().filter(|&&i| [i + 1, i - 1, i + w, i - w].iter().any(|&j| f.room_at[j] == r as i16 && !behind(&f, j))).count();
            assert!(mouth >= 3 && bay.len() >= 9, "seed {seed} depth {depth} room {r}: {mouth} of {}", bay.len());
            assert!(bay.iter().all(|&i| f.tiles[i] == Tile::Floor));
            // One goes in, and all the way to the back of it.
            assert!(bay.iter().all(|&i| f.flags[i] & SOLID == 0 && reach[i] || f.things.iter().any(|t| t.solid && f.idx(t.x, t.y) == i)), "seed {seed} depth {depth} room {r}: nobody gets in");
            let g: Vec<f32> = bay.iter().map(|&i| f.ground[i]).collect();
            lean += g.iter().any(|h| (h - g[0]).abs() > 0.1) as i32;
            (broken, some) = (broken + 1, true);
        }
        floors += some as i32;
    } }
    println!("{broken} rooms break into rock, on {floors} of 180 floors; {lean} of them are not level; {rock} floors have rock somewhere");
    if gem_asked::all("how many there are of all the seeds") { assert!(floors >= 90 && lean * 10 >= broken * 9); }
}

#[test]
fn a_way_dug_by_hand_is_so_from_end_to_end_and_bends() {
    use gem_core::land::Soil;
    // How often a way turns, for how many of its tiles: where of four tiles about a corner one or three are open.
    let mut ways = [(0, 0, 0); 2];
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let f = Floor::generate(seed, depth, Options::default());
        let w = f.w as usize;
        let way = |i: usize| f.tiles[i].open() && f.room_at[i] < 0 && f.door_at[i] < 0;
        let mut seen = vec![false; f.tiles.len()];
        for from in open(&f) {
            if !way(from) || seen[from] { continue; }
            seen[from] = true;
            let mut all = vec![from];
            let mut k = 0;
            while k < all.len() { for j in [all[k] + 1, all[k] - 1, all[k] + w, all[k] - w] { if way(j) && !seen[j] { seen[j] = true; all.push(j); } } k += 1; }
            let dug = all.iter().filter(|&&i| f.soil.get(i) == Some(&Soil::Rock)).count();
            assert!(dug == 0 || dug == all.len(), "seed {seed} depth {depth}: {dug} of {} tiles by {},{}", all.len(), from % w, from / w);
            let turns = all.iter().flat_map(|&i| [i, i + 1, i + w, i + w + 1]).filter(|&c| [c, c - 1, c - w, c - w - 1].iter().filter(|&&j| f.tiles[j].open()).count() % 2 == 1).count();
            let n = &mut ways[(dug > 0) as usize];
            *n = (n.0 + 1, n.1 + all.len(), n.2 + turns);
        }
    } }
    let [built, dug] = ways.map(|n| n.2 as f32 / n.1 as f32);
    println!("(ways, tiles, turns) built and dug: {ways:?}, turns to a tile {built:.2} and {dug:.2}");
    if gem_asked::all("how many there are of all the seeds") { assert!(ways[1].0 >= 180 && dug > built * 1.5); }
}

#[test]
fn nobody_hangs_anything_on_bare_rock() {
    use gem_core::land::Soil;
    let mut torches = 0;
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let f = Floor::generate(seed, depth, Options::default());
        for t in f.things.iter().filter(|t| f.soil.get(f.idx(t.x, t.y)) == Some(&Soil::Rock)) {
            assert!(!matches!(t.kind, ThingKind::Banner | ThingKind::Shelf | ThingKind::Lamp | ThingKind::Cleat), "seed {seed} depth {depth}: {:?} at {},{}", t.kind, t.x, t.y);
            torches += (t.kind == ThingKind::Torch) as i32;
        }
    } }
    // A torch in a crack is another thing: somebody has to see.
    if gem_asked::all("how many there are of all the seeds") { assert!(torches > 0); }
}
