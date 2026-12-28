//! Speech without words. What is written is read for its beats, its stops and its tune, and a mouth goes along with it: as many
//! syllables as there would be, long where one leans, up for a question. The letters choose how the mouth is held, so the same
//! word is always the same noise, and no word can be made out. It knows nothing of who speaks. Nothing here allocates.

use crate::dsp::Dice;
use crate::throat::Throat;
use crate::tube::{Pose, REST, Track};
use gem_core::rng::hash;

/// The longest piece there can be, in letters.
pub const LETTERS: usize = 160;
/// A piece of text small enough to be sent to the instrument with every frame.
#[derive(Clone, Copy, PartialEq)]
pub struct Words { of: [u8; LETTERS], n: u8 }
impl Words {
    pub fn new(text: &str) -> Words {
        let mut w = Words { of: [0; LETTERS], n: 0 };
        for c in text.chars().filter(|c| !matches!(c, '\u{201c}' | '\u{201d}' | '"')).take(LETTERS) {
            w.of[w.n as usize] = match c { '\u{2019}' => b'\'', '\u{2014}' => b'-', '\u{2026}' => b',', c if c.is_ascii() => c as u8, _ => b' ' };
            w.n += 1;
        }
        w
    }
    pub fn text(&self) -> &str { std::str::from_utf8(&self.of[..self.n as usize]).unwrap_or("") }
}

/// How a syllable begins.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Starts { Open, Lips, Tip, Back, Hum, Rolls, Breath }
/// One syllable: with which letter it begins, how it does, where the tongue goes, how much it is leant on, and what is written
/// behind it if a phrase ends there.
#[derive(Clone, Copy, Debug)]
pub struct Beat { pub letter: usize, starts: Starts, tongue: (f32, f32), lips: f32, nasal: bool, pub leans: f32, pub stop: u8 }
const BEATS: usize = 80;

/// Short words that nobody leans on. Whoever mumbles swallows them.
const SMALL: [&str; 24] = ["a", "an", "the", "of", "to", "and", "is", "it", "in", "at", "on", "as", "or", "be", "by", "for", "was", "are", "that", "you", "i", "we", "he", "she"];
fn vowel(c: u8) -> bool { b"aeiouy".contains(&c) }

/// Reads the beats off a piece, and how many there are.
pub fn beats(words: &Words) -> ([Beat; BEATS], usize) {
    let none = Beat { letter: 0, starts: Starts::Open, tongue: (0.4, 2.9), lips: 1.2, nasal: false, leans: 0., stop: 0 };
    let (mut out, mut n, text) = ([none; BEATS], 0usize, words.text());
    let mut at = 0;
    for word in text.split(' ') {
        let from = at;
        at += word.len() + 1;
        let all = word.as_bytes();
        let Some(last) = all.iter().rposition(|c| c.is_ascii_alphanumeric()) else { if n > 0 && !word.is_empty() { out[n - 1].stop = b','; } continue };
        let stop = all[last + 1..].iter().copied().find(|c| b".,?!;:-".contains(c)).unwrap_or(0);
        let low = |i: usize| all[i].to_ascii_lowercase();
        let small = SMALL.iter().any(|s| s.eq_ignore_ascii_case(word));
        let (first, loud) = (n, last > 1 && all[..=last].iter().all(|c| !c.is_ascii_lowercase()));
        let (mut i, mut heard) = (0, false);
        while i <= last && n < BEATS {
            // A silent e at the end is one.
            if !vowel(low(i)) || i > 0 && vowel(low(i - 1)) || heard && i == last && low(i) == b'e' { i += 1; continue; }
            let before = if i > 0 { low(i - 1) } else { 0 };
            let starts = match before {
                b'm' | b'n' => Starts::Hum, b'b' | b'p' | b'f' | b'v' | b'w' => Starts::Lips, b't' | b'd' | b's' | b'z' | b'c' | b'x' => Starts::Tip, b'k' | b'g' | b'q' => Starts::Back, b'l' | b'r' | b'j' => Starts::Rolls, b'h' => Starts::Breath, _ => Starts::Open,
            };
            // The middle of the mouth is where mumbling is done: no vowel goes all the way to its corner.
            let (tongue, lips) = match low(i) { b'a' => ((0.12, 2.5), 1.5), b'e' => ((0.52, 2.9), 1.25), b'i' | b'y' => ((0.70, 2.5), 1.1), b'o' => ((0.16, 2.35), 0.8), _ => ((0.48, 2.35), 0.62) };
            let after = (i + 1..=last).find(|k| !vowel(low(*k))).map_or(0, low);
            out[n] = Beat { letter: from + i, starts, tongue, lips, nasal: matches!(after, b'm' | b'n'), leans: if small { 0. } else if heard { 0.35 } else { 1. }, stop: 0 };
            if loud { out[n].leans = 1.3; }
            heard = true;
            n += 1;
            i += 1;
        }
        // A number or a word of no vowels is one beat still.
        if n == first && n < BEATS { out[n] = Beat { letter: from, leans: 0.7, ..none }; n += 1; }
        if n > 0 && stop != 0 { out[n - 1].stop = stop; }
    }
    // Two small ones in a row are one, and no two in one breath are quite alike.
    let mut kept = 0;
    for i in 0..n {
        let b = out[i];
        if kept > 0 && b.leans == 0. && out[kept - 1].leans == 0. && out[kept - 1].stop == 0 { out[kept - 1].stop = b.stop; continue; }
        out[kept] = b;
        kept += 1;
    }
    // Nobody mumbles for long: what is leant on least is swallowed first.
    let most = (time(text.len()) * RATE) as usize;
    while kept > most.max(1) {
        let i = (0..kept).filter(|&i| out[i].stop == 0).min_by(|a, b| out[*a].leans.total_cmp(&out[*b].leans)).unwrap_or(kept - 1);
        out.copy_within(i + 1..kept, i);
        kept -= 1;
    }
    (out, kept)
}
/// Seconds of noise for so many letters. Reading goes on after it.
fn time(letters: usize) -> f32 { (letters as f32 / 20.).clamp(0.35, 3.) }
/// Syllables in a second: the jaw's own pace, in whatever tongue.
const RATE: f32 = 4.6;

