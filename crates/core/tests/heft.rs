//! What bodies weigh, and that a deck feels it.
use gem_core::heights::STOREY;
use gem_core::heft::{bare, whole};
use gem_core::map::ThingKind;
use gem_core::state::*;
use gem_core::tuning::DT;
use gem_core::{Delver, World};
use gem_matter::Figure;

fn hall() -> World { let mut w = World::lab_levels(7); w.mobs.clear(); (w.player.x, w.player.y) = (11.5, 10.5); (w.player.z, w.player.pz) = (STOREY, STOREY); w.player.stood = (11.5, 10.5); w }
fn wait(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as i32 { w.step(&Input::default()); w.events.clear(); } }
fn most(w: &World) -> f32 { w.deck_shares().iter().map(|s| s.1).fold(0., f32::max) }

#[test]
fn a_delver_weighs_what_they_are_and_carry() {
    for d in [Delver::Vagrant, Delver::Robber, Delver::Ratcatcher, Delver::Courier, Delver::Pilgrim] {
        let w = World::new(5, d);
        println!("{d:?}: {:.0} bare, {:.0} with {:?}", bare(d), w.player.heft(d), w.player.weapons);
        // However large others see them, a bridge bears whoever it bore.
        assert!((1500. ..4000.).contains(&bare(d)), "{d:?} weighs {}", bare(d));
        assert!(bare(d) > 500. && w.player.heft(d) > bare(d));
    }
    println!("a guard {:.0}, in plates {:.0}; a crate {:.0}, a barrel {:.0}, a statue {:.0}, a sword {:.0}", whole(Figure::Bonehand), whole(Figure::Ironhand), whole(Figure::Crate), whole(Figure::Barrel), whole(Figure::Statue), whole(Figure::WSword));
}
#[test]
fn a_bridge_feels_the_plates_somebody_puts_on_and_bears_them() {
    // With every weapon there is, in a whole suit, in the middle of the longest there is.
    let (mut light, mut heavy) = (hall(), hall());
    heavy.lab_gear(0., true, false);
    for w in [&mut light, &mut heavy] { wait(w, 1.5); }
    let of = |w: &World| (w.player.heft(w.delver), most(w), w.player.z);
    println!("{:?}, in plates {:?}", of(&light), of(&heavy));
    assert!(light.player.z == STOREY && heavy.player.z == STOREY && most(&heavy) > most(&light) + 0.01 && most(&heavy) < 1.);
}
#[test]
fn a_thing_set_down_on_a_bridge_weighs_on_it_and_less_when_there_is_less_of_it() {
    // A crate, as it lies there once somebody has carried it: whole, and half of one.
    let laid = |left: f32| {
        let mut w = hall();
        wait(&mut w, 0.5);
        let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Crate).unwrap();
        if left > 0. {
            if left < 1. { w.lab_wear(i, left); }
            w.lab_set_down(i, 11.5, 10.5, STOREY + 0.05);
        }
        wait(&mut w, 1.);
        most(&w)
    };
    let (none, half, all) = (laid(0.), laid(0.5), laid(1.));
    println!("{none:.3} without, {half:.3} with half a crate, {all:.3} with a whole one");
    assert!(none < half && half < all && all < 1.);
}
/// What is made finer to be looked at from near is no lighter for that, but only what is carried is weighed so. These stand and walk on
/// floors as they always have.
#[test]
fn what_is_not_carried_weighs_what_its_grains_do() {
    for (f, was) in [(gem_matter::Figure::Smith, 448.), (gem_matter::Figure::Lamplighter, 1083.7), (gem_matter::Figure::Watcher, 600.4), (gem_matter::Figure::Bench, 1215.2)] {
        assert!((whole(f) / was - 1.).abs() < 0.1, "{f:?} weighs {}, and it was {was}", whole(f));
    }
}
