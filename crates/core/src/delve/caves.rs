//! Places nobody built. A cavern has no level floor and no flight of steps: it hangs from a shelf along one wall down to a
//! hollow, and in between it lies as it likes. The shelf is where one sees the whole of it from, and has the best of what is
//! there; the hollow is where everything that runs ends up.
//!
//! Heights go by sixteenths of a tile, all in whole numbers, so that a seed is the same cavern on every machine.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::shapes::Grid;
use crate::land::Soil;
use crate::map::*;
use crate::place::{Plan, Shape, Site};
use crate::rng::Rng;
use std::collections::VecDeque;

/// So many to a tile's height.
pub const FINE: i32 = 16;
/// How much a cavern may do, in tiles: how far its ground may lie above or below its doorways, how far a tile over the next, and
/// how high the roof goes.
#[derive(Clone, Copy, Debug)]
pub struct Bounds { pub deep: f32, pub step: f32, pub roof: f32 }
/// What every floor may have, levels or none.
pub const PLAIN: Bounds = Bounds { deep: RELIEF, step: STEP, roof: 5.6 };
/// Under the lowest roof one stands upright, with a hand's breadth to spare.
const HEAD: i32 = 44;
/// The roof: at the walls, and how much it may differ from one tile to the next.
const EAVES: i32 = 48;
const SAG: i32 = 8;
const NEVER: i32 = 9999;

/// From nothing to `most`, in soft lumps `size` tiles across.
pub(super) fn lumps(salt: u32, x: i32, y: i32, size: i32, most: i32) -> i32 {
    let at = |a: i32, b: i32| Rng::new(salt ^ (a.wrapping_mul(7919) ^ b.wrapping_mul(104_729)) as u32).int(0, 64);
    let (a, b, u, v) = (x.div_euclid(size), y.div_euclid(size), x.rem_euclid(size), y.rem_euclid(size));
    let row = |b: i32| at(a, b) * (size - u) + at(a + 1, b) * u;
    (row(b) * (size - v) + row(b + 1) * v) * most / (64 * size * size)
}

/// The tiles of one room, and how far it is from one to another on foot.
struct Hall { w: i32, on: Vec<bool>, all: Vec<usize> }
impl Hall {
    fn beside(&self, i: usize) -> [usize; 4] { let w = self.w as usize; [i + 1, i - 1, i + w, i - w] }
    fn far(&self, from: impl IntoIterator<Item = usize>) -> Vec<i32> {
        let mut d = vec![NEVER; self.on.len()];
        let mut q: VecDeque<usize> = from.into_iter().collect();
        for &i in &q { d[i] = 0; }
        while let Some(i) = q.pop_front() { for j in self.beside(i) { if self.on[j] && d[j] == NEVER { d[j] = d[i] + 1; q.push_back(j); } } }
        d
    }
    /// The nearest there is to what is wanted that nowhere changes by more than `most` from a tile to the next: half way
    /// between the highest such ground under it and the lowest over it. Where the two agree, as at a doorway, it is kept.
    fn eased(&self, want: &[i32], most: i32) -> Vec<i32> {
        let ease = |sign: i32| {
            let mut h: Vec<i32> = want.iter().map(|v| v * sign).collect();
            let mut q: VecDeque<usize> = self.all.iter().copied().collect();
            while let Some(i) = q.pop_front() { for j in self.beside(i) { if self.on[j] && h[j] > h[i] + most { h[j] = h[i] + most; q.push_back(j); } } }
            h
        };
        let (under, over) = (ease(1), ease(-1));
        under.iter().zip(&over).map(|(a, b)| (a - b).div_euclid(2)).collect()
    }
}

