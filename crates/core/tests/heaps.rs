//! What pours heaps up, slides where it is too steep, and none of it is lost.

use gem_core::bot::Bot;
use gem_core::map::{self, Floor, ThingKind, Tile};
use gem_core::play::check;
use gem_core::tuning::{heaps::HIGH, wet::CELLS};
use gem_core::*;
use gem_matter::{Stuff, bank::rests};

/// The flattest first.
const HEAPS: [Stuff; 4] = [Stuff::Sand, Stuff::Clay, Stuff::Gravel, Stuff::Earth];
fn bare() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn balanced(w: &World, s: Stuff) { let (is, owed) = (w.pools.all_of(s), w.pools.owed(s)); assert!((is - owed).abs() < 0.02 + owed * 0.001, "{s:?}: {is} there, {owed} in the books"); }
/// The steepest there is between two cells side by side that both have some, and how high and how wide the whole is, in tiles.
fn shape(w: &World, s: Stuff) -> (f32, f32, f32) {
    let on: Vec<_> = w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| (w.pools.spot(c.at), c.deep * HIGH)).collect();
    let beside = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1.1 / CELLS as f32;
    let steep = on.iter().flat_map(|a| on.iter().filter(|b| beside(a.0, b.0)).map(|b| (a.1 - b.1) * CELLS as f32)).fold(0., f32::max);
    let wide = on.iter().map(|a| a.0.0).fold(f32::MIN, f32::max) - on.iter().map(|a| a.0.0).fold(f32::MAX, f32::min);
    (steep, on.iter().map(|a| a.1).fold(0., f32::max), wide)
}

#[test]
fn a_heap_lies_as_steep_as_its_stuff_rests_and_no_steeper() {
    let mut high = vec![];
    for s in HEAPS {
        let mut w = bare();
        for _ in 0..2 { w.lab_pour(s, 9.5, 6.5); wait(&mut w, 1.); }
        wait(&mut w, 12.);
        let (steep, top, wide) = shape(&w, s);
        println!("{s:?}: {steep:.2} steep, {top:.2} high, {wide:.2} wide, {} awake, {:.1} of it", w.pools.awake(), w.pools.all_of(s));
        assert!(steep <= rests(s).unwrap() + 0.05 && steep > rests(s).unwrap() * 0.7, "{s:?} lies at {steep}");
        assert_eq!(w.pools.awake(), 0, "{s:?} comes to rest");
        balanced(&w, s);
        high.push(top);
    }
    assert!(high.windows(2).all(|h| h[0] < h[1]), "sand lies flattest and earth steepest: {high:?}");
}

#[test]
fn a_heap_falls_over_the_edge_of_a_floor_and_does_not_climb_it() {
    for (from, falls) in [(8.8, true), (10.6, false)] {
        let mut w = bare();
        for y in 3..11 { for x in 9..14 { let i = w.floor.idx(x as f32 + 1., y as f32); if w.floor.tiles[i] == Tile::Floor { w.floor.ground[i] = -1.; } } }
        for _ in 0..4 { w.lab_pour(Stuff::Sand, from, 6.5); wait(&mut w, 1.); }
        wait(&mut w, 10.);
        let (up, down) = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Sand).fold((0., 0.), |a, c| { let p = w.pools.spot(c.at); if w.floor.bare_at(p.0, p.1) < -0.5 { (a.0, a.1 + c.deep) } else { (a.0 + c.deep, a.1) } });
        println!("from {from}: {up} above, {down} below");
        assert!(if falls { down > 0.5 && up > 0.5 } else { up == 0. && down > 1. }, "from {from}: {up} above, {down} below");
        balanced(&w, Stuff::Sand);
    }
}

/// Earth that gets wet at its foot runs out wide, and sand holds together.
#[test]
fn water_makes_earth_slump_and_not_sand() {
    let wide = |s: Stuff, wet: bool| {
        let mut w = bare();
        for _ in 0..2 { w.lab_pour(s, 9.5, 6.5); wait(&mut w, 1.); }
        wait(&mut w, 8.);
        for k in 0..12 { if wet { let a = k as f32 * 0.52; w.lab_pour(Stuff::Water, 9.5 + a.cos() * 1.3, 6.5 + a.sin() * 1.3); } wait(&mut w, 0.5); }
        wait(&mut w, 4.);
        balanced(&w, s);
        // Not what lies before a torn wall elsewhere.
        w.pools.cells.retain(|c| { let k = CELLS as u32 * w.floor.w as u32; ((c.at % k) as f32 / CELLS as f32 - 9.5).hypot((c.at / k) as f32 / CELLS as f32 - 6.5) < 3. });
        shape(&w, s).1
    };
    let (dry, wet) = (wide(Stuff::Earth, false), wide(Stuff::Earth, true));
    println!("earth {dry:.2} high dry and {wet:.2} wet");
    assert!(wet < dry * 0.85, "{dry} {wet}");
    let (dry, wet) = (wide(Stuff::Sand, false), wide(Stuff::Sand, true));
    assert!(wet > dry * 0.95, "{dry} {wet}");
}