/// How a tune runs through a phrase, in semitones, by how whoever speaks feels. They are written by hand, as somebody would
/// say it; the dice only pick one and bend it.
type Tune = [f32; 5];
const CALM: [Tune; 5] = [[1., 3., 0.5, 1.5, -1.5], [0., 1.5, 3.5, 0.5, -2.], [3., 0.5, 1.5, -0.5, -2.], [0.5, -0.5, 2.5, 2., -1.], [2., 2.5, 0., -1., -1.5]];
const LOW: [Tune; 3] = [[0.5, 1., 0., 0.5, -1.], [0., -0.5, 1., 0., -1.], [1.2, 0.4, 0.2, -0.6, -1.2]];
const SHOUT: [Tune; 3] = [[2., 6., 7., 4., 0.], [5., 7., 3., 5., 1.], [0., 3., 7., 7., 2.]];
const AFRAID: [Tune; 3] = [[2., 5., 3., 6., 4.], [4., 2., 5., 3., 5.], [1., 4., 6., 4., 3.]];
fn tune(t: &Throat, stop: u8, d: &mut Dice) -> Tune {
    let of: &[Tune] = if stop == b'!' || t.push > 0.72 { &SHOUT } else if t.shakes > 0.35 { &AFRAID } else if t.push < 0.4 { &LOW } else { &CALM };
    let mut one = of[d.below(of.len())];
    for x in &mut one { *x = *x * d.jit(0.25) + 0.4 * d.bi(); }
    one
}
fn along(t: &Tune, k: f32) -> f32 { let x = k.clamp(0., 1.) * 4.; let i = (x as usize).min(3); t[i] + (t[i + 1] - t[i]) * (x - i as f32) }

