//! What a plain room was for, and what has become of it. Its walls are laid by `halls`; here is what stands within them. A work is a few
//! pieces, how they stand to each other and where they belong: they are set down one by one wherever there is room for them, so the
//! same work in other walls is another room. Somebody has been in it since, so a piece may be gone, and what fell or grew lies about.

use gem_matter::same::Alike;
use super::shapes::{Grid, is_wall, is_wet, stands};
use crate::map::Biome;
use crate::place::Shape;
use crate::rng::Rng;
use crate::tuning::works::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Work { /// Columns in rows, under a roof somebody did not trust.
    Columns, /// The dead, in rows with aisles between, a few of the places empty.
    Tombs, /// Houses for the dead, or for coin: blocks of masonry one walks round.
    Vaults, /// Stacks in rows that do not line up: no straight way to look, none to run.
    Stores, /// Fires, and columns in their light.
    Kilns, /// Tables to eat or to sort at.
    Tables, /// Cases as high as the roof.
    Shelves, /// Figures and columns by turns.
    Figures, /// Basins with a dry way between them, and now and then something on an island.
    Tanks, /// What was carried together in a hurry, to stand behind.
    Barricades, /// Somebody dug here: the walls are bitten into, and what came out lies there.
    Digging, /// Beds of what grows without light.
    Beds }
use Work::*;

/// What is done where the rooms are built like this, the likelier the oftener it is named.
pub fn of(b: Biome) -> &'static [Work] {
    match b {
        Biome::Timber => &[Stores, Stores, Tables, Tables, Shelves, Barricades, Columns, Digging],
        Biome::Stone => &[Columns, Columns, Tombs, Vaults, Figures, Stores, Shelves, Tables, Barricades, Digging],
        Biome::Moss => &[Beds, Beds, Figures, Digging, Vaults, Columns],
        Biome::Cistern => &[Stores, Stores, Figures, Columns, Digging],
        Biome::Ember => &[Kilns, Kilns, Kilns, Barricades, Columns, Digging],
        Biome::Bone => &[Tombs, Tombs, Tombs, Vaults, Vaults, Columns, Shelves],
    }
}

pub fn names(w: Work) -> &'static [&'static str] {
    match w {
        Columns => &["The Undercroft", "The Pillared Hall", "The Ambulatory", "The Crossing", "The Colonnade", "The Narrow Gate"],
        Tombs => &["The Crypt", "The Catacomb", "The Long Crypt", "The Ossuary", "The Low Aisles"],
        Vaults => &["The Mausoleum", "The Gallery", "The Four Houses", "The Twin Apses", "The Closed Rows"],
        Stores => &["The Great Stores", "The Loading Dock", "The Stores", "The Rope Walk", "The Pump Room", "The Bale Room"],
        Kilns => &["The Ember Works", "The Kilns", "The Boiler Hall", "The Slag Pits", "The Slag Heap", "The Smithy"],
        Tables => &["The Assembly", "The Sorting Floor", "The Refectory", "The Cutting Tables"],
        Shelves => &["The Scriptorium", "The Quiet Stacks", "The Case Room", "The Rolls"],
        Figures => &["The Statue Garden", "The Judge's Gallery", "The Silent Company", "The Rotunda"],
        Tanks => &["The Reservoir", "The Weir", "The Flooded Cistern", "The Settling Tanks", "The Reservoir Steps", "The Sluice Watch", "The Drowned Eye"],
        Barricades => &["The Barricade", "The Checkpoint", "The Guard Room", "The Last Stand", "The Parapet"],
        Digging => &["The Old Face", "The Stepped Gallery", "The Collapsed Nave", "The Short Drift", "The Trial Cut"],
        Beds => &["The Mushroom Cellar", "The Root Cellar", "The Horseshoe", "The Damp Beds"],
    }
}

/// May this stand here with its corner at `at`, and so many steps be left free all round it?
pub(super) fn room_for(g: &Grid, at: (i32, i32), (w, h): (i32, i32), by: i32) -> bool {
    (at.1 - by..at.1 + h + by).all(|y| (at.0 - by..at.0 + w + by).all(|x| !is_wall(g.at(x, y)) && !stands(g.at(x, y)) && g.at(x, y) != b'E'))
        && (at.1..at.1 + h).all(|y| (at.0..at.0 + w).all(|x| g.at(x, y) == b'.'))
}
pub(super) fn block(g: &mut Grid, at: (i32, i32), (w, h): (i32, i32), c: u8) { for y in at.1..at.1 + h { for x in at.0..at.0 + w { g.put(x, y, c); } } }
/// Corners of pieces of one measure in rows, so far apart and so far from the outer wall, as many as go in, and the same left over at both ends.
fn rows(g: &Grid, (w, h): (i32, i32), (dx, dy): (i32, i32), rim: i32) -> Vec<(i32, i32)> {
    let along = |all: i32, w: i32, d: i32| -> Vec<i32> {
        let free = all - 2 - 2 * rim;
        let n = (free + d) / (w + d);
        let from = 1 + rim + (free - n * (w + d) + d) / 2;
        (0..n).map(|k| from + k * (w + d)).collect()
    };
    let xs = along(g.w, w, dx);
    along(g.h, h, dy).into_iter().flat_map(|y| xs.iter().map(move |&x| (x, y)).collect::<Vec<_>>()).collect()
}
/// Somewhere at random where a piece has room.
fn anywhere(rng: &mut Rng, g: &Grid, m: (i32, i32), by: i32) -> Option<(i32, i32)> {
    (0..SEEKS).map(|_| (rng.int(1, (g.w - 1 - m.0).max(1)), rng.int(1, (g.h - 1 - m.1).max(1)))).find(|&at| room_for(g, at, m, by))
}

