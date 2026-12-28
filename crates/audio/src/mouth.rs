//! A mouth that performs a score out of somebody's own pieces: which one, how high, how fast and how hard, note by note, while it
//! sounds. The pieces were cried by something alive; when and how they are cried here is worked out live. Nothing here allocates.

use crate::cast::{Role, pool};
use crate::chest::Chest;
use crate::clips::{Head, Play};
use crate::dsp::*;
use crate::throat::Throat;

/// One sound of a mouth. `tune` is how many semitones over their middle it begins, stands and ends; `force` how hard it is cried;
/// `key` chooses the piece, so that a word is always the same noise; `shut` is how far closed it begins, and `tap` how hard the
/// body knocks along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note { pub at: f32, pub long: f32, pub tune: [f32; 3], pub loud: f32, pub force: f32, pub key: u32, pub role: Role, pub shut: f32, pub tap: f32 }
const NOTE: Note = Note { at: 0., long: 0.1, tune: [0.; 3], loud: 0., force: 0.5, key: 0, role: Role::Talk, shut: 0., tap: 0. };
const NOTES: usize = 96;
/// All that a mouth does from the first sound to the last.
pub struct Score { pub notes: [Note; NOTES], pub n: usize, pub long: f32 }
impl Default for Score { fn default() -> Self { Score { notes: [NOTE; NOTES], n: 0, long: 0. } } }
impl Score {
    pub fn clear(&mut self) { (self.n, self.long) = (0, 0.); }
    /// Notes come in the order of their time; what is too much is left out.
    pub fn add(&mut self, n: Note) {
        if self.n == NOTES { return; }
        self.notes[self.n] = n;
        self.n += 1;
        self.long = self.long.max(n.at + n.long);
    }
    /// All of it faster, so that it is over in time.
    pub fn within(&mut self, secs: f32) {
        if self.long <= secs || secs <= 0. { return; }
        let k = secs / self.long;
        for x in &mut self.notes[..self.n] { x.at *= k; x.long *= k; }
        self.long = secs;
    }
}

/// So many pieces at once: of the mouth, one coming in while the last goes out, and of the body.
const HEADS: usize = 3;
#[derive(Clone, Copy)]
struct Singing { head: Head, note: Note, speed: f32, past: f32 }
const SILENT: Singing = Singing { head: Head::IDLE, note: NOTE, speed: 1., past: 0. };

pub struct Mouth { sr: f32, dice: Dice, at: f32, next: usize, of: [Singing; HEADS], turn: usize, body: [Head; HEADS], last: [usize; 2], jaw: Svf, wide: f32, wobble: f32, drift: f32, aim: f32, chest: Chest }
impl Mouth {
    pub fn new(sr: f32) -> Mouth { Mouth { sr, dice: Dice::new(1), at: 0., next: 0, of: [SILENT; HEADS], turn: 0, body: [Head::IDLE; HEADS], last: [usize::MAX; 2], jaw: Svf::default(), wide: 1., wobble: 0., drift: 0., aim: 0., chest: Chest::default() } }
    /// Somebody else, or the same with something new. `at` is how far into it one comes in: below 0 it has yet to arrive.
    pub fn begin(&mut self, at: f32, t: &Throat, seed: u32) {
        *self = Mouth { dice: Dice::new(seed ^ t.seed), at, ..Mouth::new(self.sr) };
        self.chest.begin(t, self.sr);
    }
    pub fn done(&self, s: &Score) -> bool { self.next >= s.n && self.at > s.long + 0.05 && self.of.iter().all(|v| v.head.done()) && self.body.iter().all(Head::done) }

