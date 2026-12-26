//! Running water, as the card gets it: a sheet for every tile of a stream, with a height and a way it runs at each corner; one
//! for every tile's width of a fall, bent as it falls; and the rock beside a fall, which is only made darker. They are built
//! when the water finds another way and lie on the card otherwise (`stream.wgsl`). Where there are none, nothing is drawn.

use crate::fx::Fx;
use crate::gpu::{Gpu, Late, vertices};
use bytemuck::{Pod, Zeroable};
use gem_core::World;
use gem_core::land::SKY;
use gem_core::map::{Floor, Tile};
use gem_core::places::Which;
use gem_core::stream::{Fall, Reach};
use gem_core::tuning::stream::FALLS;
use gem_core::tuning::wet::CELLS;
use gem_matter::bank::runs;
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

#[derive(Default)]
pub struct Streams { key: (Option<Which>, u32, u64), /// When that was. A run begun again on the same land counts from the start.
    time: f32, /// The tiles they run over, what stands on them, and which pools that was read from.
    on: HashSet<u32>, lids: u64, pools: Option<u32>, all: Option<Buffer>, /// How many of each kind there are, in this order.
    pub soaked: u32, pub tops: u32, pub falls: u32 }

const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];

fn place(f: &Floor, r: &Reach) -> (i32, i32) { (r.at as i32 % f.w, r.at as i32 / f.w) }

