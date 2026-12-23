//! What somebody once built here: a house with a great room in the middle of it and wings that were each for something, laid
//! over the mission without moving any of it. The rooms of a wing hang together, are furnished for one life, and are cut to
//! the measure that life needs; and somewhere two far parts of the house share a wall that is not as sound as it looks.

use super::halls::wants;
use super::mission::{Link, Mission, distances};
use super::shapes::{Grid, stands};
use crate::map::{Biome, RoomKind};
use crate::place::{House, Purpose, Shape, Wing};
use crate::rng::Rng;
use Purpose::*;

/// How many floors are only dug, and nobody's house.
const DUG: f32 = 0.2;

/// The great room's purpose, and what the wings may be.
fn of(h: House) -> (Purpose, &'static [Purpose]) {
    match h {
        House::Delve => (Any, &[]),
        House::Fortress => (Throne, &[Barracks, Armoury, Prison, Stores]),
        House::Temple => (Chapel, &[Garden, Library, Barracks]),
        House::Palace => (Throne, &[Refectory, Garden, Library]),
        House::Prison => (Refectory, &[Prison, Barracks, Stores]),
        House::College => (Library, &[Library, Garden, Refectory]),
    }
}
/// What else is found in a wing like this, room after room.
fn beside(p: Purpose) -> [Purpose; 3] {
    match p {
        Barracks => [Barracks, Armoury, Refectory],
        Armoury => [Armoury, Stores, Barracks],
        Prison => [Prison, Prison, Armoury],
        Stores => [Stores, Refectory, Stores],
        Garden => [Garden, Chapel, Garden],
        Library => [Library, Any, Library],
        Refectory => [Refectory, Stores, Any],
        _ => [Any; 3],
    }
}

/// Says which house this is and which rooms are its heart and its wings.
pub fn raise(m: &mut Mission, rng: &mut Rng) {
    if rng.chance(DUG) { return; }
    m.house = *rng.pick(&[House::Fortress, House::Fortress, House::Temple, House::Palace, House::Prison, House::College]);
    let (great, choice) = of(m.house);
    let plain = |m: &Mission, i: usize| m.nodes[i].kind == RoomKind::Normal && m.nodes[i].site.purpose == Any;
    // The great room is where most ways meet, not on the doorstep.
    let heart = (0..m.nodes.len()).filter(|&i| plain(m, i)).max_by_key(|&i| m.nodes[i].links.len() as i32 * 4 - (m.nodes[i].dist < 2) as i32 * 3 + rng.int(0, 3));
    let Some(heart) = heart else { m.house = House::Delve; return };
    m.nodes[heart].site.purpose = great;
    m.heart = Some(heart);
    m.wings.push(Wing { purpose: great });
    let links: Vec<Vec<usize>> = m.nodes.iter().map(|n| n.links.clone()).collect();
    let mut from = distances(&links, heart);
    let mut choice = choice.to_vec();
    rng.shuffle(&mut choice);
    for p in choice.into_iter().take(2) {
        // As far from the heart, and from the last wing, as there is a plain room.
        let Some(gate) = (0..m.nodes.len()).filter(|&i| plain(m, i)).max_by_key(|&i| (from[i], i)) else { break };
        let (wing, mut next, mut rooms) = (m.wings.len() as u8, beside(p).into_iter(), vec![gate]);
        m.wings.push(Wing { purpose: p });
        let mut k = 0;
        while k < rooms.len() {
            let r = rooms[k];
            k += 1;
            m.nodes[r].site.wing = wing;
            if plain(m, r) { match next.next() { Some(p) => m.nodes[r].site.purpose = p, None => break } }
            for &o in &links[r] { if rooms.len() < 4 && !rooms.contains(&o) && plain(m, o) { rooms.push(o); } }
        }
        for (i, d) in distances(&links, gate).into_iter().enumerate() { from[i] = from[i].min(d); }
    }
    // Quiet is part of what some rooms are for.
    for n in &mut m.nodes { if matches!(n.site.purpose, Garden | Library) { n.heat *= 0.5; } }
}

