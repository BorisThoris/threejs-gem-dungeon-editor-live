//! The handbook: a page for every stuff in the bank, which fills in as the player meets it. Every word on it about what a
//! stuff does is read off its row and off the table of meetings, so it can never say anything that is not so.

use crate::draw::*;
use crate::icons::Icon;
use crate::lessons::{Lesson, wound};
use crate::nav::Id;
use crate::sheet::Nine;
use crate::ui::Ui;
use crate::*;
use gem_core::learn::Learnt;
use gem_core::wounds::Ail;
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
        Meet::Float => format!("{a} floats on {b}, and what burns still burns there."),
        Meet::Foul => format!("{a} spreads through {b} and fouls all of it."),
    }
}
/// What its row says of it.
fn traits(s: Stuff) -> String {
    let k = s.row();
    let mut t: Vec<&str> = vec![];
    if k.edge >= 8. { t.push("A blade is wasted on it."); } else if k.edge >= 3. { t.push("Turns a blade."); } else if k.edge >= 2. { t.push("Hard to cut."); } else if k.edge > 1. { t.push("A little tougher than flesh."); }
    if k.edge >= 2. && k.ball < k.edge * 0.75 { t.push("A ball does better."); }
    if k.cracks > 0 { t.push("Cracks under a heavy blow."); }
    if bank::carries(s) { t.push("Carries a charge."); }
    if bank::slick(s) { t.push("Slick underfoot."); }
    if bank::sears(s) { t.push("Sets light to what it touches."); }
    if k.tinder >= 0.8 { t.push("Burns at a touch."); } else if k.tinder > 0. { t.push("Burns."); } else if k.flow.is_none() && !bank::sears(s) { t.push("Does not burn."); }
    if let Some(g) = k.grows {
        if g.hush > 0. { t.push("Swallows footsteps."); }
        if g.light > 0 { t.push("Shines, on you as well."); }
        if g.holds { t.push("What lies in it lies still."); }
    }
    let mut t = t.join(" ");
    if let Some(h) = s.hone() { t += &format!(" As an edge: {}.", h.says); }
    t
}
/// The whole page, and how many of its meetings are still to be found out.
fn page(s: Stuff, known: &Learnt) -> (String, usize) {
    let mut text = traits(s);
    let mut left = 0;
    for (i, (a, b, _)) in MEETINGS.iter().enumerate().filter(|(_, m)| m.0 == s || m.1 == s) {
        if known.met.contains(&(*a, *b)) { text.push(' '); text.push_str(&fact(i)); } else { left += 1; }
    }
    (text, left)
}

