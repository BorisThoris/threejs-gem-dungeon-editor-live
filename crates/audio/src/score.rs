//! The music. Everything is in D and everything sits on one grid of eighth-of-a-second steps, so any layer or piece can
//! come in on the next bar and belong there.
//!
//! One tune runs through it all, "The Toll": a leap from D up to A that cannot stay up, and sinks G, F. The title plays
//! it whole. Each floor hints at it, then states it at half speed. The chase cuts it into a bass line and shouts
//! it over the top; the Crown wears it in brass; getting out alive turns its F to F sharp. A gem is its first two notes.
//!
//! What a floor plays between statements is improvised: a chord progression chosen from the floor's own, and a line
//! walked through the floor's scale which remembers its last phrase and answers it.

use crate::dsp::{BLOCK, Dice, Pass::*, ease, midi};
use crate::voice::{Body::*, Bus, HERE, Place, Pool, Src::*, T, Tone};

mod above;
mod haven;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece { Title, Floor(u8), /// Between floors, and at the crossroads: a held breath.
    Hush, Boss, Won, Lost, /// Under an open sky. 0 day, 1 morning or evening, 2 night, 3 rain.
    Above(u8),
    /// Where one is safe: how many voices, and the floor.
    Haven(u8, u8) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cue { pub piece: Piece, pub tension: f32, pub chase: bool, /// Something smaller than the Warden wants you dead.
    pub fight: bool, /// The Crown below half: the beat quickens, as its blows do.
    pub rage: bool }

/// Seconds per step: sixteenths at 120. The Crown strikes every 32 of them.
pub const STEP: f32 = 0.125;

type Line = &'static [(u8, f32)];
/// The Toll, first strain: (note, beats), 0 for a rest. Eight bars of four.
const TOLL_A: Line = &[
    (74, 1.), (81, 2.), (79, 0.5), (77, 0.5), (77, 1.5), (76, 0.5), (74, 2.),
    (74, 1.), (82, 2.), (81, 0.5), (79, 0.5), (81, 2.), (79, 0.5), (76, 0.5), (73, 1.),
    (74, 1.), (81, 2.), (79, 0.5), (77, 0.5), (84, 1.5), (82, 0.5), (81, 2.),
    (82, 1.), (79, 1.), (81, 0.5), (79, 0.5), (76, 0.5), (73, 0.5), (74, 3.), (0, 1.),
];
/// Second strain: it looks up, twice, and is brought back.
const TOLL_B: Line = &[
    (77, 1.), (74, 1.), (70, 2.), (69, 1.), (72, 1.), (77, 2.),
    (79, 1.), (77, 0.5), (76, 0.5), (74, 2.), (81, 1.), (77, 1.), (74, 2.),
    (77, 1.), (74, 1.), (70, 1.), (74, 1.), (76, 1.), (79, 1.), (84, 2.),
    (81, 1.), (82, 1.), (81, 2.), (79, 1.), (76, 1.), (73, 1.5), (0, 0.5),
];
/// Just the call.
const CALL: Line = &[(74, 1.), (81, 2.), (79, 0.5), (77, 0.5)];

/// A bass note and four above it, voiced close so that one chord slides into the next.
#[derive(Clone, Copy)]
struct Chord(u8, [u8; 4]);
const DM: Chord = Chord(38, [50, 57, 62, 65]);
const DM9: Chord = Chord(38, [53, 57, 62, 64]);
const DMF: Chord = Chord(41, [50, 57, 62, 69]);
const BB: Chord = Chord(34, [50, 53, 57, 62]);
const GM: Chord = Chord(43, [50, 55, 58, 62]);
const GM9: Chord = Chord(31, [53, 57, 58, 62]);
const G: Chord = Chord(31, [50, 59, 62, 67]);
const C: Chord = Chord(36, [52, 55, 60, 62]);
const CM: Chord = Chord(36, [51, 55, 58, 62]);
const F: Chord = Chord(41, [53, 57, 60, 65]);
const FA: Chord = Chord(33, [53, 57, 60, 65]);
const ASUS: Chord = Chord(33, [52, 57, 62, 64]);
const A7: Chord = Chord(33, [52, 55, 61, 64]);
const EB: Chord = Chord(39, [51, 55, 58, 62]);
const D5: Chord = Chord(38, [50, 57, 62, 69]);
const DMAJ: Chord = Chord(38, [54, 57, 62, 64]);

const TOLL_A_CHORDS: [Chord; 8] = [DM, BB, GM, A7, DM, F, EB, DM];
const TOLL_B_CHORDS: [Chord; 8] = [BB, F, GM, DM, BB, C, ASUS, A7];

/// Three progressions a floor, eight chords of four seconds each.
const ROADS: [[[Chord; 8]; 3]; 3] = [
    // The Upper Galleries: Dorian. Dry timber, and somebody was fond of the place once.
    [[DM9, G, DM9, C, BB, F, GM9, ASUS], [DM, FA, G, G, BB, C, DM9, DM9], [GM9, DM9, BB, C, DM, G, ASUS, ASUS]],
    // The Rootwater Works: Aeolian leaning on its sixth. Nothing lands on the tonic for long.
    [[BB, GM9, DMF, C, EB, BB, GM9, ASUS], [GM9, EB, BB, F, GM9, C, DMF, DMF], [DM9, BB, GM, EB, CM, BB, ASUS, A7]],
    // The Ember Vault: Phrygian. The chord a semitone up keeps pushing the door.
    [[D5, D5, EB, D5, CM, EB, GM, D5], [D5, EB, CM, D5, GM, CM, EB, EB], [GM, D5, EB, EB, D5, CM, EB, D5]],
];
const MODES: [[u8; 7]; 3] = [[0, 2, 3, 5, 7, 9, 10], [0, 2, 3, 5, 7, 8, 10], [0, 1, 3, 5, 7, 8, 10]];
/// Where a phrase puts its notes, in steps of a four-second bar.
const CELLS: [&[u8]; 8] = [&[0, 8, 12, 16], &[0, 12, 16, 28], &[4, 8, 16, 20, 24], &[0, 6, 12, 16], &[8, 16, 20], &[0, 4, 8, 16, 24, 28], &[12, 16, 24], &[0, 16, 22, 24]];

/// The note a line starts at a given step, with its length in steps.
fn at(line: Line, step: i32, beat: f32) -> Option<(u8, f32)> {
    let mut t = 0.;
    for &(n, len) in line {
        if (t * beat).round() as i32 == step { return (n > 0).then_some((n, len * beat)); }
        t += len;
    }
    None
}
/// The same tune on the sunny side of the street.
fn major(n: u8) -> u8 { match (n + 10) % 12 { 1 | 3 | 8 | 10 => n + 1, _ => n } }
/// Bends a note into the floor's scale.
fn into(mode: usize, n: u8) -> u8 { if MODES[mode].contains(&((n + 10) % 12)) { n } else { n - 1 } }

// --- the players -------------------------------------------------------------------------------------------------
const L: f32 = 0.0015; // how far a player's tuning wanders
fn lute(n: u8, amp: f32) -> Tone { Tone { src: Pluck(0.66), f: midi(n as f32), d: 2.6, amp, loose: L, ..T } }
fn harp(n: u8, amp: f32) -> Tone { Tone { src: Pluck(0.48), f: midi(n as f32), d: 3.4, amp, loose: L, ..T } }
fn celesta(n: u8, amp: f32) -> Tone { Tone { src: Strike(Crystal, 0.3), f: midi(n as f32), d: 1.9, amp, send: 1.6, loose: L, ..T } }
fn bell(n: u8, amp: f32) -> Tone { Tone { src: Strike(Bell, 0.35), f: midi(n as f32), d: 5.5, amp, send: 2., loose: L, ..T } }
fn pad(n: u8, len: f32, amp: f32, top: f32) -> Tone { Tone { src: Saw(0.11), f: midi(n as f32), pass: Some(Low), c: top * 0.35, cto: top, ct: len * 0.6, a: len * 0.35, h: len * 0.6, d: 2.8, amp, loose: L, ..T } }
fn viol(n: u8, len: f32, amp: f32) -> Tone { Tone { src: Saw(0.06), f: midi(n as f32), pass: Some(Low), c: 900., cto: 2300., ct: 0.3, q: 0.9, a: 0.09, h: (len - 0.12).max(0.05), d: 0.5, amp, vib: (5.3, 0.16), send: 1.3, loose: L, ..T } }
fn pipe(n: u8, len: f32, amp: f32) -> Tone { Tone { src: Tri, f: midi(n as f32), pass: Some(Low), c: 4200., a: 0.05, h: (len - 0.08).max(0.05), d: 0.35, amp, vib: (4.9, 0.14), send: 1.6, loose: L, ..T } }
/// Leans in and lets go: a held pedal note is only mud.
fn bass(n: u8, len: f32, amp: f32) -> Tone { Tone { src: Tri, f: midi(if n < 33 { n + 12 } else { n } as f32), pass: Some(Low), c: 900., cto: 380., ct: 0.3, a: 0.02, h: len * 0.12, d: 0.3 + len * 0.9, amp: amp * 0.72, send: 0.35, loose: L, ..T } }
fn stab(n: u8, amp: f32) -> Tone { Tone { src: Saw(0.09), f: midi(n as f32), pass: Some(Low), c: 2400., cto: 420., ct: 0.09, q: 1.1, a: 0.004, h: 0.05, d: 0.2, amp, drive: 0.25, send: 0.6, loose: L, ..T } }
/// The dirtiest thing in the band.
fn grind(n: u8, amp: f32) -> Tone { Tone { src: Saw(0.12), f: midi(n as f32), pass: Some(Low), c: 2800., cto: 700., ct: 0.14, q: 0.8, a: 0.003, h: 0.1, d: 0.14, amp, drive: 1.6, crush: 20000., send: 0.5, loose: L, ..T } }
fn horn(n: u8, len: f32, amp: f32) -> Tone { Tone { src: Saw(0.08), f: midi(n as f32), pass: Some(Low), c: 380., cto: 1900., ct: 0.11, q: 0.9, a: 0.035, h: (len - 0.06).max(0.05), d: 0.35, amp, drive: 0.45, vib: (5.4, 0.1), send: 1.2, loose: L, ..T } }
fn choir(n: u8, len: f32, amp: f32, ah: f32) -> Tone { Tone { src: Choir(ah), f: midi(n as f32), a: 0.3, h: len, d: 1.4, amp, vib: (4.6, 0.16), send: 1.6, loose: 0.004, ..T } }
fn chip(n: u8, amp: f32) -> Tone { Tone { src: Pulse(0.25), f: midi(n as f32), h: 0.03, d: 0.13, amp, crush: 16000., loose: 0.0005, ..T } }
fn taiko(f: f32, amp: f32) -> Tone { Tone { src: Sine, f, to: f * 0.45, slide: 0.06, d: 0.55, amp, drive: 0.35, send: 0.7, ..T } }
fn slap(amp: f32) -> Tone { Tone { src: Noise, pass: Some(Band), c: 1300., cto: 600., ct: 0.05, q: 0.8, d: 0.11, amp, crush: 15000., send: 0.8, ..T } }
fn tick(amp: f32) -> Tone { Tone { src: Noise, pass: Some(High), c: 6500., d: 0.035, amp, send: 0.4, ..T } }
fn anvil(amp: f32) -> Tone { Tone { src: Strike(Iron, 0.5), f: 587.33 * 1.5, d: 0.7, amp, send: 1.6, loose: 0.006, ..T } }

const WET: Place = Place { wet: 0.34, ..HERE };

pub struct Score {
    pub notes: Pool, sr: f32, due: f32, dice: Dice, piece: Piece, /// Steps since the piece began; below 0 is its opening.
    pos: i32, /// The grid itself, which never restarts within a piece.
    grid: i32, chase: bool, hunt: i32, relief: i32, tension: f32,
    /// The chord in the air, for anything else that wants to be in tune with it.
    pub now: [u8; 4],
    road: usize, line: [u8; 32], last: u8, nudge: f32, rage: bool, fight: bool,
}
impl Score {
    pub fn new(sr: f32, seed: u32) -> Self {
        Score { notes: Pool::new(22, 10, sr, seed ^ 0x5c0e), sr, due: 0., dice: Dice::new(seed), piece: Piece::Hush, pos: 0, grid: 0, chase: false, hunt: 0, relief: 0, tension: 0., now: D5.1, road: 0, line: [0; 32], last: 74, nudge: 0., rage: false, fight: false }
    }

