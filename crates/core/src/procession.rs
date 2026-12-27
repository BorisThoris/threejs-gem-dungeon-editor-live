//! When the village bell calls for the lanterns, Bram walks down to the terrace by the old steps.

use crate::festival::is_bell;
use crate::folk::{Does, Turn};
use crate::map::{MobKind, Thing};
use crate::state::{LightKind, Mob, Mode};
use crate::tuning::{folk::THERE, nights::*};
use crate::World;
use gem_matter::{Can, Zone, same::Same};

/// The bell's saved variant distinguishes each stop from the chime's own swing and clapper.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum Walk { Bell = 1, Steps, Lookout, Arrived }

impl Walk {
    fn at(bell: &Thing) -> Option<Self> {
        Some(match bell.v { 1 => Self::Bell, 2 => Self::Steps, 3 => Self::Lookout, 4 => Self::Arrived, _ => return None })
    }
}

pub(crate) fn bell_approach(t: &Thing) -> (f32, f32) {
    let (dx, dy) = t.out();
    (t.x + dx * BELL_APPROACH, t.y + dy * BELL_APPROACH)
}

pub(crate) const STEPS: (f32, f32) = (crate::country::STEPS[0] as f32 + 0.5, crate::country::TERRACE[0].2 as f32 - 0.5);
pub(crate) const LOOKOUT: (f32, f32) = (crate::country::STEPS[1] as f32 + 0.5, crate::country::TERRACE[0].2 as f32 + 3.5);

impl World {
    pub(crate) fn solo_procession(&self) -> bool {
        self.depth == 0 && self.floor.is_country() && self.seats() == 1 && self.party.road_work.is_none()
    }

    fn procession(&self) -> Option<(&Thing, Walk)> {
        if !self.sky.night() || !self.sky.called_procession() || !self.solo_procession() { return None; }
        let t = self.floor.things.iter().find(|t| is_bell(t) && t.on && !t.gone)?;
        Some((t, Walk::at(t)?))
    }

    fn carries_lantern(&self, m: &Mob) -> bool {
        !m.gone && m.v <= self.time && !matches!(m.mode, Mode::Dead | Mode::Down | Mode::Stagger | Mode::Flee | Mode::Sleep)
            && crate::folk::which(m.kind).is_some_and(|who| self.home.folk[who].sore == 0)
            && m.can(Can::Walk) > 0. && m.can(Can::Grip) > 0. && m.body.share(Zone::Held) > 0.
    }

    pub(crate) fn procession_words(&self) -> Option<&'static str> {
        let (_, walk) = self.procession()?;
        if walk == Walk::Arrived { return Some("Bram finished the walk at the terrace lookout. Call the lanterns again after dawn."); }
        if !self.mobs.iter().any(|m| m.kind == MobKind::Lamplighter && self.carries_lantern(m)) {
            return Some("Bram cannot lead just now. Call the lanterns again after dawn.");
        }
        Some(match walk {
            Walk::Bell => "Bram will come to the bell after his rounds. Follow his lantern to the terrace.",
            _ => "Follow Bram's lantern down the old steps to the terrace lookout.",
        })
    }

    pub(crate) fn procession_turn(&mut self, m: &Mob) -> Option<(Turn, bool)> {
        if m.kind != MobKind::Lamplighter || !self.carries_lantern(m) { return None; }
        let (bell, mut walk) = self.procession()?;
        let near = |at: (f32, f32)| (at.0 - m.x).hypotenuse(at.1 - m.y) <= THERE;
        let gather = bell_approach(bell);
        let id = bell.id;
        let say = match walk {
            Walk::Bell if (gather.0 - m.x).hypotenuse(gather.1 - m.y) <= BELL_MEETING => { walk = Walk::Steps; Some("Bram: Follow my lantern down the old steps.") }
            Walk::Steps if near(STEPS) => { walk = Walk::Lookout; None }
            Walk::Lookout if near(LOOKOUT) => { walk = Walk::Arrived; Some("Bram: Here we can watch the lanterns rise.") }
            _ => None,
        };
        self.floor.things[id].v = walk as u8;
        if let Some(words) = say && (m.x - self.player.x).hypotenuse(m.y - self.player.y) < HEAR_BRAM { self.say(words); }
        let (at, faces) = match walk {
            Walk::Bell => (gather, STEPS),
            Walk::Steps => (STEPS, LOOKOUT),
            Walk::Lookout | Walk::Arrived => (LOOKOUT, (LOOKOUT.0, LOOKOUT.1 + 1.)),
        };
        Some((Turn { from: 0., at, faces, does: Does::Stands }, walk != Walk::Arrived))
    }

    pub(crate) fn procession_light(&self, m: &Mob) -> Option<(f32, f32, LightKind)> {
        if m.kind != MobKind::Lamplighter || !self.carries_lantern(m) { return None; }
        self.procession()?;
        let glow = crate::shine::share(m.figure(), &m.body);
        (glow > crate::tuning::shine::GOES_OUT).then(|| (BRAM_LAMP_HEIGHT, BRAM_LAMP_REACH * glow.sqrt(), LightKind::Glass))
    }
}
