//! Stone that falls upwards: loose, in a piece, in the bag, and on a chain.

use gem_core::ether::Mind;
use gem_core::lost::Lost;
use gem_core::*;
use gem_matter::{Figure, Stuff};

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.step(&Input::default()); w.events.clear(); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); } }
fn piece(w: &World, id: u32) -> Option<&Lost> { w.lost.iter().find(|l| l.id == id) }
fn chains(w: &World) -> usize { w.lost.iter().filter(|l| l.figure == Figure::Chain).count() }

#[test]
fn loose_grains_of_it_lie_under_the_roof() {
    let mut w = lab();
    let (x, y) = (8.5, 7.5);
    let roof = w.floor.ceil_at(x, y) - w.floor.ground_at(x, y);
    for k in 0..40 { w.lab_mote(Stuff::Lightstone, x + (k % 8) as f32 * 0.05, y, 0.4); w.lab_mote(Stuff::Stone, x, y + (k % 8) as f32 * 0.05, 0.4); }
    wait(&mut w, 3.);
    let of = |s: Stuff| w.grains.iter().filter(move |g| g.stuff == s && g.mind == Mind::Lie).map(|g| g.h).collect::<Vec<_>>();
    let (up, down) = (of(Stuff::Lightstone), of(Stuff::Stone));
    assert_eq!((up.len(), down.len()), (40, 40));
    assert!(up.iter().all(|h| *h > roof - 0.1 && *h < roof), "{up:?} under {roof}");
    assert!(down.iter().all(|h| *h < 0.4), "{down:?}");
    // And they make no heap on the floor.
    w.audit().unwrap();
}

#[test]
fn a_boulder_of_it_hangs_upwards_on_its_chains() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    let l = piece(&w, id).unwrap();
    println!("{} grains, falls {:.2}, mass {:.0}", l.body.left, l.shard.as_ref().unwrap().falls, l.shard.as_ref().unwrap().mass);
    assert!(l.shard.as_ref().unwrap().falls < -0.1);
    let was = l.at;
    wait(&mut w, 12.);
    let l = piece(&w, id).expect("it is there yet");
    println!("from {was:?} to {:?}, asked {:?}", l.at, w.chains_asked());
    assert!(l.rests && (l.at - was).len() < 0.25 && chains(&w) == 2);
    assert!(w.chains_asked().iter().all(|a| *a > 0.01 && *a < 0.6), "{:?}", w.chains_asked());
    w.audit().unwrap();
}

#[test]
fn let_loose_it_goes_up_and_lies_under_the_roof() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    wait(&mut w, 8.);
    let low = piece(&w, id).unwrap().at.2;
    // One chain holds it yet, further up on that side; without the other it is off.
    w.lab_unchain(0);
    wait(&mut w, 4.);
    assert!(piece(&w, id).unwrap().at.2 > low + 0.05 && chains(&w) >= 1);
    w.lab_unchain(0);
    wait(&mut w, 8.);
    let l = piece(&w, id).expect("whole, under the roof");
    let roof = w.floor.ceil_at(l.at.0, l.at.1) - w.floor.ground_at(l.at.0, l.at.1);
    println!("{low} to {} of {roof}", l.at.2);
    assert!(l.rests && l.at.2 > roof - 0.9);
}

#[test]
fn what_lies_on_it_weighs_it_down() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    wait(&mut w, 8.);
    let high = piece(&w, id).unwrap().at.2;
    let before: f32 = w.chains_asked().iter().sum();
    // One lump of iron and stone after another is laid on it, each a finger over what is there.
    let mut lay = vec![];
    for k in 0..4 {
        let top = piece(&w, id).unwrap().at.2 + 0.5;
        let l = w.lab_piece(Figure::Fallen, 8.5, 7.5 + (k % 2) as f32 * 0.1, top + 0.05 + 0.36 * (k / 2) as f32);
        lay.push(l);
        wait(&mut w, 3.);
        println!("{k}: weighs {:.0}, lies at {:?}; the boulder at {:?}, chains {:?}", piece(&w, l).map_or(0., |l| l.shard.as_ref().unwrap().mass), piece(&w, l).map(|l| l.at), piece(&w, id).map(|l| l.at), w.chains_asked());
    }
    let l = piece(&w, id).expect("whole yet");
    let now: f32 = w.chains_asked().iter().sum();
    assert!(now < before * 0.8 || l.at.2 < high - 0.1, "{before} to {now}, {high} to {}", l.at.2);
}

#[test]
fn chipped_lighter_it_pulls_less() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    let falls = |w: &World| piece(w, id).unwrap().shard.as_ref().map(|s| s.falls).unwrap();
    let was = falls(&w);
    (w.player.x, w.player.y) = (8.5, 8.75);
    for t in 0..60 * 14 { w.player.lives = 9; w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: 0.1, attack: t % 60 == 0, ..Default::default() }); if piece(&w, id).is_none() { break; } }
    let l = piece(&w, id).expect("still held");
    println!("falls {was:.2} to {:.2}, {} grains left", falls(&w), l.body.left);
    assert!((falls(&w) - was).abs() > 0.01 && chains(&w) == 2);
}

#[test]
fn it_takes_weight_off_whoever_carries_it() {
    let mut w = lab();
    assert_eq!(w.step_weighs(), 1.);
    w.lab_store(Stuff::Iron, 300);
    assert_eq!(w.step_weighs(), 1., "iron alone is what one is used to");
    w.lab_store(Stuff::Lightstone, 600);
    assert_eq!(w.step_weighs(), 1., "and here one takes off what the other weighs");
    let mut w = lab();
    w.lab_store(Stuff::Lightstone, 600);
    let k = w.step_weighs();
    assert!(k < 0.75 && k >= gem_core::tuning::aloft::LEAST_STEP, "{k}");
}

#[test]
fn chains_are_kept_with_the_scene() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.6);
    wait(&mut w, 6.);
    let at = piece(&w, id).unwrap().at;
    let mut w = World::lab_read(&w.lab_text(5, gem_core::scene::Place::Own)).expect("reads back").0;
    wait(&mut w, 3.);
    let l = w.lost.iter().find(|l| l.figure == Figure::Boulder).unwrap();
    assert!((l.at - at).len() < 0.2 && w.chains_asked().len() == 2, "{at:?} {:?}", l.at);
}
