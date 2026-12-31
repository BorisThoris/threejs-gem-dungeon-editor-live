//! The program without a window: the run, the menus over it, the clock between them, and what gets saved. The shell and
//! the headless captures both drive it, so what is filmed and tested is what is played.

#[path = "practice.rs"] mod practice;
use crate::store::Store;
use crate::tools::Tools;
use gem_core::bot::Bot;
use gem_core::house::Shown;
use gem_core::craft::Work;
use gem_core::map::MobKind;
use gem_core::tape::{Between, Recorder, Start, Tape, follow};
use gem_core::tuning::DT;
use gem_core::writing::Writing;
use gem_core::*;
use gem_ui::{Action, Ctx, Device, Press, Settings, Ui, UiFrame, WorldDo};
use crate::worlds::{self, Worlds};

/// What the player is doing with their hands this frame. The one-shot parts of `input` need be true for one frame only.
#[derive(Clone, Copy)]
pub struct Hands<'a> {
    /// Movement in it is relative to the view: x to the right, y backwards.
    pub input: Input, /// How far the view turned: right and up, in radians.
    pub look: (f32, f32), pub press: Press, pub device: Device,
    pub ui: (f32, f32), pub to_ui: &'a dyn Fn(f32, f32, f32) -> (f32, f32), pub key_name: &'a dyn Fn(u16) -> String,
}
/// What only the shell can do.
#[derive(Clone, PartialEq, Debug)]
pub enum Ask { Exit, Settings, Sound(u8), Deed(Deed), /// Of the runs of two machines this one's goes on, or the other's.
    Which { here: bool }, /// The dungeon of the day has been got out of.
    Score { day: u32, gems: i32, tape: String }, /// Go down into it: only the shell knows what day it is.
    Today, /// Into the lab with something a stranger made.
    Visit(usize), /// Of the party, for whoever knows the way to friends.
    Market(gem_ui::market::MarketAction),
    Party(gem_ui::Party), /// Something for whoever is at the keyboard to copy.
    Print(String) }

#[cfg(not(target_arch = "wasm32"))]
mod party;
mod road;
mod channel;
#[cfg(not(target_arch = "wasm32"))]
pub use party::Together;
#[cfg(not(target_arch = "wasm32"))]
use party::LeftCourtyard;

pub struct Game {
    #[cfg(feature = "diagnostics")] pub(crate) evidence: crate::diagnostics::Evidence,
    /// Those one plays with, and the line of the last ones, for a goodbye that is still on its way.
    #[cfg(not(target_arch = "wasm32"))] pub party: Option<Box<Together>>,
    #[cfg(not(target_arch = "wasm32"))] parting: Option<(Box<dyn gem_link::Line>, f64, f64)>,
    #[cfg(not(target_arch = "wasm32"))] pub(crate) trace: Option<Box<crate::trace::Trace>>,
    #[cfg(not(target_arch = "wasm32"))] crossing_home: Option<LeftCourtyard>,
    plane: Option<Box<channel::Plane>>,
    pub world: Option<World>, pub ui: Ui, pub out: UiFrame, pub settings: Settings, pub records: Records, pub paused: bool,
    /// Everything that happened in this frame's steps.
    pub events: Vec<Event>, /// What is only heard, out of a hole.
    pub far: Vec<Event>, pub asks: Vec<Ask>, /// How far between the last two steps this frame falls.
    pub alpha: f32, pub view: View, /// Plays by itself when set.
    pub bot: Option<Bot>, /// What the others of a party do, from the second seat on. It is done again in every step until it is changed, a press once.
    pub others: Vec<Input>,
    store: Store, worlds: Worlds, saved: String, pub(crate) time: f32, owed: f32, held: f32, pending: Input, over: bool, /// Something has happened that has to be written down, how much play since that was last done, and that there was no room.
    /// For so many pictures a menu says that a run was begun before it is. In a browser the floor's first picture may take seconds, and
    /// what was drawn just before that would not be seen. And what is begun then, with how many pictures are left.
    pub signs: u8, begins: Option<(Action, u8)>,
    due: bool, since: f32, no_room: bool, /// The run being written down, a little in every picture.
    writes: Option<Writing>, /// Only tests: the run is kept as it stands, whatever `tuning::save::EXACT` says.
    exact: bool, /// A run begins in the yard above and not on the first floor. The shell sets it.
    pub hub: bool, /// Floors break open onto what lies under them, in runs begun from now on.
    pub breaks: bool, home: gem_core::home::Home, dives: u32, /// Gems of this run, as of the last frame.
    taken: i32, pub(crate) lab: bool, /// The inspector, and everything of the lab's.
    pub tools: Tools,
    /// Who listens to those who have words, for the player; and how many lines of theirs are in the records.
    pub ears: Option<gem_talk::Ears>, spoken: usize, yard_voice: crate::yard_voice::YardVoice,
    /// Whether runs are put on tape, and the one that is, or was last.
    taping: bool, pub(crate) tape: Option<Recorder>, /// The day whose dungeon this is, as long as the run counts.
    pub(crate) day: Option<u32>, /// The step of drawing that was found for this device, and the patience with it.
    step: Option<(u32, usize, f32)>, /// Whether the run that is saved goes on below ground.
    below: bool,
    primary_down: bool,
    item_press: bool,
    opening_pack: bool,
    /// In a party, the step by which everybody has had the press that opens the satchel.
    #[cfg(not(target_arch = "wasm32"))] pack_by: Option<u32>,
    /// How whoever is struck answers, if that is worked out as it happens. Otherwise they stand still and are then somewhere else.
    pub shock: Option<Box<crate::shock::Shock>>,
    /// The run set aside for a visit to the practice yard.
    pub(crate) waiting: Option<Box<Game>>,
}

/// How the run that is saved is told of at the title.
pub(crate) fn kept_as(w: &World) -> String { format!("{}, {} {}", w.place().0, w.player.lives, if w.player.lives == 1 { "life" } else { "lives" }) }

