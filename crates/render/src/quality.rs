//! How finely the scene is drawn, and who says so: the player, or else the time between frames.
//!
//! Gaps go in and a step comes out. Nothing here knows of a card or a clock, so the tests play it whole sessions. A gap says
//! that a frame was late and never why, so the answer is tried out: a step down that buys nothing was not the card's to give,
//! and is taken back.

/// How the scene is drawn. The interface is never drawn coarser, and nothing that warns is ever left out.
pub struct Step { /// The game's pixels to one of the scene's where that is as coarse as the art, and of those to one of the light's, each way.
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

/// How the scene is drawn just now: pixels of the window to one of its own, each way, and which of `STEPS`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Way { pub dot: u32, pub step: usize }
/// The sizes that follow. `pixel`: pixels of the window to one of the picture's, which holds the interface and so must fit into its
/// pixels as well as into the scene's. `div`: pixels of the picture to one of the scene's, and of those to one of the light's.
/// `game`: the window in the game's own pixels, which bloom goes by. `air`: pixels of the scene to one of the air's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sizes { pub pixel: u32, pub picture: (u32, u32), pub grid: (u32, u32), pub div: (u32, u32), pub game: (u32, u32), pub air: u32 }
impl Way {
    /// In a window of that size with `scale` of its pixels to one of the game's. Light, bloom and air cost what they cost at the game's own
    /// size, however fine the scene is.
    pub fn sizes(self, (w, h): (u32, u32), scale: u32) -> Sizes {
        let (dot, div) = (self.dot, STEPS[self.step].div);
        let gcd = |mut a: u32, mut b: u32| { while b > 0 { (a, b) = (b, a % b); } a };
        let over = |k: u32| (w.div_ceil(k).max(8), h.div_ceil(k).max(8));
        let of = |wide: u32| ((wide + dot / 2) / dot).max(1);
        let pixel = gcd(scale, dot);
        let (picture, k) = (over(pixel), dot / pixel);
        Sizes { pixel, picture, grid: (picture.0.div_ceil(k), picture.1.div_ceil(k)), div: (k, of(scale * div.0 * div.1)), game: over(scale), air: of(scale * div.0 * crate::air::COARSE) }
    }
}
/// Every way there is to choose from, the best first. `held`: on a screen in the hand, where nothing finer than the art is tried unless
/// it is asked for. `sharp` and `quality` are places in `gem_ui::SHARP` and `QUALITY`; both are left to us at 0.
pub fn ways(scale: u32, held: bool, sharp: u32, quality: u32) -> Vec<Way> {
    let dots: Vec<u32> = match sharp { 0 if held => vec![scale], 0 => (1..=3).filter(|d| *d < scale).chain([scale]).collect(), n if n <= 3 => vec![n.min(scale)], _ => vec![scale] };
    let steps = if quality == 0 { 0..STEPS.len() } else { let k = (quality as usize).min(STEPS.len()) - 1; k..k + 1 };
    let last = dots[dots.len() - 1];
    // A scene as coarse as the art gets coarser still with the last step. A finer one was asked for, and stays.
    let dot = |step: usize| if last == scale { scale * STEPS[step].div.0 } else { last };
    dots[..dots.len() - 1].iter().map(|d| Way { dot: *d, step: steps.start }).chain(steps.clone().map(|step| Way { dot: dot(step), step })).collect()
}
/// What is written down of one of them, whatever the window: how sharp it was, as in `gem_ui::SHARP`, and the step.
pub fn mark(ways: &[Way], at: usize, scale: u32) -> (u32, usize) { let w = ways[at]; (if at == 0 { 1 } else if w.dot >= scale { 4 } else { w.dot }, w.step) }
/// And which of these it is: the first that is no finer.
pub fn place(ways: &[Way], scale: u32, (sharp, step): (u32, usize)) -> usize {
    let dot = if (1..=3).contains(&sharp) { sharp.min(scale) } else { scale };
    ways.iter().position(|w| w.dot >= dot && w.step >= step).unwrap_or(ways.len() - 1)
}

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

/// What is aimed at, at the most, by places in `gem_ui::PREFER`: a screen faster than that is no reason to draw coarser.
const AIMS: [f32; gem_ui::PREFER.len()] = [1. / 90., 0., 1. / 60.];
/// So many pictures one after another tell a screen that is faster than sixty: one alone may only have come close behind a late one.
const RUN: usize = 16;
/// Less than this of the gaps before, and a step was worth it: whoever has a quarter of the pixels to fill and is no sooner done was not
/// kept by them.
const GAIN: f32 = 0.93;
/// A beat slower than this may be the card's and not the screen's, if nothing faster was ever seen.
const SLOW_BEAT: f32 = 0.024;
/// Less than this of a beat for the card, and whatever makes frames late, it is not that. A card with little to do also takes its time.
const IDLE: f32 = 0.7;
/// So many beats late, and with many steps to go one at a time would take too long.
const FAR_OFF: f32 = 2.4;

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
    from: Option<(usize, f32)>, gained: bool, /// On the way back up, because coarser was no quicker: the pace before.
    back: Option<f32>, /// Seconds late at this step, and how many until a finer one is looked at all the same.
    stuck: f32, bored: f32, /// Until down may be tried again, and how long that is to be the next time.
    wait: f32, longer: f32, /// Since the last step up, and how much good it takes to go up.
    risen: Option<f32>, patience: f32, /// Seconds left of the short windows.
    early: f32, /// Something is being made now, and the seconds left in which that excuses a late frame.
    loading: bool, excused: f32, /// Whether the screen's beat may still be only what this card can do, and the pace before that was looked into.
    doubt: bool, asked: Option<(usize, f32)>, /// Seconds until that may be looked into again, and how long the next time; whether the shell knows the beat, and there is nothing to look into.
    again: f32, pause: f32, known: bool, /// What the card itself took for some of the last pictures, in seconds, where it can tell.
    told: Vec<f32>, /// No screen is taken to be faster than this unless it was seen to be; what the best run of the last window came to.
    fast: f32, run: f32, /// Seconds a picture may take: see `AIMS`. And the least that the player allows, 0 for no such limit.
    aim: f32, cap: f32,
}

