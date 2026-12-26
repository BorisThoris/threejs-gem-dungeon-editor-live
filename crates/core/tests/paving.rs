//! Floors and roofs of built rooms: every stone has its place, and any tile tells the same ones.
use gem_core::map::*;
use gem_core::paving::*;
use gem_core::tuning::paving::*;
use gem_matter::blocks::PART;
use gem_matter::Stuff;
use std::collections::BTreeMap;

/// Every tile that was laid, on some floors, with what lies there.
fn each(roof: bool, mut look: impl FnMut(&Floor, i32, i32, Vec<Bed>)) {
    for seed in gem_asked::seeds(40) { let f = Floor::generate(seed.wrapping_mul(0x9e37_79b1), seed % 3 + 1, Options::default()); for r in 0..f.rooms.len() {
        let own: Vec<(i32, i32)> = (0..f.w * f.h).filter(|i| f.room_at[*i as usize] == r as i16).map(|i| (i % f.w, i / f.w)).collect();
        let Some(lay) = own.iter().find_map(|p| f.laid(p.0, p.1, roof)) else { continue };
        for (x, y) in own { let all = lay.beds(x, y); if !all.is_empty() { look(&f, x, y, all); } }
    }
    for i in (0..f.w * f.h).filter(|i| f.room_at[*i as usize] < 0) { let (x, y) = (i % f.w, i / f.w); if let Some(l) = f.laid(x, y, roof) { look(&f, x, y, l.beds(x, y)); } } }
}
/// One tile asked by itself says what the room says.
#[test]
fn a_tile_alone_is_as_in_its_room() {
    let mut n = 0;
    for roof in [false, true] { each(roof, |f, x, y, all| if (x * 7 + y * 13) % 29 == 0 { n += 1; assert_eq!(if roof { f.overhead(x, y) } else { f.flags(x, y) }, all); }); }
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 1000); }
}