    /// A blow has just landed: lean the clock so that the nearest downbeat lands with the next one.
    pub fn strike(&mut self) {
        if self.piece != Piece::Boss { return; }
        let into = (self.grid.rem_euclid(16)) as f32 - self.due / (self.sr * self.step());
        let off = if into > 8. { into - 16. } else { into };
        self.nudge = off * self.sr * self.step();
    }
    fn step(&self) -> f32 { if self.rage { STEP * 0.8 } else { STEP } }

    pub fn run(&mut self, cue: &Cue, bus: &mut Bus) {
        let block = BLOCK as f32;
        ease(&mut self.tension, cue.tension, 0.0006);
        // A voice more or less is the same piece.
        if matches!((cue.piece, self.piece), (Piece::Haven(_, a), Piece::Haven(_, b)) if a == b) { self.piece = cue.piece; }
        if cue.piece != self.piece { self.begin(cue.piece); }
        self.due -= block;
        if self.nudge != 0. {
            // Never more than 5% off the beat, so it leans and does not lurch.
            let n = self.nudge.clamp(-0.05 * block, 0.05 * block);
            self.due += n;
            self.nudge -= n;
        }
        if self.due <= 0. {
            if self.grid % 16 == 0 { self.rage = cue.rage; }
            self.due += self.sr * self.step();
            self.tick(cue);
            self.grid += 1;
        }
        self.notes.run(bus);
    }

