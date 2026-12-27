//! When the village bell calls for the lanterns, Bram walks down to the terrace by the old steps.

use crate::festival::is_bell;
use crate::folk::{Does, Turn};
use crate::map::{Floor, MobKind, SOLID, Thing, Tile};
use crate::state::{LightKind, Mob, Mode};
use crate::tuning::{folk::THERE, nights::*};
use crate::World;
use gem_matter::{Can, Zone, same::Same};

/// The low bits of the bell's saved variant say where Bram is going. The rest keep his chosen lookout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum Walk { Bell = 1, Steps, Lookout, Arrived, Blocked }

const LOOKOUT_SHIFT: u8 = 3;

impl Walk {
    pub(crate) fn at(bell: &Thing) -> Option<Self> {
        lookout_at(bell)?;
        let stage = bell.v & ((1 << LOOKOUT_SHIFT) - 1);
        Some(match stage { 1 => Self::Bell, 2 => Self::Steps, 3 => Self::Lookout, 4 => Self::Arrived, 5 => Self::Blocked, _ => return None })
    }
}

pub(crate) fn bell_approach(t: &Thing) -> (f32, f32) {
    let (dx, dy) = t.out();
    (t.x + dx * BELL_APPROACH, t.y + dy * BELL_APPROACH)
}

pub(crate) const STEPS: (f32, f32) = (crate::country::STEPS[0] as f32 + 0.5, crate::country::TERRACE[0].2 as f32 - 0.5);
const LOOKOUTS: [(f32, f32); 6] = [
    (STEPS.0 + 1., STEPS.1 + 4.), (STEPS.0, STEPS.1 + 4.),
    (STEPS.0 + 1., STEPS.1 + 3.), (STEPS.0, STEPS.1 + 3.),
    (STEPS.0 + 1., STEPS.1 + 2.), (STEPS.0, STEPS.1 + 2.),
];

/// Check the terrace once when Bram reaches the steps. A built or fallen thing can stand on any of these spots.
pub(crate) fn choose_lookout(f: &Floor) -> Option<usize> {
    let paths = f.steps(STEPS);
    LOOKOUTS.iter().position(|&(x, y)| {
        let i = f.idx(x, y);
        paths[i] < u16::MAX && f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.under_sky(x, y)
    })
}

pub(crate) fn lookout_at(bell: &Thing) -> Option<(f32, f32)> { LOOKOUTS.get((bell.v >> LOOKOUT_SHIFT) as usize).copied() }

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
        if walk == Walk::Arrived {
            return Some(if self.village_watch_at().is_some() { "Bram finished the walk at the terrace lookout. Its chart can guide a star watch." }
                else { "Bram finished the walk at the terrace lookout. Call the lanterns again after dawn." });
        }
        if walk == Walk::Blocked { return Some("The way down from the terrace steps is blocked. Call the lanterns again after dawn."); }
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
        let mut chosen = bell.v >> LOOKOUT_SHIFT;
        let mut lookout = lookout_at(bell).unwrap_or(STEPS);
        let say = match walk {
            Walk::Bell if (gather.0 - m.x).hypotenuse(gather.1 - m.y) <= BELL_MEETING => { walk = Walk::Steps; Some("Bram: Follow my lantern down the old steps.") }
            Walk::Steps if near(STEPS) => {
                if let Some(i) = choose_lookout(&self.floor) {
                    chosen = i as u8;
                    lookout = LOOKOUTS[i];
                    walk = Walk::Lookout;
                    None
                } else {
                    walk = Walk::Blocked;
                    Some("Bram: The way down from the steps is blocked.")
                }
            }
            Walk::Lookout if near(lookout) => {
                self.stands_star_chart(lookout);
                walk = Walk::Arrived;
                Some(if self.village_watch_at().is_some() { "Bram: Here we can watch the lanterns rise. Bring a measure of oil to keep a star watch." }
                    else { "Bram: Here we can watch the lanterns rise." })
            }
            _ => None,
        };
        self.floor.things[id].v = (walk as u8) | (chosen << LOOKOUT_SHIFT);
        if let Some(words) = say && (m.x - self.player.x).hypotenuse(m.y - self.player.y) < HEAR_BRAM { self.say(words); }
        let (at, faces) = match walk {
            Walk::Bell => (gather, STEPS),
            Walk::Steps | Walk::Blocked => (STEPS, LOOKOUTS[0]),
            Walk::Lookout | Walk::Arrived => (lookout, (lookout.0, lookout.1 + 1.)),
        };
        Some((Turn { from: 0., at, faces, does: Does::Stands }, !matches!(walk, Walk::Arrived | Walk::Blocked)))
    }

    pub(crate) fn procession_light(&self, m: &Mob) -> Option<(f32, f32, LightKind)> {
        if m.kind != MobKind::Lamplighter || !self.carries_lantern(m) { return None; }
        self.procession()?;
        let glow = crate::shine::share(m.figure(), &m.body);
        (glow > crate::tuning::shine::GOES_OUT).then(|| (BRAM_LAMP_HEIGHT, BRAM_LAMP_REACH * glow.sqrt(), LightKind::Glass))
    }
}
