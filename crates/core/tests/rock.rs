//! The rock of caves: that it is one mass whichever way it is cut, that each floor lies in other beds of the hill, and what lives on it.

use gem_core::layers::Bed;
use gem_core::map::*;
use gem_core::rock::*;
use gem_core::sod::LUMPS;
use gem_core::*;
use gem_matter::Stuff;
use std::collections::BTreeSet;

fn wild(f: &Floor) -> Vec<(i32, i32)> { (0..f.tiles.len() as i32).map(|i| (i % f.w, i / f.w)).filter(|p| f.wild(p.0, p.1)).collect() }
fn beds(f: &Floor) -> BTreeSet<String> { wild(f).iter().step_by(9).flat_map(|p| f.rock_face(p.0, p.1, GROUND, 0, LUMPS)).map(|c| format!("{:?}", c.of)).collect() }

#[test]
fn a_bed_goes_on_round_a_corner_and_into_the_rock() {
    let f = Floor::cavern(3);
    let (mut same, mut all) = (0, 0);
    for (x, y) in wild(&f).into_iter().step_by(5) {
        // The last lumps of a face that looks north lie beside the first of the one that looks east, from the same height up.
        let (a, b) = (f.rock_face(x, y, 1, 0, 32), f.rock_face(x, y, 2, 0, 32));
        for j in 0..32 { all += 1; same += (a[(j * LUMPS + LUMPS - 1) as usize].of == b[(j * LUMPS) as usize].of) as i32; }
        // However much of it is asked for at once, a lump is what it is.
        assert!(f.rock_face(x, y, 1, 8, 8)[..] == a[8 * LUMPS as usize..16 * LUMPS as usize], "at {x} {y}");
    }
    println!("{same} of {all} go on round the corner");
    assert!(same * 100 > all * 85);
}

#[test]
fn each_floor_lies_in_other_beds() {
    let mut f = Floor::cavern(3);
    let of: Vec<BTreeSet<String>> = (1..=3).map(|d| { f.depth = d; beds(&f) }).collect();
    println!("{of:?}");
    assert!(of[0] != of[1] && of[1] != of[2] && of[0].contains(&format!("{:?}", Bed::Chalk)));
}

#[test]
fn a_damp_cave_is_overgrown_and_a_dry_one_is_not() {
    let grown = |wet: bool| gem_asked::seeds(12).map(|k| Floor::generate(20 + k, k % 3 + 1, Options::default())).filter_map(|f| {
        let w = World::lab_on(f);
        let at: Vec<(i32, i32)> = wild(&w.floor).into_iter().filter(|p| (w.floor.nature.at(p.0 as f32 + 0.5, p.1 as f32 + 0.5, nature::Bent::Wet) > 0.6) == wet).collect();
        let n = w.growth.cells.iter().filter(|c| c.stuff == Stuff::Creeper && { let (x, y) = w.growth.spot(c.at); at.contains(&(x as i32, y as i32)) }).count();
        (!at.is_empty()).then_some((n, at.len()))
    }).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let (wet, dry) = (grown(true), grown(false));
    println!("cells of creeper and tiles: damp {wet:?}, dry {dry:?}");
    assert!(wet.0 > 0 && wet.0 * dry.1 > 2 * dry.0 * wet.1);
}