/// The top of the water on one tile.
fn top(f: &Floor, near: &dyn Fn(i32, i32, f32) -> Option<Reach>, falls: &[Fall], r: &Reach, load: &dyn Fn(i32, i32, f32) -> ([u8; 3], f32), lid: (u32, [u8; 3])) -> Skin {
    let (x, y) = place(f, r);
    let (mut z, mut flow, mut foam, mut slick) = ([r.z; 4], [[0i8; 2]; 4], [0u8; 4], [0u8; 4]);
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
        }
        foam[k] = (rush.clamp(0., 1.) * 255.) as u8;
    }
    let dry = ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| {
        // Over an edge there is no bank to lap at.
        let over = falls.iter().any(|l| (l.lip - r.z).abs() < 0.1 && (l.x - x as f32 - 0.5 - d.0 as f32 * 0.5).hypot(l.y - y as f32 - 0.5 - d.1 as f32 * 0.5) < 0.1);
        let off = x + d.0 <= 0 || y + d.1 <= 0 || x + d.0 >= f.w - 1 || y + d.1 >= f.h - 1 || f.tiles[((y + d.1) * f.w + x + d.0) as usize] == Tile::Water;
        m | ((!over && !off && near(x + d.0, y + d.1, r.z).is_none()) as u8) << k
    });
    // The nearest place water comes down in this pool: rings go out from there.
    let (mx, my) = (x as f32 + 0.5, y as f32 + 0.5);
    let lands = falls.iter().filter(|l| (l.foot - r.z).abs() < 0.3).min_by(|a, b| { let d = |l: &Fall| (l.lands().0 - mx).hypot(l.lands().1 - my); d(a).total_cmp(&d(b)) });
    let drop = lands.map_or([0.; 4], |l| {
        // All of them that lie side by side are one.
        let mates: Vec<(f32, f32)> = falls.iter().filter(|o| o.dir == l.dir && (o.foot - l.foot).abs() < 0.1 && ((o.x - l.x) * l.dir.0 + (o.y - l.y) * l.dir.1).abs() < 0.1).map(|o| o.lands()).collect();
        let n = mates.len() as f32;
        let mid = mates.iter().fold((0., 0.), |a, m| (a.0 + m.0 / n, a.1 + m.1 / n));
        [mid.0, mid.1, if l.dir.0 == 0. { n * 0.5 } else { -n * 0.5 }, l.drop()]
    });
    Skin { at: [x as f32, y as f32, TOP, u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]) as f32], z, drop, flow, foam, meta: [dry, ((r.z - r.bed) * 200.).clamp(0., 255.) as u8, r.pool as u8, slick.iter().any(|s| *s > 0) as u8], slick, lid }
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
        let k = ((x.fract() * CELLS as f32) as i32 + (y.fract() * CELLS as f32) as i32 * CELLS) as u32;
        let l = lids.entry(at).or_default();
        *l = (l.0 | 1 << k, flow.rgb);
    }
    let tops = s.reaches.iter().map(|r| top(f, &near, &s.falls, r, &load, if r.top { (0, [0; 3]) } else { lids.get(&place(f, r)).copied().unwrap_or_default() })).collect();
    let (mut falls, mut soaked) = (vec![], vec![]);
    for l in &s.falls {
        let beside = |k: f32| s.falls.iter().any(|o| (o.x - l.x - l.dir.1 * k).hypot(o.y - l.y + l.dir.0 * k) < 0.1 && (o.lip - l.lip).abs() < 0.3) as u8;
        // The body of it, and in front of that what has come loose.
        for layer in 0..2u8 { falls.push(Skin { at: [l.x, l.y, FALL, layer as f32], z: [l.lip, l.foot, l.throw, 0.5], drop: [l.dir.0, l.dir.1, (2. * l.drop() / 9.).sqrt().max(0.3), 0.], flow: [[0; 2]; 4], foam: [0; 4], meta: [beside(1.) | beside(-1.) << 1, 0, 0, 0], slick: [0; 4], lid: 0 }); }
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
            soaked.push(Skin { at: [px, py, SOAK, 0.], z: [b, a, l.lip, l.foot], drop: [l.dir.0, l.dir.1, k as f32, 0.], flow: [[0; 2]; 4], foam: [0; 4], meta: [0; 4], slick: [0; 4], lid: 0 });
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
        for (_, x, y) in s.falls.iter().flat_map(behind).filter(|p| p.1 >= 1. && p.2 >= 1. && p.1 < f.w as f32 - 1. && p.2 < f.h as f32 - 1.) {
            let i = f.idx(x, y);
            (f.tiles[i].open(), [f.ceil[i], f.ground[i], f.over.get(i).copied().unwrap_or(0.)].map(f32::to_bits)).hash(&mut h);
        }
        let key = (Some(f.which()), s.rev, h.finish());
        let other = self.key != key || w.time < self.time;
        self.time = w.time;
        if other { (self.key, self.pools, self.on) = (key, None, s.reaches.iter().map(|r| r.at).collect()); }
        if self.pools == Some(w.pools.rev) { return other; }
        // In the order they are in, for of two kinds on one tile the last gives the colour.
        let mut h = DefaultHasher::new();
        for c in w.pools.cells.iter().filter(|c| runs(c.stuff) == 0.) {
            let (x, y) = w.pools.spot(c.at);
            if self.on.contains(&((y as i32 * f.w + x as i32) as u32)) { (c.at, c.stuff as u32).hash(&mut h); }
        }
        let was = std::mem::replace(&mut self.lids, h.finish());
        self.pools = Some(w.pools.rev);
        other || was != self.lids
    }
    pub fn frame(&mut self, gpu: &Gpu, world: Option<&World>, fx: &mut Fx, eye: [f32; 3], dt: f32) {
        let Some(w) = world.filter(|w| !w.streams.reaches.is_empty()) else { (self.soaked, self.tops, self.falls, self.key) = (0, 0, 0, Default::default()); return };
        if self.stale(w) {
            let [a, b, c] = build(w);
            (self.soaked, self.tops, self.falls) = (a.len() as u32, b.len() as u32, c.len() as u32);
            let all: Vec<Skin> = a.into_iter().chain(b).chain(c).collect();
            let bytes: &[u8] = bytemuck::cast_slice(&all);
            if self.all.as_ref().is_none_or(|b| b.size() < bytes.len() as u64) { self.all = Some(vertices(&gpu.device, bytes.len())); }
            gpu.queue.write_buffer(self.all.as_ref().expect("just made"), 0, bytes);
        }
        for l in &w.streams.falls { let (x, y) = l.lands(); let d = (x - eye[0]).hypot(y - eye[1]); if d < 18. { fx.cascade((x, y, l.foot), l.dir, l.drop(), dt * (1.3 - d / 18.).min(1.)); } }
    }
    /// Among what is solid, after the floor.
    pub fn draw(&self, p: &mut RenderPass, g: &Gpu) -> u32 {
        let Some(all) = self.all.as_ref().filter(|_| self.tops > 0) else { return 0 };
        p.set_vertex_buffer(0, all.slice(..));
        let mut n = 1;
        if self.soaked > 0 { p.set_pipeline(g.late(Late::Soak)); p.draw(0..6, 0..self.soaked); n += 1; }
        p.set_pipeline(g.late(Late::Stream));
        p.draw(0..6, self.soaked..self.soaked + self.tops);
        if self.falls > 0 { let from = self.soaked + self.tops; p.set_pipeline(g.late(Late::Fall)); p.draw(0..6 * BENDS, from..from + self.falls); n += 1; }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::Stuff;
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
    /// What two tiles have in common they say alike, or there would be a crack in the water.
    #[test]
    fn sheets_meet_at_their_corners() {
        let w = World::lab_falls(1);
        let [soaked, tops, falls] = build(&w);
        assert!(!soaked.is_empty() && tops.len() == w.streams.reaches.len() && falls.len() == 2 * w.streams.falls.len());
        let corners = [(0., 0.), (1., 0.), (0., 1.), (1., 1.)];
        for a in &tops { for b in &tops { for (i, p) in corners.iter().enumerate() { for (j, q) in corners.iter().enumerate() {
            if (a.at[0] + p.0, a.at[1] + p.1) != (b.at[0] + q.0, b.at[1] + q.1) || (a.z[i] - b.z[j]).abs() > FALLS * 0.5 { continue; }
            assert!((a.z[i] - b.z[j]).abs() < 0.021, "{:?} {:?}: {} and {}", a.at, b.at, a.z[i], b.z[j]);
        } } } }
    }
}
