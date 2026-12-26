//! Points, rotations and repeatable noise.
//!
//! A figure's own space: x forward, y right, z up. One unit is one tile.

use crate::same::Same;
use crate::same::Alike;
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct V(pub f32, pub f32, pub f32);
pub const fn v(x: f32, y: f32, z: f32) -> V { V(x, y, z) }
impl Add for V { type Output = V; #[inline] fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1, self.2 + o.2) } }
impl Sub for V { type Output = V; #[inline] fn sub(self, o: V) -> V { V(self.0 - o.0, self.1 - o.1, self.2 - o.2) } }
impl Neg for V { type Output = V; #[inline] fn neg(self) -> V { V(-self.0, -self.1, -self.2) } }
impl Mul<f32> for V { type Output = V; #[inline] fn mul(self, k: f32) -> V { V(self.0 * k, self.1 * k, self.2 * k) } }
impl V {
    #[inline] pub fn dot(self, o: V) -> f32 { self.0 * o.0 + self.1 * o.1 + self.2 * o.2 }
    #[inline] pub fn len(self) -> f32 { self.dot(self).sqrt() }
    #[inline] pub fn norm(self) -> V { self * (1. / self.len().larger(1e-6)) }
    #[inline] pub fn cross(self, o: V) -> V { V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0) }
    pub fn lerp(self, o: V, t: f32) -> V { self + (o - self) * t }
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }

/// A rotation, stored as the images of the three axes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct R(pub V, pub V, pub V);
impl R {
    pub const ID: R = R(V(1., 0., 0.), V(0., 1., 0.), V(0., 0., 1.));
    #[inline] pub fn go(self, p: V) -> V { self.0 * p.0 + self.1 * p.1 + self.2 * p.2 }
    #[inline] pub fn back(self, p: V) -> V { V(self.0.dot(p), self.1.dot(p), self.2.dot(p)) }
    /// Applies `o` first, then `self`.
    #[inline] pub fn then(self, o: R) -> R { R(self.go(o.0), self.go(o.1), self.go(o.2)) }
    /// Part of the way to another, the short way round. What the axes have beyond a rotation goes along.
    pub fn blend(self, o: R, k: f32) -> R {
        let size = |a: V, b: V| lerp(a.len(), b.len(), k);
        let line = |a: V, b: V| { let c = a.lerp(b, k); c * (size(a, b) / c.len().larger(1e-6)) };
        if self.0.dot(o.0).smaller(self.1.dot(o.1)).smaller(self.2.dot(o.2)) > 0. { return R(line(self.0, o.0), line(self.1, o.1), line(self.2, o.2)); }
        let (p, mut q) = (self.quat(), o.quat());
        if (0..4).map(|i| p[i] * q[i]).sum::<f32>() < 0. { q = q.map(|x| -x); }
        let m = [0, 1, 2, 3].map(|i| lerp(p[i], q[i], k));
        let l = 1. / m.iter().map(|x| x * x).sum::<f32>().sqrt().larger(1e-6);
        let [w, x, y, z] = m.map(|x| x * l);
        R(v(1. - 2. * (y * y + z * z), 2. * (x * y + w * z), 2. * (x * z - w * y)) * size(self.0, o.0),
          v(2. * (x * y - w * z), 1. - 2. * (x * x + z * z), 2. * (y * z + w * x)) * size(self.1, o.1),
          v(2. * (x * z + w * y), 2. * (y * z - w * x), 1. - 2. * (x * x + y * y)) * size(self.2, o.2))
    }
    fn quat(self) -> [f32; 4] {
        let (a, b, c) = (self.0.norm(), self.1.norm(), self.2.norm());
        let t = a.0 + b.1 + c.2;
        if t > 0. { let s = (t + 1.).sqrt() * 2.; return [s * 0.25, (b.2 - c.1) / s, (c.0 - a.2) / s, (a.1 - b.0) / s]; }
        if a.0 > b.1 && a.0 > c.2 { let s = (1. + a.0 - b.1 - c.2).larger(1e-6).sqrt() * 2.; return [(b.2 - c.1) / s, s * 0.25, (b.0 + a.1) / s, (c.0 + a.2) / s]; }
        if b.1 > c.2 { let s = (1. + b.1 - a.0 - c.2).larger(1e-6).sqrt() * 2.; return [(c.0 - a.2) / s, (b.0 + a.1) / s, s * 0.25, (c.1 + b.2) / s]; }
        let s = (1. + c.2 - a.0 - b.1).larger(1e-6).sqrt() * 2.;
        [(a.1 - b.0) / s, (c.0 + a.2) / s, (c.1 + b.2) / s, s * 0.25]
    }
}
/// A value that is `of[i]` at t = i / n and glides between.
pub fn track(of: &[f32], t: f32) -> f32 { let x = (t * of.len() as f32).clamp(0., of.len() as f32 - 1.); let i = x as usize; lerp(of[i], of[(i + 1).smaller(of.len() - 1)], smooth(0., 1., x.fract())) }
/// 0 to 1 and back, once a turn.
pub fn sway(t: f32) -> f32 { 0.5 - 0.5 * (t * std::f32::consts::TAU).cosine() }
/// Turn towards the right.
pub fn yaw(a: f32) -> R { let (s, c) = a.sine_cosine(); R(V(c, s, 0.), V(-s, c, 0.), V(0., 0., 1.)) }
/// Tip forward.
pub fn pitch(a: f32) -> R { let (s, c) = a.sine_cosine(); R(V(c, 0., -s), V(0., 1., 0.), V(s, 0., c)) }
/// Tip to the right.
pub fn roll(a: f32) -> R { let (s, c) = a.sine_cosine(); R(V(1., 0., 0.), V(0., c, -s), V(0., s, c)) }
/// z along `dir`, x as near `edge` as it can be.
pub fn aim(dir: V, edge: V) -> R {
    let z = dir.norm();
    let mut x = edge - z * edge.dot(z);
    if x.len() < 1e-3 { x = V(0., 1., 0.) - z * z.1; }
    let x = x.norm();
    R(x, z.cross(x), z)
}

/// Repeatable noise, 0..1.
pub fn hash(mut n: u32) -> f32 {
    n = (n ^ 61) ^ (n >> 16);
    n = n.wrapping_mul(9);
    n ^= n >> 4;
    n = n.wrapping_mul(0x27d4_eb2d);
    n ^= n >> 15;
    (n & 0xffff) as f32 / 65535.
}
pub fn hash2(x: i32, y: i32, s: u32) -> f32 { hash((x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ s.wrapping_mul(0xc2b2_ae35)) }
