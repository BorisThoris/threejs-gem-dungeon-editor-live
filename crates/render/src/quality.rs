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
/// At the start they are shorter, for so many seconds of judging: the title should be over sooner than the search for its step.
const EARLY: (f32, f32) = (1., 12.);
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
/// The most of its patience that is kept for the next time: a finer step is then tried once in the first few minutes.
const KEPT: f32 = 120.;

/// Seconds of things being made for which no frame is blamed. After that it is how it goes here, and is judged like the rest.
const EXCUSED: f32 = 10.;

/// Chooses the step while the player leaves it to us.
pub struct Pace {
    step: usize, last: usize, /// Gap and work of each frame of this window.
    seen: Vec<(f32, f32)>, secs: f32, rest: f32, /// Long gaps of late: one more for each, two fewer for each that was not.
    long: u32, /// The shortest gap that is usual here, which is the screen's: no card can beat it. And that of the last window.
    beat: f32, short: f32, /// The pace of the last window, where that was the card's.
    before: f32, /// Windows in a row that were late; seconds that were not.
    late: u32, good: f32, /// On the way down: from which step, and what the gaps were there.
    from: Option<(usize, f32)>, /// Until down may be tried again, and how long that is to be the next time.
    wait: f32, longer: f32, /// Since the last step up, and how much good it takes to go up.
    risen: Option<f32>, patience: f32, /// Seconds left of the short windows.
    early: f32, /// Something is being made now, and the seconds left in which that excuses a late frame.
    loading: bool, excused: f32,
}

impl Pace {
    /// Between step 0, the best, and `last`.
    pub fn new(last: usize) -> Pace { Pace { step: 0, last, seen: Vec::with_capacity(256), secs: 0., rest: SETTLE, long: 0, beat: 1. / 30., short: 1., before: 0., late: 0, good: 0., from: None, wait: 0., longer: PATIENCE.0, risen: None, patience: PATIENCE.0, early: EARLY.1, loading: false, excused: EXCUSED } }

    /// What comes now is not play as usual: a floor being made, one picture poured into another, another size.
    pub fn rest(&mut self) { self.seen.clear(); self.secs = 0.; self.rest = self.rest.max(SETTLE); }

    /// Whether programs are still being made, or figures by helpers, which costs a fast machine frames too. Until that is over only
    /// the screen's beat is learnt, and nothing is judged; but no longer than `EXCUSED`, or a slow one would wait for its step.
    pub fn loading(&mut self, yes: bool) {
        let yes = yes && self.excused > 0.;
        if self.loading && !yes { self.rest(); }
        self.loading = yes;
    }

    /// What is worth keeping for the next time: the step, and how long to be content with it. Nothing while either is on trial.
    pub fn found(&self) -> Option<(usize, f32)> { (self.from.is_none() && self.risen.is_none()).then_some((self.step, self.patience.min(KEPT))) }
    pub fn step(&self) -> usize { self.step }
    /// Begins where it stopped the last time.
    pub fn recall(&mut self, (step, patience): (usize, f32)) {
        self.step = step.min(self.last);
        self.patience = if patience >= PATIENCE.0 { patience.min(KEPT) } else { PATIENCE.0 };
    }

    /// One frame: how long after the one before it, and how much of that the program itself worked, 0 where nobody knows.
    pub fn frame(&mut self, gap: f32, work: f32) -> usize {
        if !(gap > 0. && gap < AWAY) { self.long = 0; return self.step; }
        if self.loading { self.excused -= gap; }
        if gap < HITCH { self.long = self.long.saturating_sub(2); } else {
            self.long = (self.long + 1).min(MANY);
            if self.long < MANY { return self.step; }
        }
        if self.rest > 0. { self.rest -= gap; return self.step; }
        self.seen.push((gap, work));
        self.secs += gap;
        if self.secs >= if self.early > 0. { EARLY.0 } else { WINDOW.0 } && self.seen.len() >= WINDOW.1 { self.judge(); }
        self.step
    }

    fn go(&mut self, step: usize) { self.step = step; self.late = 0; self.before = 0.; self.good = 0.; self.rest = SETTLE; }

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
        let known = self.beat;
        self.beat = self.beat.min(short.max(self.short)).max(1. / 60.);
        self.short = short;
        self.seen.clear();
        if self.loading { return; }
        // Only now is it known what the screen can do: the window before was late by that as well.
        if self.beat < known && self.before > self.beat * LATE { self.late = 1; }

        self.early -= secs;
        self.wait -= secs;
        self.risen = self.risen.map(|t| t + secs).filter(|t| *t < PROOF);
        let slow = pace > self.beat * LATE;
        // Coarser pictures are no help to a slow processor, and finer ones no harm.
        let busy = slow && work > pace * BUSY;
        self.before = if work > pace * BUSY { 0. } else { pace };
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