/// Two rooms that stand side by side and are a long way round from each other share a wall that can be broken.
pub fn undermine(m: &mut Mission, rng: &mut Rng) {
    use RoomKind::*;
    let links: Vec<Vec<usize>> = m.nodes.iter().map(|n| n.links.clone()).collect();
    let mut all = vec![];
    for a in 1..m.nodes.len() { for b in 1..a {
        let (x, y) = (&m.nodes[a], &m.nodes[b]);
        let fair = |k| matches!(k, Normal | Memory | Ledger | Treasure);
        if fair(x.kind) && fair(y.kind) && (x.cx - y.cx).abs() + (x.cy - y.cy).abs() == 1 && distances(&links, a)[b] > 2 { all.push((a, b)); }
    } }
    if !all.is_empty() && rng.chance(0.7) { let (a, b) = *rng.pick(&all); m.links.push(Link { a, b, hidden: true, spare: true }); }
}

fn names(p: Purpose) -> &'static [&'static str] {
    match p {
        Barracks => &["The Long Dormitory", "The Relief Watch", "The Bunk Hall", "The Sleeping Company"],
        Armoury => &["The Armoury", "The Racks", "The Quartermaster's", "The Fitting Room"],
        Refectory => &["The Mess", "The Long Tables", "The Banquet Hall", "The Bread Hall"],
        Library => &["The Deep Stacks", "The Reading Room", "The Chained Books", "The Index", "The Lending Hall"],
        Chapel => &["The Ninth Pew", "The Vesper Hall", "The Lady Chapel", "The Quiet Office"],
        Purpose::Prison => &["The Cells", "The Oubliette Row", "The Long Remand", "The Lower Cells"],
        Throne => &["The Seat", "The Audience Hall", "The Hall of Petitions"],
        Garden => &["The Physic Garden", "The Moss Court", "The Pale Garden", "The Still Pool"],
        Stores => &["The Dry Stores", "The Tithe Barn", "The Bonded Store", "The Granary"],
        _ => &[],
    }
}

