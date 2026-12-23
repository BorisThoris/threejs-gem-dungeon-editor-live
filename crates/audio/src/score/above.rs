//! What is played under an open sky: very little. A few notes, a chord that is hardly there, and then nothing for longer than
//! the notes were. By day it is in the major that the way out alive is in; at night the same notes stand further apart; in
//! the rain a harp drips. The Toll is heard now and then, turned to the sunny side, as if somebody hummed it.

use super::*;

/// The hours have their own chords, six to a round.
const DAY: [Chord; 6] = [DMAJ, G, DMAJ, C, G, ASUS];
const EVE: [Chord; 6] = [G, DMAJ, BB, F, C, DMAJ];
const NIGHT: [Chord; 6] = [DM9, BB, DMF, GM9, F, DM9];
const WETLY: [Chord; 6] = [DM9, G, DM9, F, C, GM9];
/// Steps in a bar: six seconds.
const BAR: i32 = 48;
/// Where in a bar a phrase puts its notes.
const TURNS: [&[i32]; 5] = [&[0, 9, 12, 24], &[6, 12, 18], &[0, 6, 18, 24, 36], &[12, 24], &[3, 12, 15, 27]];

impl Score {
    /// `hour`: 0 day, 1 morning or evening, 2 night, 3 rain.
    pub(super) fn above(&mut self, hour: u8) {
        let (bar, s) = (self.pos / BAR, self.pos % BAR);
        // Four bars of something, then five of the wind; a round of six chords all the same.
        let (turn, b) = (bar / 9, bar % 9);
        self.pos += 1;
        if b >= 4 { return; }
        let c = [DAY, EVE, NIGHT, WETLY][hour.min(3) as usize][((turn * 4 + b) % 6) as usize];
        self.now = c.1;
        let night = hour == 2;
        if s == 0 {
            self.chord(c, 5.2, if night { 0.02 } else { 0.024 }, if night { 420. } else { 760. });
            if b % 2 == 0 { self.p(bass(c.0, 2.6, 0.1), 0.); }
            if b == 0 { self.line[0] = self.dice.below(TURNS.len()) as u8; if night { self.p(bell(74, 0.05), 0.4); } }
        }
        // Every third time somebody remembers the tune.
        if turn % 3 == 2 && b < 2 {
            if let Some((n, len)) = at(CALL, self.pos - 1 - (turn * 9) * BAR, 9.) { let n = if night { n } else { major(n) }; self.p(pipe(n, len * STEP, 0.07), 0.15); }
            return;
        }
        if hour == 3 {
            if s % 6 == 0 && self.dice.chance(0.4) { let (n, side) = (c.1[self.dice.below(4)] + 12, 0.7 * self.dice.bi()); self.hand(harp(n, 0.07), side); }
            return;
        }
        // A phrase, and in the bar after next its answer: the same turn, begun one step of the chord away.
        let cell = TURNS[self.line[0] as usize % TURNS.len()];
        if let Some(i) = cell.iter().position(|k| *k == s) && b != 1 {
            if night && i % 2 == 1 { return; }
            let step = [2usize, 3, 1, 2, 0][i % 5] + (b == 2) as usize;
            let n = c.1[step % 4] + if step >= 4 { 24 } else { 12 };
            if night { self.hand(celesta(n, 0.075), 0.3); } else { self.hand(lute(n, 0.1), -0.25); if i == 0 { self.soft(pipe(n, 1.4, 0.035), 0.3); } }
        }
    }
}
