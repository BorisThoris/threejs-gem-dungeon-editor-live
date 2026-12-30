//! The camera and choices of a crossing. What is flown through is only a local scene. The body in the
//! courtyard stays at the socket, and the same party continues to run while the keeper answers it.

use super::{Ask, Game, Hands, turn};
use gem_core::{Delver, Input, View, World, channel_plane as land};
use gem_ui::{Ctx, Party, Press, channel::{Channel, PlaneHud, PlaneKind, PlaneMark, PlanePanel}};

const DEPARTURE: f32 = 1.05;
const PACE: f32 = 5.2;
const LIFT: f32 = 2.4;
const REACH: f32 = 4.1;
const RETURN: (f32, f32) = (16., 29.3);
const STATIONS: [(PlaneKind, (f32, f32)); 5] = [
    (PlaneKind::Home, RETURN), (PlaneKind::Friends, (8., 20.7)), (PlaneKind::Public, (24., 20.7)),
    (PlaneKind::Keeper, (12., 24.)), (PlaneKind::Market, (20., 24.)),
];

#[derive(Clone, Copy)]
struct Sign { owner: u64, lobby: u64 }

pub(super) struct Plane {
    scene: World,
    view: View,
    gone: f32,
    signs: [[Option<Sign>; 6]; 2],
}

impl Plane {
    fn new(delver: Delver, home: Option<&World>, departure: bool) -> Self {
        Self { scene: land::world(delver, home.map(|w| &w.sky)), view: View { yaw: land::YAW, pitch: 0. },
            gone: if departure { 0. } else { DEPARTURE }, signs: [[None; 6]; 2] }
    }

    fn flies(&mut self, dt: f32, hands: &Hands) {
        turn(&mut self.view, hands.look);
        let Input { mx, my, jump, low, sprint, .. } = hands.input;
        let (mx, my) = if mx.is_finite() && my.is_finite() { let n = mx.hypot(my).max(1.); (mx / n, my / n) } else { (0., 0.) };
        let (sin, cos) = self.view.yaw.sin_cos();
        let pace = PACE * if sprint { 1.48 } else { 1. };
        let p = &mut self.scene.player;
        p.x = (p.x + (-my * cos - mx * sin) * pace * dt).clamp(land::X_BOUNDS.0, land::X_BOUNDS.1);
        p.y = (p.y + (-my * sin + mx * cos) * pace * dt).clamp(land::Y_BOUNDS.0, land::Y_BOUNDS.1);
        let rise = (i32::from(jump) - i32::from(low)) as f32 * LIFT - my * self.view.pitch.sin() * pace;
        p.z = (p.z + rise * dt).clamp(0., land::FLIGHT_HEIGHT);
        (p.px, p.py, p.pz, p.face, p.stood) = (p.x, p.y, p.z, self.view.yaw, (p.x, p.y));
    }

    fn hears(&mut self, channel: &Channel) {
        for (i, slots) in self.signs.iter_mut().enumerate() {
            let calls = || channel.runes.iter().filter(|r| r.knock == (i == 1));
            for slot in slots.iter_mut() {
                if let Some(sign) = slot {
                    *slot = calls().find(|r| r.owner == sign.owner).map(|r| Sign { owner: r.owner, lobby: r.lobby });
                }
            }
            for rune in calls() {
                if slots.iter().flatten().any(|sign| sign.owner == rune.owner) { continue; }
                let Some(slot) = slots.iter_mut().find(|slot| slot.is_none()) else { break };
                *slot = Some(Sign { owner: rune.owner, lobby: rune.lobby });
            }
        }
    }

