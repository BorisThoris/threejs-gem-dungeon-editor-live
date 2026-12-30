//! The window, and nothing that would still be true without one.

use crate::game::{Ask, Game};
use crate::hands::Hands;
use crate::keys;
#[cfg(not(target_arch = "wasm32"))]
use crate::platform::{self, Desk};
#[cfg(not(target_arch = "wasm32"))]
use crate::measure::{Script, Stage};
use crate::store::Store;
use gem_audio::Sound;
use gem_core::bot::Bot;
use gem_core::Delver;
use gem_render::Renderer;
use gem_ui::{Device, Ui};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use web_time::{Duration, Instant};
#[cfg(not(target_arch = "wasm32"))]
use web_time::SystemTime;
use winit::application::ApplicationHandler;
#[cfg(not(target_arch = "wasm32"))]
use winit::event::{DeviceEvent, DeviceId};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

/// The web builds its renderer while the page carries on, so it arrives through a shared slot.
type Slot = Rc<RefCell<Option<Result<Renderer, String>>>>;

struct App {
    output: crate::output::Output,
    #[cfg(feature = "diagnostics")] recorder: crate::diagnostics::Recorder,
    window: Option<Arc<Window>>, gfx: Slot, game: Game, sound: Sound, hands: Hands, last: Instant, /// The same by the clock on the wall, which goes on while a machine sleeps.
    #[cfg(not(target_arch = "wasm32"))] wall: SystemTime, hidden: bool, full: bool, focused: bool, /// The mouse is the player's head: held in the window and out of sight.
    grabbed: bool, tried: Option<Instant>, #[cfg(target_arch = "wasm32")] locked: bool, #[cfg(target_arch = "wasm32")] held: bool, #[cfg(target_arch = "wasm32")] clock: Option<crate::card::Clock>,
    /// Not in a browser: there is no shop there, and nothing of it is in what the page loads.
    #[cfg(not(target_arch = "wasm32"))] desk: Desk, #[cfg(not(target_arch = "wasm32"))] friends: crate::friends::Friends,
    /// When the next picture is due and how many there may be, since the program began; how fast the screen is, and when that was last asked.
    #[cfg(not(target_arch = "wasm32"))] beat: crate::beat::Beat, #[cfg(not(target_arch = "wasm32"))] most: f32, #[cfg(not(target_arch = "wasm32"))] began: Instant, #[cfg(not(target_arch = "wasm32"))] screen: (f32, Option<Instant>),
    /// `--autoplay SECONDS`: the bot plays without a sound, then the program reports how it ran and closes. With `--paced RATE` it keeps
    /// to so many frames a second, sixty if it is not said, and draws into a picture of its own: see `measure`.
    auto: Option<Auto>, /// What it was drawn on, for the trace.
    #[cfg(not(target_arch = "wasm32"))] ran_on: String,
    /// The pictures, until there is a card to put them on.
    atlas: Option<gem_art::Atlas>, /// Frames that have been shown.
    shown: u32, /// Seconds the title has stood there and nobody has touched anything.
    #[cfg(target_arch = "wasm32")] still: f32, /// How long there has been a picture; a long frame counts for little.
    #[cfg(target_arch = "wasm32")] stood: f32, /// Whether the room behind the title is drawn. No menu lets it through, but by it the title finds out how finely to draw.
    #[cfg(target_arch = "wasm32")] room: bool,
}
/// So long nobody may have touched anything before the title keeps the page for something that is only wanted later.
#[cfg(target_arch = "wasm32")]
const STILL: f32 = 0.5;
/// Seconds from the first picture drawn until it is surely seen. A browser does not say when; on films of a slow tablet it took 1.1 to 1.4.
#[cfg(target_arch = "wasm32")]
const SEEN: f32 = 1.3;
struct Auto { paced: bool, until: f32, ran: f32, frames: u32, worst: f32, busy: f32,
    #[cfg(target_arch = "wasm32")] window: Option<BrowserWindow>,
    /// Somebody plays at their own screen: `--measure SECONDS`.
    #[cfg(not(target_arch = "wasm32"))] played: bool, #[cfg(not(target_arch = "wasm32"))] rate: f32, #[cfg(not(target_arch = "wasm32"))] stage: Option<Stage>, #[cfg(not(target_arch = "wasm32"))] script: Option<Script>, /// Not alone.
    #[cfg(not(target_arch = "wasm32"))] trial: Option<crate::trial::Trial> }

/// Time between submitted frames, using the browser's clock even when simulation time is capped.
#[cfg(any(test, target_arch = "wasm32"))]
struct BrowserWindow { warmup: Duration, playing_at: Option<Instant>, measured: Option<(Instant, Instant)> }

#[cfg(any(test, target_arch = "wasm32"))]
impl BrowserWindow {
    fn new(warmup: Duration) -> Self { Self { warmup, playing_at: None, measured: None } }

