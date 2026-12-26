//! Running water, as the card gets it: a sheet for every tile of a stream, with a height and a way it runs at each corner; one
//! for every tile's width of a fall, bent as it falls; and the rock beside a fall, which is only made darker. They are built
//! when the water finds another way and lie on the card otherwise (`stream.wgsl`). Where there are none, nothing is drawn.

use crate::gpu::{Gpu, Late, vertices};
use crate::level::slips;
use bytemuck::{Pod, Zeroable};
use gem_core::World;
use gem_core::land::SKY;
use gem_core::map::{Floor, Tile};
use gem_core::places::Which;
use gem_core::stream::{Fall, Reach};
use gem_core::swell::Swell;
use gem_core::tuning::stream::FALLS;
use gem_core::tuning::wet::CELLS;
use gem_matter::{Stuff, bank::runs};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use wgpu::*;

/// One piece for `stream.wgsl`, which says what each kind makes of these.
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
#[repr(C)]
pub struct Skin { at: [f32; 4], z: [f32; 4], drop: [f32; 4], flow: [[i8; 2]; 4], foam: [u8; 4], meta: [u8; 4], slick: [u8; 4], lid: u32 }
const TOP: f32 = 0.;
const FALL: f32 = 1.;
const SOAK: f32 = 2.;
/// Tiles a second that a full step of `flow` stands for.
const FAST: f32 = 4.;
/// Strips a fall is bent into. The shader's too.
pub const BENDS: u32 = 10;

/// One lump of falling water for `vs_pours`.
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
#[repr(C)]
pub struct Drops { at: [f32; 4], v: [f32; 4], rgb: [u8; 4], one: [u32; 2], foot: f32 }
/// Blocks to a lump from so near, further off, and from where one sees a whole fall at once. There they are as much bigger.
const EACH: [(f32, u32); 3] = if cfg!(target_arch = "wasm32") { [(14., 9), (32., 6), (f32::MAX, 3)] } else { [(14., 14), (32., 9), (f32::MAX, 5)] };
/// Of so many oblongs each block is laid, for its stepped edge.
const LAID: u32 = if cfg!(target_arch = "wasm32") { 2 } else { 3 };
/// So many of them make a lump at its full thickness.
const FULL: f32 = if cfg!(target_arch = "wasm32") { 8. } else { 11. };

/// Every lump there is, and how many blocks of grains each is drawn as.
fn pours(w: &World, eye: [f32; 3]) -> (Vec<Drops>, u32) {
    // The nearest first: what they hide the card need not look at.
    let mut all: Vec<(f32, &gem_core::spate::Lump)> = w.streams.spate.lumps.iter().map(|l| ((l.at.0 - eye[0]).powi(2) + (l.at.1 - eye[1]).powi(2) + (l.at.2 - eye[2]).powi(2), l)).collect();
    all.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let near = all.first().map_or(f32::MAX, |l| l.0.sqrt());
    let each = EACH.iter().find(|e| near < e.0).map_or(EACH[2].1, |e| e.1);
    // All lumps share one draw. Keep the stepped edges until even the nearest is in the far tier.
    let laid = if near < EACH[1].0 { LAID } else { 1 };
    let wide = (FULL / each as f32).sqrt();
    (all.iter().map(|(_, l)| {
        // As much as there is in it, but a trickle has grains too.
        let much = (l.much / 0.08).cbrt().clamp(0.35, 1.3);
        let c = if l.of == Stuff::Water { [0; 4] } else { let c = gem_core::flakes::colour(l.of); [c[0], c[1], c[2], 190] };
        Drops { at: [l.at.0, l.at.1, l.at.2, wide * much], v: [l.v.0, l.v.1, l.v.2, l.age], rgb: c, one: [l.one, l.broke as u32 | laid << 8], foot: w.streams.at(&w.floor, l.at.0, l.at.1).map_or_else(|| w.floor.ground[w.floor.idx(l.at.0, l.at.1)] - 0.3, |r| r.z) }
    }).collect(), each * laid)
}

/// The top of one tile of water that moves, at the corners of its cells: how high, how white, and how steep each way, a byte each.
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
#[repr(C)]
pub struct Heave { corners: [u32; SIDE * SIDE] }
const SIDE: usize = CELLS as usize + 1;
/// How high and how steep a full byte stands for. The shader's too.
const HIGH: f32 = 0.32;
const STEEP: f32 = 1.2;

