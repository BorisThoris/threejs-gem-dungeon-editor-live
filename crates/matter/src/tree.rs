//! Trees as they are grown (`grow`) and what they are made of: grains laid round the skeleton, each knowing its node. Bark goes
//! round the wood in rings, ridged; a twig is a string of grains; leaves hang in tufts on the twigs they grew from, and are held
//! by those and by nothing else, so that a bough that is cut takes its own with it and no others.
//!
//! No crown is a shape. It is what the boughs reached.

use crate::same::Same;
use crate::same::Alike;
use crate::grow::*;
use crate::grain::Blueprint;
use crate::palette::Ramp;
use crate::space::*;
use crate::{Figure, NONE as NOBODY, Part, Plan, Section, Slot, Stuff, Zone};

/// One grain of it, before it is a `Slot`.
#[derive(Clone, Copy)]
pub(crate) struct Laid { pub at: V, pub normal: V, /// The node it is on, and so its bough and section.
    pub node: u32, pub rgb: [u8; 3], pub stuff: Stuff, /// Against the finest of them.
    pub big: f32, /// It is seen from both sides, and light comes through.
    pub thin: bool, pub zone: Zone, /// Inside, where nobody sees it until it is cut open.
    pub core: bool }
pub(crate) struct Tree { pub bones: Skeleton, pub laid: Vec<Laid>, /// Who holds whom, both ways.
    pub near: Vec<[u16; 6]> }

/// How its leaves sit.
#[derive(Clone, Copy)]
pub struct Leaves { pub ramp: Ramp, /// How far from each other the sprays are, how wide, and how flat.
    pub apart: f32, pub wide: (f32, f32), pub flat: f32, /// Tufts in a spray and leaves in a tuft, and how wide a tuft is.
    pub tufts: usize, pub each: usize, pub tuft: f32, /// How they hang: down is less than 0.
    pub hang: f32, pub big: f32, /// Twigs that carry so many or fewer have leaves.
    pub on: u32, /// Bunches of flowers among them.
    pub flowers: usize }
#[derive(Clone, Copy)]
pub struct Bark { pub ramp: Ramp, pub twig: Ramp, pub ridges: f32, pub deep: f32, /// White, with dark marks across.
    pub birch: bool, /// How thick its foot is against its trunk, and how high that goes.
    pub flare: f32, pub high: f32, /// How coarse it is, against others.
    pub big: f32 }

/// How wide a leaf is that is a needle: `Slot::big` below one, and then it is long and points the way it faces.
pub const NEEDLE: f32 = 0.75;
/// A grain of bark.
pub const FINE: f32 = 1.3 / 24.;
const GAP: f32 = 1.12;
const ROW: f32 = 0.87;
const HOLDS: usize = 6;
/// What is thicker than so many grains to either side is wood all through, and how far apart those inside are.
const SOLID: f32 = 2.2;
const HEART_GAP: f32 = 1.68;
const HEART: Ramp = &[0x8a6238, 0xa87c48, 0xc49a5e, 0xd9b87c];

fn bytes(c: u32) -> [u8; 3] { [(c >> 16) as u8, (c >> 8) as u8, c as u8] }
/// A step of a ramp, 0 to 1, with halves between.
fn shade(ramp: Ramp, k: f32) -> [u8; 3] {
    let n = (ramp.len() * 2 - 2) as f32;
    let i = (k.clamp(0., 1.) * n + 0.5) as usize;
    let (a, b) = (bytes(ramp[i / 2]), bytes(ramp[i.div_ceil(2)]));
    [0, 1, 2].map(|i| ((a[i] as u16 + b[i] as u16) / 2) as u8)
}
/// Lumps round and along something: `u` goes round once from 0 to 1 and meets itself.
fn lumps(seed: u32, u: f32, round: i32, z: f32) -> f32 {
    let x = (u - u.floor()) * round as f32;
    let (i, j) = (x.floor(), z.floor());
    let (a, b) = (x - i, z - j);
    let (a, b) = (a * a * (3. - 2. * a), b * b * (3. - 2. * b));
    let h = |i: i32, j: i32| hash2(i.rem_euclid(round), j, seed);
    let (i, j) = (i as i32, j as i32);
    lerp(lerp(h(i, j), h(i + 1, j), a), lerp(h(i, j + 1), h(i + 1, j + 1), a), b)
}

struct Laying { laid: Vec<Laid>, near: Vec<[u16; 6]>, held: Vec<u8> }
impl Laying {
    fn put(&mut self, g: Laid) -> usize { self.laid.push(g); self.near.push([NOBODY; HOLDS]); self.held.push(0); self.laid.len() - 1 }
    fn tie(&mut self, a: usize, b: usize) -> bool {
        if a == b || self.held[a] as usize >= HOLDS || self.held[b] as usize >= HOLDS || self.near[a].contains(&(b as u16)) { return false; }
        self.near[a][self.held[a] as usize] = b as u16; self.near[b][self.held[b] as usize] = a as u16;
        self.held[a] += 1; self.held[b] += 1;
        true
    }
    /// To the nearest of these that has a hand free; `spare`: that many it must keep.
    fn hang(&mut self, i: usize, on: std::ops::Range<usize>, spare: usize) -> bool {
        let p = self.laid[i].at;
        let best = on.filter(|j| *j != i && self.held[*j] as usize + spare < HOLDS).map(|j| { let d = self.laid[j].at - p; (d.dot(d), j) }).min_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        best.is_some_and(|b| self.tie(i, b.1))
    }
}

