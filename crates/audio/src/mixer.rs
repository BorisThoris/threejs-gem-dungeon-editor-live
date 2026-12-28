//! The whole instrument: takes commands, makes stereo. It never allocates, locks or asks the time, so it can live in an
//! audio callback, and it can be run offline as fast as the processor likes.

use crate::dsp::*;
use crate::hall::{Echo, Hall};
use crate::held::Held;
use crate::patches::{self, Kit, Moment};
use crate::rate::{Down, Up};
use crate::scene::Scene;
use crate::taps::Taps;
use crate::score::{STEP, Score};
use crate::voice::{Bus, HERE, Place, Pool, ladder};
use gem_core::Ev;

// It goes through a ring that is there already, so its size costs nothing and it may not be on the heap.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy)]
pub enum Cmd { Scene(Scene), Play { ev: Ev, n: f32, at: Place }, /// What the next one to be played is a piece of.
    Form(crate::rings::Form), Ui(u8), /// The screen pours itself into another: which way, and for how many seconds.
    Pour(u8, f32), Speech(Option<(crate::speech::Speech, Place)>), /// Whose throat the next event comes out of; and a cry by itself, with how loud.
    Throat(crate::throat::Throat), Cry(crate::cry::Sung, crate::throat::Throat, Place, f32) }

/// Samples the half-rate path is behind: a block of ours, a block of theirs, and the filter's own delay.
const LAG: usize = 2 * BLOCK + 15;
/// Beneath a click, so that a button is always answered.
const POUR: u8 = 4;
const KINDS: usize = Ev::COUNT;
/// What leaves here never passes this.
pub const CEILING: f32 = 0.95;

pub struct Audio {
    sr: f32, scene: Scene, awake: bool, form: Option<crate::rings::Form>,
    fx: Pool, ui: Pool, held: Held, score: Score, voice: crate::speech::SpeechVoice, cries: crate::cry::Cries,
    room: Hall, taps: Taps, hall: Hall, echo: Echo, /// Where a pour rings, and for how much longer: it costs nothing between them.
    veil: Hall, veiled: f32,
    world: Bus, front: Bus, music: Bus,
    /// The room and the music run at half the rate, a block of theirs for every two of ours: `odd` is the second of
    /// the pair. What they made is played out over the next two blocks.
    odd: bool, half: Bus, low: Bus, /// The full-rate world waits for the half-rate one to catch up.
    wait: [[f32; LAG]; 2], into_room: [f32; 2 * BLOCK], down: Down, up: [Up; 4], from_room: [[f32; 2 * BLOCK]; 2], from_band: [[f32; 2 * BLOCK]; 2],
    /// The loudest block before the limiter, and how many blocks it has had to turn down, since `meter` last asked.
    loudest: f32, pressed: u32,
    /// Seconds played, and for each kind of event when the last of a run of them came and how many were before it.
    clock: f32, runs: [(f32, u32); KINDS],
    /// The world's power, smoothed, and the gain it asked for last block.
    crowd: f32, glue: f32,
    /// Smoothed: master volume, music volume, world level, ducking, how far the music is behind the door.
    vol: f32, mus: f32, live: f32, duck: f32, speech: f32, door: f32, wet: f32, t60: f32, damp: f32, low60: f32,
    muffle: [Svf; 2], dc: [(f32, f32); 2],
    /// The limiter looks one block ahead: this is the block it is holding back.
    next: [Buf; 2], peak: f32, gain: f32,
    out: [f32; BLOCK * 2], read: usize,
}
impl Audio {
    pub fn new(sample_rate: f32, seed: u32) -> Audio {
        let sr = sample_rate.clamp(8000., 192_000.);
        let hsr = sr * 0.5;
        let mut hall = Hall::new(hsr, 1.18);
        hall.tune(3.1, 5200.);
        let mut veil = Hall::new(sr, 0.93);
        veil.tune(1.6, 7000.);
        let scene = Scene { volume: 0., music: 0., ..Scene::empty() };
        Audio {
            sr, scene, awake: false, form: None, fx: Pool::new(28, 14, sr, seed ^ 0xf0).halving(), ui: Pool::new(16, 8, sr, seed ^ 0x01), held: Held::new(hsr, seed ^ 0x4e1d), score: Score::new(hsr, seed),
            voice: crate::speech::SpeechVoice::new(sr), cries: crate::cry::Cries::new(sr, seed ^ 0xc41), room: Hall::new(hsr, 1.), taps: Taps::new(hsr), hall, echo: Echo::new(hsr, STEP * 6.), veil, veiled: 0., world: Bus::world(sr), front: Bus::new(0.), music: Bus::new(0.),
            odd: false, half: Bus::new(0.), low: Bus::world(hsr), wait: [[0.; LAG]; 2], into_room: [0.; 2 * BLOCK], down: Down::default(), up: [Up::default(); 4], from_room: [[0.; 2 * BLOCK]; 2], from_band: [[0.; 2 * BLOCK]; 2], loudest: 0., pressed: 0, clock: 0., runs: [(-9., 0); KINDS], crowd: 0., glue: 1.,
            vol: 0., mus: 0., live: 0., duck: 0., speech: 0., door: 0., wet: 0.5, t60: 1., damp: 4000., low60: 1., muffle: Default::default(), dc: [(0., 0.); 2],
            next: [[0.; BLOCK]; 2], peak: 0., gain: 1., out: [0.; BLOCK * 2], read: BLOCK * 2,
        }
    }