    fn begin(&mut self, piece: Piece) {
        self.notes.release(if piece == Piece::Boss { 0.3 } else { 1.4 });
        self.piece = piece;
        self.grid = 0;
        self.due = 0.;
        self.nudge = 0.;
        self.rage = false;
        // A floor opens with a bar of its own before the improvising starts.
        self.pos = if matches!(piece, Piece::Floor(_)) { -32 } else { 0 };
        (self.chase, self.fight, self.hunt, self.relief) = (false, false, 0, 0);
        self.road = self.dice.below(3);
        self.last = 74;
    }

    fn p(&mut self, t: Tone, pan: f32) { self.notes.add(Tone { pan, ..t }, WET, 5); }
    /// Played by hand: a hair late, never twice as hard.
    fn hand(&mut self, t: Tone, pan: f32) { let t = Tone { at: t.at + 0.012 * self.dice.unit(), amp: t.amp * self.dice.jit(0.16), ..t }; self.p(t, pan); }
    fn soft(&mut self, t: Tone, pan: f32) { self.notes.add(Tone { pan, ..t }, WET, 2); }
    fn chord(&mut self, c: Chord, len: f32, amp: f32, top: f32) {
        self.now = c.1;
        for (i, n) in c.1.into_iter().enumerate() { self.p(pad(n, len, amp, top), [-0.55, 0.3, -0.25, 0.6][i]); }
    }

