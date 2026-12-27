//! The rooms no floor does without, each made for the one thing it is there for: that one thing is put down first, and all else round
//! it so that it can do its work. Walls come from `halls` and pieces from `works`, as for a plain room.

use gem_matter::same::Alike;
use super::halls::{Ask, plan};
use super::shapes::{Grid, is_wall};
use super::works::{block, heap, room_for, sees};
use crate::map::{Biome, RoomKind};
use crate::place::Shape;
use crate::rng::Rng;
use crate::tuning::needs::*;

fn names(kind: RoomKind) -> &'static [&'static str] {
    match kind {
        RoomKind::Start => &["The Landing", "The Winch House", "The Fallen Stair", "The Lamp Room", "The Dry Foot", "The Last Daylight"],
        RoomKind::Exit => &["The Toll Stair", "The Long Nave", "The Broken Gate", "The Drowned Stair", "The Ember Gate", "The Way Under"],
        RoomKind::Vault => &["The Strongroom", "The Counting House", "The Reliquary", "The Paymaster's Tomb", "The Iron Room"],
        RoomKind::Shop => &["The Cage", "The Company Store", "The Round Counter", "The Last Stall", "The Fair Price"],
        RoomKind::Treasure => &["The Assay Office", "The Gilded Niche", "The Lion's Share", "The Sunken Hoard", "The Miser's Corner", "The Honest Bait"],
        RoomKind::Secret => &["The Walled Cell", "The Bricked Grave", "The Forgotten Font", "The Smuggler's Hole", "The Blind Room"],
        RoomKind::Shrine => &["Chapel of the Ninth Bell", "The Weeping Basin", "The Bone Altar", "The Cloister", "The Quiet Font"],
        RoomKind::Memory => &["The Bell Room", "The Four Winds", "The Choir", "The Drowned Choir", "The Tuned Floor"],
        RoomKind::Ledger => &["The Count", "The Quincunx", "The Weigh House", "The Archive", "The Audit"],
        RoomKind::Arena => &["The Threshing Floor", "The Ring of Judges", "The Cockpit", "The Drain", "The Open Hand"],
        RoomKind::Trap => &["The Long Fuse", "The Weighbridge", "The Toll of Iron", "The Crooked Walk", "The Press", "The Gauntlet", "The False Step"],
        _ => &[],
    }
}

/// A room of that kind for a cell, or nothing if these walls were no good for it.
pub fn build(rng: &mut Rng, kind: RoomKind, ask: Ask, used: &[&'static str]) -> Option<Grid> {
    let called: Vec<&'static str> = names(kind).iter().copied().filter(|n| !used.contains(n)).collect();
    if called.is_empty() { return None; }
    let mut g = match kind { RoomKind::Start => way_in(rng, ask), RoomKind::Exit => stair(rng, ask), RoomKind::Vault => vault(rng, ask), RoomKind::Shop => shop(rng, ask), RoomKind::Treasure => treasure(rng, ask), RoomKind::Secret => secret(rng, ask),
        RoomKind::Shrine => shrine(rng, ask), RoomKind::Memory => plates(rng, kind, ask, 4, 3), RoomKind::Ledger => plates(rng, kind, ask, 5, 2), RoomKind::Arena => arena(rng, ask), RoomKind::Trap => trap(rng, ask), _ => None }?;
    g.name = rng.pick(&called);
    (g.whole() && super::halls::doors(&g)).then_some(g)
}
/// Walls of one of these shapes, no bigger than the cell and no smaller than what it is for.
fn walls(rng: &mut Rng, kind: RoomKind, ask: Ask, shapes: &[Shape], least: (i32, i32), most: (i32, i32)) -> Option<Grid> {
    let one = |rng: &mut Rng, room: i32, least: i32, most: i32| rng.int(least, room.smaller(most).larger(least));
    let (w, h) = (one(rng, ask.most.0, least.0, most.0), one(rng, ask.most.1, least.1, most.1));
    let shape = *rng.pick(shapes);
    plan(rng, Grid::solid(names(kind)[0], shape, w, h), shape, ask.biome)
}
fn stand(g: &mut Grid, at: (i32, i32), by: i32, c: u8) { if room_for(g, at, (1, 1), by) { g.put(at.0, at.1, c); } }
/// Ground in a corner: rock on two sides that meet.
fn nooks(g: &Grid) -> Vec<(i32, i32)> {
    let rock = |x: i32, y: i32| is_wall(g.at(x, y)) as i32;
    (1..g.h - 1).flat_map(|y| (1..g.w - 1).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y) == b'.' && rock(x - 1, y) + rock(x + 1, y) == 1 && rock(x, y - 1) + rock(x, y + 1) == 1).collect()
}
/// What is carried in and put out of the way.
fn stowed(b: Biome) -> &'static [u8] { match b { Biome::Timber => b"CBT", Biome::Stone => b"CBU", Biome::Moss | Biome::Cistern => b"BUB", Biome::Ember => b"CB", Biome::Bone => b"UC" } }
fn litter(b: Biome) -> u8 { match b { Biome::Moss | Biome::Cistern => b'm', Biome::Bone => b'x', Biome::Timber => b'w', _ => b',' } }

