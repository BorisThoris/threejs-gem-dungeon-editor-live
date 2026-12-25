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
pub enum Party { Open, Invite, /// To go down as somebody else.
    As(Delver), Begin, Leave }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Is { /// They have been asked in, and are on their way.
    #[default] Coming, Here, /// Not heard from: everybody else goes on.
    Away }
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Mate { pub name: String, pub delver: Delver, pub is: Is, pub leads: bool, pub me: bool }
/// What the shell knows about it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Friends { /// There is a way to them. Without one there is no way to this page either.
    pub can: bool, /// There are friends to be asked. Otherwise the note says where one is to be found.
    pub asks: bool, /// Oneself among them; nobody while there is no party.
    pub mates: Vec<Mate>, /// Why nothing is happening, or what went wrong.
    pub note: String, /// Whom everybody waits for just now, in the middle of the game.
    pub waits: String, /// The page is to be opened with the next picture.
    pub show: bool }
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
            let say = match m.is { Is::Coming => "on the way", Is::Away => "not heard", Is::Here => m.delver.info().name };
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
        let note = if !f.note.is_empty() { &f.note[..] } else if f.mates.is_empty() { "One moment." } else if down { "" } else if !f.leads() { "Whoever has the star says when it begins." } else if f.mates.len() < 2 { "Nobody else is here yet." } else { "" };
        pen.para(room, Al::Mid, note, DIM, On::Shade);
        let half = ((first.w - 8.) / 2.).floor();
        let (a, b) = (r(first.x, first.y, half, bh), r(first.x + half + 8., first.y, half, bh));
        if self.button(pen, 0, a, "Invite a friend", f.asks && !f.mates.is_empty() && f.mates.len() < 4) { acts.push(Action::Party(Party::Invite)); }
        let me = f.mates.iter().find(|m| m.me).map(|m| m.delver);
        if !down && self.button(pen, 1, b, &format!("As the {}", me.unwrap_or_default().info().name), me.is_some()) {
            let all = Delver::ALL;
            acts.push(Action::Party(Party::As(all[(me.unwrap_or_default() as usize + 1) % all.len()])));
        }
        let (a, b) = (r(last.x, last.y, half, bh), r(last.x + half + 8., last.y, half, bh));
        if !down && self.button(pen, 2, a, "Go down", f.leads() && f.mates.len() > 1) { acts.push(Action::Party(Party::Begin)); }
        // Whoever leaves in the dungeon leaves the dungeon.
        let leave = self.button(pen, 3, b, "Leave", !f.mates.is_empty());
        self.end_window(pen);
        let back = self.footer(ctx, pen, "Choose", if down { "Back" } else { "Leave" });
        if leave || back && !down { acts.push(Action::Party(Party::Leave)); }
        if (leave || back) && self.top() == Screen::Friends { self.close(); }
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
