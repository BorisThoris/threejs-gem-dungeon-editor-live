//! The title, choosing who goes down, and what the machine remembers.

use crate::art::tick;
use crate::draw::*;
use crate::icons::Icon;
use crate::nav::Id;
use crate::sheet::Nine;
use crate::ui::{FOOT, Screen, Ui};
use crate::*;
use gem_core::Deed;

#[derive(Default)]
pub struct Choose { pub who: usize, pub seed: String, pub pad: bool, looked: bool }

const SEED: Id = 20;
const GO: Id = 21;
/// Digits a seed may have.
const SEED_LONG: usize = 9;
const TODAY: Id = 22;
const GUESTS: Id = 23;
/// What the button says once it has been pressed.
const GOING: &str = "Going down";
const PAD: Id = 40;
/// Behind menus that have no dungeon behind them.
pub const NIGHT: Color = [13, 11, 16, 255];

pub fn clock(s: f32) -> String {
    let s = s.max(0.) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
pub fn plural(n: i32, one: &str, many: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {many}") } }

impl Ui {
    /// The stair in its wall, two torches, and someone about to make a mistake. Built from the game's own art.
    fn scene(&self, ctx: &Ctx, pen: &mut Pen, cx: f32, ground: f32) {
        let (w, h, t) = (ctx.w, ctx.h, ctx.time);
        let a = &self.art;
        pen.night(w, h);
        let tile = |pen: &mut Pen, s: gem_art::Rect, y0: f32, y1: f32, c: Color| {
            if s.w == 0 || s.h == 0 { return; }
            let mut y = y0;
            while y < y1 {
                let mut x = cx - 80. - s.w as f32 * ((cx - 80.) / s.w as f32).ceil();
                while x < w { pen.sprite_mid(s, r(x, y, s.w as f32, s.h as f32), c); x += s.w as f32; }
                y += s.h as f32;
            }
        };
        let wall = a.wall.h as f32;
        let rows = ((ground - wall) / a.wall.h.max(1) as f32).ceil();
        tile(pen, a.wall, ground - wall - rows * a.wall.h as f32, ground - wall, [34, 31, 42, 255]);
        tile(pen, a.wall, ground - wall, ground, [112, 100, 112, 255]);
        tile(pen, a.floor, ground, h, [74, 66, 78, 255]);
        let flick = |k: f32| 1. + ((t * 9. + k).sin() * 0.5 + (t * 23. + k * 3.).sin() * 0.3) * 0.06;
        pen.sprite(a.stairs, cx, ground, [170, 158, 166, 255]);
        let glow = pen.sheet.glow;
        for (k, side) in [-1f32, 1.].into_iter().enumerate() {
            let x = cx + side * 58.;
            let g = (150. * flick(k as f32 * 2.)).round();
            pen.sprite(tick(&a.torch, t + k as f32 * 0.3, 10.), x, ground, WHITE);
            pen.cut_to(glow, r(x - g / 2., ground - 22. - g / 2., g, g), [255, 140, 50, 74]);
            pen.cut_to(glow, r(x - 60., ground - 10., 120., 48.), [255, 150, 70, 60]);
        }
        // Something else has a light down there.
        let breath = 0.5 + 0.5 * (t * 0.7).sin();
        pen.cut_to(glow, r(cx - 26., ground - 40., 52., 46.), fade([230, 60, 30, 255], 0.16 + 0.2 * breath));
        let who = ctx.records.last_delver.unwrap_or_default() as usize;
        let feet = ground + 34.;
        pen.cut_to(glow, r(cx - 34., feet - 16., 68., 30.), [255, 190, 110, 84]);
        pen.sprite(tick(&a.back[who], t, 5.), cx, feet, [226, 206, 190, 255]);
        // The dark closes in from the edges.
        let s = pen.sheet;
        let e = (w * 0.3).min(190.).round();
        pen.cut_to(s.fade_h, r(0., 0., e, h), fade(INK, 0.95));
        pen.cut_to(s.fade_h_back, r(w - e, 0., e, h), fade(INK, 0.95));
        pen.cut_to(s.fade_v, r(0., 0., w, (ground - wall).max(40.)), INK);
        pen.cut_to(s.fade_v_back, r(0., h - 90., w, 90.), INK);
    }

    pub(crate) fn title(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        if !self.choose.looked { self.choose.looked = true; self.choose.who = ctx.records.last_delver.unwrap_or_default() as usize; }
        let logo = pen.sheet.logo;
        let (lw, lh) = (logo.w as f32, logo.h as f32);
        self.scene(ctx, pen, (ctx.w * 0.7).round(), (ctx.h * 0.62).round());
        let left = (ctx.w * 0.07).round();
        // In large type the name moves up, so that every row under it has its height.
        let ly = if low(ctx) { 8. } else { (ctx.h * 0.13).round() };
        pen.alpha = self.fade_in(self.t / 0.4);
        pen.cut(logo, left, ly, WHITE);
        // A glint crosses the name every few seconds.
        let s = (ctx.time % 7.) * 260.;
        if s > 8. && s < lw - 12. { pen.icon(Icon::Star, left + s, ly + 6. + (s * 0.13) % 14.); }
        let sub = r(left + 2., ly + lh + 4., 260., 9.);
        pen.line(sub, Al::Left, "Pay what the door asks. Take what you can carry.", DIM, On::World);
        pen.alpha = 1.;

        const ALL: [&str; 9] = ["Continue", "Descend", "Deeds", "Handbook", "Records", "Options", "Quit", "Play with a friend", "Worlds"];
        // It stands under going down alone, where there is a way to friends at all.
        const ORDER: [usize; 9] = [0, 1, 8, 7, 2, 3, 4, 5, 6];
        let friends = SHOP && self.friends.can;
        let rows = ALL.len() - !friends as usize;
        let mut y = if low(ctx) { ly + lh + 20. } else { (ctx.h * 0.42).round() };
        let step = ((ctx.h - 24. - y) / rows as f32).min(23.).floor();
        let x = left + 4.;
        for i in ORDER {
            let name = ALL[i];
            let name = if i == 0 && self.taken { "Going on" } else { name };
            if (i == 0 && !ctx.can_resume) || (i == 6 && !ctx.can_exit) || (i == 7 && !friends) { continue; }
            let k = self.come(i);
            let w = pen.measure(true, name);
            let hit = self.nav.item(i as Id, r(x - 14., y, w.max(96.) + 28., step - 1.), None);
            pen.alpha = k;
            let push = if hit.on { 8. } else { (k - 1.) * 10. };
            let b = pen.title(r(x + push, y, 200., step), Al::Left, name, if hit.on { [255, 214, 120, 255] } else { [176, 160, 140, 255] });
            if hit.on {
                let ty = y + (step / 2.).floor() - 4.;
                pen.icon(Icon::ArrowR, x + push - 10., ty);
            }
            // Where the run stands that is gone on with.
            if i == 0 {
                let from = x + push + b + 16.;
                let at = r(from, y, ctx.w - from - 4., step);
                // Where a screen is too narrow for that, the lives stand under the place.
                match self.kept.split_once(", ").filter(|_| pen.measure(false, &self.kept) > at.w) {
                    Some((place, lives)) => for (k, part) in [place, lives].into_iter().enumerate() { pen.line(r(at.x, at.y + (at.h / 2.).floor() - 9. + k as f32 * 9., at.w, 9.), Al::Left, part, DIM, On::World); },
                    None => { pen.line(at, Al::Left, &self.kept, DIM, On::World); }
                }
            }
            pen.alpha = 1.;
            y += step;
            if !self.accept(hit, true) { continue; }
            match i {
                0 if self.two.is_some() => self.open(Screen::Which), 0 => acts.push(Action::Resume), 1 => self.open(Screen::Choose), 2 => self.open(Screen::Deeds), 3 => self.open(Screen::Handbook), 4 => self.open(Screen::Records),
                5 => self.open(Screen::Options), 8 => self.open(Screen::Worlds), 7 => { acts.push(Action::Party(crate::Party::Open)); self.open(Screen::Friends); } _ => acts.push(Action::Exit),
            }
        }
        pen.line(r(ctx.w - 128., ctx.h - 13., 120., 9.), Al::Right, ctx.version, FAINT, On::World);
        let k = ctx.records;
        if k.runs > 0 {
            let back = if k.escapes == 0 { "none back".to_string() } else { format!("{} back", k.escapes) };
            pen.line(r(8., ctx.h - 13., 200., 9.), Al::Left, &format!("{}, {back}", plural(k.runs as i32, "descent", "descents")), FAINT, On::World);
        }
    }

    pub(crate) fn choose(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        pen.night(ctx.w, ctx.h);
        if self.choose.pad { return self.keypad(ctx, pen); }
        let erased = ctx.press.digit == Some(10) && !self.choose.seed.is_empty();
        if let Some(d) = ctx.press.digit { self.type_seed(d); }
        let mut room = r(6., 5., ctx.w - 12., ctx.h - FOOT - 7.);
        let head = room.top(20.);
        pen.title(head, Al::Mid, "Who goes down?", GOLD);
        pen.rule((ctx.w / 2. - 110.).round(), head.bottom() + 2., 220.);
        room.top(8.);
        let bh = 18.;
        let foot = room.foot(bh + 4.);
        let say = if low(ctx) { r(0., 0., 0., 0.) } else { room.foot(15.) };
        let mut go = false;
        let (gap, n) = (4., Delver::ALL.len() as f32);
        // Every card is as tall as the wordiest needs.
        let cw = ((room.w - gap * (n - 1.)) / n).floor().min(120.);
        let x0 = room.x + (((room.w - (cw * n + gap * (n - 1.))) / 2.).floor());
        let cols = cw - 14.;
        let words = |pen: &Pen, d: &gem_core::DelverInfo| (pen.height(d.brings, cols), pen.height(d.costs, cols));
        let (mut most_b, mut most_c) = (0f32, 0f32);
        for d in Delver::ALL { let (b, c) = words(pen, d.info()); most_b = most_b.max(b); most_c = most_c.max(c); }
        // What the card holds besides the figure: name, lives, two headings and their words. In large type the colour says which is which.
        let heads = if low(ctx) { 0. } else { 11. };
        let fixed = most_b + most_c + 13. + 13. + 2. * heads + 4. + 12.;
        let stage = (room.h - fixed).clamp(if low(ctx) { 28. } else { 38. }, 120.).floor();
        let ch = stage + fixed;
        let y0 = room.y + ((room.h - ch) / 2.).floor().max(0.);
        for (i, d) in Delver::ALL.iter().enumerate() {
            let info = d.info();
            let k = self.come(i);
            let at = r(x0 + i as f32 * (cw + gap), y0, cw, ch);
            let hit = self.nav.item(i as Id, at, None);
            if hit.on { self.choose.who = i; }
            let lit = self.choose.who == i;
            pen.alpha = k;
            pen.dy = ((1. - k) * 8.).round();
            pen.nine(Nine::Slot, at, WHITE);
            let mut b = at.pad(7., 6.);
            let pit = b.top(stage);
            let big = stage >= 76.;
            let feet = (pit.mid().0.round(), pit.bottom() - (if big { 8. + ((stage - 90.) / 4.).max(0.).round() } else { 5. }));
            let glow = pen.sheet.glow;
            if lit { pen.cut_to(glow, r(feet.0 - 40., feet.1 - 52., 80., 70.), [255, 170, 80, 70]); }
            pen.cut_to(glow, r(feet.0 - 16., feet.1 - 5., 32., 10.), if lit { [255, 190, 110, 120] } else { [0, 0, 0, 200] });
            let (who, tint) = if lit { (tick(&self.art.front[i], ctx.time, 5.), WHITE) } else { (self.art.front[i][0], [120, 112, 128, 255]) };
            if big { pen.sprite2(who, feet.0, feet.1, tint); } else { pen.sprite(who, feet.0, feet.1, tint); }
            let name = b.top(13.);
            let hearts = info.lives as f32 * 10. - 1.;
            let row = b.top(13.);
            let hx = (row.x + (row.w - hearts) / 2.).round();
            let hy = row.y;
            for l in 0..info.lives { pen.icon(Icon::Heart, hx + l as f32 * 10., hy); }
            // It says so on the card too: that may be what was pressed.
            let off = lit && self.taken;
            pen.line(name, Al::Mid, if off { GOING } else { info.name }, if off { GOLD } else if lit { PALE } else { DIM }, On::Shade);
            let c = if lit { TEXT } else { DIM };
            let (gain, loss) = if heads > 0. { (c, c) } else { (GOLD, RED) };
            if heads > 0. { pen.line(b.top(heads), Al::Left, "Brings", GOLD, On::Shade); }
            let slot = b.top(most_b);
            pen.para(r(slot.x, slot.y, cols, slot.h), Al::Left, info.brings, gain, On::Shade);
            b.top(4.);
            if heads > 0. { pen.line(b.top(heads), Al::Left, "Costs", RED, On::Shade); }
            pen.para(r(b.x, b.y, cols, b.h.max(LINE)), Al::Left, info.costs, loss, On::Shade);
            if hit.go { go = true; }
            pen.dy = 0.;
            pen.alpha = 1.;
        }
        if self.nav.focus < 5 { self.glow_frame(pen, ctx.dt); }
        let label = if self.choose.seed.is_empty() { "Seed: any".to_string() } else { format!("Seed: {}", self.choose.seed) };
        let (sw, gw, tw) = (124., 110., if SHOP && self.boards { 60. } else { -8. });
        let ow = if !SHOP || self.guests.is_empty() { 0. } else { 100. };
        let x = (foot.x + (foot.w - sw - gw - tw - ow - 16.) / 2.).round();
        if self.button(pen, SEED, r(x, foot.y + 3., sw, bh), &label, true) { self.choose.pad = true; self.nav.enter(PAD); }
        let at = r(x + sw + 8., foot.y + 3., gw, bh);
        if self.taken { self.pressed(pen, at, GOING); } else if self.button(pen, GO, at, "Go down", true) { go = true; }
        if SHOP && self.boards && self.button(pen, TODAY, r(x + sw + gw + 16., foot.y + 3., tw, bh), "Today", true) { return self.open(Screen::Today); }
        if ow > 0. && self.button(pen, GUESTS, r(x + sw + gw + tw + 24., foot.y + 3., ow - 8., bh), "By others", true) { return self.open(Screen::Guests); }
        if go {
            self.nav.sounds.push(1);
            acts.push(Action::Start { delver: Delver::ALL[self.choose.who], seed: self.choose.seed.parse().ok() });
        }
        if self.footer(ctx, pen, "Choose", "Back") && !erased { self.close(); }
        if say.w > 0. { pen.line(say, Al::Mid, Delver::ALL[self.choose.who].info().blurb, TEXT, On::Shade); }
    }
    /// The dungeon whoever started the game asked for, as if it had been typed.
    pub fn asks_seed(&mut self, seed: &str) {
        if seed.bytes().all(|b| b.is_ascii_digit()) && seed.len() <= SEED_LONG { self.choose.seed = seed.into(); }
    }
    fn type_seed(&mut self, d: u8) {
        if d > 10 { return; }
        if d == 10 { self.choose.seed.pop(); }
        else if self.choose.seed.len() < SEED_LONG { self.choose.seed.push((b'0' + d.min(9)) as char); self.nav.sounds.push(0); }
        else { self.nav.sounds.push(3); }
    }
    fn keypad(&mut self, ctx: &Ctx, pen: &mut Pen) {
        // Whoever types it has no use for the lit digit: Enter is Done.
        if let Some(d) = ctx.press.digit { self.type_seed(d); self.nav.focus = PAD + 11; }
        let ch = 20.;
        let mut room = self.window(ctx, pen, 220., 126. + 4. * ch, "Seed");
        pen.para(room.top(24.), Al::Mid, "The same number always digs the same dungeon.", DIM, On::Shade);
        room.top(4.);
        let field = room.top(20.).pad(24., 0.);
        pen.nine(Nine::Well, field, WHITE);
        let any = self.choose.seed.is_empty();
        pen.line(field, Al::Mid, if any { "any" } else { &self.choose.seed }, if any { FAINT } else { PALE }, On::Shade);
        room.top(6.);
        let cw = 50.;
        let x0 = (room.x + (room.w - cw * 3. - 8.) / 2.).round();
        let mut done = false;
        for i in 0..12u32 {
            let at = r(x0 + (i % 3) as f32 * (cw + 4.), room.y + (i / 3) as f32 * (ch + 3.), cw, ch);
            let label = match i { 9 => "Erase", 10 => "0", 11 => "Done", _ => ["1", "2", "3", "4", "5", "6", "7", "8", "9"][i as usize] };
            if self.button(pen, PAD + i, at, label, true) { match i { 9 => self.type_seed(10), 10 => self.type_seed(0), 11 => done = true, _ => self.type_seed(i as u8 + 1) } }
        }
        self.end_window(pen);
        // Backspace is also Back everywhere else; here it only erases.
        let back = self.footer(ctx, pen, "Press", "Done") && ctx.press.digit != Some(10);
        if back || done { self.choose.pad = false; self.nav.sounds.push(2); self.nav.enter(GO); }
    }

    pub(crate) fn deeds(&mut self, ctx: &Ctx, pen: &mut Pen) {
        pen.night(ctx.w, ctx.h);
        let have = |d: &Deed| ctx.records.deeds.contains(d);
        let mut room = self.window(ctx, pen, 580., 400., "Deeds");
        let done = ctx.records.deeds.len();
        let all: Vec<Deed> = Deed::ALL.iter().copied().filter(|d| have(d) || d.about().is_none_or(|k| ctx.records.learnt.did(k, gem_core::codex::Done::Seen))).collect();
        pen.line(room.top(11.), Al::Mid, &format!("{done} done. They change nothing down there."), DIM, On::Shade);
        room.top(3.);
        let view = r(room.x, room.y, room.w - 6., room.h);
        let cols = if view.w > 420. { 2 } else { 1 };
        let cw = ((view.w - (cols - 1) as f32 * 8.) / cols as f32).floor();
        let tw = cw - 32.;
        let rh = all.iter().map(|d| pen.height(d.info().1, tw)).fold(0., f32::max) + 21.;
        let full = all.len().div_ceil(cols) as f32 * rh;
        let off = self.scrolled(ctx, view, full);
        pen.clip = Some(view.moved(0., pen.dy));
        for (i, d) in all.iter().enumerate() {
            let (name, what, _) = d.info();
            let got = have(d);
            let at = r(view.x + (i % cols) as f32 * (cw + 8.), view.y + (i / cols) as f32 * rh - off, cw, rh - 3.);
            let hit = self.nav.item(i as Id, at, Some(view));
            pen.nine(Nine::Slot, at, if got { WHITE } else { [170, 170, 180, 255] });
            pen.icon(if got { Icon::Deed } else { Icon::DeedOff }, at.x + 9., at.y + (at.h / 2.).floor() - 5.);
            let mut t = r(at.x + 26., at.y + 4., tw, at.h - 4.);
            pen.line(t.top(11.), Al::Left, name, if got { GOLD } else { DIM }, On::Shade);
            pen.para(t, Al::Left, what, if got || hit.on { TEXT } else { FAINT }, On::Shade);
            if hit.on { pen.nine(Nine::Focus, at, WHITE); }
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);
        self.end_window(pen);
        if self.footer(ctx, pen, "", "Back") { self.close(); }
    }

    /// What goes, said before anything does. The village of the world one is in stays, unless it is chosen as well.
    fn forgetting(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let bh = 18.;
        let mut room = self.window(ctx, pen, 340., 164. + bh * 2., "Forget the records?");
        let (left, right) = halves(&mut room, bh);
        pen.para(room.top(56.), Al::Mid, "Gone for good: every descent, every escape and the best of them, the deeds, and all that has been found out for the handbook.", TEXT, On::Shade);
        let choice = room.top(bh);
        if self.button(pen, 2, r((ctx.w / 2. - 74.).round(), choice.y, 148., bh), if self.village { "The village goes too" } else { "The village stays" }, true) { self.village = !self.village; }
        room.top(6.);
        let of = self.worlds.first().map_or("this world".into(), |w| w.0.replacen("The ", "the ", 1));
        let what = if self.village { format!("The village of {of} goes with them: its people, what was built there and all that lies in its locker.") } else { format!("The village of {of} keeps its people, what was built there and all that lies in its locker.") };
        pen.para(room, Al::Mid, &what, if self.village { RED } else { DIM }, On::Shade);
        // The one that keeps it all stands where the last button was, for whoever clicks twice.
        let keep = self.button(pen, 0, right, "Keep everything", true);
        let gone = self.button(pen, 1, left, if self.village { "Forget all of it" } else { "Forget the records" }, true);
        self.end_window(pen);
        let back = self.footer(ctx, pen, "Choose", "Back");
        if gone { acts.push(Action::ClearRecords { village: self.village }); }
        if keep || gone || back { self.sure = false; self.nav.enter(0); }
        if back { self.nav.sounds.push(2); }
    }
    pub(crate) fn records(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        pen.night(ctx.w, ctx.h);
        if self.sure { return self.forgetting(ctx, pen, acts); }
        let bh = 18.;
        let mut room = self.window(ctx, pen, 340., 232. + bh, "Records");
        let k = ctx.records;
        let some = |b: bool, s: String| if b { s } else { "—".to_string() };
        let rows = [
            ("Descents", k.runs.to_string()), ("Came back", k.escapes.to_string()), ("Best haul", some(k.best_haul > 0, plural(k.best_haul, "gem", "gems"))),
            ("Deepest floor", some(k.deepest > 0, if k.deepest > 3 { "the Crown Chamber".into() } else { k.deepest.to_string() })),
            ("Fastest escape", some(k.fastest > 0., clock(k.fastest))), ("Gems ever lifted", k.gems_ever.to_string()), ("Deeds", k.deeds.len().to_string()),
        ];
        // As high as the tallest of them, so that no hat stands in the words over it.
        let high = self.art.front.iter().map(|d| d[0].ay as f32).fold(0., f32::max) + 6.;
        let step = ((room.h - 19. - high - bh) / rows.len() as f32).clamp(12., 15.).floor();
        for (i, (a, b)) in rows.iter().enumerate() {
            let at = room.top(step);
            if i % 2 == 0 { pen.rect(at, [255, 255, 255, 9]); }
            pen.line(at.pad(6., 0.), Al::Left, a, DIM, On::Shade);
            pen.line(at.pad(6., 0.), Al::Right, b, TEXT, On::Shade);
        }
        room.top(5.);
        pen.line(room.top(11.), Al::Mid, "Who has made it out", DIM, On::Shade);
        let w = (room.w / 5.).floor().min(44.);
        let row = room.top(high);
        for (i, d) in Delver::ALL.iter().enumerate() {
            let out = k.escaped_as.contains(d);
            let x = (row.x + (row.w - w * 5.) / 2. + w * (i as f32 + 0.5)).round();
            pen.cut_to(pen.sheet.glow, r(x - 14., row.bottom() - 11., 28., 9.), if out { [255, 190, 110, 130] } else { [0, 0, 0, 190] });
            pen.sprite(self.art.front[i][0], x, row.bottom() - 6., if out { WHITE } else { [30, 27, 36, 255] });
            if out { pen.icon(Icon::Check, x + 7., row.bottom() - 11.); }
        }
        let (left, right) = halves(&mut room, bh);
        // The way out is lit first, so that whoever only presses on loses nothing.
        if self.button(pen, 0, left, "Back", true) { self.close(); }
        else if self.button(pen, 1, right, "Forget...", k.runs > 0) { (self.sure, self.village) = (true, false); self.nav.enter(0); }
        self.end_window(pen);
        if self.footer(ctx, pen, "", "Back") { self.close(); }
    }
}
/// Two buttons side by side along the foot of a page.
fn halves(room: &mut R, h: f32) -> (R, R) {
    let mut foot = room.foot(h);
    let half = ((foot.w - 10.) / 2.).floor();
    (foot.left(half), foot.foot_right(half))
}
