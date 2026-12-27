//! Every floor has its place in the one world under the yard, and any cell of that world says what stands in it.
use gem_core::land::{LAND, YARD};
use gem_core::{Delver, World};
use gem_core::layers::{Bed, Layers};
use gem_core::lie::*;
use gem_core::map::*;
use gem_core::tuning::lie::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn floors(seed: u32) -> Vec<Floor> { (1..=3).map(|d| Floor::generate(seed, d, Options::default())).chain([Floor::crown_chamber(seed)]).collect() }

/// No two of them meet, there is ground over every ceiling, each way down is over the way in below, and there is a room to fall into
/// under the yard.
#[test]
fn no_two_places_meet() {
    let land = Floor::land(LAND);
    for n in gem_asked::seeds(60) {
        let fs = floors(seed(n));
        let mut whole = Whole::new(seed(n), &land);
        let lies: Vec<Lie> = fs.iter().map(|f| whole.hang(f)).collect();
        let mut ceilings = std::collections::HashMap::new();
        for (k, (f, l)) in fs.iter().zip(&lies).enumerate().rev() {
            let mut near = i32::MAX;
            for y in 0..f.h { for x in 0..f.w {
                let i = (y * f.w + x) as usize;
                if !f.tiles[i].open() { continue; }
                let at = l.over(x, y);
                assert_eq!(l.under(at.0, at.1), (x, y));
                let (low, high) = (l.nought as f32 / 4. + f.ground[i], l.nought as f32 / 4. + f.ceil[i]);
                if let Some(under) = ceilings.insert(at, high) { assert!(low - under >= 2., "seed {n}: floor {} is {} over what is below it", k + 1, low - under); }
                let top = if land.inside(at.0, at.1) { land.ground[(at.1 * land.w + at.0) as usize] } else { gem_core::afar::height(land.seed, at.0, at.1).max(-3.5) };
                near = near.min(((top - high) * 4.) as i32);
            } }
            assert!(near >= COVER, "seed {n}: floor {} is {near} cells under the sky", k + 1);
            if k > 0 { let e = fs[k - 1].exit; assert_eq!(lies[k - 1].over(e.0 as i32, e.1 as i32), l.over(f.start.0 as i32, f.start.1 as i32)); }
        }
        let dry = (YARD.1 + 1..YARD.1 + YARD.3 - 1).flat_map(|y| (YARD.0 + 1..YARD.0 + YARD.2 - 1).map(move |x| (x, y))).filter(|(x, y)| { let q = lies[0].under(*x, *y); fs[0].inside(q.0, q.1) && fs[0].tiles[(q.1 * fs[0].w + q.0) as usize] == Tile::Floor }).count();
        assert!(dry >= LANDS, "seed {n}: {dry} tiles under the yard");
    }
}