impl Laying {
    /// Whatever hangs on nothing is hung on the nearest that holds.
    fn whole(&mut self) {
        let mut seen = vec![false; self.laid.len()];
        fn flood(near: &[[u16; HOLDS]], seen: &mut [bool], from: usize) { let mut todo = vec![from]; seen[from] = true; while let Some(i) = todo.pop() { for j in near[i] { if j != NOBODY && !std::mem::replace(&mut seen[j as usize], true) { todo.push(j as usize); } } } }
        if seen.is_empty() { return; }
        flood(&self.near, &mut seen, 0);
        for i in 0..self.laid.len() {
            if seen[i] || self.held[i] as usize >= HOLDS { continue; }
            let p = self.laid[i].at;
            let best = (0..self.laid.len()).filter(|j| seen[*j] && (self.held[*j] as usize) < HOLDS).map(|j| { let d = self.laid[j].at - p; (d.dot(d), j) }).min_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
            if best.is_some_and(|b| self.tie(i, b.1)) { flood(&self.near, &mut seen, i); }
        }
    }
}

/// Lays the grains. The skeleton has been thickened.
pub(crate) fn lay(seed: u32, bones: Skeleton, bark: Bark, leaves: Option<Leaves>) -> Tree {
    let nodes = &bones.nodes;
    let mut l = Laying { laid: vec![], near: vec![], held: vec![] };
    let zone = |n: &Node| if n.bough == 0 { if n.run < 0.6 { Zone::Heart } else { Zone::Torso } } else if n.bough % 2 == 0 { Zone::ArmL } else { Zone::ArmR };
    // The grains of each node, which are one ring after the other, and the last ring of it.
    let mut rows: Vec<(std::ops::Range<usize>, std::ops::Range<usize>, V)> = Vec::with_capacity(nodes.len());
    rows.push((0..0, 0..0, v(1., 0., 0.)));
    let mut hearts: Vec<std::ops::Range<usize>> = Vec::with_capacity(nodes.len());
    hearts.push(0..0);
    for (i, n) in nodes.iter().enumerate().skip(1) {
        let f = nodes[n.from as usize];
        let along = n.at - f.at;
        let long = along.len();
        let to = along.norm();
        // Round it from the same side as the one before, so that nothing twists.
        let x = { let was = rows[n.from as usize].2; let x = was - to * was.dot(to); if x.dot(x) < 1e-4 { beside(to).0 } else { x.norm() } };
        let y = to.cross(x);
        let fork = f.bough != n.bough || f.order != n.order;
        let big = if n.bough == 0 || n.r < 0.06 { 1. } else { 1.25 } * if n.r < 0.035 { 1. } else { bark.big };
        let s = FINE * GAP * big;
        let (ra, rb) = (if fork { n.r } else { f.r }, n.r);
        let from = l.laid.len();
        let mut last = rows[n.from as usize].1.clone();
        // The last of the wood inside it, or of what it stands on.
        let mut heart = if fork { 0..0 } else { hearts[n.from as usize].clone() };
        let steps = ((long / (s * ROW)) + 0.5).larger(1.) as usize;
        for k in 0..steps {
            let u = (k as f32 + 1.) / steps as f32;
            let mid = f.at + along * u;
            let mut r = lerp(ra, rb, u);
            let run = f.run + long * u;
            // Inside what it grew out of there is nothing of it to be seen.
            if fork && long * u < f.r * 0.8 { continue; }
            let up = 1. - run / bark.high.larger(1e-3);
            let flare = if n.bough == 0 && up > 0. { up * up } else { 0. };
            r *= 1. + bark.flare * 0.45 * flare;
            let begin = l.laid.len();
            if r < s * 0.42 {
                // A twig: one after the other.
                let rgb = shade(bark.twig, 0.1 + 0.3 * hash(seed ^ (i * 7 + k) as u32));
                l.put(Laid { at: mid, normal: (v(0., 0., 1.) - to * to.2).norm(), node: i as u32, rgb, stuff: Stuff::Wood, big, thin: true, zone: zone(n), core: false });
            } else {
                let many = ((std::f32::consts::TAU * r / s) + 0.5).larger(3.) as usize;
                let shift = if (k + i) % 2 == 0 { 0.5 } else { 0. };
                for j in 0..many {
                    let a = (j as f32 + shift) / many as f32;
                    let (c, z) = turns(a);
                    let out = x * c + y * z;
                    // Ridges run up it, wander, and part.
                    let round = ((bark.ridges * r / 0.25) as i32).max(3);
                    let ridge = lumps(seed ^ 5, a + 0.03 * lumps(seed ^ 6, a, 5, run * 1.7), round, run * 2.6);
                    let fine = lumps(seed ^ 7, a, round * 2, run * 9.);
                    let mut rr = r * (1. + bark.deep * (ridge - 0.5));
                    if flare > 0. { let lobe = lumps(seed ^ 9, a, 5, 0.3); let lobe = lobe * lobe; rr += r * bark.flare * 2.6 * flare * up * lobe; }
                    let mut k01 = 0.12 + 0.62 * ridge + 0.22 * (fine - 0.5);
                    if bark.birch {
                        let mark = lumps(seed ^ 11, a, 3, run * 11.);
                        let scar = lumps(seed ^ 12, a, 3, run * 2.2);
                        k01 = if mark > 0.77 || scar > 0.86 { 0.12 } else { 0.78 + 0.22 * fine };
                        if run < 0.7 { k01 *= 0.35 + 0.65 * run / 0.7 * (0.6 + 0.6 * ridge); }
                    }
                    let mut rgb = shade(bark.ramp, k01 + 0.08 * out.2);
                    let mut stuff = Stuff::Wood;
                    // Moss on the north side, more of it low down.
                    let north = -out.1 * 0.9 + out.2 * 0.5 - run * 0.16 + 0.9 * (lumps(seed ^ 13, a, 6, run * 4.) - 0.5);
                    if north > 0.6 && n.r > 0.11 { rgb = shade(MOSSY, 0.12 + 0.5 * fine + 0.2 * out.2); stuff = Stuff::Creeper; }
                    l.put(Laid { at: mid + out * (rr - 0.3 * s), normal: out, node: i as u32, rgb, stuff, big, thin: false, zone: zone(n), core: false });
                }
                let ring = begin..l.laid.len();
                for j in ring.clone() { let next = if j + 1 == ring.end { ring.start } else { j + 1 }; l.tie(j, next); }
            }
            let ring = begin..l.laid.len();
            // Every grain to the ring below; and if that is a thicker thing, as many of them as there are.
            for j in ring.clone() { if !last.is_empty() { l.hang(j, last.clone(), if ring.len() < last.len() { 0 } else { 1 }); } }
            // The wood inside: ring in ring, every other row, each held by the one round it and by the row below.
            let inside = r * (1. - bark.deep * 0.5) - s * 1.2;
            if r > s * SOLID && k % 2 == 0 {
                let (wide, first) = (s * HEART_GAP, l.laid.len());
                let mut outer = ring.clone();
                for m in 0..(inside / wide + 1.) as usize {
                    let rr = (inside - m as f32 * wide).larger(0.);
                    let many = if rr < wide * 0.4 { 1 } else { ((std::f32::consts::TAU * rr / wide) + 0.5).larger(3.) as usize };
                    let begin = l.laid.len();
                    for j in 0..many {
                        let (c, z) = turns((j as f32 + 0.5 * (m % 2) as f32) / many as f32);
                        // It shows its years.
                        let rgb = shade(HEART, if m % 2 == 0 { 0.75 } else { 0.35 } + 0.2 * hash(seed ^ (i * 131 + k * 17 + m * 5 + j) as u32));
                        l.put(Laid { at: mid + (x * c + y * z) * rr, normal: V::default(), node: i as u32, rgb, stuff: Stuff::Wood, big: 1., thin: false, zone: zone(n), core: true });
                    }
                    let own = begin..l.laid.len();
                    for j in own.clone() { l.hang(j, outer.clone(), 0); }
                    if many > 1 { for j in own.clone() { let next = if j + 1 == own.end { own.start } else { j + 1 }; l.tie(j, next); } }
                    outer = own;
                }
                let all = first..l.laid.len();
                for j in all.clone() { if !heart.is_empty() { l.hang(j, heart.clone(), 0); } }
                heart = all;
            }
            last = ring;
        }
        if last.is_empty() || from == l.laid.len() { last = rows[n.from as usize].1.clone(); }
        rows.push((from..l.laid.len(), last, x));
        hearts.push(heart);
    }
    if let Some(q) = leaves { leaf(seed, nodes, &mut l, &rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>(), q); }
    l.whole();
    Tree { laid: l.laid, near: l.near, bones }
}
const MOSSY: Ramp = &[0x24351f, 0x3b5527, 0x5c7a30, 0x86a03e, 0xb3c257];

