//! Recorded pieces of speech go through the same room and ears as the rest of the world.

use crate::dsp::{BLOCK, Pass, Svf};
use crate::voice::{Bus, HERE, Past, Place};
use gem_core::rng::hash;

const BONEHANDS: &[u8] = include_bytes!("../voices/bonehands.mulaw");
const COURTYARD: &[u8] = include_bytes!("../voices/courtyard.mulaw");
const RATE: f64 = 12000.;
const ENTRY: usize = 16;

#[derive(Clone, Copy)]
pub struct Clip(&'static [u8]);

impl Clip {
    /// A piece that has no recording is left to the syllable synth.
    pub fn find(speaker: &str, text: u32) -> Option<Clip> {
        let key = (hash(speaker), text);
        Self::in_bank(BONEHANDS, key).or_else(|| Self::in_bank(COURTYARD, key))
    }

    fn in_bank(bank: &'static [u8], key: (u32, u32)) -> Option<Clip> {
        let word = |at: usize| u32::from_le_bytes(bank[at..at + 4].try_into().unwrap());
        let (mut lo, mut hi) = (0, word(0) as usize);
        while lo < hi {
            let i = (lo + hi) / 2;
            let at = 4 + i * ENTRY;
            match (word(at), word(at + 4)).cmp(&key) {
                std::cmp::Ordering::Less => lo = i + 1,
                std::cmp::Ordering::Greater => hi = i,
                std::cmp::Ordering::Equal => {
                    let start = word(at + 8) as usize;
                    return bank.get(start..start + word(at + 12) as usize).map(Clip);
                }
            }
        }
        None
    }

    pub fn seconds(self) -> f64 { self.0.len() as f64 / RATE }

    fn sample(self, at: usize) -> f32 {
        let Some(&byte) = self.0.get(at) else { return 0.; };
        let code = !byte;
        let magnitude = (((i32::from(code & 15) << 3) + 132) << ((code >> 4) & 7)) - 132;
        if code & 128 == 0 { magnitude as f32 / 32768. } else { -magnitude as f32 / 32768. }
    }
}

/// A piece and its place on the clock of the current conversation.
#[derive(Clone, Copy)]
pub struct Speech { pub clip: Clip, pub starts: f64, pub elapsed: f64, pub x: f32, pub y: f32, pub over_menu: bool }

#[derive(Clone, Copy)]
struct Playing {
    clip: Clip, starts: f64, at: f64, over_menu: bool, place: Place, filter: Svf, past: Past, side: f32, gain: f32,
}

#[derive(Default)]
pub(crate) struct SpeechVoice { now: Option<Playing>, fading: Option<Playing> }

impl SpeechVoice {
    pub fn set(&mut self, voice: Option<(Speech, Place)>) {
        if let Some((speech, at)) = voice {
            if let Some(now) = &mut self.now && now.starts == speech.starts && std::ptr::eq(now.clip.0, speech.clip.0) {
                now.place = at;
                return;
            }
            self.stop();
            self.now = Some(Playing {
                clip: speech.clip, starts: speech.starts, at: (speech.elapsed - at.late as f64) * RATE,
                over_menu: speech.over_menu, place: at, filter: Svf::default(), past: [0.; 128], side: 0., gain: 0.,
            });
        } else {
            self.stop();
        }
    }

    fn stop(&mut self) {
        if let Some(now) = self.now.take() { self.fading = Some(now); }
    }

    pub fn run(&mut self, bus: &mut Bus, sr: f32, paused: bool) {
        if let Some(now) = &mut self.now && (!paused || now.over_menu) { now.run(bus, sr, now.place.gain.min(1.)); }
        if let Some(mut old) = self.fading.take() {
            if !paused || old.over_menu { old.run(bus, sr, 0.); } else { return; }
            if old.gain > 0.0001 { self.fading = Some(old); }
        }
    }
}

impl Playing {
    fn run(&mut self, bus: &mut Bus, sr: f32, gain: f32) {
        if self.at >= self.clip.0.len() as f64 + BLOCK as f64 { self.gain = 0.; return; }
        let mut block = [0.; BLOCK];
        let step = RATE / f64::from(sr);
        let blend = 1. - crate::dsp::fall(0.008, 1. / sr);
        for sample in &mut block {
            self.gain += (gain - self.gain) * blend;
            if self.at >= 0. {
                let i = self.at as usize;
                let frac = self.at.fract() as f32;
                *sample = self.gain * (self.clip.sample(i) * (1. - frac) + self.clip.sample(i + 1) * frac);
            }
            self.at += step;
        }
        self.filter.set(self.place.cut.min(HERE.cut), 0.7, sr);
        self.filter.run(Pass::Low, &mut block);
        bus.add(&block, &mut self.past, &mut self.side, 1., self.place.pan, self.place.wet);
    }
}