/// Where one comes in: lit, clear all round, and nobody in it who is awake or asleep. Whoever came before left things in the corners.
fn way_in(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    let mut g = walls(rng, RoomKind::Start, ask, &[Chamber, Chamber, Cross, Round, Ell, Cell], (11, 10), (19, 15))?;
    // Not always the middle, but never by a wall.
    let clear = |g: &Grid, (x, y): (i32, i32)| (-1..=1).all(|b| (-1..=1).all(|a| g.at(x + a, y + b) == b'.'));
    let mut at: Vec<(i32, i32)> = (2..g.h - 2).flat_map(|y| (2..g.w - 2).map(move |x| (x, y))).filter(|&p| clear(&g, p)).collect();
    at.sort_by_key(|p| (p.0 * 2 - g.w + 1).abs() + (p.1 * 2 - g.h + 1).abs());
    at.truncate(MIDDLES);
    if at.is_empty() { return None; }
    let (x, y) = *rng.pick(&at);
    block(&mut g, (x - 1, y - 1), (3, 3), b':');
    g.put(x, y, b'1');
    // Two that bear the roof, as far to the one side as to the other.
    let (d, lies) = (rng.int(3, 4), rng.chance(0.5));
    for d in [d, -d] { stand(&mut g, if lies { (x + d, y) } else { (x, y + d) }, 1, b'P'); }
    let mut corners = nooks(&g);
    rng.shuffle(&mut corners);
    for p in corners.into_iter().take(rng.int(2, 3) as usize) {
        let c = *rng.pick(stowed(ask.biome));
        g.put(p.0, p.1, c);
        if c != b'U' && rng.chance(0.5) { let (a, b) = *rng.pick(&[(1, 0), (-1, 0), (0, 1), (0, -1)]); if g.at(p.0 + a, p.1 + b) == b'.' { g.put(p.0 + a, p.1 + b, c); } }
    }
    heap(rng, &mut g, litter(ask.biome));
    g.hang = vec![b'i', b'i', *rng.pick(b"ibs"), b'b'];
    Some(g.varied(rng))
}

