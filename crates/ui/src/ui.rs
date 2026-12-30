//! The interface's state, which screen is up, and the controls every screen is made of.

use crate::art::Art;
use crate::chart::Chart;
use crate::draw::*;
use crate::hud::Hud;
use crate::icons::Icon;
use crate::lessons::Hints;
use crate::marks::Marks;
use crate::matter::Matter;
use crate::menus::Choose;
use crate::nav::{Hit, Id, Nav};
use crate::satchel::Satchel;
use crate::sheet::{Nine, Sheet};
use crate::touch::Overlay;
use crate::*;
use gem_core::Phase;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen { Title, Choose, Deeds, Handbook, Records, Options, Hud, Pause, Satchel, Forge, Armory, Naming, Chart, Abandon, Floor, Cross, End, Which, Today, Guests, Friends, Address, Locker, Village, RoadOrders, Projects, Channel, Barter, Market, Worlds }

pub struct Ui {
    pub(crate) ground: crate::ground_pack::GroundPack,
    pub(crate) pack_exit: f32,
    pub(crate) locker_taking: bool,
    pub(crate) barter: crate::barter::Draft,
    pub(crate) book: crate::market::Book, pub market: crate::market::Market,
    pub(crate) art: Art, pub(crate) nav: Nav,
    /// What the game itself calls for, and what the player has opened on top of it.
    pub(crate) base: Screen, pub(crate) stack: Vec<Screen>,
    /// Opened straight from play, so closing it goes straight back.
    pub(crate) direct: Option<Screen>,
    /// Seconds since the screen on top came up.
    pub(crate) t: f32,
    pub(crate) scroll: f32, pub(crate) scroll_to: f32,
    pub(crate) toasts: Vec<(String, f32)>,
    /// 1 just after the dark between floors, easing to 0.
    pub(crate) black: f32,
    /// The belt slot shown while selecting, offering or charging a throw.
    pub raised: Option<usize>, pub throw_force: u8, pub ready: Option<(usize, Item)>,
    pub(crate) says: crate::says::Says, pub(crate) hud: Hud, pub(crate) matter: Matter, pub(crate) hints: Hints, pub(crate) marks: Marks,
    pub(crate) knowhow: crate::knowhow::Knowhow, pub(crate) codex: crate::handbook::Codex,
    pub(crate) chart: Chart, pub(crate) choose: Choose, pub(crate) satchel: Satchel, pub(crate) touch: Overlay,
    pub(crate) practice: bool,
    pub(crate) selected: u32, pub(crate) choices: crate::armory::Choices,
    pub(crate) project_mark: Option<crate::road_orders::ProjectMark>,
    pub(crate) forge: crate::forge::Forge, pub(crate) power: crate::power::Foresight,
    /// Which binding is waiting for a key; and a line about the last one bound.
    pub(crate) listen: Option<usize>, pub(crate) swapped: String,
    /// Where the run that is kept stands, for whoever thinks of going on with it.
    pub kept: String, /// The worlds there are, the one gone on with first: a name, and where its run stands.
    pub worlds: Vec<(String, String)>, /// Whether what is played can be left and come back to.
    pub keeps: bool, /// Which of them would be deleted, once a button has been pressed that asks twice.
    pub(crate) doomed: usize,
    /// A run has been begun or gone on with, and the game will do it when this picture has been seen: what was pressed says so, and
    /// nothing else can be pressed.
    pub taken: bool,
    /// The records as they stood while this run was being played, to tell what it changed.
    pub(crate) before: Records,
    /// What there is to choose between, and that the player would rather say later.
    pub(crate) two: Option<[String; 2]>, pub(crate) later: bool, /// The dungeon of the day.
    pub today: crate::Today, /// There is a board for it. Without one there is no way to that page.
    pub boards: bool, /// What others have made. Without any there is no way to that page.
    pub guests: Vec<crate::Guest>, /// Who plays along.
    pub friends: crate::Friends, pub channel: crate::Channel, /// What kind of pad the prompts are drawn for.
    pub pad: crate::PadKind,
    /// The first press of a button that asks twice.
    pub(crate) sure: bool,
    /// Pointer height last frame, for dragging a list with a finger.
    drag: Option<f32>,
    /// The point last chosen; None after the game itself changed the picture.
    chosen: Option<(f32, f32)>, pub(crate) calm: bool,
    /// What a finger needs, in interface pixels: 40 of the page's own. The shell knows how large one is.
    pub finger: f32, /// How many pixels the scene is drawn in, which the options tell.
    pub drawn: (u32, u32),
    #[cfg(any(test, feature = "diagnostics"))] pub(crate) log: crate::draw::Log,
}

