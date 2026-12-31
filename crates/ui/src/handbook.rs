//! The handbook: every stuff and every creature by name on one side, and the page of the one that is lit on the other. What
//! is on a page is `pages`' business; this has the words for what a row of the bank says. What has not been met has no row
//! and is not counted: there is no telling from here how much there is.

use crate::draw::*;
use crate::icons::Icon;
use crate::nav::Id;
use crate::sheet::Nine;
use crate::pages::{Page, Topic};
use crate::ui::Ui;
use crate::*;
use gem_core::codex::Trait;
use gem_core::gods::God;
use gem_core::learn::Learnt;
use gem_core::tries::MOBS;
use gem_core::wounds::Ail;
use gem_matter::{Stuff, bank};

pub use gem_matter::bank::{fact, name};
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
    // What burns only in the air is told of with the air.
    t.retain(|t| t.0 != Trait::Fire || t.0.of(s));
    if let Some(g) = k.grows {
        if g.hush > 0. { t.push((Trait::Hushes, "Swallows footsteps.")); }
        if g.light > 0 { t.push((Trait::Shines, "Shines, on you as well.")); }
        if g.holds { t.push((Trait::Stills, "What lies in it lies still.")); }
    }
    if Trait::Heaps.of(s) { t.push((Trait::Heaps, "Lies in a heap, and slides where that is too steep.")); }
    if Trait::Runs.of(s) { t.push((Trait::Runs, "Runs, and lies in pools.")); }
    let mut t: Vec<(Trait, String)> = t.into_iter().map(|(k, w)| (k, w.into())).collect();
    if let Some((_, into)) = k.warmth.melts { t.push((Trait::Melts, format!("Warm, it is {}.", name(into)))); }
    if let Some((_, into)) = k.warmth.freezes { t.push((Trait::Freezes, format!("Cold enough, it is {}.", name(into)))); }
    if let Some((_, _, into)) = k.warmth.bakes { t.push((Trait::Bakes, format!("A long fire makes {} of it.{}", name(into), if bank::rests(s).is_some() { " Wet, it bursts." } else { "" }))); }
    if let Some(a) = k.airs {
        let does = [(a.hides >= 0.5, "hides things"), (a.chokes >= 0.3, "chokes"), (a.scalds > 0., "scalds"), (a.fuel > 0., "burns all at once")].into_iter().filter(|d| d.0).map(|d| d.1);
        let lies = if a.rises > 0.6 { "rises" } else if a.rises < 0.2 { "lies low" } else { "hangs in the air" };
        t.push((Trait::Airs, format!("As {} it {}.", a.name, std::iter::once(lies).chain(does).collect::<Vec<_>>().join(", "))));
    }
    // What the air of it is has a page of its own.
    if let Some(v) = bank::fumes(s).filter(|v| *v != s) { t.push((Trait::Airs, format!("Over a fire it goes up as {}.", v.row().airs.map_or(name(v), |a| a.name)))); }
    if let Some(h) = s.hone() { t.push((Trait::Hones, format!("As an edge: {}.", h.says))); }
    t
}

/// The parts of it: stuffs, creatures, what a blow leaves on whoever takes it, the patterns one has cast, and those who are a law of the world.
/// A pattern is known all at once.
const TABS: Id = 900;
const PARTS: [&str; 5] = ["Stuffs", "Creatures", "Wounds", "Runes", "Gods"];
/// The last of them is not there at all until there is something in it: nobody is told that there are any.
const GODS: usize = 4;
#[derive(Default)]
pub struct Codex { part: usize, sel: [usize; 5], /// The page that is up, and for whom and how much knowledge it was written.
    page: Option<((Topic, [usize; 9]), Page)>, /// How far one has read on in a page that does not go in at once.
    turn: usize, /// Looked at since this began, for where the records are not kept.
    read: Vec<String> }
