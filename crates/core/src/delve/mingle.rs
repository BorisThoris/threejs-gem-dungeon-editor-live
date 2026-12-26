//! Where one kind of place turns into the next. Every room was given something to be built like; here that spreads on foot, out of its
//! doors and along the passages, until it meets what comes the other way. Nothing comes through a vault's door or a wall
//! that is still whole, so what is shut in stays what it is.
//!
//! How far a place is from being like something is a walk: from the rooms that are, and more easily over ground that suits it. So a
//! border has reasons. It lies half way between two rooms if the ground does not care, and well inside the one of them that was
//! built where it should not have been. By a stair what is beyond it shows already, and what was left behind still does.

use gem_matter::same::Alike;
use super::layout::Plot;
use crate::hill::Hill;
use crate::map::{Biome, DoorKind, Floor, Tile};
use crate::nature::biome_wants;
use crate::place::Blend;
use crate::rng::hash;
use crate::tuning::{FLOORS, mingle::*};

/// What a floor's rooms are built like.
pub fn palette(seed: u32, depth: u32) -> [Biome; 3] { Hill::of(seed).palette(depth) }
/// What of the floor beyond a stair there is none of on this one, and which of it this stair goes to.
pub fn beyond(seed: u32, depth: u32, other: u32) -> Option<Biome> {
    if other == 0 || other > FLOORS || other == depth { return None; }
    let here = palette(seed, depth);
    let new: Vec<Biome> = palette(seed, other).into_iter().filter(|b| !here.contains(b)).collect();
    // The same stair from both of its ends.
    let which = seed ^ hash("stair").wrapping_add(depth.smaller(other));
    (!new.is_empty()).then(|| new[(which.wrapping_mul(0x9e37_79b1) >> 16) as usize % new.len()])
}

/// 0 to 255, and never far from what it is a few tiles on.
fn whim(salt: u32, x: i32, y: i32) -> u32 {
    let at = |cx: i32, cy: i32| { let h = (salt ^ (cx as u32).wrapping_mul(0x85eb_ca6b) ^ (cy as u32).wrapping_mul(0xc2b2_ae35)).wrapping_mul(0x9e37_79b1); (h ^ h >> 15).wrapping_mul(0x2545_f491) >> 24 };
    let (cx, cy, fx, fy) = (x / 4, y / 4, x as u32 % 4, y as u32 % 4);
    ((at(cx, cy) * (4 - fx) + at(cx + 1, cy) * fx) * (4 - fy) + (at(cx, cy + 1) * (4 - fx) + at(cx + 1, cy + 1) * fx) * fy) / 16
}

/// How many steps every open tile is from being like `b`.
fn walk(f: &Floor, b: Biome, stairs: [(Option<Biome>, usize); 3], from_stairs: bool) -> Vec<u32> {
    let (w, wants, salt) = (f.w, biome_wants(b), f.seed ^ hash("mingle").wrapping_add(f.depth * 8 + b as u32));
    let mut far = vec![u32::MAX; f.tiles.len()];
    // Who comes next, by how far off they are: no way is long, so a list for every distance does.
    let mut next: Vec<Vec<u32>> = vec![];
    fn wait(next: &mut Vec<Vec<u32>>, d: u32, i: usize) { let d = d as usize; if next.len() <= d { next.resize(d + 1, vec![]); } next[d].push(i as u32); }
    let built = !from_stairs && f.rooms.iter().any(|r| r.biome == b);
    // From this side of a door to the other: more, or no way.
    let sill = |i: usize| match usize::try_from(f.door_at[i]).ok().map(|d| f.doors[d].kind) { None | Some(DoorKind::Arch) => Some(0), Some(DoorKind::Vault | DoorKind::Crack) => None, _ => Some(SILL) };
    for i in 0..f.tiles.len() {
        if !f.tiles[i].open() { continue; }
        let (x, y) = (i as i32 % w, i as i32 / w);
        let has = f.nature.has(x as f32 + 0.5, y as f32 + 0.5);
        let suits: f32 = wants.iter().zip(has).map(|(w, h)| w * h).sum::<f32>().clamp(0., 1.);
        let own = built && usize::try_from(f.room_at[i]).is_ok_and(|r| f.rooms[r].biome == b);
        // Nobody asks for what is not built here at all, but at a stair.
        let mut d = if own { 0 } else if built { FOREIGN } else { u32::MAX / 2 };
        d += ((1. - suits) * if own { BUILT_SO } else { UNFIT } as f32) as u32 + whim(salt, x, y) * RAGGED / 255;
        if stairs.contains(&(Some(b), i)) { d = STAIR; }
        far[i] = d;
        if d < u32::MAX / 2 { wait(&mut next, d, i); }
    }
    let mut d = 0;
    while (d as usize) < next.len() {
        // Nothing is nearer than a step, so nobody joins the list that is being gone through.
        for i in std::mem::take(&mut next[d as usize]) {
            let i = i as usize;
            if d > far[i] { continue; }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let at = |dx: i32, dy: i32| (i as i32 + dy * w + dx) as usize;
                let j = at(dx, dy);
                if !f.tiles[j].open() || dx != 0 && dy != 0 && !(f.tiles[at(dx, 0)].open() && f.tiles[at(0, dy)].open()) { continue; }
                let through = if f.door_at[i] == f.door_at[j] { Some(0) } else { sill(i).larger(sill(j)).filter(|_| sill(i).is_some() && sill(j).is_some()) };
                let Some(more) = through else { continue };
                let to = d + if dx != 0 && dy != 0 { 7 } else { 5 } + more;
                if to < far[j] { far[j] = to; wait(&mut next, to, j); }
            }
        }
        d += 1;
    }
    far
}

