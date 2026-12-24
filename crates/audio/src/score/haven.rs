//! What is played where one is safe: slower and lower than anything else, in the chords of the floor it is on, so that going in
//! and coming out do not jar. A chord that is held, one low note under it, and the Toll plucked a note at a time, as somebody
//! plays who has nowhere to be. When it is about to be over the plucked voice stops first, then the low one.

use super::*;

/// Steps in a bar: six seconds.
const BAR: i32 = 48;
/// The first of the tune, and what answers it, two bars each.
const HUMS: [Line; 2] = [&[(62, 3.), (69, 5.), (67, 3.), (65, 5.)], &[(65, 4.), (64, 4.), (62, 8.)]];

impl Score {
    /// `voices`: how many of them play, 1 to 3, and a fourth where somebody has made it a home.
    pub(super) fn haven(&mut self, voices: u8, d: usize) {
        let (bar, s) = (self.pos / BAR, self.pos % BAR);
        self.pos += 1;
        // Two bars of tune, one of rest, two of answer, and three in which only the chord goes on.
        let (turn, b) = (bar / 8, bar % 8);
        let c = ROADS[d][turn as usize % 3][(b / 2) as usize];
        self.now = c.1;
        if s == 0 {
            self.chord(c, 5.6, 0.065, 480.);
            if voices > 1 && b % 2 == 0 { self.p(bass(c.0, 3.2, 0.2), 0.); }
        }
        let line = match b { 0 | 1 => Some((0, b)), 3 | 4 => Some((1, b - 3)), _ => None };
        let Some((n, len)) = line.and_then(|(k, b)| at(HUMS[k], b * BAR + s, 6.)) else { return };
        let n = into(d, n);
        if voices > 2 { self.hand(harp(n, 0.17), -0.2); }
        if voices > 3 && turn % 2 == 1 { self.p(pipe(n, len * STEP * 0.8, 0.065), 0.3); }
    }
}