/// Every corner between the cells of a swell, row by row, as `Heave` has them: the middle of the wet ones about it. Dry ones count for
/// nothing: the water stands at them as high as beside them.
fn corners(s: &Swell) -> Vec<u32> {
    let (w, row) = (s.w as usize, s.w as usize + 1);
    // How many are wet about it, how high and how white they are in sum, and how many pairs there are each way and how they lean.
    let mut sums = vec![[0f32; 7]; row * (s.h as usize + 1)];
    for (i, by) in s.wet() {
        let i = *i as usize;
        let (up, foam, c) = (s.up[i], s.foam[i], i / w * row + i % w);
        for k in [c, c + 1, c + row, c + row + 1] { let t = &mut sums[k]; t[0] += 1.; t[1] += up; t[2] += foam; }
        if by[1] { let d = s.up[i + 1] - up; for k in [c + 1, c + row + 1] { sums[k][3] += 1.; sums[k][4] += d; } }
        if by[3] { let d = s.up[i + w] - up; for k in [c + row, c + row + 1] { sums[k][5] += 1.; sums[k][6] += d; } }
    }
    let signed = |v: f32| ((v.clamp(-1., 1.) * 127.) as i32 + 128) as u32;
    sums.iter().map(|t| if t[0] == 0. { 0 } else {
        let slope = |n: f32, d: f32| signed(d * CELLS as f32 / n.max(1.) / STEEP);
        signed(t[1] / t[0] / HIGH) | (((t[2] / t[0]) * 255.) as u32) << 8 | slope(t[3], t[4]) << 16 | slope(t[5], t[6]) << 24
    }).collect()
}

/// How wet the rock behind a strip of `SOAK` is, two bits to a cell, and from what height up.
fn drenched(w: &World, s: &mut Skin) {
    let at = (s.at[0] - s.drop[0] * 0.504, s.at[1] - s.drop[1] * 0.504);
    s.lid = 0;
    let Some(side) = w.streams.drench.side(w.floor.idx(at.0, at.1) as u32) else { return };
    (s.z[2], s.z[3]) = (side.foot + side.tall, side.foot);
    for (k, c) in side.wet.iter().enumerate() { s.lid |= ((c * 3.).round() as u32) << (2 * k); }
}

#[derive(Default)]
pub struct Streams { drops: Option<Buffer>, /// Where among the tops those lie that move, and what moves them.
    pools: Vec<(i32, i32)>, heaves: Option<Buffer>, /// Lumps in the air, and blocks to each.
    pub pours: (u32, u32),  key: (Option<Which>, u32, u64), /// When that was. A run begun again on the same land counts from the start.
    time: f32, /// The tiles they run over, what stands on them, and which pools that was read from.
    on: HashSet<u32>, lids: u64, puddles: Option<u32>, all: Option<Buffer>, /// How many of each kind there are, in this order.
    rocks: Vec<Skin>, drench: u32,
    pub soaked: u32, pub tops: u32, pub falls: u32 }

/// In so many steps it is seen to freeze.
const ICES: f32 = 32.;
/// How much of a fall is ice, as it is drawn: whatever is built goes by this and by nothing finer, so that it is known when it is stale.
fn iced(l: &Fall) -> f32 { (l.frozen() * ICES).round() / ICES }

const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];

fn place(f: &Floor, r: &Reach) -> (i32, i32) { (r.at as i32 % f.w, r.at as i32 / f.w) }

/// The two corners of the grid at the ends of an edge a tile wide, by its middle and which way it faces, as the shader counts them.
fn ends((x, y): (f32, f32), dir: (f32, f32)) -> [(i32, i32); 2] { [-0.5, 0.5].map(|k| ((x + dir.1 * k).round() as i32, (y - dir.0 * k).round() as i32)) }
/// Which of those have slipped, for `stream.wgsl`.
fn slid(f: &Floor, at: (f32, f32), dir: (f32, f32)) -> u8 { let [a, b] = ends(at, dir).map(|(x, y)| f.is_land() && slips(f, x, y)); (a as u8) << 2 | (b as u8) << 3 }

