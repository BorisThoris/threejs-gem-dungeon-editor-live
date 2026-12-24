//! What gets at a wall while somebody is there opens the joints its years left, by the same laws, and nothing else does.

use gem_core::data::{Delver, Weapon};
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

/// Clay goes into the water that stands before it, at its foot and nowhere else; lime does not in a day, and nor does clay that
/// moss has grown through.
#[test]
fn water_before_a_wall_takes_the_clay_out_of_its_joints() {
    for (of, goes) in [(Biome::Bone, true), (Biome::Moss, false), (Biome::Stone, false), (Biome::Cistern, false)] {
        let mut w = wall(of);
        let was = open(&w);
        for _ in 0..12 { for y in [9.2, 9.8] { w.lab_pour(Stuff::Water, 6.6, y); } wait(&mut w, 10.); }
        let now = opened(&w, &was);
        let (far, high, most) = now.iter().fold((0f32, 0f32, 0f32), |m, j| (m.0.max((j.0 - 9.5).abs()), m.1.max(j.1), m.2.max(j.2)));
        let clay = w.pools.all_of(Stuff::Clay);
        println!("{of:?}: {} joints opened, up to {most:.2}, {far:.1} along and {high:.1} up; {clay:.3} of clay lies there, {} tiles kept", now.len(), kept(&w));
        assert_eq!(!now.is_empty(), goes, "{of:?}");
        assert!(now.iter().all(|j| j.2 > 0.));
        // A grain of it is much more than comes out at once.
        if goes { for _ in 0..90 { for y in [9.2, 9.8] { w.lab_pour(Stuff::Water, 6.6, y); } wait(&mut w, 10.); } let clay = w.pools.all_of(Stuff::Clay); println!("a quarter of an hour later {clay:.3} of clay, {:.2} open", opened(&w, &was).iter().fold(0f32, |m, j| m.max(j.2))); assert!(clay > 0.); }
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
            if wet { for y in [9., 9.5, 10.] { w.lab_pour(Stuff::Water, 6.6, y); } wait(&mut w, 2.); }
            for y in [9.2, 9.8] { w.lab_pour(Stuff::Ice, 6.4, y); }
            wait(&mut w, 8.);
            // Until it has thawed; a dry wall is looked at before that wets it.
            for _ in 0..60 { if wet && !(w.pools.cells.is_empty() && w.traces.cells.is_empty()) { wait(&mut w, 5.); } }
        }
        let now = opened(&w, &was);
        (now.len(), now.iter().map(|j| j.2).fold(0f32, f32::max), kept(&w))
    };
    let (dry, once, twice) = (frosts(false, 1), frosts(true, 1), frosts(true, 2));
    println!("dry {dry:?}, wet {once:?}, twice {twice:?}");
    assert_eq!((dry.0, dry.2), (0, 0));
    assert!(once.0 > 2 && once.1 > 0.05 && once.1 < 0.3 && twice.1 > once.1 * 1.5);
}

/// What frost has opened holds its stones less: whoever strikes low there has one out with fewer blows. A way through the wall is
/// no less work for it, for what is in the way of that lies higher than the damp climbs.
#[test]
fn a_wall_that_froze_gives_sooner_at_its_foot() {
    let blows = |frosts: usize, pitch: f32| {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        w.fires.clear();
        (w.player.x, w.player.y) = (3.5, 4.5);
        let was = open(&w);
        for _ in 0..frosts {
            for y in [9., 9.5, 10.] { w.lab_pour(Stuff::Water, 6.6, y); }
            wait(&mut w, 2.);
            for y in [9.2, 9.8] { w.lab_pour(Stuff::Ice, 6.4, y); }
            wait(&mut w, 180.);
        }
        let now = opened(&w, &was);
        let (most, high) = now.iter().fold((0f32, 0f32), |m, j| (m.0.max(j.2), m.1.max(j.1)));
        // Of all stones, how high those lie that are out.
        let out = |w: &World| w.floor.walls.of.iter().flat_map(|t| t.blocks.iter().filter(|b| !b.there).map(|b| b.span())).collect::<Vec<_>>();
        w.player.weapon = Weapon::Sword;
        let mut n = 0;
        while out(&w).is_empty() && n < 60 {
            n += 1;
            (w.player.x, w.player.y) = (6.3, 9.5);
            let i = Input { aim: Some(0.), pitch, attack: true, ..Default::default() };
            w.step(&i);
            for _ in 0..((Weapon::Sword.info().recovery + 0.1) * 60.) as u32 { w.player.lives = 9; w.step(&Input { attack: false, ..i }); }
        }
        println!("frozen {frosts} times, struck at {pitch}: {} joints {most:.2} open and up to {high:.2} high; {n} blows, out {:?}", now.len(), out(&w));
        n
    };
    let at = |pitch: f32| [0, 1, 2, 4, 6].map(|n| blows(n, pitch));
    let (_high, _mid, foot) = (at(-0.35), at(-0.7), at(-1.));
    println!("the first stone at the foot: {foot:?}");
    assert!(foot[0] < 60 && foot[4] < foot[0] && foot.windows(2).all(|n| n[1] <= n[0]), "{foot:?}");
}

