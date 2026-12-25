//! Sines, angles and powers that are the same to the last bit on every machine.
//!
//! `f32::sin`, `atan2`, `hypot` and their like come from the library of the machine, and each has its own: Linux, Windows and
//! the browser part in the last place, and one library may even go another way on another processor. Rules may not: those who
//! play together send each other only what they press. So nothing in `matter` and `core` calls those (`tests/same.rs` in core looks), but
//! these, which are made of nothing except plus, minus, times, divided and the square root of `f64`. Those are laid down to the bit
//! wherever this runs. The compiler never joins or reorders them by itself, so nobody may write `mul_add` here.
//!
//! They are worked out in `f64` and rounded once at the end: nearly always the `f32` next to the truth.

/// Under names of their own, because a number's own `sin` would always go before a trait's. `scripts/same.py` puts them in.
pub trait Same: Sized {
    fn sine(self) -> Self;
    fn cosine(self) -> Self;
    fn sine_cosine(self) -> (Self, Self);
    fn tangent(self) -> Self;
    fn arcsine(self) -> Self;
    fn arccosine(self) -> Self;
    fn arctangent(self) -> Self;
    /// `atan2`: how `(x, self)` is turned.
    fn arctangent2(self, x: Self) -> Self;
    /// `hypot`: how long `(self, y)` is.
    fn hypotenuse(self, y: Self) -> Self;
    fn cube_root(self) -> Self;
    /// `exp`.
    fn exponential(self) -> Self;
    fn logarithm2(self) -> Self;
    /// `ln`.
    fn logarithm(self) -> Self;
    /// `powf`. Nothing below zero has one.
    fn power_of(self, n: Self) -> Self;
    /// `powi`.
    fn raised(self, n: i32) -> Self;
    /// `total_cmp`, but what is no number comes last and all of those are alike: which sign one has is up to the processor.
    fn against(&self, o: &Self) -> std::cmp::Ordering;
}

/// The larger and the smaller of two. Of `0` and `-0` nobody promises which one `f32::max` gives, and a browser gives another than a desk;
/// half a turn may hang on it. Here it is the other one if neither is larger. As with `max`, a number goes before what is none.
/// Whole numbers have these too, because `scripts/same.py` cannot see which kind stands before the dot.
pub trait Alike: Sized {
    fn larger(self, o: Self) -> Self;
    fn smaller(self, o: Self) -> Self;
}
macro_rules! floats { ($($t:ty)+) => { $(impl Alike for $t {
    #[inline(always)]
    fn larger(self, o: $t) -> $t { if self > o || o.is_nan() { self } else { o } }
    #[inline(always)]
    fn smaller(self, o: $t) -> $t { if self < o || o.is_nan() { self } else { o } }
})+ } }
macro_rules! whole { ($($t:ty)+) => { $(impl Alike for $t {
    #[inline(always)]
    fn larger(self, o: $t) -> $t { Ord::max(self, o) }
    #[inline(always)]
    fn smaller(self, o: $t) -> $t { Ord::min(self, o) }
})+ } }
floats!(f32 f64);
whole!(u8 u16 u32 u64 u128 usize i8 i16 i32 i64 isize);
/// Of whole numbers there may be none; no fraction is `Ord`.
impl<T: Ord> Alike for Option<T> {
    fn larger(self, o: Self) -> Self { Ord::max(self, o) }
    fn smaller(self, o: Self) -> Self { Ord::min(self, o) }
}

use std::collections::{HashMap, HashSet, hash_map::Entry};
use std::hash::Hash;

