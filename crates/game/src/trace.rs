//! Native frame trace. Set GEM_FRAME_TRACE=1 for one run and redirect stderr.
//! Fixed space and no file writes while playing. Times are CPU wall times, not scanout. `words` says what the rows come to.
use web_time::Instant;

/// Over a minute at 240 a second.
const LIMIT: usize = 16384;

#[derive(Default, Clone)]
struct Sample {
    skipped: Option<gem_render::Frame>, frame: u32, ticks: u64, steps: u32, gap: f32, held: f32, owed: f32, alpha: f32,
    pressed: bool, attack: bool, events: usize,
    input: u128, first: Option<u128>, rules: u128, game: u128, render: u128, submitted: u128,
    /// Since the trace began: this picture, and the first blow and the first turn of the head that it was the first to know of.
    at: u128, blow: Option<u128>, turn: Option<u128>, /// When the graphics card had finished it, where somebody waited for that.
    done: Option<u128>,
}

pub(crate) struct Trace {
    zero: Instant, heard: [Option<Instant>; 2], /// How many pictures a second there ought to be, 0 where there is no limit, and whether that is the screen's doing.
    pub goal: f32, pub by_screen: bool,
    start: Instant, tick: u64, frame: u32, sample: Sample, rows: Vec<Sample>,
}

