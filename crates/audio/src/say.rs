//! What is written, as sounds with a place in time: words into phones, phones into where the tongue is and when, and the
//! tune that lies over them. It knows nothing of who speaks but how fast they go. Nothing here allocates.

use crate::dsp::Dice;
use gem_core::rng::hash;

mod words;
pub use words::WORDS;

/// The longest piece there can be, in letters, and the most stretches of sound it is cut into.
pub const LETTERS: usize = 120;
pub const MOST: usize = 256;

/// A piece of text small enough to be sent to the instrument with every frame.
#[derive(Clone, Copy, PartialEq)]
pub struct Words { of: [u8; LETTERS], n: u8 }
impl Words {
    /// What is longer than it may be ends at the last whole word.
    pub fn new(text: &str) -> Words {
        let mut w = Words { of: [0; LETTERS], n: 0 };
        for b in text.chars().map(|c| match c { '\u{2019}' => b'\'', '\u{2014}' => b',', c if c.is_ascii() => c.to_ascii_lowercase() as u8, _ => b' ' }) {
            if w.n as usize == LETTERS { while w.n > 0 && w.of[w.n as usize - 1] != b' ' { w.n -= 1; } break; }
            w.of[w.n as usize] = b;
            w.n += 1;
        }
        w
    }
    pub fn text(&self) -> &str { std::str::from_utf8(&self.of[..self.n as usize]).unwrap_or("") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort { Vowel, Glide, Nasal, Rub, Stop, Both, Breath }
use Sort::*;

/// Noise made at a narrow place: where three humps of it lie, how wide they are and how strong, and under what there is none.
#[derive(Clone, Copy, Debug)]
pub struct Hiss { pub at: [f32; 3], pub wide: [f32; 3], pub amp: [f32; 3], pub low: f32 }
const fn hiss(low: f32, at: [f32; 3], wide: [f32; 3], amp: [f32; 3]) -> Hiss { Hiss { at, wide, amp, low } }
const S: &Hiss = &hiss(3900., [5200., 7900., 11800.], [1500., 2600., 4200.], [0.30, 0.62, 0.42]);
const SH: &Hiss = &hiss(2000., [2650., 3900., 6600.], [650., 1300., 3000.], [0.62, 0.55, 0.24]);
const F: &Hiss = &hiss(900., [1500., 5600., 10200.], [1800., 5000., 6000.], [0.05, 0.13, 0.17]);
const TH: &Hiss = &hiss(1100., [1500., 6400., 9400.], [1800., 3200., 5200.], [0.04, 0.12, 0.19]);
const LIPS: &Hiss = &hiss(200., [650., 1700., 5000.], [900., 2200., 5000.], [0.40, 0.22, 0.10]);
const TIP: &Hiss = &hiss(2700., [3900., 5400., 8600.], [1300., 2300., 4200.], [0.45, 0.70, 0.45]);
const BACK: &Hiss = &hiss(900., [1900., 3900., 6500.], [480., 1600., 3500.], [0.95, 0.20, 0.10]);

/// One sound of speech: where the first three hollows of the mouth ring as it begins and as it ends, how long it is when
/// leant on and at the least, and how far a neighbour is drawn towards it (`draws`: 1 not at all).
struct Phone { mark: u8, sort: Sort, voiced: bool, ms: (f32, f32), f: [f32; 3], g: [f32; 3], draws: [f32; 3], hiss: &'static Hiss }
const fn vowel(mark: u8, ms: (f32, f32), f: [f32; 3], g: [f32; 3]) -> Phone { Phone { mark, sort: Vowel, voiced: true, ms, f, g, draws: [0.5; 3], hiss: F } }
const fn other(mark: u8, sort: Sort, voiced: bool, ms: (f32, f32), f: [f32; 3], draws: [f32; 3], hiss: &'static Hiss) -> Phone { Phone { mark, sort, voiced, ms, f, g: f, draws, hiss } }
const TIPS: [f32; 3] = [0.35, 0.48, 0.5];
const LIP: [f32; 3] = [0.35, 0.68, 0.6];
const PHONES: &[Phone] = &[
    vowel(b'i', (150., 55.), [310., 2080., 2960.], [285., 2200., 3000.]), vowel(b'I', (125., 45.), [400., 1840., 2570.], [440., 1720., 2570.]),
    vowel(b'e', (180., 75.), [480., 1760., 2520.], [330., 2080., 2620.]), vowel(b'E', (140., 60.), [540., 1720., 2500.], [600., 1600., 2520.]),
    vowel(b'A', (190., 75.), [650., 1690., 2430.], [690., 1540., 2450.]), vowel(b'a', (200., 85.), [720., 1190., 2560.], [700., 1210., 2560.]),
    vowel(b'o', (195., 85.), [600., 940., 2570.], [620., 1000., 2580.]), vowel(b'V', (125., 55.), [640., 1210., 2550.], [610., 1260., 2550.]),
    vowel(b'O', (185., 80.), [540., 1080., 2320.], [400., 840., 2300.]), vowel(b'u', (165., 60.), [330., 1150., 2200.], [310., 920., 2200.]),
    vowel(b'U', (125., 50.), [450., 1110., 2330.], [480., 1180., 2360.]), vowel(b'R', (165., 70.), [470., 1290., 1600.], [440., 1310., 1580.]),
    vowel(b'Y', (215., 95.), [680., 1180., 2550.], [390., 1950., 2560.]), vowel(b'W', (220., 95.), [680., 1260., 2520.], [420., 900., 2350.]),
    vowel(b'J', (240., 105.), [550., 850., 2450.], [370., 1880., 2520.]), vowel(b'x', (75., 38.), [500., 1400., 2380.], [500., 1400., 2380.]),
    other(b'w', Glide, true, (75., 48.), [290., 610., 2150.], [0.; 3], F), other(b'y', Glide, true, (75., 45.), [260., 2200., 3020.], [0.; 3], F),
    other(b'r', Glide, true, (78., 42.), [320., 1070., 1420.], [0.; 3], F), other(b'l', Glide, true, (72., 44.), [330., 1060., 2850.], [0.; 3], F),
    other(b'm', Nasal, true, (76., 52.), [280., 1150., 2130.], [0.4, 0.66, 0.6], F), other(b'n', Nasal, true, (66., 42.), [280., 1700., 2560.], [0.4, 0.5, 0.5], F),
    other(b'N', Nasal, true, (82., 55.), [280., 2050., 2750.], [0.4, 0.75, 0.6], F),
    other(b'f', Rub, false, (102., 65.), [340., 1100., 2080.], LIP, F), other(b'v', Rub, true, (62., 40.), [250., 1100., 2080.], LIP, F),
    other(b'T', Rub, false, (98., 60.), [320., 1300., 2540.], TIPS, TH), other(b'D', Rub, true, (48., 30.), [280., 1300., 2540.], TIPS, TH),
    other(b's', Rub, false, (112., 65.), [320., 1500., 2560.], TIPS, S), other(b'z', Rub, true, (80., 48.), [250., 1500., 2560.], TIPS, S),
    other(b'S', Rub, false, (112., 75.), [300., 1840., 2700.], TIPS, SH), other(b'Z', Rub, true, (75., 48.), [260., 1840., 2700.], TIPS, SH),
    other(b'p', Stop, false, (82., 52.), [330., 1050., 2150.], LIP, LIPS), other(b'b', Stop, true, (74., 46.), [220., 1050., 2150.], LIP, LIPS),
    other(b't', Stop, false, (68., 42.), [330., 1720., 2650.], TIPS, TIP), other(b'd', Stop, true, (58., 38.), [220., 1720., 2650.], TIPS, TIP),
    other(b'k', Stop, false, (72., 46.), [320., 1900., 2450.], [0.35, 0.85, 0.7], BACK), other(b'g', Stop, true, (62., 40.), [220., 1900., 2450.], [0.35, 0.85, 0.7], BACK),
    other(b'C', Both, false, (66., 44.), [320., 1800., 2720.], TIPS, SH), other(b'j', Both, true, (56., 38.), [240., 1800., 2720.], TIPS, SH),
    other(b'h', Breath, false, (66., 40.), [500., 1400., 2500.], [1.; 3], F),
];
fn phone(mark: u8) -> Option<&'static Phone> { PHONES.iter().find(|p| p.mark == mark) }

/// What is in the list, or else what the letters look like.
pub fn known(word: &str) -> Option<&'static str> { WORDS.binary_search_by(|w| w.0.cmp(word)).ok().map(|i| WORDS[i].1) }
/// Letters that go together, longest first, for a word nobody has written down.
const SPELT: &[(&str, &str)] = &[
    ("tion", "Sxn"), ("ough", "O"), ("eigh", "e"), ("igh", "Y"), ("tch", "C"), ("dge", "j"), ("ing", "IN"), ("air", "Er"), ("ear", "Ir"), ("eer", "Ir"), ("oor", "or"), ("our", "Wr"), ("ch", "C"), ("sh", "S"), ("th", "T"), ("ph", "f"), ("wh", "w"), ("ck", "k"), ("ng", "N"),
    ("qu", "kw"), ("kn", "n"), ("wr", "r"), ("ee", "i"), ("ea", "i"), ("oo", "u"), ("ai", "e"), ("ay", "e"), ("oa", "O"), ("ow", "O"), ("ou", "W"), ("oi", "J"), ("oy", "J"), ("au", "o"), ("aw", "o"), ("ew", "u"), ("ey", "i"), ("ie", "i"), ("ar", "ar"), ("or", "or"), ("er", "R"), ("ir", "R"),
    ("ur", "R"), ("a", "A"), ("b", "b"), ("c", "k"), ("d", "d"), ("e", "E"), ("f", "f"), ("g", "g"), ("h", "h"), ("i", "I"), ("j", "j"), ("k", "k"), ("l", "l"), ("m", "m"), ("n", "n"), ("o", "a"), ("p", "p"), ("r", "r"), ("s", "s"), ("t", "t"), ("u", "V"), ("v", "v"), ("w", "w"), ("x", "ks"), ("y", "I"), ("z", "z"),
];
/// Calls `put` with each letter of how a word is spoken.
pub fn spell(word: &str, mut put: impl FnMut(u8)) {
    if let Some(p) = known(word) { p.bytes().for_each(put); return; }
    // Whose it is, or more than one of them.
    if let Some(stem) = word.strip_suffix("'s").or_else(|| word.strip_suffix('s')).filter(|w| w.len() > 1) && let Some(p) = known(stem) {
        p.bytes().for_each(&mut put);
        match p.as_bytes()[p.len() - 1] { b's' | b'z' | b'S' | b'Z' | b'C' | b'j' => { put(b'I'); put(b'z') } b'p' | b't' | b'k' | b'f' | b'T' => put(b's'), _ => put(b'z') }
        return;
    }
    let (mut at, mut leant, all) = (0, false, word.as_bytes());
    while at < all.len() {
        let rest = &word[at..];
        let ends = |v: u8| b"aeiou".contains(&v);
        if rest == "e" && leant || all[at] == b'\'' || at > 0 && all[at] == all[at - 1] && !ends(all[at]) { at += 1; continue; }
        // A vowel, one letter and a last `e`: it is said as it is called.
        let long = all.len() == at + 3 && all[at + 2] == b'e' && !ends(all[at + 1]);
        let (n, p) = match all[at] { b'a' if long => (1, "e"), b'i' | b'y' if long => (1, "Y"), b'o' if long => (1, "O"), b'u' if long => (1, "u"), _ => SPELT.iter().find(|s| rest.starts_with(s.0)).map_or((1, ""), |s| (s.0.len(), s.1)) };
        for b in p.bytes() {
            if !leant && phone(b).is_some_and(|p| p.sort == Vowel) { put(b'\''); leant = true; }
            put(b);
        }
        at += n;
    }
}

/// A stretch of sound with a place in time. `f` is where the hollows of the mouth ring at its beginning and `g` at its end;
/// `from` and `to` are what they pass through at its edges, and `eases` how long it takes to come from there and go there.
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub mark: u8, pub at: f32, pub long: f32, pub f: [f32; 3], pub g: [f32; 3], pub from: [f32; 3], pub to: [f32; 3], pub eases: (f32, f32),
    /// How much voice there is in it, how much breath through the whole mouth and how much noise at one place, and what that is like.
    pub voice: f32, pub air: f32, pub rub: f32, pub hiss: &'static Hiss, /// How open the way through the nose is.
    pub nose: f32, /// How much a vowel is leant on; 0 for all that is none.
    pub leant: f32, /// It begins at once, as a stop that is let go does.
    pub sudden: bool,
}
pub const REST: Seg = Seg { mark: b'_', at: 0., long: 0., f: [500., 1400., 2400.], g: [500., 1400., 2400.], from: [0.; 3], to: [0.; 3], eases: (0., 0.), voice: 0., air: 0., rub: 0., hiss: F, nose: 0., leant: 0., sudden: false };

/// All of a piece, ready to be sung.
pub struct Score { pub segs: [Seg; MOST], pub n: usize, /// Where the tune passes: seconds, and semitones over the middle of the voice.
    pub tune: [(f32, f32); 128], pub notes: usize, pub long: f32 }
impl Default for Score { fn default() -> Self { Score { segs: [REST; MOST], n: 0, tune: [(0., 0.); 128], notes: 0, long: 0. } } }

/// A phone on its way into a score.
#[derive(Clone, Copy)]
struct Item { p: &'static Phone, lean: f32, /// First and last of its word.
    first: bool, last: bool, /// Which word it is of, and what is written after it if it is the last.
    stop: u8 }

fn soft(x: f32) -> f32 { let x = x.clamp(0., 1.); x * x * (3. - 2. * x) }
fn mix(a: [f32; 3], b: [f32; 3], k: [f32; 3]) -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k[i]) }

impl Score {
    pub fn clear(&mut self) { (self.n, self.notes, self.long) = (0, 0, 0.); }
    pub fn put(&mut self, s: Seg) { if self.n < MOST && s.long > 0. { self.segs[self.n] = Seg { at: self.long, ..s }; self.n += 1; self.long += s.long; } }
    pub fn note(&mut self, at: f32, n: f32) { if self.notes < self.tune.len() { self.tune[self.notes] = (at, n); self.notes += 1; } }

