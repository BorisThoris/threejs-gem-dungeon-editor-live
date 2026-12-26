//! Signed-distance shapes and the little scene they are assembled in. Every shape put into a `Model` is a part of the
//! figure (a cloth is several), in the order it was put.

use crate::same::Same;
use crate::same::Alike;
use crate::Zone;
use crate::palette::Mat;
pub use crate::space::*;

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Ball(V),
    /// Half extents, edge rounding.
    Block(V, f32),
    /// Radius, half height, edge rounding.
    Cyl(f32, f32, f32),
    /// Bottom radius, top radius, half height.
    Cone(f32, f32, f32),
    /// Ring radius, tube radius; lies flat.
    Ring(f32, f32),
    /// From the origin up z: length, radius at each end.
    Limb(f32, f32, f32),
    Cloth(Cloth),
    /// A cut stone: waist radius, half height above, half height below, sides.
    Crystal(f32, f32, f32, f32),
    /// A chipped boulder: radii and a seed.
    Rock(V, u32),
}
use Shape::*;
pub fn ball(x: f32, y: f32, z: f32) -> Shape { Ball(v(x, y, z)) }
pub fn orb(r: f32) -> Shape { Ball(v(r, r, r)) }
pub fn block(x: f32, y: f32, z: f32, r: f32) -> Shape { Block(v(x, y, z), r) }

/// A hanging cone of cloth. The origin is its top centre and it hangs down z.
#[derive(Clone, Copy, Debug)]
pub struct Cloth {
    pub h: f32, pub top: f32, pub hem: f32,
    /// Depth divided by width.
    pub flat: f32,
    /// How many folds, and how deep at the hem.
    pub folds: f32, pub deep: f32,
    /// How far up the tears in the hem go.
    pub rag: f32,
    /// Where the hem has drifted to, forward and right.
    pub sway: (f32, f32),
    pub phase: f32,
}
impl Cloth {
    pub const PLAIN: Cloth = Cloth { h: 0.6, top: 0.2, hem: 0.36, flat: 0.85, folds: 7., deep: 0.03, rag: 0., sway: (0., 0.), phase: 0. };
    /// How far out it hangs, `t` of the way down at angle `th`, and how much is torn off its hem there.
    pub fn reach(&self, t: f32, th: f32) -> f32 { self.top + (self.hem - self.top) * t.power_of(0.8) + self.deep * t * (self.folds * th + self.phase).cosine() }
    pub fn tear(&self, th: f32) -> f32 { if self.rag > 0. { self.rag * (0.5 + 0.35 * (th * 5. + 1.).sine() + 0.3 * (th * 11.).sine()) } else { 0. } }
}