    /// Seven seconds of figures and programs being made, half the frames late and some of them long, on a card that is fast enough.
    #[test]
    fn a_slow_start_is_not_a_slow_card() {
        for last in [2., 7.] {
            let (mut p, mut m, mut t, mut i) = (fresh(), Machine::new(16.67, [8.; 3], 4.), 0., 0);
            while t < last {
                i += 1;
                let gap = match i % 6 { 0 => 0.12, 1 | 3 => 0.05, _ => m.gap(p.step) };
                t += gap;
                p.loading(true);
                assert_eq!(p.frame(gap, 0.004), 0, "after {t} s");
            }
            p.loading(false);
            assert_eq!(play(&mut p, &mut m, 600.), vec![]);
            assert_eq!(p.found(), Some((0, PATIENCE.0)));
        }
    }
    /// The tablet's own figures: 28 frames a second at full, a second and a half until everything is made.
    #[test]
    fn a_slow_card_comes_down_within_the_title() {
        let (mut p, mut m) = (fresh(), Machine::new(16.67, [29., 21.5, 12.], 7.));
        p.loading(true);
        assert_eq!(play(&mut p, &mut m, 1.5), vec![]);
        p.loading(false);
        let went = play(&mut p, &mut m, 30.);
        assert_eq!(went.iter().map(|w| w.1).collect::<Vec<_>>(), [1, 2]);
        assert!(went[1].0 < 4.5, "{went:?}");
    }
    /// The title stands still twice, half a second after it came to rest and again a second and a half later, while a program is made
    /// for the land. Whatever that takes, it is nobody's slowness, and nobody waits longer for a step because of it.
    #[test]
    fn a_title_that_holds_its_breath_twice_steps_as_soon() {
        for held in [0.35, 0.7, 1., 1.6] { for first in [0.1, 0.5, 0.9, 1.3] {
            let first_step = |card: [f32; 3], holds: &[f32], loading: bool| {
                let (mut p, mut m, mut t, mut k) = (fresh(), Machine::new(16.67, card, 7.), 0., 0);
                while t < 20. {
                    // The time it holds its breath is not counted.
                    if holds.get(k).is_some_and(|h| t >= *h) { k += 1; p.loading(loading); assert_eq!(p.frame(held, 0.007), 0); p.loading(false); }
                    let gap = m.gap(0);
                    t += gap;
                    if p.frame(gap, 0.007) != 0 { return Some(t); }
                }
                None
            };
            let (slow, holds) = ([29., 21.5, 12.], [first, first + 1.5]);
            let (without, with) = (first_step(slow, &[], false).unwrap(), first_step(slow, &holds, false).unwrap());
            assert!(with <= without + 0.001, "held {held} s from {first} s: {with} instead of {without}");
            assert_eq!(first_step([8.; 3], &holds, false), None, "a fast card has nothing to do with it");
            // To call it loading is what cost the time: it throws away what had been seen.
            if first >= 0.9 { assert!(first_step(slow, &holds, true).unwrap() > without + 0.4); }
        } }
    }
    /// Whenever it ends within the time that is excused, and wherever in a window: no verdict rests on a frame from before that.
    #[test]
    fn nothing_is_judged_by_a_frame_in_which_something_was_made() {
        for end in 0..60 {
            let last = 6. + end as f32 * 0.05;
            // A fast card, and every frame late for as long as something is made.
            let (mut p, mut t) = (fresh(), 0.);
            for i in 0.. { if t >= last { break; } let gap = [0.017, 0.05, 0.034, 0.12][i % 4]; t += gap; p.loading(true); assert_eq!(p.frame(gap, 0.004), 0, "after {t} s"); }
            p.loading(false);
            assert!(p.seen.is_empty() && p.late == 0 && p.before == 0., "something is left of it");
            assert_eq!(play(&mut p, &mut Machine::new(16.67, [8.; 3], 4.), 60.), vec![], "made until {last} s");
            // A slow one is still helped, as soon as it can be told.
            let (mut p, mut m, mut t) = (fresh(), Machine::new(16.67, [29., 21.5, 12.], 7.), 0.);
            while t < last { let gap = m.gap(0); t += gap; p.loading(true); assert_eq!(p.frame(gap, 0.007), 0); }
            p.loading(false);
            let went = play(&mut p, &mut m, 10.);
            assert!(went.len() == 2 && went[1].0 < 4.5, "made until {last} s: {went:?}");
        }
    }
    /// Something is made for ever, or says so: a slow card gets its step all the same, and a fast one keeps the full picture.
    #[test]
    fn waiting_has_an_end() {
        let making = |mut m: Machine| {
            let (mut p, mut t, mut went) = (fresh(), 0., vec![]);
            while t < 120. {
                p.loading(true);
                let (at, gap) = (p.step, m.gap(p.step));
                t += gap;
                if p.frame(gap, m.work / 1000.) != at { went.push((t, p.step)); }
            }
            (p, went)
        };
        let (p, went) = making(Machine::new(16.67, [29., 21.5, 12.], 7.));
        assert_eq!(went.first().map(|w| w.1), Some(1));
        assert!(went[0].0 > EXCUSED && went[1].0 < EXCUSED + 5. && p.step == LAST, "{went:?}");
        assert_eq!(making(Machine::new(16.67, [8.; 3], 4.)).1, vec![]);
    }
    /// Where nobody helps, the page makes the figures itself for a minute and more, and a card that could just draw the full picture
    /// cannot meanwhile. Afterwards it goes up again, and what is written down goes with it.
    #[test]
    fn a_step_from_while_figures_were_made_does_not_stay() {
        let (mut p, mut kept) = (fresh(), None);
        let mut minute = |p: &mut Pace, card, secs: f32| { let (mut m, mut t) = (Machine::new(16.67, card, 6.), 0.); while t < secs { let gap = m.gap(p.step); t += gap; p.frame(gap, 0.006); if let Some(f) = p.found() { kept = Some(f); } } kept };
        assert_eq!(minute(&mut p, [27., 22., 12.], 75.).map(|f| f.0), Some(LAST), "the test is of a step that was written down");
        let after = minute(&mut p, [14., 10., 7.], 400.);
        assert_eq!((p.step, after.map(|f| f.0)), (0, Some(0)));
    }
    /// How long somebody has to play on a day that is good again until the full picture is there, and is written down.
    #[test]
    fn the_way_back_is_minutes() {
        for (patience, there, written) in [(30., 65., 130.), (KEPT, 250., 315.)] {
            let (mut p, mut m, mut t, mut up) = (fresh(), Machine::new(16.67, [9., 6., 4.], 5.), 0., None);
            p.recall((LAST, patience));
            while p.found().map(|f| f.0) != Some(0) { let gap = m.gap(p.step); t += gap; if p.frame(gap, 0.005) == 0 { up.get_or_insert(t); } assert!(t < 900.); }
            assert!(up.unwrap() < there && t < written, "patience {patience}: there after {up:?} s, written down after {t}");
        }
    }
    /// One bad day: something else kept the card busy, and the coarsest step was written down. The next day it goes up in the same
    /// session, and what is written down then is the full picture.
    #[test]
    fn one_bad_day_is_forgotten() {
        let mut p = fresh();
        play(&mut p, &mut Machine::new(16.67, [30., 22., 14.], 6.), 1800.);
        let kept = p.found().unwrap_or((LAST, KEPT));
        assert_eq!(kept, (LAST, KEPT), "the worst there is to forget");
        let (mut p, mut m) = (fresh(), Machine::new(16.67, [9., 6., 4.], 5.));
        p.recall(kept);
        let went = play(&mut p, &mut m, 330.);
        assert_eq!(went.iter().map(|w| w.1).collect::<Vec<_>>(), [1, 0]);
        assert!(went[1].0 < 250., "{went:?}");
        assert_eq!(p.found().map(|f| f.0), Some(0));
        // And it stays there.
        assert_eq!(play(&mut p, &mut m, 1800.), vec![]);
    }
    #[test]
    fn it_begins_where_it_stopped() {
        let (mut p, mut m) = (fresh(), Machine::new(16.67, [30., 22., 14.], 6.));
        assert_eq!(p.found(), Some((0, PATIENCE.0)));
        play(&mut p, &mut m, 20.);
        let mut kept = p.found().expect("settled");
        assert_eq!(kept.0, LAST);
        // Ten evenings of ten minutes: from the first frame at the step that suits it, and few tries at more.
        for evening in 0..10 {
            let mut p = fresh();
            p.recall(kept);
            let went = play(&mut p, &mut m, 600.);
            assert!(went.len() <= 8 && went.first().is_none_or(|w| w.0 > 25.), "evening {evening}: {went:?}");
            assert_eq!(p.step, LAST);
            kept = p.found().unwrap_or(kept);
        }
        assert_eq!(kept, (LAST, KEPT));
        // What was on trial when the program ended is not kept.
        let mut p = fresh();
        p.recall((LAST, 30.));
        while p.step == LAST { p.frame(1. / 60., 0.004); }
        assert_eq!(p.found(), None);
    }
    /// It was slow once, because something else ran beside it: the next time there is room, and it is found and kept.
    #[test]
    fn a_kept_step_goes_up_again() {
        for patience in [30., KEPT] {
            let (mut p, mut m) = (fresh(), Machine::new(16.67, [9., 6., 4.], 5.));
            p.recall((LAST, patience));
            assert_eq!(play(&mut p, &mut m, 600.).iter().map(|w| w.1).collect::<Vec<_>>(), [1, 0]);
            assert_eq!(p.found().map(|f| f.0), Some(0));
        }
        // Whatever was written there.
        for odd in [f32::NAN, f32::INFINITY, -5., 0., 1e9] { let mut p = fresh(); p.recall((99, odd)); assert!(p.step == LAST && (PATIENCE.0..=KEPT).contains(&p.patience)); }
    }
}
