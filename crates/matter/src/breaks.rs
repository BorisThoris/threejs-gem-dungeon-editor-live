//! What becomes of a piece of something when it falls hard: whether it breaks, along what, and what it weighs.

use crate::Stuff;

/// How a stuff takes a hard knock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Breaks {
    /// Into a few blocks and chips.
    Blocks,
    /// Along its length, where it was joined and where its grain runs.
    Splinters,
    /// All at once, into slivers.
    Shatters,
    /// It rings, and is what it was.
    Rings,
    /// It gives, and lies where it fell.
    Gives,
}

impl Stuff {
    pub const fn breaks(self) -> Breaks {
        use Stuff::*;
        match self {
            Stone | Bone | Clinker => Breaks::Blocks,
            Wood => Breaks::Splinters,
            Gem | Ether | Ice => Breaks::Shatters,
            Iron | Gold => Breaks::Rings,
            Flesh | Cloth | Ember | Ash | Water | Blood | Oil | Tallow | Slag | Bile | Creeper | Fungus | Leaf => Breaks::Gives,
        }
    }
    /// What a grain of it weighs, where one of stone weighs 1.
    pub const fn weighs(self) -> f32 {
        use Stuff::*;
        match self { Iron => 3., Gold => 6., Stone | Gem | Clinker => 1., Bone => 0.7, Wood => 0.3, Slag => 2., Leaf => 0.04, Cloth | Ash | Ember | Creeper | Fungus => 0.15, _ => 0.4 }
    }
}