impl Ui {
    /// Copies what it needs from the atlas; the atlas need not outlive this call.
    pub fn new(atlas: &gem_art::Atlas) -> Ui { Self::from_art(Art::new(atlas)) }
    /// Practice keeps the same art but none of the run's pending gestures or lessons.
    pub fn for_practice(&self) -> Ui { Ui { practice: true, finger: self.finger, drawn: self.drawn, ..Self::from_art(self.art.clone()) } }
    fn from_art(art: Art) -> Ui {
        Ui {
            ground: Default::default(), pack_exit: 0., locker_taking: false, barter: Default::default(), book: Default::default(), market: Default::default(), art, practice: false, nav: Nav::default(), base: Screen::Title, stack: vec![], direct: None, t: 0., scroll: 0., scroll_to: 0., toasts: vec![], black: 0.,
            says: Default::default(), hud: Hud::default(), matter: Matter::default(), hints: Hints::default(), marks: Marks::default(),
            knowhow: Default::default(), codex: Default::default(),
            chart: Chart::default(), choose: Choose::default(), satchel: Satchel::default(), touch: Overlay::default(), raised: None, throw_force: 0, ready: None,
            selected: 0, choices: Default::default(), forge: Default::default(), power: Default::default(),
            project_mark: None,
            listen: None, swapped: String::new(), kept: String::new(), worlds: vec![], keeps: false, doomed: 0, taken: false, before: Records::default(), two: None, later: false, today: Default::default(), boards: false, guests: vec![], friends: Default::default(), channel: Default::default(), pad: Default::default(), sure: false, drag: None, chosen: None, calm: false, finger: 40., drawn: (0, 0), #[cfg(any(test, feature = "diagnostics"))] log: Default::default(),
        }
    }
    /// The interface's texture: width, height, RGBA. Texel (0,0) is solid white. Sample with nearest; alpha is straight.
    pub fn sheet() -> (u32, u32, Vec<u8>) { let s = Sheet::get(); (s.w, s.h, s.px.clone()) }
    /// A menu is open: show a cursor and stop aiming.
    /// The courtyard has an outfitter, so its shortcut opens the outfits themselves.
    pub fn open_locker(&mut self) { self.direct = Some(Screen::Locker); self.locker_taking = false; }
    pub fn open_outfits(&mut self) { self.direct = Some(Screen::Armory); self.selected = 20; }
    pub fn putting_on_pack(&mut self) { self.pack_exit = crate::PUT_ON; }
    pub fn wants_pointer(&self) -> bool {
        match self.top() {
            Screen::Hud | Screen::Floor => false,
            Screen::Channel => self.channel.crossing || self.channel.plane.as_ref().is_none_or(|p| p.picture.departure.is_some() || p.panel.is_some()),
            _ => true,
        }
    }
    /// A line of the shell's own, shown for a few seconds: a deed earned, a pad unplugged.
    pub fn say(&mut self, text: &str) {
        if self.toasts.iter().any(|t| t.0 == text) { return; }
        if self.toasts.len() > 3 { self.toasts.remove(0); }
        self.toasts.push((text.to_string(), 0.));
    }
    /// Whether something with this in it is being said, for tests.
    pub fn says(&self, part: &str) -> bool { self.toasts.iter().any(|t| t.0.contains(part)) }
    /// The options screen is waiting for a key: send the next one as `Press::raw_key`, and Escape as `back` to give up.
    pub fn listening(&self) -> bool { self.listen.is_some() }