    /// Writes down how a piece is said. `pace` 1 is an easy pace; `lively` is how far the tune goes from the middle, and
    /// `within` the seconds there are for it, if somebody waits.
    pub fn say(&mut self, words: &Words, pace: f32, lively: f32, within: f32, seed: u32) {
        self.clear();
        let mut dice = Dice::new(hash(words.text()) ^ seed);
        let none = Item { p: &PHONES[0], lean: 0., first: false, last: false, stop: 0 };
        let (mut items, mut n) = ([none; LETTERS * 2], 0);
        for word in words.text().split(' ') {
            let (body, stop) = match word.as_bytes().iter().rposition(|b| b.is_ascii_alphabetic()) { Some(i) => (&word[..=i], word.as_bytes().get(i + 1).copied().unwrap_or(0)), None => continue };
            let body = body.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
            let (from, mut lean) = (n, 0.);
            spell(body, |b| match b {
                b'\'' => lean = 1.,
                b',' => lean = 0.5,
                _ => if let Some(p) = phone(b) && n < items.len() { items[n] = Item { p, lean: if p.sort == Vowel { lean } else { 0. }, first: n == from, last: false, stop: 0 }; n += 1; if p.sort == Vowel { lean = 0.; } },
            });
            if n > from { items[n - 1].last = true; items[n - 1].stop = stop; }
            // The: before a vowel it has one of its own.
            if from >= 2 && items[from].p.sort == Vowel && items[from - 1].p.mark == b'x' && items[from - 2].p.mark == b'D' && items[from - 2].first { items[from - 1].p = phone(b'I').unwrap(); }
        }
        self.times(&items[..n], pace, &mut dice);
        self.joins();
        self.sing(&items[..n], words, lively, &mut dice);
        // Whoever is waited for speaks faster, and all of it alike.
        if self.long > within && within > 0. {
            let k = within / self.long;
            for s in &mut self.segs[..self.n] { s.at *= k; s.long *= k; s.eases = (s.eases.0 * k, s.eases.1 * k); }
            for t in &mut self.tune[..self.notes] { t.0 *= k; }
            self.long = within;
        }
    }