/// The way down, in the middle of a wall that stays whole: seen from the far side, with a fire on either hand and nothing in the way.
/// What stands, stands in two rows that lead to it, and where it is wet the water lies behind them.
fn stair(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    let mut g = walls(rng, RoomKind::Exit, ask, &[Chamber, Chamber, Round, Cross, Cell], (13, 11), (21, 17))?;
    // What the shape put up is in nobody's way there, but these rows are laid for the stair.
    for c in &mut g.c { if !is_wall(*c) { *c = b'.'; } }
    let straight = |g: &Grid, x: i32| (1..g.h - 1).all(|y| (x - 1..=x + 1).all(|x| g.at(x, y) == b'.')) && (x - 2..=x + 2).all(|x| g.at(x, 1) == b'.');
    let mut at: Vec<i32> = (4..g.w - 4).filter(|&x| straight(&g, x)).collect();
    at.sort_by_key(|x| (x * 2 - g.w + 1).abs());
    at.truncate(3);
    if at.is_empty() { return None; }
    let x = *rng.pick(&at);
    for a in [x - 1, x + 1] { g.put(a, 0, b'X'); }
    g.put(x, 0, b'@');
    for y in 1..=rng.int(3, 4) { g.put(x, y, b':'); }
    g.put(x + if rng.chance(0.5) { 1 } else { -1 }, 3, b'K');
    // In a narrow place they stand close.
    let y = rng.int(1, 2);
    let fires = [rng.int(3, 4), 3, 2].into_iter().find(|d| [x - d, x + d].iter().all(|&a| room_for(&g, (a, y), (1, 1), 0)))?;
    for a in [x - fires, x + fires] { g.put(a, y, b'F'); }
    let (out, step) = (rng.int(3, 5), rng.int(2, 3));
    let row: &[u8] = match ask.biome { Biome::Timber | Biome::Moss | Biome::Cistern => b"P", Biome::Stone => b"PS", Biome::Ember | Biome::Bone => b"SSP" };
    let c = *rng.pick(row);
    let mut y = 4 + rng.int(0, 1);
    while y < g.h - 2 {
        for a in [x - out, x + out] { if !rng.chance(GONE) { stand(&mut g, (a, y), 1, c); } }
        y += step;
    }
    // The rows first, and what lies behind them round what stands.
    if ask.wet { for (from, to) in [(2, x - 3), (x + 3, g.w - 3)] { for y in 4..g.h - 3 { for a in from..=to {
        let rock = (-1..=1).any(|b| (-1..=1).any(|d| is_wall(g.at(a + d, y + b))));
        if !rock { match g.at(a, y) { b'.' => g.put(a, y, b'~'), b'P' => g.put(a, y, b'Y'), _ => {} } }
    } } } }
    let mut corners = nooks(&g);
    rng.shuffle(&mut corners);
    for p in corners.into_iter().filter(|p| p.1 > 3 && (p.0 - x).abs() > 1).take(2) { g.put(p.0, p.1, *rng.pick(stowed(ask.biome))); }
    heap(rng, &mut g, litter(ask.biome));
    g.hang = vec![b'b', b'b', b'i', b'i'];
    Some(g.varied(rng))
}

/// The same thing as far to the one hand as to the other, `n` in all or nearly: somebody arranged this. Never nearer than `by` to anything.
fn pairs(rng: &mut Rng, g: &mut Grid, n: usize, by: i32, c: u8) -> usize {
    let mut at: Vec<(i32, i32)> = (2..g.h - 2).flat_map(|y| (2..=g.w / 2).map(move |x| (x, y))).collect();
    rng.shuffle(&mut at);
    let mut put = 0;
    for (x, y) in at {
        if put >= n { break; }
        let o = g.w - 1 - x;
        if !room_for(g, (x, y), (1, 1), by) || o != x && (!room_for(g, (o, y), (1, 1), by) || o - x <= by || put + 2 > n) { continue; }
        for x in [x, o] { g.put(x, y, c); }
        put += 1 + (o != x) as usize;
    }
    put
}