#[test]
fn a_heap_on_a_fire_puts_it_out_without_steam_and_stays() {
    for s in HEAPS {
        let mut w = bare();
        w.lab_light(9.5, 6.5);
        wait(&mut w, 0.5);
        assert_eq!(w.fires.len(), 1);
        w.lab_pour(s, 9.5, 6.5);
        wait(&mut w, 1.);
        assert!(w.fires.iter().all(|f| f.fuel <= 0.), "{s:?}: {:?}", w.fires);
        balanced(&w, s);
        assert!(w.pools.all_of(s) > 5.9);
    }
}

/// Whoever walks over one gets over it, and out of it again.
#[test]
fn nobody_is_held_by_a_heap() {
    let mut w = bare();
    for _ in 0..5 { w.lab_pour(Stuff::Earth, 9.5, 6.5); wait(&mut w, 1.); }
    (w.player.x, w.player.y) = (9.5, 9.);
    for _ in 0..150 { w.player.lives = 9; w.step(&Input { my: -1., aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() }); }
    assert!(w.player.y < 4.5, "at {}", w.player.y);
}

/// Seconds to walk straight from one place to within a step and a half of another, for the player or a Bonehand after them.
/// None if they are not there after thrice as long as it takes over bare ground.
fn walks(w: &World, bone: bool, from: (f32, f32), to: (f32, f32)) -> Option<f32> {
    let mut w = w.clone();
    let id = w.lab_beast(map::MobKind::Bonehand, from.0, from.1);
    if !bone { w.mobs.clear(); }
    let me = if bone { to } else { from };
    (w.player.x, w.player.y, w.player.px, w.player.py) = (me.0, me.1, me.0, me.1);
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let d = dx.hypot(dy);
    for k in 0..(d * 60.) as u32 {
        w.player.lives = 9;
        let at = if bone {
            // The player keeps still, and is known to be there.
            (w.player.x, w.player.y, w.player.vx, w.player.vy) = (to.0, to.1, 0., 0.);
            let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
            if matches!(m.mode, Mode::Sleep) { m.set(Mode::Chase); }
            m.timer = 9.;
            (m.x, m.y)
        } else { (w.player.x, w.player.y) };
        if (at.0 - to.0).hypot(at.1 - to.1) < 1.5 { return Some(k as f32 / 60.); }
        let go = if bone { (0., 0.) } else { ((to.0 - at.0) / d, (to.1 - at.1) / d) };
        w.step(&Input { mx: go.0, my: go.1, aim: Some(dy.atan2(dx)), ..Default::default() });
    }
    None
}

/// An empty lab with a two tile passage where feet cannot go round a heap.
fn heap_floor(passage: bool) -> Floor {
    let mut floor = Floor::lab(5);
    floor.things.clear();
    floor.spawns.clear();
    if passage {
        for y in 2..12 { for x in 5..14 {
            if y != 6 && y != 7 {
                let i = (y * floor.w + x) as usize;
                (floor.tiles[i], floor.room_at[i], floor.flags[i]) = (Tile::Wall, -1, map::SOLID | map::OPAQUE);
            }
        } }
    }
    floor
}

