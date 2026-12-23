//! Getting about: distance fields for pursuit and sound, straight lines for light, and circles sliding along walls.

use crate::map::{Floor, OPAQUE, ROUND, ROUND_R, SOLID};

pub const FAR: u16 = u16::MAX;

/// A distance field over the tile grid. One breadth-first pass answers "how far, and which way" for every body chasing
/// the same target, so a floor full of pursuers costs one search. Buffers are reused; nothing allocates.
#[derive(Default, Clone)]
pub struct Field { pub d: Vec<u16>, q: Vec<u32>, w: usize }
/// Only the tile it was last filled from. All the rest follows from that and the walls: see `again`.
impl crate::pack::Pack for Field {
    fn put(&self, o: &mut crate::pack::Out) { let Field { d: _, q, w: _ } = self; Source { tile: q.first().copied().unwrap_or(0) }.put(o); }
    fn get(i: &mut crate::pack::In) -> Option<Field> { let Source { tile } = Source::get(i)?; Some(Field { d: vec![], q: vec![tile], w: 0 }) }
    fn shape(s: &mut crate::pack::Shape) { Source::shape(s); }
}
struct Source { tile: u32 }
crate::pack::pack!(Source { tile });

impl Field {
    pub fn new(f: &Floor) -> Self { let n = (f.w * f.h) as usize; Field { d: vec![FAR; n], q: vec![0; n], w: f.w as usize } }
    /// One that has just been read is filled as it was, if what it says still `holds`. If not, whoever wants it fills it first.
    pub(crate) fn again(&mut self, f: &Floor, blocked: &[bool], holds: bool) {
        let from = self.q.first().copied().unwrap_or(0) as usize;
        *self = Field::new(f);
        self.q[0] = from as u32;
        if holds { self.flood((from % self.w) as f32 + 0.5, (from / self.w) as f32 + 0.5, blocked, FAR - 1); }
    }

    /// The source tile is always allowed. A floor's outer ring is always solid, so neighbours stay in range.
    pub fn flood(&mut self, x: f32, y: f32, blocked: &[bool], limit: u16) {
        let w = self.w;
        self.d.fill(FAR);
        let s = y.floor() as usize * w + x.floor() as usize;
        if s >= self.d.len() || self.w == 0 { return; }
        self.d[s] = 0;
        self.q[0] = s as u32;
        let (mut head, mut tail) = (0, 1);
        while head < tail {
            let i = self.q[head] as usize;
            head += 1;
            let n = self.d[i] + 1;
            if n > limit { break; }
            for j in [i + 1, i.wrapping_sub(1), i + w, i.wrapping_sub(w)] {
                if j < self.d.len() && self.d[j] == FAR && !blocked[j] { self.d[j] = n; self.q[tail] = j as u32; tail += 1; }
            }
        }
    }

    pub fn at(&self, x: f32, y: f32) -> u16 {
        if x < 0. || y < 0. { return FAR; }
        self.d.get(y as usize * self.w + x as usize).copied().unwrap_or(FAR)
    }

    /// The next tile centre downhill (or uphill) from here. Cuts corners only where both sides are clear.
    pub fn step(&self, x: f32, y: f32, up: bool) -> Option<(f32, f32)> {
        let (tx, ty, w) = (x.floor() as i32, y.floor() as i32, self.w as i32);
        let get = |dx: i32, dy: i32| self.d.get(((ty + dy) * w + tx + dx) as usize).copied().unwrap_or(FAR);
        let here = get(0, 0);
        let mut best = if up && here == FAR { -1 } else { here as i32 };
        let mut to = None;
        for dy in -1..=1 { for dx in -1..=1 {
            let v = get(dx, dy);
            if v == FAR || dx == 0 && dy == 0 || dx != 0 && dy != 0 && (get(dx, 0) == FAR || get(0, dy) == FAR) { continue; }
            if if up { v as i32 > best } else { (v as i32) < best } { best = v as i32; to = Some(((tx + dx) as f32 + 0.5, (ty + dy) as f32 + 0.5)); }
        } }
        to
    }
}

