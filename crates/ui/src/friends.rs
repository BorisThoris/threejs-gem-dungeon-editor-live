//! The page for playing with friends: who is there, asking somebody in, going down together, leaving.

use crate::draw::*;
use crate::icons::Icon;
use crate::menus::NIGHT;
use crate::sheet::Nine;
use crate::ui::{Screen, Ui};
use crate::*;
use gem_core::Delver;

/// What the player wants of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Party { Open, /// To open a door here for others in the house; and to go to the address that was typed.
    Host, Go, Invite, /// To go down as somebody else.
    As(Delver), Begin, Leave, Socket, Cross(u64), TellWhenBack(u64), SendVisitorsHome, CourtyardAccess, AnswerKnock(u64, bool), ShutChannel }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Is { /// They have been asked in, and are on their way.
    #[default] Coming, Here, /// Not heard from: everybody else goes on.
    Away }
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Mate { pub name: String, pub delver: Delver, pub is: Is, pub leads: bool, pub me: bool, /// Which body in the dungeon is theirs.
    pub seat: usize }
/// What the shell knows about it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Friends { /// There is a way to them. Without one there is no way to this page either.
    pub can: bool, /// There are friends to be asked. Otherwise the note says where one is to be found.
    pub asks: bool, /// There is a party, or the way to one is being looked for.
    pub on: bool, /// Oneself among them; nobody while there is no party.
    pub mates: Vec<Mate>, /// Why nothing is happening, or what went wrong.
    pub note: String, /// Whom everybody waits for just now, in the middle of the game.
    pub waits: String, /// The page is to be opened with the next picture.
    pub show: bool, /// An address in the house, as far as it is typed.
    pub typed: String }
/// Letters in an address at most.
pub const ADDRESS: usize = 21;
const PAD: crate::nav::Id = 40;
impl Friends { fn leads(&self) -> bool { self.mates.iter().any(|m| m.me && m.leads) } }