#[test]
fn a_floor_has_no_gap_and_no_stone_on_another() {
    for roof in [false, true] {
        let mut tiles = 0;
        each(roof, |f, x, y, all| {
            tiles += 1;
            for v in y * TILE..(y + 1) * TILE { for u in x * TILE..(x + 1) * TILE {
                let n = all.iter().filter(|b| !b.beam && b.holds(u, v)).count();
                assert_eq!(n, 1, "seed {} depth {}: {u},{v} of {all:?}", f.seed, f.depth);
            } }
        });
        println!("roof {roof}: {tiles} tiles");
        if gem_asked::all("how many there are of all the seeds") { assert!(tiles > 3000); }
    }
}
#[test]
fn whichever_tile_is_asked_a_stone_is_the_same() {
    for roof in [false, true] { each(roof, |f, x, y, all| { let mut lay = None; for b in all {
        for (a, c) in [(b.from[0], b.from[1]), (b.to[0] - 1, b.from[1]), (b.from[0], b.to[1] - 1), (b.to[0] - 1, b.to[1] - 1)] {
            let (a, c) = (a.div_euclid(TILE), c.div_euclid(TILE));
            let there = lay.get_or_insert_with(|| f.laid(x, y, roof).unwrap()).beds(a, c);
            // A beam lies on the edge of two tiles, and is over both.
            assert!(there.contains(&b), "seed {} depth {}: {b:?} from {x},{y} is not at {a},{c}: {there:?}", f.seed, f.depth);
        }
    } }); }
}
#[test]
fn flags_are_of_unlike_sizes_and_none_is_a_sliver() {
    let (mut sizes, mut n, mut across) = (BTreeMap::new(), 0, 0);
    each(false, |f, x, y, all| for b in all.into_iter().filter(|b| !b.beam && (b.sort.is_none() || b.of == Stuff::Wood)) {
        // Each once, by the tile it begins in.
        if (b.from[0].div_euclid(TILE), b.from[1].div_euclid(TILE)) != (x, y) { continue; }
        let (w, h) = (b.to[0] - b.from[0], b.to[1] - b.from[1]);
        assert!(w.min(h) >= SLIVER, "seed {} depth {}: {b:?}", f.seed, f.depth);
        *sizes.entry((w.min(h), w.max(h))).or_insert(0) += 1;
        n += 1;
        across += (w.max(h) > TILE) as i32;
    });
    println!("{n} flags of {} sizes, {across} longer than a tile", sizes.len());
    if gem_asked::all("how many there are of all the seeds") { assert!(sizes.len() > 100 && sizes.values().all(|k| k * 8 < n), "{sizes:?}"); }
}
#[test]
fn a_floor_is_worn_where_ways_lead_and_never_by_much() {
    let (mut near, mut far) = ((0, 0), (0, 0));
    each(false, |f, x, y, _| {
        let Ok(r) = usize::try_from(f.room_at[(y * f.w + x) as usize]) else { return };
        let d = f.doors.iter().filter(|d| d.room == r || d.other == r).map(|d| { let c = d.center(); (c.0 - x as f32 - 0.5).hypot(c.1 - y as f32 - 0.5) }).fold(f32::MAX, f32::min);
        for g in f.flags_seen(x, y).iter().filter(|g| g.of.is_some_and(|o| o.1 != gem_matter::Stuff::Earth)) {
            assert!((-LOW..=HIGH).contains(&(g.high as i32)), "{g:?}");
            let k = if d < 1.2 { &mut near } else if d > 5. { &mut far } else { continue };
            (k.0, k.1) = (k.0 + g.high as i64, k.1 + 1);
        }
    });
    let mean = |k: (i64, i64)| k.0 as f32 / k.1 as f32;
    println!("quarters down: {:.2} by the doorways, {:.2} away from them", -mean(near), -mean(far));
    if gem_asked::all("how many there are of all the seeds") { assert!(mean(near) < mean(far) - 0.5); }
    // Feet go by the ground, and the deepest flag beside the highest is less than the lowest step there is.
    assert!((LOW + HIGH) as f32 / 4. / (TILE as f32) < 0.6 * gem_core::heights::RISER);
}
#[test]
fn thin_flags_crack_and_a_few_are_gone() {
    let (mut n, mut cracked, mut gone) = (0, 0, 0);
    each(false, |_, x, y, all| for b in all {
        if b.sort.is_some() || b.of != Stuff::Stone { continue; }
        if (b.from[0].div_euclid(TILE), b.from[1].div_euclid(TILE)) != (x, y) { continue; }
        n += 1;
        match b.still { Still::Whole => {} Still::Cracked => cracked += 1, Still::Gone => gone += 1, Still::Loose | Still::Broken => continue }
        assert!(b.still == Still::Whole || b.thick == THICK.0);
    });
    println!("of {n} flags {cracked} are cracked and {gone} gone");
    if gem_asked::all("how many there are of all the seeds") { assert!((20..200).contains(&(cracked * 1000 / n)) && (2..30).contains(&(gone * 1000 / n))); }
}
#[test]
fn when_the_ground_sinks_or_the_roof_goes_the_stones_there_end() {
    for (roof, by) in [(false, -0.5), (true, 1.)] {
        let mut f = Floor::generate(26, 3, Options::default());
        let at = |f: &Floor, x, y| if roof { f.overhead(x, y) } else { f.flags(x, y) };
        let inner = |f: &Floor, x: i32, y: i32| (-1..=1).all(|b| (-1..=1).all(|a| !at(f, x + a, y + b).is_empty()));
        let (x, y) = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).find(|p| inner(&f, p.0, p.1)).unwrap();
        let i = (y * f.w + x) as usize;
        if roof { f.ceil[i] += by; } else { f.ground[i] += by; }
        for (a, b) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (x + a, y + b))) {
            let all = at(&f, a, b);
            for v in b * TILE..(b + 1) * TILE { for u in a * TILE..(a + 1) * TILE { assert_eq!(all.iter().filter(|s| !s.beam && s.holds(u, v)).count(), 1); } }
            // Joists lie half over the tile beside theirs, and beams within one.
            for s in all.iter().filter(|s| !s.beam) {
                let within = s.from[0] >= x * TILE && s.to[0] <= (x + 1) * TILE && s.from[1] >= y * TILE && s.to[1] <= (y + 1) * TILE;
                let apart = s.from[0] >= (x + 1) * TILE || s.to[0] <= x * TILE || s.from[1] >= (y + 1) * TILE || s.to[1] <= y * TILE;
                assert!(within || apart, "{s:?} goes over the edge of {x},{y}");
            }
        }
    }
}
#[test]
fn beams_go_over_every_pillar() {
    let mut n = 0;
    each(true, |f, x, y, all| for t in f.things.iter().filter(|t| holds_roof(t.kind) && f.idx(t.x, t.y) == (y * f.w + x) as usize) {
        n += 1;
        let (u, v) = (x * TILE + TILE / 2, y * TILE + TILE / 2);
        assert!(all.iter().any(|b| b.beam && b.holds(u, v)), "{:?} at {x},{y}: {all:?}", t.kind);
    });
    println!("{n} pillars");
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 20); }
}
/// Where the roof steps up, whatever ends there ends on a beam.
#[test]
fn no_joist_ends_in_the_air() {
    let mut n = 0;
    each(true, |f, x, y, all| for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let up = |a: i32, b: i32| f.ceil[(b * f.w + a) as usize];
        if f.room_at[(y * f.w + x) as usize] < 0 || f.overhead(x + dx, y + dy).is_empty() || up(x + dx, y + dy) <= up(x, y) + 0.1 || f.room_at[((y + dy) * f.w + x + dx) as usize] != f.room_at[(y * f.w + x) as usize] { continue; }
        n += 1;
        // One grain in from the edge, all along it.
        for k in 0..TILE {
            let u = match dx { 1 => x * TILE + TILE - 2, -1 => x * TILE + 1, _ => x * TILE + k };
            let v = match dy { 1 => y * TILE + TILE - 2, -1 => y * TILE + 1, _ => y * TILE + k };
            assert!(all.iter().any(|b| b.beam && b.holds(u, v)), "{x} {y} {dx} {dy} {k}");
        }
    });
    println!("{n} tiles by an edge");
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 50); }
}
#[test]
fn the_finer_the_masons_the_more_stone_is_overhead() {
    let mut n = BTreeMap::new();
    for seed in gem_asked::seeds(60) { let f = Floor::generate(seed, seed % 3 + 1, Options::default()); for r in &f.rooms {
        let stones: Vec<Bed> = (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y))).flat_map(|(x, y)| f.overhead(x, y)).collect();
        if stones.is_empty() || f.room_at[(r.y * f.w + r.x) as usize] != r.id as i16 { continue; }
        let way = f.roof_way(r.id);
        *n.entry((format!("{way:?}"), f.depth)).or_insert(0) += 1;
        assert!(stones.iter().all(|b| b.of != gem_matter::Stuff::Wood || way == Way::Joists));
        assert!(way != Way::Joists || stones.iter().all(|b| b.cut != Cut::Boss));
    } }
    println!("{n:?}");
}
#[test]
fn no_two_stones_have_the_same_name() {
    for roof in [false, true] {
        let mut names = BTreeMap::new();
        let mut of = (0, 0);
        each(roof, |f, _, _, all| {
            if of != (f.seed, f.depth) { names.clear(); of = (f.seed, f.depth); }
            for b in all { let had = *names.entry(b.id).or_insert(b); assert_eq!(had, b); }
        });
    }
}
#[test]
fn feet_go_round_what_stands_there() {
    let (mut n, mut bends) = (0, 0);
    for seed in gem_asked::seeds(60) { let f = Floor::generate(seed, seed % 3 + 1, Options::default()); for r in &f.rooms {
        let Some(l) = (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y))).find(|p| f.room_at[(p.1 * f.w + p.0) as usize] == r.id as i16 && !f.flags(p.0, p.1).is_empty()).and_then(|(x, y)| f.laid(x, y, false)) else { continue };
        for w in l.ways() {
            n += 1;
            bends += (w.len() > 4) as i32;
            // From the first step inside to the last.
            for s in w[1..w.len() - 1].windows(2) { for k in 0..=50 {
                let p = [0, 1].map(|i| (s[0][i] as f32 + (s[1][i] - s[0][i]) as f32 * k as f32 / 50.) / TILE as f32);
                assert!(!f.things.iter().any(|t| matches!(t.kind, ThingKind::Pillar | ThingKind::Table | ThingKind::Statue) && (t.x.floor(), t.y.floor()) == (p[0].floor(), p[1].floor())), "seed {seed}: {p:?}");
            } }
        }
    } }
    println!("{n} ways, {bends} go round something");
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 200 && bends > 20); }
}
/// What comes down parts along its joints, further and further, and what hangs elsewhere does not stir.
#[test]
fn a_roof_on_its_way_down_parts_along_its_joints() {
    let (mut n, mut wider) = (0, 0);
    for seed in [7, 26, 40] {
        let f = Floor::generate(seed, 3, Options::default());
        for y in 0..f.h { for x in 0..f.w {
            let Some(lay) = f.laid(x, y, true).filter(|_| (x * 5 + y * 3) % 11 == 0) else { continue };
            let open = |g: &[Grain]| g.iter().filter(|g| **g == OPEN).count();
            let shut = lay.seen(x, y);
            assert!(open(&shut) == 0 && lay.seen_parted(x, y, &|_, _| 0) == shut);
            let mut last = 0;
            let mut first = 0;
            for wide in 1..=PARTS as i32 {
                let now = lay.seen_parted(x, y, &|a, b| if (a, b) == (x, y) { wide } else { 0 });
                assert!(open(&now) >= last, "seed {seed} at {x} {y}: less at {wide}");
                last = open(&now);
                if wide == 1 { first = last; }
                // Only a joint opens, or a crack that ran through a slab before, and never a stone in its middle.
                for (k, _) in now.iter().enumerate().filter(|(k, g)| **g == OPEN && shut[*k].of.is_some()) {
                    let (u, v) = (x * TILE + k as i32 % TILE, y * TILE + k as i32 / TILE);
                    assert!(lay.beds(x, y).iter().filter(|b| b.cut == Cut::Flat && b.holds(u, v)).all(|b| (u - b.from[0]).min(b.to[0] - 1 - u).min(v - b.from[1]).min(b.to[1] - 1 - v) <= wide), "seed {seed} at {x} {y}");
                }
            }
            // Four tiles on no slab of this one reaches.
            assert!(lay.seen_parted(x, y, &|a, b| if (a - x).abs().max((b - y).abs()) > 4 { PARTS as i32 } else { 0 }) == shut);
            // One great slab may hide its joints behind a beam, or have them all over the next tile.
            wider += (last > first) as i32;
            n += 1;
        } }
    }
    println!("{n} tiles, over {wider} it goes on opening");
    assert!(n > 100 && wider * 10 > n * 9, "{n} {wider}");
}
#[test]
fn passages_are_laid_too() {
    let mut n = (0, 0);
    each(false, |f, x, y, _| n.0 += (f.room_at[(y * f.w + x) as usize] < 0) as i32);
    each(true, |f, x, y, all| if f.room_at[(y * f.w + x) as usize] < 0 { n.1 += all.iter().any(|b| b.beam) as i32; });
    println!("{} tiles of passage, {} under a joist or rib", n.0, n.1);
    if gem_asked::all("how many there are of all the seeds") { assert!(n.0 > 1000 && n.1 > 300); }
}
#[test]
fn every_step_of_a_flight_is_a_few_long_stones() {
    let whole = Floor::generate(26, 3, Options::default());
    let level = |x: i32, y: i32| (-2..=2).all(|b| (-2..=2).all(|a| !whole.flags(x + a, y + b).is_empty()));
    let (x, y) = (0..whole.h).flat_map(|y| (0..whole.w).map(move |x| (x, y))).find(|p| level(p.0, p.1)).unwrap();
    for up in 0..4u8 { for n in 1..=3u8 {
        let mut f = whole.clone();
        // Three abreast.
        let abreast = |k: i32| if up < 2 { (x, y + k) } else { (x + k, y) };
        for k in -1..=1 { let (a, b) = abreast(k); let i = (b * f.w + a) as usize; let low = f.ground[i]; f.lay_steps(i, gem_core::heights::Steps { up, n }, low); }
        let mut stones = BTreeMap::new();
        for k in -1..=1 {
            let (a, b) = abreast(k);
            let all = f.flags(a, b);
            for v in b * TILE..(b + 1) * TILE { for u in a * TILE..(a + 1) * TILE { assert_eq!(all.iter().filter(|s| s.holds(u, v)).count(), 1, "{up} {n}: {u},{v} {all:?}"); } }
            for s in all {
                let (deep, long) = if up < 2 { (s.to[0] - s.from[0], s.to[1] - s.from[1]) } else { (s.to[1] - s.from[1], s.to[0] - s.from[0]) };
                assert_eq!(deep, TILE / n as i32);
                assert!(long >= SLIVER && s.up <= 0, "{s:?}");
                stones.insert(s.id, s);
            }
        }
        assert!((n as usize * 2..=n as usize * 4).contains(&stones.len()), "{up} {n}: {}", stones.len());
    } }
}
/// What a carpenter does: every board ends on a bearer or at a wall, none beside the end of another, and is nailed there.
#[test]
fn boards_end_on_bearers_and_never_side_by_side() {
    let (mut boards, mut beside, mut nails, mut still) = (0, 0, 0, [0; 3]);
    each(false, |f, x, y, all| {
        let own: Vec<&Bed> = all.iter().filter(|b| b.of == Stuff::Wood && !b.beam).collect();
        if own.is_empty() || f.steps_in((y * f.w + x) as usize).is_some() { return; }
        for b in &own {
            let (k, i) = (b.along as usize, 1 - b.along as usize);
            assert!(b.from[k] % TILE == 0 && b.to[k] % TILE == 0, "{b:?}");
            if [b.from[0].div_euclid(TILE), b.from[1].div_euclid(TILE)] != [x, y] { continue; }
            boards += 1;
            // Both ends of what lies there reach on to a bearer.
            let long = b.to[k] - b.from[k];
            assert!(long * PART - b.one().unwrap().size[0] < BEARER.0 / 2 * PART, "{b:?}");
            if let Some(s) = still.get_mut(b.still as usize) { *s += 1; }
            // Where two end together a wall or a step is there, and a bearer does not go on.
            for o in own.iter().filter(|o| o.from[i] == b.to[i] && o.from[k] == b.from[k]) {
                let mut t = [x, y];
                t[k] -= 1;
                beside += (f.flags(t[0], t[1]).iter().any(|c| c.of == Stuff::Wood && !c.beam && c.to[k] == b.from[k] && c.from[i] < o.to[i] && c.to[i] > b.from[i]) && all.iter().any(|c| c.beam && c.from[k] < b.from[k])) as i32;
            }
        }
        nails += f.flags_seen(x, y).iter().filter(|g| g.of.is_some_and(|o| o.1 == Stuff::Iron)).count();
    });
    println!("{boards} boards, {nails} nails to be seen, {beside} end side by side; whole, split and trodden through: {still:?}");
    assert!(boards > 0 && nails > boards * 3 && beside == 0);
    if gem_asked::all("how many boards are split or trodden through, of all the seeds") { assert!(boards > 3000 && still[1] * 100 / boards < 20 && still[1] > 0 && still[2] > 0 && still[2] * 100 / boards < 3); }
}
/// Thin ground in a floor of wood is wood: the ends of a few boards with nothing under them, snapped, and darker than any sound one.
#[test]
fn boards_held_by_nothing_are_boards_and_tell() {
    let mut asked = 0;
    for seed in [518, 26, 40, 7] {
        let mut f = Floor::generate(seed, 1, Options::default());
        f.things.retain(|t| gem_core::ground::loose(t).is_none());
        let wood = |f: &Floor, x: i32, y: i32| f.flags(x, y).iter().any(|b| b.beam) && f.steps_in((y * f.w + x) as usize).is_none();
        let Some((x, y)) = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).find(|p| (-1..=1).all(|b| (-1..=1).all(|a| wood(&f, p.0 + a, p.1 + b)))) else { continue };
        asked += 1;
        let room = f.room_at[(y * f.w + x) as usize].max(0) as usize;
        f.add_thing(ThingKind::Slab, x as f32 + 0.5, y as f32 + 0.5, room);
        let mut dark = vec![];
        for state in [0, 1] {
            for t in f.things.iter_mut().filter(|t| t.kind == ThingKind::Slab) { t.state = state; }
            let all = f.flags(x, y);
            assert!(all.len() > 1 && all.iter().all(|b| b.of == Stuff::Wood && !b.beam && b.still == if state == 0 { Still::Loose } else { Still::Broken }), "{all:?}");
            assert!(all.iter().all(|b| b.from[0] >= x * TILE && b.from[1] >= y * TILE && b.to[0] <= (x + 1) * TILE && b.to[1] <= (y + 1) * TILE), "it ends there: {all:?}");
            let seen = f.flags_seen(x, y);
            assert!(seen.iter().all(|g| g.of.is_none_or(|o| o.1 == Stuff::Wood)), "nothing but wood and the dark");
            dark.push(seen.iter().filter(|g| g.of.is_none()).count());
        }
        assert!(dark[0] > 120 && dark[1] > dark[0] + 20, "{dark:?} grains of gap");
        let tones = |f: &Floor, x, y| -> Vec<i32> { f.flags_seen(x, y).iter().filter(|g| g.of.is_some_and(|o| o.1 == Stuff::Wood)).map(|g| g.tone as i32).collect() };
        let mean = |t: Vec<i32>| t.iter().sum::<i32>() as f32 / t.len() as f32;
        let round: Vec<i32> = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).filter(|o| *o != (0, 0)).flat_map(|o| tones(&f, x + o.0, y + o.1)).collect();
        assert!(mean(tones(&f, x, y)) < mean(round) - 4.);
    }
    assert!(asked > 0);
}
fn flagged(f: &Floor, x: i32, y: i32) -> bool { f.laid(x, y, false).is_some_and(|l| l.look() == Biome::Stone && !l.beds(x, y).is_empty()) }
/// Every people laid its floors of its own: cobbles that moss has grown between, tiles in lime, bricks in ash, and chips of slate and bone.
#[test]
fn every_look_is_of_its_own_stuffs() {
    let mut seen: BTreeMap<u8, BTreeMap<u8, i32>> = BTreeMap::new();
    each(false, |f, x, y, all| {
        let look = f.laid(x, y, false).unwrap().look();
        if !all.is_empty() { for g in f.flags_seen(x, y) { if let Some((_, s)) = g.of { *seen.entry(look as u8).or_default().entry(s as u8).or_insert(0) += 1; } } }
    });
    println!("{seen:?}");
    use Stuff::*;
    for (look, own) in [(Biome::Timber, &[Wood, Stuff::Iron][..]), (Biome::Stone, &[Stuff::Stone, Earth]), (Biome::Moss, &[Stuff::Stone, Creeper, Earth]), (Biome::Cistern, &[Brick, Stuff::Stone, Lime]), (Biome::Ember, &[Brick, Ash]), (Biome::Bone, &[Stuff::Stone, Stuff::Bone, Lime])] {
        let Some(there) = seen.get(&(look as u8)) else { assert!(!LAID.contains(&look) || !gem_asked::all("whether every look was met")); continue };
        let n: i32 = there.values().sum();
        for s in own { assert!(there.get(&(*s as u8)).is_some_and(|k| k * 200 > n), "{look:?} has hardly any {s:?}: {there:?}"); }
    }
}
/// Where nothing holds a floor it is of what the rest of it is, and darker, whoever laid it; and in every tile one sees down into the dark.
#[test]
fn thin_ground_is_of_its_own_floor() {
    let mut asked = BTreeMap::new();
    for seed in 0..8 {
        let mut f = Floor::generate(seed, seed % 3 + 1, Options::default());
        f.things.retain(|t| gem_core::ground::loose(t).is_none());
        for look in [Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone] {
            if asked.contains_key(&(look as u8)) { continue; }
            let sort = |f: &Floor, x: i32, y: i32| f.laid(x, y, false).filter(|l| l.look() == look).map(|l| l.beds(x, y)).is_some_and(|b| b.iter().any(|b| b.sort.is_some())) && f.steps_in((y * f.w + x) as usize).is_none();
            // A joint may be entirely covered in moss. Compare exposed faces on both sides of the break.
            let exposed = |x, y| f.flags_seen(x, y).iter().any(|g| g.of.is_some_and(|o| matches!(o.1, Stuff::Stone | Stuff::Brick | Stuff::Bone)));
            let Some((x, y)) = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).find(|p|
                (-1..=1).all(|b| (-1..=1).all(|a| sort(&f, p.0 + a, p.1 + b))) && exposed(p.0 - 1, p.1) && exposed(p.0 + 1, p.1)) else { continue };
            let own = f.flags(x, y)[0].sort;
            f.add_thing(ThingKind::Slab, x as f32 + 0.5, y as f32 + 0.5, f.room_at[(y * f.w + x) as usize].max(0) as usize);
            let mut dark = vec![];
            for state in [0, 1] {
                for t in f.things.iter_mut().filter(|t| t.kind == ThingKind::Slab) { t.state = state; }
                assert!(f.flags(x, y).iter().all(|b| b.sort == own && b.still == if state == 0 { Still::Loose } else { Still::Broken }), "{look:?}");
                dark.push(f.flags_seen(x, y).iter().filter(|g| g.of.is_none()).count());
            }
            let mean = |x, y| { let t: Vec<i32> = f.flags_seen(x, y).iter().filter(|g| g.of.is_some_and(|o| matches!(o.1, Stuff::Stone | Stuff::Brick | Stuff::Bone))).map(|g| g.tone as i32).collect(); t.iter().sum::<i32>() as f32 / t.len() as f32 };
            assert!(mean(x, y) < mean(x + 1, y) - 4. && mean(x, y) < mean(x - 1, y) - 4., "{look:?} seed {seed} at {x},{y}, tones {:?}, dark {dark:?}", [mean(x - 1, y), mean(x, y), mean(x + 1, y)]);
            assert!(dark[0] > 40 && dark[1] > dark[0], "{look:?}: {dark:?} grains of dark");
            asked.insert(look as u8, dark);
        }
    }
    println!("{asked:?}");
    assert!(asked.len() > 1);
}