/// What the world says of a cell is what the floor there says of it, and where there is none, what the ground is made of.
#[test]
fn the_world_says_what_each_floor_says() {
    let land = Floor::land(LAND);
    for n in 0..4 {
        let mut fs = floors(seed(n));
        // One that somebody has gone into, and the others as they were drawn.
        fs[0] = World::new(seed(n), Delver::ALL[0]).floor;
        let mut whole = Whole::new(seed(n), &land);
        let lies: Vec<Lie> = fs.iter().map(|f| whole.hang(f)).collect();
        let all = std::iter::once((Lie::LAND, &land)).chain(lies.into_iter().zip(&fs));
        let (mut airy, mut built, mut ground, mut built_at) = (0, 0, 0, [0; 5]);
        let mut wrong: Vec<String> = vec![];
        let mut yes = |ok: bool, what: &str, f: &Floor, at: (i32, i32, i32)| if !ok { wrong.push(format!("floor {} at {at:?}: {what}, {:?} from {} to {}", f.depth, f.tiles[(at.1 * f.w + at.0) as usize], f.ground[(at.1 * f.w + at.0) as usize], f.ceil[(at.1 * f.w + at.0) as usize])); };
        for (l, f) in all {
            for y in (0..f.h).step_by(3) { for x in (0..f.w).step_by(3) { for h in (-12..40).step_by(3) {
                let at = l.over(x, y);
                let (cx, cy, cz) = (at.0 * 4 + 1, at.1 * 4 + 2, l.nought + h);
                let own = f.stands_at([x as f32 + 0.375, y as f32 + 0.625, h as f32 / 4. + 0.125]);
                match whole.stands(cx, cy, cz) {
                    Stands::Air(p) if p == f.place => { airy += 1; yes(own.as_ref().is_none_or(|o| !o.0.id.ground()), "air, and there is ground", f, (x, y, h)); }
                    Stands::Built(p) if p == f.place => { built += 1; built_at[(f.depth as usize).min(4)] += 1; yes(own.is_some() || f.built_in(x, y).is_some(), "built, and there is nothing", f, (x, y, h)); }
                    // Another floor lies there, which this one takes for rock.
                    Stands::Air(_) | Stands::Built(_) => {}
                    Stands::Ground(_) => { ground += 1; yes(own.is_some(), "ground, and there is nothing", f, (x, y, h)); }
                }
            } } }
        }
        assert!(wrong.is_empty(), "seed {n}, {} cells: {:#?}", wrong.len(), wrong.iter().step_by(wrong.len().div_ceil(24)).collect::<Vec<_>>());
        println!("seed {n}: {airy} of air, {built} built {built_at:?}, {ground} of ground");
        assert!(airy > 1000 && built > 500 && ground > 1000 && built_at[1..4].iter().all(|n| *n > 100), "each floor has its walls");
        // Off every floor it is the formula and nothing else.
        let l = Layers::new(seed(n));
        for (x, y) in [(-200, -200), (900, 40), (30, 900)] { for z in -160..-16 { assert_eq!(whole.stands(x, y, z), Stands::Ground(l.ground_of(x, y, z))); } }
    }
}

/// A column is the same as its cells, has no gaps, and from the yard down leads through the ground into the first floor.
#[test]
fn whoever_digs_in_the_yard_comes_out_below() {
    let land = Floor::land(LAND);
    for n in gem_asked::seeds(20) {
        let fs = floors(seed(n));
        let mut whole = Whole::new(seed(n), &land);
        for f in &fs { whole.hang(f); }
        let mut lands = 0;
        for y in YARD.1 + 1..YARD.1 + YARD.3 - 1 { for x in YARD.0 + 1..YARD.0 + YARD.2 - 1 {
            let runs = whole.column(x * 4 + 1, y * 4 + 1, -140, 40);
            assert!(runs.first().unwrap().low == -140 && runs.last().unwrap().high == 40 && runs.windows(2).all(|r| r[0].high == r[1].low && r[0].is != r[1].is));
            for r in &runs { for z in [r.low, r.high - 1] { assert_eq!(whole.stands(x * 4 + 1, y * 4 + 1, z), r.is); } }
            let under: Vec<&Run> = runs.iter().rev().skip_while(|r| r.is == Stands::Air(land.place)).collect();
            if let Some(k) = under.iter().position(|r| r.is == Stands::Air(fs[0].place)) { lands += 1; assert!(k > 0 && under[..k].iter().map(|r| r.high - r.low).sum::<i32>() >= COVER); }
        } }
        assert!(lands >= LANDS, "seed {n}: {lands}");
    }
}

