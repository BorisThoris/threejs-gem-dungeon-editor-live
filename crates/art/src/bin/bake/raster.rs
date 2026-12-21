//! From a model to a finished pixel-art frame: trace, vote, pick ramp steps, clean the clusters, draw the lines.

use gem_art::PPU;
use gem_matter::palette::{INK, Mat};
use gem_matter::sdf::{Model, V, v, yaw};
use std::ops::{Deref, DerefMut};

/// A model and how its picture is to be taken.
pub struct Shot {
    pub model: Model, pub eye: Eye,
    /// Draw the dark contour.
    pub outline: bool,
    /// Let it show below the floor: only for things that cut a hole in it.
    pub below: bool,
    /// Set into a wall whose face is at this y: what lies behind it is lit as if painted on that face.
    pub flush: Option<f32>,
    /// The floor darkens what stands on it.
    pub grounded: bool,
}
impl Default for Shot { fn default() -> Shot { Shot { model: Model::default(), eye: Eye::front(0.), outline: true, below: false, flush: None, grounded: true } } }
impl Deref for Shot { type Target = Model; fn deref(&self) -> &Model { &self.model } }
impl DerefMut for Shot { fn deref_mut(&mut self) -> &mut Model { &mut self.model } }

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Frame { pub w: usize, pub h: usize, pub ax: i32, pub ay: i32, pub color: Vec<[u8; 4]>, pub aux: Vec<[u8; 4]> }

/// One pixel before it is given a colour. `n` is as the picture sees it: right, up, out. `fine` counts steps in halves.
#[derive(Clone, Copy)]
pub struct Px { pub part: u16, pub mat: Mat, pub step: i32, pub fine: bool, pub n: V, pub out: f32, pub near: f32, pub rgb: Option<(u32, f32)> }
impl Px {
    fn top(&self) -> i32 { let n = self.mat.ramp.len() as i32; if self.fine { n * 2 - 2 } else { n - 1 } }
    fn color(&self) -> (u32, f32) {
        let (r, k) = (self.mat.ramp, self.step as usize);
        self.rgb.unwrap_or((if !self.fine { r[k] } else if k % 2 == 0 { r[k / 2] } else { mix(r[k / 2], r[k / 2 + 1], 0.5) }, self.mat.glow))
    }
}

/// How a model is looked at.
#[derive(Clone, Copy, PartialEq)]
pub enum Eye {
    /// Straight on, from the south. Low things are looked down on by `peek`: what lies a unit back shows that much higher.
    Front { peek: f32, zoom: f32 },
    /// From straight above, north up.
    Above,
    /// Through the player's own eyes, at the origin: x ahead, y right, z up. The picture is then drawn down to `SMALL`
    /// about the point `at` pixels right of the middle of the bottom edge, so a hand stays in its corner.
    Hand { at: f32 },
}
/// Pixels per unit, a unit away from the eye. A longer lens than the game's own, or hands would bulge.
const LENS: f32 = 430.;
const HALF: f32 = gem_art::HAND_SCREEN.1 as f32 / 2.;
pub const PLANE: f32 = 1.6;
const SMALL: f32 = 0.65;
impl Eye {
    pub const fn front(peek: f32) -> Eye { Eye::Front { peek, zoom: 1. } }
    pub fn near(self) -> bool { matches!(self, Eye::Hand { .. }) }
    /// Pixels per unit where it matters.
    fn fine(self) -> f32 { match self { Eye::Hand { .. } => LENS * SMALL / PLANE, Eye::Front { zoom, .. } => PPU * zoom, Eye::Above => PPU } }
    fn ray(self, x: f32, y: f32) -> (V, V) {
        match self {
            Eye::Front { peek, zoom } => (v(x / PPU / zoom, 0., -y / PPU / zoom), v(0., -1., -peek).norm()),
            Eye::Above => (v(x / PPU, y / PPU, 0.), v(0., 0., -1.)),
            Eye::Hand { at } => (V::default(), v(1., (at + (x - at) / SMALL) / LENS, -(y / SMALL + HALF) / LENS).norm()),
        }
    }
    /// Pixel, and nearness to the viewer in units.
    pub fn see(self, p: V) -> (f32, f32, f32) {
        match self {
            Eye::Front { peek, zoom } => (p.0 * PPU * zoom, (peek * p.1 - p.2) * PPU * zoom, p.1 * zoom),
            Eye::Above => (p.0 * PPU, p.1 * PPU, p.2),
            Eye::Hand { at } => { let x = p.0.max(0.05); (at + (p.1 / x * LENS - at) * SMALL, (-p.2 / x * LENS - HALF) * SMALL, PLANE - p.0) }
        }
    }
    fn size(self, p: V, r: f32) -> f32 {
        match self { Eye::Front { peek, zoom } => r * PPU * zoom * (1. + peek * 0.5), Eye::Above => r * PPU, Eye::Hand { .. } => r * LENS * SMALL / (p.0 - r).max(0.35) }
    }
    fn normal(self, n: V) -> V { match self { Eye::Front { .. } => v(n.0, n.2, n.1), Eye::Above => v(n.0, -n.1, n.2), Eye::Hand { .. } => v(n.1, n.2, -n.0) } }
    fn sky(self) -> V { match self { Eye::Front { .. } => v(-0.22, 0.35, 0.92), Eye::Above => v(-0.4, -0.4, 0.82), Eye::Hand { .. } => v(-0.35, -0.35, 0.87) } }
}

