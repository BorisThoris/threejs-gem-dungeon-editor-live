//! Something that runs, and has fallen a long way, lands. Into what runs too it is mostly the bubble it shuts in: 6.5 kHz over its
//! width in millimetres, climbing as it comes up. On anything else it is a tick on that stuff, by its ring.

use crate::dsp::Pass::*;
use crate::patches::Kit;
use crate::touch::body;
use crate::voice::{Src::*, T, Tone};
use gem_core::{Event, wet::whim};
use gem_matter::Stuff;

/// Hz times millimetres of a bubble in water.
const BUBBLE: f32 = 6520.;

/// The one number `play` is given: on what, what it is, and which of its place's sixteen sizes. A place keeps its own, so that it is
/// known again.
pub fn heard(e: &Event) -> f32 {
    let own = whim((e.x * 8.) as u32 ^ ((e.y * 8.) as u32) << 12);
    (e.n as u32 & 127 | (e.cells as u32 & 127) << 7 | ((own * 15.99) as u32) << 14 | ((e.h > 0.3) as u32) << 18) as f32
}
pub fn play(k: &mut Kit, n: f32) {
    let n = n as u32;
    let stuff = |i: u32| Stuff::ALL[(i & 127) as usize % Stuff::ALL.len()];
    let (on, what, own) = (stuff(n), stuff(n >> 7), (n >> 14 & 15) as f32 / 15.);
    let thick = |s: Stuff| s.row().flow.map_or(0., |f| ((f.stands - 0.35) / 0.65).clamp(0., 1.).sqrt());
    let dull = 1. - 0.5 * thick(what).max(thick(on));
    let runs = on.row().flow.is_some() && on.row().warmth.melts.is_none();
    // The tick of it going in, or being stopped.
    k.t(Tone { src: Noise, pass: Some(High), c: 2600. * dull, a: 0.0005, d: 0.006, amp: if runs { 0.08 } else { 0.22 }, send: 0.8, loose: 0.1, ..T });
    if runs {
        let mm = (3.2 + 6.4 * own) / dull;
        let (f, at) = (BUBBLE / mm, 0.008 + 0.012 * k.roll());
        let ring = 0.05 + 0.10 * (300. / f).sqrt();
        k.t(Tone { f, to: f * 1.32, slide: 0.10, a: 0.0012, d: ring, amp: 0.34, at, loose: 0.03, ..T });
        // Now and then it leaves a smaller one behind it.
        if k.roll() < 0.35 { let (g, late) = (f * (1.5 + 0.7 * k.roll()), 0.05 + 0.04 * k.roll()); k.t(Tone { f: g, to: g * 1.32, slide: 0.06, a: 0.001, d: ring * 0.6, amp: 0.15, at: at + late, loose: 0.05, ..T }); }
        return;
    }
    let r = on.ring();
    // So little weight wakes only the top of what it falls on; on what is soft, nothing but the pat.
    let f = (r.pitch * (4.5 - 1.2 * own)).min(3200.);
    if r.hard > 0.2 { k.t(Tone { src: Strike(body(r.timbre), 0.55), f, d: (r.decay * 0.45).clamp(0.02, 0.2), amp: 0.34 * r.hard, loose: 0.05, ..T }); }
    let soft = 1. - r.hard;
    k.t(Tone { src: Noise, pass: Some(Band), c: 700. + 1500. * r.hard, q: 0.9, a: 0.001, d: 0.016 + 0.03 * soft, amp: 0.20 + 0.25 * soft, loose: 0.1, ..T });
}