/// Where one can stand, whether the sky is over it, and what comes out where one digs: all three are what the cells say.
#[test]
fn a_place_is_asked_by_whoever_stands_in_it() {
    let land = Floor::land(LAND);
    for n in 0..6 {
        let fs = floors(seed(n));
        let mut whole = Whole::new(seed(n), &land);
        let lies: Vec<Lie> = fs.iter().map(|f| whole.hang(f)).collect();
        let (l, rock) = (Layers::new(seed(n)), |f: &Floor, p| whole.ground_of(f.place, p));
        let mut dug = std::collections::HashSet::new();
        for (f, lie) in fs.iter().zip(&lies) {
            let (mut stood, mut shut) = (0, 0);
            for y in 0..f.h { for x in 0..f.w {
                let i = (y * f.w + x) as usize;
                if !f.tiles[i].open() { continue; }
                let (g, at) = (f.ground[i], lie.over(x, y));
                let c = [at.0 * CELLS + 2, at.1 * CELLS + 2];
                let z = lie.nought + ((g + 1.) * CELLS as f32) as i32;
                assert!(!whole.sky_over(c[0], c[1], z), "there is a ceiling");
                if let Some(z) = whole.footing(c[0], c[1], z) {
                    stood += 1;
                    assert!(whole.stands(c[0], c[1], z).open() && !whole.stands(c[0], c[1], z - 1).open());
                    if f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && (z - lie.nought - (g * CELLS as f32).round() as i32).abs() > 1 { shut += 1; }
                }
                // Half a tile under the floor is the ground of the world there, whichever floor asks.
                let under = rock(f, [x as f32 + 0.6, y as f32 + 0.6, g - 0.5]).expect("there is ground under it");
                let w = lie.world_of([x as f32 + 0.6, y as f32 + 0.6, g - 0.5]).map(|v| (v * CELLS as f32).floor() as i32);
                assert_eq!(under, l.ground_of(w[0], w[1], w[2]));
                dug.insert(under.bed);
            } }
            assert!(stood > 200 && shut * 20 < stood, "seed {n}, floor {}: {shut} of {stood} stand elsewhere than on its ground", f.depth);
        }
        assert!(dug.len() >= 3, "seed {n}: what comes out is only {dug:?}");
        // Out in the yard one stands on it, under the sky, and what comes out first is what lies on top there.
        let (x, y) = (YARD.0 + 3, YARD.1 + 3);
        let g = land.ground[(y * land.w + x) as usize];
        let z = whole.footing(x * CELLS + 2, y * CELLS + 2, 60).expect("the yard is there");
        assert!((z as f32 / CELLS as f32 - g).abs() < 0.3 && whole.sky_over(x * CELLS + 2, y * CELLS + 2, z) && !whole.sky_over(x * CELLS + 2, y * CELLS + 2, z - 1));
        assert!(whole.ground_of(land.place, [x as f32 + 0.5, y as f32 + 0.5, g + 3.]).is_none(), "nobody digs in the air");
    }
}

