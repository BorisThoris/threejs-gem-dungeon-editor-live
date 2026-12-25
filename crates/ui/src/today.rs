//! The dungeon of the day: who goes down, whether one has been, and what others carried out of it.

use crate::draw::*;
use crate::icons::Icon;
use crate::menus::{NIGHT, plural};
use crate::ui::Ui;
use crate::*;
use gem_core::Delver;

/// Whether somebody's run was played again here, and came out the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Proof { #[default] Waiting, Right, Unsure, Wrong }
#[derive(Clone, PartialEq, Debug)]
pub struct Row { pub place: u32, pub name: String, pub gems: i32, pub me: bool, pub proof: Proof }
/// What the shell knows about it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Today { /// As it is written: 24 December 2026.
    pub date: String, pub delver: Delver, /// The one try that counts has been had.
    pub played: bool, pub rows: Vec<Row>, /// In the place of rows: there is no board, or it has not come yet.
    pub note: String }

impl Ui {
    pub(crate) fn today_page(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        pen.rect(r(0., 0., ctx.w, ctx.h), NIGHT);
        let t = self.today.clone();
        let bh = self.thumb(ctx, 19.);
        let mut room = self.window(ctx, pen, 380., 310., "Today");
        pen.line(room.top(12.), Al::Mid, &format!("{}: the {} goes down.", t.date, t.delver.info().name), GOLD, On::Shade);
        let say = if t.played { "You have been down today. You may go again, but it is not written on the board." } else { "The same dungeon for everybody. One try counts, and only in one sitting." };
        pen.para(room.top(24.), Al::Mid, say, TEXT, On::Shade);
        let b = room.foot(bh + 2.);
        let foot = room.foot(24.);
        if t.rows.is_empty() { pen.para(room.top(24.), Al::Mid, &t.note, DIM, On::Shade); }
        for row in &t.rows {
            if room.h < 12. { break; }
            let mut at = room.top(12.);
            let c = if row.proof == Proof::Wrong { FAINT } else if row.me { PALE } else { TEXT };
            pen.line(at.left(26.), Al::Right, &format!("{}.", row.place), DIM, On::Shade);
            at.left(6.);
            let gems = plural(row.gems, "gem", "gems");
            let (gw, most) = (pen.width(&gems), at.w);
            pen.line(r(at.right() - gw - 14., at.y, gw, at.h), Al::Right, &gems, c, On::Shade);
            // Somebody else's name may be as long as they like.
            let mut name = row.name.clone();
            while !name.is_empty() && pen.width(&name) > most - gw - 24. { name.pop(); }
            pen.line(r(at.x, at.y, most - gw - 24., at.h), Al::Left, &name, c, On::Shade);
            let end = r(at.right() - 10., at.y, 10., at.h);
            match row.proof {
                Proof::Right => pen.icon(Icon::Star, end.x + 1., at.y + 1.),
                Proof::Wrong => { pen.line(end, Al::Mid, "x", RED, On::Shade); }
                Proof::Unsure => { pen.line(end, Al::Mid, "?", DIM, On::Shade); }
                Proof::Waiting => {}
            }
        }
        if t.rows.iter().any(|r| r.proof != Proof::Waiting) { pen.para(foot, Al::Mid, "A star: the run was played again here and is right. A question mark: it went another way on this machine.", DIM, On::Shade); }
        if self.button(pen, 0, r(b.x + (b.w - 140.) / 2., b.y, 140., bh), if t.played { "Go again" } else { "Go down" }, true) { acts.push(Action::Today); }
        self.end_window(pen);
        if self.footer(ctx, pen, "Choose", "Back") { self.close(); }
    }
}
