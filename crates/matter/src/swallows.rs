//! What a face of a stuff keeps of the sound that meets it: the rest comes back. One row each, beside `ring`.

use crate::Stuff;

/// Shares, of what is low, middle and high: at 250, 1000 and 4000 Hz.
pub type Bands = [f32; 3];
/// What an opening gives back.
pub const OPEN: Bands = [1.; 3];

impl Stuff {
    /// Stone, water and wood (boards with gaps between them) are from published tables; what is soft and what is dug up is ours.
    pub fn swallows(self) -> Bands {
        use Stuff::*;
        match self {
            Stone => [0.03, 0.04, 0.06],
            // From the same tables: fired and laid close, it keeps hardly more than stone does, and lime smoothed on a wall less.
            Brick => [0.03, 0.04, 0.07],
            Lime => [0.02, 0.03, 0.05],
            Clinker => [0.06, 0.10, 0.16],
            Iron | Gold => [0.02, 0.02, 0.03],
            Gem | Ether | Ice => [0.02, 0.02, 0.03],
            Bone => [0.05, 0.08, 0.15],
            Wood => [0.30, 0.20, 0.18],
            Flesh => [0.15, 0.30, 0.45],
            Cloth => [0.10, 0.45, 0.70],
            Ash | Ember => [0.15, 0.35, 0.60],
            Leaf | Creeper | Fungus => [0.12, 0.40, 0.65],
            // What runs lies flat, and gives nearly all of it back.
            _ if self.row().flow.is_some() => [0.01, 0.015, 0.025],
            // Anything new goes by how hard a face it has until it has a row here.
            _ => { let soft = 1. - self.ring().hard.clamp(0., 1.); [0.03 + 0.10 * soft, 0.03 + 0.45 * soft, 0.05 + 0.68 * soft] }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_soft_keeps_what_is_high_and_what_is_hard_keeps_little() {
        for s in Stuff::ALL {
            let a = s.swallows();
            assert!(a.iter().all(|v| (0.005..1.).contains(v)), "{s:?} {a:?}");
            if s.ring().hard < 0.1 { assert!(a[2] > 0.5 || s.row().flow.is_some(), "{s:?} {a:?}"); }
            if s.ring().hard > 0.75 { assert!(a[1] < 0.15, "{s:?} {a:?}"); }
        }
    }
}
