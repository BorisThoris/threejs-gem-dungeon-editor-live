//! What stands here has one answer, whoever asks and whenever.

use gem_core::building::SIDES;
use gem_core::data::Delver;
use gem_core::map::Biome;
use gem_core::paving::Still;
use gem_core::pieces::*;
use gem_core::*;
use gem_matter::Stuff;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) ^ 11 }
fn tile(f: &map::Floor, x: i32, y: i32) -> Stands { f.stands_in([x as f32, y as f32, -4.], [x as f32 + 1., y as f32 + 1., 12.], false) }
/// Those whose middle is in a tile, and all their joints.
fn own(f: &map::Floor, x: i32, y: i32) -> Stands { let mut t = tile(f, x, y); t.pieces.retain(|p| { let m = p.mid(); (m[0].floor() as i32, m[1].floor() as i32) == (x, y) }); let ids: Vec<Id> = t.pieces.iter().map(|p| p.id).collect(); t.joints.retain(|j| ids.contains(&j.of)); t }
fn walls(f: &map::Floor, every: usize) -> Vec<(i32, i32)> { (0..f.tiles.len()).filter(|i| f.walls.may[*i].is_some()).step_by(every).map(|i| (i as i32 % f.w, i as i32 / f.w)).collect() }

#[test]
fn the_first_blow_changes_nothing_but_what_it_struck() {
    let mut n = 0;
    for s in gem_asked::seeds(12) {
        let mut w = World::new(seed(s), Delver::ALL[0]);
        for (x, y) in walls(&w.floor, 37) {
            if w.floor.walls.at(x, y).is_some() { continue; }
            let was = tile(&w.floor, x, y);
            assert!(!was.pieces.is_empty(), "a wall that may be opened is of pieces");
            // Laid as a blow lays it, and nothing taken out.
            w.lab_blocks_out(x, y, 90., 91.);
            assert!(w.floor.walls.at(x, y).is_some());
            let now = tile(&w.floor, x, y);
            for (a, b) in was.pieces.iter().zip(&now.pieces) { assert_eq!(a, b, "seed {s} at {x} {y}"); }
            // What its years made of it is asked for in the one and written down in the other, to one in 65535.
            let years = |t: &Stands| w.floor.aged(t).into_iter().zip(&t.joints).map(|(a, j)| a.map_or(j.open, |a| a.open)).collect::<Vec<_>>();
            let (had, has) = (years(&was), years(&now));
            for (k, (a, b)) in was.joints.iter().zip(&now.joints).enumerate() {
                assert_eq!(a, &Joint { open: a.open, kept: a.kept, ..*b }, "seed {s} at {x} {y}");
                assert!((had[k] - has[k]).abs() < 1e-4, "seed {s} at {x} {y}: {} {}", had[k], has[k]);
            }
            assert_eq!((was.pieces.len(), was.joints.len()), (now.pieces.len(), now.joints.len()));
            n += 1;
        }
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 100, "{n}"); }
}

#[test]
fn pieces_fill_their_tile_and_know_their_neighbours() {
    for s in gem_asked::seeds(6) {
        let w = World::new(seed(s), Delver::ALL[0]);
        for (x, y) in walls(&w.floor, 23) {
            let t = own(&w.floor, x, y);
            for p in &t.pieces {
                assert_eq!(t.at(p.mid()).map(|q| q.id), Some(p.id));
                let (alone, joints) = w.floor.stands_at(p.mid()).unwrap();
                assert_eq!((alone, joints), (*p, t.round(p.id).copied().collect()));
                // Every side of it is told of, whole.
                for side in 0..6 {
                    let k = axis(side);
                    let face: f32 = (0..3).filter(|i| *i != k).map(|i| p.to[i] - p.from[i]).product();
                    let told: f32 = t.round(p.id).filter(|j| j.side as usize == side).map(|j| j.area()).sum();
                    assert!((told - face).abs() < 1e-3, "{told} of {face} on side {side} of {p:?}");
                }
                // No body may be caught by a stone that stands out.
                assert!(p.out.iter().all(|o| *o < 0.12 && *o > -0.12));
            }
            // Both sides of a joint tell of it alike.
            for j in &t.joints {
                let Some(id) = j.to else { continue };
                let k = axis(j.side as usize);
                let mut m = [0, 1, 2].map(|i| (j.from[i] + j.upto[i]) / 2.);
                m[k] += if j.side as usize == UP || (j.side as usize) < UP && SIDES[j.side as usize].0 + SIDES[j.side as usize].1 > 0 { 0.01 } else { -0.01 };
                let (o, back) = w.floor.stands_at(m).unwrap();
                assert_eq!(o.id, id, "{j:?}");
                // A flag is not as deep as the foot of the wall beside it; stones of walls have worn edges, and flags none.
                if o.kind == Kind::Laid && o.edge == 0. { assert!(back.iter().any(|q| q.to == Some(j.of)), "{j:?}"); }
                else if o.kind == Kind::Laid { assert!(back.iter().any(|q| q.to == Some(j.of) && q.from == j.from && q.upto == j.upto && q.open == j.open && q.wide == j.wide), "{j:?}"); }
            }
        }
    }
}

