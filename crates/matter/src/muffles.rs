//! What gets through a stuff of the sound that meets it. It goes by how thick it is, and what is high is lost first. One row
//! each, beside `swallows`, which says what a face gives back.

use crate::same::Same;
use crate::same::Alike;
use crate::Stuff;
use crate::swallows::Bands;

impl Stuff {
    /// What a tile of it takes, as a power of e: low, middle and high.
    pub fn muffles(self) -> Bands {
        use Stuff::*;
        match self {
            Stone | Clinker => [8., 14., 20.],
            Iron | Gold => [30., 50., 70.],
            Gem => [10., 16., 22.],
            Wood | Bone => [3., 6., 12.],
            Ice => [6., 10., 14.],
            Cloth | Leaf | Petal | Creeper | Fungus => [0.8, 2.5, 6.],
            // Anything else goes by how hard it is until it has a row here.
            _ => { let k = self.ring().hard.clamp(0., 1.); [2. + 6. * k, 4. + 10. * k, 8. + 12. * k] }
        }
    }
    /// The share that gets through so many tiles of it. The first of it takes the most: a leaf of a tenth takes a third of what a
    /// whole tile does.
    pub fn lets(self, thick: f32) -> Bands { let k = thick.larger(0.).sqrt(); self.muffles().map(|m| (-m * k).exponential()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thicker_lets_less_through_and_what_is_high_goes_first() {
        for s in Stuff::ALL {
            let (thin, thick) = (s.lets(0.1), s.lets(1.));
            assert!(thin[0] > thin[1] && thin[1] > thin[2], "{s:?} {thin:?}");
            for b in 0..3 { assert!(thick[b] < thin[b] && thin[b] < 1., "{s:?} {thin:?} {thick:?}"); }
        }
        assert!(Stuff::Wood.lets(0.1)[0] > Stuff::Iron.lets(0.1)[0]);
    }
}