    fn tick(&mut self, cue: &Cue) {
        match self.piece {
            Piece::Title => self.title(),
            Piece::Floor(d) => self.floor((d.clamp(1, 3) - 1) as usize, cue),
            Piece::Hush => { if self.pos % 48 == 0 { self.chord(if self.pos / 48 % 2 == 0 { D5 } else { EB }, 6., 0.045, 500.); self.p(bass(26, 4., 0.2), 0.); } self.pos += 1; }
            Piece::Boss => { self.crown(); self.pos += 1; }
            Piece::Won => { self.won(); self.pos += 1; }
            Piece::Lost => { self.lost(); self.pos += 1; }
            Piece::Above(hour) => self.above(hour),
            Piece::Haven(voices, d) => self.haven(voices, (d.clamp(1, 3) - 1) as usize),
        }
    }

    // --- The Toll, whole: harp alone, then the tune, then its second strain, then all of it. 84 seconds. ---
    fn title(&mut self) {
        const BEAT: i32 = 6; // 80 to the minute
        const BAR: i32 = BEAT * 4;
        let (bar, s) = (self.pos / BAR % 28, self.pos % BAR);
        let round = self.pos / (BAR * 28) % 2;
        let sec = |steps: f32| steps * STEP;
        let (part, b) = match bar { 0..4 => (0, bar), 4..12 => (1, bar - 4), 12..20 => (2, bar - 12), 20..28 => (3, bar - 20), _ => (0, 0) };
        let c = match part { 0 => [DM, BB, GM, ASUS][b as usize], 2 => TOLL_B_CHORDS[b as usize], _ => if b == 6 && s >= BAR / 2 { A7 } else { TOLL_A_CHORDS[b as usize] } };
        self.now = c.1;
        if s == 0 {
            let amp = [0.026, 0.028, 0.036, 0.042][part as usize];
            self.chord(c, 3., amp, [600., 750., 1000., 1300.][part as usize]);
            self.p(bass(c.0, 2.2, if part == 0 { 0.16 } else { 0.24 }), 0.);
            if part == 3 { self.p(taiko(98., 0.3), 0.); }
            if b == 0 { self.p(bell(if part == 2 { 58 } else { 62 }, 0.13), 0.35); }
        } else if b == 6 && part % 2 == 1 && s == BAR / 2 { self.p(bass(33, 1.2, 0.22), 0.); for n in [61, 64] { self.p(pad(n, 1.5, 0.04, 900.), 0.3); } }
        // The harp: up through the chord and part of the way back, thinner where the tune needs room.
        if s % 3 == 0 {
            let i = (s / 3) as usize;
            let up = [c.1[0] as i32, c.1[1] as i32, c.1[2] as i32, c.1[3] as i32, c.1[1] as i32 + 12, c.1[3] as i32, c.1[2] as i32, c.1[1] as i32][i] as u8;
            if part == 0 || i % 2 == 0 || part == 3 || self.dice.chance(0.75) { self.hand(harp(up, if i == 0 { 0.2 } else { 0.13 }), i as f32 * 0.14 - 0.5); }
        }
        let strain = if part == 2 { TOLL_B } else { TOLL_A };
        if part > 0 && let Some((n, len)) = at(strain, b * BAR + s, BEAT as f32) {
            let len = sec(len);
            match part {
                1 => { self.p(pipe(n, len, 0.17), 0.05); if round == 1 { self.soft(chip(n, 0.035), -0.3); } }
                2 => { self.p(celesta(n, 0.27), 0.25); self.p(viol(n, len, 0.12), -0.2); }
                _ => { self.p(viol(n, len, 0.13), -0.12); self.p(pipe(n, len, 0.13), 0.2); self.soft(chip(n + 12, 0.03), 0.45); self.soft(horn(n - 12, len, 0.07), -0.4); }
            }
        }
        if part == 3 { match s { 12 => self.p(taiko(92., 0.2), 0.), 18 | 21 => self.p(taiko(130., 0.1), 0.3), _ => {} } if s % 6 == 3 { self.p(tick(0.025), 0.5); } }
        self.pos += 1;
    }