const SUB: usize = 3;
const TILE: usize = 8;
/// Over the viewer's left shoulder.
const LIGHT: V = v(-0.42, 0.68, 0.60);

pub fn rgba(c: u32) -> [u8; 4] { [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255] }
pub fn aux(n: V, out: f32, glow: f32) -> [u8; 4] {
    let q = |x: f32| ((x * 8.).round() * 16. + 128.).clamp(0., 255.) as u8;
    [q(n.0), q(n.1), (128. + (out * 8.).round() * 4.).clamp(0., 255.) as u8, (glow.clamp(0., 1.) * 15.).round() as u8 * 17]
}

pub fn render(m: &mut Shot, angle: f32) -> Frame {
    m.seal();
    let m = &*m;
    let (eye, turn) = (m.eye, yaw(angle));
    let (ppu, sky) = (eye.fine(), turn.back(eye.sky().norm()));
    let hand = eye.near();
    // Screen bounds of every part, and of the whole.
    let spheres: Vec<(V, f32)> = m.spheres().collect();
    let parts: Vec<[f32; 3]> = spheres.iter().map(|&(c, r)| { let w = turn.go(c); let s = eye.see(w); [s.0, s.1, eye.size(w, r) + 1.] }).collect();
    let edge = |i: usize, s: f32| parts.iter().map(|p| s * (p[i] + s * p[2])).fold(f32::MIN, f32::max) * s;
    let (mut x0, mut y0, mut x1, mut y1) = (edge(0, -1.).floor() as i32 - 2, edge(1, -1.).floor() as i32 - 2, edge(0, 1.).ceil() as i32 + 2, edge(1, 1.).ceil() as i32 + 2);
    if hand { let (w, h) = (gem_art::HAND_SCREEN.0 as i32 / 2, gem_art::HAND_SCREEN.1 as i32); (x0, x1, y0, y1) = (x0.max(-w - 40), x1.min(w + 40), y0.max(-h), y1.min(gem_art::HAND_HANG)); }
    else if !m.below && !matches!(eye, Eye::Above) { y1 = y1.min((ppu * 0.5) as i32); }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut grid: Vec<Option<Px>> = vec![None; w * h];
    let all: Vec<u16> = (0..parts.len() as u16).collect();
    // How fat a ray is that covers `px` pixels each way: measured far off, where they spread the most.
    let fat = |px: f32| px * std::f32::consts::SQRT_2 / if hand { LENS * SMALL / 3.2 } else { ppu } + 0.02 / ppu;

    for ty in (0..h).step_by(TILE) {
        for tx in (0..w).step_by(TILE) {
            let (cx, cy) = (x0 as f32 + tx as f32 + TILE as f32 / 2., y0 as f32 + ty as f32 + TILE as f32 / 2.);
            let list: Vec<u16> = all.iter().copied().filter(|&i| { let p = &parts[i as usize]; (p[0] - cx).abs() < p[2] + TILE as f32 / 2. && (p[1] - cy).abs() < p[2] + TILE as f32 / 2. }).collect();
            if list.is_empty() { continue; }
            // A fat ray for the tile, then one per pixel, find where the thin ones may start.
            let ray = |x: f32, y: f32| { let (o, d) = eye.ray(x0 as f32 + x, y0 as f32 + y); (turn.back(o), turn.back(d)) };
            let half = TILE as f32 / 2.;
            let Some(from) = reach(m, &list, &spheres, ray(tx as f32 + half, ty as f32 + half), if hand { 0.2 } else { f32::MIN }, fat(half)) else { continue };
            for y in ty..(ty + TILE).min(h) {
                for x in tx..(tx + TILE).min(w) {
                    let Some(from) = reach(m, &list, &spheres, ray(x as f32 + 0.5, y as f32 + 0.5), from, fat(0.5)) else { continue };
                    let mut hits: Vec<(u16, u16, V)> = Vec::with_capacity(SUB * SUB);
                    for (i, s) in [4, 0, 2, 6, 8, 1, 3, 5, 7].into_iter().enumerate() {
                        // Corners and middle agree: the rest would too.
                        if i == 5 && hits.len() == 5 && hits.iter().all(|q| q.1 == hits[0].1) { break; }
                        let (sx, sy) = (((s % SUB) as f32 + 0.5) / SUB as f32, ((s / SUB) as f32 + 0.5) / SUB as f32);
                        if let Some(hit) = trace(m, &list, &spheres, ray(x as f32 + sx, y as f32 + sy), from, 0.15 / ppu) { hits.push(hit); }
                    }
                    if hits.is_empty() { continue; }
                    // The part that covers most of the pixel wins it whole.
                    let votes = |k: u16| hits.iter().filter(|q| q.0 == k).count();
                    let part = hits.iter().map(|q| q.0).max_by_key(|&k| (votes(k) + if m.prims[hits.iter().find(|q| q.0 == k).unwrap().1 as usize].mat.thin { 2 } else { 0 }, u16::MAX - k)).unwrap();
                    let own: Vec<&(u16, u16, V)> = hits.iter().filter(|q| q.0 == part).collect();
                    let prim = own.iter().map(|q| q.1).max_by_key(|&k| (own.iter().filter(|q| q.1 == k).count(), u16::MAX - k)).unwrap();
                    let mat = m.prims[prim as usize].mat;
                    if hits.len() < if mat.thin { 2 } else { 4 } || mat.void { continue; }
                    let own: Vec<V> = own.iter().filter(|q| q.1 == prim).map(|q| q.2).collect();
                    let k = 1. / own.len() as f32;
                    let p = own.iter().fold(V::default(), |a, &b| a + b) * k;
                    let n = own.iter().step_by(own.len().div_ceil(3)).fold(V::default(), |a, &b| a + normal(m, &list, b, 0.55 / ppu)).norm();
                    let occ = occlusion(m, &all, p, n);
                    let shade = shadow(m, &all, p + n * 0.05, sky);
                    let (wn, wp) = (eye.normal(turn.go(n)), turn.go(p));
                    let near = eye.see(wp).2;
                    // Nothing may hide behind the floor or wall it is sunk in.
                    let out = match eye { Eye::Above => near.max(0.004), _ => m.flush.map_or(near, |y| near.max(y)) };
                    let wrap = wn.dot(LIGHT) * 0.5 + 0.5;
                    let lit = 0.02 + 0.84 * wrap.powf(1.3) * (0.62 + 0.38 * shade) * (0.4 + 0.6 * occ);
                    let glint = mat.spec * wn.dot((LIGHT + v(0., 0., 1.)).norm()).max(0.).powi(18);
                    let steps = mat.ramp.len() as f32;
                    let paint = mat.pat.map_or(0., |f| f(m.prims[prim as usize].local(p)));
                    let val = (0.5 + (lit - 0.5) * mat.gain) * steps + mat.bias + glint + paint;
                    let mut q = Px { part, mat, step: 0, fine: true, n: wn, out, near, rgb: None };
                    q.step = ((val * 2. - 0.5).floor() as i32).clamp(0, q.top());
                    grid[y * w + x] = Some(q);
                }
            }
        }
    }
    tidy(&mut grid, w);
    lines(&mut grid, w, if hand { 0.3 } else { 1. });
    for d in &m.dots {
        let (p, n) = (turn.go(d.p), eye.normal(turn.go(d.n)));
        let (sx, sy, near) = eye.see(p);
        if n.2 < 0.12 { continue; }
        let k = d.size as i32;
        let (x, y) = ((sx - (k - 1) as f32 / 2.).floor() as i32 - x0, (sy - (k - 1) as f32 / 2.).floor() as i32 - y0);
        for (x, y) in (0..k * k).map(|i| (x + i % k, y + i / k)) {
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { continue; }
            if let Some(q) = &mut grid[y as usize * w + x as usize] && q.near - near < 0.2 { q.rgb = Some((d.rgb, d.glow)); }
        }
    }
    let mut f = finish(&grid, w, h, -x0, -y0, m.outline);
    // Looked down on, a thing's near foot falls below its middle: it is that foot which stands on the ground.
    if let Eye::Front { peek, .. } = eye && peek > 0. { f.ay = f.ay.max(f.h as i32); }
    f
}

