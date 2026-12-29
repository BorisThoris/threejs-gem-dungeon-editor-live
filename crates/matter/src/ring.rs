//! How a stuff sounds when something touches it: one row each, beside the bank's. A thing has no sound of its own; what it is
//! made of has one, and size and wear bend it (`gem_audio::touch`).

use crate::Stuff;

pub mod clash;
pub use clash::{Clash, clash};

/// What sort of thing rings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Timbre { Bell, Crystal, Glass, Wood, Stone, Iron, Bone, Skin }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub timbre: Timbre,
    /// Hz, for a piece an arm long. Bigger is lower.
    pub pitch: f32,
    /// Seconds a piece like that goes on.
    pub decay: f32,
    /// How much of it is crumbs and rustling, 0 to 1.
    pub grit: f32,
    /// How hard a face it gives whatever meets it, 0 to 1: on cloth nothing rings.
    pub hard: f32,
    /// How long it goes on when nothing holds it, whatever its size: how many times it swings before it is down to a third. Iron
    /// and crystal go on by themselves, wood and stone hardly do.
    pub own: f32,
    /// How it catches on what it is dragged or bent along, 0 to 1: wood creaks, ash does not.
    pub stick: f32,
}
const fn ring(timbre: Timbre, pitch: f32, decay: f32, grit: f32, hard: f32) -> Ring { Ring { timbre, pitch, decay, grit, hard, own: if hard < 0.2 { 2. } else { 28. }, stick: 0.2 } }
impl Ring { const fn alone(self, own: f32, stick: f32) -> Ring { Ring { own, stick, ..self } } }

impl Stuff {
    pub fn ring(self) -> Ring {
        use Stuff::*;
        match self {
            Bone => ring(Timbre::Bone, 640., 0.07, 0.3, 0.6).alone(14., 0.4),
            // Wilful iron is iron.
            Iron | Wilful => ring(Timbre::Iron, 620., 0.34, 0.05, 1.).alone(450., 0.6),
            Flesh => ring(Timbre::Skin, 120., 0.07, 0.1, 0.15).alone(2.5, 0.1),
            Cloth => ring(Timbre::Skin, 95., 0.05, 0.55, 0.05).alone(2., 0.15),
            Wood => ring(Timbre::Wood, 215., 0.13, 0.2, 0.5).alone(9., 0.8),
            Bark => ring(Timbre::Wood, 175., 0.1, 0.45, 0.4).alone(8., 0.7),
            Stone => ring(Timbre::Stone, 300., 0.09, 0.5, 0.9).alone(28., 0.25),
            Gold => ring(Timbre::Bell, 1250., 0.6, 0., 0.7).alone(380., 0.3),
            Gem => ring(Timbre::Crystal, 1480., 0.9, 0., 1.).alone(320., 0.5),
            Ember => ring(Timbre::Stone, 420., 0.05, 0.9, 0.3).alone(5., 0.),
            Ether => ring(Timbre::Glass, 1760., 0.3, 0.3, 0.4).alone(160., 0.2),
            Ash => ring(Timbre::Skin, 110., 0.04, 1., 0.1).alone(1.5, 0.),
            Clinker => ring(Timbre::Stone, 380., 0.06, 0.8, 0.8).alone(18., 0.3),
            // It clinks where stone knocks.
            Brick => ring(Timbre::Stone, 460., 0.08, 0.45, 0.8).alone(26., 0.3),
            Lime => ring(Timbre::Stone, 340., 0.05, 0.7, 0.5).alone(10., 0.15),
            Limestone => ring(Timbre::Stone, 420., 0.14, 0.3, 0.9).alone(28., 0.25),
            Sandstone => ring(Timbre::Stone, 260., 0.07, 0.8, 0.7).alone(22., 0.2),
            Slate => ring(Timbre::Stone, 700., 0.1, 0.4, 0.8).alone(30., 0.35),
            Granite => ring(Timbre::Stone, 520., 0.16, 0.2, 1.).alone(34., 0.3),
            Coal => ring(Timbre::Stone, 460., 0.04, 0.9, 0.4).alone(8., 0.2),
            Flint => ring(Timbre::Glass, 1300., 0.12, 0.2, 1.).alone(60., 0.45),
            Clay => ring(Timbre::Skin, 120., 0.05, 0.1, 0.12),
            Fireglass => ring(Timbre::Glass, 1320., 0.16, 0.2, 0.8).alone(140., 0.4),
            Lightstone => ring(Timbre::Stone, 880., 0.22, 0.25, 0.8).alone(24., 0.35),
            Leaf | Petal => ring(Timbre::Skin, 130., 0.04, 0.9, 0.04).alone(1.5, 0.1),
            Glimmer => ring(Timbre::Skin, 170., 0.05, 0.3, 0.05).alone(2., 0.1),
            Ice => ring(Timbre::Crystal, 1150., 0.12, 0.35, 0.8).alone(60., 0.6),
            // What runs gives way; its splash is not a ring.
            _ if self.row().flow.is_some() => ring(Timbre::Skin, 150., 0.05, 0., 0.1),
            // What grows is soft, and rustles.
            _ if self.row().grows.is_some() => ring(Timbre::Skin, 125., 0.05, 0.7, 0.06),
            // Anything new goes by how it takes an edge until it has a row here.
            _ => { let k = ((self.row().edge - 1.) / 6.).clamp(0., 1.); ring(Timbre::Stone, 260. + 300. * k, 0.08, 0.4, 0.2 + 0.7 * k) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stuff_has_a_sound_and_iron_is_not_stone() {
        for s in Stuff::ALL {
            let r = s.ring();
            assert!((60. ..3000.).contains(&r.pitch) && (0.02..=2.).contains(&r.decay) && (0. ..=1.).contains(&r.grit) && (0. ..=1.).contains(&r.hard), "{s:?} {r:?}");
            // Hard ones ring for longer than what gives.
            for o in Stuff::ALL { let q = o.ring(); if r.hard >= 0.9 && q.hard <= 0.15 { assert!(r.decay > q.decay, "{s:?} and {o:?}"); } }
        }
        assert!(Stuff::Iron.ring().decay > Stuff::Stone.ring().decay * 2.);
    }
}
