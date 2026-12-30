//! The worlds of this machine: go on with one, begin another, or be rid of one. The game keeps them; here they are a name and a line each.

use crate::draw::*;
use crate::menus::NIGHT;
use crate::nav::Id;
use crate::sheet::Nine;
use crate::ui::{Screen, Ui};
use crate::*;

const NEW: Id = 1000;

impl Ui {
    pub(crate) fn worlds_page(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        pen.rect(r(0., 0., ctx.w, ctx.h), NIGHT);
        let bh = self.thumb(ctx, 19.);
        let mut room = self.window(ctx, pen, 380., 300., "Worlds");
        let foot = room.foot(bh + 2.);
        let say = room.foot(26.);
        pen.para(room.top(24.), Al::Mid, "Each has its own run, village and locker. Deeds and records go with you.", DIM, On::Shade);
        let view = r(room.x, room.y, room.w - 6., room.h);
        let rh = self.thumb(ctx, 26.) + 3.;
        let worlds = self.worlds.clone();
        let full = worlds.len() as f32 * rh;
        let off = self.scrolled(ctx, view, full);
        let mut doomed = None;
        pen.clip = Some(view.moved(0., pen.dy));
        for (i, (name, note)) in worlds.iter().enumerate() {
            let at = r(view.x, view.y + i as f32 * rh - off, view.w, rh - 3.);
            let asked = self.sure && self.doomed == i;
            let hit = self.nav.item(i as Id * 2, r(at.x, at.y, at.w - 62., at.h), Some(view));
            let slot = r(at.x, at.y, at.w - 62., at.h);
            pen.nine(Nine::Slot, slot, WHITE);
            let mut b = slot.pad(8., 0.);
            let y = b.y + ((b.h - 20.) / 2.).floor();
            b = r(b.x, y, b.w, 20.);
            pen.line(b.top(10.), Al::Left, name, if hit.on { PALE } else { GOLD }, On::Shade);
            pen.line(b.top(10.), Al::Left, if note.is_empty() { "Nobody is down there." } else { note }, if hit.on { TEXT } else { DIM }, On::Shade);
            if hit.on { pen.nine(Nine::Focus, slot, WHITE); }
            if self.accept(hit, true) {
                acts.push(Action::World(WorldDo::Open(i)));
                if note.is_empty() { self.open(Screen::Choose); } else { acts.push(Action::Resume); }
            }
            if self.button(pen, i as Id * 2 + 1, r(at.right() - 58., at.y, 58., at.h), if asked { "Sure?" } else { "Delete" }, true) {
                // A nervous double press is not an answer.
                if !asked { (self.sure, self.doomed, self.t) = (true, i, 1.); } else if self.t > 1.6 { doomed = Some(i); }
            }
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);
        if self.sure && let Some((name, _)) = worlds.get(self.doomed) {
            pen.para(say, Al::Mid, &format!("Press again and {} is gone for good, with its run, its village and its locker.", name.replacen("The ", "the ", 1)), RED, On::Shade);
        }
        if let Some(i) = doomed { self.sure = false; acts.push(Action::World(WorldDo::Delete(i))); }
        if self.button(pen, NEW, r((foot.x + (foot.w - 140.) / 2.).round(), foot.y + 1., 140., bh), "New world", true) {
            acts.push(Action::World(WorldDo::New));
            self.open(Screen::Choose);
        }
        self.end_window(pen);
        if self.footer(ctx, pen, "Choose", "Back") && self.top() == Screen::Worlds { self.close(); }
    }
}