/// The stretch of the ray that can meet any of the listed parts, each grown by `fat`.
fn span(m: &Shot, list: &[u16], spheres: &[(V, f32)], (o, dir): (V, V), fat: f32) -> (f32, f32) {
    let (mut t, mut end) = (f32::MAX, f32::MIN);
    for &i in list {
        let (c, r) = spheres[i as usize];
        let along = (c - o).dot(dir);
        let side = (c - o) - dir * along;
        let off = (r + fat) * (r + fat) - side.dot(side);
        if off > 0. { t = t.min(along - off.sqrt()); end = end.max(along + off.sqrt()); }
    }
    (t, if m.below || m.eye.near() { end } else { end.min(if dir.2 < -1e-4 { (0.004 + fat * 2. + o.2) / -dir.2 } else if o.2 < -0.03 - fat { f32::MIN } else { f32::MAX }) })
}
/// How far a ray `fat` units thick gets before it might touch something.
fn reach(m: &Shot, list: &[u16], spheres: &[(V, f32)], (o, dir): (V, V), from: f32, fat: f32) -> Option<f32> {
    let (start, end) = span(m, list, spheres, (o, dir), fat);
    let mut t = start.max(from);
    for _ in 0..90 {
        if t > end { return None; }
        let d = m.dist(o + dir * t, list).0 - fat;
        if d < fat * 0.25 { return Some(t - fat * 0.5); }
        t += d;
    }
    Some(t)
}
fn trace(m: &Shot, list: &[u16], spheres: &[(V, f32)], (o, dir): (V, V), from: f32, near: f32) -> Option<(u16, u16, V)> {
    let (start, end) = span(m, list, spheres, (o, dir), 0.);
    let mut t = start.max(from);
    for _ in 0..90 {
        if t > end { return None; }
        let p = o + dir * t;
        let (d, part, prim) = m.dist(p, list);
        if d < near { return Some((part, prim, p)); }
        t += d.min(0.5) * 0.95;
    }
    None
}
fn normal(m: &Model, list: &[u16], p: V, e: f32) -> V {
    [v(1., -1., -1.), v(-1., -1., 1.), v(-1., 1., -1.), v(1., 1., 1.)].iter().fold(V::default(), |a, &k| a + k * m.dist(p + k * e, list).0)
}
fn occlusion(m: &Shot, all: &[u16], p: V, n: V) -> f32 {
    let mut o = 0.;
    for (h, k) in [(0.07, 3.2), (0.17, 1.7), (0.34, 0.8)] {
        let q = p + n * h;
        let mut d = m.dist(q, all).0;
        if m.grounded && !m.below && !m.eye.near() { d = d.min(q.2.max(0.) + 0.02); }
        o += (h - d).max(0.) * k;
    }
    (1. - o).clamp(0., 1.)
}
fn shadow(m: &Model, all: &[u16], p: V, dir: V) -> f32 {
    let (mut t, mut s) = (0.05, 1f32);
    for _ in 0..9 {
        let d = m.dist(p + dir * t, all).0;
        s = s.min(5. * d / t);
        if s < 0.02 || t > 0.9 { break; }
        t += d.clamp(0.05, 0.25);
    }
    s.clamp(0., 1.)
}