    fn frame(&mut self, now: Instant, playing: bool) -> Option<(Duration, Duration)> {
        if self.playing_at.is_none() && !playing { return None; }
        let playing_at = *self.playing_at.get_or_insert(now);
        if now.duration_since(playing_at) < self.warmup { return None; }
        if let Some((start, last)) = &mut self.measured {
            return Some((now.duration_since(*start), now.duration_since(std::mem::replace(last, now))));
        }
        self.measured = Some((now, now));
        None
    }
}

impl Auto {
    fn record(&mut self, now: Instant, dt: f32, playing: bool) {
        #[cfg(target_arch = "wasm32")]
        if let Some(window) = &mut self.window {
            if let Some((ran, gap)) = window.frame(now, playing) {
                self.ran = ran.as_secs_f32();
                self.worst = self.worst.max(gap.as_secs_f32());
                self.frames += 1;
                self.busy += now.elapsed().as_secs_f32();
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let counts = !self.played || playing;
        #[cfg(target_arch = "wasm32")]
        let counts = true;
        if counts { self.ran += dt; }
        self.frames += 1;
        if self.ran > 2. { self.worst = self.worst.max(dt); }
        self.busy += now.elapsed().as_secs_f32();
    }
}

impl App {
    fn frame(&mut self, el: &ActiveEventLoop) {
        // Told to close, the loop comes round once more: that is no picture of the game's.
        if el.exiting() { return; }
        let now = Instant::now();
        let gap = (now - self.last).as_secs_f32();
        let dt = gap.min(0.25);
        self.last = now;
        #[cfg(not(target_arch = "wasm32"))]
        let wall = SystemTime::now();
        #[cfg(not(target_arch = "wasm32"))]
        let slept = asleep(gap, wall.duration_since(std::mem::replace(&mut self.wall, wall)).map_or(0., |d| d.as_secs_f32()));
        #[cfg(target_arch = "wasm32")]
        help::listened(dt);
        #[cfg(all(feature = "diagnostics", target_arch = "wasm32"))]
        crate::diagnostics::first_startup_figures();
        let mut slot = self.gfx.borrow_mut();
        // The game stands still until there is a card to show it on again.
        #[cfg(target_arch = "wasm32")]
        if crate::card::card() != crate::card::Card::Here { *slot = None; }
        let gfx = match &mut *slot { Some(Ok(g)) => g, Some(Err(e)) => { fail(e); el.exit(); return; } None => return };
        #[cfg(target_arch = "wasm32")]
        {
            let g = &self.game;
            (gfx.unseen, gfx.yard) = (g.world.is_none() && self.stood < SEEN, g.yard_first());
            // The room behind the title comes when nobody waits for anything: the title seen, its figures and the long programs made.
            // Where there are no helpers it is built at once, for the first floor needs the same figures.
            self.room |= if self.shown == 0 { !help::coming() }
                else { !gfx.unseen && gem_matter::FIRST.iter().all(|f| gem_matter::is_made(*f)) && (!g.yard_first() || self.still > STILL && !gfx.owes()) };
            gfx.plain = !self.room;
            if self.shown == 0 && gfx.plain && g.world.is_none() { gfx.meanwhile(); }
        }
        // What the first picture shows is on its way: better the loading page than half a second of nothing for each figure.
        #[cfg(target_arch = "wasm32")]
        if self.shown == 0 && self.game.world.is_some() && help::coming() && let Some(f) = gem_matter::FIRST.iter().rev().find(|f| !gem_matter::is_made(**f)) {
            #[cfg(feature = "diagnostics")]
            let _early = gem_matter::startup::span("early-prepare");
            // Meanwhile what could wait is made, and then figures from the other end of the list.
            if !gfx.prepare() { gem_matter::plan(*f); }
            return;
        }
        gfx.gap = gap;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(w) = &self.window {
            // The window may have been carried to another screen.
            if self.screen.1.is_none_or(|t| t.elapsed().as_secs_f32() > 1.) { self.screen = (w.current_monitor().and_then(|m| m.refresh_rate_millihertz()).map_or(0., |m| m as f32 / 1000.), Some(now)); }
            let (waits, most) = crate::beat::wants(self.game.settings.rate, self.screen.0, !self.game.playing());
            gfx.waits(waits, if self.screen.0 > 75. { 2 } else { 1 });
            self.most = most;
            let shown = if let Some(a) = &self.auto && a.paced { (self.most, self.screen.0) = (a.rate, a.rate); false } else { waits && most == 0. };
            let most = self.most;
            if let Some(t) = &mut self.game.trace { (t.goal, t.by_screen) = (if shown { self.screen.0 } else { most }, shown); }
            let beat = |rate: f32| if rate > 0. { 1. / rate } else { 0. };
            (gfx.screen, gfx.cap) = (beat(self.screen.0), beat(most));
        }
        #[cfg(target_arch = "wasm32")]
        { gfx.held = self.held; }
        let Some(window) = &self.window else { return };
        #[cfg(not(target_arch = "wasm32"))]
        let size = drawn_at(window);
        #[cfg(target_arch = "wasm32")]
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 { let _ = self.output.note(gem_render::Frame::ZeroExtent); return; }

        // The large interface is already twice the size.
        gfx.hand(if self.hands.device == Device::Touch && self.game.settings.ui_scale < 2 { window.scale_factor() as f32 } else { 0. });
        let ui = gfx.ui_size(self.game.settings.ui_scale);
        let k = (ui.0 / size.width as f32, ui.1 / size.height as f32);
        #[cfg(target_arch = "wasm32")]
        { let (x, y) = crate::mouse::moved(); if self.grabbed && (x, y) != (0., 0.) { self.hands.turn(x, y); } }
        self.game.ui.finger = 40. * window.scale_factor() as f32 * k.1;
        self.game.ui.drawn = gfx.drawn();
        self.hands.read_fingers(&mut self.game.ui, k);
        for t in self.hands.tools.drain(..) { self.game.tool(t); }
        self.hands.playing = self.game.playing();
        if !self.hands.playing { self.hands.puts_back(); }
        self.hands.bow = self.game.playing() && self.game.world.as_ref().is_some_and(|w| w.player.weapon == gem_core::Weapon::Bow);
        self.hands.bow_left = self.hands.bow && self.game.world.as_ref().is_some_and(|w| w.player.weapon_hand() == gem_core::wield::Hand::Left);
        (self.hands.bars, self.hands.empties) = self.game.fewer();
        self.game.ui.raised = self.hands.raised();
        self.game.ui.throw_force = self.hands.throw_force();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(a) = &mut self.auto {
            if let Some(w) = &mut self.game.world && !a.played && let Some(stage) = a.stage && a.ran as u32 != (a.ran + dt) as u32 { stage.tend(w); }
            if let Some(script) = &mut a.script && self.game.world.is_some() {
                let [blow, turn] = script.until(now, &mut self.hands, &self.game.settings);
                if let Some(t) = &mut self.game.trace { if let Some(b) = blow { t.blow(b); } if let Some(at) = turn { t.turn(at); } }
            }
        }
        let (input, mut press, look) = self.hands.take(dt, &self.game.settings);
        #[cfg(not(target_arch = "wasm32"))]
        { self.game.ui.pad = self.desk.place.pad().unwrap_or(self.hands.pad_kind); }
        // Whoever wakes the machine up, or has lost their pad, is not ready.
        // A browser stops a page by itself, and is slow to begin: there it would only be in the way.
        #[cfg(not(target_arch = "wasm32"))]
        if (slept || std::mem::take(&mut self.hands.pad_lost)) && self.game.world.is_some() && self.by_hand() { self.game.paused = true; self.hands.let_go(); self.game.lost_focus(); }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = &mut self.game.trace { t.begin(now, gap, input.attack, self.game.world.is_some() && self.hands.playing); }
        press.pointer = self.hands.mouse.map(|m| (m.0 * k.0, m.1 * k.1)).filter(|_| !self.grabbed);
        self.game.frame(dt, &crate::game::Hands { input, look, press, device: self.hands.device, ui, to_ui: &|x, y, h| gfx.to_ui(x, y, h), key_name: &keys::name });
        gfx.bow_focus(self.game.playing() && self.hands.bow_focus());

        // The mouse belongs to the game only while there is something to look at with it.
        let want = self.focused && self.by_hand() && self.game.playing() && !self.game.ui.packing() && self.hands.device != Device::Touch;
        #[cfg(target_arch = "wasm32")]
        if self.grabbed && want && web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.pointer_lock_element().is_none()) && self.tried.is_none_or(|t| t.elapsed().as_secs_f32() > 1.) {
            // The browser took it back, which is what Escape does there.
            self.grabbed = false;
            if self.locked { self.locked = false; self.game.paused = true; }
        } else if self.grabbed && self.tried.is_none_or(|t| t.elapsed().as_secs_f32() > 0.2) { self.locked = web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.pointer_lock_element().is_some()); }
        if want != self.grabbed && self.tried.is_none_or(|t| t.elapsed().as_secs_f32() > 0.25 || !want) {
            self.tried = Some(Instant::now());
            self.grabbed = if want {
                #[cfg(target_arch = "wasm32")]
                { crate::mouse::lock(); true }
                #[cfg(not(target_arch = "wasm32"))]
                { window.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined)).is_ok() }
            } else { let _ = window.set_cursor_grab(CursorGrabMode::None); false };
            window.set_cursor_visible(!self.grabbed);
        }