#[test]
fn stones_of_one_wall_are_unlike() {
    let w = World::lab_walls(5, Biome::Stone, 2);
    let t = w.floor.stands_in([7., 7., 0.], [8., 11., 3.], false);
    let mut out: Vec<i32> = t.pieces.iter().map(|p| (p.out[0] * 1000.) as i32).collect();
    out.sort();
    out.dedup();
    assert!(out.len() > 8, "{out:?}");
    assert!(out[0] < -10 && out[out.len() - 1] > 20, "{out:?}");
    let sizes = |k: usize| { let mut all: Vec<i32> = t.pieces.iter().map(|p| ((p.to[k] - p.from[k]) * 24.).round() as i32).collect(); all.sort(); all.dedup(); all };
    println!("long {:?}, high {:?}", sizes(1), sizes(2));
    assert!(sizes(1).len() >= 6 && sizes(2).len() >= 3);
}

#[test]
fn a_piece_that_is_out_is_no_piece() {
    let mut w = World::lab_walls(5, Biome::Stone, 2);
    let p = [7.2, 8.2, 1.2];
    let was = tile(&w.floor, 7, 8);
    let gone = *was.at(p).unwrap();
    w.lab_block_out(p);
    for _ in 0..30 { w.step(&Input::default()); }
    let now = tile(&w.floor, 7, 8);
    assert_eq!(now.pieces.len() + 1, was.pieces.len());
    assert!(now.piece(gone.id).is_none() && now.pieces.iter().all(|q| was.piece(q.id) == Some(q)), "the others are as they were");
    assert!(w.floor.stands_at(p).is_none() && w.floor.stands_at([7.7, 8.2, 1.2]).is_some());
    // Whatever lay against it looks into the hole now, just so far.
    let seen: f32 = now.joints.iter().filter(|j| j.to.is_none() && was.round(j.of).any(|o| o.to == Some(gone.id) && o.side == j.side && o.from == j.from)).map(|j| j.area()).sum();
    let met: f32 = was.joints.iter().filter(|j| j.to == Some(gone.id)).map(|j| j.area()).sum();
    assert!(seen > 0. && (seen - met).abs() < 1e-3, "{seen} of {met}");
}

#[test]
fn every_place_has_an_answer() {
    let w = World::new(seed(3), Delver::ALL[0]);
    let f = &w.floor;
    let i = (0..f.tiles.len()).find(|i| f.tiles[*i] == map::Tile::Floor && f.deck_over(*i).is_none()).unwrap();
    let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
    assert!(f.stands_at([x, y, f.ground[i] + 0.5]).is_none());
    // Under it, over it and off the map nobody laid anything, and it is earth or rock as its bed is.
    for at in [[x, y, f.ground[i] - 0.5], [x, y, f.ceil[i] + 5.], [-3., 5., 0.]] {
        let p = f.stands_at(at).unwrap().0;
        let kind = if matches!(p.of, Stuff::Earth | Stuff::Sand | Stuff::Clay | Stuff::Gravel) { Kind::Earth } else { Kind::Rock };
        assert!(p.id.ground() && p.kind == kind, "{p:?} at {at:?}");
    }
    // A shaft from under the floor to over the roof: rock, air, rock, and nothing twice.
    let all = f.stands_in([x - 0.1, y - 0.1, f.ground[i] - 3.], [x + 0.1, y + 0.1, f.ceil[i] + 3.], true);
    let mut ids: Vec<_> = all.pieces.iter().map(|p| p.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), all.pieces.len());
    assert!(all.pieces.iter().any(|p| p.to[2] <= f.ground[i]) && all.pieces.iter().any(|p| p.from[2] >= f.ceil[i]));
}