/// Rooms are not all of a size, so few of them may be most of a floor. What has more than its share of the ground gives way at its
/// edges until it has not, or until there is little left to give but the middles of its rooms.
fn give_way(f: &Floor, fars: &mut [Option<Vec<u32>>], stairs: [(Option<Biome>, usize); 3]) {
    // But not where it comes up or down a stair: there it stays as near as it was.
    let mut steps: [Option<Vec<u32>>; 6] = Default::default();
    let open: Vec<usize> = (0..f.tiles.len()).filter(|i| f.tiles[*i].open()).collect();
    for _ in 0..GIVES {
        let mut has = vec![0usize; fars.len()];
        for &i in &open { if let Some((_, b)) = fars.iter().enumerate().filter_map(|(b, far)| far.as_ref().map(|far| (far[i], b))).min() { has[b] += 1; } }
        let Some(most) = (0..has.len()).max_by_key(|b| has[*b]).filter(|b| has[*b] as f32 > open.len() as f32 * GROUND) else { return };
        let b = Biome::ALL[most];
        let near = stairs.iter().any(|s| s.0 == Some(b)).then(|| &*steps[most].get_or_insert_with(|| walk(f, b, stairs, true)));
        for (i, v) in fars[most].iter_mut().flatten().enumerate() { *v = v.saturating_add(GIVEN).smaller(near.map_or(u32::MAX, |n| n[i])); }
    }
}

/// Once the rooms are dug and the stairs hang, before anything lies about.
pub(super) fn mingle(p: &mut Plot) {
    let f = &mut p.f;
    let foot = |at: (f32, f32)| f.idx(at.0, at.1);
    let stairs = [(beyond(f.seed, f.depth, f.depth + 1), foot(f.exit)), (beyond(f.seed, f.depth, f.depth - 1), foot(f.start)),
        // And what was seen of this floor from above is where whoever saw it comes out.
        (f.depth.checked_sub(1).and_then(|up| beyond(f.seed, up, f.depth)), foot(f.start))];
    let mut fars: Vec<Option<Vec<u32>>> = Biome::ALL.map(|b| (f.rooms.iter().any(|r| r.biome == b) || stairs.iter().any(|s| s.0 == Some(b))).then(|| walk(f, b, stairs, false))).into();
    give_way(f, &mut fars, stairs);
    let mut tiles: Vec<Blend> = (0..f.tiles.len()).map(|i| {
        if !f.tiles[i].open() { return Blend::default(); }
        // By how much further each is than the nearest, and the square of that: in the heart of a room there is next to nothing else.
        let least = fars.iter().flatten().map(|far| far[i]).min().unwrap_or(0);
        Blend::from(std::array::from_fn(|b| fars[b].as_ref().map_or(0., |far| { let k = SOFT / (SOFT + (far[i] - least).smaller(1 << 20) as f32); k * k })))
    }).collect();
    // A wall is like whatever it stands about.
    let was = tiles.clone();
    for y in 1..f.h - 1 { for x in 1..f.w - 1 {
        let i = (y * f.w + x) as usize;
        if f.tiles[i].open() { continue; }
        let mut sum = [0.; 6];
        for dy in -1..=1 { for dx in -1..=1 { for (s, v) in sum.iter_mut().zip(was[(i as i32 + dy * f.w + dx) as usize].0) { *s += v as f32; } } }
        tiles[i] = Blend::from(sum);
    } }
    f.plan.tiles = tiles;
    for r in 0..f.rooms.len() {
        let mut sum = [0.; 6];
        for (i, b) in f.plan.tiles.iter().enumerate() { if f.room_at[i] == r as i16 && f.tiles[i] != Tile::Void { for (s, v) in sum.iter_mut().zip(b.0) { *s += v as f32; } } }
        if let Some(s) = f.plan.sites.get_mut(r) {
            // A little room between two stairs may have less of what it was meant for than of them. It was meant for that all the same.
            let own = f.rooms[r].biome as usize;
            sum[own] = sum.iter().fold(0f32, |a, b| a.larger(*b));
            // Beside its own, which is all there can be, as `nature::blend` has it.
            s.blend = Blend(sum.map(|v| (v / sum[own].larger(1.) * 255.) as u8));
        }
    }
}