    pub fn show_today(&mut self) { self.open(Screen::Today); }
    /// The page of the day is up: its board is wanted.
    pub fn today_open(&self) -> bool { self.top() == Screen::Today }
    pub(crate) fn top(&self) -> Screen { if self.channel.shown { Screen::Channel } else { *self.stack.last().unwrap_or(&self.base) } }
    pub(crate) fn open(&mut self, s: Screen) { self.stack.push(s); self.arrive(); }
    pub(crate) fn close(&mut self) { self.stack.pop(); self.nav.sounds.push(2); self.arrive(); }
    /// Leaves a screen that may have been opened straight from play.
    pub(crate) fn leave(&mut self, acts: &mut Vec<Action>) {
        if self.direct == Some(self.top()) { self.nav.sounds.push(2); acts.push(Action::Pause(false)); } else { self.close(); }
    }
    pub(crate) fn arrive(&mut self) {
        (self.t, self.scroll, self.scroll_to, self.sure, self.listen) = (0., 0., 0., false, None);
        self.swapped.clear();
        self.satchel.rest();
        self.forge = Default::default();
        self.choices = Default::default();
        self.choose.picked = None;
        let first = if self.top() == Screen::Choose { self.choose.who as Id } else { 0 };
        self.nav.enter(first);
    }

    /// Call once a frame, before `frame`, with the events the simulation has raised since last time.
    pub fn events(&mut self, world: &World, events: &[gem_core::Event]) {
        if self.ready.is_some() && events.iter().filter_map(|e| e.floor_pickup())
            .any(|take| take.seat == world.seated() && take.weapon.sling().is_none())
        {
            self.ready = None;
        }
        self.hud.events(world, events);
        self.matter.events(events);
        self.hints.events(world, events);
        self.marks.events(world, events);
        self.first_tries(events);
    }
    fn first_tries(&mut self, events: &[gem_core::Event]) { for p in events.iter().filter(|e| e.kind == gem_core::Ev::Tried).filter_map(|e| gem_matter::bank::Pair::of(e.n as u16)) { self.say(&crate::reckoning::new_to_you(p)); } }