        let by_hand = self.by_hand();
        let g = &mut self.game;
        for a in &g.asks { match a {
            Ask::Exit => el.exit(),
            Ask::Sound(n) => self.sound.ui(*n),
            Ask::Settings => {}
            Ask::Print(t) => log(t),
            // The desk reads the records, where what was done without anybody listening stands as well.
            Ask::Deed(_) | Ask::Which { .. } | Ask::Score { .. } | Ask::Today | Ask::Visit(_) | Ask::Party(_) | Ask::Market(_) => {}
        } }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(here) = g.asks.iter().find_map(|a| if let Ask::Which { here } = a { Some(*here) } else { None }) { self.desk.which(here, g); }
            if g.asks.contains(&Ask::Today) { let day = self.desk.today(); g.today(day); }
            let covered = self.desk.covered;
            let told = self.desk.frame(dt, g);
            let n = g.asks.len();
            self.friends.frame(&told, &mut self.desk, g);
            for a in &g.asks {
                if let Ask::Market(action) = a { self.desk.place.market_do(action.clone()); }
            }
            if let Some(market) = self.desk.place.market_view().filter(|m| **m != g.ui.market) { g.ui.market.clone_from(market); }
            // What has been said by now is written down; this is what they have to say.
            for a in &g.asks[n..] { if let Ask::Print(t) = a { log(t); } }
            // Nor to a window of the shop's own that comes up over the game.
            if self.desk.covered && !covered && g.world.is_some() && by_hand { g.paused = true; self.hands.let_go(); g.lost_focus(); }
        }
        if g.settings.fullscreen != self.full { self.full = g.settings.fullscreen; window.set_fullscreen(self.full.then_some(Fullscreen::Borderless(None))); }
        self.sound.speech(if g.in_channel() { None } else { g.speech() });
        if !g.far.is_empty() { g.far.extend_from_slice(&g.events); }
        let (world, view, _, events) = g.picture();
        let (view, events) = if g.in_channel() { (view, events) } else { (g.shown_view(), if g.far.is_empty() { events } else { &g.far[..] }) };
        self.sound.frame(world, view, events, g.paused, if by_hand { g.settings.volume } else { 0. }, g.settings.music, dt);
        (gfx.lens, gfx.shown) = (g.lens(), g.shown());
        #[cfg(target_arch = "wasm32")]
        { gfx.idle = self.still > STILL; }
        #[cfg(target_arch = "wasm32")]
        if !self.held { gfx.card = self.clock.get_or_insert_with(crate::card::Clock::new).begin(); }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = &mut g.trace { t.render(); }
        #[cfg(feature = "diagnostics")]
        let (render, injected) = (Instant::now(), self.recorder.injected());
        #[cfg(not(feature = "diagnostics"))]
        let injected: Option<gem_render::Frame> = None;
        let result = {
            #[cfg(all(feature = "diagnostics", target_arch = "wasm32"))]
            let _frame = gem_matter::startup::span("render-frame");
            injected.map_or_else(|| g.draws(gfx, dt), Ok)
        };
        #[cfg(target_arch = "wasm32")]
        if let Some(c) = &mut self.clock { c.end(); }
        let outcome = match result { Ok(f) => f, Err(e) => { fail(&e); el.exit(); return; } };
        let handoff = self.output.note(outcome);
        #[cfg(feature = "diagnostics")]
        self.recorder.frame(g, gfx, &self.output, outcome, press, self.hands.device, ui, input.attack, self.grabbed, now, render);
        #[cfg(not(target_arch = "wasm32"))]
        if !outcome.submitted() && let Some(t) = &mut g.trace { t.skipped(outcome); }
        if let Err(e) = handoff { fail(e); el.exit(); return; }
        if !outcome.submitted() { return; }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = &mut g.trace { t.submitted(); if self.auto.as_ref().is_some_and(|a| a.paced) { gfx.card_done(); t.done(); } t.end(); }
        if let Some((kind, seconds)) = gfx.pour() { self.sound.pour(kind, seconds); }
        #[cfg(target_arch = "wasm32")]
        {
            gfx.work = now.elapsed().as_secs_f32();
            if handoff == Ok(true) { uncover(); }
            // What could wait, one a frame. Then the figures, if nobody else is building them: a little of one in every frame.
            let more = {
                #[cfg(feature = "diagnostics")]
                let _prepare = gem_matter::startup::span("after-submit-prepare");
                self.shown < 2 || !g.ui.taken && gfx.prepare()
            };
            self.stood += dt.min(0.1);
            // The land's longest programs are made while somebody only looks at the title, for each keeps the page a while: never while
            // something is chosen, and none for who goes on below.
            if more || gfx.unseen || !g.yard_next() || !self.hands.fingers.is_empty() { self.still = 0.; } else { self.still += dt.min(0.05); }
            // What the page makes itself is a little of every frame and lasts a minute on a slow machine: that is no excuse.
            gfx.loading = more || help::coming() && !gem_matter::all_made();
            if (self.shown < 2 || !more) && !help::coming() {
                #[cfg(feature = "diagnostics")]
                let _figures = gem_matter::startup::span("figure-sliced");
                let from = Instant::now();
                gem_matter::warm_while(|| from.elapsed() < Duration::from_millis(4));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        { gfx.loading = !gem_matter::all_made(); }
        if let Some(f) = gfx.found() { g.keep_step(f); }
        self.shown = self.shown.saturating_add(1);

        if let Some(a) = &mut self.auto {
            if !a.until.is_finite() { return; }
            #[cfg(not(target_arch = "wasm32"))]
            let playing = self.hands.playing;
            #[cfg(target_arch = "wasm32")]
            let playing = g.playing();
            a.record(now, dt, playing);
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(t) = &mut a.trial { for s in t.frame(gap, now.elapsed().as_secs_f32(), g) { log(&s); } }
            if a.ran > a.until {
                #[cfg(not(target_arch = "wasm32"))]
                { self.ran_on = gfx.info(); if let Some(t) = &mut a.trial { log(&t.sums_up(g)); } }
                #[cfg(not(target_arch = "wasm32"))]
                let window = "";
                #[cfg(target_arch = "wasm32")]
                let window = if a.window.is_some() { "window " } else { "" };
                log(&format!("autoplay: {window}{} frames in {:.1}s, {:.2} ms of work each, worst gap {:.1} ms | {}", a.frames, a.ran, a.busy * 1000. / a.frames as f32, a.worst * 1000., gfx.info()));
                if let Some(w) = &g.world { log(&format!("autoplay: seed {} depth {} {:?} gems {} lives {}", w.seed, w.depth, w.phase, w.player.gems, w.player.lives)); }
                if cfg!(target_arch = "wasm32") { a.until = f32::INFINITY; } else { el.exit(); } // A page cannot close itself: the bot plays on, and never asks for the mouse.
            }
        }
    }

}

