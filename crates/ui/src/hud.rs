//! What is on screen during play. Kept to the edges: the middle belongs to the dungeon.

use crate::chart::{self, Style};
use crate::draw::*;
use crate::icons::Icon;
use crate::inspect;
use crate::sheet::Nine;
use crate::sights::bearing;
use crate::ui::{Screen, Ui};
use crate::*;
use gem_core::map::MobKind;
use gem_core::tuning::{self, ALARM_MAX};
use gem_core::{Charge, Ev, Event, Mode};
use gem_matter::breaks::Breaks;
use std::borrow::Cow;

/// Nearer than this a sound has no side.
const UNDERFOOT: f32 = 0.5;
struct Caption { ev: Ev, text: Cow<'static, str>, x: f32, y: f32, t: f32 }

#[derive(Clone, Copy, PartialEq, Eq)]
enum LiveMap { Corner, Overlay, Hidden }

pub struct Hud {
    map: LiveMap,
    captions: Vec<Caption>, pub clock: f32,
    /// Shown values easing after the real ones, and when a count last changed.
    pub met: bool, pub oil: f32, gems: i32, lives: i32, pub chase: f32,
    /// Seconds since each of these happened.
    pub gems_t: f32, pub lives_t: f32, pub grin: f32, pub hurt: f32, pub hit: f32, pub kill: f32,
    /// Where the last blow came from, and where whoever is hunting you was last.
    pub hurt_at: (f32, f32), pub hunter: (f32, f32), /// Whose blow that was, if whoever dealt it stands there.
    pub hurt_by: Option<u32>,
    /// How far down the lines at the top of the screen reach, for whatever comes under them.
    pub low: f32, /// How much of a fire is close by, 0..=1.
    pub warm: f32, /// Where the inspector starts, or the way into it.
    pub panel_y: f32, /// The wound last heard of, and how long ago.
    pub ail: Option<(gem_core::wounds::Ail, f32)>,
}

impl Default for Hud {
    fn default() -> Hud { Hud { map: LiveMap::Corner, captions: vec![], clock: 0., met: false, oil: 0., gems: 0, lives: 0, chase: 0., gems_t: 9., lives_t: 9., grin: 9., hurt: 9., hit: 9., kill: 9., hurt_at: (0., 0.), hunter: (0., 0.), hurt_by: None, low: 8., warm: 0., panel_y: 8., ail: None } }
}

/// What a sound says when captions are on, and how far off it still deserves a line.
fn caption(e: Ev) -> Option<(&'static str, f32)> {
    use Ev::*;
    Some(match e {
        WardenStep => ("heavy steps", 13.), WardenSpots => ("the Warden roars", 40.), WardenLoses => ("the Warden loses you", 40.), WardenSwing => ("iron swings", 8.), WardenReturns => ("something large stands up", 99.),
        SentrySees => ("a sentry hums at you", 14.), SentryAlarm => ("a sentry shrieks", 40.), BatsStir => ("wings shifting", 12.), BatsBurst => ("bats, all at once", 30.),
        ThiefCome => ("small feet, running", 30.), ThiefTakes => ("a gem, taken", 30.), ReaperComes => ("a scythe drags", 99.), HarrierCome => ("wingbeats overhead", 99.), HarrierDive => ("it dives", 20.),
        BoneRise => ("bones getting up", 14.), BoneSwing => ("a pick swings", 8.), Gather => ("something draws itself together", 8.), Hollow => ("a knock, and it is hollow", 8.), Seep => ("something running away behind stone", 6.), KeeperSwing => ("a halberd turns", 10.), KeeperRises => ("the Keeper stands", 20.), RatSqueak => ("a rat squeals", 10.), ToadCroak => ("a toad croaks", 10.),
        WispCalls => ("a voice, calling", 24.), Draft => ("a draft, whistling", 8.), Dart => ("a dart, loosed", 12.), SpikesArm => ("spikes grinding", 6.), FlagCrack => ("the floor cracks", 6.),
        BarHit => ("planks splintering", 40.), GrateDrop => ("a grate slams", 30.), GrateLift => ("a grate lifts", 14.), BombTick => ("a fuse, hissing", 14.), Boom => ("an explosion", 99.), DoorFall => ("a door falling in", 20.), WallFall | RoofFall => ("stone coming down", 24.), PillarGives => ("stone groaning overhead", 16.), Echo => ("a clatter, far off", 99.),
        SnareSprung => ("a wire snaps tight", 40.), BossStrike => ("the floor is struck", 99.), CrownLoses => ("a great plate, falling", 99.), CrownReels => ("something huge, dragging stone", 99.), HeatUp => ("the whole floor shifts", 99.), HuskRise => ("something wet stands up", 16.), Knit => ("a wound closing", 8.), Ignite => ("fire taking hold", 14.), Freeze => ("water, creaking", 8.), IceBreaks => ("ice breaking", 12.), Pull => ("the Warden, breathing in", 6.),
        Wound => ("your own breath, catching", 2.), Eased => ("your breath, easing", 2.),
        Holds => ("the roof, settling", 12.),
        PieceDown => ("something heavy coming down", 14.), ComesApart => ("something breaking", 14.),
        Sicken => ("somebody retching", 8.), Soothe => ("a wound closing", 8.), Cough => ("coughing", 10.), Flash => ("the air going off", 40.), Bubble => ("something bubbles, low down", 15.),
        Wake => ("iron straightening itself", 12.), Devour => ("something being swallowed", 8.),
        Tilt => ("everything leans", 14.),
        Remade => ("pieces, finding each other", 8.),
        Flinch => ("the walls flinch", 10.),
        Slack => ("something large lets out its breath", 16.),
        IceGives => ("ice, creaking underfoot", 8.),
        Thawed => ("ice letting go", 12.),
        Jet => ("steam, roaring up", 12.),
        Rumble => ("the rock groans", 16.),
        Breach => ("rock bursting", 24.),
        Groan => ("something creaks, giving way", 8.),
        Knock => ("a knock on iron", 99.),
        Answers => ("one knock, from far below", 99.),
        Tread => ("footsteps, after you", 9.),
        Swell => ("something stretching", 6.), Burst => ("a soft burst", 12.),
        Grind => ("stone, going over stone", 14.), Ratchet => ("clockwork, ticking", 12.), Slosh => ("something wet, dragging itself", 9.),
        GroundCracks => ("the ground, cracking", 9.), GroundGives => ("ground falling in", 24.), TrapBreaks => ("a trap, coming apart", 8.), TrapJams => ("a trap, straining", 8.), BarsGive => ("bars giving", 14.), PanMoves => ("a weight on stone", 9.),
        Cry => ("a small cry", 9.), Click => ("clicking, and then a silence", 12.), Clamp => ("a shell, shutting on stone", 7.), Thunder => ("thunder", 60.),
        HavenHolds => ("the noise of the floor, shut out", 9.), HavenWavers => ("a flame, guttering", 9.),
        Seethe => ("slag, spitting", 11.), Shiver => ("glass, singing under its breath", 12.), Rustle => ("dry stems, moving", 9.), Clatter => ("boards, knocking together", 9.),
        Quench => ("steam, hissing", 12.), Arc => ("a charge, crackling through the wet", 16.), Pour => ("something running out", 8.), Clang => ("iron, stopping a blow", 10.), Crunch => ("something breaking under iron", 10.), Skids => ("a point, sliding off iron", 10.), Blocked => ("a shield, taking a blow", 10.), Splits => ("boards, splitting", 12.), Snaps => ("a blade, snapping", 12.), Disarm => ("a weapon, spinning away", 10.), Crack => ("your lantern's glass, cracking", 3.),
        Looms => ("a blow drawn back", 8.),
        Parried => ("a weapon deflecting a blow", 8.),
        Outfit => ("ether threading into gear", 8.),
        BowDraws => ("a bow, drawn in the wall", 10.),
        Toll => ("a great bell", 99.),
        Hum => ("a crack in the wall, humming", 5.), IronHums => ("iron, humming in the open", 14.), Gulp => ("the wall, swallowing", 9.),
        Flood => ("a gate gives, and something is coming", 30.), Creak => ("wood, straining", 12.),
        _ => return None,
    })
}

impl Hud {
    #[cfg(test)]
    pub fn captioned(&self) -> Vec<&str> { self.captions.iter().map(|c| &*c.text).collect() }
    pub fn events(&mut self, w: &World, events: &[Event]) {
        for e in events {
            match e.kind {
                Ev::Hurt => (self.hurt, self.hurt_at, self.hurt_by) = (0., (e.x, e.y),
                    w.mobs.iter().find(|m| !m.gone && (m.x - e.x).hypot(m.y - e.y) < 0.2).map(|m| m.id)),
                Ev::Hit if e.impact_seat() == Some(w.seated()) && !e.shielded_impact() => self.hit = 0.,
                Ev::Kill if e.impact_seat() == Some(w.seated()) => self.kill = 0.,
                Ev::Wound => self.ail = gem_core::wounds::Ail::ALL.get(e.cells as usize).map(|a| (*a, 0.)),
                _ => {}
            }
            let Some((text, far)) = (e.kind == Ev::BowDraws && e.n > 3.5).then_some(if e.n > 5.5 { ("a blade, going by", 8.) } else if e.n > 4.5 { ("a small bell", 24.) } else { ("a chain, running over iron", 10.) }).or(caption(e.kind)).or((e.kind == Ev::Shift && e.n > 0.5).then_some(("something loose inside", 6.))) else { continue };
            if (e.x - w.player.x).hypot(e.y - w.player.y) > far { continue; }
            // Whoever minds its own business may walk about.
            if e.kind == Ev::Tread && !w.mobs.iter().any(|m| m.id as u64 == e.cells && m.mode == gem_core::Mode::Chase) { continue; }
            // Crumbs patter all the time.
            if e.kind == Ev::PieceDown && (e.cells as f32) < tuning::shards::LIGHT { continue; }
            let text = match e.kind {
                // Somebody at work, and no fight.
                Ev::Clang if w.mobs.iter().any(|m| m.kind == gem_core::map::MobKind::Smith && (m.x - e.x).hypot(m.y - e.y) < 1.5 && m.mode == gem_core::Mode::Kneel) => "a hammer on an anvil",
                Ev::BowDraws if e.bow_release().is_some_and(|(seat, _)| seat == w.seated()) => "your bowstring snaps forward",
                Ev::BowDraws if e.bow_release().is_some() => "a bowstring snaps forward",
                Ev::BowDraws if (e.x - w.player.x).hypot(e.y - w.player.y) < 0.1 && e.n != 2. => "the winch clicks",
                Ev::Toll if e.n < 0.5 => "a hum, low, in the stone",
                Ev::Gulp if e.n < 0.5 => "the wall, spitting something out",
                Ev::ComesApart => match gem_matter::Stuff::ALL.get(e.n as usize).map(|s| s.breaks()) { _ if e.n as usize == gem_matter::Stuff::Bone as usize => "bone breaking", Some(Breaks::Blocks) => "stone breaking", Some(Breaks::Splinters) => "wood breaking", Some(Breaks::Shatters) => "something shattering", _ => text },
                _ => text,
            };
            // The Warden's count is counted along.
            let text = if e.kind == Ev::Knock { Cow::Owned(format!("{text}: {}", e.n as u32)) } else { Cow::Borrowed(text) };
            // The same sound again only moves its line.
            if let Some(c) = self.captions.iter_mut().find(|c| c.ev == e.kind) { (c.text, c.x, c.y, c.t) = (text, e.x, e.y, c.t.min(0.3)); continue; }
            if self.captions.len() >= 4 { self.captions.remove(0); }
            self.captions.push(Caption { ev: e.kind, text, x: e.x, y: e.y, t: 0. });
        }
    }
}

/// A button on the pad, by its name on the glyph.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadButton { A, B, X, Y, Lb, Rb, Lt, Rt, Up, Right, Down, Left, Start, Back, LeftStick, RightClick, LeftClick, /// The right stick pressed, and kept down.
    RightHold, YHold, BackHold, LeftClickLt, LeftClickA, LeftClickB, LeftClickRb, LeftClickX }