impl Trace {
    pub fn new() -> Self {
        Self { zero: Instant::now(), heard: [None; 2], goal: 0., by_screen: false, start: Instant::now(), tick: 0, frame: 0, sample: Sample::default(), rows: Vec::with_capacity(LIMIT) }
    }
    /// A blow or a turn of the head was asked for. The first since the last picture is the one that waits longest.
    pub fn blow(&mut self, at: Instant) { self.heard[0].get_or_insert(at); }
    pub fn turn(&mut self, at: Instant) { self.heard[1].get_or_insert(at); }
    /// `playing`: whether what was asked for goes to the player and not to a menu.
    pub fn begin(&mut self, start: Instant, gap: f32, attack: bool, playing: bool) {
        self.start = start;
        let since = |t: Instant| t.saturating_duration_since(self.zero).as_micros();
        let [blow, turn] = std::mem::take(&mut self.heard).map(|t| t.filter(|_| playing).map(since));
        self.sample = Sample { frame: self.frame, gap, pressed: attack, input: start.elapsed().as_micros(), at: since(start), blow, turn, ..Sample::default() };
        self.frame += 1;
    }
    pub fn step(&mut self, start: Instant, attack: bool) {
        let s = &mut self.sample;
        s.first.get_or_insert_with(|| start.duration_since(self.start).as_micros());
        s.rules += start.elapsed().as_micros();
        s.steps += 1;
        s.attack |= attack;
        self.tick += 1;
    }
    pub fn party(&mut self, start: Instant, steps: u32, tick: u32) {
        let s = &mut self.sample;
        if steps > 0 { s.first.get_or_insert_with(|| start.duration_since(self.start).as_micros()); }
        s.rules += start.elapsed().as_micros();
        s.steps += steps;
        self.tick = tick as u64;
    }
    pub fn skipped(&mut self, why: gem_render::Frame) { self.sample.skipped = Some(why); self.end(); }
    pub fn game(&mut self, held: f32, owed: f32, alpha: f32, events: usize) {
        let s = &mut self.sample;
        (s.held, s.owed, s.alpha, s.events, s.ticks) = (held, owed, alpha, events, self.tick);
        s.game = self.start.elapsed().as_micros();
    }
    pub fn render(&mut self) { self.sample.render = self.start.elapsed().as_micros(); }
    pub fn submitted(&mut self) { self.sample.submitted = self.start.elapsed().as_micros(); }
    pub fn done(&mut self) { self.sample.done = Some(self.start.elapsed().as_micros()); }
    pub fn end(&mut self) {
        let row = std::mem::take(&mut self.sample);
        if self.rows.len() < LIMIT { self.rows.push(row); } else { let at = row.frame as usize % LIMIT; self.rows[at] = row; }
    }
    pub fn write(&self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        writeln!(out, "frame,tick,steps,gap_ms,held_ms,owed_ms,alpha,attack_sampled,attack_consumed,events,input_us,first_step_us,rules_us,game_end_us,render_start_us,submit_end_us,at_us,blow_us,turn_us,card_done_us,skipped")?;
        let or = |t: Option<u128>| t.map_or(-1, |us| us as i128);
        for s in self.kept() {
            writeln!(out, "{},{},{},{:.4},{:.4},{:.4},{:.6},{},{},{},{},{},{},{},{},{},{},{},{},{},{}", s.frame, s.ticks, s.steps,
                s.gap * 1000., s.held * 1000., s.owed * 1000., s.alpha, s.pressed, s.attack, s.events, s.input,
                or(s.first), s.rules, s.game, s.render, if s.skipped.is_some() { -1 } else { s.submitted as i128 }, s.at, or(s.blow), or(s.turn), or(s.done), s.skipped.map_or_else(String::new, |why| format!("{why:?}")))?;
        }
        Ok(())
    }
    /// The rows in the order they came.
    fn kept(&self) -> impl Iterator<Item = &Sample> {
        let first = if self.rows.len() == LIMIT { self.frame as usize % LIMIT } else { 0 };
        self.rows[first..].iter().chain(&self.rows[..first])
    }
    /// What the rows come to, in plain words. The first two seconds of play are left out, for there everything is made that is new.
    pub fn words(&self) -> String {
        let all: Vec<&Sample> = self.kept().filter(|s| s.skipped.is_none()).skip_while(|s| s.ticks == 0).collect();
        let from = all.first().map_or(0, |s| s.at) + 2_000_000;
        let rows: Vec<&Sample> = all.into_iter().filter(|s| s.at >= from).collect();
        if rows.len() < 100 { return "Too little was played to say anything: at least five seconds are needed.\n".into(); }
        let long = (rows[rows.len() - 1].at - rows[0].at) as f32 / 1e6;
        let ready = |s: &Sample| s.at + s.done.unwrap_or(s.submitted);
        let mut out = String::new();
        let mut say = |t: String| { out += &t; out.push('\n'); };
        // How they come.
        let gaps = sorted(rows.iter().map(|s| s.gap * 1000.));
        let slow = &gaps[gaps.len() - (gaps.len() / 100).max(1)..];
        let worst = slow.iter().sum::<f32>() / slow.len() as f32;
        say(format!("{} pictures in {long:.1} seconds: {:.1} a second.", rows.len(), (rows.len() - 1) as f32 / long));
        if self.goal > 0. {
            let due = 1000. / self.goal;
            let good = gaps.iter().filter(|g| **g <= due * 1.5).count();
            say(format!("Wanted: {:.0} a second{}, one every {due:.2} ms. {:.2} in a hundred came in time; {} came more than half a picture late.",
                self.goal, if self.by_screen { ", what the screen shows" } else { "" }, good as f32 * 100. / gaps.len() as f32, gaps.len() - good));
        } else { say("No limit was set.".into()); }
        say(format!("Between two pictures: {:.2} ms in the middle, nine in ten between {:.2} and {:.2}; the slowest hundredth {worst:.2} ms ({:.0} a second), the longest {:.1} ms.",
            part(&gaps, 0.5), part(&gaps, 0.05), part(&gaps, 0.95), 1000. / worst, gaps[gaps.len() - 1]));
        let work = |f: &dyn Fn(&Sample) -> u128| { let v = sorted(rows.iter().map(|s| f(s) as f32 / 1000.)); format!("{:.2} ms, one in a hundred over {:.2}", part(&v, 0.5), part(&v, 0.99)) };
        say(format!("Work for one picture: rules and interface {}; drawing {}{}.", work(&|s| s.game), work(&|s| s.submitted - s.render),
            if rows.iter().all(|s| s.done.is_some()) { format!("; until the card had finished, from the beginning of the picture, {}", work(&|s| s.done.unwrap_or(0))) } else { " (the wait for the screen is in that)".into() }));
        // How long somebody waits.
        let end = if rows.iter().all(|s| s.done.is_some()) { "the card had finished the picture" } else { "the picture was handed to the card" };
        let turns = sorted(rows.iter().filter_map(|s| Some((ready(s) - s.turn?) as f32 / 1000.)));
        if turns.len() > 9 { say(format!("From a turn of the head until {end} that shows it: {}.", three(&turns))); } else { say("Too few turns of the head to say how long they take.".into()); }
        let (mut first, mut whole, mut held) = (vec![], vec![], 0);
        for (i, s) in rows.iter().enumerate() {
            let Some(blow) = s.blow else { continue };
            // A blow that falls while another waits for its step is one with it.
            let Some(n) = (i..rows.len()).find(|n| rows[*n].attack) else { continue };
            held += rows[i..=n].iter().any(|s| s.held > 0.) as u32;
            first.push((ready(rows[n]) - blow) as f32 / 1000.);
            if let Some(w) = rows[n..].iter().find(|w| w.ticks > rows[n].ticks || w.alpha > 0.999) { whole.push((ready(w) - blow) as f32 / 1000.); }
        }
        if first.len() > 4 {
            say(format!("From a blow until {end} that is the first to have it in it: {}. {} of {} fell while a hit held the world still.", three(&sorted(first.iter().copied())), held, first.len()));
            say(format!("Until its first step (a 60th of a second) is drawn whole: {}.", three(&sorted(whole.into_iter()))));
        } else { say("Too few blows to say how long they take.".into()); }
        // How evenly what moves goes: a picture shows the moment `ticks + alpha`, and that ought to go on by as much as the clock did.
        let (mut off, mut into, mut out_of, mut back, mut pinned) = (vec![], vec![], vec![], 0, false);
        for w in rows.windows(2) {
            let (a, b) = (w[0], w[1]);
            let went = (b.ticks - a.ticks) as f32 + b.alpha - a.alpha;
            back += (went < -0.001) as u32;
            let was = pinned;
            pinned = b.held > 0. || was && b.steps == 0;
            let fair = b.gap * 60.;
            match (was, pinned) { (false, false) => off.push((went - fair).abs() * 1000. / 60.), (false, true) => into.push(went), (true, false) => out_of.push(went - fair), _ => {} }
        }
        let off = sorted(off.into_iter());
        if off.len() > 99 { say(format!("What moves is off its even way by {:.3} ms in the middle, one in a hundred by over {:.3}, at the most {:.2}; {back} pictures went back.", part(&off, 0.5), part(&off, 0.99), off[off.len() - 1])); }
        if into.len() > 2 {
            let (i, o) = (sorted(into.into_iter()), sorted(out_of.into_iter()));
            say(format!("{} hits held the world still. In the picture of the hit what moves goes on by {:.2} steps in the middle and {:.2} at the most, where an even picture is {:.2}. In the first after it it goes on by at the most {:.2} steps more than an even one.",
                i.len(), part(&i, 0.5), i[i.len() - 1], part(&gaps, 0.5) * 0.06, o.last().copied().unwrap_or(0.).max(0.)));
        }
        out
    }
}
fn sorted(v: impl Iterator<Item = f32>) -> Vec<f32> { let mut v: Vec<f32> = v.collect(); v.sort_by(f32::total_cmp); v }
/// What so large a share of them does not go over.
fn part(v: &[f32], k: f32) -> f32 { if v.is_empty() { 0. } else { v[((v.len() - 1) as f32 * k).round() as usize] } }
fn three(v: &[f32]) -> String { format!("{:.1} ms in the middle, one in twenty over {:.1}, the longest {:.1} (of {})", part(v, 0.5), part(v, 0.95), part(v, 1.), v.len()) }

