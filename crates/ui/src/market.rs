//! The keeper's public ledger. Offers and claims here belong to the market's own pouch.

use crate::barter::columns;
use crate::draw::*;
use crate::{Action, Ctx, Ui};
use gem_core::barter::Stack;
use gem_matter::Stuff;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Market {
    pub available: bool, pub busy: bool, pub retrying: bool, pub note: String,
    pub orders: Vec<Order>, pub wallet: Vec<Lot>, pub deliveries: Vec<Delivery>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lot { pub material: String, pub grains: u32 }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terms { pub version: u32, pub kind: String, pub give: Lot, pub want: Lot }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order { pub id: String, pub mine: bool, pub terms: Terms }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery { pub id: String, pub lot: Lot }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarketAction {
    Refresh,
    Post { kind: String, give: Lot, want: Lot },
    Claim { id: String, terms: Terms },
    Revoke { id: String, terms: Terms },
    Collect(String),
    Retry,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page { #[default] Offers, Write, Collect }

#[derive(Default)]
pub(crate) struct Book {
    page: Page, read: Option<Order>, give: Option<Stack>, want: Option<Stack>, wanted: bool, offset: usize,
}

const MATERIALS: [(Stuff, &str); 5] = [(Stuff::Iron, "iron"), (Stuff::Wood, "wood"), (Stuff::Bone, "bone"), (Stuff::Stone, "stone"), (Stuff::Cloth, "cloth")];
const STACK: u16 = 600;
const ROWS: usize = 4;
fn lot(s: Stack) -> Option<Lot> {
    let material = MATERIALS.iter().find(|m| m.0 == s.stuff)?.1.to_string();
    Some(Lot { material, grains: u32::from(s.grains) })
}
fn words(lot: &Lot) -> String { format!("{} {}", lot.grains, lot.material) }

impl Ui {
    pub(crate) fn market_page(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        self.scrim(ctx, pen, 0.66);
        let mut room = self.window(ctx, pen, 460., 256., "Tally Board");
        let m = self.market.clone();
        let bh = self.thumb(ctx, 19.);
        let footer = room.foot(bh);
        let (refresh, check, back) = if m.retrying {
            let wide = ((footer.w - 8.) / 3.).floor();
            (r(footer.x, footer.y, wide, footer.h), Some(r(footer.x + wide + 4., footer.y, wide, footer.h)),
             r(footer.x + 2. * (wide + 4.), footer.y, wide, footer.h))
        } else { let (refresh, back) = columns(footer); (refresh, None, back) };
        if self.button(pen, 93, refresh, "Read the board again", m.available && !m.busy) { acts.push(Action::Market(MarketAction::Refresh)); }
        if let Some(check) = check && self.button(pen, 95, check, "Check last request", m.available && !m.busy) { acts.push(Action::Market(MarketAction::Retry)); }
        let in_plane = self.channel.shown && self.channel.plane.as_ref().is_some_and(|p| p.panel == Some(crate::channel::PlanePanel::Market));
        let back_to = if in_plane && m.retrying { "Back" } else if in_plane { "Back to the Ether" } else { "Back to the stone" };
        if self.button(pen, 94, back, back_to, true) || ctx.press.back || in_plane && ctx.press.pause {
            let reading = self.book.read.take().is_some();
            if in_plane { self.plane_panel(None); return self.end_window(pen); }
            if !reading { self.close(); }
        }
        let status = room.foot(23.);
        let tabs = room.top(bh + 5.);
        let wide = ((tabs.w - 8.) / 3.).floor();
        for (i, (page, label)) in [(Page::Offers, "Offers"), (Page::Write, "Write an offer"), (Page::Collect, "Collection pouch")].into_iter().enumerate() {
            if self.button(pen, 100 + i as u32, r(tabs.x + i as f32 * (wide + 4.), tabs.y, wide, bh), label, self.book.page != page) {
                self.book.page = page;
                self.book.read = None;
                self.book.offset = 0;
            }
        }
        if m.busy { pen.para(status, Al::Mid, "Waiting for the keeper…", TEXT, On::Shade); }
        else if !m.note.is_empty() { pen.para(status, Al::Mid, &m.note, PALE, On::Shade); }
        else if !m.available { pen.para(status, Al::Mid, "The tally board is unavailable.", TEXT, On::Shade); }
        match self.book.page {
            Page::Offers => self.market_offers(pen, room, bh, &m, acts),
            Page::Write => self.market_write(pen, room, bh, &m, acts),
            Page::Collect => self.market_collect(pen, room, bh, &m, acts),
        }
        self.end_window(pen);
    }

    fn market_offers(&mut self, pen: &mut Pen, mut room: R, bh: f32, m: &Market, acts: &mut Vec<Action>) {
        if let Some(o) = self.book.read.clone() {
            let (give, want) = (&o.terms.give, &o.terms.want);
            let line = if o.mine { format!("Held for you · {} for {}", words(give), words(want)) } else { format!("You give {} and receive {}", words(want), words(give)) };
            pen.para(room.top(34.), Al::Mid, &line, PALE, On::Shade);
            let (back, confirm) = columns(room.top(bh));
            if self.button(pen, 86, back, "Read other offers", true) { self.book.read = None; }
            if self.button(pen, 87, confirm, if o.mine { "Revoke and refund" } else { "Take these terms" }, m.available && !m.busy && !m.retrying) {
                let action = if o.mine { MarketAction::Revoke { id: o.id, terms: o.terms } } else { MarketAction::Claim { id: o.id, terms: o.terms } };
                acts.push(Action::Market(action));
                self.book.read = None;
            }
            return;
        }
        if m.orders.is_empty() {
            if m.available { pen.line(room.top(25.), Al::Mid, "The board has no offers yet.", TEXT, On::Shade); }
            return;
        }
        self.book.offset = self.book.offset.min((m.orders.len() - 1) / ROWS * ROWS);
        for (i, o) in m.orders.iter().skip(self.book.offset).take(ROWS).enumerate() {
            let side = if o.mine { "Your offer" } else if o.terms.kind == "wanted" { "Wanted" } else { "Consigned" };
            let label = format!("{side} · {} for {}", words(&o.terms.give), words(&o.terms.want));
            let at = room.top(bh + 4.);
            if self.button(pen, 70 + i as u32, at, &label, !m.busy) { self.book.read = Some(o.clone()); }
        }
        let (before, after) = columns(room.top(bh));
        if self.button(pen, 83, before, "Earlier", self.book.offset > 0) { self.book.offset -= ROWS; }
        if self.button(pen, 84, after, "Later", self.book.offset + ROWS < m.orders.len()) { self.book.offset += ROWS; }
    }

    fn market_write(&mut self, pen: &mut Pen, mut room: R, bh: f32, m: &Market, acts: &mut Vec<Action>) {
        if self.button(pen, 103, room.top(bh + 4.), if self.book.wanted { "Type · Wanted order" } else { "Type · Consignment" }, true) {
            self.book.wanted = !self.book.wanted;
        }
        let (a, b) = columns(room.top(27. + bh * 2.));
        let stocks: Vec<_> = MATERIALS.into_iter().filter_map(|(s, material)| {
            let wallet = m.wallet.iter().find(|l| l.material == material)?;
            let n = wallet.grains.min(u32::from(STACK)) as u16;
            (n > 0).then_some((s, n))
        }).collect();
        let mut give = self.book.give;
        self.barter_stack(pen, a, bh, 110, "You put in escrow", &stocks, &mut give);
        let options: Vec<_> = MATERIALS.into_iter().filter(|(s, _)| give.is_some_and(|g| g.stuff != *s)).map(|(s, _)| (s, STACK)).collect();
        let mut want = self.book.want;
        self.barter_stack(pen, b, bh, 120, "You ask for", &options, &mut want);
        let terms = give.and_then(lot).zip(want.and_then(lot));
        if self.button(pen, 130, room.top(bh), "Post these terms", terms.is_some() && m.available && !m.busy && !m.retrying) && let Some((give, want)) = terms {
            let kind = if self.book.wanted { "wanted" } else { "consignment" };
            acts.push(Action::Market(MarketAction::Post { kind: kind.into(), give, want }));
            self.book.page = Page::Offers;
        }
        (self.book.give, self.book.want) = (give, want);
    }

    fn market_collect(&mut self, pen: &mut Pen, mut room: R, bh: f32, m: &Market, acts: &mut Vec<Action>) {
        let wallet = m.wallet.iter().map(words).collect::<Vec<_>>().join("  ·  ");
        pen.para(room.top(25.), Al::Mid, if wallet.is_empty() { "Your market pouch is empty." } else { &wallet }, TEXT, On::Shade);
        if m.deliveries.is_empty() {
            pen.line(room.top(25.), Al::Mid, "No parcels are waiting.", TEXT, On::Shade);
            return;
        }
        let page = ((room.h - bh) / (bh + 3.)).floor().clamp(1., 6.) as usize;
        self.book.offset = self.book.offset.min((m.deliveries.len() - 1) / page * page);
        for (i, d) in m.deliveries.iter().skip(self.book.offset).take(page).enumerate() {
            if self.button(pen, 140 + i as u32, room.top(bh + 3.), &format!("Collect {}", words(&d.lot)), m.available && !m.busy && !m.retrying) {
                acts.push(Action::Market(MarketAction::Collect(d.id.clone())));
            }
        }
        let (before, after) = columns(room.top(bh));
        if self.button(pen, 146, before, "Earlier", self.book.offset > 0) { self.book.offset = self.book.offset.saturating_sub(page); }
        if self.button(pen, 147, after, "Later", self.book.offset + page < m.deliveries.len()) { self.book.offset += page; }
    }
}
