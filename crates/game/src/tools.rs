//! What the inspector and the lab can do to a run. Asked for between frames, done at the start of the next, and only ever
//! where the run allows it: anybody may look who started the program to look. The workbench is the lab's, and that of whoever asks
//! for it in a run of their own: what it changes there is no run any more, and the one there was is kept as it stood.

use crate::game::{Ask, Game, kept_as};
use gem_core::bench::{Bench, Done, Page};
use gem_core::inspect::{Lens, Look, What};
use gem_core::map::{SOLID, ThingKind};
use gem_core::nav::ray;
use gem_core::past::Past;
use gem_core::props::holds;
use gem_core::scene::Place;
use gem_core::tries::Aim;
use gem_core::tuning::EYE_H;
use gem_core::{Input, Phase, World};
use gem_matter::V;
use gem_ui::{Panel, Tool};

/// How far the inspector sees.
const FAR: f32 = 12.;
/// Seconds between dabs of a brush that is held down.
const DABS: f32 = 0.08;
/// The seed the lab has when nobody says.
const SEED: u32 = 5;

/// Milliseconds, for timing the parts of a step.
fn clock() -> f64 {
    static START: std::sync::OnceLock<web_time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(web_time::Instant::now).elapsed().as_secs_f64() * 1e3
}

/// Puts a file of the game's own source where it belongs, when the program was started somewhere inside of it.
#[cfg(not(target_arch = "wasm32"))]
fn write_source(at: &str, text: &str) -> Option<()> {
    let here = std::env::current_dir().ok()?;
    let root = here.ancestors().find(|d| d.join("crates/matter/src/bank.rs").is_file())?;
    std::fs::write(root.join(at), text).ok()
}
#[cfg(target_arch = "wasm32")]
fn write_source(_at: &str, _text: &str) -> Option<()> { None }

pub struct Tools {
    /// Looking is allowed outside the lab too: `--inspect`.
    pub allowed: bool, /// The workbench has been asked for in this run; and has changed it, so that nothing of it counts.
    pub(crate) open: bool, pub(crate) run: bool, pub(crate) shown: bool, lens: Lens, /// Milliseconds of a frame, smoothed.
    pub(crate) work: f32, asked: Vec<Tool>,
    /// The lab's clock: stopped, steps still owed to it, and how many times slower than life it runs.
    pub(crate) still: bool, pub(crate) steps: u32, pub(crate) slow: u32,
    /// Whether the panel says what it costs, which is never twice the same: not for pictures that are compared.
    pub timed: bool,
    /// The workbench, and whether it is in the player's hand; when that last did something, and whether it is held down.
    pub bench: Bench, pub(crate) hand: bool, dabbed: f32, down: bool,
    /// The last few seconds of the lab, and the seed and the place it was made with.
    pub(crate) past: Past, pub(crate) seed: u32, pub(crate) place: Place,
}
impl Default for Tools { fn default() -> Tools { Tools { allowed: false, open: false, run: false, shown: false, lens: Lens::Off, work: 0., asked: vec![], still: false, steps: 0, slow: 1, timed: true, bench: Bench::default(), hand: false, dabbed: 0., down: false, past: Past::default(), seed: SEED, place: Place::Own } } }
impl Tools {
    /// Another run: the clock goes, at its own pace.
    pub(crate) fn rest(&mut self) {
        if std::mem::take(&mut self.open) { (self.shown, self.lens) = (false, Lens::Off); }
        self.run = false;
        self.bench.harms();
        (self.still, self.steps, self.slow, self.hand) = (false, 0, 1, false); self.asked.clear(); self.past.forget();
    }
}