/// Whether the page is on a phone or a tablet: its screen is dense and its card is small, whether or not a finger has touched it yet.
#[cfg(target_arch = "wasm32")]
fn held() -> bool {
    let Some(w) = web_sys::window() else { return false };
    let named = w.navigator().user_agent().is_ok_and(|a| ["Android", "iPhone", "iPad"].iter().any(|k| a.contains(k)));
    named || w.match_media("(pointer: coarse)").ok().flatten().is_some_and(|m| m.matches())
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        let again = crate::card::card() == crate::card::Card::Back;
        #[cfg(not(target_arch = "wasm32"))]
        let again = false;
        let again = again || self.output.rebuild;
        if self.window.is_some() && !again { return; }
        self.output.rebuild = false;
        self.output.generation += 1;
        // An older asynchronous open can only populate its own slot.
        if again { self.gfx = Slot::default(); }
        let attrs = Window::default_attributes().with_title("Gem Dungeon");
        #[cfg(not(target_arch = "wasm32"))]
        let attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(1280., 720.)).with_min_inner_size(winit::dpi::LogicalSize::new(480., 270.)).with_visible(false).with_window_icon(icon());
        #[cfg(target_arch = "wasm32")]
        let attrs = {
            use wasm_bindgen::JsCast;
            use winit::platform::web::WindowAttributesExtWebSys;
            let canvas = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("game")).and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok());
            attrs.with_canvas(canvas).with_prevent_default(true).with_focusable(true)
        };
        let window = match &self.window {
            Some(w) => w.clone(),
            None => match el.create_window(attrs) { Ok(w) => Arc::new(w), Err(e) => { fail(&e.to_string()); el.exit(); return; } },
        };
        #[cfg(target_arch = "wasm32")]
        { if again { crate::card::taken(); } else { crate::card::listen(); } }
        self.window = Some(window.clone());
        let slot = self.gfx.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let paced = self.auto.as_ref().is_some_and(|a| a.paced);
        #[cfg(target_arch = "wasm32")]
        let paced = false;
        let found = self.game.kept_step();
        let atlas = self.atlas.take().unwrap_or_else(gem_art::Atlas::first);
        let make = async move {
            #[cfg(all(feature = "diagnostics", target_arch = "wasm32"))]
            let _open = gem_matter::startup::span("renderer-open");
            #[cfg(target_arch = "wasm32")]
            let (instance, surface) = crate::card::open(&window, flag("webgl").is_some(), flag("webgpu").is_some()).await;
            #[cfg(not(target_arch = "wasm32"))]
            let (instance, surface) = {
                let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
                desc.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL;
                let i = wgpu::Instance::new(desc.with_env());
                let s = i.create_surface(window.clone());
                (i, s)
            };
            #[cfg(not(target_arch = "wasm32"))]
            let size = drawn_at(&window);
            #[cfg(target_arch = "wasm32")]
            let size = window.inner_size();
            let made = match surface {
                // A window that nobody sees is not taken away from whoever draws it: half a second went by for every picture. Paced, the
                // pictures are drawn as ever, but into one of their own.
                Ok(_) if paced => { let (w, h, px) = Ui::sheet(); Renderer::with_atlas(&instance, None, size.width.max(1), size.height.max(1), (w, h, &px), atlas).await }
                Ok(s) => { let (w, h, px) = Ui::sheet(); Renderer::with_atlas(&instance, Some(s), size.width.max(1), size.height.max(1), (w, h, &px), atlas).await.map(|mut r| { if let Some(f) = found { r.recall(f); } r }) }
                Err(e) => Err(e.to_string()),
            };
            *slot.borrow_mut() = Some(made);
            window.set_visible(true);
            window.request_redraw();
        };
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(make);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(make);
        self.last = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        #[cfg(target_arch = "wasm32")]
        if matches!(e, WindowEvent::KeyboardInput { .. } | WindowEvent::CursorMoved { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::Touch(_)) { self.still = 0.; }
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) if flag("size").is_none() => if let Some(Ok(g)) = &mut *self.gfx.borrow_mut() { if s.width > 0 && s.height > 0 { g.resize(s.width, s.height); } },
            WindowEvent::Occluded(o) => { self.hidden = o; if o { self.hands.let_go(); self.game.lost_focus(); self.game.leave(); } }
            WindowEvent::Focused(on) => {
                self.focused = on;
                if on { return; }
                self.hands.let_go();
                self.game.lost_focus();
                // Nobody should lose a life to a chat window.
                if self.game.world.is_some() && self.by_hand() { self.game.paused = true; }
                self.game.leave();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(k) = event.physical_key else { return };
                let down = event.state == ElementState::Pressed;
                if down { self.sound.start(); }
                if down && !event.repeat && (k == KeyCode::F11 || k == KeyCode::Enter && self.hands_alt()) { self.game.settings.fullscreen = !self.game.settings.fullscreen; return; }
                // The inspector's keys, where there is one. Alt with one of them is the system's.
                if down && !event.repeat && !self.hands_alt() && let Some(t) = keys::tool(k, self.hands.holds(KeyCode::ShiftLeft) || self.hands.holds(KeyCode::ShiftRight)) && self.game.tool(t) { return; }
                self.hands.key(k, down, event.repeat, &self.game.settings, self.game.ui.listening());
            }
            WindowEvent::CursorMoved { position: p, .. } => self.hands.point(p.x as f32, p.y as f32),
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                if down { self.sound.start(); }
                #[cfg(not(target_arch = "wasm32"))]
                if down && button == MouseButton::Left && let Some(t) = &mut self.game.trace { t.blow(Instant::now()); }
                let play = self.game.playing() && !self.game.ui.packing();
                match button { MouseButton::Left => self.hands.click_here(0, down, play), MouseButton::Right => self.hands.click_here(1, down, play), _ => {} }
            }
            WindowEvent::MouseWheel { delta, .. } => self.hands.scroll(match delta { MouseScrollDelta::LineDelta(_, y) => y, MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60. }),
            WindowEvent::Touch(t) => { self.sound.start(); self.hands.finger(t.id, t.location.x as f32, t.location.y as f32, t.phase); }
            WindowEvent::RedrawRequested => self.frame(el),
            _ => {}
        }
    }

    /// On the web `mouse` hears it instead.
    #[cfg(not(target_arch = "wasm32"))]
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, e: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = e { if self.grabbed { if let Some(t) = &mut self.game.trace { t.turn(Instant::now()); } self.hands.turn(delta.0 as f32, delta.1 as f32); } }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        if crate::card::card() == crate::card::Card::Back { self.output.rebuild = true; }
        if self.output.rebuild {
            #[cfg(target_arch = "wasm32")] { self.clock = None; }
            self.resumed(el);
        }
        // A window nobody can see is never asked to paint, and the self-test runs in one.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(a) = self.auto.as_ref().filter(|a| !a.played || a.script.is_some()) {
            if !a.paced { std::thread::sleep(Duration::from_millis(5)); }
            else if let Some(wait) = self.beat.due(self.began.elapsed().as_secs_f64(), a.rate) { el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_secs_f64(wait))); return; }
            el.set_control_flow(ControlFlow::Poll);
            self.frame(el);
            return;
        }
        // Out of sight, the game need not spin.
        if self.hidden { el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(100))); self.last = Instant::now(); return; }
        el.set_control_flow(ControlFlow::Wait);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(wait) = self.beat.due(self.began.elapsed().as_secs_f64(), self.most) { el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_secs_f64(wait))); return; }
        if let Some(w) = &self.window { w.request_redraw(); }
    }

    /// On the web: the page is going, and nothing more may be said to it.
    fn suspended(&mut self, _: &ActiveEventLoop) { self.hands.let_go(); self.game.lost_focus(); self.game.leave(); }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.game.leave();
        #[cfg(not(target_arch = "wasm32"))]
        if !self.game.lab { self.desk.send(&self.game); }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = self.game.trace.take() {
            let to = flag("trace").filter(|f| !f.is_empty());
            let done = match &to {
                Some(f) => { let mut all = format!("Gem Dungeon {}\r\n{}\r\n{}\r\n", env!("GEM_VERSION"), self.ran_on, t.words().replace('\n', "\r\n")).into_bytes(); t.write(&mut all).and_then(|_| std::fs::write(f, all)) }
                None => t.write(&mut std::io::stderr().lock()),
            };
            if let Err(e) = done { eprintln!("Could not write frame trace: {e}"); }
        }
    }
}
impl App {
    /// Whether somebody sits at it, and not the bot.
    fn by_hand(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        { self.auto.as_ref().is_none_or(|a| a.played && a.script.is_none()) }
        #[cfg(target_arch = "wasm32")]
        { self.auto.is_none() }
    }
}
impl App { fn hands_alt(&self) -> bool { self.hands.holds(KeyCode::AltLeft) || self.hands.holds(KeyCode::AltRight) } }

