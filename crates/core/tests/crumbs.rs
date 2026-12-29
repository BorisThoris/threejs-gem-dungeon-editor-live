//! What came off the walls lies at their feet, and is real as soon as somebody throws it about.

use gem_core::crumbs::{Crumbs, crumbles};
use gem_core::map::{Floor, ThingKind, Tile};
use gem_core::tuning::drifts::HAND;
use gem_core::tuning::wet::CELLS;
use gem_core::*;
use gem_matter::{GRAIN, Stuff};
use gem_matter::bank::rests;

/// A floor whose walls are laid, stone by stone: what is off them lies below.
fn built(seed: u32, depth: u32) -> Floor { let mut f = Floor::generate(seed, depth, Default::default()); f.walls.plots = gem_core::bond::plots(&f); f }
/// Earth that came through a wall has come to rest on it.
fn floor(seed: u32) -> World { let mut w = World::lab_on(Floor::generate(seed, 1, Default::default())); w.mobs.clear(); wait(&mut w, 3.); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
/// All there is of it in the cells and in the air, in full cells.
fn all(w: &World, s: Stuff) -> f32 { w.pools.all_of(s) + w.grains.iter().filter(|g| g.stuff == s && g.worth <= 0.).count() as f32 * tuning::wet::DROP }
/// How much of it lies on a tile that nobody has touched.
fn untouched(w: &World, tile: u32) -> f32 { w.floor.crumbs.on(tile as usize).map_or(0., |s| { let mut n = 0.; for y in 0..CELLS { for x in 0..CELLS { n += [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|c| s.at(x + c.0, y + c.1)).sum::<f32>() / 4.; } } n }) }

#[test]
fn it_lies_at_the_foot_of_walls_and_nowhere_it_must_not() {
    let (mut most, mut tiles, mut cells, mut took) = (0, 0, 0, std::time::Duration::ZERO);
    let mut by = std::collections::BTreeMap::new();
    for seed in gem_asked::among(1..25) { for depth in 1..4 {
        let f = built(seed, depth);
        let t = std::time::Instant::now();
        let c = Crumbs::of(&f);
        took += t.elapsed();
        cells += c.lie.iter().map(|s| (0..CELLS * CELLS).filter(|k| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|c| s.at(k % CELLS + c.0, k / CELLS + c.1)).sum::<f32>() / 4. >= tuning::heaps::LEAST).count()).sum::<usize>();
        assert!(c.lie.len() > 40, "seed {seed} depth {depth}: {}", c.lie.len());
        (most, tiles) = (most.max(c.lie.len()), tiles + c.lie.len());
        for s in &c.lie {
            let i = s.tile as usize;
            assert!(f.tiles[i] == Tile::Floor && f.door_at[i] < 0 && f.steps_in(i).is_none(), "seed {seed} at {i}");
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            assert!((-1..=1).any(|b| (-1..=1).any(|a| !f.tiles[((y + b) * f.w + x + a) as usize].open())), "seed {seed}: no wall by {x},{y}");
            // No steeper than it rests.
            for v in 0..=CELLS { for u in 0..CELLS { for (a, b) in [((u, v), (u + 1, v)), ((v, u), (v, u + 1))] { assert!((s.at(a.0, a.1) - s.at(b.0, b.1)).abs() * CELLS as f32 <= rests(s.of).unwrap(), "seed {seed} at {x},{y}"); } } }
            let high = (0..=CELLS).flat_map(|v| (0..=CELLS).map(move |u| (u, v))).map(|c| s.at(c.0, c.1)).fold(0., f32::max);
            assert!(high <= HAND);
            let k = by.entry(format!("{:?} {:?}", f.faced(i), s.of)).or_insert((0, 0.)); (k.0, k.1) = (k.0 + 1, k.1 + high);
        }
    } }
    for (k, (n, h)) in by { println!("{k}: {n} tiles, {:.3} high", h / n as f32); }
    println!("{most} tiles at most, {} on a floor; {:.1} cells to a tile; {:?} a floor", tiles / 72, cells as f32 / tiles as f32, took / 72);
}

