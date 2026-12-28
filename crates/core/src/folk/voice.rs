//! The words people use in the yard. A spoken part of a notice can leave exact figures and names to the notice itself.

use super::{Person, Trade, person};
use crate::{Ev, Event, Mob, World, rng::hash};

pub const LAST_FITTING: &str = "I fit delvers before their first descent. Keep what you have brought back.";
pub const FITTED: &str = "There. May it see you safely home.";
pub const LOST: &str = "Someone went down before you. Nobody came up.";
pub const LOST_FRIEND: &str = "Someone went down before you. I left a light on. I still do.";
pub const OUT: &str = "Someone walked out of there with full pockets. It can be done, then.";
pub const OUT_FRIEND: &str = "Someone walked out of there with full pockets. I had stopped counting on it.";
pub const BACK: &str = "Back already? Most who come back up do it sooner than they say.";
pub const BACK_FRIEND: &str = "Back already? Good. Sit down a minute.";

pub fn words(text: &str) -> &str { text.trim_matches(['“', '”']) }

/// What of a notice somebody says themselves: all of it, if it stands in quotes or behind Marek's name.
pub fn aloud(notice: &str) -> Option<&str> {
    notice.strip_prefix('\u{201c}').and_then(|n| n.strip_suffix('\u{201d}')).or_else(|| notice.strip_prefix(super::OUTFITTER.name)?.strip_prefix(": ").map(words))
}

impl Person {
    /// What is heard on coming close. Those coming back have other things on their minds.
    pub fn greeting(&self, returning: bool) -> &'static str {
        match (self.trade, returning) {
            (Trade::Outfit, false) => "You there. Come by the stall before you go below. I can fit you for the descent.",
            (Trade::Outfit, true) => "You're back at the gate. Come by if you need to get your bearings.",
            (Trade::Edge, false) => "Mind the forge. If your edge needs work, let me see it.",
            (Trade::Edge, true) => "Set your blade down here if the dungeon took the edge off it.",
            (Trade::Oil, false) => "Check your lantern before you go. I can get oil out of dry wood.",
            (Trade::Oil, true) => "Still got a flame? Come here if you're short of oil.",
            (Trade::Glass, false) => "That's the gate below us. I can mend a lantern glass if yours is cracked.",
            (Trade::Glass, true) => "I saw you come up. Let me look at your glass if it cracked.",
        }
    }

    pub fn offer_voice(&self) -> &'static str {
        match self.trade {
            Trade::Edge => "I can put the iron back in that edge. Here's what I'd need.",
            Trade::Oil => "I can fill your lantern. Here's what I'd need.",
            Trade::Glass => "I can grind a new glass. Here's what I'd need.",
            Trade::Outfit => self.hello,
        }
    }

    pub fn done_voice(&self) -> &'static str {
        match self.trade {
            Trade::Edge => "There. That's an edge again.",
            Trade::Oil => "That's filled. Keep the flame out of the wind.",
            Trade::Glass => "There. That glass will hold.",
            Trade::Outfit => FITTED,
        }
    }

    pub fn voice_lines(&self) -> impl Iterator<Item = &'static str> + '_ {
        [self.hello, self.greeting(false), self.greeting(true), self.offer_voice(), self.done_voice()].into_iter()
            .chain(self.idle.iter().copied())
            .chain(self.later.iter().map(|&(_, text)| text))
            .chain(if self.trade == Trade::Outfit { &[LAST_FITTING][..] }
                else { &[LOST, LOST_FRIEND, OUT, OUT_FRIEND, BACK, BACK_FRIEND][..] }.iter().copied())
            .map(words)
    }
}

/// A reply from a person is for the delver who asked. Its text key does not go in the saved run.
pub fn reply(mob: &Mob, text: &str, seat: usize) -> Event {
    Event { kind: Ev::Speaks, x: mob.x, y: mob.y, h: 1.5, n: seat as f32, cells: u64::from(hash(words(text))), mob: Some(mob.kind) }
}

pub fn heard(w: &World, event: &Event) -> Option<(&'static Person, &'static str)> {
    if event.kind != Ev::Speaks || event.n as usize != w.seated() { return None; }
    let who = person(event.mob?)?;
    let text = who.voice_lines().find(|line| u64::from(hash(line)) == event.cells)?;
    Some((who, text))
}