    fn start(&mut self, n: Note, t: &Throat) {
        let pool = pool(t);
        let list = pool.of(n.role);
        if list.is_empty() { return; }
        // Of those hard enough and long enough the word chooses, and never the one that was just heard.
        let last = self.last;
        let lies = |i: usize| (n.key ^ i as u32).wrapping_mul(0x9e37_79b1).rotate_left(13).wrapping_mul(0x85eb_ca6b) as f32 / u32::MAX as f32;
        let cost = |i: usize| { let p = &list[i]; let k = p.clip.seconds() / n.long.max(0.03); (if k < 1. { 1. / k.max(0.05) } else { 1. + (k - 1.) * 0.35 }).ln() * 0.8 + (p.force - n.force).abs() * 1.3 + lies(i) * 0.9 + if last.contains(&i) { 3. } else { 0. } };
        let i = (0..list.len()).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(0);
        self.last = [i, self.last[0]];
        let p = &list[i];
        // Those of one mouth are drawn towards its middle, or no tune could be followed through them.
        let drawn = if n.role == Role::Talk && p.pitch > 0. && pool.pitch > 0. { (pool.pitch / p.pitch).powf(0.65).clamp(0.7, 1.45) } else { 1. };
        let speed = drawn * exp2(t.up / 12.);
        let play = Play { speed: speed * exp2(n.tune[0] / 12.), gain: n.loud, start: 0., wait: 0., rise: if n.role == Role::Talk { 0.007 + 0.012 * n.shut } else { 0.004 }, fall: (n.long * 0.35).clamp(0.02, 0.18), lasts: n.long };
        // Whoever cries again has stopped the cry before.
        for v in &mut self.of { if !v.head.done() { v.head.stop(0.03); } }
        self.turn = (self.turn + 1) % HEADS;
        self.of[self.turn] = Singing { head: Head::new(p.clip, play, self.sr), note: n, speed, past: 0. };
        let b = &pool.body;
        if !b.is_empty() && n.tap > 0.05 {
            let i = (n.key as usize).wrapping_add(self.next) % b.len();
            let of = Play { speed: exp2(t.up / 24.) * self.dice.jit(0.12), gain: n.tap * n.loud.min(1.2) * 0.42, start: 0., wait: 0., rise: 0.001, fall: 0.03, lasts: (n.long * 1.3).max(0.12) };
            self.body[self.turn] = Head::new(b[i].clip, of, self.sr);
        }
    }
    pub fn run(&mut self, s: &Score, t: &Throat, b: &mut Buf) {
        *b = [0.; BLOCK];
        let dt = BLOCK as f32 / self.sr;
        while self.next < s.n && s.notes[self.next].at <= self.at {
            let n = s.notes[self.next];
            self.next += 1;
            // Who comes late has missed what was over.
            if n.at + n.long * 0.6 >= self.at { self.start(n, t); }
        }
        // Nothing alive holds a note still, and whoever is afraid least of all.
        self.wobble = wrap(self.wobble + dt * 6.1);
        if self.dice.chance(dt * 5.) { self.aim = self.dice.bi(); }
        self.drift += (self.aim - self.drift) * (dt * 9.).min(1.);
        let bends = self.drift * 0.35 + sine(self.wobble) * (0.08 + 0.9 * t.shakes);
        let mut open = 1.;
        for v in &mut self.of {
            if v.head.done() { continue; }
            let k = (v.past / v.note.long.max(0.03)).min(1.);
            let [a, m, z] = v.note.tune;
            let tune = if k < 0.4 { a + (m - a) * round(k / 0.4) } else { m + (z - m) * round((k - 0.4) / 0.6) };
            v.head.speed(v.speed * exp2((tune + bends) / 12.));
            v.head.run(b);
            v.past += dt;
            // A jaw goes open and shut once for each syllable.
            if v.note.role == Role::Talk { open = (1. - v.note.shut) + v.note.shut * (k * 5.).min(1.); open *= 1. - 0.3 * ((k - 0.6) / 0.4).max(0.); }
        }
        self.wide += (open - self.wide) * (dt / 0.012).min(1.);
        self.jaw.set((1300. + 9700. * self.wide) * t.mouth.clamp(0.6, 1.6).sqrt(), 0.8, self.sr);
        self.jaw.run(Pass::Low, b);
        let mut knocks = [0.; BLOCK];
        for h in &mut self.body { h.run(&mut knocks); }
        for (x, y) in b.iter_mut().zip(knocks) { *x += y; }
        self.chest.run(t, b, self.sr);
        // Recordings are all as loud as each other; whoever holds back or shouts is not.
        let much = exp2((t.push - 0.5) * 3.4);
        for x in b.iter_mut() { *x = soft(*x * much); }
        self.at += dt;
    }
}
/// From 0 to 1 without a corner at either end.
fn round(k: f32) -> f32 { k * k * (3. - 2. * k) }
