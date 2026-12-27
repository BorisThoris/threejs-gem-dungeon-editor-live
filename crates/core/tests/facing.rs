//! What one sees of a wall is the stones it is built of.

use gem_core::bond::{self, TILE};
use gem_core::map::{Floor, Options};
use gem_core::tuning::facing::{EMPTY, GAPES, MORTAR, OUTEST, SEEN};
use std::collections::{HashMap, HashSet};

fn floor(seed: u32, depth: u32) -> Floor { let mut f = Floor::generate(seed, depth, Options::default()); f.walls.plots = bond::plots(&f); f }
fn faces(f: &Floor) -> Vec<(i32, i32, usize)> { (0..f.h).flat_map(|y| (0..f.w).flat_map(move |x| (0..4).map(move |k| (x, y, k)))).filter(|t| f.walled(t.0, t.1, t.2)).collect() }

#[test]
fn every_stone_one_sees_is_one_the_wall_is_built_of() {
    let f = floor(518, 3);
    let mut look = f.facing();
    let all = faces(&f);
    assert!(all.len() > 200);
    for (x, y, k) in all.into_iter().step_by(7) {
        let (a, b) = [(x - 1, y), (x, y - 1), (x + 1, y), (x, y + 1)][k];
        let there: HashSet<u32> = bond::stones(&f, a, b).iter().map(|s| s.own).collect();
        let (low, high) = (f.ground[(y * f.w + x) as usize].floor() as i32, f.ceil[(y * f.w + x) as usize].ceil() as i32);
        let seen = look.seen(x, y, k, high, (high - low) as usize);
        let stones: HashSet<u32> = seen.iter().filter_map(|g| g.of.map(|o| o.0)).collect();
        // Over a doorway there may be one, and that is all.
        let p = f.walls.plots[(b * f.w + a) as usize];
        // Or none, if the roof on this side is lower than it.
        let few = if p.is == bond::Is::Wall { 3 } else { (f.ceil[(y * f.w + x) as usize] * TILE as f32 > p.lo as f32 + 1.) as usize };
        assert!(stones.len() >= few && stones.is_subset(&there), "{x} {y} {k}: {} of {}, {:?}", stones.len(), there.len(), p);
        assert!(seen.iter().all(|g| (g.high as i32) <= OUTEST));
    }
}
/// Told by how far it stands out in the middle, and by how much wall it takes up.
#[test]
fn no_wall_is_flat_and_its_stones_are_of_unlike_size() {
    let f = floor(518, 3);
    let mut look = f.facing();
    let (mut out, mut size): (HashMap<u32, i32>, HashMap<u32, i32>) = Default::default();
    for (x, y, k) in faces(&f).into_iter().step_by(3) {
        let high = f.ceil[(y * f.w + x) as usize].floor() as i32;
        for g in look.seen(x, y, k, high, 2) { if let Some((id, _)) = g.of { *size.entry(id).or_default() += 1; let o = out.entry(id).or_insert(i32::MIN); *o = (*o).max(g.high as i32); } }
    }
    let share = |is: &dyn Fn(i32) -> bool| out.values().filter(|o| is(**o)).count() as f32 / out.len() as f32;
    // A few stand out clearly, and as few lie back.
    assert!((0.01..0.2).contains(&share(&|o| o >= 7)), "{}", share(&|o| o >= 7));
    assert!((0.05..0.5).contains(&share(&|o| o <= -3)), "{}", share(&|o| o <= -3));
    let mut sizes: Vec<i32> = size.into_values().filter(|s| *s > 20).collect();
    sizes.sort();
    assert!(sizes[sizes.len() * 9 / 10] > 3 * sizes[sizes.len() / 10], "{} {}", sizes[sizes.len() / 10], sizes[sizes.len() * 9 / 10]);
}
/// A wall that is cracked through opens along its own joints, further with every blow, and what lies away from it is as it was.
#[test]
fn a_cracked_wall_opens_along_its_joints() {
    let (mut tried, mut slid) = (0, 0);
    for (seed, depth) in [(518, 3), (7, 1), (26, 3)] {
        let f = floor(seed, depth);
        for (x, y, k) in faces(&f).into_iter().step_by(41) {
            let (a, b) = [(x - 1, y), (x, y - 1), (x + 1, y), (x, y + 1)][k];
            let high = f.ceil[(y * f.w + x) as usize].floor() as i32;
            let mut was = f.facing().seen(x, y, k, high, 2);
            let whole = was.clone();
            if whole.iter().filter(|g| g.of.is_some()).count() < whole.len() / 2 { continue; }
            for much in [SEEN, GAPES - 1, GAPES] {
                let now = f.facing().cracked([((a, b), much)]).seen(x, y, k, high, 2);
                let open = |s: &[gem_core::paving::Grain]| s.iter().filter(|g| g.of.is_none()).count();
                assert!(open(&now) >= open(&was) && open(&now) > open(&whole) && now.iter().zip(&whole).all(|(n, w)| n.of.is_none() || n.of == w.of), "{seed} at {x} {y} {k}, gone {much}: {} of {}", open(&now), open(&was));
                // Never so far that it is all joint, and nothing behind it is seen.
                assert!(open(&now) < now.len() * 2 / 3, "{seed} at {x} {y} {k}: {} of {}", open(&now), now.len());
                slid += now.iter().zip(&whole).filter(|(n, w)| n.of.is_some() && n.high != w.high).count();
                was = now;
            }
            assert!(was.iter().filter(|g| g.of.is_none()).map(|g| g.high as i32).min().unwrap() < -MORTAR - GAPES * EMPTY / 2);
            assert_eq!(f.facing().cracked([((a + 9, b + 9), GAPES)]).seen(x, y, k, high, 2), whole);
            tried += 1;
        }
    }
    assert!(tried > 5 && slid > 0, "{tried} {slid}");
}
#[test]
fn mortar_lies_behind_the_stones_beside_it() {
    let f = floor(7, 1);
    let mut look = f.facing();
    let (x, y, k) = faces(&f)[20];
    let seen = look.seen(x, y, k, f.ceil[(y * f.w + x) as usize].floor() as i32, 2);
    let joints = seen.iter().filter(|g| g.of.is_none()).count();
    assert!(joints > 40 && joints < (TILE * TILE) as usize, "{joints}");
    assert!(seen.iter().all(|g| g.of.is_some() || g.high as i32 <= -MORTAR));
}
