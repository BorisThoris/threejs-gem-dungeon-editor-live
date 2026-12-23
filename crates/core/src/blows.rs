//! What kind of blow it is, before anybody asks what it does: out of the shape and the stuff of what lands.

use crate::data::Weapon;
use crate::state::*;
use crate::wounds::Strike;
use gem_matter::arms::{Force, force};
use gem_matter::{Can, Figure, Stuff, Zone, anatomy, plan};

/// The arm that holds a weapon, as it is drawn.
pub fn arm(w: Weapon) -> Figure { match w { Weapon::Sword => Figure::ArmSword, Weapon::Spear => Figure::ArmSpear, Weapon::Axe => Figure::ArmAxe, Weapon::Pistol => Figure::ArmPistol, Weapon::Blunderbuss => Figure::ArmBlunderbuss } }
/// So narrow a blow goes end first, half of it in degrees.
const THRUST: f32 = 40.;

impl World {
    /// What the weapon in the player's hand does now, worn as it is.
    pub fn wields(&self) -> Force {
        let (w, g) = (self.player.weapon, &self.player.gear);
        if w.info().balls > 0 { return Force::POINT; }
        let p = plan(arm(w));
        force(p, |i| (p.slots[i].zone == Zone::Held && g.there(w, i)).then(|| p.slots[i].stuff), w.info().arc < THRUST).unwrap_or(Force::BLUNT).dulled(g.keen(w))
    }
}
impl Mob {
    /// What it hits with, as much of it as is left: what is in its hand, or else the hand, or all of it.
    pub fn strikes(&self) -> Strike {
        let f = self.figure();
        let p = plan(f);
        let armed = !self.disarmed() && self.wits.by == crate::minds::Move::Blow && anatomy(f).organs.iter().any(|o| o.can == Can::Strike && o.of.contains(&Zone::Held));
        let of = |i: usize| { let z = p.slots[i].zone; if armed { z == Zone::Held } else { matches!(z, Zone::ArmL | Zone::ArmR) } };
        let held = |i: usize| match self.body.skin.get(i) { Some(s) => s.held.then_some(s.stuff), None => Some(p.slots[i].stuff) }.filter(|_| of(i));
        let mut n = [0u32; Stuff::ALL.len()];
        for i in 0..p.slots.len() { if let Some(s) = held(i) { n[s as usize] += 1; } }
        let stuff = Stuff::ALL.into_iter().max_by_key(|s| (n[*s as usize] as f32 * gem_matter::arms::weighs(*s)) as u32).unwrap_or(Stuff::Bone);
        let low = self.wits.by == crate::minds::Move::Lunge || p.size.1 < 0.8;
        // Bare, it is a claw if it rakes and all of it if it does not.
        let k = if armed { force(p, held, false).unwrap_or(Force::BLUNT) } else if self.wits.by == crate::minds::Move::Ram { Force::BLUNT } else { Force { weight: 0.5, ..Force::EDGE } };
        Strike::of(k, stuff, if low { 0.3 } else { 1.1 })
    }
}