    /// Each phone gets the time it needs where it stands, and a stop falls into its parts: shut, let go, and breath before the voice.
    fn times(&mut self, all: &[Item], pace: f32, dice: &mut Dice) {
        let is = |i: usize, s: Sort| all.get(i).is_some_and(|x| x.p.sort == s);
        for (i, x) in all.iter().enumerate() {
            let p = x.p;
            let (next, before) = (all.get(i + 1), if i > 0 { all.get(i - 1) } else { None });
            let ends = |x: &Item| x.stop != 0;
            // What comes after the last vowel of a phrase, and that vowel, is drawn out.
            let last = { let mut k = i + 1; if ends(x) || i + 1 == all.len() { true } else { loop { match all.get(k) { None => break true, Some(y) if y.p.sort == Vowel => break false, Some(y) if ends(y) => break true, _ => k += 1 } } } };
            let shut_after = next.filter(|_| !ends(x));
            let mut k = 1.;
            let mut leant = 0.;
            if p.sort == Vowel {
                leant = 0.45 + 0.55 * x.lean;
                k *= if x.lean > 0.9 { 1. } else if x.lean > 0. { 0.8 } else { 0.52 };
                if last { k *= 1.38; }
                if let Some(c) = shut_after && c.p.sort != Vowel && c.p.sort != Glide && !c.first { k *= if !c.p.voiced { 0.76 } else if c.p.sort == Rub { 1.14 } else if c.p.sort == Nasal { 0.92 } else { 1.04 }; }
                // In a long word each part is shorter.
                let (mut a, mut b) = (i, i); while !all[a].first && a > 0 { a -= 1; } while !all[b].last && b + 1 < all.len() { b += 1; }
                let beats = all[a..=b].iter().filter(|y| y.p.sort == Vowel).count();
                if beats > 1 { k *= if beats > 2 { 0.8 } else { 0.88 }; }
            } else {
                let close = |y: Option<&Item>| y.is_some_and(|y| y.p.sort != Vowel);
                if close(shut_after) || close(before.filter(|b| !ends(b))) { k *= 0.76; }
                if x.first { k *= 1.08; }
                if next.is_some_and(|y| y.p.sort == Vowel && y.lean > 0.9) { k *= 1.08; }
                if last && p.sort != Stop { k *= 1.2; }
            }
            let ms = |k: f32| ((p.ms.0 - p.ms.1) * k + p.ms.1).max(p.ms.1 * 0.7) * 0.001 / pace;
            let long = ms(k) * dice.jit(0.05);
            let base = Seg { mark: p.mark, f: p.f, g: p.g, hiss: p.hiss, long, ..REST };
            let to_vowel = next.is_some_and(|y| matches!(y.p.sort, Vowel | Glide) && !ends(x));
            let same = next.is_some_and(|y| y.p.mark == p.mark && !ends(x));
            match p.sort {
                Vowel => {
                    // Before an r the lips are rounder.
                    let base = if p.mark == b'o' && next.is_some_and(|y| y.p.mark == b'r') { Seg { f: [490., 840., 2400.], g: [480., 960., 2100.], ..base } } else { base };
                    self.put(Seg { voice: 0.74 + 0.26 * leant, leant, nose: if is(i + 1, Nasal) && !ends(x) { 0.35 } else { 0. }, ..base });
                }
                Glide => {
                    // At the end of a syllable the tongue stays back.
                    let dark = p.mark == b'l' && !next.is_some_and(|y| y.p.sort == Vowel && !ends(x));
                    let f = if dark { [430., 840., 2750.] } else if p.mark == b'r' && !to_vowel { [440., 1270., 1620.] } else { p.f };
                    self.put(Seg { f, g: f, voice: if p.mark == b'r' { 0.8 } else { 0.66 }, ..base });
                }
                Nasal => self.put(Seg { voice: 0.62, nose: 1., ..base }),
                Rub => if !same {
                    // Those made softly are hardly more than a voice behind a leaf.
                    let (voice, rub) = match p.mark { b'D' => (0.55, 0.16), b'v' => (0.5, 0.32), b'z' => (0.36, 0.62), b'Z' => (0.36, 0.7), _ => (0., 1.) };
                    self.put(Seg { voice, rub, ..base });
                },
                Breath => { let v = next.map_or(p.f, |y| y.p.f); self.put(Seg { f: v, g: v, air: 0.85, voice: if before.is_some_and(|b| b.p.voiced && !ends(b)) { 0.12 } else { 0. }, ..base }); }
                Stop | Both => {
                    if same { continue; }
                    let onto = next.map(|y| y.p.f);
                    // Between two vowels, and the second not leant on, the tip of the tongue only touches.
                    let taps = matches!(p.mark, b't' | b'd') && before.is_some_and(|b| (b.p.sort == Vowel || b.p.mark == b'r') && !ends(b)) && next.is_some_and(|y| y.p.sort == Vowel && y.lean < 0.4) && !x.first && !ends(x);
                    if taps { self.put(Seg { long: 0.030 / pace.sqrt(), voice: 0.42, ..base }); continue; }
                    let begins = before.is_none_or(ends);
                    self.put(Seg { long: if begins { 0.02 } else { long * if x.last && last { 0.95 } else { 0.85 } }, voice: if p.voiced { 0.2 } else { 0. }, nose: 0., ..base });
                    // Shut again at once by the next one, it is not heard to open.
                    if shut_after.is_some_and(|y| matches!(y.p.sort, Stop | Both | Nasal)) { continue; }
                    let after_s = before.is_some_and(|b| b.p.mark == b's' && !ends(b) && !x.first);
                    let strong = if next.is_none() || ends(x) { 0.42 } else if to_vowel { if x.first || next.is_some_and(|y| y.lean > 0.4) { 1. } else { 0.7 } } else { 0.5 };
                    let hiss = p.hiss;
                    if p.sort == Both {
                        self.put(Seg { long: 0.008, rub: 1.1 * strong, sudden: true, ..base });
                        self.put(Seg { long: if p.voiced { 0.052 } else { 0.082 } / pace, rub: if p.voiced { 0.9 } else { 1. }, voice: if p.voiced { 0.3 } else { 0. }, ..base });
                        continue;
                    }
                    let (burst, breath) = match p.mark { b'p' => (0.008, 0.042), b't' => (0.014, 0.046), b'k' => (0.020, 0.044), b'b' => (0.005, 0.), b'd' => (0.008, 0.), _ => (0.014, 0.) };
                    self.put(Seg { long: burst, rub: strong * if p.voiced { 0.85 } else { 1. }, sudden: true, hiss, ..base });
                    if breath > 0. && let Some(f) = onto && !ends(x) {
                        let breath = breath * if after_s || !to_vowel { 0.22 } else if x.first || next.is_some_and(|y| y.lean > 0.4) { 1. } else { 0.5 };
                        if to_vowel { self.put(Seg { long: breath / pace.sqrt(), air: 0.62 * strong, f, g: f, ..base }); }
                    } else if breath > 0. { self.put(Seg { long: 0.03, air: 0.16, ..base }); }
                }
            }
            // A breath's rest where something is written.
            if i + 1 < all.len() { match x.stop { b',' => self.put(Seg { long: 0.15 / pace, ..REST }), 0 | b'\'' | b'"' => {} _ => self.put(Seg { long: 0.30 / pace, ..REST }) } }
        }
    }