/// Tufts of leaves on the twigs.
fn leaf(seed: u32, nodes: &[Node], l: &mut Laying, rings: &[std::ops::Range<usize>], q: Leaves) {
    let mut dice = Dice::new(seed ^ 0x1eaf);
    // Sprays: on every twig that is far enough from the last one.
    let mut sprays: Vec<(usize, V, f32)> = vec![];
    for (i, n) in nodes.iter().enumerate().rev() {
        if n.tips > q.on || n.bough == 0 && n.tips > 2 || rings[i].is_empty() { continue; }
        let near = q.apart * dice.between(0.7, 1.25);
        if sprays.iter().any(|s| { let d = s.1 - n.at; d.dot(d) < near * near }) { continue; }
        sprays.push((i, n.at, dice.between(q.wide.0, q.wide.1)));
    }
    let first = l.laid.len();
    // How much is where, to know how dark it is there.
    const CELL: f32 = 0.22;
    const N: i32 = 56;
    let mut thick = vec![0f32; (N * N * N) as usize];
    let cell = |p: V| { let k = |x: f32| (x / CELL).floor() as i32; let (x, y, z) = (k(p.0) + N / 2, k(p.1) + N / 2, k(p.2)); if (0..N).contains(&x) && (0..N).contains(&y) && (0..N).contains(&z) { Some((z * N * N + y * N + x) as usize) } else { None } };
    // For each leaf, how high in its spray, and its tuft's own shade.
    let mut own: Vec<(f32, f32)> = vec![];
    for &(i, mid, wide) in &sprays {
        let out = (nodes[i].at - nodes[nodes[i].from as usize].at).norm();
        for t in 0..q.tufts {
            let b = if t == 0 { V::default() } else { dice.ball() };
            // Fewer beneath.
            let b = v(b.0, b.1, if b.2 < -0.2 && dice.roll() < 0.6 { -b.2 } else { b.2 });
            let far = b.0 * b.0 + b.1 * b.1;
            let at = mid + v(b.0 * wide, b.1 * wide, b.2 * wide * q.flat + q.hang * far * wide) + out * (0.25 * wide);
            let lean = (b + v(0., 0., 0.55) + out * 0.3).norm();
            let tone = dice.off(1.);
            let begin = l.laid.len();
            let each = q.each - (dice.roll() * 0.5 * q.each as f32) as usize;
            // Fine and many at the rim of a spray, where they are seen against the sky; few and coarse in its heart.
            let rim = far + b.2 * b.2 > 0.3;
            let needles = q.big < 1.;
            let (each, big) = if rim { (each + each / 3, q.big.smaller(1.)) } else { (each.div_ceil(2), if needles { q.big } else { q.big + 0.25 }) };
            for _ in 0..each {
                let o = dice.ball();
                let p = at + v(o.0, o.1, o.2 * 0.55 + q.hang * 0.6 * (o.0 * o.0 + o.1 * o.1)) * q.tuft;
                if p.2 < 0.15 { continue; }
                // A needle points away from its twig and on along it, a leaf lies to the light.
                let normal = if needles { (out * 0.7 + b * 0.8 + o * 0.8 + v(0., 0., 0.15)).norm() } else { (lean + o * 0.5 + dice.ball() * 0.35).norm() };
                let j = l.put(Laid { at: p, normal, node: i as u32, rgb: [0; 3], stuff: Stuff::Leaf, big, thin: true, zone: Zone::Loose, core: false });
                own.push(((p.2 - mid.2) / wide.larger(0.05), tone));
                if let Some(c) = cell(p) { thick[c] += 1.; }
                // The first of a tuft hangs on the twig, or, if that is full, on what hangs there; the rest on those before.
                if j == begin { if !l.hang(j, rings[i].clone(), 0) { let a = rings[i].start; let mut k = l.near[a][0] as usize; let mut tries = 0; while !l.tie(j, k) { k = l.near[k][tries % HOLDS] as usize; if k == NOBODY as usize { k = l.near[a][tries % HOLDS] as usize; } tries += 1; if tries > 64 { let end = j; l.hang(j, 0..end, 0); break; } } } }
                else { l.hang(j, begin..j, 1); }
            }
        }
    }
    // Light: from straight above, from the sides, and from the south, less for every leaf on the way.
    let most = q.each as f32 * 0.8;
    let ways = [(v(0., 0., 1.), 0.34), (v(0.7, 0., 0.7), 0.13), (v(-0.7, 0., 0.7), 0.13), (v(0., 0.7, 0.7), 0.2), (v(0., -0.7, 0.7), 0.1), (v(0.9, 0.4, 0.1), 0.05), (v(-0.9, 0.4, 0.1), 0.05)];
    let lit = |p: V| ways.iter().map(|(w, much)| { let in_way: f32 = (1..9).filter_map(|k| cell(p + *w * (k as f32 * CELL))).map(|c| thick[c]).sum(); much / (1. + in_way / most) }).sum::<f32>();
    // The wood in among them stands in the same shade, or it shines out of the crown in scraps.
    for g in l.laid[..first].iter_mut().filter(|g| !g.core) { let k = 0.38 + 0.62 * lit(g.at).smaller(1.); g.rgb = g.rgb.map(|c| (c as f32 * k) as u8); }
    let last = l.laid.len();
    for j in first..last {
        let light = lit(l.laid[j].at);
        let (high, tone) = own[j - first];
        let k = 0.04 + 0.78 * light + 0.16 * high.clamp(-1., 1.) + 0.07 * tone + 0.05 * (hash(seed ^ j as u32) - 0.5);
        l.laid[j].rgb = shade(q.ramp, 0.46 + (k - 0.5) * 1.35);
    }
    if q.flowers == 0 { return; }
    // Flowers, in bunches, on leaves that have light, apart from each other. Every petal hangs on a leaf and none on another petal, so that
    // each can go by itself; and they are laid one of every bunch after the other, for in that turn they let go: see `petals`.
    let mut on: Vec<V> = vec![];
    for _ in 0..q.flowers * 60 {
        let g = l.laid[first + ((dice.roll() * (last - first) as f32) as usize).smaller(last - first - 1)];
        if on.len() < q.flowers && lit(g.at) > 0.3 && on.iter().all(|o| (*o - g.at).len() > BUNCH * 1.6) { on.push(g.at + (g.normal + v(0., 0., 0.6)).norm() * (BUNCH * 0.7)); }
    }
    for _ in 0..PETALS { for mid in &on {
        let o = dice.ball();
        let (at, normal) = (*mid + v(o.0, o.1, o.2 * 0.6) * BUNCH, (o * 0.9 + v(0., 0., 0.6)).norm());
        let rgb = shade(PETAL, 0.55 + 0.35 * o.2 + 0.25 * lit(at) + dice.off(0.12));
        let node = (first..last).map(|j| { let d = l.laid[j].at - at; (d.dot(d), l.laid[j].node) }).min_by(|a, b| a.0.against(&b.0)).map_or(0, |a| a.1);
        let j = l.put(Laid { at, normal, node, rgb, stuff: Stuff::Petal, big: 1., thin: true, zone: Zone::Loose, core: false });
        l.hang(j, first..last, 0);
    } }
}
/// How wide a bunch of flowers is to either side, and the petals in one.
const BUNCH: f32 = 0.06;
const PETALS: usize = 9;
const PETAL: Ramp = &[0xb58c9a, 0xdcb6c2, 0xf0d8dc, 0xf8f0ea];
/// Which of its grains are petals: the last, and of those the last let go first.
pub fn petals(f: Figure) -> std::ops::Range<usize> { let s = &crate::plan(f).slots; s.partition_point(|s| s.stuff != Stuff::Petal)..s.len() }