/// A room furnished for its purpose, or nothing if there is no room for that here.
pub fn fit(rng: &mut Rng, p: Purpose, biome: Biome, most: (i32, i32), used: &[&'static str]) -> Option<Grid> {
    let names: Vec<&'static str> = names(p).iter().copied().filter(|n| !used.contains(n)).collect();
    if names.is_empty() { return None; }
    let (big, tall) = (matches!(p, Throne | Garden), most.1 > most.0);
    // Worked out lying down: `w` is the long way.
    let (long, wide) = (most.0.max(most.1), most.0.min(most.1));
    let (w, h) = ((long as f32 * rng.between(if big { 0.85 } else { 0.7 }, 1.)) as i32, (wide as f32 * rng.between(if big { 0.9 } else { 0.75 }, 1.)) as i32);
    let (w, h) = (w.max(13), h.max(if p == Purpose::Prison { 11 } else { 10 }));
    if w > long || h > wide { return None; }
    let name = *rng.pick(&names);
    let shape = match p { Garden => Shape::Court, Throne => Shape::Hall, _ if w >= h * 2 => Shape::Gallery, _ if w * h > 340 => Shape::Hall, _ => Shape::Chamber };
    let mut g = Grid::solid(name, shape, w, h);
    g.purpose = p;
    g.dig((1, 1, w - 2, h - 2));
    match p {
        // Bunks along both walls with room to stand between, a fire down the middle.
        Barracks => {
            for x in (3..w - 3).step_by(3) { for y in [1, h - 2] { if rng.chance(0.85) { g.put(x, y, b'T'); if rng.chance(0.3) { g.put(x, if y == 1 { 2 } else { h - 3 }, *rng.pick(b"UZZ")); } } } }
            for x in (6..w - 4).step_by(9) { g.put(x, h / 2, b'F'); }
            g.hang = vec![b's', b's', b'b', b'i', b'i'];
        }
        Armoury => {
            for x in (3..w - 4).step_by(5) { for y in (3..h - 3).step_by(4) { let c = *rng.pick(b"CCB"); g.put(x, y, c); g.put(x + 1, y, c); } }
            g.put(1, 1, b'S'); g.put(w - 2, 1, b'S');
            g.hang = vec![b's', b's', b's', b's', b'i', b'i', b'b'];
        }
        Refectory => {
            let mid = w / 2;
            for y in (3..h - 3).step_by(3) { for (a, b) in [(3, mid - 2), (mid + 2, w - 4)] { for x in a..=b { if rng.chance(0.94) { g.put(x, y, b'T'); } } } }
            g.hang = vec![b'b', b'b', b'i', b'i', b'i', b's'];
        }
        // Cases of books as high as the ceiling, with aisles between them and somewhere to sit at the end.
        Library => {
            let desk = rng.int(4, 5);
            for y in (3..h - 3).step_by(3) {
                let mut x = 3;
                while x < w - 3 - desk { let run = rng.int(3, 5).min(w - 2 - desk - x); if run < 2 { break; } for k in 0..run { g.put(x + k, y, b's'); } x += run + 2; }
            }
            g.put(w - 4, h / 2, b'T');
            g.put(w - 4, 2, b'F');
            g.hang = vec![b's', b's', b's', b's', b's', b'i', b'i', b'?'];
        }
        Chapel => {
            let mid = h / 2;
            for x in (4..w - 6).step_by(3) { for y in (2..mid - 1).chain(mid + 2..h - 2) { if rng.chance(0.92) { g.put(x, y, b'T'); } } }
            g.put(w - 3, mid, b'S');
            for y in [mid - 2, mid + 2] { g.put(w - 3, y, b'F'); }
            g.hang = vec![b'b', b'b', b'b', b'i', b'i'];
        }
        // Cells down one side, or both, each open: whoever was in them is not any more, or not the way they were.
        Purpose::Prison => {
            let rows = if h >= 14 { vec![(1, 3), (h - 3, h - 4)] } else { vec![(1, 3)] };
            for (y, front) in rows {
                for x in 1..w - 1 { g.put(x, front, b'#'); }
                let mut x = 1;
                while x + 3 <= w - 1 {
                    // The last of them takes what is left over.
                    let end = if x + 7 > w - 1 { w - 1 } else { x + 3 };
                    if end < w - 1 { for y in [y, y + 1] { g.put(end, y, b'#'); } }
                    let gate = rng.int(x, end - 2);
                    for x in [gate, gate + 1] { g.put(x, front, b'.'); }
                    if rng.chance(0.6) { g.put(rng.int(x, end - 1), y, *rng.pick(b"xwxZ")); }
                    x = end + 1;
                }
            }
            g.hang = vec![b'i', b'i', b'i', b'?'];
        }
        Throne => {
            let (aisle, step) = (if h >= 15 { 3 } else { 2 }, rng.int(4, 5));
            for x in (4..w - 6).step_by(step as usize) { for y in [aisle, h - 1 - aisle] { g.put(x, y, b'P'); } }
            let mid = h / 2;
            g.put(w - 4, mid, b'S');
            for y in [mid - 2, mid + 2] { g.put(w - 4, y, b'F'); }
            g.hang = vec![b'b', b'b', b'b', b'b', b'b', b'b', b'i', b'i', b'i', b'i'];
        }
        Garden => {
            let (ix, iy) = ((w / 5).max(4), (h / 4).max(3));
            let wet = matches!(biome, Biome::Moss | Biome::Cistern) || rng.chance(0.5);
            for y in iy..h - iy { for x in ix..w - ix {
                // Beds, and a pool in the middle of them that one can walk round.
                let pool = wet && x > ix + 1 && x < w - ix - 2 && y > iy && y < h - iy - 1;
                g.put(x, y, if pool { b'~' } else if rng.chance(0.4) { b'm' } else { b'.' });
            } }
            for x in [ix - 1, w - ix] { for y in [iy - 1, h - iy] { g.put(x, y, *rng.pick(b"PPS")); } }
            if !wet { g.put(w / 2, h / 2, b'S'); }
            g.hang = vec![b'i', b'i', b'i', b'i'];
        }
        Stores => {
            for y in (3..h - 3).step_by(4) { let mut x = 3; while x < w - 4 { let run = rng.int(1, 3); let c = *rng.pick(b"CCB"); for k in 0..run.min(w - 3 - x) { g.put(x + k, y, c); if rng.chance(0.6) && y + 1 < h - 3 { g.put(x + k, y + 1, c); } } x += run + 3; } }
            g.hang = vec![b'i', b'i', b's'];
        }
        _ => return None,
    }
    if !g.whole() { return None; }
    let more = (g.w + g.h) as usize / 14;
    g.hang.extend((0..more).map(|_| b'i'));
    rng.shuffle(&mut g.hang);
    wants(rng, &mut g);
    if g.count(b'$') == 0 || !g.whole() || g.c.iter().all(|c| !stands(*c)) && p != Purpose::Prison { return None; }
    Some(if tall { g.turned() } else { g })
}
