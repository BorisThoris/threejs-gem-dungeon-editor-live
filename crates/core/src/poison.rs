//! Poison in the blood, and balm. How a creature or the player comes by it, what it does there, and how it goes on: into what
//! they bleed, and into whoever eats of them. Pools of it are `wet`'s like any other, and its fumes are `smoke`'s.

use crate::state::*;

impl World {
    pub(crate) fn poison_step(&mut self) {}
    /// So much poison gets into the player. The one place where that is said: what it does to them hangs on it.
    #[allow(dead_code)]
    pub(crate) fn poison_me(&mut self, much: f32, _by: &'static str) { self.player.ill += much; }
    #[allow(dead_code)] pub(crate) fn poison_mob(&mut self, _m: &mut Mob, _much: f32) {}
    /// So much balm gets into the player.
    #[allow(dead_code)]
    pub(crate) fn soothe_me(&mut self, much: f32) { self.player.ill = (self.player.ill - much).max(0.); }
}