/// The pad layout every prompt assumes; the shell reads its pad through this too, so the two cannot disagree.
/// Not binds: Start pauses, and L3 plus Y opens the map. In menus A accepts and B goes back.
pub fn pad_button(b: Bind) -> PadButton {
    use PadButton::*;
    match b {
        Bind::Up | Bind::Down | Bind::Left | Bind::Right => LeftStick, Bind::Use => X, Bind::Attack => Rt, Bind::Offhand => Lt, Bind::Kick => RightClick, Bind::Lamp => LeftClickA, Bind::Bar => LeftClickB, Bind::Mark => RightHold, Bind::Power => LeftClickRb, Bind::Guard => Rb,
        Bind::Sprint => Lb, Bind::DropKey => LeftClickLt, Bind::Inventory => Back, Bind::Slot1 => Up, Bind::Slot2 => Right, Bind::Slot3 => Down, Bind::Slot4 => Left, Bind::NextWeapon => Y, Bind::Heavy => YHold, Bind::Quick | Bind::ThrowItem => BackHold, Bind::Throw => LeftClickX, Bind::Jump => A, Bind::Low => B,
        Bind::LeftWeapon | Bind::BackWeapon | Bind::RightWeapon | Bind::Sheath => Back,
    }
}

/// A key with its name on it, 13 tall. Returns its width.
pub fn keycap(pen: &mut Pen, x: f32, y: f32, name: &str) -> f32 {
    let w = (pen.width(name) + 8.).max(13.);
    pen.nine(Nine::Key, r(x, y, w, 13.), WHITE);
    pen.text(x + ((w - pen.width(name)) / 2.).ceil(), y + 2., name, [34, 27, 38, 255], On::Bare);
    w
}
pub use crate::glyphs::{pad_glyph, pad_width};
/// Mouse buttons are drawn, not named: the shell calls them "Left mouse" and "Right mouse".
fn mouse(name: &str) -> Option<Icon> { match name { "Left mouse" => Some(Icon::MouseL), "Right mouse" => Some(Icon::MouseR), _ => None } }