#[cfg(not(target_arch = "wasm32"))]
fn icon() -> Option<winit::window::Icon> { let (w, h, px) = crate::icon(); winit::window::Icon::from_rgba(px, w, h).ok() }

/// `--name value` on the desktop, `?name=value` on the web.
fn flag(name: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    { let mut a = std::env::args().skip_while(|a| a.strip_prefix("--") != Some(name)); a.next()?; Some(a.next().unwrap_or_default()) }
    #[cfg(target_arch = "wasm32")]
    { let q = web_sys::window()?.location().search().ok()?; q.trim_start_matches('?').split('&').find_map(|p| { let (k, v) = p.split_once('=').unwrap_or((p, "")); (k == name).then(|| v.to_string()) }) }
}
/// How large the picture is: the window, or `--size WxH` for one that nobody sees.
#[cfg(not(target_arch = "wasm32"))]
fn drawn_at(w: &Window) -> winit::dpi::PhysicalSize<u32> {
    flag("size").and_then(|s| { let (w, h) = s.split_once('x')?; Some(winit::dpi::PhysicalSize::new(w.parse().ok()?, h.parse().ok()?)) }).unwrap_or_else(|| w.inner_size())
}
/// Seconds between two frames that nobody waits through at a machine that is awake.
#[cfg(not(target_arch = "wasm32"))]
const NAP: f32 = 5.;
/// Whether the machine was asleep between two frames. One clock may have stood still meanwhile, so both are asked.
#[cfg(not(target_arch = "wasm32"))]
fn asleep(clock: f32, wall: f32) -> bool { clock.max(wall) > NAP }
#[cfg(not(target_arch = "wasm32"))]
fn arguments() -> Vec<String> { std::env::args().skip(1).collect() }
fn log(s: &str) {
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&s.into());
    #[cfg(not(target_arch = "wasm32"))]
    println!("{s}");
}
/// The loading page goes when there is something behind it.
#[cfg(target_arch = "wasm32")]
fn uncover() { if let Some(e) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("load")) { e.set_class_name("gone"); } }