/// The quick way to ask for all that lies over a tile says what the slow one says, cell for cell, and ends where that ends.
#[test]
fn what_lies_over_a_tile_is_what_the_world_says_of_each_cell() {
    let land = Floor::land(LAND);
    let (mut met, mut sky, mut thick, mut took, mut many, mut higher, mut asked, mut shut, mut beyond) = ([0; 12], 0, 0, 0., 0, 0, 0, 0, 0);
    for n in 0..6 {
        let fs = floors(seed(n));
        let mut whole = Whole::new(seed(n), &land);
        let lies: Vec<Lie> = fs.iter().map(|f| whole.hang(f)).collect();
        for (l, f) in lies.iter().zip(&fs) {
            let open: Vec<usize> = (0..f.tiles.len()).filter(|i| f.tiles[*i].open()).collect();
            let t = std::time::Instant::now();
            for i in &open { std::hint::black_box(whole.lies_over(f.place, *i, 0.25)); }
            (took, many) = (took + t.elapsed().as_secs_f64(), many + open.len());
            // Beside a room lie wall and rock, and whoever asks for the ground about it asks there too.
            for i in (0..f.tiles.len()).step_by(23) {
                let over = whole.lies_over(f.place, i, 0.25);
                let at = l.over(i as i32 % f.w, i as i32 / f.w);
                let low = l.nought + ((f.ceil[i] + 0.25) * 4.).ceil() as i32;
                // Where its own masonry is higher than the roof, the ground lies on that.
                let mut z = over.first().map_or(low, |r| r.low);
                for h in low..z { assert_eq!(whole.stands(at.0 * 4 + 2, at.1 * 4 + 2, h), Stands::Built(f.place), "seed {n}, floor {}, tile {i}: left out at {h}", f.depth); }
                (higher, asked) = (higher + (z > low) as usize, asked + 1);
                (shut, beyond) = (shut + (!f.tiles[i].open() && !over.is_empty()) as usize, beyond + (!land.inside(at.0, at.1) && !over.is_empty()) as usize);
                for r in &over {
                    assert_eq!(r.low, z, "there is a gap in it");
                    met[Bed::ALL.iter().position(|b| *b == r.is.bed).unwrap()] += 1;
                    for h in r.low..r.high { assert_eq!(whole.stands(at.0 * 4 + 2, at.1 * 4 + 2, h), Stands::Ground(r.is), "seed {n}, floor {}, tile {i}, at {h}", f.depth); }
                    z = r.high;
                }
                let end = whole.stands(at.0 * 4 + 2, at.1 * 4 + 2, z);
                assert!(!matches!(end, Stands::Ground(g) if !g.hollow), "seed {n}, floor {}, tile {i}: it goes on at {z} with {end:?}", f.depth);
                (sky, thick) = (sky + matches!(end, Stands::Air(p) if p == land.place) as usize, thick + z - low);
            }
        }
    }
    println!("{:.2} ms for a thousand tiles; {:.1} tiles thick on the average, {sky} times up to the sky, {higher} times over masonry, {shut} times over wall or rock, {beyond} times out beyond the country; {:?}", took * 1e6 / many as f64, thick as f64 / 4. / asked as f64, Bed::ALL.iter().zip(met).collect::<Vec<_>>());
    assert!(sky > 0 && higher > 0 && shut > 100 && met.iter().filter(|m| **m > 0).count() >= 8);
}

/// The country, the world under it and the rock itself say the same of the shore: water over a bed that goes down from there, deep enough
/// to drown in the middle, and nowhere rock right under the face of it.
#[test]
fn water_stands_over_a_bed() {
    let land = Floor::land(LAND);
    let whole = Whole::new(1, &land);
    let id = |x: i32, y: i32| (y * land.w + x) as usize;
    let (mut lake, mut sea, mut far) = (0f32, 0f32, 0);
    for y in 1..land.h - 1 { for x in 1..land.w - 1 {
        let i = id(x, y);
        let Some(z) = land.water_at(i) else { assert_eq!(land.bed(i), land.ground[i]); continue };
        let bed = land.bed(i);
        let deep = z - bed;
        assert!((0.19..=2.75).contains(&deep), "{deep} at {x}, {y}");
        if land.tiles[i] == Tile::Water { lake = lake.max(deep); } else { sea = sea.max(deep); }
        let p = |h: f32| [x as f32 + 0.6, y as f32 + 0.6, h];
        assert!(land.stands_at(p(bed + 0.05)).is_none() && land.stands_at(p(bed - 0.05)).is_some(), "the rock begins elsewhere at {x}, {y}");
        let c = |h: i32| whole.stands(x * CELLS + 2, y * CELLS + 2, h);
        let low = (bed * CELLS as f32 - 0.5).ceil() as i32;
        assert!(c(low).open() && matches!(c(low - 1), Stands::Ground(_)), "at {x}, {y}: {:?} on {:?}", c(low), c(low - 1));
        assert_eq!(whole.ground_of(land.place, p(bed - 0.3)).map(|l| l.hollow), Some(false), "whoever digs there finds ground");
        // From one tile to the next it goes down as a bed does, and not as a wall.
        for (a, b) in [(x + 1, y), (x, y + 1)] { if land.water_at(id(a, b)).is_some_and(|o| o == z) && (land.bed(id(a, b)) - bed).abs() > 1. { far += 1; } }
    } }
    assert!(lake > 2. && sea > 1.5 && far == 0, "the lake is {lake} deep, the sea {sea}, and {far} times there is a step");
}

