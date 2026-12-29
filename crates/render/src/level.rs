//! The floor's own shape: walls, paving, ceilings and water as one buffer of instances, and the small tile map that shadows
//! are read from.

use crate::masonry::RAW;
use crate::fields::Face;
use crate::pages::{BOX, Cell, PAGED};
use bytemuck::{Pod, Zeroable};
use gem_core::form::{Form, Nick, UNIT};
use gem_core::heights::{RISER, Steps};
use gem_core::paving::TILE;
use gem_core::sod::LUMPS;
use gem_core::land::{BORE_GRID, SKY, Soil};
use gem_matter::{GRAIN, Stuff};
use gem_core::looks::built_of;
use gem_core::map::{DOOR_H, DoorKind, Floor, ROUND, Thing, ThingKind, Tile};
use gem_core::places::Which;

/// One rectangle for `level.wgsl`, `land.wgsl` and `rock.wgsl`. `pos[3]` is the height of the ground its wall stands on.
///
/// Who has which bits, so that no two mean different things by one. Ask team skin11 before you take a new one.
/// * `meta[0]`: the kind in `& 15`; 16 its foot stands in water; 32 its layer chars, by the bank; 64 so does its second layer; 128 it is on the page of `pages`, and `pos[3]` says where.
/// * `meta[1]`, wild slabs apart: the layer in `& 15`: the looks, and `CEILINGS` more for ceilings. In `>> 4` the layer it runs into at a border, to be looked at only where `ends` is not nought.
/// * `meta[2]`: which neighbours stand higher.
/// * `meta[3]`: 0 for most. Of ceilings, 1..=96 how much is asked of the roof, for the lens, and 120 where it is broken. 126 a raw face, where a block is out of a wall (`masonry`), its former faces in the high bits of `meta[1]`, 127 loose earth underfoot. Over 127 it is drawn by `fs_land` (`program`). 253 rock of
///   a cave, drawn by `fs_cave`. 123 on a ceiling, a wall or a heap is ground of a room (`GROUND`), drawn by `fs_dug`, and its `ends` are no border. 128..=238 is wild ground, and `meta[1]` and the rest of
///   this byte say which soils meet there: there are 7, so it gets no higher. 239..=252 are free.
/// * With water, `pos[3]` is the bed's height and `meta[1]` of a built basin is one more than its bed's stuff.
/// * `pos[3]` of open country underfoot (kind 0, wild): how rich the soil is, 0 to 1 (soil18, not in yet). Of a wall of the yard: the yard's own level (soil18, not in yet).
/// * `lift`: how much higher each corner is, in 512ths, first the two with the smaller y (on a wall: its top), of each two first the one further west (on a wall: north or west). An odd one is of a corner that may slip.
/// * Locations of an instance: 0 `pos`, 1 `size`, 2 `meta`, 3 `lift`, 4 and 5 `lean`, 6 and 7 `nudge`, 8 `ends`. Between the stages: 0 `at`,
///   1 `uv`, 2 `meta`, 3 `size`, 4 `base`, 5 `lean`, 6 `real`, 7 `ends`.
/// * `lean` of a built wall, which has no slope: how far a band's top lies below the wall's top (east), and its foot above the wall's foot
///   (south), for the dark in the corners.
/// * `nudge`: how far each corner is moved east and south, in 254ths of a tile, for what is not square (`Form`).
#[derive(Clone, Copy, Pod, Zeroable, Default)]
#[repr(C)]
pub struct Slab { pub(crate) pos: [f32; 4], pub(crate) size: [f32; 2], /// Kind, layer, what is beside it, and whether it was inside until somebody broke it.
    pub(crate) meta: [u8; 4], pub(crate) lift: [i16; 4], pub(crate) lean: [[i8; 4]; 2], pub(crate) nudge: [[i8; 2]; 4], /// How far it is from the first of its two layers to the second at each corner of its tile, west before east and north before south, also where it is only a part of one.
    pub(crate) ends: [u8; 4] }
/// Both layers of a face in the one byte, the first in the low half. Open country packs that byte in its own way.
pub(crate) fn both(two: (gem_core::map::Biome, gem_core::map::Biome), from: u8) -> u8 { (from + two.0 as u8) | (from + two.1 as u8) << 4 }

/// Which program draws a slab: what somebody built, below as above, open country and its water, rock nobody cut, or ribs and bosses of stone, carved out of boxes. They are sent and drawn in this order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Program { Built, Land, Cave, /// The ground over a room: see `beds`.
    Dug, /// Ribs and bosses.
    Box }
impl Program { pub const ALL: [Program; 5] = [Program::Built, Program::Land, Program::Cave, Program::Dug, Program::Box]; }
impl Slab {
    /// Whether any of it can lie on these tiles. Which way it runs is not asked.
    pub fn within(&self, [x0, y0, x1, y1]: [i32; 4]) -> bool {
        let long = self.size[0].max(self.size[1]) + 1.;
        self.pos[0] + long >= x0 as f32 && self.pos[0] - 1. <= x1 as f32 && self.pos[1] + long >= y0 as f32 && self.pos[1] - 1. <= y1 as f32
    }
    pub fn program(&self) -> Program { match self.meta[3] { crate::caves::CAVE => Program::Cave, GROUND => Program::Dug, 128.. => Program::Land, _ if self.meta[0] & PAGED != 0 && crate::pages::boxed(self.pos[3]) => Program::Box, _ => Program::Built } }
}

/// Marks a slab as one of the country past the edge: `meta[1]` says of what it is, and from `<< 4` on how light.
const AFAR: u8 = 240;
fn afar(c: &gem_core::afar::Face) -> Slab {
    let lean = c.falls.map(|v| [(v / 1.5 * 127.) as i8; 4]);
    Slab { pos: [c.at[0], c.at[1], c.at[2], c.at[2]], size: c.size, meta: [if c.side == 4 { FLOOR } else { WALL + c.side }, c.is as u8 | c.tone << 4, 0, AFAR], lean, ..Default::default() }
}
/// How much of the floor one sees at the edge of a place that has no ground.
const RIM: f32 = 0.8;
const FINE: f32 = 256.;
/// How far one face reaches over another that has no corner where it ends: twice what rounding can take away again.
const HAIR: f32 = 1. / FINE;
/// How steep the cones are that hold the land (`cones`).
const CONE: f32 = 0.5;
/// Heights that slopes are drawn between lie on 256ths, so that one corner is one point for whoever draws to it.
pub(crate) fn snap(h: f32) -> f32 { (h * FINE).round() / FINE }
pub(crate) fn lifts(from: f32, to: [f32; 4]) -> [i16; 4] { to.map(|h| ((h - from) * FINE).round().clamp(-32000., 32000.) as i16) }
/// Which way the ground faces at each corner of a tile, from the corners on both sides.
pub(crate) fn leans(f: &Floor, x: i32, y: i32) -> [[i8; 4]; 2] {
    let own = f.corners(x, y);
    let at = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
    // Over an edge the ground is another one, and has no say in how this lies.
    let near = |k: usize, a: i32, b: i32| { let h = f.corner(a, b); if (h - own[k]).abs() < 0.8 { h } else { own[k] } };
    let byte = |v: f32| (v / 1.5 * 127.).round().clamp(-127., 127.) as i8;
    let fall = |dx: i32, dy: i32| std::array::from_fn(|k| byte((near(k, at[k].0 - dx, at[k].1 - dy) - near(k, at[k].0 + dx, at[k].1 + dy)) / 2.));
    [fall(1, 0), fall(0, 1)]
}
/// Whether the corner north-west of a tile is one of wild rock, with nothing built at it: a hollow in rock has a roof of that too.
pub(crate) fn slips(f: &Floor, x: i32, y: i32) -> bool {
    let at = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)];
    at.iter().all(|&(a, b)| a >= 0 && b >= 0 && a < f.w && b < f.h && { let i = (b * f.w + a) as usize; f.tiles[i] != Tile::Void && f.soil.get(i).is_some_and(|s| *s != Soil::Built) && (!f.tiles[i].open() || f.ceil[i] >= SKY || f.soil[i] == Soil::Rock) })
        // Rock ends where it is solid beside what is open, and where it hangs over with sky before it.
        && { let i = |t: &(i32, i32)| (t.1 * f.w + t.0) as usize; at.iter().any(|t| !f.tiles[i(t)].open()) || at.iter().any(|t| f.ceil[i(t)] < SKY) && at.iter().any(|t| f.ceil[i(t)] >= SKY) }
}
/// The top of what is solid, or of what grew over a roof, at its corners. Rock runs from tile to tile and is worn down where it ends;
/// what somebody built is as level as they left it.
fn crown(f: &Floor, x: i32, y: i32) -> [f32; 4] {
    let i = (y * f.w + x) as usize;
    let grown = |i: usize| (f.soil[i] != Soil::Built).then(|| if !f.tiles[i].open() { f.ceil[i] } else if f.ceil[i] < SKY { f.over[i] } else { f32::MIN }).filter(|h| f.tiles[i] != Tile::Void || *h > 0.);
    let Some(own) = grown(i) else { return [snap(if f.tiles[i].open() { f.over[i] } else { f.cap_base(x, y).unwrap_or(f.ceil[i]) }); 4] };
    [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(a, b)| {
        let (mut sum, mut n, mut low, mut lip) = (0., 0., f32::MAX, false);
        for (a, b) in [(a - 1, b - 1), (a, b - 1), (a - 1, b), (a, b)] {
            if a < 0 || b < 0 || a >= f.w || b >= f.h { continue; }
            let i = (b * f.w + a) as usize;
            lip |= f.is_land() && gem_core::country::on_shelf(a, b);
            match grown(i) { Some(h) if h > f32::MIN => (sum, n) = (sum + h, n + 1.), Some(_) => low = low.min(f.ground[i]), None => {} }
        }
        let h = if n > 0. { sum / n } else { own };
        snap(if low < h && !lip { h - ((h - low) * 0.35).min(1.1) } else { h })
    })
}
/// Which way a tile faces that is a face of its own.
fn facet(c: [f32; 4]) -> [[i8; 4]; 2] {
    let byte = |v: f32| (v / 1.5 * 127.).round().clamp(-127., 127.) as i8;
    [[byte((c[0] + c[2] - c[1] - c[3]) / 2.); 4], [byte((c[0] + c[1] - c[2] - c[3]) / 2.); 4]]
}
/// The face between two tiles whose corners do not meet, seen from the first, on its side `k`: from where to where, and its lifts. It
/// goes no higher than the first one's roof.
pub(crate) fn riser(own: [f32; 4], next: [f32; 4], k: usize, roof: f32) -> Option<(f32, f32, [i16; 4])> {
    let (low, high) = (EDGES[k].0.map(|c| own[c]), EDGES[k].1.map(|c| next[c].min(roof)));
    let high = [high[0].max(low[0]), high[1].max(low[1])];
    if high[0] < low[0] + 0.005 && high[1] < low[1] + 0.005 { return None; }
    let (from, to) = (low[0].min(low[1]), high[0].max(high[1]));
    let (a, b) = (lifts(to, [high[0], high[1], 0., 0.]), lifts(from, [low[0], low[1], 0., 0.]));
    Some((from, to, [a[0], a[1], b[0], b[1]]))
}
/// The corner of the grid at one of the four corners of a tile.
fn spot(x: i32, y: i32, c: usize) -> (i32, i32) { (x + (c & 1) as i32, y + (c >> 1) as i32) }
/// A face on side `k` of a tile, from `low` to `high` at each of its ends, cut wherever one of its two corners bends. `meta`: of
/// what sort it is. `turns`: how far it has turned into the second of its layers at each of its ends.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bent(form: &Form, slabs: &mut Vec<Slab>, (x, y): (i32, i32), k: usize, low: [f32; 2], high: [f32; 2], base: f32, meta: [u8; 4], turns: [u8; 2]) {
    if high[0] <= low[0] && high[1] <= low[1] { return; }
    let ends = EDGES[k].0.map(|c| spot(x, y, c));
    let (corners, knots) = (ends.map(|(a, b)| form.corner(a, b)), ends.map(|(a, b)| form.knots(a, b)));
    let (foot, head) = (corners.iter().any(|c| c.foot != c.belly), corners.iter().any(|c| c.belly != c.head));
    let nicks = ends.map(|(a, b)| form.nick(a, b));
    // The faces to either side of a knocked edge are cut alike.
    let belly = foot || head || nicks.iter().any(|n| n.is_some());
    // The bends at each end, from the foot up. Those of one tag are the two ends of one cut.
    let ways = [0, 1].map(|n| {
        let mut way: Vec<(f32, u32)> = [foot, belly, head].into_iter().enumerate().filter(|b| b.1).map(|(j, _)| (knots[n][j], j as u32)).chain(form.more(ends[n].0, ends[n].1).iter().map(|b| (b.z, b.tag))).filter(|b| b.0 > low[n] && b.0 < high[n]).collect();
        way.sort_by(|a, b| a.0.total_cmp(&b.0));
        way
    });
    let bite = form.bite(x, y, k).filter(|_| meta[2] & 12 == 12);
    let along = k % 2; // 0: the face runs south, 1: it runs east
    let into = if k < 2 { -1. } else { 1. };
    let deep = bite.map_or(0, |b| {
        let most = ends.iter().flat_map(|e| ways.iter().flatten().map(|w| w.0).chain(high).map(|z| form.offset(e.0, e.1, z)[along] as i32 * into as i32)).max().unwrap_or(0);
        ((b.back * UNIT).round() as i32).min(127 - most)
    });
    // A fallen cornice can continue along the next tile without an end between them.
    let beside = [-1, 1].map(|s| if along == 0 { (x, y + s) } else { (x + s, y) });
    let back = |n: [i8; 2]| { let mut n = n; n[along] = (n[along] as i32 + deep * into as i32) as i8; n };
    let at = [x as f32 + (k == 2) as u8 as f32, y as f32 + (k == 3) as u8 as f32];
    let far = |v: f32| (v / 6. * 127.).round().clamp(-127., 127.) as i8;
    let put = |n: usize, z: f32| form.offset(ends[n].0, ends[n].1, z);
    // What closes a bite above or below. It has no breadth of its own: what it has, its corners are moved by.
    let shelf = |slabs: &mut Vec<Slab>, z: [f32; 2], up: bool| {
        let (a, b) = (put(0, z[0]), put(1, z[1]));
        let [t, u] = turns;
        let (nudge, high, size, ends) = if along == 0 { ([a, back(a), b, back(b)], [z[0], z[0], z[1], z[1]], [0., 1.], [t, t, u, u]) } else { ([a, b, back(a), back(b)], [z[0], z[1], z[0], z[1]], [1., 0.], [t, u, t, u]) };
        slabs.push(Slab { pos: [at[0], at[1], z[0], z[0]], size, meta: [if up { FLOOR } else { CEILING }, meta[1] + if up { 0 } else { CEILINGS * 17 }, 0, if bite.is_some_and(|b| b.raw) { RAW } else { 0 }], ends, lift: lifts(z[0], high), nudge, ..Default::default() });
    };
    let (mut now, mut next, mut inside) = (low, [0, 0], false);
    loop {
        let [a, b] = [0, 1].map(|n| ways[n].get(next[n]).copied());
        let alone = |n: usize, tag: u32| !ways[1 - n][next[1 - n]..].iter().any(|b| b.1 == tag);
        // Both ends go up together where they bend together, and else the lower one goes first.
        let (go, tag) = match (a, b) {
            (None, None) => ([true; 2], None),
            (Some(a), Some(b)) if a.1 == b.1 => ([true; 2], Some(a.1)),
            (Some(a), Some(b)) => if alone(0, a.1) && (!alone(1, b.1) || a.0 <= b.0) || !alone(1, b.1) { ([true, false], None) } else { ([false, true], None) },
            (a, _) => ([a.is_some(), a.is_none()], None),
        };
        let done = a.is_none() && b.is_none();
        let (lo, hi) = (now, [0, 1].map(|n| if done { high[n].max(now[n]) } else if go[n] { ways[n][next[n]].0 } else { now[n] }));
        if hi[0] > lo[0] || hi[1] > lo[1] {
            let (from, to) = (lo[0].min(lo[1]), hi[0].max(hi[1]));
            let (t, u) = (lifts(to, [hi[0], hi[1], 0., 0.]), lifts(from, [lo[0], lo[1], 0., 0.]));
            // How far it is from there to the top and the foot of the whole.
            let tall = to - from;
            // Zero names the outside edge, even where the next band is thinner than one shade step.
            let edge = |v: f32| far(v).max((v > 0.) as i8);
            let over = [edge(high[0] - hi[0]), edge(high[1] - hi[1]), far(high[0] - lo[0] - tall), far(high[1] - lo[1] - tall)];
            let under = [far(hi[0] - low[0] - tall), far(hi[1] - low[1] - tall), edge(lo[0] - low[0]), edge(lo[1] - low[1])];
            let mut s = Slab { pos: [at[0], at[1], from, base], size: [1., to - from], meta, lift: [t[0], t[1], u[0], u[1]], lean: [over, under], nudge: [put(0, hi[0]), put(1, hi[1]), put(0, lo[0]), put(1, lo[1])], ends: [turns[0], turns[1], turns[0], turns[1]] };
            if let (true, Some(own)) = (inside, bite) {
                s.pos[along] += deep as f32 * into / UNIT;
                let open = [0, 1].map(|n| own.raw && form.bite(beside[n].0, beside[n].1, k).is_some_and(|b| b.raw && b.tag == own.tag));
                if own.raw { s.meta[3] = RAW; }
                for n in 0..2 {
                    if hi[n] <= lo[n] || open[n] { continue; }
                    let (a, b) = (put(n, hi[n]), put(n, lo[n]));
                    // Across the face, and looking along it.
                    let side = if along == 0 { 1 } else { 0 } + if (n == 0) == (deep > 0) { 0 } else { 2 };
                    slabs.push(Slab { pos: [ends[n].0 as f32, ends[n].1 as f32, lo[n], base], size: [0., hi[n] - lo[n]], meta: [WALL + side, meta[1], 0, if own.raw { RAW } else { 0 }], nudge: [a, back(a), b, back(b)], ends: [turns[n]; 4], ..Default::default() });
                }
            }
            if inside { slabs.push(s); } else { nicked(slabs, s, k, ends, nicks, lo, hi, [hi[0] < high[0] || hi[1] < high[1], lo[0] > low[0] || lo[1] > low[1]]); }
        }
        if done {
            // What is gone up to the roof leaves a strip that the roof does not reach.
            if inside && deep > 0 { shelf(slabs, hi, false); }
            break;
        }
        now = hi;
        for n in 0..2 { next[n] += go[n] as usize; }
        if let (Some(b), Some(tag)) = (bite, tag) && deep != 0 && (tag == b.tag || inside && tag == b.tag + 1) {
            inside = !inside;
            shelf(slabs, now, inside == (deep > 0));
        }
    }
}
/// A face as it is, but for what is knocked off the edges at its ends: there it stops short, and a piece no wider than that turns
/// inwards to where the other face's piece comes to meet it. `lo` and `hi`: from where to where it goes at each end. `on`: whether the
/// wall goes on above it and below it. Where a nick ends there it reaches a hair over the next face, whose edge has no corner where this one stops.
#[allow(clippy::too_many_arguments)]
fn nicked(slabs: &mut Vec<Slab>, whole: Slab, k: usize, ends: [(i32, i32); 2], nicks: [Option<Nick>; 2], lo: [f32; 2], hi: [f32; 2], on: [bool; 2]) {
    let along = k % 2;
    // One that only touches the end of a nick with its point is whole.
    let nicks = [0, 1].map(|n| nicks[n].filter(|c| lo[n] >= c.from && hi[n] <= c.to && (hi[n] > lo[n] || lo[n] > c.from && hi[n] < c.to)));
    let [a, b] = [0, 1].map(|n| nicks[n].map_or(0., |c| c.wide()));
    let between = |t: f32, v: [f32; 2]| v[0] + (v[1] - v[0]) * t;
    let nudge = |t: f32, top: usize| [0, 1].map(|j| between(t, [whole.nudge[top][j] as f32, whole.nudge[top + 1][j] as f32]).round() as i8);
    let done = |z: [f32; 2], of: fn(&Nick) -> f32| [0, 1].iter().any(|&n| nicks[n].is_some_and(|c| of(&c) == z[n]));
    let (over, under) = (on[0] && done(hi, |c| c.to), on[1] && done(lo, |c| c.from));
    let (head, foot) = (hi.map(|z| if over { z + HAIR } else { z }), lo.map(|z| if under { z - HAIR } else { z }));
    // The part of it from `t[0]` to `t[1]`, as shares of a tile.
    let part = |t: [f32; 2], way: [[i8; 2]; 4]| {
        let (up, down) = (t.map(|t| between(t, head)), t.map(|t| between(t, foot)));
        let (from, to) = (snap(down[0].min(down[1])), snap(up[0].max(up[1])));
        let (u, d) = (lifts(to, [up[0], up[1], 0., 0.]), lifts(from, [down[0], down[1], 0., 0.]));
        // As far from the top and the foot of the wall as before, though it may be less high.
        let less = (whole.size[1] - (to - from)) / 6. * 127.;
        let lean = [0, 1].map(|e| [0, 1, 2, 3].map(|c| { let v = whole.lean[e]; let top = c & 2; (between(t[c & 1], [v[top] as f32, v[top + 1] as f32]) + if (top == 0) == (e == 0) { 0. } else { less }).round().clamp(-127., 127.) as i8 }));
        let mut s = Slab { size: [t[1] - t[0], to - from], lift: [u[0], u[1], d[0], d[1]], lean, nudge: way, ..whole };
        s.pos[1 - along] += t[0];
        s.pos[2] = from;
        s
    };
    if a + b == 0. { slabs.push(whole); return; }
    slabs.push(part([a, 1. - b], [nudge(a, 0), nudge(1. - b, 0), nudge(a, 2), nudge(1. - b, 2)]));
    for n in 0..2 {
        let Some(c) = nicks[n] else { continue };
        let mut inwards = [0; 2];
        inwards[along] = if k < 2 { -c.deep } else { c.deep };
        inwards[1 - along] = if n == 0 { c.deep } else { -c.deep };
        let bottom = |o: [i8; 2]| [o[0] + inwards[0], o[1] + inwards[1]];
        let (t, at) = if n == 0 { ([0., a], a) } else { ([1. - b, 1.], 1. - b) };
        let ways = [0, 2].map(|top| { let (edge, deep) = (nudge(at, top), bottom(whole.nudge[top + n])); if n == 0 { [deep, edge] } else { [edge, deep] } });
        slabs.push(part(t, [ways[0][0], ways[0][1], ways[1][0], ways[1][1]]));
        // What closes it above and below: from the edge as it was to where the face stops, and in. It stays where it is: from round the
        // corner it is seen from behind, and there nothing would hide that hair.
        for (top, z, is) in [(2, lo, lo[n] == c.from), (0, hi, hi[n] == c.to)] {
            if !is { continue; }
            let mut stop = nudge(at, top);
            stop[1 - along] = (stop[1 - along] as f32 + (at - n as f32) * UNIT).round() as i8;
            let (edge, deep) = (whole.nudge[top + n], bottom(whole.nudge[top + n]));
            slabs.push(Slab { pos: [ends[n].0 as f32, ends[n].1 as f32, z[n], z[n]], size: [0.; 2], meta: [if top == 2 { FLOOR } else { CEILING }, whole.meta[1] + if top == 2 { 0 } else { CEILINGS * 17 }, 0, 0], ends: [whole.ends[n]; 4], lift: lifts(z[n], [z[n], between(at, z), z[n], z[n]]), nudge: [edge, stop, deep, deep], ..Default::default() });
        }
    }
}
/// On each side of a tile (west, north, east, south): its own corners there, and those of the next that meet them.
pub(crate) const EDGES: [([usize; 2], [usize; 2]); 4] = [([0, 2], [1, 3]), ([0, 1], [2, 3]), ([1, 3], [0, 2]), ([2, 3], [0, 1])];