/// Writes down what the mouth of `t` does for these words. `within` is how many seconds there are for it, if somebody waits.
pub fn speak(track: &mut Track, words: &Words, t: &Throat, within: f32) {
    track.clear();
    let (all, n) = beats(words);
    let mut dice = Dice::new(hash(words.text()) ^ t.seed);
    let (pace, lively) = (t.pace.max(0.3), t.lively);
    let (mut at, mut from) = (0.02, 0);
    while from < n {
        let to = (from..n).find(|&i| all[i].stop != 0).map_or(n, |i| i + 1);
        let stop = all[to - 1].stop;
        // A question that begins with a question word comes down at its end like any other.
        let head = &words.text()[words.text()[..all[from].letter].rfind(' ').map_or(0, |i| i + 1)..];
        let opens = ["wh", "how"].iter().any(|w| head.get(..w.len()).is_some_and(|h| h.eq_ignore_ascii_case(w)));
        let (count, up) = ((to - from) as f32, lively * if stop == b'!' { 1.4 } else { 1. });
        let high = dice.bi() * 0.6 + if stop == b'!' { 2. } else { 0. };
        let runs = tune(t, stop, &mut dice);
        let main = (from..to).rev().find(|&i| all[i].leans >= 1.).unwrap_or(to - 1);
        track.key(at, Pose { note: high, tongue: all[from].tongue, ..REST });
        let mut ends = high;
        for (k, b) in all[from..to].iter().enumerate() {
            let (i, last) = (from + k, from + k + 1 == to);
            let gone = k as f32 / (count - 1.).max(1.);
            let leans = b.leans.min(1.3);
            let mut long = (0.095 + 0.095 * leans) * dice.jit(0.14) / pace;
            if last { long *= if stop == b'!' { 1.35 } else { 1.7 }; }
            let shuts = match b.starts { Starts::Open => 0.012, Starts::Breath | Starts::Rolls => 0.045, Starts::Hum => 0.06, _ => 0.05 } / pace;
            // It sinks along a phrase, and rises where one leans.
            let base = high + up * along(&runs, gone);
            let peak = base + up * (if i == main { 2.6 } else { 1.5 * leans }) + dice.bi() * 0.5;
            let end = if !last { base + 0.3 * up } else { match stop { b'?' if !opens => peak + 5. * up, b'?' => base - 1. * up, b',' | b';' | b':' => base + 2.2 * up, b'!' => base - 2.5 * up, b'-' => peak, _ => base - 3.8 * up } };
            ends = end;
            let loud = (0.62 + 0.30 * leans) * (1. - 0.22 * gone) * dice.jit(0.08);
            let tense = 0.56 + 0.12 * leans - if last && stop == b'.' { 0.10 } else { 0. };
            let open = Pose { note: peak, loud, tense, air: 0., rough: 0., tongue: b.tongue, lips: b.lips * (0.85 + 0.2 * leans.min(1.)), shut: (0.8, 1.6), nose: if b.nasal { 0.35 } else { 0.03 } };
            let begins = Pose { note: base - 0.8 * up, ..open };
            let begins = match b.starts {
                Starts::Open => Pose { loud: loud * 0.55, ..begins }, Starts::Lips => Pose { loud: loud * 0.22, lips: 0.04, ..begins }, Starts::Tip => Pose { loud: loud * 0.2, shut: (0.82, 0.04), ..begins },
                Starts::Back => Pose { loud: loud * 0.18, shut: (0.52, 0.04), ..begins }, Starts::Hum => Pose { loud: loud * 0.6, lips: 0.02, nose: 1., ..begins },
                Starts::Rolls => Pose { loud: loud * 0.6, shut: (0.76, 0.62), ..begins }, Starts::Breath => Pose { loud: loud * 0.12, air: 0.5, ..begins },
            };
            // Hard jaws meet where lips would.
            let tap = match b.starts { Starts::Lips | Starts::Tip | Starts::Back => 0.6 + 0.4 * leans, Starts::Hum | Starts::Rolls => 0.3, _ => 0.12 };
            track.tap(at + shuts * 0.55, begins, tap);
            track.key(at + shuts, begins);
            track.key(at + shuts + long * 0.34, open);
            track.key(at + shuts + long * 0.72, Pose { note: if last { (peak + end) * 0.5 } else { (peak + base) * 0.5 }, loud: loud * if last { 0.8 } else { 0.92 }, ..open });
            at += shuts + long;
            track.key(at, Pose { note: end, loud: loud * if !last { 0.6 } else { match stop { b'-' => 0.6, b'?' => 0.75, _ => 0.2 } }, tense: tense - if last { 0.15 } else { 0. }, ..open });
        }
        track.key(at + 0.06, Pose { loud: 0., note: ends, tongue: all[to - 1].tongue, ..REST });
        if to < n {
            let rest = match stop { b',' | b';' | b':' | b'-' => 0.17, _ => 0.32 } / pace;
            // Whoever has lungs fills them.
            if t.breath > 0. && rest > 0.25 { let draws = Pose { air: 0.10 + 0.2 * t.breath, tongue: (0.35, 3.2), ..REST }; track.key(at + rest * 0.45, draws); track.key(at + rest * 0.8, draws); }
            at += rest;
            track.key(at, Pose { tongue: all[to].tongue, ..REST });
        }
        from = to;
    }
    track.within(within);
}
/// How long a throat takes for a piece if nobody waits for it.
pub fn seconds(text: &str, t: &Throat) -> f64 {
    let mut track = Box::new(Track::default());
    speak(&mut track, &Words::new(text), t, f32::MAX);
    f64::from(track.long)
}
