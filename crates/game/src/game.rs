//! The program without a window: the run, the menus over it, the clock between them, and what gets saved. The shell and
//! the headless captures both drive it, so what is filmed and tested is what is played.

use crate::store::Store;
use crate::tools::Tools;
use gem_core::bot::Bot;
use gem_core::map::MobKind;
use gem_core::tuning::DT;
use gem_core::*;
use gem_ui::{Action, Ctx, Device, Press, Settings, Ui, UiFrame};

/// What the player is doing with their hands this frame. The one-shot parts of `input` need be true for one frame only.
pub struct Hands<'a> {
    /// Movement in it is relative to the view: x to the right, y backwards.
    pub input: Input, /// How far the view turned: right and up, in radians.
    pub look: (f32, f32), pub press: Press, pub device: Device,
    pub ui: (f32, f32), pub to_ui: &'a dyn Fn(f32, f32, f32) -> (f32, f32), pub key_name: &'a dyn Fn(u16) -> String,
}
/// What only the shell can do.
#[derive(Clone, PartialEq, Debug)]
pub enum Ask { Exit, Settings, Sound(u8), Deed(Deed), /// Something for whoever is at the keyboard to copy.
    Print(String) }

pub struct Game {
    pub world: Option<World>, pub ui: Ui, pub out: UiFrame, pub settings: Settings, pub records: Records, pub paused: bool,
    /// Everything that happened in this frame's steps.
    pub events: Vec<Event>, pub asks: Vec<Ask>, /// How far between the last two steps this frame falls.
    pub alpha: f32, pub view: View, /// Plays by itself when set.
    pub bot: Option<Bot>,
    store: Store, saved: String, pub(crate) time: f32, owed: f32, held: f32, pending: Input, over: bool, /// Something has happened that has to be written down, how much play since that was last done, and that there was no room.
    due: bool, since: f32, no_room: bool, /// A run begins in the yard above and not on the first floor. Off until the place above is worth finding.
    pub hub: bool, dives: u32, /// Gems of this run, as of the last frame.
    taken: i32, pub(crate) lab: bool, /// The inspector, and everything of the lab's.
    pub tools: Tools,
}

