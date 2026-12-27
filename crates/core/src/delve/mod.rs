//! How a floor comes to be: a mission (what it is for), a layout (where it is), dressing (what is in it), relief
//! (how high and how low), and a judge.
//!
//! `floor` draws several candidates from one seed and keeps the best that breaks no promise in `Floor::audit`. Everything here is integer or plain IEEE arithmetic on seeded rolls, so a seed is the same dungeon on
//! every machine.

mod breach;
pub mod caves;
mod dress;
pub mod halls;
pub mod house;
mod layout;
mod mingle;
mod mission;
mod relief;
mod brook;
mod score;
pub mod shapes;
pub mod trades;
pub mod needs;
pub mod works;

use gem_matter::same::Same;
use crate::map::{Floor, Options};
use crate::rng::Rng;
use gem_matter::slow::{self, breath};
pub use dress::{goal, lit};
pub use mingle::{beyond, palette};
pub use mission::{Route, grid, said};
pub(crate) use relief::clad;
pub use score::{Metrics, measure, rate};

/// Floors to choose between.
const CANDIDATES: usize = 3;

pub fn floor(seed: u32, depth: u32, opts: Options) -> Floor { slow::now(draw(seed, depth, opts)) }
/// The same floor, for whoever has to stop part-way.
pub async fn draw(seed: u32, depth: u32, opts: Options) -> Floor {
    if depth == crate::tuning::FLOORS + 1 { return Floor::crown_chamber(seed); }
    let mut n = 0;
    loop {
        let mut made = vec![];
        for _ in 0..CANDIDATES + 3 {
            if made.len() == CANDIDATES { break; }
            if let Some(f) = one(seed, depth, opts, n).await { breath().await; let m = measure(&f); if !score::dull(&f, &m) { made.push((rate(&f, &m), f)); } }
            n += 1;
        }
        breath().await;
        made.sort_by(|a, b| b.0.against(&a.0));
        // Nearly always the first. An unlucky seed draws again; it never settles for a floor that breaks a promise.
        if let Some((_, f)) = made.into_iter().map(|(n, mut f)| { goal::light(&mut f); (n, f) }).find(|(_, f)| f.audit().is_ok() && crate::smoke::keeps_to_itself(f)) { return f; }
    }
}

/// One candidate, or nothing if the pieces would not fit. Public so that tests can see how often they do.
pub fn attempt(seed: u32, depth: u32, opts: Options, n: u32) -> Option<Floor> { slow::now(one(seed, depth, opts, n)) }
async fn one(seed: u32, depth: u32, opts: Options, n: u32) -> Option<Floor> {
    let mut rng = Rng::named(seed, &format!("floor{depth}:{n}"));
    breath().await;
    let ground = crate::nature::Ground::of(seed, depth);
    breath().await;
    let said = mission::said(seed, depth, n);
    let m = (0..200).find_map(|_| mission::Mission::draft(depth, opts, &ground, said, &mut rng))?;
    breath().await;
    let mut p = layout::build(seed, depth, m, &ground, &mut rng)?;
    breach::dig(&mut p, &mut Rng::named(seed, &format!("breach{depth}:{n}")));
    breath().await;
    dress::furnish(&mut p, opts, rng)?;
    breath().await;
    relief::sculpt(&mut p, &mut Rng::named(seed, &format!("relief{depth}:{n}")));
    brook::rises(&mut p.f, &mut Rng::named(seed, &format!("brook{depth}:{n}")));
    Some(p.f)
}