const NEAR4: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];
fn at(grid: &[Option<Px>], w: usize, x: i32, y: i32) -> Option<&Px> {
    if x < 0 || y < 0 || x >= w as i32 { return None; }
    grid.get(y as usize * w + x as usize)?.as_ref()
}

/// No lone pixels: a step nobody next door shares gives way to the one most of them do.
pub fn tidy(grid: &mut [Option<Px>], w: usize) {
    for _ in 0..2 {
        let old = grid.to_vec();
        for (i, q) in grid.iter_mut().enumerate() {
            let Some(q) = q else { continue };
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            let same = |dx, dy| at(&old, w, x + dx, y + dy).filter(|o| o.part == q.part && std::ptr::eq(o.mat.ramp, q.mat.ramp)).map(|o| o.step);
            let near: Vec<i32> = NEAR4.iter().filter_map(|&(dx, dy)| same(dx, dy)).collect();
            if near.len() < 2 || near.contains(&q.step) { continue; }
            q.step = *near.iter().max_by_key(|&&s| (near.iter().filter(|&&o| o == s).count(), -(s - q.step).abs())).unwrap();
        }
    }
}

/// Where one part passes in front of another, the one behind goes dark along the edge.
fn lines(grid: &mut [Option<Px>], w: usize, k: f32) {
    let old = grid.to_vec();
    for (i, q) in grid.iter_mut().enumerate() {
        let Some(q) = q else { continue };
        if q.mat.glow > 0.3 { continue; }
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        let over = NEAR4.iter().filter_map(|&(dx, dy)| at(&old, w, x + dx, y + dy)).any(|o| o.near - q.near > if o.part == q.part { 0.45 } else { 0.13 } * k);
        if over { q.step = if q.fine { (q.step - 4).clamp(0, 2) } else { (q.step - 2).clamp(0, 1) }; }
    }
}