fn topics(part: usize) -> Vec<Topic> {
    match part { 0 => Stuff::ALL.into_iter().filter(|s| gem_core::codex::there(*s)).map(Topic::Stuff).collect(), 1 => MOBS.into_iter().filter(|k| gem_core::codex::has_page(*k)).map(Topic::Beast).collect(), GODS => God::ALL.iter().map(|g| Topic::God(*g)).collect(), 2 => Ail::ALL.map(Topic::Ail).to_vec(), _ => vec![] }
}
/// Those of a part that the player has met.
fn met(part: usize, known: &Learnt) -> Vec<Topic> { topics(part).into_iter().filter(|t| t.known(known)).collect() }
/// Said while a part has nothing in it.
const EMPTY: [&str; 3] = [
    "Whatever you see lying, running or growing down there gets a page here. What it does goes on the page once you have seen it do it.",
    "Whoever you come across gets a page here. What they are made of, and what they cannot do without, you find out as you deal with them.",
    "Whatever a blow, a fire or the cold leaves on you gets a page here: what it does to you, and what helps.",
];
const ROW: f32 = 17.;
const GAP: f32 = 4.;
/// Between two lines of a page.
fn gap(h: f32) -> f32 { if h < 270. { 1. } else { GAP } }

impl Ui {
    pub(crate) fn handbook(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        if ctx.world.is_some() { self.scrim(ctx, pen, 0.6); } else { pen.night(ctx.w, ctx.h); }
        let known = &ctx.records.learnt;
        let mut room = self.window(ctx, pen, 580., 400., "Handbook");
        let wide = room.w > 420. || low(ctx);
        let new = |c: &Codex, t: Topic| !known.told(&t.id()) && !c.read.contains(&t.id());

        let tabs = room.top(19.);
        room.top(GAP);
        let patterns = ctx.records.patterns();
        let parts = if met(GODS, known).is_empty() { GODS } else { PARTS.len() };
        if self.codex.part >= parts { self.codex.part = 0; }
        let each = ((tabs.w - 6. * (parts - 1) as f32) / parts as f32).floor();
        for (i, what) in PARTS.into_iter().enumerate().take(parts) {
            let at = r(tabs.x + i as f32 * (each + 6.), tabs.y, each, 18.);
            let hit = self.nav.item(TABS + i as Id, at, None);
            let mine = self.codex.part == i;
            let all = if i == 3 { vec![] } else { met(i, known) };
            pen.nine(if mine { Nine::ButtonOn } else { Nine::Button }, at, WHITE);
            if pen.contrast { pen.rect(at.inset(2.), if mine { [70, 46, 0, 255] } else { INK }); }
            if hit.on { self.brackets(pen, at); }
            // Where there is no room for the count there is for the name.
            let count = format!("{what}, {}", if i == 3 { patterns.len() } else { all.len() });
            pen.line(at.pad(8., 5.), Al::Mid, if pen.width(&count) > at.w - 34. { what } else { &count }, if mine { PALE } else { DIM }, On::Shade);
            if all.iter().any(|t| new(&self.codex, *t)) { pen.icon(Icon::Star, at.right() - 16., at.y + 5.); }
            // Keys turn to it by lighting it; a pointer has to press.
            if (hit.go || hit.on && !self.nav.pointing) && !mine { self.codex.part = i; self.nav.sounds.push(1); (self.scroll, self.scroll_to) = (0., 0.); }
        }

        let part = self.codex.part;
        if part == 3 {
            self.patterns(ctx, pen, room, &patterns);
            self.end_window(pen);
            if self.footer(ctx, pen, "", "Back") { self.close(); }
            return;
        }
        let all = met(part, known);
        if all.is_empty() {
            pen.nine(Nine::Slot, room, WHITE);
            pen.para(room.pad(8., 7.), Al::Left, EMPTY[part], DIM, On::Shade);
            self.end_window(pen);
            if self.footer(ctx, pen, "", "Back") { self.close(); }
            return;
        }
        let side = if wide { room.left(if low(ctx) { 98. } else { 150. }) } else { room.top((room.h * 0.36).round()) };
        if wide { room.left(8.); } else { room.top(6.); }
        let view = r(side.x, side.y, side.w - 6., side.h);
        let cols = if wide { 1 } else { 2 };
        let cw = ((view.w - (cols - 1) as f32 * 4.) / cols as f32).floor();
        let full = all.len().div_ceil(cols) as f32 * ROW;
        let off = self.scrolled(ctx, view, full);
        pen.clip = Some(view.moved(0., pen.dy));
        for (i, t) in all.iter().enumerate() {
            let at = r(view.x + (i % cols) as f32 * (cw + 4.), view.y + (i / cols) as f32 * ROW - off, cw, ROW - 2.);
            let (hit, was) = (self.nav.item(i as Id, at, Some(view)), self.codex.sel[part]);
            if hit.on && (!self.nav.pointing || ctx.press.pointer.is_none() || hit.go || hit.held) { self.codex.sel[part] = i; }
            // Chosen again, a long page is read on.
            if hit.go { self.nav.sounds.push(1); if was == i { self.codex.turn += 1; } }
            let up = self.codex.sel[part] == i;
            pen.nine(Nine::Slot, at, WHITE);
            if let Topic::Stuff(s) = t { dab(pen, at.x + 5., at.y + 4., *s); } else if let Topic::Ail(a) = t { pen.icon(crate::strip::ail_look(*a).0, at.x + 6., at.y + 4.); } else { pen.icon(Icon::Dot, at.x + 6., at.y + 4.); }
            pen.line(r(at.x + 19., at.y + 4., at.w - 32., 9.), Al::Left, &t.name(), if up { GOLD } else { TEXT }, On::Shade);
            if new(&self.codex, *t) { pen.icon(Icon::Star, at.right() - 12., at.y + 3.); }
            if up { pen.nine(Nine::Focus, at, WHITE); }
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);

        let t = all[self.codex.sel[part].min(all.len() - 1)];
        // Seen with the page open is looked at.
        if new(&self.codex, t) { self.codex.read.push(t.id()); acts.push(Action::Told(t.id())); }
        pen.nine(Nine::Slot, room, WHITE);
        let long = self.codex_page(ctx, pen, room.pad(8., 7.), t);
        self.end_window(pen);
        if self.footer(ctx, pen, if long { "Read on" } else { "" }, "Back") { self.close(); }
    }