    // --- A floor ---
    fn floor(&mut self, d: usize, cue: &Cue) {
        // Into the chase at once, on the beat; out of it only at a bar, by way of a cadence.
        if cue.chase && !self.chase && self.grid % 4 == 0 { self.chase = true; self.hunt = 0; self.relief = 0; self.notes.release(0.5); }
        if !cue.chase && self.chase && self.grid % 16 == 0 { self.chase = false; self.relief = 64; self.notes.release(0.25); }
        if self.grid % if self.fight { 16 } else { 4 } == 0 { self.fight = cue.fight; }
        if self.chase { self.chased(d); self.hunt += 1; return; }
        if self.relief > 0 { self.relieved(64 - self.relief, d); self.relief -= 1; if self.relief == 0 { self.pos = 0; self.road = self.dice.below(3); } return; }
        if self.pos < 0 { self.overture(32 + self.pos, d); self.pos += 1; return; }

        let t = self.tension;
        let bar = self.pos / 32;
        let (turn, b, s) = (bar / 8, (bar % 8) as usize, self.pos % 32);
        // Every third time round is the tune itself, at half speed. The floor is remembering it.
        let quoting = turn % 3 == 1;
        if b == 0 && s == 0 { self.road = (self.road + 1 + self.dice.below(2)) % 3; }
        let mut c = if quoting { TOLL_A_CHORDS[b] } else { ROADS[d][self.road][b] };
        if quoting && b == 6 && s >= 16 { c = A7; }
        self.now = c.1;

        if s == 0 {
            let warm = [620., 780., 460.][d];
            self.chord(c, 4., 0.036, warm + 500. * t);
            self.p(bass(c.0, 3., 0.2), 0.);
            if d == 2 { self.p(viol(38, 3.8, 0.05), -0.5); }
            if b == 0 || b == 4 && self.dice.chance(0.5) { let n = if d == 2 { 50 } else { 62 }; let side = 0.6 * self.dice.bi(); self.p(Tone { at: 0.5, ..bell(n, 0.1) }, side); }
            self.improvise(d, c, b);
        } else if quoting && b == 6 && s == 16 { self.p(bass(33, 1.4, 0.2), 0.); }

        // The hand underneath.
        match d {
            0 => if [0, 6, 12, 16, 22, 28].contains(&s) && !(b == 7 && s > 16) { let i = [0usize, 1, 2, 3, 1, 2][[0, 6, 12, 16, 22, 28].iter().position(|x| *x == s).unwrap_or(0)]; self.hand(lute(c.1[i], 0.13), -0.35); },
            // Threes against the four: ripples.
            1 => if s % 3 == 0 && s < 30 { let i = (s / 3) as usize; let n = c.1[[0, 2, 1, 3, 2, 3, 1, 2, 0, 1][i]] + if i % 4 == 3 { 12 } else { 0 }; self.hand(celesta(n, 0.05 + 0.03 * (i % 3 == 0) as u8 as f32), (i as f32 * 0.9).sin() * 0.7); if i % 5 == 0 { self.hand(harp(c.1[0], 0.12), -0.2); } },
            _ => { if s == 0 || s == 20 { self.hand(Tone { d: 4., ..lute(c.0, 0.24) }, -0.2); } if s == 8 && b % 2 == 1 { self.p(anvil(0.035), 0.65); } if s == 24 && self.dice.chance(0.4) { self.p(anvil(0.022), -0.6); } }
        }
        // The voice on top: the tune, or what it is turned into.
        let speed = 8.;
        if quoting {
            if let Some((n, len)) = at(TOLL_A, b as i32 * 32 + s, speed) { let n = into(d, n); let len = len * STEP; match d { 0 => { self.p(pipe(n, len, 0.13), 0.15); } 1 => { self.p(celesta(n, 0.15), 0.2); self.p(pipe(n - 12, len, 0.08), -0.2); } _ => { self.p(viol(n - 12, len, 0.15), 0.1); } } }
        } else if self.line[s as usize] > 0 {
            let n = self.line[s as usize];
            let amp = if s % 16 == 0 { 0.3 } else { 0.23 };
            match d {
                0 => self.hand(lute(n, amp), 0.3),
                1 => self.hand(harp(n, amp), 0.3),
                _ => { let len = (1..12).find(|i| s + i > 31 || self.line[(s + i) as usize] > 0).unwrap_or(12) as f32 * STEP; self.p(viol(n - 12, len, 0.1), 0.25); }
            }
        }
        if self.fight { self.brawl(c); } else { self.nerves(t, d, c, s); }
        self.pos += 1;
    }