/// Gives ground on a finished floor the lie of a cavern: a whole room, a bay behind a built one or a way dug by hand. Where it
/// meets anything else it stays level with the doorways, and what water there is lies at one height, for it is all the same
/// water. `r`: the room it is.
pub fn lie(f: &mut Floor, on: Vec<bool>, r: Option<usize>, bounds: Bounds, salt: u32) {
    let [high, slope, dome] = [bounds.deep, bounds.step, bounds.roof].map(|v| (v * FINE as f32) as i32);
    let deep = -high;
    let n = f.tiles.len();
    let hall = Hall { w: f.w, all: (0..n).filter(|&i| on[i]).collect(), on };
    if hall.all.is_empty() { return; }
    let at = |i: usize| (i as i32 % f.w, i as i32 / f.w);
    let foreign = |j: usize| f.tiles[j].open() && !hall.on[j];
    let gate = hall.far(hall.all.iter().copied().filter(|&i| hall.beside(i).into_iter().any(foreign)));
    let rim = hall.far(hall.all.iter().copied().filter(|&i| hall.beside(i).into_iter().any(|j| !hall.on[j])));
    let wet: Vec<usize> = hall.all.iter().copied().filter(|&i| f.tiles[i] == Tile::Water).collect();
    // The first of the best, so that nothing hangs on the order of anything.
    let best = |of: &dyn Fn(usize) -> i32| hall.all.iter().copied().max_by_key(|&i| (of(i), std::cmp::Reverse(i))).unwrap();

    // What was let into the floor on purpose, a sluice's water or slag, has its hollow where it comes in.
    let let_in = r.and_then(|r| f.made_of(r).filter(|m| m.sinks()).and_then(|_| f.made.iter().find(|m| m.room == r)?.lies.first().map(|l| f.idx(l.x, l.y)))).filter(|&i| hall.on[i]);
    let sink = if let Some(i) = let_in { i } else if wet.is_empty() { best(&|i| rim[i].min(4) * 3 + gate[i].min(6) * 2 + lumps(salt, at(i).0, at(i).1, 5, 8)) } else { wet[0] };
    let down = hall.far(if wet.is_empty() { vec![sink] } else { wet.clone() });
    // Up where there is something worth going up for, if that is not at the door; else as far from it all as one can get.
    let prize = |i: usize| f.things.iter().any(|t| matches!(t.kind, ThingKind::Gem | ThingKind::Chest | ThingKind::Nest) && f.idx(t.x, t.y) == i);
    let nook = best(&|i| gate[i].smaller(down[i]).min(9) * 4 + prize(i) as i32 * 9 - rim[i].min(3) * 2);
    let up = hall.far([nook]);
    let reach = 2 + (hall.all.len() as f32).sqrt() as i32 / 4;

    let level = (!wet.is_empty()).then(|| deep.larger(-slope * wet.iter().map(|&i| gate[i]).min().unwrap()).smaller(-slope.min(2)));
    let mut want = vec![0; n];
    for &i in &hall.all {
        let (x, y) = at(i);
        // Its edge wanders. Over it the ground is nearly flat; from it one goes down as steeply as feet will.
        let shelf = up[i] + lumps(salt ^ 1, x, y, 3, 4) - 2 <= reach;
        let (low, near) = ((down[i] - 2).max(0), up[i] - reach.smaller(up[i]));
        let fall = deep + (high / 2 - deep) * low / (low + near).max(1);
        let h = if shelf && low > 0 { high - lumps(salt ^ 2, x, y, 4, 3) } else { fall + lumps(salt ^ 3, x, y, 4, 9) - 4 };
        // A bank goes up from its water, and does not lie along it.
        let floor = level.map_or(deep, |l| l + down[i].min(4) * 2);
        want[i] = if f.tiles[i] == Tile::Water { floor } else { h.larger(floor).clamp(-slope * gate[i], high.smaller(slope * gate[i])) };
        if down[i] < NEVER && level.is_some() { want[i] = want[i].smaller(level.unwrap_or(deep) + slope * down[i]); }
    }
    let lie = hall.eased(&want, slope);
    // Easing takes the small things out with the great ones. Trodden by nobody, it is nowhere even: a few sixteenths, everywhere.
    for &i in &hall.all {
        let ((x, y), least) = (at(i), level.map_or(deep, |l| l + 1));
        if f.tiles[i] != Tile::Water { want[i] = (lie[i].larger(least + 4) - lumps(salt ^ 13, x, y, 1, 4)).clamp(-slope * gate[i], slope * gate[i]); }
        else { want[i] = lie[i]; }
    }
    let lie = hall.eased(&want, slope);

    // The roof goes its own way: low at the walls, high where there is room for it, and hanging in between.
    let most = match hall.all.len() { 0..=130 => 60, 131..=260 => 74, _ => dome }.smaller(dome);
    for &i in &hall.all {
        let (x, y) = at(i);
        let h = EAVES + rim[i].smaller(gate[i]) * 9 + lumps(salt ^ 4, x, y, 4, 16) - 8;
        want[i] = if gate[i] == 0 { EAVES } else { h.clamp(EAVES, most) };
    }
    let roof = hall.eased(&want, SAG);
    // Said to be grown, it is drawn as it lies and not tile by tile.
    if f.soil.is_empty() { f.soil = vec![Soil::Built; n]; }
    for &i in &hall.all {
        f.soil[i] = Soil::Rock;
        f.ground[i] = lie[i] as f32 / FINE as f32;
        f.ceil[i] = roof[i].larger(lie[i] + HEAD) as f32 / FINE as f32;
    }
}