    fn patterns(&mut self, ctx: &Ctx, pen: &mut Pen, room: R, learned: &[(&str, String)]) {
        pen.nine(Nine::Slot, room, WHITE);
        let mut view = room.pad(9., 7.);
        if learned.is_empty() {
            pen.para(view, Al::Left, "Named patterns appear here when you cast them. Open Arms and runes in the satchel to choose what happens first and what follows.", DIM, On::Shade);
            return;
        }
        view.w -= 6.;
        let full = learned.iter().map(|(_, text)| 22. + pen.height(text, view.w)).sum();
        let mut y = view.y - self.scrolled(ctx, view, full);
        pen.clip = Some(view.moved(0., pen.dy));
        for (i, (name, text)) in learned.iter().enumerate() {
            let h = pen.height(text, view.w);
            let at = r(view.x, y, view.w, h + 18.);
            let hit = self.nav.item(i as Id, at, Some(view));
            pen.line(r(at.x, y, at.w, 12.), Al::Left, name, if hit.on { PALE } else { GOLD }, On::Shade);
            pen.para(r(at.x, y + 13., at.w, h), Al::Left, text, TEXT, On::Shade);
            y += 22. + h;
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);
    }

    /// Says whether it does not go in at once.
    fn codex_page(&mut self, ctx: &Ctx, pen: &mut Pen, mut room: R, t: Topic) -> bool {
        let known = &ctx.records.learnt;
        let key = (t, known.size());
        if self.codex.page.as_ref().is_none_or(|p| p.0 != key) { if self.codex.page.as_ref().is_none_or(|p| p.0.0 != t) { self.codex.turn = 0; } self.codex.page = Some((key, t.page(known))); }
        let Some((_, page)) = &self.codex.page else { return false };
        if let Topic::Beast(k) = t {
            let b = room.left(figures::W as f32);
            pen.rect(r(b.x, b.y, b.w, figures::H as f32), fade(INK, 0.55));
            for (x, y, n, c) in figures::portrait(k) { pen.rect(r(b.x + *x as f32, b.y + *y as f32, *n as f32, 1.), [c[0], c[1], c[2], 255]); }
            room.left(8.);
        }
        let mut head = room.top(13.);
        if let Topic::Stuff(s) = t { dab(pen, head.x, head.y, s); head.left(14.); }
        if let Topic::Ail(a) = t { pen.icon(crate::strip::ail_look(a).0, head.x, head.y); head.left(12.); }
        pen.line(head, Al::Left, &t.name(), GOLD, On::Shade);
        room.top(2.);
        let turns = turns(pen, t, page, room.w, room.h, gap(ctx.h));
        if turns.len() > 1 {
            pen.line(head, Al::Right, "More", DIM, On::Shade);
            for (l, first) in &turns[self.codex.turn % turns.len()] { pen.line(room.top(LINE), Al::Left, l, if *first { DIM } else { TEXT }, On::Shade); }
            return true;
        }
        for (i, p) in page.says.iter().enumerate() {
            let h = pen.height(p, room.w);
            pen.para(room.top(h), Al::Left, p, if i == 0 && matches!(t, Topic::Stuff(_)) && p.starts_with("Found") { DIM } else { TEXT }, On::Shade);
            room.top(gap(ctx.h));
        }
        if page.more { pen.line(room.top(LINE), Al::Left, more(t, page), DIM, On::Shade); }
        false
    }
}
/// What a page ends with while there is more to it.
fn more(t: Topic, page: &Page) -> &'static str { if page.says.is_empty() { "You have seen it, and not yet seen it do anything." } else if matches!(t, Topic::Stuff(_)) { "It does other things as well." } else { "There is more to find out about it." } }
/// The lines of a page, as many at a time as go in: one lot, if it all does. And whether they say where it is found.
fn turns<'a>(pen: &Pen, t: Topic, page: &'a Page, w: f32, h: f32, gap: f32) -> Vec<Vec<(&'a str, bool)>> {
    let says = || page.says.iter().map(|s| s.as_str()).chain(page.more.then(|| more(t, page)));
    if says().map(|p| pen.height(p, w) + gap).sum::<f32>() - gap <= h { return vec![vec![]]; }
    let mut all = vec![];
    for (i, p) in says().enumerate() { pen.wrap(p, w, |l| all.push((l, i == 0 && matches!(t, Topic::Stuff(_)) && p.starts_with("Found")))); }
    all.chunks((h / LINE) as usize).map(|c| c.to_vec()).collect()
}
/// Its colour, in ink.
fn dab(pen: &mut Pen, x: f32, y: f32, s: Stuff) { let c = figures::colour(s); let b = r(x, y, 10., 8.); pen.rect(b, FAINT); pen.rect(b.inset(1.), [c[0], c[1], c[2], 255]); }