    /// Draws everything into `out` (cleared first) and says what the player asked for. `settings` is edited in place.
    pub fn frame(&mut self, ctx: &Ctx, settings: &mut Settings, out: &mut UiFrame) -> Vec<Action> {
        let mut acts = vec![];
        out.quads.clear();
        out.socket_lit = self.channel.open;
        if let Some(plane) = &self.channel.plane { out.plane.get_or_insert_with(Default::default).clone_from(&plane.picture); }
        else { out.plane = None; }
        let in_plane = self.channel.shown && out.plane.is_some();
        self.touch.clear();
        let base = if in_plane { self.base } else {
            match ctx.world {
                None => Screen::Title,
                Some(w) => match w.phase {
                    Phase::Descend => Screen::Floor, Phase::Crossroads => Screen::Cross, Phase::Won | Phase::Lost => Screen::End,
                    Phase::Play => if ctx.paused { Screen::Pause } else { Screen::Hud },
                },
            }
        };
        self.calm = settings.calm;
        self.pack_exit = if base == Screen::Hud && !self.calm { (self.pack_exit - ctx.dt).max(0.) } else { 0. };
        if let Some(i) = self.ground.bag {
            if base != Screen::Hud || ctx.world.is_none_or(|w| if self.ground.guest { !w.visiting_pack(i) } else { w.open_pack() != Some(i) }) { self.leave_pack(); }
            else { self.ground.age += ctx.dt; }
        }
        out.pack = self.ground.bag.filter(|_| !in_plane).map(|i| (i, if self.calm { 1. } else { ease(self.ground.age / 0.43) }));
        out.casting = ctx.world.filter(|_| !in_plane && base == Screen::Hud && out.pack.is_none())
            .and_then(|w| {
                if self.throw_force > 0 { return Some((w.player.at(self.raised?)?, self.throw_force)); }
                let (slot, item) = self.ready?;
                (w.player.at(slot) == Some(item)).then_some((item, 0))
            });
        if base != self.base {
            // The satchel opens from the strip; the game's own turns come from the middle.
            if self.base == Screen::Hud { self.chosen = match self.direct { Some(Screen::Satchel) if base == Screen::Pause => Some(crate::strip::belt(ctx)[1].mid()), _ => None }; }
            if self.base == Screen::Floor { self.chosen = None; }
            if self.base == Screen::Floor && base == Screen::Hud { self.black = if self.calm { 1. } else { 0. }; }
            // A new floor or a new run is looked at afresh: what differs from last time did not just happen.
            if base == Screen::Hud && self.base != Screen::Pause { self.matter = Matter::default(); self.hud.met = false; }
            // What was said is in the records; whatever was not may come up again.
            if base == Screen::Title { self.hints = Hints::default(); self.project_mark = None; }
            self.base = base;
            self.stack.clear();
            if base == Screen::Pause { if let Some(s) = self.direct { self.stack.push(s); } } else { self.direct = None; }
            self.arrive();
        }
        // Asked for from outside, and only now is it sure which menu it lies on. In the dungeon itself no page is opened over the player.
        if !in_plane && std::mem::take(&mut self.friends.show) && self.base != Screen::Hud && self.top() != Screen::Friends { self.stack.clear(); self.open(Screen::Friends); }
        if self.two.is_some() && !self.later && self.top() == Screen::Title { self.open(Screen::Which); }
        self.t += ctx.dt;
        self.says.hears(ctx);
        self.black = (self.black - ctx.dt * 1.6).max(0.);
        if let Some(w) = ctx.world {
            if w.phase == Phase::Play && self.before != *ctx.records { self.before = ctx.records.clone(); }
            self.satchel.watch(w);
        }
        #[cfg(feature = "diagnostics")] self.begin_diagnostics(&ctx.press);
        let mut pen = Pen::new(&mut out.quads, settings.high_contrast);
        pen.pad = self.pad;
        #[cfg(any(test, feature = "diagnostics"))] { pen.log = std::mem::take(&mut self.log); }
        let mut press = ctx.press;
        if self.listen.is_some() { press = Press { raw_key: press.raw_key, back: press.back, ..Press::default() }; }
        if self.taken { press = Press { pointer: press.pointer, ..Press::default() }; }
        if self.top() != Screen::Hud {
            self.nav.begin(&press);
            #[cfg(feature = "diagnostics")] self.nav.observe_input();
        }

        if let Some(w) = ctx.world && self.base == Screen::Hud && !in_plane { self.draw_hud(ctx, w, settings, &mut pen, &mut out.map, &mut acts); }
        if self.ground.bag.is_none() { out.pack = None; }
        out.reach = self.ground.reach.take().filter(|_| out.pack.is_some());
        pen.layer();
        match self.top() {
            Screen::Hud => { self.channel_hint(ctx, &mut pen); if !self.channel.near { self.barter_hint(ctx, &mut pen); } }
            Screen::Channel if in_plane => self.plane_page(ctx, settings, &mut pen, &mut acts),
            Screen::Channel => self.channel_page(ctx, &mut pen, &mut acts),
            Screen::Title => self.title(ctx, &mut pen, &mut acts),
            Screen::Choose => self.choose(ctx, &mut pen, &mut acts),
            Screen::Worlds => self.worlds_page(ctx, &mut pen, &mut acts),
            Screen::Deeds => self.deeds(ctx, &mut pen),
            Screen::Handbook => self.handbook(ctx, &mut pen, &mut acts),
            Screen::Records => self.records(ctx, &mut pen, &mut acts),
            Screen::Options => self.options(ctx, settings, &mut pen, &mut acts),
            Screen::Pause => self.pause(ctx, &mut pen, &mut acts),
            Screen::Village => self.village(ctx, &mut pen),
            Screen::RoadOrders => self.road_orders(ctx, &mut pen, &mut acts),
            Screen::Projects => self.projects(ctx, &mut pen),
            Screen::Abandon => self.abandon(ctx, &mut pen, &mut acts),
            Screen::Satchel => self.satchel(ctx, settings, &mut pen, &mut acts),
            Screen::Armory => self.armory(ctx, settings, &mut pen, &mut acts),
            Screen::Locker => self.locker(ctx, &mut pen, &mut acts),
            Screen::Barter => self.barter_page(ctx, &mut pen, &mut acts),
            Screen::Market => self.market_page(ctx, &mut pen, &mut acts),
            Screen::Forge => self.forge(ctx, &mut pen, &mut acts),
            Screen::Naming => self.naming(ctx, &mut pen, &mut acts),
            Screen::Chart => self.chart(ctx, settings, &mut pen, &mut out.map, &mut acts),
            Screen::Floor => self.floor_card(ctx, settings, &mut pen),
            Screen::Cross => self.crossroads(ctx, &mut pen, &mut acts),
            Screen::End => self.ending(ctx, &mut pen, &mut acts),
            Screen::Guests if SHOP => self.guests_page(ctx, &mut pen, &mut acts),
            Screen::Today if SHOP => self.today_page(ctx, &mut pen, &mut acts),
            Screen::Which if SHOP => self.which(ctx, &mut pen, &mut acts),
            Screen::Address if SHOP => self.address(ctx, &mut pen, &mut acts),
            Screen::Friends if SHOP => self.friends_page(ctx, &mut pen, &mut acts),
            Screen::Guests | Screen::Today | Screen::Which | Screen::Address | Screen::Friends => {}
        }
        if SHOP && !in_plane { self.friends_wait(ctx, &mut pen); }
        if self.black > 0. && !in_plane { pen.rect(r(0., 0., ctx.w, ctx.h), fade(INK, smooth(self.black))); }
        pen.layer();
        self.draw_toasts(ctx, &mut pen);
        self.speech(ctx, settings, &mut pen);
        #[cfg(any(test, feature = "diagnostics"))] { self.log = std::mem::take(&mut pen.log); }
        if let Some(at) = self.nav.pressed { self.chosen = Some(at); }
        out.focus = self.chosen.unwrap_or((ctx.w / 2., ctx.h / 2.));
        out.screen = match self.top() {
            Screen::Channel if out.plane.as_ref().is_some_and(|p| p.departure.is_some()) => crate::Screen::Play,
            Screen::Channel => crate::Screen::Channel,
            Screen::Title | Screen::Which => crate::Screen::Title, Screen::Choose | Screen::Worlds | Screen::Today | Screen::Guests | Screen::Friends | Screen::Address => crate::Screen::Choose, Screen::Deeds | Screen::Handbook => crate::Screen::Deeds, Screen::Records => crate::Screen::Records, Screen::Options => crate::Screen::Options,
            Screen::Hud => crate::Screen::Play, Screen::Satchel | Screen::Naming | Screen::Armory | Screen::Forge | Screen::Locker | Screen::Barter | Screen::Market => crate::Screen::Satchel, Screen::Chart => crate::Screen::Map, Screen::Pause | Screen::Abandon | Screen::Village | Screen::RoadOrders | Screen::Projects => crate::Screen::Pause,
            Screen::Floor => crate::Screen::Floor, Screen::Cross => crate::Screen::Crossroads,
            Screen::End => if ctx.world.is_some_and(|w| w.phase == Phase::Won) { crate::Screen::Won } else { crate::Screen::Lost },
        };
        if let (Some(w), true) = (ctx.world, self.base == Screen::Hud && !in_plane) { out.anchors = crate::strip::anchors(ctx, w); }
        acts.extend(self.nav.sounds.drain(..).map(Action::Sound));
        acts
    }