/// The top of the water on one tile.
fn top(f: &Floor, near: &dyn Fn(i32, i32, f32) -> Option<Reach>, falls: &[Fall], r: &Reach, load: &dyn Fn(i32, i32, f32) -> ([u8; 3], f32), lid: (u32, [u8; 3])) -> Skin {
    let (x, y) = place(f, r);
    let (mut z, mut flow, mut foam, mut slick, mut gone) = ([r.z; 4], [[0i8; 2]; 4], [0u8; 4], [0u8; 4], 0);
    // The colour is that of the most there is here or beside it, and how much there is runs from corner to corner.
    let rgb = [(0, 0)].iter().chain(&ROUND_US).map(|d| load(x + d.0, y + d.1, r.z)).fold(([0; 3], 0.), |a, b| if b.1 > a.1 { b } else { a }).0;
    let (lid, rgb) = if lid.0 == 0 { (0, rgb) } else { lid };
    for (k, (cx, cy)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
        // Whatever water meets in this corner, but for what lies at the other end of a fall.
        let (mut n, mut h, mut v, mut rush) = (0., 0., (0., 0.), 0f32);
        for (dx, dy) in [(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)] {
            let Some(o) = near(x + dx, y + dy, r.z) else { continue };
            (n, h, v) = (n + 1., h + o.z, (v.0 + o.dir.0 * o.speed, v.1 + o.dir.1 * o.speed));
            rush = rush.max(if o.pool { 0. } else { (o.speed - 1.) * 0.32 });
        }
        z[k] = h / f32::max(n, 1.);
        slick[k] = ([(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)].iter().map(|d| load(x + d.0, y + d.1, r.z).1).sum::<f32>() / 2. * 255.).clamp(0., 255.) as u8;
        let c = |v: f32| (v / f32::max(n, 1.) / FAST * 127.).clamp(-127., 127.) as i8;
        flow[k] = [c(v.0), c(v.1)];
        let (px, py) = ((x + cx) as f32, (y + cy) as f32);
        // It goes white before it goes over, and boils where it comes down.
        for l in falls {
            let (dx, dy) = (px - l.x, py - l.y);
            let (out, side) = (dx * l.dir.0 + dy * l.dir.1, (dx * l.dir.1 - dy * l.dir.0).abs());
            if (r.z - l.lip).abs() < 0.1 && side < 0.6 && out.abs() < 0.1 { rush = rush.max(0.45); }
            // Where it goes over it ends where the rock does.
            if (r.z - l.lip).abs() < 0.1 { for (j, e) in ends((l.x, l.y), l.dir).into_iter().enumerate() { if e == (x + cx, y + cy) && slid(f, (l.x, l.y), l.dir) & 4 << j != 0 { gone |= 2 << k; } } }
        }
        foam[k] = (rush.clamp(0., 1.) * 255.) as u8;
    }
    let dry = ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| {
        // Over an edge there is no bank to lap at.
        let over = falls.iter().any(|l| (l.lip - r.z).abs() < 0.1 && (l.x - x as f32 - 0.5 - d.0 as f32 * 0.5).hypot(l.y - y as f32 - 0.5 - d.1 as f32 * 0.5) < 0.1);
        let off = x + d.0 <= 0 || y + d.1 <= 0 || x + d.0 >= f.w - 1 || y + d.1 >= f.h - 1 || f.tiles[((y + d.1) * f.w + x + d.0) as usize] == Tile::Water;
        m | ((!over && !off && near(x + d.0, y + d.1, r.z).is_none()) as u8) << k
    });
    Skin { at: [x as f32, y as f32, TOP, u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]) as f32], z, drop: [0.; 4], flow, foam, meta: [dry, ((r.z - r.bed) * 200.).clamp(0., 255.) as u8, r.pool as u8 | gone, slick.iter().any(|s| *s > 0) as u8], slick, lid }
}

/// How much of a load is told apart: what drifts gets thinner all the time.
fn eighths(much: f32) -> u32 { (much * 8.) as u32 }
/// The rock behind a fall, tile by tile from side to side: which, and where.
fn behind(l: &Fall) -> impl Iterator<Item = (i32, f32, f32)> { let l = *l; (-2..=2).map(move |k| (k, l.x - l.dir.0 * 0.5 + l.dir.1 * k as f32, l.y - l.dir.1 * 0.5 - l.dir.0 * k as f32)) }

