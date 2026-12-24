//! Floors and roofs of built rooms: every stone has its place, and any tile tells the same ones.
use gem_core::map::*;
use gem_core::paving::*;
use gem_core::tuning::paving::*;
use std::collections::BTreeMap;

/// Every tile that was laid, on some floors, with what lies there.
fn each(roof: bool, mut look: impl FnMut(&Floor, i32, i32, Vec<Bed>)) {
    for seed in 0..40u32 { let f = Floor::generate(seed.wrapping_mul(0x9e37_79b1), seed % 3 + 1, Options::default()); for y in 0..f.h { for x in 0..f.w {
        let all = if roof { f.overhead(x, y) } else { f.flags(x, y) };
        if !all.is_empty() { look(&f, x, y, all); }
    } } }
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
        assert!(tiles > 3000);
    }
}
#[test]
fn whichever_tile_is_asked_a_stone_is_the_same() {
    for roof in [false, true] { each(roof, |f, x, y, all| for b in all {
        for (a, c) in [(b.from[0], b.from[1]), (b.to[0] - 1, b.from[1]), (b.from[0], b.to[1] - 1), (b.to[0] - 1, b.to[1] - 1)] {
            let (a, c) = (a.div_euclid(TILE), c.div_euclid(TILE));
            let there = if roof { f.overhead(a, c) } else { f.flags(a, c) };
            // A beam lies on the edge of two tiles, and is over both.
            assert!(there.contains(&b), "seed {} depth {}: {b:?} from {x},{y} is not at {a},{c}: {there:?}", f.seed, f.depth);
        }
    }); }
}
#[test]
fn flags_are_of_unlike_sizes_and_none_is_a_sliver() {
    let (mut sizes, mut n, mut across) = (BTreeMap::new(), 0, 0);
    each(false, |f, x, y, all| for b in all {
        // Each once, by the tile it begins in.
        if (b.from[0].div_euclid(TILE), b.from[1].div_euclid(TILE)) != (x, y) { continue; }
        let (w, h) = (b.to[0] - b.from[0], b.to[1] - b.from[1]);
        assert!(w.min(h) >= SLIVER, "seed {} depth {}: {b:?}", f.seed, f.depth);
        *sizes.entry((w.min(h), w.max(h))).or_insert(0) += 1;
        n += 1;
        across += (w.max(h) > TILE) as i32;
    });
    println!("{n} flags of {} sizes, {across} longer than a tile", sizes.len());
    assert!(sizes.len() > 100 && sizes.values().all(|k| k * 8 < n), "{sizes:?}");
}
#[test]
fn a_floor_is_worn_where_ways_lead_and_never_by_much() {
    let (mut near, mut far) = ((0, 0), (0, 0));
    each(false, |f, x, y, _| {
        let r = f.room_at[(y * f.w + x) as usize] as usize;
        let d = f.doors.iter().filter(|d| d.room == r || d.other == r).map(|d| { let c = d.center(); (c.0 - x as f32 - 0.5).hypot(c.1 - y as f32 - 0.5) }).fold(f32::MAX, f32::min);
        for g in f.flags_seen(x, y).iter().filter(|g| g.of.is_some()) {
            assert!((-LOW..=3).contains(&(g.high as i32)), "{g:?}");
            let k = if d < 1.2 { &mut near } else if d > 5. { &mut far } else { continue };
            (k.0, k.1) = (k.0 + g.high as i64, k.1 + 1);
        }
    });
    let mean = |k: (i64, i64)| k.0 as f32 / k.1 as f32;
    println!("quarters down: {:.2} by the doorways, {:.2} away from them", -mean(near), -mean(far));
    assert!(mean(near) < mean(far) - 0.5);
    // Feet go by the ground, and the deepest flag beside the highest is less than the lowest step there is.
    assert!((LOW + 3) as f32 / 4. / (TILE as f32) < 0.3 * gem_core::heights::RISER);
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
        assert_eq!(all.iter().filter(|b| b.beam && b.holds(u, v)).count(), 2, "{:?} at {x},{y}: {all:?}", t.kind);
    });
    println!("{n} pillars");
    assert!(n > 20);
}
