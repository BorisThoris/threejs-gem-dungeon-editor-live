//! The tally stone shows the two handfuls before either one moves.

use crate::draw::*;
use crate::sheet::Nine;
use crate::ui::Screen;
use crate::{Action, Ctx, Ui};
use gem_core::World;
use gem_core::barter::{Barter, Offer, Stack};
use gem_core::craft::Store;
use gem_core::share::Share;
use gem_matter::Stuff;

#[derive(Clone, Copy, Default)]
pub(crate) struct Draft { to: Option<usize>, give: Option<Stack>, take: Option<Stack> }

impl Ui {
    pub fn open_barter(&mut self) { self.direct = Some(Screen::Barter); self.barter = Draft::default(); }
    pub fn barter_open(&self) -> bool { self.direct == Some(Screen::Barter) }

    pub(crate) fn barter_hint(&self, ctx: &Ctx, pen: &mut Pen) {
        if !gem_core::party::SEVERAL { return; }
        let Some(w) = ctx.world.filter(|w| w.looking_at_barter_counter(ctx.view.yaw)) else { return };
        let text = if w.barter_offer().is_some_and(|o| o.to == w.seated()) { "Read the offer at the tally stone" } else { "Use the tally stone" };
        pen.line(r(0., ctx.h * 0.62, ctx.w, 12.), Al::Mid, text, PALE, On::World);
    }

    pub(crate) fn barter_page(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { self.leave(acts); return; };
        self.scrim(ctx, pen, 0.64);
        let mut room = self.window(ctx, pen, 430., 226., "Tally stone");
        let height = self.thumb(ctx, 22.);
        let close = room.foot(height);
        room.foot(5.);
        if let Some(o) = w.barter_offer() {
            self.barter_terms(w, pen, room, height, o, acts);
        } else {
            self.barter_draft(w, pen, room, height, acts);
        }
        let close = if self.market.available {
            let (ledger, close) = columns(close);
            if self.button(pen, 91, ledger, "Tally Board", true) {
                self.book = Default::default();
                self.open(Screen::Market);
                acts.push(Action::Market(crate::market::MarketAction::Refresh));
            }
            close
        } else { close };
        if self.button(pen, 90, close, "Leave the stone", true) || ctx.press.back || ctx.press.inventory { self.leave(acts); }
        self.end_window(pen);
    }

    fn barter_terms(&mut self, w: &World, pen: &mut Pen, mut room: R, height: f32, o: Offer, acts: &mut Vec<Action>) {
        let yours = o.from == w.seated();
        let (give, take, other) = if yours { (o.give, o.take, o.to) } else { (o.take, o.give, o.from) };
        let who = delver(w, other);
        let title = if yours { format!("Waiting for {who}") } else { format!("Offer from {who}") };
        pen.line(room.top(17.), Al::Mid, &title, GOLD, On::Shade);
        let row = room.top(54.);
        let (a, b) = columns(row);
        handful(pen, a, "You give", give);
        handful(pen, b, "You get", take);
        room.top(6.);
        let at = room.top(height);
        if yours {
            if self.button(pen, 82, at, "Withdraw offer", true) { count(acts, Barter::Withdraw(o.id)); }
        } else {
            let (a, b) = columns(at);
            if self.button(pen, 80, a, "Decline", true) { count(acts, Barter::Answer(o.id, false)); }
            if self.button(pen, 81, b, "Confirm exchange", true) { count(acts, Barter::Answer(o.id, true)); }
        }
    }