/// Heaps lie where walls are, so they are met in corners and in passages, where there is no way round them.
#[test]
fn nobody_is_caught_by_a_heap_in_a_corner_or_a_passage() {
    let corner: [((f32, f32), (f32, f32)); 4] = [((2.5, 8.5), (2.5, 2.5)), ((8.5, 2.5), (2.5, 2.5)), ((7.5, 7.5), (2.5, 2.5)), ((2.5, 6.5), (6.5, 2.5))];
    let passage: [((f32, f32), (f32, f32)); 4] = [((5.5, 6.5), (13.5, 6.5)), ((5.5, 7.5), (13.5, 7.5)), ((5.5, 6.5), (13.5, 7.5)), ((5.5, 7.), (13.5, 7.))];
    for tall in [false, true] { for (place, heap, ways) in [("corner", (2.4, 2.4), corner), ("passage", (9.5, 6.3), passage), ("passage", (9.5, 7.), passage)] {
        let mut bare = World::lab_on(heap_floor(place == "passage"));
        bare.mobs.clear();
        bare.floor.tall = tall;
        let mut w = bare.clone();
        (w.player.x, w.player.y) = (15.5, 10.5);
        for _ in 0..5 { w.lab_pour(Stuff::Earth, heap.0, heap.1); wait(&mut w, 1.); }
        wait(&mut w, 8.);
        let top = w.floor.ground_at(heap.0, heap.1) - w.floor.bare_at(heap.0, heap.1);
        assert!(top > 0.4, "{place}: only {top} high");
        for (a, b) in ways { for (from, to) in [(a, b), (b, a)] { for bone in [false, true] {
            let who = if bone { "a Bonehand" } else { "the player" };
            let (free, over) = (walks(&bare, bone, from, to), walks(&w, bone, from, to));
            println!("{place} {top:.2} high, levels {tall}: {who} {from:?} to {to:?} in {over:?}, bare {free:?}");
            let (free, over) = (free.unwrap_or_else(|| panic!("{who} does not cross the bare {place}")), over.unwrap_or_else(|| panic!("{who} is caught in the {place}, {from:?} to {to:?}")));
            assert!(over < free * 2. + 0.5, "{who} in the {place}, {from:?} to {to:?}: {over} for {free}");
        } } }
    } }
}

fn put_delver(world: &mut World, (x, y): (f32, f32)) {
    let player = &mut world.player;
    (player.x, player.y, player.px, player.py, player.vx, player.vy) = (x, y, x, y, 0., 0.);
}

/// The heap settles in the passage with the delver clear of it.
fn heap_in_passage(bare: &World, stuff: Stuff, pours: u32, wet: bool) -> World {
    let mut world = bare.clone();
    put_delver(&mut world, (2.5, 10.5));
    for _ in 0..pours {
        for y in [6.3, 7., 7.7] { world.lab_pour(stuff, 9.5, y); }
        for _ in 0..40 { world.step(&Input::default()); }
    }
    if wet {
        for y in [6.5, 7.5] { for x in [8.5, 10.5] { world.lab_pour(Stuff::Water, x, y); } }
    }
    for _ in 0..480 { world.step(&Input::default()); }
    world.events.clear();
    world
}

/// Seconds to collect the gem, the longest spent within a tile of one place, and the highest point reached.
fn takes_gem(world: &World, from: (f32, f32), seconds: f32) -> Result<(f32, f32, f32), String> {
    let (mut world, mut bot) = (world.clone(), Bot::new(true));
    put_delver(&mut world, from);
    let (began, lives, gems) = (world.time, world.player.lives, world.player.gems);
    let (mut spot, mut since, mut longest) = (from, began, 0f32);
    let mut top = 0f32;
    for step in 0..(seconds * 60.) as u32 {
        let input = bot.play(&world);
        world.step(&input);
        top = top.max(world.player.z);
        check::step(&world)?;
        if step % 60 == 0 { world.audit()?; }
        if (world.player.x - spot.0).hypot(world.player.y - spot.1) > 1. {
            (spot, since) = ((world.player.x, world.player.y), world.time);
        }
        longest = longest.max(world.time - since);
        if world.floor.things.iter().all(|thing| thing.kind != ThingKind::Gem || thing.gone) {
            if world.player.lives != lives { return Err("it cost a life".into()); }
            if world.player.gems != gems + 1 { return Err("the gem disappeared without being collected".into()); }
            return Ok((world.time - began, longest, top));
        }
    }
    Err(format!("not in {seconds} s, held {longest:.1} s. At {:.1},{:.1}, {}; it wants {}", world.player.x, world.player.y, world.notice, bot.goal_text(&world)))
}

