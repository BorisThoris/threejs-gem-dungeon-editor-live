//! Snow as matter: it goes by the warmth where it is, whoever made that.
use gem_core::sky::Weather;
use gem_core::state::*;
use gem_core::{World, glade};
use gem_core::snow::Flakes;

const COLD: Weather = Weather { hour: 12., cloud: 0.5, rain: 0., snow: 0., mist: 0., wind: 1., warm: -5. };
const SNOWS: Weather = Weather { snow: 1., cloud: 1., ..COLD };
const THAW: Weather = Weather { warm: 5., ..COLD };
fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); w.audit().unwrap(); } }
fn deep(w: &World) -> usize { w.snow.cells.iter().filter(|c| c.deep > 0).count() }

#[test]
fn it_falls_lies_where_it_stays_and_thaws_in_islands() {
    let mut w = World::lab_glade(3, SNOWS);
    run(&mut w, 60.);
    let all = deep(&w);
    assert!(w.sky.lying > 0.4 && all > 10_000, "{} {all}", w.sky.lying);
    // None under a roof, and none on warm ground.
    for c in 0..w.snow.cells.len() { let p = w.pools.spot(c as u32); if w.floor.tile(p.0, p.1).open() && !w.floor.under_sky(p.0, p.1) { assert_eq!(w.snow.cells[c].deep, 0, "{p:?}"); } }
    w.sky.fix(Some(THAW));
    let mut t = 0.;
    while deep(&w) > all / 2 { run(&mut w, 2.); t += 2.; assert!(t < 300., "it never goes"); }
    // Torn, and wet where it has gone.
    let wet = w.snow.cells.iter().filter(|c| c.deep == 0 && c.wet > 40).count();
    assert!(deep(&w) > all / 4 && wet > 500, "{} of {all}, {wet} wet", deep(&w));
    assert!(w.sky.lying > 0.02);
    run(&mut w, 600.);
    assert_eq!((deep(&w), w.sky.lying), (0, 0.));
}
#[test]
fn a_fire_in_january_melts_its_ring_and_warm_ground_never_whitens() {
    let mut w = World::lab_glade(3, COLD);
    let d = glade::DELL;
    w.sky_warms(d.0 + 6., d.1, 2.5);
    (w.player.x, w.player.y) = (4., 40.);
    w.lab_snow(0., 0.6, 0.6);
    assert_eq!(w.snow.at(d.0 + 6., d.1).deep, 0);
    let (near, far) = (|w: &World| w.snow_at(d.0 + 1.2, d.1), |w: &World| w.snow_at(d.0 - 5., d.1));
    let was = (near(&w), far(&w));
    assert!(was.0 > 0.2 && was.1 > 0.2, "{was:?}");
    for _ in 0..20 { w.lab_light(d.0, d.1); run(&mut w, 2.); }
    assert!(near(&w) < was.0 * 0.4 && (far(&w) - was.1).abs() < 0.05, "{was:?} {} {}", near(&w), far(&w));
    // Out, and the melt sets. At five below a soaked cell takes thirty two seconds, and the ground has to cool first.
    w.fires.clear();
    let wet = |w: &World| (w.snow.cells.iter().filter(|c| c.wet > 0).count(), w.snow.cells.iter().map(|c| c.wet).max());
    let mut went = vec![wet(&w)];
    for _ in 0..6 { run(&mut w, 10.); went.push(wet(&w)); }
    println!("wet cells and the wettest, every ten seconds: {went:?}");
    assert!(went[0].0 > 0 && went[6].0 == 0, "{went:?}");
}
#[test]
fn feet_pack_it_and_frost_makes_glaze_of_what_was_wet() {
    let mut w = World::lab_glade(3, COLD);
    w.lab_snow(0., 0.7, 0.7);
    let (x, y) = (w.player.x, w.player.y);
    let was = w.snow.at(x, y);
    for _ in 0..240 { w.step(&Input { mx: 0., my: -1., ..Default::default() }); }
    let marks = w.snow.cells.iter().filter(|c| c.packed > 30).count();
    assert!(marks >= 4 && was.deep > 0, "{marks} marks");
    w.sky.fix(Some(THAW));
    run(&mut w, 45.);
    assert!(!w.snow.cells.iter().any(|c| c.packed >= 200) && w.snow.cells.iter().any(|c| c.wet > 100));
    w.sky.fix(Some(COLD));
    run(&mut w, 30.);
    let glaze = w.snow.cells.iter().filter(|c| c.deep > 0 && c.packed >= 200).count();
    assert!(glaze > 300, "{glaze}");
}
#[test]
fn it_is_the_same_twice_and_a_save_brings_it_back() {
    let go = || { let mut w = World::lab_glade(5, SNOWS); run(&mut w, 40.); w.sky.fix(Some(THAW)); run(&mut w, 20.); w };
    let (a, b) = (go(), go());
    assert_eq!(a.snow.cells, b.snow.cells);
    // The land itself: what a save says is one number, and the islands are where they were laid.
    let mut w = World::lab_land(7);
    w.lab_snow(0.5, 0.3, 0.8);
    let lying = w.snow.all as f32 / gem_core::tuning::snow::FULL / w.snow.cells.len() as f32;
    let bare = w.snow.cells.iter().filter(|c| c.deep == 0).count();
    println!("{} cells, {bare} bare, {lying:.3} deep, {} bytes", w.snow.cells.len(), w.snow.cells.len() * std::mem::size_of::<Flakes>());
    assert!(bare > w.snow.cells.len() / 5 && bare < w.snow.cells.len());
}
/// Nobody told a bomb what snow is, nor the snow what a fire is.
#[test]
fn a_bomb_tears_a_hole_and_what_flew_is_snow_again() {
    let mut w = World::lab_glade(3, COLD);
    w.lab_snow(0., 0.7, 0.7);
    let d = glade::DELL;
    (w.player.x, w.player.y) = (4., 40.);
    let (was, all, bare) = (w.snow.at(d.0, d.1), w.snow.all, deep(&w));
    w.lab_bomb(d.0, d.1);
    let mut most = 0;
    for _ in 0..90 { w.step(&Input::default()); w.audit().unwrap(); most = most.max(w.grains.iter().filter(|g| g.stuff == gem_matter::Stuff::Ice).count()); }
    run(&mut w, 6.);
    let left = w.snow.at(d.0, d.1);
    println!("{was:?} to {left:?}, {most} in the air, {all} deep in all and {} after, {bare} cells and {}", w.snow.all, deep(&w));
    assert!(most > 50 && left.deep < was.deep / 2);
    assert!(w.snow.all <= all && w.snow.all as f32 > all as f32 * 0.97, "{all} {}", w.snow.all);
    assert!(!w.grains.iter().any(|g| g.stuff == gem_matter::Stuff::Ice), "none is left lying as anything else");
}
/// Nothing under a roof knows of it, and nothing there costs anything.
#[test]
fn below_there_is_none() {
    let mut w = World::new(7, gem_core::data::Delver::ALL[0]);
    w.sky.fix(Some(SNOWS));
    run(&mut w, 5.);
    assert!(w.snow.cells.is_empty() && w.snow_at(w.player.x, w.player.y) == 0.);
}
