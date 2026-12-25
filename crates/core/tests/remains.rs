//! What a fire leaves of a thing stays as the thing it was, black, with coals in it that go dark because they cool.

use gem_core::map::ThingKind;
use gem_core::{Input, World};
use gem_matter::Figure;

/// A crate in the lab that has burnt down; the fire is still about.
fn burnt() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    let i = w.floor.things.iter().position(|t| !t.gone && t.kind == ThingKind::Crate).expect("a crate in the lab");
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    w.lab_light(x, y);
    for _ in 0..90 * 60 {
        w.player.lives = 9;
        w.step(&Input::default());
        if w.floor.things[i].gone { return w; }
    }
    panic!("the crate never burnt down");
}
fn left(w: &World) -> usize { w.lost.iter().filter(|l| l.figure == Figure::Crate).map(|l| l.body.left as usize).sum() }
/// How hot the wood in it is, all together.
fn heat(w: &World) -> u32 { w.lost.iter().filter(|l| l.figure == Figure::Crate).flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff.row().tinder > 0.).map(|s| s.heat as u32).sum() }
fn wait(w: &mut World, secs: usize) { for _ in 0..secs * 60 { w.player.lives = 9; w.step(&Input::default()); } }

#[test]
fn what_is_left_glows_until_it_is_cold_and_stays() {
    let mut w = burnt();
    assert!(left(&w) >= 40, "{} grains", left(&w));
    let hot = heat(&w);
    assert!(hot > 0, "it is cold at once");
    while !w.fires.is_empty() { wait(&mut w, 1); }
    let (was, n) = (heat(&w), left(&w));
    wait(&mut w, 5);
    assert!(heat(&w) < was || was == 0, "{was} and {}", heat(&w));
    wait(&mut w, 60);
    assert_eq!(heat(&w), 0);
    wait(&mut w, 480);
    assert_eq!(left(&w), n, "it was cleared away");
}

#[test]
fn water_puts_the_coals_out() {
    let mut w = burnt();
    let at: Vec<_> = w.lost.iter().filter(|l| l.figure == Figure::Crate).map(|l| l.at).collect();
    for p in at { for _ in 0..4 { w.lab_pour(gem_matter::Stuff::Water, p.0, p.1); } }
    wait(&mut w, 2);
    assert_eq!(heat(&w), 0);
}
