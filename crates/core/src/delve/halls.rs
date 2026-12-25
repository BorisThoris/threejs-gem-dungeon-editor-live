//! Rooms of any size, cut to a measure: how wide, how
//! deep and how a room is laid out are three rolls that know nothing of each other but for what will not fit. A bigger room has
//! no more in it to fight or to take than a smaller one, only more floor, and the cover stands far enough apart to run between.

use gem_matter::same::Alike;
use super::mission::Mission;
use super::shapes::{Grid, is_wall, stands};
use super::works;
use crate::map::{Biome, RoomKind};
use crate::place::Shape;
use crate::rng::Rng;
use crate::tuning::works::{BASINS, WORKED};

/// The most a floor may be across or down, edge and all: what the renderer's map holds.
pub const MOST: i32 = 128;
/// Letters across all the columns together, and down all the rows, by depth. Spacious, not enormous.
const ACROSS: [i32; 3] = [84, 92, 96];
const DOWN: [i32; 3] = [73, 78, 83];
/// The outer measure of any room cut here, and the widest.
const LEAST: i32 = 8;
const WIDEST: i32 = 36;

/// How much room each column and each row of the mission's grid has. Uneven on purpose: a floor has its broad parts and its warrens.
pub struct Measure { cols: Vec<i32>, rows: Vec<i32> }
impl Measure {
    pub fn draw(depth: u32, m: &Mission, rng: &mut Rng) -> Measure {
        let d = depth.clamp(1, 3) as usize - 1;
        let mut share = |of: &dyn Fn(usize) -> i32, all: i32, least: i32| -> Vec<i32> {
            let n = (0..m.nodes.len()).map(of).max().unwrap_or(0) + 1;
            let heart = m.heart.map(of);
        let used: Vec<bool> = (0..n).map(|c| (0..m.nodes.len()).any(|i| of(i) == c)).collect();
            // Rooms out of the library are the size they are. What a house is built round has the most room. Every column has as much as the dearest of its rooms cannot do without; what is left over goes by the roll.
            let cut: Vec<bool> = (0..n).map(|c| (0..m.nodes.len()).any(|i| of(i) == c && matches!(m.nodes[i].kind, RoomKind::Normal | RoomKind::Start))).collect();
            let w: Vec<f32> = cut.iter().enumerate().map(|(c, u)| if *u { let r = rng.between(0.25, 1.6); r * r + if heart == Some(c as i32) { 1.2 } else { 0. } } else { 0. }).collect();
            let (sum, spare) = (w.iter().sum::<f32>().larger(0.01), (all - least * used.iter().filter(|u| **u).count() as i32).max(0));
            w.iter().map(|w| (least + (spare as f32 * w / sum) as i32).smaller(WIDEST)).collect()
        };
        Measure { cols: share(&|i| m.nodes[i].cx, ACROSS[d], 13), rows: share(&|i| m.nodes[i].cy, DOWN[d], 11) }
    }
    /// The most a room in this cell may be, outer wall and all.
    pub fn of(&self, cx: i32, cy: i32) -> (i32, i32) { (self.cols[cx as usize], self.rows[cy as usize]) }
}

/// What is known of a plain room before it is cut: what the rooms around are built like, the most it may be, whether water would stand in it,
/// whether somebody will be posted there, and whether ways meet there, so that it should be large.
#[derive(Clone, Copy)]
pub struct Ask { pub biome: Biome, pub most: (i32, i32), pub wet: bool, pub eye: bool, pub big: bool }