/// Behind iron: more than one can carry off in peace, set out so that it can be counted from the door.
fn vault(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    let mut g = walls(rng, RoomKind::Vault, ask, &[Cell, Cell, Chamber, Round, Cross], (11, 9), (15, 12))?;
    for c in &mut g.c { if !is_wall(*c) { *c = b'.'; } }
    if pairs(rng, &mut g, 2, 1, b'c') < 2 { return None; }
    if rng.chance(0.7) { let c = *rng.pick(b"PSS"); pairs(rng, &mut g, 2, 1, c); }
    // Gems lie between them, where a foot goes.
    let mut floor: Vec<(i32, i32)> = (2..g.h - 2).flat_map(|y| (2..g.w - 2).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y) == b'.').collect();
    rng.shuffle(&mut floor);
    let mut lie: Vec<(i32, i32)> = vec![];
    for p in floor { if lie.len() < GEMS && lie.iter().all(|q| (q.0 - p.0).abs() + (q.1 - p.1).abs() > 1) { lie.push(p); g.put(p.0, p.1, b'$'); } }
    if lie.len() < GEMS { return None; }
    let mut corners = nooks(&g);
    rng.shuffle(&mut corners);
    for p in corners.into_iter().take(rng.int(1, 2) as usize) { g.put(p.0, p.1, *rng.pick(b"UUT")); }
    g.hang = vec![b'i', b'i', *rng.pick(b"bs"), b'b'];
    Some(g.varied(rng))
}

/// Somebody trades here: behind them the wall, before them six things on stands, and a way round each.
fn shop(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    let mut g = walls(rng, RoomKind::Shop, ask, &[Cell, Chamber, Chamber, Round, Cross], (13, 10), (19, 14))?;
    for c in &mut g.c { if !is_wall(*c) { *c = b'.'; } }
    let x = g.w / 2 + rng.int(-1, 1);
    if (x - 1..=x + 1).any(|x| g.at(x, 1) != b'.' || g.at(x, 2) != b'.') { return None; }
    g.put(x, 1, b'&');
    // In rows, or in a ring about a fire: whatever these walls have room for.
    let g0 = g;
    let mut g = (0..ARRANGED).find_map(|_| {
        let mut g = g0.clone();
        let (dx, dy, y) = (rng.int(2, 4), rng.int(2, 3), rng.int(3, 4));
        let at: Vec<(i32, i32)> = match rng.int(0, 2) {
            0 => [-1, 0, 1].into_iter().flat_map(|k| [(x + k * dx, y), (x + k * dx, y + dy)]).collect(),
            1 => [-1, 1].into_iter().flat_map(|s| [(x + s * dx, y), (x + s * dx, y + dy), (x + s * (dx + 2), y)]).collect(),
            _ => { let mid = y + 2; stand(&mut g, (x, mid), 1, b'F'); [-1, 1].into_iter().flat_map(|s| [(x + s * dx, mid - 2), (x + s * (dx + 1), mid), (x + s * dx, mid + 2)]).collect() }
        };
        for p in at { if !room_for(&g, p, (1, 1), 1) { return None; } g.put(p.0, p.1, b'G'); }
        Some(g)
    })?;
    let off = |g: &Grid, p: (i32, i32)| g.at(p.0, p.1) == b'.' && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|d| !matches!(g.at(p.0 + d.0, p.1 + d.1), b'G' | b'&'));
    let mut corners: Vec<(i32, i32)> = nooks(&g).into_iter().filter(|&p| off(&g, p)).collect();
    rng.shuffle(&mut corners);
    for (k, p) in corners.into_iter().take(3).enumerate() {
        let c = *rng.pick(stowed(ask.biome));
        g.put(p.0, p.1, c);
        if k == 0 { for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { if off(&g, (p.0 + a, p.1 + b)) && rng.chance(0.4) { g.put(p.0 + a, p.1 + b, c); } } }
    }
    g.hang = vec![b'i', b'i', b's', *rng.pick(b"sb")];
    Some(g.varied(rng))
}