pub fn finish(grid: &[Option<Px>], w: usize, h: usize, ax: i32, ay: i32, outline: bool) -> Frame {
    let mut f = Frame { w, h, ax, ay, color: vec![[0; 4]; w * h], aux: vec![[0; 4]; w * h] };
    for i in 0..w * h {
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        if let Some(q) = &grid[i] {
            let (rgb, glow) = q.color();
            f.color[i] = rgba(rgb);
            f.aux[i] = aux(q.n, q.out, glow);
        } else if outline {
            // Looked at from an empty pixel: what it borders, below first, since the upper contour catches light.
            let find = |dx, dy| at(grid, w, x + dx, y + dy).filter(|q| q.mat.glow < 0.48);
            let Some((q, top)) = find(0, -1).or(find(-1, 0)).or(find(1, 0)).map(|q| (q, false)).or(find(0, 1).map(|q| (q, true))) else { continue };
            f.color[i] = rgba(if top && q.step >= if q.fine { 4 } else { 2 } { mix(q.mat.ramp[0], q.mat.ramp[1], 0.6) } else { mix(INK, q.mat.ramp[0], 0.4) });
            f.aux[i] = aux(q.n, q.out, 0.);
        }
    }
    trim(&f)
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let c = |s: u32| { let (p, q) = ((a >> s & 255) as f32, (b >> s & 255) as f32); ((p + (q - p) * t).round() as u32) << s };
    c(16) | c(8) | c(0)
}

pub fn trim(f: &Frame) -> Frame {
    let full = |x: usize, y: usize| f.color[y * f.w + x][3] > 0;
    let ys: Vec<usize> = (0..f.h).filter(|&y| (0..f.w).any(|x| full(x, y))).collect();
    let xs: Vec<usize> = (0..f.w).filter(|&x| (0..f.h).any(|y| full(x, y))).collect();
    let (Some(&x0), Some(&y0)) = (xs.first(), ys.first()) else { return Frame::default() };
    let (w, h) = (xs[xs.len() - 1] + 1 - x0, ys[ys.len() - 1] + 1 - y0);
    let cut = |src: &[[u8; 4]]| (0..w * h).map(|i| src[(y0 + i / w) * f.w + x0 + i % w]).collect();
    Frame { w, h, ax: f.ax - x0 as i32, ay: f.ay - y0 as i32, color: cut(&f.color), aux: cut(&f.aux) }
}