/// How often the rock is left standing in the middle, for how many tiles.
const PIER: i32 = 70;

/// A cavern on paper: ragged, whole, with stone left standing in it to go round, and water if there is to be any.
pub fn cavern(rng: &mut Rng, name: &'static str, w: i32, h: i32, wet: bool) -> Option<Grid> {
    let mut g = Grid::solid(name, Shape::Cave, w, h);
    let salt = rng.next();
    // Three or four rooms' worth of nothing run into one another, each edge gnawed at.
    let bays: Vec<(i32, i32, i32, i32)> = (0..rng.int(4, 5)).map(|k| {
        let (rx, ry) = (rng.int(w / 5, w / 3), rng.int(h / 4, h / 3 + 1));
        let (cx, cy) = if k == 0 { (w / 2, h / 2) } else { (rng.int(rx, w - 1 - rx), rng.int(ry, h - 1 - ry)) };
        (cx, cy, rx.max(2), ry.max(2))
    }).collect();
    for y in 1..h - 1 { for x in 1..w - 1 {
        let gnawed = lumps(salt, x, y, 3, 70);
        if bays.iter().any(|&(cx, cy, rx, ry)| (x - cx) * (x - cx) * 100 / (rx * rx) + (y - cy) * (y - cy) * 100 / (ry * ry) <= 70 + gnawed) { g.put(x, y, b'.'); }
    } }
    // No one-tile teeth and no one-tile cracks.
    for _ in 0..2 {
        let old = g.clone();
        for y in 1..h - 1 { for x in 1..w - 1 {
            let n = (0..9).filter(|k| old.at(x + k % 3 - 1, y + k / 3 - 1) == b'#').count();
            g.put(x, y, if n >= 5 { b'#' } else { b'.' });
        } }
    }
    g.keep_largest();
    if g.count(b'.') < 60 { return None; }
    let open = |g: &Grid, x: i32, y: i32, r: i32| (-r..=r).all(|b| (-r..=r).all(|a| g.at(x + a, y + b) == b'.'));
    let floor = |g: &Grid| -> Vec<(i32, i32)> { (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y) == b'.').collect() };
    if wet {
        // Where there is most room, and as many tiles of it as a tenth of the floor.
        let mut at = floor(&g);
        let much = at.len() / 10 + 3;
        rng.shuffle(&mut at);
        let (cx, cy) = at.iter().copied().max_by_key(|&(x, y)| (1..5).take_while(|&r| open(&g, x, y, r)).count())?;
        at.sort_by_key(|&(x, y)| ((x - cx) * (x - cx) + (y - cy) * (y - cy) * 2) * 8 + lumps(salt ^ 5, x, y, 2, 40));
        for (x, y) in at.into_iter().filter(|&(x, y)| open(&g, x, y, 1) || g.at(x, y) == b'.' && (x - cx).abs() + (y - cy).abs() < 3).take(much).collect::<Vec<_>>() { g.put(x, y, b'~'); }
    }
    // Stone the water could not carry off, two tiles thick or more, with two to pass by on every side.
    let mut at = floor(&g);
    rng.shuffle(&mut at);
    let mut left = at.len() as i32 / PIER;
    for (x, y) in at {
        if left == 0 { break; }
        let clear = (-2..=3).all(|b| (-2..=3).all(|a| g.at(x + a, y + b) == b'.'));
        if !clear { continue; }
        for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { g.put(x + a, y + b, b'#'); }
        if rng.chance(0.5) { let (a, b) = *rng.pick(&[(0, 0), (1, 0), (0, 1), (1, 1)]); g.put(x + a, y + b, b'.'); }
        left -= 1;
    }
    let mut g = g.trimmed();
    // A cave comes to its edge in few places. On each side it is let out where it is nearest, wide enough for a way in.
    for side in 0..4 {
        const WIDE: i32 = 4;
        let len = if side % 2 == 0 { g.h } else { g.w };
        let tile = |g: &Grid, k: i32, d: i32| match side { 0 => (g.w - 1 - d, k), 1 => (k, g.h - 1 - d), 2 => (d, k), _ => (k, d) };
        let deep = |g: &Grid, k: i32| (1..len).find(|&d| { let (x, y) = tile(g, k, d); g.at(x, y) != b'#' }).unwrap_or(99);
        let Some(from) = (1..len - WIDE).min_by_key(|&k| ((k..k + WIDE).map(|k| deep(&g, k)).sum::<i32>(), (2 * k + WIDE - len).abs(), k)) else { continue };
        for k in from..from + WIDE { for d in 1..deep(&g, k).min(8) { let (x, y) = tile(&g, k, d); g.put(x, y, b'.'); } }
    }
    g.whole().then_some(g)
}

