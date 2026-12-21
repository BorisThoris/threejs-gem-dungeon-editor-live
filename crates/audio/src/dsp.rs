//! The small parts everything else is built from. Nothing here allocates, and control values move once per block.

use std::f32::consts::PI;

/// Frames per internal block. Envelopes, pans and filters are recomputed once a block and ramped or held inside it.
pub const BLOCK: usize = 32;
pub type Buf = [f32; BLOCK];

/// One turn is 0..1. A corrected parabola: about -60 dB of error, a fraction of the cost of `f32::sin`.
#[inline(always)]
pub fn sine(p: f32) -> f32 {
    let x = p - 0.5;
    let y = x * (16. * x.abs() - 8.);
    0.225 * (y * y.abs() - y) + y
}
/// Into 0..1 for anything above -64. `floor` is a library call on baseline x86, and this runs per sample.
#[inline(always)]
pub fn wrap(p: f32) -> f32 { let q = p + 64.; q - q as i32 as f32 }
#[inline(always)]
pub fn soft(x: f32) -> f32 { x / (1. + x.abs()) }
/// Two to the x, to about one part in a million. Every envelope, pitch and corner asks for one each block, and the
/// library's costs ten times this.
#[inline]
pub fn exp2(x: f32) -> f32 {
    let x = x.clamp(-120., 120.);
    let whole = (x + 200.5) as i32 - 200;
    let r = (x - whole as f32) * std::f32::consts::LN_2;
    let y = 1. + r * (1. + r * (0.5 + r * (1. / 6. + r * (1. / 24. + r * (1. / 120. + r * (1. / 720.))))));
    f32::from_bits((y.to_bits() as i32 + (whole << 23)) as u32)
}
pub fn midi(n: f32) -> f32 { 440. * exp2((n - 69.) / 12.) }
/// Multiplier per `dt` for something that takes `t` seconds to fall by 60 dB.
pub fn fall(t: f32, dt: f32) -> f32 { exp2(-9.9658 * dt / t.max(1e-4)) }
/// One-pole coefficient for a corner frequency.
pub fn pole(f: f32, sr: f32) -> f32 { 1. - exp2(-9.0647 * f / sr) }

/// Xorshift. The callback's own dice: the simulation's are never touched.
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub u32);
impl Dice {
    pub fn new(seed: u32) -> Self { Dice(seed.wrapping_mul(0x9e3779b9) | 1) }
    #[inline(always)]
    pub fn next(&mut self) -> u32 { let mut x = self.0; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.0 = x; x }
    /// -1..1
    #[inline(always)]
    pub fn bi(&mut self) -> f32 { self.next() as i32 as f32 * (1. / 2147483648.) }
    /// 0..1
    #[inline(always)]
    pub fn unit(&mut self) -> f32 { (self.next() >> 8) as f32 * (1. / 16777216.) }
    pub fn chance(&mut self, p: f32) -> bool { self.unit() < p }
    pub fn below(&mut self, n: usize) -> usize { (self.unit() * n as f32) as usize }
    pub fn pick<T: Copy>(&mut self, list: &[T]) -> T { list[self.below(list.len())] }
    /// 1 +- `by`.
    pub fn jit(&mut self, by: f32) -> f32 { 1. + self.bi() * by }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pass { Low, Band, High }

/// Zero-delay state-variable filter (Simper): stays put when its cutoff is swept hard, which is most of what we do to it.
#[derive(Clone, Copy, Default, Debug)]
pub struct Svf { a: f32, b: f32, a1: f32, a2: f32, a3: f32, k: f32 }
impl Svf {
    pub fn set(&mut self, f: f32, q: f32, sr: f32) {
        let x = PI * (f / sr).clamp(0.0002, 0.4);
        // tan, near enough: within a cent or two wherever anyone could tell.
        let g = x * (15. - x * x) / (15. - 6. * x * x);
        self.k = 1. / q.max(0.3);
        self.a1 = 1. / (1. + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    /// The speck added to the input keeps a filter that is ringing out from sinking into denormals, which cost a hundred
    /// times what numbers do. (The web has no switch to turn them off.)
    #[inline(always)]
    fn tick(&mut self, x: f32) -> (f32, f32) {
        let v3 = x + 1e-18 - self.b;
        let v1 = self.a1 * self.a + self.a2 * v3;
        let v2 = self.b + self.a2 * self.a + self.a3 * v3;
        self.a = 2. * v1 - self.a;
        self.b = 2. * v2 - self.b;
        (v1, v2)
    }
    #[inline(always)]
    pub fn low(&mut self, x: f32) -> f32 { self.tick(x).1 }
    /// Unity at the centre, whatever the q.
    #[inline(always)]
    pub fn band(&mut self, x: f32) -> f32 { self.tick(x).0 * self.k }
    pub fn run(&mut self, pass: Pass, b: &mut Buf) {
        match pass {
            Pass::Low => for x in b { *x = self.tick(*x).1; },
            Pass::Band => for x in b { *x = self.tick(*x).0 * self.k; },
            Pass::High => for x in b { let (v1, v2) = self.tick(*x); *x -= self.k * v1 + v2; },
        }
    }
    pub fn clear(&mut self) { self.a = 0.; self.b = 0.; }
}

/// Rounds the corner of a falling edge so a saw does not alias into a whistle.
#[inline(always)]
fn blep(p: f32, dp: f32) -> f32 {
    if p < dp { let t = p / dp; t + t - t * t - 1. } else if p > 1. - dp { let t = (p - 1.) / dp; t * t + t + t + 1. } else { 0. }
}
/// A saw at a phase, with no branches, so that a block of them runs side by side.
#[inline(always)]
pub fn saw_at(p: f32, dp: f32) -> f32 {
    let (t, u) = (p / dp, (p - 1.) / dp);
    let early = if p < dp { t + t - t * t - 1. } else { 0. };
    let late = if p > 1. - dp { u * u + u + u + 1. } else { 0. };
    2. * p - 1. - early - late
}
#[inline(always)]
pub fn saw(p: &mut f32, dp: f32) -> f32 {
    let y = 2. * *p - 1. - blep(*p, dp);
    *p += dp;
    if *p >= 1. { *p -= 1.; }
    y
}
#[inline(always)]
pub fn pulse(p: &mut f32, dp: f32, w: f32) -> f32 {
    let q = wrap(*p - w);
    let y = (if *p < w { 1. } else { -1. }) + blep(*p, dp) - blep(q, dp) + 1. - 2. * w;
    *p += dp;
    if *p >= 1. { *p -= 1.; }
    y
}

/// Walks toward a target; `k` is per block.
#[inline(always)]
pub fn ease(v: &mut f32, to: f32, k: f32) { *v += (to - *v) * k; if (*v - to).abs() < 1e-5 { *v = to; } }