    fn draw_toasts(&mut self, ctx: &Ctx, pen: &mut Pen) {
        let mut y = if self.top() == Screen::Hud { self.hud.low } else { 8. };
        for (text, age) in &mut self.toasts {
            *age += ctx.dt;
            let a = ease(*age / 0.2) * (1. - smooth((*age - stays(text)) / 0.5));
            let w = (pen.width(text) + 30.).min(ctx.w - 24.);
            let h = pen.height(text, w - 28.) + 8.;
            pen.alpha = a;
            let b = r(((ctx.w - w) / 2.).round(), y - (1. - ease(*age / 0.2)) * 8., w, h);
            pen.nine(Nine::Tag, b, WHITE);
            pen.nine(Nine::Focus, b, [255, 255, 255, 120]);
            pen.icon(Icon::Star, b.x + 7., b.y + (h / 2.).floor() - 3.);
            pen.para(r(b.x + 21., b.y + 5., w - 28., h - 8.), Al::Left, text, PALE, On::Shade);
            pen.alpha = 1.;
            y += h + 3.;
        }
        self.toasts.retain(|t| t.1 < stays(&t.0) + 0.6);
    }

    // ------------------------------------------------------------ parts of a screen
    /// How far the `i`th thing on a screen has come in, 0..1. Never holds up input: controls work from the first frame.
    pub(crate) fn come(&self, i: usize) -> f32 { self.fade_in((self.t - i as f32 * 0.022) / 0.16) }
    /// Everything is in its place from the first frame, because the pour carries it there; reduced motion eases it in instead.
    pub(crate) fn fade_in(&self, t: f32) -> f32 { if self.calm { ease(t) } else { 1. } }
    pub(crate) fn scrim(&self, ctx: &Ctx, pen: &mut Pen, a: f32) {
        // A second menu over the first does not darken twice.
        let k = if self.stack.is_empty() { self.fade_in(self.t / 0.14) } else { 1. };
        pen.rect(r(0., 0., ctx.w, ctx.h), fade(INK, a * k));
    }
    /// A framed sheet in the middle of the screen with its name on top. Returns the room inside.
    pub(crate) fn window(&self, ctx: &Ctx, pen: &mut Pen, w: f32, h: f32, name: &str) -> R {
        let all = r(0., 0., ctx.w, ctx.h - FOOT);
        let b = all.center(w.min(ctx.w - 8.), h.min(ctx.h - FOOT - 6.));
        pen.alpha = self.fade_in(self.t / 0.12);
        pen.panel(b);
        let mut inner = b.pad(12., 9.);
        let head = inner.top(16.);
        pen.title(head, Al::Mid, name, GOLD);
        pen.rule(b.x + 20., head.bottom() + 5., b.w - 40.);
        inner.top(11.);
        inner
    }
    pub(crate) fn end_window(&mut self, pen: &mut Pen) { pen.dy = 0.; pen.alpha = 1.; }

