//! What others have made: creatures and rooms off the Workshop, and whether they can be let in.

use crate::draw::*;
use crate::menus::NIGHT;
use crate::nav::Id;
use crate::ui::Ui;
use crate::*;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Taken { /// It is being tried beside the game.
    Trying, Yes, /// And why.
    No(String) }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Guest { pub name: String, pub room: bool, pub taken: Taken }

impl Ui {
    pub(crate) fn guests_page(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        pen.rect(r(0., 0., ctx.w, ctx.h), NIGHT);
        let all = self.guests.clone();
        let bh = self.thumb(ctx, 17.);
        let mut room = self.window(ctx, pen, 440., 330., "Made by others");
        pen.para(room.top(24.), Al::Mid, "They are let into the lab and nowhere else. Nothing that happens there is counted or kept.", TEXT, On::Shade);
        for (n, g) in all.iter().enumerate() {
            if room.h < bh + 2. { break; }
            let mut at = room.top(bh + 2.);
            let b = at.right() - 74.;
            at.w -= 80.;
            let half = r(at.x, at.y + 4., at.w, 12.);
            let (say, c) = match &g.taken { Taken::Trying => ("being tried", DIM), Taken::Yes => (if g.room { "a room" } else { "a creature" }, DIM), Taken::No(why) => (why.as_str(), RED) };
            let mut name = g.name.clone();
            while !name.is_empty() && pen.width(&name) > at.w * 0.55 { name.pop(); }
            let w = pen.line(half, Al::Left, &name, if g.taken == Taken::Yes { PALE } else { DIM }, On::Shade);
            let mut say = say.to_string();
            while !say.is_empty() && pen.width(&say) > at.w * 0.42 { say.pop(); }
            pen.line(r(half.x + w + 6., half.y, half.w - w - 6., 12.), Al::Right, &say, c, On::Shade);
            if g.taken == Taken::Yes && self.button(pen, n as Id, r(b, at.y, 74., bh), "Go and see", true) { acts.push(Action::Visit(n)); }
        }
        self.end_window(pen);
        if self.footer(ctx, pen, "Choose", "Back") { self.close(); }
    }
}