impl Ui {
    pub(crate) fn handbook(&mut self, ctx: &Ctx, pen: &mut Pen) {
        if ctx.world.is_some() { self.scrim(ctx, pen, 0.6); } else { pen.rect(r(0., 0., ctx.w, ctx.h), crate::menus::NIGHT); }
        let known = &ctx.records.learnt;
        let mut room = self.window(ctx, pen, 580., 400., "Handbook");
        let count = format!("{} of {} stuffs seen, {} of {} ways they meet.", known.stuffs.len(), Stuff::ALL.len(), known.met.len(), MEETINGS.len());
        pen.line(room.top(11.), Al::Mid, &count, DIM, On::Shade);
        room.top(3.);
        let view = r(room.x, room.y, room.w - 6., room.h);
        let cols = if view.w > 420. { 2 } else { 1 };
        let cw = ((view.w - (cols - 1) as f32 * 8.) / cols as f32).floor();
        let tw = cw - 32.;
        let pages: Vec<Option<(String, usize)>> = Stuff::ALL.iter().map(|s| known.stuffs.contains(s).then(|| page(*s, known))).collect();
        // Those side by side are as tall as the wordier.
        let tall: Vec<f32> = pages.chunks(cols).map(|two| two.iter().map(|p| p.as_ref().map_or(0., |(t, left)| pen.height(t, tw) + if *left > 0 { LINE } else { 0. })).fold(0., f32::max) + 21.).collect();
        // Under the stuffs, what can be the matter with whoever goes down there.
        let stuffs = tall.iter().sum::<f32>();
        let ails: Vec<Option<&str>> = Ail::ALL.iter().map(|a| known.told(&Lesson::Hurt(*a).id()).then(|| wound(*a))).collect();
        let deep: Vec<f32> = ails.chunks(cols).map(|two| two.iter().map(|t| t.map_or(0., |t| pen.height(t, tw))).fold(0., f32::max) + 21.).collect();
        let full = stuffs + 16. + deep.iter().sum::<f32>();
        let off = self.scrolled(ctx, view, full);
        pen.clip = Some(view.moved(0., pen.dy));
        for (i, (s, p)) in Stuff::ALL.iter().zip(&pages).enumerate() {
            let y = tall[..i / cols].iter().sum::<f32>();
            let at = r(view.x + (i % cols) as f32 * (cw + 8.), view.y + y - off, cw, tall[i / cols] - 3.);
            let hit = self.nav.item(i as Id, at, Some(view));
            pen.nine(Nine::Slot, at, if p.is_some() { WHITE } else { [170, 170, 180, 255] });
            let mut t = r(at.x + 26., at.y + 4., tw, at.h - 4.);
            match p {
                Some((text, left)) => {
                    // Its colour on the floor, for what can lie there.
                    if let Some(rgb) = s.row().flow.map(|f| f.rgb).or(s.row().grows.map(|g| g.rgb)) { let b = r(at.x + 8., at.y + 5., 10., 8.); pen.rect(b, INK); pen.rect(b.inset(1.), [rgb[0], rgb[1], rgb[2], 255]); } else { pen.icon(Icon::Dot, at.x + 9., at.y + 6.); }
                    pen.line(t.top(11.), Al::Left, &crate::satchel::heading(s.row().name), GOLD, On::Shade);
                    let h = pen.height(text, tw);
                    pen.para(t.top(h), Al::Left, text, TEXT, On::Shade);
                    if *left > 0 { pen.line(t.top(LINE), Al::Left, if *left == 1 { "It does something else as well." } else { "It does other things as well." }, DIM, On::Shade); }
                }
                None => { pen.icon(Icon::Question, at.x + 10., at.y + 6.); pen.line(t.top(11.), Al::Left, "Not met yet", DIM, On::Shade); }
            }
            if hit.on { pen.nine(Nine::Focus, at, WHITE); }
        }
        let head = r(view.x, view.y + stuffs - off + 2., view.w, 11.);
        if head.bottom() > view.y && head.y < view.bottom() { pen.line(head, Al::Mid, "What a blow leaves on you", DIM, On::Shade); }
        for (i, (a, t)) in Ail::ALL.iter().zip(&ails).enumerate() {
            let y = stuffs + 16. + deep[..i / cols].iter().sum::<f32>();
            let at = r(view.x + (i % cols) as f32 * (cw + 8.), view.y + y - off, cw, deep[i / cols] - 3.);
            let hit = self.nav.item((Stuff::ALL.len() + i) as Id, at, Some(view));
            pen.nine(Nine::Slot, at, if t.is_some() { WHITE } else { [170, 170, 180, 255] });
            let mut l = r(at.x + 26., at.y + 4., tw, at.h - 4.);
            match t {
                Some(t) => { pen.icon(crate::strip::ail_look(*a).0, at.x + 10., at.y + 6.); pen.line(l.top(11.), Al::Left, a.name(), GOLD, On::Shade); pen.para(l, Al::Left, t, TEXT, On::Shade); }
                None => { pen.icon(Icon::Question, at.x + 10., at.y + 6.); pen.line(l.top(11.), Al::Left, "Not had yet", DIM, On::Shade); }
            }
            if hit.on { pen.nine(Nine::Focus, at, WHITE); }
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);
        self.end_window(pen);
        if self.footer(ctx, pen, "", "Back") { self.close(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_says_what_was_found_out_and_owns_up_to_the_rest() {
        let mut known = Learnt::default();
        let rows = |s: Stuff| MEETINGS.iter().filter(|m| m.0 == s || m.1 == s).count();
        for s in Stuff::ALL { assert_eq!(page(s, &known).1, rows(s)); assert!(!traits(s).is_empty(), "nothing to say about {s:?}"); }
        for (i, (a, b, _)) in MEETINGS.iter().enumerate() {
            for s in [*a, *b] { assert!(!page(s, &known).0.contains(&fact(i)), "{s:?} gives it away"); }
            known.met.push((*a, *b));
            for s in [*a, *b] { assert!(page(s, &known).0.contains(&fact(i)), "{s:?}"); }
        }
        for s in Stuff::ALL { assert_eq!(page(s, &known).1, 0); }
    }
}
