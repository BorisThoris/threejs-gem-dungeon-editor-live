//! What is always to be heard out of doors: wind in what grows, rain, birds by day and crickets by night.

use super::*;

/// `x`: how hard it blows, 0 to 1. It is never steady, and what is high in it is leaves.
pub(super) fn wind(s: &mut State, b: &mut Buf, sr: f32) -> f32 {
    let x = s.now.x;
    let (u, v, w) = (s.sway(0, 0.09 + 0.05 * x, sr), s.sway(1, 0.23, sr), s.sway(2, 0.061, sr));
    let gust = (0.35 + 0.65 * u * (0.5 + 0.5 * v)) * (0.55 + 0.45 * w);
    s.f[0].set(170. + 300. * gust * (0.5 + x), 0.9, sr);
    s.f[1].set(480. + 520. * gust * x, 3.5, sr);
    s.f[2].set(3200. + 1600. * gust, 0.7, sr);
    let (low, whistle, leaves) = (0.5 * gust, 0.16 * gust * x * x, 0.13 * gust * (0.35 + 0.65 * x));
    for y in b.iter_mut() { let n = s.dice.bi(); *y = s.f[0].low(n) * low + s.f[1].band(n) * whistle + s.f[2].band(n) * leaves; }
    0.06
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
/// `x`: 0 by day, when now and then a bird says something and says it again; 1 at night, when crickets do not stop.
pub(super) fn small(s: &mut State, b: &mut Buf, sr: f32, pool: &mut Pool) -> f32 {
    let x = s.now.x;
    if x > 0.5 {
        // Two of them, a little apart in pitch and in time.
        let (u, v) = (s.sway(0, 1.9, sr), s.sway(1, 1.53, sr));
        let (fa, fb) = (4350. / sr, 3980. / sr);
        let (ga, gb) = (0.035 * ((u - 0.62) * 6.).clamp(0., 1.), 0.024 * ((v - 0.66) * 6.).clamp(0., 1.));
        let trill = 31. / sr;
        for y in b.iter_mut() {
            s.p[2] = wrap(s.p[2] + fa); s.p[3] = wrap(s.p[3] + fb); s.p[4] = wrap(s.p[4] + trill);
            let t = 0.5 + 0.5 * sine(s.p[4]);
            *y = (sine(s.p[2]) * ga + sine(s.p[3]) * gb) * t;
        }
        return 0.1;
    }
    if s.due(0.17, sr) {
        // One of four songs, somewhere round about.
        let (song, f) = ((s.dice.unit() * 4.) as u32, 2300. + 1500. * s.dice.unit());
        let (pan, loud) = (s.dice.bi() * 0.9, 0.05 + 0.09 * s.dice.unit());
        let place = Place { pan, ..s.place(loud, 0.3) };
        let note = |f: f32, to: f32, d: f32, at: f32| Tone { src: Src::Sine, f, to, slide: d * 0.7, a: 0.006, h: d * 0.5, d: d * 0.6, amp: 1., at, ..T };
        for again in 0..1 + (s.dice.unit() * 3.) as u32 {
            let t = again as f32 * 0.75;
            match song {
                0 => for (k, (m, d)) in [(1., 0.09), (1.26, 0.07), (1.12, 0.16)].into_iter().enumerate() { pool.add(note(f * m, f * m * 1.04, d, t + 0.13 * k as f32), place, 1); },
                1 => for k in 0..5 { pool.add(note(f * 1.3, f, 0.035, t + 0.07 * k as f32), place, 1); },
                2 => { pool.add(note(f * 0.8, f * 0.8, 0.22, t), place, 1); pool.add(note(f * 0.63, f * 0.62, 0.3, t + 0.3), place, 1); }
                _ => { pool.add(note(f, f * 1.5, 0.12, t), place, 1); pool.add(note(f * 1.5, f * 0.9, 0.14, t + 0.16), place, 1); }
            }
        }
    }
    0.
}