/// A `HashMap` for finding things in, and for nothing else: it has another order every time, so nobody can go through it. Whoever has to
/// takes a `BTreeMap`. `scripts/same.py` puts these in as well.
#[derive(Clone)]
pub struct Found<K, V>(HashMap<K, V>);
/// Says how many there are, and not in what order: a sum may be made of this text.
impl<K, V> std::fmt::Debug for Found<K, V> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{} found", self.0.len()) } }
impl<K, V> Default for Found<K, V> { fn default() -> Self { Found(HashMap::new()) } }
impl<K: Eq + Hash, V> Found<K, V> {
    pub fn new() -> Self { Self::default() }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn clear(&mut self) { self.0.clear(); }
    #[inline]
    pub fn get(&self, k: &K) -> Option<&V> { self.0.get(k) }
    #[inline]
    pub fn get_mut(&mut self, k: &K) -> Option<&mut V> { self.0.get_mut(k) }
    #[inline]
    pub fn contains_key(&self, k: &K) -> bool { self.0.contains_key(k) }
    #[inline]
    pub fn insert(&mut self, k: K, v: V) -> Option<V> { self.0.insert(k, v) }
    pub fn remove(&mut self, k: &K) -> Option<V> { self.0.remove(k) }
    #[inline]
    pub fn entry(&mut self, k: K) -> Entry<'_, K, V> { self.0.entry(k) }
}
impl<K: Eq + Hash, V> std::ops::Index<&K> for Found<K, V> { type Output = V; #[inline] fn index(&self, k: &K) -> &V { &self.0[k] } }
impl<K: Eq + Hash, V> FromIterator<(K, V)> for Found<K, V> { fn from_iter<I: IntoIterator<Item = (K, V)>>(i: I) -> Self { Found(i.into_iter().collect()) } }
impl<K: Eq + Hash, V, const N: usize> From<[(K, V); N]> for Found<K, V> { fn from(a: [(K, V); N]) -> Self { a.into_iter().collect() } }

/// A `HashSet` in the same way: it says whether something is in it, and not what is.
#[derive(Clone)]
pub struct Seen<K>(HashSet<K>);
impl<K> std::fmt::Debug for Seen<K> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{} seen", self.0.len()) } }
impl<K> Default for Seen<K> { fn default() -> Self { Seen(HashSet::new()) } }
impl<K: Eq + Hash> Seen<K> {
    pub fn new() -> Self { Self::default() }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn clear(&mut self) { self.0.clear(); }
    #[inline]
    pub fn contains(&self, k: &K) -> bool { self.0.contains(k) }
    #[inline]
    pub fn insert(&mut self, k: K) -> bool { self.0.insert(k) }
    pub fn remove(&mut self, k: &K) -> bool { self.0.remove(k) }
}
impl<K: Eq + Hash> FromIterator<K> for Seen<K> { fn from_iter<I: IntoIterator<Item = K>>(i: I) -> Self { Seen(i.into_iter().collect()) } }

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LOG2_E, PI, TAU};

/// The sum of `c[k] * z^k`.
#[inline(always)]
fn row<const N: usize>(z: f64, c: [f64; N]) -> f64 { let mut s = c[N - 1]; for k in (0..N - 1).rev() { s = s * z + c[k]; } s }

/// Sine and cosine of what is left of `x` after taking out quarter turns, and how many of those there were.
#[inline(always)]
fn turned(x: f32) -> (f64, f64, i32) {
    /// Added and taken away again, it leaves a whole number.
    const WHOLE: f64 = 6_755_399_441_055_744.;
    let x = x as f64;
    // So far out an `f32` steps over whole turns: any answer will do, if it is the same one.
    let x = if x.abs() < 1e8 { x } else { x % TAU };
    let n = (x * std::f64::consts::FRAC_2_PI + WHOLE) - WHOLE;
    // A quarter turn in two pieces, the first short enough that `n` times it is exact.
    let r = x - n * 1.570_796_310_901_641_8 - n * 1.589_325_477_352_819_7e-8;
    let z = r * r;
    let s = r * row(z, [1., -0.166_666_666_416_265_24, 0.008_333_329_385_889_463, -0.000_198_393_348_360_966_32, 0.000_002_718_311_493_989_822]);
    let c = row(z, [1., -0.499_999_997_251_031, 0.041_666_623_323_739_06, -0.001_388_676_377_460_993, 0.000_024_390_448_796_277_41]);
    (s, c, n as i32)
}