/// What this room was for, and what has happened there. Nothing if too little of it goes into these walls.
pub fn lay(rng: &mut Rng, mut g: Grid, work: Work, biome: Biome) -> Option<Grid> {
    // The long way is the way rows go, but for some.
    let stood = g.h > g.w && rng.chance(0.8);
    if stood { g = g.turned(); }
    let before = g.clone();
    let gone = |rng: &mut Rng| rng.chance(GONE);
    match work {
        Columns | Figures => {
            let (dx, dy) = (rng.int(3, 4), rng.int(3, 5));
            for (k, at) in rows(&g, (1, 1), (dx, dy), 2).into_iter().enumerate() {
                if !room_for(&g, at, (1, 1), 2) || gone(rng) { continue; }
                g.put(at.0, at.1, if work == Figures && k % 2 == 0 { b'S' } else { b'P' });
            }
        }
        Tombs => {
            let dy = rng.int(1, 2);
            for at in rows(&g, (2, 1), (2, dy), 1) {
                if !room_for(&g, at, (2, 1), 1) { continue; }
                if rng.chance(EMPTY) { g.put(at.0, at.1, *rng.pick(b"Zx,")); continue; }
                block(&mut g, at, (2, 1), b'T');
            }
        }
        Vaults => {
            let m = (rng.int(3, 5), rng.int(2, 3));
            for at in rows(&g, m, (rng.int(3, 5), rng.int(3, 4)), 3) {
                if !room_for(&g, at, m, 2) || gone(rng) { continue; }
                block(&mut g, at, m, b'#');
                // A light on its face, or colours.
                if rng.chance(0.6) { g.put(at.0 + m.0 / 2, at.1 + m.1 - 1, *rng.pick(b"iib")); }
            }
        }
        Stores => {
            for y in (3..g.h - 3).step_by(3) {
                let mut x = rng.int(3, 5);
                while x < g.w - 3 {
                    let m = (rng.int(1, 4), rng.int(1, 2));
                    let c = *rng.pick(b"CCB");
                    if room_for(&g, (x, y), m, 1) { block(&mut g, (x, y), m, c); if rng.chance(GONE) { g.put(x, y, b','); } }
                    x += m.0 + rng.int(2, 3);
                }
            }
        }
        Kilns => {
            let turn = rng.int(0, 2);
            for (x, y) in rows(&g, (1, 1), (rng.int(3, 4), rng.int(3, 4)), 2) {
                if !room_for(&g, (x, y), (1, 1), 2) || gone(rng) { continue; }
                g.put(x, y, if (x + y + turn) % 3 == 0 { b'F' } else { b'P' });
            }
            for _ in 0..rng.int(1, 2) { if let Some(at) = anywhere(rng, &g, (3, 1), 1) { block(&mut g, at, (3, 1), b'T'); } }
        }
        Tables => {
            let long = rng.int(2, 4);
            for at in rows(&g, (long, 1), (rng.int(2, 3), rng.int(2, 3)), 2) { if room_for(&g, at, (long, 1), 2) && !gone(rng) { block(&mut g, at, (long, 1), b'T'); } }
            if let Some(at) = anywhere(rng, &g, (1, 1), 1) { g.put(at.0, at.1, b'F'); }
        }
        Shelves => {
            for y in (3..g.h - 3).step_by(rng.int(3, 4) as usize) {
                let mut x = rng.int(3, 4);
                while x < g.w - 4 { let m = (rng.int(3, 5), 1); if room_for(&g, (x, y), m, 2) { block(&mut g, (x, y), m, b's'); } x += m.0 + 2; }
            }
            if let Some(at) = anywhere(rng, &g, (2, 1), 1) { block(&mut g, at, (2, 1), b'T'); }
        }
        Tanks => {
            // Two or three beside each other, or one, and the walks between them wide enough for two.
            let rim = rng.int(1, 2);
            let (nx, ny) = (if g.w > 20 { rng.int(2, 3) } else { rng.int(1, 2) }, if g.h > 15 { rng.int(1, 2) } else { 1 });
            let m = ((g.w - 2 - 2 * rim - (nx - 1) * 3) / nx, (g.h - 2 - 2 * rim - (ny - 1) * 3) / ny);
            if m.0 < 3 || m.1 < 3 { return None; }
            for at in rows(&g, m, (3, 3), rim) {
                // What the walls leave of it, and its own edge walked round.
                for y in at.1..at.1 + m.1 { for x in at.0..at.0 + m.0 {
                    if (-rim..=rim).all(|b| (-rim..=rim).all(|a| !is_wall(g.at(x + a, y + b)))) && g.at(x, y) == b'.' { g.put(x, y, b'~'); }
                } }
                // A column that was there stands in it.
                for y in at.1..at.1 + m.1 { for x in at.0..at.0 + m.0 { if g.at(x, y) == b'P' && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|d| is_wet(g.at(x + d.0, y + d.1))).count() > 1 { g.put(x, y, b'Y'); } } }
                if m.0 >= 5 && m.1 >= 4 {
                    for (x, y) in [(at.0 + 1, at.1 + 1), (at.0 + m.0 - 2, at.1 + m.1 - 2)] { if g.at(x, y) == b'~' && rng.chance(0.5) { g.put(x, y, b'Y'); } }
                    let (x, y) = (at.0 + rng.int(2, m.0 - 3), at.1 + rng.int(1, m.1 - 3));
                    if rng.chance(ISLAND) { for (x, y) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] { if g.at(x, y) == b'~' { g.put(x, y, b'.'); } } if g.at(x, y) == b'.' { g.put(x, y, b'$'); } }
                    else if g.at(x, y) == b'~' && rng.chance(0.6) { g.put(x, y, b't'); }
                }
            }
        }
        Barricades => {
            for _ in 0..rng.int(2, 4) {
                let long = rng.int(3, 5);
                let m = if rng.chance(0.6) { (long, 1) } else { (1, long) };
                let Some(at) = anywhere(rng, &g, m, 2) else { continue };
                for k in 0..long { let c = *rng.pick(b"CCBT"); g.put(at.0 + k * (m.0 > 1) as i32, at.1 + k * (m.1 > 1) as i32, c); }
            }
            if let Some(at) = anywhere(rng, &g, (1, 1), 1) { g.put(at.0, at.1, b'F'); }
        }
        Digging => {
            // Along the edge, so that no passage is left between a bite of rock and the wall it hangs on.
            for _ in 0..rng.int(3, 6) {
                let (w, h) = (rng.int(2, 5), rng.int(1, 3));
                let (x, y) = if rng.chance(0.5) { (rng.int(1, g.w - 2 - w), if rng.chance(0.5) { 1 } else { g.h - 1 - h }) } else { (if rng.chance(0.5) { 1 } else { g.w - 1 - w }, rng.int(1, (g.h - 2 - h).max(1))) };
                let bare = |a: i32, b: i32| a < 1 || b < 1 || a > g.w - 2 || b > g.h - 2 || g.at(a, b) == b'.' || g.at(a, b) == b',';
                if (y - 3..y + h + 3).all(|b| (x - 3..x + w + 3).all(|a| bare(a, b))) { block(&mut g, (x, y), (w, h), b'#'); }
            }
            for _ in 0..rng.int(2, 4) { heap(rng, &mut g, b','); }
            for at in rows(&g, (1, 1), (4, 4), 3) { if room_for(&g, at, (1, 1), 2) && rng.chance(0.5) { g.put(at.0, at.1, b'P'); } }
            g.hang.push(b'!');
        }
        Beds => for _ in 0..rng.int(2, 4) {
            let m = (rng.int(3, 5), rng.int(2, 3));
            let Some(at) = anywhere(rng, &g, m, 1) else { continue };
            for y in at.1..at.1 + m.1 { for x in at.0..at.0 + m.0 { if rng.chance(0.3) { g.put(x, y, b'm'); } } }
        },
    }
    if rng.chance(SINCE) { since(rng, &mut g, biome); }
    let full = (0..g.c.len()).filter(|&i| g.c[i] != before.c[i]).count();
    if full < LEAST || !g.whole() || g.shape == Shape::Cell && work != Stores { return None; }
    Some(if stood { g.turned() } else { g })
}

