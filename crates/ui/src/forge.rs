//! The table at a forge, an anvil or lit coals: what has been gathered, what each of it would make of the blade in hand,
//! against what is on it now, and whatever else there is to do there. `World::bench` says what that is; nothing here
//! decides anything, and what is chosen is only asked for.

use crate::draw::*;
use crate::icons::Icon;
use crate::nav::Id;
use crate::satchel::heading;
use crate::sheet::Nine;
use crate::ui::Ui;
use crate::*;
use gem_core::craft::{Bench, Job, Work, edge_rgb};
use gem_core::tuning::craft::{EDGE_BURNS, EDGE_TAKES};
use gem_core::tuning::gear::MENDS_AT;
use gem_matter::{Stuff, bank::Hone};

/// Which row is looked at: the last that was lit, so that a finger may go from it to the button.
#[derive(Default)]
pub struct Forge { look: usize }
const DO: Id = 40;

/// The picture of a stuff, so that nobody has to go by its colour.
pub fn sign(s: Stuff) -> Icon {
    match s { Stuff::Iron => Icon::StuffIron, Stuff::Bone => Icon::StuffBone, Stuff::Wood => Icon::StuffWood, Stuff::Stone => Icon::StuffStone, Stuff::Gem => Icon::StuffGem, Stuff::Oil => Icon::Drop, Stuff::Bile => Icon::Bile, _ => Icon::StuffOther }
}

/// What a blade does, in numbers: as it is, or as it would be.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Does { harm: f32, pace: f32, bite: f32, lasts: f32 }
/// By the rules of `sim`: so much harm a blow, and so many blows a second against the bare blade.
fn does(w: &World, h: &Hone) -> Does { let i = w.player.holds(); Does { harm: (i.damage + h.cuts) as f32 / i.damage.max(1) as f32, pace: (i.windup + i.recovery) / (i.windup + i.recovery * h.heft), bite: h.bite, lasts: 1. / h.chips.max(0.1) } }
fn now(w: &World) -> Does {
    let p = &w.player;
    p.gear.bound.hone(p.weapon).map_or(Does { harm: 1., pace: 1., bite: p.gear.keen(p.weapon), lasts: 1. }, |h| does(w, h))
}
/// What else there is to an edge, said out loud.
fn besides(s: Stuff, h: &Hone) -> String {
    let mut t: Vec<String> = vec![];
    if h.blunt { t.push("Lands like a hammer.".into()); }
    if h.shatters { t.push("One hard blow on iron and it is gone.".into()); }
    if s.row().tinder > 0. { t.push(format!("Set alight, it burns {:.1} times as long.", 1. + EDGE_BURNS * s.row().tinder)); }
    t.join(" ")
}
fn on_now(w: &World) -> String {
    let p = &w.player;
    let name = p.holds().name;
    if p.weapon.info().balls > 0 { return format!("{name}: it has no edge"); }
    match p.gear.bound.edges[p.weapon as usize] {
        Some(e) => format!("{name}: {}, {} of {EDGE_TAKES} left", e.stuff.row().name, e.left),
        None => format!("{name}: {} iron, {}", { let t = p.gear.temper(p.weapon); if t.hard() { "hard" } else if t.tough() { "tough" } else { "bare" } }, match p.gear.dull[p.weapon as usize] { d if d <= 0. => "keen", d if d < MENDS_AT => "nicked", _ => "going blunt" }),
    }
}
fn label(j: &Job) -> String { match j.work { Work::Mend { what, .. } => format!("Mend {what}"), Work::Bind(s) => heading(s.row().name), Work::Snuff => "Snuff the brazier".into(), Work::Mould(s) => format!("Arm of {}", s.row().name), Work::Heat => "Hand in the coals".into(), Work::Glow => "Hold the blade in the fire".into() } }

impl Ui {
    /// The game asks which: it is about to hold still, and the next frame shows the table.
    pub fn open_forge(&mut self) { self.direct = Some(crate::ui::Screen::Forge); }