/// How `(x, y)` is turned. No number if either is none.
#[inline(always)]
fn angle(y: f64, x: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    let (less, more) = if ay > ax { (ax, ay) } else { (ay, ax) };
    // Beyond an eighth of a half turn it is counted from the diagonal, so that the row is short.
    let far = less > more * 0.414_213_562_373_095_03 || less == f64::INFINITY && more == f64::INFINITY;
    let (a, b) = if far { (less - more, less + more) } else { (less, more) };
    let t = if less == 0. && more == 0. || less == f64::INFINITY && more == f64::INFINITY { 0. } else { a / b };
    let r = t * row(t * t, [0.999_999_999_999_277_1, -0.333_333_332_787_387_6, 0.199_999_932_218_167_2, -0.142_853_924_079_670_93, 0.111_035_540_007_185_45, -0.089_933_801_165_443_94, 0.069_776_943_467_009_44, -0.037_713_196_839_049_4]);
    let r = if far { FRAC_PI_4 + r } else { r };
    let r = if ay > ax { FRAC_PI_2 - r } else { r };
    let r = if x.is_sign_negative() { PI - r } else { r };
    if y.is_sign_negative() { -r } else { r }
}

/// Two to the power of `x`.
#[inline(always)]
fn two_to(x: f64) -> f64 {
    let x = if x > 1000. { 1000. } else if x < -1000. { -1000. } else { x };
    let n = (x + 0.5).floor();
    let part = row(x - n, [0.999_999_999_999_763_1, 0.693_147_180_546_513, 0.240_226_506_988_804_43, 0.055_504_109_393_418_22, 0.009_618_128_542_850_725, 0.001_333_345_206_227_829_6, 0.000_154_038_517_564_368_9, 0.000_015_309_737_401_347_69, 0.000_001_317_585_662_010_563_7]);
    part * f64::from_bits(((n as i64 + 1023) as u64) << 52)
}
/// Which power of two `x` is. Every `f32` is an ordinary `f64`, so nothing is too small to be taken apart.
#[inline(always)]
fn two_is(x: f64) -> f64 {
    if !(x > 0. && x < f64::INFINITY) { return if x == 0. { f64::NEG_INFINITY } else if x > 0. { x } else { f64::NAN }; }
    const HALF: u64 = 0x3fe6_a09e_667f_3bcd; // The root of a half: what is taken off leaves between that and the root of two.
    let e = (x.to_bits().wrapping_sub(HALF) as i64) >> 52;
    let m = f64::from_bits(x.to_bits().wrapping_sub((e as u64) << 52));
    let t = (m - 1.) / (m + 1.);
    e as f64 + t * row(t * t, [2.885_390_081_777_85, 0.961_796_694_113_035_8, 0.577_077_942_456_335_8, 0.412_209_242_776_089_06, 0.319_906_106_020_002_47, 0.282_894_099_912_706_64])
}