/// Something on show, and a reason not to: teeth in the floor about it, somebody asleep beside it, or water that tells of whoever comes.
fn treasure(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    let mut g = walls(rng, RoomKind::Treasure, ask, &[Chamber, Chamber, Round, Ell, Cross, Cell], (11, 10), (18, 14))?;
    for c in &mut g.c { if !is_wall(*c) { *c = b'.'; } }
    let mut at: Vec<(i32, i32)> = (3..g.h - 3).flat_map(|y| (3..g.w - 3).map(move |x| (x, y))).filter(|&p| room_for(&g, p, (1, 1), 2)).collect();
    rng.shuffle(&mut at);
    let (x, y) = at.first().copied()?;
    g.put(x, y, b'c');
    let (a, b) = *rng.pick(&[(1, 0), (-1, 0), (0, 1), (0, -1)]);
    g.put(x + a, y + b, b'$');
    if rng.chance(0.4) { g.put(x - a, y - b, b'$'); }
    let ring = |r: i32| (-r..=r).flat_map(move |b| (-r..=r).map(move |a| (a, b))).filter(move |p| p.0.abs().larger(p.1.abs()) == r).map(move |p| (x + p.0, y + p.1));
    match if ask.wet { 2 } else if rng.chance(TEETH) { 0 } else { 1 } {
        // A few, and never all round: the Warden goes his rounds through here as well, and is not to be worn down by it.
        0 => { let mut near: Vec<(i32, i32)> = ring(2).filter(|p| g.at(p.0, p.1) == b'.').collect(); rng.shuffle(&mut near); for p in near.into_iter().take(rng.int(3, MOST_TEETH) as usize) { g.put(p.0, p.1, b'^'); } }
        1 => { let mut near: Vec<(i32, i32)> = ring(2).chain(ring(3)).filter(|p| g.at(p.0, p.1) == b'.').collect(); rng.shuffle(&mut near); for p in near.into_iter().take(2) { g.put(p.0, p.1, b'Z'); } }
        _ => {
            let (a, b) = *rng.pick(&[(1, 0), (-1, 0), (0, 1), (0, -1)]);
            for (p, q) in ring(2).chain(ring(3)) {
                let dry = (p - x) * a + (q - y) * b > 0 && ((p - x) * b + (q - y) * a).abs() < 2;
                if !dry && g.at(p, q) == b'.' { g.put(p, q, b'~'); }
            }
            let wet: Vec<usize> = (0..g.c.len()).filter(|&i| g.c[i] == b'~').collect();
            if wet.len() < 9 { return None; }
            g.c[*rng.pick(&wet)] = b't';
        }
    }
    let c = *rng.pick(b"PPSU");
    pairs(rng, &mut g, 2, 1, c);
    let mut corners = nooks(&g);
    rng.shuffle(&mut corners);
    for p in corners.into_iter().take(rng.int(0, 2) as usize) { g.put(p.0, p.1, *rng.pick(stowed(ask.biome))); }
    heap(rng, &mut g, litter(ask.biome));
    g.hang = vec![b'i', b'i', b'b', *rng.pick(b"bs")];
    Some(g.varied(rng))
}

/// What the map does not show: somebody was walled in here, or put something by, or prayed where none should see it.
fn secret(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    let mut g = walls(rng, RoomKind::Secret, ask, &[Cell, Cell, Chamber, Round, Cross], (9, 8), (12, 10))?;
    for c in &mut g.c { if !is_wall(*c) { *c = b'.'; } }
    let mid = (g.w / 2, g.h / 2);
    let was = rng.int(0, 3);
    if !room_for(&g, mid, (1, 1), 1) { return None; }
    g.put(mid.0, mid.1, if was == 0 { b'H' } else { b'c' });
    if was == 1 { pairs(rng, &mut g, 2, 0, b'S'); }
    let mut corners = nooks(&g);
    rng.shuffle(&mut corners);
    let left: &[u8] = match was { 0 => b"mm", 1 => b"xx,", 2 => b"xw,", _ => b"CBC" };
    for p in corners.into_iter().take(3) { g.put(p.0, p.1, *rng.pick(left)); }
    let mut floor: Vec<(i32, i32)> = (1..g.h - 1).flat_map(|y| (1..g.w - 1).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y) == b'.' && (x - mid.0).abs() + (y - mid.1).abs() < 4).collect();
    rng.shuffle(&mut floor);
    for p in floor.into_iter().take(2) { g.put(p.0, p.1, b'$'); }
    if g.count(b'$') < 2 { return None; }
    let c = *rng.pick(b",wx");
    heap(rng, &mut g, c);
    g.hang = vec![b'?', *rng.pick(b"ibb")];
    Some(g.varied(rng))
}