    /// Neighbours agree on what the mouth passes through between them.
    fn joins(&mut self) {
        let n = self.n;
        let sort = |s: &Seg| if s.air > 0. && s.leant == 0. { Vowel } else { phone(s.mark).map_or(Breath, |p| p.sort) };
        // What is hardly a vowel is mostly the way from one neighbour to the other.
        for i in 0..n { if self.segs[i].mark == b'x' {
            let near = |s: &Seg| if s.mark == b'_' { REST.f } else { s.f };
            let (a, b) = (if i > 0 { near(&self.segs[i - 1]) } else { REST.f }, if i + 1 < n { near(&self.segs[i + 1]) } else { REST.f });
            let k = [0.12, 0.3, 0.3];
            (self.segs[i].f, self.segs[i].g) = (mix(self.segs[i].f, a, k), mix(self.segs[i].g, b, k));
        } }
        for i in 0..n {
            let s = &mut self.segs[i];
            (s.from, s.to) = (s.f, s.g);
        }
        for i in 1..n {
            let (a, b) = (self.segs[i - 1], self.segs[i]);
            if a.mark == b'_' || b.mark == b'_' { continue; }
            let (sa, sb) = (sort(&a), sort(&b));
            let open = |s: Sort| matches!(s, Vowel | Glide | Breath);
            let draws = |s: &Seg| phone(s.mark).map_or([0.5; 3], |p| p.draws);
            let (edge, out, into) = match (open(sa), open(sb)) {
                (true, true) => match (sa == Glide, sb == Glide) {
                    (false, true) => (mix(a.g, b.f, [0.62; 3]), 0.075, 0.03), (true, false) => (mix(a.g, b.f, [0.38; 3]), 0.03, 0.075),
                    _ => (mix(a.g, b.f, [0.5; 3]), 0.045, 0.045),
                },
                (true, false) => (mix(b.f, a.g, draws(&b)), 0.055, 0.025),
                (false, true) => (mix(a.g, b.f, draws(&a)), 0.025, 0.055),
                (false, false) => (mix(a.g, b.f, [0.5; 3]), 0.02, 0.02),
            };
            (self.segs[i - 1].to, self.segs[i - 1].eases.1, self.segs[i].from, self.segs[i].eases.0) = (edge, out, edge, into);
        }
        // The tongue closes where the vowel lets it: what is let go at the back of the mouth is heard at the vowel's own height.
        for s in &mut self.segs[..n] { let all = s.eases.0 + s.eases.1; if all > s.long { let k = s.long / all; s.eases = (s.eases.0 * k, s.eases.1 * k); } }
    }

