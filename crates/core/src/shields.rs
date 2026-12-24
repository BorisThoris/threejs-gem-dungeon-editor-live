//! What is held in front. A shield is a body of its own, in the left hand of whoever has one, and a blow has to get through it.

use crate::ether::Cut;
use crate::state::*;
use crate::wounds::Strike;

impl World {
    /// Something is about to hit the player from (fx, fy). Whether what they hold in front has stopped all of it.
    pub(crate) fn shielded(&mut self, _s: &Strike, _fx: f32, _fy: f32) -> bool { false }
    /// The player, or something else, is about to hit `m` along `angle`. What gets past what it holds in front: None if nothing.
    pub(crate) fn fended(&mut self, _m: &mut Mob, damage: i32, _angle: f32, cut: Cut) -> Option<(i32, Cut)> { Some((damage, cut)) }
}
