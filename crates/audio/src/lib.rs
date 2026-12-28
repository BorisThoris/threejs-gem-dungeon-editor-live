//! The sound of Gem Dungeon: synthesis for the world, and a throat of its own for whoever cries or speaks.
//!
//! `Sound` is the game's end: give it the world and its events once a frame. `Audio` is the instrument at the other
//! end of a lock-free queue, and renders just as well into a file. In between, `scene` turns a world into what can be
//! heard of it from where the player stands.

pub mod answers;
pub mod birds;
pub mod clips;
pub mod contact;
mod outside;
mod asked;
pub mod babble;
pub mod cast;
mod chest;
pub mod cry;
mod drop;
pub mod dsp;
mod hall;
pub mod heap;
pub mod held;
pub mod knock;
pub mod mixer;
pub mod mouth;
mod output;
pub mod patches;
mod queue;
mod rate;
pub mod taps;
pub mod throat;
pub mod touch;
pub mod shower;
pub mod scene;
pub mod score;
pub mod speech;
pub mod voice;

pub use mixer::{Audio, Cmd};
pub use scene::{Ears, Scene, listen};

use gem_core::{Ev, Event, View, World};
use voice::{HERE, Place};

/// For so many noises in a frame it is worked out what the faces round them give back, and only for what is this loud. Whatever else
/// there is comes back from the faces round the ears.
const THROWN: usize = 6;
const LOUD: f32 = 0.02;
/// How many places are kept in mind in which pieces have come down, for when their turn to be heard comes.
const FELL: usize = 16;

/// Turns frames of the game into commands. Separate from `Sound` so a run can be rendered to a file.
#[derive(Default)]
pub struct Listener { ears: Ears, /// When each kind last sounded, by `Ev as usize`, on `clock`.
    last: Vec<(f32, u8)>, clock: f32, pour: Option<(u8, f32)>, /// Ether on its way into the purse: how much, where from, and seconds since it began.
    purse: Option<(f32, f32, f32, f32)>, /// Pieces of things that have come down.
    heap: heap::Heap, /// And that have come apart.
    breaking: heap::Heap, /// How near the last syllable was, and seconds since.
    speech: (f32, f32), voice: Option<speech::Speech>, /// Where the last pieces came down, and how that was heard.
    fell: std::collections::VecDeque<(Place, f32, f32)> }
