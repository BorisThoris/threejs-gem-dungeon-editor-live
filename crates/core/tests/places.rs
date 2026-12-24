//! Every place of the world has a name of its own, and whoever has drawn one knows by it whether it is still that one.

use gem_core::bot::Bot;
use gem_core::map::{Floor, Options};
use gem_core::places::PlaceId;
use gem_core::tuning::FLOORS;
use gem_core::{Delver, World};

fn at(seed: u32, depth: u32, cycle: u32) -> World {
    let line = World::new(seed, Delver::ALL[0]).checkpoint().replace(" depth=1 ", &format!(" depth={depth} ")).replace(" cycle=0 ", &format!(" cycle={cycle} "));
    World::resume(&line).expect("a floor's start")
}

#[test]
fn no_two_places_of_a_run_have_one_name() {
    let mut all = vec![World::above(5, Delver::ALL[0]).floor.place];
    for cycle in 0..4 { for depth in 1..=FLOORS + 1 { let w = at(5, depth, cycle); assert_eq!((w.depth, w.cycle), (depth, cycle)); all.push(w.floor.place); } }
    let many = all.len();
    all.sort();
    all.dedup();
    assert_eq!((all.len(), all[0]), (many, PlaceId(0)), "{all:?}");
}

#[test]
fn a_run_that_is_taken_up_again_is_in_the_same_place() {
    for (depth, cycle) in [(1, 0), (3, 1), (4, 2)] {
        let w = at(9, depth, cycle);
        let back = World::resume(&w.save_exact()).expect("it reads back");
        assert_eq!(w.save_differs(&back), None);
        assert_eq!(back.floor.which(), w.floor.which());
    }
}

/// The same seed twice is the same floor, and still the stains of the first must not lie on the second.
#[test]
fn the_same_floor_begun_again_is_not_the_one_that_was_drawn() {
    let first = Floor::generate(7, 2, Options::default());
    let mut next = Floor::generate(7, 2, Options::default());
    assert_eq!(first.which(), next.which());
    next.comes_after(&first);
    assert_ne!(first.which(), next.which());
    assert_eq!(next.seed, 7, "what hangs on its seed stays as it is");
    let mut last = Floor::generate(7, 2, Options::default());
    last.comes_after(&next);
    assert_ne!(last.which(), next.which());
    let other = Floor::generate(7, 3, Options::default());
    let mut after = Floor::generate(7, 2, Options::default());
    after.comes_after(&other);
    assert_eq!(after.which(), first.which(), "it is another place, and nothing is to be told apart");
}

/// Whatever is a place's is in the one list or the other, so taking it out of the world and putting it back is as if nobody had.
#[test]
fn a_place_that_is_lifted_and_laid_goes_on_as_it_was() {
    for (seed, yard) in [(3, false), (8, true)] {
        let begun = || if yard { World::above(seed, Delver::ALL[1]) } else { World::new(seed, Delver::ALL[1]) };
        let (mut a, mut b, mut bot) = (begun(), begun(), Bot::new(true));
        for n in 0..60 * 60 {
            let i = bot.play(&a);
            a.step(&i);
            b.step(&i);
            b.lab_lifts();
            assert_eq!(a.events.len(), b.events.len(), "seed {seed} step {n}");
            a.events.clear();
            b.events.clear();
            if n % 300 == 0 { assert_eq!(a.save_differs(&b), None, "seed {seed} step {n}"); }
        }
        assert_eq!(a.save_differs(&b), None);
    }
}