/// What is out of a wall is air, what is left of it stands: the world asks the same stones as whoever climbs through.
#[test]
fn a_hole_in_a_wall_is_a_hole_in_the_world() {
    let mut w = World::lab_walls(1, Biome::Stone, 1);
    let land = Floor::land(LAND);
    let (x, y) = (7, 8);
    let cells = |f: &Floor| -> Vec<(bool, bool)> {
        let mut whole = Whole::new(1, &land);
        let lie = whole.hang(f);
        let at = lie.over(x, y);
        (0..CELLS * CELLS * 10).map(|k| {
            let (a, b, h) = (k % CELLS, k / CELLS % CELLS, k / CELLS / CELLS);
            let p = [x as f32 + (a as f32 + 0.5) / 4., y as f32 + (b as f32 + 0.5) / 4., (h as f32 + 0.5) / 4.];
            (whole.stands(at.0 * CELLS + a, at.1 * CELLS + b, lie.nought + h) == Stands::Built(f.place), f.stands_at(p).is_some_and(|q| !q.0.id.ground()))
        }).collect()
    };
    let before = cells(&w.floor);
    assert!(before.iter().all(|c| c.0), "it is whole");
    w.lab_block_out([x as f32 + 0.5, y as f32 + 0.5, 1.1]);
    w.lab_block_out([x as f32 + 0.5, y as f32 + 0.5, 1.6]);
    for _ in 0..3 { w.step(&gem_core::Input::default()); }
    let after = cells(&w.floor);
    let out = after.iter().filter(|c| !c.0).count();
    assert!(out > 2 && out < after.len(), "{out} of {} cells are out", after.len());
    assert!(after.iter().all(|c| c.0 == c.1), "the wall and the world differ in {} cells", after.iter().filter(|c| c.0 != c.1).count());
}

#[test]
fn the_country_column_keeps_the_holes_in_built_walls() {
    let mut w = World::lab_land(LAND);
    let (x, y) = (47, 48);
    let (lo, hi) = w.floor.built_in(x, y).expect("a generated yard wall");
    let cell = |h: f32| (h * CELLS as f32 - 0.5).ceil() as i32;
    let point = |a, b, z| [(a as f32 + 0.5) / CELLS as f32, (b as f32 + 0.5) / CELLS as f32, (z as f32 + 0.5) / CELLS as f32];
    let low = cell(lo + 0.25);
    let high = cell(hi + 1.);
    let columns = || (y * CELLS..(y + 1) * CELLS).flat_map(|b| (x * CELLS..(x + 1) * CELLS).map(move |a| (a, b)));
    let coping = columns().flat_map(|(a, b)| (cell(hi)..high).map(move |z| (a, b, z)))
        .find(|&(a, b, z)| w.floor.stands_at(point(a, b, z)).is_some_and(|(p, _)| p.from[2] >= hi - 0.01))
        .expect("there is coping over the wall");
    let (a, b, z) = coping;
    let missing = [(a, b, z), (x * CELLS + 2, y * CELLS + 2, (low + cell(hi)) / 2)];
    let check = |f: &Floor, removed| {
        let whole = Whole::new(f.seed, f);
        for (a, b) in columns() {
            let runs = whole.column(a, b, low, high);
            for z in low..high {
                let expected = if f.stands_at(point(a, b, z)).is_some() { Stands::Built(f.place) } else { Stands::Air(f.place) };
                assert_eq!(whole.stands(a, b, z), expected, "world cell {a},{b},{z}, damaged={removed}");
                assert_eq!(runs.iter().find(|r| (r.low..r.high).contains(&z)).map(|r| r.is), Some(expected));
            }
        }
        for (a, b, z) in missing {
            assert_eq!(whole.stands(a, b, z).open(), removed);
        }
        let (a, b, z) = coping;
        assert_eq!(whole.sky_over(a, b, z), removed);
    };
    check(&Floor::land(LAND), false);
    check(&w.floor, false);
    for (a, b, z) in missing { w.lab_block_out(point(a, b, z)); }
    for _ in 0..3 { w.step(&gem_core::Input::default()); }
    check(&w.floor, true);
    let back = World::save_unpack(&w.save_pack()).0.expect("the edited country was saved");
    check(&back.floor, true);
}

