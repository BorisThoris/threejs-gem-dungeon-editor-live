//! What a bird says, once: `gem_core::song` says who, where and when. Every tree's bird has a song and a pitch of its own, so that
//! it is known again. What is quick in a song is one voice that shakes: five voices at the most are taken.

use crate::patches::Kit;
use crate::voice::{Src::*, T, Tone};
use gem_core::Event;
use gem_core::tuning::song::OWL;

/// The one number `play` is given: which song, how high of sixty-four, and which of the four ways it is said this time.
pub fn heard(e: &Event) -> f32 { (e.n as u32 & 7 | (e.cells as u32 & 255) << 3) as f32 }

pub fn play(k: &mut Kit, n: f32) {
    let n = n as u32;
    let (song, own, way) = ((n & 7) as u8, (n >> 3 & 63) as f32 / 63., n >> 9 & 3);
    let mut shake = |f: f32, to: f32, d: f32, at: f32, amp: f32, vib: (f32, f32)| k.t(Tone { src: Sine, f, to, slide: d * 0.7, a: 0.005, h: d * 0.45, d: d * 0.6, amp: amp * 0.55, at, vib, send: 1.2, loose: 0.012, ..T });
    let way = way as f32;
    if song == OWL {
        // One long and then, after a breath, one that shakes.
        let f = 330. + 90. * own;
        shake(f * 0.94, f, 0.42, 0., 0.5, (0., 0.));
        shake(f, f * 0.97, 0.7 + 0.15 * way, 1.3, 0.34, (8., 0.9));
        return;
    }
    let f = 2500. + 1700. * own;
    let still = (0., 0.);
    match song {
        // Two notes, the second lower, and again: the one that carries.
        0 => for i in 0..2 { let t = 0.42 * i as f32; shake(f * 1.18, f * 1.17, 0.13 + 0.02 * way, t, 0.30, still); shake(f * 0.94, f * 0.93, 0.15, t + 0.19, 0.30, still); },
        // A run downhill with a flourish.
        1 => { shake(f * 1.55, f * 1.02, 0.55 + 0.08 * way, 0., 0.24, (12., 2.2)); shake(f * 0.9, f * 1.4, 0.13, 0.62 + 0.09 * way, 0.30, still); }
        // Slow, round and low, never twice in the same order.
        2 => for i in 0..3 { let step = [0.66, 0.79, 0.59, 0.88][(way as usize + i) % 4]; shake(f * step, f * step * if i == 1 { 1.08 } else { 0.97 }, 0.21, 0.31 * i as f32, 0.34, still); },
        // A dry little rattle.
        3 => shake(f * 1.42, f * 1.36, 0.42 + 0.1 * way, 0., 0.20, (21., 3.)),
        // One thin note that goes up at the end.
        _ => { shake(f * 1.62, f * 1.6, 0.17 + 0.03 * way, 0., 0.2, still); shake(f * 1.6, f * 1.95, 0.1, 0.24 + 0.03 * way, 0.2, still); }
    }
}