#[test]
fn buried_ground_reports_the_same_beds_to_point_and_box_queries() {
    let w = World::lab_walls(1, map::Biome::Stone, 1);
    let f = &w.floor;
    for z in [-1.4, 4.4] {
        let all = f.stands_in([6.2, 8.2, z - 0.1], [6.85, 8.85, z + 0.1], true);
        let mut ids = Vec::new();
        for (x, y) in [(6.24, 8.24), (6.26, 8.24), (6.24, 8.26), (6.74, 8.74)] {
            let p = [x, y, z];
            let (one, _) = f.stands_at(p).expect("solid ground");
            assert!(one.id.ground());
            assert_eq!(one.of, f.rock_at(x, y, z));
            assert_eq!(all.at(p), Some(&one));
            assert!(!ids.contains(&one.id), "each cell has its own identity");
            ids.push(one.id);
        }
    }
}

/// Whoever wants them all at once has them laid row by row, and they are the same ones in the same order.
#[test]
fn a_floor_laid_at_once_has_the_stones_of_every_tile() {
    let (mut one, mut all) = (std::time::Duration::ZERO, std::time::Duration::MAX);
    for s in gem_asked::seeds(12) { for depth in 1..=6 {
        let w = World::lab_on(map::Floor::generate(seed(s), depth, map::Options::default()));
        let f = &w.floor;
        let clock = std::time::Instant::now();
        let laid: Vec<Vec<bond::Stone>> = (0..f.tiles.len()).map(|i| bond::stones(f, i as i32 % f.w, i as i32 / f.w)).collect();
        one += clock.elapsed();
        let clock = std::time::Instant::now();
        let mut yard = bond::Yard::whole(f);
        all = all.min(clock.elapsed());
        for (i, own) in laid.iter().enumerate() { assert_eq!(yard.reach(i as i32 % f.w, i as i32 / f.w), &own[..], "seed {s} depth {depth} tile {i}"); }
    } }
    println!("{:?} a floor tile by tile, {all:?} at once at best", one / 72);
}

/// Stones fill the whole wall and none lies in another, whichever tile one asks; no upright joint goes on through the course above
/// but now and then; and it is so quick that a floor can be laid while it is made.
#[test]
fn stones_fill_a_wall_and_break_their_joints() {
    let (mut upright, mut through, mut pieces, mut tiles, mut most, mut took) = (0, 0, 0, 0, 0, 0.);
    for s in gem_asked::seeds(8) { for depth in 1..=3 {
        let w = World::lab_on(map::Floor::generate(seed(s), depth, map::Options::default()));
        let f = &w.floor;
        let clock = std::time::Instant::now();
        let laid: Vec<Vec<bond::Stone>> = (0..f.tiles.len()).map(|i| bond::stones(f, i as i32 % f.w, i as i32 / f.w)).collect();
        took += clock.elapsed().as_secs_f64();
        for (i, all) in laid.iter().enumerate().filter(|a| !a.1.is_empty()) {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            // Every grain of the tile that is in a stone is in one.
            let (from, to) = ([x * 24, y * 24], [x * 24 + 24, y * 24 + 24]);
            let p = f.walls.plots[i];
            let part = |s: &bond::Stone, lo: i32, hi: i32| (0..2).map(|k| (s.to[k].min(to[k]) - s.from[k].max(from[k])).max(0)).product::<i32>() * (s.to[2].min(hi) - s.from[2].max(lo)).max(0);
            let full: i32 = all.iter().map(|s| part(s, p.lo as i32, p.hi as i32)).sum();
            assert_eq!(full, 24 * 24 * (p.hi - p.lo) as i32, "seed {s} depth {depth} at {x} {y}: {p:?}");
            for (k, a) in all.iter().enumerate() { for b in &all[..k] { assert!((0..3).any(|i| a.from[i] >= b.to[i] || b.from[i] >= a.to[i]), "{a:?} in {b:?}"); } }
            // Whoever is asked tells of the same stones.
            for s in all { for t in s.tiles() { assert!(laid[(t.1 * f.w + t.0) as usize].contains(s), "{s:?} is not told of at {t:?}: {:?}, {:?}", f.walls.plots[(t.1 * f.w + t.0) as usize], laid[(t.1 * f.w + t.0) as usize].iter().filter(|o| o.from[2] == s.from[2]).collect::<Vec<_>>()); } }
            let own: Vec<&bond::Stone> = all.iter().filter(|s| (s.x, s.y) == (x, y)).collect();
            (pieces, tiles, most) = (pieces + own.len(), tiles + 1, most.max(own.len()));
            for a in &own { for k in 0..2 {
                // Its joint with the next, and one just over that.
                if all.iter().any(|b| b.from[k] == a.to[k] && b.from[1 - k] == a.from[1 - k] && b.from[2] == a.from[2]) {
                    upright += 1;
                    through += all.iter().any(|b| b.from[2] == a.to[2] && b.to[k] == a.to[k] && b.from[1 - k] == a.from[1 - k] && b.to[1 - k] == a.to[1 - k] && all.iter().any(|c| c.from[2] == a.to[2] && c.from[k] == a.to[k] && c.from[1 - k] == a.from[1 - k] && c.to[1 - k] == a.to[1 - k])) as i32;
                }
            } }
        }
    } }
    println!("{pieces} stones in {tiles} tiles, {:.1} each and {most} at most; {through} of {upright} upright joints go on; {:.0} microseconds a tile", pieces as f64 / tiles as f64, took * 1e6 / tiles as f64);
    if gem_asked::all("how many there are of all the seeds") { assert!(through * 20 < upright, "{through} of {upright}"); }
}