impl Pace {
    /// Between step 0, the best, and `last`.
    pub fn new(last: usize) -> Pace { Pace { step: 0, last, seen: Vec::with_capacity(256), secs: 0., rest: SETTLE, long: 0, beat: 1. / 30., short: 1., before: 0., late: 0, good: 0., from: None, gained: false, back: None, stuck: 0., bored: PATIENCE.0 * 2., wait: 0., longer: PATIENCE.0, risen: None, patience: PATIENCE.0, early: EARLY.1, loading: false, excused: EXCUSED, doubt: true, asked: None, again: 0., pause: PATIENCE.0, known: false, told: vec![], fast: 1. / 60., run: 0., aim: AIMS[0], cap: 0. } }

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
    pub fn found(&self) -> Option<(usize, f32)> { (self.from.is_none() && self.risen.is_none() && self.asked.is_none() && self.back.is_none()).then_some((self.step, self.patience.min(KEPT))) }
    pub fn step(&self) -> usize { self.step }
    /// Other steps to choose from, as many as `last` and one, and where among them it begins. What it knows of the screen it keeps.
    pub fn among(&mut self, last: usize, step: usize) {
        (self.last, self.step) = (last, step.min(last));
        (self.late, self.before, self.good, self.wait, self.from, self.risen, self.asked, self.back) = (0, 0., 0., 0., None, None, None, None);
        self.rest();
    }
    /// Begins where it stopped the last time.
    pub fn recall(&mut self, (step, patience): (usize, f32)) {
        self.step = step.min(self.last);
        self.patience = if patience >= PATIENCE.0 { patience.min(KEPT) } else { PATIENCE.0 };
    }

    /// What gives way first, by its place in `gem_ui::PREFER`; seconds between two pictures of the screen, where that is known, or else 0; and the
    /// same of the limit the player has set.
    pub fn aim(&mut self, prefer: u32, screen: f32, cap: f32) {
        self.aim = AIMS[(prefer as usize).min(AIMS.len() - 1)];
        self.cap = cap;
        if screen > 0. && screen != self.fast { (self.fast, self.beat, self.doubt, self.known) = (screen, screen, false, true); }
    }
    /// How long a picture may take before anything is done about it.
    fn goal(&self) -> f32 { self.beat.max(self.aim).max(self.cap) }

    /// The card took so long for one picture. The middle one of the last few counts, for now and then it is another program's turn.
    pub fn told(&mut self, card: f32) { if card > 0. { self.told.push(card); if self.told.len() > 5 { self.told.remove(0); } } }
    fn card(&self) -> Option<f32> { let mut t = self.told.clone(); t.sort_by(f32::total_cmp); (t.len() > 2).then(|| t[t.len() / 2]) }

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