#[test]
fn whoever_plays_gets_over_and_out_of_whatever_lies_in_the_way() {
    let heaps: Vec<Stuff> = Stuff::ALL.into_iter().filter(|&stuff| rests(stuff).is_some()).collect();
    assert!(heaps.contains(&Stuff::Earth) && heaps.contains(&Stuff::Sand));
    // Start before the heap, inside it, and beside the wall it touches.
    let starts = [(3.5, 6.5), (3.5, 9.5), (9.5, 6.5), (9.5, 7.6), (8.6, 6.4)];
    let mut failures = vec![];
    for levels in [false, true] {
        let mut bare = World::lab_on(heap_floor(true));
        bare.mobs.clear();
        bare.floor.tall = levels;
        bare.floor.add_thing(ThingKind::Gem, 16.5, 6.5, 0);
        let free = starts.map(|from| takes_gem(&bare, from, 20.).unwrap_or_else(|why| panic!("bare passage, levels {levels}, from {from:?}: {why}")).0);
        for &stuff in &heaps { for (pours, wet) in [(3, false), (8, false), (3, true), (8, true)] {
            let world = heap_in_passage(&bare, stuff, pours, wet);
            let high = [6.3, 7., 7.7].map(|y| world.floor.ground_at(9.5, y) - world.floor.bare_at(9.5, y));
            for (from, free) in starts.into_iter().zip(free) {
                let case = format!("{stuff:?}, {pours} pours, {high:.2?} high, wet {wet}, levels {levels}, from {from:?}");
                match takes_gem(&world, from, 60.) {
                    Ok((time, held, top)) => {
                        if time > free * 3. + 3. { failures.push(format!("{case}: {time:.1} s instead of {free:.1} s bare, held {held:.1} s")); }
                        if levels && top < high.into_iter().fold(9., f32::min) * 0.5 {
                            failures.push(format!("{case}: never stood higher than {top:.2}"));
                        }
                    }
                    Err(why) => failures.push(format!("{case}: {why}")),
                }
            }
        } }
    }
    assert!(failures.is_empty(), "{} were held:\n{}", failures.len(), failures.join("\n"));
}

/// Nothing says so anywhere: the fire makes the hole, the barrel runs out of it, and what runs out lies on the fire.
#[test]
fn a_barrel_of_sand_that_burns_puts_the_fire_out() {
    let mut w = bare();
    let i = w.floor.things.iter().position(|t| t.kind == map::ThingKind::Barrel).expect("a barrel in the lab");
    w.floor.things[i].n = props::barrel_of(Stuff::Sand);
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    let mut out = 0.;
    for _ in 0..40 { if w.pools.all_of(Stuff::Sand) < 1. { w.lab_light(x, y); } wait(&mut w, 0.5); out = w.pools.all_of(Stuff::Sand); }
    println!("{out} of sand, {} fires", w.fires.len());
    assert!(out > 20. && w.pools.on(x as i32, y as i32, |s| s == Stuff::Sand) > 3. && w.fires.iter().all(|f| f.fuel <= 0.));
    balanced(&w, Stuff::Sand);
}

#[test]
fn the_yard_has_its_heaps_and_they_lie_still() {
    let mut w = World::above(3, Delver::ALL[0]);
    // Under one of them may be a little that came off the house, and it comes to rest on that first.
    wait(&mut w, 3.);
    let piles = w.floor.yard_heaps();
    assert_eq!(piles.len(), 3);
    let had: Vec<_> = piles.iter().map(|pile| {
        let all = w.pools.all_of(pile.stuff);
        assert!((-0.1..8.).contains(&(all - pile.much)), "{:?} {all}", pile.stuff);
        all
    }).collect();
    wait(&mut w, 15.);
    for (pile, had) in piles.iter().zip(had) {
        println!("{:?} {:?}", pile.stuff, shape(&w, pile.stuff));
        assert!((w.pools.all_of(pile.stuff) - had).abs() < 0.2, "{:?} {}", pile.stuff, w.pools.all_of(pile.stuff));
    }
    assert_eq!(w.pools.awake(), 0);
}

#[test]
fn the_yard_sets_its_stockpiles_beside_work_and_out_of_traffic() {
    let mut plans = std::collections::BTreeSet::new();
    for seed in gem_asked::seeds(24) {
        let floor = Floor::land(seed);
        let piles = floor.yard_heaps();
        assert_eq!(piles, floor.yard_heaps(), "{seed}: changed on the same floor");
        assert_eq!(piles.len(), 3, "{seed}: work without supplies");
        for (pile, material) in piles.iter().zip([Stuff::Sand, Stuff::Gravel, Stuff::Earth]) {
            assert_eq!(pile.stuff, material);
            assert!(floor.under_sky(pile.x, pile.y) && floor.room_of(pile.x, pile.y) == land::Spot::Yard as i32);
            assert!((pile.x - 56.).abs() >= 2. && pile.much > 8.);
            assert!(floor.things.iter().all(|t| { let (dx, dy) = (pile.x - t.x, pile.y - t.y); dx * dx + dy * dy >= 1.15 * 1.15 }));
        }
        plans.insert(piles.iter().map(|pile| (pile.x as i32, pile.y as i32)).collect::<Vec<_>>());
    }
    assert!(plans.len() >= 3, "the same stockpiles were laid everywhere");
}

