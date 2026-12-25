//! Native frame trace. Set GEM_FRAME_TRACE=1 for one run and redirect stderr.
//! Fixed space and no file writes while playing. Times are CPU wall times, not scanout.
use web_time::Instant;

const LIMIT: usize = 4096;

#[derive(Default)]
struct Sample {
    frame: u32, ticks: u64, steps: u32, gap: f32, held: f32, owed: f32, alpha: f32,
    pressed: bool, attack: bool, events: usize,
    input: u128, first: Option<u128>, rules: u128, game: u128, render: u128, submitted: u128,
}

pub(crate) struct Trace {
    start: Instant, tick: u64, frame: u32, sample: Sample, rows: Vec<Sample>,
}

impl Trace {
    pub fn new() -> Self {
        Self { start: Instant::now(), tick: 0, frame: 0, sample: Sample::default(), rows: Vec::with_capacity(LIMIT) }
    }
    pub fn begin(&mut self, start: Instant, gap: f32, attack: bool) {
        self.start = start;
        self.sample = Sample { frame: self.frame, gap, pressed: attack, input: start.elapsed().as_micros(), ..Sample::default() };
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
    pub fn game(&mut self, held: f32, owed: f32, alpha: f32, events: usize) {
        let s = &mut self.sample;
        (s.held, s.owed, s.alpha, s.events, s.ticks) = (held, owed, alpha, events, self.tick);
        s.game = self.start.elapsed().as_micros();
    }
    pub fn render(&mut self) { self.sample.render = self.start.elapsed().as_micros(); }
    pub fn submitted(&mut self) {
        self.sample.submitted = self.start.elapsed().as_micros();
        let row = std::mem::take(&mut self.sample);
        if self.rows.len() < LIMIT { self.rows.push(row); } else { let at = row.frame as usize % LIMIT; self.rows[at] = row; }
    }
    pub fn write(&self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        writeln!(out, "frame,tick,steps,gap_ms,held_ms,owed_ms,alpha,attack_sampled,attack_consumed,events,input_us,first_step_us,rules_us,game_end_us,render_start_us,submit_end_us")?;
        let first = if self.rows.len() == LIMIT { self.frame as usize % LIMIT } else { 0 };
        for s in self.rows[first..].iter().chain(&self.rows[..first]) {
            writeln!(out, "{},{},{},{:.4},{:.4},{:.4},{:.6},{},{},{},{},{},{},{},{},{}", s.frame, s.ticks, s.steps,
                s.gap * 1000., s.held * 1000., s.owed * 1000., s.alpha, s.pressed, s.attack, s.events, s.input,
                s.first.map_or(-1, |us| us as i128), s.rules, s.game, s.render, s.submitted)?;
        }
        Ok(())
    }
}

#[test]
fn the_trace_keeps_the_last_frames_in_order() {
    let mut trace = Trace::new();
    for n in 0..LIMIT + 3 {
        trace.begin(Instant::now(), 0.01, false);
        if n == 4 { trace.step(Instant::now(), true); }
        trace.game(0., 0., 0., 0);
        trace.render();
        trace.submitted();
    }
    let mut out = vec![];
    trace.write(&mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.lines().count(), LIMIT + 1);
    assert!(text.lines().nth(1).unwrap().starts_with("3,0,0,"));
    assert!(text.lines().nth(2).unwrap().starts_with("4,1,1,"));
    assert!(text.lines().last().unwrap().starts_with(&format!("{},1,0,", LIMIT + 2)));
}
