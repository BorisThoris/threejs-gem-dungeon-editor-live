//! Many small breaks out of one voice: fibres, grit, splinters of glass, bubbles. And with them, how a thing sounds that comes
//! apart: by the way its stuff breaks and by its own ring, whoever broke it.

use crate::dsp::{Dice, Pass::*};
use crate::patches::Kit;
use crate::touch::{self, State, Touch, body};
use crate::voice::{Src::*, T, Tone};
use gem_matter::breaks::Breaks;

/// Grains struck one after another in one voice. Few are loud and many are faint, as when anything tears; the loud ones are the
/// big ones, and those are low.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shower {
    /// How many a second, at first and at last, and for how many seconds.
    pub rate: f32, pub end: f32, pub secs: f32,
    /// Hz of the biggest and of the smallest.
    pub lo: f32, pub hi: f32,
    /// Seconds each rings; and the partial beside its own, how high and how loud.
    pub ring: f32, pub ratio: f32, pub second: f32,
    /// How much rarer the loud ones are: the exponent of their energy.
    pub tilt: f32,
    /// 0 comes at random and crackles, 1 comes like a clock and creaks.
    pub beat: f32,
    /// Octaves each one climbs while it rings: a bubble. Above 0 it has no second partial and starts softly.
    pub up: f32,
}
pub const S: Shower = Shower { rate: 100., end: 10., secs: 0.5, lo: 300., hi: 3000., ring: 0.02, ratio: 2.57, second: 0.5, tilt: 1.4, beat: 0., up: 0. };

/// One grain: how high, how loud, how long, and its two partials as pitch, loudness and length against that.
pub(crate) struct Grain { pub f: f32, pub amp: f32, pub ring: f32, pub parts: [(f32, f32, f32); 2] }
impl Shower {
    /// The next one, `u` of the way through, and the seconds until the one after it.
    pub(crate) fn next(&self, u: f32, dice: &mut Dice) -> (Grain, f32) {
        let fewer = (self.end / self.rate).log2();
        let rate = self.rate * (fewer * u.sqrt()).exp2();
        // One crack sets off the next: a third of them come on its heels, and the rest wait that much longer.
        let (tick, r) = (dice.jit(0.2), dice.unit().max(1e-3));
        let chance = if self.beat > 0. || self.up > 0. { -r.ln() } else if r < 0.35 { -0.15 * (r / 0.35).ln() } else { -1.46 * ((r - 0.35) / 0.65).max(1e-3).ln() };
        let wait = (self.beat * tick + (1. - self.beat) * chance) / rate.max(0.5);
        // Energy from a thousandth to one, by a power law.
        let k = 1. - self.tilt;
        let least = 0.001f32.powf(k);
        let energy = (least + dice.unit() * (1. - least)).powf(1. / k);
        // What dies off gets smaller as it gets rarer.
        let loud = energy.sqrt() * (1. - u).powf((-fewer / 3.).clamp(0., 1.));
        let amp = if self.beat < 0.5 { loud } else { 0.5 + 0.5 * loud };
        let big = ((energy.log10() + 3.) / 3. + 0.3 * dice.bi()).clamp(0., 1.);
        let f = self.hi * (self.lo / self.hi).powf(big);
        // The thicker they fall the shorter they ring, so that none is cut off while it can be heard.
        let ring = (self.ring * (0.6 + 0.8 * big)).min(5. / rate.max(1.));
        let second = if self.up > 0. { (1., -1., (5. / (f * ring)).min(0.5)) } else { (self.ratio, self.second, 0.6) };
        (Grain { f, amp: amp * 1.33, ring, parts: [(1., 1., 1.), second] }, wait)
    }
}
pub(crate) fn rain(k: &mut Kit, s: Shower, amp: f32, at: f32, pan: f32) {
    k.t(Tone { src: Shower(s), f: s.lo, a: 0.001, h: s.secs, d: s.ring * 1.5, amp, at, pan, loose: 0.03, ..T });
}