    fn barter_draft(&mut self, w: &World, pen: &mut Pen, mut room: R, height: f32, acts: &mut Vec<Action>) {
        let targets: Vec<_> = w.everybody().filter(|(k, _)| w.can_barter_with(*k)).map(|(k, _)| k).collect();
        if targets.is_empty() {
            pen.line(room.top(28.), Al::Mid, "Both delvers must stand by the stone.", TEXT, On::Shade);
            self.barter = Draft::default();
            return;
        }
        let mut draft = self.barter;
        if draft.to.is_none_or(|k| !targets.contains(&k)) { draft = Draft { to: targets.first().copied(), ..Draft::default() }; }
        let row = room.top(height + 3.);
        let width = ((row.w - 6. * (targets.len() - 1) as f32) / targets.len() as f32).floor();
        for (i, &k) in targets.iter().enumerate() {
            let at = r(row.x + i as f32 * (width + 6.), row.y, width, height);
            if self.button(pen, 10 + k as u32, at, &delver(w, k), draft.to != Some(k)) {
                draft = Draft { to: Some(k), ..Draft::default() };
            } else if draft.to == Some(k) { pen.nine(Nine::Focus, at, [255, 255, 255, 120]); }
        }
        let Some(to) = draft.to else { return };
        let (own, other) = (&w.player.craft.store, &w.seat(to).craft.store);
        let row = room.top(26. + height * 2.);
        let (a, b) = columns(row);
        let give = stocks(own, other, None);
        self.barter_stack(pen, a, height, 20, "You give", &give, &mut draft.give);
        let take = stocks(other, own, draft.give.map(|s| s.stuff));
        self.barter_stack(pen, b, height, 30, "You get", &take, &mut draft.take);
        room.top(5.);
        let both = draft.give.zip(draft.take);
        if self.button(pen, 70, room.top(height), "Offer these terms", both.is_some()) && let Some((give, take)) = both {
            count(acts, Barter::Offer(to, give, take));
        }
        self.barter = draft;
    }

    pub(crate) fn barter_stack(&mut self, pen: &mut Pen, mut room: R, height: f32, id: u32, title: &str, stocks: &[(Stuff, u16)], chosen: &mut Option<Stack>) {
        pen.line(room.top(13.), Al::Mid, title, GOLD, On::Shade);
        let mut at = chosen.and_then(|s| stocks.iter().position(|o| o.0 == s.stuff)).unwrap_or(0);
        let Some(&(stuff, limit)) = stocks.get(at) else {
            pen.line(room.top(height), Al::Mid, "No material fits", DIM, On::Shade);
            *chosen = None;
            return;
        };
        let material = room.top(height);
        if self.button(pen, id, material, stuff.row().name, stocks.len() > 1) { at = (at + 1) % stocks.len(); }
        let (picked, limit) = if stocks[at].0 == stuff { (stuff, limit) } else { stocks[at] };
        let mut grains = chosen.filter(|s| s.stuff == picked).map_or(1, |s| s.grains.min(limit));
        pen.line(room.top(13.), Al::Mid, &format!("{grains} grain{} (up to {limit})", if grains == 1 { "" } else { "s" }), TEXT, On::Shade);
        let row = room.top(height);
        let wide = ((row.w - 9.) / 4.).floor();
        for (k, (label, by)) in [("−10", -10), ("−1", -1), ("+1", 1), ("+10", 10)].into_iter().enumerate() {
            let at = r(row.x + k as f32 * (wide + 3.), row.y, wide, height);
            let next = (i32::from(grains) + by).clamp(1, i32::from(limit)) as u16;
            if self.button(pen, id + 1 + k as u32, at, label, next != grains) { grains = next; }
        }
        *chosen = Some(Stack { stuff: picked, grains });
    }
}

fn stocks(giver: &Store, receiver: &Store, except: Option<Stuff>) -> Vec<(Stuff, u16)> {
    giver.all().filter(|(s, _)| Some(*s) != except).map(|(s, n)| (s, n.min(receiver.room(s)))).filter(|&(_, n)| n > 0).collect()
}
fn delver(w: &World, k: usize) -> String { format!("{} · {}", w.who(k).info().name, k + 1) }
fn count(acts: &mut Vec<Action>, a: Barter) { acts.push(Action::Share(Share::Barter(a))); }
pub(crate) fn columns(row: R) -> (R, R) {
    let wide = ((row.w - 8.) / 2.).floor();
    (r(row.x, row.y, wide, row.h), r(row.x + wide + 8., row.y, wide, row.h))
}
fn handful(pen: &mut Pen, mut at: R, reply: &str, stack: Stack) {
    pen.nine(Nine::Well, at, WHITE);
    pen.line(at.top(19.), Al::Mid, reply, GOLD, On::Shade);
    pen.line(at.top(14.), Al::Mid, &format!("{} grain{} of {}", stack.grains, if stack.grains == 1 { "" } else { "s" }, stack.stuff.row().name), TEXT, On::Shade);
}