    /// The tune: it sinks along a phrase, leans on what is leant on, and says at the end what kind of phrase it was.
    fn sing(&mut self, all: &[Item], words: &Words, lively: f32, dice: &mut Dice) {
        let mut from = 0;
        let mut asks = words.text().split(' ').next().is_some_and(|w| matches!(w.trim_end_matches(','), "what" | "where" | "who" | "why" | "how" | "which" | "when" | "whose" | "what's" | "who's" | "where's"));
        let mut stops = all.iter().filter(|x| x.stop != 0 && x.stop != b'\'').map(|x| x.stop);
        while from < self.n {
            let to = (from..self.n).find(|&i| self.segs[i].mark == b'_').unwrap_or(self.n);
            let stop = stops.next().unwrap_or(b'.');
            if to == from { from += 1; continue; }
            let (t0, t1) = (self.segs[from].at, self.segs[to - 1].at + self.segs[to - 1].long);
            let falls = (1.6 + 1.1 * (t1 - t0)).min(5.);
            let base = |t: f32| 0.55 * falls - falls * (t - t0) / (t1 - t0).max(0.1);
            let beat = |s: &Seg| s.leant > 0.;
            let (mut last, mut any) = (None, false);
            for i in from..to { if self.segs[i].leant > 0.9 { last = Some(i); any = true; } }
            if last.is_none() { last = (from..to).rev().find(|&i| beat(&self.segs[i])); }
            let up = if stop == b'!' { 1.35 } else { 1. } * lively;
            self.note(t0, base(t0) - 0.8 * up);
            let mut first = true;
            for i in from..to {
                let s = self.segs[i];
                if !(s.leant > 0.9 || !any && Some(i) == last) { continue; }
                let peak = s.at + s.long * 0.42;
                if Some(i) == last {
                    let end = t1 - 0.01;
                    match stop {
                        // It asks for a yes or a no: from low to high.
                        b'?' if !asks => { self.note(s.at, base(s.at) - 1.4 * up); self.note((s.at + 0.35 * s.long).min(end), base(t1) + 0.2); self.note(end, base(t1) + 7.5 * up); }
                        b',' => { self.note(s.at - 0.03, base(s.at)); self.note(peak, base(peak) + 2.8 * up); let low = (peak + 0.09).min(end); self.note(low, base(t1) + 0.3); self.note(end.max(low + 0.02), base(t1) + 2.2 * up); }
                        _ => { let high = if first { 4. } else { 3.2 } * up * dice.jit(0.15); self.note(s.at - 0.03, base(s.at) + 0.4); self.note(peak, base(peak) + high); let down = (peak + 0.13).min(end); self.note(down, base(t1) - 1. * up); self.note(end.max(down + 0.02), base(t1) - 2.4 * up); }
                    }
                } else {
                    let high = if first { 3.6 } else { 1.2 + 1.8 * dice.unit() } * up;
                    self.note(s.at - 0.04, base(s.at) - 0.3 * up);
                    self.note(peak, base(peak) + high);
                    self.note(s.at + s.long + 0.05, base(s.at + s.long) + 0.25 * high);
                }
                first = false;
            }
            asks = false;
            from = to + 1;
        }
        // Two that fell over each other stand in order.
        for i in 1..self.notes { let least = self.tune[i - 1].0 + 0.004; if self.tune[i].0 < least { self.tune[i].0 = least; } }
    }