/// What the two buttons of a mouse do in play: the left one is the right hand, and the right one guards. No setting changes it.
pub(crate) const MOUSE: [(Icon, Bind); 2] = [(Icon::MouseL, Bind::Attack), (Icon::MouseR, Bind::Guard)];
/// The button of the mouse that does this, for whoever plays with one.
fn clicks(d: Device, b: Bind) -> Option<Icon> { MOUSE.iter().find(|m| d == Device::Keyboard && m.1 == b).map(|m| m.0) }

/// The button for an action on whatever the player is holding. Returns its width; `draw` false only measures.
pub fn bind_glyph(pen: &mut Pen, ctx: &Ctx, s: &Settings, b: Bind, x: f32, y: f32, draw: bool) -> f32 {
    if b.keyboard_only() && ctx.device != Device::Keyboard { return 0.; }
    match ctx.device {
        Device::Touch => 0.,
        Device::Pad => { let p = pad_button(b); if draw { pad_glyph(pen, x, y + 1., p) } else { pad_width(p) } }
        Device::Keyboard => {
            let name = (ctx.key_name)(s.keys[b as usize]);
            if let Some(i) = mouse(&name) { if draw { pen.icon(i, x, y + 1.); } return 9.; }
            if draw { keycap(pen, x, y, &name) } else { (pen.width(&name) + 8.).max(13.) }
        }
    }
}

/// How much of a swing or a kick is still to recover, 1 to 0.
pub fn recovering(w: &World, kick: bool) -> f32 {
    let p = &w.player;
    let (left, full) = if kick { (p.kick_at - w.time, tuning::kick::WINDUP + tuning::kick::RECOVERY * p.wounds.soreness()) } else {
        let delay = if p.arms.heavy() || p.arms.quick || p.arms.hand_blow().is_some() { let (a, b) = p.swing_times(); a + b * p.wounds.slowness() } else { p.gear.bound.takes(p.weapon, &p.working_arm(), p.wounds.slowness()) };
        (p.ready_at - w.time, delay)
    };
    (left / full).clamp(0., 1.)
}
/// Where the corner map sits.
pub fn corner(ctx: &Ctx) -> R { let (w, h) = if ctx.w >= 600. { (98., 74.) } else { (82., 62.) }; r(ctx.w - w - 6., 6., w, h) }

pub fn mark(pen: &mut Pen, c: Charge, x: f32, y: f32) { match c { Charge::Blessed => pen.icon(Icon::Blessed, x, y), Charge::Cursed => pen.icon(Icon::Cursed, x, y), Charge::Plain => {} } }

pub fn bar(pen: &mut Pen, at: R, k: f32, c: Color) {
    pen.nine(Nine::Bar, at, WHITE);
    let b = at.inset(1.);
    let w = (b.w * k.clamp(0., 1.)).round();
    pen.rect(r(b.x, b.y, w, b.h), c);
    pen.rect(r(b.x, b.y, w, 1.), fade(WHITE, 0.35));
}

impl Ui {
    pub(crate) fn share_hint(&self, ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen) {
        let (words, reply) = if let Some(h) = w.share_waiting() {
            let from = if h.bag.is_some() { h.receiver } else { h.giver };
            let who = w.who(from).info().name;
            let name = w.short_name(h.item);
            (if h.bag.is_some() { format!("{who} asks for {name}") } else { format!("{who} offers {name}") }, true)
        } else if let Some(item) = w.hand_out(w.seated()) {
            (format!("Offering {}", w.short_name(item)), false)
        } else if self.throw_force == 0 && self.raised.is_some() && let Some(to) = w.share_target() {
            (format!("Release to offer to {}", w.who(to).info().name), false)
        } else { return };
        let width = (ctx.w - 24.).min(290.);
        let h = pen.height(&words, width - 18.);
        let top = if self.packing() { 45. } else { 77. };
        let at = r((ctx.w - width) / 2., top, width, h + if reply { 27. } else { 10. });
        pen.nine(Nine::Tag, at, WHITE);
        pen.para(r(at.x + 9., at.y + 5., width - 18., h), Al::Mid, &words, GOLD, On::Shade);
        if reply {
            let y = at.y + h + 8.;
            // A pad answers as in a menu, and not with the button that uses things.
            let pad = ctx.device == Device::Pad;
            let use_w = if pad { pad_glyph(pen, at.x + 13., y + 1., PadButton::A) } else { bind_glyph(pen, ctx, s, Bind::Use, at.x + 13., y, true) };
            pen.line(r(at.x + use_w + 18., y, 80., 12.), Al::Left, "Accept", TEXT, On::Shade);
            pen.line(r(at.x + width - 110., y, 97., 12.), Al::Right, if pad { "Decline" } else { "Esc  Decline" }, TEXT, On::Shade);
            if pad { let words = pen.width("Decline"); pad_glyph(pen, (at.x + width - 13. - words - 16.).round(), y + 1., PadButton::B); }
        }
    }