/// Figures built beside the page. Its helpers are this same program in workers of the browser's: `index.html` starts them, asks each
/// for every so-manieth figure and hands over what comes. Where there are none, the page does it by itself.
#[cfg(target_arch = "wasm32")]
mod help {
    use std::cell::Cell;
    use wasm_bindgen::prelude::wasm_bindgen;
    /// How long the helpers may be silent before they are given up. What still comes from them is welcome.
    const PATIENCE: f32 = 1.5;
    // Seconds since the last word of theirs, while there are any.
    thread_local! { static SILENT: Cell<Option<f32>> = const { Cell::new(None) }; }
    /// Whether figures are still being built elsewhere.
    pub fn coming() -> bool { SILENT.get().is_some_and(|t| t < PATIENCE) }
    /// Every frame: the page has listened for another `dt`. A frame that took long counts for little, as it kept the page from hearing them.
    pub fn listened(dt: f32) { SILENT.set(SILENT.get().map(|t| t + dt)); }
    /// The page has helpers at work, or no longer has.
    #[wasm_bindgen]
    pub fn helped(yes: bool) { SILENT.set(yes.then_some(0.)); }
    /// In a helper: the figure that is wanted `n`th. None when there are no more.
    #[wasm_bindgen]
    pub fn figure(n: usize) -> Option<Vec<u8>> { gem_matter::in_order().nth(n).map(gem_matter::parcel::pack) }
    /// In the page: one has come.
    #[wasm_bindgen]
    pub fn figure_made(bytes: &[u8]) {
        {
            #[cfg(feature = "diagnostics")]
            let _parcel = gem_matter::startup::span("figure-helper-unpack");
            if gem_matter::parcel::unpack(bytes).is_some() && SILENT.get().is_some() { helped(true); }
        }
        #[cfg(feature = "diagnostics")]
        crate::diagnostics::first_startup_figures();
    }
}