/// A chain is laid after all that. What came down on crumbs before made them real, and they must not lie there once more.
#[test]
fn nothing_lies_twice_where_a_chain_is_laid() {
    let mut chains = 0;
    for seed in gem_asked::among(1..25) { for depth in 1..4 {
        let w = World::lab_on(Floor::generate(seed, depth, Default::default()));
        chains += w.floor.things.iter().any(|t| t.kind == ThingKind::Line) as u32;
        for c in w.pools.cells.iter().filter(|c| gem_matter::bank::stands_up(c.stuff)) {
            let (x, y) = w.pools.spot(c.at);
            assert!(w.floor.crumbs.on(w.floor.idx(x, y)).is_none(), "seed {seed} depth {depth}: a heap on crumbs at {x} {y}");
        }
    } }
    if gem_asked::all("how many there are of all the seeds") { assert!(chains > 10, "{chains}"); }
}

#[test]
fn it_is_the_same_every_time_and_comes_out_of_a_save_as_it_was() {
    let mut w = floor(7);
    let lies = w.floor.crumbs.lie.clone();
    assert_eq!(lies, floor(7).floor.crumbs.lie);
    // All that came off the walls, but for where earth fell on it. Chains are laid in a floor after it is drawn, and nothing lies over those.
    let all = Crumbs::of(&floor(7).floor).lie;
    assert!(lies.iter().all(|s| all.contains(s)) && lies.len() * 10 > all.len() * 9, "{} of {}", lies.len(), all.len());
    wait(&mut w, 1.);
    assert_eq!(lies, w.floor.crumbs.lie, "nobody has touched it");
    // Some of it is gone, and what is left is what a save has.
    let s = w.floor.crumbs.lie[0].tile as i32;
    w.lab_bomb((s % w.floor.w) as f32 + 0.5, (s / w.floor.w) as f32 + 0.5);
    wait(&mut w, 4.);
    assert!(w.floor.crumbs.lie.len() < lies.len());
    let r = World::save_unpack(&w.save_pack()).0.expect("it reads what it wrote");
    assert!(r.floor.crumbs.lie == w.floor.crumbs.lie && w.save_differs(&r).is_none(), "{:?}", w.save_differs(&r));
    assert!(crumbles(Stuff::Wood).is_none() && crumbles(Stuff::Stone) == Some(Stuff::Gravel) && crumbles(Stuff::Earth) == Some(Stuff::Earth));
}