// ------------------------------------------------------------ kinds
const OAK_BARK: Ramp = &[0x1e1a20, 0x352c2c, 0x51433b, 0x72614f, 0x958268, 0xb9a888];
const PINE_BARK: Ramp = &[0x1c1519, 0x33211f, 0x523329, 0x744a34, 0x986646, 0xbd8d62];
const BIRCH_BARK: Ramp = &[0x2a262c, 0x5b5558, 0x9a9592, 0xcac5bb, 0xebe7da, 0xffffff];
const PINE_TWIG: Ramp = &[0x121a18, 0x1c2620, 0x2a2e24, 0x3c3428];
const BIRCH_TWIG: Ramp = &[0x261c1e, 0x382a28, 0x4c3a30, 0x64503e];
const OAK_LEAF: Ramp = &[0x10241a, 0x163a1c, 0x1f5420, 0x356f22, 0x5c9826, 0x86ac3e];
const PINE_LEAF: Ramp = &[0x0a1f1e, 0x0d3026, 0x12442c, 0x205a34, 0x347440, 0x5c8e50];
const BIRCH_LEAF: Ramp = &[0x1e3614, 0x335618, 0x4c7c18, 0x729622, 0x98b02c, 0xb8c452];

const OAK: Bark = Bark { ramp: OAK_BARK, twig: OAK_BARK, ridges: 11., deep: 0.16, birch: false, flare: 0.9, high: 1.1, big: 1. };
const SHRUB: Bark = Bark { ramp: OAK_BARK, twig: OAK_BARK, ridges: 5., deep: 0.05, birch: false, flare: 0., high: 0.1, big: 1. };
const BUSH_LEAF: Ramp = &[0x0f2216, 0x17381b, 0x24501f, 0x3a6a24, 0x5f8a2c, 0x8ba046];
const PINE: Bark = Bark { ramp: PINE_BARK, twig: PINE_TWIG, ridges: 9., deep: 0.12, birch: false, flare: 0.6, high: 0.7, big: 1. };
const BIRCH: Bark = Bark { ramp: BIRCH_BARK, twig: BIRCH_TWIG, ridges: 7., deep: 0.05, birch: true, flare: 0.6, high: 0.6, big: 1. };
const BROAD: Leaves = Leaves { ramp: OAK_LEAF, apart: 0.46, wide: (0.28, 0.54), flat: 0.65, tufts: 8, each: 11, tuft: 0.15, hang: -0.12, big: 1.25, on: 4, flowers: 0 };