/// The one failure a player can meet: no graphics device good enough.
fn fail(why: &str) {
    log(&format!("Gem Dungeon cannot start: {why}"));
    #[cfg(target_arch = "wasm32")]
    if let Some(d) = web_sys::window().and_then(|w| w.document()) {
        let (Some(load), Some(note)) = (d.get_element_by_id("load"), d.get_element_by_id("note")) else { return };
        load.set_class_name("lost");
        let message = match why {
            "graphics device lost, restart the game" => "Graphics device lost. Reload the game. Code device-lost",
            "could not restore the graphics surface" => "The display could not be restored. Reload the game. Code surface-lost",
            _ => "The game could not start graphics. Check hardware acceleration and reload. Code graphics",
        };
        note.set_text_content(Some(message));
    }
}

pub fn run() {
    // A helper of the page's is only asked for figures.
    #[cfg(target_arch = "wasm32")]
    if web_sys::window().is_none() { return; }
    #[cfg(all(feature = "diagnostics", target_arch = "wasm32"))]
    if flag("startup-timing").is_some() && let Some(clock) = web_sys::window().and_then(|w| w.performance()) {
        crate::diagnostics::start_startup_timing(clock);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if crate::aside::asked(&arguments()) { return; }
    let el = EventLoop::new().expect("an event loop");
    #[cfg(not(target_arch = "wasm32"))]
    for _ in 0..3 { std::thread::spawn(|| gem_matter::warm(Duration::MAX)); }
    let atlas = {
        #[cfg(all(feature = "diagnostics", target_arch = "wasm32"))]
        let _atlas = gem_matter::startup::span("atlas");
        gem_art::Atlas::first()
    };
    #[cfg(not(target_arch = "wasm32"))]
    let measured = flag("measure");
    #[cfg(target_arch = "wasm32")]
    let measured: Option<String> = None;
    let auto = flag("autoplay").or_else(|| measured.clone()).map(|s| Auto { paced: flag("paced").is_some(), until: s.parse().unwrap_or(if measured.is_some() { 30. } else { 20. }), ran: 0., frames: 0, worst: 0., busy: 0.,
        #[cfg(target_arch = "wasm32")]
        window: flag("warmup").and_then(|s| Duration::try_from_secs_f32(s.parse().ok()?).ok()).map(BrowserWindow::new),
        #[cfg(not(target_arch = "wasm32"))] played: measured.is_some(), #[cfg(not(target_arch = "wasm32"))] rate: flag("paced").and_then(|s| s.parse().ok()).unwrap_or(60.),
        #[cfg(not(target_arch = "wasm32"))] stage: flag("in").and_then(|s| Stage::named(&s)), #[cfg(not(target_arch = "wasm32"))] script: flag("hands").map(|_| Script::new(Instant::now())),
        #[cfg(not(target_arch = "wasm32"))] trial: crate::trial::Trial::asked(&arguments()).then(|| crate::trial::Trial::new(flag("seed").and_then(|s| s.parse().ok()).unwrap_or(7))) });
    let store = if auto.is_some() { Store::Nowhere } else { Store::open() };
    #[cfg(not(target_arch = "wasm32"))]
    let mut desk = Desk::new(platform::start(&arguments()), env!("GEM_VERSION"));
    #[cfg(not(target_arch = "wasm32"))]
    desk.begin(&store);
    let mut game = Game::new(&atlas, store);
    #[cfg(not(target_arch = "wasm32"))]
    desk.ask(&mut game);
    // `--lab [seed]`: the room for trying things in, with the inspector open; `--lab-room NAME`: one of the dungeon's own (see `scene::Place::name`); `--lab-scene TEXT`: one that was kept, as it was printed. `--inspect`: the same panel in any run. F1 shuts it and opens it.
    if flag("inspect").is_some() { game.inspect(true); }
    // Runs begin in the yard above. `--dungeon`: on the first floor, as a run that plays by itself does unless `--yard` is asked for.
    game.hub = if auto.is_some() { flag("yard").is_some() || flag("in").as_deref() == Some("yard") } else { flag("dungeon").is_none() };
    // Interactive runs share the same connected world on every platform.
    game.breaks = (auto.is_none() || game.hub || flag("breaks").is_some()) && flag("no-breaks").is_none();
    #[cfg(target_arch = "wasm32")]
    { game.signs = 2; }
    let room = flag("lab-room").and_then(|s| gem_core::scene::Place::named(&s));
    if flag("lab-scene").is_some_and(|t| game.lab_scene(&t)) { game.inspect(true); }
    else if let Some(what) = room {
        game.lab_place(flag("lab").or_else(|| flag("seed")).and_then(|s| s.parse().ok()).unwrap_or(5), what);
        game.inspect(true);
    } else if let Some(s) = flag("lab") {
        game.lab(s.parse().ok().or_else(|| flag("seed")?.parse().ok()).unwrap_or(5));
        game.inspect(true);
    } else if auto.is_some() {
        #[cfg(not(target_arch = "wasm32"))]
        let (alone, trial) = (auto.as_ref().is_some_and(|a| a.played || a.script.is_some()), crate::trial::Trial::asked(&arguments()));
        #[cfg(target_arch = "wasm32")]
        let (alone, trial) = (false, false);
        if !alone { game.bot = Some(Bot::new(true)); }
        // Theirs to read, and nothing of theirs to write: how they have set the mouse, the picture and the sound.
        #[cfg(not(target_arch = "wasm32"))]
        if measured.is_some() { game.settings = crate::game::settings_from(&Store::open().get("settings")); }
        // Two who try it out together start when both are there.
        if !trial { game.start(Delver::ALL[0], Some(flag("seed").and_then(|s| s.parse().ok()).unwrap_or(7))); }
    }
    // `--sharp N`, `--quality N`, `--prefer N`, `--rate N`: as if the player had chosen it, for what plays by itself has no settings of its own.
    for (name, to) in [("sharp", &mut game.settings.sharp), ("quality", &mut game.settings.quality), ("prefer", &mut game.settings.prefer), ("rate", &mut game.settings.rate)] { if let Some(n) = flag(name).and_then(|s| s.parse().ok()) { *to = n; } }
    #[cfg(not(target_arch = "wasm32"))]
    if auto.as_ref().is_some_and(|a| a.stage.is_some_and(Stage::staged)) { let seed = flag("seed").and_then(|s| s.parse().ok()).unwrap_or(5); game.lab(seed); }
    let full = false;
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("GEM_FRAME_TRACE").as_deref() == Ok("1") || flag("trace").is_some() { game.trace = Some(Box::new(crate::trace::Trace::new())); }
    #[allow(unused_mut)]
    let mut app = App {
        output: Default::default(),
        #[cfg(feature = "diagnostics")] recorder: crate::diagnostics::Recorder::new(flag("diagnostic-fault")),
        window: None, gfx: Slot::default(), game, sound: Sound::new(), hands: Hands::new(), last: Instant::now(), #[cfg(not(target_arch = "wasm32"))] wall: SystemTime::now(), hidden: false, full, focused: true, grabbed: false, tried: None, #[cfg(target_arch = "wasm32")] locked: false, #[cfg(target_arch = "wasm32")] held: held(), #[cfg(target_arch = "wasm32")] clock: None, auto, #[cfg(not(target_arch = "wasm32"))] ran_on: String::new(), atlas: Some(atlas), shown: 0, #[cfg(target_arch = "wasm32")] still: 0., #[cfg(target_arch = "wasm32")] stood: 0., #[cfg(target_arch = "wasm32")] room: false,
        #[cfg(not(target_arch = "wasm32"))] desk, #[cfg(not(target_arch = "wasm32"))] friends: crate::friends::Friends::new(&arguments()),
        #[cfg(not(target_arch = "wasm32"))] beat: Default::default(), #[cfg(not(target_arch = "wasm32"))] most: 0., #[cfg(not(target_arch = "wasm32"))] began: Instant::now(), #[cfg(not(target_arch = "wasm32"))] screen: (0., None),
    };
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        if web_sys::window().is_some_and(|w| w.navigator().max_touch_points() > 0) && app.game.settings.touch_controls { app.hands.device = Device::Touch; }
        crate::mouse::listen();
        el.spawn_app(app);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if app.game.settings.touch_controls { app.hands.device = Device::Touch; }
        if let Err(e) = el.run_app(&mut app) { fail(&e.to_string()); }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_machine_that_slept_is_noticed_by_either_clock() {
        assert_eq!([(0.016, 0.016), (0.4, 0.4), (0.016, 3600.), (3600., 3600.), (0.016, 0.)].map(|(a, b)| super::asleep(a, b)), [false, false, true, true, false]);
    }

    #[test]
    fn browser_window_excludes_warmup_and_keeps_real_gaps() {
        use super::{BrowserWindow, Duration, Instant};
        let start = Instant::now();
        let ms = Duration::from_millis;
        let mut sample = BrowserWindow::new(ms(1000));
        assert_eq!(sample.frame(start, false), None);
        assert_eq!(sample.frame(start + ms(2000), true), None);
        assert_eq!(sample.frame(start + ms(2800), true), None);
        assert_eq!(sample.frame(start + ms(3040), true), None);
        assert_eq!(sample.frame(start + ms(3060), true), Some((ms(20), ms(20))));
        assert_eq!(sample.frame(start + ms(3580), true), Some((ms(540), ms(520))));
    }
}