/// How far a ball flies from (x, y) along `angle` before a wall or a shut door stops it, at most `reach`.
pub fn ray(f: &Floor, x: f32, y: f32, angle: f32, reach: f32) -> f32 {
    let (dx, dy) = (angle.cos(), angle.sin());
    let (mut tx, mut ty) = (x.floor() as i32, y.floor() as i32);
    let (ix, iy) = ((1. / dx).abs().min(1e9), (1. / dy).abs().min(1e9));
    let mut nx = if dx > 0. { tx as f32 + 1. - x } else { x - tx as f32 } * ix;
    let mut ny = if dy > 0. { ty as f32 + 1. - y } else { y - ty as f32 } * iy;
    loop {
        let d = nx.min(ny);
        if d >= reach { return reach; }
        if nx < ny { nx += ix; tx += if dx > 0. { 1 } else { -1 }; } else { ny += iy; ty += if dy > 0. { 1 } else { -1 }; }
        if tx < 0 || ty < 0 || tx >= f.w || ty >= f.h || f.flags[(ty * f.w + tx) as usize] & OPAQUE != 0 { return d; }
    }
}

/// Whether light travels from a to b. A grid walk; round furniture blocks by its own width when `props`.
pub fn clear(f: &Floor, ax: f32, ay: f32, bx: f32, by: f32, props: bool) -> bool {
    let (mut x, mut y) = (ax.floor() as i32, ay.floor() as i32);
    let (ex, ey, dx, dy) = (bx.floor() as i32, by.floor() as i32, bx - ax, by - ay);
    let (sx, sy) = (if dx > 0. { 1 } else { -1 }, if dy > 0. { 1 } else { -1 });
    let ix = if dx != 0. { (1. / dx).abs() } else { 1e9 };
    let iy = if dy != 0. { (1. / dy).abs() } else { 1e9 };
    let mut tx = if dx == 0. { 1e9 } else { (if dx > 0. { x as f32 + 1. - ax } else { ax - x as f32 }) * ix };
    let mut ty = if dy == 0. { 1e9 } else { (if dy > 0. { y as f32 + 1. - ay } else { ay - y as f32 }) * iy };
    let len2 = (dx * dx + dy * dy).max(1e-6);
    for _ in 0..128 {
        if x == ex && y == ey { return true; }
        if tx < ty { tx += ix; x += sx; } else { ty += iy; y += sy; }
        if x == ex && y == ey { return true; }
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return false; }
        let g = f.flags[(y * f.w + x) as usize];
        if g & OPAQUE != 0 { return false; }
        if props && g & ROUND != 0 {
            let (cx, cy) = (x as f32 + 0.5 - ax, y as f32 + 0.5 - ay);
            let u = (cx * dx + cy * dy) / len2;
            let (px, py) = (cx - dx * u, cy - dy * u);
            if u > 0. && u < 1. && px * px + py * py < ROUND_R * ROUND_R { return false; }
        }
    }
    false
}

/// Is a circle at (x, y) touching anything it may not stand in? Furniture is round-cornered, so bodies brush past it.
pub fn bumps(f: &Floor, x: f32, y: f32, r: f32, blocked: &[bool]) -> bool {
    for ty in (y - r).floor() as i32..=(y + r).floor() as i32 { for tx in (x - r).floor() as i32..=(x + r).floor() as i32 {
        if tx < 0 || ty < 0 || tx >= f.w || ty >= f.h { return true; }
        let i = (ty * f.w + tx) as usize;
        if !blocked[i] { continue; }
        if f.flags[i] & SOLID != 0 && f.flags[i] & OPAQUE == 0 && (x - tx as f32 - 0.5).hypot(y - ty as f32 - 0.5) > r + 0.4 { continue; }
        return true;
    } }
    false
}

/// Slides a circle along the grid. Returns the new position and whether anything stopped it.
pub fn slide(f: &Floor, mut x: f32, mut y: f32, dx: f32, dy: f32, r: f32, blocked: &[bool]) -> (f32, f32, bool) {
    let steps = (dx.abs().max(dy.abs()) / 0.2).ceil().max(1.);
    let (sx, sy) = (dx / steps, dy / steps);
    // Something already overlapping (a door that shut on it, furniture it was thrown into) may always squeeze out.
    let r = if bumps(f, x, y, r, blocked) { r * 0.3 } else { r };
    let mut hit = false;
    for _ in 0..steps as i32 {
        if bumps(f, x + sx, y, r, blocked) { hit = true } else { x += sx }
        if bumps(f, x, y + sy, r, blocked) { hit = true } else { y += sy }
    }
    (x, y, hit)
}