/// Without the care the library's `hypot` takes about enormous numbers, and many times faster.
fn hyp(a: f32, b: f32) -> f32 { (a * a + b * b).sqrt() }
impl Shape {
    fn bound(&self) -> f32 {
        match *self {
            Ball(r) => r.0.larger(r.1).larger(r.2),
            Block(h, _) => h.len(),
            Cyl(r, h, _) => hyp(r, h),
            Cone(a, b, h) => hyp(a.larger(b), h),
            Ring(a, b) => a + b,
            Limb(l, a, b) => l + a.larger(b),
            Cloth(c) => hyp(c.h, (c.hem.larger(c.top) + c.deep) * 1.02 + hyp(c.sway.0, c.sway.1)),
            Crystal(r, a, b, _) => r.larger(a).larger(b),
            Rock(r, _) => r.0.larger(r.1).larger(r.2),
        }
    }
    pub fn dist(&self, p: V) -> f32 {
        match *self {
            Ball(r) => {
                let a = v(p.0 / r.0, p.1 / r.1, p.2 / r.2);
                let b = v(a.0 / r.0, a.1 / r.1, a.2 / r.2);
                let k = a.len();
                if k < 1e-3 { -r.0.smaller(r.1).smaller(r.2) } else { k * (k - 1.) / b.len() }
            }
            Block(h, r) => {
                let q = v(p.0.abs() - h.0 + r, p.1.abs() - h.1 + r, p.2.abs() - h.2 + r);
                v(q.0.larger(0.), q.1.larger(0.), q.2.larger(0.)).len() + q.0.larger(q.1).larger(q.2).smaller(0.) - r
            }
            Cyl(r, h, e) => {
                let (a, b) = (hyp(p.0, p.1) - r + e, p.2.abs() - h + e);
                hyp(a.larger(0.), b.larger(0.)) + a.larger(b).smaller(0.) - e
            }
            Cone(ra, rb, h) => {
                let q = (hyp(p.0, p.1), p.2);
                let (k1, k2) = ((rb, h), (rb - ra, 2. * h));
                let ca = (q.0 - q.0.smaller(if q.1 < 0. { ra } else { rb }), q.1.abs() - h);
                let t = (((k1.0 - q.0) * k2.0 + (k1.1 - q.1) * k2.1) / (k2.0 * k2.0 + k2.1 * k2.1)).clamp(0., 1.);
                let cb = (q.0 - k1.0 + k2.0 * t, q.1 - k1.1 + k2.1 * t);
                let s = if cb.0 < 0. && ca.1 < 0. { -1. } else { 1. };
                s * (ca.0 * ca.0 + ca.1 * ca.1).smaller(cb.0 * cb.0 + cb.1 * cb.1).sqrt()
            }
            Ring(a, b) => hyp(hyp(p.0, p.1) - a, p.2) - b,
            Limb(l, r1, r2) => {
                let b = ((r1 - r2) / l).clamp(-0.99, 0.99);
                let a = (1. - b * b).sqrt();
                let q = (hyp(p.0, p.1), p.2);
                let k = -b * q.0 + a * q.1;
                if k < 0. { hyp(q.0, q.1) - r1 } else if k > a * l { hyp(q.0, q.1 - l) - r2 } else { q.0 * a + q.1 * b - r1 }
            }
            Cloth(c) => {
                let t = (-p.2 / c.h).clamp(0., 1.);
                let (x, y) = ((p.0 - c.sway.0 * t * t) / c.flat, p.1 - c.sway.1 * t * t);
                // Well clear of it, the cylinder round it will do, and costs no trigonometry.
                let clear = hyp(x, y) - c.hem.larger(c.top) - c.deep;
                if clear > 0.25 { return clear * 0.72; }
                let th = y.arctangent2(x);
                let r = c.reach(t, th);
                let tear = c.tear(th);
                let side = hyp(x, y) - r;
                let (a, b) = (side + 0.03, (p.2 + 0.03).larger(-p.2 - c.h + tear));
                (hyp(a.larger(0.), b.larger(0.)) + a.larger(b).smaller(0.) - 0.03) * 0.72
            }
            Crystal(r, up, down, n) => {
                let seg = std::f32::consts::TAU / n;
                let th = p.1.arctangent2(p.0);
                let th = (th / seg - (th / seg).round()) * seg;
                let x = hyp(p.0, p.1) * th.cosine();
                let h = if p.2 > 0. { up } else { down };
                (x * h + p.2.abs() * r - r * h) / hyp(r, h)
            }
            Rock(r, seed) => {
                let q = v(p.0 / r.0, p.1 / r.1, p.2 / r.2);
                let mut d = q.len() - 1.;
                for i in 0..9u32 {
                    let (a, z) = (hash(seed * 31 + i * 2) * std::f32::consts::TAU, hash(seed * 31 + i * 2 + 1) * 1.6 - 0.6);
                    let s = (1. - z * z).larger(0.).sqrt();
                    d = d.larger(q.dot(v(a.cosine() * s, a.sine() * s, z)) - 0.62 - 0.2 * hash(seed + i));
                }
                d * r.0.smaller(r.1).smaller(r.2)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Prim {
    pub shape: Shape, pub r: R, pub t: V, pub mat: Mat, pub k: f32, pub cut: bool, bound: f32, pub zone: Zone, /// On top of the body, which goes on underneath.
    pub worn: bool,
    /// What it was put over, if it is worn; else the same as `zone`.
    pub over: Zone,
    /// Falls in one piece with the others of the same number.
    clump: u16,
}
impl Prim {
    fn dist(&self, p: V) -> f32 { self.shape.dist(self.r.back(p - self.t)) }
    pub fn local(&self, p: V) -> V { self.r.back(p - self.t) }
}
pub struct Group { pub from: usize, pub to: usize, c: V, r: f32 }
/// A deliberate pixel: painted where it projects to, if nothing is in front of it.
#[derive(Clone, Copy)]
pub struct Dot { pub p: V, pub n: V, pub rgb: u32, pub glow: f32, /// Pixels on a side.
    pub size: u8, /// On what is worn, and not on what is under it.
    pub worn: bool }

/// Parts are drawn with a line where one passes in front of another; `join` and `cut` work on the latest part.
pub struct Model {
    pub prims: Vec<Prim>,
    pub groups: Vec<Group>,
    pub dots: Vec<Dot>,
    pub(crate) view_grips: [[Option<usize>; 2]; 2],
    at: Vec<(R, V)>,
    /// What is being put together now.
    pub zone: Zone,
    /// Its fires burn. Turning them out changes colours, never parts.
    pub lit: bool,
    /// Fire drawn as shapes, for pictures. Grains make their own.
    pub flames: bool,
    clump: u16, whole: bool, worn: bool,
    over: Zone,
}
impl Default for Model {
    fn default() -> Model { Model { prims: vec![], groups: vec![], dots: vec![], view_grips: [[None; 2]; 2], at: vec![(R::ID, V::default())], zone: Zone::Torso, lit: true, flames: false, clump: 0, whole: false, worn: false, over: Zone::Torso } }
}
impl Model {
    fn push(&mut self, mat: Mat, shape: Shape, p: V, r: R, k: f32, cut: bool) -> &mut Model {
        let (pr, pt) = *self.at.last().unwrap();
        self.prims.push(Prim { shape, r: pr.then(r), t: pr.go(p) + pt, mat, k, cut, bound: shape.bound(), zone: self.zone, worn: self.worn, clump: self.clump, over: if self.worn { self.over } else { self.zone } });
        self
    }
    /// Back to nothing, keeping the memory. Everything after is turned by `r`.
    pub fn clear(&mut self, r: R) {
        self.prims.clear(); self.groups.clear(); self.dots.clear(); self.at.clear();
        self.view_grips = [[None; 2]; 2];
        self.at.push((r, V::default()));
        (self.zone, self.clump, self.whole, self.worn) = (Zone::Torso, 0, false, false);
    }
    /// What is put from here on belongs to `z`.
    pub fn on(&mut self, z: Zone) -> &mut Model { self.zone = z; self }
    /// What `f` adds never comes apart when the figure falls to pieces.
    pub fn whole(&mut self, f: impl FnOnce(&mut Model)) { self.clump += 1; self.whole = true; f(self); self.whole = false; }
    /// What `f` adds is worn over the rest, and leaves a whole body when it is struck off. No part of any limb.
    pub fn wear(&mut self, f: impl FnOnce(&mut Model)) -> &mut Model { let was = (self.zone, self.worn); if !self.worn { self.over = self.zone; } (self.zone, self.worn) = (Zone::Loose, true); f(self); (self.zone, self.worn) = was; self }
    /// Whether part `i` is worn.
    pub fn worn(&self, i: u16) -> bool { self.prims[self.groups[i as usize].from].worn }
    /// A new part.
    pub fn put(&mut self, mat: Mat, shape: Shape, p: V) -> &mut Model { self.turn(mat, shape, p, R::ID) }
    pub fn turn(&mut self, mat: Mat, shape: Shape, p: V, r: R) -> &mut Model {
        let n = self.prims.len();
        if !self.whole { self.clump += 1; }
        self.groups.push(Group { from: n, to: n, c: V::default(), r: 0. });
        self.push(mat, shape, p, r, 0., false)
    }
    /// More of the same part, melted in over `k` units.
    pub fn join(&mut self, k: f32, mat: Mat, shape: Shape, p: V) -> &mut Model { self.push(mat, shape, p, R::ID, k, false) }
    pub fn join_turn(&mut self, k: f32, mat: Mat, shape: Shape, p: V, r: R) -> &mut Model { self.push(mat, shape, p, r, k, false) }
    /// Take a bite out of the latest part. The cut face shows `mat`.
    pub fn cut(&mut self, mat: Mat, shape: Shape, p: V) -> &mut Model { self.push(mat, shape, p, R::ID, 0.02, true) }
    pub fn cut_turn(&mut self, mat: Mat, shape: Shape, p: V, r: R) -> &mut Model { self.push(mat, shape, p, r, 0.02, true) }
    /// Score a line of the given radius into the latest part.
    pub fn cut_line(&mut self, mat: Mat, a: V, b: V, r: f32) -> &mut Model { let d = b - a; self.push(mat, Limb(d.len().larger(0.01), r, r), a, aim(d, v(1., 0., 0.)), 0., true) }
    /// A tapered rod between two points.
    pub fn limb(&mut self, mat: Mat, a: V, b: V, ra: f32, rb: f32) -> &mut Model { let d = b - a; self.turn(mat, Limb(d.len().larger(0.01), ra, rb), a, aim(d, v(1., 0., 0.))) }
    pub fn join_limb(&mut self, k: f32, mat: Mat, a: V, b: V, ra: f32, rb: f32) -> &mut Model { let d = b - a; self.push(mat, Limb(d.len().larger(0.01), ra, rb), a, aim(d, v(1., 0., 0.)), k, false) }
    /// Two bones from `a` to `b` with the joint pushed towards `pole`.
    pub fn bend(&mut self, mat: [Mat; 2], a: V, b: V, bones: (f32, f32), pole: V, r: [f32; 3]) -> V {
        let (j, e) = joint(a, b, bones, pole);
        self.limb(mat[0], a, j, r[0], r[1]).join_limb(0.03, mat[1], j, e, r[1], r[2]);
        e
    }
    pub fn dot(&mut self, p: V, n: V, rgb: u32, glow: f32) -> &mut Model {
        let (r, t) = *self.at.last().unwrap();
        self.dots.push(Dot { p: r.go(p) + t, n: r.go(n).norm(), rgb, glow, size: 2, worn: self.worn });
        self
    }
    /// The latest dot, one pixel small or several big.
    pub fn wide(&mut self, size: u8) -> &mut Model { self.dots.last_mut().unwrap().size = size; self }
    /// Everything `f` adds is placed in a frame of its own.
    pub fn within(&mut self, p: V, r: R, f: impl FnOnce(&mut Model)) -> &mut Model {
        let (pr, pt) = *self.at.last().unwrap();
        self.at.push((pr.then(r), pr.go(p) + pt));
        f(self);
        self.at.pop();
        self
    }
    /// A hanging chain from a to b.
    pub fn chain(&mut self, mat: Mat, a: V, b: V, sag: f32, n: usize, size: f32) -> &mut Model {
        let at = |t: f32| a.lerp(b, t) - v(0., 0., sag * 4. * t * (1. - t));
        for i in 0..n {
            let (p, q) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32));
            let r = aim(q - p, if i % 2 == 0 { v(1., 0., 0.) } else { v(0., 1., 0.) });
            let mid = p.lerp(q, 0.5);
            if i == 0 { self.turn(mat, Block(v(size, size * 0.45, (q - p).len() * 0.62), size * 0.4), mid, r); } else { self.join_turn(0., mat, Block(v(size, size * 0.45, (q - p).len() * 0.62), size * 0.4), mid, r); }
        }
        self
    }

    /// Lets go of itself: at `k` = 1 every piece lies in a heap, the head on top and looking out, tools beside it.
    /// Pieces lowest down let go first, and are picked up last.
    pub fn heap(&mut self, k: f32) {
        if k <= 0. { return; }
        let mut i = 0;
        while i < self.prims.len() {
            let id = self.prims[i].clump;
            let to = i + self.prims[i..].iter().take_while(|p| p.clump == id).count();
            let Prim { shape, r, t, zone, .. } = self.prims[i];
            let h = |s: u32| hash(id as u32 * 7 + s);
            let (a, out) = (h(3) * std::f32::consts::TAU, 0.06 + 0.30 * h(40));
            let up = 0.05 + 0.40 * h(80) * (0.36 - out).larger(0.);
            let flat = R(v(a.sine(), -a.cosine(), 0.), v(0., 0., 1.), v(-a.cosine(), -a.sine(), 0.));
            let spot = v((a * 1.7).cosine() * out, (a * 1.7).sine() * out * 1.15, 0.);
            // Where it comes to rest: long things lie down, rings and plates lie flat, cloth sinks into a puddle.
            let (q, c) = match (zone, shape) {
                (Zone::Head, _) => (yaw(0.15).then(roll(0.35)), v(0.12, -0.05, 0.30)),
                (Zone::Held, _) => (aim(v(0.9, 0.35, 0.02), v(0.3, -0.9, 0.)), v(-0.10, 0.36, 0.06)),
                (_, Cloth(c)) => (R(r.0, r.1, v(0., 0., 0.16)), v(-0.05, 0., 0.02 + c.h * 0.16)),
                (_, Limb(l, w, _)) => (flat, spot + v(0., 0., up + w) - flat.2 * (l * 0.5)),
                (_, Ball(b)) => (yaw(a), spot * 0.5 + v(0., 0., b.2 * 0.8)),
                (_, Block(b, _)) => (flat, spot + v(0., 0., up + b.1)),
                (_, Ring(_, b)) => (yaw(a).then(pitch(0.4 * h(9))), spot * 0.7 + v(0., 0., up + b + 0.03)),
                _ => (flat, spot + v(0., 0., up + 0.05)),
            };
            let low = (t.2 * 0.35).clamp(0., 0.45);
            let u = smooth(low, low + 0.55, k);
            let (r2, t2) = (r.blend(q, u), t.lerp(c, u) + v(0., 0., (t.2 - c.2) * (u - u * u) * 0.6));
            for p in &mut self.prims[i..to] {
                let (o, turn) = (r.back(p.t - t), R(r.back(p.r.0), r.back(p.r.1), r.back(p.r.2)));
                (p.t, p.r) = (r2.go(o) + t2, r2.then(turn));
            }
            i = to;
        }
    }

    pub fn seal(&mut self) {
        let ends: Vec<usize> = self.groups.iter().skip(1).map(|g| g.from).chain([self.prims.len()]).collect();
        for (g, to) in self.groups.iter_mut().zip(ends) {
            g.to = to;
            let solid = || self.prims[g.from..to].iter().filter(|p| !p.cut);
            let n = solid().count() as f32;
            g.c = solid().fold(V::default(), |a, p| a + p.t) * (1. / n);
            g.r = solid().map(|p| (p.t - g.c).len() + p.bound + p.k * 0.3).fold(0., Alike::larger);
        }
    }
    /// Centre and radius of each part.
    pub fn spheres(&self) -> impl Iterator<Item = (V, f32)> + '_ { self.groups.iter().map(|g| (g.c, g.r)) }

    /// Whether a point lies more than `deep` inside some other part than its own. Cloth hides nothing for good, and neither does
    /// what is worn: it comes off.
    pub fn buried(&self, p: V, own: usize, near: &[u16], deep: f32) -> bool {
        near.iter().any(|&i| { let g = &self.groups[i as usize]; i as usize != own && !(self.worn(i) && !self.worn(own as u16)) && (p - g.c).len() < g.r && !matches!(self.prims[g.from].shape, Cloth(_)) && !self.prims[g.from].mat.void && self.dist(p, &[i]).0 < -deep })
    }
    /// Distance to the nearest of the listed parts, and which part and primitive that is.
    pub fn dist(&self, p: V, list: &[u16]) -> (f32, u16, u16) { self.dist_to(p, list, 1e9) }
    /// The same for whoever does not care about what is further than `most`.
    pub fn dist_to(&self, p: V, list: &[u16], most: f32) -> (f32, u16, u16) {
        let mut best = (most, 0, 0);
        for &gi in list {
            let g = &self.groups[gi as usize];
            { let (o, r) = (p - g.c, (g.r + best.0).larger(0.)); if o.dot(o) > r * r { continue; } }
            let (mut d, mut id) = (1e9f32, g.from);
            for (i, q) in self.prims[g.from..g.to].iter().enumerate() {
                if q.cut {
                    { let (o, r) = (p - q.t, q.bound + q.k - d); if r <= 0. || o.dot(o) > r * r { continue; } }
                    let e = -q.dist(p);
                    if e > d { id = g.from + i; }
                    d = -smin(-d, -e, q.k);
                } else {
                    { let (o, r) = (p - q.t, (q.bound + q.k + d).larger(0.)); if o.dot(o) > r * r { continue; } }
                    let e = q.dist(p);
                    if e < d { id = g.from + i; }
                    d = smin(d, e, q.k);
                }
            }
            if d < best.0 { best = (d, gi, id as u16); }
        }
        best
    }
}
/// Where the joint of two bones from `a` to `b` is when it is pushed towards `pole`, and how far towards `b` they reach.
pub fn joint(a: V, b: V, bones: (f32, f32), pole: V) -> (V, V) {
    let mut d = b - a;
    let reach = bones.0 + bones.1;
    if d.len() > reach * 0.999 { d = d.norm() * reach * 0.999; }
    let l = d.len().larger(0.02);
    let x = ((l * l + bones.0 * bones.0 - bones.1 * bones.1) / (2. * l)).clamp(-bones.0, bones.0);
    let side = (pole - d * (pole.dot(d) / (l * l))).norm();
    (a + d * (x / l) + side * (bones.0 * bones.0 - x * x).larger(0.).sqrt(), a + d)
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0. { return a.smaller(b); }
    let h = (k - (a - b).abs()).larger(0.) / k;
    a.smaller(b) - h * h * k * 0.25
}
