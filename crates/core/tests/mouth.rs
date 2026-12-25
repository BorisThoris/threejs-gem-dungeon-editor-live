//! The crack that drinks: it takes a quality, gives back the rest, and has only so much to give.

use gem_core::secrets::Likes;
use gem_core::state::{Ev, Input, World};
use gem_core::tuning::mouth as t;
use gem_matter::Stuff;

fn step(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.player.safe_until = w.time + 9.; w.step(&Input::default()); } w.audit().unwrap(); }
/// So many grains of a stuff, let fall before it.
fn give(w: &mut World, s: Stuff, n: usize) {
    let m = w.secrets.mouth.unwrap();
    let c = m.lip();
    for k in 0..n {
        let mut g = w.grain_for_tools(s);
        (g.x, g.y, g.h) = (c.0 + m.out.0 as f32 * 0.2 + (k % 5) as f32 * 0.02, c.1 + m.out.1 as f32 * 0.2 + (k / 5 % 5) as f32 * 0.02, 0.2);
        w.grains.push(g);
    }
}
/// What was given and is still there. A chip off a wall that lay about there before is none of it, and nobody could have gathered it.
fn lying(w: &World, s: Stuff) -> usize { w.grains.iter().filter(|g| g.stuff == s && g.worth == 0.).count() }
fn one(likes: Likes) -> World { (0..60).map(|s| World::lab_secret(s, "Mouth").0).find(|w| w.secrets.mouth.unwrap().likes == likes).expect("each is somewhere") }

#[test]
fn it_keeps_what_has_the_quality_and_gives_back_the_rest() {
    for likes in Likes::ALL { for s in [Stuff::Wood, Stuff::Cloth, Stuff::Iron, Stuff::Stone, Stuff::Gem, Stuff::Bone] {
        let mut w = one(likes);
        w.grains.clear();
        // Whoever has all they can carry gathers nothing from under its nose.
        w.lab_store(s, u16::MAX);
        give(&mut w, s, 60);
        let had = lying(&w, s);
        let purse = w.secrets.mouth.unwrap().purse;
        step(&mut w, 6.);
        let (left, paid) = (lying(&w, s), purse - w.secrets.mouth.unwrap().purse);
        if likes.takes(s) { assert!(left < had / 2 && paid > 0., "{likes:?} left {left} of {had} {s:?} and paid {paid}"); }
        else { assert!(left == had && paid == 0., "{likes:?} has {} of the {s:?} it does not want, and paid {paid}", had - left); }
    } }
}

#[test]
fn it_has_only_so_much_to_give_and_then_keeps_nothing_more() {
    let mut w = one(Likes::Burns);
    w.grains.clear();
    for _ in 0..12 { give(&mut w, Stuff::Wood, 60); step(&mut w, 4.); }
    assert!(w.secrets.mouth.unwrap().purse <= 0., "{:?}", w.secrets.mouth);
    let before = lying(&w, Stuff::Wood);
    give(&mut w, Stuff::Wood, 60);
    w.events.clear();
    step(&mut w, 6.);
    assert_eq!(lying(&w, Stuff::Wood), before + 60, "it takes what it does not pay for");
    assert!(!w.events.iter().any(|e| matches!(e.kind, Ev::Hum | Ev::Gulp)), "it still asks");
}

#[test]
fn it_hums_like_something_it_takes_and_what_it_refused_lies_before_it() {
    for s in gem_asked::seeds(12) {
        let (mut w, c) = World::lab_secret(s, "Mouth");
        let m = w.secrets.mouth.unwrap();
        assert!(m.likes.takes(m.like));
        let near: Vec<Stuff> = w.grains.iter().filter(|g| (g.x - c.0).hypot(g.y - c.1) < t::REACH + 1.).map(|g| g.stuff).collect();
        assert!(near.len() >= t::LITTER / 2 && near.iter().all(|s| !m.likes.takes(*s)), "{near:?} before one that likes {:?}", m.likes);
        w.events.clear();
        step(&mut w, 4.);
        // Whoever walks up to it does not carry the hint away.
        let left = w.grains.iter().filter(|g| (g.x - c.0).hypot(g.y - c.1) < t::REACH + 1. && !m.likes.takes(g.stuff)).count();
        assert!(left * 2 > near.len(), "seed {s}: {left} of {} still lie there", near.len());
        assert!(w.events.iter().any(|e| e.kind == Ev::Hum && e.n == m.like as usize as f32), "seed {s}: nothing heard");
    }
}