    /// It bought nothing. Back to where it began, for a good while, or finer still if that is no slower.
    fn vain(&mut self, from: usize, was: f32) {
        self.from = None;
        self.wait = self.longer;
        self.longer = (self.longer * 2.).min(PATIENCE.1);
        if from > 0 { self.go(from - 1); self.back = Some(was); } else { self.go(from); }
    }
    fn go(&mut self, step: usize) { self.step = step; self.told.clear(); self.late = 0; self.before = 0.; self.good = 0.; self.stuck = 0.; self.rest = SETTLE; }

    fn judge(&mut self) {
        let (n, secs) = (self.seen.len(), std::mem::take(&mut self.secs));
        // The best run in it, as they came: what one gap is short of the beat the next has too much.
        let run = self.seen.windows(RUN).map(|r| r.iter().map(|s| s.0).sum::<f32>() / RUN as f32).fold(1., f32::min);
        let old = std::mem::replace(&mut self.run, run);
        if old > 0. && run.max(old) > 0.002 && run.max(old) < self.fast * 0.92 { self.fast = run.max(old); }
        self.seen.sort_by(|a, b| a.1.total_cmp(&b.1));
        let work = self.seen[n / 2].1;
        self.seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Without the longest twentieth: a stumble is not a pace.
        let most = n - n.div_ceil(20);
        let pace = self.seen[..most].iter().map(|s| s.0).sum::<f32>() / most as f32;
        let locked = { let k = (self.seen[n / 2].0 / self.beat).round() * self.beat; k > self.beat * 1.5 && self.seen[n / 10].0 > k * 0.9 && self.seen[n - 1 - n / 10].0 < k * 1.1 };
        // Two windows have to agree on the beat, or one that jittered would set it.
        let short = self.seen[n / 5].0;
        // A slow screen is as even as a fast one. Uneven gaps say that the machine is busy with something else, and nothing of the beat.
        let even = self.seen[n / 10].0 > self.beat * 0.9 && self.seen[n - 1 - n / 10].0 < self.beat * 1.1;
        let (known, second) = (self.beat, self.short < 1.);
        self.beat = self.beat.min(short.max(self.short)).max(self.fast);
        self.short = short;
        self.seen.clear();
        if self.loading { return; }
        // Only now is it known what the screen can do: the window before was late by that as well.
        let goal = self.goal();
        if self.beat < known && self.before > goal * LATE { self.late = 1; }

        self.early -= secs;
        self.wait -= secs;
        self.again -= secs;
        if !even && !self.known { self.doubt = true; }
        self.risen = self.risen.map(|t| t + secs).filter(|t| *t < PROOF);
        let slow = pace > goal * LATE;
        // Coarser pictures are no help to a slow processor, and finer ones no harm.
        let idle = self.card().is_some_and(|c| c < goal * IDLE);
        let busy = slow && (work > pace * BUSY || idle);
        self.before = if work > pace * BUSY || idle { 0. } else { pace };
        // A steady 30 a second is the screen's own beat, or a card that just misses every other of 60. One look at a coarser step tells.
        if let Some((from, was)) = self.asked.take() { if pace > was * 0.9 { self.go(from); } return; }
        if self.doubt && even && self.again <= 0. && second && !slow && !idle && self.beat > SLOW_BEAT && work <= pace * BUSY && self.step < self.last {
            self.doubt = false;
            self.again = self.pause;
            self.pause = (self.pause * 2.).min(PATIENCE.1);
            let from = self.step;
            self.go(from + if self.last > from + 2 { 2 } else { 1 });
            self.asked = Some((from, pace));
            return;
        }
        // What a coarser picture did not gain a finer one may not cost: up for as long as that is so.
        if let Some(was) = self.back.take() {
            if pace > was / GAIN { self.go(self.step + 1); } else if self.step > 0 { self.go(self.step - 1); self.back = Some(was); }
            return;
        }
        // On time by a hair, as before, is no more than chance: the step has to have been worth it.
        if !slow && let Some((from, was)) = self.from && !self.gained && pace >= was * GAIN { return self.vain(from, was); }
        if !slow || busy {
            (self.late, self.from, self.stuck) = (0, None, 0.);
            if busy || pace <= goal * FINE { self.good += secs; }
            if self.step > 0 && self.good >= self.patience { self.go(self.step - 1); self.risen = Some(0.); }
            return;
        }
        (self.late, self.good, self.stuck) = (self.late + 1, 0., self.stuck + secs);
        if self.risen.take().is_some() {
            self.patience = (self.patience * 2.).min(PATIENCE.1);
            self.go(self.step + 1);
        } else if let Some((from, was)) = self.from {
            // Nothing gained by the first step: it is not the card, and the rest of the way down would be for nothing. Only a page that waits for every
            // other beat, or every third, may hide what was gained.
            if self.step < self.last && (self.gained || locked || pace < was * GAIN) { self.gained = true; self.go(self.step + 1); return; }
            self.from = None;
            if pace > was * 0.9 { self.vain(from, was); }
        } else if self.step > 0 && self.stuck >= self.bored && self.card().is_none() {
            // Late for so long, and no card to say whose fault it is: perhaps chance brought it down here.
            self.bored = (self.bored * 2.).min(PATIENCE.1);
            self.go(self.step - 1);
            self.back = Some(pace);
        } else if self.late >= 2 && self.step < self.last && self.wait <= 0. {
            (self.from, self.gained) = (Some((self.step, pace)), false);
            self.go(self.step + if pace > goal * FAR_OFF && self.last > self.step + 2 { 2 } else { 1 });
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
        for (beat, card) in [(16.67, 4.), (16.67, 13.), (6.94, 3.), (6.94, 12.), (20., 15.), (22.2, 15.)] {
            assert_eq!(play(&mut fresh(), &mut Machine::new(beat, [card; 3], 3.), 900.), vec![], "{beat} ms a picture, {card} ms of work");
        }
        // A screen that slow might be a card that just misses every other picture: it is looked into, once.
        for (beat, card) in [(33.33, 25.), (25., 14.)] {
            let went = play(&mut fresh(), &mut Machine::new(beat, [card; 3], 3.), 900.);
            assert!(matches!(went[..], [(a, 1), (b, 0)] if a < 5. && b - a < 3.), "{beat} ms a picture: {went:?}");
        }
    }
    /// Steady at half the screen's pace, so that nothing ever tells of the faster one.
    #[test]
    fn a_card_that_just_misses_every_other_picture_is_found_out() {
        let went = play(&mut fresh(), &mut Machine::new(16.67, [30.1, 12., 8.], 3.), 60.);
        let (mut p, mut t, mut to) = (fresh(), 0., vec![]);
        // Without a queue: a picture that is late waits for the next beat.
        while t < 25. { let gap = [2., 1., 1.][p.step] / 60.; t += gap; let at = p.step; if p.frame(gap, 0.003) != at { to.push((t, p.step)); } }
        assert!(matches!(to[..], [(a, 1)] if a < 5.), "{to:?}, and with a queue {went:?}");
    }
    /// With many steps there are, a card that is far off does not go down them one by one.
    #[test]
    fn a_card_that_is_far_too_slow_is_there_in_seconds() {
        let mut p = Pace::new(5);
        let (mut t, mut went) = (0., vec![]);
        while t < 40. { let gap = [6., 5., 4., 3., 2., 1.][p.step] / 60.; t += gap; let at = p.step; p.frame(if went.is_empty() && t < 1. { 1. / 60. } else { gap }, 0.003); if p.step != at { went.push((t, p.step)); } }
        assert!(p.step == 5 && went.len() <= 4, "{went:?}");
    }
    #[test]
    fn the_scene_is_as_fine_as_the_window_and_the_interface_keeps_its_size() {
        for (w, h, scale) in [(1920, 1080, 3), (2560, 1440, 4), (3840, 2160, 6), (1366, 768, 2), (1923, 974, 3), (800, 600, 1), (1600, 2560, 5)] {
            for held in [false, true] { for sharp in 0..gem_ui::SHARP.len() as u32 { for quality in 0..gem_ui::QUALITY.len() as u32 {
                let ways = ways(scale, held, sharp, quality);
                let cost = |w: &Way| (w.dot, w.step);
                assert!(!ways.is_empty() && ways.windows(2).all(|p| cost(&p[0]).0 <= cost(&p[1]).0 && cost(&p[0]).1 <= cost(&p[1]).1 && p[0] != p[1]), "{ways:?}");
                for way in &ways {
                    let s = way.sizes((w, h), scale);
                    assert!(scale % s.pixel == 0 && way.dot == s.pixel * s.div.0, "whole pixels of the picture in either: {way:?} {s:?}");
                    assert!(s.grid.0 * way.dot >= w && (s.grid.0 - 1) * way.dot < w, "{s:?} covers the window and no more");
                    // Light is never asked for at more places than where the scene is as coarse as the art, but for a rounding.
                    assert!(way.dot * s.div.1 * 3 >= scale * 2, "{way:?} {s:?}");
                }
                // In a window that small the coarsest step is coarser than its pixels, as it always was.
                if (scale, quality) != (1, 3) { assert_eq!(ways[0].dot == 1, scale == 1 || sharp == 1 || sharp == 0 && !held, "{ways:?}"); }
                for (i, w) in ways.iter().enumerate() { assert_eq!(ways[place(&ways, scale, mark(&ways, i, scale))], *w); }
            } } }
        }
        assert_eq!(ways(4, false, 0, 0).iter().map(|w| (w.dot, w.step)).collect::<Vec<_>>(), [(1, 0), (2, 0), (3, 0), (4, 0), (4, 1), (8, 2)]);
        // A phone or a tablet has what it had.
        assert_eq!(ways(3, true, 0, 0).iter().map(|w| w.sizes((1920, 1080), 3)).map(|s| (s.pixel, s.grid, s.div, s.air)).collect::<Vec<_>>(), [(3, (640, 360), (1, 1), 2), (3, (640, 360), (1, 2), 2), (3, (320, 180), (2, 1), 2)]);
        // What was found in one window is as sharp in another.
        assert_eq!((place(&ways(6, false, 0, 0), 6, (2, 0)), place(&ways(6, false, 0, 0), 6, (4, 0)), place(&ways(2, false, 0, 0), 2, (3, 0))), (1, 3, 1));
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
    /// Nobody says how fast the screen is, as in a browser, nor what the card takes: only the gaps tell.
    #[test]
    fn a_fast_screen_is_aimed_at_as_far_as_was_asked() {
        for beat in [6.94, 8.33, 4.17] {
            let ends = |prefer: u32, card: [f32; 3]| { let mut p = fresh(); p.aim(prefer, 0., 0.); play(&mut p, &mut Machine::new(beat, [2.; 3], 2.), 5.); play(&mut p, &mut Machine::new(beat, card, 2.), 40.); (p.step, p.beat) };
            for prefer in 0..3 { let (step, seen) = ends(prefer, [2.; 3]); assert!(step == 0 && (seen * 1000. - beat).abs() < beat * 0.07, "{beat} was taken for {seen}"); }
            // About a hundred a second at the finest: enough, but for whom every picture counts.
            let near = [beat * 1.35, beat * 0.8, beat * 0.5];
            assert_eq!([0, 1, 2].map(|p| ends(p, near).0), [0, 1, 0], "{beat}");
            // About sixty.
            assert_eq!([0, 1, 2].map(|p| ends(p, [16., beat * 0.8, beat * 0.5]).0), [1, 1, 0], "{beat}");
            // Less than sixty is not enough for anybody.
            assert_eq!([0, 1, 2].map(|p| ends(p, [27., beat * 0.8, beat * 0.5]).0), [1; 3], "{beat}");
        }
    }
    /// Told by the window, or limited by the player: nothing more is wanted than there is to be had.
    #[test]
    fn a_limit_is_no_lateness() {
        for (screen, cap, card, want) in [(1. / 144., 0., 9.5, 1), (1. / 144., 1. / 60., 9.5, 0), (1. / 60., 0., 9.5, 0), (1. / 240., 1. / 120., 7., 0)] {
            let mut p = fresh();
            p.aim(1, screen, cap);
            play(&mut p, &mut Machine::new(screen.max(cap) * 1000., [card, 3., 2.], 2.), 25.);
            assert_eq!(p.step, want, "screen {screen}, limit {cap}");
        }
    }
    /// A browser's gaps are unsteady, and after a long one a short one follows. That is no faster screen.
    #[test]
    fn a_screen_of_sixty_is_not_taken_for_a_faster_one() {
        for prefer in 0..3 {
            let (mut p, mut d) = (fresh(), 5u32);
            p.aim(prefer, 0., 0.);
            let mut was = 0.;
            for i in 0..60 * 600 {
                d = d.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let off = ((d >> 8) as f32 / 16_777_216. - 0.5) * 0.008;
                let gap = 1. / 60. + off - was + match i % 40 { 0 => 0.0167, 1 => -0.008, _ => 0. };
                was = off;
                assert_eq!(p.frame(gap.max(0.001), 0.), 0, "at {i}");
            }
            assert!(p.fast > 0.0166, "{}", p.fast);
        }
    }
    /// What is slow is the processor, and nobody can say so: a step down is tried, but not all of them.
    #[test]
    fn a_slow_processor_is_not_taken_to_the_coarsest() {
        for (mean, off) in [(0.026, 0.012), (0.0205, 0.004), (0.045, 0.03)] {
            let mut p = Pace::new(5);
            let (mut t, mut low, mut most, mut d) = (0., 0., 0, 3u32);
            while t < 3600. {
                d = d.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let gap = mean + off * ((d >> 8) as f32 / 16_777_216. - 0.5);
                t += gap;
                let at = p.frame(gap, 0.);
                most = most.max(at);
                if at > 0 { low += gap; }
            }
            // One that is far off tries two at once.
            assert!(p.step == 0 && most <= 2 && low < 60., "{mean}: as low as {most}, {low} s of an hour below the best");
        }
    }
    /// The machine is busy with something else, now more and now less, so that a step down seems to help by chance. One hour may still go
    /// badly, so many are played: without the look at a finer step now and then it is a third of all the time.
    #[test]
    fn what_chance_took_down_comes_up_again() {
        const HOURS: u32 = 80;
        let mut low = 0.;
        for seed in 1..=HOURS {
            let mut d = seed;
            let mut unit = || { d = d.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (d >> 8) as f32 / 16_777_216. };
            let mut p = Pace::new(5);
            let (mut t, mut next, mut load) = (0., 0., 1.);
            while t < 3600. {
                if t > next { (load, next) = (0.7 + 0.8 * unit(), t + 3. + 12. * unit()); }
                let gap = 0.035 * load * (0.8 + 0.4 * unit());
                t += gap;
                if p.frame(gap, 0.) > 2 { low += gap / HOURS as f32; }
            }
        }
        assert!(low < 300., "{low} s of every hour coarser than a third, for nothing");
    }
    /// A machine that is busy with something else, whatever is drawn: most pictures wait for two beats of sixty, some for one or three.
    fn busy(unit: f32) -> f32 { (if unit < 0.12 { 1. } else if unit < 0.88 { 2. } else { 3. }) / 60. }
    /// It passes, and the way back is found: whether it came in the middle or at the start, when nobody has seen the screen's own beat yet.
    #[test]
    fn a_busy_stretch_is_no_slower_screen() {
        // How long until it is busy, how long that lasts, and how many beats a picture takes at each step when it is over.
        for (before, long, after, ends) in [(60., 40., [1.; 6], 0), (60., 200., [1.; 6], 0), (0., 40., [1.; 6], 0), (0., 40., [2., 1., 1., 1., 1., 1.], 1), (0., 200., [2., 2., 1., 1., 1., 1.], 2), (60., 40., [2., 1., 1., 1., 1., 1.], 1)] {
            for seed in 1..=20u32 {
                let mut d = seed;
                let mut unit = || { d = d.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (d >> 8) as f32 / 16_777_216. };
                let mut p = Pace::new(5);
                let (mut t, mut right, mut all) = (0., 0., 0.);
                while t < before + long + 900. {
                    let gap = if t >= before && t < before + long { busy(unit()) } else { after[p.step] / 60. };
                    t += gap;
                    p.frame(gap, 0.003);
                    if t > before + long + 180. { all += gap; if p.step == ends { right += gap; } }
                }
                assert!(right > all * 0.9, "busy from {before} for {long} s, then {after:?} beats, seed {seed}: at the right step {right} s of {all}, now {} at a beat of {}", p.step, p.beat);
            }
        }
    }
    /// A page that waits for every third beat, then for every second, hides what the first steps gain.
    #[test]
    fn a_slow_card_is_found_behind_a_page_that_waits() {
        let mut p = Pace::new(5);
        let (mut t, mut i) = (0., 0);
        while t < 25. { i += 1; let gap = if i < 100 { 1. } else { [3., 3., 3., 2., 2., 1.][p.step] } / 60.; t += gap; p.frame(gap, 0.); }
        assert_eq!(p.step, 5);
    }
    /// Something else keeps the machine busy, and every third frame is late for it. A card that can say it had little to do is left alone.
    #[test]
    fn a_card_that_says_it_was_idle_is_not_blamed() {
        let run = |card: f32| {
            let mut p = fresh();
            (0..60 * 120).filter(|i| { if i % 10 == 0 { p.told(if i % 70 == 0 { card * 9. } else { card }); } p.frame(if i % 3 == 0 { 0.034 } else { 0.0167 }, 0.004) > 0 }).count()
        };
        assert_eq!(run(0.004), 0);
        assert!(run(0.) > 100 && run(0.021) > 100, "who does not know, or was not idle, tries less");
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
        play(&mut p, &mut m, 20.);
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