impl Game {
    pub(crate) fn may_look(&self) -> bool { self.waiting.is_none() && (self.lab || self.tools.allowed || self.tools.open) && self.world.as_ref().is_some_and(|w| w.phase == Phase::Play) }
    /// Whether the workbench is there, and not only the panel: in the lab, and in a run of one's own where it was asked for.
    pub(crate) fn benched(&self) -> bool { self.lab || self.tools.open && self.own() }
    /// A run that is nobody else's too, and that is not a visit to somewhere.
    fn own(&self) -> bool { !self.untraced() && self.waiting.is_none() && !self.in_channel() }
    /// Opens the panel, or shuts it. Outside the lab this also allows it from then on.
    pub fn inspect(&mut self, on: bool) { self.tools.allowed |= on && !self.lab; self.tools.shown = on; if !on { self.tools.lens = Lens::Off; self.tools.hand = false; } }
    /// The way that what is up in the hand would take if it were thrown now.
    pub fn shown(&self) -> Vec<gem_core::ether::Grain> { self.ui.raised.zip(self.world.as_ref()).filter(|_| self.playing()).map_or(vec![], |(i, w)| w.throw_shown(if self.ui.throw_force == 0 { i } else { self.ui.ready.map_or(i, |(slot, _)| slot) }, self.ui.throw_force)) }
    /// What the picture is to be coloured by: give it to the renderer before each frame. Off whenever the panel is shut.
    pub fn lens(&self) -> Lens { if self.tools.shown && self.may_look() { self.tools.lens } else { Lens::Off } }
    /// Whether the lab's time stands still.
    pub fn held(&self) -> bool { self.tools.still }
    pub fn set_lens(&mut self, l: Lens) { self.tools.lens = l; }

    /// A tool's key was pressed. False when it means nothing here, and the key is anybody's.
    pub fn tool(&mut self, t: Tool) -> bool {
        let on = self.world.as_ref().is_some_and(|w| w.phase == Phase::Play) && self.playing();
        let ok = on && (self.may_look() && (self.benched() || matches!(t, Tool::Panel | Tool::Lens)) || t == Tool::Panel && self.own());
        if ok { self.tools.asked.push(t); }
        ok
    }
    pub(crate) fn use_tools(&mut self) {
        for t in std::mem::take(&mut self.tools.asked) {
            if self.tells(t) { self.leaves_run(); }
            let (seen, own) = (self.tools.shown && self.may_look(), self.own() || self.tools.run);
            let k = &mut self.tools;
            match t {
                Tool::Panel if seen => self.inspect(false),
                Tool::Panel if own => {
                    if !std::mem::replace(&mut k.open, true) { k.bench.page = Page::Might; }
                    (k.shown, k.hand) = (true, true);
                }
                Tool::Panel => self.inspect(true),
                Tool::Lens => (k.shown, k.lens) = (true, k.lens.next()),
                Tool::Hold => k.still = !k.still,
                Tool::Step => { k.still = true; k.steps += 1; }
                Tool::Slow => k.slow = match k.slow { 1 => 4, 4 => 16, _ => 1 },
                Tool::Over => self.again(),
                Tool::Page => (k.shown, _) = (true, k.bench.next_page(1)),
                Tool::PageBack => (k.shown, _) = (true, k.bench.next_page(-1)),
                Tool::Row => if let Some(w) = &self.world { k.bench.next_row(w) },
                Tool::Hand => (k.shown, k.hand) = (true, !k.hand),
                Tool::More | Tool::Less => if let Some(w) = &mut self.world { k.bench.turn(w, if t == Tool::More { 1 } else { -1 }) },
                Tool::Back => if let Some(w) = &mut self.world { k.still = true; if !k.past.back(w) { self.ui.say("That is as far back as it goes"); } },
                Tool::Do => self.work(),
            }
        }
        // What they did is heard and seen now, even if time stands still.
        if let Some(w) = &mut self.world && self.lab && self.waiting.is_none() { self.events.append(&mut w.events); if w.why().is_none() { w.watch(Some(clock)); } }
    }
    /// Whether a tool does something to the run, or to its clock, and not only to the panel.
    fn tells(&self, t: Tool) -> bool {
        let b = &self.tools.bench;
        !self.lab && match t {
            Tool::Hold | Tool::Step | Tool::Slow | Tool::Over | Tool::Back => true,
            Tool::Do => !matches!(b.page, Page::Look | Page::Cost),
            Tool::More | Tool::Less => b.turning_tells(),
            _ => false,
        }
    }
    /// From here on this is the lab, wherever it is. The run is kept as it stands, for whoever goes on with it.
    fn leaves_run(&mut self) {
        self.save();
        if let Some(w) = &self.world { self.ui.kept = kept_as(w); }
        (self.tape, self.day) = (None, None);
        (self.lab, self.tools.run) = (true, true);
        self.ui.say("Nothing counts from here on. Your run is kept as it was.");
    }
    /// Does what the page of the workbench is for.
    fn work(&mut self) {
        let Some(aim) = self.world.as_ref().map(|w| self.aim(w)) else { return };
        let Some(w) = &mut self.world else { return };
        let k = &mut self.tools;
        k.past.keep(w);
        match k.bench.act(w, &aim) {
            Done::Nothing => {}
            Done::Say(s) => self.ui.say(&s),
            Done::Go(_) | Done::Keep(_) | Done::Bring(_) | Done::Load(_) if k.run => self.ui.say("That is for the lab itself, and not for a run"),
            Done::Go(at) => { let seed = k.seed; self.lab_place(seed, at); }
            Done::Keep(_) if !w.lab_stands(k.seed, k.place) => self.ui.say("This is another floor than the lab's, and cannot be kept"),
            Done::Keep(slot) => { let t = w.lab_text(k.seed, k.place); if World::lab_read(&t).is_none() { self.ui.say("This cannot be kept as it is"); return; } self.keep_scene(slot, &t); self.ui.say(&format!("Kept on shelf {}", slot + 1)); self.asks.push(Ask::Print(t)); }
            Done::Bring(slot) => { let t = self.kept_scene(slot); let ok = self.lab_scene(&t); self.ui.say(&if ok { format!("As it was on shelf {}", slot + 1) } else { format!("Nothing to use on shelf {}", slot + 1) }); }
            Done::Load(l) => { let seed = k.seed; self.lab_place(seed, Place::Own); if let Some(w) = &mut self.world { w.lab_do(|w| w.lab_load(l)); } }
            Done::Print(t) => { self.ui.say("Printed, to paste into bank.rs"); self.asks.push(Ask::Print(t)); }
            Done::Write(at, t) => { self.ui.say(&match write_source(&at, &t) { Some(()) => format!("Kept in {at}"), None => "Printed: there is no source here to keep it in".into() }); self.asks.push(Ask::Print(t)); }
        }
    }
    /// With the page in hand the hands belong to it. Takes what it wants out of the input, for the start of the next frame.
    pub(crate) fn hand(&mut self, p: &mut Input) {
        if !self.benched() { return; }
        let k = &mut self.tools;
        if !k.hand || !k.shown { return; }
        let down = std::mem::take(&mut p.attack);
        // A brush goes on for as long as it is held; anything else is done once.
        let again = k.bench.goes_on() && (self.time - k.dabbed).abs() >= DABS;
        if down && (!k.down || again) { k.asked.push(Tool::Do); k.dabbed = self.time; }
        k.down = down;
        if std::mem::take(&mut p.kick) { k.asked.push(Tool::Row); }
        if std::mem::take(&mut p.next) { k.asked.push(Tool::More); }
        if std::mem::take(&mut p.prev) { k.asked.push(Tool::Less); }
    }

