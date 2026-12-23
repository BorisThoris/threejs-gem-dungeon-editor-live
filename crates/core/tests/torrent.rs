//! What running water does to whatever is in it.
use gem_core::map::*;
use gem_core::{Input, World};
use gem_matter::Stuff;

fn wait(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); } }
/// Somewhere in the brook below the pool, well before its end, and the way it runs there.
fn brook(w: &World) -> (f32, f32) {
    let f = &w.floor;
    let r = w.streams.reaches.iter().filter(|r| !r.pool && !r.top).nth(2).expect("a brook");
    ((r.at as i32 % f.w) as f32 + 0.5, (r.at as i32 / f.w) as f32 + 0.5)
}

#[test]
fn what_is_light_goes_along_and_what_is_heavy_stays() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    let rat = w.lab_beast(MobKind::Rat, x, y);
    let big = w.lab_beast(MobKind::Warden, x, y + 0.2);
    let v = w.current(x, y);
    assert!(v.0.hypot(v.1) > 0.5, "{v:?}");
    // Nobody walks: only the water moves them.
    for m in &mut w.mobs { m.mode = Mode::Dead; }
    wait(&mut w, 1.);
    let went = |w: &World, id: u32| w.mobs.iter().find(|m| m.id == id).map_or(9., |m| (m.x - x).hypot(m.y - y));
    assert!(went(&w, rat) > went(&w, big) * 1.5, "{} and {}", went(&w, rat), went(&w, big));
}

#[test]
fn loose_grains_drift_down_and_lie_still_on_the_bank() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    w.lab_pour(Stuff::Ash, x, y);
    w.lab_pour(Stuff::Ash, 8.5, 18.5);
    wait(&mut w, 1.);
    let from = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Ash && (g.x - 8.5).hypot(g.y - 18.5) < 1.5).count();
    let lay = from(&w);
    wait(&mut w, 2.);
    assert_eq!(from(&w), lay);
    assert!(w.grains.iter().filter(|g| g.stuff == Stuff::Ash && (g.x - x).hypot(g.y - y) > 1.).count() >= 6);
    w.audit().unwrap();
}

#[test]
fn fire_goes_out_in_it_and_will_not_take() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    w.lab_light(x, y);
    assert!(w.fires.is_empty(), "nothing burns on water");
}

#[test]
fn oil_on_it_burns_and_the_fire_goes_downstream() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    w.lab_pour(Stuff::Oil, x, y);
    assert!(w.pools.cells.is_empty() && w.streams.adrift.len() == 1);
    w.lab_light(x, y);
    assert_eq!(w.fires.len(), 1);
    let mut far = 0f32;
    for _ in 0..300 { w.step(&Input::default()); for f in &w.fires { far = far.max((f.x as f32 + 0.5 - x).hypot(f.y as f32 + 0.5 - y)); } }
    assert!(far >= 2., "it came {far} tiles");
    assert!(!w.fires.iter().any(|f| (f.x, f.y) == (x as i32, y as i32)), "and is gone where it began");
}

#[test]
fn blood_is_washed_away_and_oil_goes_further() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    w.lab_pour(Stuff::Blood, x, y);
    w.lab_pour(Stuff::Oil, x, y);
    wait(&mut w, 3.);
    let left = |w: &World, s: Stuff| w.streams.adrift.iter().filter(|a| a.stuff == s).map(|a| a.much).sum::<f32>();
    assert!(left(&w, Stuff::Blood) < left(&w, Stuff::Oil) * 0.8);
    wait(&mut w, 40.);
    assert!(w.streams.adrift.is_empty() && w.pools.cells.is_empty());
}

#[test]
fn slag_makes_a_dam_of_itself() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    let before = w.streams.reaches.clone();
    for _ in 0..4 { w.lab_pour(Stuff::Slag, x, y); }
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Clinker));
    wait(&mut w, 1.);
    assert_ne!(w.streams.reaches, before);
    w.audit().unwrap();
}