    /// How tall a control stands: as drawn for a pointer, and no less than a finger needs under fingers.
    pub(crate) fn thumb(&self, ctx: &Ctx, h: f32) -> f32 { if ctx.device == Device::Touch { h.max(self.finger.min(ctx.h / 8.).floor()) } else { h } }

    pub(crate) fn button(&mut self, pen: &mut Pen, id: Id, at: R, label: &str, live: bool) -> bool {
        let hit = self.nav.item(id, at, pen.clip);
        self.button_face(pen, at, hit, live);
        pen.line(at.pad(8., 0.).moved(0., if hit.held { 1. } else { 0. }), Al::Mid, label, if !live { FAINT } else if hit.on { PALE } else { TEXT }, On::Shade);
        self.accept(hit, live)
    }
    /// A button that has been pressed and has nothing to show for it yet.
    pub(crate) fn pressed(&self, pen: &mut Pen, at: R, label: &str) {
        self.button_face(pen, at, Hit { on: true, held: true, ..Hit::default() }, true);
        pen.line(at.pad(8., 0.).moved(0., 1.), Al::Mid, label, GOLD, On::Shade);
    }
    pub(crate) fn button_face(&self, pen: &mut Pen, at: R, hit: Hit, live: bool) {
        pen.nine(if hit.on && live { Nine::ButtonOn } else { Nine::Button }, at, if live { WHITE } else { [150, 150, 150, 255] });
        if pen.contrast { pen.rect(at.inset(2.), if hit.on { [70, 46, 0, 255] } else { INK }); }
        if hit.on { self.brackets(pen, at); }
    }
    /// Small gold spearheads either side of what is lit: shape as well as colour.
    pub(crate) fn brackets(&self, pen: &mut Pen, at: R) {
        let y = (at.y + at.h / 2.).floor() - 3.;
        pen.icon(Icon::ArrowR, at.x - 2., y);
        pen.icon(Icon::ArrowL, at.right() - 2., y);
    }
    /// The gold frame round a lit tile, gliding from the last one.
    pub(crate) fn glow_frame(&mut self, pen: &mut Pen, dt: f32) { if let Some(b) = self.nav.settle(dt) { pen.nine(Nine::Focus, b.inset(-2.), WHITE); } }
    pub(crate) fn accept(&mut self, hit: Hit, live: bool) -> bool {
        if hit.go { self.nav.sounds.push(if live { 1 } else { 3 }); }
        hit.go && live
    }
    /// Keeps the lit control in view inside a scrolling box, and answers the wheel and a dragging finger.
    pub(crate) fn scrolled(&mut self, ctx: &Ctx, view: R, full: f32) -> f32 {
        let most = (full - view.h).max(0.);
        let finger = ctx.press.pointer.filter(|p| ctx.press.held && ctx.device == Device::Touch && view.has(*p)).map(|p| p.1);
        if let (Some(a), Some(b)) = (self.drag, finger) { self.scroll_to += a - b; self.scroll = self.scroll_to; }
        self.drag = finger;
        if ctx.press.scroll != 0. { self.scroll_to -= ctx.press.scroll * 24.; self.nav.pointing = true; }
        else if !self.nav.pointing && let Some(at) = self.nav.at(self.nav.focus) {
            let (top, foot) = (at.y + self.scroll.round() - view.y, at.bottom() + self.scroll.round() - view.y);
            if top - 14. < self.scroll_to { self.scroll_to = top - 14.; }
            if foot + 6. > self.scroll_to + view.h { self.scroll_to = foot + 6. - view.h; }
        }
        self.scroll_to = self.scroll_to.clamp(0., most);
        self.scroll += (self.scroll_to - self.scroll) * (1. - (-ctx.dt * 22.).exp());
        if (self.scroll - self.scroll_to).abs() < 0.5 { self.scroll = self.scroll_to; }
        self.scroll.round()
    }
    pub(crate) fn scrollbar(&self, pen: &mut Pen, view: R, full: f32) {
        if full <= view.h { return; }
        let x = view.right() + 3.;
        pen.rect(r(x, view.y, 2., view.h), fade(INK, 0.8));
        let h = (view.h * view.h / full).max(12.).round();
        pen.rect(r(x, view.y + ((view.h - h) * self.scroll / (full - view.h)).round(), 2., h), GOLD);
    }
    /// The line at the foot of every menu: what the buttons do on this device. The way back is tappable too, so a finger
    /// is never stuck. True when the player wants out.
    pub(crate) fn footer(&mut self, ctx: &Ctx, pen: &mut Pen, accept: &str, back: &str) -> bool {
        let y = ctx.h - FOOT + 2.;
        let mut x = ctx.w - 8.;
        pen.rect(r(0., ctx.h - FOOT, ctx.w, FOOT), fade(INK, 0.6));
        let mut gone = false;
        if !back.is_empty() {
            x -= pen.width(back);
            pen.text(x, y + 3., back, DIM, On::Shade);
            x -= 4. + hint_width(pen, ctx, false);
            hint(pen, ctx, false, x, y);
            let (zx, zh) = ((x - 6.).min(ctx.w - self.thumb(ctx, 0.)), self.thumb(ctx, FOOT + 4.));
            let zone = r(zx, ctx.h - zh, ctx.w - zx, zh);
            if let Some(p) = ctx.press.pointer {
                if ctx.press.down_now { self.nav.from = p; }
                gone = ctx.press.up_now && zone.has(p) && zone.has(self.nav.from) && !self.nav.went();
            }
            x -= 12.;
        }
        if !accept.is_empty() && ctx.device != Device::Touch {
            x -= pen.width(accept);
            pen.text(x, y + 3., accept, DIM, On::Shade);
            x -= 4. + hint_width(pen, ctx, true);
            hint(pen, ctx, true, x, y);
        }
        self.says.hints = x;
        (gone || ctx.press.back) && self.listen.is_none()
    }
}
/// Seconds that something said stays: long enough for a line, and longer for more than that, as one reads.
fn stays(text: &str) -> f32 { 4.2 + 0.05 * text.chars().count().saturating_sub(100) as f32 }
fn hint_width(pen: &Pen, ctx: &Ctx, accept: bool) -> f32 {
    match ctx.device { Device::Pad => 11., Device::Touch => 5., _ => pen.width(if accept { "Enter" } else { "Esc" }) + 8. }
}
fn hint(pen: &mut Pen, ctx: &Ctx, accept: bool, x: f32, y: f32) {
    match ctx.device {
        Device::Pad => { crate::hud::pad_glyph(pen, x, y + 1., if accept { crate::PadButton::A } else { crate::PadButton::B }); },
        Device::Touch => pen.icon(Icon::ArrowL, x, y + 3.),
        Device::Keyboard => { crate::hud::keycap(pen, x, y, if accept { "Enter" } else { "Esc" }); }
    }
}
/// Height of the strip of button hints under every menu.
pub const FOOT: f32 = 18.;