#[test]
fn the_trace_keeps_the_last_frames_in_order() {
    let mut trace = Trace::new();
    for n in 0..LIMIT + 3 {
        trace.begin(Instant::now(), 0.01, false, true);
        if n == 4 { trace.step(Instant::now(), true); }
        trace.game(0., 0., 0., 0);
        trace.render();
        trace.submitted();
        trace.end();
    }
    let mut out = vec![];
    trace.write(&mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.lines().count(), LIMIT + 1);
    assert!(text.lines().nth(1).unwrap().starts_with("3,0,0,"));
    assert!(text.lines().nth(2).unwrap().starts_with("4,1,1,"));
    assert!(text.lines().last().unwrap().starts_with(&format!("{},1,0,", LIMIT + 2)));
}

/// Rows made up at 240 a second, with everything in them that the words must find: one picture that comes 20 ms late, a blow that waits
/// 10 ms for its step, a turn that waits 3, and a hit that holds the world still.
#[test]
fn the_words_say_what_is_in_the_rows() {
    let mut t = Trace::new();
    t.goal = 240.;
    let (mut at, mut owed) = (0f64, 0f64);
    let (mut hold, mut tick, mut pinned) = (0u32, 0u64, false);
    for n in 0..240 * 6u32 {
        let gap = if n == 1000 { 24.1667 } else { 1000. / 240. };
        at += gap;
        let hit = n % 240 == 0 && n > 600;
        owed += gap * 0.06;
        let steps = if hold > 0 { 0 } else { owed as u64 };
        tick += steps;
        owed = if hold > 0 { 0. } else { owed.fract() };
        // The last pose stays until the next step, as in the game.
        pinned &= steps == 0;
        if hit { (hold, pinned) = (9, true); }
        hold = hold.saturating_sub(1);
        let us = (at * 1000.) as u128;
        t.rows.push(Sample { frame: n, ticks: tick, steps: steps as u32, gap: gap as f32 / 1000., held: hold as f32 * 0.004, alpha: if pinned { 1. } else { owed as f32 }, at: us, submitted: 2000, done: Some(3000),
            blow: (n % 60 == 30).then(|| us - 1000), attack: n % 60 == 32, turn: (n % 7 == 0).then_some(us), ..Sample::default() });
    }
    let w = t.words();
    // The late one alone, of a little under four seconds.
    assert!(w.contains("; 1 came more than half a picture late") && w.contains("the longest 24.2 ms"), "{w}");
    assert!(w.contains("that shows it: 3.0 ms in the middle, one in twenty over 3.0"), "{w}");
    // 1 before the picture that hears it, two pictures of 4.17, and 3 until the card is done.
    assert!(w.contains("first to have it in it: 12.3 ms in the middle"), "{w}");
    assert!(w.contains("3 hits held the world still") && w.contains("0 pictures went back"), "{w}");
    // And it is no use if it says so of anything: one picture that shows the wrong moment is seen, forward and back.
    assert!(w.contains("at the most 0.00;"), "{w}");
    t.rows[900].alpha = (t.rows[900].alpha - 0.6).rem_euclid(1.);
    let w = t.words();
    assert!(!w.contains("at the most 0.00;") && w.contains("; 1 pictures went back"), "{w}");
}