/// How it breaks as it is now. Frozen through, what would have splintered or given way goes like glass.
pub(crate) fn breaks(t: Touch) -> Breaks {
    match t.on.breaks() { Breaks::Splinters | Breaks::Gives if t.state == State::Frozen => Breaks::Shatters, how => how }
}
/// Something comes apart. `on` is what, `force` how much of it goes, `size` how big it was, Hollow that there is nothing under it;
/// `run` how many did just before. A few big cracks, then ever fewer and smaller; then its grains run.
pub fn apart(k: &mut Kit, t: Touch, run: u32) {
    let (r, how) = (touch::as_is(t), breaks(t));
    let much = t.force;
    let g = (0.25 + 1.2 * t.size) * (0.45 + 0.55 * much) / (1. + 0.12 * run.min(12) as f32).sqrt();
    // In a clatter only the first crack of each is told apart.
    let clatter = run >= 3;
    let more = if clatter { 0 } else { (1.6 * much * (0.4 + 0.6 * t.size)).round() as usize };
    let f = r.pitch.max(140.) * (0.6 - 0.6 * t.size).exp2();
    let long = 0.6 + 0.6 * t.size;
    if let Some(m) = k.form.take() {
        // The whole of it is heard for as long as it is whole: until the crack is through.
        if how != Breaks::Gives { k.t(Tone { src: Shape(m.parts, 0.9), f: m.f, d: 0.05 + 0.05 * t.size, own: m.own, amp: 0.9 * g, loose: 0.03, ..T }); }
        // And what else was in it goes the way that goes: the straps of a crate, the glass of a lamp.
        if let Some((s, share)) = m.of[1..].iter().copied().find(|o| o.1 > 0.06 && o.0 != t.on && o.0.ring().hard > 0.2) && !clatter {
            let size = (t.size + 0.12 * share.log2()).clamp(0.05, 1.);
            let other = Touch { on: s, size, force: much * 0.7, ..t };
            if s.breaks() == Breaks::Rings { for i in 0..2 { let at = 0.03 + 0.09 * i as f32 * (0.6 + k.roll()); touch::strike(&mut k.later(at), Touch { by: t.by, force: 0.4, ..other }, 0.6 * g * share.sqrt(), 0.); } }
            else { apart(&mut k.later(0.015), other, 3); }
        }
    }
    match how {
        // Each crack is a board's worth of fibre letting go; between them it tears, fibre by fibre.
        Breaks::Splinters => {
            for i in 0..=more {
                let (at, q) = (if i == 0 { 0. } else { 0.03 + 0.12 * i as f32 * (0.6 + 0.7 * k.roll()) }, g * (1. - 0.17 * i as f32));
                let pan = 0.6 * k.roll() - 0.3;
                let high = f * (1.6 + 1.4 * k.roll());
                k.t(Tone { src: Strike(body(r.timbre), 1.), f: high, d: 0.09, amp: 1.1 * q, at, pan, loose: 0.05, ..T });
                if i == 0 { k.t(Tone { src: Noise, pass: Some(Band), c: 2300., cto: 900., ct: 0.03, q: 0.8, a: 0.0006, d: 0.05, amp: 0.8 * q, at, pan, loose: 0.15, ..T }); }
            }
            let secs = (0.35 + 0.8 * much) * long;
            rain(k, Shower { rate: 40. + 190. * much, end: 18., secs, lo: f * 1.7, hi: r.pitch * 11., ring: 0.022, ..S }, 1.9 * g, 0.01, 0.);
            if !clatter { rain(k, Shower { rate: 45., end: 110., secs: 0.16 + 0.16 * much, lo: f * 1.2, hi: f * 3.2, beat: 0.8, second: 0.6, ..S }, 0.8 * g, 0.015, 0.); }
        }
        Breaks::Blocks => {
            for i in 0..=more {
                let (at, pan) = (0.045 * i as f32 * (0.6 + 0.8 * k.roll()), 0.6 * k.roll() - 0.3);
                let high = f * (1.5 + 1.2 * k.roll());
                k.t(Tone { src: Strike(body(r.timbre), 0.95), f: high, d: 0.07, amp: 0.85 * g * (1. - 0.2 * i as f32), at, pan, loose: 0.05, ..T });
            }
            rain(k, Shower { rate: 30. + 140. * much, end: 14., secs: (0.3 + 0.6 * much) * long, lo: f * 1.3, hi: r.pitch * 7., ring: 0.016, ratio: 1.47, second: 0.7, ..S }, 1.1 * g, 0.005, 0.);
        }
        Breaks::Shatters => {
            k.t(Tone { src: Noise, pass: Some(High), c: 3200., a: 0.0005, d: 0.045, amp: 0.5 * g, ..T });
            let of = Shower { ratio: 2.32, lo: f * 1.3, hi: (r.pitch * 6.).min(11000.), ..S };
            rain(k, Shower { rate: 230., end: 25., secs: (0.22 + 0.3 * much) * long, ring: 0.05 + 0.13 * r.decay, second: 0.6, ..of }, 1. * g, 0., 0.);
            // And what of it has still to come down.
            if !clatter { rain(k, Shower { rate: 55., end: 5., secs: (0.5 + 0.9 * much) * long, ring: 0.09 + 0.3 * r.decay, second: 0.45, ..of }, 0.7 * g, 0.16, 0.25); }
        }
        // It rings once more, and is in two.
        Breaks::Rings => k.t(Tone { src: Strike(body(r.timbre), 1.), f: f * 1.9, d: 0.5, amp: 0.5 * g, ..T }),
        Breaks::Gives => {}
    }
    // What was in it runs out of it: sand and crumbs. From a floor they are heard again when they get to the bottom.
    if r.grit > 0.1 && how != Breaks::Rings && !clatter {
        let hard = 0.3 + 0.7 * r.hard;
        k.t(Tone { src: Grit(100. + 700. * r.grit), pass: Some(Band), c: 700. + 1800. * hard, cto: 900., ct: 0.4, q: 0.8, a: 0.03, h: 0.1 * much, d: (0.4 + 0.9 * much) * long, amp: 0.8 * g * r.grit.sqrt(), at: 0.03, loose: 0.1, ..T });
        let (at, slow) = if t.state == State::Hollow { (0.55, 1.6) } else { (0.22, 1.) };
        if how != Breaks::Shatters { rain(k, Shower { rate: 25. + 75. * much, end: 4., secs: (0.5 + 0.8 * much) * slow, lo: r.pitch * 1.6, hi: (r.pitch * 8.).min(11000.), ring: 0.014, ratio: 2., second: 0.4, tilt: 1.6, ..S }, 1.1 * g * hard, at, 0.2); }
    }
    // And what is under it answers.
    if t.state == State::Hollow {
        k.t(Tone { f: 118. - 26. * t.size, to: 78. - 16. * t.size, slide: 0.07, a: 0.003, d: 0.3 + 0.3 * t.size, amp: 0.7 * g, send: 0.9, loose: 0.05, ..T });
        k.t(Tone { src: Noise, pass: Some(Band), c: 290. - 60. * t.size, q: 4.5, a: 0.004, d: 0.32, amp: 1.2 * g, send: 0.9, loose: 0.05, ..T });
        if !clatter { for i in 0..2 {
            let (f, pan) = (f * (1. + 0.9 * k.roll()), 0.8 * k.roll() - 0.4);
            k.t(Tone { src: Strike(body(r.timbre), 0.7), f, d: r.decay, amp: 0.4 * g * (1. - 0.2 * i as f32), at: 0.55 + 0.13 * i as f32, pan, send: 1.6, loose: 0.1, ..T });
        } }
    }
}
/// Boards that hold bend under what lands on them, and say so.
pub(crate) fn bends(k: &mut Kit, t: Touch, g: f32) {
    let r = t.by.ring();
    if r.stick < 0.45 || t.state != State::Hollow || t.size * t.force < 0.15 { return; }
    let f = r.pitch;
    rain(k, Shower { rate: 50., end: 24., secs: 0.18 + 0.3 * t.size, lo: f * 1.1, hi: f * 3.6, ring: 0.03, second: 0.7, beat: 0.9, ..S }, 1.1 * r.stick * g * t.size, 0.04, 0.);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shower_has_few_loud_and_many_faint_and_the_loud_are_low() {
        let (s, mut dice) = (Shower { rate: 100., end: 100., ..S }, Dice::new(3));
        let all: Vec<(Grain, f32)> = (0..4000).map(|_| s.next(0., &mut dice)).collect();
        let loud: Vec<_> = all.iter().filter(|g| g.0.amp > 0.5).collect();
        assert!((40..800).contains(&loud.len()), "{}", loud.len());
        let mid = |v: &[&(Grain, f32)]| v.iter().map(|g| g.0.f.log2()).sum::<f32>() / v.len() as f32;
        assert!(mid(&loud) < mid(&all.iter().collect::<Vec<_>>()) - 0.7);
        let pace = all.iter().map(|g| g.1).sum::<f32>() / 4000.;
        assert!((pace - 0.01).abs() < 0.001, "{pace}");
        // A creak keeps time, a crackle does not.
        let uneven = |beat| { let mut d = Dice::new(5); let w: Vec<f32> = (0..2000).map(|_| Shower { beat, ..s }.next(0., &mut d).1).collect(); let m = w.iter().sum::<f32>() / 2000.; (w.iter().map(|x| (x - m).powi(2)).sum::<f32>() / 2000.).sqrt() / m };
        assert!(uneven(0.9) < 0.3 && uneven(0.) > 0.7);
    }
}