#[test]
fn a_blast_throws_it_about_and_none_of_it_is_lost() {
    let mut thrown = 0;
    for seed in [2, 5, 7, 12, 23] {
        let mut w = floor(seed);
        // Where there is most of it.
        let s = *w.floor.crumbs.lie.iter().max_by(|a, b| untouched(&w, a.tile).total_cmp(&untouched(&w, b.tile))).unwrap();
        let (x, y) = ((s.tile as i32 % w.floor.w) as f32 + 0.5, (s.tile as i32 / w.floor.w) as f32 + 0.5);
        let sum = |w: &World| [Stuff::Gravel, Stuff::Earth].map(|k| all(w, k) + w.floor.crumbs.lie.iter().filter(|s| s.of == k).map(|s| untouched(w, s.tile)).sum::<f32>());
        let (was, tiles, whole, air) = (sum(&w), w.floor.crumbs.lie.len(), struck(&w), hangs(&w));
        let (mut seen, mut stones, used) = (left_walls(&w), 0, w.pools.gone(Stuff::Gravel, flow::Why::Used));
        w.lab_bomb(x, y);
        for _ in 0..600 { w.player.lives = 9; w.step(&Input::default()); stones += to_gravel(&w, &mut seen); if w.floor.crumbs.lie.len() < tiles { break; } }
        assert!(w.floor.crumbs.on(s.tile as usize).is_none() && w.floor.crumbs.lie.len() < tiles, "seed {seed}: it lies as it lay");
        thrown += w.grains.iter().filter(|g| rests(g.stuff).is_some()).count();
        for _ in 0..4 * 60 { wait(&mut w, 0.02); stones += to_gravel(&w, &mut seen); }
        // What the blast broke out of walls and paving lies there as well, but for the chips of it and what still hangs in the air.
        let now = struck(&w);
        let (mut is, bit) = (sum(&w), GRAIN.powi(3) * (CELLS * CELLS) as f32 / tuning::heaps::HIGH);
        is[0] -= ((now.0 - whole.0) - (now.2 as f32 - whole.2 as f32) - (hangs(&w) - air)) * bit;
        // So do whole stones that found no room to lie as stones, and what lay over a hole in the floor went down it.
        let down = w.pools.gone(Stuff::Gravel, flow::Why::Used) - used;
        assert!(down == 0. || w.ways_down().next().is_some(), "seed {seed}: {down} are gone, and there is no hole");
        is[0] += down - stones as f32 * bit;
        println!("seed {seed}: {} tiles real, {was:?} was, {is:?} is, {} cells, {stones} grains of whole stones, {down} down a hole", tiles - w.floor.crumbs.lie.len(), w.pools.cells.len());
        for k in 0..2 { assert!((is[k] - was[k]).abs() < 0.3 + was[k] * 0.01, "seed {seed}: {was:?} was there, {is:?} is"); }
    }
    assert!(thrown > 10, "{thrown}");
}

#[test]
fn whoever_runs_through_it_kicks_it_on_and_whoever_walks_does_not() {
    for run in [false, true] {
        let (mut kicked, mut bits) = (0, 0);
        for seed in [2, 5, 7, 12, 23] {
            let mut w = floor(seed);
            let f = &w.floor;
            // Four tiles along a wall to the north, with something lying there.
            let Some(s) = f.crumbs.lie.iter().map(|s| s.tile as usize).find(|i| (0..5).all(|k| f.tiles[i + k] == Tile::Floor && !f.tiles[i + k - f.w as usize].open() && f.crumbs.on(i + k).is_some() && !f.things.iter().any(|t| f.idx(t.x, t.y) == i + k))) else { continue };
            let tiles = f.crumbs.lie.len();
            let lay: Vec<_> = f.crumbs.lie.iter().flat_map(|s| s.bits(f)).chain(w.grains.iter().copied()).map(|g| (g.x, g.y)).collect();
            let (x, y) = ((s as i32 % f.w) as f32 + 0.5, (s as i32 / f.w) as f32 + 0.36);
            w.lab_stand(x, y);
            for _ in 0..(if run { 60 } else { 100 }) { w.player.lives = 9; w.step(&Input { mx: 1., sprint: run, ..Default::default() }); w.audit().unwrap(); }
            kicked += tiles - w.floor.crumbs.lie.len();
            bits += w.grains.iter().filter(|g| g.stays() && !lay.contains(&(g.x, g.y))).count();
        }
        println!("run {run}: {kicked} tiles, {bits} bits lie elsewhere");
        assert!(kicked > 0 && bits > 0 || !run && kicked == 0 && bits == 0);
    }
}