#[cfg(test)]
mod tests {
    use super::*;

    /// A page nobody can ever come by would be a promise nobody keeps.
    #[test]
    fn whoever_only_the_lab_has_is_not_in_the_book() {
        let all = topics(1);
        assert!(!all.contains(&Topic::Beast(gem_core::map::MobKind::Draft)) && all.contains(&Topic::Beast(gem_core::map::MobKind::Wick)));
    }

    /// With everything there is to know on it, the longest page still ends inside its frame, wherever it is drawn.
    #[test]
    fn a_full_page_fits() {
        let mut all = gem_core::learn::Learnt::everything();
        for a in Stuff::ALL { for b in Stuff::ALL { all.still.push((a, b)); } }
        let mut bad = vec![];
        for (w, h) in crate::tests::SIZES {
            // As `handbook` cuts it up.
            let (iw, ih) = ((w - 8.).min(580.) - 24., (h - crate::ui::FOOT - 6.).min(400.) - 18. - 27. - 19. - GAP);
            let (pw, ph) = if iw > 420. { (iw - 158., ih) } else if h < 270. { (iw - 106., ih) } else { (iw, ih - (ih * 0.36).round() - 6.) };
            let mut quads = vec![];
            let pen = Pen::new(&mut quads, false);
            for t in (0..PARTS.len()).flat_map(topics) {
                let tw = pw - 16. - if matches!(t, Topic::Beast(_)) { figures::W as f32 + 8. } else { 0. };
                let p = t.page(&all);
                let tall = 15. + p.says.iter().map(|s| pen.height(s, tw) + gap(h)).sum::<f32>() + LINE;
                // In large type a long one is read in two turns, and no word of it is lost.
                if h < 270. {
                    let all = super::turns(&pen, t, &p, tw, ph - 29., gap(h));
                    let words = |s: &str| s.split_whitespace().count();
                    if all.len() > 2 || all.len() > 1 && all.iter().flatten().map(|l| words(l.0)).sum::<usize>() != p.says.iter().map(|s| words(s)).sum::<usize>() { bad.push(format!("{t:?} at {w}x{h} takes {} turns: {all:?}", all.len())); }
                }
                else if tall > ph - 14. { bad.push(format!("{t:?} at {w}x{h}: {tall} in {}: {:?}", ph - 14., p.says)); }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