/// A little of something, lying together.
pub(super) fn heap(rng: &mut Rng, g: &mut Grid, c: u8) {
    let Some((x, y)) = anywhere(rng, g, (1, 1), 0) else { return };
    for (a, b) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)] { if g.at(x + a, y + b) == b'.' && rng.chance(0.6) { g.put(x + a, y + b, c); } }
}

/// Nobody has kept the place. A column came down, or somebody took what was in the crates, or it is only damp.
fn since(rng: &mut Rng, g: &mut Grid, biome: Biome) {
    let is = |g: &Grid, of: &[u8]| -> Vec<usize> { (0..g.c.len()).filter(|&i| of.contains(&g.c[i])).collect() };
    let columns = is(g, b"PS");
    if columns.len() > 4 && rng.chance(0.5) {
        let i = *rng.pick(&columns) as i32;
        let (x, y) = (i % g.w, i / g.w);
        let (a, b) = *rng.pick(&[(1, 0), (0, 1), (-1, 0), (0, -1)]);
        for k in 0..3 { if k == 0 || g.at(x + a * k, y + b * k) == b'.' { g.put(x + a * k, y + b * k, b','); } }
    }
    let stacks = is(g, b"CBU");
    if stacks.len() > 5 && rng.chance(0.5) { for _ in 0..stacks.len() / 4 { let i = *rng.pick(&stacks); g.c[i] = *rng.pick(b"..,"); } }
    for _ in 0..rng.int(1, 2) { let c = match biome { Biome::Moss | Biome::Cistern => b'm', Biome::Bone => b'x', Biome::Timber => b'w', _ => b',' }; heap(rng, g, c); }
}

