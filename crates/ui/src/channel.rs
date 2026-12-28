//! The signs the courtyard socket can hear and the passage to a friend's yard.

use crate::draw::*;
use crate::{Action, Bind, Ctx, Device, Party, Settings, Ui};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CourtyardAccess { Invite, #[default] Friends, Knock }

impl CourtyardAccess {
    pub fn next(self) -> Self { match self { Self::Invite => Self::Friends, Self::Friends => Self::Knock, Self::Knock => Self::Invite } }
    fn label(self) -> &'static str { match self { Self::Invite => "Access · Invite only", Self::Friends => "Access · Friends", Self::Knock => "Access · Knock first" } }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Knock { pub id: u64, pub name: String }

/// Drawn in the Ether by the renderer. Departure progress belongs to the courtyard that is being left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanePicture {
    pub departure: Option<f32>,
    pub marks: Vec<PlaneMark>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneMark {
    pub x: f32, pub y: f32, pub kind: PlaneKind,
    pub lit: bool, pub selected: bool, pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneKind { Home, Friends, Public, Keeper, Market, Rune }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanePanel { Directory, Keeper, Market }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaneHud {
    pub picture: PlanePicture,
    pub focus: String,
    pub ready: bool,
    pub panel: Option<PlanePanel>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Channel {
    pub plane: Option<PlaneHud>,
    pub shown: bool,
    pub can_host: bool,
    pub can_visit: bool,
    pub open: bool,
    pub opening: bool,
    pub crossing: bool,
    pub near: bool,
    pub can_dismiss: bool,
    pub can_choose_access: bool,
    pub access: CourtyardAccess,
    pub public: bool,
    pub waiting: bool,
    pub knocks: Vec<Knock>,
    pub list: bool,
    pub watch: Vec<u64>,
    pub runes: Vec<Rune>,
    pub note: String,
    pub memento: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rune {
    pub lobby: u64,
    pub owner: u64,
    pub name: String,
    pub places: u32,
    pub above: bool,
    pub knock: bool,
}

impl Ui {
    pub fn show_channel(&mut self) {
        if !self.channel.shown { self.channel.shown = true; self.arrive(); }
    }

    pub fn shut_channel(&mut self) {
        if self.channel.shown { self.channel.shown = false; self.arrive(); }
    }

    /// Opens a panel over the Ether without dropping the player's place in it.
    pub fn plane_panel(&mut self, panel: Option<PlanePanel>) {
        if let Some(plane) = &mut self.channel.plane && plane.panel != panel {
            plane.panel = panel;
            self.arrive();
        }
    }

    pub(crate) fn plane_page(&mut self, ctx: &Ctx, settings: &Settings, pen: &mut Pen, acts: &mut Vec<Action>) {
        let c = &self.channel;
        let plane = c.plane.as_ref().expect("Ether view has a plane");
        let crossing = c.crossing || plane.picture.departure.is_some();
        if !crossing {
            match plane.panel {
                Some(PlanePanel::Directory) => return self.channel_page(ctx, pen, acts),
                Some(PlanePanel::Keeper) => return self.keeper_panel(ctx, pen, acts),
                Some(PlanePanel::Market) => return self.market_page(ctx, pen, acts),
                None => {}
            }
        }
        let hint = if plane.picture.departure.is_some() { "Entering the Ether…" }
            else if c.waiting && c.crossing { "Waiting for the keeper to answer…" }
            else if c.crossing { "Crossing to their courtyard…" }
            else { &plane.focus };
        if !crossing {
            let (x, y) = ((ctx.w * 0.5).round(), (ctx.h * 0.5).round());
            let colour = if plane.ready { PALE } else { fade(TEAL, 0.54) };
            pen.rect(r(x - 1., y - 1., 2., 2.), colour);
        }
        if !hint.is_empty() {
            let y = ctx.h * 0.61;
            let wide = (ctx.w - 24.).min(344.);
            let label = r((ctx.w - wide) * 0.5, y, wide, 24.);
            pen.para(label, Al::Mid, hint, PALE, On::World);
            if !crossing && plane.ready && ctx.device != Device::Touch {
                let w = crate::hud::bind_glyph(pen, ctx, settings, Bind::Use, 0., 0., false);
                crate::hud::bind_glyph(pen, ctx, settings, Bind::Use, (ctx.w - w) * 0.5, y + 25., true);
            }
        }
        let note = if !c.note.is_empty() { &c.note } else if !c.memento.is_empty() { &c.memento }
            else if !crossing && plane.focus.is_empty() { "Look up or down as you move to change height." }
            else { "" };
        if !note.is_empty() {
            pen.para(r(ctx.w * 0.14, ctx.h * 0.77, ctx.w * 0.72, 26.), Al::Mid, note, TEXT, On::World);
        }
        if !crossing && ctx.device == Device::Touch {
            let ready = plane.ready;
            self.plane_touch(ctx, pen, ready);
        }
        let leave = if !crossing && ctx.device == Device::Touch { ctx.press.back }
            else { self.footer(ctx, pen, "", if crossing { "Cancel crossing" } else { "Leave Ether" }) };
        if leave || ctx.press.pause { acts.push(Action::Party(Party::ShutChannel)); }
    }

    pub(crate) fn channel_hint(&self, ctx: &Ctx, pen: &mut Pen) {
        if !self.channel.near { return; }
        let text = if self.channel.open { "Ether socket · Open" } else { "Ether socket · Enter the Channel" };
        pen.line(r(0., ctx.h * 0.62, ctx.w, 12.), Al::Mid, text, PALE, On::World);
    }

    pub(crate) fn channel_page(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let c = self.channel.clone();
        let full = r(0., 0., ctx.w.ceil(), ctx.h.ceil());
        let in_plane = c.plane.is_some();
        if in_plane { self.scrim(ctx, pen, 0.65); }
        else { undercroft(pen, full, if self.calm { 0. } else { self.t }); }
        let title = r(0., ctx.h * 0.09, ctx.w, 18.);
        pen.title(title, Al::Mid, if in_plane { "Courtyard Directory" } else { "Ether Channel" }, PALE);
        if c.crossing {
            let x = (ctx.w / 2.).round();
            let y = (ctx.h * 0.40).round();
            for i in 0..11 {
                let t = if self.calm { 0.7 } else { (self.t * 2.4 - i as f32 * 0.13).cos() * 0.25 + 0.55 };
                pen.rect(r(x - 35. + i as f32 * 7., y + (i % 3) as f32, 3., 2.), fade(GOLD, t));
            }
            let text = if c.waiting { "Waiting for the keeper to answer…" } else { "Crossing to their courtyard…" };
            pen.line(r(0., y + 20., ctx.w, 14.), Al::Mid, text, TEXT, On::Shade);
        } else {
            // The same actions are at hand in the list and among the signs.
            let view = if c.list { "Runes" } else { "List" };
            let view_at = r(ctx.w - 74., ctx.h * 0.105, 56., self.thumb(ctx, 15.));
            if self.button(pen, 11, view_at, view, true) { self.channel.list = !c.list; }
            let other = if c.public { "Friends" } else { "Open calls" };
            if self.button(pen, 12, r(18., view_at.y, 74., view_at.h), other, true) { self.channel.public = !c.public; }
            let span = ctx.w.min(396.) - 24.;
            let cell = ((span - 12.) / 2.).floor();
            let left = (ctx.w - span) / 2.;
            let top = ctx.h * if in_plane && c.list { 0.17 } else { 0.20 };
            let (rows, height) = if in_plane { (6, 0.72) } else if c.knocks.is_empty() { (6, 0.48) } else { (4, 0.31) };
            let limit = if c.list { (ctx.h * height / rows as f32).floor() - 2. } else { 34. };
            let bh = self.thumb(ctx, 19.).min(limit);
            let signs: Vec<_> = c.runes.iter().filter(|r| r.knock == c.public).take(rows).collect();
            for (i, rune) in signs.iter().enumerate() {
                let x = if c.list { left } else { left + (i % 2) as f32 * (cell + 12.) };
                let y = top + if c.list { i as f32 * (bh + 2.) } else { (i / 2) as f32 * (bh + 15.) };
                let width = if c.list { span } else { cell };
                let state = if c.watch.contains(&rune.owner) { "Watching" } else if !rune.above { "Notify on return" } else if rune.places == 0 { "Courtyard full" } else if rune.knock { "Knock" } else { "Visit courtyard" };
                let suffix = if c.list { format!("  ·  {state}") } else { String::new() };
                let mut name = rune.name.clone();
                while pen.width(&name) + pen.width(&suffix) > width - if c.list { 34. } else { 46. } { if name.pop().is_none() { break; } }
                name.push_str(&suffix);
                let rect = r(x, y, width, bh);
                let live = c.can_visit && (!rune.above || rune.places > 0);
                let chosen = if c.list { self.button(pen, i as _, rect, &name, live) } else { self.rune(pen, i, rect, rune, &name, live) };
                if chosen {
                    acts.push(Action::Party(if rune.above { Party::Cross(rune.lobby) } else { Party::TellWhenBack(rune.owner) }));
                }
                if c.list { seal(pen, x + 8., y + bh * 0.5, rune.owner, rune.above && rune.places > 0); }
                if !c.list { pen.line(r(x, y + bh, width, 12.), Al::Mid, state, TEXT, On::Shade); }
            }
            if signs.is_empty() {
                let text = if c.public { "Nobody is taking knocks right now." } else { "No friends' courtyards are open." };
                pen.line(r(0., top + 8., ctx.w, 13.), Al::Mid, text, TEXT, On::Shade);
            }
            if !in_plane {
                let knock = r(left, ctx.h * 0.56, span, bh);
                self.keeper_knock(pen, acts, &c, knock);
                self.keeper_choices(pen, acts, &c, r(left, ctx.h * 0.73, span, bh));
            }
        }
        let note = if c.note.is_empty() && c.can_visit { &c.memento } else { &c.note };
        if !note.is_empty() && !(in_plane && c.list) {
            pen.para(r(18., ctx.h * 0.87, ctx.w - 36., 26.), Al::Mid, note, PALE, On::Shade);
        }
        if self.footer(ctx, pen, "Choose", if c.crossing { "Cancel" } else { "Back" }) || in_plane && ctx.press.pause {
            if in_plane { self.plane_panel(None); }
            else { acts.push(Action::Party(Party::ShutChannel)); }
        }
    }

    fn keeper_panel(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        self.scrim(ctx, pen, 0.62);
        let c = self.channel.clone();
        let mut room = self.window(ctx, pen, 372., 190., "Courtyard Keeper");
        let bh = self.thumb(ctx, 19.);
        let tools = room.top(bh * 2. + 10.);
        if c.can_host || c.opening {
            self.keeper_choices(pen, acts, &c, r(tools.x, tools.y, tools.w, bh));
        } else {
            pen.para(tools, Al::Mid, "The keeper tends the crystal from their courtyard.", TEXT, On::Shade);
        }
        self.keeper_knock(pen, acts, &c, r(room.x, room.y, room.w, bh));
        self.end_window(pen);
        if self.footer(ctx, pen, "Choose", "Back") || ctx.press.pause { self.plane_panel(None); }
    }

    fn keeper_knock(&mut self, pen: &mut Pen, acts: &mut Vec<Action>, c: &Channel, at: R) {
        let Some(k) = c.knocks.first() else { return };
        let suffix = " is knocking";
        let mut name = k.name.clone();
        while pen.width(&name) + pen.width(suffix) > at.w - 8. && name.pop().is_some() {}
        name.push_str(suffix);
        pen.line(r(at.x, at.y, at.w, 14.), Al::Mid, &name, PALE, On::Shade);
        let (yes, no) = crate::barter::columns(at.moved(0., 16.));
        if self.button(pen, 13, yes, "Let them in", true) { acts.push(Action::Party(Party::AnswerKnock(k.id, true))); }
        if self.button(pen, 14, no, "Decline", true) { acts.push(Action::Party(Party::AnswerKnock(k.id, false))); }
    }

    fn keeper_choices(&mut self, pen: &mut Pen, acts: &mut Vec<Action>, c: &Channel, at: R) {
        if !(c.can_host || c.opening) { return; }
        let (left, right) = crate::barter::columns(at);
        let say = if c.open { "Remove crystal" } else if c.opening { "Seating crystal…" } else { "Seat crystal" };
        if self.button(pen, 7, left, say, !c.opening) { acts.push(Action::Party(Party::Socket)); }
        if self.button(pen, 8, right, "Invite a friend", c.open) { acts.push(Action::Party(Party::Invite)); }
        let dy = at.h + 3.;
        if c.can_choose_access && self.button(pen, 10, left.moved(0., dy), c.access.label(), true) { acts.push(Action::Party(Party::CourtyardAccess)); }
        if c.can_dismiss && self.button(pen, 9, right.moved(0., dy), "Send guests home", true) { acts.push(Action::Party(Party::SendVisitorsHome)); }
    }

    fn rune(&mut self, pen: &mut Pen, slot: usize, at: R, rune: &Rune, name: &str, live: bool) -> bool {
        let hit = self.nav.item(slot as _, at, pen.clip);
        let x = at.x + 14.;
        let y = at.y + at.h * 0.5;
        let light = rune.above && rune.places > 0;
        if hit.on {
            pen.rect(at, fade(if light { GOLD } else { TEAL }, 0.14));
            pen.rect(r(at.x, at.bottom() - 1., at.w, 1.), if light { GOLD } else { TEAL });
        }
        let bob = if self.calm { 0. } else { (self.t * 1.8 + slot as f32 * 0.9).sin() };
        let colour = if light { GOLD } else { DIM };
        for i in -5_i32..=5 {
            let width = (6 - i.abs()) as f32;
            pen.rect(r(x - width, y + i as f32 + bob - 1., 2. * width, 2.), fade(colour, if hit.on { 0.44 } else { 0.24 }));
        }
        seal(pen, x - 2., y + bob - 1., rune.owner, light);
        pen.line(at.pad(23., 0.), Al::Mid, name, if hit.on { PALE } else { TEXT }, On::Shade);
        self.accept(hit, live)
    }

}

fn undercroft(pen: &mut Pen, full: R, age: f32) {
    pen.rect(full, [10, 15, 25, 255]);
    let shore = (full.h * 0.52).round();
    pen.rect(r(0., shore, full.w, full.h - shore), [13, 30, 40, 255]);
    // The stone rises in steps round an open arch, with water visible through it.
    for i in 0..28 {
        let q = i as f32 / 28.;
        let y = shore * q;
        let edge = ((0.25 - 0.20 * q.sqrt()) * full.w).round();
        let stone = if i % 4 == 0 { [14, 25, 32, 255] } else { [17, 26, 34, 255] };
        let h = (shore / 28.).ceil() + 1.;
        pen.rect(r(0., y, edge, h), stone);
        pen.rect(r(full.w - edge, y, edge, h), stone);
        pen.rect(r(edge - 2., y, 2., h), [34, 52, 50, 255]);
        pen.rect(r(full.w - edge, y, 2., h), [34, 52, 50, 255]);
    }
    for i in 0..16 {
        let at = i as f32 / 16.;
        let y = shore + (full.h - shore) * at * at;
        let width = (full.w * (0.12 + at * 0.88)).round();
        let x = (full.w - width) / 2.;
        pen.rect(r(x, y, width, 1.), [28, 54, 60, 255]);
        let glow = (age * 0.7 + i as f32).sin() * 0.15 + 0.25;
        pen.rect(r(x + width * 0.31, y, (width * 0.38).round(), 1.), fade(TEAL, glow * (1. - at)));
    }
}

fn seal(pen: &mut Pen, x: f32, y: f32, mark: u64, lit: bool) {
    let c = if lit { GOLD } else { DIM };
    for row in 0..5 {
        let side = (2_i32 - row).abs();
        pen.rect(r(x + side as f32, y + row as f32 - 2., (5 - 2 * side) as f32, 1.), c);
    }
    pen.rect(r(x + 2., y - 1., 1., 2.), [36, 27, 24, 255]);
    if mark & 1 == 0 { pen.rect(r(x + 1., y, 1., 1.), [36, 27, 24, 255]); }
}
