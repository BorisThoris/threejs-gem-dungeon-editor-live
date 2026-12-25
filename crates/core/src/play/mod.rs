//! Players of different tempers. `bot::Bot` gets through the dungeon; what it does besides comes in pieces, and a style is a row
//! that says which of them somebody has. A piece only ever proposes somewhere to go (`Errand`) or changes what the hands are
//! doing (`Input`): it has no way into the rules that a person has not. It asks prompts, the bank and the anatomy what may be
//! done, never names, so whatever is added there is used without a word here.

pub mod check;
pub mod dig;
pub mod fire;
pub mod manner;
pub mod tally;
pub mod work;

use crate::bot::Bot;
use crate::state::*;

macro_rules! pieces {
    ($($(#[$m:meta])* $v:ident),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        pub enum Piece { $($(#[$m])* $v),+ }
        impl Piece { pub const ALL: &'static [Piece] = &[$(Piece::$v),+]; }
    };
}
pieces! {
    // --- `work`
    /// Goes where a stored stuff can be bound to the edge, and breaks what holds the stuff it wants.
    Bind,
    /// Dips the blade in what lies about.
    Dip,
    /// The three powers.
    Set, Draw, Mend,
    /// Goes to the coals with a dull blade or a cracked lantern.
    Whet,
    /// Goes for the plates of the dead, further than anybody else would.
    Suit,
    /// Lets a stuff into its own body: at the forge, and off a slab.
    Body,
    // --- `fire`
    /// Passes the blade through flame before a fight.
    Torch,
    /// Oil, tubs and braziers under whoever is coming.
    Burn,
    /// Water on fire; and a charge through whoever stands in it.
    Flood,
    /// Cracked walls and pillars.
    Break,
    // --- `manner`
    /// Without the lamp, and quietly.
    Dark,
    /// Planks across the door behind.
    Bar,
    /// Uses up what is on the belt when it would help.
    Belt,
    /// Goes after whoever can be fought.
    Hunt,
    /// Goes round them.
    Shun,
}
impl Piece {
    pub fn named(s: &str) -> Option<Piece> { Piece::ALL.iter().copied().find(|p| format!("{p:?}").eq_ignore_ascii_case(s)) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Style { /// The bot by itself: what every measurement before this was made with.
    Plain, Careful, Brawler, Tinkerer, Arsonist, Thief }
impl Style {
    pub const ALL: [Style; 6] = [Style::Plain, Style::Careful, Style::Brawler, Style::Tinkerer, Style::Arsonist, Style::Thief];
    pub fn named(s: &str) -> Option<Style> { Style::ALL.into_iter().find(|p| format!("{p:?}").eq_ignore_ascii_case(s)) }
    pub fn pieces(self) -> &'static [Piece] {
        use Piece::*;
        match self {
            Style::Plain => &[],
            Style::Careful => &[Set, Mend, Whet, Suit, Bar, Belt, Shun],
            Style::Brawler => &[Bind, Dip, Whet, Suit, Body, Torch, Hunt],
            Style::Tinkerer => &[Bind, Dip, Set, Draw, Mend, Whet, Suit, Body, Break, Belt],
            Style::Arsonist => &[Torch, Burn, Flood, Break, Dip, Belt],
            Style::Thief => &[Dark, Bar, Draw, Belt, Shun],
        }
    }
    /// Whether it clears a floor before it leaves.
    pub fn greedy(self) -> bool { !matches!(self, Style::Careful | Style::Thief) }
    pub fn player(self) -> Bot { Bot::with(self.greedy(), self.pieces()) }
}

/// Somewhere a piece would like to go. `id` is the piece's own, to know it again by.
#[derive(Clone, Copy, Debug)]
pub struct Errand { pub piece: Piece, pub id: u32, pub x: f32, pub y: f32, /// How near is there.
    pub near: f32, /// Not if it is more steps away than this; and how many steps a gem may be further off and still go first.
    pub far: u16, pub worth: u16 }
/// The same errand wherever it has moved to.
impl PartialEq for Errand { fn eq(&self, o: &Errand) -> bool { (self.piece, self.id) == (o.piece, o.id) } }

/// The pieces one player has, and what each remembers. Everything is forgotten on a new floor but the pieces.
#[derive(Clone, Default)]
pub struct Habits {
    pub has: Vec<Piece>,
    pub work: work::Work, pub fire: fire::Fires, pub manner: manner::Manner,
    /// Errands that took too long, or came to nothing, and until when they are left alone.
    tired: Vec<(Piece, u32, f32)>,
}
impl Habits {
    pub fn new(has: &[Piece]) -> Habits { Habits { has: has.to_vec(), ..Default::default() } }
    pub fn has(&self, p: Piece) -> bool { self.has.contains(&p) }
    /// The same player on another floor.
    pub(crate) fn again(&self) -> Habits { Habits::new(&self.has) }
    /// Leaves an errand alone for so many seconds.
    pub fn tire(&mut self, p: Piece, id: u32, w: &World, secs: f32) { self.tired.push((p, id, w.time + secs)); }

    /// Everywhere the pieces would like to go now. Asked a few times a second.
    pub(crate) fn errands(&mut self, w: &World) -> Vec<Errand> {
        let mut out = vec![];
        if self.has.is_empty() { return out; }
        self.tired.retain(|t| t.2 > w.time);
        work::errands(self, w, &mut out);
        fire::errands(self, w, &mut out);
        manner::errands(self, w, &mut out);
        out.retain(|e| !self.tired.iter().any(|t| (t.0, t.1) == (e.piece, e.id)));
        out
    }
    /// It has got there: what the hands do now, every step until the errand is no longer proposed.
    pub(crate) fn arrived(&mut self, w: &World, e: &Errand, i: &mut Input) {
        use Piece::*;
        match e.piece {
            Bind | Dip | Set | Draw | Mend | Whet | Suit | Body => work::arrived(self, w, e, i),
            Torch | Burn | Flood | Break => fire::arrived(self, w, e, i),
            Dark | Bar | Belt | Hunt | Shun => manner::arrived(self, w, e, i),
        }
    }
    /// The bot has made up its mind about this step, and may be overruled. `manner` has the last word, for it keeps the player alive.
    pub(crate) fn reflex(&mut self, w: &World, i: &mut Input) {
        if self.has.is_empty() || w.phase != Phase::Play { return; }
        work::reflex(self, w, i);
        fire::reflex(self, w, i);
        manner::reflex(self, w, i);
    }
}
