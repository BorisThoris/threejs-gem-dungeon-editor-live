//! Quicklime: dry it is a white heap and no more, and wetted it says so before it burns.

use gem_core::map::MobKind;
use gem_core::soaking::Deed;
use gem_core::tuning::slake::*;
use gem_core::*;
use gem_matter::Stuff;

fn bare() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn step(w: &mut World) { w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w); } }
fn balanced(w: &World, s: Stuff) { let (is, owed) = (w.pools.all_of(s), w.pools.owed(s)); assert!((is - owed).abs() < 0.02 + owed * 0.001, "{s:?}: {is} there, {owed} in the books"); }
fn heap() -> World { let mut w = bare(); w.lab_pour(Stuff::Quicklime, 9.5, 6.5); wait(&mut w, 3.); w }
fn hottest(w: &World) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == Stuff::Quicklime).map(|c| c.warm).fold(0., f32::max) }

#[test]
fn a_dry_heap_does_nothing_and_a_wet_one_lights_the_oil_beside_it() {
    for wet in [false, true] {
        let mut w = heap();
        w.lab_pour(Stuff::Oil, 10.6, 6.5);
        wait(&mut w, 4.);
        assert!(w.fires.is_empty() && hottest(&w) < 13., "it lay there");
        if wet { w.lab_pour(Stuff::Water, 9.5, 7.8); }
        let had = w.pools.all_of(Stuff::Quicklime);
        let mut lit = false;
        for _ in 0..600 { step(&mut w); lit |= !w.fires.is_empty(); }
        let lime = w.pools.all_of(Stuff::Lime);
        println!("wet {wet}: lit {lit}, {had} of it, {lime} is lime");
        assert_eq!((lit, lime > 0.2), (wet, wet));
        assert!((lime / SINKS + w.pools.all_of(Stuff::Quicklime) - had).abs() < 0.05, "none of it is lost");
        for s in [Stuff::Quicklime, Stuff::Lime, Stuff::Water] { balanced(&w, s); }
    }
}

#[test]
fn it_steams_long_enough_for_whoever_stands_in_it_to_step_out() {
    let mut w = heap();
    let at = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Quicklime).map(|c| w.pools.spot(c.at)).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let stand = |w: &mut World| { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (at.0, at.1, at.0, at.1); };
    let lives = w.player.lives;
    for _ in 0..180 { stand(&mut w); step(&mut w); }
    assert_eq!(w.player.lives, lives, "dry, it harms nobody");
    w.lab_pour(Stuff::Water, at.0, at.1 + 0.6);
    let (mut steams, mut burns) = (None, None);
    for k in 0..600 {
        stand(&mut w);
        step(&mut w);
        if steams.is_none() && w.pools.warmth(at.0, at.1).is_some_and(|d| d > STEAMS) { steams = Some(k); }
        if w.player.lives < lives { burns = Some(k); break; }
    }
    let (a, b) = (steams.expect("it steams"), burns.expect("it burns"));
    println!("steams at {a}, burns at {b}");
    assert!(b - a >= 36, "{a} and {b}: too little warning");
}

#[test]
fn whoever_comes_to_it_wet_sets_it_off() {
    let hot = |wet: bool| {
        let mut w = heap();
        w.lab_beast(MobKind::Rat, 9.5, 6.5);
        if wet { w.lab_damp(Deed::Soak(Stuff::Water), 9.5, 6.5, 1., 9.); }
        let mut hot = 0f32;
        for _ in 0..180 { for m in &mut w.mobs { m.gone = false; m.set(Mode::Stagger); (m.x, m.y, m.hp, m.max_hp) = (9.5, 6.5, 900, 900); } step(&mut w); hot = hot.max(hottest(&w)); }
        hot
    };
    let (dry, wet) = (hot(false), hot(true));
    println!("{dry} and {wet}");
    assert!(dry < 13. && wet > GLOWS, "{dry} {wet}");
}

/// What slaked is hard lime, and slag that lies against it for a minute burns it to quicklime again, as no fire on the floor does.
#[test]
fn slag_burns_lime_to_quicklime_again() {
    let mut w = heap();
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 6.5); wait(&mut w, 4.); }
    // The water has to be gone, or the slag would set in it.
    wait(&mut w, 60.);
    let was = w.pools.all_of(Stuff::Quicklime);
    let lime = w.pools.all_of(Stuff::Lime);
    assert!(lime > 0.5 && w.pools.all_of(Stuff::Water) < 0.1, "{lime} {}", w.pools.all_of(Stuff::Water));
    let mut hot = 0f32;
    for _ in 0..80 { w.lab_pour(Stuff::Slag, 9.5, 6.5); wait(&mut w, 1.); hot = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Lime).map(|c| c.warm).fold(hot, f32::max); }
    println!("{lime} of lime grew {hot} hot; quicklime was {was}, is {}", w.pools.all_of(Stuff::Quicklime));
    assert!(w.pools.all_of(Stuff::Quicklime) > was + 0.1);
}
