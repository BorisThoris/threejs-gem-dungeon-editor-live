use crate::draw::*;
use crate::{Action, Ctx, Ui};
use crate::sheet::Nine;

impl Ui {
    pub(crate) fn locker(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        self.scrim(ctx, pen, 0.64);
        let mut room = self.window(ctx, pen, 448., 306., "Keeper’s locker");
        let line = room.top(16.);
        pen.line(line, Al::Mid, "Sealed for you by the courtyard keeper", GOLD, On::Shade);
        let height = self.thumb(ctx, 22.);
        let tabs = room.top(height + 4.);
        let left = r(tabs.x, tabs.y, tabs.w * 0.5 - 2., height);
        let right = left.moved(left.w + 4., 0.);
        if self.button(pen, 1, left, "Carried", self.locker_taking) {
            self.locker_taking = false;
            (self.scroll, self.scroll_to) = (0., 0.);
        }
        let stored = w.locker_contents();
        if self.button(pen, 2, right, &format!("Stored ({})", stored.len()), !self.locker_taking) {
            self.locker_taking = true;
            (self.scroll, self.scroll_to) = (0., 0.);
        }
        let back = room.foot(height);
        let tip = room.foot(15.);
        let mut packs = w.locker_pack_choices().peekable();
        let guide = if !self.locker_taking { "Choose something to leave here" }
            else if packs.peek().is_some() { "Take a parcel now or pack stock for the next descent" }
            else { "Choose something to take back" };
        pen.line(tip, Al::Mid, guide, DIM, On::Shade);
        pen.nine(Nine::Well, room, WHITE);
        let view = room.pad(4., 3.);
        let rows = if self.locker_taking {
            let mut rows = stored;
            rows.extend(packs);
            rows
        } else { w.locker_choices() };
        if rows.is_empty() { pen.line(view, Al::Mid, if self.locker_taking { "Nothing here" } else { "What you were given at the gate stays with you" }, DIM, On::Shade); }
        let width = view.w - 24.;
        let heights: Vec<_> = rows.iter().map(|(_, title)| height.max(pen.height(title, width) + 6.) + 2.).collect();
        let full = heights.iter().sum();
        let shift = self.scrolled(ctx, view, full);
        let mut y = view.y - shift;
        pen.clip = Some(view.moved(0., pen.dy));
        for (i, ((a, name), h)) in rows.into_iter().zip(heights).enumerate() {
            let at = r(view.x + 1., y, view.w - 8., h - 2.);
            y += h;
            let hit = self.nav.slider(10 + i as u32, at, Some(view));
            if hit.go { acts.push(Action::Locker(a)); self.nav.sounds.push(1); }
            if at.bottom() < view.y || at.y >= view.bottom() { continue; }
            pen.nine(if hit.on { Nine::ButtonOn } else { Nine::Button }, at, WHITE);
            let line = pen.height(&name, width);
            pen.para(r(at.x + 8., at.y + (at.h - line) * 0.5, width, line), Al::Left, &name, TEXT, On::Shade);
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);
        if self.button(pen, 3, back, "Close locker", true) || ctx.press.back || ctx.press.inventory { self.leave(acts); }
        self.end_window(pen);
    }
}