/// What a hand can be laid on is there for everybody: feet go up it, a line stops in it, and over it one sees.
#[test]
fn a_heap_bears_feet_and_stops_what_flies_into_it() {
    let mut w = bare();
    w.floor.tall = true;
    for _ in 0..5 { w.lab_pour(Stuff::Earth, 9.5, 6.5); wait(&mut w, 1.); }
    wait(&mut w, 8.);
    let g = w.floor.bare_at(9.5, 6.5);
    let top = w.floor.ground_at(9.5, 6.5) - g;
    assert!(top > 0.4 && (top - w.heaped(9.5, 6.5)).abs() < 0.15, "{top} high, and {} of it there", w.heaped(9.5, 6.5));
    let line = |z: f32| nav::sees(&w.floor, (9.5, 9.8, g + z), (9.5, 3.8, g + z), false);
    assert!(!line(top * 0.6) && line(top + 0.1), "{top} high");
    assert!(nav::flight(&w.floor, (9.5, 9.8, g + top * 0.6), -std::f32::consts::FRAC_PI_2, 0., 6.) < 3.4);
    (w.player.x, w.player.y) = (9.5, 9.5);
    let mut high = 0f32;
    for _ in 0..150 { w.player.lives = 9; w.step(&Input { my: -1., aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() }); assert!((w.player.z - w.floor.ground_at(w.player.x, w.player.y)).abs() < 0.3); high = high.max(w.player.z - g); }
    assert!(high > top * 0.8 && w.player.y < 5., "up to {high} of {top}, at {}", w.player.y);
}

#[test]
fn the_bed_of_a_tear_survives_as_loose_grains_and_resumes() {
    for (seed, depth) in [(2, 3), (7, 2)] {
        let w = World::lab_on(Floor::generate(seed, depth, Default::default()));
        let f = &w.floor;
        let back = World::save_unpack(&w.save_pack()).0.expect("read the opened floor");
        let mut banks = 0;
        for t in form::torn(f) {
            let (dx, dy) = gem_core::building::SIDES[t.side];
            let wall = f.walls.at(t.x - dx, t.y - dy);
            if wall.is_none_or(|wall| !f.walls.bitten(wall)) { continue; }
            let (x, y) = (t.x as f32 + 0.5 - dx as f32 * 0.3, t.y as f32 + 0.5 - dy as f32 * 0.3);
            let Some((of, _)) = w.pools.at(x, y).filter(|(of, _)| gem_matter::bank::rests(*of).is_some()) else { continue };
            let center = |a: f32| ((a * CELLS as f32).floor() + 0.5) / CELLS as f32;
            let at = w.pools.cells.iter().find(|c| w.pools.spot(c.at) == (center(x), center(y))).unwrap().at;
            assert_eq!(w.pools.at(x, y), back.pools.at(x, y));
            assert_eq!(w.pools.beneath(at), back.pools.beneath(at));
            assert_eq!(w.pools.all_of(of), back.pools.all_of(of));
            banks += 1;
        }
        assert!(banks > 0, "seed {seed}, floor {depth} has spoil before a saved tear");
        back.audit().unwrap();
    }
}

