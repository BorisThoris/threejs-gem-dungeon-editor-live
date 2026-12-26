//! The next floor, made ready before anybody is on it. Drawing one takes several frames, and so does what can be worked out of it
//! once and for all: how its walls are laid, which of them may be opened, and what has come off them. All of that is done beside
//! the game or between its steps, a breath at a time.
//!
//! How somebody gets there changes the floor before it opens: the foot of a stair is let out of a wall, a landing is dug. So it is
//! worked out for the way they are likely to come, and says on which floor that was, to the last bit. On any other it is worked
//! out anew. Whether a floor was ready changes nothing.

use gem_matter::same::Alike;
use gem_matter::same::Same;
use crate::bond::Plot;
use crate::crumbs::{Crumbs, Off};
use crate::map::{Floor, Options, Thing, ThingKind};
use crate::pack::{Out, Pack};
use crate::places::PlaceId;
use crate::sim::Drawing;
use crate::state::{Phase, World};
use crate::tuning::FLOORS;
use crate::ways::{DEEP, Ways};
use gem_matter::slow::{self, breath};
use std::cell::Cell;

/// Which floor comes next, and how somebody gets there: down the stair there is a landing at the foot of it, after a fall there is none.
#[derive(Clone, Copy, PartialEq)]
pub struct Next { pub seed: u32, pub depth: u32, pub cycle: u32, pub ways: Ways, pub stair: bool }
impl Next {
    /// Whether it is the same floor, however one comes there.
    pub(crate) fn is(&self, o: &Next) -> bool { (self.seed, self.depth, self.cycle) == (o.seed, o.depth, o.cycle) }
}

/// A floor as it was drawn, and what was found out about it as it will be opened.
pub struct Ahead { pub floor: Floor, pub known: Known }
/// What only the floor decides.
pub struct Known { of: Vec<u8>, may: crate::masonry::Openings, plots: Vec<Plot>, crumbs: Crumbs, off: Off }

fn told(f: &Floor) -> Vec<u8> { let mut o = Out::default(); Pack::put(f, &mut o); o.0 }

/// The floor and all that, for whoever has to stop part-way.
pub async fn draws(n: Next) -> Ahead {
    let floor = crate::delve::draw(n.seed, n.depth, Options::default()).await;
    breath().await;
    readies(floor, n).await
}
/// The same of a floor that is drawn: somebody will come there another way than it seemed.
pub(crate) async fn readies(floor: Floor, n: Next) -> Ahead {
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
    f.lay_stair_lining();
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
        self.lay_stair_lining();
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

/// How near one of the ways out of the yard somebody is who may be about to take it, in tiles: some seconds' walk.
const NEARS: f32 = 14.;
/// And how near floor that is giving way.
const STANDS: f32 = 2.;

impl World {
    /// The floor under this one. Out of the yard one goes through the gate.
    pub(crate) fn next_down(&self, stair: bool) -> Next {
        if self.depth == 0 { self.next_under(0) } else { Next { seed: self.seed, depth: self.depth + 1, cycle: self.cycle, ways: self.ways, stair } }
    }
    /// What is under the yard, by one of the ways out of it.
    fn next_under(&self, by: usize) -> Next {
        let by = by.smaller(DEEP.len() - 1);
        // Another run begins with its first cycle.
        let cycle = if self.ways.dives > 0 && !self.ways.stays { 0 } else { self.cycle };
        Next { seed: self.seed_under(), depth: DEEP[by], cycle, ways: Ways { by: by as u8, ..self.ways }, stair: false }
    }
    /// The first floor of the dungeon after this one.
    fn next_cycle(&self) -> Next { let (seed, cycle) = self.goes_again(); Next { seed, depth: 1, cycle, ways: self.ways, stair: false } }
    /// A floor that is already awake, or was put away on leaving, must keep its changes.
    pub(crate) fn existing_floor(&self, n: Next) -> Option<&Floor> {
        let id = PlaceId::of(n.depth, n.cycle);
        if n.seed != self.seed { return None; }
        self.links().awake.iter().map(|l| &l.floor).find(|f| f.place == id)
            .or_else(|| if self.ways.stays { self.asleep.floor(id) } else { None })
    }
    /// Where somebody is about to go, if they are near enough to a way down to tell.
    pub(crate) fn next_way(&self) -> Option<Next> {
        if matches!(self.phase, Phase::Crossroads | Phase::Won) { return Some(self.next_cycle()); }
        let (x, y, leaves) = (self.player.x, self.player.y, self.player.room == self.floor.exit_room as i32);
        let far = |t: &Thing| (t.x - x).hypotenuse(t.y - y);
        let next = match self.depth {
            0 => self.floor.things.iter().filter(|t| t.kind == ThingKind::Stairs && !t.gone && far(t) < NEARS).min_by(|a, b| far(a).against(&far(b))).map(|t| t.n as usize).or(leaves.then_some(0)).map(|by| self.next_under(by)),
            // There the stair ends at the crossroads.
            FLOORS => leaves.then(|| self.next_cycle()),
            1..FLOORS => {
                let falls = self.floor.things.iter().any(|t| t.kind == ThingKind::Slab && !t.gone && (t.state > 0 || crate::ground::dug(t)) && far(t) < STANDS);
                (falls || leaves).then(|| self.next_down(!falls))
            }
            _ => None,
        }?;
        self.existing_floor(next).is_none().then_some(next)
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
    pub fn lab_descends(&mut self) { self.descend(None); }
    /// For a test: down there at once.
    pub fn lab_goes(&mut self, depth: u32) { self.enter(depth); }
}

/// The crack starts the work. Once the slab gives, it must wake exactly that floor.
/// Later checks must inspect the live place, not produce another pristine copy.
#[cfg(test)]
#[test]
fn a_cracking_slab_prepares_the_linked_room_only_once() {
    let mut warm = World::lab_breaks(0);
    let i = warm.floor.things.iter().position(|t| t.kind == ThingKind::Slab && !t.gone).unwrap();
    let (x, y) = (warm.floor.things[i].x, warm.floor.things[i].y);
    (warm.player.x, warm.player.y) = (x, y);
    warm.ground_dug(i, 0.95);
    let next = warm.next_way().expect("the cracked slab");
    assert!(!next.stair && next.depth == 2);
    let mut cold = warm.clone();
    warm.finish_ahead();
    cold.ground_dug(i, 1.);
    let before = fitted();
    warm.ground_dug(i, 1.);
    assert_eq!(fitted(), before + 1);
    assert!(warm.save_differs(&cold).is_none(), "{:?}", warm.save_differs(&cold));
    assert!(warm.next_way().is_none() && warm.sim.below.0.is_none());
    let place = PlaceId::of(next.depth, next.cycle);
    warm.place_within(place, |w| w.floor.opened.push(0)).expect("the room is awake");
    assert_eq!(warm.below().unwrap().opened.last(), Some(&0));
    assert!(warm.sim.below.0.is_none());
}