/// A bare floor of one of these shapes, with nothing standing on it.
fn bare_walls(rng: &mut Rng, kind: RoomKind, ask: Ask, shapes: &[Shape], least: (i32, i32), most: (i32, i32)) -> Option<Grid> {
    let mut g = walls(rng, kind, ask, shapes, least, most)?;
    for c in &mut g.c { if !is_wall(*c) { *c = b'.'; } }
    Some(g)
}
/// The free place nearest to the middle, with so much room round it.
fn heart(g: &Grid, by: i32) -> Option<(i32, i32)> {
    (1..g.h - 1).flat_map(|y| (1..g.w - 1).map(move |x| (x, y))).filter(|&p| room_for(g, p, (1, 1), by)).min_by_key(|p| (p.0 * 2 - g.w + 1).abs() + (p.1 * 2 - g.h + 1).abs())
}

/// Somewhere to breathe. One can go all round the font, and where it is wet the water lies about it, but for the way there.
fn shrine(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    let mut g = bare_walls(rng, RoomKind::Shrine, ask, &[Chamber, Round, Round, Cross, Cross, Cell], (11, 9), (17, 14))?;
    let (x, y) = heart(&g, 2)?;
    g.put(x, y, b'H');
    if ask.wet {
        let (a, b) = *rng.pick(&[(1, 0), (-1, 0), (0, 1), (0, -1)]);
        for q in y - 3..=y + 3 { for p in x - 3..=x + 3 {
            let far = (p - x).abs().larger((q - y).abs());
            let way = (p - x) * a + (q - y) * b > 0 && ((p - x) * b + (q - y) * a).abs() < 2;
            if far > 1 && !way && room_for(&g, (p, q), (1, 1), 0) && (-1..=1).all(|d| !is_wall(g.at(p + d, q)) && !is_wall(g.at(p, q + d))) { g.put(p, q, b'~'); }
        } }
    }
    pairs(rng, &mut g, 2, 1, b'F');
    let c = match ask.biome { Biome::Bone | Biome::Ember => b'S', Biome::Timber => b'T', _ => b'P' };
    let n = rng.int(1, 3) as usize * 2;
    pairs(rng, &mut g, n, 1, c);
    for p in nooks(&g).into_iter().take(4) { if rng.chance(0.5) { g.put(p.0, p.1, if matches!(ask.biome, Biome::Moss | Biome::Cistern) { b'm' } else { *rng.pick(b"xU,") }); } }
    g.hang = vec![b'b', b'b', b'i', b'i'];
    Some(g.varied(rng))
}

