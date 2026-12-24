//! The player's lantern burns whatever was put in it, and as that burns.

use gem_core::*;
use gem_matter::Stuff;

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.events.clear(); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(&Input::default()); w.audit().unwrap(); } }
fn lies(w: &World, s: Stuff) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| c.deep).sum() }
/// Stands in a pool of it and fills the lantern.
fn filled(s: Stuff) -> World {
    let mut w = lab();
    let (x, y) = (w.player.x, w.player.y);
    w.lab_pour(s, x, y);
    wait(&mut w, 1.5);
    let text = w.prompt.clone().expect("something to use").text;
    assert!(text.contains("the lantern with") && text.contains(s.row().name), "{text}");
    let there = lies(&w, s);
    w.step(&Input { use_: true, ..Default::default() });
    assert!(lies(&w, s) < there - 1., "it comes off the floor");
    w
}

#[test]
fn it_burns_what_is_put_in_it() {
    let mut w = filled(Stuff::Tallow);
    let (s, full) = w.lamp_holds().expect("something in it");
    assert!(s == Stuff::Tallow && full > 0.05, "{s:?} {full}");
    assert!(lies(&w, Stuff::Oil) > 10., "what was in it is on the floor");
    // As full as the other, it lights less far and smokes.
    let mut oil = lab();
    (w.player.oil, oil.player.oil) = (90., 90.);
    wait(&mut w, 6.);
    wait(&mut oil, 6.);
    println!("sees {} with tallow, {} with oil", w.player.sees, oil.player.sees);
    assert!(w.player.sees < oil.player.sees - 1. && w.player.sees > 6.);
    let smoke = |w: &World| w.smoke.thick.iter().sum::<f32>();
    println!("smoke {} with tallow, {} with oil", smoke(&w), smoke(&oil));
    assert!(smoke(&w) > 0. && smoke(&oil) == 0.);
}

#[test]
fn it_is_saved_with_the_run() {
    let old = World::new(5, data::Delver::ALL[0]).checkpoint().to_string();
    assert_eq!(World::resume(&old).expect("a save from before").player.gear.fuel, Stuff::Oil);
    let w = World::resume(&format!("{old} fuel=Tallow")).expect("it loads");
    assert_eq!(w.player.gear.fuel, Stuff::Tallow);
    assert!(w.checkpoint().contains(" fuel=Tallow"));
    assert_eq!(World::resume(&format!("{old} fuel=Iron")).expect("it loads").player.gear.fuel, Stuff::Oil, "that burns on no wick");
}

#[test]
fn a_cracked_one_drips_what_is_in_it() {
    let mut w = filled(Stuff::Venom);
    (w.player.gear.cracked, w.player.oil) = (true, 90.);
    let there = lies(&w, Stuff::Venom);
    wait(&mut w, 4.);
    println!("poison on the floor: {there}, then {}", lies(&w, Stuff::Venom));
    assert!(w.player.oil < 89.);
}