/// Room for a crown: masses round about, thicker towards their outsides, with nothing between them.
pub(crate) fn masses(dice: &mut Dice, of: &[(V, V)], many: usize) -> Vec<V> {
    let mut out = vec![];
    for (mid, r) in of { for _ in 0..many { let b = dice.ball(); let l = b.len(); if l < 0.45 && dice.roll() < 0.7 { continue; } out.push(*mid + v(b.0 * r.0, b.1 * r.1, b.2 * r.2)); } }
    out
}
/// A trunk that leans and wanders, up to where it forks.
fn trunk(dice: &mut Dice, high: f32, step: f32, lean: f32) -> Skeleton {
    let mut s = Skeleton::default();
    let mut on = s.add(v(0., 0., -0.12), NONE);
    let a = polar(dice.roll(), lean, 0.);
    let mut to = v(0., 0., 1.);
    for k in 0..((high + 0.12) / step) as usize { if k > 3 { to = (to + a * 0.12 + v(dice.off(0.12), dice.off(0.12), 0.1)).norm(); } on = s.add(s.nodes[on as usize].at + to * step, on); }
    s
}

fn oak(seed: u32) -> Tree {
    let mut d = Dice::new(seed);
    let mut s = trunk(&mut d, 1.9, 0.15, 0.6);
    let turn = d.roll();
    let mut m = vec![];
    // Masses that stand apart, no two alike: a low storey with a side left open and one bough that goes far out, a storey over it
    // that is turned against it, and a head that is not over the middle.
    let gone = d.roll();
    for i in 0..7 {
        let u = (i as f32 + d.off(0.35)) / 7.;
        let far = if i == 0 { 3.1 } else { d.between(1.7, 2.6) };
        let r = d.between(0.75, 1.2);
        if i == 3 && gone < 0.7 { continue; }
        m.push((polar(turn + u, far, d.between(2.7, 3.7)), v(r * 1.1, r * 1.1, r * 0.66)));
    }
    for i in 0..5 { let r = d.between(0.75, 1.2); m.push((polar(turn + 0.12 + (i as f32 + d.off(0.4)) / 5., d.between(1.1, 2.1), d.between(4.4, 5.4)), v(r, r, r * 0.7))); }
    let head = turn + d.off(0.5);
    for i in 0..3 { let r = d.between(0.7, 1.05); m.push((polar(head + i as f32 * 0.3, d.between(0.4, 1.1), 5.9 + i as f32 * 0.35 + d.off(0.3)), v(r, r, r * 0.7))); }
    let room = masses(&mut d, &m, 95);
    let from = s.nodes.len() - 4;
    colonize(&mut s, &room, Colonize { step: 0.15, kills: 0.34, feels: 9., up: v(0., 0., 0.05), keeps: 0.35, from, most: 2600 });
    s.thicken(0.018).relocate().smooth(2).sag(0.012).thicken(0.0185);
    lay(seed, s, OAK, Some(BROAD))
}
fn pine(seed: u32) -> Tree {
    let o = [Order { many: 60, long: (0.31, 0.045), down: (0.3, 0.17, 0.015), round: (0.2, 0.05), bends: (0.05, 0.035), from: 0.2, ring: 6, flat: 0. }, Order { many: 7, long: (0.46, 0.08), down: (0.14, 0.12, 0.02), round: (0.5, 0.02), bends: (-0.3, 0.05), from: 0.25, ring: 1, flat: 0.9 }];
    let mut s = habit(seed, 7.4, 0.17, v(0.04, 0., 0.), |u| (1. - u) * 0.95 + 0.06, &o);
    s.thicken(0.0115);
    // Tiers: what hangs on a bough lies as flat as it does, and there is air down to the next.
    let q = Leaves { ramp: PINE_LEAF, apart: 0.24, wide: (0.18, 0.28), flat: 0.22, tufts: 5, each: 9, tuft: 0.12, hang: -0.45, big: NEEDLE, on: 7, flowers: 0 };
    lay(seed, s, PINE, Some(q))
}
fn birch(seed: u32) -> Tree {
    let o = [Order { many: 26, long: (0.31, 0.07), down: (0.12, 0.05, 0.03), round: (0.38, 0.05), bends: (-0.09, 0.07), from: 0.32, ring: 1, flat: 0. }, Order { many: 8, long: (0.75, 0.2), down: (0.2, 0.2, 0.03), round: (0.38, 0.05), bends: (-1.5, 0.05), from: 0.25, ring: 1, flat: 0. }];
    let mut s = habit(seed, 6.8, 0.15, v(0.12, 0.06, 0.), |u| 0.5 + 0.6 * (4. * u * (1. - u)).larger(0.) - 0.3 * u, &o);
    s.thicken(0.0105);
    let q = Leaves { ramp: BIRCH_LEAF, apart: 0.2, wide: (0.1, 0.17), flat: 1.5, tufts: 3, each: 7, tuft: 0.1, hang: -0.6, big: 1., on: 5, flowers: 0 };
    lay(seed, s, BIRCH, Some(q))
}