    pub(crate) fn draw_hud(&mut self, ctx: &Ctx, w: &World, s: &mut Settings, pen: &mut Pen, map: &mut MapImage, acts: &mut Vec<Action>) {
        if self.packing() { return self.ground_pack(ctx, w, s, pen, acts); }
        if self.pack_exit > 0. && !ctx.press.pause && !ctx.press.inventory {
            self.status(ctx, w, s, pen, ctx.device == Device::Touch);
            return;
        }
        self.satchel.incoming = ctx.press.belt_drag.filter(|&i| w.player.at(i).is_some());
        let inventory = ctx.press.inventory || self.satchel.incoming.is_some();
        if inventory || ctx.press.pause {
            self.direct = inventory.then_some(Screen::Satchel);
            acts.push(Action::Pause(true));
        } else if ctx.press.map {
            self.hud.map = match self.hud.map { LiveMap::Corner => LiveMap::Overlay, LiveMap::Overlay => LiveMap::Hidden, LiveMap::Hidden => LiveMap::Corner };
        }
        let touch = ctx.device == Device::Touch || s.touch_controls;
        let tall = ctx.w < 460.;
        let (p, dt) = (&w.player, ctx.dt);
        let h = &mut self.hud;
        h.clock += dt;
        // The arc goes with whoever struck, who does not stand still either.
        if let Some(m) = h.hurt_by.and_then(|id| w.mobs.iter().find(|m| m.id == id && !m.gone)) { h.hurt_at = (m.x, m.y); }
        for t in [&mut h.gems_t, &mut h.lives_t, &mut h.grin, &mut h.hurt, &mut h.hit, &mut h.kill] { *t += dt; }
        // The first look at a run is not a change: nothing jumps.
        if !std::mem::replace(&mut h.met, true) { (h.gems, h.lives, h.oil, h.gems_t, h.lives_t, h.grin) = (p.gems, p.lives, p.oil, 9., 9., 9.); }
        if p.gems != h.gems { if p.gems > h.gems { h.grin = 0.; } (h.gems, h.gems_t) = (p.gems, 0.); }
        if p.lives != h.lives { (h.lives, h.lives_t) = (p.lives, 0.); }
        h.oil += (p.oil - h.oil) * (1. - (-dt * 9.).exp());
        // Whoever is after you, nearest first.
        let far = |x: f32, y: f32| (x - p.x).hypot(y - p.y);
        let hunter = w.mobs.iter().filter(|m| !m.gone && match m.kind { MobKind::Warden => matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack), MobKind::Reaper => true, _ => false })
            .min_by(|a, b| far(a.x, a.y).total_cmp(&far(b.x, b.y))).map(|m| (m.x, m.y));
        h.chase += (hunter.is_some() as i32 as f32 - h.chase) * (1. - (-dt * 5.).exp());
        if let Some(at) = hunter { h.hunter = at; }

        self.marks.watch(w, &mut self.hints, dt);
        if s.marks { self.knowhow.watch(w, &ctx.records.learnt, dt); }
        // Keep the map behind all combat cues. The arrow sits above the point of aim.
        if self.hud.map == LiveMap::Overlay && !chart::dark(w) {
            let view = r(8., 26., ctx.w - 16., ctx.h - crate::strip(ctx.w) - 34.);
            let k = if ctx.h < 320. { 4 } else { 5 };
            self.chart.update(w, Style::Overlay, k, s.high_contrast, map);
            let k = k as f32;
            self.plot(ctx, w, pen, map, view, (ctx.w / 2. - p.x * k).round(), (ctx.h / 2. - 40. - p.y * k).round(), k);
        }
        self.hunted(ctx, w, s, pen);
        self.sights(ctx, w, s, pen);
        unaware(w, pen, (ctx.w / 2.).round(), (ctx.h / 2.).round());
        self.underfoot(ctx, w, pen);
        self.power.watch(w, dt);
        self.power_sight(ctx, w, pen);

