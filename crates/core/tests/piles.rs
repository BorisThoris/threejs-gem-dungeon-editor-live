//! Several stuffs heaped in one cell: who lies on whom, and that none of any is lost.

use gem_core::piles::high;
use gem_core::*;
use gem_matter::Stuff::{self, *};

fn bare() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
/// To the last unit, whatever has slid over what.
fn adds_up(w: &World) { for s in [Sand, Gravel, Earth, Clay] { assert_eq!(w.pools.over(s), 0., "{s:?}"); } }
/// From the ground up.
fn layers(w: &World, x: f32, y: f32) -> Vec<Stuff> {
    let c = w.pools.cells.iter().min_by(|a, b| { let far = |c: &wet::Cell| { let p = w.pools.spot(c.at); (p.0 - x).hypot(p.1 - y) }; far(a).total_cmp(&far(b)) }).unwrap();
    w.pools.beneath(c.at).iter().map(|l| l.stuff).chain([c.stuff]).collect()
}

#[test]
fn what_is_poured_on_a_heap_lies_on_it_and_not_round_it() {
    let mut w = bare();
    for s in [Earth, Sand, Gravel] { for _ in 0..4 { w.lab_pour(s, 9.5, 6.5); wait(&mut w, 0.5); } wait(&mut w, 5.); }
    adds_up(&w);
    println!("{:?} in the middle, {:.2} high", layers(&w, 9.5, 6.5), w.heaped(9.5, 6.5));
    let mid = layers(&w, 9.5, 6.5);
    assert_eq!((mid.first(), mid.last()), (Some(&Earth), Some(&Gravel)));
    let top = w.pools.cells.iter().map(high).fold(0., f32::max);
    assert!((top - w.heaped(9.5, 6.5)).abs() < 0.2, "the middle is the top of it: {top}");
    // One heap, and as high as twelve pours of one stuff would be.
    let mut one = bare();
    for _ in 0..12 { one.lab_pour(Sand, 9.5, 6.5); wait(&mut one, 0.5); }
    wait(&mut one, 5.);
    let of_one = one.pools.cells.iter().map(high).fold(0., f32::max);
    assert!(top > of_one * 0.85 && top < of_one * 1.5, "{top}, and of sand alone {of_one}");
}

#[test]
fn many_stuffs_by_turns_are_all_still_there() {
    let mut w = bare();
    for k in 0..120 { w.lab_pour([Sand, Earth, Gravel, Clay][k % 4], 8.5 + (k % 3) as f32, 6.5); wait(&mut w, 0.1); }
    wait(&mut w, 10.);
    adds_up(&w);
    let deepest = w.pools.cells.iter().map(|c| w.pools.beneath(c.at).len()).max().unwrap();
    println!("{} cells, up to {deepest} under one, {} awake", w.pools.cells.len(), w.pools.awake());
    assert!(deepest > 1 && deepest <= tuning::heaps::LAYERS + 4, "{deepest}");
    // Kept to the last bit, with all that lies beneath.
    let again = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!(w.save_differs(&again), None);
    again.audit().unwrap();
}

#[test]
fn wet_sand_under_clay_keeps_its_water_until_it_is_bare_again() {
    let mut w = bare();
    for _ in 0..6 { w.lab_pour(Sand, 9.5, 6.5); wait(&mut w, 0.3); }
    w.lab_pour(Water, 9.5, 6.5);
    wait(&mut w, 1.);
    for _ in 0..10 { w.lab_pour(Clay, 9.5, 6.5); }
    let under = |w: &World| w.pools.cells.iter().flat_map(|c| w.pools.beneath(c.at)).filter(|l| l.stuff == Sand).map(|l| l.wet).sum::<f32>();
    let had = under(&w);
    assert!(had > 0., "some of it was wet");
    wait(&mut w, 30.);
    println!("{had} of water under the clay, {} after half a minute", under(&w));
    assert!(under(&w) >= had * 0.9);
    adds_up(&w);
    assert!(w.pools.over(Water).abs() < 0.01, "{}", w.pools.over(Water));
}
