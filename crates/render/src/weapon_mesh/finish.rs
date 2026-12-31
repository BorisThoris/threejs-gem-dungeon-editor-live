//! What every surface of a close weapon is made of. Whoever gives a face its finish knows that, and the grains beside it do not: there is
//! none of the wrap on a pick in its figure, and the wooden stock of the Bailiff lies round a block of leather.

use gem_matter::Stuff;
use gem_matter::looks::Lies;

/// Its color, and how much it shines.
pub(super) type Finish = [f32; 4];

pub(super) const STEEL: Finish = [0.61, 0.65, 0.67, 0.82];
pub(super) const EDGE: Finish = [0.76, 0.79, 0.79, 0.91];
pub(super) const FULLER: Finish = [0.40, 0.46, 0.49, 0.72];
pub(super) const IRON: Finish = [0.38, 0.42, 0.44, 0.73];
/// The edges, the hollow and the flats of the greatsword, and its guard.
pub(super) const BLADE: [Finish; 3] = [[0.78, 0.81, 0.82, 0.91], [0.46, 0.52, 0.57, 0.69], [0.64, 0.69, 0.72, 0.82]];
pub(super) const HILT: [Finish; 2] = [[0.33, 0.38, 0.43, 0.78], [0.55, 0.59, 0.62, 0.85]];
/// The head of the maul, and the two faces it strikes with.
pub(super) const BLOCK: Finish = [0.40, 0.44, 0.46, 0.68];
pub(super) const STRIKES: Finish = [0.63, 0.65, 0.65, 0.80];
/// The inside of a barrel.
pub(super) const BORE: Finish = [0.105, 0.100, 0.092, 0.29];

pub(super) const BRASS: Finish = [0.56, 0.39, 0.18, 0.58];
pub(super) const KNOB: Finish = [0.51, 0.38, 0.19, 0.68];
pub(super) const BRACE: Finish = [0.57, 0.41, 0.23, 0.69];

pub(super) const OAK: Finish = [0.37, 0.24, 0.14, 0.22];
/// The haft of the maul.
pub(super) const CORE: Finish = [0.39, 0.24, 0.12, 0.18];
pub(super) const WALNUT: Finish = [0.32, 0.18, 0.095, 0.22];
/// The stock of a crossbow.
pub(super) const STOCK: Finish = [0.28, 0.145, 0.076, 0.22];
/// The corners and the flats of a bow.
pub(super) const STAVE: [Finish; 2] = [[0.51, 0.35, 0.19, 0.41], [0.39, 0.23, 0.11, 0.31]];
/// An arrow, and where it is notched.
pub(super) const ASH: Finish = [0.53, 0.34, 0.17, 0.28];
pub(super) const NOCK: Finish = [0.22, 0.14, 0.10, 0.16];
/// A torch, and where it has been in the fire.
pub(super) const BRAND: [Finish; 2] = [[0.26, 0.17, 0.10, 0.18], [0.21, 0.15, 0.11, 0.13]];
pub(super) const HORN: Finish = [0.63, 0.49, 0.34, 0.46];

/// Wraps of leather: on most hafts, on the greatsword, on the maul, on a bow, on a crossbow and behind the head of an arrow.
pub(super) const HIDE: [Finish; 3] = [[0.24, 0.14, 0.09, 0.18], [0.33, 0.20, 0.11, 0.24], [0.28, 0.17, 0.10, 0.19]];
pub(super) const BAND: [Finish; 2] = [[0.21, 0.13, 0.08, 0.12], [0.30, 0.19, 0.12, 0.24]];
pub(super) const RIBS: [Finish; 3] = [[0.24, 0.14, 0.08, 0.11], [0.28, 0.17, 0.10, 0.11], [0.20, 0.12, 0.07, 0.12]];
pub(super) const BOW_GRIP: Finish = [0.26, 0.16, 0.10, 0.25];
pub(super) const TILLER_GRIP: Finish = [0.16, 0.115, 0.09, 0.24];
pub(super) const WHIPPING: Finish = [0.32, 0.25, 0.17, 0.20];

/// The string of a crossbow, and that of a bow with what is wound about its ends.
pub(super) const CORD: Finish = [0.58, 0.47, 0.33, 0.22];
pub(super) const STRING: [Finish; 2] = [[0.70, 0.66, 0.55, 0.17], [0.47, 0.40, 0.33, 0.15]];
/// The red rag under the head of a spear.
pub(super) const TASSEL: [Finish; 3] = [[0.52, 0.16, 0.10, 0.16], [0.41, 0.12, 0.08, 0.14], [0.43, 0.13, 0.08, 0.15]];
pub(super) const VANES: [Finish; 2] = [[0.53, 0.25, 0.16, 0.14], [0.66, 0.57, 0.42, 0.14]];
pub(super) const TOW: [Finish; 3] = [[0.45, 0.22, 0.14, 0.15], [0.35, 0.16, 0.11, 0.12], [0.55, 0.27, 0.17, 0.14]];

pub(super) const WATER: Finish = [0.25, 0.55, 0.74, 0.88];
pub(super) const BILE: Finish = [0.42, 0.55, 0.21, 0.82];
pub(super) const BALM: Finish = [0.21, 0.62, 0.52, 0.88];

/// What a face is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Of {
    Is(Stuff),
    /// Cloth in the bank, but a skin and not threads.
    Leather,
}
use Of::{Is, Leather};
impl Of {
    pub(super) fn stuff(self) -> Stuff { match self { Is(s) => s, Leather => Stuff::Cloth } }
    pub(super) fn lies(self) -> Lies { match self { Is(s) => s.lies(), Leather => Lies::Creased } }
}

const ALL: [(Of, &[&[Finish]]); 9] = [
    (Is(Stuff::Iron), &[&[STEEL, EDGE, FULLER, IRON, BLOCK, STRIKES, BORE], &BLADE, &HILT]),
    (Is(Stuff::Gold), &[&[BRASS, KNOB, BRACE]]),
    (Is(Stuff::Wood), &[&[OAK, CORE, WALNUT, STOCK, ASH, NOCK], &STAVE, &BRAND]),
    (Is(Stuff::Bone), &[&[HORN]]),
    (Leather, &[&[BOW_GRIP, TILLER_GRIP, WHIPPING], &HIDE, &BAND, &RIBS]),
    (Is(Stuff::Cloth), &[&[CORD], &STRING, &TASSEL, &VANES, &TOW]),
    (Is(Stuff::Water), &[&[WATER]]),
    (Is(Stuff::Bile), &[&[BILE]]),
    (Is(Stuff::Balm), &[&[BALM]]),
];

/// What a finish is of, a lighter or a darker plank of it too. None: it is of whatever was put there, as the load of a gun is.
pub(super) fn of(own: Finish) -> Option<Of> {
    ALL.iter().find(|(_, all)| all.iter().any(|all| all.iter().any(|f| alike(own, *f)))).map(|e| e.0)
}
fn alike(a: Finish, b: Finish) -> bool {
    let [x, y] = [a, b].map(|f| f[0] + f[1] + f[2]);
    a[3] == b[3] && (0..3).all(|c| (a[c] * y - b[c] * x).abs() < 0.0005 * x * y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_finish_is_of_two_stuffs() {
        for (is, all) in ALL { for f in all.iter().flat_map(|all| all.iter()) { assert_eq!(of(*f), Some(is), "{f:?}"); } }
    }
}