        // ---------------------------------------- top left: what is in your blood
        let (x, mut y) = (8., 8.);
        for (icon, name, until, full, c) in [(Icon::Swift, "Swift", p.swift_until, tuning::SWIFT_S, GOLD), (Icon::Mire, "Mired", p.mire_until, tuning::MIRE_S, [150, 200, 110, 255]), (Icon::Gloom, "Gloom", p.gloom_until, tuning::GLOOM_S, VIOLET)] {
            let left = until - w.time;
            if left <= 0. { continue; }
            pen.rect(r(x - 4., y - 3., 76., 17.), fade(INK, 0.9));
            pen.icon(icon, x, y + 1.);
            pen.text(x + 12., y, name, c, On::World);
            pen.text(x + 44., y, &format!("{}s", left.ceil() as i32), TEXT, On::World);
            bar(pen, r(x + 12., y + 9., 50., 4.), left / full, c);
            y += 17.;
        }
        if ctx.panel.is_none() {
            let hint = if self.practice { format!("Practice. Pause to return.  {}", w.arms_hint()) } else if !p.unarmed() && p.arms.beat == 0 && w.outfitter() { if w.depth == 0 { "See Marek for an outfit".to_owned() } else { "Hold for outfits".to_owned() } } else { w.arms_hint() };
            // The compass and notices own the middle. Below the compass a long name wraps beside the notice.
            let side = if tall { 98. } else { ((ctx.w - 320.) * 0.5).max(corner(ctx).w + if touch { 40. } else { 12. }) - 15. };
            let made = p.visible_weapon_in(p.weapon_hand()).and_then(|weapon| p.loot.get(weapon));
            if let Some(m) = made {
                let name = m.name(p.weapon);
                let wide = (ctx.w * 0.5 - 82.).floor();
                let width = if y + pen.height(&name, wide) < 29. { wide } else { side };
                let h = pen.height(&name, width);
                if y + h < (ctx.h * 0.33).min(111.) {
                    pen.para(r(x, y, width, h), Al::Left, &name, if m.awake(p) { TEAL } else { GOLD }, On::Strip);
                    y += h + 3.;
                }
            }
            let width = if made.is_some() { side } else { (ctx.w * 0.42).floor() };
            let h = pen.height(&hint, width);
            if h > 0. && y + h < (ctx.h * 0.33).min(111.) {
                let key = if !p.unarmed() && w.outfitter() && w.depth == 0 && made.is_none() { bind_glyph(pen, ctx, s, Bind::Use, x, y - 2., true) } else { 0. };
                let gap = if key > 0. { key + 5. } else { 0. };
                pen.para(r(x + gap, y, width, h), Al::Left, &hint, PALE, On::Strip);
                y += h + 3.;
                if let Some(charge) = p.fist_charge() && !touch {
                    bar(pen, r(x + gap, y, 52., 5.), charge, GOLD);
                    y += 7.;
                }
            }
        }
        // The inspector stands under that, and what is said in the middle keeps clear of it.
        let aside = ctx.panel.as_ref().filter(|_| !tall).map_or(0., |p| inspect::wide(ctx, p, touch) + 12.);
        self.hud.panel_y = y;
        if let Some(q) = ctx.panel { inspect::draw(ctx, w, pen, q, y, touch); }