/// A room for a cell: its shape and its measure, and then what stands about in it.
pub fn cut(rng: &mut Rng, ask: Ask, used: &[&'static str]) -> Option<Grid> {
    let Ask { biome, most, wet, eye, big } = ask;
    let small = !eye && !big && rng.chance(0.16);
    let least = if big { 0.85 } else { 0.6 };
    let (mut w, mut h) = if small { (rng.int(LEAST, 11).smaller(most.0), rng.int(LEAST, 10).smaller(most.1)) }
        else { ((most.0 as f32 * rng.between(least, 1.)) as i32, (most.1 as f32 * rng.between(least, 1.)) as i32) };
    (w, h) = (w.larger(LEAST), h.larger(LEAST));
    let (short, long, area) = (w.smaller(h), w.larger(h), (w - 2) * (h - 2));
    let rock = matches!(biome, Biome::Moss | Biome::Cistern | Biome::Stone);
    let mut fit: Vec<Shape> = vec![];
    if small { fit.push(Shape::Cell); }
    else {
        if long * 10 > short * 19 { fit.extend([Shape::Gallery; 3]); }
        if short >= 10 { fit.extend([Shape::Chamber, Shape::Ell, Shape::Ell]); }
        if short >= 13 { fit.extend([Shape::Cross, Shape::Round, Shape::Court]); }
        if short >= 15 { fit.extend([Shape::Hall, Shape::Nested, Shape::Nested]); }
        if short >= 17 && area > 300 { fit.extend([Shape::Hall, Shape::Court]); }
        if short >= 11 && rock { fit.push(Shape::Cave); }
        if fit.is_empty() { fit.push(Shape::Gallery); }
    }
    for _ in 0..6 {
        let shape = *rng.pick(&fit);
        let new = |all: &[&'static str]| -> Vec<&'static str> { all.iter().copied().filter(|n| !used.contains(n)).collect() };
        let names = new(names(shape));
        if names.is_empty() { continue; }
        let g = Grid::solid(rng.pick(&names), shape, w, h);
        let Some(mut g) = plan(rng, g, shape, biome) else { continue };
        if !g.whole() { continue; }
        if eye { post(rng, &mut g); }
        // Nobody worked in a cave, and in a court or a hall what there is was built with it.
        if !matches!(shape, Shape::Cave | Shape::Court | Shape::Cell) && rng.chance(WORKED) {
            let work = if wet && rng.chance(BASINS) { works::Work::Tanks } else { *rng.pick(works::of(biome)) };
            let called = new(works::names(work));
            if !called.is_empty() && let Some(mut o) = works::lay(rng, g.clone(), work, biome) { o.name = rng.pick(&called); g = o; }
        }
        furnish(rng, &mut g, biome);
        if eye { works::cover(rng, &mut g); }
        if g.whole() && doors(&g) && (!eye || works::covered(&g)) { return Some(g); }
    }
    None
}
/// A doorway fits in two places at least on three of its sides, so that a room can be come to from almost anywhere.
pub fn doors(g: &Grid) -> bool { let s = g.slots(); (0..4).filter(|side| s.iter().filter(|s| s.side == *side).count() >= 2).count() >= 3 }

/// Four walls and little else, for a place where nothing better will go. This cannot fail.
pub fn plain(rng: &mut Rng, ask: Ask) -> Grid {
    let (w, h) = (ask.most.0.max(12), ask.most.1.max(11));
    let mut g = Grid::solid("The Bare Room", Shape::Chamber, w, h);
    g.dig((1, 1, w - 2, h - 2));
    if ask.eye { post(rng, &mut g); }
    let mid = (w / 2, h / 2 + 2);
    g.put(mid.0, mid.1, b'$');
    if ask.eye { works::cover(rng, &mut g); }
    g.hang = vec![b'i', b'i', b'b'];
    g
}
/// Whoever is posted here stands in the middle, or at one end with the whole room before them.
fn post(rng: &mut Rng, g: &mut Grid) {
    let (x, y) = match rng.int(0, 5) { 0 => (g.w / 5, g.h / 2), 1 => (g.w - 1 - g.w / 5, g.h / 2), 2 => (g.w / 2, g.h / 5), _ => (g.w / 2, g.h / 2) };
    let at = (1..g.h - 1).flat_map(|b| (1..g.w - 1).map(move |a| (a, b))).filter(|&(a, b)| g.at(a, b) == b'.' && (a > 1 && b > 1 && a < g.w - 2 && b < g.h - 2)).min_by_key(|&(a, b)| (a - x).abs() + (b - y).abs());
    if let Some((x, y)) = at { g.put(x, y, b'E'); }
}

/// The same for ground that nobody built on: a cave as big as there is room for.
pub fn hollow(rng: &mut Rng, biome: Biome, most: (i32, i32), used: &[&'static str]) -> Option<Grid> {
    if most.0.smaller(most.1) < 12 { return None; }
    let names: Vec<&'static str> = names(Shape::Cave).iter().copied().filter(|n| !used.contains(n)).collect();
    if names.is_empty() { return None; }
    let g = Grid::solid(rng.pick(&names), Shape::Cave, most.0.min(30), most.1.min(26));
    let mut g = plan(rng, g, Shape::Cave, biome)?;
    furnish(rng, &mut g, biome);
    (g.whole() && g.slots().len() >= 8).then_some(g)
}

fn names(s: Shape) -> &'static [&'static str] {
    match s {
        Shape::Chamber => &["The Counting Floor", "The Long Wait", "The Lower Assembly", "The Unfinished Room", "The Tally Room", "The Quarter Room", "The Bare Boards"],
        Shape::Cell => &["The Clerk's Closet", "The Lamp Store", "The Anteroom", "The Bolt Hole", "The Watchman's Rest", "The Small Room", "The Powder Closet"],
        Shape::Gallery => &["The Processional", "The Whispering Gallery", "The Portrait Walk", "The Upper Ambulatory", "The Long Room", "The Row of Niches", "The Colonnade Walk"],
        Shape::Hall => &["The Great Hall", "The Hypostyle", "The Hall of Echoes", "The Muster Hall", "The Hall of Dues"],
        Shape::Court => &["The Inner Court", "The Sunken Garden", "The Impluvium", "The Fountain Court", "The Dry Court", "The Walled Garden"],
        Shape::Round => &["The Drum", "The Dome", "The Roundhouse", "The Echo Chamber", "The Well House"],
        Shape::Cross => &["The Four Arms", "The Transept", "The Crossing Hall", "The Meeting of Ways", "The Cruciform"],
        Shape::Ell => &["The Dogleg", "The Corner House", "The Return", "The Bent Hall", "The Turned Room", "The Lee"],
        Shape::Nested => &["The Room Within", "The Sanctum", "The Kernel", "The Inner House", "The Strong House", "The Closed Heart"],
        Shape::Cave => &["The Hollow", "The Breach", "The Broken Ground", "The Maw", "The Drip", "The Low Cavern"],
    }
}

/// The ground plan.
pub(super) fn plan(rng: &mut Rng, mut g: Grid, shape: Shape, biome: Biome) -> Option<Grid> {
    let (w, h) = (g.w, g.h);
    let all = (1, 1, w - 2, h - 2);
    match shape {
        Shape::Cell => g.dig(all),
        Shape::Chamber => {
            g.dig(all);
            // Bites out of the corners, each its own size.
            for (right, low) in [(false, false), (true, false), (false, true), (true, true)] {
                if !rng.chance(0.45) { continue; }
                let (bw, bh) = (rng.int(1, (w - 2) / 4), rng.int(1, (h - 2) / 4));
                g.fill((if right { w - 1 - bw } else { 1 }, if low { h - 1 - bh } else { 1 }, bw, bh), b'#');
            }
        }
        Shape::Gallery => {
            // Worked out lying down, and stood up after if that is how it goes.
            let (long, wide) = (w.larger(h), w.smaller(h));
            let mut l = Grid::solid(g.name, shape, long, wide);
            let deep = if wide >= 11 { 2 } else { (wide >= 9) as i32 };
            let both = wide - 2 - deep * 2 >= 4;
            l.dig((1, 1 + deep, long - 2, wide - 2 - deep * if both { 2 } else { 1 }));
            if deep > 0 {
                let (bay, pier) = (rng.int(2, 4), rng.int(2, 3));
                let n = (long - 2 + pier) / (bay + pier);
                let from = 1 + (long - 2 - n * (bay + pier) + pier) / 2;
                for k in 0..n {
                    let x = from + k * (bay + pier);
                    l.dig((x, 1, bay, deep));
                    if both { l.dig((x, wide - 1 - deep, bay, deep)); }
                    if rng.chance(0.35) { l.put(x + bay / 2, 1, *rng.pick(b"SUS")); }
                }
            }
            g = if h > w { l.turned() } else { l };
        }
        Shape::Hall => {
            g.dig(all);
            let aisle = 3;
            let step = rng.int(4, 5);
            // Two rows of columns the long way, and the middle left open from end to end.
            if w >= h { let mut x = 4; while x < w - 4 { g.put(x, aisle, b'P'); g.put(x, h - 1 - aisle, b'P'); x += step; } }
            else { let mut y = 4; while y < h - 4 { g.put(aisle, y, b'P'); g.put(w - 1 - aisle, y, b'P'); y += step; } }
        }
        Shape::Court => {
            g.dig(all);
            let (ix, iy) = (rng.int(4, (w / 3).max(4)), rng.int(4, (h / 3).max(4)));
            let (iw, ih) = (w - ix * 2, h - iy * 2);
            if iw < 3 || ih < 3 { return None; }
            let wet = matches!(biome, Biome::Moss | Biome::Cistern) || rng.chance(0.3);
            for y in iy..iy + ih { for x in ix..ix + iw {
                let edge = x == ix || y == iy || x == ix + iw - 1 || y == iy + ih - 1;
                let c = if wet { b'~' } else if edge { b'.' } else if rng.chance(0.3) { b'm' } else { b'.' };
                g.put(x, y, c);
            } }
            for (x, y) in [(ix - 1, iy - 1), (ix + iw, iy - 1), (ix - 1, iy + ih), (ix + iw, iy + ih)] { g.put(x, y, b'P'); }
            let mid = (ix + iw / 2, iy + ih / 2);
            g.put(mid.0, mid.1, if wet { b't' } else { b'S' });
        }
        Shape::Round => {
            // Flat enough on its four sides for a door.
            let (rx, ry) = ((w - 2) as f32 / 2., (h - 2) as f32 / 2.);
            for y in 1..h - 1 { for x in 1..w - 1 {
                let (dx, dy) = (((x as f32 + 0.5 - w as f32 / 2.) / rx).abs(), ((y as f32 + 0.5 - h as f32 / 2.) / ry).abs());
                if dx * dx * dx + dy * dy * dy <= 0.98 { g.put(x, y, b'.'); }
            } }
            let (qx, qy) = ((w / 4).max(3), (h / 4).max(3));
            for (x, y) in [(qx, qy), (w - 1 - qx, qy), (qx, h - 1 - qy), (w - 1 - qx, h - 1 - qy)] { if g.at(x, y) == b'.' { g.put(x, y, b'P'); } }
        }
        Shape::Cross => {
            let (aw, ah) = (rng.int((w / 3).max(5), w / 2), rng.int((h / 3).max(5), h / 2));
            let (ax, ay) = (rng.int(2, w - 2 - aw), rng.int(2, h - 2 - ah));
            g.dig((1, ay, w - 2, ah));
            g.dig((ax, 1, aw, h - 2));
        }
        Shape::Ell => {
            g.dig(all);
            let (bw, bh) = ((w - 2) * rng.int(35, 58) / 100, (h - 2) * rng.int(35, 58) / 100);
            // What is left of either arm has to be more than a passage.
            let (bw, bh) = (bw.smaller(w - 7), bh.smaller(h - 7));
            g.fill((if rng.chance(0.5) { w - 1 - bw } else { 1 }, if rng.chance(0.5) { h - 1 - bh } else { 1 }, bw, bh), b'#');
        }
        Shape::Nested => {
            g.dig(all);
            let (iw, ih) = (rng.int(6, (w - 8).max(6)), rng.int(6, (h - 8).max(6)));
            if iw > w - 8 || ih > h - 8 { return None; }
            let (ix, iy) = (rng.int(4, w - 4 - iw), rng.int(4, h - 4 - ih));
            g.fill((ix, iy, iw, ih), b'#');
            g.dig((ix + 1, iy + 1, iw - 2, ih - 2));
            // A way in on two of its sides, so it is never a cage.
            let first = rng.int(0, 3);
            for side in [first, first + if rng.chance(0.6) { 2 } else { 1 }] {
                match side % 4 {
                    0 => { let y = rng.int(iy + 1, iy + ih - 3); g.dig((ix + iw - 1, y, 1, 2)); }
                    1 => { let x = rng.int(ix + 1, ix + iw - 3); g.dig((x, iy + ih - 1, 2, 1)); }
                    2 => { let y = rng.int(iy + 1, iy + ih - 3); g.dig((ix, y, 1, 2)); }
                    _ => { let x = rng.int(ix + 1, ix + iw - 3); g.dig((x, iy, 2, 1)); }
                }
            }
            // What is worth walling in is in here.
            for c in b"$Z" { let (x, y) = (rng.int(ix + 1, ix + iw - 2), rng.int(iy + 1, iy + ih - 2)); if g.at(x, y) == b'.' { g.put(x, y, *c); } }
        }
        Shape::Cave => { let wet = match biome { Biome::Cistern => 0.8, Biome::Moss => 0.5, _ => 0. }; let wet = rng.chance(wet); g = super::caves::cavern(rng, g.name, w, h, wet)?; }
    }
    Some(g)
}

/// Cover, things to want and beds, for a room that has only its walls.
fn furnish(rng: &mut Rng, g: &mut Grid, biome: Biome) {
    let floor = |g: &Grid| -> Vec<(i32, i32)> { (1..g.h - 1).flat_map(|y| (1..g.w - 1).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y) == b'.').collect() };
    let size = g.c.iter().filter(|c| !is_wall(**c)).count() as i32;
    // Nothing solid within `r` of here, and no wall nearer than two if it is to be run round.
    let clear = |g: &Grid, x: i32, y: i32, r: i32| (-r..=r).all(|b| (-r..=r).all(|a| !stands(g.at(x + a, y + b))));
    let off = |g: &Grid, x: i32, y: i32| (-2..=2).all(|b| (-2..=2).all(|a| !is_wall(g.at(x + a, y + b))));
    let kinds: &[u8] = match biome { Biome::Timber => b"CBPC", Biome::Stone => b"PSPC", Biome::Moss => b"PPB", Biome::Cistern => b"PBU", Biome::Ember => b"PCF", Biome::Bone => b"PSU" };
    // Nobody put up a column in a cave: the rock left standing in it is there already, and what is about is what fell or grew.
    let kinds: &[u8] = if g.shape != Shape::Cave { kinds } else { match biome { Biome::Timber => b"mCm", Biome::Moss | Biome::Cistern => b"mm,", Biome::Bone => b"xx,", _ => b",,x" } };
    // Fewer to the tile the bigger it is.
    let mut left = ((size as f32).sqrt() / 2.) as i32 - g.c.iter().filter(|c| stands(**c)).count() as i32 / 2;
    let mut at = floor(g);
    rng.shuffle(&mut at);
    for (x, y) in at {
        if left <= 0 { break; }
        if !off(g, x, y) || !clear(g, x, y, 3) || g.at(x, y) != b'.' { continue; }
        let c = *rng.pick(kinds);
        g.put(x, y, c);
        // What was carried here stands in twos and threes.
        if matches!(c, b'C' | b'B') { for (a, b) in [(1, 0), (0, 1)] { if rng.chance(0.5) && g.at(x + a, y + b) == b'.' { g.put(x + a, y + b, c); } } }
        left -= 1;
    }
    wants(rng, g);
    // Along the walls: light first, then whatever suits.
    let round = (g.w + g.h) as usize;
    g.hang = (0..round / 9).map(|_| b'i').chain((0..round / 16).map(|_| if matches!(biome, Biome::Timber | Biome::Stone) && rng.chance(0.5) { b's' } else { b'b' })).collect();
    // Nobody hangs a banner in a cave.
    if g.shape == Shape::Cave { g.hang.retain(|c| *c == b'i'); }
    rng.shuffle(&mut g.hang);
}

/// What a room might hold and who might lie in it, as chances for the floor to take up.
pub fn wants(rng: &mut Rng, g: &mut Grid) {
    let floor = |g: &Grid| -> Vec<(i32, i32)> { (1..g.h - 1).flat_map(|y| (1..g.w - 1).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y) == b'.').collect() };
    // The gem is where it takes longest to be out again; whoever sleeps, sleeps near it.
    let mut at = floor(g);
    rng.shuffle(&mut at);
    let rim = |g: &Grid, p: &(i32, i32)| (0..9).filter(|k| is_wall(g.at(p.0 + k % 3 - 1, p.1 + k / 3 - 1))).count() as i32;
    at.sort_by_key(|p| -rim(g, p) - (p.0 - g.w / 2).abs().larger((p.1 - g.h / 2).abs()) / 3);
    let mut prizes: Vec<(i32, i32)> = vec![];
    for c in b"$$c" {
        // Not where a doorway's first two steps might be, unless that is all there is.
        let p = at.iter().copied().find(|p| g.at(p.0, p.1) == b'.' && prizes.iter().all(|q| (q.0 - p.0).abs() + (q.1 - p.1).abs() > 7));
        if let Some(p) = p { g.put(p.0, p.1, *c); prizes.push(p); }
    }
    let mut n = if floor(g).len() < 60 { 2 } else { 4 };
    if let Some(&(px, py)) = prizes.first() {
        let mut beds = floor(g);
        rng.shuffle(&mut beds);
        for (x, y) in beds { if n > 0 && (2..=6).contains(&((x - px).abs() + (y - py).abs())) { g.put(x, y, b'Z'); n -= 1; } }
    }
    let spare = floor(g);
    if spare.len() > 8 { let (x, y) = *rng.pick(&spare); g.put(x, y, b'R'); }
}

/// May the way between these two stand open?
pub fn opens(a: RoomKind, b: RoomKind) -> bool {
    use RoomKind::*;
    let shut = |k| matches!(k, Trap | Arena | Vault | Secret | Shop | Boss);
    !shut(a) && !shut(b) && (a == Normal || b == Normal)
}