/// A root that drinks its fill swells, and the joint it lies over gives way. At rest it does nothing.
#[test]
fn a_root_that_swells_widens_the_joint_it_lies_over() {
    let mut w = wall(Biome::Moss);
    w.roots_lab();
    wait(&mut w, 1.);
    assert_eq!(kept(&w), 0);
    let was = open(&w);
    let on: Vec<(f32, f32)> = w.roots.runs.iter().map(|r| r.way[0]).filter(|b| b.at.2 < 0.2 && b.out.0 < -0.5 && (6.5..7.1).contains(&b.at.0) && b.at.1 > 7.).map(|b| (b.at.0 - 0.2, b.at.1)).collect();
    for _ in 0..4 { for p in &on { w.lab_pour(Stuff::Water, p.0, p.1); } wait(&mut w, 8.); }
    let now = opened(&w, &was);
    println!("{} roots watered at {on:?}, {now:?}", on.len());
    assert!(!on.is_empty() && !now.is_empty() && now.iter().all(|j| (0.004..0.4).contains(&j.2) && on.iter().any(|p| (p.1 - j.0).abs() < 1.5)));
}

/// Moss holds the bed of a joint until fire or bile has been there. Then the water takes it.
#[test]
fn what_holds_the_bed_can_be_killed() {
    let goes = |by: Option<Stuff>| {
        let mut w = wall(Biome::Moss);
        match by {
            Some(Stuff::Oil) => for _ in 0..3 { for y in [9.2, 9.8] { w.lab_pour(Stuff::Oil, 6.5, y); w.lab_light(6.5, y); } wait(&mut w, 15.); },
            Some(s) => for _ in 0..12 { for y in [9.2, 9.8] { w.lab_pour(s, 6.6, y); } wait(&mut w, 10.); },
            None => {}
        }
        wait(&mut w, 60.);
        let was = open(&w);
        for _ in 0..24 { for y in [9.2, 9.8] { w.lab_pour(Stuff::Water, 6.6, y); } wait(&mut w, 10.); }
        let now = opened(&w, &was);
        (now.len(), now.iter().fold(0f32, |m, j| m.max(j.2)))
    };
    let (alive, burnt, soured) = (goes(None), goes(Some(Stuff::Oil)), goes(Some(Stuff::Bile)));
    println!("alive {alive:?}, burnt {burnt:?}, soured {soured:?}");
    assert!(alive.0 == 0 && burnt.0 > 1 && soured.0 > 1);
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

/// A run on tape is held to what is damp and what has frozen: a wall opens by it later, and by then nobody would know why.
#[test]
fn two_worlds_with_other_damp_are_not_the_same() {
    let of = |w: &World| gem_core::tape::sums(w).into_iter().find(|s| s.0 == "traces").expect("a part of its own").1;
    let (mut a, mut b) = (wall(Biome::Stone), wall(Biome::Stone));
    assert_eq!(of(&a), of(&b));
    b.lab_pour(Stuff::Water, 6.6, 9.5);
    for w in [&mut a, &mut b] { wait(w, 2.); }
    assert_ne!(of(&a), of(&b));
}