    fn marks(&self, channel: &Channel, market: bool) -> Vec<PlaneMark> {
        let mut marks = Vec::with_capacity(17);
        for (i, (kind, (x, y))) in STATIONS.into_iter().enumerate() {
            let lit = match kind {
                PlaneKind::Keeper => channel.open || channel.can_host,
                PlaneKind::Market => market,
                PlaneKind::Friends | PlaneKind::Public => channel.can_visit,
                _ => true,
            };
            marks.push(PlaneMark { x, y, kind, lit, selected: false, seed: i as u64 });
        }
        for (side, branch) in self.signs.iter().enumerate() {
            for (slot, sign) in branch.iter().enumerate() {
                let Some(sign) = sign else { continue };
                let Some(r) = channel.runes.iter().find(|r| r.owner == sign.owner && r.knock == (side == 1)) else { continue };
                let x = 6. + 16. * side as f32 + 4. * (slot % 2) as f32;
                let y = 16. - 4. * (slot / 2) as f32;
                marks.push(PlaneMark { x, y, kind: PlaneKind::Rune, lit: r.above && r.places != 0, selected: false, seed: r.owner });
            }
        }
        marks
    }

    fn focus(&self, marks: &[PlaneMark]) -> Option<usize> {
        let p = &self.scene.player;
        let (sy, cy) = self.view.yaw.sin_cos();
        let (sp, cp) = self.view.pitch.sin_cos();
        marks.iter().enumerate().filter_map(|(i, m)| {
            let (x, y, z) = (m.x - p.x, m.y - p.y, 1.6 - p.z - p.eyes());
            let d = x.hypot(y).hypot(z);
            let ahead = (cy * x + sy * y) * cp + sp * z;
            (d <= REACH && (d < 0.52 || ahead > 0.90 * d)).then_some((i, d - ahead + d * 0.04))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    fn aimed_at(&self, channel: &Channel, m: &PlaneMark) -> (String, Option<Choice>) {
        let panel = |label: &str, panel| (label.into(), Some(Choice::Panel(panel, None)));
        match m.kind {
            PlaneKind::Home => ("Return to the courtyard".into(), Some(Choice::Party(Party::ShutChannel))),
            PlaneKind::Friends => ("Friends’ gallery".into(), Some(Choice::Panel(PlanePanel::Directory, Some(false)))),
            PlaneKind::Public => ("Gallery of open calls".into(), Some(Choice::Panel(PlanePanel::Directory, Some(true)))),
            PlaneKind::Keeper => panel(if channel.knocks.is_empty() { "Keeper’s stone" } else { "Keeper’s stone · A traveller is knocking" }, PlanePanel::Keeper),
            PlaneKind::Market => panel("Tally Board", PlanePanel::Market),
            PlaneKind::Rune => {
                // The two galleries may show different lobbies for the same Steam account.
                let public = m.x > 16.;
                let Some(sign) = self.signs[public as usize].iter().flatten().find(|s| s.owner == m.seed) else { return Default::default() };
                let Some(rune) = channel.runes.iter().find(|r| r.owner == sign.owner && r.lobby == sign.lobby && r.knock == public) else { return Default::default() };
                let (state, choice) = if !rune.above {
                    (if channel.watch.contains(&rune.owner) { "Stop watching for their return" } else { "Notify on return" }, Some(Party::TellWhenBack(rune.owner)))
                } else if rune.places == 0 { ("Courtyard full", None) }
                else { (if public { "Knock" } else { "Visit courtyard" }, Some(Party::Cross(rune.lobby))) };
                (format!("{} · {state}", rune.name), choice.filter(|_| channel.can_visit).map(Choice::Party))
            }
        }
    }
}

enum Choice { Party(Party), Panel(PlanePanel, Option<bool>) }

impl Game {
    /// Enter through the physical socket. An invitation from outside play can start in the plane itself.
    pub fn open_channel(&mut self, through_socket: bool) {
        self.ui.show_channel();
        if self.plane.is_some() { return; }
        let delver = self.world.as_ref().map(|world| world.delver).or(self.records.last_delver).unwrap_or_default();
        let dissolve = through_socket && self.world.is_some() && !self.settings.calm;
        self.plane = Some(Box::new(Plane::new(delver, self.world.as_ref(), dissolve)));
        self.ui.channel.plane = Some(PlaneHud::default());
        self.pending = Input::default();
    }

    pub(crate) fn close_channel(&mut self) {
        if self.plane.take().is_some() {
            self.ui.channel.plane = None;
            self.out.plane = None;
            self.out.quads.clear();
            self.out.screen = if self.world.is_some() { gem_ui::Screen::Play } else { gem_ui::Screen::Title };
        }
        self.ui.shut_channel();
    }

    /// The frame can look into the Ether while the original world stays with the game and its save.
    pub fn picture(&self) -> (Option<&World>, View, f32, &[gem_core::Event]) {
        if let Some(plane) = self.plane.as_ref().filter(|_| self.shows_plane()) {
            (Some(&plane.scene), plane.view, 1., &[])
        } else { (self.world.as_ref(), self.view, self.alpha, &self.events) }
    }

    /// Between setting off and arriving nothing of this world is in the picture.
    fn shows_plane(&self) -> bool { self.plane.is_some() && self.out.plane.as_ref().is_some_and(|p| p.departure.is_none()) }

    /// Draws what the player is in now. Only a world is looked through a hole of.
    pub fn draws(&mut self, gfx: &mut gem_render::Renderer, dt: f32) -> Result<gem_render::Frame, String> {
        if self.shows_plane() {
            gfx.shakes(None);
            let (world, view, alpha, events) = self.picture();
            return gfx.frame(world, view, alpha, dt, events, &self.out, &self.settings);
        }
        gfx.shakes(self.shock.as_ref().map(|s| (&s.of, self.beaten())));
        gfx.frame_all(self.world.as_mut(), self.view, self.alpha, dt, &self.events, &self.out, &self.settings)
    }

    /// How far this picture is between the last two beats of the clock, in which a hit may hold the world still.
    fn beaten(&self) -> f32 {
        if self.tools.still { return 1.; }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &self.party { return (p.owed / gem_core::tuning::DT).clamp(0., 1.); }
        (self.owed / gem_core::tuning::DT).clamp(0., 1.)
    }

    pub(crate) fn in_channel(&self) -> bool { self.plane.is_some() }

    pub(super) fn frame_channel(&mut self, dt: f32, hands: &Hands) -> bool {
        if !self.in_channel() { return false; }
        let dt = dt.clamp(0., 0.1);
        #[cfg(not(target_arch = "wasm32"))]
        if self.party.is_some() {
            self.step_party(dt, &Hands { input: Input::default(), look: (0., 0.), press: Press::default(), ..*hands });
            if !self.in_channel() { return false; }
            if self.world.as_ref().is_some_and(|w| !w.on_courtyard()) && !self.ui.channel.crossing {
                self.close_channel();
                return false;
            }
        }
        let plane = self.plane.as_mut().expect("there is a channel to draw");
        let departure = (plane.gone < DEPARTURE).then_some(plane.gone / DEPARTURE);
        plane.gone += dt;
        plane.scene.time += dt;
        let channel = &mut self.ui.channel;
        let panel = channel.plane.as_ref().and_then(|hud| hud.panel);
        let free = departure.is_none() && panel.is_none() && !channel.crossing;
        if free { plane.flies(dt, hands); }
        plane.hears(channel);
        let mut marks = if departure.is_none() { plane.marks(channel, self.ui.market.available) } else { vec![] };
        let (focus, choice) = if free && let Some(i) = plane.focus(&marks) {
            let mark = &mut marks[i];
            mark.selected = true;
            plane.aimed_at(channel, mark)
        } else { (String::new(), None) };
        let view = plane.view;
        let hud = channel.plane.get_or_insert_with(PlaneHud::default);
        hud.picture.departure = departure;
        hud.picture.marks = marks;
        hud.focus = focus;
        hud.ready = choice.is_some();
        let mut press = hands.press;
        if free && !press.back && !press.pause {
            let click = hands.device == gem_ui::Device::Keyboard && press.down_now && press.pointer.is_none();
            let pick = if hands.input.use_ || click { choice } else if press.map || press.inventory { Some(Choice::Panel(PlanePanel::Directory, None)) } else { None };
            if let Some(pick) = pick {
                match pick {
                    Choice::Party(action) => self.channel_action(action),
                    Choice::Panel(panel, public) => {
                        if let Some(public) = public { self.ui.channel.public = public; }
                        self.ui.plane_panel(Some(panel));
                        if matches!(panel, PlanePanel::Market) && self.ui.market.available {
                            self.asks.push(Ask::Market(gem_ui::market::MarketAction::Refresh));
                        }
                    }
                }
                press = Press { pointer: press.pointer, ..Press::default() };
            }
        }
        if !self.in_channel() { return false; }
        let ctx = Ctx { w: hands.ui.0, h: hands.ui.1, time: self.time, dt, device: hands.device, press, world: None, paused: false,
            view, records: &self.records, can_resume: false, version: env!("GEM_VERSION"), key_name: hands.key_name,
            to_screen: hands.to_ui, can_exit: false, panel: None, tools: false, speech: None };
        for a in self.ui.frame(&ctx, &mut self.settings, &mut self.out) {
            if let gem_ui::Action::Party(p) = a { self.channel_action(p); }
            else { self.act(a); }
        }
        self.in_channel()
    }

    fn channel_action(&mut self, action: Party) {
        #[cfg(target_arch = "wasm32")]
        if matches!(action, Party::ShutChannel) { self.close_channel(); return; }
        self.asks.push(Ask::Party(action));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::courtyard_ward::COURTYARD_SOCKET;
    use gem_ui::{Device, Rune};

    fn frame(game: &mut Game, input: Input, press: Press, look: (f32, f32)) {
        game.frame(1. / 60., &Hands { input, look, press, device: Device::Keyboard, ui: (640., 360.),
            to_ui: &|x, y, _| (x, y), key_name: &|_| String::new() });
    }

    #[test]
    fn the_delver_flies_and_chooses_a_rune_while_the_courtyard_waits() {
        let atlas = gem_art::Atlas::load();
        let mut game = Game::new(&atlas, crate::store::Store::Nowhere);
        game.hub = true;
        game.start(Delver::default(), Some(41));
        game.world.as_mut().unwrap().phase = gem_core::Phase::Play;
        frame(&mut game, Input::default(), Press::default(), (0., 0.));
        let home = game.world.as_mut().unwrap();
        home.lab_stand(COURTYARD_SOCKET.0, COURTYARD_SOCKET.1);
        game.view.yaw = 0.;
        let at_home = home.time;
        game.ui.channel.runes.push(Rune { lobby: 71, owner: 42, name: "Mira".into(), places: 2, above: true, knock: false });
        frame(&mut game, Input { use_: true, ..Default::default() }, Press::default(), (0., 0.));
        assert_eq!(game.out.plane.as_ref().and_then(|p| p.departure), Some(0.));
        assert_eq!(game.picture().0.unwrap().seed, 41);
        game.ui.channel.can_visit = true;
        for _ in 0..70 { frame(&mut game, Input::default(), Press::default(), (0., 0.)); }
        let plane = game.picture().0.unwrap();
        assert_eq!((plane.seed, plane.player.x, plane.player.y), (land::SEED, land::START.0, land::START.1));
        game.asks.clear();
        for _ in 0..115 { frame(&mut game, Input { mx: -1., ..Default::default() }, Press::default(), (0., 0.)); }
        for _ in 0..85 { frame(&mut game, Input { my: -1., ..Default::default() }, Press::default(), (0., 0.)); }
        assert_eq!(game.ui.channel.plane.as_ref().unwrap().focus, "Mira · Visit courtyard");
        frame(&mut game, Input::default(), Press { down_now: true, ..Default::default() }, (0., 0.));
        assert!(game.asks.contains(&Ask::Party(Party::Cross(71))));
        frame(&mut game, Input { jump: true, ..Default::default() }, Press::default(), (0., 0.25));
        assert!(game.picture().0.unwrap().player.z > 0. && game.picture().1.pitch > 0.);
        let home = game.world.as_ref().unwrap();
        assert_eq!((home.seed, home.player.x, home.player.y, home.time), (41, COURTYARD_SOCKET.0, COURTYARD_SOCKET.1, at_home));
        frame(&mut game, Input::default(), Press { back: true, ..Default::default() }, (0., 0.));
        assert_eq!(game.asks.iter().filter(|a| **a == Ask::Party(Party::ShutChannel)).count(), 1);
        game.close_channel();
        assert_eq!(game.picture().0.unwrap().seed, 41);
        assert!(!game.ui.channel.shown);
    }
}