/// Spoil from torn walls settles before play and leaves the ways through a floor clear.
#[test]
fn earth_that_came_through_a_wall_lies_there_and_shuts_no_way() {
    let (mut heaps, mut tall, mut high, mut torn, mut covered) = (0, 0, vec![], 0, 0);
    for seed in gem_asked::among(1..25) { for depth in 1..4 {
        let mut f = Floor::generate(seed, depth, Default::default());
        let was = heights::Feet::of(&{ f.tall = true; f.clone() }).unwrap();
        let w = World::lab_on(f);
        // Count walls that actually lost material, including shallow cuts.
        let holes: Vec<_> = form::torn(&w.floor).into_iter().filter(|t| {
            let (dx, dy) = gem_core::building::SIDES[t.side];
            w.floor.walls.at(t.x - dx, t.y - dy).is_some_and(|wall| w.floor.walls.bitten(wall))
        }).collect();
        torn += holes.len();
        covered += holes.iter().filter(|t| { let (u, v) = [(0.12, 0.5), (0.5, 0.12), (0.88, 0.5), (0.5, 0.88)][t.side]; w.heaped(t.x as f32 + u, t.y as f32 + v) > 0.12 }).count();
        let on: Vec<f32> = (0..w.floor.tiles.len()).map(|i| { let (x, y) = ((i as i32 % w.floor.w) as f32, (i as i32 / w.floor.w) as f32); (0..16).map(|k| { let p = (x + (k % 4) as f32 / 4. + 0.12, y + (k / 4) as f32 / 4. + 0.12); w.floor.ground_at(p.0, p.1) - w.floor.bare_at(p.0, p.1) }).fold(0., f32::max) }).collect();
        let top = on.iter().copied().fold(0., f32::max);
        if top > 0.25 { heaps += 1; high.push(top); tall += Floor::generate(seed, depth, Default::default()).tall as i32; }
        assert!(heights::Feet::of(&w.floor).unwrap().ways == was.ways, "seed {seed} depth {depth}: a way is shut");
    } }
    high.sort_by(f32::total_cmp);
    println!("{torn} tiles torn, {covered} with earth before them; earth over .25 on {heaps} of 72 floors, {tall} of them with levels; {:?} high", (high.first(), high.get(high.len() / 2), high.last()));
    if gem_asked::all("how many there are of all the seeds") { assert!(heaps > 10 && *high.last().unwrap() > 0.5); }
    if gem_asked::all("how many there are of all the seeds") { assert!(covered * 2 > torn, "{covered} of {torn}"); }
}

/// On a floor without levels a ball goes where it is pointed, high or low, but not through a heap at a rat behind it.
#[test]
fn a_heap_covers_what_is_low_behind_it() {
    let hit = |much: usize, kind: map::MobKind| {
        let mut w = bare();
        assert!(!w.floor.tall);
        for _ in 0..much { w.lab_pour(Stuff::Earth, 9.5, 6.5); wait(&mut w, 1.); }
        wait(&mut w, 4.);
        (w.player.x, w.player.y, w.player.charges) = (9.5, 10.5, 20);
        w.player.weapon = data::Weapon::Pistol;
        w.player.weapons = vec![data::Weapon::Pistol];
        let id = w.lab_beast(kind, 9.5, 4.9);
        // Up and about: who sleeps lies low.
        w.mobs.iter_mut().find(|m| m.id == id).unwrap().set(Mode::Idle);
        let lives = |w: &World| w.mobs.iter().find(|m| m.id == id && m.fightable()).map_or(0, |m| m.hp);
        let was = lives(&w);
        w.step(&Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
        for _ in 0..4 { w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() }); }
        lives(&w) < was
    };
    println!("{:?}", [0, 2].map(|n| [map::MobKind::Rat, map::MobKind::Bonehand].map(|k| hit(n, k))));
    assert!(hit(0, map::MobKind::Rat) && !hit(2, map::MobKind::Rat), "a rat");
    assert!(hit(0, map::MobKind::Bonehand) && hit(2, map::MobKind::Bonehand), "whoever stands higher");
}

/// A fire that is kept up beside a heap of clay bakes what is near it, and that stays brick when the fire is long out.
#[test]
fn clay_beside_a_long_fire_is_brick_for_good() {
    let mut w = bare();
    w.lab_pour(Stuff::Clay, 9.5, 6.5);
    wait(&mut w, 4.);
    let burn = |w: &mut World, secs: usize| for _ in 0..secs { if w.fires.is_empty() { w.lab_pour(Stuff::Oil, 9.5, 5.); w.lab_light(9.5, 5.); } wait(w, 1.); };
    let all = w.pools.all_of(Stuff::Clay);
    burn(&mut w, 15);
    assert_eq!(w.pools.all_of(Stuff::Brick), 0., "it takes longer");
    burn(&mut w, 75);
    let (brick, clay) = (w.pools.all_of(Stuff::Brick), w.pools.all_of(Stuff::Clay));
    println!("{all} of clay: {brick} is brick, {clay} is not");
    assert!(brick > 0.5 && clay > 0. && (brick + clay - all).abs() < 0.02, "{brick} {clay} {all}");
    for s in [Stuff::Clay, Stuff::Brick] { balanced(&w, s); }
    let lie = |w: &World| { let mut v: Vec<_> = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Brick).map(|c| (c.at, c.deep.to_bits())).collect(); v.sort(); v };
    let was = lie(&w);
    // It stands there as high as the clay did, and is walked on.
    let (x, y) = w.pools.spot(was[0].0);
    assert!(w.heaped(x, y) > 0. && w.underfoot(x, y).stuff == Stuff::Brick);
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 5.); wait(&mut w, 10.); }
    assert_eq!(lie(&w), was, "neither water nor time makes clay of it");
}

