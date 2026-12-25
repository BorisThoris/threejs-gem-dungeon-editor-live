//! Up and down, for a floor seen from inside it: low passages opening into tall rooms, pits, pools and platforms.
//! For the eye only. Doorways are always level with one another; everything between them may step a quarter at a time.

use gem_matter::same::Alike;
use super::layout::Plot;
use crate::land::Soil;
use crate::map::{Biome, DOOR_H, DoorKind, Floor, RoomKind, STEP, Tile, ThingKind};
use crate::place::Shape;
use crate::rng::Rng;
use RoomKind::*;
use ThingKind::*;

const PASSAGE: f32 = DOOR_H;
/// An open way through a thick wall, and the lower edge of it on either side.
const GATE: f32 = 3.4;
const ARCH: f32 = 2.9;
/// The least a room may be, and what is kept over a head wherever the floor climbs.
const LOW: f32 = 3.;
const HEAD: f32 = 2.75;
/// Tiles of floor that make a room a hall.
pub const HALL: usize = 200;

/// How a plain room's floor lies.
#[derive(Clone, Copy)]
enum Lie { Level, Well, Mound, Stage, Drop }

/// Steps outwards from `seeds` over the tiles `on` allows. The seeds count as `first`.
pub(crate) fn spread(w: usize, n: usize, seeds: Vec<usize>, first: i32, on: impl Fn(usize) -> bool) -> Vec<i32> {
    let mut d = vec![0; n];
    for &i in &seeds { d[i] = first; }
    let mut q = seeds;
    let mut k = 0;
    while k < q.len() {
        let i = q[k];
        k += 1;
        for j in [i + 1, i - 1, i + w, i - w] { if d[j] == 0 && on(j) { d[j] = d[i] + 1; q.push(j); } }
    }
    d
}