/// A roof is as it was built, whatever has come down out of it: no beam is there that was not there before, and no slab lies otherwise.
#[test]
fn a_hole_in_a_roof_changes_nothing_of_the_rest() {
    use gem_core::{Input, World};
    let mut w = World::lab(5);
    w.mobs.clear();
    let all = |w: &World| (0..w.floor.w * w.floor.h).map(|i| w.floor.overhead(i % w.floor.w, i / w.floor.w)).collect::<Vec<_>>();
    let was = all(&w);
    w.lab_unroof(7, 6, 8, 7);
    for _ in 0..60 { w.player.lives = 9; w.step(&Input::default()); }
    let i = (6 * w.floor.w + 7) as usize;
    assert!(w.building.fallen == [i] && w.floor.ceil[i] > w.floor.roof_was(i));
    assert!(was[i].len() > 1 && all(&w) == was);
}
/// Thin ground and flags over teeth are a warning: each is a stone by itself, and no two of them have broken alike.
#[test]
fn what_is_held_by_nothing_is_a_stone_of_its_own_and_cracked_like_no_other() {
    let mut f = Floor::generate(26, 3, Options::default());
    f.things.retain(|t| gem_core::ground::loose(t).is_none());
    let inner = |f: &Floor, x: i32, y: i32| (-1..=3).all(|b| (-1..=3).all(|a| flagged(f, x + a, y + b) && f.steps_in(((y + b) * f.w + x + a) as usize).is_none()));
    let (x, y) = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).find(|p| inner(&f, p.0, p.1)).unwrap();
    let room = f.room_at[(y * f.w + x) as usize] as usize;
    let tiles: Vec<(i32, i32)> = (0..9).map(|k| (x + k % 3, y + k / 3)).collect();
    for (a, b) in &tiles { f.add_thing(ThingKind::Slab, *a as f32 + 0.5, *b as f32 + 0.5, room); }
    let joints = |f: &Floor| -> Vec<Vec<bool>> { tiles.iter().map(|t| f.flags_seen(t.0, t.1).iter().map(|g| g.of.is_none()).collect()).collect() };
    for state in [0, 1] {
        for t in f.things.iter_mut().filter(|t| t.kind == ThingKind::Slab) { t.state = state; }
        for (a, b) in &tiles {
            let all = f.flags(*a, *b);
            assert!(all.len() == 1 && all[0].from == [a * TILE, b * TILE] && all[0].to == [(a + 1) * TILE, (b + 1) * TILE], "{all:?}");
            assert_eq!(all[0].still, if state == 0 { Still::Loose } else { Still::Broken });
        }
        for (a, b) in (-1..4).flat_map(|b| (-1..4).map(move |a| (x + a, y + b))).filter(|t| !tiles.contains(t)) {
            assert!(f.flags(a, b).iter().all(|s| tiles.iter().all(|t| s.to[0] <= t.0 * TILE || s.from[0] >= (t.0 + 1) * TILE || s.to[1] <= t.1 * TILE || s.from[1] >= (t.1 + 1) * TILE)), "one goes on under it at {a},{b}");
        }
        let all = joints(&f);
        for i in 0..9 { for k in 0..i { assert!(all[i].iter().zip(&all[k]).filter(|(a, b)| a != b).count() > 6, "{k} and {i} are broken alike in state {state}"); } }
    }
    // And by its colour from further off: no sound stone is as dark as the palest of them.
    let tones = |f: &Floor, x: i32, y: i32| -> Vec<i32> { f.flags_seen(x, y).iter().filter(|g| g.of.is_some_and(|o| o.1 == gem_matter::Stuff::Stone)).map(|g| g.tone as i32).collect() };
    let palest = tiles.iter().flat_map(|t| tones(&f, t.0, t.1)).max().unwrap();
    let darkest = (0..f.w * f.h).map(|i| (i % f.w, i / f.w)).filter(|t| !tiles.contains(t) && f.tiles[(t.1 * f.w + t.0) as usize] == Tile::Floor && flagged(&f, t.0, t.1)).flat_map(|t| tones(&f, t.0, t.1)).min().unwrap();
    println!("sound ones down to {darkest}, these up to {palest}");
    assert!(palest < darkest, "{palest} {darkest}");
    // Somebody who looks sees it before he treads there: a wide joint all round it, and a crack right across.
    for t in f.things.iter_mut().filter(|t| t.kind == ThingKind::Slab) { t.state = 0; }
    for (i, all) in joints(&f).iter().enumerate() {
        let within = (0..TILE * TILE).filter(|k| (3..TILE - 3).contains(&(k % TILE)) && (3..TILE - 3).contains(&(k / TILE)) && all[*k as usize]).count();
        assert!(within >= 30, "the crack of {i} has {within} grains");
    }
    for t in f.things.iter_mut().filter(|t| t.kind == ThingKind::Slab) { t.state = 1; }
    let cracks = |f: &Floor| joints(f).iter().flatten().filter(|j| **j).count();
    let broken = cracks(&f);
    for t in f.things.iter_mut().filter(|t| t.kind == ThingKind::Slab) { t.state = 0; }
    assert!(broken > cracks(&f) + 9 * 15, "{broken} {}", cracks(&f));
}
