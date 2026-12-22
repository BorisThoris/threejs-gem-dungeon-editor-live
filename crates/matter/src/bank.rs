//! The bank: what every stuff is and does, one row each. Rules, fire, pools, blows, gloss and the inspector all read these
//! rows; nothing else says what iron is. A row never changes while the game runs: what happens to one grain (its heat,
//! whether it is held) is kept with the grain.

use crate::Stuff;

/// How a stuff that runs behaves once it is on the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    /// Seconds until one full cell of it has dried away.
    pub lasts: f32,
    /// How deep a cell of it stands before the rest runs on: thick stuff heaps up, thin stuff goes far.
    pub stands: f32,
    /// Seconds a full tile of it burns, once lit. 0: it does not.
    pub fuel: f32,
    pub rgb: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub name: &'static str,
    /// What a grain of it, worn or built with, costs an edge and a ball, where bare flesh costs 1. Never less than 1.
    pub edge: f32, pub ball: f32,
    /// How readily it takes fire from beside it, 0 to 1; 0 never burns.
    pub tinder: f32,
    /// How it shines, 0 to 15.
    pub gloss: u8,
    /// Its light when it is a free grain, 0 to 255.
    pub glow: u8,
    pub flow: Option<Flow>,
}

const fn dry(name: &'static str, edge: f32, ball: f32, tinder: f32, gloss: u8) -> Row { Row { name, edge, ball, tinder, gloss, glow: 0, flow: None } }
const fn wet(name: &'static str, tinder: f32, gloss: u8, glow: u8, flow: Flow) -> Row { Row { name, edge: 1., ball: 1., tinder, gloss, glow, flow: Some(flow) } }

impl Stuff {
    pub const ALL: [Stuff; 17] = { use Stuff::*; [Bone, Iron, Flesh, Cloth, Wood, Stone, Gold, Gem, Ember, Ether, Ash, Water, Blood, Oil, Tallow, Slag, Bile] };
    pub const fn row(self) -> &'static Row {
        match self {
            Stuff::Bone => const { &dry("bone", 1.2, 1.4, 0.35, 1) },
            Stuff::Iron => const { &dry("iron", 4., 2.2, 0., 7) },
            Stuff::Flesh => const { &dry("flesh", 1., 1., 0.5, 0) },
            Stuff::Cloth => const { &dry("cloth", 1., 1., 1., 0) },
            Stuff::Wood => const { &dry("wood", 1.3, 1., 0.6, 0) },
            Stuff::Stone => const { &dry("stone", 9., 6., 0., 1) },
            Stuff::Gold => const { &dry("gold", 2.5, 2., 0., 11) },
            Stuff::Gem => const { &dry("gemstone", 12., 8., 0., 14) },
            Stuff::Ember => const { &Row { glow: 0, ..dry("ember", 1., 1., 0., 0) } },
            Stuff::Ether => const { &Row { glow: 170, ..dry("ether", 1., 1., 0., 6) } },
            Stuff::Ash => const { &dry("ash", 1., 1., 0., 0) },
            Stuff::Water => const { &wet("water", 0., 14, 0, Flow { lasts: 45., stands: 0.35, fuel: 0., rgb: [38, 62, 74] }) },
            Stuff::Blood => const { &wet("blood", 0., 10, 0, Flow { lasts: 60., stands: 0.6, fuel: 0., rgb: [92, 14, 20] }) },
            Stuff::Oil => const { &wet("lamp oil", 1., 13, 0, Flow { lasts: 180., stands: 0.4, fuel: 6., rgb: [58, 44, 18] }) },
            Stuff::Tallow => const { &wet("tallow", 0.9, 5, 0, Flow { lasts: 120., stands: 0.9, fuel: 4., rgb: [176, 160, 112] }) },
            Stuff::Slag => const { &wet("slag", 0., 3, 235, Flow { lasts: 9., stands: 1., fuel: 0., rgb: [255, 112, 28] }) },
            Stuff::Bile => const { &wet("bile", 0., 11, 60, Flow { lasts: 25., stands: 0.5, fuel: 0., rgb: [122, 168, 38] }) },
        }
    }
}

/// What comes of two stuffs meeting. Open fire goes by `Ember`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meet {
    /// Both are spent: the fire is out, and there is steam.
    Quench,
    /// The first takes fire.
    Light,
    /// The first goes hard, as this, with steam.
    Set(Stuff),
    /// The second is eaten away by the first.
    Eat,
}
/// The whole of the chemistry. Either order may be asked for; the answer is told from the side of the row.
pub const MEETINGS: [(Stuff, Stuff, Meet); 6] = {
    use Stuff::*;
    [
        (Water, Ember, Meet::Quench),
        (Oil, Ember, Meet::Light),
        (Tallow, Ember, Meet::Light),
        (Slag, Water, Meet::Set(Stone)),
        (Slag, Blood, Meet::Set(Stone)),
        (Bile, Iron, Meet::Eat),
    ]
};
/// What happens where `a` and `b` touch, and whether `a` is the one the row is about.
pub fn meet(a: Stuff, b: Stuff) -> Option<(Meet, bool)> {
    MEETINGS.iter().find_map(|&(p, q, m)| if (p, q) == (a, b) { Some((m, true)) } else if (p, q) == (b, a) { Some((m, false)) } else { None })
}
/// Whether a charge runs through it, and whether a foot slides on it.
pub fn carries(s: Stuff) -> bool { matches!(s, Stuff::Water | Stuff::Blood | Stuff::Bile) }
pub fn slick(s: Stuff) -> bool { matches!(s, Stuff::Oil | Stuff::Tallow) }
/// Whether it sets light to what it touches.
pub fn sears(s: Stuff) -> bool { matches!(s, Stuff::Slag | Stuff::Ember) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stuff_has_a_row_of_its_own() {
        for (i, s) in Stuff::ALL.iter().enumerate() {
            assert_eq!(*s as usize, i, "{s:?} is out of order");
            let r = s.row();
            assert!(r.edge >= 1. && r.ball >= 1. && (0. ..=1.).contains(&r.tinder) && r.gloss < 16, "{s:?}: {r:?}");
            assert!(Stuff::ALL[..i].iter().all(|o| o.row().name != r.name), "two called {}", r.name);
            if let Some(f) = r.flow { assert!(f.lasts > 0. && f.stands > 0. && f.stands <= 1.); assert_eq!(f.fuel > 0., r.tinder > 0., "{s:?} burns or it does not"); }
        }
    }

    #[test]
    fn two_stuffs_meet_in_one_way() {
        for (i, a) in MEETINGS.iter().enumerate() { for b in &MEETINGS[..i] { assert!((a.0, a.1) != (b.0, b.1) && (a.0, a.1) != (b.1, b.0), "{a:?} and {b:?}"); } }
        // Whatever burns on the floor is lit by fire, and whatever is lit by fire burns.
        for s in Stuff::ALL { if let Some(f) = s.row().flow { assert_eq!(f.fuel > 0., meet(s, Stuff::Ember) == Some((Meet::Light, true)), "{s:?}"); } }
    }
}