/// Plates in the floor and a lectern from which every one of them is seen, none so near another that a foot takes both.
fn plates(rng: &mut Rng, kind: RoomKind, ask: Ask, n: usize, apart: i32) -> Option<Grid> {
    use Shape::*;
    let mut g = bare_walls(rng, kind, ask, &[Chamber, Chamber, Round, Cross, Cell], (13, 10), (18, 14))?;
    let floor: Vec<(i32, i32)> = (2..g.h - 2).flat_map(|y| (2..g.w - 2).map(move |x| (x, y))).filter(|&p| room_for(&g, p, (1, 1), 1)).collect();
    if floor.is_empty() { return None; }
    let l = if rng.chance(0.5) { heart(&g, 2)? } else { *rng.pick(&floor) };
    g.put(l.0, l.1, b'L');
    let mut at = floor;
    rng.shuffle(&mut at);
    let mut put: Vec<(i32, i32)> = vec![];
    // Now and then as somebody measured it out, and otherwise as the stone lay.
    let even = rng.chance(0.5);
    for (x, y) in at {
        let both = if even && g.w - 1 - x != x && put.len() + 2 <= n { vec![(x, y), (g.w - 1 - x, y)] } else if even && put.len() + 1 < n { continue } else { vec![(x, y)] };
        let far = |p: (i32, i32), q: (i32, i32)| (p.0 - q.0).abs().larger((p.1 - q.1).abs());
        if put.len() + both.len() > n || both.iter().any(|&p| !room_for(&g, p, (1, 1), 1) || far(p, l) < 2 || put.iter().any(|&q| far(p, q) < apart) || !sees(&g, l, p)) || both.len() > 1 && far(both[0], both[1]) < apart { continue; }
        for p in both { g.put(p.0, p.1, b'p'); put.push(p); }
    }
    if put.len() != n { return None; }
    // What else stands here keeps off the plates and out of the way of whoever reads.
    let c = match (kind, ask.biome) { (RoomKind::Ledger, _) => b'T', (_, Biome::Ember) => b'F', _ => b'P' };
    let before = g.clone();
    pairs(rng, &mut g, 2, 1, c);
    for p in nooks(&g).into_iter().take(3) { if rng.chance(0.6) { g.put(p.0, p.1, *rng.pick(b"UU,")); } }
    // A mirrored plate must be as reachable as the first, even after the room is furnished.
    if put.iter().any(|&(x, y)| !sees(&g, l, (x, y)) || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|&&(a, b)| {
        let c = g.at(x + a, y + b);
        !is_wall(c) && !super::shapes::stands(c)
    }).count() < 2) { g = before; }
    g.hang = vec![b'i', b'i', *rng.pick(if kind == RoomKind::Ledger { b"ss" } else { b"bs" }), b'?'];
    Some(g.varied(rng))
}

/// Bare ground round one gem: all that stands, stands along the wall, so that there is nothing to hide behind and all the room to run.
fn arena(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    // Floor::audit asks for a full disk around the plinth. Leave the outer wall intact even on the short side.
    const R: i32 = 5;
    let mut g = bare_walls(rng, RoomKind::Arena, ask, &[Chamber, Chamber, Round, Round, Cell, Cross], (15, 2 * R + 3), (21, 17))?;
    let o = ((g.w - 1) / 2, (g.h - 1) / 2);
    let outside = |(x, y): (i32, i32)| (x - o.0).pow(2) + (y - o.1).pow(2) > R * R;
    for y in o.1 - R..=o.1 + R { for x in o.0 - R..=o.0 + R {
        if !outside((x, y)) { g.put(x, y, b'.'); }
    } }
    g.put(o.0, o.1, b'O');
    let c = *rng.pick(match ask.biome { Biome::Ember => b"FFS", Biome::Bone | Biome::Stone => b"SSP", _ => b"PPS" });
    let mut rim: Vec<(i32, i32)> = (1..g.h - 1).flat_map(|y| (1..=g.w / 2).map(move |x| (x, y))).filter(|&p| outside(p) && outside((g.w - 1 - p.0, p.1)) && by_a_wall(&g, p)).collect();
    rng.shuffle(&mut rim);
    let n = rng.int(1, 3);
    let mut put = 0;
    for (x, y) in rim { if put < n { let q = g.w - 1 - x; if room_for(&g, (x, y), (1, 1), 0) && q != x && room_for(&g, (q, y), (1, 1), 0) { g.put(x, y, c); g.put(q, y, c); put += 1; } } }
    // Water in the corners, where it does not slow whoever keeps to the middle.
    if ask.wet { for p in nooks(&g) { for q in p.1 - 1..=p.1 + 1 { for r in p.0 - 1..=p.0 + 1 { if g.at(r, q) == b'.' && outside((r, q)) { g.put(r, q, b'~'); } } } } }
    g.hang = vec![b'i', b'i', b'b', b'b'];
    Some(g.varied(rng))
}
/// Within two steps of a wall.
fn by_a_wall(g: &Grid, p: (i32, i32)) -> bool { (-2..=2).any(|b| (-2..=2).any(|a| is_wall(g.at(p.0 + a, p.1 + b)))) }