/// Seconds after a syllable for which somebody is still speaking, and that it then takes to be over.
const SPEAKS: (f32, f32) = (0.35, 0.5);
impl Listener {
    pub fn speech(&mut self, voice: Option<speech::Speech>) { self.voice = voice; }
    /// Sounds with the next frame, so that the very first pour finds the instrument awake and its volume known.
    pub fn pour(&mut self, kind: u8, seconds: f32) { self.pour = Some((kind, seconds)); }
    pub fn frame(&mut self, world: Option<&World>, view: View, events: &[Event], paused: bool, volume: f32, music: f32, dt: f32, mut send: impl FnMut(Cmd)) {
        self.clock += dt;
        let mut scene = world.map_or_else(Scene::empty, |w| listen(w, view, &mut self.ears, dt));
        (scene.paused, scene.volume, scene.music) = (paused, volume, music);
        self.speech.1 += dt;
        if let Some(w) = world { for e in events.iter().filter(|e| e.kind == Ev::Speaks && e.mob.is_none()) { self.speech = (self.ears.hear(&w.floor, e.x, e.y, patches::manner(Ev::Speaks).reach).gain.min(1.), 0.); } } else { self.speech.0 = 0.; }
        scene.speech = self.speech.0 * (1. - (self.speech.1 - SPEAKS.0) / SPEAKS.1).clamp(0., 1.);
        let voice = self.voice.take().zip(world).map(|(voice, w)| {
            let at = self.ears.hear_at(&w.floor, voice.x, voice.y, 1.5, patches::manner(Ev::Speaks).reach);
            scene.speech = scene.speech.max(at.gain.min(1.));
            (voice, at)
        });
        // The scene first: a gem's chord is built on the alarm it has just caused.
        send(Cmd::Scene(scene));
        if let Some((v, at)) = &voice && let Some(w) = world && at.gain >= LOUD && let Some(n) = self.ears.echoes(&w.floor, v.x, v.y) { send(Cmd::Near(n)); }
        send(Cmd::Speech(voice));
        let mut thrown = 0;
        if let Some((kind, s)) = self.pour.take() { send(Cmd::Pour(kind, s)); }
        // Grains arrive a few a step for as long as there are any, and are heard a handful at a time.
        for e in events.iter().filter(|e| e.kind == Ev::Unravel) {
            let p = self.purse.get_or_insert((0., e.x, e.y, 0.));
            (p.0, p.1, p.2) = (p.0 + e.n, e.x, e.y);
        }
        let mut handful = None;
        if let Some(p) = &mut self.purse { p.3 += dt; if p.3 >= 0.15 { handful = Some(Event { kind: Ev::Unravel, n: p.0, x: p.1, y: p.2, ..Default::default() }); self.purse = None; } }
        if world.is_none() { self.purse = None; }
        if let Some(w) = world {
            let hear = |x: f32, y: f32| { let at = self.ears.hear(&w.floor, x, y, patches::manner(Ev::PieceDown).reach); Place { gain: at.gain.min(1.), ..at } };
            for e in events {
                let heap = match e.kind { Ev::PieceDown => &mut self.heap, Ev::ComesApart => &mut self.breaking, _ => continue };
                let at = hear(e.x, e.y);
                if at.gain >= 0.004 && let Some(n) = touch::heard(w, e) {
                    heap.add(touch::Touch::of(n), *e, at);
                    if self.fell.len() == FELL { self.fell.pop_front(); }
                    self.fell.push_back((at, e.x, e.y));
                }
            }
            let slides = self.heap.slides(w, if paused { 0. } else { dt }, hear);
            // The heaps keep how a piece was heard, and that says which it was.
            let (ears, fell) = (&self.ears, &self.fell);
            let mut near = |at: &Place| {
                if thrown == THROWN || at.gain < LOUD { return None; }
                let (_, x, y) = fell.iter().rev().find(|p| p.0 == *at)?;
                thrown += 1;
                ears.echoes(&w.floor, *x, *y)
            };
            self.heap.next(dt, heap::APART, |t, e, at| { send(Cmd::Contact(contact::Contact::told(w, &e, t))); if let Some(n) = near(&at) { send(Cmd::Near(n)); } send(Cmd::Play { ev: Ev::PieceDown, n: t.pack(), at }); });
            self.breaking.next(dt, heap::BREAKS, |t, _, at| { if let Some(n) = near(&at) { send(Cmd::Near(n)); } send(Cmd::Play { ev: Ev::ComesApart, n: t.pack(), at }); });
            if let Some((t, at)) = slides { send(Cmd::Play { ev: Ev::PieceDown, n: t.pack(), at }); }
        } else { (self.heap, self.breaking) = Default::default(); self.fell.clear(); }
        for e in events.iter().filter(|e| !matches!(e.kind, Ev::Unravel | Ev::Grain | Ev::PieceDown | Ev::ComesApart)).chain(&handful) {
            if e.kind == Ev::Speaks && e.mob.is_some() { continue; }
            if e.floor_pickup().is_some_and(|p| world.is_some_and(|w| p.seat != w.seated())) { continue; }
            let heard_as_kick = e.kind == Ev::Hit && e.cells & gem_core::blow::Met::HEARD_AS_KICK != 0;
            if heard_as_kick || e.shielded_impact()
                || e.kind == Ev::Kick && gem_core::blow::Met::of(e.cells).is_none() { continue; }
            let m = patches::manner(e.kind);
            let at = match world { Some(w) if m.reach > 0. => self.ears.hear_at(&w.floor, e.x, e.y, e.h, m.reach), _ => HERE };
            if at.gain < 0.004 { continue; }
            // Ten of a thing at once are not ten times as loud, only harder to hear.
            let i = e.kind as usize;
            if self.last.len() <= i { self.last.resize(i + 1, (-1., 0)); }
            let since = self.clock - self.last[i].0;
            // Steam comes off a whole pool at once, and barrels go over in rows.
            let gap = match e.kind { Ev::Quench => 0.2, Ev::Pour => 0.1, Ev::ToadCroak | Ev::RatSqueak | Ev::BoneRise | Ev::Tread | Ev::Groan | Ev::Drip | Ev::Sings => 0., _ => 0.02 };
            let touch = world.and_then(|w| touch::heard(w, e));
            // But iron and wood are two sounds, however close together.
            let of = touch.map_or(0, |n| touch::Touch::of(n).on as u8);
            if since < gap && (gap > 0.02 || self.last[i].1 == of) { continue; }
            self.last[i] = (self.clock, of);
            // A nick is not a limb.
            let size = if e.kind == Ev::Shed { 0.55 + 0.45 * (e.cells as f32 / 300.).min(1.) }
                else if e.charged_swing() { 1.22 } else { 1. };
            if let Some(w) = world && m.reach > 0. && at.gain >= LOUD && thrown < THROWN { thrown += 1; if let Some(n) = self.ears.echoes(&w.floor, e.x, e.y) { send(Cmd::Near(n)); } }
            if let Some((_, _, f)) = cry::of(e.kind, e.n) && let Some(w) = world { send(Cmd::Throat(cry::whose(w, e, f))); }
            if let Some((cry, loud, t)) = world.and_then(|w| cry::struck(w, e)) { send(Cmd::Cry(cry, t, Place { gain: at.gain.min(1.), ..at }, loud)); }
            let n = match e.kind { Ev::Pour => patches::much(e.n, e.cells as f32 / 30.), Ev::Clink => patches::much(e.n, e.cells as f32 / 100.), Ev::Kick => 0., Ev::BowDraws => e.bow_release().map_or(e.n, |(_, draw)| 2.5 + 0.4 * draw), _ => e.n };
            if let Some(w) = world && let Some(c) = contact::Contact::heard(w, e, touch) { send(Cmd::Contact(c)); }
            send(Cmd::Play { ev: e.kind, n: touch.unwrap_or(n), at: Place { gain: at.gain.min(1.) * size, ..at } });
        }
    }
}

