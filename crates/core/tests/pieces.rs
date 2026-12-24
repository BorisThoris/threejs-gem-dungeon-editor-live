//! What stands here has one answer, whoever asks and whenever.

use gem_core::building::SIDES;
use gem_core::data::Delver;
use gem_core::map::Biome;
use gem_core::pieces::*;
use gem_core::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) ^ 11 }
fn tile(f: &map::Floor, x: i32, y: i32) -> Stands { f.stands_in([x as f32, y as f32, -4.], [x as f32 + 1., y as f32 + 1., 12.], false) }
fn walls(f: &map::Floor, every: usize) -> Vec<(i32, i32)> { (0..f.tiles.len()).filter(|i| f.walls.may[*i].is_some()).step_by(every).map(|i| (i as i32 % f.w, i as i32 / f.w)).collect() }

#[test]
fn the_first_blow_changes_nothing_but_what_it_struck() {
    let mut n = 0;
    for s in 0..12 {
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
            for (a, b) in was.joints.iter().zip(&now.joints) { assert_eq!(a, b, "seed {s} at {x} {y}"); }
            assert_eq!((was.pieces.len(), was.joints.len()), (now.pieces.len(), now.joints.len()));
            n += 1;
        }
    }
    assert!(n > 100, "{n}");
}

#[test]
fn pieces_fill_their_tile_and_know_their_neighbours() {
    for s in 0..6 {
        let w = World::new(seed(s), Delver::ALL[0]);
        for (x, y) in walls(&w.floor, 23) {
            let t = tile(&w.floor, x, y);
            for p in &t.pieces {
                assert_eq!(t.at(p.mid()).map(|q| q.id), Some(p.id));
                let (alone, joints) = w.floor.stands_at(p.mid()).unwrap();
                assert_eq!((alone, joints), (*p, t.round(p.id).copied().collect()));
                // Every side of it is told of, whole.
                for side in 0..6 {
                    let k = axis(side);
                    let face: f32 = (0..3).filter(|i| *i != k).map(|i| p.to[i] - p.from[i]).product();
                    let told: f32 = t.round(p.id).filter(|j| j.side as usize == side).map(|j| j.area()).sum();
                    assert!(told <= face + 1e-3 && told > 0., "{told} of {face} on side {side} of {p:?}");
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
                if o.kind == Kind::Laid { assert!(back.iter().any(|q| q.to == Some(j.of) && q.from == j.from && q.upto == j.upto && q.open == j.open && q.wide == j.wide), "{j:?}"); }
            }
        }
    }
}

#[test]
fn stones_of_one_wall_are_unlike() {
    let w = World::lab_walls(5, Biome::Stone, 2);
    let t = w.floor.stands_in([6., 8., 0.], [12., 9., 3.], false);
    let mut out: Vec<i32> = t.pieces.iter().map(|p| (p.out[0] * 1000.) as i32).collect();
    out.sort();
    out.dedup();
    assert!(out.len() > t.pieces.len() / 3, "{out:?}");
    assert!(out[0] < -10 && out[out.len() - 1] > 20, "{out:?}");
}

#[test]
fn a_piece_that_is_out_is_no_piece() {
    let mut w = World::lab_walls(5, Biome::Stone, 2);
    let p = [7.2, 8.2, 1.2];
    let was = tile(&w.floor, 7, 8);
    let k = (0..64).find(|k| w.floor.walls.at(7, 8).is_none_or(|t| t.has(*k)) && { let c = was.at(p).unwrap(); let q = &was.pieces[was.pieces.iter().position(|q| q.id == c.id).unwrap()]; q.from[2] == *k as f32 / 4. * 0.5 - 1. && k % 4 == 0 }).unwrap();
    w.lab_block_out(7, 8, k);
    for _ in 0..30 { w.step(&Input::default()); }
    let now = tile(&w.floor, 7, 8);
    assert_eq!(now.pieces.len() + 1, was.pieces.len());
    assert!(w.floor.stands_at(p).is_none() && w.floor.stands_at([7.7, 8.2, 1.2]).is_some());
}

#[test]
fn every_place_has_an_answer() {
    let w = World::new(seed(3), Delver::ALL[0]);
    let f = &w.floor;
    let i = (0..f.tiles.len()).find(|i| f.tiles[*i] == map::Tile::Floor && f.deck_over(*i).is_none()).unwrap();
    let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
    assert!(f.stands_at([x, y, f.ground[i] + 0.5]).is_none());
    assert_eq!(f.stands_at([x, y, f.ground[i] - 0.5]).unwrap().0.kind, Kind::Rock);
    assert_eq!(f.stands_at([x, y, f.ceil[i] + 5.]).unwrap().0.kind, Kind::Rock);
    assert_eq!(f.stands_at([-3., 5., 0.]).unwrap().0.kind, Kind::Rock);
    // A shaft from under the floor to over the roof: rock, air, rock, and nothing twice.
    let all = f.stands_in([x - 0.1, y - 0.1, f.ground[i] - 3.], [x + 0.1, y + 0.1, f.ceil[i] + 3.], true);
    let mut ids: Vec<_> = all.pieces.iter().map(|p| p.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), all.pieces.len());
    assert!(all.pieces.iter().any(|p| p.to[2] <= f.ground[i]) && all.pieces.iter().any(|p| p.from[2] >= f.ceil[i]));
}
