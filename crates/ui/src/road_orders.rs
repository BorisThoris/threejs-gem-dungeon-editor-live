//! Optional work for the next trip and a record of the ways already taken home.

use crate::draw::*;
use crate::{Action, Ctx, Ui};
use gem_core::road_orders::{Builder, ENTRANCES, Heist};
use gem_core::tuning::hoist::{FEE, IRON, LOAD};

impl Ui {
    pub(crate) fn road_orders(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        let build = match w.road_builder() {
            Builder::Done => w.reed_nursery_order().map_or_else(|| "The cellar hoist is restored.".into(), |order| format!("The hoist is restored. {order}")),
            Builder::HasIron => format!("Bring {IRON} iron to the upper hoist handle."),
            Builder::OldCart => format!("Find {IRON} iron. The old cart on the cellar road has a fitting you can take."),
            Builder::NeedIron => format!("The cart is spent. Bring {IRON} iron from below or the next visit."),
        };
        let way_home = if (0..ENTRANCES.len()).all(|i| ctx.records.came_back_by(i)) {
            "All three ways home are in your journal."
        } else {
            "Choose a stair you haven’t used to come home. Return above to record it."
        };
        let survey = w.survey_order_note();
        let commission = w.road_commission();
        let heist = match w.road_heist() {
            Heist::NeedHoist => "The cellar needs a working hoist before it can send anything.".into(),
            Heist::Send => format!("Bring up {LOAD} iron or wood in the basket. Raise it from below for {FEE} wood."),
            Heist::Collect(stuff) => format!("Collect {LOAD} {} at the upper handle. The basket is waiting.", stuff.row().name),
        };
        let routes = ENTRANCES.iter().enumerate().map(|(i, label)|
            format!("{label} {}", if ctx.records.came_back_by(i) { "kept" } else { "untried" })).collect::<Vec<_>>().join("   ");
        let width = (ctx.w - 8.).min(422.);
        let text_w = width - 24.;
        let rows = [("Builder", build.as_str()), ("Explorer", survey.as_deref().unwrap_or(way_home)), ("Heist", commission.as_deref().unwrap_or(&heist))];
        let button_h = self.thumb(ctx, 19.);
        let practice = ctx.records.lake_practice.then_some(if ctx.records.can_practise_ice(w) {
            "The ice gave way under you. Try freezing water in the practice yard."
        } else { "Find dry ground to visit the practice yard." });
        let height = 47. + button_h + pen.height(&routes, text_w)
            + rows.iter().map(|(_, line)| 17. + pen.height(line, text_w)).sum::<f32>()
            + practice.map_or(0., |s| 4. + pen.height(s, text_w));
        self.scrim(ctx, pen, 0.62);
        let mut room = self.window(ctx, pen, width, height, "Road orders");
        for (title, line) in rows {
            pen.line(room.top(13.), Al::Left, title, GOLD, On::Shade);
            pen.para(room.top(pen.height(line, text_w)), Al::Left, line, TEXT, On::Shade);
            room.top(4.);
        }
        let h = pen.height(&routes, text_w);
        pen.para(room.top(h), Al::Left, &routes, DIM, On::Shade);
        room.top(5.);
        if let Some(line) = practice {
            pen.para(room.top(pen.height(line, text_w)), Al::Left, line, TEXT, On::Shade);
            room.top(4.);
        }
        let mut buttons = room.top(button_h);
        let back = self.button(pen, 0, buttons.left(126.), "Back to work", true);
        if practice.is_some() {
            buttons.left(8.);
            if self.button(pen, 1, buttons.left(126.), "Practice ice", ctx.records.can_practise_ice(w)) { acts.push(Action::Practice); }
        }
        self.end_window(pen);
        let key = self.footer(ctx, pen, "", "Back");
        if back || key { self.close(); }
    }
}