impl Ui {
    /// Somebody has been asked in from outside: they see where they are going.
    pub fn show_friends(&mut self) { self.friends.show = true; }
    pub fn friends_open(&self) -> bool { self.top() == Screen::Friends }
    pub(crate) fn friends_page(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let down = ctx.world.is_some();
        if down { self.scrim(ctx, pen, 0.62); } else { pen.rect(r(0., 0., ctx.w, ctx.h), NIGHT); }
        let f = self.friends.clone();
        let bh = self.thumb(ctx, 19.);
        let mut room = self.window(ctx, pen, 330., 150. + 2. * (bh + 4.), "Play with a friend");
        let last = room.foot(bh);
        room.foot(4.);
        let first = room.foot(bh);
        for m in &f.mates {
            let mut at = room.top(14.);
            let c = match m.is { Is::Here if m.me => PALE, Is::Here => TEXT, _ => DIM };
            let floor = ctx.world.filter(|w| m.is == Is::Here && m.seat < w.seats() && w.at(m.seat) != w.floor.place).map(|w| if w.at(m.seat) < w.floor.place { "a floor above" } else { "a floor below" });
            let say = match m.is { Is::Coming => "on the way", Is::Away => "not heard", Is::Here => floor.unwrap_or(m.delver.info().name) };
            let w = pen.width(say);
            let end = at.foot_right(w + 2.);
            pen.line(end, Al::Right, say, if m.is == Is::Here { DIM } else { FAINT }, On::Shade);
            let star = at.left(14.);
            if m.leads { pen.icon(Icon::Star, star.x + 1., star.y + 2.); }
            // Somebody else's name may be as long as they like.
            let mut name = m.name.clone();
            while !name.is_empty() && pen.width(&name) > at.w - 8. { name.pop(); }
            pen.line(at, Al::Left, &name, c, On::Shade);
        }
        room.top(4.);
        let note = if !f.note.is_empty() { &f.note[..] } else if f.mates.is_empty() { if f.asks { "One moment." } else { "Two PCs in one house need no Steam: one opens a game, and the other types the address it says." } } else if down { "" } else if !f.leads() { "Whoever has the star says when it begins." } else if f.mates.len() < 2 { "Nobody else is here yet." } else { "" };
        pen.para(room, Al::Mid, note, DIM, On::Shade);
        let half = ((first.w - 8.) / 2.).floor();
        let (a, b) = (r(first.x, first.y, half, bh), r(first.x + half + 8., first.y, half, bh));
        // Without a shop and before there is a party, the ways are two others.
        let alone = !f.asks && !f.on && f.mates.is_empty();
        if alone && !down {
            if self.button(pen, 4, a, "Open a game here", true) { acts.push(Action::Party(Party::Host)); }
            if self.button(pen, 5, b, "Type an address", true) { self.open(Screen::Address); }
        } else if self.button(pen, 0, a, "Invite a friend", f.asks && !f.mates.is_empty() && f.mates.len() < 4) { acts.push(Action::Party(Party::Invite)); }
        let me = f.mates.iter().find(|m| m.me).map(|m| m.delver);
        if !down && !alone && self.button(pen, 1, b, &format!("As the {}", me.unwrap_or_default().info().name), me.is_some()) {
            let all = Delver::ALL;
            acts.push(Action::Party(Party::As(all[(me.unwrap_or_default() as usize + 1) % all.len()])));
        }
        let (a, b) = (r(last.x, last.y, half, bh), r(last.x + half + 8., last.y, half, bh));
        if !down && self.button(pen, 2, a, "Go down", f.leads() && f.mates.len() > 1) { acts.push(Action::Party(Party::Begin)); }
        // Whoever leaves in the dungeon leaves the dungeon.
        let leave = self.button(pen, 3, b, "Leave", f.on || !f.mates.is_empty());
        self.end_window(pen);
        let back = self.footer(ctx, pen, "Choose", if down { "Back" } else { "Leave" });
        if leave || back && !down { acts.push(Action::Party(Party::Leave)); }
        if (leave || back) && self.top() == Screen::Friends { self.close(); }
    }
    /// Typing where a friend is. A pad in hand finds every sign on the page.
    pub(crate) fn address(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        const SIGNS: [(&str, u8); 13] = [("1", 1), ("2", 2), ("3", 3), (".", 11), ("4", 4), ("5", 5), ("6", 6), (":", 12), ("7", 7), ("8", 8), ("9", 9), ("Erase", 10), ("0", 0)];
        const GO: crate::nav::Id = PAD + SIGNS.len() as crate::nav::Id;
        // Whoever types it has no use for the lit sign: Enter goes there.
        if let Some(d) = ctx.press.digit { self.types(d); self.nav.focus = GO; }
        pen.rect(r(0., 0., ctx.w, ctx.h), NIGHT);
        let ch = self.thumb(ctx, 20.);
        let mut room = self.window(ctx, pen, 250., 126. + 4. * ch, "A friend's address");
        pen.para(room.top(24.), Al::Mid, "The other PC says it when a game is opened there.", DIM, On::Shade);
        room.top(4.);
        let field = room.top(20.).pad(24., 0.);
        pen.nine(Nine::Well, field, WHITE);
        let none = self.friends.typed.is_empty();
        pen.line(field, Al::Mid, if none { "192.168." } else { &self.friends.typed }, if none { FAINT } else { PALE }, On::Shade);
        room.top(6.);
        let cw = 46.;
        let x0 = (room.x + (room.w - cw * 4. - 12.) / 2.).round();
        for (i, (sign, d)) in SIGNS.into_iter().enumerate() {
            if self.button(pen, PAD + i as crate::nav::Id, r(x0 + (i % 4) as f32 * (cw + 4.), room.y + (i / 4) as f32 * (ch + 3.), cw, ch), sign, true) { self.types(d); }
        }
        let go = self.button(pen, GO, r(x0 + cw + 4., room.y + 3. * (ch + 3.), cw * 3. + 8., ch), "Go there", !none);
        self.end_window(pen);
        // Backspace is also Back everywhere else; here it only erases.
        let back = self.footer(ctx, pen, "Press", "Back") && ctx.press.digit != Some(10);
        if go { acts.push(Action::Party(Party::Go)); }
        if go || back { self.close(); }
    }
    fn types(&mut self, d: u8) {
        let t = &mut self.friends.typed;
        if d == 10 { t.pop(); } else if t.len() < ADDRESS { t.push(match d { 11 => '.', 12 => ':', d => (b'0' + d.min(9)) as char }); self.nav.sounds.push(0); } else { self.nav.sounds.push(3); }
    }
    /// Everything stands still, and this says for whom.
    pub(crate) fn friends_wait(&self, ctx: &Ctx, pen: &mut Pen) {
        if ctx.world.is_none() || self.friends.waits.is_empty() { return; }
        let say = format!("Waiting for {}", self.friends.waits);
        let w = (pen.width(&say) + 20.).min(ctx.w - 24.);
        let b = r(((ctx.w - w) / 2.).round(), (ctx.h * 0.3).round(), w, 17.);
        pen.nine(Nine::Tag, b, WHITE);
        pen.line(b.pad(8., 0.), Al::Mid, &say, PALE, On::Shade);
    }
}
