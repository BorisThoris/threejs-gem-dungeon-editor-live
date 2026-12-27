//! What can be done with the iron from the cellar road, and where each purchase stays.

use crate::draw::*;
use crate::sheet::Nine;
use crate::{Ctx, Ui};
use gem_core::tuning::{gear::WATCH_IRON, hoist::{FEE, IRON, LOAD}};
use gem_matter::Stuff;

struct Work<'a> {
    title: &'a str,
    price: String,
    use_at: String,
    keeps: &'a str,
}

impl Work<'_> {
    fn height(&self, pen: &Pen, w: f32) -> f32 {
        34. + pen.height(&self.price, w) + pen.height(&self.use_at, w) + pen.height(self.keeps, w)
    }

    fn draw(&self, pen: &mut Pen, at: R) {
        pen.nine(Nine::Well, at, WHITE);
        let mut line = at.pad(9., 7.);
        pen.line(line.top(13.), Al::Left, self.title, GOLD, On::Shade);
        para(pen, &mut line, &self.price, TEXT);
        line.top(3.);
        para(pen, &mut line, &self.use_at, TEXT);
        line.top(4.);
        para(pen, &mut line, self.keeps, DIM);
    }
}

fn para(pen: &mut Pen, at: &mut R, text: &str, color: Color) {
    let h = pen.height(text, at.w);
    pen.para(at.top(h), Al::Left, text, color, On::Shade);
}

impl Ui {
    pub(crate) fn village(&mut self, ctx: &Ctx, pen: &mut Pen) {
        let Some(w) = ctx.world else { return };
        let store = &w.player.craft.store;
        let stock = format!("Carrying {} iron, {} wood", store.of(Stuff::Iron), store.of(Stuff::Wood));
        let mut where_iron = String::from("Brace the cellar-road cart with one plank for iron.\nFind the herb bed at the kitchen garden’s north trellis.");
        if let Some(saw) = w.timber_saw_note() {
            where_iron.push('\n');
            where_iron.push_str(&saw);
        }
        let coat = Work {
            title: "Quiet Watch coat",
            price: if w.player.gear.armour_name().is_some() { "Wearing the fitted coat".into() } else { format!("{WATCH_IRON} iron at Orra") },
            use_at: "Wear a Watch coat, available in Marek’s Bearer outfit. The fitted coat is lighter, quieter and gives less protection.".into(),
            keeps: "A worn coat is lost on death. Seal it in the keeper’s locker to keep it.",
        };
        let hoist = w.home.hoist;
        let hoist = Work {
            title: "Cellar hoist",
            price: match hoist.parcel() {
                Some(s) => format!("{LOAD} {} waiting at the upper handle", s.row().name),
                None if hoist.ready() => "Restored. The basket is empty.".into(),
                None => format!("{IRON} iron at the upper handle"),
            },
            use_at: format!("From the cellar, lift {LOAD} iron or wood for {FEE} wood. Collect it above."),
            keeps: "The restored hoist and any parcel left above survive death.",
        };
        let width = (ctx.w - 8.).min(568.);
        let inner = width - 24.;
        let across = ctx.w >= 440. || ctx.h < 360. && ctx.w >= 340.;
        let card = if across { ((inner - 8.) / 2.).floor() } else { inner };
        let (coat_h, hoist_h) = (coat.height(pen, card - 18.), hoist.height(pen, card - 18.));
        let cards = if across { coat_h.max(hoist_h) } else { coat_h + hoist_h + 8. };
        let button_h = self.thumb(ctx, 19.);
        let height = 45. + 14. + pen.height(&where_iron, inner) + 7. + cards + 8. + button_h;
        self.scrim(ctx, pen, 0.62);
        let mut room = self.window(ctx, pen, width, height, "Village work");
        pen.line(room.top(14.), Al::Left, &stock, GOLD, On::Shade);
        para(pen, &mut room, &where_iron, TEXT);
        room.top(7.);
        if across {
            let at = room.top(cards).left(card);
            coat.draw(pen, at);
            hoist.draw(pen, at.moved(card + 8., 0.));
        } else {
            coat.draw(pen, room.top(coat_h));
            room.top(8.);
            hoist.draw(pen, room.top(hoist_h));
        }
        room.top(8.);
        let mut buttons = room.top(button_h);
        let specialists = w.village_jobs_here();
        let wide = ((buttons.w - 16.) / if specialists { 3. } else { 2. }).floor().min(126.);
        let back = self.button(pen, 0, buttons.left(wide), "Back", true);
        buttons.left(8.);
        let orders = self.button(pen, 1, buttons.left(wide), "Road orders", true);
        buttons.left(8.);
        let work = specialists && self.button(pen, 2, buttons.left(wide), "Specialists", true);
        self.end_window(pen);
        let key = self.footer(ctx, pen, "", "Back");
        if back || key { self.close(); }
        else if orders { self.open(crate::ui::Screen::RoadOrders); }
        else if work {
            use gem_core::village_jobs::{LAST, RESERVE};
            self.open(crate::ui::Screen::Armory);
            self.selected = w.bench_choices().into_iter().find(|(n, ..)| (RESERVE..=LAST).contains(n)).map_or(0, |(n, ..)| n as u32);
        }
    }
}
