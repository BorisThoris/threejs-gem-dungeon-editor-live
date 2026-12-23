//! The handbook: every stuff and every creature by name on one side, and the page of the one that is lit on the other. What
//! is on a page is `pages`' business; this has the words for what a row of the bank says.

use crate::draw::*;
use crate::icons::Icon;
use crate::nav::Id;
use crate::sheet::Nine;
use crate::pages::{Page, Topic};
use crate::ui::Ui;
use crate::*;
use gem_core::codex::Trait;
use gem_core::tries::MOBS;
use gem_matter::{Meet, Stuff, bank::{self, MEETINGS}};

/// Open fire goes by `Ember` in the table, and by its own name everywhere else.
pub fn name(s: Stuff) -> &'static str { if s == Stuff::Ember { "fire" } else { s.row().name } }
/// A row of the table, as a sentence.
pub fn fact(i: usize) -> String {
    let (a, b, how) = MEETINGS[i];
    let (a, b) = (crate::satchel::heading(name(a)), name(b));
    match how {
        Meet::Quench => format!("{a} puts out {b}."),
        Meet::Light => format!("{a} takes {b}."),
        Meet::Set(into) => format!("{a} sets hard in {b}, as {}.", name(into)),
        Meet::Eat => format!("{a} eats {b}."),
        Meet::Temper => format!("{a}, hot, goes cold and brittle in {b}."),
        Meet::Melt => format!("{a} melts by {b}."),
        Meet::Feed => format!("{a} grows on {b}."),
        Meet::Sicken => format!("{a} gets into {b}, and goes on harming it."),
        Meet::Mend => format!("{a} closes {b}."),
        Meet::Cure => format!("{a} is spent on {b}, and undoes it."),
        Meet::Flash => format!("{a} goes off at {b}, all at once."),
        Meet::Wake => format!("{a} goes back to its shape by {b}."),
        Meet::Draw => format!("{a} draws {b} to it."),
        Meet::Float => format!("{a} floats on {b}, and what burns still burns there."),
        Meet::Foul => format!("{a} spreads through {b} and fouls all of it."),
    }
}
/// What its row says of it, each sentence with what has to have been seen before it is said.
pub fn says(s: Stuff) -> Vec<(Trait, String)> {
    let k = s.row();
    let mut t: Vec<(Trait, &str)> = vec![];
    if k.warmth.melts.is_some() { t.push((Trait::Blade, "Breaks under a blow.")); } else if k.edge >= 8. { t.push((Trait::Blade, "A blade is wasted on it.")); } else if k.edge >= 3. { t.push((Trait::Blade, "Turns a blade.")); } else if k.edge >= 2. { t.push((Trait::Blade, "Hard to cut.")); } else if k.edge > 1. { t.push((Trait::Blade, "A little tougher than flesh.")); }
    if k.edge >= 2. && k.ball < k.edge * 0.75 { t.push((Trait::Ball, "A ball does better.")); }
    if k.cracks > 0 { t.push((Trait::Cracks, "Cracks under a heavy blow.")); }
    if bank::carries(s) { t.push((Trait::Carries, "Carries a charge.")); }
    if bank::slick(s) { t.push((Trait::Slick, "Slick underfoot.")); }
    if bank::sears(s) { t.push((Trait::Sears, "Sets light to what it touches.")); }
    if k.tinder >= 0.8 { t.push((Trait::Fire, "Burns at a touch.")); } else if k.tinder > 0. { t.push((Trait::Fire, "Burns.")); } else if k.flow.is_none() && !bank::sears(s) { t.push((Trait::Fire, "Does not burn.")); }
    if let Some(g) = k.grows {
        if g.hush > 0. { t.push((Trait::Hushes, "Swallows footsteps.")); }
        if g.light > 0 { t.push((Trait::Shines, "Shines, on you as well.")); }
        if g.holds { t.push((Trait::Stills, "What lies in it lies still.")); }
    }
    if Trait::Runs.of(s) { t.push((Trait::Runs, "Runs, and lies in pools.")); }
    let mut t: Vec<(Trait, String)> = t.into_iter().map(|(k, w)| (k, w.into())).collect();
    if let Some((_, into)) = k.warmth.melts { t.push((Trait::Melts, format!("Warm, it is {}.", name(into)))); }
    if let Some((_, into)) = k.warmth.freezes { t.push((Trait::Freezes, format!("Cold enough, it is {}.", name(into)))); }
    if let Some(h) = s.hone() { t.push((Trait::Hones, format!("As an edge: {}.", h.says))); }
    t
}