    /// What the alarm adds, a layer at a time: a pulse, drums, a note that should not be there, then the chase in whispers.
    fn nerves(&mut self, t: f32, d: usize, c: Chord, s: i32) {
        if t > 0.12 && s % 8 == 0 { let g = ((t - 0.12) * 2.).min(1.); self.p(Tone { d: 0.4, ..bass(c.0, 0.05, 0.16 + 0.14 * g) }, 0.); }
        if t > 0.35 {
            let g = ((t - 0.35) * 2.5).min(1.);
            match s { 0 | 12 => self.p(taiko(88., 0.16 + 0.16 * g), -0.1), 16 | 22 | 28 => self.p(taiko(118., 0.07 + 0.09 * g), 0.25), _ => {} }
            if s % 4 == 2 { self.soft(tick(0.02 + 0.025 * g), 0.5); }
        }
        if t > 0.55 && s == 8 {
            let g = ((t - 0.55) * 2.2).min(1.);
            for (n, p) in [(75, -0.6), (74, 0.6)] { self.p(Tone { a: 1.2, vib: (7.5, 0.3), ..viol(n + 12, 2.6, 0.018 + 0.03 * g) }, p); }
        }
        if t > 0.75 && s % 2 == 0 { let n = OSTINATO[(s / 2 % 8) as usize]; self.soft(stab(38 + into_chord(n, c), 0.06 + 0.05 * (s % 8 == 0) as u8 as f32), if d == 2 { -0.3 } else { 0.3 }); }
    }

    /// Bones on the move: a low riff with dirt in it and a drum to hit things to. The floor's own music carries on above.
    fn brawl(&mut self, c: Chord) {
        let s = self.grid % 16;
        let half = self.grid / 16 % 2;
        let riff: [i8; 8] = if half == 0 { [0, 0, -1, 0, 1, -1, 0, 0] } else { [0, 0, -1, 0, 3, -1, 1, 0] };
        if s % 2 == 0 && riff[(s / 2) as usize] >= 0 { let n = 38 + into_chord(riff[(s / 2) as usize] as u8, c); self.p(grind(n, if s == 0 { 0.17 } else { 0.12 }), -0.2); self.p(grind(n + 7, 0.07), 0.25); }
        match s { 0 | 6 => self.p(taiko(94., 0.42), 0.), 10 => self.p(taiko(94., 0.28), 0.), 4 | 12 => { self.p(slap(0.26), 0.1); self.p(taiko(150., 0.14), 0.1); } _ => {} }
        if s % 4 == 2 { self.soft(tick(0.05), 0.4); }
    }

    /// The four bars before anything happens: what the floor is, in one bell and one phrase.
    fn overture(&mut self, s: i32, d: usize) {
        if s == 0 { self.p(bass(26, 3., 0.24), 0.); self.chord(D5, 4., 0.04, 500.); }
        if let Some((n, len)) = at(CALL, s, 8.) {
            let n = into(d, n) - 12;
            match d { 0 => self.p(lute(n, 0.34), 0.), 1 => { self.p(celesta(n + 12, 0.17), 0.); self.p(harp(n, 0.24), -0.2); } _ => self.p(viol(n - 12, len * STEP, 0.2), 0.) }
        }
    }

    /// Writes a bar of melody. Phrases come in fours: say it, say it again on the new chord, say something else, listen.
    fn improvise(&mut self, d: usize, c: Chord, b: usize) {
        let old = self.line;
        self.line = [0; 32];
        if b % 4 == 3 {
            if self.dice.chance(0.55) { let n = c.1[2] + 12; self.line[16] = n; self.last = n; }
            return;
        }
        let near = |n: u8| -> u8 { // the chord tone closest to where the line already is
            (62..=84u8).filter(|m| c.1.iter().any(|t| t % 12 == m % 12)).min_by_key(|m| m.abs_diff(n)).unwrap_or(74)
        };
        let walk = |n: u8, up: bool| -> u8 { let mut m = n; loop { m = if up { m + 1 } else { m - 1 }; if MODES[d].contains(&((m + 10) % 12)) || !(56..=90).contains(&m) { return m; } } };
        if b % 4 == 1 && old.iter().any(|n| *n > 0) {
            // The answer keeps the rhythm and the shape, and moves to fit.
            for i in 0..32 { if old[i] > 0 { let n = if i % 8 == 0 { near(old[i]) } else { into(d, old[i]) }; self.line[i] = n; self.last = n; } }
            return;
        }
        let cell = CELLS[self.dice.below(if d == 2 { 5 } else { 8 })];
        let mut up = self.last < 74;
        for &i in cell {
            // Pulled back toward the middle of its range, so it wanders and never leaves.
            if self.dice.chance(0.35) { up = !up; }
            if self.last > 81 { up = false; } else if self.last < 66 { up = true; }
            let mut n = walk(self.last, up);
            if self.dice.chance(0.3) { n = walk(n, up); }
            if i % 16 == 0 { n = near(n); }
            self.line[i as usize] = n;
            self.last = n;
        }
    }