impl Game {
    pub fn new(atlas: &gem_art::Atlas, store: Store) -> Game { Self::from_ui(Ui::new(atlas), store) }
    fn from_ui(mut ui: Ui, store: Store) -> Game {
        ui.channel.memento = store.get("courtyard-memento").trim().chars().take(78).collect();
        let saved = store.get("settings");
        let (mut settings, moved) = settings_and_moved(&saved);
        // Somebody who has asked their machine to hold still has asked us too.
        #[cfg(target_arch = "wasm32")]
        if saved.is_empty() { settings.calm = web_sys::window().and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten()).is_some_and(|m| m.matches()); }
        crate::keys::fill(&mut settings.keys);
        // Once they are written as they are now, nothing has moved any more, and it is not said again.
        if !moved.is_empty() {
            ui.say(&moved.into_iter().map(|m| m.says()).collect::<Vec<_>>().join(" "));
            store.put("settings", &settings_text(&settings));
        }
        let mut worlds = Worlds::read(&store);
        let (saved, home, below) = taken_up(&store, &mut worlds, &mut ui);
        let step = found_from(&store.get("step"));
        Game {
            #[cfg(feature = "diagnostics")] evidence: Default::default(),
            #[cfg(not(target_arch = "wasm32"))] party: None, #[cfg(not(target_arch = "wasm32"))] parting: None,
            #[cfg(not(target_arch = "wasm32"))] crossing_home: None, #[cfg(not(target_arch = "wasm32"))] pack_by: None,
            plane: None, world: None, ui, out: UiFrame::default(), settings, records: Records::from_text(&store.get("records")), paused: false, events: vec![], far: vec![], asks: vec![], alpha: 1., view: View::default(), bot: None,
            #[cfg(not(target_arch = "wasm32"))]
            trace: None,
            home, store, worlds, saved, time: 0., owed: 0., held: 0., pending: Input::default(), over: false, due: false, since: 0., no_room: false, writes: None, exact: false, hub: false, breaks: false, signs: 0, begins: None, dives: 0, taken: 0, lab: false, tools: Tools::default(),
            shock: None, waiting: None, taping: false, tape: None, day: None, ears: None, spoken: 0, yard_voice: Default::default(), step, below, primary_down: false, item_press: false, opening_pack: false, others: vec![],
        }
    }

    pub fn start(&mut self, delver: Delver, seed: Option<u32>) {
        // A seed that was typed in is the same run for everybody, whatever they have found before.
        let typed = seed.is_some();
        let seed = seed.unwrap_or_else(any_seed);
        self.lab = false;
        // From the yard it is not a run until somebody goes down.
        if !self.hub { self.records.runs += 1; }
        self.records.counted = 0;
        self.records.last_delver = Some(delver);
        self.store.put("records", &self.records.to_text());
        let start = if !typed { Start::Knowing { seed, delver, open: self.hub.then_some(self.records.open), known: self.records.odd.clone() } } else if self.hub { Start::Above { seed, delver, open: self.records.open } } else { Start::New { seed, delver } };
        let mut w = {
            #[cfg(all(feature = "diagnostics", target_arch = "wasm32"))]
            let _world = gem_matter::startup::span("world-start");
            start.world_as(self.home.clone(), Shown::of(&self.records)).expect("a run that is begun has nothing to misread")
        };
        w.set_stays(gem_core::tuning::places::STAY);
        w.set_breaks(self.breaks);
        self.enter(w);
        self.roll(start);
    }
    /// The dungeon of the day: the same for everybody, whatever they have found. The first try counts, and only from the one end to the
    /// other: a run that is left and come back to has no whole tape.
    pub fn today(&mut self, day: u32) {
        let first = !self.played(day);
        let (seed, delver) = crate::daily::of(day);
        let start = Start::New { seed, delver };
        self.lab = false;
        self.records.runs += 1;
        self.records.counted = 0;
        self.store.put("records", &self.records.to_text());
        self.store.put("today", &day.to_string());
        self.enter(start.world().expect("a run that is begun has nothing to misread"));
        let was = std::mem::replace(&mut self.taping, true);
        self.roll(start);
        self.taping = was;
        self.day = first.then_some(day);
    }
    pub fn played(&self, day: u32) -> bool { self.store.get("today").trim().parse() == Ok(day) }
    /// Puts every run on tape, from the next one that is begun or come back to: a tape has to begin where its run does. Never the
    /// lab, which writes the world in too many ways to follow. Costs nothing when off.
    pub fn record(&mut self, on: bool) { self.taping = on; }
    /// The run being played, as far as it has come, or the last one until another world is entered.
    pub fn tape(&mut self) -> Option<&Tape> {
        if let (Some(r), Some(w)) = (&mut self.tape, &self.world) { r.close(w); }
        self.tape.as_ref().map(|r| r.tape())
    }
    fn roll(&mut self, start: Start) { if self.taping { self.tape = self.world.as_ref().and_then(|w| Recorder::new(start, w)); } }
    /// Shows a world that somebody else moves: its time stands still here, and whatever is in its `events` is seen and heard.
    pub fn watch(&mut self, w: World) { self.enter(w); self.tools.still = true; }
    fn enter(&mut self, mut w: World) {
        self.ui.ready = None;
        self.item_press = false;
        self.opening_pack = false;
        // What was being written is still that of the run that is left.
        if let Some(l) = self.writes.take() { self.written(l.ends()); }
        // The same floor again is not the one that has been drawn on.
        if let Some(was) = &self.world { w.floor.comes_after(&was.floor); }
        self.tools.rest();
        self.yard_voice = Default::default();
        (self.tape, self.day) = (None, None);
        (self.dives, self.taken) = (w.ways.dives, w.stats.taken);
        self.view = View { yaw: w.player.face, pitch: w.save_look() };
        // The lab's talk is nobody's, and is not kept.
        (self.ears, self.spoken) = (Some(gem_talk::Ears::new(w.seed, self.records.runs, gem_talk::Said::read(if self.lab { "" } else { &self.records.said }))), 0);
        (self.world, self.paused, self.owed, self.held, self.over, self.pending) = (Some(w), false, 0., 0., false, Input::default());
        if !self.keeps_all() || self.untraced() { return self.save(); }
        // All of it takes longer to write than a picture may, and this one has the most to do as it is: that is spread over those that
        // follow. Until then whoever stops comes back to what they went on from, or to the start of a run that has just begun: a line or two.
        let Some(w) = &self.world else { return };
        (self.due, self.since, self.below) = (true, 0., !w.is_above());
        let begun = if w.time == 0. { w.checkpoint_now().to_string() } else { String::new() };
        if !begun.is_empty() { self.written(begun); }
    }
    /// The room for trying things in. It leaves no trace: no run is counted, and the one that is saved stays saved.
    pub fn lab(&mut self, seed: u32) {
        let mut w = World::lab_at(seed, self.tools.place);
        // What somebody has made of the bank they keep.
        if self.lab && let Some(old) = &self.world { w.lab_rows(old.trial()); w.lab_drafts(old); }
        self.tools.seed = seed;
        self.lab_with(w);
    }
    /// A lab with something in it that a stranger has made.
    pub fn visit(&mut self, w: World) { self.lab_with(w); }
    /// Goes on in that world as in the lab, whatever it is.
    pub fn lab_with(&mut self, w: World) {
        self.lab = true;
        self.enter(w);
    }
    /// At the title: whether what most will choose there leads to the yard, a new run or the one that is saved.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn yard_next(&self) -> bool { self.world.is_none() && self.out.screen == gem_ui::Screen::Title && self.yard_first() }
    /// Whether it does, from whichever menu.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn yard_first(&self) -> bool { self.hub && (self.saved.is_empty() || !self.below) }
    /// How finely this device can draw, as the renderer has found out, and how long to be content with that. The player's own choice is a setting.
    pub(crate) fn keep_step(&mut self, found: (u32, usize, f32)) {
        if self.step == Some(found) || self.step.is_none() && (found.0, found.1) == (1, 0) { return; }
        self.step = Some(found);
        self.store.put("step", &format!("{} {} {}", found.1, found.2, found.0));
    }
    pub(crate) fn kept_step(&self) -> Option<(u32, usize, f32)> { self.step }
    /// Shelves for set-ups of the lab: none of them is a run, and no run is touched by them.
    pub(crate) fn keep_scene(&self, slot: usize, text: &str) { self.store.put(&format!("lab{}", slot + 1), text); }
    pub(crate) fn kept_scene(&self, slot: usize) -> String { self.store.get(&format!("lab{}", slot + 1)) }
    /// Whether what is played is no run of one's own that could be gone on with: the lab, and what several play.
    pub(crate) fn untraced(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.party.is_some() { return true; }
        self.lab
    }
    /// Whether a run is kept as it stands. If not, it is a line for the start of its floor, and is written as it always was.
    fn keeps_all(&self) -> bool { self.exact || gem_core::tuning::save::EXACT }
    /// That line, whenever it is another. What cannot be written leaves what was written last, and is tried again.
    fn save_line(&mut self, now: bool) {
        if self.untraced() { return; }
        let Some(w) = &self.world else { return };
        self.below = !w.is_above();
        let new = w.checkpoint() != self.saved;
        if !new && !(self.no_room && (now || self.since >= crate::keep::EVERY)) { return; }
        if new { self.saved = w.checkpoint().to_string(); }
        self.since = 0.;
        let failed = !self.store.put(&self.worlds.run(), &self.saved);
        if failed && !self.no_room { self.ui.say("Your run could not be written down. It will be tried again. If you leave before that, you come back to what was written last."); }
        self.no_room = failed;
        self.notes();
    }
    pub(crate) fn save(&mut self) {
        if !self.keeps_all() { return self.save_line(true); }
        (self.due, self.since, self.writes) = (false, 0., None);
        if self.untraced() { return; }
        // At the title there is nothing to save, and what is saved stays: only `Quit` and the end of a run clear it.
        let Some(w) = &self.world else { return };
        self.below = !w.is_above();
        let now = w.save_exact();
        self.written(now);
    }
    /// The run is one line now, and goes where it is kept.
    fn written(&mut self, now: String) {
        if now == self.saved && !self.no_room { return; }
        let Some(w) = &self.world else { return };
        self.saved = now;
        if self.store.put(&self.worlds.run(), &self.saved) { self.no_room = false; return self.notes(); }
        // The start of the floor is a line or two. If there is no room for that either, what was written last stays: it takes back
        // what has happened since, and that is better than no run.
        let floor = !self.saved.is_empty() && self.store.put(&self.worlds.run(), &w.checkpoint_now());
        if !std::mem::replace(&mut self.no_room, true) {
            self.ui.say(if floor { "There is no room to keep all of this run. Leave, and you begin this floor again." } else { "Your run could not be written down. It will be tried again. If you leave before that, you come back to what was written last." });
        }
    }
    /// The list of worlds says where this one's run stands, once that is written down.
    fn notes(&mut self) {
        let now = match &self.world { Some(w) if !self.saved.is_empty() => worlds::note(w), _ => String::new() };
        if self.worlds.here().note == now { return; }
        self.worlds.here().note = now;
        self.worlds.write(&self.store);
        shows(&self.worlds, &mut self.ui);
    }
    /// What is done on the page of the worlds. Only at the title: nobody is taken out of the one they are in.
    fn worlds_do(&mut self, what: WorldDo) {
        if self.world.is_some() { return; }
        self.worlds.here().counted = self.records.counted;
        match what {
            WorldDo::Open(i) => self.worlds.choose(i),
            WorldDo::New => self.worlds.found(&self.store, any_seed()),
            WorldDo::Delete(i) => if !self.worlds.delete(&self.store, i, any_seed()) { self.ui.say("That world could not be deleted."); },
        }
        self.records.counted = self.worlds.here().counted;
        (self.writes, self.due, self.no_room) = (None, false, false);
        (self.saved, self.home, self.below) = taken_up(&self.store, &mut self.worlds, &mut self.ui);
        self.worlds.write(&self.store);
        self.store.put("records", &self.records.to_text());
    }
    /// Back to the title with the run written down as it stands. Where there is no room for it, nobody is sent away from it.
    fn leaves(&mut self) {
        if !self.keeps_one() { return; }
        self.save();
        if self.no_room || self.saved.is_empty() { self.ui.say("This run could not be written down, so you are still in it."); return; }
        self.tape();
        self.ui.kept = self.world.as_ref().map(kept_as).unwrap_or_default();
        (self.world, self.paused, self.writes) = (None, false, None);
    }
    /// Whether what is played can be left and come back to.
    fn keeps_one(&self) -> bool { self.world.is_some() && self.waiting.is_none() && !self.untraced() }
    /// Writes the run down if it is time: see `keep`.
    fn save_due(&mut self) {
        if !self.keeps_all() { return self.save_line(false); }
        self.due |= self.events.iter().any(|e| crate::keep::at_once(e.kind));
        let ends = self.over && !self.saved.is_empty();
        if !(self.due || ends || self.writes.is_some() || self.since >= crate::keep::EVERY) { return; }
        let Some(w) = self.world.as_ref().filter(|_| !self.untraced()) else { return self.save() };
        // Where there is none to go back to any more, there is nothing to write, and that is done at once. So is the first line of a
        // run: until it is there, whoever stops has nothing at all.
        if self.saved.is_empty() || (self.due || ends) && w.checkpoint_now().is_empty() { return self.save(); }
        if let Some(l) = &mut self.writes {
            let t = web_time::Instant::now();
            for n in 1.. {
                if let Some(line) = l.goes_on() { self.writes = None; return self.written(line); }
                // A test has no clock to go by: it does as many in each picture as a slow machine would.
                let enough = if cfg!(test) { n >= 24 } else { t.elapsed().as_secs_f32() * 1000. >= gem_core::tuning::save::A_PICTURE };
                if enough { return; }
            }
        }
        (self.due, self.since, self.below, self.writes) = (false, 0., !w.is_above(), w.save_begins());
    }

    pub fn playing(&self) -> bool {
        if self.in_channel() { return !self.ui.wants_pointer(); }
        self.world.is_some() && !self.paused && !self.ui.wants_pointer()
    }

    /// What the smaller set of buttons has to know of the world: whether Use would bar a door now, and whether the next weapon, or the
    /// one before, is no weapon but empty hands.
    pub fn fewer(&self) -> (bool, [bool; 2]) {
        let Some(w) = self.world.as_ref().filter(|_| self.settings.simple && self.playing()) else { return Default::default() };
        (!self.ui.channel.near && w.bars_ahead().is_some(), [false, true].map(|back| w.at_last_weapon(back)))
    }

    /// Whether the player stands in the doorway they could bar.
    pub fn in_doorway(&self) -> bool { self.playing() && self.world.as_ref().is_some_and(|w| w.in_the_way()) }

    pub fn frame(&mut self, dt: f32, hands: &Hands) {
        #[cfg(feature = "diagnostics")] self.evidence.begin();
        self.time += dt;
        self.events.clear();
        self.far.clear();
        self.asks.clear();
        #[cfg(not(target_arch = "wasm32"))]
        self.party_lingers(dt);
        let neutral;
        let (dt, hands) = if self.in_channel() {
            if self.frame_channel(dt, hands) { return; }
            // A crossing can finish on the shared step the plane just advanced. Draw the new shore without a second step.
            neutral = Hands { input: Input::default(), look: (0., 0.), press: Press::default(), ..*hands };
            (0., &neutral)
        } else { (dt, hands) };
        // The inspector writes to a world that has to stay what the others have.
        if self.lab || !self.untraced() { self.use_tools(); }
        let since = (self.tools.shown && self.tools.timed && self.may_look()).then(web_time::Instant::now);
        // The dungeon still runs while the hands sort the satchel. A click there cannot also be a blow.
        let worn = self.world.as_ref().is_some_and(|w| w.player.wears_satchel());
        let mut frame_hands = *hands;
        let packing_before = self.ui.packing();
        if !packing_before && frame_hands.input.use_ && self.playing() && !self.lab && gem_core::party::SEVERAL
            && self.world.as_ref().is_some_and(|w| w.looking_at_barter_counter(self.view.yaw)) {
            self.ui.open_barter();
            self.paused = true;
            self.pending = Input::default();
            frame_hands.input.use_ = false;
            frame_hands.press.accept = false;
        }
        self.ui.channel.near = !self.lab && self.world.as_ref().is_some_and(|w| {
            let (x, y) = gem_core::courtyard_ward::COURTYARD_SOCKET;
            let (dx, dy) = (x - w.player.x, y - w.player.y);
            let distance = dx.hypot(dy);
            w.at_courtyard_socket() && !w.looking_at_locker() && !w.looking_at_barter_counter(self.view.yaw)
                && (dx * self.view.yaw.cos() + dy * self.view.yaw.sin() > 0.65 * distance || distance < 0.15)
        });
        if !packing_before && frame_hands.input.use_ && self.playing() && self.ui.channel.near {
            self.ui.channel.note.clear();
            self.open_channel(true);
            frame_hands.input.use_ = false;
            frame_hands.press.accept = false;
            if self.frame_channel(dt, &frame_hands) { return; }
        }
        if !packing_before && frame_hands.input.use_ && !self.paused && self.world.as_ref().is_some_and(World::looking_at_locker) {
            self.ui.open_locker();
            self.paused = true;
            frame_hands.input.use_ = false;
        }
        if !self.ui.barter_open() && let Some(h) = self.world.as_ref().and_then(World::share_waiting) && (hands.press.accept || hands.press.back) {
            self.act(Action::Share(gem_core::share::Share::Answer(h.id, !hands.press.back)));
            frame_hands.input.use_ = false;
            (frame_hands.press.accept, frame_hands.press.back, frame_hands.press.pause) = (false, false, false);
        } else if !packing_before && frame_hands.input.use_ && !self.paused && let Some(i) = self.world.as_ref().and_then(World::guest_pack) {
            self.ui.inspect_pack(i);
            frame_hands.input.use_ = false;
        }
        if !self.ui.packing() && hands.input.toss && hands.input.toss_force == 0 && !self.paused && let Some((seat, place, item)) = self.world.as_ref().and_then(|w| {
            let from = hands.press.belt_select?;
            Some((w.share_target()?, from, w.player.at(from)?))
        }) {
            self.act(Action::Share(gem_core::share::Share::Offer(seat, place, item)));
            (frame_hands.input.slot, frame_hands.input.toss, frame_hands.press.belt_select) = (0, false, None);
        }
        if self.bot.is_none() && self.playing() && !self.ui.packing() && hands.press.inventory
            && !hands.press.pause && let Some(w) = self.world.as_ref().filter(|w| w.phase == Phase::Play && w.player.stands() && w.player.act != Act::Dead
                // Beside the outfitter in the yard a pad's button opens the pages, where the outfits are.
                && (hands.device != Device::Pad || w.depth > 0 || !w.outfitter()))
        {
            if let Some(i) = w.open_pack() {
                self.ui.open_pack(i);
                frame_hands.press.inventory = false;
                self.ui.ready = None;
            } else if worn {
                // A second tap on the way there would put it straight on again.
                frame_hands.input = Input { bag: !self.opening_pack, ..Default::default() };
                self.opening_pack = true;
                frame_hands.look = (0., 0.);
                frame_hands.press = Press::default();
                self.ui.ready = None;
            }
        }
        self.item_in_hand(&mut frame_hands);
        let packing = self.ui.packing();
        let hands = &frame_hands;
        let outfits = !packing && !self.paused && self.world.as_ref().is_some_and(|w| w.depth == 0 && w.outfitter()
            && hands.input.use_ && w.looking_at_outfitter());
        if outfits {
            if let Some(m) = self.world.as_ref().and_then(|w| w.mobs.iter().find(|m| m.kind == gem_core::map::MobKind::Outfitter)) {
                self.events.push(gem_core::folk::voice::reply(m, gem_core::folk::OUTFITTER.hello, self.world.as_ref().unwrap().seated()));
            }
            self.ui.open_outfits();
            self.paused = true;
        } else if packing {
            let guest = self.ui.visiting_pack();
            if guest && (hands.input.bag || hands.press.inventory) { self.ui.leave_pack(); }
            let input = Input { bag: !guest && (hands.input.bag || hands.press.inventory), ..Default::default() };
            self.pending = Input { bag: self.pending.bag, ..Default::default() };
            self.step(dt.min(0.1), &Hands { input, press: Press::default(), look: (0., 0.), ..*hands });
        } else if self.opening_pack {
            self.pending = Input { bag: self.pending.bag, ..Default::default() };
            let input = Input { bag: hands.input.bag, ..Default::default() };
            self.step(dt.min(0.1), &Hands { input, press: Press::default(), look: (0., 0.), ..*hands });
        } else { self.step(dt.min(0.1), hands); }
        if packing && !worn && self.world.as_ref().is_some_and(|w| w.player.wears_satchel()) { self.ui.putting_on_pack(); }
        if worn && self.bot.is_none() && let Some(i) = self.world.as_ref().and_then(World::open_pack) {
            self.ui.open_pack(i);
        }
        let given = self.pack_given();
        let fallback_pack = self.opening_pack && given && !self.ui.packing() && !self.paused
            && self.world.as_ref().is_some_and(|w| w.phase == Phase::Play);
        if given || self.paused || self.ui.packing() { self.opening_pack = false; }
        // Whoever is struck looks up from the satchel, their own or another's, and has their hands free. It stays where it stands.
        if self.ui.packing() && self.events.iter().any(|e| matches!(e.kind, Ev::Hurt | Ev::Plated)) { self.ui.leave_pack(); }
        if self.waiting.is_some() && self.world.as_ref().is_none_or(|w| w.phase != Phase::Play) {
            self.visit_yard();
            return;
        }
        if let Some(w) = &mut self.world { self.ui.events(w, &self.events); }
        self.yard_voice.tick(self.world.as_ref(), &self.events, f64::from(self.time), self.paused, outfits);
        let panel = self.panel();
        let speech = self.world.as_ref().and_then(|w| self.yard_voice.subtitle(w, f64::from(self.time)).or_else(|| {
            let (l, m) = self.ears.as_ref()?.speaks(w)?;
            Some(written(l, m, f64::from(w.time)))
        }));
        let ctx = Ctx {
            w: hands.ui.0, h: hands.ui.1, time: self.time, dt, press: Press { inventory: !packing && (hands.press.inventory || fallback_pack), ..hands.press }, device: hands.device, world: self.world.as_ref(), paused: self.paused, view: self.shown_view(), records: &self.records,
            can_resume: !self.saved.is_empty(), version: env!("GEM_VERSION"), key_name: hands.key_name, to_screen: hands.to_ui, can_exit: cfg!(not(target_arch = "wasm32")), panel: panel.as_ref(), speech,
        };
        self.ui.keeps = self.keeps_one();
        let was = self.paused;
        let begins = self.begins.take();
        for a in self.ui.frame(&ctx, &mut self.settings, &mut self.out) {
            #[cfg(feature = "diagnostics")] self.evidence.action(&a);
            if self.signs > 0 && self.world.is_none() && matches!(a, Action::Start { .. } | Action::Resume) { (self.begins, self.ui.taken) = (Some((a, self.signs)), true); } else { self.act(a); }
        }
        if self.paused && self.world.as_ref().is_some_and(|w| {
            self.events.iter().any(|e| e.weapon_lay().is_some_and(|lay| lay.seat == w.seated())
                || e.floor_pickup().is_some_and(|take| take.seat == w.seated()))
        }) { self.paused = false; }
        // Only now, as without the sign: the menu's last picture has the floor behind it, and that is what tells the ether that they
        // belong together. A floor that came with a picture of its own would be poured into for over a second.
        match begins {
            Some((a, 0)) => { self.ui.taken = false; self.act(a); }
            Some((a, left)) => self.begins = Some((a, left - 1)),
            None => {}
        }
        self.due |= self.paused && !was;
        self.save_due();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = &mut self.trace { t.game(self.held, self.owed, self.alpha, self.events.len()); }
        if let Some(t) = since { self.tools.work += (t.elapsed().as_secs_f32() * 1000. - self.tools.work) * 0.05; }
    }

    /// Whether the press that opens the satchel has had its step. In a party that comes a little after it was handed over, and until
    /// then nobody knows whether there is room for the satchel.
    fn pack_given(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))] {
            let by = self.pack_by.take();
            if self.opening_pack && !self.pending.bag && let Some(p) = &self.party {
                let by = by.unwrap_or(p.session.at() + p.session.delay() + 1);
                if p.session.at() < by { self.pack_by = Some(by); return false; }
            }
        }
        !self.pending.bag
    }

    fn ready_item(&mut self, slot: usize) {
        let item = self.world.as_ref().and_then(|w| (w.phase == Phase::Play && w.player.using.is_none())
            .then(|| w.player.at(slot)).flatten());
        let Some(item) = item else { self.ui.say("That slot is empty or your hands are busy."); return };
        let ready = Some((slot, item));
        self.ui.ready = if self.ui.ready == ready { None } else { ready };
    }

    fn item_in_hand(&mut self, hands: &mut Hands) {
        let input = &mut hands.input;
        let attack = input.attack;
        let pressed = attack && !self.primary_down;
        self.primary_down = attack;
        if !attack { self.item_press = false; }
        if !self.playing() || self.ui.packing() { return; }
        if self.ui.ready.is_some_and(|(slot, item)| self.world.as_ref().is_none_or(|w| w.phase != Phase::Play || w.player.at(slot) != Some(item))) {
            self.ui.ready = None;
        }
        let selecting = hands.press.belt_select.take();
        if let Some(slot) = selecting {
            self.ready_item(slot);
            input.slot = 0;
            input.toss = false;
            self.item_press |= attack;
        }
        if self.ui.ready.is_some() && (input.kick || input.offhand || input.combat && !attack || input.throw_arm
            || input.next || input.prev || input.bag || input.loadout != 0 || hands.press.pause || hands.press.inventory)
        {
            self.ui.ready = None;
        }
        if input.toss && input.slot > 0 && input.toss_force > 0 {
            if let Some((slot, _)) = self.ui.ready.take() { input.slot = (slot + 1) as u8; }
        } else if pressed && selecting.is_none() && let Some((slot, _)) = self.ui.ready.take() {
            input.slot = (slot + 1) as u8;
            self.pending.attack = false;
            self.item_press = true;
        }
        if self.item_press {
            input.attack = false;
            input.combat = false;
            hands.press.blow = false;
            hands.press.combat = false;
        }
    }

    /// The heading seen by the compass and heard by the listener through a committed turn.
    pub fn shown_view(&self) -> View {
        let mut view = self.view;
        if !self.settings.calm && let Some(w) = &self.world {
            view.yaw += w.player.swing_view_heading(self.alpha);
        }
        view
    }

    fn step(&mut self, dt: f32, hands: &Hands) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.party.is_some() { return self.step_party(dt, hands); }
        let playing = self.playing();
        let Some(w) = &mut self.world else { return };
        // A fitting changes on one ordinary, recorded step. Nothing held in a menu goes with it.
        let fitting = self.paused && self.pending.bench != 0;
        if self.paused && !fitting { return; }
        let view = &mut self.view;
        if playing && self.bot.is_none() && w.player.act != Act::Dead {
            turn(view, hands.look);
        }
        // A place with more than one thing to do asks which.
        if playing && self.bot.is_none() && hands.input.use_ && w.bench_asks().is_some() { self.pending = Input::default(); self.paused = true; return self.ui.open_forge(); }
        // One-shot presses wait for the next step, however many frames that takes.
        self.pending = if fitting { Input { bench: self.pending.bench, aim: Some(view.yaw), pitch: view.pitch, ..Input::default() } } else { pressed(w, view, &self.pending, hands, playing, self.settings.assist) };
        if self.benched() { let mut p = std::mem::take(&mut self.pending); self.hand(&mut p); self.pending = p; }
        let benched = self.benched();
        let (Some(w), p, view) = (&mut self.world, &mut self.pending, &mut self.view) else { return };
        // A blow that lands holds the world still for a moment.
        let clock = &mut self.tools;
        // Between floors there is no panel to let go of it with.
        if self.lab && w.phase == Phase::Descend { clock.still = false; }
        let mut left = dt;
        if fitting {
            (self.held, self.owed, left) = (0., 0., DT);
        } else if clock.still {
            // Nothing moves but the head, or exactly one step is taken, whatever the frame was worth.
            (self.held, self.owed, self.alpha) = (0., 0., 1.);
            if clock.steps == 0 { if !self.lab { self.events.append(&mut w.events); } return; }
            clock.steps -= 1;
            left = DT;
        }
        let mut stepped = false;
        // A hit spends whole beats of the same clock as play. A partly paid beat carries over,
        // even into and out of a hold. The lab slows play but the hit still lasts as long.
        loop {
            let slow = if fitting || clock.still || self.held > 0. { 1. } else { clock.slow as f32 };
            let due = (DT - self.owed) * slow;
            if left + DT * 8. * f32::EPSILON < due { self.owed += left / slow; break; }
            left = (left - due).max(0.);
            self.owed = 0.;
            if self.held > 0. {
                self.held = (self.held - DT).max(0.);
                self.alpha = 1.;
                if let Some(s) = &mut self.shock { s.beat(w, true); }
                continue;
            }
            self.alpha = 0.;
            stepped = true;
            if let Some(b) = &mut self.bot { *p = b.play(w); }
            let floor = w.floor.place;
            let depth = w.depth;
            if self.lab && self.waiting.is_none() { clock.past.keep(w); }
            w.set_bites(self.settings.wounds);
            if self.lab { w.lab_unharmed(clock.bench.unharmed()); }
            #[cfg(not(target_arch = "wasm32"))]
            let since = self.trace.as_ref().map(|_| web_time::Instant::now());
            #[cfg(feature = "diagnostics")] { self.evidence.steps += 1; self.evidence.tick += 1; self.evidence.consumed |= p.attack; }
            let before_hoist = (!self.lab && p.use_ && w.near_hoist()).then(|| w.clone());
            if self.others.is_empty() { w.step(p); } else {
                w.step_party(&[&[*p], &self.others[..]].concat());
                for o in &mut self.others { *o = Input { mx: o.mx, my: o.my, aim: o.aim, pitch: o.pitch, sprint: o.sprint, ..Input::default() }; }
            }
            if let Some(before) = before_hoist.filter(|before| before.home.hoist != w.home.hoist) {
                if let Some(receipt) = road::write_hoist(&self.store, &self.worlds.run(), w) {
                    self.writes = None;
                    self.saved = receipt;
                    self.no_room = false;
                } else {
                    *w = before;
                    self.ui.say("No room to save the hoist receipt. Everything stays where it was.");
                    self.tape = None;
                }
            }
            if !self.lab {
                let returned = self.records.note_road_return(depth, w);
                let practice = self.records.note_lake_break(w);
                if practice { self.ui.say("The ice gave way. Find dry ground, then try the practice yard from Road orders."); }
                if returned || practice { self.store.put("records", &self.records.to_text()); }
            }
            w.hears(w.seated());
            #[cfg(not(target_arch = "wasm32"))]
            if let (Some(t), Some(start)) = (&mut self.trace, since) { t.step(start, p.attack); }
            if p.bench != 0 { self.due = true; }
            if fitting && (w.phase != Phase::Play || p.bench == 6 && !w.bite_pending()) { self.paused = false; }
            if let Some(e) = &mut self.ears { e.step(w); }
            self.since += DT;
            // A new floor starts looking where its first room opens; through a hole one goes with one's eyes where they were.
            if floor != w.floor.place && !w.links().joins(floor, w.floor.place) { *view = View { yaw: w.player.face, pitch: 0. }; }
            if self.bot.is_some() {
                *view = follow(*view, w.player.face);
            }
            if let Some(r) = &mut self.tape { r.step(p, Some(*view), w); }
            let held = playing && self.bot.is_none() && !(benched && clock.shown && clock.hand);
            *p = still_down(p, &hands.press, held);
            for e in &w.events {
                // Creatures bite each other all over the floor, and what nobody sees holds nothing.
                let felt = matches!(e.kind, Ev::Kill | Ev::Hit) && floor == w.floor.place && felt(w, e);
                self.held = self.held.max(match e.kind { Ev::Hurt => 0.07, Ev::Kill if felt => 0.07, Ev::Hit if felt && e.n > 0. => 0.035, Ev::Boom | Ev::BossDead => 0.09, _ => 0. });
            }
            if let Some(s) = &mut self.shock { s.beat(w, self.held > 0.); }
            self.far.extend(w.heard_through());
            self.events.append(&mut w.events);
        }
        // An edge with no step yet must wait. A held key after its step is sampled again next frame.
        if stepped { *p = still_down(p, &Press::default(), false); }
        // Pin the contact pose until a new pair of poses exists, including the fraction
        // after the last held beat. Interpolating the old pair again would undo the hit.
        if self.held > 0. || self.tools.still { self.alpha = 1.; }
        else if self.alpha < 1. { self.alpha = (self.owed / DT).clamp(0., 1.); }

        // What has been said is used up, in the next run too.
        if !self.lab && let Some(e) = &self.ears && e.talk.done.len() != self.spoken {
            (self.spoken, self.records.said) = (e.talk.done.len(), e.talk.said.text());
            self.store.put("records", &self.records.to_text());
        }
        if !self.lab && (self.records.learnt.watch(w) | self.records.odd.watch(w)) { w.shown = Shown::of(&self.records); self.store.put("records", &self.records.to_text()); }
        if !self.lab && w.ways.above && (w.ways.dives != self.dives || w.ways.open & !self.records.open != 0) {
            if w.ways.dives != self.dives {
                // The one before is over: what was brought up from it is counted, and the next begins with nothing. Where what is
                // left stays, only the first time down begins a run.
                if !w.ways.stays || self.dives == 0 {
                    self.records.gems_ever += (self.taken - self.records.counted).max(0) as u32;
                    self.records.counted = w.stats.taken;
                    self.records.runs += 1;
                }
                self.dives = w.ways.dives;
            }
            self.records.open |= w.ways.open;
            self.store.put("records", &self.records.to_text());
        }
        self.taken = w.stats.taken;
        self.keep_home();
        self.ends();
    }
    /// Once, when a run is over: what was done in it is counted.
    fn ends(&mut self) {
        let Some(w) = &self.world else { return };
        let ended = !self.lab && matches!(w.phase, Phase::Won | Phase::Lost);
        if ended && !self.over {
            for d in self.records.finish(w) { self.asks.push(Ask::Deed(d)); self.ui.say(&format!("Deed done: {}", d.info().0)); }
            let out = (w.phase == Phase::Won).then_some(w.player.gems);
            if gem_ui::SHOP && let (Some(day), Some(gems)) = (self.day, out) && let Some(t) = self.tape().map(|t| t.to_text()) { self.asks.push(Ask::Score { day, gems, tape: t }); }
            self.store.put("records", &self.records.to_text());
        }
        self.over = ended;
    }

    /// Goes on with the run that is saved. False when there is none.
    pub(crate) fn resume(&mut self) -> bool {
        let Some(w) = World::resume_as(&self.saved, self.home.clone(), Shown::of(&self.records)) else { return false };
        let (from, runs) = (self.saved.clone(), w.phase == Phase::Play && w.time > 0.);
        self.lab = false;
        self.enter(w);
        if runs { (self.held, self.alpha) = (crate::keep::BREATH, 1.); }
        self.roll(Start::From(from));
        true
    }

    pub fn act(&mut self, a: Action) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.party_acts(&a) { return; }
        // What is done from a menu happens between steps, and is as final.
        if let Action::ReadyItem(slot) = a { self.ready_item(slot); return; }
        self.due |= matches!(a, Action::UseItem(_) | Action::Pack(..) | Action::Locker(_) | Action::ToLocker | Action::Strap(_) | Action::LayArm(_) | Action::StowArm(_) | Action::ThrowArm | Action::Unarmed | Action::AssignLoadout(..) | Action::AssignBack(_) | Action::SheathLoadout | Action::Swap(..) | Action::Equip(_) | Action::EquipIn(..) | Action::ReadySupport(..) | Action::Guess(_) | Action::FaceCrown | Action::ClimbOut | Action::ContinueCycle);
        let does = self.tape.as_ref().and_then(|_| between(&a));
        match (a, &mut self.world) {
            (Action::Practice, _) => self.visit_yard(),
            (Action::Quit, _) if self.waiting.is_some() => self.visit_yard(),
            // The lab only ever leads back to itself, or out.
            (Action::Start { .. }, Some(_)) if self.lab => self.again(),
            (Action::Start { delver, seed }, _) => self.start(delver, seed),
            (Action::Resume, _) => { self.resume(); }
            (Action::Pause(on), _) => self.paused = on,
            (Action::Quit, _) => {
                // Walking away from a run in progress ends it; the summary screen has already done so.
                self.tape();
                self.world = None;
                self.paused = false;
                // The lab was never a run, and the one that is saved is still there.
                if std::mem::take(&mut self.lab) { return; }
                self.writes = None;
                self.saved.clear();
                self.store.put(&self.worlds.run(), "");
                self.notes();
            }
            (Action::Leave, _) => self.leaves(),
            (Action::World(what), _) => self.worlds_do(what),
            (Action::Exit, _) => self.asks.push(Ask::Exit),
            (Action::SettingsChanged, _) => { crate::keys::fill(&mut self.settings.keys); self.store.put("settings", &settings_text(&self.settings)); self.asks.push(Ask::Settings); }
            (Action::ClearRecords { village }, _) => self.clear_records(village),
            // The lab leaves no trace, not even of having been told.
            (Action::Told(line), _) => if !self.lab { self.records.learnt.told.push(line); self.store.put("records", &self.records.to_text()); },
            (Action::Sound(n), _) => self.asks.push(Ask::Sound(n)),
            (Action::Party(p), _) => self.asks.push(Ask::Party(p)),
            (Action::Market(a), _) => self.asks.push(Ask::Market(a)),
            (Action::Today, _) => self.asks.push(Ask::Today),
            (Action::Visit(n), _) => self.asks.push(Ask::Visit(n)),
            (Action::Which { here }, _) => self.asks.push(Ask::Which { here }),
            (Action::UseItem(i), Some(w)) => { let e = w.use_item(i); if !e.is_empty() { self.ui.say(&e); } self.events.append(&mut w.events); }
            // From the hand, as from the belt: it goes with the next step.
            (Action::Bench(n), Some(w)) => {
                self.pending = Input { bench: n, ..Default::default() };
                let fitting = (20..=30).contains(&n) && w.depth == 0 && w.outfitter();
                if matches!(n, 5 | 7 | 8 | 15 | 16) || fitting { self.paused = false; }
                if fitting && !self.settings.calm {
                    let (x, y) = w.floor.fitting_counter();
                    let (dx, dy) = (x - w.player.x, y - w.player.y);
                    self.view = View { yaw: dy.atan2(dx), pitch: (-0.12f32).atan2(dx.hypot(dy)) };
                }
            }
            (Action::WearPack, _) => self.pending.bag = true,
            (Action::Pack(i, from, to, item), Some(w)) => {
                if !w.move_in_pack(i, from, to, item) { self.ui.say("That place has changed."); }
                self.events.append(&mut w.events);
            }
            (Action::ChooseFind(weapon, mark), Some(w)) => {
                if !w.player.loot.choose(weapon, mark) { self.ui.say("That weapon is no longer packed."); }
            }
            (Action::Share(what), Some(w)) => { if !w.share(what) { self.ui.say("That handoff is no longer possible."); } }
            (Action::Locker(what), Some(w)) => {
                let mut next = w.clone();
                if !next.use_locker(what) { self.ui.say("No room, or that piece is already in use."); }
                else {
                    let tally = next.checkpoint_now();
                    if !self.lab && (tally.is_empty() || !self.store.put(&self.worlds.run(), &tally)) {
                        self.ui.say("The keeper could not write the tally. Nothing was moved.");
                    } else {
                        *w = next;
                        self.writes = None;
                        if !self.lab {
                            self.saved = tally;
                            self.home = w.home.clone();
                            self.store.put(&self.worlds.above(), &self.home.to_text());
                        }
                        self.ui.say("The keeper seals the new tally.");
                    }
                }
            }
            (Action::ToLocker, Some(w)) => { w.return_to_locker(); self.view = View { yaw: w.player.face, pitch: 0. }; }
            (Action::Strap(who), Some(w)) => { if !w.player.strap(who) { self.ui.say("That will not fit a free strap."); } }
            (Action::ThrowArm, Some(w)) => {
                let why = w.throw_held_arm();
                if why.is_empty() {
                    self.ui.ready = None;
                    self.paused = false;
                    self.events.append(&mut w.events);
                } else { self.ui.say(&why); }
            }
            (Action::Unarmed, Some(w)) => {
                let why = w.go_unarmed();
                if why.is_empty() {
                    self.ui.ready = None;
                    self.paused = false;
                    self.events.append(&mut w.events);
                } else { self.ui.say(&why); }
            }
            (Action::StowArm(who), Some(w)) => {
                if w.stow_arm(who) { self.events.append(&mut w.events); }
                else { self.ui.say("That weapon needs a free strap."); }
            }
            (Action::LayArm(who), Some(w)) => {
                if w.lay_arm(who) {
                    self.paused = false;
                    self.events.append(&mut w.events);
                } else { self.ui.say("That weapon cannot be laid down here."); }
            }
            (Action::Toss(i), _) => (self.pending.slot, self.pending.toss) = (i as u8 + 1, true),
            (Action::Work(k), Some(w)) => { if let Err(e) = w.work_bench(k) { self.ui.say(&e); } self.events.append(&mut w.events); }
            (Action::Swap(a, b), Some(w)) => w.swap(a, b),
            (Action::Equip(k), Some(w)) => { let e = w.equip(k); if !e.is_empty() { self.ui.say(&e); } }
            (Action::ReadySupport(hand, of), Some(w)) => {
                let e = w.ready_support(hand, of);
                if !e.is_empty() { self.ui.say(&e); }
                self.events.append(&mut w.events);
            }
            (Action::EquipIn(hand, k), Some(w)) => {
                let e = w.equip_in(hand, k);
                if !e.is_empty() { self.ui.say(&e); }
                self.events.append(&mut w.events);
            }
            (Action::AssignLoadout(hand, k), Some(w)) => {
                let why = w.assign_loadout(hand, k);
                if why.is_empty() { self.ui.ready = None; } else { self.ui.say(&why); }
                self.events.append(&mut w.events);
            }
            (Action::AssignBack(k), Some(w)) => {
                let why = w.assign_back(k);
                if !why.is_empty() { self.ui.say(&why); }
                self.events.append(&mut w.events);
            }
            (Action::SheathLoadout, Some(w)) => {
                let why = w.sheath_loadout();
                if why.is_empty() { self.ui.ready = None; } else { self.ui.say(&why); }
                self.events.append(&mut w.events);
            }
            (Action::Guess(n), Some(w)) => { let e = w.guess(&n); self.ui.say(if e.is_empty() { "All three are right, and settle." } else { &e }); }
            (Action::FaceCrown, Some(w)) => { w.face_crown(); self.view = View { yaw: w.player.face, pitch: 0. }; }
            (Action::ClimbOut, Some(w)) => w.climb_out(),
            (Action::ContinueCycle, Some(w)) => { w.continue_cycle(); self.view = View { yaw: w.player.face, pitch: 0. }; }
            (Action::ReadyItem(_), _) | (_, None) => {}
        }
        if let (Some(b), Some(r), Some(w)) = (does, &mut self.tape, &self.world) { r.between(b, w); }
    }

    /// Somebody else has written in the store: the run that can be gone on with is the one that lies there now.
    pub fn read_again(&mut self) { let saved = self.store.get(&self.worlds.run()); self.saved = if World::resume(&saved).is_some() { saved } else { String::new() }; }
    pub fn store(&self) -> &Store { &self.store }
    /// A tap still waiting for its first step belongs to the window that received it.
    pub(crate) fn lost_focus(&mut self) { self.pending = Input::default(); self.ui.ready = None; self.primary_down = false; self.item_press = false; self.opening_pack = false; }

    /// Leaving the program mid-run, or only looking away, keeps the run as it stands. The page may never be heard of again.
    pub fn leave(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.hosts_courtyard() { self.write_courtyard(); return; }
        if !self.keeps_all() || self.due || self.since > 0. || self.writes.is_some() { self.save(); }
    }
}