/// The two parts of it.
const TABS: Id = 900;
#[derive(Default)]
pub struct Codex { beasts: bool, sel: [usize; 2], /// The page that is up, and for whom and how much knowledge it was written.
    page: Option<((Topic, [usize; 7]), Page)>, /// Looked at since this began, for where the records are not kept.
    read: Vec<String> }
fn topics(beasts: bool) -> Vec<Topic> { if beasts { MOBS.map(Topic::Beast).to_vec() } else { Stuff::ALL.into_iter().filter(|s| gem_core::codex::there(*s)).map(Topic::Stuff).collect() } }
const ROW: f32 = 17.;
const GAP: f32 = 4.;

impl Ui {
    pub(crate) fn handbook(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        if ctx.world.is_some() { self.scrim(ctx, pen, 0.6); } else { pen.rect(r(0., 0., ctx.w, ctx.h), crate::menus::NIGHT); }
        let known = &ctx.records.learnt;
        let mut room = self.window(ctx, pen, 580., 400., "Handbook");
        let wide = room.w > 420.;
        let new = |c: &Codex, t: Topic| t.known(known) && !known.told(&t.id()) && !c.read.contains(&t.id());

        let tabs = room.top(19.);
        room.top(GAP);
        let half = ((tabs.w - 6.) / 2.).floor();
        for (i, what) in ["Stuffs", "Creatures"].into_iter().enumerate() {
            let at = r(tabs.x + i as f32 * (half + 6.), tabs.y, half, 18.);
            let hit = self.nav.item(TABS + i as Id, at, None);
            let mine = self.codex.beasts == (i == 1);
            let all = topics(i == 1);
            pen.nine(if mine { Nine::ButtonOn } else { Nine::Button }, at, WHITE);
            if pen.contrast { pen.rect(at.inset(2.), if mine { [70, 46, 0, 255] } else { INK }); }
            if hit.on { self.brackets(pen, at); }
            pen.line(at.pad(8., 5.), Al::Mid, &format!("{what}, {} of {}", all.iter().filter(|t| t.known(known)).count(), all.len()), if mine { PALE } else { DIM }, On::Shade);
            if all.iter().any(|t| new(&self.codex, *t)) { pen.icon(Icon::Star, at.right() - 16., at.y + 5.); }
            // Keys turn to it by lighting it; a pointer has to press.
            if (hit.go || hit.on && !self.nav.pointing) && !mine { self.codex.beasts = i == 1; self.nav.sounds.push(1); (self.scroll, self.scroll_to) = (0., 0.); }
        }

        let all = topics(self.codex.beasts);
        let part = self.codex.beasts as usize;
        let side = if wide { room.left(150.) } else { room.top((room.h * 0.36).round()) };
        if wide { room.left(8.); } else { room.top(6.); }
        let view = r(side.x, side.y, side.w - 6., side.h);
        let cols = if wide { 1 } else { 2 };
        let cw = ((view.w - (cols - 1) as f32 * 4.) / cols as f32).floor();
        let full = all.len().div_ceil(cols) as f32 * ROW;
        let off = self.scrolled(ctx, view, full);
        pen.clip = Some(view.moved(0., pen.dy));
        for (i, t) in all.iter().enumerate() {
            let at = r(view.x + (i % cols) as f32 * (cw + 4.), view.y + (i / cols) as f32 * ROW - off, cw, ROW - 2.);
            let hit = self.nav.item(i as Id, at, Some(view));
            if hit.on && (!self.nav.pointing || ctx.press.pointer.is_none() || hit.go || hit.held) { self.codex.sel[part] = i; }
            if hit.go { self.nav.sounds.push(1); }
            let known = t.known(known);
            let up = self.codex.sel[part] == i;
            pen.nine(Nine::Slot, at, if known { WHITE } else { [170, 170, 180, 255] });
            if let (true, Topic::Stuff(s)) = (known, t) { dab(pen, at.x + 5., at.y + 4., *s); } else { pen.icon(if known { Icon::Dot } else { Icon::Question }, at.x + 6., at.y + 4.); }
            pen.line(r(at.x + 19., at.y + 4., at.w - 32., 9.), Al::Left, &if known { t.name() } else { "Not met yet".into() }, if !known { FAINT } else if up { GOLD } else { TEXT }, On::Shade);
            if new(&self.codex, *t) { pen.icon(Icon::Star, at.right() - 12., at.y + 3.); }
            if up { pen.nine(Nine::Focus, at, WHITE); }
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);

        let t = all[self.codex.sel[part].min(all.len() - 1)];
        // Seen with the page open is looked at.
        if new(&self.codex, t) { self.codex.read.push(t.id()); acts.push(Action::Told(t.id())); }
        pen.nine(Nine::Slot, room, WHITE);
        self.codex_page(ctx, pen, room.pad(8., 7.), t);
        self.end_window(pen);
        if self.footer(ctx, pen, "", "Back") { self.close(); }
    }

