//! How wet whoever goes down is. They get wet as a creature does and dry as fast (see `tread`), but from the feet up: wading wets
//! the legs, and the hands are wet from rain, from water that falls on them and from swimming. No rule asks for it and nothing drips
//! off them, so a run goes as it did. It is for the eyes of all who are there.

use gem_matter::same::Alike;
use crate::party::feet_of;
use crate::state::World;
use crate::tuning::{DT, seen::{ARM_HIGH, DRIES_FROM, RAINED, WADED_WET}, senses::SOAKED};

impl World {
    /// How wet somebody still is, 0 to 1. The last of it is at their feet.
    pub fn wet_on(&self, seat: usize) -> f32 { self.tread.wet_of(feet_of(seat)) }

    /// So wet from now on, for the lab and for tests.
    pub fn lab_wet(&mut self, wet: f32) { let who = self.party.feet(); self.tread.wets(who, wet); }

    /// The one who is seated, for a step.
    pub(crate) fn soaks_me(&mut self) {
        let (who, x, y) = (self.party.feet(), self.player.x, self.player.y);
        let was = self.tread.wet_of(who);
        let below = self.level_with(x, y) && !self.player.climbing();
        let showers = self.streams.spate.showers(self.floor.idx(x, y));
        let rain = if self.sky.on { self.rains_on(x, y) } else { 0. };
        let is = if below && self.hot(x, y) { 0. }
            else if self.player.motion.swim || showers { 1. }
            else if rain > 0. { (was + rain * DT / RAINED).smaller(1.) }
            else { (was - DT / SOAKED).larger(0.) };
        let is = if below && self.doused_at(x, y) { is.larger(WADED_WET) } else { is };
        if is != was { self.tread.wets(who, is); }
    }
}

/// How wet the arms are of somebody who is so wet, in eighths. It dries from the top, as the grains of a body show it.
pub fn on_arms(wet: f32) -> u8 { (((wet * DRIES_FROM.0 - ARM_HIGH) * DRIES_FROM.1).clamp(0., 1.) * crate::tuning::seen::EIGHTHS).ceil() as u8 }