    pub(crate) fn forge(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        let Some(Bench { coals, jobs }) = w.bench() else { return self.leave(acts) };
        self.scrim(ctx, pen, 0.62);
        let tall = ctx.w < 460.;
        let touch = ctx.device == Device::Touch;
        let bh = self.thumb(ctx, 18.);
        let mut room = self.window(ctx, pen, 520., match (tall, touch) { (true, false) => 460., (false, false) => 290., _ => ctx.h }, if coals { "At the brazier" } else { "At the anvil" });
        let top = room.top(13.);
        pen.line(top, Al::Mid, &on_now(w), TEXT, On::Shade);
        room.top(2.);
        // Under a finger as tall as there is room for: a row is only looked at, and it is the button that has to be hit.
        let most = if touch { self.thumb(ctx, 0.) + 2. } else if tall { 24. } else { 26. };
        let step = ((room.h - if tall { 150. + bh } else { 4. }) / jobs.len() as f32).min(most).max(20.).floor();
        let (list, mut side) = if tall { let l = room.top(step * jobs.len() as f32 + 4.); (l, room) } else { let l = room.left((room.w * 0.47).round()); room.left(8.); (l, room) };

        // Where a phone lies down there may be more of them than there is room for.
        let full = step * jobs.len() as f32;
        let off = self.scrolled(ctx, list, full);
        let clip = (full > list.h).then_some(list);
        pen.clip = clip.map(|l| l.moved(0., pen.dy));
        let mut chosen = None;
        for (i, j) in jobs.iter().enumerate() {
            // Where there are many, no gap between them: a row is never too low for a finger.
            let at = r(list.x, list.y + i as f32 * step - off, list.w, if step < 22. { step } else { step - 2. });
            let hit = self.nav.item(i as Id, at, clip);
            // All of it is there already: no fault, and nothing to do.
            let on = matches!(j.work, Work::Bind(s) if w.player.gear.bound.edges[w.player.weapon as usize].is_some_and(|e| e.stuff == s && e.left >= EDGE_TAKES));
            let live = j.can.is_ok();
            pen.nine(Nine::Slot, at, if live { WHITE } else { [170, 170, 180, 255] });
            let icon = match j.work { Work::Mend { .. } => Icon::Hammer, Work::Bind(s) => sign(s), Work::Snuff => Icon::HeatOff, Work::Mould(s) => sign(s), Work::Heat => Icon::Hammer, Work::Glow => Icon::HeatOn };
            pen.icon_mid(icon, r(at.x + 4., at.y, 13., at.h), WHITE);
            // How much there is of it, against what it takes: a bar with its end marked, and the same in figures.
            let have = match j.work { Work::Bind(s) => Some((w.to_hand(s) as f32, EDGE_TAKES as f32, edge_rgb(s))), Work::Mend { takes, .. } => Some((w.player.ether, takes as f32, [116, 222, 208])), Work::Mould(s) => Some((w.player.craft.store.of(s) as f32, w.moulds().map_or(0., |m| m.1 as f32), edge_rgb(s))), Work::Snuff | Work::Heat | Work::Glow => None };
            let words = have.map(|(n, of, _)| if n < of { format!("{} of {}", n as i32, of as i32) } else { format!("{}, takes {}", n as i32, of as i32) }).unwrap_or_default();
            let words = if on { "on the blade".into() } else { words };
            let ww = pen.width(&words);
            let c = if !live && !on { DIM } else if hit.on { PALE } else { TEXT };
            // What does not fit here is said in full beside the list.
            let (wide, name) = (at.w - ww - 46., label(j));
            let name = if pen.width(&name) > wide { name.split(' ').next().unwrap_or_default() } else { &name };
            pen.line(r(at.x + 22., at.y, wide, at.h - if have.is_some() { 4. } else { 0. }), Al::Left, name, c, On::Shade);
            pen.line(r(at.right() - ww - 18., at.y, ww + 1., at.h - if have.is_some() { 4. } else { 0. }), Al::Left, &words, c, On::Shade);
            if !on { pen.icon_mid(if live { Icon::Check } else { Icon::Cross }, r(at.right() - 15., at.y, 12., at.h), if live { WHITE } else { [170, 160, 170, 255] }); }
            if let Some((n, of, rgb)) = have {
                let long = at.w - 42.;
                pen.rect(r(at.x + 21., at.bottom() - 6., long + 2., 3.), INK);
                pen.rect(r(at.x + 22., at.bottom() - 5., (long * (n / of.max(1.)).min(1.)).round(), 1.), [rgb[0], rgb[1], rgb[2], 255]);
            }
            if hit.on { self.forge.look = i; }
            // A finger looks first, and presses the button after.
            if hit.go && ctx.device != Device::Touch { chosen = Some(i); }
            if hit.go && ctx.device == Device::Touch { self.nav.sounds.push(0); }
        }

        pen.clip = None;
        self.scrollbar(pen, list, full);
        let look = self.forge.look.min(jobs.len() - 1);
        let j = &jobs[look];
        pen.nine(Nine::Well, side, WHITE);
        side = side.pad(8., 6.);
        let b = side.foot(bh + 1.);
        side.foot(3.);
        let verb = match j.work { Work::Mend { .. } => "Mend", Work::Bind(_) => "Bind it", Work::Snuff => "Snuff it", Work::Mould(_) => "Into the mould", Work::Heat | Work::Glow => "Hold it in" };
        if self.button(pen, DO, b.center(b.w.min(140.), bh), verb, j.can.is_ok()) { chosen = Some(look); }
        pen.line(side.top(12.), Al::Mid, &label(j), GOLD, On::Shade);
        let (says, more) = match j.work {
            Work::Bind(s) => { let h = s.hone().expect("it is on the bench"); (format!("{}.", heading(h.says)), besides(s, h)) }
            Work::Mend { takes, .. } => (format!("{takes} ether runs into the iron and is iron."), "What is bound over it stays as it is.".into()),
            Work::Glow => ("Stay by it until it glows. Then it takes a bath, or a flame to whatever burns.".into(), if w.player.gear.temper(w.player.weapon).any() { "What the last bath made of it goes.".into() } else { String::new() }),
            Work::Mould(s) => (format!("Your left arm in the mould, and {} ether. It is {} after that.", w.moulds().map_or(0, |m| m.2), s.row().name), "Heavy, and loud. What it hits stays hit.".into()),
            Work::Heat => ("It glows, and lights what it touches.".into(), "Keep it out of water while it does.".into()),
            Work::Snuff => ("Dark, and nobody sees you by it.".into(), String::new()),
        };
        let h = pen.height(&says, side.w);
        pen.para(side.top(h + 2.), Al::Mid, &says, TEXT, On::Shade);
        if let Work::Bind(s) = j.work && w.player.holds().balls == 0 {
            let (new, old) = (does(w, s.hone().expect("it is on the bench")), now(w));
            for (name, a, b, words) in [("Harm", new.harm, old.harm, ["weaker", "harder"]), ("Pace", new.pace, old.pace, ["slower", "quicker"]), ("Bite", new.bite, old.bite, ["duller", "sharper"]), ("Lasts", new.lasts, old.lasts, ["less long", "longer"])] {
                let at = side.top(13.);
                pen.line(r(at.x, at.y, 40., 11.), Al::Left, name, DIM, On::Shade);
                // What it would be, over a mark where it is now.
                let long = (at.w - 40. - 62.).max(20.);
                let k = |v: f32| (long * (v / 2.5).clamp(0., 1.)).round();
                let bar = r(at.x + 40., at.y + 3., long, 5.);
                pen.rect(bar.inset(-1.), INK);
                pen.rect(r(bar.x, bar.y, k(a), bar.h), PALE);
                pen.rect(r(bar.x + k(b) - 1., bar.y - 2., 3., bar.h + 4.), INK);
                pen.rect(r(bar.x + k(b), bar.y - 1., 1., bar.h + 2.), ORANGE);
                let same = (a - b).abs() < 0.03;
                let x = bar.right() + 5.;
                if !same { pen.icon(if a > b { Icon::ArrowU } else { Icon::ArrowD }, x, at.y + 3.); }
                pen.line(r(x + 10., at.y, 48., 11.), Al::Left, if same { "the same" } else { words[(a > b) as usize] }, TEXT, On::Shade);
            }
        }
        side.top(2.);
        let note = match &j.can { Err(why) => why.clone(), Ok(()) => more };
        pen.para(side, Al::Mid, &note, if j.can.is_ok() { DIM } else { ORANGE }, On::Shade);

        if let Some(i) = chosen {
            let j = &jobs[i];
            if self.accept_job(j) {
                acts.push(Action::Work(j.work));
                // Mended, there may be an edge to see to; anything else is what they came for.
                if !matches!(j.work, Work::Mend { .. }) { acts.push(Action::Pause(false)); }
            }
        }
        if look < jobs.len() { self.glow_frame(pen, ctx.dt); }
        self.end_window(pen);
        if self.footer(ctx, pen, if self.nav.focus == DO { verb } else { "Do it" }, "Leave it") { self.leave(acts); }
    }
    fn accept_job(&mut self, j: &Job) -> bool { self.nav.sounds.push(if j.can.is_ok() { 1 } else { 3 }); j.can.is_ok() }
}