/// Everything of a tile that can be seen: its cells, and the bits on it.
fn shows(w: &World, tile: u32) -> (Vec<(u32, Stuff, u32)>, Vec<(u32, u32, u32, [u8; 3], Stuff)>) {
    let wide = w.floor.w;
    let on = |at: u32| (at as i32 / (wide * CELLS) / CELLS * wide + at as i32 % (wide * CELLS) / CELLS) as u32 == tile;
    let cell = |c: &gem_core::wet::Cell| (c.at, c.stuff, c.deep.to_bits());
    let bit = |g: &gem_core::ether::Grain| (g.x.to_bits(), g.y.to_bits(), g.h.to_bits(), g.rgb, g.stuff);
    let (mut cells, mut bits) = match w.floor.crumbs.on(tile as usize) {
        // With whatever lies there beside it already, such as blood.
        Some(s) => (s.cells(&w.floor).iter().chain(w.pools.cells.iter().filter(|c| on(c.at))).map(cell).collect::<Vec<_>>(), s.bits(&w.floor).iter().map(bit).collect::<Vec<_>>()),
        None => (w.pools.cells.iter().filter(|c| on(c.at)).map(cell).collect(), w.grains.iter().filter(|g| w.floor.idx(g.x, g.y) as u32 == tile).map(bit).collect()),
    };
    cells.sort_by_key(|c| c.0);
    bits.sort_by_key(|b| (b.0, b.1));
    (cells, bits)
}

#[test]
fn nothing_about_it_is_different_at_the_moment_it_becomes_real() {
    let mut of = std::collections::BTreeMap::new();
    for seed in [2, 5, 7, 12, 23] {
        let mut w = floor(seed);
        let tiles: Vec<u32> = w.floor.crumbs.lie.iter().map(|s| s.tile).step_by(29).collect();
        for &t in &tiles {
            let was = shows(&w, t);
            w.lab_crumbs((t as i32 % w.floor.w) as f32 + 0.5, (t as i32 / w.floor.w) as f32 + 0.5);
            assert!(w.floor.crumbs.on(t as usize).is_none());
            assert_eq!(was, shows(&w, t), "seed {seed} tile {t}");
            for b in was.1 { *of.entry(format!("{:?}", b.4)).or_insert(0) += 1; }
        }
        w.audit().unwrap();
        // The bits lie there for good, and nobody is given them for looking at them.
        let bits = |w: &World| w.grains.iter().filter(|g| g.stays()).count() + w.floor.crumbs.lie.iter().map(|s| s.bits(&w.floor).len()).sum::<usize>();
        let (had, lay) = (bits(&w), w.floor.crumbs.lie.len());
        wait(&mut w, 32.);
        assert_eq!(bits(&w), had, "seed {seed}");
        // A heap may slide on to the next tile and make that real as well, and it ends there.
        let more = lay - w.floor.crumbs.lie.len();
        assert!(more <= tiles.len() / 6, "seed {seed}: {} tiles were touched, and {more} more came of it", tiles.len());
    }
    println!("{of:?}");
    assert!(of.len() > 1, "of what the walls are of: {of:?}");
}

#[test]
fn what_comes_to_lie_on_it_makes_one_heap_with_it() {
    for (stuff, one) in [(Stuff::Gravel, true), (Stuff::Water, false)] {
        let mut w = floor(7);
        let s = *w.floor.crumbs.lie.iter().find(|s| s.of == Stuff::Gravel && !s.bits(&w.floor).is_empty()).expect("chips of stone");
        let (had, bits) = (untouched(&w, s.tile), s.bits(&w.floor).len());
        let (x, y) = w.pools.spot(s.cells(&w.floor)[0].at);
        w.lab_strew(stuff, x, y, tuning::wet::DROP);
        w.step(&Input::default());
        assert_eq!(w.floor.crumbs.on(s.tile as usize).is_none(), one, "{stuff:?}");
        if one {
            let is = w.pools.on(s.tile as i32 % w.floor.w, s.tile as i32 / w.floor.w, |k| k == stuff);
            assert!((is - had - tuning::wet::DROP).abs() < 0.03, "{had} and a drop is {is}");
            assert_eq!(shows(&w, s.tile).1.len(), bits, "and the chips are there yet");
        }
    }
}