/// Many stems from one root, and none of them the trunk.
fn bush(seed: u32) -> Tree {
    let mut d = Dice::new(seed);
    let mut s = Skeleton::default();
    let root = s.add(v(0., 0., -0.08), NONE);
    s.add(v(0., 0., 0.), root);
    let turn = d.roll();
    let mut m = vec![];
    for i in 0..7 { let r = d.between(0.2, 0.34); m.push((polar(turn + (i as f32 + d.off(0.3)) / 7., d.between(0.24, 0.5), d.between(0.24, 0.62)), v(r, r, r * 0.8))); }
    for i in 0..2 { let r = d.between(0.2, 0.3); m.push((polar(turn + i as f32 * 0.4, d.between(0.05, 0.25), d.between(0.75, 1.)), v(r, r, r))); }
    let room = masses(&mut d, &m, 40);
    colonize(&mut s, &room, Colonize { step: 0.07, kills: 0.12, feels: 4., up: v(0., 0., 0.05), keeps: 0.3, from: 0, most: 500 });
    s.thicken(0.011).relocate().smooth(1);
    let q = Leaves { ramp: BUSH_LEAF, apart: 0.13, wide: (0.11, 0.19), flat: 0.9, tufts: 6, each: 9, tuft: 0.09, hang: -0.3, big: 1., on: 4, flowers: 44 };
    lay(seed, s, SHRUB, Some(q))
}