/// Side of the tile map texture; every floor fits.
pub const MAP: usize = 128;
/// How far water lies below the ground around it.
pub use gem_core::land::SUNK;

pub(crate) const FLOOR: u8 = 0;
pub(crate) const CEILING: u8 = 1;
pub(crate) const WALL: u8 = 2; // + 0 facing east, 1 south, 2 west, 3 north
pub(crate) const WATER: u8 = 6;
/// With the kind in `meta[0]`: its layer is of what chars, and so burns to black scales. So far floors have it, walls not yet.
const CHARS: u8 = 32;
pub(crate) fn chars(two: (gem_core::map::Biome, gem_core::map::Biome)) -> u8 { let k = |b| if gem_core::tread::laid(b).0.looks().chars { CHARS } else { 0 }; k(two.0) | k(two.1) << 1 }
/// The array layer ceilings start at.
pub const CEILINGS: u8 = gem_matter::lay::LOOKS as u8;

/// A pier is cut from its support, just like the pieces shed by `pier_falls`.
/// Only indoor roofs have these extensions. There is nothing to hold up under a breach.
fn pier(f: &Floor, t: &Thing) -> Option<(f32, f32, u8)> {
    if f.is_land() { return None; }
    let (from, to) = gem_core::shards::pier(f, t)?;
    if f.beds.open(t.x as i32, t.y as i32) { return None; }
    let stuff = gem_core::groan::mostly(gem_core::props::stance(t)?.0);
    Some((from, to, built_of(stuff) as u8))
}

#[derive(Default)]
pub struct Level {
    key: (Option<Which>, i32, usize, u32, u32), pub slabs: Vec<Slab>, /// What lies past the edge of the land of a seed.
    afar: (Option<u32>, Vec<Slab>),
    /// r: solid, or up to 115 how thick smoke hangs there, g: height of round furniture over its ground / 8, b: height of the opening overhead / 8, a: (the ground + 2) / 8, rounded up,
    /// since sunken floors go below 0. Where heights are written wide: g on solid tiles that they are rough, b whether an open one slopes (128) and
    /// has the sky over it (64) and then the foot of its cone, else its ceiling, a the top of what is there, as `clear_of` in common.wgsl has it.
    pub texels: Vec<[u8; 4]>,
    /// Heights with room, for floors that need it and for all while `tall`, else empty: two rows' halves of `MAP` each, as `high` in common.wgsl reads them.
    pub highs: Vec<[u8; 4]>, /// Whether this floor needs it: see `wide`. And whether all are written so: see `tall`.
    pub deep: bool, tall: bool, /// How high anything on such a floor stands.
    pub top: f32,
    pub biomes: Vec<u8>, pub ground: Vec<f32>, treads: Vec<u8>,
    /// Fine openings, for anything drawn with a height measured from the ground.
    shafts: Vec<(usize, gem_core::links::ShaftPort)>,
    /// Only the excavation columns whose height differs from their tile's bed.
    bore_beds: Vec<(usize, f32)>,
    bore_roof_sources: Vec<(Which, u32, usize, gem_core::lie::Lie)>,
    pub w: i32, pub h: i32, /// The corners of tiles that slope, if any do.
    corners: Vec<[f32; 4]>, /// Worked out once for a floor, and again when a wall comes to lie in blocks: those walls are `square`.
    cracks: Vec<usize>,
    stairs: Vec<crate::stairs::Stair>,
    form: Option<Form>, square: Vec<(i32, i32)>, /// The highest the roof of a cave is drawn over each tile, for light; nothing where there is none.
    lids: Vec<f32>, /// The original coping of walls the player has yet to damage.
    coping: std::collections::BTreeMap<(i32, i32), gem_core::earth::Coping>, /// How much less crooked it is drawn than it is, 0 to 1. For looking at.
    pub less: f32, drawn: f32,
    /// What is to be seen of the roof, by tile: `BROKEN` where it has come down, or how much the Load lens says is asked of it.
    pub over: Vec<u8>,
    /// What is heaped on the floor. Send its slabs when it says so.
    pub heaps: crate::heaps::Heaps,
    /// The stones of floors and roofs that were laid one by one, as the card has them.
    pub pages: crate::pages::Pages,
    flags: Vec<u8>, open: u32, /// How far on the run was when last seen.
    time: f32,
}

/// How far the faces of a solid tile lean back at most, for the light that passes them (`past` in common.wgsl): the low three bits in
/// twentieths of a tile, and a bit for each of west, east, north and south that has a face. Under 128, for over that it is rough.
fn back(form: &Form, f: &Floor, x: i32, y: i32) -> u8 {
    let mut most = 0;
    let mut sides = 0;
    for (k, (a, b, axis, way)) in [(x - 1, y, 0, 1), (x + 1, y, 0, -1), (x, y - 1, 1, 1), (x, y + 1, 1, -1)].into_iter().enumerate() {
        if solid(f, a, b) { continue; }
        sides |= 8 << k;
        let (px, py) = (x + (k == 1) as i32, y + (k == 3) as i32);
        for c in [form.corner(px, py), if axis == 0 { form.corner(px, py + 1) } else { form.corner(px + 1, py) }] { for v in [c.foot, c.belly, c.head] { most = most.max(v[axis] as i32 * way); } }
    }
    if most == 0 { 0 } else { sides | ((most * 20 + 253) / 254).min(7) as u8 }
}

pub fn solid(f: &Floor, x: i32, y: i32) -> bool { f.shut(x, y) }

/// All under 128, which on the card is soil. In `over`: the roof over a tile is down. And the most that a lens may say of one that is not.
pub const BROKEN: u8 = 120;
pub const MOST: u8 = 96;
/// An outdoor heap of loose earth.
pub(crate) const LOOSE_EARTH: u8 = 127;
/// Ground that nobody has moved, and what fell out of it: `ends` has its colour, and in the last which it is and how far it is cracked. See `beds`.
pub(crate) const GROUND: u8 = 123;
/// From 128 on that byte says what soil it is, on the card as well.
const _: () = assert!(MOST < BROKEN && BROKEN < 128);

impl Level {
    /// Whether there is anything on a floor that nobody built, and so a slab for `fs_cave`.
    pub fn dug(f: &Floor) -> bool {
        !f.is_land() && (f.soil.iter().any(|s| *s != Soil::Built) || f.opened.iter().any(|&i| f.excavated(i)))
    }
    /// Whether anything on this one is carved out of a box.
    pub fn has_boxes(&self) -> bool { self.slabs.last().is_some_and(|s| s.program() == Program::Box) }
    pub fn has_cave(&self) -> bool { !self.lids.is_empty() }
    /// Whether a floor has heights that eight bits have no room for: see `highs`.
    pub fn wide(f: &Floor) -> bool { !f.soil.is_empty() || (0..f.tiles.len()).any(|i| f.tiles[i].open() && (f.ground[i] < -2. || f.ceil[i] > 8.)) }
    /// "Same seed" goes from one run into the next on the very same floor. Its clock starts again, and only that tells them
    /// apart: whatever was drawn on the floor or on what stands there was the last run's. Before `build`.
    pub fn at(&mut self, time: f32) {
        if time < self.time { self.key = Default::default(); }
        self.time = time;
    }
    /// Whether the heights of every floor are written wide, for want of what draws the others (`Gpu::low`). Before `build`.
    pub fn tall(&mut self, all: bool) { if self.tall != all { self.tall = all; self.key.3 = !self.key.3; } }
    /// Whether it is this floor that was built the last time.
    pub fn is(&self, f: &Floor) -> bool { self.key.0 == Some(f.which()) }
    /// The slabs are laid once more, and nothing else is: somebody else looks at them from now on.
    pub fn again(&mut self) { self.key.3 = !self.key.3; }
    /// Reuse the list across frames. The lamp belongs to the viewer, discovery to the door.
    pub fn reveal(&mut self, world: Option<&gem_core::World>) {
        self.cracks.clear();
        if let Some(w) = world {
            self.cracks.extend(w.floor.doors.iter().enumerate().filter_map(|(i, d)| w.crack_shows(d).then_some(i)));
        }
    }

    /// Roofs occupy their laid bounds until release. The lens can show the live load on them.
    pub(crate) fn roof_state(&mut self, world: Option<&gem_core::World>, load: bool) {
        self.over.clear();
        let Some(w) = world.filter(|w| load || !w.building.fallen.is_empty()) else { return };
        self.over.resize(w.floor.tiles.len(), 0);
        if load {
            for (i, k) in w.roof_shares(w.player.x, w.player.y) {
                self.over[i] = 1 + (k.clamp(0., 1.) * (MOST - 1) as f32) as u8 / 4 * 4;
            }
        }
        for &i in &w.building.fallen { self.over[i] = BROKEN; }
    }

    /// Rebuilds when the floor under us is another one (first), or a wall has come down (second).
    #[cfg(test)]
    pub fn build(&mut self, f: &Floor) -> (bool, bool) {
        self.build_view(f, None)
    }

