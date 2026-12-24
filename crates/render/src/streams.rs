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
pub struct Streams { key: (Option<Which>, u32, u32, u64), all: Option<Buffer>, /// How many of each kind there are, in this order.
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

fn build(w: &World) -> [Vec<Skin>; 3] {
    let (f, s) = (&w.floor, &w.streams);
    let mut by: std::collections::HashMap<u32, Vec<usize>> = Default::default();
    for (k, r) in s.reaches.iter().enumerate() { by.entry(r.at).or_default().push(k); }
    let near = |x: i32, y: i32, z: f32| by.get(&((y * f.w + x) as u32))?.iter().map(|k| s.reaches[*k]).find(|o| (o.z - z).abs() < FALLS);
    // What most of what is adrift there looks like, and how thick it lies.
    let load = |x: i32, y: i32, z: f32| {
        let here = |k: u32| { let o = &s.reaches[k as usize]; place(f, o) == (x, y) && (o.z - z).abs() < FALLS };
        s.adrift.iter().filter(|a| here(a.on)).max_by(|a, b| a.much.total_cmp(&b.much)).and_then(|a| Some((a.stuff.row().flow?.rgb, a.much / 3.))).unwrap_or_default()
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
        for k in -2..=2i32 {
            let (x, y) = (l.x - l.dir.0 * 0.5 + l.dir.1 * k as f32, l.y - l.dir.1 * 0.5 - l.dir.0 * k as f32);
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
    pub fn frame(&mut self, gpu: &Gpu, world: Option<&World>, fx: &mut Fx, eye: [f32; 3], dt: f32) {
        let Some(w) = world.filter(|w| !w.streams.reaches.is_empty()) else { (self.soaked, self.tops, self.falls, self.key) = (0, 0, 0, Default::default()); return };
        let key = (Some(w.floor.which()), w.streams.rev, w.pools.rev, w.streams.adrift.iter().fold(0, |n, a| (n ^ (a.on as u64) << 8 ^ a.stuff as u64 ^ ((a.much * 8.) as u64) << 40).wrapping_mul(0x100_0000_01b3)));
        if self.key != key {
            self.key = key;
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