/// The run and the place above of the world that stands first, as they are kept, and whether that run goes on below ground.
fn taken_up(store: &Store, worlds: &mut Worlds, ui: &mut Ui) -> (String, home::Home, bool) {
    let saved = store.get(&worlds.run());
    let kept = World::resume(&saved);
    ui.kept = kept.as_ref().map(kept_as).unwrap_or_default();
    worlds.here().note = kept.as_ref().map(worlds::note).unwrap_or_default();
    shows(worlds, ui);
    let mut home = home::Home::from_text(&store.get(&worlds.above()));
    // A crash between writing the debit and the village record must not lose the signs.
    if !home.road && kept.as_ref().is_some_and(|w| w.home.road) {
        home.road = true;
        if !store.put(&worlds.above(), &home.to_text()) { ui.say("The signs are still saved only with this run."); }
    }
    if let Some(w) = &kept {
        let recent = home.hoist.newer(w.home.hoist);
        if recent != home.hoist {
            home.hoist = recent;
            if !store.put(&worlds.above(), &home.to_text()) { ui.say("The hoist receipt is saved with this run."); }
        }
    }
    let below = kept.as_ref().is_some_and(|w| !w.is_above());
    // What cannot be read is put aside, the last one only, for whoever may find out why. If it cannot be, it stays where it is
    // until there is another run.
    if kept.is_none() && !saved.is_empty() {
        if store.put("run-refused", &saved) { store.put(&worlds.run(), ""); }
        ui.say("The run you left could not be read. You will have to begin another.");
    }
    let saved = if kept.is_some() { saved } else { String::new() };
    (saved, home, below)
}
fn shows(worlds: &Worlds, ui: &mut Ui) { ui.worlds = worlds.all().iter().map(|k| (k.name.clone(), k.note.clone())).collect(); }
fn any_seed() -> u32 {
    let t = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    ((t ^ t >> 29).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as u32 % 1_000_000
}

/// What a menu asks for that writes the world, for the tape. Every action by name, so that a new one has to say which it is.
fn between(a: &Action) -> Option<Between> {
    Some(match a {
        Action::ReadyItem(_) => return None,
        Action::UseItem(i) => Between::UseItem(*i),
        Action::Swap(a, b) => Between::Swap(*a, *b),
        Action::Pack(i, a, b, held) => Between::Pack(*i, *a, *b, *held),
        Action::Equip(k) => Between::Equip(*k),
        Action::Locker(a) => Between::Locker(*a),
        Action::ToLocker => Between::ToLocker,
        Action::Strap(w) => Between::Strap(*w),
        Action::ThrowArm => Between::ThrowArm,
        Action::Unarmed => Between::Unarmed,
        Action::StowArm(w) => Between::StowArm(*w),
        Action::LayArm(w) => Between::LayArm(*w),
        Action::Share(s) => Between::Share(*s),
        Action::ChooseFind(w, mark) => Between::ChooseFind(*w, *mark),
        Action::EquipIn(hand, k) => Between::EquipIn(*hand, *k),
        Action::AssignLoadout(hand, k) => Between::AssignLoadout(*hand, *k),
        Action::AssignBack(k) => Between::AssignBack(*k),
        Action::SheathLoadout => Between::SheathLoadout,
        Action::ReadySupport(hand, of) => Between::ReadySupport(*hand, *of),
        Action::Guess(n) => Between::Guess(n.clone()),
        Action::FaceCrown => Between::FaceCrown,
        Action::ClimbOut => Between::ClimbOut,
        Action::ContinueCycle => Between::ContinueCycle,
        Action::Work(Work::Mend { .. }) => Between::Mend,
        Action::Work(Work::Bind(s)) => Between::Bind(*s),
        Action::Work(Work::Glow) => Between::Glow,
        Action::Work(Work::Snuff) => Between::Snuff,
        Action::Work(Work::Mould(s)) => Between::Mould(*s),
        Action::Work(Work::Heat) => Between::Heat,
        // It is one step's intent like any other, and on the tape as that.
        Action::WearPack | Action::Toss(_) | Action::Bench(_) | Action::Practice => return None,
        Action::Start { .. } | Action::Resume | Action::Pause(_) | Action::Quit | Action::Leave | Action::World(_) | Action::Exit | Action::ClearRecords { .. } | Action::SettingsChanged | Action::Told(_) | Action::Sound(_) | Action::Which { .. } | Action::Today | Action::Visit(_) | Action::Party(_) | Action::Market(_) => return None,
    })
}

/// Where the head is after it was turned by so much.
fn turn(view: &mut View, by: (f32, f32)) { (view.yaw, view.pitch) = ((view.yaw + by.0).rem_euclid(std::f32::consts::TAU), (view.pitch + by.1).clamp(gem_core::tuning::traversal::LOOK_DOWN, 1.2)); }
/// What the hands do, as the rules hear it: towards where the eyes are, and with every press that has not been given yet.
fn pressed(w: &World, view: &View, p: &Input, hands: &Hands, playing: bool, helps: bool) -> Input {
    let h = &hands.input;
    // What was thrown out of the satchel's window goes all the same, to where the eyes were left.
    if !playing { return if p.bench != 0 { Input { bench: p.bench, aim: Some(view.yaw), pitch: view.pitch, ..Input::default() } } else if p.toss { Input { slot: p.slot, toss: true, toss_force: p.toss_force, aim: Some(view.yaw), pitch: view.pitch, ..Input::default() } } else { Input::default() }; }
    let (s, c) = view.yaw.sin_cos();
    let attack = if h.combat { h.attack } else { p.attack | h.attack };
    Input {
        mx: -s * h.mx - c * h.my, my: c * h.mx - s * h.my, pitch: view.pitch, aim: Some(view.yaw + if hands.device == Device::Keyboard || !helps { 0. } else { assist(w, view.yaw) }), sprint: h.sprint, jump: p.jump | h.jump, low: p.low | h.low, attack, combat: p.combat | h.combat, offhand: p.offhand | h.offhand, offhand_draw: p.offhand_draw | h.offhand_draw, throw_arm: p.throw_arm | h.throw_arm, kick: p.kick | h.kick, use_: p.use_ | h.use_, use_held: h.use_held, lamp: p.lamp | h.lamp,
        bar: p.bar | h.bar, mark: p.mark | h.mark, drop_key: p.drop_key | h.drop_key, bag: p.bag | h.bag, next: p.next | h.next, prev: p.prev | h.prev, slot: if h.slot > 0 { h.slot } else { p.slot }, toss: if h.slot > 0 { h.toss } else { p.toss }, toss_force: if h.slot > 0 { h.toss_force } else { p.toss_force }, power: p.power | h.power, heavy: p.heavy | h.heavy, bench: if p.bench != 0 { p.bench } else { h.bench },
        loadout: if h.loadout != 0 { h.loadout } else { p.loadout },
    }
}
/// What is left of it for the next step, once one has had it. A long picture has several steps in it: what was only tapped is in the
/// first of them, as it is where pictures are short, and what is kept down is in all.
fn still_down(p: &Input, press: &Press, held: bool) -> Input {
    Input { mx: p.mx, my: p.my, aim: p.aim, pitch: p.pitch, sprint: p.sprint, use_held: p.use_held && held, attack: press.blow && held, combat: press.combat && held, offhand: press.offhand && held, offhand_draw: p.offhand_draw && press.offhand && held, heavy: press.heavy && held, power: press.power && held, ..Input::default() }
}
/// Whether a blow on somebody else lands at hand or in plain view of the player.
fn felt(w: &World, e: &Event) -> bool {
    let p = &w.player;
    (e.x - p.x).hypot(e.y - p.y) < AT_HAND || gem_core::nav::clear(&w.floor, p.x, p.y, e.x, e.y, false)
}
/// So near, in tiles, a blow is felt whatever ledge or post is between.
const AT_HAND: f32 = 3.;
/// What is said just now, to be heard.
impl Game {
    pub fn speech(&self) -> Option<gem_audio::speech::Speech> {
        let w = self.world.as_ref().filter(|w| w.phase == Phase::Play)?;
        if w.is_above() { return self.yard_voice.audio(w, f64::from(self.time)); }
        let (line, m) = self.ears.as_ref()?.speaks(w)?;
        let (piece, starts) = line.piece_at(f64::from(w.time))?;
        let letters = piece.chars().count();
        Some(gem_audio::speech::Speech { words: gem_audio::babble::Words::new(piece), throat: throat(line, m), within: (gem_talk::talk::takes(letters) - gem_talk::talk::LEAD) as f32, starts, elapsed: f64::from(w.time) - starts, x: m.x, y: m.y, over_menu: false })
    }
}
/// The same line to read: as many of its letters as have been spoken.
fn written<'a>(l: &'a gem_talk::talk::Line, m: &gem_core::Mob, now: f64) -> gem_ui::Speech<'a> {
    use gem_talk::{facts::Mood, rules::Reading};
    let all = l.text.chars().count();
    // What was cut off is short already, and nobody speaks any longer.
    let spoken = if l.cut || now >= l.end { all } else { l.spoken(now).min(all) };
    let loud = match l.reading { Reading::Calm => gem_ui::Loud::Said, Reading::Low => gem_ui::Loud::Whispered, Reading::Raised => gem_ui::Loud::Shouted };
    gem_ui::Speech { who: l.who.name(), mob: m.id, at: l.at, text: &l.text, spoken, left: (l.end - now).max(0.) as f32, loud, afraid: matches!(l.mood, Mood::Afraid | Mood::Hurt), over_menu: false }
}
/// The body of whoever speaks, and how it is with them, as far as what they believe goes.
fn throat(l: &gem_talk::talk::Line, m: &gem_core::Mob) -> gem_audio::throat::Throat {
    use gem_talk::{facts::Mood, rules::Reading};
    let raised = match l.reading { Reading::Calm => 0., Reading::Low => -0.6, Reading::Raised => 0.8 };
    let (afraid, hurt) = match l.mood { Mood::Easy => (0., 0.), Mood::Uneasy => (0.2, 0.), Mood::Afraid => (0.6, 0.), Mood::Hurt => (0.3, 0.8) };
    gem_audio::throat::Throat::mob(m, Some(l.who.name())).feels(gem_audio::throat::Feels { afraid, hurt, raised, tired: 0. }).speaking()
}

