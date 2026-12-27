//! Running water in a room: it comes out of a hole high in a wall, falls, and goes to the pool that is there already, in a bed
//! of its own. What has come down through the hill has to come out somewhere. The bed is a step deep at most, so nobody is
//! kept from anything by it, and whatever stood in the room stands where it did.

use gem_matter::same::Alike;
use crate::map::*;
use crate::rng::Rng;
use crate::stream::{Spring, course};
use crate::tuning::brook::*;
use crate::building::SIDES;

fn beside(f: &Floor, i: usize) -> [usize; 4] {
    SIDES.map(|(dx, dy)| (i as i32 + dx + dy * f.w) as usize)
}

/// Lowest this tile can go without leaving a step too high to climb back out.
fn bed_limit(f: &Floor, i: usize) -> f32 {
    beside(f, i).into_iter().filter(|&j| f.tiles[j].open())
        .map(|j| f.ground[j] - STEP)
        .fold((f.ground[i] - DEEP).larger(-RELIEF), Alike::larger)
}

/// Lets one rise somewhere on a floor, if there is a room for it.
pub fn rises(f: &mut Floor, rng: &mut Rng) {
    if !rng.chance(OFTEN) { return; }
    let n = f.tiles.len();
    let has: Vec<usize> = (0..f.rooms.len()).filter(|&r| f.rooms[r].kind == RoomKind::Normal && !f.made_of(r).is_some_and(|m| m.hollows()) && (0..n).any(|i| f.room_at[i] == r as i16 && f.tiles[i] == Tile::Water)).collect();
    if has.is_empty() { return; }
    let from = rng.int(0, has.len() as i32 - 1) as usize;
    for k in 0..has.len() {
        let r = has[(from + k) % has.len()];
        // From one wall after the other, the longest way first.
        let mut ways = ways(f, r);
        ways.sort_by_key(|w| (std::cmp::Reverse(w.1.len()), w.0));
        for (wall, bed) in ways.into_iter().take(TRIES) { if lay(f, r, wall, &bed) { return; } }
    }
}

/// Every place in a room where water could come out of the wall, and its way from there to the pool: over free floor, never up.
fn ways(f: &Floor, r: usize) -> Vec<(usize, Vec<usize>)> {
    let (w, n) = (f.w as usize, f.tiles.len());
    let mut taken = vec![false; n];
    for t in f.things.iter().filter(|t| !t.gone) { taken[f.idx(t.x, t.y)] = true; }
    let free = |i: usize| f.room_at[i] == r as i16 && f.tiles[i] == Tile::Floor && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && !taken[i]
        && beside(f, i).iter().all(|&j| !f.tiles[j].open() || f.room_at[j] == r as i16)
        && bed_limit(f, i) <= f.ground[i] + 0.001;
    // Backwards from the pool, so that everything knows its way there.
    let mut next = vec![usize::MAX; n];
    let mut q: Vec<usize> = vec![];
    for i in (0..n).filter(|&i| free(i)) { if beside(f, i).iter().any(|&j| f.tiles[j] == Tile::Water && f.room_at[j] == r as i16) { next[i] = i; q.push(i); } }
    let mut k = 0;
    while k < q.len() {
        let i = q[k];
        k += 1;
        for j in beside(f, i) { if next[j] == usize::MAX && free(j) && f.ground[j] >= f.ground[i] - 0.001 { next[j] = i; q.push(j); } }
    }
    let mut out = vec![];
    for &i in &q {
        if f.ceil[i] - f.ground[i] < HIGH + 0.4 { continue; }
        for (k, (dx, dy)) in SIDES.iter().enumerate() {
            let wall = beside(f, i)[k];
            // Whole wall round about it, and nothing hanging there.
            let side = |s: i32| (wall as i32 + (dy * s) + (dx * s) * w as i32) as usize;
            if ![-1, 0, 1].iter().all(|s| f.tiles[side(*s)] == Tile::Wall && f.door_at[side(*s)] < 0) { continue; }
            let mut bed = vec![i];
            while let Some(&at) = bed.last() && next[at] != at { bed.push(next[at]); }
            if (SHORT..=LONG).contains(&bed.len()) { out.push((wall, bed)); }
        }
    }
    out
}

/// Digs the bed and lets the water in. If it does not go where it should, everything is as it was.
fn lay(f: &mut Floor, r: usize, wall: usize, bed: &[usize]) -> bool {
    let was: Vec<_> = bed.iter().map(|&i| f.ground[i]).collect();
    // Work back from the pool to keep the stream descending even where the cut must be shallow.
    let mut downstream = f32::NEG_INFINITY;
    let mut heights = Vec::with_capacity(bed.len());
    for (&i, &ground) in bed.iter().zip(&was).rev() {
        let height = bed_limit(f, i).larger(downstream);
        if height > ground + 0.001 { return false; }
        downstream = height.smaller(ground);
        heights.push(downstream);
    }
    for (&i, height) in bed.iter().zip(heights.into_iter().rev()) { f.ground[i] = height; }
    let s = Spring { x: wall as i32 % f.w, y: wall as i32 / f.w, wide: 1, high: Some(f.ground[bed[0]] + HIGH), deep: crate::tuning::stream::STANDS };
    let all = course(f, &s, &vec![0.; f.tiles.len()]);
    let home = all.last().is_some_and(|l| beside(f, l.at as usize).into_iter().any(|j| f.tiles[j] == Tile::Water && f.room_at[j] == r as i16));
    if home && (2..=bed.len() + 3).contains(&all.len()) && all.iter().skip(1).all(|a| f.room_at[a.at as usize] == r as i16) { f.springs.push(s); return true; }
    for (&i, height) in bed.iter().zip(was) { f.ground[i] = height; }
    false
}
