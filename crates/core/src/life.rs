//! What lives down there lives for its own sake. Each creature has a temper it was born with, needs that grow, and what it
//! has noticed of the world by the senses its kind has; out of those it makes up its mind, and the player is one more thing
//! it may have noticed. What kinds there are, what they sense and what they care for is a row each in `kinds`; nothing else
//! in here goes by a name.
//!
//! `senses`: what somebody notices, and what it remembers of that. `drives`: what it does next, by weight. `herd`: what one
//! tells another. `clime`: what the air of a room is like, and what passes between rooms. `afar`: what goes on, more
//! cheaply, where nobody can see it, and what is still so when somebody comes back.

pub mod afar;
pub mod clime;
pub mod drives;
pub mod herd;
pub mod kinds;
mod roost;
pub mod senses;

use crate::state::*;

/// What somebody is like, each 0 to 1 and most of them near the middle. It is drawn once, from the floor and who they are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Temper {
    /// How much it takes to frighten it; how readily it goes to look at what it does not know; how soon it bites.
    pub bold: f32, pub curious: f32, pub fierce: f32,
    /// How well it remembers and how soon it understands; how long it keeps at a thing; how much it cares for its own.
    pub wits: f32, pub patient: f32, pub loyal: f32,
    /// How much it wants of what there is; how much it minds being come upon in its own place; how much it likes company.
    pub greedy: f32, pub jealous: f32, pub friendly: f32,
}
crate::pack::pack!(Temper { bold, curious, fierce, wits, patient, loyal, greedy, jealous, friendly });
impl Default for Temper { fn default() -> Temper { Temper { bold: 0.5, curious: 0.5, fierce: 0.5, wits: 0.5, patient: 0.5, loyal: 0.5, greedy: 0.5, jealous: 0.5, friendly: 0.5 } } }
impl Temper {
    /// By dice of its own, so that nobody else's fall otherwise for it.
    pub fn born(seed: u32, depth: u32, id: u32) -> Temper {
        let mut r = crate::rng::Rng::named(seed ^ id.wrapping_mul(0x9e37_79b1), &format!("temper{depth}"));
        let mut one = || (r.unit() + r.unit()) / 2.;
        Temper { bold: one(), curious: one(), fierce: one(), wits: one(), patient: one(), loyal: one(), greedy: one(), jealous: one(), friendly: one() }
    }
}

/// What a creature has of its own besides its body and its `Mode`. Times are of the world.
#[derive(Clone, Debug, Default)]
pub struct Soul {
    pub temper: Temper,
    /// 0 when it wants for nothing, 1 when it can think of nothing else.
    pub hungry: f32, pub tired: f32, pub afraid: f32,
    /// What it is about, since when, and when it thinks again.
    pub aim: drives::Aim, pub since: f32, pub thinks_at: f32,
    /// What it last noticed that matters to it. It knows no more than this: see `senses::Mark`.
    pub mark: Option<senses::Mark>,
    /// Where it belongs, if anywhere, and whom it goes with.
    pub home: Option<(f32, f32)>, pub with: Option<u32>,
}
crate::pack::pack!(Soul { temper, hungry, tired, afraid, aim, since, thinks_at, mark, home, with });

/// What the floor knows of its own life.
#[derive(Clone, Debug, Default)]
pub struct Life {
    /// The air of each room, by its index.
    pub climes: Vec<clime::Clime>,
    /// What has been cried out in this step, for whoever is near enough to hear and knows what it means.
    pub cries: Vec<herd::Cry>,
}
crate::pack::pack!(Life { climes, cries });

impl World {
    /// A floor has just been opened, and everybody it was drawn with is on it.
    pub(crate) fn life_lay(&mut self) {
        self.life = Life::default();
        self.clime_lay();
        self.afar_lay();
    }
    /// Once a step, when everybody has acted.
    pub(crate) fn life_step(&mut self) {
        self.herd_step();
        self.clime_step();
        self.afar_step();
    }
}