/// Thumbs are not mice: a blow or a ball bends a few degrees towards whatever is nearly in front.
fn assist(w: &World, yaw: f32) -> f32 {
    let p = &w.player;
    let turn = |x: f32, y: f32| ((y - p.y).atan2(x - p.x) - yaw + 3. * std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    w.mobs.iter().filter(|m| m.fightable() && m.kind != MobKind::Keeper && !gem_core::folk::is(m.kind) && (m.x - p.x).hypot(m.y - p.y) < 12.).map(|m| turn(m.x, m.y)).filter(|a| a.abs() < 0.12).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.)
}

/// The step, the patience with it, and how sharp. Before there was a choice of that the best was what is Retro now: whoever had the
/// best of it begins with the sharpest, and whoever had less stays where that was.
fn found_from(t: &str) -> Option<(u32, usize, f32)> {
    let mut p = t.split(' ');
    let (step, patience) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    Some((match p.next() { Some(s) => s.parse().ok()?, None if step == 0 => 1, None => 4 }, step, patience))
}
fn settings_text(s: &Settings) -> String {
    let b = |v: bool| v as u8;
    format!("set1 volume={} music={} shake={} flashes={} toggle_sprint={} captions={} subtitles={} heads={} contrast={} scale={} fullscreen={} fov={} turn={} invert={} bob={} eyes={} calm={} marks={} wounds={} quality={} sharp={} prefer={} rate={} heavy={} quick={} assist={} pad_deadzone={} simple={} kick={} keys={}", s.volume, s.music, b(s.shake), b(s.flashes), b(s.toggle_sprint), b(s.captions), b(s.subtitles), b(s.over_heads), b(s.high_contrast), s.ui_scale, b(s.fullscreen), s.fov, s.sensitivity, b(s.invert_y), b(s.bob), b(s.eyes), b(s.calm), b(s.marks), s.wounds.word().to_lowercase(), s.quality, s.sharp, s.prefer, s.rate, b(s.toggle_heavy), s.quick, b(s.assist), s.pad_deadzone, b(s.simple), crate::keys::VERSION,
        s.keys.map(|k| k.to_string()).join(","))
}
#[cfg(any(test, not(target_arch = "wasm32")))]
pub(crate) fn settings_from(t: &str) -> Settings { settings_and_moved(t).0 }
/// The same, and which of the player's keys are others than they were when that was written.
fn settings_and_moved(t: &str) -> (Settings, Vec<crate::keys::Moved>) {
    let mut s = Settings::default();
    let (mut sharp, mut kicks) = (None, 0);
    for (k, v) in t.split(' ').filter_map(|p| p.trim().split_once('=')) {
        let (n, on) = (v.parse::<f32>().ok().filter(|n| n.is_finite()), v == "1");
        match k {
            "volume" => s.volume = n.unwrap_or(s.volume).clamp(0., 1.), "music" => s.music = n.unwrap_or(s.music).clamp(0., 1.),
            "shake" => s.shake = on, "flashes" => s.flashes = on, "toggle_sprint" => s.toggle_sprint = on, "captions" => s.captions = on, "subtitles" => s.subtitles = on, "heads" => s.over_heads = on, "contrast" => s.high_contrast = on,
            "scale" => s.ui_scale = n.unwrap_or(1.).clamp(1., 2.) as u32, "fullscreen" => s.fullscreen = on,
            "fov" => s.fov = n.unwrap_or(s.fov).clamp(70., 110.), "turn" => s.sensitivity = n.unwrap_or(s.sensitivity).clamp(0.2, 3.), "invert" => s.invert_y = on, "bob" => s.bob = on, "eyes" => s.eyes = on, "calm" => s.calm = on, "marks" => s.marks = on,
            "wounds" => s.wounds = gem_core::wounds::Bites::ALL.into_iter().find(|b| b.word().eq_ignore_ascii_case(v)).unwrap_or_default(),
            "quality" => s.quality = n.unwrap_or(0.).clamp(0., (gem_ui::QUALITY.len() - 1) as f32) as u32,
            "sharp" => sharp = Some(n.unwrap_or(0.).clamp(0., (gem_ui::SHARP.len() - 1) as f32) as u32),
            "kick" => kicks = v.parse().unwrap_or(0),
            "prefer" => s.prefer = n.unwrap_or(0.).clamp(0., (gem_ui::PREFER.len() - 1) as f32) as u32, "rate" => s.rate = n.unwrap_or(0.).clamp(0., (gem_ui::RATE.len() - 1) as f32) as u32,
            "heavy" => s.toggle_heavy = on, "assist" => s.assist = on,
            "simple" => s.simple = on, "pad_deadzone" => s.pad_deadzone = n.unwrap_or(s.pad_deadzone).clamp(0., 0.50),
            "quick" => s.quick = v.parse().ok().filter(|k| matches!(k, 1..=6 | 8..=19)).unwrap_or(5),
            "keys" => for (to, k) in s.keys.iter_mut().zip(v.split(',')) { *to = k.parse().unwrap_or(0); },
            _ => {}
        }
    }
    let moved = crate::keys::moved(&mut s.keys, kicks);
    // Whoever chose to have less drawn before there was a choice of this keeps the picture that was chosen.
    s.sharp = sharp.unwrap_or(if s.quality > 1 { 4 } else { 0 });
    (s, moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_survive_the_trip() {
        let s = Settings { volume: 0.25, shake: false, ui_scale: 2, captions: true, subtitles: false, over_heads: false, fov: 101., sensitivity: 0.4, invert_y: true, bob: false, eyes: false, calm: true, marks: false, wounds: gem_core::wounds::Bites::Full, quality: 2, sharp: 3, prefer: 1, rate: 4, toggle_heavy: true, quick: 15, assist: false, simple: true, pad_deadzone: 0.08, keys: std::array::from_fn(|i| i as u16 + 3), ..Settings::default() };
        assert_eq!(settings_from(&settings_text(&s)), s);
        assert_eq!(settings_from("rubbish volume=NaN scale=900 quality=77 sharp=88 wounds=dire keys=x"), Settings { ui_scale: 2, quality: gem_ui::QUALITY.len() as u32 - 1, sharp: gem_ui::SHARP.len() as u32 - 1, ..Settings::default() });
        assert!(!settings_from("set1 volume=0.8").simple, "nobody loses the buttons they know");
        assert_eq!(settings_from("set1 volume=0.8").quality, 0, "what was kept before there was a choice is left to the renderer");
        // Less than the full picture was chosen when there was nothing sharper than Retro. The full one means as good as can be.
        assert_eq!([1, 2, 3].map(|q| settings_from(&format!("set1 quality={q}")).sharp), [0, 4, 4]);
        assert_eq!(settings_from("set1 quality=2 sharp=0").sharp, 0);
    }

    /// Whoever saved before one could choose where it is written keeps what was chosen, whether that was to read or not.
    #[test]
    fn old_settings_still_load_and_still_say_whether_to_read_what_is_said() {
        for on in [false, true] {
            let s = settings_from(&format!("set1 volume=0.25 captions=1 subtitles={} contrast=1 scale=2", on as u8));
            assert_eq!(s, Settings { volume: 0.25, captions: true, subtitles: on, over_heads: true, high_contrast: true, ui_scale: 2, ..Settings::default() });
        }
        // What an older game wrote down and this one does not ask spoils nothing round it.
        assert_eq!(settings_from("set1 volume=0.25 touch=1 fov=101 left_touch=1 simple=1"), Settings { volume: 0.25, fov: 101., simple: true, ..Settings::default() });
        for (subtitles, over_heads) in [(true, true), (true, false), (false, true), (false, false)] {
            let s = Settings { subtitles, over_heads, ..Settings::default() };
            assert_eq!(settings_from(&settings_text(&s)), s);
        }
    }

    #[test]
    fn the_letters_of_a_greeting_come_with_its_noise() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.hub = true;
        g.start(Delver::Vagrant, Some(5));
        let (mut was, mut steps, mut all) = (0, 0, 0);
        for _ in 0..60 * 30 {
            g.frame(DT, &hands(Input::default(), (0., 0.)));
            let Some(s) = g.yard_voice.subtitle(g.world.as_ref().unwrap(), f64::from(g.time)) else { if was > 0 { break; } continue };
            assert_eq!(s.who, "Marek");
            assert!(s.spoken >= was && s.spoken <= was + 3, "{} letters at once", s.spoken - was);
            (steps, all, was) = (steps + (s.spoken > was) as usize, s.text.chars().count(), s.spoken);
        }
        assert!(was == all && steps * 2 > all, "{was} of {all} in {steps} steps");
    }

    /// Whatever cries can be read of. What the player does to themselves they know.
    #[test]
    fn all_that_cries_has_a_caption() {
        let cries: Vec<Ev> = gem_audio::patches::every().filter(|e| (0..4).any(|n| gem_audio::cry::of(*e, n as f32).is_some())).collect();
        assert!(cries.len() > 30, "{cries:?}");
        for e in cries { assert!(gem_ui::caption_of(e).is_some() || matches!(e, Ev::Hurt | Ev::Die), "{e:?} is heard and cannot be read"); }
    }

    fn hands<'a>(input: Input, look: (f32, f32)) -> Hands<'a> { Hands { input, look, press: Press::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() } }
    #[test]
    fn setting_down_a_weapon_from_the_armory_returns_to_play_with_its_release_event() {
        let mut game = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        let mut world = World::lab(7);
        let hand = gem_core::wield::Hand::Left;
        world.player.weapons = vec![Weapon::Sword, Weapon::Greatsword];
        assert!(world.equip_in(hand, Weapon::Greatsword).is_empty());
        game.world = Some(world);
        game.paused = true;
        game.act(Action::LayArm(Weapon::Greatsword));
        assert!(!game.paused);
        let lay = game.events.iter().find_map(|e| e.weapon_lay()).unwrap();
        assert_eq!(lay.hand, hand);
        assert_eq!(lay.weapon, Weapon::Greatsword);
        assert_eq!(game.world.as_ref().unwrap().lost.last().unwrap().id, lay.loose);
    }

    #[test]
    fn selecting_an_item_waits_for_a_fresh_primary_press_on_every_device() {
        for device in [Device::Keyboard, Device::Pad] {
            let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
            let mut w = World::lab(7);
            w.mobs.clear();
            w.player.items = vec![Item::Swiftness, Item::Bomb];
            g.enter(w);
            let frame = |g: &mut Game, input: Input, blow| {
                g.frame(1. / 60., &Hands { device, press: Press { blow, combat: blow, belt_select: (input.slot == 1).then_some(0), ..Press::default() }, ..hands(input, (0., 0.)) });
            };
            for _ in 0..3 { frame(&mut g, Input::default(), false); }
            frame(&mut g, Input { slot: 1, attack: true, combat: true, ..Default::default() }, true);
            assert_eq!(g.ui.ready, Some((0, Item::Swiftness)));
            assert_eq!(g.out.casting, Some((Item::Swiftness, 0)));
            for _ in 0..20 { frame(&mut g, Input { attack: true, combat: true, ..Default::default() }, true); }
            assert!(g.world.as_ref().unwrap().player.using.is_none());
            frame(&mut g, Input::default(), false);
            for _ in 0..90 { frame(&mut g, Input { attack: true, combat: true, ..Default::default() }, true); }
            let p = &g.world.as_ref().unwrap().player;
            assert!(p.swift_until > 0. && p.at(0).is_none() && p.at(1) == Some(Item::Bomb), "{device:?}");
            assert_ne!(p.act, gem_core::Act::Attack);
            g.act(Action::ReadyItem(1));
            assert_eq!(g.ui.ready, Some((1, Item::Bomb)));
            g.lost_focus();
            assert!(g.ui.ready.is_none());
        }
    }

    #[test]
    fn the_courtyard_inventory_key_opens_the_inventory_beside_the_outfitter() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        let mut w = World::above(5, Delver::ALL[0]);
        let (x, y) = w.floor.fitting_stand();
        w.lab_stand(x + 1.6, y);
        assert!(w.outfitter());
        g.world = Some(w);
        let mut h = hands(Input::default(), (0., 0.));
        h.press.inventory = true;
        h.device = Device::Pad;
        g.frame(DT, &h);
        assert!(g.paused);
        g.frame(DT, &hands(Input::default(), (0., 0.)));
        assert_eq!(g.out.screen, gem_ui::Screen::Satchel);
        assert!(g.world.as_ref().unwrap().player.wears_satchel());
    }

    #[test]
    fn courtyard_residents_speak_on_arrival_and_when_asked() {
        use gem_core::folk::{OUTFITTER, PEOPLE, voice};
        let atlas = gem_art::Atlas::load();
        for seed in [5, 23, 71] {
            let mut g = Game::new(&atlas, Store::Nowhere);
            g.hub = true;
            g.start(Delver::Vagrant, Some(seed));
            g.frame(DT, &hands(Input::default(), (0., 0.)));
            let w = g.world.as_ref().unwrap();
            assert!(w.is_above());
            assert_eq!(g.yard_voice.subtitle(w, f64::from(g.time)).unwrap().who, "Marek", "{seed}");
            let words = g.speech().expect("Marek greets a new delver");
            if seed == 5 {
                let render = |speech| {
                    let mut r = gem_audio::Recorder::new(48000, 1);
                    let mut samples = vec![];
                    r.speech(speech);
                    r.frame(Some(w), g.view, &[], false, 1., 0., 0.9, &mut samples);
                    samples
                };
                let (spoken, quiet) = (render(Some(words)), render(None));
                let difference = spoken.iter().zip(quiet).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
                assert!(difference > 0.01, "Marek should be audible from the start, difference {difference}");
            }
        }
        let mut g = Game::new(&atlas, Store::Nowhere);
        g.hub = true;
        g.start(Delver::Vagrant, Some(5));
        for who in PEOPLE.iter().chain([&OUTFITTER]) {
            g.yard_voice = Default::default();
            let w = g.world.as_mut().unwrap();
            let m = w.mobs.iter().find(|m| m.kind == who.kind).expect("a resident in the yard");
            let (x, y) = (m.x, m.y);
            let near = [1.35, 1.8, 2.15, 0.9].into_iter().flat_map(|reach| (0..16).map(move |n| {
                let (s, c) = (n as f32 * std::f32::consts::TAU / 16.).sin_cos();
                (x + c * reach, y + s * reach)
            })).find(|&(a, b)| w.floor.flags[w.floor.idx(a, b)] & gem_core::map::SOLID == 0
                && gem_core::nav::clear(&w.floor, a, b, x, y, false)
                && (w.floor.ground_at(a, b) - w.floor.ground_at(x, y)).abs() < 0.42)
                .unwrap_or_else(|| panic!("no place to approach {} at ({x}, {y}), height {}", who.name, w.floor.ground_at(x, y)));
            w.lab_stand(near.0, near.1);
            g.view.yaw = (y - near.1).atan2(x - near.0);
            g.frame(DT, &hands(Input::default(), (0., 0.)));
            let w = g.world.as_ref().unwrap();
            assert_eq!(g.yard_voice.subtitle(w, f64::from(g.time)).unwrap().who, who.name);
            assert!(g.speech().is_some());
            if who.kind == OUTFITTER.kind { continue; }
            g.frame(DT, &hands(Input { use_: true, ..Default::default() }, (0., 0.)));
            let w = g.world.as_ref().unwrap();
            assert!(g.events.iter().any(|e| voice::heard(w, e).is_some_and(|(p, _)| p.kind == who.kind)), "Use reached {}", who.name);
            assert_eq!(g.yard_voice.subtitle(w, f64::from(g.time)).unwrap().text, voice::words(who.hello));
        }
    }

    /// The two who stand guard are heard from where they stand, each in the voice of their own bones, and each piece within its time.
    #[test]
    fn the_guards_below_are_heard_in_voices_of_their_own() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        // The player stands within hearing and out of their sight, and nobody else comes by.
        let beside = |seed| {
            let mut w = World::new(seed, Delver::Vagrant);
            let two = w.pair?;
            w.mobs.retain(|m| two.contains(&m.id));
            let (x, y) = w.mobs.first().map(|m| (m.x, m.y))?;
            let deaf: Vec<bool> = w.floor.flags.iter().map(|g| g & gem_core::map::OPAQUE != 0).collect();
            let mut walk = gem_core::nav::Field::new(&w.floor);
            walk.flood(x, y, &deaf, 9);
            let near = (0..w.floor.w * w.floor.h).map(|i| ((i % w.floor.w) as f32 + 0.5, (i / w.floor.w) as f32 + 0.5)).find(|p| (3. ..8.).contains(&(p.0 - x).hypot(p.1 - y)) && walk.at(p.0, p.1) != gem_core::nav::FAR
                && w.floor.flags[w.floor.idx(p.0, p.1)] & gem_core::map::SOLID == 0 && w.floor.room_of(p.0, p.1) >= 0 && w.mobs.iter().all(|m| !gem_core::nav::clear(&w.floor, m.x, m.y, p.0, p.1, false)))?;
            (w.player.x, w.player.y) = near;
            Some(w)
        };
        let mut w = (0..60).find_map(beside).expect("a first floor with the two of them");
        let mut ears = gem_talk::Ears::new(w.seed, 1, gem_talk::Said::default());
        let mut voices = std::collections::BTreeMap::new();
        let (mut read, mut whole) = ((0., 0), 0);
        for _ in 0..60 * 60 {
            w.step(&Input::default());
            ears.step(&w);
            w.events.clear();
            (g.world, g.ears) = (Some(w), Some(ears));
            // To read there is as much of it as has been heard, never less than a moment ago, and in the end all.
            let now = g.world.as_ref().unwrap();
            if let Some((l, m)) = g.ears.as_ref().unwrap().speaks(now) {
                let s = written(l, m, f64::from(now.time));
                assert!(s.mob == m.id && s.who == l.who.name() && s.spoken <= l.text.chars().count());
                if read.0 == s.at { assert!(s.spoken >= read.1 || l.cut, "{}: {} after {}", l.text, s.spoken, read.1); }
                if f64::from(now.time) >= l.end { assert_eq!(s.spoken, l.text.chars().count(), "{}", l.text); whole += 1; }
                read = (s.at, s.spoken);
            }
            if let Some(s) = g.speech() {
                let at = g.world.as_ref().unwrap().mobs.iter().any(|m| (m.x, m.y) == (s.x, s.y));
                assert!(at && !s.words.text().is_empty() && s.elapsed >= -gem_talk::talk::LEAD - 1e-6 && !s.over_menu, "{}", s.words.text());
                voices.insert(g.ears.as_ref().unwrap().speaks(g.world.as_ref().unwrap()).unwrap().0.who.name(), s.throat);
            }
            (w, ears) = (g.world.take().unwrap(), g.ears.take().unwrap());
        }
        assert!(whole > 0, "no line was read to its end");
        let (nine, four) = (voices["Nine"], voices["Four"]);
        assert!(nine.of == gem_matter::Stuff::Bone && four.pitch > nine.pitch * 1.2, "{nine:?} {four:?}");
    }

    #[test]
    fn speaking_to_marek_opens_his_offers_and_accepting_reveals_gear() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        let mut w = World::above(5, Delver::Vagrant);
        let (x, y) = w.floor.fitting_stand();
        let counter = w.floor.fitting_counter();
        w.lab_stand(x + 1.6, y);
        g.view = View { yaw: (y - w.player.y).atan2(x - w.player.x), pitch: 0. };
        w.step(&Input { aim: Some(g.view.yaw), ..Default::default() });
        g.world = Some(w);
        g.frame(1. / 60., &hands(Input::default(), (0., 0.)));
        assert!(g.world.as_ref().unwrap().looking_at_outfitter());
        g.frame(1. / 60., &hands(Input { use_: true, ..Default::default() }, (0., 0.)));
        assert!(g.paused);
        assert!(g.speech().is_some_and(|s| s.over_menu));
        assert_eq!(g.out.screen, gem_ui::Screen::Satchel);
        assert_eq!(g.world.as_ref().unwrap().player.arms.kit, 0);
        g.act(Action::Bench(25));
        g.frame(1. / 60., &hands(Input::default(), (0., 0.)));
        assert_eq!(g.world.as_ref().unwrap().player.weapon, Weapon::Spear);
        assert!(g.events.iter().any(|e| e.kind == Ev::Outfit && (e.x, e.y) == counter));
        assert!(!g.paused);
        assert_eq!(g.yard_voice.subtitle(g.world.as_ref().unwrap(), f64::from(g.time)).unwrap().text, gem_core::folk::voice::FITTED);
    }

    #[test]
    fn drag_from_the_belt_into_the_ground_pack_and_take_it_back() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        let mut w = World::lab(5);
        w.mobs.clear();
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py) = (6.5, 7.5, 6.5, 7.5);
        (p.items, p.gaps, p.slots) = (vec![Item::Healing, Item::Bomb], 0, 16);
        g.world = Some(w);
        g.view = View { yaw: 0., pitch: 0. };
        let project = |x: f32, y: f32, _: f32| (320. + (y - 7.5) * 150., 160. - (x - 7.5) * 150.);
        let frame = |g: &mut Game, input, press| {
            g.frame(1. / 60., &Hands { press, to_ui: &project, ..hands(input, (0., 0.)) });
        };
        frame(&mut g, Input::default(), Press::default());
        frame(&mut g, Input::default(), Press { inventory: true, ..Press::default() });
        assert!(g.ui.packing() && !g.paused && g.out.pack.is_some());
        let w = g.world.as_ref().unwrap();
        let i = w.open_pack().unwrap();
        let (x, y) = w.satchel_spot(i, 9).unwrap();
        let pocket = project(x, y, 0.);
        let belt = g.out.anchors.belt[0];
        let click = |g: &mut Game, q, down: bool| {
            frame(g, Input { attack: down, ..Default::default() }, Press { pointer: Some(q), down_now: down, held: down, up_now: !down, blow: down, ..Default::default() });
        };
        click(&mut g, belt, true);
        click(&mut g, pocket, false);
        assert_eq!(g.world.as_ref().unwrap().player.at(0), Some(Item::Healing), "the hands are still lowering the satchel");
        for _ in 0..(gem_ui::SET_DOWN * 60.).ceil() as usize + 1 { frame(&mut g, Input::default(), Press::default()); }
        click(&mut g, belt, true);
        click(&mut g, pocket, false);
        let w = g.world.as_ref().unwrap();
        assert_eq!(w.player.at(0), None);
        assert_eq!(w.satchel_holds(i)[0].1, 9);
        g.frame(1. / 60., &Hands { to_ui: &project, ..hands(Input::default(), (0., 0.)) });
        for q in [pocket, belt] { click(&mut g, q, true); click(&mut g, q, false); }
        assert_eq!(g.world.as_ref().unwrap().player.at(0), Some(Item::Healing));
        click(&mut g, belt, true);
        click(&mut g, pocket, false);
        frame(&mut g, Input { slot: 3, ..Default::default() }, Press { pointer: Some(pocket), belt_key: Some(2), ..Default::default() });
        let w = g.world.as_ref().unwrap();
        assert_eq!(w.player.at(2), Some(Item::Healing));
        assert!(w.player.using.is_none() && w.satchel_holds(i).is_empty());
        frame(&mut g, Input::default(), Press { back: true, ..Press::default() });
        frame(&mut g, Input::default(), Press::default());
        assert!(!g.ui.packing() && !g.paused && g.world.as_ref().unwrap().player.wears_satchel());
    }

    #[test]
    fn a_pad_opens_the_satchel_that_stands_on_the_floor() {
        for (how, input, press) in [("a tap on Back", Input::default(), Press { inventory: true, ..Press::default() }),
            ("L3 held in", Input { bag: true, ..Input::default() }, Press::default())]
        {
            let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
            let mut w = World::lab(5);
            w.mobs.clear();
            let p = &mut w.player;
            (p.x, p.y, p.px, p.py) = (6.5, 7.5, 6.5, 7.5);
            (p.items, p.gaps, p.slots) = (vec![Item::Healing, Item::Bomb], 0, 16);
            g.world = Some(w);
            g.view = View { yaw: 0., pitch: 0. };
            let frame = |g: &mut Game, input, press| g.frame(1. / 60., &Hands { press, device: Device::Pad, ..hands(input, (0., 0.)) });
            frame(&mut g, Input::default(), Press::default());
            frame(&mut g, input, press);
            for _ in 0..(gem_ui::SET_DOWN * 60.).ceil() as usize + 1 {
                assert!(g.ui.packing() && !g.paused && g.out.pack.is_some(), "{how}");
                frame(&mut g, Input::default(), Press::default());
            }
            assert!(!g.world.as_ref().unwrap().player.wears_satchel(), "{how}");
            frame(&mut g, Input::default(), Press { back: true, ..Press::default() });
            frame(&mut g, Input::default(), Press::default());
            assert!(!g.ui.packing() && !g.paused && g.world.as_ref().unwrap().player.wears_satchel(), "{how}");
        }
    }

    #[test]
    fn being_struck_shuts_the_open_satchel_and_leaves_it_there() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        let mut w = World::lab(5);
        w.mobs.clear();
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py) = (6.5, 7.5, 6.5, 7.5);
        (p.items, p.gaps, p.slots) = (vec![Item::Healing, Item::Bomb], 0, 16);
        g.world = Some(w);
        g.view = View { yaw: 0., pitch: 0. };
        let frame = |g: &mut Game, press| g.frame(1. / 60., &Hands { press, ..hands(Input::default(), (0., 0.)) });
        frame(&mut g, Press::default());
        frame(&mut g, Press { inventory: true, ..Press::default() });
        for _ in 0..30 { frame(&mut g, Press::default()); }
        assert!(g.ui.packing() && !g.paused);
        let w = g.world.as_mut().unwrap();
        let id = w.lab_guard(6.5, 8.5, false);
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        m.face = -std::f32::consts::FRAC_PI_2;
        m.set(gem_core::Mode::Windup);
        let mut struck = false;
        for _ in 0..120 {
            frame(&mut g, Press::default());
            struck = g.events.iter().any(|e| e.kind == Ev::Hurt);
            assert_eq!(g.ui.packing(), !struck, "it is open until the blow lands");
            if struck { break; }
        }
        assert!(struck, "it never hit");
        g.world.as_mut().unwrap().mobs.clear();
        for _ in 0..30 { frame(&mut g, Press::default()); }
        assert!(g.playing() && !g.ui.packing() && g.out.pack.is_none(), "the hands are free");
        let w = g.world.as_ref().unwrap();
        assert!(!w.player.wears_satchel() && w.open_pack().is_some(), "it stands where it was set down");
    }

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

    /// By hand at an uneven rate, with thumbs, through the satchel, then by the bot down a stair: the tape of it is that run, and
    /// shows it from the same eyes. The same for one that is come back to, and nothing of the lab.
    #[test]
    fn a_run_on_tape_plays_back_the_same() {
        use gem_core::tape::{Entry, Player};
        let state = |w: &World| { let p = &w.player; format!("{:?}", (w.depth, w.time, w.alarm, (p.x, p.y, p.face, p.oil, p.gems, p.lives, p.weapon, &p.items), w.mobs.iter().map(|m| (m.id, m.x, m.y, m.hp, m.mode)).collect::<Vec<_>>(), &w.grains, &w.floor.things)) };
        let same = |g: &mut Game| {
            let t = Tape::from_text(&g.tape().unwrap().to_text()).unwrap();
            let (mut w, mut p) = Player::new(&t).unwrap();
            while p.step(&mut w) { w.events.clear(); }
            assert_eq!((p.parted(), p.at(), p.view()), (None, t.steps(), g.view));
            assert_eq!(state(&w), state(g.world.as_ref().unwrap()));
            t
        };
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.start(Delver::Ratcatcher, Some(TAPED));
        assert!(g.tape().is_none(), "nobody asked for it");
        g.record(true);
        g.start(Delver::Ratcatcher, Some(TAPED));
        // Hand control to the player before the first tap, just as in the refresh-rate test.
        assert_eq!(steps(&mut g, 0., Input::default()), 0);
        assert!(g.playing());
        for n in 0..900 {
            let i = Input { mx: 0.3, my: -1., sprint: n % 200 > 150, attack: n % 90 == 0, lamp: n % 400 == 399, use_: n % 50 == 0, ..Input::default() };
            let mut h = hands(i, ((n as f32 * 0.05).sin() * 0.04, 0.002));
            if n > 500 { h.device = Device::Pad; }
            g.frame([1. / 144., 1. / 60., 1. / 25.][n % 3], &h);
            if n == 0 { assert!(g.pending.attack, "the opening tap is waiting for its tick"); }
            match n {
                200 => g.act(Action::Swap(0, 1)),
                300 => { g.act(Action::Pause(true)); g.act(Action::Equip(Weapon::Pistol)); }
                310 => { g.act(Action::UseItem(1)); g.act(Action::Pause(false)); }
                // The hands have put away what was used, and are free to throw.
                335 => { assert!(g.world.as_ref().unwrap().player.using.is_none()); g.act(Action::Pause(true)); g.act(Action::Toss(0)); g.act(Action::Pause(false)); }
                338 => assert!(g.world.as_ref().unwrap().lost.iter().any(|l| l.goods().is_some()), "it is out of the window and in the air"),
                _ => {}
            }
        }
        let w = g.world.as_ref().unwrap();
        assert!(w.player.weapon == Weapon::Pistol && w.player.items.len() < 2 && w.phase == Phase::Play);
        same(&mut g);
        g.bot = Some(Bot::new(false));
        for _ in 0..60 * 60 * 10 { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); if g.world.as_ref().is_some_and(|w| w.depth == 2 && w.phase == Phase::Play || w.phase == Phase::Lost) { break; } }
        for _ in 0..100 { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); }
        assert_eq!(g.world.as_ref().unwrap().depth, 2, "it is to get down a stair");
        let t = same(&mut g);
        println!("{} steps, {} bytes", t.steps(), t.to_text().len());
        // The three from the satchel, and before them how much of a wound is felt.
        assert_eq!(t.entries.iter().filter(|e| matches!(e, Entry::Between(_))).count(), 4);
        g.act(Action::Resume);
        for _ in 0..200 { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); }
        assert!(matches!(same(&mut g).start, Start::From(_)));
        let steps = g.tape().unwrap().steps();
        g.act(Action::Quit);
        assert_eq!(g.tape().map(|t| t.steps()), Some(steps), "it is there after the run");
        g.lab(5);
        g.frame(1. / 60., &hands(Input::default(), (0., 0.)));
        assert!(g.tape().is_none());
    }
    const TAPED: u32 = 7;

    #[test]
    fn the_step_that_was_found_is_there_next_time() {
        let dir = std::env::temp_dir().join(format!("gem-dungeon-step-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let open = || Game::new(&gem_art::Atlas::load(), Store::Folder(dir.clone()));
        let mut g = open();
        assert_eq!(g.kept_step(), None);
        // The best there is needs no writing down, until something else has been.
        g.keep_step((1, 0, 30.));
        assert_eq!(open().kept_step(), None);
        g.keep_step((4, 2, 60.));
        assert_eq!(open().kept_step(), Some((4, 2, 60.)));
        assert_eq!(open().settings.quality, 0, "what was found is not what the player has chosen");
        g.keep_step((1, 0, 60.));
        assert_eq!(open().kept_step(), Some((1, 0, 60.)));
        for (old, now) in [("0 30", (1, 0, 30.)), ("2 120", (4, 2, 120.))] { Store::Folder(dir.clone()).put("step", old); assert_eq!(open().kept_step(), Some(now), "from before it had three parts"); }
        for odd in ["2", "x 30", "-1 30", "", "1 30 x"] { Store::Folder(dir.clone()).put("step", odd); assert_eq!(open().kept_step(), None, "{odd}"); }
        // Where nothing can be kept it is as if nothing had been found.
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.keep_step((4, 2, 30.));
        assert_eq!(Game::new(&gem_art::Atlas::load(), Store::Nowhere).kept_step(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// The land's programs are made ahead at the title for who is about to see it, and for nobody else.
    #[test]
    fn the_title_knows_whether_the_yard_is_next() {
        let dir = std::env::temp_dir().join(format!("gem-dungeon-next-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Opened anew, with the title on the screen.
        let open = |hub: bool| { let mut g = Game::new(&gem_art::Atlas::load(), Store::Folder(dir.clone())); g.hub = hub; for _ in 0..3 { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); } assert_eq!(g.out.screen, gem_ui::Screen::Title); g };
        assert!(open(true).yard_next() && !open(false).yard_next());
        // A run that is saved in the yard goes on there, and one below ground does not.
        for (hub, next) in [(true, true), (false, false)] {
            let mut g = open(hub);
            g.start(Delver::ALL[0], Some(7));
            assert!(!g.yard_next(), "in a run nothing is next");
            g.leave();
            assert_eq!(g.world.as_ref().unwrap().is_above(), hub);
            let g = open(true);
            assert!(!g.saved.is_empty());
            assert_eq!(g.yard_next(), next);
        }
        std::fs::remove_dir_all(&dir).unwrap();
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
        fn open(&self) -> Game { Game { exact: true, ..Game::new(&gem_art::Atlas::load(), Store::Folder(self.0.clone())) } }
        /// The program, started again, and gone on with; it was never told that it would stop.
        fn again(&self) -> Game { let mut g = self.open(); g.act(Action::Resume); g }
    }
    impl Drop for Away { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn play(g: &mut Game, frames: u32) { for _ in 0..frames { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); } }
    fn same(a: &Game, b: &Game) { assert_eq!(a.world.as_ref().unwrap().save_differs(b.world.as_ref().expect("there is a run to go on with")), None); }

    #[test]
    fn moved_keys_are_told_once() {
        use gem_ui::Bind;
        let away = Away::new("moved-keys");
        let new = away.open();
        assert!(!new.ui.says("is now"), "nothing has moved for somebody new");
        let mut old = Settings { volume: 0.25, keys: new.settings.keys, ..Settings::default() };
        old.keys[Bind::Kick as usize] = crate::keys::code(winit::keyboard::KeyCode::KeyK).unwrap();
        new.store.put("settings", &settings_text(&old).replace(&format!("kick={}", crate::keys::VERSION), "kick=6"));
        let told = away.open();
        assert!(told.world.is_none() && told.ui.says("Kick is now F. It was K."));
        let again = away.open();
        assert!(!again.ui.says("is now"));
        assert_eq!(again.settings, told.settings);
        assert_eq!((again.settings.volume, crate::keys::name(again.settings.keys[Bind::Kick as usize]).as_str()), (0.25, "F"));
    }

    /// So many pictures, and what has happened by then is written down.
    const WRITTEN: u32 = 25;
    /// Whoever pulls the plug takes nothing back, but for the blink of an eye it takes to write it down.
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
        play(&mut g, WRITTEN);
        let (now, back) = (g.world.as_ref().unwrap(), at.again().world.unwrap());
        assert!(back.player.lives == lives - 1 && back.time <= now.time && now.time - back.time < WRITTEN as f32 / 60. + 0.01, "{} of {}", back.time, now.time);
        // A draught.
        g.world.as_mut().unwrap().player.items = vec![Item::Swiftness, Item::Bomb];
        g.act(Action::UseItem(0));
        play(&mut g, gem_core::tuning::item_use::DRINK.1 as u32 + WRITTEN);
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
        assert!(then <= now && now - then <= crate::keep::EVERY + WRITTEN as f32 / 60., "it is {now}, and {then} is kept");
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
            let open = || Game { exact: true, ..Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), most)) };
            let mut g = open();
            g.start(Delver::ALL[0], Some(7));
            // Whether there is room for all of it is known when all of it is written, some pictures later. The start is there, or nothing is.
            assert_eq!(all.borrow()["run"] == g.world.as_ref().unwrap().checkpoint_now(), line);
            play(&mut g, 60);
            assert!(g.no_room);
            let kept = open().store.get("run");
            assert_eq!(kept, if line { g.world.as_ref().unwrap().checkpoint_now() } else { String::new() });
            let mut o = open();
            o.act(Action::Resume);
            assert_eq!(o.world.map(|w| w.time), line.then_some(0.));
        }
    }

    /// The picture a run begins in writes a line or two and no more; but from that picture on there is a run to come back to, and it is this one.
    #[test]
    fn a_run_is_kept_from_the_picture_it_begins_in() {
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let open = || Game { exact: true, ..Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), usize::MAX)) };
        for seed in [7, 8] {
            let mut g = open();
            g.start(Delver::ALL[0], Some(seed));
            assert_eq!(all.borrow()["run"], g.world.as_ref().unwrap().checkpoint_now());
            let mut o = open();
            o.act(Action::Resume);
            assert_eq!(o.world.map(|w| (w.seed, w.time)), Some((seed, 0.)));
            play(&mut g, 60);
            assert!(all.borrow()["run"].starts_with("gem2 "), "and soon all of it");
            // Whoever comes back to it loses nothing while it is written anew.
            let whole = all.borrow()["run"].clone();
            let mut o = open();
            o.act(Action::Resume);
            assert_eq!(all.borrow()["run"], whole);
        }
    }

    /// And where nothing at all can be written, the run that was written last is still one, until there is room again.
    #[test]
    fn where_nothing_can_be_written_the_last_run_stays() {
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let open = || Game { exact: true, ..Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), usize::MAX)) };
        let mut g = open();
        g.start(Delver::ALL[0], Some(7));
        play(&mut g, 60);
        g.leave();
        let last = all.borrow()["run"].clone();
        g.store = Store::Small(all.clone(), 10);
        play(&mut g, 60 * 11);
        assert!(all.borrow()["run"] == last && g.no_room, "it is still there");
        let mut o = open();
        o.act(Action::Resume);
        assert!((o.world.as_ref().unwrap().time - 1.).abs() < 0.1, "and it is a run: {}", o.world.as_ref().unwrap().time);
        g.store = Store::Small(all.clone(), usize::MAX);
        play(&mut g, 60 * 11);
        assert!(all.borrow()["run"].starts_with("gem2 ") && all.borrow()["run"] != last && !g.no_room, "and tried again");
    }

    /// Put away in the yard and under it, a run goes on from there; and the gems of each way down are counted once. Where places stay,
    /// the second way down is on the same run.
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
        let stay = gem_core::tuning::places::STAY;
        assert_eq!((o3.records.runs, o3.records.gems_ever, o3.records.counted), if stay { (1, 0, 0) } else { (2, 5, 0) });
        o3.world.as_mut().unwrap().stats.taken = if stay { 8 } else { 3 };
        play(&mut o3, 2);
        o3.leave();
        let mut o4 = at.again();
        let w = o4.world.as_mut().unwrap();
        (w.player.lives, w.phase) = (0, Phase::Lost);
        // It waits a moment first, as after every coming back.
        play(&mut o4, 90);
        assert_eq!((o4.records.runs, o4.records.gems_ever), (if stay { 1 } else { 2 }, 8));
        assert_eq!(gem_core::Records::from_text(&at.open().store.get("records")).gems_ever, 8);
    }

    /// Whoever had a run going in the build before this one, which kept the start of a floor and nothing else, goes on with all they had.
    #[test]
    fn a_run_of_the_build_before_comes_with_all_it_had() {
        use gem_matter::Stuff;
        let (run, rec) = (include_str!("../../core/tests/saves/run-of-the-build-before.txt").trim(), include_str!("../../core/tests/saves/records-before-above.txt").trim());
        for exact in [false, true] {
            let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::from([("run".to_string(), run.to_string()), ("records".to_string(), rec.to_string())])));
            let open = || { let mut g = Game { exact, ..Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), usize::MAX)) }; assert!(!g.ui.kept.is_empty(), "it is offered"); g.act(Action::Resume); g };
            let had = |g: &Game| {
                let (w, r) = (g.world.as_ref().expect("it can be read"), &g.records);
                let p = &w.player;
                assert_eq!((w.depth, w.time, p.lives, p.max_lives, p.gems, p.charges, p.ether, p.oil), (2, 0., 2, 4, 3, 6, 37.5, 71.5));
                assert_eq!(p.items, [Item::ALL[0], Item::ALL[1], Item::ALL[3]]);
                assert_eq!([Stuff::Iron, Stuff::Bone].map(|s| p.craft.store.of(s)), [40, 10]);
                assert!(p.wounds.any() && p.relics.len() == 1 && w.deeds.len() == 1 && w.stats.taken == 9);
                assert_eq!((r.runs, r.escapes, r.best_haul, r.gems_ever, r.escaped_as.len()), (12, 3, 17, 140, 2));
            };
            let mut g = open();
            had(&g);
            g.leave();
            assert!(all.borrow()["run"].starts_with(if exact || gem_core::tuning::save::EXACT { "gem2 " } else { "gem1 " }));
            had(&open());
        }
    }
    fn pay_at_the_road(g: &mut Game) {
        use gem_core::map::ThingKind;
        use gem_matter::Stuff;
        g.hub = true;
        g.start(Delver::ALL[0], Some(7));
        assert_eq!(steps(g, 0., Input::default()), 0);
        assert!(g.playing());
        let w = g.world.as_mut().unwrap();
        w.lab_store(Stuff::Wood, tuning::road::WOOD + 3);
        let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Lamppost).unwrap();
        let (dx, dy) = t.out();
        let p = &mut w.player;
        (p.x, p.y, p.face) = (t.x + dx, t.y + dy, (-dy).atan2(-dx));
        (p.px, p.py, g.view.yaw) = (p.x, p.y, p.face);
        g.writes = w.save_begins();
        assert!(g.writes.is_some());
        g.step(DT, &hands(Input { use_: true, ..Default::default() }, (0., 0.)));
        assert!(g.writes.is_none());
    }

    #[test]
    fn the_road_receipt_outlives_the_old_picture_and_is_cleared_with_the_village() {
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let open = || Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), usize::MAX));
        let mut g = open();
        pay_at_the_road(&mut g);
        assert!(home::Home::from_text(&g.store.get("above")).road);
        let paid = World::resume(&g.store.get("run")).unwrap();
        assert!(paid.home.road);
        assert_eq!(paid.player.craft.store.of(gem_matter::Stuff::Wood), 3);
        // Power cut after the run was saved but before the village ledger was written.
        g.store.put("above", "above1");
        let mut back = open();
        assert!(back.home.road && home::Home::from_text(&back.store.get("above")).road);
        back.act(Action::Resume);
        assert!(back.world.as_ref().unwrap().home.road);
        assert_eq!(back.world.as_ref().unwrap().player.craft.store.of(gem_matter::Stuff::Wood), 3);
        // Forgetting the records alone touches neither the village nor the run that waits.
        let mut title = open();
        title.records.deeds = vec![gem_core::Deed::ALL[0]];
        (title.records.runs, title.records.counted) = (4, 3);
        let (above, run) = (title.store.get("above"), title.store.get("run"));
        title.act(Action::ClearRecords { village: false });
        assert_eq!((title.store.get("above"), title.store.get("run")), (above, run));
        assert!(title.home.road && title.records == Records { counted: 3, ..Default::default() }, "the gems that were counted are not counted again");
        assert!(open().home.road && open().records.runs == 0 && open().records.deeds.is_empty());
        let mut title = open();
        title.act(Action::ClearRecords { village: true });
        let mut again = open();
        assert!(!again.home.road);
        again.act(Action::Resume);
        let w = again.world.as_ref().unwrap();
        assert!(!w.home.road);
        assert_eq!(w.player.craft.store.of(gem_matter::Stuff::Wood), 3);
    }

    #[test]
    fn a_lake_break_offers_practice_once_and_keeps_the_road_run_waiting() {
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Small(all, usize::MAX));
        g.hub = true;
        g.home.road = true;
        g.start(Delver::ALL[0], Some(7));
        let w = g.world.as_mut().unwrap();
        let tile = w.lake.sheets.iter().find(|s| s.deep).unwrap().tile as i32;
        let (x, y) = ((tile % w.floor.w) as f32 + 0.5, (tile / w.floor.w) as f32 + 0.5);
        w.lab_ice(0.08);
        w.lab_stand(x, y);
        for _ in 0..600 {
            if g.records.lake_practice { break; }
            play(&mut g, 1);
        }
        assert!(g.records.lake_practice && Records::from_text(&g.store.get("records")).lake_practice);
        assert!(g.ui.says("The ice gave way"));
        g.act(Action::Practice);
        assert!(g.waiting.is_none(), "find dry ground before visiting the yard");

        let w = g.world.as_mut().unwrap();
        w.finish_ahead();
        let at = w.floor.start;
        w.lab_stand(at.0, at.1);
        let before = w.save_exact();
        g.act(Action::Practice);
        assert!(g.lab && g.waiting.is_some());
        play(&mut g, 3);
        g.act(Action::Practice);
        assert!(!g.lab && g.waiting.is_none());
        assert_eq!(g.world.as_ref().unwrap().save_exact(), before);
    }

    #[test]
    fn no_room_for_the_road_leaves_the_wood_and_the_daily_stays_clean() {
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), 1));
        pay_at_the_road(&mut g);
        let w = g.world.as_ref().unwrap();
        assert!(!w.home.road && !g.home.road && g.store.get("above").is_empty());
        assert!(w.worksite_at().is_none(), "a refused payment also leaves the road unchanged");
        assert_eq!(w.player.craft.store.of(gem_matter::Stuff::Wood), tuning::road::WOOD + 3);
        assert!(w.notice.contains("keep the wood"), "{}", w.notice);
        g.store = Store::Small(all, usize::MAX);
        pay_at_the_road(&mut g);
        g.today(12);
        assert!(g.home.road && !g.world.as_ref().unwrap().home.road);
        g.hub = true;
        g.start(Delver::ALL[0], Some(23));
        assert!(g.world.as_ref().unwrap().home.road);
    }


    fn pull_hoist(g: &mut Game) {
        use gem_core::hoist::is_handle;
        let w = g.world.as_mut().unwrap();
        let handle = w.floor.things.iter().find(|t| is_handle(t) && !t.gone).unwrap();
        let (dx, dy) = handle.out();
        let (x, y) = (handle.x + dx * 0.9, handle.y + dy * 0.9);
        let face = (-dy).atan2(-dx);
        (w.player.x, w.player.y, w.player.px, w.player.py, w.player.face) = (x, y, x, y, face);
        w.player.z = w.floor.ground_at(x, y);
        g.view.yaw = face;
        assert!(g.playing());
        g.step(DT, &hands(Input { use_: true, ..Default::default() }, (0., 0.)));
        g.world.as_mut().unwrap().finish_ahead();
    }

    #[test]
    fn the_hoist_keeps_both_the_payment_and_receipt_or_neither() {
        use gem_core::tuning::hoist::IRON;
        use gem_matter::Stuff;
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let shelf = |limit| Store::Small(all.clone(), limit);
        shelf(usize::MAX).put("above", "above1 road=1");
        let open = || Game::new(&gem_art::Atlas::load(), shelf(usize::MAX));
        let mut g = open();
        g.hub = true;
        g.start(Delver::ALL[0], Some(7));
        assert_eq!(steps(&mut g, 0., Input::default()), 0);
        g.world.as_mut().unwrap().lab_store(Stuff::Iron, IRON);
        g.writes = g.world.as_ref().unwrap().save_begins();
        g.store = shelf(1);
        pull_hoist(&mut g);
        assert!(!g.world.as_ref().unwrap().home.hoist.ready());
        assert_eq!(g.world.as_ref().unwrap().player.craft.store.of(Stuff::Iron), IRON);

        g.store = shelf(usize::MAX);
        pull_hoist(&mut g);
        assert!(g.writes.is_none());
        assert!(g.world.as_ref().unwrap().home.hoist.ready());
        assert_eq!(g.world.as_ref().unwrap().player.craft.store.of(Stuff::Iron), 0);
        // The run reached storage before the home record.
        g.store.put("above", "above1 road=1");
        let mut back = open();
        assert!(back.home.hoist.ready() && home::Home::from_text(&back.store.get("above")).hoist.ready());
        back.act(Action::Resume);
        assert!(back.world.as_ref().unwrap().home.hoist.ready());
        assert_eq!(back.world.as_ref().unwrap().player.craft.store.of(Stuff::Iron), 0);
        let mut title = open();
        title.act(Action::ClearRecords { village: true });
        assert!(!open().home.hoist.ready());
    }

    /// While the exact save is switched off a run is kept as it always was: whoever comes back begins the floor again, with what they
    /// had there, and nothing is written in the middle of it.
    #[test]
    fn with_the_switch_off_the_floor_is_begun_again() {
        if gem_core::tuning::save::EXACT { return; }
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let open = || Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), usize::MAX));
        let mut g = open();
        g.start(Delver::ALL[0], Some(7));
        let first = all.borrow()["run"].clone();
        g.world.as_mut().unwrap().player.items.push(Item::Bomb);
        play(&mut g, 60 * 25);
        g.leave();
        assert_eq!((first.as_str(), &first), (g.world.as_ref().unwrap().checkpoint(), &all.borrow()["run"]));
        assert!(first.starts_with("gem1 ") && !first.contains("left_"));
        let mut o = open();
        assert!(o.ui.kept.starts_with("The Upper Galleries, "), "{}", o.ui.kept);
        o.act(Action::Resume);
        let (w, new) = (o.world.as_ref().unwrap(), World::new(7, Delver::ALL[0]));
        assert_eq!((w.time, w.checkpoint(), w.player.lives, w.player.items.len()), (0., first.as_str(), new.player.lives, new.player.items.len()));
        play(&mut o, 2);
        assert!(o.world.as_ref().unwrap().time > 0., "and it does not wait");
        // Once it is over there is none.
        let w = o.world.as_mut().unwrap();
        (w.player.lives, w.phase) = (0, Phase::Lost);
        play(&mut o, 2);
        assert_eq!(all.borrow()["run"], "");
    }

    /// Where nothing more can be written, what was written last stays where it is, and is tried again: now and then, and on the way out.
    #[test]
    fn with_the_switch_off_a_line_that_cannot_be_written_leaves_the_last_one() {
        if gem_core::tuning::save::EXACT { return; }
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let shelf = |most| Store::Small(all.clone(), most);
        for leaves in [false, true] {
            let mut g = Game::new(&gem_art::Atlas::load(), shelf(usize::MAX));
            g.start(Delver::ALL[0], Some(7));
            let first = all.borrow()["run"].clone();
            let had = g.world.as_ref().unwrap().player.gems;
            // The disk is full, and then something is to be written.
            g.store = shelf(10);
            let w = g.world.as_mut().unwrap();
            w.player.gems += 50;
            w.lab_checkpoint();
            play(&mut g, 1);
            assert!(g.ui.says("could not be written down"), "it is said at once");
            play(&mut g, 60 * 12);
            assert_eq!(all.borrow()["run"], first, "what was there is still there");
            let mut o = Game::new(&gem_art::Atlas::load(), shelf(usize::MAX));
            o.act(Action::Resume);
            assert_eq!(o.world.as_ref().unwrap().player.gems, had, "and it is a run");
            // There is room again.
            g.store = shelf(usize::MAX);
            if leaves { g.leave(); } else { play(&mut g, 60 * 12); }
            assert!(all.borrow()["run"] == g.world.as_ref().unwrap().checkpoint() && all.borrow()["run"] != first, "it is tried again");
        }
    }
    /// The line may be another in the middle of a floor, as when a commission is paid. It is there after one frame, whatever happened.
    #[test]
    fn with_the_switch_off_a_new_line_is_written_at_once() {
        if gem_core::tuning::save::EXACT { return; }
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), usize::MAX));
        g.start(Delver::ALL[0], Some(7));
        play(&mut g, 60);
        let first = all.borrow()["run"].clone();
        let w = g.world.as_mut().unwrap();
        w.player.gems += 50;
        w.lab_checkpoint();
        play(&mut g, 1);
        assert!(!g.events.iter().any(|e| crate::keep::at_once(e.kind)), "nothing has happened that is written at once");
        assert!(all.borrow()["run"] == g.world.as_ref().unwrap().checkpoint() && all.borrow()["run"] != first);
    }

    /// Left and come back to, each world is as it was, whichever was played in between and however often the program was started anew.
    #[test]
    fn every_world_keeps_a_run_and_a_village_of_its_own() {
        let at = Away::new("worlds");
        let names = |g: &Game| g.ui.worlds.iter().map(|w| w.0.clone()).collect::<Vec<_>>();
        let mut g = at.open();
        assert_eq!(names(&g).len(), 1);
        g.act(Action::Start { delver: Delver::ALL[0], seed: Some(7) });
        play(&mut g, 90);
        g.home = home::Home { road: true, ..Default::default() };
        g.store.put(&g.worlds.above(), &g.home.to_text());
        g.records.counted = 3;
        g.act(Action::Leave);
        assert!(g.world.is_none() && !g.saved.is_empty() && !g.ui.worlds[0].1.is_empty(), "it is left and not over");
        let first = g.saved.clone();

        g.act(Action::World(WorldDo::New));
        assert!(g.saved.is_empty() && !g.home.road && g.records.counted == 0 && names(&g).len() == 2, "nothing of the other is there");
        g.act(Action::World(WorldDo::New));
        assert_eq!(names(&g).len(), 2, "one that nobody has touched is new enough");
        g.act(Action::Start { delver: Delver::ALL[1], seed: Some(8) });
        play(&mut g, 60);
        // Nobody is taken out of the world they are in.
        g.act(Action::World(WorldDo::Delete(0)));
        assert!(g.world.is_some() && names(&g).len() == 2);
        // This time the program just stops.
        drop(g);

        let mut g = at.open();
        assert!(World::resume(&g.saved).is_some_and(|w| w.seed == 8), "the last one played is gone on with");
        g.act(Action::World(WorldDo::Open(1)));
        assert!(g.saved == first && g.home.road && g.records.counted == 3);
        g.act(Action::Resume);
        assert_eq!(g.world.as_ref().map(|w| w.seed), Some(7));
        play(&mut g, 5);
        // Abandoned, its run is over and its village stands.
        g.act(Action::Quit);
        assert!(g.home.road && g.ui.worlds[0].1.is_empty() && !g.ui.worlds[1].1.is_empty());

        let gone = names(&g)[1].clone();
        g.act(Action::World(WorldDo::Delete(1)));
        assert!(!names(&g).contains(&gone) && g.home.road, "only that one is gone");
        let mut g = at.open();
        assert_eq!(names(&g).len(), 1);
        g.act(Action::World(WorldDo::Delete(0)));
        let g = at.open();
        assert!(names(&g).len() == 1 && !g.home.road && g.saved.is_empty() && g.store.get("run").is_empty() && g.store.get("run-2").is_empty());
    }
    /// Whoever cannot be written down is not sent away from their run.
    #[test]
    fn nobody_leaves_a_run_that_has_no_room() {
        let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let mut g = Game { exact: true, ..Game::new(&gem_art::Atlas::load(), Store::Small(all, 10)) };
        g.act(Action::Start { delver: Delver::ALL[0], seed: Some(7) });
        play(&mut g, 5);
        g.act(Action::Leave);
        assert!(g.world.is_some() && g.ui.says("still in it"));
    }

    /// A line that cannot be read is put aside and said, once; it is not offered, and not in the way. Without room for that it stays where it is.
    #[test]
    fn what_cannot_be_read_is_put_aside() {
        for (most, run, aside) in [(usize::MAX, "", "gem2 of another world"), (10, "gem2 of another world", "")] {
            let all = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::from([("run".to_string(), "gem2 of another world".to_string())])));
            let open = || Game::new(&gem_art::Atlas::load(), Store::Small(all.clone(), most));
            let g = open();
            assert!(g.ui.kept.is_empty() && g.saved.is_empty() && g.ui.says("could not be read"));
            assert_eq!((g.store.get("run"), g.store.get("run-refused")), (run.to_string(), aside.to_string()));
            let g = open();
            assert!(g.ui.says("could not be read") != run.is_empty() && g.store.get("run-refused") == aside && g.saved.is_empty());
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

    /// Whoever begins a run is in the yard with the next picture: no card stands before it.
    #[test]
    fn a_run_begins_at_once() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.start(Delver::ALL[0], Some(7));
        for _ in 0..30 { g.frame(1. / 60., &hands(Input::default(), (0., 0.))); assert!(g.out.screen == gem_ui::Screen::Play); }
        assert!(g.world.as_ref().unwrap().time > 0.4);
    }

    /// Where that takes long, two pictures say first that the press was taken, and a second press does nothing.
    #[test]
    fn a_press_is_answered_before_the_floor_comes() {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.signs = 2;
        let mut frame = |accept| { let mut h = hands(Input::default(), (0., 0.)); h.press.accept = accept; g.frame(1. / 30., &h); (g.ui.taken, g.world.is_some()) };
        assert_eq!([false, true, false].map(&mut frame), [(false, false); 3]);
        assert_eq!([true, false, true, false, false].map(&mut frame), [(true, false), (true, false), (true, false), (false, true), (false, true)]);
    }

    /// With the sign or without it, the yard is come into the same way: what the ether is told of the picture before, of the one in which
    /// the floor is there, and of the one after it.
    #[test]
    fn the_sign_does_not_change_the_way_in() {
        let way = |signs| {
            let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
            (g.hub, g.signs) = (true, signs);
            let mut seen = vec![];
            for k in 0..12 {
                let mut h = hands(Input::default(), (0., 0.));
                h.press.accept = k == 1 || k == 3;
                g.frame(1. / 30., &h);
                seen.push((g.out.screen, g.world.is_some()));
            }
            seen.dedup();
            seen
        };
        use gem_ui::Screen::{Choose, Play};
        assert_eq!(way(0)[way(0).len() - 3..], [(Choose, false), (Choose, true), (Play, true)]);
        assert_eq!(way(2), way(0));
    }

    /// The lab with nobody in it, so nothing but the test holds the clock.
    fn alone() -> Game {
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
        g.lab(5);
        g.world.as_mut().unwrap().mobs.clear();
        g
    }
    #[test]
    fn the_satchel_sends_the_stowing_pose_before_play_resumes() {
        let mut g = alone();
        let sword = gem_core::Weapon::Sword;
        g.world.as_mut().unwrap().player.weapons = vec![sword];
        g.paused = true;
        g.act(Action::StowArm(sword));
        let stow = g.events.iter().find_map(|e| e.weapon_stow()).expect("the renderer receives the stow from the menu");
        assert_eq!((stow.weapon, stow.to), (sword, gem_core::wield::DrawFrom::Hip));
        let w = g.world.as_ref().unwrap();
        assert_eq!(w.player.weapon_in(stow.hand), None);
        assert!(w.events.iter().all(|e| e.weapon_stow().is_none()));
        assert!(g.paused);
    }

    #[test]
    fn changing_the_map_keeps_the_world_moving() {
        let mut g = alone();
        play(&mut g, 30);
        let mut h = hands(Input::default(), (0., 0.));
        for (press, scale) in [(false, 2), (true, 5), (true, 0), (true, 2)] {
            h.press.map = press;
            g.frame(DT, &h);
            assert!(g.playing() && g.out.screen == gem_ui::Screen::Play);
            assert_eq!(steps(&mut g, DT, Input::default()), 1);
            assert_eq!(g.out.quads.iter().any(|q| matches!(q.tex, gem_ui::Tex::Map)), scale != 0);
            if scale != 0 { assert_eq!(g.out.map.w, (g.world.as_ref().unwrap().floor.w * scale) as u32); }
            if scale == 5 {
                assert!(g.out.map.rgba.as_chunks::<4>().0.iter().any(|p| (1..255).contains(&p[3])));
                for q in g.out.quads.iter().filter(|q| matches!(q.tex, gem_ui::Tex::Map)) {
                    assert!(q.x > 320. || q.x + q.w < 320. || q.y > 180. || q.y + q.h < 180., "clear of the sights");
                }
            }
        }
    }
    /// Steps taken in a frame of `dt`.
    fn steps(g: &mut Game, dt: f32, input: Input) -> i32 {
        let was = g.world.as_ref().unwrap().time;
        g.frame(dt, &hands(input, (0., 0.)));
        ((g.world.as_ref().unwrap().time - was) / DT).round() as i32
    }
    /// How long a blow holds the world is part of how it feels, so at sixty frames a second it is pinned here; and it is as long
    /// on a machine that draws fewer.
    #[test]
    fn a_blow_holds_the_world_as_long_at_any_rate() {
        for (held, frames) in [(0.035, 3), (0.07, 5), (0.09, 6)] {
            let mut g = alone();
            g.held = held;
            let still = (0..).take_while(|_| steps(&mut g, DT, Input::default()) == 0).count();
            assert_eq!(still, frames, "held for {held}");
            for rate in [30, 20, 15, 12, 10] {
                let mut g = alone();
                g.held = held;
                let n: i32 = (0..rate * 2).map(|_| steps(&mut g, 1. / rate as f32, Input::default())).sum();
                assert!((n - (120 - frames as i32)).abs() <= 1, "held for {held} at {rate} a second: {n} steps in two seconds");
            }
        }
    }
    /// One creature that bites another behind a wall does not stop the picture; the same bite beside the player does.
    #[test]
    fn a_blow_that_nobody_sees_holds_nothing() {
        for kind in [Ev::Hit, Ev::Kill] {
            for seen in [true, false] {
                let mut g = alone();
                // The lab hears of what its panel does before a step, and so it would take this away.
                g.lab = false;
                let w = g.world.as_mut().unwrap();
                let (px, py, f) = (w.player.x, w.player.y, &w.floor);
                let hidden = (0..f.tiles.len()).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5))
                    .find(|q| (q.0 - px).hypot(q.1 - py) > AT_HAND && !gem_core::nav::clear(f, px, py, q.0, q.1, false)).expect("a place behind a wall");
                let (x, y) = if seen { (px + 1., py) } else { hidden };
                w.events.push(Event { kind, x, y, n: 1., ..Event::default() });
                assert_eq!(steps(&mut g, DT, Input::default()), 1);
                assert_eq!(g.held > 0., seen, "{kind:?} at {x}, {y}");
            }
        }
    }
    #[test]
    fn impact_resume_follows_the_tick_not_the_monitor() {
        for (held, beats) in [(0.035, 3), (0.07, 5), (0.09, 6)] {
            for hz in [30, 60, 90, 120, 144, 165, 240] {
                let mut g = alone();
                g.held = held;
                let first = (1..=hz).find(|_| steps(&mut g, 1. / hz as f32, Input::default()) > 0);
                assert_eq!(first, Some(((beats + 1) * hz + 59) / 60), "{hz} Hz, hold {held}");
            }
        }
    }
    #[test]
    fn a_tap_during_a_hold_waits_for_one_step_or_loses_focus() {
        for cancel in [false, true] {
            let mut g = alone();
            g.held = 0.035;
            let tap = Input { attack: true, ..Input::default() };
            for (i, part) in [0.25, 0.25, 1.75, 1., 0.5].into_iter().enumerate() {
                assert_eq!(steps(&mut g, part * DT, if i < 2 { tap } else { Input::default() }), 0);
                assert_eq!(g.alpha, 1.);
                if i == 1 && cancel { g.lost_focus(); }
            }
            assert_eq!(steps(&mut g, 0.25 * DT, Input::default()), 1);
            assert_eq!(g.world.as_ref().unwrap().player.act == Act::Attack, !cancel);
            assert!(!g.pending.attack);
            assert!(g.alpha < 0.001);
        }
    }
    /// One tap and continuous movement. The tape records every step, including the second
    /// step of a long frame. Check the actual save as well as what went into the rules.
    #[test]
    fn one_run_at_seven_refresh_rates() {
        let atlas = gem_art::Atlas::load();
        let run = |hz: usize, uneven: bool| {
            let mut g = Game::new(&atlas, Store::Nowhere);
            g.record(true);
            g.start(Delver::Ratcatcher, Some(TAPED));
            // The first UI frame hands control over from the title without advancing the world.
            assert_eq!(steps(&mut g, 0., Input::default()), 0);
            assert!(g.playing());
            let mut states = vec![];
            let mut tick = 0;
            for i in 0..hz {
                let input = Input { my: -1., attack: i == 0, ..Input::default() };
                let dt = if uneven { [0.25, 0.75][i % 2] * DT } else { 1. / hz as f32 };
                let n = steps(&mut g, dt, input);
                tick += n;
                if n > 0 { states.push((tick, gem_core::tape::sums(g.world.as_ref().unwrap()))); }
            }
            let save = g.world.as_ref().unwrap().save_exact();
            assert!(!save.is_empty());
            let tape = g.tape().unwrap();
            assert_eq!(tape.steps(), 60, "{hz} fps");
            let taps: u32 = tape.entries.iter().map(|e| match e {
                gem_core::tape::Entry::Steps { n, given, .. } if given.input().attack => *n,
                _ => 0,
            }).sum();
            assert_eq!(taps, 1);
            (tape.to_text(), save, states)
        };
        let reference = run(60, false);
        for (hz, uneven) in [(30, false), (90, false), (120, false), (144, false), (165, false), (240, false), (120, true)] {
            let (tape, save, states) = run(hz, uneven);
            for (tick, sums) in states {
                assert_eq!(reference.2[tick as usize - 1].1, sums, "{hz} fps, tick {tick}");
            }
            assert!(reference.0 == tape, "different inputs at {hz} fps");
            assert!(reference.1 == save, "different save at {hz} fps");
        }
    }
    /// A blow that is kept down is in every step for as long, however many of them there are to a picture.
    #[test]
    fn a_blow_that_is_held_is_held_at_any_rate() {
        for hz in [15, 30, 60, 144, 240] {
            let mut g = alone();
            g.record(true);
            g.start(Delver::Ratcatcher, Some(TAPED));
            steps(&mut g, 0., Input::default());
            for i in 0..hz {
                let down = i * 5 < hz * 2;
                let press = Press { blow: down, ..Press::default() };
                g.frame(1. / hz as f32, &Hands { press, ..hands(Input { attack: down, ..Input::default() }, (0., 0.)) });
            }
            let tape = g.tape().unwrap();
            let held: u32 = tape.entries.iter().map(|e| match e { gem_core::tape::Entry::Steps { n, given, .. } if given.input().attack => *n, _ => 0 }).sum();
            assert_eq!((tape.steps(), held), (60, 24), "{hz} fps");
        }
    }
    /// Through a hole from one place into the next at any rate: the same step, the same save and the same tape, and in no picture are the eyes
    /// anywhere but on the way down. `struck`: a blow lands in every step on the way through, so that the world is held in the very step.
    #[test]
    fn one_falls_through_a_hole_alike_at_any_rate() {
        use gem_core::map::ThingKind;
        let atlas = gem_art::Atlas::load();
        // The first run says what is steered in each of its steps, and so how many there are; every other one steers the same in the same step.
        let run = |hz: usize, struck: bool, steered: Option<&[Input]>| {
            let mut g = Game::new(&atlas, Store::Nowhere);
            let mut said: Vec<Input> = vec![];
            g.record(true);
            g.start(Delver::ALL[0], Some(TAPED));
            assert_eq!(steps(&mut g, 0., Input::default()), 0);
            // Off the edge of a step, so that rounding does not say how many steps a picture has.
            assert_eq!(steps(&mut g, 0.4 * DT, Input::default()), 0);
            // A real first floor, two steps in front of its thin ground.
            let w = World::lab_breaks(0);
            let (up, look) = (w.floor.place, View { yaw: w.player.face, pitch: -0.3 });
            (g.world, g.view) = (Some(w), look);
            let pose = |g: &Game| {
                let (w, a) = (g.world.as_ref().unwrap(), g.alpha);
                let p = &w.player;
                w.links().lie(w.floor.place).world_of([p.px + (p.x - p.px) * a, p.py + (p.y - p.py) * a, p.pz + (p.z - p.pz) * a])
            };
            let (mut tick, mut most, mut crossed, mut last, mut held, mut input, mut fast) = (0, 0, None, None::<[f32; 3]>, 0, Input::default(), 0f32);
            loop {
                let w = g.world.as_mut().unwrap();
                // To where the floor is thin, thought over eight times a second.
                if let Some(all) = steered { input = all[tick as usize]; } else if tick % 8 == 0 {
                    let p = &w.player;
                    let to = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab && !t.gone).map(|t| (t.x - p.x, t.y - p.y)).min_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
                    let to = if w.floor.place != up { None } else { w.links().holes.first().map(|h| { let q = w.links().lie(up).under(h.x, h.y); (q.0 as f32 + 0.5 - p.x, q.1 as f32 + 0.5 - p.y) }).or(to) };
                    let ((s, c), (x, y)) = (g.view.yaw.sin_cos(), to.filter(|t| t.0.hypot(t.1) > 0.15).map_or((0., 0.), |t| { let far = t.0.hypot(t.1); (t.0 / far * 0.3, t.1 / far * 0.3) }));
                    input = Input { mx: -s * x + c * y, my: -c * x - s * y, ..Input::default() };
                }
                // A picture of two steps cannot steer two ways, nor end between them: that one is as short as a step.
                let next = steered.map(|all| all.get(tick as usize + 1).is_some_and(|n| (n.mx, n.my) == (input.mx, input.my)));
                let dt = if next == Some(false) { DT.min(1. / hz as f32) } else { 1. / hz as f32 };
                if struck && crossed.is_none() && w.player.vz < -1. { w.events.push(Event { kind: Ev::Hurt, ..Event::default() }); }
                let n = steps(&mut g, dt, input);
                let before = tick;
                tick += n;
                most = most.max(n);
                said.resize(tick as usize, input);
                let w = g.world.as_ref().unwrap();
                assert_eq!(w.phase, Phase::Play, "no card");
                if crossed.is_none() && w.floor.place != up {
                    crossed = Some(before + 1..=tick);
                    assert_eq!((g.view.yaw, g.view.pitch), (look.yaw, look.pitch), "one looks where one looked");
                    if struck { assert!(g.held > 0. && g.alpha == 1., "{hz}: the world is held where it was struck"); }
                }
                if n == 0 && g.held > 0. { held += 1; }
                let (at, v) = (pose(&g), &g.world.as_ref().unwrap().player);
                // As fast as now or in the picture before: where one lands one stands still at once.
                let now = v.vx.hypot(v.vy) + v.vz.abs().max(6.);
                if let Some(l) = last {
                    // No faster than one falls, and a step of what is not yet drawn.
                    let (went, may) = ((0..3).map(|k| (at[k] - l[k]).powi(2)).sum::<f32>().sqrt(), now.max(fast) * (1. / hz as f32 + DT));
                    assert!(went <= may + 0.02, "{hz} a second, step {tick}: {went} of {may}, from {l:?} to {at:?}");
                }
                (last, fast) = (Some(at), now);
                // A second after it.
                if steered.map_or(crossed.as_ref().is_some_and(|c| tick >= c.end() + 60), |all| tick as usize >= all.len()) { break; }
                assert!(tick < 60 * 40, "{hz}: nobody fell");
            }
            assert!(!struck || held > 0, "{hz}: nothing held it");
            assert_eq!(most, if hz == 30 { 2 } else { 1 }, "steps in a picture");
            let save = g.world.as_ref().unwrap().save_exact();
            (crossed.unwrap(), gem_core::tape::sums(g.world.as_ref().unwrap()), save, g.tape().unwrap().to_text(), said)
        };
        let is = run(60, false, None);
        let step = *is.0.end();
        println!("through in step {step}, a save of {} letters", is.2.chars().count());
        assert!(!is.2.is_empty(), "there is something to go back to");
        for hz in [30, 60, 144, 240] {
            let o = run(hz, false, Some(&is.4));
            assert!(o.0.contains(&step) && (hz == 30 || o.0.count() == 1), "through in step {step} at 60, and not at {hz}");
            assert_eq!(o.1, is.1, "{hz}");
            assert!(o.2 == is.2 && o.3 == is.3, "{hz}: another save or tape");
        }
        // A blow is not part of the rules: the run is the same with it.
        for hz in [60, 144, 240] { let o = run(hz, true, Some(&is.4)); assert!((&o.0, &o.1, &o.3) == (&is.0, &is.1, &is.3), "struck at {hz}"); }
    }
    /// The same fight takes as long at fifteen frames a second as at sixty, blows and all.
    #[test]
    fn a_fight_is_no_slower_on_a_slow_machine() {
        let run = |rate: i32| {
            let mut g = Game::new(&gem_art::Atlas::load(), Store::Nowhere);
            g.bot = Some(Bot::new(true));
            g.start(Delver::ALL[0], Some(7));
            (0..rate * 60).map(|_| steps(&mut g, 1. / rate as f32, Input::default())).sum::<i32>()
        };
        let (full, slow) = (run(60), run(15));
        println!("steps in a minute: {full} at 60 frames a second, {slow} at 15");
        assert!(full < 3600 && (full - slow).abs() <= 6, "{full} at 60, {slow} at 15");
    }
    /// After a stall the world goes on from where it was: a tenth of a second at once at the most, and nothing owed after it.
    #[test]
    fn a_stall_is_not_made_up_for() {
        let mut g = alone();
        for _ in 0..10 { steps(&mut g, DT, Input::default()); }
        for stall in [0.25, 9.] {
            assert!((5..=7).contains(&steps(&mut g, stall, Input::default())));
            assert!((0..30).all(|_| steps(&mut g, DT, Input::default()) <= 2));
        }
    }
    /// A press that falls in a frame without a step, or while a blow holds the world, is done at the next one, and done once.
    #[test]
    fn nothing_leaves_the_practice_yard() {
        let files = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let mut g = Game::new(&gem_art::Atlas::load(), Store::Small(files.clone(), usize::MAX));
        g.record(true);
        g.start(Delver::Vagrant, Some(11));
        g.act(Action::Pause(true));
        let before = g.world.as_ref().unwrap().save_exact();
        let tape = g.tape().unwrap().steps();
        let kept = files.borrow().clone();
        for die in [false, true] {
            g.act(Action::Practice);
            assert!(g.waiting.is_some() && g.lab && !g.may_look() && g.tape().is_none());
            let w = g.world.as_mut().unwrap();
            assert!(w.player.weapons.contains(&Weapon::Bow) && w.player.weapons.contains(&Weapon::Knife));
            assert_eq!(w.player.weapon, Weapon::Staff);
            assert!(w.player.weapons.iter().all(|&a| w.player.loot.get(a).is_some_and(|m| m.sane(a))));
            assert!(w.player.loot.offer.is_some_and(|(a, m)| a == Weapon::Staff && m.sane(a) && Some(m) != w.player.loot.get(a)));
            assert!(w.lost.iter().any(|l| l.figure == gem_matter::Figure::Roundstone));
            assert!(w.floor.things.iter().any(|t| t.kind == gem_core::map::ThingKind::Scale));
            assert!(!w.mobs.is_empty());
            w.player.gems = 17;
            w.player.ether = 9.;
            g.act(Action::Told("practice".into()));
            g.frame(DT, &hands(Input::default(), (0., 0.)));
            g.leave();
            if die {
                g.world.as_mut().unwrap().phase = Phase::Lost;
                g.frame(0., &hands(Input::default(), (0., 0.)));
            } else { g.act(Action::Practice); }
            assert!(g.waiting.is_none() && !g.lab && g.paused);
            assert_eq!(g.tape().unwrap().steps(), tape);
            assert!(before == g.world.as_ref().unwrap().save_exact());
            assert!(kept == *files.borrow());
        }
    }

    #[test]
    fn each_change_at_the_bench_takes_one_step() {
        let mut g = alone();
        g.act(Action::Pause(true));
        for _ in 0..2 {
            let was = g.world.as_ref().unwrap().player.arms.conserve;
            g.act(Action::Bench(13));
            assert_eq!(steps(&mut g, DT * 3., Input::default()), 1);
            assert!(g.paused);
            assert_ne!(g.world.as_ref().unwrap().player.arms.conserve, was);
            assert_eq!(steps(&mut g, DT * 3., Input::default()), 0);
        }
    }

    #[test]
    fn no_press_is_lost_between_steps() {
        for held in [0., 0.09] {
            let mut g = alone();
            for _ in 0..30 { steps(&mut g, DT, Input::default()); }
            (g.owed, g.held) = (0., held);
            assert_eq!(steps(&mut g, 1. / 240., Input { attack: true, ..Input::default() }), 0);
            assert!(g.pending.attack);
            while steps(&mut g, 1. / 240., Input::default()) == 0 {}
            assert!(!g.pending.attack && g.world.as_ref().unwrap().player.act == Act::Attack);
        }
    }
}