/// While water stands about it on every side but the fire's, it only bursts.
#[test]
fn wet_clay_in_a_fire_bursts() {
    let mut w = bare();
    w.lab_pour(Stuff::Clay, 9.5, 6.5);
    wait(&mut w, 4.);
    let mut flew = 0;
    for k in 0..90 {
        if w.fires.is_empty() { w.lab_pour(Stuff::Oil, 9.5, 5.); w.lab_light(9.5, 5.); }
        if k % 10 == 0 { for (x, y) in [(9.5, 8.2), (8.1, 6.3), (10.9, 6.3)] { w.lab_pour(Stuff::Water, x, y); } }
        wait(&mut w, 1.);
        flew += w.grains.iter().filter(|g| g.stuff == Stuff::Clay).count();
    }
    println!("{flew} grains flew, {} is brick", w.pools.all_of(Stuff::Brick));
    assert!(flew > 0, "none of it came off");
    assert!(w.pools.all_of(Stuff::Brick) < 0.5, "{}", w.pools.all_of(Stuff::Brick));
    balanced(&w, Stuff::Clay);
}

/// Bile that is poured over a heap of limestone runs down to its foot and eats into it from there, and each pays for the other.
#[test]
fn bile_eats_a_heap_of_limestone_and_both_are_less() {
    use gem_core::{bond::TILE, flow::Why, reacts::A_GRAIN};
    let used = |on: Stuff| {
        let mut w = bare();
        w.lab_pour(Stuff::Limestone, 9.5, 6.5);
        wait(&mut w, 6.);
        let had = w.pools.all_of(Stuff::Limestone);
        w.lab_pour(on, 9.5, 6.5);
        wait(&mut w, 8.);
        for s in [Stuff::Limestone, on] { balanced(&w, s); }
        let (heap, wet) = (w.pools.gone(Stuff::Limestone, Why::Used), w.pools.gone(on, Why::Used));
        println!("{on:?}: {heap} of {had} is eaten, for {wet} of it");
        assert!((had - heap - w.pools.all_of(Stuff::Limestone)).abs() < 0.001, "{on:?}: nothing else becomes of the heap");
        (heap, wet)
    };
    assert_eq!(used(Stuff::Water).0, 0., "water leaves it as it is");
    let (heap, wet) = used(Stuff::Bile);
    // So many grains there are in a full cell of it.
    let grains = heap * TILE.pow(3) as f32 / (CELLS * CELLS) as f32 * HIGH;
    assert!(heap > 0.1, "only {heap} is eaten");
    assert!((grains * A_GRAIN * 0.99..grains * A_GRAIN * 1.1).contains(&wet), "{grains} grains for {wet}");
}

/// As much of it as its row says, and no more: under what is left of the heap, or where that was.
#[test]
fn eaten_limestone_leaves_its_sand() {
    use gem_core::flow::Why;
    let (into, share) = Stuff::Limestone.kin().eaten.unwrap();
    let mut w = bare();
    w.lab_pour(Stuff::Limestone, 9.5, 6.5);
    wait(&mut w, 6.);
    assert_eq!((into, w.pools.all_of(into)), (Stuff::Sand, 0.));
    for _ in 0..3 { w.lab_pour(Stuff::Bile, 9.5, 6.5); wait(&mut w, 8.); }
    for s in [Stuff::Limestone, into] { balanced(&w, s); }
    let (heap, left) = (w.pools.gone(Stuff::Limestone, Why::Used), w.pools.all_of(into));
    println!("{heap} is eaten and leaves {left}");
    assert!(heap > 0.1 && (left - heap * share).abs() < heap * 0.01, "{left} of {heap}");
}