impl Floor {
    /// One cavern and nobody in it, for looking at: which ground it is in goes by the seed.
    pub fn cavern(seed: u32) -> Floor {
        const EDGE: i32 = 3;
        let biome = [Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone, Biome::Timber][seed as usize % 6];
        let mut rng = Rng::named(seed, "cavern");
        let g = (0..200).find_map(|_| cavern(&mut rng, "The Cavern", 28, 22, matches!(biome, Biome::Moss | Biome::Cistern))).expect("one in so many comes out whole");
        let room = Room { id: 0, kind: RoomKind::Start, cx: 0, cy: 0, x: EDGE, y: EDGE, w: g.w - 2, h: g.h - 2, dist: 0, biome, links: vec![], name: g.name, visited: true, charted: false, marked: false, felt: false };
        let mut f = blank(seed, 1, g.w + EDGE * 2, g.h + EDGE * 2, vec![room]);
        f.plan = Plan { sites: vec![Site { shape: Shape::Cave, ..Default::default() }], ..Default::default() };
        f.toll = 0;
        for y in 0..g.h { for x in 0..g.w {
            let c = g.at(x, y);
            if super::shapes::is_wall(c) { continue; }
            let i = ((y + EDGE - 1) * f.w + x + EDGE - 1) as usize;
            (f.tiles[i], f.room_at[i]) = (if c == b'~' { Tile::Water } else { Tile::Floor }, 0);
        } }
        f.wall_up();
        let on = f.tiles.iter().map(|t| t.open()).collect();
        lie(&mut f, on, Some(0), PLAIN, rng.next());
        super::clad(&mut f);
        // A fire at the foot of the shelf's highest place and one in the hollow; whoever comes, comes in where it is level.
        let dry: Vec<usize> = (0..f.tiles.len()).filter(|&i| f.tiles[i] == Tile::Floor).collect();
        let place = |f: &Floor, i: usize| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
        let by = |f: &Floor, want: f32| *dry.iter().min_by(|a, b| (f.ground[**a] - want).abs().against(&(f.ground[**b] - want).abs())).unwrap();
        let (top, deep) = (place(&f, by(&f, 9.)), place(&f, by(&f, -9.)));
        let far = |i: usize| { let p = place(&f, i); (p.0 - top.0).hypotenuse(p.1 - top.1).smaller(1.4 * (p.0 - deep.0).hypotenuse(p.1 - deep.1)) - 20. * f.ground[i].larger(0.) };
        let start = place(&f, *dry.iter().max_by(|a, b| far(**a).against(&far(**b))).unwrap());
        (f.start, f.exit) = (start, start);
        for p in [top, deep] { f.add_thing(ThingKind::Brazier, p.0, p.1, 0).on = true; }
        f
    }
}

/// How deep a ravine is cut, and how much its floor climbs from tile to tile on the way out at either end. In sixteenths.
const DEEP: i32 = 42;
const CLIMB_OUT: i32 = 5;

