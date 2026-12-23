//! How a floor comes to be: a mission (what it is for), a layout (where it is), dressing (what is in it), relief
//! (how high and how low), and a judge.
//!
//! `floor` draws several candidates from one seed and keeps the best that breaks no promise in `Floor::audit`. Everything here is integer or plain IEEE arithmetic on seeded rolls, so a seed is the same dungeon on
//! every machine.

mod dress;
pub mod halls;
pub mod house;
mod layout;
mod mingle;
mod mission;
pub mod prefabs;
mod relief;
mod score;
pub mod shapes;

use crate::map::{Floor, Options};
use crate::rng::Rng;
pub use dress::lit;
pub use mingle::{beyond, palette};
pub use mission::grid;
pub(crate) use relief::clad;
pub use score::{Metrics, measure, rate};

/// Floors to choose between.
const CANDIDATES: usize = 3;

pub fn floor(seed: u32, depth: u32, opts: Options) -> Floor {
    let mut n = 0;
    loop {
        let mut made = vec![];
        for _ in 0..CANDIDATES + 3 {
            if made.len() == CANDIDATES { break; }
            if let Some(f) = attempt(seed, depth, opts, n) { let m = measure(&f); if !score::dull(&f, &m) { made.push((rate(&f, &m), f)); } }
            n += 1;
        }
        made.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Nearly always the first. An unlucky seed draws again; it never settles for a floor that breaks a promise.
        if let Some((_, f)) = made.into_iter().find(|(_, f)| f.audit().is_ok()) { return f; }
    }
}

/// One candidate, or nothing if the pieces would not fit. Public so that tests can see how often they do.
pub fn attempt(seed: u32, depth: u32, opts: Options, n: u32) -> Option<Floor> {
    let mut rng = Rng::named(seed, &format!("floor{depth}:{n}"));
    let ground = crate::nature::Ground::of(seed, depth);
    let m = (0..200).find_map(|_| mission::Mission::draft(depth, opts, &ground, &mut rng))?;
    let mut p = layout::build(seed, depth, m, &ground, &mut rng)?;
    dress::furnish(&mut p, opts, rng)?;
    relief::sculpt(&mut p, &mut Rng::named(seed, &format!("relief{depth}:{n}")));
    Some(p.f)
}
