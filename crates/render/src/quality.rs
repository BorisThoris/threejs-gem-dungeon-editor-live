//! How finely the scene is drawn, and who says so: the player, or else the time between frames.
//!
//! Gaps go in and a step comes out. Nothing here knows of a card or a clock, so the tests play it whole sessions. A gap says
//! that a frame was late and never why, so the answer is tried out: a step down that buys nothing was not the card's to give,
//! and is taken back.

/// One way of drawing the scene. The interface is never drawn coarser, and nothing that warns is ever left out.
pub struct Step { /// Pixels of the picture to one of the scene's, and of those to one of the light's, each way.
    pub div: (u32, u32), /// Rays to a flame, for the soft edge of a shadow.
    pub rays: f32, /// Grains that all trees and bushes in sight may come to, those hard by aside.
    pub wood: u32, /// The nearest crowns, and no more of them, throw a shade.
    pub crowns: usize, /// Lights of what is small and shines by night: how they are shared out is in `flies.rs`.
    pub small: usize }
const WEB: bool = cfg!(target_arch = "wasm32");
/// From the best to the cheapest: as many as the player can choose from.
pub const STEPS: [Step; gem_ui::QUALITY.len() - 1] = [
    Step { div: (1, 1), rays: if WEB { 2. } else { 4. }, wood: if WEB { 60_000 } else { 220_000 }, crowns: 16, small: 12 },
    // Light is by far the dearest: every flame walks the floor plan again from each pixel it can reach.
    Step { div: (1, 2), rays: 2., wood: if WEB { 30_000 } else { 220_000 }, crowns: 16, small: 12 },
    Step { div: (2, 1), rays: 2., wood: if WEB { 30_000 } else { 90_000 }, crowns: 4, small: 2 },
];

/// Seconds of play that are judged together, and the fewest frames.
const WINDOW: (f32, usize) = (2., 12);
/// How long after any change until frames count again.
const SETTLE: f32 = 0.5;
/// This long or longer and it was no slow frame, but something that was loaded: unless about this many come together, for then
/// it is how this card draws. From the last on nobody was looking: a page out of sight gets a frame a second, or none.
const HITCH: f32 = 0.2;
const MANY: u32 = 8;
const AWAY: f32 = 0.9;
/// This many times the screen's own beat, on the average, is late; this many is on time.
const LATE: f32 = 1.2;
const FINE: f32 = 1.08;
/// More of a frame than this in the program itself, and it is the processor that is slow.
const BUSY: f32 = 0.6;
/// Seconds on time before a finer step is tried, and before a coarser one is tried again that bought nothing. Both double
/// every time it was in vain, up to the last.
const PATIENCE: (f32, f32) = (30., 480.);
/// A finer step that goes wrong within this many seconds should not have been taken.
const PROOF: f32 = 60.;

/// Chooses the step while the player leaves it to us.
pub struct Pace {
    step: usize, last: usize, /// Gap and work of each frame of this window.
    seen: Vec<(f32, f32)>, secs: f32, rest: f32, /// Long gaps of late: one more for each, two fewer for each that was not.
    long: u32, /// The shortest gap that is usual here, which is the screen's: no card can beat it. And that of the last window.
    beat: f32, short: f32, /// Windows in a row that were late; seconds that were not.
    late: u32, good: f32, /// On the way down: from which step, and what the gaps were there.
    from: Option<(usize, f32)>, /// Until down may be tried again, and how long that is to be the next time.
    wait: f32, longer: f32, /// Since the last step up, and how much good it takes to go up.
    risen: Option<f32>, patience: f32,
}

impl Pace {
    /// Between step 0, the best, and `last`.
    pub fn new(last: usize) -> Pace { Pace { step: 0, last, seen: Vec::with_capacity(256), secs: 0., rest: 3., long: 0, beat: 1. / 30., short: 1., late: 0, good: 0., from: None, wait: 0., longer: PATIENCE.0, risen: None, patience: PATIENCE.0 } }

    /// What comes now is not play as usual: a floor being made, one picture poured into another, another size.
    pub fn rest(&mut self) { self.seen.clear(); self.secs = 0.; self.rest = self.rest.max(SETTLE); }

    /// One frame: how long after the one before it, and how much of that the program itself worked, 0 where nobody knows.
    pub fn frame(&mut self, gap: f32, work: f32) -> usize {
        if !(gap > 0. && gap < AWAY) { self.long = 0; return self.step; }
        if gap < HITCH { self.long = self.long.saturating_sub(2); } else {
            self.long = (self.long + 1).min(MANY);
            if self.long < MANY { return self.step; }
        }
        if self.rest > 0. { self.rest -= gap; return self.step; }
        self.seen.push((gap, work));
        self.secs += gap;
        if self.secs >= WINDOW.0 && self.seen.len() >= WINDOW.1 { self.judge(); }
        self.step
    }