// ------------------------------------------------------------ for whoever is watched

/// Can one tile be seen from another, past what is as high as a head?
pub(super) fn sees(g: &Grid, a: (i32, i32), b: (i32, i32)) -> bool {
    let n = (b.0 - a.0).abs().larger((b.1 - a.1).abs()) * 2;
    (1..n).all(|k| { let at = |p: i32, q: i32| (p * 2 * n + n + 2 * (q - p) * k).div_euclid(2 * n); let c = g.at(at(a.0, b.0), at(a.1, b.1)); !is_wall(c) && !matches!(c, b'P' | b'Y' | b'S') })
}
/// Ground that somebody at the post sees, with nothing to step behind within `COVER` tiles.
pub fn bare(g: &Grid) -> Vec<(i32, i32)> {
    let Some(i) = g.c.iter().position(|c| *c == b'E').map(|i| i as i32) else { return vec![] };
    let post = (i % g.w, i / g.w);
    let floor: Vec<(i32, i32)> = (1..g.h - 1).flat_map(|y| (1..g.w - 1).map(move |x| (x, y))).filter(|&(x, y)| !is_wall(g.at(x, y)) && !stands(g.at(x, y))).collect();
    let mut near = vec![false; g.c.len()];
    for &(x, y) in floor.iter().filter(|&&p| !sees(g, post, p)) {
        for b in (y - COVER).max(0)..=(y + COVER).smaller(g.h - 1) { for a in (x - COVER).max(0)..=(x + COVER).smaller(g.w - 1) { near[(b * g.w + a) as usize] = true; } }
    }
    floor.into_iter().filter(|p| !near[(p.1 * g.w + p.0) as usize]).collect()
}
/// Where a room is watched, there is something to go behind on the way through it: columns, till there is no long stretch without. Where
/// it is too full for one, it stands in the place of something that one can look over.
pub fn cover(rng: &mut Rng, g: &mut Grid) {
    for _ in 0..COVERS {
        let open = bare(g);
        if open.len() < 6 { return; }
        let mut best: Option<(usize, usize, u8)> = None;
        for _ in 0..COVERS / 2 {
            let (x, y) = *rng.pick(&open);
            let low = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (x + a, y + b))).find(|&(a, b)| matches!(g.at(a, b), b'T' | b'C' | b'B' | b'U'));
            let alone = |by: i32| (-by..=by).all(|b| (-by..=by).all(|a| !is_wall(g.at(x + a, y + b)) && !stands(g.at(x + a, y + b)) && g.at(x + a, y + b) != b'E'));
            // Two steps clear all round, or else one.
            let Some((x, y)) = (if alone(2) { Some((x, y)) } else if low.is_some() { low } else { alone(1).then_some((x, y)) }) else { continue };
            let i = (y * g.w + x) as usize;
            if matches!(g.c[i], b'$' | b'Z') { continue; }
            let was = g.c[i];
            g.c[i] = if is_wet(was) { b'Y' } else { b'P' };
            let column = g.c[i];
            let left = bare(g).len();
            if g.whole() && left < best.map_or(open.len(), |b| b.0) { best = Some((left, i, column)); }
            g.c[i] = was;
        }
        if let Some((_, i, c)) = best { g.c[i] = c; }
    }
}
/// Has somebody who is watched here enough to go behind?
pub fn covered(g: &Grid) -> bool { bare(g).len() as f32 <= BARE * g.c.iter().filter(|c| !is_wall(**c) && !stands(**c)).count() as f32 }