        // ---------------------------------------- top right: the map, the mood of the floor
        let map_at = corner(ctx);
        if self.hud.map == LiveMap::Corner || self.hud.map == LiveMap::Overlay && chart::dark(w) {
            self.corner_map(ctx, w, s, pen, map, map_at);
        } else if touch {
            pen.nine(Nine::Belt, map_at, WHITE);
            pen.line(map_at, Al::Mid, "Map", TEXT, On::Shade);
        }
        let mut y = map_at.bottom() + 5.;
        // Above ground there is no floor to rouse.
        if !w.floor.is_land() {
            let band = tuning::heat_band(w.heat);
            // What the floor makes of you is beside the point while something has you, unless it is as bad.
            let hunted = hunter.is_some() || w.mobs.iter().any(|m| !m.gone && m.fightable() && matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack));
            let mood = if hunted && band < 3 { String::new() } else { crate::satchel::heading(w.heat_name()) };
            let c = [DIM, TEXT, ORANGE, [250, 126, 84, 255], RED][band];
            let says = [(mood.as_str(), c), (w.warden_says, if hunter.is_some() { RED } else { DIM })].into_iter().filter(|l| !l.0.is_empty());
            // Dark enough behind them that they read over any room, a white one too.
            let wide = says.clone().map(|l| pen.width(l.0)).fold(42., f32::max);
            pen.rect(r(map_at.right() - wide - 4., y - 2., wide + 7., 12. + LINE * says.clone().count() as f32), fade(INK, 0.9));
            // Six flames for the alarm, filled from the left: how much noise it has heard, and how fast the Warden comes.
            let lit = (w.alarm.round() as i32).clamp(0, ALARM_MAX as i32);
            for i in 0..ALARM_MAX as i32 { pen.icon(if i < lit { Icon::HeatOn } else { Icon::HeatOff }, map_at.right() - 42. + i as f32 * 7., y); }
            y += 11.;
            for (line, c) in says { pen.line(r(ctx.w - 176., y, 170., 8.), Al::Right, line, c, On::World); y += LINE; }
            y += 3.;
        }

        // ---------------------------------------- top middle: which way, then whatever is trying to kill you by the clock
        self.share_hint(ctx, w, s, pen);
        if self.throw_force > 0 && let Some(slot) = self.raised {
            let item = w.player.at(self.ready.map_or(slot, |(selected, _)| selected));
            let words = item.map_or_else(|| "Selected slot empty".into(), |i| format!("Throw {}", w.short_name(i)));
            let width = (pen.width(&words) + 26.).max(98.);
            let at = r((ctx.w - width) / 2., ctx.h * 0.60, width, if item.is_some() { 26. } else { 18. });
            pen.nine(Nine::Tag, at, WHITE);
            pen.line(r(at.x, at.y, at.w, 15.), Al::Mid, &words, GOLD, On::Shade);
            if item.is_some() { bar(pen, r(at.x + 8., at.bottom() - 9., at.w - 16., 5.), self.throw_force as f32 / 3., ORANGE); }
        }
        if let Some((_, item)) = self.ready.filter(|_| self.throw_force == 0 && w.player.using.is_none()) {
            let name = w.short_name(item);
            let click = clicks(ctx.device, Bind::Attack);
            let glyph = if click.is_some() { 9. } else { bind_glyph(pen, ctx, s, Bind::Attack, 0., 0., false) };
            let width = (pen.width(&name) + pen.width("Use") + glyph + 42.).min(ctx.w - 24.);
            let y = if touch { ctx.h * 0.43 } else { ctx.h - crate::strip(ctx.w) - 30. };
            let at = r(((ctx.w - width) / 2.).round(), y.round(), width, 18.);
            pen.nine(Nine::Tag, at, WHITE);
            pen.line(r(at.x + 7., at.y, at.w - glyph - 42., at.h), Al::Left, &name, GOLD, On::Shade);
            let x = at.right() - glyph - 29.;
            if let Some(i) = click { pen.icon(i, x, at.y + 3.); } else { bind_glyph(pen, ctx, s, Bind::Attack, x, at.y + 2., true); }
            pen.line(r(at.right() - 24., at.y, 23., at.h), Al::Left, "Use", TEXT, On::Shade);
        }
        if let Some(work) = w.player.using {
            let item = w.short_name(work.item);
            let name = if work.spent() { item } else { format!("{} · {item}", work.verb()) };
            let width = (pen.width(&name) + 22.).clamp(112., ctx.w - 20.);
            let y = if touch { ctx.h * 0.43 } else { ctx.h - crate::strip(ctx.w) - 33. };
            let at = r(((ctx.w - width) / 2.).round(), y.round(), width, 23.);
            pen.nine(Nine::Tag, at, WHITE);
            pen.line(r(at.x + 5., at.y, at.w - 10., 17.), Al::Mid, &name, if work.spent() { TEAL } else { GOLD }, On::Shade);
            bar(pen, r(at.x + 9., at.bottom() - 6., at.w - 18., 3.), work.progress().min(1.), TEAL);
        }
        self.compass(ctx, w, pen, r((ctx.w / 2.).round() - 66., 6., 132., 13.));
        let bw = if tall { ctx.w - 16. } else { (ctx.w - 330.).clamp(130., 240.) };
        let mut top = r(((ctx.w - bw) / 2.).round(), if tall { 118. } else { 29. }, bw, 30.);
        if let Some(b) = &w.boss {
            pen.line(top.top(10.), Al::Mid, "The Crown Warden", PALE, On::Strip);
            bar(pen, top.top(8.), b.hp as f32 / b.max.max(1) as f32, [196, 44, 48, 255]);
            top.top(3.);
            if b.warning {
                pen.line(top.top(10.), Al::Mid, match b.crown.by { gem_core::minds::Move::Ram => "Step aside", _ if b.outer => "Get in close", _ => "Get back" }, ORANGE, On::Strip);
                bar(pen, top.top(4.).pad((bw / 4.).round(), 0.), b.progress, ORANGE);
            } else if w.mobs.iter().any(|m| m.kind == gem_core::map::MobKind::Crown && m.mode != gem_core::Mode::Dead && m.blind()) { pen.line(top.top(10.), Al::Mid, "It is feeling about for you", DIM, On::Strip); }
            top.top(4.);
        }
        if let Some(a) = &w.arena {
            let armed = w.time >= a.from;
            // What lasts for as long as its fire does has no end to show.
            let lasts = a.until == f32::MAX;
            pen.line(top.top(10.), Al::Mid, if armed { "Walk with the gap" } else if lasts { "Fire is coming out of it" } else { "It begins to turn" }, PALE, On::Strip);
            if !lasts { bar(pen, top.top(6.), if armed { (a.until - w.time) / (a.until - a.from).max(0.1) } else { 1. }, ORANGE); }
            top.top(4.);
        }
        if let Some(m) = &w.memory && m.room == p.room && !m.order.is_empty() {
            let line = if m.playing { "Watch the plates".to_string() } else { format!("Plate {} of {}", (m.expect + 1).min(m.order.len()), m.order.len()) };
            pen.line(top.top(13.), Al::Mid, &line, VIOLET, On::Strip);
        }
        // One voice at a time: what is happening now, then the newest line of narration, then what there is to learn. A
        // clock over the player's head has the place to itself, and a lesson waits for it.
        let age = w.time - w.notice_at;
        let quiet = w.notice.is_empty() || !(0. ..6.).contains(&age);
        self.hints.hold = w.boss.is_some() || w.arena.is_some() || w.memory.as_ref().is_some_and(|m| m.room == p.room && !m.order.is_empty());
        let (line, new) = self.hints.say(w, &ctx.records.learnt, ctx.records.runs, quiet, dt);
        let line = line.map(|(l, k)| (l.to_string(), k));
        // With fewer buttons it is Interact that bars a door.
        let button = self.hints.button.map(|b| if s.simple && b == Bind::Bar { Bind::Use } else { b });
        if let Some(id) = new { acts.push(Action::Told(id)); }
        // Up here, where no hand can cover it.
        let nw = if tall { ctx.w - 24. } else { (ctx.w - aside.max(map_at.w + if touch { 40. } else { 12. }) * 2.).min(320.) };
        let said = r(((ctx.w - nw) / 2.).round(), top.y, nw, 0.);
        if let Some((line, k)) = &line {
            let nh = pen.height(line, nw);
            pen.alpha = *k;
            pen.para(R { h: nh, ..said }, Al::Mid, line, crate::matter::ETHER, On::Strip);
            top.top(nh + 4.);
            // The button it speaks of, under it.
            if let Some(b) = button {
                let gw = bind_glyph(pen, ctx, s, b, 0., 0., false);
                if gw > 0. { bind_glyph(pen, ctx, s, b, ((ctx.w - gw) / 2.).round(), top.y, true); top.top(17.); }
            }
            pen.alpha = 1.;
        } else if !quiet {
            let nh = pen.height(&w.notice, nw);
            pen.alpha = ease(age / 0.25) * (1. - smooth((age - 5.2) / 0.8));
            pen.para(R { h: nh, ..said }, Al::Mid, &w.notice, TEXT, On::Strip);
            pen.alpha = 1.;
            top.top(nh + 4.);
        }
        self.hud.low = top.y;
        if s.captions { self.captions(ctx, w, pen, if tall { y.max(top.y) } else { y }, dt); }

        self.status(ctx, w, s, pen, touch);
        if s.subtitles && let Some(l) = &ctx.speech { subtitle(ctx, pen, l, touch); }
        if touch { self.touch_overlay(ctx, w, pen, s); }
        pen.layer();
        let bars = if s.simple { w.bars_ahead() } else { None };
        if let Some(q) = w.prompt.as_ref().or(bars.as_ref()) {
            // Where there is a choice, Use asks.
            let asks = w.bench_asks().filter(|b| b.jobs.iter().any(|j| j.can.is_ok() && j.work != gem_core::craft::Work::Snuff)).map(|_| gem_core::Prompt { text: "Choose what to do here".into(), ..q.clone() });
            // Never over a face: under the chin of whoever it is, as long as that is on the screen.
            let under = w.mobs.iter().find(|m| gem_core::folk::is(m.kind) && (m.x - q.x).hypot(m.y - q.y) < 0.3).map_or(19., |m| {
                let chin = w.floor.ground_at(m.x, m.y) + gem_matter::folk::chin(m.figure());
                ((ctx.to_screen)(m.x, m.y, chin).1 + 4. - ctx.h / 2.).clamp(19., ctx.h * 0.3)
            });
            // Over an open satchel one chooses with the eyes, so it is said at the lower edge, over the strip and what is spoken there.
            let low = w.satchel_asks().then(|| ctx.h - crate::strip(ctx.w) - ABOVE - ctx.speech.as_ref().filter(|_| s.subtitles).map_or(0., |l| spoken(ctx, pen, l, touch).2 + 4.));
            self.prompt(ctx, s, pen, asks.as_ref().unwrap_or(q), (aside, under, low), w.lift_progress());
        }
    }

    fn corner_map(&mut self, ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen, map: &mut MapImage, at: R) {
        self.chart.update(w, Style::Corner, 2, s.high_contrast, map);
        pen.nine(Nine::Belt, at, WHITE);
        if chart::dark(w) { pen.para(at.pad(6., (at.h - 20.) / 2.), Al::Mid, "The map has gone dark", VIOLET, On::Shade); return; }
        let view = at.inset(3.);
        self.plot(ctx, w, pen, map, view, (view.mid().0 - w.player.x * 2.).round(), (view.mid().1 - w.player.y * 2.).round(), 2.);
    }
    /// The map image with its signs and the player, its corner at (ox, oy), seen through `view`.
    pub(crate) fn plot(&self, ctx: &Ctx, w: &World, pen: &mut Pen, map: &MapImage, view: R, ox: f32, oy: f32, k: f32) {
        let clip = pen.clip.replace(view.moved(pen.dx, pen.dy));
        let (mw, mh) = (map.w as f32, map.h as f32);
        let overlay = self.base == Screen::Hud && self.hud.map == LiveMap::Overlay;
        let aim = r((ctx.w / 2.).round() - 13., (ctx.h / 2.).round() - 13., 26., 26.);
        let image = r(ox, oy, mw, mh);
        if overlay {
            // Leave a clear patch for the sights, even when a wall runs through them.
            for part in [r(0., 0., ctx.w, aim.y), r(0., aim.bottom(), ctx.w, ctx.h - aim.bottom()),
                r(0., aim.y, aim.x, aim.h), r(aim.right(), aim.y, ctx.w - aim.right(), aim.h)] {
                let b = image.and(part);
                pen.quad(b, [b.x - ox, b.y - oy, b.w, b.h], WHITE, Tex::Map);
            }
        } else { pen.quad(image, [0., 0., mw, mh], WHITE, Tex::Map); }
        self.map_signs(w, |g| {
            let (iw, ih) = pen.icon_size(g.icon);
            let (sx, sy) = ((ox + g.x * k - iw / 2.).round(), (oy + g.y * k - ih / 2.).round());
            if overlay && aim.inset(-6.).has((sx + iw / 2., sy + ih / 2.)) { return; }
            pen.icon_tint(g.icon, sx, sy, if g.faint { [150, 140, 150, 255] } else { WHITE });
            if g.n > 0 { pen.text(sx + iw + 2., sy, &g.n.to_string(), TEAL, On::World); }
        });
        arrow(pen, ox + w.player.x * k, oy + w.player.y * k, ctx.view.yaw);
        pen.clip = clip;
    }

    /// What Use would do, just under the crosshair, or standing on the line `low`. What is given for it, after a line's end, is dimmer.
    fn prompt(&self, ctx: &Ctx, s: &Settings, pen: &mut Pen, q: &gem_core::Prompt, (aside, under, low): (f32, f32, Option<f32>), lift: Option<f32>) {
        let gw = if q.ok { bind_glyph(pen, ctx, s, Bind::Use, 0., 0., false) } else { 7. };
        let lead = if gw > 0. { gw + 5. } else { 0. };
        let most = (ctx.w - 24f32.max(aside * 2.)).min(290.) - lead - 12.;
        let mut tw = 0f32;
        let (first, more) = q.text.split_once('\n').unwrap_or((&q.text, ""));
        let top = pen.wrap(first, most, |l| tw = tw.max(pen.width(l)));
        let n = top + if more.is_empty() { 0 } else { pen.wrap(more, most, |l| tw = tw.max(pen.width(l))) };
        let words_h = (n as f32 * LINE + 6.).max(17.);
        let bh = words_h + if lift.is_some() { 7. } else { 0. };
        let bw = tw + lead + 12.;
        let b = r(((ctx.w - bw) / 2.).round(), low.map_or(ctx.h / 2. + under, |y| y - bh).round(), bw, bh);
        // What is refused is said in a dim colour, and the tag alone lets too much through for that.
        pen.rect(b.inset(1.), fade(INK, 0.6));
        pen.nine(Nine::Tag, b, WHITE);
        let ty = b.y + ((words_h - n as f32 * LINE) / 2.).floor() + 1.;
        if q.ok { bind_glyph(pen, ctx, s, Bind::Use, b.x + 6., b.y + ((words_h - 13.) / 2.).floor(), true); } else { pen.icon(Icon::Cross, b.x + 6., b.y + (words_h / 2.).floor() - 3.); }
        pen.para(r(b.x + 6. + lead, ty, tw + 1., top as f32 * LINE), Al::Left, first, if q.ok { TEXT } else { DIM }, On::Shade);
        if !more.is_empty() { pen.para(r(b.x + 6. + lead, ty + top as f32 * LINE, tw + 1., (n - top) as f32 * LINE), Al::Left, more, DIM, On::Shade); }
        if let Some(lift) = lift { bar(pen, r(b.x + 6., b.bottom() - 8., bw - 12., 5.), lift, GOLD); }
    }

    /// Each with the side it came from. Only what is underfoot has none.
    fn captions(&mut self, ctx: &Ctx, w: &World, pen: &mut Pen, mut y: f32, dt: f32) {
        let under = w.trap_underfoot().map(|t| (t.x, t.y));
        for c in &mut self.hud.captions {
            c.t += dt;
            // What is said of a trap is said of the one you stand on, for as long as you do.
            let text = if under == Some((c.x, c.y)) { Cow::Owned(format!("{}, under your feet", c.text)) } else { Cow::Borrowed(&*c.text) };
            pen.alpha = ease(c.t / 0.15) * (1. - smooth((c.t - 2.) / 0.5));
            let far = (c.x - w.player.x).hypot(c.y - w.player.y);
            let tw = pen.width(&text);
            pen.nine(Nine::Tag, r(ctx.w - 6. - tw - 20., y, tw + 20., 13.), WHITE);
            // Up is ahead of you, down is behind.
            let icon = side(bearing(ctx, w, c.x, c.y), far);
            pen.icon_mid(icon, r(ctx.w - 18., y, 11., 13.), WHITE);
            pen.text(ctx.w - 6. - tw - 16., y + 3., &text, TEXT, On::Shade);
            pen.alpha = 1.;
            y += 14.;
        }
        self.hud.captions.retain(|c| c.t < 2.5);
    }
}