/// Flags and roofs answer as walls do: they fill their floor, every joint is told of from both sides, the ground begins under them and
/// the room over them, and one asked for by itself is the same as among the others.
#[test]
fn floors_and_roofs_are_pieces_too() {
    let (mut flags, mut over, mut joints, mut tiles, mut took, mut on_bearers) = (0, 0, 0, 0, 0., 0);
    for s in gem_asked::seeds(6) {
        let w = World::lab_on(map::Floor::generate(seed(s), 1 + s % 3, map::Options::default()));
        let f = &w.floor;
        for i in (0..f.tiles.len()).filter(|i| f.tiles[*i].open()).step_by(29) {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let (floor, roof) = (f.steps_in(i).is_none() && !f.flags(x, y).is_empty(), !f.overhead(x, y).is_empty());
            if !floor && !roof { continue; }
            let clock = std::time::Instant::now();
            let t = f.stands_in([x as f32, y as f32, f.ground[i] - 2.], [x as f32 + 1., y as f32 + 1., f.ceil[i] + 2.], true);
            took += clock.elapsed().as_secs_f64();
            tiles += 1;
            let mid = |k: i32| (k as f32 + 0.5) / 24.;
            // Nothing is where a flag has crumbled.
            let gone: Vec<bool> = (0..24 * 24).map(|k| f.laid(x, y, false).is_some_and(|l| l.beds(x, y).iter().any(|b| b.still == Still::Gone && (b.from[0]..b.to[0]).contains(&(x * 24 + k % 24)) && (b.from[1]..b.to[1]).contains(&(y * 24 + k / 24))))).collect();
            for k in 0..24 * 24 {
                let at = |z: f32| [x as f32 + mid(k % 24), y as f32 + mid(k / 24), z];
                let count = |z: f32| t.pieces.iter().filter(|p| p.kind == Kind::Laid && p.holds(at(z))).count();
                if floor { assert_eq!(count(f.ground[i] - 0.02), !gone[k as usize] as usize, "a flag, and one only"); assert_eq!(count(f.ground[i] + 0.02), 0); }
                if roof { assert_eq!(count(f.ceil[i] + 0.02), 1, "a slab, and one only"); }
            }
            for p in t.pieces.iter().filter(|p| p.kind == Kind::Laid && p.to[2] - p.from[2] < 0.3) {
                let m = p.mid();
                if (m[0].floor() as i32, m[1].floor() as i32) != (x, y) { continue; }
                if p.to[2] <= f.ground[i] { flags += 1; } else { over += 1; }
                let (one, own) = f.stands_at(m).unwrap();
                if one.id != p.id { assert!(one.from[2] <= p.from[2], "only what crosses under it"); continue; }
                assert_eq!((&one, own.iter().collect::<Vec<_>>()), (p, t.round(p.id).collect()));
                for j in &own {
                    joints += 1;
                    let Some(to) = j.to else { continue };
                    if to.ground() { continue; }
                    let (k, on) = along(j.side as usize);
                    let mut n = [0, 1, 2].map(|i| (j.from[i] + j.upto[i]) / 2.);
                    n[k] += if on { 0.01 } else { -0.01 };
                    let (o, back) = f.stands_at(n).unwrap();
                    // Where two that bear cross, both of them and what goes on beside them are let into the deeper one.
                    if o.id != to {
                        assert!(p.to[2] > f.ground[i] && o.from[2] < p.from[2].max(j.from[2]) + 0.01 && (0..3).all(|k| n[k] >= o.from[k] && n[k] < o.to[k]) && f.stands_in(p.from.map(|v| v - 0.02), p.to.map(|v| v + 0.02), false).pieces.iter().any(|q| q.id == to), "{j:?} of {p:?} meets {o:?}");
                        continue;
                    }
                    // A stone of a wall counts what lies against its face as air, and only those have worn edges; and a joist is let into the beam it crosses.
                    let wall = o.edge > 0.;
                    let into = p.to[2] > f.ground[i] && o.from[k] < j.from[k] - 0.01 && o.to[k] > j.from[k] + 0.01;
                    assert!(wall || into || back.iter().any(|b| b.to == Some(p.id)), "{j:?} is not told of by {o:?}");
                }
                if p.to[2] <= f.ground[i] {
                    // What lies lower than the floor is a bearer: no foot is on it, but boards are, and it lies on the ground as they do between two of them.
                    let bearer = p.to[2] < f.ground[i] - 0.01;
                    assert!(own.iter().any(|j| j.side as usize == DOWN && j.to.is_some_and(|t| t.ground())), "it lies on the ground: {own:?}");
                    assert!(own.iter().any(|j| j.side as usize == UP && j.to.is_some() == bearer), "it is walked on, or bears what is: {own:?}");
                    let under = f.stands_at([m[0], m[1], p.from[2] - 0.01]).unwrap().0;
                    // A board may have its middle over a bearer, and then lies on that; whatever else there is lies on the ground.
                    if !under.id.ground() { on_bearers += 1; assert!(!bearer && p.of == Stuff::Wood && under.of == Stuff::Wood && under.kind == Kind::Laid && (under.to[2] - p.from[2]).abs() < 0.001 && under.id != p.id, "{p:?} lies on {under:?}"); }
                }
            }
        }
    }
    println!("{flags} flags and {over} pieces overhead, {joints} joints, in {tiles} tiles; {:.0} microseconds a tile", took * 1e6 / tiles as f64);
    if gem_asked::all("how many there are of all the seeds") { assert!(flags > 100 && over > 100 && on_bearers > 0); }
}
/// One brick is on the shelf, and a wall is of as many as it has beds: each is of its own measures, none has exactly those, and none comes out of its bed or
/// leaves a wider joint than whoever laid the wall allows.
#[test]
fn every_brick_of_a_wall_is_one_of_its_own() {
    use gem_core::tuning::bond::{BACK, WAYS};
    use gem_matter::blocks::{PART, Sort};
    let w = World::lab_walls(5, Biome::Cistern, 2);
    let all = w.floor.stands_in([0., 0., -1.], [w.floor.w as f32, w.floor.h as f32, 6.], false);
    let part = |v: f32| (v / gem_matter::GRAIN * PART as f32).round() as i32;
    let (mut seen, mut n) = (std::collections::HashSet::new(), 0);
    for p in all.pieces.iter().filter(|p| p.kind == Kind::Laid && p.of == Stuff::Brick) {
        let bed = [0, 1, 2].map(|k| part(p.to[k] - p.from[k]));
        let one = Sort::Brick.one(w.floor.seed, p.from.map(part), Some(bed));
        for k in 0..3 { let less = bed[k] - one.size[k]; assert!(less >= 1 && less <= WAYS[3].joint * PART + BACK, "{one:?} in {bed:?}"); }
        assert!(one.size != Sort::Brick.row().size);
        assert!(one.lean.iter().all(|l| l.abs() <= WAYS[3].out[0].1 * PART) && one.corners.iter().all(|c| *c < bed[0].min(bed[1]) / 2));
        n += 1;
        seen.insert(one.own);
    }
    println!("{n} bricks");
    assert!(n > 500 && seen.len() == n, "{} of {n}", seen.len());
}
