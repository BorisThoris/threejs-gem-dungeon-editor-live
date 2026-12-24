//! Two runs, one on each of the player's machines, and neither came out of the other: they say which goes on. Until they have, neither is touched.

use crate::draw::*;
use crate::menus::plural;
use crate::ui::{Screen, Ui};
use crate::*;

/// A run in one line, for whoever has to tell two apart. None: it is over.
pub fn run_line(w: Option<&World>) -> String {
    w.map_or("It is over.".into(), |w| format!("{}, {}, {}", w.place().0, plural(w.player.lives, "life", "lives"), plural(w.player.gems, "gem", "gems")))
}

impl Ui {
    /// The other machine has a run of its own. `runs` are `run_line` of this one's and of the other's; None takes the question away.
    pub fn ask_which(&mut self, runs: Option<[String; 2]>) { self.later = false; self.two = runs; }

    pub(crate) fn which(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some([here, there]) = self.two.clone() else { return self.close() };
        self.scrim(ctx, pen, 0.62);
        let bh = self.thumb(ctx, 19.);
        let mut room = self.window(ctx, pen, 330., 146. + bh, "Which run?");
        pen.para(room.top(34.), Al::Mid, "You have played on two machines, and each has a run of its own. The one you leave is gone.", TEXT, On::Shade);
        for (name, run) in [("Here", &here), ("Elsewhere", &there)] {
            pen.line(room.top(11.), Al::Mid, name, GOLD, On::Shade);
            pen.para(room.top(20.), Al::Mid, run, TEXT, On::Shade);
        }
        let b = room.foot(bh + 1.);
        let half = ((b.w - 10.) / 2.).floor();
        for (i, name) in ["Keep this one", "Take the other"].into_iter().enumerate() {
            if self.button(pen, i as u16 as crate::nav::Id, r(b.x + i as f32 * (half + 10.), b.y, half, bh), name, true) { acts.push(Action::Which { here: i == 0 }); self.two = None; self.close(); break; }
        }
        self.end_window(pen);
        if self.footer(ctx, pen, "Choose", "Later") && self.top() == Screen::Which { self.later = true; self.close(); }
    }
}