/// A short way across several ranks of traps. The gaps give a longer way round.
/// The wet ground takes the weight of a flagstone, the dry ground holds a dart or teeth.
fn trap(rng: &mut Rng, ask: Ask) -> Option<Grid> {
    use Shape::*;
    let mut g = bare_walls(rng, RoomKind::Trap, ask, &[Chamber, Gallery, Round, Cell, Court], (15, 13), (22, 18))?;
    let pitch = rng.int(2, 3);
    let mut x = rng.int(2, 3);
    let mut low = rng.chance(0.5);
    let mut count = 0;
    while x < g.w - 2 {
        let c = *rng.pick(if ask.wet { b"oo^" } else if ask.biome == Biome::Timber { b"ddo" } else { b"^^d" });
        let span: Vec<_> = (2..g.h - 2).filter(|&y| (-1..=1).all(|d| g.at(x + d, y) == b'.' && g.at(x, y + d) == b'.')).collect();
        if span.len() >= 4 {
            let n = span.len() / 3;
            let gap = if low { span.len() - n } else { 0 } + rng.int(0, n as i32 - 1) as usize;
            for (i, &y) in span.iter().enumerate() {
                // Keep the crossing open for someone walking between doors. Two adjacent darts can fire
                // on the same foot while it is still recovering from the first wound.
                if i == gap || (y - g.h / 2).abs() <= 1 || rng.chance(GONE) { continue; }
                if c == b'd' && g.at(x, y - 1) == c { continue; }
                g.put(x, y, c);
                count += 1;
            }
            low = !low;
        }
        x += pitch;
    }
    // In a narrow room the machines fit in the two flanks instead of ranks across it.
    if count < 3 {
        let mut flanks: Vec<_> = (2..g.h - 2).flat_map(|y| (2..g.w - 2).map(move |x| (x, y)))
            .filter(|&(x, y)| (y - g.h / 2).abs() > 1 && (x - g.w / 2).abs() > 1 && g.at(x, y) == b'.').collect();
        rng.shuffle(&mut flanks);
        for (x, y) in flanks.into_iter().take(3 - count) { g.put(x, y, b'o'); count += 1; }
        if count < 3 { return None; }
    }
    let mut pockets = nooks(&g);
    rng.shuffle(&mut pockets);
    for (i, (x, y)) in pockets.into_iter().take(5).enumerate() {
        if g.at(x, y) == b'.' { g.put(x, y, if i == 0 { b'$' } else if ask.wet { b'~' } else { litter(ask.biome) }); }
    }
    let mut safe = g.clone();
    for c in &mut safe.c { if b"^do~".contains(c) { *c = b'#'; } }
    if !safe.whole() { return None; }
    g.hang = vec![b'i', b'i', b'?'];
    Some(g.varied(rng))
}


#[test]
fn the_whole_arena_ring_stays_clear_after_furnishing() {
    let mut rng = Rng::new(17);
    for biome in Biome::ALL { for wet in [false, true] { for _ in 0..32 {
        let ask = Ask { biome, wet, most: (rng.int(15, 21), rng.int(13, 17)), eye: false, big: false };
        let Some(g) = build(&mut rng, RoomKind::Arena, ask, &[]) else { continue };
        let i = g.c.iter().position(|c| *c == b'O').unwrap() as i32;
        for dy in -5..=5 { for dx in -5..=5 {
            if (1..=25).contains(&(dx * dx + dy * dy)) {
                assert_eq!(g.at(i % g.w + dx, i / g.w + dy), b'.', "{:?}, {dx},{dy}", g.shape);
            }
        } }
    } } }
}
