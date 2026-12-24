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
    (0..n).map(|k| { let (x, y) = at(9.5 + 0.8 * ((k + 1) / 2) as f32 * if k % 2 == 0 { 1. } else { -1. }); let id = w.lab_guard(x, y, false); let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); m.z = STOREY; m.set(Mode::Sleep); id }).collect()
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
        let creaks = wait(&mut w, 6.);
        let low = w.mobs.iter().filter(|m| on.contains(&m.id) && m.z < 0.).count();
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
