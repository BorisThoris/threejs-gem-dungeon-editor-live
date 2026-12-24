//! What gets at a wall while somebody is there opens the joints its years left, by the same laws, and nothing else does.

use gem_core::data::Delver;
use gem_core::map::Biome;
use gem_core::pieces::{Id, Stands};
use gem_core::{Input, World};
use gem_matter::Stuff;
use std::collections::BTreeMap;

fn wait(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as usize { w.player.lives = 9; w.step(&Input::default()); } }
/// The wall of the lab with somebody well away from it.
fn wall(of: Biome) -> World { let mut w = World::lab_walls(5, of, 2); w.fires.clear(); (w.player.x, w.player.y) = (3.5, 4.5); w }
fn stands(w: &World) -> Stands { w.floor.stands_in([6.5, 6.5, -0.5], [9.5, 12.5, 3.5], false) }
/// How far open every joint is, by the two that meet there and how far along the wall and how high that is.
fn open(w: &World) -> BTreeMap<(Id, Id, [i32; 3]), f32> {
    let s = stands(w);
    w.floor.aged(&s).into_iter().zip(&s.joints).filter_map(|(a, j)| Some(((j.of, j.to?, [0, 1, 2].map(|k| ((j.from[k] + j.upto[k]) * 50.) as i32)), a?.open))).collect()
}
/// What has opened since, along the wall and up it and by how much.
fn opened(w: &World, was: &BTreeMap<(Id, Id, [i32; 3]), f32>) -> Vec<(f32, f32, f32)> {
    open(w).iter().filter_map(|(k, v)| { let by = v - was[k]; (by.abs() > 1e-3).then_some((k.2[1] as f32 / 100., k.2[2] as f32 / 100., by)) }).collect()
}
fn kept(w: &World) -> usize { w.floor.walls.of.len() }

/// Clay goes into the water that stands before it, at its foot and nowhere else; lime does not in a day.
#[test]
fn water_before_a_wall_takes_the_clay_out_of_its_joints() {
    for (of, goes) in [(Biome::Moss, true), (Biome::Stone, false), (Biome::Cistern, false)] {
        let mut w = wall(of);
        let was = open(&w);
        for _ in 0..12 { w.lab_pour(Stuff::Water, 6.6, 9.5); wait(&mut w, 10.); }
        let now = opened(&w, &was);
        let (far, high, most) = now.iter().fold((0f32, 0f32, 0f32), |m, j| (m.0.max((j.0 - 9.5).abs()), m.1.max(j.1), m.2.max(j.2)));
        let clay = w.pools.all_of(Stuff::Clay);
        println!("{of:?}: {} joints opened, up to {most:.2}, {far:.1} along and {high:.1} up; {clay:.3} of clay lies there, {} tiles kept", now.len(), kept(&w));
        assert_eq!(!now.is_empty(), goes, "{of:?}");
        assert!(now.iter().all(|j| j.2 > 0.));
        if goes { assert!(most > 0.05 && most < 0.6 && far < 2.6 && high < 1.2); } else { assert_eq!(kept(&w), 0); }
    }
}

/// A wet wall that freezes is opened by it, in whatever it is laid; a dry one is not, however cold it is.
#[test]
fn frost_opens_a_wall_that_was_wet() {
    let frosts = |wet: bool, n: usize| {
        let mut w = wall(Biome::Stone);
        let was = open(&w);
        for _ in 0..n {
            if wet { w.lab_pour(Stuff::Water, 6.6, 9.5); wait(&mut w, 2.); }
            w.lab_pour(Stuff::Ice, 6.4, 9.5);
            wait(&mut w, 8.);
            w.pools.cells.clear();
            w.pools = gem_core::wet::Pools::dry(&w.floor, w.pools.rev);
            wait(&mut w, 50.);
        }
        let now = opened(&w, &was);
        (now.len(), now.iter().map(|j| j.2).fold(0f32, f32::max), kept(&w))
    };
    let (dry, once, twice) = (frosts(false, 1), frosts(true, 1), frosts(true, 2));
    println!("dry {dry:?}, wet {once:?}, twice {twice:?}");
    assert_eq!((dry.0, dry.2), (0, 0));
    assert!(once.0 > 2 && once.1 > 0.05 && once.1 < 0.3 && twice.1 > once.1 * 1.5);
}

/// A root that has dried and drinks again swells, and the joint it lies over gives way.
#[test]
fn a_root_that_swells_widens_the_joint_it_lies_over() {
    let mut w = World::lab_roots(5);
    wait(&mut w, 1.);
    assert_eq!(kept(&w), 0, "at rest it does nothing");
    // The lab's own walls may not be opened: so it is asked of a place that has some.
    let (mut found, mut wide) = (0, 0);
    for seed in 0..40u32 {
        let mut w = World::new(seed, Delver::ALL[0]);
        w.mobs.clear();
        let on: Vec<(f32, f32)> = w.roots.runs.iter().filter(|r| r.up.is_none() && r.way[0].at.2 < 0.2 && (0..3).any(|k| { let b = &r.way[k]; r.grips >> k & 1 == 1 && b.out.2.abs() < 0.5 && w.wall_gives((b.at.0 - b.out.0 * 0.12).floor() as i32, (b.at.1 - b.out.1 * 0.12).floor() as i32) }))
            .map(|r| (r.way[0].at.0 + r.way[0].out.0 * 0.2, r.way[0].at.1 + r.way[0].out.1 * 0.2)).take(6).collect();
        if on.is_empty() { continue; }
        found += on.len();
        for _ in 0..3 { for p in &on { w.lab_pour(Stuff::Water, p.0, p.1); } wait(&mut w, 8.); }
        wide += kept(&w);
        println!("seed {seed}: {} roots watered, {} tiles of wall kept", on.len(), kept(&w));
        if found > 12 { break; }
    }
    assert!(found > 0 && wide > 0, "{found} {wide}");
}

/// Where nobody does anything no wall is any other after some minutes, and nothing of one is written down.
#[test]
fn a_floor_left_alone_keeps_its_walls() {
    for seed in [3, 7, 11] {
        let mut w = World::new(seed, Delver::ALL[0]);
        w.mobs.clear();
        wait(&mut w, 120.);
        println!("seed {seed}: {} kept, {} cells with traces", kept(&w), w.traces.cells.len());
        assert_eq!(kept(&w), 0, "{seed}");
    }
}