    fn codex_page(&mut self, ctx: &Ctx, pen: &mut Pen, mut room: R, t: Topic) {
        let known = &ctx.records.learnt;
        if !t.known(known) {
            pen.line(room.top(LINE), Al::Left, "Not met yet", DIM, On::Shade);
            room.top(GAP);
            let what = if matches!(t, Topic::Stuff(_)) { "Whatever you see lying, running or growing down there has a page here. What it does goes on the page once you have seen it do it." } else { "Whoever you come across has a page here. What they are made of, and what they cannot do without, you find out as you deal with them." };
            pen.para(room, Al::Left, what, FAINT, On::Shade);
            return;
        }
        let key = (t, known.size());
        if self.codex.page.as_ref().is_none_or(|p| p.0 != key) { self.codex.page = Some((key, t.page(known))); }
        let Some((_, page)) = &self.codex.page else { return };
        if let Topic::Beast(k) = t {
            let b = room.left(figures::W as f32);
            pen.rect(r(b.x, b.y, b.w, figures::H as f32), fade(INK, 0.55));
            for (x, y, n, c) in figures::portrait(k) { pen.rect(r(b.x + *x as f32, b.y + *y as f32, *n as f32, 1.), [c[0], c[1], c[2], 255]); }
            room.left(8.);
        }
        let mut head = room.top(13.);
        if let Topic::Stuff(s) = t { dab(pen, head.x, head.y, s); head.left(14.); }
        pen.line(head, Al::Left, &t.name(), GOLD, On::Shade);
        room.top(2.);
        for (i, p) in page.says.iter().enumerate() {
            let h = pen.height(p, room.w);
            pen.para(room.top(h), Al::Left, p, if i == 0 && matches!(t, Topic::Stuff(_)) && p.starts_with("Found") { DIM } else { TEXT }, On::Shade);
            room.top(GAP);
        }
        if page.more { pen.line(room.top(LINE), Al::Left, if page.says.is_empty() { "You have seen it, and not yet seen it do anything." } else if matches!(t, Topic::Stuff(_)) { "It does other things as well." } else { "There is more to find out about it." }, DIM, On::Shade); }
    }
}
/// Its colour, in ink.
fn dab(pen: &mut Pen, x: f32, y: f32, s: Stuff) { let c = figures::colour(s); let b = r(x, y, 10., 8.); pen.rect(b, FAINT); pen.rect(b.inset(1.), [c[0], c[1], c[2], 255]); }

#[cfg(test)]
mod tests {
    use super::*;

    /// With everything there is to know on it, the longest page still ends inside its frame, wherever it is drawn.
    #[test]
    fn a_full_page_fits() {
        let all = gem_core::learn::Learnt::everything();
        for (w, h) in crate::tests::SIZES {
            // As `handbook` cuts it up.
            let (iw, ih) = ((w - 8.).min(580.) - 24., (h - crate::ui::FOOT - 6.).min(400.) - 18. - 27. - 19. - GAP);
            let (pw, ph) = if iw > 420. { (iw - 158., ih) } else { (iw, ih - (ih * 0.36).round() - 6.) };
            let mut quads = vec![];
            let pen = Pen::new(&mut quads, false);
            for t in topics(false).into_iter().chain(topics(true)) {
                let tw = pw - 16. - if matches!(t, Topic::Beast(_)) { figures::W as f32 + 8. } else { 0. };
                let p = t.page(&all);
                let tall = 15. + p.says.iter().map(|s| pen.height(s, tw) + GAP).sum::<f32>() + LINE;
                assert!(tall <= ph - 14., "{t:?} at {w}x{h}: {tall} in {}: {:?}", ph - 14., p.says);
            }
        }
    }
}