#[test]
fn a_creature_kicks_it_on_only_near_the_player() {
    for near in [true, false] {
        let mut kicked = 0;
        for seed in [2, 5, 7, 12, 23] {
            let mut w = floor(seed);
            let tiles = w.floor.crumbs.lie.len();
            let s = w.floor.crumbs.lie.iter().max_by(|a, b| untouched(&w, a.tile).total_cmp(&untouched(&w, b.tile))).unwrap().tile as i32;
            let (x, y) = ((s % w.floor.w) as f32 + 0.5, (s / w.floor.w) as f32 + 0.5);
            let far = w.floor.rooms.iter().map(|r| (r.x as f32 + 1.5, r.y as f32 + 1.5)).max_by(|a, b| (a.0 - x).hypot(a.1 - y).total_cmp(&(b.0 - x).hypot(b.1 - y))).unwrap();
            if !near { w.lab_stand(far.0, far.1); } else { w.lab_stand(x, y); }
            w.lab_guard(x, y, false);
            // It is carried over the edge of the tile as fast as one runs.
            let m = &mut w.mobs[0];
            (m.x, m.y, m.px, m.py, m.moving) = (x, y, x - 0.1, y, true);
            (m.x, m.px) = (x.floor() + 0.02, x.floor() - 0.06);
            w.lab_kicks();
            kicked += tiles - w.floor.crumbs.lie.len();
        }
        println!("near {near}: {kicked} tiles");
        assert_eq!(kicked > 0, near);
    }
}

/// Dust of stone that is in the air yet, in grains.
fn hangs(w: &World) -> f32 { let k = smoke::kind_of(Stuff::Stone).unwrap(); ((w.smoke.came[k] - w.smoke.lost[k]) * tuning::gas::DUST_GRAINS as f64) as f32 }
/// How much is out of all walls by the marks in them, and out of the paving under and over them, and how much of that lies about, in
/// grains: in heaps or as dust over them, and as chips. Boards and what else leaves no gravel are not asked about: they splinter.
fn struck(w: &World) -> (f32, f32, usize) {
    let grain = GRAIN.powi(3);
    let out = w.building.marked.iter().filter(|m| crumbles(w.floor.faced(w.floor.idx(m.x as f32, m.y as f32))) == Some(Stuff::Gravel)).flat_map(|m| &m.chips).map(|c| (c.r.powi(3) * std::f32::consts::PI * 2. / 3. / grain).round()).sum::<f32>();
    let paving = w.floor.paving_cuts().map(|(i, roof, cuts)| {
        let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
        let beds = if roof { w.floor.overhead(x, y) } else { w.floor.flags(x, y) };
        cuts.iter().filter(|c| !beds.iter().any(|b| !b.beam && b.holds(c[0], c[1]) && crumbles(b.of) != Some(Stuff::Gravel))).map(|c| c[2]).sum::<i32>()
    }).sum::<i32>() as f32;
    (out + paving, w.pools.all_of(Stuff::Gravel) / (grain * (CELLS * CELLS) as f32 / tuning::heaps::HIGH) + hangs(w), w.grains.iter().filter(|g| g.stays() && crumbles(g.stuff) == Some(Stuff::Gravel)).count())
}
/// The blocks that are out of their walls, by tile and number, and how many grains of stone the blocks that lie about show.
fn left_walls(w: &World) -> (std::collections::BTreeSet<(i32, i32, u16)>, usize) {
    let lie = w.lost.iter().filter(|l| l.figure == gem_matter::Figure::Block).flat_map(|l| &l.body.skin).filter(|s| s.held && crumbles(s.stuff) == Some(Stuff::Gravel)).count();
    (w.floor.walls.of.iter().flat_map(|t| t.blocks.iter().filter(|b| !b.there).map(|b| (t.x, t.y, b.key))).collect(), lie)
}
/// How many grains of stone came out of walls since `was` and are gravel: all of a stone that found no room to lie as one. One that did
/// adds to the stone that lies about, and one that breaks there does not. It is asked after every step.
fn to_gravel(w: &World, was: &mut (std::collections::BTreeSet<(i32, i32, u16)>, usize)) -> i32 {
    let now = left_walls(w);
    let grains = w.floor.walls.of.iter().flat_map(|t| t.blocks.iter().map(move |b| ((t.x, t.y, b.key), b)))
        .filter(|(k, b)| crumbles(b.of) == Some(Stuff::Gravel) && now.0.contains(k) && !was.0.contains(k))
        .map(|(_, b)| (0..3).map(|k| (b.to[k] - b.from[k]) as i32).product::<i32>()).sum();
    let fell = now.1 > was.1;
    *was = now;
    if fell { 0 } else { grains }
}
/// In the lab before its western wall, looking at it.
fn at_a_wall() -> (World, Option<f32>) { let mut w = World::lab(5); w.mobs.clear(); w.building.weak.clear(); (w.player.x, w.player.y) = (3.2, 8.5); (w, Some(std::f32::consts::PI)) }
fn strikes(w: &mut World, aim: Option<f32>) { w.step(&Input { aim, attack: true, ..Default::default() }); for _ in 0..50 { w.player.lives = 9; w.step(&Input { aim, ..Default::default() }); } }

