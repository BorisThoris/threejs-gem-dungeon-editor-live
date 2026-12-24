//! What somebody does next. Everything it cares for (`kinds`) is weighed by what it needs, by its temper and by what it has
//! noticed, and the heaviest wins; what it is already about counts for a little more, so that it finishes what it begins.
//! It thinks a few times in a second and not all at the same time as the others.

/// What there is to be about.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Aim { #[default] Wander, Rest, Eat, Hunt, Flee, /// Out of sight, and still.
    Hide, /// To where something was noticed, to see what it is.
    Look, /// After somebody, not to harm them.
    Follow, /// Back to where it belongs.
    Home, /// To where the air is as it likes it.
    Ease, /// To one of its own who is in trouble.
    Help, /// Its own ground, its young, or what it has.
    Guard, /// To carry something home.
    Gather }
impl Aim { pub const ALL: [Aim; 13] = { use Aim::*; [Wander, Rest, Eat, Hunt, Flee, Hide, Look, Follow, Home, Ease, Help, Guard, Gather] }; }
crate::pack::pack_all!(Aim);