impl Floor {
    /// A ravine and nobody in it: two banks, a cut between them that one can walk the length of and come up from at both ends, and
    /// in the middle the place for a bridge. Says where that is: the last tile of each bank, north and south, on one column.
    pub fn ravine(seed: u32) -> (Floor, [(i32, i32); 2]) {
        const EDGE: i32 = 3;
        let (w, h) = (44, 23);
        let mut rng = Rng::named(seed, "ravine");
        let salt = rng.next();
        let biome = [Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone, Biome::Timber][seed as usize % 6];
        let room = Room { id: 0, kind: RoomKind::Start, cx: 0, cy: 0, x: EDGE, y: EDGE, w, h, dist: 0, biome, links: vec![], name: "The Ravine", visited: true, charted: false, marked: false, felt: false };
        let mut f = blank(seed, 1, w + EDGE * 2, h + EDGE * 2, vec![room]);
        f.plan = Plan { sites: vec![Site { shape: Shape::Cave, ..Default::default() }], ..Default::default() };
        (f.toll, f.soil) = (0, vec![Soil::Built; f.tiles.len()]);
        // It winds, slowly enough that one never sees the whole of it from below; five to seven tiles from lip to lip.
        let mid = |x: i32| h / 2 - 3 + lumps(salt, x, 0, 9, 6);
        let lips = |x: i32| { let (m, wide) = (mid(x), 5 + lumps(salt ^ 6, x, 0, 5, 2)); (m - wide / 2, m - wide / 2 + wide) };
        let bridge = w / 2;
        for y in 0..h { for x in 0..w {
            // The rock comes in raggedly from above and below, and closes round either end.
            let round = { let e = x.smaller(w - 1 - x); if e < 6 { (6 - e) * (6 - e) / 7 } else { 0 } };
            let (over, under) = (round + lumps(salt ^ 7, x, 0, 3, 3), round + lumps(salt ^ 8, x, 0, 3, 3));
            if y < over || y >= h - under { continue; }
            let i = ((y + EDGE) * f.w + x + EDGE) as usize;
            let (a, b) = lips(x);
            let low = (a..b).contains(&y).then(|| -DEEP.smaller((x.smaller(w - 1 - x) - 5).max(0) * CLIMB_OUT));
            // The stream keeps to one side of the bottom, where it is deepest; the other is a way.
            let wet = low == Some(-DEEP) && y >= b - 2 - (lumps(salt ^ 9, x, 0, 4, 2) > 0) as i32;
            (f.tiles[i], f.room_at[i], f.soil[i]) = (if wet { Tile::Water } else { Tile::Floor }, 0, Soil::Rock);
            let far = (a - 1 - y).larger(y - b).max(0);
            let bank = (lumps(salt ^ 10, x, y, 4, 8) - 3 + far.min(6)).smaller(far * 3);
            f.ground[i] = match low { Some(l) => if wet { l } else { l + lumps(salt ^ 11, x, y, 3, 3) * (l < 0) as i32 }, None => if x.smaller(w - 1 - x) < 6 { bank.min(2) } else { bank } } as f32 / FINE as f32;
            f.ceil[i] = 5. + lumps(salt ^ 12, x, y, 5, 14) as f32 / FINE as f32 - far.min(8) as f32 * 0.12;
        } }
        f.wall_up();
        super::clad(&mut f);
        let (a, b) = lips(bridge);
        // Whatever carries the bridge is level with it.
        for y in [a - 1, b] { for x in bridge - 1..=bridge + 1 { let i = ((y + EDGE) * f.w + x + EDGE) as usize; f.ground[i] = 0.; } }
        let at = |x: i32, y: i32| ((x + EDGE) as f32 + 0.5, (y + EDGE) as f32 + 0.5);
        (f.start, f.exit) = (at(bridge - 5, lips(bridge - 5).0 - 2), at(bridge - 5, lips(bridge - 5).0 - 2));
        for (x, y) in [(bridge + 3, lips(bridge + 3).0 - 2), (bridge - 3, lips(bridge - 3).0), (bridge + 8, lips(bridge + 8).1 + 1)] { let p = at(x, y); f.add_thing(ThingKind::Brazier, p.0, p.1, 0).on = true; }
        (f, [(bridge + EDGE, a - 1 + EDGE), (bridge + EDGE, b + EDGE)])
    }
}