impl Same for f32 {
    #[inline]
    fn sine(self) -> f32 { let (s, c, n) = turned(self); let v = if n & 1 == 0 { s } else { c }; (if n & 2 == 0 { v } else { -v }) as f32 }
    #[inline]
    fn cosine(self) -> f32 { let (s, c, n) = turned(self); let v = if n & 1 == 0 { c } else { s }; (if (n + 1) & 2 == 0 { v } else { -v }) as f32 }
    #[inline]
    fn sine_cosine(self) -> (f32, f32) {
        let (s, c, n) = turned(self);
        let (s, c) = if n & 1 == 0 { (s, c) } else { (c, s) };
        ((if n & 2 == 0 { s } else { -s }) as f32, (if (n + 1) & 2 == 0 { c } else { -c }) as f32)
    }
    #[inline]
    fn tangent(self) -> f32 { let (s, c, n) = turned(self); (if n & 1 == 0 { s / c } else { -c / s }) as f32 }
    #[inline]
    fn arcsine(self) -> f32 { let x = self as f64; angle(x, ((1. - x) * (1. + x)).sqrt()) as f32 }
    #[inline]
    fn arccosine(self) -> f32 { let x = self as f64; angle(((1. - x) * (1. + x)).sqrt(), x) as f32 }
    #[inline]
    fn arctangent(self) -> f32 { angle(self as f64, 1.) as f32 }
    #[inline]
    fn arctangent2(self, x: f32) -> f32 { angle(self as f64, x as f64) as f32 }
    #[inline]
    fn hypotenuse(self, y: f32) -> f32 { let (x, y) = (self as f64, y as f64); (x * x + y * y).sqrt() as f32 }
    #[inline]
    fn cube_root(self) -> f32 {
        let x = (self as f64).abs();
        if !(x > 0. && x < f64::INFINITY) { return self; }
        let r = two_to(two_is(x) / 3.);
        let r = r - (r - x / (r * r)) / 3.;
        (if self < 0. { -r } else { r }) as f32
    }
    #[inline]
    fn exponential(self) -> f32 { two_to(self as f64 * LOG2_E) as f32 }
    #[inline]
    fn logarithm2(self) -> f32 { two_is(self as f64) as f32 }
    #[inline]
    fn logarithm(self) -> f32 { (two_is(self as f64) * LN_2) as f32 }
    #[inline]
    fn power_of(self, n: f32) -> f32 { if n == 0. { 1. } else { two_to(two_is(self as f64) * n as f64) as f32 } }
    #[inline]
    fn raised(self, n: i32) -> f32 {
        let (mut r, mut by, mut left) = (1., self, n.unsigned_abs());
        loop {
            if left & 1 == 1 { r *= by; }
            left >>= 1;
            if left == 0 { return if n < 0 { 1. / r } else { r }; }
            by *= by;
        }
    }
    #[inline]
    fn against(&self, o: &f32) -> std::cmp::Ordering {
        let k = |v: f32| if v.is_nan() { f32::from_bits(0x7fc0_0000) } else { v };
        k(*self).total_cmp(&k(*o))
    }
}

#[cfg(test)]
mod tests {
    use super::{Alike, Same};

