//! Optional work for the next trip and a record of the ways already taken home.

use crate::draw::*;
use crate::{Action, Ctx, Ui, chart::{self, Sign}, icons::Icon, ui::Screen};
use gem_core::{World, road_orders::{Builder, ENTRANCES, Heist, Project}};
use gem_core::tuning::hoist::{FEE, IRON, LOAD};

#[derive(Clone, Copy)]
pub(crate) struct ProjectMark { pub(crate) project: Project, yard: u32, at: (f32, f32) }

impl Ui {
    pub(crate) fn map_signs(&self, w: &World, mut each: impl FnMut(Sign)) {
        chart::signs(w, &mut each);
        if let Some(mark) = self.project_mark.filter(|p| p.yard == w.floor.seed && w.village_jobs_here() && !chart::dark(w))
            && (mark.project != Project::Iron || w.foothill_iron_at() == Some(mark.at)) {
            each(Sign { icon: Icon::Hammer, x: mark.at.0, y: mark.at.1, n: 0, faint: false });
        }
    }

    pub(crate) fn road_orders(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        let builder = w.road_builder();
        let build = w.road_supplies_note(matches!(builder, Builder::Done | Builder::NeedIron)).unwrap_or_else(|| match builder {
            Builder::Done => w.reed_nursery_order().map_or_else(|| "The cellar hoist is restored.".into(), |order| format!("The hoist is restored. {order}")),
            Builder::HasIron => format!("Bring {IRON} iron to the upper hoist handle."),
            Builder::OldCart => format!("Find {IRON} iron. The old cart on the cellar road has a fitting you can take."),
            Builder::NeedIron if w.foothill_iron_at().is_some() => format!("The cart is spent. Mark Foothill iron in Projects and bring {IRON} iron to the hoist."),
            Builder::NeedIron => format!("The cart is spent. Bring {IRON} iron from below or the next visit."),
        });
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
        let projects = w.village_jobs_here();
        let count = 1 + practice.is_some() as usize + projects as usize;
        let wide = ((buttons.w - (count - 1) as f32 * 8.) / count as f32).floor().min(126.);
        let back = self.button(pen, 0, buttons.left(wide), "Back to work", true);
        if practice.is_some() {
            buttons.left(8.);
            if self.button(pen, 1, buttons.left(wide), "Practice ice", ctx.records.can_practise_ice(w)) { acts.push(Action::Practice); }
        }
        buttons.left(8.);
        let browse = projects && self.button(pen, 2, buttons.left(wide), "Projects", true);
        self.end_window(pen);
        let key = self.footer(ctx, pen, "", "Back");
        if back || key { self.close(); }
        else if browse { self.open(Screen::Projects); self.selected = 0; }
    }

    pub(crate) fn projects(&mut self, ctx: &Ctx, pen: &mut Pen) {
        let Some(w) = ctx.world else { return };
        let project = Project::ALL.get(self.selected as usize).copied().unwrap_or(Project::Timber);
        let Some(brief) = w.project_brief(project) else { self.close(); return };
        let active = self.project_mark.is_some_and(|p| p.project == project && p.yard == w.floor.seed);
        let width = (ctx.w - 8.).min(422.);
        let text_w = width - 24.;
        let bh = self.thumb(ctx, 19.);
        let note_h = pen.height(&brief.notice, text_w);
        self.scrim(ctx, pen, 0.62);
        let cols = if text_w >= 320. { 3 } else { 2 };
        let rows = Project::ALL.len().div_ceil(cols) as f32;
        let mut room = self.window(ctx, pen, width, 46. + bh + rows * (bh + 4.) + note_h, "Projects");
        let mut choice = None;
        let col = ((text_w - 8. * (cols - 1) as f32) / cols as f32).floor();
        for (row, group) in Project::ALL.chunks(cols).enumerate() {
            let mut line = room.top(bh + 4.);
            for (i, &kind) in group.iter().enumerate() {
                let id = (row * cols + i) as u32;
                let at = line.left(col);
                if self.button(pen, id + 1, r(at.x, at.y, at.w, bh), kind.name(), true) { choice = Some(id); }
                if id == self.selected { pen.icon_mid(Icon::Check, r(at.x + 3., at.y, 13., bh), GOLD); }
                line.left(8.);
            }
        }
        room.top(3.);
        pen.para(room.top(note_h), Al::Left, &brief.notice, TEXT, On::Shade);
        room.top(4.);
        let mut buttons = room.top(bh);
        let wide = ((text_w - 8.) * 0.5).floor().min(126.);
        let back = self.button(pen, 0, buttons.left(wide), "Back to orders", true);
        buttons.left(8.);
        let mark = self.button(pen, Project::ALL.len() as u32 + 1, buttons.left(wide), if active { "Clear mark" } else { "Mark on map" }, active || brief.at.is_some());
        self.end_window(pen);
        let key = self.footer(ctx, pen, "", "Back");
        if back || key { self.close(); }
        else if let Some(id) = choice { self.selected = id; }
        else if mark { self.project_mark = if active { None } else { brief.at.map(|at| ProjectMark { project, yard: w.floor.seed, at }) }; }
    }
}