pub fn sculpt(p: &mut Plot, rng: &mut Rng) {
    let f = &mut p.f;
    let (w, wide, n) = (f.w as usize, f.w, f.tiles.len());
    let open: Vec<usize> = (0..n).filter(|&i| f.tiles[i].open()).collect();
    let round = |i: usize| [i - w - 1, i - w, i - w + 1, i - 1, i + 1, i + w - 1, i + w, i + w + 1];
    let beside = |i: usize| [i + 1, i - 1, i + w, i - w];
    // How deep in its room a tile lies, counted from the walls and from the ways in; and how far along its passage.
    let room = |i: usize| f.room_at[i];
    // Where a wall was broken through, the built part keeps its shape, and the rock behind is no part of it.
    let rock: Vec<bool> = (0..n).map(|i| f.soil.get(i) == Some(&Soil::Rock)).collect();
    let same = |i: usize, j: usize| f.tiles[j].open() && room(i) == room(j) && rock[i] == rock[j];
    let walls: Vec<usize> = open.iter().copied().filter(|&i| room(i) >= 0 && round(i).iter().any(|&j| !same(i, j))).collect();
    let gates: Vec<usize> = open.iter().copied().filter(|&i| room(i) >= 0 && beside(i).iter().any(|&j| f.tiles[j].open() && !same(i, j))).collect();
    let (mut rim, mut deep) = (spread(w, n, walls, 1, |i| room(i) >= 0), spread(w, n, gates, 1, |i| room(i) >= 0));
    let sills: Vec<usize> = open.iter().copied().filter(|&i| f.door_at[i] >= 0).collect();
    let along = spread(w, n, sills, 1, |i| f.tiles[i].open() && room(i) < 0);
    for &i in &open { rim[i] = rim[i].max(1); deep[i] = deep[i].max(1); }

    let mut q = vec![0i32; n];
    for r in 0..f.rooms.len() {
        let kind = f.rooms[r].kind;
        let m = &f.rooms[r];
        let all: Vec<usize> = (m.y..m.y + m.h).flat_map(|y| (m.x..m.x + m.w).map(move |x| (y * wide + x) as usize)).filter(|&i| f.room_at[i] == r as i16).collect();
        let (hall, lying) = (all.len() > HALL, m.w >= m.h);
        let far = all.iter().map(|&i| deep[i]).max().unwrap_or(1);
        let heart = f.things.iter().find(|t| t.room == r && matches!((kind, t.kind), (Shrine, Font) | (Exit, Stairs) | (Shop, Shopkeeper) | (Arena, Plinth) | (Memory | Ledger, Lectern)))
            .map(|t| if t.kind == Stairs { f.exit } else { (t.x, t.y) }).map(|c| (c.0 as i32, c.1 as i32));
        // Rings about whatever the room is for.
        let ring = |i: usize| heart.map_or(99, |c| (i as i32 % f.w - c.0).abs().larger((i as i32 / f.w - c.1).abs()));
        let lie = if hall { *rng.pick(&[Lie::Well, Lie::Well, Lie::Well, Lie::Mound]) } else { *rng.pick(&[Lie::Level, Lie::Well, Lie::Mound, Lie::Stage, Lie::Stage, Lie::Drop]) };
        let lie = if f.made_of(r).is_some_and(|m| m.sinks()) { Lie::Well } else { lie };
        // One that goes round something is too narrow for a well with a brim that wide, and what is let into it needs one.
        let brim = if f.made_of(r).is_some_and(|m| m.sinks()) && all.iter().all(|&i| rim[i] < 3) { 1 } else { 2 };
        // What lies low has to have somewhere low to lie, and what must not come to it stands on the level.
        let bed = f.made.iter().find(|m| m.room == r && m.what.hollows()).and_then(|m| Some((m.what, m.lies.first()?))).map(|(m, l)| (m, l.x as i32, l.y as i32));
        for &i in &all {
            let (rim, deep) = (rim[i], deep[i]);
            if let Some(b) = bed { q[i] = -b.0.hollow(i as i32 % wide - b.1, i as i32 / wide - b.2); continue; }
            q[i] = match kind {
                Normal | Treasure => match lie {
                    Lie::Level => 0,
                    Lie::Well => -(rim - brim).clamp(0, if hall { 3 } else { 2 }), Lie::Mound => (rim - 2).clamp(0, 2),
                    Lie::Stage => (deep - far * 3 / 5).clamp(0, 2), Lie::Drop => -(deep - far * 3 / 5).clamp(0, 2),
                },
                Shrine | Exit => (4 - ring(i)).clamp(0, 2),
                Shop | Memory | Ledger => (ring(i) < 2) as i32,
                // Down into the bowl, and up again to what is in the middle of it.
                Arena => (-(rim - 1).clamp(0, 3)).larger(-ring(i)),
                Vault | Secret => -(deep - 1).clamp(0, 2),
                _ => 0,
            };
        }

        let top = match kind { Shrine | Exit => 4.25, Arena => 4.5, Vault | Secret | Trap | Shop => LOW, _ => match all.len() { 0..=80 => 3.25, 81..=130 => 3.5, 131..=HALL => 4., 321.. => 5.5, _ => 4.5 } };
        let (flat, phase) = (rng.chance(0.25), rng.int(0, 3));
        let salt = rng.next();
        for &i in &all {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let vault = (LOW + (rim[i] - 1) as f32 * 0.5).smaller(top);
            let mut c = match f.built_at(i) {
                _ if hall || matches!(kind, Shrine | Exit | Arena) => if rim[i] < 3 { LOW } else { vault.larger(top - 0.5) },
                // Never touched by a mason.
                Biome::Moss => { let mut h = Rng::new(salt ^ (y / 2 * 512 + x / 2) as u32); vault.smaller(top) - h.int(0, 2) as f32 * 0.25 }
                Biome::Timber => if (if lying { x } else { y } + phase) % 4 == 0 { LOW } else { top },
                _ if flat => top,
                _ => vault,
            };
            if deep[i] == 1 { c = c.smaller(LOW); }
            f.ceil[i] = c.larger(LOW);
        }
    }

    // A long passage goes down and up again, or over; its roof goes with it, and lifts once in the middle.
    for way in &p.ways {
        let (swing, bay) = if way.dug || way.gate || way.core < 28 { (0, false) } else { (*rng.pick(&[-1, -1, 0, 1]), rng.chance(0.6)) };
        let far = way.tiles.iter().map(|&(x, y)| along[(y * f.w + x) as usize]).max().unwrap_or(1);
        for &(x, y) in &way.tiles {
            let i = (y * f.w + x) as usize;
            q[i] = swing * (along[i] - 3).clamp(0, 2);
            f.ceil[i] = if way.gate { GATE } else { PASSAGE } + if bay && along[i] > far - 3 && along[i] > 3 { 0.75 } else { 0. };
        }
    }

    // Water lies level, a step down from whatever is round it.
    let mut pools: Vec<Vec<usize>> = vec![];
    let mut wet = vec![false; n];
    for &i in &open {
        if f.tiles[i] != Tile::Water || wet[i] { continue; }
        wet[i] = true;
        let mut pool = vec![i];
        let mut k = 0;
        while k < pool.len() { for j in beside(pool[k]) { if f.tiles[j] == Tile::Water && !wet[j] { wet[j] = true; pool.push(j); } } k += 1; }
        pools.push(pool);
    }
    for _ in 0..2 {
        for pool in &pools { let level = pool.iter().map(|&i| q[i]).max().unwrap_or(0).min(-1); for &i in pool { q[i] = level; } }
        // Too steep: whichever of the two is further from the level gives way, and the bank before the water.
        loop {
            let mut moved = false;
            for &i in &open { for j in [i + 1, i + w] {
                if !f.tiles[j].open() || (q[i] - q[j]).abs() < 2 { continue; }
                let weight = |k: usize| (q[k].abs(), f.tiles[k] != Tile::Water);
                let k = if weight(i) >= weight(j) { i } else { j };
                q[k] -= q[k].signum();
                moved = true;
            } }
            if !moved { break; }
        }
    }
    for &i in &open { f.ground[i] = q[i] as f32 * STEP; }
    for &i in &open { f.ceil[i] = if f.door_at[i] >= 0 { if f.doors[f.door_at[i] as usize].kind == DoorKind::Arch { ARCH } else { DOOR_H } } else if f.room_at[i] >= 0 { f.ceil[i].larger(f.ground[i] + HEAD) } else { f.ceil[i] + f.ground[i].larger(0.) }; }
    // Where nobody built, the ground lies as it likes, with dice of its own. What has its hollow made to order keeps it.
    for r in 0..f.rooms.len() {
        if f.site(r).shape == Shape::Cave && f.made_of(r).is_some_and(|m| m.hollows()) { continue; }
        let on: Vec<bool> = (0..n).map(|i| rock[i] && f.room_at[i] == r as i16).collect();
        if on.contains(&true) { let salt = Rng::named(f.seed, &format!("cave{}:{r}", f.depth)).next(); super::caves::lie(f, on, Some(r), super::caves::PLAIN, salt); }
    }
    for (k, way) in p.ways.iter().enumerate().filter(|w| w.1.dug) {
        let mut on = vec![false; n];
        for &(x, y) in &way.tiles { let i = (y * f.w + x) as usize; on[i] = rock[i]; }
        let salt = Rng::named(f.seed, &format!("dug{}:{k}", f.depth)).next();
        super::caves::lie(f, on, None, super::caves::PLAIN, salt);
    }
    clad(f);
}

/// Walls reach as high and as low as anything beside them, so nobody sees over or under one.
pub fn clad(f: &mut Floor) {
    let w = f.w as usize;
    for i in 0..f.tiles.len() {
        if f.tiles[i] != Tile::Wall { continue; }
        let near = [-1, 0, 1].into_iter().flat_map(|dy: i32| [-1, 0, 1].map(move |dx: i32| (i as i32 % w as i32 + dx, i as i32 / w as i32 + dy)))
            .filter(|&(x, y)| x >= 0 && y >= 0 && x < f.w && y < f.h).map(|(x, y)| y as usize * w + x as usize).filter(|&j| f.tiles[j].open());
        let (lo, hi) = near.fold((0f32, 0f32), |(lo, hi), j| (lo.smaller(f.ground[j]), hi.larger(f.ceil[j])));
        (f.ground[i], f.ceil[i]) = (lo, hi);
    }
}