/// Whether a figure is grown, and how: by which rules, and from which seed. The seed is written here and not made of the figure's
/// number, or every figure put in before it would grow another tree, which takes other blows to fell.
fn how(f: Figure) -> Option<(fn(u32) -> Tree, u32)> {
    use Figure::*;
    Some(match f { Oak => (oak, 1008), Oak1 => (oak, 1985), Oak2 => (oak, 2931), Pine => (pine, 977), Pine1 => (pine, 1985), Birch => (birch, 1008), Birch1 => (birch, 1954), Bush => (bush, 4885), _ => return None })
}
pub fn is(f: Figure) -> bool { how(f).is_some() }
/// The `v`th of its kind.
pub fn look(kind: Figure, v: u8) -> Figure {
    use Figure::*;
    match (kind, v % 6) { (Oak, 1 | 4) => Oak1, (Oak, 2 | 5) => Oak2, (Pine, 1 | 3 | 5) => Pine1, (Birch, 1 | 3 | 5) => Birch1, _ => kind }
}
/// How far its crown reaches and between which heights it is.
pub fn crown(f: Figure) -> (f32, f32, f32) { use Figure::*; match f { Oak | Oak1 | Oak2 => (3.2, 2.2, 7.), Pine | Pine1 => (2.1, 1.6, 7.2), Birch | Birch1 => (1.8, 2.6, 7.), _ if crate::elder::is(f) => (5.4, 4.6, 9.9), _ => (0., 0., 0.) } }