fn build(w: &World) -> [Vec<Skin>; 3] {
    let (f, s) = (&w.floor, &w.streams);
    let mut by: std::collections::HashMap<u32, Vec<usize>> = Default::default();
    for (k, r) in s.reaches.iter().enumerate() { by.entry(r.at).or_default().push(k); }
    let near = |x: i32, y: i32, z: f32| by.get(&((y * f.w + x) as u32))?.iter().map(|k| s.reaches[*k]).find(|o| (o.z - z).abs() < FALLS);
    // What most of what is adrift there looks like, and how thick it lies.
    let load = |x: i32, y: i32, z: f32| {
        let here = |k: u32| { let o = &s.reaches[k as usize]; place(f, o) == (x, y) && (o.z - z).abs() < FALLS };
        s.adrift.iter().filter(|a| here(a.on)).max_by_key(|a| eighths(a.much)).and_then(|a| Some((a.stuff.row().flow?.rgb, eighths(a.much) as f32 / 24.))).unwrap_or_default()
    };
    // What stands on it and does not run, cell by cell: ice, or a crust of slag.
    let mut lids: std::collections::HashMap<(i32, i32), (u32, [u8; 3])> = Default::default();
    for c in w.pools.cells.iter().filter(|c| runs(c.stuff) == 0.) {
        let (x, y) = w.pools.spot(c.at);
        let at = (x.floor() as i32, y.floor() as i32);
        let Some(flow) = c.stuff.row().flow.filter(|_| by.contains_key(&((at.1 * f.w + at.0) as u32))) else { continue };
        let k = ((c.at as i32 % w.pools.w) % CELLS + (c.at as i32 / w.pools.w) % CELLS * CELLS) as u32;
        let l = lids.entry(at).or_default();
        *l = (l.0 | 1 << k, flow.rgb);
    }
    let tops = s.reaches.iter().map(|r| top(f, &near, &s.falls, r, &load, if r.top { (0, [0; 3]) } else { lids.get(&place(f, r)).copied().unwrap_or_default() })).collect();
    let (mut falls, mut soaked) = (vec![], vec![]);
    for l in &s.falls {
        let beside = |k: f32| s.falls.iter().any(|o| (o.x - l.x - l.dir.1 * k).hypot(o.y - l.y + l.dir.0 * k) < 0.1 && (o.lip - l.lip).abs() < 0.3) as u8;
        // How much of it is ice, and at each side as much as half-way to the next.
        let icy = |k: f32| s.falls.iter().find(|o| (o.x - l.x - l.dir.1 * k).hypot(o.y - l.y + l.dir.0 * k) < 0.1 && (o.lip - l.lip).abs() < 0.3).map_or(iced(l), |o| (iced(l) + iced(o)) / 2.);
        let ice = [icy(-1.), iced(l), icy(1.), 0.].map(|v| (v * 255.) as u8);
        // What of it is ice: the body of that, and what hangs before it. What runs is in the air, lump by lump: `Drops`.
        for layer in 0..if ice.iter().any(|v| *v > 0) { 2u8 } else { 0 } { falls.push(Skin { at: [l.x, l.y, FALL, layer as f32], z: [l.lip, l.foot, l.throw, 0.5], drop: [l.dir.0, l.dir.1, (2. * l.drop() / 9.).sqrt().max(0.3), l.much], flow: [[0; 2]; 4], foam: ice, meta: [beside(1.) | beside(-1.) << 1 | slid(f, (l.x, l.y), l.dir), 0, 0, 0], slick: [0; 4], lid: 0 }); }
        // The rock it comes down beside, as far as the spray gets, where there is rock.
        for (k, x, y) in behind(l) {
            if (x < 1. || y < 1.) || x >= f.w as f32 - 1. || y >= f.h as f32 - 1. { continue; }
            // Each strip belongs to the fall it is nearest to.
            if s.falls.iter().any(|o| o != l && { let d = |q: &Fall| (q.x - x).hypot(q.y - y); d(o) < d(l) - 0.01 || (d(o) - d(l)).abs() <= 0.01 && (o.x, o.y) < (l.x, l.y) }) { continue; }
            let i = f.idx(x, y);
            let (a, b) = if !f.tiles[i].open() { (l.foot - 0.4, if f.is_land() { f.ceil[i] } else { l.lip }) } else if f.is_land() && f.ceil[i] < SKY { (f.ceil[i], f.over[i]) } else { (l.foot - 0.4, f.ground[i]) };
            let b = b.min(l.lip + 0.5);
            if b <= a { continue; }
            // Where the edge is, a hair in front of the stone.
            let (px, py) = (x + l.dir.0 * 0.504, y + l.dir.1 * 0.504);
            soaked.push(Skin { at: [px, py, SOAK, 0.], z: [b, a, l.lip, l.foot], drop: [l.dir.0, l.dir.1, k as f32, 0.], flow: [[0; 2]; 4], foam: [0; 4], meta: [slid(f, (px, py), l.dir), 0, 0, 0], slick: [0; 4], lid: 0 });
        }
    }
    [soaked, tops, falls]
}

