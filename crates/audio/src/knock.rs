//! What is worked and struck: doors, lids, blows, and a wall or a roof on its way down. None of them has a sound of its own: they
//! say what they are made of, what they weigh and how fast they go, and the ear makes the rest.

use crate::dsp::{Pass::*, exp2};
use crate::patches::Kit;
use crate::shower::{Shower, S, breaks, rain};
use crate::touch::{self, State, Touch, body};
use crate::voice::{Src::*, T, Tone};
use gem_matter::breaks::Breaks;
use gem_matter::Stuff;

/// Pulled up out of the way, or let down again. It grates in its grooves, the pawl or the catch ticks as it passes, and it stops:
/// against what it hangs in when it goes up, with all it weighs when it comes down. `on` is what it is of, `by` what it runs in.
/// Told of halfway, a tenth of a second from the end of its travel.
pub fn door(k: &mut Kit, t: Touch, down: bool) {
    let (r, stands) = (t.on.ring(), 0.1);
    let g = (0.35 + 0.75 * t.size) * if down { 1. } else { 1.5 };
    k.t(Tone { src: Noise, pass: Some(Band), c: r.pitch * (1.4 + r.hard), cto: r.pitch * if down { 0.9 } else { 2.2 }, ct: 0.16, q: 1.3, a: 0.02, h: 0.05, d: if down { 0.07 } else { 0.18 }, amp: 0.55 * g * (0.4 + 0.6 * r.hard), loose: 0.08, ..T });
    k.grit(60. + 260. * r.grit, 900. + 900. * r.hard, 0.08, 0.14, 0.5 * g * (0.3 + r.grit), 0.);
    // What it hangs by.
    let iron = Stuff::Iron.ring();
    let (lo, hi) = (iron.pitch * exp2(0.9 - 0.6 * t.size), iron.pitch * 2.4);
    rain(k, Shower { rate: if down { 38. } else { 27. }, end: 26., secs: if down { 0.09 } else { 0.2 }, lo, hi, ring: 0.05, ratio: 1.59, second: 0.6, beat: 0.9, ..S }, 0.22 * g, 0., 0.);
    if down { touch::lands(&mut k.later(stands), Touch { force: (0.4 + 0.5 * t.size).min(1.), mail: 0., ..t }, 1); }
    else { touch::strike(k, Touch { by: t.on, on: t.on, size: t.size, force: 0.4, ..t }, 0.42 * g, 0.21); }
}

/// A lid goes up on its hinges and over. `size` is the whole chest.
pub fn lid(k: &mut Kit, t: Touch) {
    let r = t.on.ring();
    // The catch.
    touch::strike(k, Touch { on: Stuff::Iron, by: Stuff::Iron, state: State::Whole, size: 0.25, force: 0.3, mail: 0. }, 0.2, 0.);
    if r.hard < 0.8 { rain(k, Shower { rate: 26., end: 60., secs: 0.32, lo: r.pitch * 1.3, hi: r.pitch * 4., ring: 0.03, second: 0.7, beat: 0.92, ..S }, 0.5, 0.05, 0.); }
    // What does not bend is slid off.
    else { touch::scrape(k, Touch { by: t.on, force: 0.4, ..t }, 0.34); }
    touch::strike(k, Touch { by: t.on, state: State::Hollow, size: t.size * 0.8, force: 0.5, ..t }, 0.6, 0.42);
}

/// A blow lands on a body: what it is of, or what is worn over it, by what struck it. `force` is its energy, 0 to 1.
pub fn blow(k: &mut Kit, t: Touch, run: u32) {
    let (on, by) = (touch::as_is(t), t.by.ring());
    let g = (0.3 + 0.7 * t.force) / (1. + 0.12 * run.min(8) as f32).sqrt();
    if k.strikes(t, (1.3 + 0.25 * on.hard) * g, 0., false) { return; }
    // The weight behind it.
    k.t(Tone { f: 230. - 70. * t.force, to: 78. - 30. * t.force, slide: 0.03 + 0.03 * t.force, d: 0.08 + 0.18 * t.force, amp: (0.62 - 0.25 * on.hard) * g, loose: 0.05, ..T });
    let soft = 1. - on.hard;
    if soft > 0.7 {
        // What is soft smacks, and is wet if it holds much.
        k.t(Tone { src: Noise, pass: Some(Low), c: 320. + 500. * by.hard + 1450. * on.hard, cto: 146. + 255. * on.hard, ct: 0.05, a: 0.001, d: 0.05 + 0.09 * soft, amp: g * (0.35 + 0.65 * soft), drive: 0.4, loose: 0.1, ..T });
        rain(k, Shower { rate: 90., end: 20., secs: 0.08 + 0.1 * t.force, lo: 190., hi: 1100., ring: 0.03, up: 0.5, ..S }, 0.4 * g, 0.012, 0.);
    } else {
        // The crack of what is hard has the colour of its own pitch.
        k.t(Tone { src: Noise, pass: Some(Band), c: on.pitch * 3.2, cto: on.pitch * 1.6, ct: 0.04, q: 1.1, a: 0.0008, d: 0.03 + 0.35 * on.decay.min(0.15), amp: 0.7 * g, drive: 0.3, loose: 0.1, ..T });
        // And it loses a little, by the way it breaks.
        let chips = Shower { lo: on.pitch * 1.8, hi: (on.pitch * 9.).min(9000.), ..S };
        let (chips, amp) = match breaks(t) {
            Breaks::Splinters => (Shower { rate: 60., end: 14., secs: 0.16 + 0.2 * t.force, ring: 0.028, ..chips }, 1.),
            Breaks::Blocks => (Shower { rate: 170., end: 30., secs: 0.07 + 0.12 * t.force, ring: 0.01, ratio: 1.47, second: 0.7, ..chips }, 0.9),
            Breaks::Shatters => (Shower { rate: 120., end: 10., secs: 0.12 + 0.25 * t.force, ring: 0.05 + 0.1 * on.decay, ratio: 2.32, ..chips }, 0.6),
            Breaks::Rings | Breaks::Gives => (chips, 0.),
        };
        if amp > 0. { rain(k, chips, amp * g * (0.3 + 0.7 * t.force), 0.008, 0.); }
    }
    // What is hard answers as itself.
    if on.hard > 0.2 { touch::strike(k, Touch { size: 0.35, ..t }, (1. + 0.25 * on.hard) * g, 0.); }
    else if by.hard > 0.5 { k.t(Tone { src: Strike(body(by.timbre), 0.4), f: by.pitch * 2.1, d: 0.06, amp: 0.12 * g, loose: 0.1, ..T }); }
}

/// The weight of a wall or a roof before any of it has landed: a rumble as low as it is big, as loud as it is heavy and has far to fall.
pub fn rumble(k: &mut Kit, t: Touch, secs: f32) {
    let (r, big) = (t.on.ring(), t.size * t.size);
    let g = (0.35 + 0.65 * t.size) * (0.4 + 0.6 * t.force);
    let c = 600. + 900. * (1. - big) + 1500. * r.hard;
    k.t(Tone { src: Noise, pass: Some(Low), c, cto: 180., ct: secs * 0.6, q: 1.1, a: 0.02, h: secs * 0.4, d: secs, amp: 0.95 * g, loose: 0.06, ..T });
    k.t(Tone { f: 128. - 34. * t.size, to: 44. - 16. * t.size, slide: 0.05 + 0.1 * big, d: 0.2 + 0.7 * big, amp: 0.85 * g, drive: 0.4 * big, send: 0.6, loose: 0.04, ..T });
}
