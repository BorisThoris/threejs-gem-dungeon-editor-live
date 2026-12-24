//! Where a mason's work ends and the hill goes on. A wall stops where whoever built it gave up, and behind it the rock has been
//! dug into, or was hollow all along; and some ways between rooms were never built at all, but hacked through by hand, round
//! whatever was too hard. All that is said of such ground is that it is rock (`Soil::Rock`): how it lies follows from that
//! (`caves::lie`), and so does how it is drawn, that its corners were never square, and that nobody hung a banner on it.

use super::caves::lumps;
use super::layout::Plot;
use super::mission::Link;
use crate::land::Soil;
use crate::map::{Floor, RoomKind, Tile};
use crate::place::Shape;
use crate::rng::Rng;
use RoomKind::*;

/// How many of the built rooms that have rock enough behind a wall break into it.
const OFTEN: f32 = 0.5;
/// How many of the ways between two plain rooms were dug by hand. One that ends in a cave always was.
const BY_HAND: f32 = 0.25;
/// How broad and how deep a bay is, in tiles, and the fewest it is worth the digging for.
const BROAD: (i32, i32) = (4, 8);
pub(super) const DEEP: (i32, i32) = (3, 5);
const LEAST: usize = 9;
/// Tiles of rock left between a bay and whatever else there is.
const APART: i32 = 2;

fn plain(k: RoomKind) -> bool { matches!(k, Normal | Treasure) }

/// Did nobody build this way?
pub fn by_hand(f: &Floor, l: &Link, dice: &mut Rng) -> bool {
    let ends = [l.a, l.b];
    l.hidden || ends.iter().any(|&r| f.site(r).shape == Shape::Cave && plain(f.rooms[r].kind)) || ends.iter().all(|&r| plain(f.rooms[r].kind)) && dice.chance(BY_HAND)
}
/// What it costs to dig there beyond what any ground does: the hill is hard in lumps, and one goes round them.
pub fn hard(salt: u32, x: i32, y: i32) -> u16 { (lumps(salt, x, y, 4, 11) - 3).max(0) as u16 }

/// Ground that nobody built, before anything is put in it.
pub fn dig(p: &mut Plot, rng: &mut Rng) {
    p.f.soil = vec![Soil::Built; p.f.tiles.len()];
    for r in 0..p.f.rooms.len() {
        if !plain(p.f.rooms[r].kind) { continue; }
        match p.f.site(r).shape {
            Shape::Cave => for i in 0..p.f.tiles.len() { if p.f.room_at[i] == r as i16 { p.f.soil[i] = Soil::Rock; } },
            // Whoever sleeps there keeps the walls whole.
            Shape::Court => {}
            _ if p.f.haven(r) => {}
            _ => if rng.chance(OFTEN) { bay(p, r, rng); },
        }
    }
    for k in 0..p.ways.len() { if p.ways[k].dug { for n in 0..p.ways[k].tiles.len() {
        let (x, y) = p.ways[k].tiles[n];
        let i = p.at(x, y);
        if p.f.door_at[i] < 0 { p.f.soil[i] = Soil::Rock; }
    } } }
    if !p.f.soil.contains(&Soil::Rock) { p.f.soil = vec![]; }
    p.f.wall_up();
}

/// Opens a stretch of one wall of a room, and the rock behind it. The wall stands on either side of the hole.
fn bay(p: &mut Plot, r: usize, rng: &mut Rng) {
    let (m, salt) = (p.f.rooms[r].clone(), rng.next());
    // Told in steps out of the room (`d`, the first one the wall itself) and along the wall (`v`).
    let mut found: Vec<Vec<(i32, i32)>> = vec![];
    for side in 0..4 {
        let along = if side % 2 == 0 { (m.y, m.h) } else { (m.x, m.w) };
        // The last tile of the room on that side, with nothing standing on it.
        let edge = |v: i32| -> Option<i32> {
            let (from, len) = if side % 2 == 0 { (m.x, m.w) } else { (m.y, m.h) };
            let at = |u: i32| if side % 2 == 0 { (u, v) } else { (v, u) };
            let own = |u: &i32| { let (x, y) = at(*u); p.f.room_at[p.at(x, y)] == r as i16 };
            let u = if side < 2 { (from..from + len).rev().find(own) } else { (from..from + len).find(own) }?;
            // In the notch of a cross or an ell it would be a hole in the room's own shape, and not one in its outer wall.
            if u != if side < 2 { from + len - 1 } else { from } { return None; }
            let (x, y) = at(u);
            matches!(p.grids[r].at(x - m.x + 1, y - m.y + 1), b'.' | b':' | b',' | b'm' | b'x' | b'w' | b'R').then_some(u)
        };
        let edges: Vec<Option<i32>> = (along.0..along.0 + along.1).map(edge).collect();
        for _ in 0..4 {
            let (wide, deep) = (rng.int(BROAD.0, BROAD.1), rng.int(DEEP.0, DEEP.1));
            if along.1 < wide + 2 { continue; }
            // With a tile of whole wall to either side.
            let k = rng.int(1, along.1 - wide - 1);
            let Some(u) = edges[k as usize] else { continue };
            if edges[k as usize - 1..=(k + wide) as usize].iter().any(|e| *e != Some(u)) { continue; }
            let out = if side < 2 { 1 } else { -1 };
            let mut all: Vec<(i32, i32)> = vec![];
            for d in 1..=deep { for s in 0..wide {
                let (x, y) = if side % 2 == 0 { (u + out * d, along.0 + k + s) } else { (along.0 + k + s, u + out * d) };
                let back = if side % 2 == 0 { (x - out, y) } else { (x, y - out) };
                // An egg cut in half, gnawed at. Each tile is come to from the one before it.
                let (a, b) = (2 * s + 1 - wide, d - 1);
                let round = a * a * 100 / (wide * wide) + b * b * 100 / (deep * deep);
                if (d == 1 || all.contains(&back)) && round <= 58 + lumps(salt, x, y, 2, 50) { all.push((x, y)); }
            } }
            if all.len() >= LEAST && all.iter().all(|&(x, y)| free(p, r, x, y)) && sound(p, &all) { found.push(all); }
        }
    }
    // The biggest: rock is dear to dig, and nobody stops at a scratch.
    let Some(all) = found.into_iter().max_by_key(Vec::len) else { return };
    for (x, y) in all {
        p.open(x, y, Tile::Floor);
        let i = p.at(x, y);
        (p.f.room_at[i], p.f.soil[i], p.f.flags[i]) = (r as i16, Soil::Rock, 0);
    }
}

/// Closed ground with nothing near it but the room it belongs to, and no doorway.
fn free(p: &Plot, r: usize, x: i32, y: i32) -> bool {
    let f = &p.f;
    if x < 3 + APART || y < 3 + APART || x >= f.w - 3 - APART || y >= f.h - 3 - APART || f.tiles[p.at(x, y)].open() { return false; }
    (-APART..=APART).all(|b| (-APART..=APART).all(|a| { let i = p.at(x + a, y + b); !f.tiles[i].open() || f.room_at[i] == r as i16 && f.door_at[i] < 0 && f.tiles[i] != Tile::Water }))
}
/// No wall so thin that one sees over it from north or south.
fn sound(p: &Plot, all: &[(i32, i32)]) -> bool {
    let open = |x: i32, y: i32| all.contains(&(x, y)) || p.f.tiles[p.at(x, y)].open();
    all.iter().all(|&(x, y)| [1, -1].iter().all(|d| open(x, y + d) || !open(x, y + 2 * d)))
}