impl Game {
    pub fn new(atlas: &gem_art::Atlas, store: Store) -> Game {
        let saved = store.get("settings");
        let mut settings = settings_from(&saved);
        // Somebody who has asked their machine to hold still has asked us too.
        #[cfg(target_arch = "wasm32")]
        if saved.is_empty() { settings.calm = web_sys::window().and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten()).is_some_and(|m| m.matches()); }
        crate::keys::fill(&mut settings.keys);
        let saved = store.get("run");
        let (mut ui, kept) = (Ui::new(atlas), World::resume(&saved));
        if let Some(w) = &kept { ui.kept = format!("{}, {} {}", w.place().0, w.player.lives, if w.player.lives == 1 { "life" } else { "lives" }); }
        // What cannot be read is put aside, the last one only, for whoever may find out why. It is never a run again.
        if kept.is_none() && !saved.is_empty() {
            store.put("run", "");
            if !store.put("run-refused", &saved) { store.put("run-refused", ""); }
            ui.say("The run you left could not be read. You will have to begin another.");
        }
        let saved = if kept.is_some() { saved } else { String::new() };
        Game {
            world: None, ui, out: UiFrame::default(), settings, records: Records::from_text(&store.get("records")), paused: false, events: vec![], asks: vec![], alpha: 1., view: View::default(), bot: None,
            store, saved, time: 0., owed: 0., held: 0., pending: Input::default(), over: false, due: false, since: 0., no_room: false, hub: false, dives: 0, taken: 0, lab: false, tools: Tools::default(),
        }
    }

    pub fn start(&mut self, delver: Delver, seed: Option<u32>) {
        let seed = seed.unwrap_or_else(|| {
            let t = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
            ((t ^ t >> 29).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as u32 % 1_000_000
        });
        self.lab = false;
        // From the yard it is not a run until somebody goes down.
        if !self.hub { self.records.runs += 1; }
        self.records.counted = 0;
        self.records.last_delver = Some(delver);
        self.store.put("records", &self.records.to_text());
        self.enter(if self.hub { World::above_with(seed, delver, self.records.open) } else { World::new(seed, delver) });
    }
    fn enter(&mut self, w: World) {
        self.tools.rest();
        (self.dives, self.taken) = (w.ways.dives, w.stats.taken);
        self.view = View { yaw: w.player.face, pitch: w.save_look() };
        (self.world, self.paused, self.owed, self.held, self.over, self.pending) = (Some(w), false, 0., 0., false, Input::default());
        self.save();
    }
    /// The room for trying things in. It leaves no trace: no run is counted, and the one that is saved stays saved.
    pub fn lab(&mut self, seed: u32) {
        let mut w = World::lab_at(seed, self.tools.place);
        // What somebody has made of the bank they keep.
        if self.lab { w.lab_rows(self.world.as_ref().and_then(|w| w.trial())); }
        self.tools.seed = seed;
        self.lab_with(w);
    }
    pub(crate) fn lab_with(&mut self, mut w: World) {
        // The same floor again goes under another number, or the renderer would take it for the one it has already drawn on.
        if self.world.as_ref().is_some_and(|o| o.floor.seed == w.floor.seed) { w.floor.seed ^= 0x100_0000; }
        self.lab = true;
        self.enter(w);
    }
    /// Shelves for set-ups of the lab: none of them is a run, and no run is touched by them.
    pub(crate) fn keep_scene(&self, slot: usize, text: &str) { self.store.put(&format!("lab{}", slot + 1), text); }
    pub(crate) fn kept_scene(&self, slot: usize) -> String { self.store.get(&format!("lab{}", slot + 1)) }
    fn save(&mut self) {
        (self.due, self.since) = (false, 0.);
        if self.lab { return; }
        // At the title there is nothing to save, and what is saved stays: only `Quit` and the end of a run clear it.
        let Some(w) = &self.world else { return };
        self.saved = w.save();
        if self.store.put("run", &self.saved) { return; }
        // The start of the floor is a line or two. If there is no room for that either, nothing is better than what was there:
        // it is from before whatever has just happened.
        if !self.store.put("run", &w.checkpoint_now()) { self.store.put("run", ""); }
        if !std::mem::replace(&mut self.no_room, true) { self.ui.say("There is no room to keep all of this run. Leave, and you begin this floor again."); }
    }
    /// Writes the run down if it is time: see `keep`.
    fn save_due(&mut self) {
        self.due |= self.events.iter().any(|e| crate::keep::at_once(e.kind));
        if self.due || self.since >= crate::keep::EVERY || self.over && !self.saved.is_empty() { self.save(); }
    }

    pub fn playing(&self) -> bool { self.world.is_some() && !self.paused && !self.ui.wants_pointer() }

    pub fn frame(&mut self, dt: f32, hands: &Hands) {
        self.time += dt;
        self.events.clear();
        self.asks.clear();
        self.use_tools();
        let since = (self.tools.shown && self.may_look()).then(web_time::Instant::now);
        self.step(dt.min(0.1), hands);
        if let Some(w) = &mut self.world { self.ui.events(w, &self.events); }
        let panel = self.panel();
        let ctx = Ctx {
            w: hands.ui.0, h: hands.ui.1, time: self.time, dt, press: hands.press, device: hands.device, world: self.world.as_ref(), paused: self.paused, view: self.view, records: &self.records,
            can_resume: !self.saved.is_empty(), version: env!("CARGO_PKG_VERSION"), key_name: hands.key_name, to_screen: hands.to_ui, can_exit: cfg!(not(target_arch = "wasm32")), panel: panel.as_ref(), tools: self.may_look(),
        };
        let was = self.paused;
        for a in self.ui.frame(&ctx, &mut self.settings, &mut self.out) { self.act(a); }
        self.due |= self.paused && !was;
        self.save_due();
        if let Some(t) = since { self.tools.work += (t.elapsed().as_secs_f32() * 1000. - self.tools.work) * 0.05; }
    }

    fn step(&mut self, dt: f32, hands: &Hands) {
        let playing = self.playing();
        let Some(w) = &mut self.world else { return };
        if self.paused { return; }
        let view = &mut self.view;
        if playing && self.bot.is_none() && w.player.act != Act::Dead {
            view.yaw = (view.yaw + hands.look.0).rem_euclid(std::f32::consts::TAU);
            view.pitch = (view.pitch + hands.look.1).clamp(-1.2, 1.2);
        }
        // One-shot presses wait for the next step, however many frames that takes.
        let (h, p) = (&hands.input, &mut self.pending);
        if playing {
            let (s, c) = view.yaw.sin_cos();
            *p = Input {
                mx: -s * h.mx - c * h.my, my: c * h.mx - s * h.my, pitch: view.pitch, aim: Some(view.yaw + if hands.device == Device::Keyboard { 0. } else { assist(w, view.yaw) }), sprint: h.sprint, attack: p.attack | h.attack, shove: p.shove | h.shove, use_: p.use_ | h.use_, lamp: p.lamp | h.lamp,
                bar: p.bar | h.bar, mark: p.mark | h.mark, drop_key: p.drop_key | h.drop_key, next: p.next | h.next, prev: p.prev | h.prev, slot: if h.slot > 0 { h.slot } else { p.slot }, power: p.power | h.power,
            };
        } else { *p = Input::default(); }
        if self.lab { let mut p = std::mem::take(&mut self.pending); self.hand(&mut p); self.pending = p; }
        let (Some(w), p, view) = (&mut self.world, &mut self.pending, &mut self.view) else { return };
        // A blow that lands holds the world still for a moment.
        let clock = &mut self.tools;
        if clock.still {
            // Nothing moves but the head, or exactly one step is taken, whatever the frame was worth.
            (self.held, self.owed, self.alpha) = (0., 0., 1.);
            if clock.steps == 0 { return; }
            clock.steps -= 1;
            self.owed = DT;
        } else if self.held > 0. { self.held -= dt; return; } else { self.owed += dt / clock.slow as f32; }
        while self.owed >= DT {
            self.owed -= DT;
            if let Some(b) = &mut self.bot { *p = b.play(w); }
            let floor = (w.depth, w.cycle);
            if self.lab { self.tools.past.keep(w); }
            w.step(p);
            self.since += DT;
            // A new floor starts looking where its first room opens.
            if floor != (w.depth, w.cycle) { *view = View { yaw: w.player.face, pitch: 0. }; }
            if self.bot.is_some() {
                // The bot snaps; a head does not.
                let off = (w.player.face - view.yaw + 3. * std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                view.yaw = (view.yaw + off * (1. - (-9. * DT).exp())).rem_euclid(std::f32::consts::TAU);
                view.pitch *= 0.95;
            }
            *p = Input { mx: p.mx, my: p.my, aim: p.aim, pitch: p.pitch, sprint: p.sprint, power: h.power && self.bot.is_none(), ..Input::default() };
            for e in &w.events {
                self.held = self.held.max(match e.kind { Ev::Kill | Ev::Hurt => 0.07, Ev::Hit if e.n > 0. => 0.035, Ev::Boom | Ev::BossDead => 0.09, _ => 0. });
            }
            self.events.append(&mut w.events);
            if self.held > 0. { self.owed = 0.; break; }
        }
        self.alpha = (self.owed / DT).clamp(0., 1.);
        if self.held > 0. || self.tools.still { self.alpha = 1.; }

        if !self.lab && self.records.learnt.watch(w) { self.store.put("records", &self.records.to_text()); }
        if !self.lab && w.ways.above && (w.ways.dives != self.dives || w.ways.open & !self.records.open != 0) {
            if w.ways.dives != self.dives {
                // The one before is over: what was brought up from it is counted, and the next begins with nothing.
                self.records.gems_ever += (self.taken - self.records.counted).max(0) as u32;
                (self.dives, self.records.counted) = (w.ways.dives, w.stats.taken);
                self.records.runs += 1;
            }
            self.records.open |= w.ways.open;
            self.store.put("records", &self.records.to_text());
        }
        self.taken = w.stats.taken;
        let ended = !self.lab && matches!(w.phase, Phase::Won | Phase::Lost);
        if ended && !self.over {
            for d in self.records.finish(w) { self.asks.push(Ask::Deed(d)); self.ui.say(&format!("Deed done: {}", d.info().0)); }
            self.store.put("records", &self.records.to_text());
        }
        self.over = ended;
    }

    fn act(&mut self, a: Action) {
        // What is done from a menu happens between steps, and is as final.
        self.due |= matches!(a, Action::UseItem(_) | Action::Swap(..) | Action::Equip(_) | Action::Guess(_) | Action::FaceCrown | Action::ClimbOut | Action::ContinueCycle);
        match (a, &mut self.world) {
            // The lab only ever leads back to itself, or out.
            (Action::Start { .. }, Some(_)) if self.lab => self.again(),
            (Action::Start { delver, seed }, _) => self.start(delver, seed),
            (Action::Resume, _) => if let Some(w) = World::resume(&self.saved) { let runs = w.phase == Phase::Play; self.lab = false; self.enter(w); if runs { (self.held, self.alpha) = (crate::keep::BREATH, 1.); } },
            (Action::Pause(on), _) => self.paused = on,
            (Action::Quit, _) => {
                // Walking away from a run in progress ends it; the summary screen has already done so.
                self.world = None;
                self.paused = false;
                // The lab was never a run, and the one that is saved is still there.
                if std::mem::take(&mut self.lab) { return; }
                self.saved.clear();
                self.store.put("run", "");
            }
            (Action::Exit, _) => self.asks.push(Ask::Exit),
            (Action::SettingsChanged, _) => { crate::keys::fill(&mut self.settings.keys); self.store.put("settings", &settings_text(&self.settings)); self.asks.push(Ask::Settings); }
            (Action::ClearRecords, _) => { self.records = Records::default(); self.store.put("records", ""); }
            // The lab leaves no trace, not even of having been told.
            (Action::Told(line), _) => if !self.lab { self.records.learnt.told.push(line); self.store.put("records", &self.records.to_text()); },
            (Action::Sound(n), _) => self.asks.push(Ask::Sound(n)),
            (Action::UseItem(i), Some(w)) => { let e = w.use_item(i); if !e.is_empty() { self.ui.say(&e); } self.events.append(&mut w.events); }
            (Action::Swap(a, b), Some(w)) => w.swap(a, b),
            (Action::Equip(k), Some(w)) => { let e = w.equip(k); if !e.is_empty() { self.ui.say(&e); } }
            (Action::Guess(n), Some(w)) => { let e = w.guess(&n); self.ui.say(if e.is_empty() { "All three. They settle." } else { &e }); }
            (Action::FaceCrown, Some(w)) => { w.face_crown(); self.view = View { yaw: w.player.face, pitch: 0. }; }
            (Action::ClimbOut, Some(w)) => w.climb_out(),
            (Action::ContinueCycle, Some(w)) => { w.continue_cycle(); self.view = View { yaw: w.player.face, pitch: 0. }; }
            (_, None) => {}
        }
    }

    /// Leaving the program mid-run, or only looking away, keeps the run as it stands. The page may never be heard of again.
    pub fn leave(&mut self) { if self.due || self.since > 0. { self.save(); } }
}

/// Thumbs are not mice: a blow or a ball bends a few degrees towards whatever is nearly in front.
fn assist(w: &World, yaw: f32) -> f32 {
    let p = &w.player;
    let turn = |x: f32, y: f32| ((y - p.y).atan2(x - p.x) - yaw + 3. * std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    w.mobs.iter().filter(|m| m.fightable() && m.kind != MobKind::Keeper && (m.x - p.x).hypot(m.y - p.y) < 12.).map(|m| turn(m.x, m.y)).filter(|a| a.abs() < 0.12).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.)
}

fn settings_text(s: &Settings) -> String {
    let b = |v: bool| v as u8;
    format!("set1 volume={} music={} shake={} flashes={} toggle_sprint={} captions={} contrast={} scale={} fullscreen={} touch={} fov={} turn={} invert={} bob={} calm={} marks={} keys={}", s.volume, s.music, b(s.shake), b(s.flashes), b(s.toggle_sprint), b(s.captions), b(s.high_contrast), s.ui_scale, b(s.fullscreen), b(s.touch_controls), s.fov, s.sensitivity, b(s.invert_y), b(s.bob), b(s.calm), b(s.marks),
        s.keys.map(|k| k.to_string()).join(","))
}
fn settings_from(t: &str) -> Settings {
    let mut s = Settings::default();
    for (k, v) in t.split(' ').filter_map(|p| p.trim().split_once('=')) {
        let (n, on) = (v.parse::<f32>().ok().filter(|n| n.is_finite()), v == "1");
        match k {
            "volume" => s.volume = n.unwrap_or(s.volume).clamp(0., 1.), "music" => s.music = n.unwrap_or(s.music).clamp(0., 1.),
            "shake" => s.shake = on, "flashes" => s.flashes = on, "toggle_sprint" => s.toggle_sprint = on, "captions" => s.captions = on, "contrast" => s.high_contrast = on,
            "scale" => s.ui_scale = n.unwrap_or(1.).clamp(1., 2.) as u32, "fullscreen" => s.fullscreen = on, "touch" => s.touch_controls = on,
            "fov" => s.fov = n.unwrap_or(s.fov).clamp(70., 110.), "turn" => s.sensitivity = n.unwrap_or(s.sensitivity).clamp(0.2, 3.), "invert" => s.invert_y = on, "bob" => s.bob = on, "calm" => s.calm = on, "marks" => s.marks = on,
            "keys" => for (to, k) in s.keys.iter_mut().zip(v.split(',')) { *to = k.parse().unwrap_or(0); },
            _ => {}
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_survive_the_trip() {
        let s = Settings { volume: 0.25, shake: false, ui_scale: 2, captions: true, fov: 101., sensitivity: 0.4, invert_y: true, bob: false, calm: true, marks: false, keys: std::array::from_fn(|i| i as u16 + 3), ..Settings::default() };
        assert_eq!(settings_from(&settings_text(&s)), s);
        assert_eq!(settings_from("rubbish volume=NaN scale=900 keys=x"), Settings { ui_scale: 2, ..Settings::default() });
    }

    fn hands<'a>(input: Input, look: (f32, f32)) -> Hands<'a> { Hands { input, look, press: Press::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() } }
    #[test]
    fn forward_is_where_you_look() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.start(Delver::ALL[0], Some(7));
        for _ in 0..30 { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); }
        for turn in [0., 1.3, 1.9] {
            g.frame(1. / 60., &hands(Input::default(), (turn, 0.)));
            let yaw = g.view.yaw;
            for (mx, my, want) in [(0., -1., 0.), (1., 0., std::f32::consts::FRAC_PI_2)] {
                g.frame(1. / 60., &hands(Input { mx, my, ..Input::default() }, (0., 0.)));
                g.frame(1. / 60., &hands(Input { mx, my, ..Input::default() }, (0., 0.)));
                let p = &g.pending;
                let went = p.my.atan2(p.mx);
                assert!((went - yaw - want).cos() > 0.999, "looking {yaw}, pressed {mx},{my}, went {went}");
            }
        }
        g.frame(1. / 60., &hands(Input::default(), (0., 9.)));
        assert!(g.view.pitch <= 1.2);
    }

    /// What was found out and what was said outlive the program, from a run; and from the lab neither does.
    #[test]
    fn what_was_learnt_is_there_next_time() {
        use gem_matter::Stuff;
        let dir = std::env::temp_dir().join(format!("gem-dungeon-learn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let open = || Game::new(&gem_art::Atlas::load(), Store::Folder(dir.clone()));
        let burn = |g: &mut Game| {
            for i in 0..60 * 12 {
                let w = g.world.as_mut().unwrap();
                w.player.lives = 3;
                let (x, y) = (w.player.x, w.player.y);
                if i == 60 { w.lab_pour(Stuff::Oil, x, y); w.lab_light(x, y); }
                g.frame(1. / 60., &hands(Input::default(), (0., 0.)));
            }
        };
        let mut g = open();
        g.lab(5);
        burn(&mut g);
        assert_eq!(open().records.learnt, Default::default());
        let mut g = open();
        g.start(Delver::ALL[0], Some(7));
        burn(&mut g);
        let l = open().records.learnt;
        assert!(l.stuffs.contains(&Stuff::Oil) && l.met.contains(&(Stuff::Oil, Stuff::Ember)) && l.told("lamp_oil+ember"), "{l:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    struct Away(std::path::PathBuf);
    impl Away {
        fn new(name: &str) -> Away { let d = std::env::temp_dir().join(format!("gem-dungeon-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); Away(d) }
        fn open(&self) -> Game { Game::new(&gem_art::Atlas::load(), Store::Folder(self.0.clone())) }
        /// The program, started again, and gone on with; it was never told that it would stop.
        fn again(&self) -> Game { let mut g = self.open(); g.act(Action::Resume); g }
    }
    impl Drop for Away { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn play(g: &mut Game, frames: u32) { for _ in 0..frames { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); } }
    fn same(a: &Game, b: &Game) { assert_eq!(a.world.as_ref().unwrap().save_differs(b.world.as_ref().expect("there is a run to go on with")), None); }

    /// Whoever pulls the plug takes nothing back.
    #[test]
    fn nothing_is_undone_by_stopping() {
        let at = Away::new("undo");
        let mut g = at.open();
        g.start(Delver::ALL[0], Some(7));
        play(&mut g, 30);
        let w = g.world.as_mut().unwrap();
        w.lab_beast(MobKind::Rat, w.player.x + 1., w.player.y);
        w.lab_guard(w.player.x + 0.9, w.player.y, false);
        for m in &mut w.mobs { if m.kind == MobKind::Bonehand { m.mode = Mode::Chase; m.timer = 9.; } }
        let lives = w.player.lives;
        for _ in 0..60 * 30 { play(&mut g, 1); if g.world.as_ref().unwrap().player.lives < lives { break; } }
        assert_eq!(g.world.as_ref().unwrap().player.lives, lives - 1, "the guard hits");
        same(&g, &at.again());
        // A draught.
        g.world.as_mut().unwrap().player.items = vec![Item::Swiftness, Item::Bomb];
        g.act(Action::UseItem(0));
        play(&mut g, 1);
        assert_eq!(at.again().world.unwrap().player.items, [Item::Bomb]);
        // And at the end there is nothing to go back to, also while one is still falling.
        let w = g.world.as_mut().unwrap();
        w.player.lives = 1;
        w.player.gear = Default::default();
        w.player.ether = 0.;
        let mut fell = false;
        for _ in 0..60 * 60 {
            play(&mut g, 1);
            let w = g.world.as_ref().unwrap();
            if w.player.lives < 1 { fell = true; assert!(at.again().world.is_none(), "it can be got out of in {:?}", w.phase); }
            if w.phase == Phase::Lost { break; }
        }
        assert!(fell && g.world.as_ref().unwrap().phase == Phase::Lost);
        assert_eq!(at.open().store.get("run"), "");
    }

    #[test]
    fn a_run_goes_on_where_it_was_left() {
        let at = Away::new("left");
        let mut g = at.open();
        assert!(g.ui.kept.is_empty());
        g.start(Delver::ALL[0], Some(7));
        g.bot = Some(Bot::new(true));
        play(&mut g, 60 * 40);
        // Never told: no more than so much is gone.
        let (now, then) = (g.world.as_ref().unwrap().time, at.again().world.unwrap().time);
        assert!(then <= now && now - then <= crate::keep::EVERY + 0.1, "it is {now}, and {then} is kept");
        g.bot = None;
        play(&mut g, 60);
        g.leave();
        let o = at.open();
        assert!(o.ui.kept.starts_with("The Upper Galleries, "), "{}", o.ui.kept);
        let mut o = at.again();
        same(&g, &o);
        assert_eq!(o.view.yaw, g.world.as_ref().unwrap().player.face);
        assert_eq!(o.view.pitch, g.world.as_ref().unwrap().save_look());
        // It waits a moment, and says nothing of a floor that begins.
        play(&mut o, 20);
        same(&g, &o);
        play(&mut o, 60);
        assert!(o.world.as_ref().unwrap().time > g.world.as_ref().unwrap().time && !o.events.iter().any(|e| e.kind == Ev::FloorStart));
        // A run is counted once, and all of it, however often it was put away.
        let w = o.world.as_mut().unwrap();
        (w.stats.taken, w.phase) = (11, Phase::Crossroads);
        o.leave();
        let mut o = at.again();
        o.act(Action::ContinueCycle);
        play(&mut o, 1);
        assert_eq!((o.records.gems_ever, o.world.as_ref().unwrap().cycle), (0, 1));
        let mut o = at.again();
        o.world.as_mut().unwrap().phase = Phase::Crossroads;
        o.act(Action::ClimbOut);
        play(&mut o, 60);
        assert_eq!((o.records.gems_ever, o.records.escapes), (11, 1));
        assert!(at.again().world.is_none());
        o.act(Action::ContinueCycle);
        play(&mut o, 2);
        let mut o = at.again();
        let w = o.world.as_mut().expect("another time round");
        (w.stats.taken, w.phase) = (w.stats.taken + 3, Phase::Crossroads);
        o.act(Action::ClimbOut);
        play(&mut o, 60);
        assert_eq!((o.records.gems_ever, o.records.escapes), (14, 2));
        // The lab leaves the run alone.
        let mut g = at.open();
        g.start(Delver::ALL[0], Some(8));
        let kept = g.store.get("run");
        let mut l = at.open();
        l.lab(5);
        play(&mut l, 60 * 12);
        l.leave();
        assert!(!kept.is_empty() && l.store.get("run") == kept);
    }

    /// A browser that has no room for all of it keeps the start of the floor, and never what is older than that.
    #[test]
    fn where_there_is_no_room_the_floor_is_kept() {
        for (most, line) in [(2000, true), (20, false)] {
            let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::from([("run".to_string(), "something old".to_string())])));
            let open = || Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), most));
            let mut g = open();
            g.start(Delver::ALL[0], Some(7));
            assert!(g.no_room);
            play(&mut g, 60);
            let kept = open().store.get("run");
            assert_eq!(kept, if line { g.world.as_ref().unwrap().checkpoint_now() } else { String::new() });
            let mut o = open();
            o.act(Action::Resume);
            assert_eq!(o.world.map(|w| w.time), line.then_some(0.));
        }
    }

    /// Put away in the yard and under it, a run goes on from there; and the gems of each way down are counted once.
    #[test]
    fn the_yard_is_kept_too() {
        let at = Away::new("yard");
        let mut g = at.open();
        g.hub = true;
        g.start(Delver::ALL[0], Some(7));
        play(&mut g, 60);
        g.leave();
        let mut o = at.open();
        assert_eq!(o.ui.kept.split(',').next(), Some(g.world.as_ref().unwrap().place().0));
        o = at.again();
        assert!(o.world.as_ref().unwrap().is_above());
        same(&g, &o);
        let dives = |g: &mut Game| {
            let from = g.world.as_ref().unwrap().ways.dives;
            g.bot = Some(Bot::new(false));
            for _ in 0..60 * 30 { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); if g.world.as_ref().unwrap().ways.dives > from && g.world.as_ref().unwrap().phase == Phase::Play { break; } }
            g.bot = None;
            let w = g.world.as_ref().unwrap();
            assert!(w.ways.dives == from + 1 && !w.is_above(), "nobody went down: {:?} {:?}", w.ways, w.prompt);
        };
        dives(&mut o);
        o.world.as_mut().unwrap().stats.taken = 5;
        play(&mut o, 2);
        o.leave();
        let mut o2 = at.again();
        same(&o, &o2);
        assert_eq!((o2.records.runs, o2.records.gems_ever, o2.records.counted), (1, 0, 0));
        o2.world.as_mut().unwrap().lab_up();
        play(&mut o2, 200);
        o2.leave();
        let mut o3 = at.again();
        assert!(o3.world.as_ref().unwrap().is_above());
        dives(&mut o3);
        assert_eq!((o3.records.runs, o3.records.gems_ever, o3.records.counted), (2, 5, 0));
        o3.world.as_mut().unwrap().stats.taken = 3;
        play(&mut o3, 2);
        o3.leave();
        let mut o4 = at.again();
        let w = o4.world.as_mut().unwrap();
        (w.player.lives, w.phase) = (0, Phase::Lost);
        // It waits a moment first, as after every coming back.
        play(&mut o4, 90);
        assert_eq!((o4.records.runs, o4.records.gems_ever), (2, 8));
        assert_eq!(gem_core::Records::from_text(&at.open().store.get("records")).gems_ever, 8);
    }

    /// A line that cannot be read is put aside and said, once; it is not offered, and not in the way.
    #[test]
    fn what_cannot_be_read_is_put_aside() {
        for (most, aside) in [(usize::MAX, "gem2 of another world"), (10, "")] {
            let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::from([("run".to_string(), "gem2 of another world".to_string())])));
            let open = || Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), most));
            let g = open();
            assert!(g.ui.kept.is_empty() && g.saved.is_empty() && g.ui.says("could not be read"));
            assert_eq!((g.store.get("run"), g.store.get("run-refused")), (String::new(), aside.to_string()));
            let g = open();
            assert!(!g.ui.says("could not be read") && g.store.get("run-refused") == aside);
        }
    }

    /// From the yard the way down is a run like any other, counted when it is begun, and the yard keeps what was done to it.
    #[test]
    fn a_run_can_begin_in_the_yard() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.start(Delver::ALL[0], Some(7));
        assert!(g.world.as_ref().unwrap().depth == 1 && g.records.runs == 1, "nobody gets there yet");
        g.hub = true;
        g.start(Delver::ALL[0], Some(7));
        assert!(g.world.as_ref().unwrap().is_above() && g.records.runs == 1);
        g.world.as_mut().unwrap().floor.things.iter().position(|t| (t.x, t.y) == gem_core::land::STATUE).map(|i| { let f = &mut g.world.as_mut().unwrap().floor; f.things[i].gone = true; let k = f.idx(f.things[i].x, f.things[i].y); f.flags[k] = 0; }).unwrap();
        g.bot = Some(Bot::new(false));
        for _ in 0..60 * 20 { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); if g.world.as_ref().unwrap().depth == 1 { break; } }
        assert!(g.world.as_ref().unwrap().depth == 1 && g.records.runs == 2, "the bot does not find the stair");
        assert_eq!(gem_core::Records::from_text(&g.records.to_text()).open, 4);
        g.start(Delver::ALL[0], Some(8));
        let f = &g.world.as_ref().unwrap().floor;
        assert_eq!(f.flags[f.idx(64.5, 52.5)] & gem_core::map::SOLID, 0, "it is back in its niche");
    }
}
