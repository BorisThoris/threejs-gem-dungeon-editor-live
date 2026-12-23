//! What the inspector and the lab can do to a run. Asked for between frames, done at the start of the next, and only ever
//! where the run allows it: anybody may look who started the program to look, and only the lab can be changed.

use crate::game::Game;
use gem_core::inspect::{Lens, Look, What};
use gem_core::map::{SOLID, ThingKind};
use gem_core::nav::ray;
use gem_core::props::holds;
use gem_core::tuning::EYE_H;
use gem_core::{Phase, World};
use gem_matter::{Stuff, V};
use gem_ui::{Bench, Panel, Tool};

/// How far the inspector sees.
const FAR: f32 = 12.;

pub struct Tools {
    /// Looking is allowed outside the lab too: `--inspect`.
    pub allowed: bool, pub(crate) shown: bool, lens: Lens, /// Milliseconds of a frame, smoothed.
    pub(crate) work: f32, asked: Vec<Tool>,
    /// The lab's clock: stopped, steps still owed to it, and how many times slower than life it runs.
    pub(crate) still: bool, pub(crate) steps: u32, pub(crate) slow: u32, pour: Stuff,
}
impl Default for Tools { fn default() -> Tools { Tools { allowed: false, shown: false, lens: Lens::Off, work: 0., asked: vec![], still: false, steps: 0, slow: 1, pour: Stuff::Water } } }
impl Tools {
    /// Another run: the clock goes, at its own pace.
    pub(crate) fn rest(&mut self) { (self.still, self.steps, self.slow) = (false, 0, 1); self.asked.clear(); }
}

impl Game {
    pub(crate) fn may_look(&self) -> bool { (self.lab || self.tools.allowed) && self.world.as_ref().is_some_and(|w| w.phase == Phase::Play) }
    /// Opens the panel, or shuts it. Outside the lab this also allows it from then on.
    pub fn inspect(&mut self, on: bool) { self.tools.allowed |= on && !self.lab; self.tools.shown = on; if !on { self.tools.lens = Lens::Off; } }
    /// What the picture is to be coloured by: give it to the renderer before each frame. Off whenever the panel is shut.
    pub fn lens(&self) -> Lens { if self.tools.shown && self.may_look() { self.tools.lens } else { Lens::Off } }
    pub fn set_lens(&mut self, l: Lens) { self.tools.lens = l; }

    /// A tool's key was pressed. False when it means nothing here, and the key is anybody's.
    pub fn tool(&mut self, t: Tool) -> bool {
        let ok = self.may_look() && self.playing() && (self.lab || matches!(t, Tool::Panel | Tool::Lens));
        if ok { self.tools.asked.push(t); }
        ok
    }
    pub(crate) fn use_tools(&mut self) {
        for t in std::mem::take(&mut self.tools.asked) {
            let (rests, open) = self.world.as_ref().map_or(((0., 0.), None), |w| self.under(w));
            let Some(w) = &mut self.world else { return };
            let k = &mut self.tools;
            match t {
                Tool::Panel => { let on = !k.shown; self.inspect(on); }
                Tool::Lens => (k.shown, k.lens) = (true, k.lens.next()),
                Tool::Hold => k.still = !k.still,
                Tool::Step => { k.still = true; k.steps += 1; }
                Tool::Slow => k.slow = match k.slow { 1 => 4, 4 => 16, _ => 1 },
                Tool::Over => self.again(),
                Tool::Guard | Tool::Clad => match open { Some((x, y)) => { w.lab_guard(x, y, t == Tool::Clad); } None => self.ui.say("No room to stand there") },
                Tool::Pour => w.lab_pour(k.pour, rests.0, rests.1),
                Tool::Stuff => k.pour = { let n = Stuff::ALL.len(); (1..=n).map(|i| Stuff::ALL[(k.pour as usize + i) % n]).find(|s| s.row().flow.is_some()).unwrap_or(k.pour) },
                Tool::Light => w.lab_light(rests.0, rests.1),
            }
        }
        // What they did is heard and seen now, even if time stands still.
        if let Some(w) = &mut self.world && self.lab { self.events.append(&mut w.events); }
    }

    /// The lab as it was at first. Under another number, or the renderer would take it for the floor it has already drawn on.
    pub(crate) fn again(&mut self) { let seed = self.world.as_ref().map_or(5, |w| w.seed); self.lab(seed ^ 1); }

