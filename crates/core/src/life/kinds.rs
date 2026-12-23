//! Who has which senses, and what they care for. A creature that is new to the game gets a row here; one without lives as it
//! always did.

use crate::life::drives::Aim;
use crate::life::senses::Senses;
use crate::map::MobKind;

#[derive(Clone, Copy, Debug)]
pub struct Habit {
    pub who: MobKind, pub senses: Senses,
    /// What it may set its mind on, and how much that weighs with it when all else is even. What is not here it never does.
    pub cares: &'static [(Aim, f32)],
}
/// Eyes in front and nothing else to speak of.
const PLAIN: Senses = Senses { sight: 7., wide: 1.2, still: 0.7, night: 0.4, ears: 1., feet: 0., nose: 0., warmth: 0., charge: 0., ether: 0. };
const NONE: Senses = Senses { sight: 0., wide: 0., still: 0., night: 0., ears: 0., feet: 0., nose: 0., warmth: 0., charge: 0., ether: 0. };

pub const HABITS: [Habit; 8] = {
    use Aim::*;
    use MobKind::*;
    [
        Habit { who: Rat, senses: Senses { sight: 5., wide: 2.4, nose: 7., night: 0.9, ..PLAIN }, cares: &[(Flee, 1.), (Eat, 0.6), (Gather, 0.3), (Rest, 0.3), (Look, 0.3), (Wander, 0.2)] },
        Habit { who: Louse, senses: Senses { sight: 3., wide: 2.8, nose: 8., feet: 3., ..PLAIN }, cares: &[(Flee, 1.), (Eat, 0.6), (Rest, 0.3), (Wander, 0.2)] },
        Habit { who: Stoat, senses: Senses { sight: 9., wide: 1.4, nose: 6., still: 0.4, night: 0.9, ..PLAIN }, cares: &[(Flee, 1.), (Hunt, 0.8), (Eat, 0.4), (Rest, 0.4), (Look, 0.3), (Wander, 0.2)] },
        // Born where there was never any light: it has no eyes, and is not the worse for it.
        Habit { who: Olm, senses: Senses { ears: 1.4, feet: 6., nose: 3., ..NONE }, cares: &[(Hunt, 0.9), (Look, 0.7), (Rest, 0.4), (Home, 0.3), (Flee, 0.6), (Wander, 0.2)] },
        Habit { who: Chiton, senses: Senses { sight: 2.5, wide: 3.1, feet: 4., ether: 9., ..PLAIN }, cares: &[(Eat, 0.7), (Hide, 0.9), (Rest, 0.3), (Wander, 0.2)] },
        Habit { who: Bonehand, senses: PLAIN, cares: &[(Look, 0.6), (Help, 0.6), (Rest, 0.5)] },
        Habit { who: Husk, senses: Senses { ether: 14., ..PLAIN }, cares: &[(Look, 0.6)] },
        Habit { who: Clockwork, senses: Senses { sight: 8., still: 1., night: 1., charge: 10., ..PLAIN }, cares: &[(Look, 0.6), (Rest, 0.2)] },
    ]
};
pub fn habit(who: MobKind) -> Option<&'static Habit> { HABITS.iter().find(|h| h.who == who) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobody_has_two_rows() { for (i, h) in HABITS.iter().enumerate() { assert!(HABITS[..i].iter().all(|o| o.who != h.who), "{:?}", h.who); } }
}
