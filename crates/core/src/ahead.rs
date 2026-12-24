//! The next floor, made ready before anybody is on it. Drawing one takes several frames, and so does what can be worked out of it
//! once and for all: how its walls are laid, which of them may be opened, and what has come off them. All of that is done beside
//! the game or between its steps, a breath at a time.
//!
//! Whoever arrives may still change the floor before it opens: a back way in, a landing that is laid. So it says on which floor
//! that was worked out, to the last bit, and on any other it is worked out anew. Whether a floor was ready changes nothing.

use crate::bond::Plot;
use crate::crumbs::Crumbs;
use crate::map::{Floor, Options};
use crate::pack::{Out, Pack};
use crate::places::PlaceId;
use crate::sim::Drawing;
use gem_matter::slow::{self, breath};

/// A floor as it was drawn, and what was found out about it as it will be opened.
pub struct Ahead { pub floor: Floor, pub known: Known }
/// What only the floor decides.
pub struct Known { of: Vec<u8>, may: Vec<Option<f32>>, plots: Vec<Plot>, crumbs: Crumbs }

fn told(f: &Floor) -> Vec<u8> { let mut o = Out::default(); Pack::put(f, &mut o); o.0 }

/// The floor and all that, for whoever has to stop part-way.
pub async fn draws(seed: u32, depth: u32, opts: Options, cycle: u32) -> Ahead {
    let floor = crate::delve::draw(seed, depth, opts).await;
    breath().await;
    let mut f = floor.clone();
    f.place = PlaceId::of(depth, cycle);
    crate::support::rig(&mut f);
    breath().await;
    let known = finds(&mut f, true).await;
    Ahead { floor, known }
}
/// `says`: it is for later, and has to say of which floor it is.
async fn finds(f: &mut Floor, says: bool) -> Known {
    let of = if says { told(f) } else { vec![] };
    let may = crate::masonry::may_open(f);
    breath().await;
    f.walls.plots = crate::bond::plots(f);
    let crumbs = Crumbs::lay(f).await;
    Known { of, may, plots: std::mem::take(&mut f.walls.plots), crumbs }
}

impl Floor {
    /// All that is known of a floor before anybody has set foot on it goes into it, but for its crumbs: those lie down later.
    pub(crate) fn finds_out(&mut self, ahead: Option<Known>) -> Crumbs {
        let k = ahead.filter(|k| k.of == told(self)).unwrap_or_else(|| slow::now(finds(self, false)));
        (self.walls.may, self.walls.plots) = (k.may, k.plots);
        k.crumbs
    }
}

impl crate::state::World {
    /// For a test: the next floor is made ready so many breaths far, or not at all.
    pub fn lab_ahead(&mut self, breaths: Option<usize>) {
        let of = (self.seed, self.depth + 1, Options::default());
        self.sim.below.0 = breaths.map(|n| {
            let mut work = slow::Slow::new(draws(of.0, of.1, of.2, self.cycle));
            for _ in 0..n { if let Some(a) = work.step() { return (of, Drawing::Done(a.into())); } }
            (of, Drawing::Between(work.into()))
        });
    }
    /// For a test: down there at once.
    pub fn lab_goes(&mut self, depth: u32) { self.enter(depth); }
}