/// So high over the strip that it is clear of the face and of the crouch and what is set, which stand up from it.
const ABOVE: f32 = 26.;
/// What is said, how wide it may be and how high it is then.
fn spoken(ctx: &Ctx, pen: &Pen, l: &crate::Speech, touch: bool) -> (String, f32, f32) {
    let text = format!("{}: {}", l.who, l.text);
    let most = if touch { 210f32 } else { 300. }.min(ctx.w - 24.);
    let h = pen.height(&text, most);
    (text, most, h)
}
/// What somebody says, low in the middle, over the strip.
fn subtitle(ctx: &Ctx, pen: &mut Pen, l: &crate::Speech, touch: bool) {
    let (text, most, h) = spoken(ctx, pen, l, touch);
    pen.para(r(((ctx.w - most) / 2.).round(), ctx.h - crate::strip(ctx.w) - ABOVE - h, most, h), Al::Mid, &text, if l.near { PALE } else { TEXT }, On::Strip);
}

/// A diamond round the dot of the sight while the next blow would take somebody by surprise.
fn unaware(w: &World, pen: &mut Pen, cx: f32, cy: f32) {
    if w.sneak_sight() <= 0 { return; }
    for (grow, c) in [(1., INK), (0., GOLD)] {
        for i in 0..6 {
            let (a, b) = (i as f32, 5. - i as f32);
            for x in [cx + a, cx - 1. - a] { for y in [cy + b, cy - 1. - b] { pen.rect(r(x, y, 1., 1.).inset(-grow), c); } }
        }
    }
}
#[test]
fn the_sight_marks_a_blow_that_would_surprise() {
    use std::f32::consts::PI;
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_guard(9.5, 6., false);
    w.mobs[0].set(Mode::Idle);
    (w.player.x, w.player.y, w.player.px, w.player.py) = (10.48, 6., 10.48, 6.);
    w.player.weapons.push(gem_core::Weapon::Knife);
    let said = w.equip_in(gem_core::wield::Hand::Right, gem_core::Weapon::Knife);
    assert!(said.is_empty(), "{said}");
    let still = gem_core::Input { aim: Some(PI), pitch: 0.15, ..Default::default() };
    w.step(&gem_core::Input { low: true, ..still });
    for _ in 0..28 { w.step(&still); }
    let mut marked = |face: f32| {
        w.mobs[0].face = face;
        let mut out = vec![];
        unaware(&w, &mut Pen::new(&mut out, false), 240., 135.);
        !out.is_empty()
    };
    assert!(marked(PI), "its back is turned");
    assert!(!marked(0.), "it looks at them");
}