    pub fn apply(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Scene(s) => { self.scene = s; self.awake = true; }
            Cmd::Speech(voice) => self.voice.set(voice.filter(|_| self.scene.volume > 0.)),
            // Nobody is listening, and nobody wants to hear all of it at once later.
            _ if self.scene.volume <= 0. => {}
            Cmd::Form(f) => self.form = Some(f),
            Cmd::Throat(t) => self.cries.next = Some(t),
            Cmd::Cry(cry, t, at, gain) => self.cries.add(cry, t, at, gain),
            Cmd::Play { ev, n, at } => {
                let form = self.form.take();
                let throat = self.cries.next.take();
                if let Some((cry, gain, _)) = crate::cry::of(ev, n) { self.cries.add(cry, throat.unwrap_or_default(), at, gain); }
                // A calm voice that starts on the second of a pair would otherwise be a block early.
                self.fx.late = if self.odd { BLOCK as f32 / self.sr } else { 0. };
                let m = patches::manner(ev);
                let last = &mut self.runs[ev as usize];
                *last = (self.clock, if self.clock - last.0 < patches::run_of(ev) { last.1.saturating_add(1) } else { 0 });
                let run = last.1;
                patches::play(ev, Moment { n, biome: self.scene.biome, alarm: self.scene.alarm, tail: self.scene.room.t60, chord: ladder(self.score.now), ether: self.scene.ether, run }, &mut Kit { pool: &mut self.fx, form, at, prio: m.prio, late: 0. });
                self.duck = self.duck.max(m.duck * at.gain.min(1.));
                if ev == Ev::BossStrike { self.score.strike(); }
            }
            Cmd::Ui(kind) => patches::ui(kind, &mut Kit { pool: &mut self.ui, form: None, at: HERE, prio: 5, late: 0. }),
            Cmd::Pour(kind, seconds) => {
                let s = if seconds.is_finite() { seconds.clamp(0.05, 4.) } else { 0.3 };
                // Another pour takes the substance over from the last.
                self.ui.hush(POUR, 0.12);
                // The door tells a pause beginning from one ending, whichever side of the scene this arrives on.
                patches::pour(kind, s, ladder(self.score.now), self.door > 0.5, &mut Kit { pool: &mut self.ui, form: None, at: HERE, prio: POUR, late: 0. });
                self.veiled = s + 3.;
            }
        }
    }

    /// Voices sounding now: effects, interface, music.
    pub fn sounding(&self) -> (usize, usize, usize) { (self.fx.sounding(), self.ui.sounding(), self.score.notes.sounding()) }
    /// Of the effects sounding, how many are worked out at half the rate.
    pub fn slow(&self) -> usize { self.fx.slow() }
    /// The loudest the mix has been before the limiter, and in how many blocks the limiter acted, since last asked.
    pub fn meter(&mut self) -> (f32, u32) { let m = (self.loudest, self.pressed); (self.loudest, self.pressed) = (0., 0); m }
    /// True when nothing that is held is still making a sound.
    pub fn held_quiet(&self) -> bool { self.held.quiet() }

    /// Fills interleaved stereo.
    pub fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_mut(2) {
            if self.read >= BLOCK * 2 { self.block(); self.read = 0; }
            for (o, x) in frame.iter_mut().zip(&self.out[self.read..]) { *o = *x; }
            self.read += 2;
        }
    }

    fn block(&mut self) {
        #[cfg(feature = "prof")]
        let mut clock = prof::Clock::new();
        #[cfg(feature = "prof")]
        macro_rules! lap { ($i:expr) => { clock.lap($i) }; }
        #[cfg(not(feature = "prof"))]
        macro_rules! lap { ($i:expr) => {}; }
        let s = self.scene;
        let volume = if s.volume.is_finite() { s.volume.clamp(0., 1.) } else { 0. };
        if !self.awake || volume == 0. && self.vol == 0. { self.out = [0.; BLOCK * 2]; self.gain = 1.; return; }
        let dt = BLOCK as f32 / self.sr;
        self.clock += dt;
        let (quick, slow) = (1. - fall(0.12, dt), 1. - fall(0.9, dt));
        let was = (self.vol, self.live, self.mus * (1. - self.duck * 0.6) * (1. - 0.45 * self.door) * (1. - 0.48 * self.speech));
        ease(&mut self.vol, volume, quick);
        ease(&mut self.mus, if s.music.is_finite() { s.music.clamp(0., 1.) } else { 0. }, quick);
        // The end of a run still rings: only a pause silences what has already been struck.
        ease(&mut self.live, if s.paused { 0. } else { 1. }, quick);
        ease(&mut self.door, if s.paused { 1. } else { 0. }, slow * 2.);
        let speech_speed = if s.speech > self.speech { quick * 3. } else { quick };
        ease(&mut self.speech, s.speech, speech_speed);
        self.duck *= fall(2.2, dt);
        if self.duck < 1e-4 { self.duck = 0.; }

        self.world.clear();
        self.front.clear();
        self.music.clear();
        // While the world waits its sounds wait too, and take up where they left off.
        if self.live > 0. {
            let held = if s.live { s.held } else { [crate::held::OFF; crate::held::HUMS] };
            ease(&mut self.t60, s.room.t60, slow);
            ease(&mut self.damp, s.room.damp, slow);
            ease(&mut self.wet, s.room.wet, slow);
            ease(&mut self.low60, s.room.low, slow);
            self.room.tune_low(self.t60, self.damp, self.low60);
            let o = self.odd as usize * BLOCK;
            if self.odd { self.low.clear(); }
            self.fx.run_both(&mut self.world, if self.odd { Some(&mut self.low) } else { None });
            if !s.paused { self.voice.run(&mut self.world, self.sr, false); self.cries.run(&mut self.world, self.sr); }
            lap!(0);
            let w = &mut self.world;
            self.into_room[o..o + BLOCK].copy_from_slice(&w.s);
            // Bright things wait for the calm ones and the room, which went the long way round.
            for (side, b) in [&mut w.l, &mut w.r].into_iter().enumerate() {
                let mut line = [0.; LAG + BLOCK];
                line[..LAG].copy_from_slice(&self.wait[side]);
                line[LAG..].copy_from_slice(b);
                for i in 0..BLOCK { b[i] = line[i] + self.from_room[side][o + i]; }
                self.wait[side].copy_from_slice(&line[BLOCK..]);
            }
            if self.odd {
                self.held.run(&held, &ladder(self.score.now), &mut self.low, &mut self.fx);
                lap!(1);
                let mut send = [0.; BLOCK];
                self.down.run(&self.into_room, &mut send);
                let w = &mut self.low;
                for i in 0..BLOCK { send[i] += w.s[i]; }
                self.taps.run(&send, &s.taps, &mut w.l, &mut w.r, FIRST);
                self.room.run(&send, &mut w.l, &mut w.r, self.wet);
                self.up[0].run(&w.l, &mut self.from_room[0]);
                self.up[1].run(&w.r, &mut self.from_room[1]);
            }
            lap!(2);
        } else { self.from_room = [[0.; 2 * BLOCK]; 2]; }
        self.ui.run(&mut self.front);
        if s.paused { self.voice.run(&mut self.front, self.sr, true); }
        if self.veiled > 0. {
            self.veiled -= dt;
            let u = &mut self.front;
            self.veil.run(&u.s, &mut u.l, &mut u.r, 0.7);
        }
        lap!(3);
        let o = self.odd as usize * BLOCK;
        self.music.l.copy_from_slice(&self.from_band[0][o..o + BLOCK]);
        self.music.r.copy_from_slice(&self.from_band[1][o..o + BLOCK]);
        // Nobody is listening to the music: it waits where it is, and costs nothing.
        let deaf = self.mus == 0. && was.2 == 0.;
        if self.odd && deaf { self.from_band = [[0.; 2 * BLOCK]; 2]; }
        if self.odd && !deaf {
            let m = &mut self.half;
            m.clear();
            self.score.run(&s.cue, m);
            lap!(4);
            self.echo.run(&m.s, &mut m.l, &mut m.r, 0.28);
            lap!(5);
            self.hall.run(&m.s, &mut m.l, &mut m.r, 0.55);
            lap!(6);
            if self.door > 0.003 {
                let f = 18000. * exp2(-5.03 * self.door);
                for (x, b) in self.muffle.iter_mut().zip([&mut m.l, &mut m.r]) { x.set(f, 0.7, self.sr * 0.5); x.run(Pass::Low, b); }
            }
            self.up[2].run(&m.l, &mut self.from_band[0]);
            self.up[3].run(&m.r, &mut self.from_band[1]);
        }
        self.odd = !self.odd;

        let now = (self.vol, self.live, self.mus * (1. - self.duck * 0.6) * (1. - 0.45 * self.door) * (1. - 0.48 * self.speech));
        // The world's glue: when many things sound at once their sum is ridden down, gently and by its power, so a
        // crowd stays as loud as a few and the limiter is left for what really is loud. One blow passes as it is.
        let power = self.world.l.iter().zip(&self.world.r).map(|(l, r)| l * l + r * r).sum::<f32>() * (0.5 * FX * FX * now.1 * now.1 / BLOCK as f32);
        let k = if power > self.crowd { 1. - fall(0.02, dt) } else { 1. - fall(0.35, dt) };
        self.crowd += (power - self.crowd) * k;
        let glue = if self.crowd > GLUE * GLUE { (GLUE * GLUE / self.crowd).powf(0.5 * (1. - 1. / 2.5)) } else { 1. };
        let mut fresh = [[0.; BLOCK]; 2];
        let mut peak = 0f32;
        for (side, (w, u, m)) in [(&self.world.l, &self.front.l, &self.music.l), (&self.world.r, &self.front.r, &self.music.r)].into_iter().enumerate() {
            let dc = &mut self.dc[side];
            let r = 1. - 130. / self.sr;
            for i in 0..BLOCK {
                let k = i as f32 / BLOCK as f32;
                let x = w[i] * (was.1 + (now.1 - was.1) * k) * FX * (self.glue + (glue - self.glue) * k) + u[i] + m[i] * (was.2 + (now.2 - was.2) * k) * MUSIC;
                dc.1 = x - dc.0 + r * dc.1 + 1e-20;
                dc.0 = x;
                let y = if dc.1.is_finite() { dc.1 } else { *dc = (0., 0.); 0. };
                fresh[side][i] = y;
                peak = peak.max(y.abs());
            }
        }
        // Turn down before the peak arrives and come back slowly after it. The gain moves in straight lines between
        // blocks and both ends satisfy the louder neighbour, so nothing in between can get past.
        self.loudest = self.loudest.max(peak);
        if peak > CEILING { self.pressed += 1; }
        let room = CEILING / self.peak.max(peak).max(CEILING);
        let gain = if room < self.gain { room } else { self.gain + (room - self.gain) * (1. - fall(0.7, dt)) };
        for i in 0..BLOCK {
            let k = (i + 1) as f32 / BLOCK as f32;
            let g = (self.gain + (gain - self.gain) * k) * (was.0 + (now.0 - was.0) * k);
            self.out[2 * i] = (self.next[0][i] * g).clamp(-CEILING, CEILING);
            self.out[2 * i + 1] = (self.next[1][i] * g).clamp(-CEILING, CEILING);
        }
        self.gain = gain;
        self.glue = glue;
        self.peak = peak;
        self.next = fresh;
        lap!(7);
    }
}
/// Where the time goes, by stage: effects, held, room, interface, score, echo, music hall, mixing. Counted in the thread's
/// own cycles, so time the scheduler gave to another program is not counted; `take` gives each stage's share.
#[cfg(feature = "prof")]
pub mod prof {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub static TICKS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
    unsafe extern "system" { fn QueryThreadCycleTime(t: isize, c: *mut u64) -> i32; fn GetCurrentThread() -> isize; }
    fn now() -> u64 { let mut c = 0; unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c); } c }
    pub struct Clock(u64);
    impl Clock {
        pub fn new() -> Self { Clock(now()) }
        pub fn lap(&mut self, i: usize) { let t = now(); TICKS[i].fetch_add(t - self.0, Relaxed); self.0 = t; }
    }
    pub fn take() -> [f64; 8] {
        let t: [f64; 8] = std::array::from_fn(|i| TICKS[i].swap(0, Relaxed) as f64);
        let all = t.iter().sum::<f64>().max(1.);
        t.map(|x| x / all)
    }
}

/// Gain staging: effects lead, music sits about 8 dB under them, and a run's loud moments stand about 3 dB under the
/// ceiling.
const FX: f32 = 0.6;
/// The first echoes, against what they are echoes of as it goes to the room.
const FIRST: f32 = 1.6;
const MUSIC: f32 = 0.45;
/// Root-mean-square of the world above which a crowd is ridden down, at 2.5 to 1: about -15 dB.
const GLUE: f32 = 0.18;