    /// Where the hollows of the mouth ring at a time that lies in a stretch.
    pub fn mouth(&self, i: usize, t: f32) -> [f32; 3] {
        let s = &self.segs[i];
        let u = (t - s.at).clamp(0., s.long);
        let slid = soft((u / s.long.max(1e-4) - 0.22) / 0.62);
        let near = |far: f32, ease: f32| if far >= ease || ease <= 0. { 0. } else { 1. - soft(far / ease) };
        let (a, b) = (near(u, s.eases.0), near(s.long - u, s.eases.1));
        std::array::from_fn(|k| { let own = s.f[k] + (s.g[k] - s.f[k]) * slid; own + (s.from[k] - s.f[k]) * a + (s.to[k] - s.g[k]) * b })
    }
    /// The tune at a time, in semitones. `near` is where to begin to look, and is left where it was found.
    pub fn tone(&self, t: f32, near: &mut usize) -> f32 {
        if self.notes == 0 { return 0.; }
        while *near + 1 < self.notes && self.tune[*near + 1].0 <= t { *near += 1; }
        let a = self.tune[*near];
        let Some(b) = self.tune.get(*near + 1).filter(|_| *near + 1 < self.notes) else { return a.1 };
        a.1 + (b.1 - a.1) * soft((t - a.0) / (b.0 - a.0).max(1e-3))
    }
}
