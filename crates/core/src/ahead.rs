//! The next floor, made ready before anybody is on it. Drawing one takes several frames, and so does what can be worked out of it
//! once and for all: how its walls are laid, which of them may be opened, and what has come off them. All of that is done beside
//! the game or between its steps, a breath at a time.
//!
//! How somebody gets there changes the floor before it opens: the foot of a stair is let out of a wall, a landing is dug. So it is
//! worked out for the way they are likely to come, and says on which floor that was, to the last bit. On any other it is worked
//! out anew. Whether a floor was ready changes nothing.

use crate::bond::Plot;
use crate::crumbs::{Crumbs, Off};
use crate::map::{Floor, Options};
use crate::pack::{Out, Pack};
use crate::places::PlaceId;
use crate::sim::Drawing;
use crate::state::World;
use crate::ways::Ways;
use gem_matter::slow::{self, breath};
use std::cell::Cell;

/// Which floor comes next, and how somebody gets there: down the stair there is a landing at the foot of it, after a fall there is none.
#[derive(Clone, Copy, PartialEq)]
pub struct Next { pub seed: u32, pub depth: u32, pub cycle: u32, pub ways: Ways, pub stair: bool }

/// A floor as it was drawn, and what was found out about it as it will be opened.
pub struct Ahead { pub floor: Floor, pub known: Known }
/// What only the floor decides.
pub struct Known { of: Vec<u8>, may: Vec<Option<f32>>, plots: Vec<Plot>, crumbs: Crumbs, off: Off }

fn told(f: &Floor) -> Vec<u8> { let mut o = Out::default(); Pack::put(f, &mut o); o.0 }

/// The floor and all that, for whoever has to stop part-way.
pub async fn draws(n: Next) -> Ahead {
    let floor = crate::delve::draw(n.seed, n.depth, Options::default()).await;
    breath().await;
    // The same as `World::opens` does to it, in the same order.
    let mut f = floor.clone();
    n.ways.comes_out(n.depth, &mut f);
    f.place = PlaceId::of(n.depth, n.cycle);
    if n.stair { f.lay_landing(); }
    breath().await;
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
    let mut off = Off::default();
    let crumbs = if f.swept() { Crumbs::default() } else { Crumbs::lay(f, &mut off).await };
    Known { of, may, plots: std::mem::take(&mut f.walls.plots), crumbs, off }
}

impl Floor {
    /// All that is known of a floor before anybody has set foot on it goes into it, but for its crumbs and what they came off:
    /// those lie down later.
    pub(crate) fn finds_out(&mut self, ahead: Option<Known>) -> (Crumbs, Off) {
        let k = ahead.filter(|k| k.of == told(self));
        if k.is_some() { FITTED.set(FITTED.get() + 1); }
        let k = k.unwrap_or_else(|| slow::now(finds(self, false)));
        (self.walls.may, self.walls.plots) = (k.may, k.plots);
        (k.crumbs, k.off)
    }
}

thread_local! { static FITTED: Cell<u32> = const { Cell::new(0) }; }
/// For a test: how many floors have opened on this thread as they had been made ready.
pub fn fitted() -> u32 { FITTED.get() }

impl World {
    /// The floor under this one. Out of the yard one goes through the gate.
    pub(crate) fn next_down(&self, stair: bool) -> Next {
        let above = self.depth == 0;
        Next { seed: if above { self.seed_under() } else { self.seed }, depth: self.depth + 1, cycle: self.cycle, ways: if above { Ways { by: 0, ..self.ways } } else { self.ways }, stair: stair && !above }
    }
    /// For a test: the next floor is made ready so many breaths far, or not at all.
    pub fn lab_ahead(&mut self, breaths: Option<usize>, stair: bool) {
        let of = self.next_down(stair);
        self.sim.below.0 = breaths.map(|n| {
            let mut work = slow::Slow::new(draws(of));
            for _ in 0..n { if let Some(a) = work.step() { return (of, Drawing::Done(a.into())); } }
            (of, Drawing::Between(work.into()))
        });
    }
    /// For a test: down the stair, from wherever one is.
    pub fn lab_descends(&mut self) { self.descend(); }
    /// For a test: down there at once.
    pub fn lab_goes(&mut self, depth: u32) { self.enter(depth); }
}