/// Boughs that are parts of their own, at most.
const PARTS: usize = 24;
/// The blueprint of one that is grown. A bough is a part, and its place is where it leaves the trunk: how far along it a grain is,
/// is how far it is from there. Its parts at rest are in `rest`.
pub(crate) async fn blueprint(f: Figure) -> Option<Blueprint> {
    let (grow, seed) = how(f)?;
    let t = grow(seed);
    crate::slow::breath().await;
    let nodes = &t.bones.nodes;
    // A pine has many boughs: those that leave the trunk after one another go together.
    let many = nodes.iter().map(|n| n.bough as usize).max().unwrap_or(0);
    let each = many.div_ceil(PARTS).max(1);
    let part = |bough: u16| if bough == 0 { 0 } else { (bough as usize - 1) / each + 1 };
    let mut rest: Vec<V> = vec![V::default()];
    for n in nodes { if part(n.bough) == rest.len() { rest.push(nodes[n.from as usize].at); } }
    let slots: Vec<Slot> = t.laid.iter().map(|g| { let k = part(nodes[g.node as usize].bough); Slot { part: k as u16, at: g.at - rest[k], normal: g.normal, rgb: g.rgb, stuff: g.stuff, glow: 0, zone: g.zone, worn: false, over: g.zone, core: g.core, big: g.big, thin: g.thin } }).collect();
    let size = t.laid.iter().fold((0f32, 0f32), |a, g| (a.0.larger(g.at.0 * g.at.0 + g.at.1 * g.at.1), a.1.larger(g.at.2)));
    let sections = nodes.iter().map(|n| Section { towards: if n.from == NONE { NOBODY } else { n.from as u16 }, axis: if n.from == NONE { v(0., 0., 1.) } else { (n.at - nodes[n.from as usize].at).norm() }, part: part(n.bough) as u16 }).collect();
    let thin = crate::thin::mixed(&slots.iter().map(|s| (!s.core).then_some(s.part)).collect::<Vec<_>>());
    Some(Blueprint { plan: Plan { slots, parts: rest.len(), size: (size.0.sqrt() * 2., size.1), grain: FINE, flame: None, near: t.near, of: t.laid.iter().map(|g| g.node as u16).collect(), sections, thin }, rest })
}
pub(crate) fn pose(rest: &[V], out: &mut Vec<Part>) { out.clear(); out.extend(rest.iter().map(|at| Part { at: *at, turn: R::ID })); }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan;
    const ALL: [Figure; 8] = { use Figure::*; [Oak, Oak1, Oak2, Pine, Pine1, Birch, Birch1, Bush] };
    /// The same every time and everywhere: the game rests on it that a body fits its figure. A tree that is meant to be another
    /// gets another number here.
    #[test]
    fn each_is_the_same_every_time() {
        for f in ALL {
            let sum = |p: &Plan| { let mut h = 0xcbf2_9ce4_8422_2325u64; let mut add = |x: u32| h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3); for (s, n) in p.slots.iter().zip(&p.near) { for x in [s.at.0, s.at.1, s.at.2] { add((x * 4096.).round() as i32 as u32); } add(s.part as u32); for j in n { add(*j as u32); } } h };
            assert_eq!(sum(&crate::slow::now(blueprint(f)).unwrap().plan), sum(&crate::slow::now(blueprint(f)).unwrap().plan), "{f:?}");
        }
    }
    /// One body: everything hangs together, nothing is in it twice, and there is room for it on the card.
    #[test]
    fn each_is_one_body() {
        for f in ALL {
            let p = plan(f);
            let n = p.slots.len();
            assert!((if f == Figure::Bush { 1000..4000 } else { 6000..30_000 }).contains(&n) && p.parts <= PARTS + 1, "{f:?}: {n} grains in {} parts", p.parts);
            assert!(p.slots.iter().all(|s| s.at.0.abs().larger(s.at.1.abs()).larger(s.at.2.abs()) < 8.), "{f:?}");
            for (i, near) in p.near.iter().enumerate() { for j in near.iter().filter(|j| **j != NOBODY) { assert!(p.near[*j as usize].contains(&(i as u16)), "{f:?}: {i} holds {j}"); } }
            let mut seen = vec![false; n];
            let mut todo = vec![0]; seen[0] = true;
            while let Some(i) = todo.pop() { for j in p.near[i].iter().filter(|j| **j != NOBODY) { if !std::mem::replace(&mut seen[*j as usize], true) { todo.push(*j as usize); } } }
            assert_eq!(seen.iter().filter(|s| **s).count(), n, "{f:?}");
        }
    }
    /// They come last, each hangs on a leaf and on nothing else, and there are enough for a bush in flower.
    #[test]
    fn petals_hang_on_leaves_one_by_one() {
        let (p, own) = (plan(Figure::Bush), petals(Figure::Bush));
        println!("{} petals on {} other grains", own.len(), own.start);
        assert!(own.len() > 250 && p.slots[..own.start].iter().all(|s| s.stuff != Stuff::Petal));
        for i in own { let near: Vec<usize> = p.near[i].iter().filter(|j| **j != NOBODY).map(|j| *j as usize).collect(); assert!(near.len() == 1 && p.slots[near[0]].stuff == Stuff::Leaf, "{i}: {near:?}"); }
        assert!(petals(Figure::Oak).is_empty());
    }
    /// A trunk is wood all through: what is inside is in it, held by it and seldom on its own.
    #[test]
    fn a_trunk_is_no_tube() {
        for f in ALL.into_iter().filter(|f| crate::green::is_tree(*f)) {
            let p = plan(f);
            let all: Vec<usize> = (0..p.slots.len()).filter(|i| p.slots[*i].part == 0 && !p.slots[*i].thin && (1. ..1.2).contains(&p.slots[*i].at.2)).collect();
            let (core, bark): (Vec<usize>, Vec<usize>) = all.iter().partition(|i| p.slots[**i].core);
            let n = p.slots.iter().filter(|s| s.core).count();
            println!("{f:?}: {n} inside, {} of them against {} of bark at breast height", core.len(), bark.len());
            // One inside stands for three.
            assert!(core.len() * 3 > bark.len() / 2, "{f:?}: {} in {}", core.len(), bark.len());
            assert!(n < p.slots.len() / 7, "{f:?}: {n}");
            let held = |i: usize| p.near[i].iter().filter(|j| **j != NOBODY).count();
            let loose = (0..p.slots.len()).filter(|i| p.slots[*i].core && held(*i) < 2).count();
            assert!(loose * 50 < n, "{f:?}: {loose} of {n} hang by one");
        }
    }
    /// Every section stands on one before it, down to the ground, and every grain is in one.
    #[test]
    fn it_is_borne_from_the_ground() {
        for f in ALL {
            let p = plan(f);
            assert!(p.of.len() == p.slots.len() && p.of.iter().all(|s| (*s as usize) < p.sections.len()));
            assert_eq!(p.sections[0].towards, NOBODY);
            assert!(p.sections.iter().enumerate().skip(1).all(|(i, s)| (s.towards as usize) < i && (s.part as usize) < p.parts), "{f:?}");
        }
    }
    /// A crown and no ball: from the side there is sky in it, and one passes under it.
    #[test]
    fn there_is_sky_in_the_crown() {
        for f in ALL.into_iter().filter(|f| crate::green::is_tree(*f)) {
            let mut parts = vec![];
            crate::pose(f, crate::Act::Idle, 0., &mut parts);
            let (wide, low, top) = crown(f);
            let (n, cell) = (64usize, wide * 2. / 64.);
            let rows = ((top - low) / cell) as usize;
            let mut full = vec![false; n * rows];
            for s in &plan(f).slots { let p = parts[s.part as usize].put(s.at); let (x, y) = (((p.0 + wide) / cell).floor(), ((p.2 - low) / cell).floor()); if x >= 0. && y >= 0. && (x as usize) < n && (y as usize) < rows { full[y as usize * n + x as usize] = true; } }
            // Sky with leaves on both sides of it.
            let mut sky = 0;
            for row in full.chunks(n) { if let (Some(a), Some(b)) = (row.iter().position(|x| *x), row.iter().rposition(|x| *x)) { sky += row[a..=b].iter().filter(|x| !**x).count(); } }
            let share = sky as f32 / full.iter().filter(|x| **x).count() as f32;
            println!("{f:?}: {:.0}% sky, {} grains, {} parts, size {:?}", share * 100., plan(f).slots.len(), plan(f).parts, plan(f).size);
            assert!(share > 0.03, "{f:?}: {share}");
        }
    }
}
