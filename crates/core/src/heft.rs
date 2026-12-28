//! What a body weighs, in grains of stone, whoever asks: a deck that bears it, somebody who hauls it. It is the sum of the grains
//! that are left of it, so who has lost an arm, taken off his plates or been burnt thin weighs less.

use crate::data::Delver;
use crate::map::Thing;
use crate::shards::{made_weight, weight};
use crate::state::*;
use gem_matter::Figure;
use std::sync::OnceLock;

pub(crate) fn figure(d: Delver) -> Figure { match d { Delver::Vagrant => Figure::Vagrant, Delver::Robber => Figure::Robber, Delver::Ratcatcher => Figure::Ratcatcher, Delver::Courier => Figure::Courier, Delver::Pilgrim => Figure::Pilgrim } }
/// A figure as it was made. Asked every few steps, so it is counted once.
pub fn whole(f: Figure) -> f32 {
    static ALL: [OnceLock<f32>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| made_weight(f))
}
/// Somebody without what they have on. They are worn larger than they were drawn, so that others see their eyes where the rules have
/// them, and are no heavier for that: a body is a skin of grains, so it is by how much more face it has.
pub fn bare(d: Delver) -> f32 { let (f, k) = (figure(d), gem_matter::scale(figure(d))); whole(f) / (k * k) }
impl Player {
    /// With the plates, as far as they are left, and every weapon.
    pub fn heft(&self, d: Delver) -> f32 {
        self.heft_without(d, None)
    }

    fn heft_without(&self, d: Delver, grounded: Option<crate::Weapon>) -> f32 {
        let torches = self.gear.torches.iter().flatten().map(|t| weight(t.piece.figure, &t.piece.body)).sum::<f32>();
        let shields = crate::wield::Hand::ALL.into_iter().filter_map(|h| self.gear.shield_in(h)).map(|b| weight(Figure::Shield, b)).sum::<f32>();
        let arms = self.weapons.iter().copied().filter(|w| Some(*w) != grounded).map(|w| {
            if w == crate::Weapon::Found { self.gear.piece.as_ref().map_or(0., |p| weight(p.figure, &p.body)) }
            else { whole(w.figure()) * self.loot.get(w).map_or(1., |m| m.stats(w).mass) }
        }).sum::<f32>();
        bare(d) + torches + shields + self.gear.fitting_mass() + self.gear.plates.as_ref().map_or(0., |(f, b)| weight(*f, b)) + arms
    }
}
impl Mob {
    /// What is left of it.
    pub fn heft(&self) -> f32 { if self.body.skin.is_empty() { whole(self.figure()) } else { weight(self.figure(), &self.body) } }
}
impl World {
    pub(crate) fn delver_heft(&self, seat: usize) -> f32 {
        self.seat(seat).heft_without(self.who(seat), self.arm_on_floor_for(seat))
    }

    pub(crate) fn player_heft(&self) -> f32 { self.delver_heft(self.seated()) }

    /// What is left of a thing that stands somewhere: nothing if it is not made of grains.
    pub fn thing_heft(&self, t: &Thing) -> f32 { let Some((f, _)) = crate::props::stance(t) else { return 0. }; self.prop(t.id).map_or_else(|| whole(f), |p| weight(f, &p.body)) }
}
