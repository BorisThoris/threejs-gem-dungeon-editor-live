//! What one of a party can do for another: bring back whoever lies there. Nothing here asks how many are playing.
//!
//! A life is a full purse (`ether::mend`), for whoever lies there as well. So what is laid in a wound is only ether in their
//! purse: nothing is made, and what is over stays theirs.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::nav;
use crate::sim::{Target, angle_gap};
use crate::state::*;
use crate::tuning::{USE_REACH, aid::GEM_WORTH, ether::ETHER_MAX};

/// What is laid in the wound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gift { /// One of the giver's own lives.
    Heart, /// Out of the one count of gems.
    Gem }
impl Gift { pub fn worth(self) -> f32 { match self { Gift::Heart => ETHER_MAX, Gift::Gem => GEM_WORTH } } }

/// From one to another who lies there. The giver has the seat, for that is where the gems are. The last life is not for giving:
/// that would only change who lies there.
pub fn lays_in(from: &mut Player, to: &mut Player, gift: Gift) -> bool {
    if from.lives <= 0 || to.lives > 0 { return false; }
    match gift {
        Gift::Heart if from.lives > 1 => from.lives -= 1,
        Gift::Gem if from.gems > 0 => from.gems -= 1,
        _ => return false,
    }
    to.ether += gift.worth();
    true
}
/// How many gems are wanting to a life.
fn wants(p: &Player) -> i32 { ((ETHER_MAX - 0.01 - p.ether) / GEM_WORTH).ceil().larger(0.) as i32 }
/// Whoever lay there gets up on the floor below. The life is made of what is in their purse and of gems that the party owes for it,
/// as at any door: says how many.
pub fn wakes_below(p: &mut Player) -> i32 {
    if p.lives > 0 { return 0; }
    let owes = wants(p);
    p.ether = (p.ether + owes as f32 * GEM_WORTH - ETHER_MAX).larger(0.);
    p.owed += owes;
    (p.lives, p.act, p.act_t) = (1, Act::Idle, 0.);
    owes
}

/// So much nearer than it is somebody counts who lies there and can be helped.
const FIRST: f32 = 9.;
impl World {
    /// Gems if there are enough of them for a life, or else a life, or else what gems there are; and how many gems it takes.
    fn gift(&self, to: &Player) -> Option<(Gift, i32)> {
        let (p, needs) = (&self.player, wants(to).max(1));
        Some(if p.gems >= needs { (Gift::Gem, needs) } else if p.lives > 1 { (Gift::Heart, 1) } else if p.gems > 0 { (Gift::Gem, needs) } else { return None })
    }
    /// Somebody lies there within reach: how far off that counts, who, and what there is to do about it.
    pub(crate) fn aid_offers(&self) -> Option<(f32, Target, Prompt)> {
        if self.party.alone() { return None; }
        let me = &self.player;
        let near = self.everybody().filter(|(k, p)| *k != self.seated() && !p.stands() && self.level_with(p.x, p.y)).filter_map(|(k, p)| {
            let d = (p.x - me.x).hypotenuse(p.y - me.y);
            let off = if d < 0.55 { 0. } else { angle_gap((p.y - me.y).arctangent2(p.x - me.x), me.face) };
            (d < USE_REACH && off < 1.1 && nav::clear(&self.floor, me.x, me.y, p.x, p.y, false)).then_some((d + off * 1.4 - 0.5, k, p))
        });
        let (d, k, to) = near.min_by(|a, b| a.0.against(&b.0))?;
        let (text, ok) = match self.gift(to) {
            Some((Gift::Gem, 1)) => ("Lay a gem in the wound: that is a life".into(), true),
            Some((Gift::Gem, n)) => (format!("Lay a gem in the wound. It takes {n}"), true),
            Some((Gift::Heart, _)) => ("Give one of your own lives".into(), true),
            None => ("No gem, and one life. They will wake below".into(), false),
        };
        // Whoever can be helped goes before all else there is to do here: before a writing on the wall, a shelf, or the stair.
        Some((if ok { d - FIRST } else { d }, Target::Seat(k), Prompt { text, x: to.x, y: to.y, ok }))
    }
    /// Use, on somebody who lies there.
    pub(crate) fn aid_gives(&mut self, k: usize) {
        let me = self.seated();
        let Some((gift, _)) = self.gift(self.seat(k)) else { let (x, y) = (self.player.x, self.player.y); return self.emit(Ev::Deny, x, y, 0.) };
        if !self.pair_of(me, k).is_some_and(|(p, to)| lays_in(p, to, gift)) { return; }
        let (x, y) = (self.player.x, self.player.y);
        self.emit(if gift == Gift::Gem { Ev::Buy } else { Ev::EtherShot }, x, y, 1.);
        // The purse makes the life by itself, once it is full.
        self.by(k, |w| w.add_ether(0.));
    }
    /// The floor they lay on is left, and nobody stays behind.
    pub(crate) fn aid_wakes(&mut self) {
        for k in 0..self.seats() {
            if self.left(k) || self.seat(k).stands() { continue; }
            self.aid_wakes_one(k);
        }
    }
    pub(crate) fn aid_wakes_one(&mut self, k: usize) {
        self.by(k, |w| {
            let owes = wakes_below(&mut w.player);
            w.say(match owes { 0 => "You wake below. What was in your purse was enough.".into(), 1 => "You wake below, and the party owes a gem for it.".into(), n => format!("You wake below, and the party owes {n} gems for it.") });
        });
    }
}
