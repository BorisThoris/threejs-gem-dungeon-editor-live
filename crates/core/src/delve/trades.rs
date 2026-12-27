//! What single rooms were for that belong to nobody's wing: where work was done, things were kept or grown, or somebody could
//! sit down. A floor has a few of them at most, and what one was for says something about what is in it: a mine has ore in its
//! walls (`secrets`), a workshop may have its smith's box (`hoard`), an archive knows about the floor it is on, and nothing
//! sleeps in a haven.

use super::mission::{Lane, Mission};
use super::shapes::Grid;
use crate::map::{Biome, RoomKind};
use crate::place::Purpose;
use crate::rng::Rng;
use Purpose::*;

/// How many a floor has, at most, by depth; and how likely each of those is.
const MOST: [usize; 3] = [2, 2, 3];
const CHANCE: f32 = 0.85;

/// Says what is left over of a floor was for. After the house has taken its rooms: only those are given anything that nobody has.
pub fn appoint(m: &mut Mission, depth: u32, rng: &mut Rng) {
    for n in &mut m.nodes {
        if n.site.purpose != Any { continue; }
        match n.kind { RoomKind::Shrine => n.site.purpose = Shrine, RoomKind::Shop => n.site.purpose = Market, _ => {} }
    }
    let mut left = vec![Workshop, Nursery, Archive, Haven, Mine];
    rng.shuffle(&mut left);
    for _ in 0..MOST[depth.clamp(1, 3) as usize - 1] {
        if !rng.chance(CHANCE) { continue; }
        let mut found = None;
        for (k, p) in left.iter().enumerate() {
            let fits = |i: &usize| {
                let n = &m.nodes[*i];
                n.kind == RoomKind::Normal && n.site.purpose == Any && n.dist > 0 && match p {
                    // Where there is something to dig for, and where there is a fire to work by.
                    Mine => n.site.wing == 0 && matches!(n.biome, Biome::Stone | Biome::Timber | Biome::Ember),
                    Workshop => !matches!(n.biome, Biome::Moss | Biome::Cistern),
                    Nursery => matches!(n.biome, Biome::Moss | Biome::Cistern | Biome::Bone),
                    Archive => !matches!(n.biome, Biome::Cistern | Biome::Moss),
                    // Off the way, and some way in: before that nobody is tired.
                    Haven => n.lane != Lane::Short && n.dist > 1,
                    _ => false,
                }
            };
            let all: Vec<usize> = (1..m.nodes.len()).filter(fits).collect();
            if !all.is_empty() { found = Some((k, *rng.pick(&all))); break; }
        }
        let Some((k, i)) = found else { break };
        let p = left.remove(k);
        m.nodes[i].site.purpose = p;
        if p == Haven { m.nodes[i].heat = 0.; } else if p == Archive { m.nodes[i].heat *= 0.5; }
    }
}

/// Whether it was broken out of the rock, or found there: then the ground in it lies as in any cave.
pub fn dug(p: Purpose) -> bool { matches!(p, Mine | Nursery) }

pub fn names(p: Purpose) -> &'static [&'static str] {
    match p {
        Workshop => &["The Benches", "The Cooperage", "The Wheelwright's", "The Tool Room"],
        Nursery => &["The Warm Room", "The Brood Beds", "The Hatchery"],
        Archive => &["The Survey Office", "The Record Room", "The Plan Chest"],
        Haven => &["The Night Shelter", "The Travellers' Room", "The Last Warm Corner"],
        Mine => &["The Old Workings", "The Prop Hall", "The Spoil Room", "The Lost Heading"],
        _ => &[],
    }
}
pub fn line(p: Purpose) -> &'static str {
    match p {
        Workshop => "Benches, and shavings on the floor. The tools were put away before whoever it was left.",
        Nursery => "It is warm in here, and something has been carrying food in.",
        Archive => "Plans, rolled and numbered. Somebody drew this floor before they dug it.",
        Haven => "A swept floor, wood by the fire, and names cut in the wall. Whoever comes here sleeps, and goes on.",
        Mine => "They were following something in the rock, and stopped in the middle of it.",
        _ => "",
    }
}