impl Streams {
    /// Whether they have to be built anew: `build` reads nothing that is not asked for here. Of the pools that is only what stands
    /// on running water, for in rain some puddle is another in nearly every frame; and of the floor the rock behind the falls.
    fn stale(&mut self, w: &World) -> bool {
        let (f, s) = (&w.floor, &w.streams);
        let mut h = DefaultHasher::new();
        for a in &s.adrift { (a.on, a.stuff as u32, eighths(a.much)).hash(&mut h); }
        for l in &s.falls { iced(l).to_bits().hash(&mut h); }
        for (l, (_, x, y)) in s.falls.iter().flat_map(|l| behind(l).map(move |p| (l, p))).filter(|(_, p)| p.1 >= 1. && p.2 >= 1. && p.1 < f.w as f32 - 1. && p.2 < f.h as f32 - 1.) {
            let i = f.idx(x, y);
            (slid(f, (x + l.dir.0 * 0.5, y + l.dir.1 * 0.5), l.dir), f.tiles[i].open(), [f.ceil[i], f.ground[i], f.over.get(i).copied().unwrap_or(0.)].map(f32::to_bits)).hash(&mut h);
        }
        let key = (Some(f.which()), s.rev, h.finish());
        let other = self.key != key || w.time < self.time;
        self.time = w.time;
        if other { (self.key, self.puddles, self.on) = (key, None, s.reaches.iter().map(|r| r.at).collect()); }
        if self.puddles == Some(w.pools.rev) { return other; }
        // In the order they are in, for of two kinds on one tile the last gives the colour.
        let mut h = DefaultHasher::new();
        for c in w.pools.cells.iter().filter(|c| runs(c.stuff) == 0.) {
            let (x, y) = w.pools.spot(c.at);
            if self.on.contains(&((y as i32 * f.w + x as i32) as u32)) { (c.at, c.stuff as u32).hash(&mut h); }
        }
        let was = std::mem::replace(&mut self.lids, h.finish());
        self.puddles = Some(w.pools.rev);
        other || was != self.lids
    }
    pub fn frame(&mut self, gpu: &Gpu, world: Option<&World>, eye: [f32; 3]) {
        let Some(w) = world.filter(|w| !w.streams.reaches.is_empty()) else { (self.soaked, self.tops, self.falls, self.pours, self.key) = (0, 0, 0, (0, 0), Default::default()); return };
        let (drops, each) = pours(w, eye);
        self.pours = (drops.len() as u32, each);
        if !drops.is_empty() {
            let bytes: &[u8] = bytemuck::cast_slice(&drops);
            if self.drops.as_ref().is_none_or(|b| b.size() < bytes.len() as u64) { self.drops = Some(vertices(&gpu.device, bytes.len() * 3 / 2)); }
            gpu.queue.write_buffer(self.drops.as_ref().expect("just made"), 0, bytes);
        }
        let anew = self.stale(w);
        if anew {
            let [a, mut b, c] = build(w);
            // Those that move come first, for they are drawn by themselves.
            let moves = |s: &Skin| s.meta[2] & 1 == 1 && w.streams.swell.has(s.at[0] as i32, s.at[1] as i32);
            b.sort_by_key(|s| !moves(s));
            self.pools = b.iter().take_while(|s| moves(s)).map(|s| (s.at[0] as i32, s.at[1] as i32)).collect();
            (self.soaked, self.tops, self.falls) = (a.len() as u32, b.len() as u32, c.len() as u32);
            self.rocks = a.clone();
            self.drench = w.streams.drench.rev.wrapping_sub(1);
            let all: Vec<Skin> = a.into_iter().chain(b).chain(c).collect();
            let bytes: &[u8] = bytemuck::cast_slice(&all);
            if self.all.as_ref().is_none_or(|b| b.size() < bytes.len() as u64) { self.all = Some(vertices(&gpu.device, bytes.len())); }
            gpu.queue.write_buffer(self.all.as_ref().expect("just made"), 0, bytes);
        }
        // Rock is wet where drops have struck it.
        if self.drench != w.streams.drench.rev && !self.rocks.is_empty() {
            self.drench = w.streams.drench.rev;
            for s in &mut self.rocks { drenched(w, s); }
            gpu.queue.write_buffer(self.all.as_ref().expect("made with them"), 0, bytemuck::cast_slice(&self.rocks));
        }
        // From afar it lies still, and what is on the card is good.
        if !self.pools.is_empty() && (anew || w.streams.swell.off(w.player.x, w.player.y) <= gem_core::tuning::swell::SEEN) {
            let (swell, all) = (&w.streams.swell, corners(&w.streams.swell));
            let now: Vec<Heave> = self.pools.iter().map(|(x, y)| {
                let from = ((y * CELLS - swell.y) * (swell.w + 1) + x * CELLS - swell.x) as usize;
                Heave { corners: std::array::from_fn(|k| all.get(from + k / SIDE * (swell.w as usize + 1) + k % SIDE).copied().unwrap_or(0x8080_0080)) }
            }).collect();
            let bytes: &[u8] = bytemuck::cast_slice(&now);
            if self.heaves.as_ref().is_none_or(|b| b.size() < bytes.len() as u64) { self.heaves = Some(vertices(&gpu.device, bytes.len())); }
            gpu.queue.write_buffer(self.heaves.as_ref().expect("just made"), 0, bytes);
        }
    }
    /// Among what is solid, after the floor.
    pub fn draw(&self, p: &mut RenderPass, g: &Gpu) -> u32 {
        let Some(all) = self.all.as_ref().filter(|_| self.tops > 0) else { return 0 };
        p.set_vertex_buffer(0, all.slice(..));
        let mut n = 1;
        if self.soaked > 0 { p.set_pipeline(g.late(Late::Soak)); p.draw(0..6, 0..self.soaked); n += 1; }
        let still = self.soaked + self.pools.len() as u32;
        if let Some(b) = self.heaves.as_ref().filter(|_| still > self.soaked) {
            let one = size_of::<Skin>() as u64;
            p.set_pipeline(g.late(Late::Heave));
            p.set_vertex_buffer(0, all.slice(self.soaked as u64 * one..));
            p.set_vertex_buffer(1, b.slice(..));
            p.draw(0..6 * (CELLS * CELLS) as u32, 0..still - self.soaked);
            p.set_vertex_buffer(0, all.slice(..));
            n += 1;
        }
        p.set_pipeline(g.late(Late::Stream));
        p.draw(0..6, still..self.soaked + self.tops);
        if self.falls > 0 { let from = self.soaked + self.tops; p.set_pipeline(g.late(Late::Fall)); p.draw(0..6 * BENDS, from..from + self.falls); n += 1; }
        if let Some(b) = self.drops.as_ref().filter(|_| self.pours.0 > 0) { p.set_pipeline(g.late(Late::Pour)); p.set_vertex_buffer(0, b.slice(..)); p.draw(0..6 * self.pours.1, 0..self.pours.0); n += 1; }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_distant_fall_uses_one_rectangle_per_block() {
        use gem_core::spate::Lump;
        use gem_matter::V;
        let mut w = World::lab(7);
        w.streams.spate.lumps = [8., 5.].into_iter().enumerate().map(|(i, x)| Lump {
            at: V(x, 5., 3.), v: V(1., 0., -3.), much: 0.08, of: Stuff::Water, age: 0.5, broke: 1, one: i as u32,
        }).collect();
        // Just inside the boundary the second lump is already far away. The whole draw stays detailed.
        for (distance, tier) in [(2., 0), (EACH[1].0 - 0.5, 1), (EACH[1].0, 2)] {
            let (drops, quads) = pours(&w, [5. - distance, 5., 3.]);
            let blocks = EACH[tier].1;
            let old_vertices = 6 * blocks * LAID;
            assert_eq!(drops.len(), 2);
            assert_eq!(drops[0].one[0], 1);
            for d in &drops {
                assert_eq!(d.at[3], (FULL / blocks as f32).sqrt());
                assert_eq!(d.one[1], 1 | (quads / blocks) << 8);
            }
            if tier == 2 {
                assert_eq!(6 * quads * LAID, old_vertices);
                assert!(6 * quads < old_vertices);
            } else { assert_eq!(6 * quads, old_vertices); }
        }
    }

    /// Streams that are followed, and what is on the card of them.
    #[derive(Default)]
    struct Follows { s: Streams, card: [Vec<Skin>; 3], built: u32 }
    impl Follows {
        fn look(&mut self, w: &World, what: &str) {
            if self.s.stale(w) { self.card = build(w); self.built += 1; }
            for (a, b) in self.card.iter().zip(&build(w)) { assert!(bytemuck::cast_slice::<_, u8>(a) == bytemuck::cast_slice::<_, u8>(b), "{what}: not as it would be built now"); }
        }
        /// So many frames of play. How often they were built anew in that time.
        fn go(&mut self, w: &mut World, frames: u32, what: &str) -> u32 {
            let was = self.built;
            for _ in 0..frames { w.player.lives = 9; w.step(&Default::default()); w.step(&Default::default()); self.look(w, what); }
            println!("{what}: built {} times in {frames} frames", self.built - was);
            self.built - was
        }
    }
    fn put(w: &mut World, stuff: Stuff, x: f32, y: f32) {
        let at = ((y * CELLS as f32) as i32 * w.floor.w * CELLS + (x * CELLS as f32) as i32) as u32;
        w.pools.cells.push(gem_core::wet::Cell { at, stuff, deep: 1., warm: -5., under: None, wet: 0., on: 0. });
        w.pools.rev += 1;
    }
    /// The river goes over an edge that is as crooked as the rock's: both ends of all that falls there slip with it, and so does the
    /// water that comes up to it.
    #[test]
    fn a_river_ends_where_its_rock_does() {
        let mut w = World::lab_land(7);
        let great = |l: &&Fall| l.drop() > 10.;
        // Of what runs there is no sheet: it is in the air, lump by lump. What has frozen is as wide as the river was.
        assert!(build(&w)[2].is_empty());
        for l in &mut w.streams.falls { l.ice = 1.; }
        let [_, tops, falls] = build(&w);
        assert!(w.streams.falls.iter().filter(great).count() >= 6);
        for l in w.streams.falls.iter().filter(great) {
            let own = falls.iter().find(|s| (s.at[0], s.at[1], s.at[3]) == (l.x, l.y, 0.)).expect("it is drawn");
            assert_eq!(own.meta[0] & 12, 12, "a square end at {}, {}", l.x, l.y);
            // It faces south: the two southern corners of the tile it comes from.
            let up = tops.iter().find(|s| (s.at[0] + 0.5, s.at[1] + 1.) == (l.x, l.y) && (s.z[2] - l.lip).abs() < 0.2).expect("water before the edge");
            assert_eq!(up.meta[2] >> 1, 12, "the water before {}, {} ends elsewhere", l.x, l.y);
        }
    }
    /// Through fair weather, rain, frost and thaw, with something poured in and something in the way, the card has what a new one
    /// would have. And while only puddles come and go nothing is built.
    #[test]
    fn streams_that_are_followed_are_as_good_as_new_ones() {
        use gem_core::sky::Weather;
        let mut w = World::lab_land(7);
        w.mobs.clear();
        let mut f = Follows::default();
        f.look(&w, "at first");
        // The water has not gone round the slabs of a ford yet, which are laid in it after it has found its way.
        let rev = w.streams.rev;
        assert_eq!(f.go(&mut w, 60, "at rest"), w.streams.rev - rev);
        let rain = Weather { hour: 13., cloud: 1., rain: 1., wind: 2., warm: 12., ..Default::default() };
        w.sky.fix(Some(rain));
        let puddles = w.pools.rev;
        assert_eq!(f.go(&mut w, 300, "rain"), 0);
        assert!(w.pools.rev > puddles + 50, "it made no puddles");
        let r = *w.streams.reaches.iter().rev().find(|r| !r.top && !r.pool && r.to.is_some()).expect("a tile it runs over");
        let (x, y) = ((r.at as i32 % w.floor.w) as f32 + 0.5, (r.at as i32 / w.floor.w) as f32 + 0.5);
        w.lab_pour(Stuff::Oil, x, y);
        assert!(!w.streams.adrift.is_empty() && f.go(&mut w, 60, "oil goes along") > 1);
        w.sky.fix(Some(Weather { rain: 0., warm: -20., ..rain }));
        f.go(&mut w, 300, "frost");
        w.sky.fix(Some(Weather { rain: 0., warm: 25., ..rain }));
        f.go(&mut w, 300, "thaw");
        let rev = w.streams.rev;
        w.floor.add_thing(gem_core::map::ThingKind::Statue, x, y, 0);
        assert!(f.go(&mut w, 60, "a statue in the way") > 0 && w.streams.rev > rev);
    }
    /// What stands on the water counts at once, and so does the rock beside a fall. What lies on the bank does not.
    #[test]
    fn a_lid_or_a_hole_beside_a_fall_is_seen_at_once() {
        let mut w = World::lab_falls(1);
        let mut f = Follows::default();
        let mut now = |w: &World, what: &str| { let was = f.built; f.look(w, what); f.built > was };
        assert!(now(&w, "at first") && !now(&w, "again"));
        let on: HashSet<u32> = w.streams.reaches.iter().map(|r| r.at).collect();
        let mid = |i: u32| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5);
        let wet = mid(w.streams.reaches.iter().find(|r| !r.top).expect("a tile it runs over").at);
        let dry = mid((0..w.floor.tiles.len() as u32).find(|i| w.floor.tiles[*i as usize].open() && !on.contains(i)).expect("a bank"));
        for stuff in [Stuff::Water, Stuff::Ice] { put(&mut w, stuff, dry.0, dry.1); assert!(!now(&w, "on the bank")); }
        for (stuff, by) in [(Stuff::Ice, 0.), (Stuff::Clinker, 0.25)] { put(&mut w, stuff, wet.0 + by, wet.1); assert!(now(&w, "on the water"), "{stuff:?}"); }
        let n = w.pools.cells.len();
        w.pools.cells.swap(n - 1, n - 2);
        w.pools.rev += 1;
        now(&w, "two kinds on one tile, the other way about");
        w.pools.cells.truncate(n - 2);
        w.pools.rev += 1;
        assert!(now(&w, "gone from the water"));
        let l = w.streams.falls[0];
        let (_, x, y) = behind(&l).find(|p| !w.floor.tile(p.1, p.2).open()).expect("rock beside it");
        let i = w.floor.idx(x, y);
        (w.floor.tiles[i], w.floor.ground[i], w.floor.ceil[i]) = (Tile::Floor, l.foot, SKY);
        assert!(now(&w, "dug away beside the fall"));
        w.floor.made_anew();
        assert!(now(&w, "made anew"));
        // The same land again, from its beginning.
        w.time = -1.;
        assert!(now(&w, "another run"));
    }
    /// The rock a river comes down before is wet from its lip to its foot, and dries when nothing comes any more.
    #[test]
    fn rock_behind_a_fall_is_wet_as_long_as_it_runs() {
        let mut w = World::lab_land(7);
        // Behind every fall higher than a step.
        let behind = |w: &World| -> Vec<Skin> { build(w)[0].iter().filter(|s| s.drop[2] == 0. && s.z[2] - s.z[3] >= 1.).copied().collect() };
        let wet = |w: &World| behind(w).into_iter().filter(|s| { let mut s = *s; drenched(w, &mut s); s.lid & 15 > 0 && s.lid >> 28 > 0 }).count();
        for _ in 0..60 { w.step(&Default::default()); }
        let (n, of) = (wet(&w), behind(&w).len());
        println!("{n} of {of} are wet from top to bottom");
        assert!(of >= 6 && n == of);
        let was = behind(&w);
        w.floor.springs.clear();
        for _ in 0..60 * 60 { w.player.lives = 9; w.step(&Default::default()); }
        assert!(was.into_iter().all(|mut s| { drenched(&w, &mut s); s.lid == 0 }));
    }
    /// What two tiles have in common they say alike, or there would be a crack in the water.
    #[test]
    fn sheets_meet_at_their_corners() {
        let mut w = World::lab_falls(1);
        assert!(build(&w)[2].is_empty());
        for l in &mut w.streams.falls { l.ice = 1.; }
        let [soaked, tops, falls] = build(&w);
        assert!(!soaked.is_empty() && tops.len() == w.streams.reaches.len() && falls.len() >= 2 * w.streams.falls.len());
        let corners = [(0., 0.), (1., 0.), (0., 1.), (1., 1.)];
        for a in &tops { for b in &tops { for (i, p) in corners.iter().enumerate() { for (j, q) in corners.iter().enumerate() {
            if (a.at[0] + p.0, a.at[1] + p.1) != (b.at[0] + q.0, b.at[1] + q.1) || (a.z[i] - b.z[j]).abs() > FALLS * 0.5 { continue; }
            assert!((a.z[i] - b.z[j]).abs() < 0.021, "{:?} {:?}: {} and {}", a.at, b.at, a.z[i], b.z[j]);
        } } } }
    }
}