    // --- Run ---
    fn chased(&mut self, d: usize) {
        // Steps line up with the grid even when it starts mid-bar.
        let s = self.grid % 16;
        let bar = self.hunt / 16 % 16;
        let shout = bar >= 8;
        let c = if shout { if bar == 14 && s >= 8 { A7 } else { TOLL_A_CHORDS[(bar - 8) as usize] } } else { [DM, DM, EB, DM, BB, GM, EB, A7][bar as usize] };
        self.now = c.1;
        // The call as a bass line: D D A D G D F and the wrong one.
        if s % 2 == 0 { let n = 38 + into_chord(OSTINATO[(s / 2) as usize], c); self.p(stab(n, if s % 8 == 0 { 0.32 } else { 0.22 }), -0.15); }
        if s % 8 == 0 || s == 6 { self.p(grind(38 + into_chord(0, c), 0.1), 0.2); }
        if s % 4 == 3 { self.soft(stab(50 + into_chord(OSTINATO[(s / 4) as usize], c), 0.09), 0.35); }
        match s { 0 => { self.p(taiko(96., 0.5), 0.); self.p(slap(0.12), 0.); } 6 | 14 => self.p(taiko(90., 0.32), -0.15), 4 | 12 => self.p(slap(0.3), 0.1), 10 => self.p(taiko(140., 0.2), 0.35), _ => {} }
        if s % 2 == 0 { self.soft(tick(if s % 4 == 2 { 0.075 } else { 0.035 }), 0.4); }
        if bar % 4 == 3 && s >= 12 { self.p(taiko(150. - 9. * (s - 12) as f32, 0.24), (s - 12) as f32 * 0.25 - 0.4); }
        // The pixel in it: a square wave running up and down the chord.
        self.soft(chip(c.1[[0, 2, 1, 3, 2, 1, 3, 2][(s % 8) as usize]] + 12, if s % 4 == 0 { 0.045 } else { 0.026 }), if s % 2 == 0 { -0.55 } else { 0.55 });
        if s == 0 { for i in 0..3 { self.p(pad(c.1[i + 1], 2., 0.035, 1500.), i as f32 * 0.5 - 0.5); } if d == 2 { self.p(anvil(0.05), 0.5); } }
        if shout {
            if let Some((n, len)) = at(TOLL_A, (bar - 8) * 16 + s, 4.) { let len = len * STEP; self.p(horn(n - 12, len, 0.2), 0.1); self.p(viol(n, len, 0.07), -0.4); }
        } else if (bar == 2 || bar == 6) && (s == 0 || s == 6) { for n in [c.1[1], c.1[2], c.1[3]] { self.p(horn(n, if s == 0 { 0.5 } else { 0.9 }, 0.12), 0.2); } }
    }

    /// Gone. Iv, V, and home to a major chord nobody was expecting; then two bars of nothing much.
    fn relieved(&mut self, s: i32, d: usize) {
        match s {
            0 => { self.chord(GM9, 2.2, 0.06, 900.); self.p(bass(31, 1.8, 0.24), 0.); self.p(taiko(80., 0.3), 0.); }
            16 => { self.chord(ASUS, 2.2, 0.055, 800.); self.p(bass(33, 1.8, 0.22), 0.); }
            32 => { self.chord(if d == 2 { D5 } else { DMAJ }, 4., 0.055, 700.); self.p(bass(26, 3., 0.26), 0.); self.p(bell(62, 0.12), 0.3); }
            _ => {}
        }
        for (when, n) in [(4, 82), (8, 81), (12, 79), (16, 77), (22, 76), (24, 74), (28, 73), (32, 74), (40, 69), (48, 66), (56, 62)] {
            let n = if d == 2 && n == 66 { 65 } else { n };
            if s == when { self.hand(harp(n, 0.24 - s as f32 * 0.002), 0.2); }
        }
    }

    // --- The Crown: two bars to a blow. Sixteen of the tune in brass, eight of bells and voices, and round again. ---
    fn crown(&mut self) {
        let (bar, s) = (self.grid / 16 % 24, self.grid % 16);
        let hush = bar >= 16;
        let c = if hush { [DM, EB, CM, DM, GM, EB, BB, A7][(bar - 16) as usize] } else if bar < 8 { [DM, DM, EB, DM, GM, DM, EB, A7][bar as usize] } else if bar == 14 && s >= 8 { A7 } else { TOLL_A_CHORDS[(bar - 8) as usize] };
        self.now = c.1;
        let big = self.rage;
        if s == 0 && bar % 2 == 0 { self.p(taiko(72., 0.6), 0.); self.p(bell(38, 0.2), 0.); }
        if hush && !big {
            if s == 0 { for (i, n) in c.1.into_iter().enumerate() { self.p(choir(n, 1.6, 0.09, 0.4 + 0.1 * i as f32), i as f32 * 0.4 - 0.6); } self.p(bass(c.0, 1.7, 0.26), 0.); }
            // Three, five, seven: what was owed.
            if s % 4 == 0 && bar - 16 < 6 && (s / 4) < [3, 0, 4, 1, 4, 3][(bar - 16) as usize] { self.p(bell(74, 0.12), 0.4); }
            if s % 8 == 0 { self.p(taiko(84., 0.3), 0.); }
            return;
        }
        if s % 4 == 0 { self.p(grind(38 + into_chord(0, c), 0.11), 0.2); }
        if s % 2 == 0 { let n = 26 + into_chord([0, 0, 1, 0, 7, 0, 5, 3][(s / 2) as usize], c); self.p(stab(n + 12, if s % 8 == 0 { 0.34 } else { 0.22 }), -0.1); if s % 8 == 0 { self.p(bass(n, 0.3, 0.24), 0.); } }
        match s { 0 => self.p(taiko(92., 0.5), 0.), 3 | 6 | 11 => self.p(taiko(108., 0.27), 0.2), 8 => { self.p(taiko(86., 0.45), 0.); self.p(slap(0.32), 0.); } 14 => self.p(taiko(150., 0.22), -0.3), _ => {} }
        if s % 4 == 2 || big { self.soft(tick(0.05), 0.45); }
        if big { self.soft(chip(c.1[[0, 1, 2, 3][(s % 4) as usize]] + 12, 0.04), if s % 2 == 0 { -0.5 } else { 0.5 }); }
        if s == 0 { for (i, n) in c.1[1..].iter().enumerate() { self.p(choir(*n, 1.5, 0.07, 0.8), i as f32 * 0.6 - 0.6); } }
        if bar >= 8 || big {
            let b = bar % 8;
            if let Some((n, len)) = at(TOLL_A, b * 16 + s, 4.) { let len = len * self.step(); self.p(horn(n - 12, len, 0.22), 0.15); self.p(horn(n - 24, len, 0.15), -0.25); if big { self.p(viol(n, len, 0.08), 0.4); } }
        } else if s == 0 && bar % 2 == 1 || s == 10 && bar % 4 == 3 { for n in [c.1[0], c.1[1], c.1[2]] { self.p(horn(n, 0.45, 0.13), 0.2); } }
    }

