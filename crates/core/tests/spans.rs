//! What a bridge bears, and what becomes of one that is asked for more.
use gem_core::World;
use gem_core::heights::STOREY;
use gem_core::map::*;
use gem_core::state::*;
use gem_core::tuning::DT;

/// The long bridge of planks in the hall of levels, over the hollow; `x` along it.
fn at(x: f32) -> (f32, f32) { (x + 2., 10.5) }
fn hall() -> World { let mut w = World::lab_levels(7); w.player.safe_until = 0.; w.mobs.clear(); w }
fn wait(w: &mut World, secs: f32) -> usize { let mut creaks = 0; for _ in 0..(secs / DT) as i32 { w.step(&Input::default()); creaks += w.events.iter().filter(|e| e.kind == Ev::Creak).count(); w.events.clear(); } creaks }
fn most(w: &World) -> f32 { w.deck_shares().iter().map(|s| s.1).fold(0., f32::max) }
fn planks(w: &World) -> usize { w.floor.decks.iter().filter(|d| d.span == 2).count() }
fn out_on(w: &mut World, x: f32) { let p = at(x); w.lab_stand(p.0, p.1); (w.player.z, w.player.pz) = (STOREY, STOREY); }
/// Sets them down side by side about the middle of it.
fn guards(w: &mut World, n: usize) -> Vec<u32> {
    (0..n).map(|k| { let (x, y) = at(9.5 + 0.8 * k.div_ceil(2) as f32 * if k % 2 == 0 { 1. } else { -1. }); let id = w.lab_guard(x, y, false); let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); m.z = STOREY; m.set(Mode::Sleep); id }).collect()
}

#[test]
fn a_bridge_bears_itself_and_who_crosses_it() {
    let mut w = hall();
    let all = planks(&w);
    let still = { wait(&mut w, 3.); most(&w) };
    out_on(&mut w, 1.5);
    let mut worst = 0f32;
    for _ in 0..900 { w.step(&Input { mx: 1., aim: Some(0.), ..Default::default() }); worst = worst.max(most(&w)); if w.player.x > at(16.5).0 { break; } }
    println!("{still:.2} empty, {worst:.2} with one on it");
    assert!(w.player.x > at(16.4).0 && planks(&w) == all && still < 0.7 && worst > still + 0.05 && worst < 1., "{} {}", w.player.x, planks(&w));
}
#[test]
fn too_many_bring_it_down_after_it_has_creaked() {
    for n in [2, 9] {
        let mut w = hall();
        let all = planks(&w);
        let on = guards(&mut w, n);
        // Whoever has come down picks themselves up and walks out of the hollow, so it is asked in every step.
        let (mut creaks, mut fell) = (0, std::collections::BTreeSet::new());
        for _ in 0..(6. / DT) as i32 {
            creaks += wait(&mut w, DT);
            fell.extend(w.mobs.iter().filter(|m| on.contains(&m.id) && m.z < 0.).map(|m| m.id));
        }
        let low = fell.len();
        println!("{n} on it: {} of {all} planks left, {creaks} creaks, {low} below, {:.2}", planks(&w), most(&w));
        if n == 2 { assert_eq!((planks(&w), low), (all, 0)); } else { assert!(planks(&w) < all && creaks > 0 && low > 0); }
    }
}
#[test]
fn one_that_is_cut_half_through_breaks_there() {
    let mut w = hall();
    let all = planks(&w);
    out_on(&mut w, 9.5);
    wait(&mut w, 1.);
    let here = w.floor.idx(at(9.5).0, at(9.5).1);
    let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Boards && w.floor.idx(t.x, t.y) == here).unwrap();
    let before = w.deck_shares().iter().find(|s| s.0 == here).unwrap().1;
    w.lab_wear(i, 0.35);
    wait(&mut w, 0.3);
    let after = w.deck_shares().iter().find(|s| s.0 == here).map(|s| s.1);
    wait(&mut w, 5.);
    println!("{before:.2}, then {after:?}; {} of {all} left, one stands at {:.2}", planks(&w), w.player.z);
    assert!(w.floor.deck_over(here).is_none() && w.player.z < 0.);
}

