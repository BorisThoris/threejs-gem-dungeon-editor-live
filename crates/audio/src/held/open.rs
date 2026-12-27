//! What is always to be heard out of doors: wind, what it goes through, rain, and crickets by night. Birds are `birds.rs`.

use super::*;

/// `x`: how hard it blows on whoever listens, gust and all: that is the sky's to say (`outside`). Air alone, with a whistle in it when
/// it is hard. No two moments of it are quite the same.
pub(super) fn wind(s: &mut State, b: &mut Buf, sr: f32) -> f32 {
    let x = s.now.x;
    let (u, v) = (s.sway(0, 0.19, sr), s.sway(1, 0.43, sr));
    let stir = 0.75 + 0.25 * u + 0.15 * x * v;
    s.f[0].set(170. + 330. * x * stir, 0.9, sr);
    s.f[1].set(480. + 520. * x * stir, 3.5, sr);
    let (low, whistle) = (0.5 * stir, 0.18 * stir * x * x);
    for y in b.iter_mut() { let n = s.dice.bi(); *y = s.f[0].low(n) * low + s.f[1].band(n) * whistle; }
    0.06
}
/// `x`: 0 needles, which sigh, to 1 grass, which hisses; broad leaves are between, and patter. How loud is all the gust there.
pub(super) fn leaves(s: &mut State, b: &mut Buf, sr: f32) -> f32 {
    let (x, g) = (s.now.x, s.now.gain.min(1.));
    let u = s.sway(0, 0.37, sr);
    s.f[0].set((1100. + 3300. * x) * (0.9 + 0.2 * u) * (1. + 0.35 * g), 0.6, sr);
    s.f[1].set(3000. + 2600. * x, 1.6, sr);
    // Leaf on leaf: the harder it blows the thicker it comes. Needles hardly touch.
    let odds = ((30. + 900. * g) * (x * 3.).min(1.) / sr * 4294967296.) as u32;
    for y in b.iter_mut() {
        let n = s.dice.bi();
        let c = if s.dice.next() < odds { s.dice.bi() * 2.4 } else { 0. };
        *y = s.f[0].band(n) * 0.30 + s.f[1].band(c) * 0.45;
    }
    0.05
}
/// `x`: how hard it falls, 0 to 1: a hiss of all of it and a patter of what is near.
pub(super) fn rain(s: &mut State, b: &mut Buf, sr: f32) -> f32 {
    let x = s.now.x;
    let u = s.sway(0, 0.17, sr);
    s.f[0].set(5200. - 1400. * x, 0.6, sr);
    s.f[1].set(900. + 300. * u, 0.7, sr);
    s.f[2].set(2300. + 900. * u, 2.4, sr);
    let odds = ((60. + 520. * x) / sr * 4294967296.) as u32;
    let (hiss, wash) = (0.12 + 0.16 * x, 0.05 + 0.2 * x * x);
    for y in b.iter_mut() {
        let n = s.dice.bi();
        let c = if s.dice.next() < odds { s.dice.bi() * 3. } else { 0. };
        *y = s.f[0].band(n) * hiss + s.f[1].low(n) * wash + s.f[2].band(c) * 0.5;
    }
    0.08
}
/// `x`: how much comes down, 0 to 1. A little of it splashes; a river is a roar that shakes, with a hiss over it that far off is gone.
pub(super) fn torrent(s: &mut State, b: &mut Buf, sr: f32) -> f32 {
    let x = s.now.x;
    let (u, v, w) = (s.sway(0, 0.31, sr), s.sway(1, 0.77, sr), s.sway(2, 2.9, sr));
    s.f[0].set(300. - 215. * x + 40. * u, 0.8, sr);
    s.f[1].set(760. - 300. * x + 120. * v, 0.8, sr);
    s.f[2].set(2600. + 700. * u, 0.7, sr);
    let odds = ((40. + 260. * x) / sr * 4294967296.) as u32;
    let (low, mid, hiss) = (0.3 + 1.1 * x * (0.8 + 0.2 * w), 0.22 + 0.16 * v, 0.06 + 0.1 * x);
    for y in b.iter_mut() {
        let n = s.dice.bi();
        let c = if s.dice.next() < odds { s.dice.bi() * 2. } else { 0. };
        *y = s.f[0].low(n) * low + s.f[1].band(n + c) * mid + s.f[2].band(n) * hiss;
    }
    0.1
}
/// `x`: how many times a second they chirp, which is how warm it is. Two of them, a little apart in pitch and in time.
pub(super) fn small(s: &mut State, b: &mut Buf, sr: f32) -> f32 {
    let x = s.now.x;
    let (u, v) = (s.sway(0, x, sr), s.sway(1, 0.83 * x, sr));
    let (fa, fb) = (4350. / sr, 3980. / sr);
    let (ga, gb) = (0.35 * ((u - 0.62) * 6.).clamp(0., 1.), 0.24 * ((v - 0.66) * 6.).clamp(0., 1.));
    let trill = 31. / sr;
    for y in b.iter_mut() {
        s.p[2] = wrap(s.p[2] + fa); s.p[3] = wrap(s.p[3] + fb); s.p[4] = wrap(s.p[4] + trill);
        let t = 0.5 + 0.5 * sine(s.p[4]);
        *y = (sine(s.p[2]) * ga + sine(s.p[3]) * gb) * t;
    }
    0.1
}
