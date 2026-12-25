//! Two stuffs in one body meet as they would anywhere else: by the bank's one table, and by how hot they are. But a body is slow.
//! There is steam first, or smoke, or a drip, for as long as it takes to do something about it.

use gem_matter::same::Alike;
use crate::limbs::Place;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::heat::EVERY;
use crate::tuning::limbs::*;
use gem_matter::bank::acts;
use gem_matter::{Meet, Stuff, meet};
use std::sync::OnceLock;

/// What is about to happen in there: to what is in the first place, by what is in the second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does { /// It is eaten away.
    Eaten, /// It takes fire.
    Lights, /// It was hot, and is quenched.
    Cools, /// It lives on the other, which grows less.
    Grows }

/// For the slate: which two it was. They are made once and kept, since a cause of death is a word that lasts.
fn blame(a: Stuff, b: Stuff) -> &'static str {
    static ALL: OnceLock<Vec<String>> = OnceLock::new();
    let n = Stuff::ALL.len();
    &ALL.get_or_init(|| (0..n * n).map(|i| format!("the {} in you, and the {}", Stuff::ALL[i / n].row().name, Stuff::ALL[i % n].row().name)).collect())[a as usize * n + b as usize]
}

impl World {
    /// The first two in the player that have something to do with each other.
    pub fn stews(&self) -> Option<(Place, Place, Does)> {
        let of = |p: Place| self.player.limbs.of(p);
        Place::ALL.into_iter().flat_map(|a| Place::ALL.into_iter().map(move |b| (a, b))).find_map(|(a, b)| {
            let (x, y) = (of(a).filter(|_| a != b)?, of(b)?);
            let (is, by) = (acts(x.stuff, x.heat as u8), acts(y.stuff, y.heat as u8));
            let does = match (meet(is, by)?, meet(x.stuff, by)) {
                // Hot enough for steam, whatever it is hot with.
                ((Meet::Quench, false), _) => Does::Cools,
                ((Meet::Eat, false), _) => Does::Eaten,
                (_, Some((Meet::Light, true))) => Does::Lights,
                ((Meet::Feed, true), _) if x.left < TAKES => Does::Grows,
                _ => return None,
            };
            Some((a, b, does))
        })
    }
    pub(crate) fn stews_step(&mut self) {
        if !self.sim.beat.is_multiple_of(EVERY) { return; }
        let secs = EVERY as f32 * DT;
        let Some((a, b, does)) = self.stews() else { self.sim.brews = (self.sim.brews - secs).larger(0.); return };
        let was = self.sim.brews;
        self.sim.brews += secs;
        let (s, by) = (self.player.limbs.of(a).map_or(Stuff::Flesh, |l| l.stuff), self.player.limbs.of(b).map_or(Stuff::Flesh, |l| l.stuff));
        let (x, y) = (self.player.x, self.player.y);
        if was == 0. { self.say(match does {
            Does::Eaten => format!("Something in you hisses. The {} has found the {}.", by.row().name, s.row().name),
            Does::Lights => format!("There is smoke on your breath. The {} in you is too near the hot {}.", s.row().name, by.row().name),
            Does::Cools => format!("You steam. The {} in you is drawing the heat out of the {}.", by.row().name, s.row().name),
            Does::Grows => format!("It itches. The {} has got at the {}.", s.row().name, by.row().name),
        }); }
        // Once a second, whoever listens hears it, and whoever looks sees it.
        if was.floor() != self.sim.brews.floor() || was == 0. { if does == Does::Grows { self.emit(Ev::Pour, x, y, 0.2); } else { self.steam(x, y); } }
        if self.sim.brews < WARNS || was.floor() == self.sim.brews.floor() { return; }
        self.came(s, by, x, y);
        let some = |k: f32| (TAKES as f32 * k).ceil() as u16;
        match does {
            Does::Eaten => { self.limb_loses(a, some(STEEPED), true); self.limb_loses(b, some(STEEPED * 0.5), true); }
            Does::Lights => { self.sear(blame(s, by), x, y); }
            Does::Cools => { self.limb_quenched(a, x, y); }
            Does::Grows => { self.limb_grows(a, some(STEEPED)); self.limb_loses(b, some(STEEPED), true); }
        }
    }
}