    pub(crate) fn build_view(&mut self, f: &Floor, world: Option<&gem_core::World>) -> (bool, bool) {
        // A second route can cut a back stair into a floor that is already awake.
        let changes = f.things.iter().filter_map(|t| {
            if t.kind == ThingKind::Stairs { (!t.gone).then_some((1 << 31) | t.id as u32) }
            else if t.kind == ThingKind::Flag { (!t.gone).then_some((1 << 29) | (t.id as u32) << 2 | t.state.min(2) as u32) }
            else { gem_core::ground::loose(t).map(|l| (t.id as u32) << 1 | l as u32) }
        }).chain(self.cracks.iter().map(|d| (1 << 30) | *d as u32));
        // Replacing a span or a support need not change how many there are.
        let changes = changes.chain(f.decks.iter().filter(|d| d.raft == 0)
            .flat_map(|d| [d.tile, d.stuff as u32, d.top.to_bits(), d.under.to_bits()]))
            .chain(f.things.iter().filter_map(|t| pier(f, t).map(|(from, to, look)|
                [t.x.to_bits(), t.y.to_bits(), from.to_bits(), to.to_bits(), look as u32])).flatten());
        let key = (Some(f.which()), f.w * 1000 + f.h, f.opened.len(),
            self.over.iter().enumerate().fold(changes.fold(self.pages.told(), |a, k| (a ^ k).wrapping_mul(0x0100_0193)), |a, (i, k)| if *k == 0 { a } else { a.wrapping_mul(0x0100_0193) ^ (i as u32) << 8 ^ *k as u32 }), f.walls.rev);
        let sources = || world.into_iter().flat_map(gem_core::World::bore_roof_sources);
        if key == self.key && self.less == self.drawn && sources().eq(self.bore_roof_sources.iter().copied()) { return (false, false); }
        let new = (key.0, key.1) != (self.key.0, self.key.1);
        self.key = key;
        self.bore_roof_sources.clear();
        self.bore_roof_sources.extend(sources());
        let bore_roofs: std::collections::BTreeMap<_, _> = world.into_iter()
            .flat_map(gem_core::World::exposed_bore_roofs).collect();
        // Blocks lie square. So a wall that has lost one, and what meets it, stands upright from then on.
        let mut square: Vec<(i32, i32)> = f.walls.of.iter().filter(|w| crate::masonry::bitten(f, w.x, w.y).is_some()).map(|w| (w.x, w.y)).collect();
        square.extend(self.cracks.iter().flat_map(|d| f.doors[*d].tiles()));
        self.stairs = crate::stairs::Stair::all(f);
        square.extend(self.stairs.iter().map(|s| s.tile));
        if new || self.less != self.drawn || self.form.is_none() || square != self.square {
            self.form = Some(Form::of(f).upright(&square).laid(f, |x, y, k| f.walled(x, y, k)).scaled(1. - self.less));
            (self.drawn, self.square) = (self.less, square);
        }
        (self.w, self.h) = (f.w, f.h);
        self.flags.clear(); // so the tile map follows
        self.texels.clear();
        self.texels.resize(MAP * MAP, [255, 0, 0, 0]);
        self.ground.clone_from(&f.ground);
        self.treads.clone_from(&f.treads);
        self.shafts.clear();
        self.bore_beds.clear();
        self.bore_beds.extend(f.bore_beds().map(|(i, [u, v], z)| (Self::bore_key(i, u as usize, v as usize), z)));
        self.bore_beds.sort_unstable_by_key(|&(key, _)| key);
        self.corners.clear();
        if !f.soil.is_empty() { self.corners.extend((0..f.tiles.len() as i32).map(|i| if f.slopes(i as usize) { f.corners(i % f.w, i / f.w).map(snap) } else { [f.ground[i as usize]; 4] })); }
        // Eight bits have room for so much, and most floors need no more.
        self.deep = Level::wide(f);
        let wide = self.deep || self.tall;
        self.highs.clear();
        self.highs.resize(if wide { 2 * MAP * MAP } else { 0 }, [0; 4]);
        self.top = (0..f.tiles.len()).fold(0f32, |t, i| t.max(if !f.tiles[i].open() { f.ceil[i] } else { f.ground[i].max(f.over.get(i).copied().unwrap_or(0.)) }));
        self.biomes.clear();
        self.biomes.extend((0..f.tiles.len()).map(|i| f.built_at(i) as u8));

        self.pages.follow(f, new);
        self.pages.built += new as u32;
        self.slabs.clear();
        self.lids.clear();
        let roof_top_cuts: std::collections::BTreeMap<_, _> = f.roof_grain_cuts().map(|(i, _)| (i, &[][..])).chain(f.roof_top_cuts()).collect();
        let detached: std::collections::BTreeMap<_, _> = f.support_cuts().collect();
        // A bitten wall is drawn from the remaining blocks on both sides of the world.
        for w in f.walls.of.iter().filter(|w| crate::masonry::bitten(f, w.x, w.y).is_some()) {
            let first = self.slabs.len();
            let biome = if f.is_land() { built_of(w.of) as u8 } else { self.biomes[(w.y * f.w + w.x) as usize] };
            crate::masonry::blocks(f, w, biome, &mut self.slabs);
            for (k, s) in gem_core::building::SIDES.into_iter().enumerate() { self.pages.wall(&mut self.slabs[first..], (w.x + s.0, w.y + s.1), k); }
        }
        if f.is_land() {
            if new { self.coping.clear(); }
            self.build_land(f, &roof_top_cuts, &detached, &bore_roofs); self.lined_slabs(f); self.build_rubble_top(f); self.stone_decks(f); self.finish(f);
            return (new, true);
        }
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        // Where the ground, or the water, can be seen to be.
        let ground = |x: i32, y: i32| snap(f.ground[id(x, y)] - if f.tiles[id(x, y)] == Tile::Water { SUNK } else { 0. });
        let lie = |x: i32, y: i32| if f.slopes(id(x, y)) { self.corners[id(x, y)] } else { [ground(x, y); 4] };
        // Over a roof that is gone the ground draws itself, from where that was: see `beds`.
        let gone = |x: i32, y: i32| f.beds.open(x, y);
        let over = |x: i32, y: i32| self.over.get(id(x, y)).copied().unwrap_or(0);
        let unroofed = |x: i32, y: i32| over(x, y) == BROKEN || f.roof_hole(id(x, y)) || gone(x, y);
        let ceil = |x: i32, y: i32| match f.beds.built(x, y) { Some(z) if gone(x, y) => z as f32 / gem_core::beds::TILE as f32, _ => f.ceil[id(x, y)] };
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        // Walls that are not whole any more draw themselves.
        let bitten = |x: i32, y: i32| crate::masonry::bitten(f, x, y).is_some();
        let form = self.form.as_ref().unwrap();
        let caves = crate::caves::Caves::of(f, form, &gone);
        if Self::dug(f) { self.lids.extend((0..f.tiles.len()).map(|i| {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            if caves.has(x, y) { caves.top(x, y) }
            else { f.ceil[i] }
        })); }
        for y in 0..f.h { for x in 0..f.w {
            if solid(f, x, y) { continue; }
            let i = id(x, y);
            let missing = detached.get(&i).copied();
            let bore_roof = bore_roofs.get(&i);
            let port = f.shaft_port(i, false);
            if let Some(port) = port { self.shafts.push((i, port)); }
            if caves.has(x, y) {
                if missing.is_some() { crate::masonry::roof_cap(f, (x, y), None, missing, &mut self.slabs); }
                caves.build(x, y, self.biomes[i], &self.stairs, &self.cracks, &lie, &ceil, bore_roof, &mut self.slabs, &mut self.pages);
                continue;
            }
            let (fx, fy, g, c) = (x as f32, y as f32, ground(x, y), ceil(x, y));
            let (two, mix) = f.border(id(x, y));
            let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
            let wet = f.tiles[id(x, y)] == Tile::Water;
            let low = mask(&|a, b| solid(f, a, b) || ground(a, b) > g + 0.01);
            let round = [0, 1, 2, 3].map(|c| { let (a, b) = spot(x, y, c); form.corner(a, b) });
            let roof = [snap(c); 4];
            let steps = f.steps_in(id(x, y));
            let deep = f.bottomless(id(x, y));
            let excavated = f.excavated(id(x, y));
            if deep || f.floor_hole(id(x, y)) {} else if excavated || port.is_some() || bore_roof.is_some() {
                crate::caves::bore_floor(f, (x, y), f.bed(id(x, y)), bore_roof, &mut self.slabs, &mut self.pages);
            } else if let Some(s) = steps { Self::flight(&mut self.slabs, s, (fx, fy), g, two, mix); }
            else if wet {
                let bed = f.bed(id(x, y));
                let stuff = f.rock_at(fx + 0.5, fy + 0.5, bed) as u8 + 1;
                let bank = mask(&|a, b| solid(f, a, b) || f.tiles[id(a, b)] != Tile::Water);
                self.slabs.push(Slab { pos: [fx, fy, g, bed], size: [1., 1.], meta: [WATER, stuff, bank, 0], nudge: round.map(|c| c.foot), ..Default::default() });
            } else {
                let page = self.pages.at(false, x, y);
                self.slabs.push(Slab { pos: [fx, fy, g, page.map_or(g, Cell::code)], size: [1., 1.], meta: [FLOOR | chars(two) | if page.is_some() { PAGED } else { 0 }, both(two, 0), low, 0], ends: mix, nudge: round.map(|c| c.foot), ..if f.slopes(id(x, y)) { Slab { lift: lifts(g, lie(x, y)), lean: leans(f, x, y), ..Default::default() } } else { Default::default() } });
            }
            let cut_cap = roof_top_cuts.get(&i).copied().filter(|_| !gone(x, y) && !f.roof_hole(i));
            if cut_cap.is_some() || missing.is_some() {
                crate::masonry::roof_cap(f, (x, y), cut_cap, missing, &mut self.slabs);
            }
            if cut_cap.is_some() {
                // The exact pieces already draw the surviving cap.
            } else if let Some(port) = f.shaft_port(id(x, y), true) {
                crate::caves::bore_roof(f, (x, y), snap(c), port, &mut self.slabs, &mut self.pages);
            } else if !bitten(x, y) && !gone(x, y) && !f.roof_hole(id(x, y)) { let page = self.pages.at(true, x, y).filter(|_| over(x, y) != BROKEN); self.slabs.push(Slab { pos: [fx, fy, snap(c), page.map_or(0., Cell::code)], size: [1., 1.], meta: [CEILING | if page.is_some() { PAGED } else { 0 }, both(two, CEILINGS), mask(&|a, b| solid(f, a, b) || ceil(a, b) < c - 0.01), over(x, y)], ends: mix, nudge: [0, 1, 2, 3].map(|c| { let (a, b) = spot(x, y, c); form.offset(a, b, roof[c]) }), ..Default::default() }); }
            // Where it is known which beams there were, those are drawn as they are.
            // The faces of whatever stands around, seen from here: whole walls, risers, and the drop of a lower ceiling.
            for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
                let (a, b) = (x + dx, y + dy);
                // Along the wall, the same above as below.
                let turns = EDGES[k].0.map(|c| mix[c]);
                let across = [turns[0], turns[1], turns[0], turns[1]];
                let first = self.slabs.len();
                if crate::cracks::covers(f, &self.cracks, a, b, k) { continue; }
                // Keep the passage open even when there are shallower steps in the room before it.
                if self.stairs.iter().any(|s| s.tile == (a, b) && s.kind == k) {
                    let high = EDGES[k].0.map(|c| roof[c]);
                    bent(form, &mut self.slabs, (x, y), k, [g + crate::stairs::HIGH; 2], high, g, [WALL + k as u8, both(two, 0), 4, 0], turns);
                    continue;
                }
                let beside = if solid(f, a, b) { None } else { f.steps_in(id(a, b)) };
                if steps.is_some() || beside.is_some() {
                    // Along a flight the ground is as high as each step is, and so is the wall beside it. All of it stands true: `Form` sees to that.
                    let n = steps.map_or(0, |s| s.n).max(beside.map_or(0, |s| s.n));
                    for k2 in 0..n {
                        let along = (k2 as f32 + 0.5) / n as f32;
                        let rim = |out: bool| { let e = if (dx + dy > 0) != out { 0.999 } else { 0. }; if dx != 0 { (e, along) } else { (along, e) } };
                        let (u, v) = rim(false);
                        let from = gem_core::heights::rises(g, steps, u, v);
                        let to = if solid(f, a, b) { if bitten(a, b) { continue; } c } else { let (u, v) = rim(true); gem_core::heights::rises(ground(a, b), beside, u, v).min(c) };
                        if to <= from + 0.005 { continue; }
                        let (sx, sy) = (dy.abs() as f32, dx.abs() as f32);
                        let off = k2 as f32 / n as f32;
                        self.slabs.push(Slab { pos: [fx + (dx > 0) as u8 as f32 + sx * off, fy + (dy > 0) as u8 as f32 + sy * off, from, from], size: [1. / n as f32, to - from], meta: [WALL + k as u8, both(two, 0), if solid(f, a, b) { 12 } else { 8 }, 0], ends: across, ..Default::default() });
                    }
                    if solid(f, a, b) { self.pages.wall(&mut self.slabs[first..], (x, y), k); }
                    if !gone(x, y) && !solid(f, a, b) && ceil(a, b) < c { self.slabs.push(Slab { pos: [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32, ceil(a, b).max(g), g], size: [1., c - ceil(a, b).max(g)], meta: [WALL + k as u8, both(two, 0), 4, 0], ends: across, ..Default::default() }); }
                    continue;
                }
                let (own, ends, base) = (lie(x, y), EDGES[k].0, f.ground[id(x, y)]);
                let (low, high) = (ends.map(|c| own[c]), ends.map(|c| roof[c]));
                // Surveyed openings draw the roof edge with the strata above it.
                let mut laid_edge = gone(x, y);
                if !laid_edge && !solid(f, a, b) && !bitten(a, b) && !bitten(x, y) && f.ceil[id(x, y)] > f.ceil[id(a, b)] && unroofed(x, y) && !unroofed(a, b) {
                    let pieces = f.roof_pieces(a, b);
                    Self::roof_edge(&mut self.slabs, &pieces, (a, b), (k + 2) % 4, f.ceil[id(a, b)], f.ceil[id(x, y)]);
                    laid_edge = !pieces.is_empty() || f.laid(a, b, true).is_some();
                }
                let mut face = |low: [f32; 2], high: [f32; 2], by: u8| bent(form, &mut self.slabs, (x, y), k, low, high, base, [WALL + k as u8, both(two, 0), by, if deep && by == 8 { RAW } else { 0 }], turns);
                if bitten(x, y) || bitten(a, b) {
                    if !solid(f, a, b) { let next = lie(a, b); face(low, [0, 1].map(|n| next[EDGES[k].1[n]].min(high[n])), 8); }
                } else if solid(f, a, b) {
                    // Along the wall: are the next tiles over walls that turn a corner here?
                    let (sx, sy) = (dy.abs(), dx.abs());
                    let by = solid(f, x - sx, y - sy) as u8 | (solid(f, x + sx, y + sy) as u8) << 1 | 4 | 8;
                    // A wall starts at its foundation. Excavation under it exposes the country rock,
                    // so extending the masonry finish down to the excavated bed would invent masonry.
                    let rock_top = (excavated && f.inside(a, b)).then(|| {
                        let foundation = f.built_in(a, b).map_or(f.ground[id(a, b)], |(bottom, _)| bottom);
                        high.map(|top| top.min(foundation))
                    });
                    let foot = rock_top.map_or(low, |rock| std::array::from_fn(|n| low[n].max(rock[n])));
                    face(foot, high, by);
                    self.pages.wall(&mut self.slabs[first..], (x, y), k);
                    if let Some(top) = rock_top {
                        crate::caves::bore_side((x, y), (a, b), k, f.bed(id(x, y)), top, &mut self.slabs, &mut self.pages);
                    }
                } else {
                    let next = lie(a, b);
                    let up = EDGES[k].1.map(|c| next[c]);
                    // Where there is nothing below, one sees how thick the floor was, and then the dark.
                    let up = [0, 1].map(|n| up[n].min(high[n]));
                    if !excavated { face(if deep { [0, 1].map(|n| low[n].max(up[n] - RIM)) } else { low }, up, 8); }
                    if !laid_edge { face(low.map(|l| snap(ceil(a, b)).max(l)), high, 4); }
                    if f.walls.plots.get(id(a, b)).is_some_and(|p| p.is == gem_core::bond::Is::Under) { self.pages.wall(&mut self.slabs[first..], (x, y), k); }
                    if excavated && !f.floor_hole(id(a, b)) {
                        crate::caves::bore_side((x, y), (a, b), k, f.bed(id(x, y)), up, &mut self.slabs, &mut self.pages);
                    }
                }
            }
        } }
        self.pages.fields.turns();
        self.beams(f, &roof_top_cuts, &detached);
        self.lined_slabs(f);
        self.stone_decks(f);
        // What the roof stands on its pillars with.
        for t in &f.things { if let Some((from, to, biome)) = pier(f, t) {
            const HALF: f32 = 0.25;
            let g = f.ground_at(t.x, t.y);
            for (k, (dx, dy)) in [(HALF, -HALF), (-HALF, HALF), (-HALF, -HALF), (-HALF, -HALF)].into_iter().enumerate() {
                self.slabs.push(Slab { pos: [t.x + dx, t.y + dy, g + from, g], size: [HALF * 2., to - from], meta: [WALL + k as u8, biome, 4, 0], ..Default::default() });
            }
        } }
        self.finish(f);
        (new, true)
    }

    /// Cut ends of the slabs that still stand at the edge of a hole.
    pub(crate) fn roof_edge(slabs: &mut Vec<Slab>, pieces: &[gem_core::pieces::Piece], (x, y): (i32, i32), side: usize, roof: f32, open: f32) {
        let outward = side >= 2;
        let axis = side % 2;
        let along = 1 - axis;
        let mut at = [x as f32, y as f32];
        let first = at[along];
        at[axis] += outward as u8 as f32;
        let edge = at[axis];
        let close = GRAIN / 4.;
        for p in pieces.iter().filter(|p| p.to[2] > roof + close && if outward {
            p.from[axis] < edge - close && p.to[axis] >= edge - close
        } else {
            p.from[axis] <= edge + close && p.to[axis] > edge + close
        }) {
            let from = p.from[along].max(first);
            let to = p.to[along].min(first + 1.);
            let low = p.from[2].max(roof);
            let high = p.to[2].min(open);
            if to - from < close || high - low < close { continue; }
            at[along] = from;
            slabs.push(Slab { pos: [at[0], at[1], low, roof], size: [to - from, high - low],
                meta: [WALL + ((side + 2) % 4) as u8, built_of(p.of) as u8, 4, RAW], ..Default::default() });
        }
    }

    fn finish(&mut self, f: &Floor) {
        crate::masonry::strata(f, &mut self.slabs);
        self.loosen(f);
        // A hewn flight is square even where wild rock around it has slipped.
        for stair in &self.stairs { stair.lay(f, &mut self.slabs); }
        for &d in &self.cracks { crate::cracks::lay(f, d, &mut self.slabs); }
        self.slabs.sort_by_key(Slab::program);
    }

    /// One finish for the whole thickness of the stair's surrounding material.
    fn lined_slabs(&mut self, f: &Floor) {
        if !f.has_lining() { return; }
        for slab in &mut self.slabs {
            let kind = slab.meta[0] & 15;
            let [x, y, z, _] = slab.pos;
            let at = match kind {
                FLOOR | CEILING => (x + slab.size[0] * 0.5, y + slab.size[1] * 0.5),
                WALL..=5 => {
                    let (dx, dy) = gem_core::building::SIDES[(kind - WALL) as usize];
                    let along = slab.size[0] * 0.5;
                    if dx != 0 { (x - dx as f32 * 0.02, y + along) } else { (x + along, y - dy as f32 * 0.02) }
                }
                _ => continue,
            };
            if !f.inside(at.0.floor() as i32, at.1.floor() as i32) { continue; }
            let i = f.idx(at.0, at.1);
            let Some(of) = f.lining_at(i) else { continue };
            if kind == FLOOR && slab.meta[3] != RAW && z > snap(f.ground[i]) + 0.25 { continue; }
            let look = gem_matter::lay::look_for(of) as u8 + if kind == CEILING { CEILINGS } else { 0 };
            if slab.meta[0] & PAGED != 0 || slab.meta[3] >= 128 { slab.pos[3] = f.ground[i].min(z); }
            slab.meta[0] = kind | (slab.meta[0] & 16);
            slab.meta[1] = look;
            if slab.meta[3] != RAW { slab.meta[3] = 0; }
            slab.ends = [0; 4];
        }
    }

    /// The steps of a flight that lie in one tile: the top of each, and the riser up to it from the one before.
    fn flight(to: &mut Vec<Slab>, s: Steps, (x, y): (f32, f32), middle: f32, two: (gem_core::map::Biome, gem_core::map::Biome), mix: [u8; 4]) {
        let deep = 1. / s.n as f32;
        let along = s.up < 2;
        for k in 0..s.n {
            let h = middle + (k as f32 + 1. - s.n as f32 * 0.5) * RISER;
            // Which strip of the tile, counted from its west or north side.
            let j = if s.up % 2 == 0 { k } else { s.n - 1 - k } as f32;
            let (at, size) = if along { ([x + j * deep, y], [deep, 1.]) } else { ([x, y + j * deep], [1., deep]) };
            // Its back lies in the corner of the next.
            let back = [2u8, 1, 8, 4][s.up as usize];
            to.push(Slab { pos: [at[0], at[1], h, h], size, meta: [FLOOR | chars(two), both(two, 0), back, 0], ends: mix, ..Default::default() });
            if k == 0 { continue; }
            // Seen from below, looking the way the flight climbs: the same faces walls have.
            let face = [2u8, 0, 3, 1][s.up as usize];
            let edge = if s.up % 2 == 0 { j * deep } else { (j + 1.) * deep };
            let from = if along { [x + edge, y] } else { [x, y + edge] };
            // What it is there of the way across the tile, as the shader counts from corner to corner of all of it.
            let at = |p: usize, q: usize| (mix[p] as f32 + (mix[q] as f32 - mix[p] as f32) * edge).round() as u8;
            let (a, b) = if along { (at(0, 1), at(2, 3)) } else { (at(0, 2), at(1, 3)) };
            let ends = [a, b, a, b];
            to.push(Slab { pos: [from[0], from[1], h - RISER, h - RISER], size: [1., RISER], meta: [WALL + face, both(two, 0), 8, 0], ends, ..Default::default() });
        }
    }

    /// What hangs under a roof, as the solid things they are: what is under each, both its sides, and of a boss all four.
    fn beams(&mut self, f: &Floor, roof_top_cuts: &std::collections::BTreeMap<usize, &[[i32; 3]]>, detached: &std::collections::BTreeMap<usize, &[[i32; 3]]>) {
        use gem_core::bond::without;

        let cut_bearers: std::collections::BTreeSet<_> = roof_top_cuts.iter().filter_map(|(&i, &cuts)| {
            cuts.iter().any(|p| p[2] < 0).then_some(i)
        }).chain(detached.keys().copied())
            .map(|i| (i as i32 % f.w, i as i32 / f.w)).collect();
        let g = |v: i32| v as f32 * GRAIN;
        for h in &self.pages.hangs {
            let i = f.idx((g(h.from[0]) + g(h.to[0])) / 2., (g(h.from[1]) + g(h.to[1])) / 2.);
            // It hangs where it did, whether there still is a roof on it or not.
            let roof = snap(if self.over.get(i) == Some(&BROKEN) { f.roof_was(i) } else { f.ceil[i] });
            let (low, turned) = (roof - h.deep as f32 * GRAIN, h.way == 1);
            // Of wood each face has rows of its own. Stone is looked at where it is on the roof's page, from the tile in which the face begins.
            let wood = h.wood.is_some();
            let of = if wood { gem_core::map::Biome::Timber } else { gem_core::map::Biome::Stone } as u8;
            let code = |row: i32, turned: bool, u: i32, v: i32| match h.wood {
                Some(cell) => Some(Cell { cell, row: row as u32, turned, quarter: 0 }.code()),
                None => self.pages.at(true, u.div_euclid(TILE), v.div_euclid(TILE)).map(|c| Cell { row: BOX + h.deep as u32, ..c }.code()),
            };
            let round = !wood && h.to[0] - h.from[0] == h.to[1] - h.from[1];
            let whole = ([h.from[0], h.from[1], 0], [h.to[0], h.to[1], 0]);
            let pieces = if cut_bearers.is_empty() { None } else {
                let tiles = |k: usize| h.from[k].div_euclid(TILE)..=(h.to[k] - 1).div_euclid(TILE);
                let mut cuts = tiles(1).flat_map(|y| tiles(0).map(move |x| (x, y))).filter(|t| cut_bearers.contains(t))
                    .map(|(x, y)| ([x * TILE, y * TILE, 0], [(x + 1) * TILE, (y + 1) * TILE, 0]));
                cuts.next().map(|first| cuts.fold(without(whole, first, 2), |left, cut| {
                    left.into_iter().flat_map(|p| without(p, cut, 2)).collect::<Vec<_>>()
                }))
            };
            for (a, b) in pieces.iter().flatten().copied().chain(pieces.is_none().then_some(whole)) {
                let ([u0, v0, _], [u1, v1, _]) = (a, b);
                let ([x0, y0, _], [x1, y1, _]) = (a.map(g), b.map(g));
                // Wood atlas coordinates begin at the original face's corner. A fragment with a shifted origin uses the timber material directly.
                let paint = |c: f32, page: bool| (if page { c } else { roof }, if page { PAGED } else { 0 });
                if let Some(c) = code(h.deep, turned, u0, v0) {
                    let (c, paged) = paint(c, !wood || a == whole.0);
                    self.slabs.push(Slab { pos: [x0, y0, low, c], size: [x1 - x0, y1 - y0], meta: [CEILING | paged, CEILINGS + of, 0, 0], ..Default::default() });
                }
                for (face, p, long, row, t) in [(0, [x1, y0], y1 - y0, 0, (u1 - 1, v0)), (2, [x0, y0], y1 - y0, h.deep + h.broad(), (u0, v0)), (1, [x0, y1], x1 - x0, 0, (u0, v1 - 1)), (3, [x0, y0], x1 - x0, h.deep + h.broad(), (u0, v0))] {
                    // This proxy contributes only the original outer faces. Exposed mouths of cut bearers come from physical pieces.
                    let k = (face % 2) as usize;
                    if if face < 2 { b[k] != h.to[k] } else { a[k] != h.from[k] } { continue; }
                    let end = !round && (face % 2 == 0) != turned;
                    if end && !h.ends[(face < 2) as usize] { continue; }
                    let row = if end && wood { 2 * h.deep + h.broad() } else { row };
                    let Some(c) = code(row, false, t.0, t.1) else { continue };
                    let (c, paged) = paint(c, !wood || a[1 - k] == h.from[1 - k]);
                    self.slabs.push(Slab { pos: [p[0], p[1], low, c], size: [long, roof - low], meta: [WALL + face | paged, of, 0, 0], ..Default::default() });
                }
            }
        }
    }

    /// Marks the corners that may slip: the last bit of a lift.
    fn loosen(&mut self, f: &Floor) {
        for s in &mut self.slabs { for k in 0..4 {
            let (a, b) = match s.meta[0] & 15 { FLOOR | CEILING | WATER => (k & 1, k >> 1), w if (w - WALL) % 2 == 0 => (0, k & 1), _ => (k & 1, 0) };
            // Blocks out of a broken wall are half a tile wide and have no corner of a tile's to slip; what hangs under a roof has none either, and no wall on the page stands in wild rock.
            s.lift[k] = s.lift[k] * 2 + (s.size[0] >= 1. && (s.meta[0] & PAGED == 0 || s.meta[0] & 15 < WALL && s.size == [1.; 2]) && slips(f, s.pos[0] as i32 + a as i32, s.pos[1] as i32 + b as i32)) as i16;
        } }
    }

    /// Decks of stone: a top, an underside, and a side wherever the next tile has none as high. Planks are bodies, and what rides
    /// on a raft is drawn by whoever moves it.
    fn stone_decks(&mut self, f: &Floor) {
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        for (k, d) in f.decks.iter().enumerate().filter(|(_, d)| d.raft == 0 && d.stuff != Stuff::Wood) {
            let (x, y, biome) = (d.tile as i32 % f.w, d.tile as i32 / f.w, built_of(d.stuff) as u8);
            let (fx, fy, (under, top)) = (x as f32, y as f32, f.deck_faces(k));
            self.slabs.push(Slab { pos: [fx, fy, top, top], size: [1., 1.], meta: [FLOOR, biome, 0, 0], ..Default::default() });
            self.slabs.push(Slab { pos: [fx, fy, under, under], size: [1., 1.], meta: [CEILING, CEILINGS + biome, 0, 0], ..Default::default() });
            // Its own sides look outward: the faces a wall has that stands on the other side of them.
            for (face, (a, b), at) in [(0, (1, 0), [fx + 1., fy]), (1, (0, 1), [fx, fy + 1.]), (2, (-1, 0), [fx, fy]), (3, (0, -1), [fx, fy])] {
                let j = id(x + a, y + b);
                if solid(f, x + a, y + b) || f.ground[j] >= top - 0.01 || f.deck_over(j).is_some_and(|q| (f.deck_faces(q).1 - top).abs() < 0.01) { continue; }
                self.slabs.push(Slab { pos: [at[0], at[1], under, under], size: [1., top - under], meta: [WALL + face, biome, 0, 0], ..Default::default() });
            }
        }
    }
    /// A land with a sky. Every tile is a pile of what is solid and what is air, and wherever the air of one stands beside the
    /// solid of the next there is a face to see: so roofs have an outside, and hills a top.
    fn build_land(&mut self, f: &Floor, roof_top_cuts: &std::collections::BTreeMap<usize, &[[i32; 3]]>, detached: &std::collections::BTreeMap<usize, &[[i32; 3]]>,
        bore_roofs: &std::collections::BTreeMap<usize, gem_core::breach::BoreRoof>) {
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w && y < f.h;
        let sea = |x: i32, y: i32| !on(x, y) || f.tiles[id(x, y)] == Tile::Void;
        let bitten = |x: i32, y: i32| crate::masonry::bitten(f, x, y).is_some();
        let foot = |i: usize| snap(if f.steps_in(i).is_some() {
            f.ground[i] + RISER * 0.5
        } else { f.ground[i] - if f.tiles[i] == Tile::Water { SUNK } else { 0. } });
        // The corners of the ground of a tile, as it is drawn.
        let lie = |x: i32, y: i32| { let i = id(x, y); if solid(f, x, y) { crown(f, x, y) } else if f.slopes(i) { self.corners[i] } else { [foot(i); 4] } };
        // The air over a tile, from where to where; under a roof there is some below it too.
        let air = |x: i32, y: i32| -> [(f32, f32); 2] {
            if sea(x, y) { return [(gem_core::land::SEA - 1., SKY), (0., 0.)]; }
            let i = id(x, y);
            if solid(f, x, y) { [(f.cap_base(x, y).unwrap_or(f.ceil[i]), SKY), (0., 0.)] } else if f.ceil[i] < SKY { [(foot(i), f.ceil[i]), (f.over[i], SKY)] } else { [(foot(i), SKY), (0., 0.)] }
        };
        // The roof of a hollow in rock hangs from corner to corner of the grid, at each as low as the lowest there and a little lower.
        let hung = |x: i32, y: i32| [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(a, b)| {
            let least = [(a - 1, b - 1), (a, b - 1), (a - 1, b), (a, b)].into_iter().filter(|&(x, y)| !sea(x, y) && !solid(f, x, y)).map(|(x, y)| f.ceil[id(x, y)]).fold(SKY, f32::min);
            snap(least - 0.5 * gem_core::land::lumps(29, a, b, 1.3))
        });
        // And its walls are hollowed out, at each corner somewhere between floor and roof, but not where the sky begins: how high, and how far into the rock.
        let belly = |x: i32, y: i32| {
            let at = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)];
            if at.iter().any(|&(a, b)| sea(a, b) || !solid(f, a, b) && f.ceil[id(a, b)] >= SKY) { return None; }
            let (mut low, mut n, mut to) = (0., 0., (0f32, 0f32));
            for (k, (a, b)) in at.into_iter().enumerate() { if solid(f, a, b) { to = (to.0 + (k % 2) as f32 - 0.5, to.1 + (k / 2) as f32 - 0.5); } else { (low, n) = (low + f.ground[id(a, b)], n + 1.); } }
            let (long, lump) = (to.0.hypot(to.1).max(0.01), |salt: u32| gem_core::land::lumps(salt, x, y, 0.7));
            let deep = 0.1 + 0.32 * lump(37);
            (n > 0.).then(|| (snap(low / n + 0.7 + 0.7 * lump(31)), [to.0, to.1].map(|v| (v / long * deep * 254.).round() as i8)))
        };
        let soil = |x: i32, y: i32| if sea(x, y) { Soil::Shore } else { f.soil[id(x, y)] };
        let mut caps = std::collections::BTreeMap::new();
        // What lies past its edge never changes.
        if self.afar.0 != Some(f.seed) { self.afar = (Some(f.seed), f.afar().iter().map(afar).collect()); }
        self.slabs.extend_from_slice(&self.afar.1);
        const SIDES: [(i32, i32); 4] = [(-1, 0), (0, -1), (1, 0), (0, 1)];
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        for y in 0..f.h { for x in 0..f.w {
            if sea(x, y) || solid(f, x, y) && bitten(x, y) && !f.foothill_cut(x, y) { continue; }
            let (i, fx, fy, biome) = (id(x, y), x as f32, y as f32, self.biomes[id(x, y)]);
            let port = f.shaft_port(i, false);
            let bore_roof = bore_roofs.get(&i);
            if let Some(port) = port { self.shafts.push((i, port)); }
            let cut_cap = roof_top_cuts.get(&i).copied().filter(|_| f.ceil[i] < SKY && !solid(f, x, y))
                .or_else(|| f.cap_shaped(i).then_some(&[][..]));
            let missing = detached.get(&i).copied();
            if cut_cap.is_some() || missing.is_some() {
                crate::masonry::roof_cap(f, (x, y), cut_cap, missing, &mut self.slabs);
            }
            // Which sorts of ground meet here, for their edges to run into each other: three bits for its own and each neighbour's.
            let own = soil(x, y) as u8;
            let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(a, b)| match soil(x + a, y + b) { Soil::Built => own, s => s as u8 });
            let (packed, spare) = if own == 0 { (biome, 0) } else { (near[0] | near[1] << 3 | (near[2] & 3) << 6, own | (near[2] >> 2) << 3 | near[3] << 4) };
            let here = air(x, y);
            for (k, (lo, hi)) in here.into_iter().enumerate().filter(|(_, a)| a.1 > a.0) {
                // What stands well over this ground darkens its edge; a hillside is not a stair.
                let over = |x: i32, y: i32, z: f32| !sea(x, y) && air(x, y).iter().all(|a| a.0 > z + 0.6 || a.1 < z + 0.3);
                let low = ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (over(x + d.0, y + d.1, lo) as u8) << k);
                let wet = f.tiles[i] == Tile::Water;
                let hem = if k == 0 { lie(x, y) } else { crown(f, x, y) };
                let grown = k == 1 || solid(f, x, y);
                let sloped = grown || f.slopes(i);
                // Turf on what somebody built.
                let turf = (k == 1 || solid(f, x, y)) && f.turfed(x, y);
                let (packed, spare, own) = if turf { let s = Soil::Meadow as u8; (s | s << 3 | (s & 3) << 6, s | s << 4, s) } else { (packed, spare, own) };
                // Whoever laid it laid it flag by flag.
                let page = self.pages.at(false, x, y).filter(|_| k == 0 && own == 0 && !wet && f.tiles[i].open());
                let base = if wet && k == 0 { f.bed(i) } else { page.map_or(lo, Cell::code) };
                if k == 1 && cut_cap.is_some() {
                    // The cut cap draws the top of each surviving part.
                } else if k == 0 && f.floor_hole(i) {
                    // The sides of the shaft still draw below.
                } else if k == 0 && (bore_roof.is_some() || f.bore_has_pockets(i) || port.is_some()) {
                    crate::caves::bore_floor(f, (x, y), f.bed(i), bore_roof, &mut self.slabs, &mut self.pages);
                } else if let Some(steps) = f.steps_in(i).filter(|_| k == 0) {
                    let (two, mix) = f.border(i);
                    Self::flight(&mut self.slabs, steps, (fx, fy), f.ground[i], two, mix);
                } else {
                    self.slabs.push(Slab { pos: [fx, fy, lo, base], size: [1., 1.], meta: [if wet && k == 0 { WATER } else { FLOOR | page.map_or(0, |_| PAGED) | if own == 0 && !wet { let b = f.built_at(i); chars((b, b)) } else { 0 } }, if wet { 3 } else { packed }, if wet { ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | ((!sea(x + d.0, y + d.1) && f.tiles[id(x + d.0, y + d.1)] != Tile::Water) as u8) << k) } else { low }, spare | (128 * (if wet { k == 0 } else { own != 0 }) as u8)], ..if sloped { Slab { lift: lifts(lo, hem), lean: if grown { facet(hem) } else { leans(f, x, y) }, ..Default::default() } } else { Default::default() } });
                }
                if hi < SKY && f.over[i] > hi && !bitten(x, y) && cut_cap.is_none() {
                    let page = self.pages.at(true, x, y).filter(|_| own == Soil::Built as u8 && f.roof_was(i) == hi);
                    let lower = ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (solid(f, x + d.0, y + d.1) as u8) << k);
                    let lift = if own == Soil::Rock as u8 { lifts(snap(hi), hung(x, y)) } else { Default::default() };
                    self.slabs.push(Slab { lift, pos: [fx, fy, snap(hi), page.map_or(hi, Cell::code)], size: [1., 1.], meta: [CEILING | page.map_or(0, |_| PAGED), if own == 0 { CEILINGS + biome } else { own | own << 3 | (own & 3) << 6 }, lower, if own == 0 { 0 } else { 128 | own | (own >> 2) << 3 | own << 4 }], ends: if own == 0 { [0; 4] } else { self.pages.face(Face { at: (x, y), side: 4, low: (hi * LUMPS as f32) as i32, high: LUMPS, soil: Soil::Rock }) }, ..Default::default() });
                }
                for (s, (dx, dy)) in SIDES.into_iter().enumerate() {
                    let (a, b) = (x + dx, y + dy);
                    if sea(a, b) { continue; }
                    // The exposed blocks provide their own faces, including the edges of a hole.
                    if bitten(a, b) {
                        if !f.foothill_cut(a, b) { continue; }
                        // Only the side of the lower air in the cave was cut. The hill above keeps its face.
                        if k == 0 && hi < SKY && f.room_at[i] == gem_core::land::Spot::Cave as i16 { continue; }
                    }
                    let at = [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32];
                    // What is solid in the next tile: below its air, and between its two airs.
                    let there = air(a, b);
                    let roof = there[1].1 > there[1].0;
                    let rock = soil(a, b) as u8;
                    for (from, foot) in [(lo - 9., true), (there[0].1, false)].into_iter().take(1 + roof as usize) {
                        let (from, to, lift) = if foot {
                            let mut next = lie(a, b);
                            // Under a roof of rock it ends right where that hangs, so that all who meet in a corner end alike.
                            if hi < SKY && own == Soil::Rock as u8 { let roof = hung(x, y); for (c, n) in EDGES[s].0.into_iter().zip(EDGES[s].1) { next[n] = next[n].min(roof[c]); } }
                            let Some((from, to, lift)) = riser(hem, next, s, hi) else { continue };
                            (from, to, lift)
                        } else {
                            // Exposed laid roofs show each slab that reaches the edge.
                            if f.cap_shaped(id(a, b)) { continue; }
                            let foot = from.max(lo);
                            let head = hi.min(there[1].0);
                            if head > foot && rock == Soil::Built as u8 {
                                let cap = caps.entry((a, b)).or_insert_with(|| {
                                    let pieces = f.roof_pieces(a, b);
                                    (!pieces.is_empty() || f.laid(a, b, true).is_some()).then_some(pieces)
                                });
                                if let Some(pieces) = cap {
                                    Self::roof_edge(&mut self.slabs, pieces, (a, b), (s + 2) % 4, foot, head);
                                    continue;
                                }
                            }
                            // Between a roof and what grows on it.
                            let under = if from > lo && rock == Soil::Rock as u8 { hung(x, y).map(|h| h.max(lo)) } else if from > lo { [from; 4] } else { [lo; 4] };
                            let Some(face) = riser(under, crown(f, a, b), s, hi) else { continue };
                            face
                        };
                        // Under the arch of a stair there is no wall.
                        let from = if foot && k == 0 && self.stairs.iter().any(|t| t.tile == (a, b) && t.kind == s) { from.max(lo + crate::stairs::HIGH) } else { from };
                        if to <= from + 0.005 { continue; }
                        // Whatever grows on it, ground that breaks off is rock below.
                        let rock = if foot && rock != 0 && to - from > 0.7 { Soil::Rock as u8 } else { rock };
                        let (sx, sy) = (dy.abs(), dx.abs());
                        let turn = |x: i32, y: i32| over(x, y, lo) as u8;
                        let ends = if to - from < 0.35 { 0 } else { turn(x - sx, y - sy) | turn(x + sx, y + sy) << 1 | (foot as u8) << 3 | ((hi < SKY) as u8) << 2 };
                        // It looks at us, so the other way than we look at it, and goes as high as its highest corner.
                        let page = if rock == 0 || to - from < 0.35 { [0; 4] } else {
                            let top = to + lift.iter().map(|l| *l as f32 / FINE).fold(0., f32::max);
                            let low = (from * LUMPS as f32).floor() as i32;
                            self.pages.face(Face { at: (a, b), side: (s + 2) % 4, low, high: (top * LUMPS as f32).ceil() as i32 - low + 1, soil: if rock == Soil::Rock as u8 { Soil::Rock } else { soil(a, b) } })
                        };
                        let page_wall = (rock == 0).then(|| self.pages.wall_face(x, y, s)).flatten();
                        let face = Slab { pos: [at[0], at[1], from, if let Some(page) = page_wall { page.code() } else if let Some(first) = f.courses(a, b) { first } else if rock == 0 { f.ground[id(a, b)].max(lo.min(f.ground[i])) } else { lo }], size: [1., to - from], meta: [WALL + s as u8 | page_wall.map_or(0, |_| PAGED), if rock == 0 { self.biomes[id(a, b)] } else { rock | rock << 3 | (rock & 3) << 6 }, ends, if rock == 0 { 0 } else { 128 | rock | (rock >> 2) << 3 | rock << 4 }] , lift, ends: page, ..Default::default() };
                        // In a hollow of rock the wall is cut across where it is deepest, and the two halves lean back to that.
                        let bends = if hi < SKY && rock == Soil::Rock as u8 && own == rock { let (bx, by) = (fx as i32 + (dx > 0) as i32, fy as i32 + (dy > 0) as i32); [belly(bx, by), belly(bx + sx, by + sy)] } else { [None; 2] };
                        // A corner that has none is cut as high as the other, and stays where it is.
                        let Some((at_a, at_b)) = bends[0].or(bends[1].map(|b| (b.0, [0; 2]))).zip(bends[1].or(bends[0].map(|b| (b.0, [0; 2])))) else { self.slabs.push(face); continue };
                        let own_ends = |k: usize| (from + lift[k + 2] as f32 / FINE, to + lift[k] as f32 / FINE);
                        if [(own_ends(0), at_a.0), (own_ends(1), at_b.0)].iter().any(|((low, high), z)| z <= low || z >= high) { self.slabs.push(face); continue; }
                        let mid = at_a.0.min(at_b.0);
                        let cut = lifts(mid, [at_a.0, at_b.0, 0., 0.]);
                        self.slabs.push(Slab { size: [1., mid - from], lift: [cut[0], cut[1], lift[2], lift[3]], nudge: [at_a.1, at_b.1, [0; 2], [0; 2]], meta: [face.meta[0], face.meta[1], ends & !4, face.meta[3]], ..face });
                        self.slabs.push(Slab { pos: [at[0], at[1], mid, face.pos[3]], size: [1., to - mid], lift: [lift[0], lift[1], cut[0], cut[1]], nudge: [[0; 2], [0; 2], at_a.1, at_b.1], meta: [face.meta[0], face.meta[1], ends & !8, face.meta[3]] , ..face });
                    }
                }
            }
        } }
    }

    /// The stones that lie on the yard's wall, each a small pile on the top of its tile.
    fn build_rubble_top(&mut self, f: &Floor) {
        const N: i32 = gem_core::earth::STONES as i32;
        const S: f32 = 1. / N as f32;
        let mut caps = std::collections::BTreeMap::new();
        for y in 0..f.h { for x in 0..f.w {
            if f.cap_base(x, y).is_none() { continue; }
            let stones = if f.walls.at(x, y).is_some() { f.coping(x, y) }
                else { Some(*self.coping.entry((y, x)).or_insert_with(|| f.coping(x, y).unwrap_or_default())) };
            if let Some(stones) = stones { caps.insert((y, x), stones); }
        } }
        let high = |i: i32, j: i32| caps.get(&(j.div_euclid(N), i.div_euclid(N)))
            .and_then(|r| r[j.rem_euclid(N) as usize][i.rem_euclid(N) as usize]).map_or(f32::MIN, |(_, z)| z);
        for (&(y, x), stones) in &caps {
            let first = f.courses(x, y).unwrap_or_else(|| f.cap_base(x, y).unwrap_or(0.));
            let biome = self.biomes[(y * f.w + x) as usize];
            let broken = crate::masonry::bitten(f, x, y).is_some();
            for j in 0..N { for i in 0..N {
                let Some((c, top)) = stones[j as usize][i as usize] else { continue };
                let (a, b) = (x * N + i, y * N + j);
                let (fx, fy) = (a as f32 * S, b as f32 * S);
                let over = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].iter().enumerate().fold(0u8, |m, (k, d)| m | ((high(a + d.0, b + d.1) > top + 0.12) as u8) << k);
                self.slabs.push(Slab { pos: [fx, fy, top, top], size: [S, S], meta: [FLOOR, biome, over, 0], ..Default::default() });
                if broken { self.slabs.push(Slab { pos: [fx, fy, c, c], size: [S, S], meta: [CEILING, CEILINGS + biome, 0, 0], ..Default::default() }); }
                for (k, (dx, dy)) in [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
                    let from = high(a + dx, b + dy).max(c);
                    if top > from + 0.005 { self.slabs.push(Slab { pos: [fx + (dx > 0) as u8 as f32 * S, fy + (dy > 0) as u8 as f32 * S, from, first], size: [S, top - from], meta: [WALL + k as u8, biome, 0, 0], ..Default::default() }); }
                }
            } }
        }
    }

    /// Follows doors and furniture. Returns whether the texture has to be sent again.
    pub fn update(&mut self, f: &Floor) -> bool {
        // Doors rise between flag changes, so their progress counts too.
        let open = f.doors.iter().fold(0u32, |a, d| a.wrapping_mul(31).wrapping_add((d.open * 255.) as u32)).wrapping_add(f.walls.rev.wrapping_mul(0x9e37_79b1));
        if self.flags == f.flags && open == self.open { return false; }
        self.flags.clone_from(&f.flags);
        self.open = open;
        let wide = !self.highs.is_empty();
        let two = |a: f32, b: f32| { let [a, b] = [a, b].map(|h| (((h + 64.) * FINE).round().clamp(0., 65535.) as u16).to_be_bytes()); [a[0], a[1], b[0], b[1]] };
        let eighth = |h: f32| (h / 8. * 255.).round().clamp(0., 255.) as u8;
        let top = |h: f32| ((h + 2.) * 8.).ceil().clamp(0., 255.) as u8;
        let lid = |h: f32| if h > 90. { 64 } else { ((h + 2.) * 2.).floor().clamp(0., 63.) as u8 };
        for y in 0..f.h.min(MAP as i32) { for x in 0..f.w.min(MAP as i32) {
            let i = (y * f.w + x) as usize;
            let ceil = self.lids.get(i).copied().unwrap_or(f.ceil[i]);
            self.texels[y as usize * MAP + x as usize] = if solid(f, x, y) { [255, self.form.as_ref().map_or(0, |form| back(form, f, x, y)), 0, 0] }
                else if wide { [0, 0, f.slopes(i) as u8 * 128 + lid(ceil), 0] } else { [0, 0, eighth(ceil), ((f.ground[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8] };
            if wide {
                let k = y as usize * 2 * MAP + x as usize;
                let rough = solid(f, x, y) && f.soil.get(i).is_some_and(|s| *s != Soil::Built);
                if rough { self.texels[y as usize * MAP + x as usize][1] = 255; }
                let over = if rough { crown(f, x, y).iter().sum::<f32>() / 4. } else if solid(f, x, y) { f.ceil[i] } else { f.over.get(i).copied().unwrap_or(f.ceil[i]) };
                self.highs[k] = two(f.ground[i], ceil);
                self.highs[k + MAP] = two(over, snap(f.corner(x, y)));
                self.texels[y as usize * MAP + x as usize][3] = top(if solid(f, x, y) { over } else { f.ground[i] - 0.4 });
            }
        } }
        for d in f.doors.iter().filter(|d| !matches!(d.kind, DoorKind::Crack | DoorKind::Arch)) {
            for (x, y) in d.tiles() {
                let g = f.ground[(y * f.w + x) as usize];
                let up = g + d.open.min(1.) * DOOR_H;
                if wide {
                    self.highs[y as usize * 2 * MAP + x as usize] = two(g, up);
                    self.texels[y as usize * MAP + x as usize][2] = lid(up);
                } else { self.texels[y as usize * MAP + x as usize][2] = eighth(up); }
            }
        }
        for t in f.things.iter().filter(|t| !t.gone && gem_core::elder::is_elder(t.kind)) { for i in f.elder_covers(t) {
            if f.flags[i] & ROUND == 0 { continue; }
            let texel = &mut self.texels[(i / f.w as usize) * MAP + i % f.w as usize];
            texel[1] = 255;
            if wide { texel[3] = texel[3].max(top(f.ground[i] + 8.)); }
        } }
        // The light falls into a stair.
        for ((x, y), low, high) in self.stairs.iter().flat_map(|s| s.open(f)) {
            let at = y as usize * MAP + x as usize;
            if wide {
                self.highs[y as usize * 2 * MAP + x as usize] = two(low, high);
                self.texels[at] = [0, 0, lid(high), top(low - 0.4)];
            } else { self.texels[at] = [0, 0, eighth(high), ((low + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8]; }
        }
        // A hole in a wall is an opening over a sill.
        for w in &f.walls.of {
            let i = (w.y * f.w + w.x) as usize;
            if let Some((from, to)) = f.walls.hole(w).filter(|_| !f.tiles[i].open() && f.flags[i] & gem_core::map::OPAQUE == 0) {
                let at = w.y as usize * MAP + w.x as usize;
                if wide {
                    self.highs[w.y as usize * 2 * MAP + w.x as usize] = two(from, to);
                    self.texels[at] = [0, 0, lid(to), top(from)];
                } else { self.texels[at] = [0, eighth(from), eighth(to), ((f.ground[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8]; }
            }
        }
        for t in f.things.iter().filter(|t| !t.gone) {
            let i = f.idx(t.x, t.y);
            if f.flags[i] & ROUND == 0 { continue; }
            let h = match t.kind { k if gem_core::green::is_tree(k) => 5., ThingKind::Pillar => 8., ThingKind::Statue | ThingKind::Forge => 2., ThingKind::Cask | ThingKind::Barrel | ThingKind::Crate | ThingKind::Well => 1., _ => continue };
            let texel = &mut self.texels[(t.y as usize) * MAP + t.x as usize];
            texel[1] = eighth(h).max(1);
            if wide { texel[3] = texel[3].max(top(f.ground[i] + h)); }
        }
        if !f.soil.is_empty() { self.cones(); }
        true
    }

    /// How crooked the floor is.
    /// Where a point on a wall is drawn, by where the rules have it.
    pub fn moved(&self, p: [f32; 3]) -> [f32; 2] { self.form.as_ref().map_or([p[0], p[1]], |f| f.moved(p)) }
    /// How high the foot of a cone stands on each tile under the sky, so that nothing round about is out of it: `sunlit` in sky.wgsl.
    fn cones(&mut self) {
        let mut all: Vec<f32> = (0..MAP * MAP).map(|i| match self.texels[i] {
            [_, _, _, 255] => 64.,
            [r, _, b, _] if r < 128 && b & 64 == 0 => { let h = self.highs[i / MAP * 2 * MAP + i % MAP + MAP]; u16::from_be_bytes([h[0], h[1]]) as f32 / FINE - 64. }
            [_, _, _, a] => a as f32 / 8. - 2.,
        }).collect();
        // There and back again, each from the four it has passed. Such a way is up to a twelfth longer than the straight one.
        use std::f32::consts::SQRT_2;
        let step = CONE * 0.92;
        for back in [false, true] { for n in 0..MAP * MAP {
            let (i, s) = if back { (MAP * MAP - 1 - n, -1) } else { (n, 1) };
            let (x, y) = ((i % MAP) as i32, (i / MAP) as i32);
            for (dx, dy, far) in [(-1, 0, 1.), (0, -1, 1.), (-1, -1, SQRT_2), (1, -1, SQRT_2)] {
                let (x, y) = (x + dx * s, y + dy * s);
                if x >= 0 && y >= 0 && x < MAP as i32 && y < MAP as i32 { all[i] = all[i].max(all[y as usize * MAP + x as usize] - far * step); }
            }
        } }
        // From side to side of two tiles it is up to a tile's diagonal less.
        for (t, h) in self.texels.iter_mut().zip(&all) { if t[0] < 128 && t[2] & 64 != 0 { t[2] = t[2] & 0xc0 | ((h + CONE * 1.42 + 2.) * 2.).ceil().clamp(0., 63.) as u8; } }
    }

    /// What lies loose on the floor, heaped or as it came off the walls, if any of it is another than before. Call it when the floor is built.
    pub fn loose(&mut self, w: Option<&gem_core::World>, f: &Floor, dt: f32) -> Option<&Vec<Slab>> {
        self.heaps.follow(f, w, self.form.as_ref(), &self.biomes, dt).then_some(&self.heaps.slabs)
    }
    /// Where whatever stands there is drawn: on the ground, or on what is heaped there.
    pub fn ground_at(&self, x: f32, y: f32) -> f32 { self.floor_at(x, y) + self.heaps.over(x, y) }
    /// How much higher what came off the wall lies there than where the rules have feet.
    pub fn drifted(&self, f: &Floor, x: f32, y: f32) -> f32 {
        let over = self.heaps.over(x, y);
        // The rules look at the shape of their heaps a few times a second. Nobody's eyes go down and up again in between.
        if self.heaps.untouched(x, y) { over } else if over > gem_core::tuning::drifts::HAND { 0. } else { (over - (f.ground_at(x, y) - f.bare_at(x, y))).max(0.) }
    }
    /// The same without anything heaped on it.
    pub(crate) fn floor_at(&self, x: f32, y: f32) -> f32 {
        let (u, v) = (x - x.floor(), y - y.floor());
        let (x, y) = (x.floor() as i32, y.floor() as i32);
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return 0. }
        let i = (y * self.w + x) as usize;
        if let Ok(k) = self.shafts.binary_search_by_key(&i, |&(tile, _)| tile) {
            let port = self.shafts[k].1;
            if port.contains(x as f32 + u, y as f32 + v) { return port.surface; }
        }
        if !self.bore_beds.is_empty() {
            let column = |p: f32| (p * BORE_GRID as f32) as usize;
            let key = Self::bore_key(i, column(u), column(v));
            if let Ok(k) = self.bore_beds.binary_search_by_key(&key, |&(key, _)| key) { return self.bore_beds[k].1; }
        }
        if let Some(c) = self.corners.get(i) { return gem_core::land::rise(*c, u, v); }
        gem_core::heights::rises(self.ground[i], self.treads.get(i).and_then(|b| Steps::read(*b)), u, v)
    }

    fn bore_key(tile: usize, u: usize, v: usize) -> usize {
        let grid = BORE_GRID as usize;
        (tile * grid + u) * grid + v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exposed_bore_draws_the_lower_roof_before_it_breaks_through() {
        use gem_core::World;

        for (mut w, tile, (x, y)) in [World::lab_yard_bore().unwrap(), World::lab_laid_bore().unwrap()] {
            let cap = |w: &World| w.exposed_bore_roofs().find(|(i, _)| *i == tile).map(|(_, p)| p);
            assert!(cap(&w).is_none(), "the backing hides the laid material before it is cut");
            let mut level = Level::default();
            level.build_view(&w.floor, Some(&w));
            w.lab_laid_bore_strike(x, y);
            assert!(w.floor.shaft_port(tile, false).is_none());
            for w in [w.clone(), World::resume(&w.save_exact()).unwrap()] {
                let cap = cap(&w).expect("the backing has reached the laid roof");
                let piece = cap.pieces.iter().filter(|p| p.from[0] <= x && x < p.to[0] && p.from[1] <= y && y < p.to[1])
                    .max_by(|a, b| a.to[2].total_cmp(&b.to[2])).expect("a native roof grain under the strike");
                let layer = if piece.of == Stuff::Iron { gem_matter::lay::IRON as u8 } else { built_of(piece.of) as u8 };
                level.build_view(&w.floor, Some(&w));
                let faces: Vec<_> = level.slabs.iter().filter(|s| s.meta[0] & 15 == FLOOR
                    && (s.pos[0]..s.pos[0] + s.size[0]).contains(&x) && (s.pos[1]..s.pos[1] + s.size[1]).contains(&y)
                    && s.pos[2] <= w.floor.bed(tile) + GRAIN).collect();
                assert_eq!(faces.len(), 1, "one surface owns the exposed roof");
                assert_eq!(faces[0].meta[3], RAW);
                assert_eq!(faces[0].meta[1] & 15, layer & 15);
                assert!((faces[0].pos[2] - piece.to[2]).abs() < 1e-5);
            }
            if w.floor.is_land() {
                let under = gem_core::places::PlaceId::of(2, w.cycle);
                let from = w.lie_here().unwrap();
                let (u, v) = from.over(x.floor() as i32, y.floor() as i32);
                let (a, b) = w.links().lie(under).under(u, v);
                let upper = (w.floor.bed(tile), w.floor.opened.len(), w.floor.walls.rev);
                w.place_within(under, |room| room.lab_unroof(a, b, a + 1, b + 1)).unwrap();
                assert_eq!((w.floor.bed(tile), w.floor.opened.len(), w.floor.walls.rev), upper);
                assert!(cap(&w).is_none(), "the detached roof no longer has a surface here");
                assert!(level.build_view(&w.floor, Some(&w)).1, "the lower floor alone invalidates the upper view");
            }
        }
    }

    #[test]
    fn the_courtyard_draws_the_open_shaft_and_its_surviving_rim() {
        use gem_core::World;

        let (mut world, tile, (x, y)) = World::lab_yard_bore().expect("a courtyard pit above a laid roof");
        for _ in 0..24 {
            let _ = world.lab_laid_bore_strike(x, y);
            if world.floor.shaft_port(tile, false).is_some() { break; }
        }
        let world = World::resume(&world.save_exact()).expect("the opened courtyard is saved");
        let f = &world.floor;
        let port = f.shaft_port(tile, false).expect("a partial opening from the courtyard");
        let (fx, fy) = ((tile as i32 % f.w) as f32, (tile as i32 / f.w) as f32);
        let (x, y) = ((port.bounds[0] + port.bounds[2]) * 0.5, (port.bounds[1] + port.bounds[3]) * 0.5);
        let rim = [(0.03, 0.03), (0.03, 0.97), (0.97, 0.03), (0.97, 0.97)].into_iter().map(|(x, y)| (fx + x, fy + y))
            .find(|&(x, y)| !port.contains(x, y)).expect("part of the rim still stands");
        let mut level = Level::default();
        level.build_view(f, Some(&world));
        let covers = |(x, y)| level.slabs.iter().any(|s| (s.meta[0] & 15) == FLOOR
            && s.pos[0] >= fx && s.pos[0] < fx + 1. && s.pos[1] >= fy && s.pos[1] < fy + 1.
            && (s.pos[0]..s.pos[0] + s.size[0]).contains(&x) && (s.pos[1]..s.pos[1] + s.size[1]).contains(&y));
        assert!(!covers((x, y)), "the floor mesh leaves the shaft open");
        assert_eq!(level.floor_at(x, y), port.surface, "loose grains use the shaft's actual height");
        assert!(covers(rim), "the neighboring rock still draws a floor");
    }

    #[test]
    fn a_bored_laid_cap_draws_the_surviving_grains_around_its_aperture() {
        use gem_core::World;

        let (mut world, tile, (x, y)) = World::lab_laid_bore().expect("a generated bore above a laid roof");
        for _ in 0..24 {
            let _ = world.lab_laid_bore_strike(x, y);
            if world.floor.shaft_port(tile, false).is_some() { break; }
        }
        assert!(world.floor.shaft_port(tile, false).is_some());
        let link = *world.links().holes.iter().find(|h| h.over == world.floor.place && h.w < 0).unwrap();
        let (x, y) = world.links().lie(link.under).under(link.x, link.y);
        let mut world = World::resume(&world.save_exact()).expect("the grain cuts survive an exact save");
        world.place_within(link.under, |world| {
            let f = &world.floor;
            let i = (y * f.w + x) as usize;
            let (x, y) = (x as f32, y as f32);
            let roof = f.ceil[i];
            let port = f.shaft_port(i, true).unwrap();
            let [a, b, u, v] = port.bounds;
            let (a, b) = (a + (u - a) * 0.43, b + (v - b) * 0.43);
            let mut l = Level::default();
            l.build(f);
            let near_roof = |s: &&Slab| s.pos[0] >= x && s.pos[0] < x + 1. && s.pos[1] >= y && s.pos[1] < y + 1.
                && s.pos[2] >= roof - GRAIN * 0.1;
            let flat = |s: &&Slab| (s.meta[0] & 15) <= CEILING;
            assert!(!l.slabs.iter().filter(near_roof).filter(flat).any(|s| {
                (s.pos[0]..s.pos[0] + s.size[0]).contains(&a) && (s.pos[1]..s.pos[1] + s.size[1]).contains(&b)
            }), "neither face of the roof fills the open column");
            for kind in [FLOOR, CEILING] {
                assert!(l.slabs.iter().filter(near_roof).any(|s| s.meta[0] == kind && s.meta[3] == RAW),
                    "the surviving cap still draws both surfaces");
            }
            assert!(l.slabs.iter().filter(near_roof).any(|s| s.meta[3] == RAW && (WALL..WATER).contains(&s.meta[0])),
                "the notch exposes at least one vertical grain face");
        }).expect("the adjoining floor survives the save");
    }

    #[test]
    fn a_cut_bearer_draws_surviving_grains_without_the_full_hang() {
        use gem_core::World;

        let (mut world, tile, (x, y)) = World::lab_braced_bore(false).expect("a generated bore over masonry");
        for _ in 0..28 {
            let _ = world.lab_laid_bore_strike(x, y);
            if world.floor.shaft_port(tile, false).is_some_and(|p| p.contains(x, y)) { break; }
        }
        assert!(world.floor.shaft_port(tile, false).is_some_and(|p| p.contains(x, y)));
        let link = *world.links().holes.iter().find(|h| h.over == world.floor.place && h.w < 0).unwrap();
        let (a, b) = world.links().lie(link.under).under(link.x, link.y);
        let mut world = World::resume(&world.save_exact()).unwrap();
        world.place_within(link.under, |world| {
            let f = &world.floor;
            let i = (b * f.w + a) as usize;
            let roof = f.ceil[i];
            assert!(f.roof_top_cuts().any(|(tile, cuts)| tile == i && cuts.iter().any(|p| p[2] < 0)));
            let p = (a as f32 + x.fract(), b as f32 + y.fract());
            assert!(f.shaft_port(i, true).is_some_and(|port| port.contains(p.0, p.1)));
            let mut l = Level::default();
            l.build(f);
            while !l.pages.fill(f, [p.0, p.1], 256) {}
            l.build(f);
            let underneath = l.slabs.iter().filter(|s| s.meta[0] & 15 == CEILING && s.pos[2] < roof - GRAIN * 0.1
                && s.pos[0] < a as f32 + 1. && s.pos[0] + s.size[0] > a as f32
                && s.pos[1] < b as f32 + 1. && s.pos[1] + s.size[1] > b as f32);
            assert!(underneath.clone().any(|s| s.meta[3] == RAW), "the surviving bearer still has an underside");
            assert!(underneath.into_iter().all(|s| s.meta[3] == RAW
                && !((s.pos[0]..s.pos[0] + s.size[0]).contains(&p.0) && (s.pos[1]..s.pos[1] + s.size[1]).contains(&p.1))),
                "the original bearer cannot cover the mouth");
        }).expect("the lower room survives the save");
    }

    #[test]
    fn a_reloaded_detached_bearer_does_not_draw_its_old_underside() {
        use gem_core::{World, beams::Beams, paving::Way};

        let (mut world, room, spar) = (0..60).find_map(|seed| {
            let f = Floor::generate(seed, seed % 3 + 1, Default::default());
            let (room, spar) = (0..f.rooms.len()).filter(|&r| f.roof_way(r) == Way::Joists)
                .find_map(|r| Beams::of(&f, r).spars.into_iter().find(|s| s.bears.len() > 2).map(|s| (r, s)))?;
            Some((World::lab_on(f), room, spar))
        }).expect("a generated room with a timber span");
        let mut at = [0.; 2];
        at[spar.along] = (spar.from + spar.to) as f32 * GRAIN / 2.;
        at[1 - spar.along] = spar.at as f32 * GRAIN;

        let mut original = Level::default();
        crate::joists::pieces(&spar, (crate::pages::ROOM, room), |_| 1, false, &mut original.pages.hangs);
        // Give the original span a page address so its proxy draws independently of atlas capacity.
        for h in &mut original.pages.hangs { h.wood = Some(0); }
        original.beams(&world.floor, &Default::default(), &Default::default());
        let covers = |s: &Slab, [x, y, z]: [f32; 3]| s.meta[0] & 15 == CEILING && (s.pos[2] - z).abs() < GRAIN * 0.1
            && (s.pos[0]..s.pos[0] + s.size[0]).contains(&x) && (s.pos[1]..s.pos[1] + s.size[1]).contains(&y);
        assert!(world.beam_worn(at[0], at[1], 1.4));
        let restored = World::resume(&world.save_exact()).expect("the detached span survives an exact save");
        assert!(world.floor.support_cuts().eq(restored.floor.support_cuts()));

        let f = &restored.floor;
        let removed: Vec<_> = f.support_cuts().flat_map(|(i, cuts)| {
            let roof = f.roof_was(i);
            cuts.iter().flat_map(move |&[u, v, mask]| (0..6).filter(move |bit| mask & (1 << bit) != 0).map(move |bit| {
                [(u as f32 + 0.5) * GRAIN, (v as f32 + 0.5) * GRAIN, roof - (bit + 1) as f32 * GRAIN]
            }))
        }).filter(|&p| original.slabs.iter().any(|s| covers(s, p))).collect();
        assert!(!removed.is_empty(), "the original proxy covered grains that have since fallen");

        for floor in [&world.floor, f] {
            let mut level = Level::default();
            level.build(floor);
            // Exercise the same stale span that drew these faces before the fracture.
            level.pages.hangs.clone_from(&original.pages.hangs);
            level.beams(floor, &floor.roof_top_cuts().collect(), &floor.support_cuts().collect());
            assert!(!level.slabs.iter().any(|s| removed.iter().any(|&p| covers(s, p))),
                "the saved floor does not redraw the old bearer, even with its former hang proxy");
        }
    }

    #[test]
    fn a_roof_warning_keeps_the_laid_geometry_until_release() {
        use gem_core::{World, building::Fall, support::Load};

        let mut w = World::lab_on(Floor::generate(26, 3, Default::default()));
        let tile = (0..w.floor.tiles.len()).find(|&i| {
            let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
            w.floor.tiles[i].open() && !w.floor.roof_pieces(x, y).is_empty()
                && !w.floor.things.iter().any(|t| gem_core::map::holds_roof(t.kind) && w.floor.idx(t.x, t.y) == i)
        }).expect("a laid bay in a generated room");
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let roof = snap(w.floor.ceil[tile]);
        let ceiling = |s: &Slab| s.meta[0] & 15 == CEILING && s.pos[..3] == [x as f32, y as f32, roof];
        let mut level = Level::default();
        level.roof_state(Some(&w), false);
        assert!(level.build(&w.floor).1 && level.slabs.iter().any(ceiling));

        w.building.falls.push(Fall { thing: usize::MAX, x: x as f32 + 0.5, y: y as f32 + 0.5,
            at: w.time + 1., load: Load::Bay(tile), loose: false });
        level.roof_state(Some(&w), false);
        assert!(!level.build(&w.floor).1, "a warning cannot move attached material or repack its roof page");
        assert!(level.slabs.iter().any(ceiling));
        w.building.falls.clear();
        w.building.held.push(tile);
        level.roof_state(Some(&w), false);
        assert!(!level.build(&w.floor).1, "a bay that held still occupies its original bounds");

        w.lab_unroof(x, y, x + 1, y + 1);
        assert!(w.building.fallen.contains(&tile));
        level.roof_state(Some(&w), false);
        assert!(level.build(&w.floor).1 && !level.slabs.iter().any(ceiling));
    }

    #[test]
    fn an_open_roof_shows_the_ends_of_its_surviving_slabs() {
        let f = Floor::generate(26, 3, Default::default());
        let (pieces, at, side, roof, shown) = (1..f.h - 1).flat_map(|y| (1..f.w - 1).map(move |x| (x, y))).find_map(|(x, y)| {
            if solid(&f, x, y) { return None; }
            let pieces = f.roof_pieces(x, y);
            let roof = f.ceil[f.idx(x as f32 + 0.5, y as f32 + 0.5)];
            (0..4).find_map(|side| {
                let mut shown = vec![];
                Level::roof_edge(&mut shown, &pieces, (x, y), side, roof, roof + 2.);
                (shown.len() > 1).then_some((side, shown))
            }).map(|(side, shown)| (pieces, (x, y), side, roof, shown))
        }).expect("a generated roof edge made of more than one slab");
        let axis = side % 2;
        let along = 1 - axis;
        let corner = [at.0 as f32, at.1 as f32];
        let edge = corner[axis] + (side >= 2) as u8 as f32;
        for s in &shown {
            assert_eq!(s.pos[axis], edge);
            assert_eq!(s.meta[0], WALL + ((side + 2) % 4) as u8);
            assert!(s.size[0] < 1.);
            assert!(pieces.iter().any(|p| {
                s.pos[along] >= p.from[along] && s.pos[along] + s.size[0] <= p.to[along] + GRAIN / 4.
                    && s.pos[2] >= p.from[2] && s.pos[2] + s.size[1] <= p.to[2] + GRAIN / 4.
                    && s.meta[1] == built_of(p.of) as u8
            }), "the aperture may show only existing roof material");
        }
        let mut shut = vec![];
        Level::roof_edge(&mut shut, &pieces, at, side, roof, roof);
        assert!(shut.is_empty(), "a roof at the same height has no exposed edge");
    }
    #[test]
    fn a_courtyard_roof_opening_shows_only_surviving_slab_ends() {
        use gem_core::land::{LAND, Spot};

        let mut w = gem_core::World::lab_land(LAND);
        let x = w.floor.fitting_stand().0.floor() as i32;
        let y = w.floor.fitting_stand().1.floor() as i32;
        let id = |x: i32, y: i32| (y * w.floor.w + x) as usize;
        let (s, (a, b), roof, top, expected) = [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate()
            .filter_map(|(s, (dx, dy))| {
                let (a, b) = (x + dx, y + dy);
                let i = id(a, b);
                let roof = w.floor.ceil[i];
                let top = w.floor.over[i];
                if roof >= SKY || w.floor.room_at[i] != Spot::Yard as i16 { return None; }
                let mut expected = Vec::new();
                Level::roof_edge(&mut expected, &w.floor.roof_pieces(a, b), (a, b), (s + 2) % 4, roof, top);
                (expected.len() > 1).then_some((s, (a, b), roof, top, expected))
            }).next().expect("a joint in the laid roof beside the fitting stand");

        w.lab_unroof(x, y, x + 1, y + 1);
        for _ in 0..36 { w.step(&gem_core::Input::default()); }
        assert!(w.floor.under_sky(x as f32 + 0.5, y as f32 + 0.5));
        assert!(!w.floor.under_sky(a as f32 + 0.5, b as f32 + 0.5));
        let mut level = Level::default();
        level.build(&w.floor);
        let axis = s % 2;
        let along = 1 - axis;
        let corner = [x as f32, y as f32];
        let edge = corner[axis] + (s >= 2) as u8 as f32;
        let through = |from: f32, to: f32, low: f32, high: f32| from < high - 0.005 && to > low + 0.005;
        let faces: Vec<_> = level.slabs.iter().filter(|q| q.meta[0] & 15 == WALL + s as u8
            && q.pos[axis] == edge
            && through(q.pos[along], q.pos[along] + q.size[0], corner[along], corner[along] + 1.)
            && through(q.pos[2], q.pos[2] + q.size[1], roof, top)).collect();
        assert_eq!(faces.len(), expected.len(), "a generic side must not cover the laid faces");
        for (face, slab) in faces.into_iter().zip(&expected) {
            assert_eq!((face.pos, face.size, face.meta), (slab.pos, slab.size, slab.meta));
        }
    }

    #[test]
    fn the_intact_arcade_ridge_has_physical_step_faces() {
        use gem_core::land::{LAND, Spot};
        use gem_core::pieces::Kind;

        let f = Floor::land(LAND);
        let (x, y) = f.fitting_stand();
        let soffit = f.ceil[f.idx(x, y)];
        let mut level = Level::default();
        level.build(&f);
        let mut seen = 0;
        for y in 1..f.h - 1 { for x in 1..f.w - 1 {
            let low = (y * f.w + x) as usize;
            if f.room_at[low] != Spot::Yard as i16 || f.ceil[low] != soffit { continue; }
            for (s, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
                let high = ((y + dy) * f.w + x + dx) as usize;
                if f.room_at[high] != Spot::Yard as i16 || f.ceil[high] != soffit || f.over[high] <= f.over[low] { continue; }
                let axis = s % 2;
                let along = 1 - axis;
                let corner = [x as f32, y as f32];
                let plane = corner[axis] + (s >= 2) as u8 as f32;
                let faces: Vec<_> = level.slabs.iter().filter(|q| q.meta[0] & 15 == WALL + s as u8
                    && q.pos[axis] == plane
                    && q.pos[along] < corner[along] + 0.995 && q.pos[along] + q.size[0] > corner[along] + 0.005
                    && q.pos[2] >= f.over[low] - 0.005 && q.pos[2] < f.over[high] - 0.005).collect();
                assert!(!faces.is_empty(), "a roof step needs a side at {x},{y}");
                for face in faces {
                    let mid = face.pos[along] + face.size[0] * 0.5;
                    let z = face.pos[2] + face.size[1] * 0.5;
                    let mut point = [plane, plane, z];
                    point[along] = mid;
                    let through = if s >= 2 { GRAIN * 0.5 } else { -GRAIN * 0.5 };
                    point[axis] += through;
                    let slab = f.stands_at(point).expect("physical roof immediately behind the step").0;
                    assert_eq!(slab.kind, Kind::Laid);
                    assert_eq!(face.meta[1], built_of(slab.of) as u8);
                    assert_eq!(face.meta[3], RAW);
                    point[axis] -= 2. * through;
                    assert!(f.stands_at(point).is_none(), "clear air on the low side of the ridge");
                }
                seen += 1;
            }
        } }
        assert!(seen >= 2);
    }

    #[test]
    fn intact_gatehouse_and_lean_to_eaves_show_the_laid_slabs() {
        use gem_core::land::{LAND, Spot};
        use gem_core::pieces::Kind;

        let f = Floor::land(LAND);
        let mut level = Level::default();
        level.build(&f);
        let dirs = [(-1, 0), (0, -1), (1, 0), (0, 1)];
        for spot in [Spot::Gate, Spot::Store] {
            let (x, y, side, roof, top, count) = f.room_at.iter().enumerate().filter(|&(i, room)| {
                *room == spot as i16 && f.tiles[i].open() && f.ceil[i] < SKY
            }).find_map(|(i, _)| {
                let (a, b) = (i as i32 % f.w, i as i32 / f.w);
                let pieces = f.roof_pieces(a, b);
                dirs.into_iter().enumerate().find_map(|(s, (dx, dy))| {
                    let (x, y) = (a - dx, b - dy);
                    let view = (y * f.w + x) as usize;
                    if !f.inside(x, y) || solid(&f, x, y) || f.ceil[view] < SKY || f.ground[view] >= f.ceil[i] { return None; }
                    let mut edges = vec![];
                    Level::roof_edge(&mut edges, &pieces, (a, b), (s + 2) % 4, f.ceil[i], f.over[i]);
                    (!edges.is_empty()).then_some((x, y, s, f.ceil[i], f.over[i], edges.len()))
                })
            }).unwrap_or_else(|| panic!("an intact laid eave at {spot:?}"));
            let (axis, along) = (side % 2, 1 - side % 2);
            let corner = [x as f32, y as f32];
            let inward = if side >= 2 { 1. } else { -1. };
            let plane = corner[axis] + (side >= 2) as u8 as f32;
            let faces: Vec<_> = level.slabs.iter().filter(|q| q.meta[0] & 15 == WALL + side as u8
                && q.pos[axis] == plane
                && q.pos[along] < corner[along] + 1. - 0.005 && q.pos[along] + q.size[0] > corner[along] + 0.005
                && q.pos[2] < top - 0.005 && q.pos[2] + q.size[1] > roof + 0.005).collect();
            assert_eq!(faces.len(), count, "exposed slabs at {spot:?} {x},{y}");
            for face in faces {
                let mut p = [plane, plane, face.pos[2] + face.size[1] * 0.5];
                p[along] = face.pos[along] + face.size[0] * 0.5;
                p[axis] += GRAIN * inward * 0.5;
                let physical = f.stands_at(p).expect("solid material behind the edge face").0;
                assert_eq!((physical.kind, built_of(physical.of) as u8), (Kind::Laid, face.meta[1]));
                assert_eq!(face.meta[3], RAW);
                p[axis] -= GRAIN * inward;
                assert!(f.stands_at(p).is_none());
            }
        }
    }

    #[test]
    fn shaped_outdoor_roofs_draw_the_top_of_their_laid_material() {
        use gem_core::land::Spot;
        let f = Floor::land(gem_core::land::LAND);
        let mut level = Level::default();
        level.build(&f);
        let mut sampled = [0; 3];
        let mut relief = [false; 3];
        for i in (0..f.tiles.len()).filter(|&i| f.cap_shaped(i)) {
            let (kind, material) = if f.room_at[i] == Spot::Gate as i16 { (0, Stuff::Stone) }
                else if f.room_at[i] == Spot::Store as i16 { (1, Stuff::Wood) } else { (2, Stuff::Stone) };
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let pieces = f.roof_pieces(x, y);
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for b in 0..4 { for a in 0..4 {
                let [u, v] = [x as f32 + (a as f32 + 0.5) / 4., y as f32 + (b as f32 + 0.5) / 4.];
                let p = pieces.iter().find(|p| p.from[2] == f.ceil[i] && p.holds([u, v, f.ceil[i]])).unwrap();
                assert_eq!(p.of, material);
                let heights: Vec<_> = level.slabs.iter().filter(|s| s.meta[0] & 15 == FLOOR
                    && s.pos[0] <= u && u < s.pos[0] + s.size[0]
                    && s.pos[1] <= v && v < s.pos[1] + s.size[1] && s.pos[2] > f.ceil[i]).map(|s| s.pos[2]).collect();
                assert_eq!(heights, [p.to[2]], "one physical top at {u},{v}");
                low = low.min(p.to[2]);
                high = high.max(p.to[2]);
                sampled[kind] += 1;
            } }
            relief[kind] |= high - low > 1.5 * GRAIN;
        }
        assert!(sampled[0] > 100 && sampled[1] > 100 && sampled[2] >= 16);
        assert_eq!(relief, [true; 3]);
    }

    use std::collections::BTreeMap;

    #[test]
    fn a_generated_stair_hole_has_no_slab_across_either_mouth() {
        use gem_core::{Input, World, data::Delver};

        let mut world = World::new(0, Delver::ALL[0]).with_breaks();
        let stair = world.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).unwrap();
        let (dx, dy) = stair.out();
        let (x, y) = (stair.x + dx * 0.7, stair.y + dy * 0.7);
        let from = world.floor.place;
        let (exit_x, exit_y) = (world.floor.exit.0.floor() as i32, world.floor.exit.1.floor() as i32);
        let has_slab = |level: &Level, x: i32, y: i32, face: u8| {
            let at = [x as f32 + 0.5, y as f32 + 0.5];
            level.slabs.iter().any(|s| s.meta[0] & 15 == face
                && (s.pos[0]..s.pos[0] + s.size[0]).contains(&at[0])
                && (s.pos[1]..s.pos[1] + s.size[1]).contains(&at[1]))
        };
        let mut upper = Level::default();
        upper.build(&world.floor);
        assert!(has_slab(&upper, exit_x, exit_y, FLOOR), "the intact floor covers the stair shaft");
        world.lab_stand(x, y);
        world.player.room = -2;
        world.player.safe_until = world.time + 1.5;
        world.mobs.clear();
        for t in &mut world.floor.things {
            if matches!(t.kind, ThingKind::Gem | ThingKind::Vein | ThingKind::Nest | ThingKind::Plinth | ThingKind::Lectern) { t.gone = true; }
        }
        world.player.gems = world.toll - 1;
        world.player.keys = 2;
        world.step(&Input { aim: Some((-dy).atan2(-dx)), use_: true, ..Default::default() });
        let hole = *world.links().holes.iter().find(|h| h.over == from).expect("the paid stair opens a shaft");
        assert_eq!(world.floor.place, from);
        let above = world.links().lie(from).under(hole.x, hole.y);
        let below = world.links().lie(hole.under).under(hole.x, hole.y);
        assert_eq!(above, (exit_x, exit_y));
        assert!(upper.build(&world.floor).1, "the current floor rebuilds when the stair opens");
        assert!(!has_slab(&upper, above.0, above.1, FLOOR), "the upper mouth has no floor");

        let saved = World::resume(&world.save_exact()).expect("both floors can be saved");
        for mut world in [world, saved] {
            let mut upper = Level::default();
            let check = |level: &mut Level, floor: &Floor, at: (i32, i32), missing: u8, kept: u8| {
                let verify = |level: &Level| {
                    assert!(!has_slab(level, at.0, at.1, missing), "a slab crosses the aperture at {at:?}");
                    assert!(has_slab(level, at.0, at.1, kept), "the opposite surface at {at:?} was removed");
                };
                level.build(floor);
                verify(level);
                let eye = [at.0 as f32 + 0.5, at.1 as f32 + 0.5];
                while !level.pages.fill(floor, eye, 256) {}
                level.build(floor);
                verify(level);
            };
            check(&mut upper, &world.floor, above, FLOOR, CEILING);
            world.place_within(hole.under, |world| {
                check(&mut Level::default(), &world.floor, below, CEILING, FLOOR);
            }).expect("the lower landing is awake");
        }
    }

    #[test]
    fn stair_lining_has_one_finish_on_each_surface() {
        let f = Floor::generate(5, 1, Default::default());
        let mut level = Level::default();
        assert!(level.build(&f).1);
        let iron = gem_matter::lay::IRON as u8;
        let has = |kind, look| level.slabs.iter().any(|s| s.meta[0] & 15 == kind && s.meta[1] == look && s.program() == Program::Built);
        assert!(has(FLOOR, iron));
        assert!(has(CEILING, iron + CEILINGS));
        assert!((WALL..=5).any(|kind| has(kind, iron)));
        assert!(has(FLOOR, gem_core::map::Biome::Stone as u8) || has(FLOOR, gem_core::map::Biome::Timber as u8));
    }

    #[test]
    fn deck_faces_follow_the_span_even_when_its_material_alone_changes() {
        use gem_core::map::Biome;
        let mut f = Floor::lab_levels(7);
        let mut level = Level::default();
        let k = f.decks.iter().position(|d| d.stuff == Stuff::Stone).unwrap();
        let d = f.decks[k];
        let (x, y) = ((d.tile as i32 % f.w) as f32, (d.tile as i32 / f.w) as f32);
        for (of, look) in [(Stuff::Stone, Biome::Stone), (Stuff::Brick, Biome::Cistern), (Stuff::Bone, Biome::Bone)] {
            f.decks[k].stuff = of;
            assert!(level.build(&f).1);
            let mut sides = 0;
            for slab in &level.slabs {
                let layer = if slab.pos == [x, y, d.top, d.top] && slab.meta[0] == FLOOR { Some(look as u8) }
                    else if slab.pos == [x, y, d.under, d.under] && slab.meta[0] == CEILING { Some(look as u8 + CEILINGS) }
                    else if slab.pos == [x, y, d.under, d.under] && slab.meta[0] == WALL + 2 { Some(look as u8) }
                    else { None };
                if let Some(layer) = layer { assert_eq!(slab.meta[1], layer); sides += 1; }
            }
            assert_eq!(sides, 3, "top, underside and exposed west edge");
        }
        // Adjoining planks cover the exposed edge only while they are level with it.
        let west = (d.tile - 1) as usize;
        let edge = |l: &Level| l.slabs.iter().any(|s| s.pos == [x, y, d.under, d.under] && s.meta[0] == WALL + 2);
        f.lay_boards(x as i32 - 1, y as i32, d.top, 2);
        assert!(level.build(&f).1 && !edge(&level));
        f.lay_deck(west, d.top - 0.5, Stuff::Wood, 2);
        assert!(level.build(&f).1 && edge(&level));
        f.lift_deck(d.tile as usize).unwrap();
        assert!(level.build(&f).1);
        assert!(!level.slabs.iter().any(|s| s.pos == [x, y, d.top, d.top] && s.meta[0] == FLOOR));
    }

    #[test]
    fn pier_faces_follow_the_support_and_go_when_it_goes() {
        use gem_core::map::Biome;
        let mut f = Floor::lab_levels(7);
        let mut level = Level::default();
        let k = f.things.len();
        f.add_thing(ThingKind::Post, 7.5, 6.5, 0);
        let sides = |l: &Level| l.slabs.iter().filter(|s| s.size[0] == 0.5 && s.meta[2] == 4 &&
            (s.pos[0] - 7.5).abs() == 0.25 && (s.pos[1] - 6.5).abs() == 0.25).map(|s| s.meta[1]).collect::<Vec<_>>();
        for (kind, look) in [(ThingKind::Post, Biome::Timber), (ThingKind::Pillar, Biome::Stone)] {
            f.things[k].kind = kind;
            assert!(level.build(&f).1);
            assert_eq!(sides(&level), [look as u8; 4]);
        }
        f.things[k].gone = true;
        assert!(level.build(&f).1);
        assert!(sides(&level).is_empty());
    }

    /// Its kind, and of a wall the same whether it is on the page or not. What hangs under a roof is on it too and is no wall.
    // A cut stair has fractional edges just like a damaged wall. Identify only its own slabs.
    fn flight(l: &Level, f: &Floor) -> Vec<Slab> {
        let mut out = vec![];
        for stair in &l.stairs { stair.lay(f, &mut out); }
        out
    }
    fn same_step(a: &Slab, b: &Slab) -> bool { a.pos == b.pos && a.size == b.size && kind(a) == kind(b) }
    fn kind(s: &Slab) -> u8 { let k = s.meta[0] & 15; if (WALL..WATER).contains(&k) && s.meta[0] & PAGED != 0 && s.pos[3] as u32 & 1 == 1 { k } else { s.meta[0] } }
    /// Every end of every edge, in whole numbers: the corner it belongs to, how high, and how far from it.
    fn ends(s: &Slab) -> [((i32, i32), i32, [i8; 2]); 4] {
        let k = kind(s);
        std::array::from_fn(|c| {
            let (a, b) = ((c & 1) as i32, (c >> 1) as i32);
            let (x, y) = (s.pos[0] as i32, s.pos[1] as i32);
            let (at, z) = if !(WALL..WATER).contains(&k) { ((x + a, y + b), s.pos[2]) } else { (if (k - WALL) % 2 == 0 { (x, y + a) } else { (x + a, y) }, s.pos[2] + (1 - b) as f32 * s.size[1]) };
            (at, ((z + (s.lift[c] >> 1) as f32 / FINE) * 65536.).round() as i32, s.nudge[c])
        })
    }
    /// From one corner of the grid to the next. What lies further back, in a hole, is for `a_hole_in_a_wall_is_closed_all_round`.
    fn in_place(s: &Slab) -> bool { s.pos[0].fract() == 0. && s.pos[1].fract() == 0. && s.size[0] == 1. && ((WALL..WATER).contains(&kind(s)) || s.size[1] == 1.) }
    /// Whatever ends at a corner at some height ends in the same place, and where the way of the corner bends every face is
    /// cut. So no light comes between two of them.
    fn gap(slabs: &[Slab]) -> Option<String> {
        let mut at: BTreeMap<(i32, i32), BTreeMap<i32, [i8; 2]>> = BTreeMap::new();
        let whole = |s: &&Slab| in_place(s);
        for s in slabs.iter().filter(whole) { for (c, z, n) in ends(s) { let was = *at.entry(c).or_default().entry(z).or_insert(n); if was != n { return Some(format!("two ends at {c:?} {z}: {was:?} {n:?}")); } } }
        for s in slabs.iter().filter(whole).filter(|s| (WALL..WATER).contains(&kind(s))) {
            let e = ends(s);
            for (top, foot) in [(e[0], e[2]), (e[1], e[3])] {
                // Any end between these two has to lie on the line between them; if that leans, there must be none.
                for (z, n) in at[&top.0].range(foot.1 + 1..top.1.max(foot.1 + 1)) { if top.2 != foot.2 || *n != top.2 { return Some(format!("an end at {:?} {z} in the way from {} to {}", top.0, foot.1, top.1)); } }
            }
        }
        None
    }

    /// Where the edge of a wall is knocked off its face is cut short, and ends somewhere along the straight edge of the whole face above or below.
    /// Rounded, it is never quite on it: the smithy had a line of pinholes there. So the shorter one reaches a hair over the other.
    #[test]
    fn a_face_that_stops_short_reaches_over_the_edge_of_a_whole_one() {
        let mut met = 0;
        for seed in 1..12 {
            let mut l = Level::default();
            l.build(&Floor::generate(seed, 2, Default::default()));
            let walls = |s: &&Slab| (WALL..WATER).contains(&s.meta[0]) && s.meta[3] == 0;
            // The faces on one side of one tile, one over the other.
            let mut sides: BTreeMap<(u8, i32, i32), Vec<&Slab>> = BTreeMap::new();
            for s in l.slabs.iter().filter(walls) { sides.entry((s.meta[0], s.pos[0].floor() as i32, s.pos[1].floor() as i32)).or_default().push(s); }
            let z = |s: &Slab, c: usize| s.pos[2] + if c < 2 { s.size[1] } else { 0. } + (s.lift[c] >> 1) as f32 / FINE;
            for all in sides.values() { for short in all.iter().filter(|s| s.size[0] > 0.5 && s.size[0] < 1.) {
                let from = if (short.meta[0] - WALL) % 2 == 0 { short.pos[1].fract() } else { short.pos[0].fract() };
                // A course of an unfinished wall runs on under the next tile, in a way of its own.
                if from + short.size[0] > 1.001 { continue; }
                // Its foot on their tops, and its top on their feet, at both its ends: how far it reaches over the one it covers best.
                for (n, top) in [(0, false), (1, false), (0, true), (1, true)] {
                    // Unless the next is cut just as it is: then they are joined corner to corner.
                    let (own, other) = if top { (0, 2) } else { (2, 0) };
                    if all.iter().any(|s| s.pos[..2] == short.pos[..2] && s.size[0] == short.size[0] && [0, 1].iter().all(|k| z(s, other + k) == z(short, own + k))) { continue; }
                    let line = |s: &Slab, c: usize| z(s, c) + (z(s, c + 1) - z(s, c)) * (from + n as f32 * short.size[0]);
                    let over = all.iter().filter(|s| in_place(s)).map(|s| if top { z(short, n) - line(s, 2) } else { line(s, 0) - z(short, 2 + n) }).filter(|o| o.abs() < 0.02).fold(-1f32, f32::max);
                    if over > -1. { met += 1; assert!(over > 0.4 / FINE, "seed {seed}: {:?}, {over}", short.pos); }
                }
            } }
        }
        assert!(met > 100, "{met}");
    }
    /// The hollow behind the great fall is none that a mason made: its walls lean back into the rock, and are closed all the same.
    #[test]
    fn the_hollow_behind_the_fall_is_closed_and_not_square() {
        for seed in [1, 5, 7] {
            let f = gem_core::World::lab_land(seed).floor;
            let mut l = Level::default();
            l.build(&f);
            let inside: Vec<Slab> = l.slabs.iter().copied().filter(|s| (72. ..=82.).contains(&s.pos[0]) && (11. ..15.).contains(&s.pos[1]) && s.pos[2] < 7.).collect();
            assert_eq!(gap(&inside), None, "seed {seed}");
            // One may lean where at least one of its ends touches neither the sky nor the sea. One that has been cut in two is one.
            let deep = |x: i32, y: i32| [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].iter().all(|&(a, b)| solid(&f, a, b) || f.ceil[(b * f.w + a) as usize] < SKY);
            let mut walls: BTreeMap<(i32, i32, u8), bool> = BTreeMap::new();
            for s in inside.iter().filter(|s| (WALL..WATER).contains(&s.meta[0])) {
                let (x, y, k) = (s.pos[0] as i32, s.pos[1] as i32, s.meta[0] - WALL);
                // It stands in a tile with a roof, and its next corner is one to the south or to the east.
                let (tx, ty) = (x - (k == 2) as i32, y - (k == 3) as i32);
                let to = if k % 2 == 0 { (x, y + 1) } else { (x + 1, y) };
                let i = (ty * f.w + tx) as usize;
                if solid(&f, tx, ty) || f.ceil[i] >= SKY || s.pos[2] >= f.ceil[i] || !(deep(x, y) || deep(to.0, to.1)) { continue; }
                // Rock stands behind a wall: where there is ground, it is a step in the floor or in the roof.
                let (ox, oy) = [(tx - 1, ty), (tx, ty - 1), (tx + 1, ty), (tx, ty + 1)][k as usize];
                if !solid(&f, ox, oy) { continue; }
                *walls.entry((x, y, k)).or_default() |= s.nudge != [[0; 2]; 4];
            }
            let bent = walls.values().filter(|b| **b).count();
            println!("seed {seed}: {bent} of {} lean", walls.len());
            assert!(bent * 3 > walls.len() * 2 && bent >= 8, "seed {seed}: {bent} of {} lean", walls.len());
        }
    }
    #[test]
    fn no_light_comes_into_a_cave() {
        for f in (0..60).flat_map(|s| [Floor::cavern(s), Floor::ravine(s).0]) {
            let mut l = Level::default();
            l.build(&f);
            assert_eq!(gap(&l.slabs), None, "seed {}, {}", f.seed, f.rooms[0].name);
            assert!(l.slabs.iter().all(|s| s.meta[3] == 253), "something built in a cave");
        }
    }

    #[test]
    fn no_light_comes_between_faces() {
        let mut crooked = 0;
        for (seed, depth) in gem_asked::among(1..60).flat_map(|s| (1..=gem_core::tuning::FLOORS).map(move |d| (s, d))) {
            let f = Floor::generate(seed, depth, Default::default());
            let mut l = Level::default();
            l.build(&f);
            assert_eq!(gap(&l.slabs), None, "seed {seed} depth {depth}");
            crooked += l.slabs.iter().filter(|s| s.nudge != [[0; 2]; 4]).count();
            if seed == 1 {
                // A face out of its place is seen, whichever it is; but for the few with a corner that nothing else touches.
                let all: Vec<usize> = (0..l.slabs.len()).filter(|&i| { let s = &l.slabs[i]; in_place(s) && s.nudge[0] != [0; 2] && (WALL..WATER).contains(&kind(s)) }).collect();
                // Sixty of them or more, wherever there are so many.
                let all: Vec<usize> = all.iter().copied().step_by((all.len() / 60).clamp(1, 3)).collect();
                let seen = all.iter().filter(|&&i| { l.slabs[i].nudge[0][0] ^= 1; let seen = gap(&l.slabs).is_some(); l.slabs[i].nudge[0][0] ^= 1; seen }).count();
                assert!(all.len() > 20 && seen * 100 >= all.len() * 95, "depth {depth}: {seen} of {} are seen", all.len());
                l.less = 0.5;
                l.build(&f);
                assert_eq!(gap(&l.slabs), None, "half as crooked");
            }
        }
        if gem_asked::all("how many there are of all the seeds") { assert!(crooked > 10_000, "{crooked}"); }
    }

    /// Blocks lie square. So where one is out, the wall about the hole stands upright, and what is crooked beside it still meets it.
    #[test]
    fn a_crooked_wall_that_comes_apart_leaves_no_gap() {
        let mut crooked = 0;
        for seed in gem_asked::among(1..12) {
            let mut w = gem_core::World::new(seed, gem_core::data::Delver::ALL[0]);
            let mut l = Level::default();
            l.build(&w.floor);
            let form = l.form.as_ref().unwrap();
            let leans = |x: i32, y: i32| [0, 1, 2, 3].iter().filter(|c| { let (a, b) = spot(x, y, **c); !form.corner(a, b).plumb() || form.corner(a, b).foot != [0; 2] || form.nick(a, b).is_some() }).count();
            let all: Vec<(i32, i32)> = (1..w.floor.h - 1).flat_map(|y| (1..w.floor.w - 1).map(move |x| (x, y)))
                .filter(|&(x, y)| w.wall_gives(x, y) && leans(x, y) > 1 && [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|d| !solid(&w.floor, x + d.0, y + d.1))).step_by(17).take(4).collect();
            for &(x, y) in &all {
                let ground = w.floor.walls.rev;
                let low = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().filter(|d| !solid(&w.floor, x + d.0, y + d.1)).map(|d| w.floor.ground[((y + d.1) * w.floor.w + x + d.0) as usize]).fold(f32::MAX, f32::min);
                w.lab_blocks_out(x, y, low + 0.9, low + 1.6);
                for _ in 0..40 { w.step(&Default::default()); }
                assert!(l.build(&w.floor).1 && w.floor.walls.rev > ground && crate::masonry::bitten(&w.floor, x, y).is_some(), "seed {seed}: nothing came out at {x} {y}");
                assert_eq!(gap(&l.slabs), None, "seed {seed} at {x} {y}");
                for c in 0..4 { let (a, b) = spot(x, y, c); let c = l.form.as_ref().unwrap().corner(a, b); assert!(c.plumb() && c.foot == [0; 2], "seed {seed}: {a} {b} is crooked"); }
                crooked += 1;
            }
        }
        if gem_asked::all("how many there are of all the seeds") { assert!(crooked > 10, "{crooked}"); }
    }

    /// The four corners of a slab as they are drawn.
    fn drawn(s: &Slab) -> [[f32; 3]; 4] {
        std::array::from_fn(|c| {
            let (a, b) = ((c & 1) as f32, (c >> 1) as f32);
            let [x, y, z] = [s.pos[0], s.pos[1], s.pos[2] + (s.lift[c] >> 1) as f32 / FINE];
            let p = match kind(s) { 2 | 4 => [x, y + a * s.size[0], z + (1. - b) * s.size[1]], 3 | 5 => [x + a * s.size[0], y, z + (1. - b) * s.size[1]], _ => [x + a * s.size[0], y + b * s.size[1], z] };
            [p[0] + s.nudge[c][0] as f32 / UNIT, p[1] + s.nudge[c][1] as f32 / UNIT, p[2]]
        })
    }

    #[test]
    fn an_intact_wall_does_not_draw_a_planned_tear() {
        let mut f = Floor::generate(2, 3, Default::default());
        f.walls.plots = gem_core::bond::plots(&f);
        let t = gem_core::form::torn(&f).into_iter().find(|t| (t.x, t.y, t.side) == (49, 17, 3)).unwrap();
        let original = Form::of(&f).bite(t.x, t.y, t.side).unwrap();
        assert!(original.torn);
        assert!(f.stands_at([49.5, 18.1, 1.75]).is_some());
        let mut level = Level::default();
        level.pages.most = 1;
        level.build(&f);
        assert!(level.form.as_ref().unwrap().bite(t.x, t.y, t.side).is_none());
        assert!(level.slabs.iter().any(|s| s.meta[0] & 15 == WALL + 3 && s.pos[0] == 49. && s.pos[1] == 18.
            && s.pos[2] <= 1.75 && s.pos[2] + s.size[1] >= 1.75));
    }

    #[test]
    fn a_hole_in_a_wall_is_closed_all_round() {
        let mut holes = 0;
        for seed in gem_asked::among(1..30) {
            let mut l = Level::default();
            let f = Floor::generate(seed, 2, Default::default());
            l.build(&f);
            let steps = flight(&l, &f);
            let key = |p: [f32; 3]| p.map(|v| (v * 1024.).round() as i32);
            let (backs, rest): (Vec<&Slab>, Vec<&Slab>) = l.slabs.iter().filter(|s| s.nudge != [[0; 2]; 4] || s.size.contains(&0.) || s.pos[0].fract() + s.pos[1].fract() != 0.).filter(|s| !steps.iter().any(|a| same_step(a, s))).partition(|s| (WALL..WATER).contains(&s.meta[0]) && s.size[0] == 1. && s.pos[0].fract() + s.pos[1].fract() != 0.);
            let sides: Vec<[i32; 3]> = rest.iter().filter(|s| s.size[0] == 0. || s.size[1] == 0.).flat_map(|s| drawn(s)).map(key).collect();
            for s in backs {
                holes += 1;
                for p in drawn(s).map(key) { assert!(sides.iter().any(|q| (0..3).all(|k| (q[k] - p[k]).abs() <= 1)), "seed {seed}: nothing meets the back of a hole at {:?}", p.map(|v| v as f32 / 1024.)); }
            }
        }
        println!("{holes} pieces of wall out of their place on 29 floors");
        if gem_asked::all("how many there are of all the seeds") { assert!(holes > 60, "{holes}"); }
    }

    #[test]
    fn the_roof_reaches_every_wall() {
        let mut gone = 0;
        let seeds = std::iter::once(33).chain(gem_asked::among(1..40).filter(|s| *s != 33));
        for (seed, depth) in seeds.flat_map(|s| [2, 5].map(|d| (s, d))) {
            let mut l = Level::default();
            l.build(&Floor::generate(seed, depth, Default::default()));
            let mut roofs: BTreeMap<(i32, i32), Vec<[[f32; 3]; 4]>> = BTreeMap::new();
            for s in l.slabs.iter().filter(|s| s.meta[0] & 15 == CEILING) { roofs.entry((s.pos[0] as i32, s.pos[1] as i32)).or_default().push(drawn(s)); }
            for s in l.slabs.iter().filter(|s| (WALL..WATER).contains(&s.meta[0]) && s.size[0] == 1. && s.meta[2] & 12 == 12) {
                let c = drawn(s);
                // Only what goes up all the way: nothing of the wall is over it.
                if s.lean[0][0] != 0 || s.lean[0][1] != 0 || c[0][2] <= c[2][2] || c[1][2] <= c[3][2] { continue; }
                // A course that stands out has the roof run on behind it.
                let k = (s.meta[0] - WALL) as usize;
                let back = (s.pos[k % 2] - s.pos[k % 2].round()) * if k < 2 { -1. } else { 1. };
                if back < 0. { continue; }
                gone += (back > 0.) as i32;
                let on = |p: [f32; 3]| (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))).filter_map(|(a, b)| roofs.get(&(s.pos[0] as i32 + a, s.pos[1] as i32 + b))).flatten().any(|r| r.iter().any(|q| (0..3).all(|k| (q[k] - p[k]).abs() < 0.007)));
                for p in [c[0], c[1]] { assert!(on(p), "seed {seed} depth {depth}: the roof ends before the wall at {p:?}"); }
            }
        }
        println!("{gone} pieces of the cornice are gone on 78 floors");
        if gem_asked::all("how many there are of all the seeds") { assert!(gone > 100, "{gone}"); }
    }

    #[test]
    fn what_is_knocked_off_an_edge_leaves_no_gap() {
        let mut nicks = 0;
        for seed in gem_asked::among(1..30) {
            let mut l = Level::default();
            l.build(&Floor::generate(seed, 2, Default::default()));
            let narrow = |s: &&Slab| (WALL..WATER).contains(&s.meta[0]) && s.size[0] > 0. && s.size[0] < 0.4 && s.nudge != [[0; 2]; 4] && s.meta[3] != RAW;
            let all: Vec<(usize, [[f32; 3]; 4])> = l.slabs.iter().enumerate().map(|(i, s)| (i, drawn(s))).collect();
            for (i, s) in l.slabs.iter().enumerate().filter(|(_, s)| narrow(s)) {
                nicks += 1;
                // Each of its corners is a corner of two others at least: the rest of its face or the piece round the edge, and what closes it.
                for p in drawn(s) {
                    let met = all.iter().filter(|(k, c)| *k != i && c.iter().any(|q| (0..3).all(|j| (q[j] - p[j]).abs() < 0.007))).count();
                    assert!(met > 1, "seed {seed}: only {met} meet a nick at {p:?}");
                }
            }
        }
        println!("{nicks} pieces knocked off edges on 29 floors");
        if gem_asked::all("how many there are of all the seeds") { assert!(nicks > 60, "{nicks}"); }
    }

    #[test]
    fn a_bent_floor_costs_what_it_may() {
        let (mut flat, mut bent) = (0, 0);
        for seed in gem_asked::among(1..40) {
            let f = Floor::generate(seed, 3, Default::default());
            let mut l = Level { less: 1., ..Default::default() };
            l.build(&f);
            flat += l.slabs.len();
            l.less = 0.;
            l.build(&f);
            bent += l.slabs.len();
        }
        println!("slabs a floor at depth 3: {} straight, {} crooked, {} bytes each", flat / 39, bent / 39, size_of::<Slab>());
        assert!(bent * 100 < flat * 130, "{flat} {bent}");
    }

    #[test]
    fn nothing_stands_out_of_a_cone() {
        let f = Floor::land(gem_core::land::LAND);
        let mut l = Level::default();
        l.build(&f);
        l.update(&f);
        let tall: Vec<(f32, f32, f32)> = (0..MAP * MAP).filter(|i| l.texels[*i][3] > 0).map(|i| ((i % MAP) as f32, (i / MAP) as f32, l.texels[i][3] as f32 / 8. - 2.)).collect();
        for i in (0..MAP * MAP).step_by(7).filter(|i| l.texels[*i][0] < 128 && l.texels[*i][2] & 64 != 0) {
            let (x, y, foot) = ((i % MAP) as f32, (i / MAP) as f32, (l.texels[i][2] & 63) as f32 / 2. - 2.);
            for (a, b, top) in &tall {
                let far = (((a - x).abs() - 1.).max(0.)).hypot(((b - y).abs() - 1.).max(0.));
                assert!(foot + CONE * far >= top - 0.01, "{x} {y} by {a} {b}: {foot}, {top} at {far}");
            }
        }
    }
    /// What is built and what grew are drawn by two programs, each a run of its own in what is sent.
    #[test]
    fn every_slab_lies_with_those_of_its_program() {
        let of = |f: &Floor| { let mut l = Level::default(); l.build(f); l.slabs.iter().map(|s| (s.program(), s.meta[0])).collect::<Vec<_>>() };
        let land = of(&Floor::land(gem_core::land::LAND));
        assert!(land.is_sorted_by_key(|s| s.0));
        for k in [Program::Built, Program::Land] { assert!(land.iter().any(|s| s.0 == k), "the land has none for {k:?}"); }
        // Nothing below ground asks for the program of open country, not even earth that has come through a wall.
        let below: Vec<_> = gem_asked::among(1..30).map(|seed| of(&Floor::generate(seed, 2, Default::default()))).collect();
        assert!(below.iter().all(|f| f.is_sorted_by_key(|s| s.0) && f.iter().all(|s| s.0 != Program::Land)));
        // Ribs and bosses have the last, and it draws nothing else.
        assert!(below.iter().any(|f| f.iter().any(|s| s.0 == Program::Box)) && below.iter().flatten().all(|s| s.0 != Program::Box || s.1 & PAGED != 0));
        // However high a wall stands: what is on the page says so in the same place as a box.
        for row in 0..32 { assert_eq!((crate::pages::boxed(Cell { cell: 7, row, quarter: 0, turned: true }.code()), crate::pages::boxed(Cell { cell: 7, row, quarter: 0, turned: false }.code())), (false, row >= BOX)); }
        // Whoever digs a cave gets the third.
        let mut f = Floor::generate(1, 2, Default::default());
        f.soil = f.room_at.iter().map(|r| if *r == 2 { Soil::Rock } else { Soil::Built }).collect();
        let dug = of(&f);
        assert!(dug.is_sorted_by_key(|s| s.0) && dug.iter().any(|s| s.0 == Program::Cave) && dug.iter().all(|s| s.0 != Program::Land));
        assert!(land.iter().all(|s| s.1 != WATER || s.0 == Program::Land), "its water has a shore");
        assert!(of(&gem_core::World::lab(5).floor).iter().all(|s| s.0 == Program::Built));
    }
    /// Each water surface carries its surveyed bed to the card. Dry tiles still
    /// draw their own ground, even next to unpaged water.
    #[test]
    fn basin_surfaces_follow_the_bed_and_stop_at_dry_ground() {
        let mut built = gem_core::World::lab(5).floor;
        let (x, y) = (9., 7.);
        let first = built.idx(x, y);
        let next = built.idx(x + 1., y);
        (built.tiles[first], built.tiles[next]) = (Tile::Water, Tile::Floor);
        let mut cave = built.clone();
        cave.soil = vec![Soil::Built; cave.tiles.len()];
        cave.soil[first] = Soil::Rock;

        for (f, program) in [(built, Program::Built), (cave, Program::Cave), (Floor::land(gem_core::land::LAND), Program::Land)] {
            let mut l = Level::default();
            l.build(&f);
            let mut depths = vec![];
            for s in l.slabs.iter().filter(|s| s.meta[0] == WATER) {
                let [x, y, top, bed] = s.pos;
                let i = f.idx(x, y);
                assert_eq!(f.water_at(i).map(snap), Some(top), "{x},{y} {program:?}");
                assert_eq!(f.bed(i), bed, "{x},{y} {program:?}");
                assert!(top > bed);
                depths.push(top - bed);
                if s.program() == Program::Built {
                    assert_eq!(s.meta[1], f.rock_at(x + 0.5, y + 0.5, bed) as u8 + 1);
                }
            }
            if program == Program::Land {
                assert!(depths.iter().any(|d| *d < 0.4) && depths.iter().any(|d| *d > 1.), "a lake with shallows and a deep bed");
            } else {
                let wet = l.slabs.iter().find(|s| s.meta[0] == WATER && s.pos[..2] == [x, y]).unwrap();
                assert_eq!(wet.program(), program);
                assert_eq!(wet.meta[2] & 2, 2, "the east bank is dry");
                assert!(l.slabs.iter().all(|s| s.meta[0] != WATER || s.pos[..2] != [x + 1., y]));
            }
        }
    }

    /// Rays go through a tile on one look when `free_of` in common.wgsl says so, so that may never let them through anything.
    #[test]
    fn one_look_never_misses_what_is_in_the_way() {
        for f in [Floor::land(gem_core::land::LAND), gem_core::World::lab(5).floor, Floor::generate(7, 3, Default::default())] {
            let mut l = Level::default();
            l.tall(true);
            l.build(&f);
            l.update(&f);
            let height = |t: [u8; 4], k: usize| u16::from_be_bytes([t[k], t[k + 1]]) as f32 / FINE - 64.;
            for y in 0..f.h as usize { for x in 0..f.w as usize {
                let (t, k) = (l.texels[y * MAP + x], y * 2 * MAP + x);
                let (ground, ceil, over, solid) = (height(l.highs[k], 0), height(l.highs[k], 2), height(l.highs[k + MAP], 0), t[0] > 127);
                let most = if solid { over } else if t[1] > 0 { ground + t[1] as f32 * 8. / 255. } else { ground - 0.45 };
                let top = t[3] as f32 / 8. - 2.;
                assert!(t[3] == 255 || top >= most - 0.02, "{x} {y}: {top} for {most}");
                assert!(t[3] == 0 || top < most + 0.2, "and is near: {x} {y}: {top} for {most}");
                if solid { continue; }
                assert_eq!(t[2] & 64 != 0, ceil > 90., "{x} {y}");
                if ceil < 90. { assert!((t[2] & 63) as f32 / 2. - 2. <= ceil.max(-2.), "{x} {y}: {ceil}"); }
            } }
        }
    }

    /// The same floor, once what draws it is there: laid again, and nobody takes it for a new one.
    #[test]
    fn heights_are_written_wide_only_until_they_need_not_be() {
        // Every floor has a way somewhere that nobody built. This one is said to be built from end to end.
        let mut f = Floor::generate(7, 3, Default::default());
        f.soil.clear();
        let mut l = Level::default();
        l.tall(true);
        assert_eq!(l.build(&f), (true, true));
        assert!(l.update(&f) && !l.highs.is_empty() && !l.deep);
        l.tall(true);
        assert_eq!(l.build(&f), (false, false));
        l.tall(false);
        assert_eq!(l.build(&f), (false, true));
        assert!(l.update(&f) && l.highs.is_empty());
    }
    /// What a floor is laid with is said beside its kind, and only where it is of what chars.
    #[test]
    fn only_floors_that_char_burn_to_scales() {
        let (mut chars, mut sooty) = (0, 0);
        for (seed, depth) in (1..4).flat_map(|s| (1..=gem_core::tuning::FLOORS).map(move |d| (s, d))) {
            let f = Floor::generate(seed, depth, Default::default());
            let mut l = Level::default();
            l.build(&f);
            let steps = flight(&l, &f);
            for s in l.slabs.iter().filter(|s| s.meta[0] & 15 == FLOOR && s.meta[3] == 0 && s.size[0] * s.size[1] > 0.) {
                let i = f.idx(s.pos[0] + s.size[0] * 0.5, s.pos[1] + s.size[1] * 0.5);
                let [is, next] = if let Some(step) = steps.iter().find(|a| same_step(a, s)) {
                    let look = step.meta[1] as usize;
                    let stuff = if look == gem_matter::lay::IRON { Stuff::Iron }
                    else { gem_core::tread::laid(gem_core::map::Biome::ALL[look]).0 };
                    [stuff.looks().chars; 2]
                } else if let Some(of) = f.lining_at(i).filter(|_| s.pos[2] <= snap(f.ground[i]) + 0.25) {
                    [of.looks().chars; 2]
                } else {
                    let (a, b) = f.border(i).0;
                    [a, b].map(|b| gem_core::tread::laid(b).0.looks().chars)
                };
                assert_eq!((s.meta[0] & CHARS != 0, s.meta[0] & CHARS << 1 != 0), (is, next), "{:?}", s.meta);
                if is { chars += 1 } else { sooty += 1 }
            }
        }
        assert!(chars > 0 && sooty > 0, "{chars} {sooty}");
    }
}