/// A piece of a broken pillar of so many grains or a little more, over the bridge at `x` and so high over its planks.
fn piece(w: &mut World, x: f32, y: f32, z: f32, grains: u32) -> u32 {
    let mut l = {
        let mut o = World::lab(5);
        o.mobs.clear();
        let i = o.lab_pillar(8.5, 7.5);
        o.lab_give(i);
        for _ in 0..600 { o.player.lives = 9; o.step(&Input::default()); }
        o.lost.iter().filter(|l| l.shard.is_some() && l.body.left >= grains).min_by_key(|l| l.body.left).expect("a piece that big").clone()
    };
    let was = l.at;
    let g = w.floor.ground_at(x, y);
    (l.at, l.v, l.rests, l.t) = (gem_matter::V(x, y, z - g), Default::default(), false, 0.);
    for p in &mut l.parts { p.at = p.at + (l.at - was); }
    l.id = 90_000 + w.lost.len() as u32;
    let id = l.id;
    w.lost.push(l);
    id
}
/// How high over the zero of the world its middle is, if it is still there, and whether it lies.
fn high(w: &World, id: u32) -> Option<(f32, bool)> { w.lost.iter().find(|l| l.id == id).map(|l| (l.at.2 + w.floor.ground_at(l.at.0, l.at.1), l.rests)) }

#[test]
fn a_block_comes_to_lie_on_the_bridge_and_goes_down_with_it() {
    let mut w = hall();
    out_on(&mut w, 1.5);
    wait(&mut w, 1.);
    let empty = most(&w);
    let p = at(9.5);
    // From so low that it does not break on the planks: the heavier a piece is, the sooner it does.
    let id = piece(&mut w, p.0, p.1, STOREY + 0.5, 60);
    let kg = w.lost.last().unwrap().shard.as_ref().unwrap().mass;
    wait(&mut w, 3.);
    let (z, lies) = high(&w, id).expect("it did not break");
    let laden = most(&w);
    println!("{kg:.0} heavy: at {z:.2}, lies {lies}, {empty:.3} empty, {laden:.3} with it");
    assert!(lies && z > STOREY && z < STOREY + 0.8 && laden > empty);
    let l = w.lost.iter().find(|l| l.id == id).unwrap();
    let (x, y) = (l.at.0, l.at.1);
    let of = l.shard.as_ref().unwrap().of;
    w.lab_undeck(x, y);
    wait(&mut w, 4.);
    // It may break down there: then it goes for all that is left of it.
    let left: Vec<u32> = w.lost.iter().filter(|l| l.shard.as_ref().is_some_and(|s| s.of == of)).map(|l| l.id).collect();
    assert!(!left.is_empty());
    for (z, lies) in left.iter().filter_map(|i| high(&w, *i)) {
        println!("then at {z:.2}, lies {lies}");
        assert!(lies && z < STOREY - 1., "nothing hangs where the planks were");
    }
}
#[test]
fn what_falls_strikes_who_is_on_that_level() {
    // The player on the bridge or under it; the block comes down from over the bridge.
    for on in [true, false] {
        let mut w = hall();
        let p = at(4.5);
        w.lab_stand(p.0, p.1);
        if on { (w.player.z, w.player.pz) = (STOREY, STOREY); }
        wait(&mut w, 0.2);
        let lives = w.player.lives;
        let id = piece(&mut w, p.0, p.1, STOREY + 2.4, 700);
        let mut hurt = lives;
        for _ in 0..60 { w.step(&Input::default()); hurt = hurt.min(w.player.lives); }
        println!("{}: {lives} to {hurt}, the block at {:?}", if on { "on it" } else { "under it" }, high(&w, id));
        assert_eq!(hurt < lives, on);
    }
}
#[test]
fn a_block_pushed_against_a_ledge_comes_to_rest() {
    // Over the hollow in the middle, sent at its edge; and off the gallery, down.
    for (x, y, z, v) in [(7.7, 13.2, -1., gem_matter::V(-3., 0., 0.)), (4.5, 5.2, STOREY + 0.6, gem_matter::V(0., 3., 0.)), (4.5, 3.6, 0.4, gem_matter::V(0., -4., 0.))] {
        let mut w = hall();
        w.lab_stand(at(17.5).0, 18.);
        piece(&mut w, x + 2., y + 2., z, 200);
        w.lost.last_mut().unwrap().v = v;
        wait(&mut w, 10.);
        // It may break on the way: then it goes for all that is left of it.
        let all: Vec<_> = w.lost.iter().filter(|l| l.shard.is_some()).collect();
        assert!(!all.is_empty());
        for l in all {
            println!("from {x} {y} {z}: {} at {:.2} {:.2}, {:.2} over the ground at {}, lies {}", l.body.left, l.at.0 - 2., l.at.1 - 2., l.at.2, w.floor.ground_at(l.at.0, l.at.1), l.rests);
            assert!(l.rests && l.at.2 > -0.05 && l.at.2 < 0.8, "neither in the rock nor in the air");
        }
    }
}
