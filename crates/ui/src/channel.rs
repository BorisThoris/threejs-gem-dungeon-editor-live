//! The signs the courtyard socket can hear and the passage to a friend's yard.

use crate::draw::*;
use crate::{Action, Ctx, Party, Ui};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Channel {
    pub shown: bool,
    pub can_host: bool,
    pub can_visit: bool,
    pub open: bool,
    pub opening: bool,
    pub crossing: bool,
    pub near: bool,
    pub can_dismiss: bool,
    pub can_choose_access: bool,
    pub invite_only: bool,
    pub list: bool,
    pub watch: Vec<u64>,
    pub runes: Vec<Rune>,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rune {
    pub lobby: u64,
    pub owner: u64,
    pub name: String,
    pub places: u32,
    pub above: bool,
}

impl Ui {
    pub fn show_channel(&mut self) {
        if !self.channel.shown { self.channel.shown = true; self.arrive(); }
    }

    pub fn shut_channel(&mut self) {
        if self.channel.shown { self.channel.shown = false; self.arrive(); }
    }

    pub(crate) fn channel_hint(&self, ctx: &Ctx, pen: &mut Pen) {
        if !self.channel.near || !(self.channel.can_visit || self.channel.can_host) { return; }
        let text = if self.channel.open { "Ether socket · Open" } else { "Ether socket · Closed" };
        pen.line(r(0., ctx.h * 0.62, ctx.w, 12.), Al::Mid, text, PALE, On::World);
    }

    pub(crate) fn channel_page(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let c = self.channel.clone();
        let full = r(0., 0., ctx.w.ceil(), ctx.h.ceil());
        undercroft(pen, full, if self.calm { 0. } else { self.t });
        let title = r(0., ctx.h * 0.09, ctx.w, 18.);
        pen.title(title, Al::Mid, "Ether Channel", PALE);
        if c.crossing {
            let x = (ctx.w / 2.).round();
            let y = (ctx.h * 0.40).round();
            for i in 0..11 {
                let t = if self.calm { 0.7 } else { (self.t * 2.4 - i as f32 * 0.13).cos() * 0.25 + 0.55 };
                pen.rect(r(x - 35. + i as f32 * 7., y + (i % 3) as f32, 3., 2.), fade(GOLD, t));
            }
            pen.line(r(0., y + 20., ctx.w, 14.), Al::Mid, "Crossing to their courtyard…", TEXT, On::Shade);
        } else {
            // The same actions are at hand in the list and among the signs.
            let view = if c.list { "Runes" } else { "List" };
            let view_at = r(ctx.w - 74., ctx.h * 0.105, 56., self.thumb(ctx, 15.));
            if self.button(pen, 11, view_at, view, true) { self.channel.list = !c.list; }
            let span = ctx.w.min(396.) - 24.;
            let cell = ((span - 12.) / 2.).floor();
            let left = (ctx.w - span) / 2.;
            let top = ctx.h * 0.20;
            let bh = self.thumb(ctx, 19.);
            for (i, rune) in c.runes.iter().take(6).enumerate() {
                let x = if c.list { left } else { left + (i % 2) as f32 * (cell + 12.) };
                let y = top + if c.list { i as f32 * (bh + 2.) } else { (i / 2) as f32 * (bh + 15.) };
                let width = if c.list { span } else { cell };
                let state = if c.watch.contains(&rune.owner) { "Watching" } else if !rune.above { "Notify on return" } else if rune.places == 0 { "Courtyard full" } else { "Visit courtyard" };
                let suffix = if c.list { format!("  ·  {state}") } else { String::new() };
                let mut name = rune.name.clone();
                while pen.width(&name) + pen.width(&suffix) > width - 34. { if name.pop().is_none() { break; } }
                name.push_str(&suffix);
                let rect = r(x, y, width, bh);
                if self.button(pen, i as _, rect, &name, c.can_visit && (!rune.above || rune.places > 0)) {
                    acts.push(Action::Party(if rune.above { Party::Cross(rune.lobby) } else { Party::TellWhenBack(rune.owner) }));
                }
                seal(pen, x + 8., y + bh * 0.5, rune.owner, rune.above && rune.places > 0);
                if !c.list { pen.line(r(x, y + bh, width, 12.), Al::Mid, state, TEXT, On::Shade); }
            }
            if c.runes.is_empty() {
                pen.line(r(0., top + 8., ctx.w, 13.), Al::Mid, "No friends' courtyards are open.", TEXT, On::Shade);
            }
            let y = ctx.h * 0.73;
            if c.can_host || c.opening {
                let say = if c.open { "Remove crystal" } else if c.opening { "Seating crystal…" } else { "Seat crystal" };
                if self.button(pen, 7, r(left, y, cell, bh), say, !c.opening) { acts.push(Action::Party(Party::Socket)); }
                if self.button(pen, 8, r(left + cell + 12., y, cell, bh), "Invite a friend", c.open) { acts.push(Action::Party(Party::Invite)); }
                let access = if c.invite_only { "Access · Invite only" } else { "Access · Friends" };
                if c.can_choose_access && self.button(pen, 10, r(left, y + bh + 3., cell, bh), access, true) { acts.push(Action::Party(Party::CourtyardAccess)); }
                if c.can_dismiss && self.button(pen, 9, r(left + cell + 12., y + bh + 3., cell, bh), "Send guests home", true) { acts.push(Action::Party(Party::SendVisitorsHome)); }
            }
        }
        if !c.note.is_empty() {
            pen.para(r(18., ctx.h * 0.84, ctx.w - 36., 26.), Al::Mid, &c.note, PALE, On::Shade);
        }
        if self.footer(ctx, pen, "Choose", if c.crossing { "Cancel" } else { "Back" }) {
            acts.push(Action::Party(Party::ShutChannel));
        }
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
        let edge = (0.25 - 0.20 * q.sqrt()) * full.w;
        let stone = if i % 4 == 0 { [14, 25, 32, 255] } else { [17, 26, 34, 255] };
        let h = shore / 28. + 1.;
        pen.rect(r(0., y, edge, h), stone);
        pen.rect(r(full.w - edge, y, edge, h), stone);
        pen.rect(r(edge - 2., y, 2., h), [34, 52, 50, 255]);
        pen.rect(r(full.w - edge, y, 2., h), [34, 52, 50, 255]);
    }
    for i in 0..16 {
        let at = i as f32 / 16.;
        let y = shore + (full.h - shore) * at * at;
        let width = full.w * (0.12 + at * 0.88);
        let x = (full.w - width) / 2.;
        pen.rect(r(x, y, width, 1.), [28, 54, 60, 255]);
        let glow = (age * 0.7 + i as f32).sin() * 0.15 + 0.25;
        pen.rect(r(x + width * 0.31, y, width * 0.38, 1.), fade(TEAL, glow * (1. - at)));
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
