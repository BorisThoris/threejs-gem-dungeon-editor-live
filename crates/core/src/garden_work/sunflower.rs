//! One crop of sunflowers can fill a lantern or be left for another visit.

use super::{REED_MULCH, ROOTING};
use crate::World;
use crate::map::{Thing, ThingKind};
use crate::state::Ev;
use crate::tuning::{OIL_MAX, garden_work::*};
use gem_matter::Stuff;

pub(super) const FLOWER: i32 = -743;

pub(super) fn sown(bed: &Thing) -> bool { bed.n == FLOWER }
pub(super) fn is_flower(t: &Thing) -> bool { t.kind == ThingKind::Sunflower && t.n == FLOWER }
pub(super) fn waits(warm: f32) -> Option<&'static str> { (warm < SUNFLOWER_WARM).then_some("Sunflowers need warm soil. Wait for a warmer day.") }

impl World {
    pub(super) fn aims_to_sow_sunflowers(&self) -> bool {
        self.player.motion.bend >= 0.5 && self.sim.pitch.abs() <= SUNFLOWER_AIM
    }

    pub(super) fn sunflower_sow_line(&self, bed: &Thing, wait: Option<&str>) -> (String, bool) {
        if bed.v == REED_MULCH {
            return ("Reed mulch is laid for herbs. Stand to sow them.".into(), false);
        }
        if let Some(why) = wait { return (why.into(), false); }
        let wood = self.player.craft.store.of(Stuff::Wood);
        (format!("Sow sunflowers for lamp oil\n{wood}/{SUNFLOWER_WOOD} wood"), wood >= SUNFLOWER_WOOD)
    }

    pub(super) fn sow_sunflowers(&mut self, bed: usize, x: f32, y: f32) {
        let t = &mut self.floor.things[bed];
        (t.state, t.t, t.n) = (ROOTING, SUNFLOWER_EARLY, FLOWER);
        self.emit(Ev::Buy, x, y, 0.);
        self.say("Sunflowers are sown. Tend the bed once the shoots take root.");
    }

    pub(super) fn sunflower_harvest_line(&self) -> (String, bool) {
        let p = &self.player;
        if p.oil > 0. && p.gear.fuel != Stuff::Oil {
            return ("The sunflowers are ripe. Bring a lantern with lamp oil or an empty reservoir.".into(), false);
        }
        if OIL_MAX - p.oil < SUNFLOWER_OIL {
            return (format!("The sunflowers are ripe. Leave room for {SUNFLOWER_OIL} lamp oil."), false);
        }
        (format!("Press sunflower seeds for {SUNFLOWER_OIL} lamp oil"), true)
    }

    pub(super) fn take_sunflower_oil(&mut self, x: f32, y: f32) {
        self.lamp_takes(Stuff::Oil, SUNFLOWER_OIL);
        self.emit(Ev::LampUp, x, y, 0.);
        self.say(format!("The sunflowers give {SUNFLOWER_OIL} lamp oil."));
    }
}