    /// The lab as it was at first, in the same room. The bank stays as it has been made. Out of a run it is the run as it was.
    pub(crate) fn again(&mut self) {
        if self.tools.run {
            let from = self.world.as_ref().map(|w| (w.delver, w.seed));
            if !self.resume() && let Some((delver, seed)) = from { self.start(delver, Some(seed)); }
            return;
        }
        let seed = self.tools.seed; self.lab(seed);
    }
    /// The lab, somewhere else.
    pub fn lab_place(&mut self, seed: u32, at: Place) { self.tools.place = at; self.lab(seed); }
    /// The lab as a line of text has it. False when that is none.
    pub fn lab_scene(&mut self, text: &str) -> bool {
        let Some((w, seed, at)) = World::lab_read(text) else { return false };
        (self.tools.seed, self.tools.place) = (seed, at);
        self.lab_with(w);
        true
    }

    /// The line of sight, from the head as it is now: the rules only hear of a turn at the next step.
    fn sight(&self, w: &World) -> (V, V) {
        let ((s, c), (up, flat)) = (self.view.yaw.sin_cos(), self.view.pitch.sin_cos());
        let (p, a) = (&w.player, self.alpha);
        (V(p.px + (p.x - p.px) * a, p.py + (p.y - p.py) * a, EYE_H), V(c * flat, s * flat, up))
    }
    fn look(&self, w: &World) -> Option<Look> { let (eye, dir) = self.sight(w); w.look(eye, dir, FAR) }
    /// The spot on the floor the eyes rest on: under the first thing in the way, or bare floor, or the foot of the wall. And
    /// the nearest to it, coming back this way, where somebody has room to stand.
    fn aim(&self, w: &World) -> Aim {
        let (eye, dir) = self.sight(w);
        let flat = dir.0.hypot(dir.1);
        let (c, s) = (dir.0 / flat, dir.1 / flat);
        let wall = ray(&w.floor, eye.0, eye.1, self.view.yaw, FAR) - 0.1;
        let down = if dir.2 < -0.01 { EYE_H / -dir.2 * flat } else { FAR };
        let far = w.look(eye, dir, FAR).map_or(down, |l| l.far * flat).min(wall).max(0.);
        let at = |d: f32| (eye.0 + c * d, eye.1 + s * d);
        let clear = |(x, y): (f32, f32)| [(-0.3, -0.3), (0.3, -0.3), (-0.3, 0.3), (0.3, 0.3)].iter().all(|o| { let i = w.floor.idx(x + o.0, y + o.1); w.floor.tiles[i].open() && w.floor.flags[i] & SOLID == 0 })
            && w.mobs.iter().all(|m| m.gone || (m.x - x).hypot(m.y - y) > 0.7);
        Aim { eye, dir, spot: at(far), room: (0..).map(|k| far - k as f32 * 0.1).take_while(|d| *d > 0.7).map(at).find(|p| clear(*p)) }
    }