/// Round a glade there is no sea: its edge stands as high as it is laid, and its pond has a bed.
#[test]
fn round_a_glade_is_no_sea() {
    for f in [Floor::glade(1), Floor::elder_dell(1)] {
        let edge: Vec<usize> = (0..f.tiles.len()).filter(|i| f.tiles[*i] == Tile::Void).collect();
        assert!(!edge.is_empty(), "it has an edge");
        for i in edge {
            assert_eq!((f.water_at(i), f.bed(i)), (None, f.ground[i]));
            let p = [(i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5, f.ceil[i] - 0.05];
            assert!(f.stands_at(p).is_some(), "it is open at {p:?}");
        }
        let pond = (0..f.tiles.len()).find(|i| f.tiles[*i] == Tile::Water).expect("a pond");
        assert!((f.ground[pond] - f.bed(pond) - gem_core::tuning::lie::SHALLOW).abs() < 1e-5);
    }
}

/// Past the edge of the map the country goes on under one's feet as it is seen from afar: rock up to there, and air over it.
#[test]
fn past_the_edge_the_country_goes_on() {
    let land = Floor::land(LAND);
    let whole = Whole::new(1, &land);
    let (mut high, mut low) = (f32::MIN, f32::MAX);
    for k in (-60..180).step_by(7) { for (x, y) in [(k, -9), (-9, k), (k, land.h + 5), (land.w + 5, k), (k, -60), (-60, k)] {
        if land.inside(x, y) { continue; }
        let h = gem_core::afar::height(land.seed, x, y);
        let top = ((h * CELLS as f32 - 0.5).ceil() as i32).max(SEABED);
        let c = |z: i32| whole.stands(x * CELLS + 1, y * CELLS + 2, z);
        assert!(matches!(c(top - 1), Stands::Ground(_)), "at {x}, {y}, {h} high: {:?}", c(top - 1));
        assert_eq!(c(top), Stands::Air(land.place), "at {x}, {y}, {h} high");
        (high, low) = (high.max(h), low.min(h));
    } }
    assert!(high > 10. && low < 0., "mountains and sea, from {low} to {high}");
}

/// East and south of the coast the same hill reaches the sea again. Its visible
/// height bounds the rock, and a pick below the water still meets the same beds.
#[test]
fn the_rock_of_a_distant_island_continues_below_the_water() {
    let land = Floor::land(LAND);
    let whole = Whole::new(land.seed, &land);
    let mut above = [0; 2];
    for out in (100..420).step_by(9) { for along in (0..180).step_by(11) {
        for (side, (x, y)) in [(land.w + out, along), (along, land.h + out)].into_iter().enumerate() {
            let h = gem_core::afar::height(land.seed, x, y);
            if h < gem_core::land::SEA + 1. { continue; }
            above[side] += 1;
            let top = (h * CELLS as f32 - 0.5).ceil() as i32;
            let (a, b) = (x * CELLS + 2, y * CELLS + 2);
            assert_eq!(whole.stands(a, b, top), Stands::Air(land.place));
            for z in [top - 1, SEABED, SEABED - 12 * CELLS] {
                let Stands::Ground(g) = whole.stands(a, b, z) else { panic!("no rock at {x},{y}, cell {z}") };
                assert_eq!(land.rock_at(x as f32 + 0.5, y as f32 + 0.5, (z as f32 + 0.5) / CELLS as f32), g.bed.stuff());
            }
        }
    } }
    assert!(above.iter().all(|n| *n > 0), "island samples east and south: {above:?}");
}

#[test]
fn the_generated_bridge_occupies_the_same_space_in_all_queries() {
    use gem_core::pieces::Kind;
    use gem_matter::Stuff;

    let mut land = Floor::land(LAND);
    let (tile, other) = (land.decks.last().unwrap().tile as usize, land.decks[0].tile as usize);
    assert_ne!(tile, other);
    let (x, y) = (tile as i32 % land.w, tile as i32 / land.w);
    let (lo, hi) = land.deck_faces(land.deck_over(tile).unwrap());
    let z = (lo * CELLS as f32 - 0.5).ceil() as i32;
    let point = [x as f32 + 0.375, y as f32 + 0.375, (z as f32 + 0.5) / CELLS as f32];
    let (a, b) = (x * CELLS + 1, y * CELLS + 1);
    let board = land.stands_at(point).unwrap().0;
    assert_eq!((board.kind, board.of), (Kind::Slab, Stuff::Wood));
    assert_eq!((board.from[2], board.to[2]), (lo, hi));
    let bounds = (point.map(|v| v - 0.025), point.map(|v| v + 0.025));
    let check = |f: &Floor| {
        assert_eq!(f.stands_at(point).unwrap().0, board);
        for mass in [false, true] {
            let all = f.stands_in(bounds.0, bounds.1, mass);
            assert_eq!(all.pieces.iter().filter(|q| q.id == board.id).count(), 1);
            assert_eq!(all.at(point), Some(&board));
        }
        let whole = Whole::new(f.seed, f);
        assert_eq!(whole.stands(a, b, z), Stands::Built(f.place));
        assert_eq!(whole.stands(a, b, z + 1), Stands::Air(f.place));
        assert_eq!(whole.stands(a, b, z - 1), Stands::Air(f.place));
    };
    check(&land);
    land.lift_deck(other).unwrap();
    check(&land);
    land.lift_deck(tile).unwrap();
    assert!(land.stands_at(point).is_none());
    assert!(land.stands_in(bounds.0, bounds.1, true).at(point).is_none());
    assert_eq!(Whole::new(land.seed, &land).stands(a, b, z), Stands::Air(land.place));
}

#[test]
fn the_meadow_and_shore_expose_the_same_material_to_both_queries() {
    use gem_core::land::Soil;
    use gem_matter::Stuff;

    let land = Floor::land(LAND);
    let whole = Whole::new(land.seed, &land);
    for (soil, material) in [(Soil::Meadow, Stuff::Earth), (Soil::Shore, Stuff::Sand)] {
        let i = (0..land.tiles.len()).find(|&i| land.soil[i] == soil && land.slopes(i)
            && land.ceil[i] >= gem_core::land::SKY && land.deck_over(i).is_none()).unwrap();
        let (x, y) = (i as i32 % land.w, i as i32 / land.w);
        for (u, v) in [(0, 3), (3, 0)] {
            let (a, b) = (x * CELLS + u, y * CELLS + v);
            let mut at = [a as f32 + 0.5, b as f32 + 0.5, 0.].map(|p| p / CELLS as f32);
            let z = (land.bare_at(at[0], at[1]) * CELLS as f32 - 0.5).ceil() as i32 - 1;
            at[2] = (z as f32 + 0.5) / CELLS as f32;
            assert_eq!(land.stands_at(at).unwrap().0.of, material);
            assert!(matches!(whole.stands(a, b, z), Stands::Ground(l) if l.stuff() == material));
            assert!(land.stands_at([at[0], at[1], at[2] + 1. / CELLS as f32]).is_none());
            assert_eq!(whole.stands(a, b, z + 1), Stands::Air(land.place));
        }
    }
}