    // --- Out ---
    fn won(&mut self) {
        // The whole first strain in the major, quick and full; then again slowly, for as long as anyone cares to sit there.
        let quick = self.pos < 128;
        let (beat, bar_len) = if quick { (4, 16) } else { (6, 24) };
        let p = if quick { self.pos } else { (self.pos - 128) % (24 * 8) };
        let (b, s) = (p / bar_len, p % bar_len);
        let c = if b == 6 && s >= bar_len / 2 { A7 } else { TOLL_A_CHORDS[b as usize] };
        self.now = c.1;
        let c = Chord(c.0, c.1.map(major));
        let bar_s = bar_len as f32 * STEP;
        if s == 0 { self.chord(c, bar_s, if quick { 0.05 } else { 0.042 }, 1300.); self.p(bass(major(c.0), bar_s * 0.8, 0.24), 0.); if quick { self.p(taiko(98., 0.35), 0.); } if b == 0 { self.p(bell(62, 0.16), 0.3); } }
        if s % (beat / 2) == 0 { let i = (s / (beat / 2)) as usize; self.hand(harp(c.1[[0, 1, 2, 3, 2, 3, 1, 2][i]] + if i == 4 { 12 } else { 0 }, 0.14), i as f32 * 0.14 - 0.5); }
        if quick && (s == 8 || s == 14) { self.p(taiko(120., 0.18), 0.2); }
        if let Some((n, len)) = at(TOLL_A, p, beat as f32) {
            let (n, len) = (major(n), len * STEP);
            if quick { self.p(horn(n - 12, len, 0.17), -0.1); self.p(pipe(n, len, 0.15), 0.15); self.soft(chip(n, 0.045), 0.4); self.soft(celesta(n + 12, 0.05), 0.3); } else { self.p(pipe(n, len, 0.2), 0.1); }
        }
    }

    fn lost(&mut self) {
        // The call, once, sinking past where it should have stopped. After that a bell, when it remembers to.
        const FALL: Line = &[(62, 1.), (69, 2.), (67, 0.5), (65, 0.5), (65, 1.5), (64, 0.5), (62, 2.), (62, 1.), (63, 2.), (60, 1.), (62, 4.)];
        let p = self.pos;
        if p % 64 == 0 { let c = [DM, BB, EB, D5][(p / 64 % 4) as usize]; self.chord(c, 8., if p < 256 { 0.05 } else { 0.032 }, 480.); self.p(bass(c.0, 6., 0.2), 0.); }
        if let Some((n, len)) = at(FALL, p, 8.) { self.p(viol(n, len * STEP, 0.15), 0.1); self.p(harp(n - 12, 0.16), -0.2); }
        if p > 160 && p % 96 == 0 { let side = 0.4 * self.dice.bi(); self.p(bell(50, 0.13), side); }
        if p > 256 && p % 128 < 32 && let Some((n, _)) = at(CALL, p % 128, 8.) { self.hand(harp(n - 12, 0.1), 0.2); }
    }
}

/// The call as eighths: D D A D G D F, and E flat, which has no business there.
const OSTINATO: [u8; 8] = [0, 0, 7, 0, 5, 0, 3, 1];
/// Moves a D-based figure on to another chord: its root follows the bass, and the odd notes become the chord's own.
fn into_chord(n: u8, c: Chord) -> u8 {
    let root = (c.0 + 10) % 12;
    if root == 0 { return n; }
    root + match n { 0 => 0, 7 => 7, 5 | 3 => 12, _ => 7 }
}