/// The arrow for something that lies that way, by `bearing`, and so far off.
fn side(a: f32, far: f32) -> Icon {
    if far < UNDERFOOT { Icon::Dot } else if a.sin().abs() > a.cos().abs() { if a.sin() > 0. { Icon::ArrowR } else { Icon::ArrowL } } else if a.cos() > 0. { Icon::ArrowU } else { Icon::ArrowD }
}
#[test]
fn what_strikes_from_behind_has_an_arrow() {
    use std::f32::consts::PI;
    assert!(side(PI, 1.1) == Icon::ArrowD && side(-PI / 2., 0.8) == Icon::ArrowL && side(0., 9.) == Icon::ArrowU);
    assert!(side(PI, 0.1) == Icon::Dot, "what is underfoot has no side");
}

#[test]
fn a_ready_supply_shows_the_mouse_on_a_desk_and_the_trigger_on_a_pad() {
    assert_eq!(clicks(Device::Keyboard, Bind::Attack), Some(Icon::MouseL));
    assert_eq!((clicks(Device::Pad, Bind::Attack), pad_button(Bind::Attack)), (None, PadButton::Rt));
    assert_eq!(clicks(Device::Touch, Bind::Attack), None);
    assert_eq!(clicks(Device::Keyboard, Bind::Kick), None, "a key is still shown for what the mouse does not do");
}

#[test]
fn the_sight_only_confirms_your_own_body_hit_or_kill() {
    let w = World::lab(5);
    let tells = |kind, cells| {
        let mut h = Hud::default();
        h.events(&w, &[Event { kind, cells, ..Default::default() }]);
        (h.hit == 0., h.kill == 0.)
    };
    assert_eq!(tells(Ev::Hit, 1 << 32), (true, false));
    assert_eq!(tells(Ev::Hit, (1 << 32) | (1 << 25)), (false, false));
    assert_eq!(tells(Ev::Hit, 2 << 32), (false, false));
    assert_eq!(tells(Ev::Kill, 1 << 32), (false, true));
    assert_eq!(tells(Ev::Kill, 2 << 32), (false, false));
}

/// An arrowhead of whole pixels pointing along `face`, edged in ink.
fn arrow(pen: &mut Pen, x: f32, y: f32, face: f32) {
    let (c, s) = (face.cos(), face.sin());
    // A long nose and a split tail. Draw the outline first so it stands out over signs too.
    for (grow, col) in [(1f32, INK), (0., [88, 255, 230, 255])] {
        for j in -10..=10i32 { for i in -10..=10i32 {
            let along = i as f32 * c + j as f32 * s;
            let across = (j as f32 * c - i as f32 * s).abs();
            if along >= -4. - grow && along + across * 2.5 <= 8. + grow * 2.7 && along + across >= -0.5 - grow * 1.5 {
                pen.rect(r(x.floor() + i as f32, y.floor() + j as f32, 1., 1.), col);
            }
        } }
    }
}