    /// How far apart two are, in steps of `f32`.
    fn steps(a: f32, b: f32) -> u32 {
        if a == b || a.is_nan() && b.is_nan() { return 0; }
        let k = |v: f32| { let b = v.to_bits() as i32; if b < 0 { i32::MIN - b } else { b } };
        k(a).abs_diff(k(b))
    }
    /// Against the machine's own, at every few hundredth number there is.
    fn near(name: &str, most: u32, from: f32, ours: impl Fn(f32) -> f32, truth: impl Fn(f64) -> f64) {
        let (mut worst, mut off, mut n) = ((0, 0f32), 0u32, 0u32);
        for b in (0..=u32::MAX).step_by(397) {
            let x = f32::from_bits(b);
            if !(x.abs() <= from) { continue; }
            let d = steps(ours(x), truth(x as f64) as f32);
            n += 1; off += (d > 0) as u32;
            if d > worst.0 { worst = (d, x); }
        }
        println!("{name}: {off} of {n} are not the nearest, the worst by {} at {:?}", worst.0, worst.1);
        assert!(worst.0 <= most, "{name} of {:?} is off by {}", worst.1, worst.0);
        assert!(off < n / 50, "{name}: {off} of {n}");
    }
    #[test]
    fn they_are_next_to_the_truth() {
        near("sine", 1, 1e5, |x| x.sine(), f64::sin);
        near("cosine", 1, 1e5, |x| x.cosine(), f64::cos);
        near("tangent", 1, 1e5, |x| x.tangent(), f64::tan);
        near("arctangent", 1, f32::MAX, |x| x.arctangent(), f64::atan);
        near("arcsine", 1, 1., |x| x.arcsine(), f64::asin);
        near("arccosine", 1, 1., |x| x.arccosine(), f64::acos);
        near("exponential", 1, 100., |x| x.exponential(), f64::exp);
        near("logarithm2", 1, f32::MAX, |x| x.abs().logarithm2(), |x| x.abs().log2());
        near("logarithm", 1, f32::MAX, |x| x.abs().logarithm(), |x| x.abs().ln());
        near("cube root", 1, f32::MAX, |x| x.cube_root(), f64::cbrt);
        near("to the 2.2", 1, 1e9, |x| x.abs().power_of(2.2), |x| x.abs().powf(2.2f32 as f64));
        for k in [0.3f32, -7., 1e-20, 4e12] {
            near("arctangent2 y", 1, f32::MAX, |x| x.arctangent2(k), |x| x.atan2(k as f64));
            near("arctangent2 x", 1, f32::MAX, |x| k.arctangent2(x), |x| (k as f64).atan2(x));
            near("hypotenuse", 1, 1e30, |x| x.hypotenuse(k), |x| x.hypot(k as f64));
        }
    }
    #[test]
    fn the_odd_ones_are_as_everywhere() {
        let odd = [0f32, -0., 1., -1., f32::INFINITY, f32::NEG_INFINITY, f32::NAN, f32::MAX, 1e-45];
        for y in odd { for x in odd { let (a, b) = (y.arctangent2(x), y.atan2(x)); assert!(steps(a, b) < 2 && (a.is_nan() || a.is_sign_negative() == b.is_sign_negative()), "{y} {x}: {a} {b}"); } }
        for x in odd {
            assert_eq!((x.sine().is_nan(), x.cosine().is_nan()), (!x.is_finite(), !x.is_finite()), "{x}");
            assert!(steps(x.sine_cosine().0, x.sine()) == 0 && steps(x.sine_cosine().1, x.cosine()) == 0, "{x}");
            assert!(steps(x.cube_root(), x.cbrt()) < 2, "{x}");
            assert!(steps(x.exponential(), x.exp()) < 2, "{x}");
            assert!(steps(x.logarithm2(), x.log2()) < 2 && steps(x.logarithm(), x.ln()) < 2, "{x}");
        }
        assert_eq!((0f32.power_of(2.), 0f32.power_of(0.), 3f32.power_of(2.), 2f32.raised(-2), 3f32.raised(5)), (0., 1., 9., 0.25, 243.));
        // A whole turn and its quarters come out as one expects of them.
        assert_eq!((0f32.sine(), 0f32.cosine(), std::f32::consts::PI.cosine(), 3f32.hypotenuse(4.), 1f32.arctangent2(1.)), (0., 1., -1., 5., std::f32::consts::FRAC_PI_4));
        assert!((-0f32).sine().is_sign_negative());
    }
    /// `f32::max` leaves this open: on Linux and in WebAssembly it gives two answers to the same question.
    #[test]
    fn neither_zero_is_larger() {
        use std::hint::black_box as b;
        let bits = |v: f32| v.to_bits();
        for (x, y) in [(0f32, -0f32), (-0., 0.)] {
            assert_eq!((bits(b(x).larger(b(y))), bits(b(x).smaller(b(y)))), (bits(y), bits(y)));
            assert_eq!(b(x as f64).larger(b(y as f64)).to_bits(), (y as f64).to_bits());
        }
        let none = f32::NAN;
        assert_eq!((none.larger(1.), 1f32.larger(none), none.smaller(1.), 1f32.smaller(none), 2f32.larger(1.), 2f32.smaller(1.), 3i32.larger(4)), (1., 1., 1., 1., 2., 1., 4));
        // The sign of no number is up to the processor: PCs make it with one, phones without.
        let mut l = [-none, 1., none, -1., f32::INFINITY];
        l.sort_by(|a, b| a.against(b));
        assert_eq!(l[..3], [-1., 1., f32::INFINITY]);
        assert_eq!(none.against(&-none), std::cmp::Ordering::Equal);
    }
}
