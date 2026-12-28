//! Short recordings, and heads that read them. A clip is a slice of samples and its rate. A head stands somewhere in one and reads
//! on at any speed, comes in and goes out softly, and says when it is over. Reading allocates nothing: what has to be unpacked is
//! unpacked by `read`, before anybody listens.

use crate::dsp::{BLOCK, Buf};

/// One recording with one ear.
#[derive(Clone, Copy, Debug)]
pub struct Clip { pub of: &'static [i16], /// Samples in a second.
    pub rate: f32 }
impl Clip {
    pub const NONE: Clip = Clip { of: &[], rate: 48000. };
    pub fn seconds(&self) -> f32 { self.of.len() as f32 / self.rate.max(1.) }
    #[inline(always)]
    fn at(&self, i: usize) -> f32 { self.of.get(i).map_or(0., |x| *x as f32 * (1. / 32768.)) }
    /// Between the samples, on a curve through the four round about. `i` is one ahead of where it is, so that the first has
    /// something before it.
    #[inline(always)]
    fn between(&self, i: usize, f: f32) -> f32 {
        let (a, b, c, d) = (if i > 0 { self.at(i - 1) } else { 0. }, self.at(i), self.at(i + 1), self.at(i + 2));
        b + 0.5 * f * (c - a + f * (2. * a - 5. * b + 4. * c - d + f * (3. * (b - c) + d - a)))
    }
}

/// How a clip is to be read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play { /// 1 is as it was recorded, 2 an octave up and half as long.
    pub speed: f32, pub gain: f32,
    /// Seconds into the clip, and seconds before it is heard at all.
    pub start: f32, pub wait: f32,
    /// Seconds to come in and to go out, as they are heard and whatever the speed.
    pub rise: f32, pub fall: f32,
    /// Seconds after which it is over, if the clip is not sooner.
    pub lasts: f32 }
/// All of a clip as it is, with its ends rounded off.
pub const PLAY: Play = Play { speed: 1., gain: 1., start: 0., wait: 0., rise: 0.001, fall: 0.006, lasts: 60. };

/// As slow and as fast as anything is read.
const SPEEDS: (f32, f32) = (0.05, 16.);
/// The most samples of a clip that are taken together into one.
const TOGETHER: f32 = 4.;

#[derive(Clone, Copy, Debug)]
pub struct Head { clip: Clip, /// The sample it stands at, and how far past it.
    i: usize, f: f32, /// Samples of the clip for each that is heard.
    step: f32, /// Samples heard so far, to wait, until it is over, and that it was told to last at the most.
    past: u32, wait: u32, over: u32, most: u32, rise: f32, fall: f32, gain: f32, sr: f32 }
impl Head {
    /// A head with nothing to read.
    pub const IDLE: Head = Head { clip: Clip::NONE, i: 0, f: 0., step: 1., past: 0, wait: 0, over: 0, most: 0, rise: 1., fall: 1., gain: 0., sr: 48000. };
    pub fn new(clip: Clip, p: Play, sr: f32) -> Head {
        let sane = |x: f32, to: f32| if x.is_finite() { x.clamp(0., to) } else { 0. };
        let i = (sane(p.start, 600.) * clip.rate) as usize;
        let mut h = Head { clip, i, f: 0., step: 1., past: 0, wait: (sane(p.wait, 600.) * sr) as u32, over: 0, most: (sane(p.lasts, 600.) * sr) as u32, rise: 1. / (sane(p.rise, 60.) * sr).max(1.), fall: 1. / (sane(p.fall, 60.) * sr).max(1.), gain: sane(p.gain, 16.), sr };
        h.speed(p.speed);
        h
    }
    /// Reads on so fast from here.
    pub fn speed(&mut self, speed: f32) {
        let speed = if speed.is_finite() { speed.clamp(SPEEDS.0, SPEEDS.1) } else { 1. };
        self.step = speed * self.clip.rate / self.sr;
        self.over = self.past.saturating_add((self.clip.of.len().saturating_sub(self.i) as f32 / self.step) as u32).min(self.most);
    }
    /// Goes out within so many seconds, wherever it is.
    pub fn stop(&mut self, seconds: f32) {
        let left = self.over.saturating_sub(self.past);
        let n = ((seconds.clamp(0.0005, 60.) * self.sr) as u32).min(left);
        // It is nowhere louder than it was, so that going out has no step in it.
        self.gain *= self.loud();
        (self.rise, self.fall) = (1e9, 1. / n.max(1) as f32);
        (self.over, self.most) = (self.past + n, self.past + n);
    }
    /// It has not begun, and will not within the next block. Told that, it has waited for as long.
    pub fn waits(&mut self) -> bool { let yes = self.wait >= BLOCK as u32 && !self.done(); if yes { self.wait -= BLOCK as u32; } yes }
    pub fn done(&self) -> bool { self.past >= self.over }
    /// How loud it stands now, between its two ends.
    fn loud(&self) -> f32 { ((self.past + 1) as f32 * self.rise).min((self.over - self.past.min(self.over)) as f32 * self.fall).min(1.) }
    /// Adds the next block to `b`.
    pub fn run(&mut self, b: &mut Buf) {
        if self.wait >= BLOCK as u32 { self.wait -= BLOCK as u32; return; }
        let from = std::mem::take(&mut self.wait) as usize;
        // Read faster than it was recorded, a sample is the mean of those it passes over: the brightest would come back as a whistle.
        let n = self.step.ceil().clamp(1., TOGETHER) as usize;
        let (part, share) = (self.step / n as f32, self.gain / n as f32);
        for x in &mut b[from..] {
            if self.done() { return; }
            let mut y = 0.;
            for _ in 0..n {
                y += self.clip.between(self.i, self.f);
                self.f += part;
                let whole = self.f as usize;
                self.i += whole;
                self.f -= whole as f32;
            }
            *x += y * share * self.loud();
            self.past += 1;
        }
    }
}

/// Unpacks a recording in a WAV file: whole numbers of 16 bits, and of several ears their mean. Nothing if it is anything else.
pub fn read(wav: &[u8]) -> Option<(Vec<i16>, f32)> {
    let word = |at: usize| Some(u16::from_le_bytes(wav.get(at..at + 2)?.try_into().ok()?));
    let long = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" { return None; }
    let (mut at, mut kind) = (12, None);
    loop {
        let (name, long_is) = (wav.get(at..at + 4)?, long(at + 4)? as usize);
        let body = at + 8;
        match name {
            b"fmt " => kind = Some((word(body)?, word(body + 2)? as usize, long(body + 4)?, word(body + 14)?)),
            b"data" => {
                let (how, ears, rate, bits) = kind?;
                if !matches!(how, 1 | 0xfffe) || bits != 16 || ears == 0 || rate == 0 { return None; }
                let all = wav.get(body..body.saturating_add(long_is).min(wav.len()))?;
                let one = |c: &[u8]| (c.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as i32).sum::<i32>() / ears as i32) as i16;
                return Some((all.chunks_exact(2 * ears).map(one).collect(), rate as f32));
            }
            _ => {}
        }
        at = body.checked_add(long_is)?.checked_add(long_is & 1)?;
    }
}