/// Furnishes a room that is dug already, lying down (`w` is the long way). Says whether it is one of these. Whatever a floor
/// wants to put in it comes afterwards, but for a haven, where nothing does.
pub fn lay(rng: &mut Rng, p: Purpose, g: &mut Grid) -> bool {
    let (w, h) = (g.w, g.h);
    match p {
        // Benches across it with room to stand at both sides, what is worked on at one end and what comes of it at the other.
        Workshop => {
            for x in (4..w - 5).step_by(4) { for y in 3..h - 3 { if y != h / 2 && rng.chance(0.85) { g.put(x, y, b'T'); } } }
            for y in 2..h - 2 { if rng.chance(0.6) { g.put(w - 3, y, *rng.pick(b"CCB")); } }
            g.put(2, h / 2, b'F');
            g.hang = vec![b's', b's', b's', b'i', b'i'];
        }
        // Beds of whatever is soft, each with a walk round it, in a hole that nobody squared.
        Nursery => {
            for x in 3..w - 3 { if rng.chance(0.5) { g.put(x, 1, b'#'); } if rng.chance(0.5) { g.put(x, h - 2, b'#'); } }
            for x in (3..w - 4).step_by(5) { for y in (3..h - 3).step_by(4) {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { if y + dy < h - 2 && rng.chance(0.8) { g.put(x + dx, y + dy, *rng.pick(b"mmwx")); } }
            } }
            for (x, y) in [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)] { g.put(x, y, if rng.chance(0.7) { b'U' } else { b'R' }); }
            g.hang = vec![b'i'];
        }
        // Shelves all round, one long table to unroll things on, and a lamp at each end of it.
        Archive => {
            for x in 4..w - 4 { g.put(x, h / 2, if (x - 4) % 5 == 4 { b'.' } else { b'T' }); }
            for x in [2, w - 3] { g.put(x, h / 2, b'F'); }
            g.hang = vec![b's', b's', b's', b's', b's', b's', b'?', b'?', b'i'];
        }
        // Everything stands about the fire, and nothing else may.
        Haven => {
            for y in 1..h - 1 { for x in 1..w - 1 { g.put(x, y, b':'); } }
            let (x, y) = (w / 2, h / 2);
            g.put(x, y, b'F');
            let reach = if g.shape == crate::place::Shape::Cell { 2 } else { 3 };
            for (dx, dy, c) in [(-reach, -1, b'T'), (reach, 1, b'T'), (reach, -1, b'B')] { g.put(x + dx, y + dy, c); }
            g.put(x - 1, y + 2, b'$');
            for (x, y, c) in [(1, 1, b'C'), (w - 2, 1, b'B'), (1, h - 2, b'U')] { g.put(x, y, c); }
            g.hang = vec![b'i', b'i', b'i', b'?'];
        }
        // Broken out rather than built: ragged sides, props down the middle of what is widest, and spoil.
        Mine => {
            for x in 1..w - 1 { let (a, b) = (rng.int(0, 2), rng.int(0, 2)); for y in 1..=a { g.put(x, y, b'#'); } for y in h - 1 - b..h - 1 { g.put(x, y, b'#'); } }
            for x in (4..w - 4).step_by(4) { let y = h / 2 + rng.int(-1, 1); g.put(x, y, b'P'); if rng.chance(0.6) { g.put(x + 1, y + 1, b','); } }
            for _ in 0..w / 4 { let (x, y) = (rng.int(2, w - 3), rng.int(4, h - 5)); if g.at(x, y) == b'.' { g.put(x, y, *rng.pick(b",,,C")); } }
            g.keep_largest();
            g.hang = vec![b'!', b'!', b'i', b'i'];
        }
        _ => return false,
    }
    true
}