    fn go(&mut self, step: usize) { self.step = step; self.late = 0; self.good = 0.; self.rest = SETTLE; }

    fn judge(&mut self) {
        let (n, secs) = (self.seen.len(), std::mem::take(&mut self.secs));
        self.seen.sort_by(|a, b| a.1.total_cmp(&b.1));
        let work = self.seen[n / 2].1;
        self.seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Without the longest twentieth: a stumble is not a pace.
        let most = n - n.div_ceil(20);
        let pace = self.seen[..most].iter().map(|s| s.0).sum::<f32>() / most as f32;
        // Two windows have to agree on the beat, or one that jittered would set it.
        let short = self.seen[n / 5].0;
        self.beat = self.beat.min(short.max(self.short)).max(1. / 60.);
        self.short = short;
        self.seen.clear();

        self.wait -= secs;
        self.risen = self.risen.map(|t| t + secs).filter(|t| *t < PROOF);
        let slow = pace > self.beat * LATE;
        // Coarser pictures are no help to a slow processor, and finer ones no harm.
        let busy = slow && work > pace * BUSY;
        if !slow || busy {
            (self.late, self.from) = (0, None);
            if busy || pace <= self.beat * FINE { self.good += secs; }
            if self.step > 0 && self.good >= self.patience { self.go(self.step - 1); self.risen = Some(0.); }
            return;
        }
        (self.late, self.good) = (self.late + 1, 0.);
        if self.risen.take().is_some() {
            self.patience = (self.patience * 2.).min(PATIENCE.1);
            self.go(self.step + 1);
        } else if let Some((from, was)) = self.from {
            if self.step < self.last { self.go(self.step + 1); return; }
            self.from = None;
            if pace > was * 0.9 {
                self.wait = self.longer;
                self.longer = (self.longer * 2.).min(PATIENCE.1);
                self.go(from);
            }
        } else if self.late >= 2 && self.step < self.last && self.wait <= 0. {
            self.from = Some((self.step, pace));
            self.go(self.step + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LAST: usize = STEPS.len() - 1;

    /// A screen that shows a picture every `beat` ms, a card that takes `card` ms for one at each step, and a program that
    /// works `work` ms on it. As in a browser, the next picture is begun before this one is shown.
    struct Machine { beat: f32, card: [f32; STEPS.len()], work: f32, done: f32, shown: f32, seed: u32 }
    impl Machine {
        fn new(beat: f32, card: [f32; STEPS.len()], work: f32) -> Machine { Machine { beat, card, work, done: 0., shown: 0., seed: 9 } }
        /// The gap before the next picture, in seconds.
        fn gap(&mut self, step: usize) -> f32 {
            // No two frames cost the same: a tenth more or less.
            self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let k = 0.9 + 0.2 * (self.seed >> 8) as f32 / 16_777_216.;
            self.done = self.done.max(self.shown - self.beat) + self.card[step].max(self.work) * k;
            let shown = ((self.done / self.beat).ceil() * self.beat).max(self.shown + self.beat);
            let gap = shown - self.shown;
            // Kept small, or 32 bits lose the milliseconds.
            (self.done, self.shown) = (self.done - shown, 0.);
            gap / 1000.
        }
    }
    /// Plays for so many seconds: every step it went to, with when.
    fn play(p: &mut Pace, m: &mut Machine, secs: f32) -> Vec<(f32, usize)> {
        let (mut t, mut went, mut at) = (0., vec![], p.step);
        while t < secs {
            let gap = m.gap(at);
            t += gap;
            let to = p.frame(gap, m.work / 1000.);
            if to != at { at = to; went.push((t, to)); }
        }
        went
    }
    fn fresh() -> Pace { Pace::new(LAST) }

    #[test]
    fn a_strong_card_keeps_the_full_picture() {
        for (beat, card) in [(16.67, 4.), (16.67, 13.), (6.94, 3.), (6.94, 12.), (33.33, 25.), (20., 15.), (25., 14.), (22.2, 15.)] {
            assert_eq!(play(&mut fresh(), &mut Machine::new(beat, [card; 3], 3.), 900.), vec![], "{beat} ms a picture, {card} ms of work");
        }
    }
    #[test]
    fn a_weak_card_gets_what_it_can_draw_and_soon() {
        let went = play(&mut fresh(), &mut Machine::new(16.67, [30., 21.5, 14.], 6.), 25.);
        assert_eq!(went.iter().map(|w| w.1).collect::<Vec<_>>(), [1, 2]);
        assert!(went[1].0 < 15., "{went:?}");
        // One that is content with less stops there.
        assert_eq!(play(&mut fresh(), &mut Machine::new(16.67, [27., 15., 9.], 6.), 25.).iter().map(|w| w.1).collect::<Vec<_>>(), [1]);
    }
    /// It cannot know that the finer step will be too much again without trying, so it tries, and ever more seldom.
    #[test]
    fn it_does_not_flap() {
        let (mut p, mut m) = (fresh(), Machine::new(16.67, [30., 22., 14.], 6.));
        play(&mut p, &mut m, 60.);
        let hour = play(&mut p, &mut m, 3600.);
        assert!(hour.len() <= 24, "{} changes in an hour: {hour:?}", hour.len());
        let coarse = hour.windows(2).filter(|w| w[0].1 == LAST).map(|w| w[1].0 - w[0].0).sum::<f32>() + 3600. - hour.last().map_or(0., |w| w.0);
        assert!(coarse > 3400., "it was at the step that suits it for {coarse} s of 3600");
        assert_eq!(p.step, LAST);
    }
    /// What is slow is the processor: with that known, nothing happens; without, it is tried once in a long while and undone.
    #[test]
    fn a_slow_processor_is_left_the_full_picture() {
        assert_eq!(play(&mut fresh(), &mut Machine::new(16.67, [5.; 3], 26.), 900.), vec![]);
        let (mut p, mut m, mut t, mut low) = (fresh(), Machine::new(16.67, [26.; 3], 26.), 0., 0.);
        while t < 3600. { let gap = m.gap(p.step); t += gap; if p.frame(gap, 0.) > 0 { low += gap; } }
        assert!(p.step == 0 && low < 120., "{low} s of an hour at less than the full picture, for nothing");
    }
    #[test]
    fn hitches_and_hidden_pages_are_not_slowness() {
        let (mut p, mut m) = (fresh(), Machine::new(16.67, [8.; 3], 4.));
        for i in 0..60 * 600 {
            // A figure is made, a floor is laid, a few long ones come together, somebody looks at another page for a while.
            let gap = match i { _ if i % 97 == 0 => 0.09, _ if i % 1300 == 0 => 0.7, 5000..5007 => 0.3, 9000..9200 => 1., _ => m.gap(p.step) };
            assert_eq!(p.frame(gap, 0.004), 0, "at frame {i}");
        }
        for bad in [f32::NAN, f32::INFINITY, 0., -1.] { assert_eq!(p.frame(bad, 0.), 0); }
    }
    /// Whose every frame takes longer than a hitch needs the steps most of all, whether all are that long or nearly all.
    #[test]
    fn the_slowest_card_of_all_is_helped() {
        for full in [205., 230., 330., 600.] {
            let went = play(&mut fresh(), &mut Machine::new(16.67, [full, full * 0.58, full * 0.41], 9.), 60.);
            assert_eq!(went.iter().map(|w| w.1).collect::<Vec<_>>(), [1, 2], "{full} ms a picture");
            assert!(went[0].0 < 30., "{full} ms a picture: {went:?}");
        }
        let (mut p, mut t) = (fresh(), 0.);
        for i in 0.. { let gap = if i % 5 == 0 { 0.15 } else { 0.26 }; t += gap; if p.frame(gap, 0.009) > 0 { break; } assert!(t < 30.); }
        // The same card behind another page is not judged, and is where it was when somebody looks again.
        let (mut p, mut m) = (fresh(), Machine::new(16.67, [8.; 3], 4.));
        play(&mut p, &mut m, 20.);
        for _ in 0..600 { assert_eq!(p.frame(1., 0.009), 0); }
        assert!(play(&mut p, &mut m, 60.).is_empty());
    }
    /// Where the light part of a floor has gone by, the full picture comes back and stays.
    #[test]
    fn it_goes_back_up_when_there_is_room() {
        let mut p = fresh();
        play(&mut p, &mut Machine::new(16.67, [30., 22., 14.], 6.), 30.);
        assert_eq!(p.step, LAST);
        let went = play(&mut p, &mut Machine::new(16.67, [9., 6., 4.], 6.), 300.);
        assert_eq!(went.iter().map(|w| w.1).collect::<Vec<_>>(), [1, 0]);
    }
    /// The player chooses a step and later leaves it to us again: what was found out is still known, and nothing is judged by
    /// the frames in between.
    #[test]
    fn resting_judges_nothing() {
        let (mut p, mut m) = (fresh(), Machine::new(16.67, [30., 22., 14.], 6.));
        play(&mut p, &mut m, 30.);
        for _ in 0..5000 { p.rest(); assert_eq!(p.frame(0.05, 0.006), LAST); }
        assert!(play(&mut p, &mut m, 8.).is_empty());
    }
}