#[test]
fn what_is_struck_out_of_a_wall_lies_at_its_foot_and_no_more_than_that() {
    // Whoever has all they can carry takes none of it.
    let (mut w, aim) = at_a_wall();
    for s in Stuff::ALL { w.lab_store(s, 600); }
    for _ in 0..3 { strikes(&mut w, aim); }
    let (out, lies, chips) = struck(&w);
    println!("{out} grains out of the wall, {lies:.1} in the heap and {chips} beside it");
    assert!(out > 20. && chips > 0 && (out - lies - chips as f32).abs() < 3., "{out} are out, {lies} and {chips} are there");
    // And a bomb.
    let bomb = w.floor.add_thing(ThingKind::Bomb, 2.6, 5.5, 0);
    (bomb.on, bomb.t) = (true, 0.05);
    wait(&mut w, 4.);
    let (more, lies, chips) = struck(&w);
    println!("{more} after a bomb, {lies:.1} and {chips}");
    assert!(more > out * 5. && (more - lies - chips as f32).abs() < more * 0.02, "{more} are out, {lies} and {chips} are there");
    // Nobody took a chip, and in the end they are of the heap. The floor that the bomb cracked gives by then, and what lay on it goes down.
    let used = |w: &World| w.pools.gone(Stuff::Gravel, flow::Why::Used) / (GRAIN.powi(3) * (CELLS * CELLS) as f32 / tuning::heaps::HIGH);
    let had = used(&w);
    wait(&mut w, tuning::drifts::SETTLES * 1.6);
    let ((_, all, left), down) = (struck(&w), used(&w) - had);
    println!("{down:.1} of it went down a hole");
    assert!(down == 0. || w.ways_down().next().is_some(), "{down} are gone, and there is no hole");
    assert!(left == 0 && (all + down - lies - chips as f32).abs() < 1., "{left} chips left; {all} and {down} below, of {lies} and {chips}");
}

#[test]
fn a_chip_is_taken_up_as_what_it_is_and_costs_nothing() {
    let (mut w, aim) = at_a_wall();
    let has = |w: &World| Stuff::ALL.iter().map(|s| w.player.craft.store.of(*s) as usize).sum::<usize>();
    let (had, ether) = (has(&w), 20.);
    w.player.ether = ether;
    strikes(&mut w, aim);
    let of: Vec<Stuff> = w.grains.iter().filter(|g| g.stays()).map(|g| g.stuff).collect();
    for _ in 0..180 { w.player.lives = 9; w.player.ether = w.player.ether.max(ether - 0.5); w.step(&Input { aim, ..Default::default() }); }
    let got = has(&w) - had;
    println!("{of:?} lay there, {got} taken");
    assert!(got > 0 && w.grains.iter().all(|g| !g.stays()));
    // Other dust lay about there as well.
    let (out, lies, _) = struck(&w);
    assert!(out - lies > 2.5 && out - lies <= got as f32 + 1., "what is in the store is not in the heap: {out} are out, {lies} lie there, {got} taken");
}