/// The game's handle. Silent until `start`, and silent for good if the machine has nothing to play it on.
pub struct Sound { out: Option<output::Output>, wanted: bool, retry: f32, tries: u32, seed: u32, ears: Listener }
impl Default for Sound { fn default() -> Self { Self::new() } }
impl Sound {
    pub fn speech(&mut self, voice: Option<speech::Speech>) { self.ears.speech(voice); }
    pub fn new() -> Sound { Sound { out: None, wanted: false, retry: 0., tries: 0, seed: 0x6e3, ears: Listener::default() } }
    /// Call from the first key, click or button: browsers allow no sound before one. Later calls do nothing.
    pub fn start(&mut self) {
        if self.wanted { return; }
        self.wanted = true;
        self.out = output::Output::open(self.seed);
    }
    pub fn frame(&mut self, world: Option<&World>, view: View, events: &[Event], paused: bool, volume: f32, music: f32, dt: f32) {
        if !self.wanted { return; }
        if self.out.as_ref().is_none_or(|o| o.lost()) {
            // Headphones pulled out, or no device yet: look again now and then, less and less often.
            self.out = None;
            self.retry += dt;
            if cfg!(target_arch = "wasm32") || self.retry < 2. * (1 << self.tries.min(5)) as f32 { return; }
            self.retry = 0.;
            self.tries += 1;
            self.seed = self.seed.wrapping_add(1);
            self.out = output::Output::open(self.seed);
            if self.out.is_none() { return; }
            self.tries = 0;
        }
        let Some(out) = &mut self.out else { return };
        self.ears.frame(world, view, events, paused, volume, music, dt, |c| { out.tx.push(c); });
    }
    /// The screen pours into another over `seconds`: 0 boot, 1 a menu bending, 2 down into the run, 3 a new floor, 4 pause or
    /// return, 5 death, 6 victory. The music runs on through it.
    pub fn pour(&mut self, kind: u8, seconds: f32) { if self.out.is_some() { self.ears.pour(kind, seconds); } }
    /// 0 move, 1 accept, 2 back, 3 refused.
    pub fn ui(&mut self, kind: u8) { if let Some(o) = &mut self.out { o.tx.push(Cmd::Ui(kind)); } }
}

/// The same sound with no device: takes what `Sound::frame` takes and appends the interleaved stereo for exactly that
/// frame, for captures and tests. Same seed, same frames, same samples.
pub struct Recorder { ears: Listener, audio: Audio, rate: f32, owed: f32 }
impl Recorder {
    pub fn speech(&mut self, voice: Option<speech::Speech>) { self.ears.speech(voice); }
    pub fn new(sample_rate: u32, seed: u32) -> Recorder { Recorder { ears: Listener::default(), audio: Audio::new(sample_rate as f32, seed), rate: sample_rate as f32, owed: 0. } }
    pub fn frame(&mut self, world: Option<&World>, view: View, events: &[Event], paused: bool, volume: f32, music: f32, dt: f32, out: &mut Vec<f32>) {
        let audio = &mut self.audio;
        self.ears.frame(world, view, events, paused, volume, music, dt, |c| audio.apply(c));
        // The odd fraction of a sample is carried over, so sound and picture never drift apart.
        self.owed += dt * self.rate;
        let n = self.owed as usize;
        self.owed -= n as f32;
        let from = out.len();
        out.resize(from + n * 2, 0.);
        self.audio.render(&mut out[from..]);
    }
    pub fn pour(&mut self, kind: u8, seconds: f32) { self.ears.pour(kind, seconds); }
    pub fn ui(&mut self, kind: u8) { self.audio.apply(Cmd::Ui(kind)); }
    pub fn audio(&self) -> &Audio { &self.audio }
    /// See `Audio::meter`.
    pub fn meter(&mut self) -> (f32, u32) { self.audio.meter() }
}