    /// Nothing at all while it is shut.
    pub(crate) fn panel(&self) -> Option<Panel> {
        if !self.tools.shown || !self.may_look() || !self.playing() { return None; }
        let k = &self.tools;
        let w = self.world.as_ref()?;
        let look = self.look(w);
        let inside = look.as_ref().and_then(|l| {
            let What::Prop(i) = l.what else { return None };
            let t = &w.floor.things[i];
            matches!(t.kind, ThingKind::Barrel | ThingKind::Tub | ThingKind::Cask | ThingKind::Sac).then(|| w.prop(i).map_or_else(|| holds(t), |p| p.holds).map_or("nothing", |s| s.row().name))
        });
        Some(Panel { look, inside, lens: k.lens, work: k.work, bench: self.benched().then(|| gem_ui::Bench { held: k.still, slow: k.slow, hand: k.hand, back: k.past.reach(w), sheet: k.bench.sheet(w) }) })
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::game::Hands;
    use crate::store::Store;
    use gem_core::{Delver, lab};
    use gem_matter::Stuff;
    use gem_ui::{Device, Press};

    fn game(store: Store) -> Game { Game::new(&gem_art::Atlas::load(), store) }
    fn frame(g: &mut Game, dt: f32, press: Press) { g.frame(dt, &Hands { input: Input::default(), look: (0., 0.), press, device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() }); }
    fn run(g: &mut Game, dt: f32) { frame(g, dt, Press::default()); }
    /// Steps taken: the clock of the rules, in steps.
    fn ticks(g: &Game) -> i32 { (g.world.as_ref().unwrap().time * 60.).round() as i32 }
    fn set(g: &mut Game, page: Page, row: &str, to: &str) { let w = g.world.as_mut().unwrap(); assert!(g.tools.bench.set(w, page, row, to), "{row} {to}"); }
    fn press(g: &mut Game, t: Tool) { assert!(g.tool(t), "{t:?}"); run(g, 0.); }

    #[test]
    fn held_is_no_steps_and_one_is_one() {
        let mut g = game(Store::Nowhere);
        g.lab(5);
        run(&mut g, 0.1);
        let t = ticks(&g);
        assert!(t > 0);
        assert!(g.tool(Tool::Hold));
        for _ in 0..20 { run(&mut g, 0.1); }
        assert_eq!(ticks(&g), t);
        // It can still be looked about in.
        let yaw = g.view.yaw;
        g.frame(0.1, &Hands { input: Input::default(), look: (0.3, 0.), press: Press::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() });
        assert!((g.view.yaw - yaw).abs() > 0.2);
        for n in 1..=5 { assert!(g.tool(Tool::Step)); for _ in 0..3 { run(&mut g, 0.1); } assert_eq!(ticks(&g), t + n); assert_eq!(g.alpha, 1.); }
        // Two presses in one frame are two steps.
        assert!(g.tool(Tool::Step) && g.tool(Tool::Step));
        for _ in 0..3 { run(&mut g, 0.1); }
        assert_eq!(ticks(&g), t + 7);
        press(&mut g, Tool::Hold);
        assert_eq!(ticks(&g), t + 7, "going on owes nothing for the wait");
        press(&mut g, Tool::Slow);
        for _ in 0..40 { run(&mut g, 1. / 60.); }
        assert!((9..=11).contains(&(ticks(&g) - t - 7)), "a quarter of the speed: {}", ticks(&g) - t - 7);
        // The pause menu is not this, and stops the tools.
        g.paused = true;
        run(&mut g, 0.1);
        assert!(!g.tool(Tool::Step));
    }

    #[test]
    fn the_lab_leaves_no_trace() {
        let dir = std::env::temp_dir().join(format!("gem-dungeon-lab-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let open = || Store::Folder(dir.clone());
        let mut g = game(open());
        g.start(Delver::ALL[1], Some(7));
        run(&mut g, 0.1);
        g.leave();
        let kept = || ["run", "records", "settings"].map(|k| open().get(k));
        let was = kept();
        assert!(!was[0].is_empty() && !was[1].is_empty());

        // Nor does looking in and leaving by the title.
        let mut g = game(open());
        run(&mut g, 0.1);
        g.leave();
        assert_eq!(kept(), was);

        let mut g = game(open());
        g.lab(5);
        run(&mut g, 0.1);
        for t in Tool::ALL { press(&mut g, t); for _ in 0..10 { run(&mut g, 0.1); } }
        g.leave();
        assert_eq!(kept(), was);
        // Dying in it, going again from the card, and walking out by the menu.
        g.world.as_mut().unwrap().phase = Phase::Lost;
        run(&mut g, 0.1);
        run(&mut g, 0.1);
        frame(&mut g, 0.1, Press { accept: true, ..Press::default() });
        assert!(g.lab && g.world.as_ref().unwrap().phase == Phase::Play, "again is the lab again");
        run(&mut g, 0.1);
        assert_eq!(kept(), was);
        frame(&mut g, 0.1, Press { pause: true, ..Press::default() });
        for p in [Press::default(), Press { up: true, ..Press::default() }, Press { accept: true, ..Press::default() }, Press { right: true, ..Press::default() }, Press { accept: true, ..Press::default() }] { frame(&mut g, 0.1, p); run(&mut g, 0.1); }
        assert!(g.world.is_none(), "gave up");
        assert!(!g.lab);
        g.leave();
        assert_eq!(kept(), was);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_run_has_no_tools_unless_asked() {
        let mut g = game(Store::Nowhere);
        g.start(Delver::ALL[0], Some(7));
        run(&mut g, 0.1);
        assert!(Tool::ALL.iter().all(|t| *t == Tool::Panel || !g.tool(*t)));
        let shut = g.out.quads.len();
        assert!(g.panel().is_none() && g.lens() == Lens::Off);
        g.tools.allowed = true;
        assert_eq!(Tool::ALL.iter().filter(|t| g.tool(**t)).count(), 2);
        g.tools.rest();
        press(&mut g, Tool::Lens);
        assert!(g.lens() != Lens::Off && g.panel().is_some_and(|p| p.bench.is_none()) && g.out.quads.len() > shut + 50);
        press(&mut g, Tool::Panel);
        assert!(g.panel().is_none() && g.lens() == Lens::Off);
        // Somebody back from the lab has none of it left.
        let mut g = game(Store::Nowhere);
        g.lab(5);
        g.inspect(true);
        run(&mut g, 0.1);
        assert!(g.panel().is_some());
        g.start(Delver::ALL[0], Some(7));
        run(&mut g, 0.1);
        assert!(g.panel().is_none() && !g.tool(Tool::Hold));
    }

    /// Looking and choosing is no harm. The first thing done keeps the run as it was, and nothing after that is of it.
    #[test]
    fn what_the_tools_change_is_no_run() {
        let files = std::env::temp_dir().join(format!("gem-dungeon-tools-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&files);
        std::fs::create_dir_all(&files).unwrap();
        let open = || Store::Folder(files.clone());
        let kept = || ["run", "records"].map(|k| open().get(k));
        let mut g = game(open());
        g.start(Delver::ALL[1], Some(7));
        run(&mut g, 0.5);
        press(&mut g, Tool::Panel);
        assert!(g.tools.hand && g.panel().unwrap().bench.unwrap().sheet.title == "tools");
        press(&mut g, Tool::More);
        press(&mut g, Tool::Less);
        assert!(!g.lab, "nothing has been done");
        let (time, lives) = (g.world.as_ref().unwrap().time, g.world.as_ref().unwrap().player.lives);
        set(&mut g, Page::Might, "tool", "floor down");
        press(&mut g, Tool::Do);
        assert!(g.lab && g.world.as_ref().unwrap().depth == 2);
        let was = kept();
        assert!(!was[0].is_empty());
        // It is dark between floors, and that goes by even if time was held.
        g.tools.still = true;
        for _ in 0..60 { run(&mut g, 0.1); }
        assert!(g.may_look() && !g.tools.still);
        set(&mut g, Page::Might, "god mode", "on");
        press(&mut g, Tool::Panel);
        press(&mut g, Tool::Panel);
        assert!(g.tools.hand && g.panel().is_some(), "it is in hand again");
        for t in [Tool::Hold, Tool::Step, Tool::Hold, Tool::Back, Tool::Hold, Tool::Slow] { press(&mut g, t); run(&mut g, 0.3); }
        for page in Page::ALL { g.tools.bench.page = page; if g.may_look() { press(&mut g, Tool::Do); run(&mut g, 0.1); } }
        g.leave();
        assert_eq!(kept(), was);

        // Over again is the run, where it was, and it counts as before.
        assert!(g.tools.run, "no page leads out of it");
        g.again();
        let w = g.world.as_ref().unwrap();
        assert!(!g.lab && w.depth == 1 && w.time == time && w.player.lives == lives && !g.tools.bench.unharmed() && g.panel().is_none());
        for _ in 0..40 { run(&mut g, 0.1); }
        assert!(g.world.as_ref().unwrap().time > time);
        g.leave();
        assert!(kept()[0] != was[0]);

        // Whoever gives it up in the menu finds the run at the title.
        press(&mut g, Tool::Panel);
        press(&mut g, Tool::Do);
        assert!(g.lab);
        let was = kept();
        g.act(gem_ui::Action::Quit);
        assert!(g.world.is_none() && !g.lab && kept() == was && !g.ui.kept.is_empty());
        g.act(gem_ui::Action::Resume);
        assert!(!g.lab && g.world.as_ref().unwrap().depth == 1);
        std::fs::remove_dir_all(&files).unwrap();
    }

    /// The page is in hand from the start: a click is the tool and not a blow, and a dig goes on for as long as it is held.
    #[test]
    fn a_click_is_the_tool_in_hand() {
        let mut g = game(Store::Nowhere);
        g.start(Delver::ALL[0], Some(7));
        run(&mut g, 0.1);
        press(&mut g, Tool::Panel);
        set(&mut g, Page::Might, "tool", "dig");
        let mut held = Input { attack: true, ..Input::default() };
        g.hand(&mut held);
        assert!(!held.attack && g.tools.asked == [Tool::Do]);
        g.time += 1.;
        g.hand(&mut Input { attack: true, ..Input::default() });
        assert_eq!(g.tools.asked.len(), 2);
        set(&mut g, Page::Might, "tool", "big bomb");
        g.time += 1.;
        g.hand(&mut Input { attack: true, ..Input::default() });
        assert_eq!(g.tools.asked.len(), 2, "a bomb is laid once");
        press(&mut g, Tool::Panel);
        let mut free = Input { attack: true, ..Input::default() };
        g.hand(&mut free);
        assert!(free.attack && g.panel().is_none());
    }

    /// From the glass to the lab: a finger that stays down asks once, and what it shut it can open.
    #[test]
    fn a_finger_works_the_tools() {
        use crate::hands::{Finger, Hands as Fingers};
        use gem_ui::Touch;
        let mut g = game(Store::Nowhere);
        let mut hands = Fingers::new();
        (hands.device, g.settings.touch_controls) = (Device::Touch, true);
        g.lab(5);
        run(&mut g, 0.1);
        g.inspect(true);
        let show = |g: &mut Game| g.frame(0., &Hands { input: Input::default(), look: (0., 0.), press: Press::default(), device: Device::Touch, ui: (480., 270.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() });
        show(&mut g);
        let mut hold = |g: &mut Game, t: Tool| {
            let r = *g.ui.touch_regions().iter().find(|r| r.what == Touch::Tool(t)).unwrap_or_else(|| panic!("no {t:?}"));
            let at = (r.x + r.w / 2., r.y + r.h / 2.);
            hands.fingers.push(Finger { id: 1, from: at, at, on: None, fresh: true, last: at });
            for _ in 0..10 { hands.read_fingers(&mut g.ui, (1., 1.)); for t in hands.tools.drain(..) { assert!(g.tool(t)); } show(g); }
            hands.fingers.clear();
        };
        hold(&mut g, Tool::Hold);
        assert!(g.tools.still);
        hold(&mut g, Tool::Panel);
        assert!(g.panel().is_none());
        hold(&mut g, Tool::Panel);
        assert!(g.panel().is_some());
        hold(&mut g, Tool::Hold);
        assert!(!g.tools.still);
    }

    /// Everything the lab does, done where the eyes are, with time standing still.
    #[test]
    fn it_happens_where_you_look() {
        let mut g = game(Store::Nowhere);
        g.lab(5);
        let was = g.world.as_ref().unwrap().floor.which();
        run(&mut g, 0.1);
        press(&mut g, Tool::Hold);
        let look = |g: &mut Game, x: f32, y: f32| { let p = &g.world.as_ref().unwrap().player; let (dx, dy) = (x - p.x, y - p.y); (g.view.yaw, g.view.pitch) = (dy.atan2(dx), (-EYE_H).atan2(dx.hypot(dy))); };
        // Bare floor, to the left of where you stand.
        let spot = (lab::START.0 - 2., lab::START.1 - 1.);
        look(&mut g, spot.0, spot.1);
        set(&mut g, Page::Paint, "stuff", "water");
        press(&mut g, Tool::Do);
        assert!(matches!(g.world.as_ref().unwrap().pools.at(spot.0, spot.1), Some((Stuff::Water, _))));
        assert!(matches!(g.look(g.world.as_ref().unwrap()), Some(Look { what: What::Pool, stuff: Stuff::Water, .. })));
        let spot = (lab::START.0 + 2.5, lab::START.1 - 1.8);
        look(&mut g, spot.0, spot.1);
        set(&mut g, Page::Paint, "stuff", "ember");
        press(&mut g, Tool::Do);
        assert!(g.world.as_ref().unwrap().fires.iter().any(|f| (f.x, f.y) == (spot.0 as i32, spot.1 as i32)));
        // What a barrel is of, which nobody can see from outside.
        look(&mut g, lab::WATER.0, lab::WATER.1);
        g.view.pitch = -0.2;
        g.inspect(true);
        run(&mut g, 0.);
        assert_eq!(g.panel().and_then(|p| p.inside), Some("water"));
        // Two in one place stand apart, and what is said of the one in front is true.
        look(&mut g, lab::START.0, lab::START.1 - 2.5);
        let n = g.world.as_ref().unwrap().mobs.len();
        for who in ["Bonehand in armour", "Bonehand"] { set(&mut g, Page::SetDown, "what", who); press(&mut g, Tool::Do); }
        let w = g.world.as_ref().unwrap();
        assert_eq!(w.mobs.len(), n + 2);
        let (a, b) = (&w.mobs[n], &w.mobs[n + 1]);
        assert!(a.clad && !b.clad && (a.x - b.x).hypot(a.y - b.y) > 0.7);
        assert!(w.mobs[n..].iter().all(|m| w.floor.tile(m.x, m.y).open() && (m.x - w.player.x).hypot(m.y - w.player.y) > 0.6));
        // With your back to the wall there is room for nobody, and over is over.
        (g.view.yaw, g.view.pitch) = (std::f32::consts::FRAC_PI_2, -1.2);
        press(&mut g, Tool::Do);
        assert_eq!(g.world.as_ref().unwrap().mobs.len(), n + 2);
        press(&mut g, Tool::Over);
        assert_eq!((g.world.as_ref().unwrap().mobs.len(), g.tools.still), (1, false));
        assert_ne!(g.world.as_ref().unwrap().floor.which(), was, "or the renderer keeps the old floor's stains");
    }

    /// The brush is in the hand: a blow paints and strikes nothing, the wheel turns the row; let go, it is a blow again.
    #[test]
    fn a_page_in_hand_takes_the_hands() {
        let mut g = game(Store::Nowhere);
        g.lab(5);
        run(&mut g, 0.1);
        press(&mut g, Tool::Hold);
        g.view.pitch = -0.6;
        set(&mut g, Page::Paint, "stuff", "lamp oil");
        press(&mut g, Tool::Hand);
        let go = |g: &mut Game, input: Input| { g.frame(0.1, &Hands { input, look: (0., 0.), press: Press::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() }); run(g, 0.); };
        go(&mut g, Input { attack: true, ..Input::default() });
        let w = g.world.as_ref().unwrap();
        assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Oil) && w.player.act != gem_core::Act::Attack);
        go(&mut g, Input { next: true, ..Input::default() });
        assert_eq!(g.tools.bench.stuff(), Stuff::Tallow);
        assert_eq!(g.world.as_ref().unwrap().player.weapon, gem_core::Weapon::Sword);
        press(&mut g, Tool::Hand);
        press(&mut g, Tool::Hold);
        for _ in 0..3 { go(&mut g, Input { attack: true, ..Input::default() }); }
        assert_eq!(g.world.as_ref().unwrap().player.act, gem_core::Act::Attack);
    }

    /// Back is where it was, on the same way it went; and what was done since is undone.
    #[test]
    fn time_goes_back() {
        let mut g = game(Store::Nowhere);
        g.lab(5);
        for _ in 0..40 { run(&mut g, 0.05); }
        let (t, n) = (ticks(&g), g.world.as_ref().unwrap().mobs.len());
        press(&mut g, Tool::Hold);
        set(&mut g, Page::SetDown, "what", "Rat");
        press(&mut g, Tool::Do);
        assert_eq!(g.world.as_ref().unwrap().mobs.len(), n + 1);
        press(&mut g, Tool::Back);
        assert_eq!(g.world.as_ref().unwrap().mobs.len(), n);
        let first = ticks(&g);
        assert!(t - first >= 45 && g.tools.still);
        press(&mut g, Tool::Back);
        assert!(ticks(&g) < first);
        for _ in 0..12 { press(&mut g, Tool::Back); }
        assert!(ticks(&g) < 45, "to the first there is");
    }

    /// Over is the same room again, wherever that is, and one the renderer does not take for the old one.
    #[test]
    fn over_is_the_same_room() {
        for at in Place::ALL {
            let mut g = game(Store::Nowhere);
            g.lab_place(5, at);
            run(&mut g, 0.1);
            let of = |g: &Game| { let f = &g.world.as_ref().unwrap().floor; (f.tiles.clone(), f.things.len(), f.which()) };
            let was = of(&g);
            for _ in 0..2 {
                let old = of(&g);
                press(&mut g, Tool::Over);
                let new = of(&g);
                assert!((&new.0, new.1) == (&was.0, was.1) && new.2 != old.2, "{at:?}");
            }
        }
    }

    /// Kept on a shelf, it comes back in another program; and a row that was changed is a lab's row, and no run's.
    #[test]
    fn a_set_up_is_kept_and_a_run_knows_nothing_of_it() {
        let dir = std::env::temp_dir().join(format!("gem-dungeon-shelf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut g = game(Store::Folder(dir.clone()));
        g.lab(5);
        run(&mut g, 0.1);
        press(&mut g, Tool::Hold);
        set(&mut g, Page::Bank, "stuff", "iron");
        press(&mut g, Tool::Row);
        press(&mut g, Tool::Row);
        press(&mut g, Tool::More);
        press(&mut g, Tool::Do);
        assert!(g.asks.iter().any(|a| matches!(a, Ask::Print(t) if t.contains("Iron") && t.contains("4.5"))), "{:?}", g.asks);
        set(&mut g, Page::SetDown, "what", "Toad");
        press(&mut g, Tool::Do);
        set(&mut g, Page::Scene, "do", "keep it");
        press(&mut g, Tool::Do);
        let mobs = g.world.as_ref().unwrap().mobs.len();
        let mut g = game(Store::Folder(dir.clone()));
        g.lab(9);
        run(&mut g, 0.1);
        set(&mut g, Page::Scene, "do", "bring it back");
        press(&mut g, Tool::Do);
        let edge = |g: &Game| gem_matter::trial::seen(g.world.as_ref().unwrap().trial(), Stuff::Iron).edge;
        assert_eq!((g.world.as_ref().unwrap().mobs.len(), edge(&g)), (mobs, 4.5));
        // Over is over, but the bank is as it was made.
        press(&mut g, Tool::Over);
        assert_eq!((g.world.as_ref().unwrap().mobs.len(), edge(&g)), (1, 4.5));
        g.start(Delver::ALL[0], Some(7));
        run(&mut g, 0.1);
        let w = g.world.as_ref().unwrap();
        assert!(w.trial().is_none() && w.why().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
