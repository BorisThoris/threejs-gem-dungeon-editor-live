//! Whoever has words speaks them here, through the same room and ears as the rest of the world. There are no
//! words: `babble` reads a line for its beats and its tune, and a `mouth` performs them out of the pieces
//! of whoever speaks. What is said is read.

use crate::dsp::{BLOCK, Pass, Svf};
use crate::babble::{Words, speak};
use crate::throat::Throat;
use crate::mouth::{Mouth, Score};
use crate::voice::{Bus, HERE, Past, Place};

/// A piece, the throat it comes out of, and its place on the clock of the current conversation. `within` is how many seconds
/// there are for it: `f32::MAX` where nobody waits.
#[derive(Clone, Copy)]
pub struct Speech { pub words: Words, pub throat: Throat, pub within: f32, pub starts: f64, pub elapsed: f64, pub x: f32, pub y: f32, pub over_menu: bool }

struct Playing { score: Box<Score>, mouth: Mouth, words: Words, throat: Throat, starts: f64, over_menu: bool, on: bool, place: Place, filter: Svf, past: Past, side: f32, gain: f32 }

/// One who speaks and one who has just been cut off. Both are there from the start: nothing is made while it plays.
pub(crate) struct SpeechVoice { both: [Playing; 2], now: usize }

impl SpeechVoice {
    pub fn new(sr: f32) -> SpeechVoice {
        let one = || Playing { score: Default::default(), mouth: Mouth::new(sr), words: Words::new(""), throat: Throat::MAN, starts: 0., over_menu: false, on: false, place: HERE, filter: Svf::default(), past: [0.; 128], side: 0., gain: 0. };
        SpeechVoice { both: [one(), one()], now: 0 }
    }
    pub fn set(&mut self, voice: Option<(Speech, Place)>) {
        let now = &mut self.both[self.now];
        let Some((s, at)) = voice else { now.on = false; return };
        if now.on && now.starts == s.starts && now.words == s.words {
            // It is the same voice from the first word to the last, but what happens to the body meanwhile is heard.
            (now.place, now.throat) = (at, Throat { seed: now.throat.seed, of: now.throat.of, size: now.throat.size, ..s.throat });
            return;
        }
        now.on = false;
        self.now = 1 - self.now;
        let new = &mut self.both[self.now];
        speak(&mut new.score, &s.words, &s.throat, s.within);
        new.mouth.begin((s.elapsed - f64::from(at.late)) as f32, &s.throat, s.starts.to_bits() as u32 ^ (s.starts.to_bits() >> 32) as u32);
        (new.words, new.throat, new.starts, new.over_menu, new.on, new.place, new.past, new.side, new.gain) = (s.words, s.throat, s.starts, s.over_menu, true, at, [0.; 128], 0., 0.);
        new.filter.clear();
    }
    pub fn run(&mut self, bus: &mut Bus, sr: f32, paused: bool) { for v in &mut self.both { if !paused || v.over_menu { v.run(bus, sr); } } }
}

impl Playing {
    fn run(&mut self, bus: &mut Bus, sr: f32) {
        if !self.on && self.gain < 1e-4 || self.mouth.done(&self.score) { self.gain = 0.; return; }
        let mut block = [0.; BLOCK];
        self.mouth.run(&self.score, &self.throat, &mut block);
        let (to, blend) = (if self.on { self.place.gain.min(1.) } else { 0. }, 1. - crate::dsp::fall(0.008, 1. / sr));
        for s in &mut block { self.gain += (to - self.gain) * blend; *s *= self.gain; }
        self.filter.set(self.place.cut.min(HERE.cut), 0.7, sr);
        self.filter.run(Pass::Low, &mut block);
        bus.add(&block, &mut self.past, &mut self.side, 1., self.place.pan, self.place.wet);
    }
}