    /// The line of sight, from the head as it is now: the rules only hear of a turn at the next step.
    fn sight(&self, w: &World) -> (V, V) {
        let ((s, c), (up, flat)) = (self.view.yaw.sin_cos(), self.view.pitch.sin_cos());
        let (p, a) = (&w.player, self.alpha);
        (V(p.px + (p.x - p.px) * a, p.py + (p.y - p.py) * a, EYE_H), V(c * flat, s * flat, up))
    }
    fn look(&self, w: &World) -> Option<Look> { let (eye, dir) = self.sight(w); w.look(eye, dir, FAR) }
    /// The spot on the floor the eyes rest on: under the first thing in the way, or bare floor, or the foot of the wall. And
    /// the nearest to it, coming back this way, where somebody has room to stand.
    fn under(&self, w: &World) -> ((f32, f32), Option<(f32, f32)>) {
        let (eye, dir) = self.sight(w);
        let flat = dir.0.hypot(dir.1);
        let (c, s) = (dir.0 / flat, dir.1 / flat);
        let wall = ray(&w.floor, eye.0, eye.1, self.view.yaw, FAR) - 0.1;
        let down = if dir.2 < -0.01 { EYE_H / -dir.2 * flat } else { FAR };
        let far = w.look(eye, dir, FAR).map_or(down, |l| l.far * flat).min(wall).max(0.);
        let at = |d: f32| (eye.0 + c * d, eye.1 + s * d);
        let clear = |(x, y): (f32, f32)| [(-0.3, -0.3), (0.3, -0.3), (-0.3, 0.3), (0.3, 0.3)].iter().all(|o| { let i = w.floor.idx(x + o.0, y + o.1); w.floor.tiles[i].open() && w.floor.flags[i] & SOLID == 0 })
            && w.mobs.iter().all(|m| m.gone || (m.x - x).hypot(m.y - y) > 0.7);
        (at(far), (0..).map(|k| far - k as f32 * 0.1).take_while(|d| *d > 0.7).map(at).find(|p| clear(*p)))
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
        Some(Panel { look, inside, lens: k.lens, work: k.work, bench: self.lab.then(|| Bench { held: k.still, slow: k.slow, pour: k.pour.row().name }) })
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::game::Hands;
    use crate::store::Store;
    use gem_core::{Delver, Input, lab};
    use gem_ui::{Device, Press};

    fn game(store: Store) -> Game { Game::new(&gem_art::Atlas::load(), store) }
    fn frame(g: &mut Game, dt: f32, press: Press) { g.frame(dt, &Hands { input: Input::default(), look: (0., 0.), press, device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() }); }
    fn run(g: &mut Game, dt: f32) { frame(g, dt, Press::default()); }
    /// Steps taken: the clock of the rules, in steps.
    fn ticks(g: &Game) -> i32 { (g.world.as_ref().unwrap().time * 60.).round() as i32 }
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
    fn a_run_has_no_tools_unless_asked_and_never_the_labs() {
        let mut g = game(Store::Nowhere);
        g.start(Delver::ALL[0], Some(7));
        run(&mut g, 0.1);
        assert!(Tool::ALL.iter().all(|t| !g.tool(*t)));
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
        assert!(g.panel().is_none() && !g.tool(Tool::Panel));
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
        run(&mut g, 0.1);
        press(&mut g, Tool::Hold);
        let look = |g: &mut Game, x: f32, y: f32| { let p = &g.world.as_ref().unwrap().player; let (dx, dy) = (x - p.x, y - p.y); (g.view.yaw, g.view.pitch) = (dy.atan2(dx), (-EYE_H).atan2(dx.hypot(dy))); };
        // Bare floor, to the left of where you stand.
        let spot = (lab::START.0 - 2., lab::START.1 - 1.);
        look(&mut g, spot.0, spot.1);
        for _ in Stuff::ALL.iter().filter(|s| s.row().flow.is_some()) { press(&mut g, Tool::Stuff); assert!(g.tools.pour.row().flow.is_some()); }
        assert_eq!(g.tools.pour, Stuff::Water, "round to the first again");
        press(&mut g, Tool::Pour);
        assert!(matches!(g.world.as_ref().unwrap().pools.at(spot.0, spot.1), Some((Stuff::Water, _))));
        assert!(matches!(g.look(g.world.as_ref().unwrap()), Some(Look { what: What::Pool, stuff: Stuff::Water, .. })));
        let spot = (lab::START.0 + 2.5, lab::START.1 - 1.8);
        look(&mut g, spot.0, spot.1);
        press(&mut g, Tool::Light);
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
        press(&mut g, Tool::Clad);
        press(&mut g, Tool::Guard);
        let w = g.world.as_ref().unwrap();
        assert_eq!(w.mobs.len(), n + 2);
        let (a, b) = (&w.mobs[n], &w.mobs[n + 1]);
        assert!(a.clad && !b.clad && (a.x - b.x).hypot(a.y - b.y) > 0.7);
        assert!(w.mobs[n..].iter().all(|m| w.floor.tile(m.x, m.y).open() && (m.x - w.player.x).hypot(m.y - w.player.y) > 0.6));
        // With your back to the wall there is room for nobody, and over is over.
        (g.view.yaw, g.view.pitch) = (std::f32::consts::FRAC_PI_2, -1.2);
        press(&mut g, Tool::Guard);
        assert_eq!(g.world.as_ref().unwrap().mobs.len(), n + 2);
        press(&mut g, Tool::Over);
        assert_eq!((g.world.as_ref().unwrap().mobs.len(), g.tools.still), (1, false));
        assert_ne!(g.world.as_ref().unwrap().floor.seed, 5, "or the renderer keeps the old floor's stains");
    }
}
