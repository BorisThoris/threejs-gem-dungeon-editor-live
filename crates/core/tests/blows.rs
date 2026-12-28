//! What kind of blow it is, and what iron makes of each: an edge pays for it, a point looks for the way round, and weight goes
//! through to whatever is underneath.

use gem_core::*;
use gem_matter::{Can, Figure, Slot, Stuff, Zone, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
/// A guard in plate, `d` in front of the player and facing them, kept where he is.
fn meet(arm: Weapon, dull: f32, d: f32) -> World {
    let mut w = World::lab(5);
    let m = &mut w.mobs[0];
    (m.clad, m.y, m.py, m.face) = (true, 6., 6., -UP);
    (w.player.weapon, w.player.gear.dull) = (arm, [dull; Weapon::ALL.len()].into());
    (w.player.x, w.player.y, w.player.px, w.player.py) = (m.x, 6. + d, m.x, 6. + d);
    pin(&mut w, 0.7, UP, 0., false);
    w.events.clear();
    w
}
fn pin(w: &mut World, s: f32, aim: f32, pitch: f32, attack: bool) {
    let at = (w.mobs[0].x, w.mobs[0].y);
    for k in 0..(s * 60.) as u32 {
        w.player.lives = 9;
        if w.mobs[0].mode != Mode::Dead { w.mobs[0].set(Mode::Stagger); (w.mobs[0].timer, w.mobs[0].x, w.mobs[0].y) = (9., at.0, 6.); }
        w.step(&Input { aim: Some(aim), pitch, attack: attack && k == 0, ..Default::default() });
        w.audit().unwrap();
    }
}
/// A tenth of a second of it, or his bones are home again before anybody has counted them.
fn blow(w: &mut World, aim: f32, pitch: f32) { w.player.ready_at = 0.; for k in 0..60 { pin(w, 1. / 60. + 1e-4, aim, pitch, k == 0); if saw(w, Ev::Hit) { return; } } panic!("it never landed"); }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn slots() -> &'static [Slot] { &plan(Figure::Ironhand).slots }
fn left(w: &World, of: impl Fn(&Slot) -> bool) -> f32 { let (mut n, mut all) = (0, 0); for (k, s) in w.mobs[0].body.skin.iter().zip(slots()) { if of(s) { all += 1; n += k.held as u32; } } n as f32 / all as f32 }
fn iron(s: &Slot) -> bool { s.worn && s.stuff == Stuff::Iron }
/// Up or down to `h` on somebody `d` away.
fn to(h: f32, d: f32) -> f32 { ((h - tuning::EYE_H) / d).atan() }
fn legs(w: &World) -> f32 { left(w, |s| matches!(s.zone, Zone::LegL | Zone::LegR) && !s.worn) }
/// One blow at `h` up him.
fn at(arm: Weapon, dull: f32, h: f32) -> World { let mut w = meet(arm, dull, 1.2); blow(&mut w, UP, to(h, 1.2)); w }

#[test]
fn a_point_goes_in_at_a_gap_and_skids_off_the_breastplate() {
    let whole = meet(Weapon::Spear, 0., 1.2).mobs[0].hp;
    let (knee, chest) = (at(Weapon::Spear, 0., 0.45), at(Weapon::Spear, 0., 0.8));
    println!("knee: life {} legs {:.2} iron {:.2}; chest: life {} torso {:.2} iron {:.2}", knee.mobs[0].hp, legs(&knee), left(&knee, iron), chest.mobs[0].hp, left(&chest, |s| s.zone == Zone::Torso && !s.worn), left(&chest, iron));
    assert!(!saw(&knee, Ev::Skids) && !saw(&knee, Ev::Clang) && knee.mobs[0].hp < whole - 1 && knee.mobs[0].can(Can::Walk) < 0.2);
    assert!(saw(&chest, Ev::Skids) && chest.mobs[0].hp >= whole - 1 && chest.mobs[0].can(Can::Walk) == 1.);
    // Most of his iron is still on him either way, but for the greaves with no leg in them: a point is no way to undress anybody.
    assert!(left(&knee, iron) > 0.7 && left(&chest, iron) > 0.85);
    // An edge aimed at the same knee has to go through what is over it.
    assert!(saw(&at(Weapon::Sword, 0., 0.45), Ev::Clang));
}
#[test]
fn a_crate_stops_a_close_point_before_it_reaches_the_knee() {
    let mut w = meet(Weapon::Spear, 0., 1.2);
    let hp = w.mobs[0].hp;
    let id = w.floor.add_thing(gem_core::map::ThingKind::Crate, w.player.x, 6.4, 0).id;
    pin(&mut w, 1., UP, to(0.45, 1.2), true);
    assert!(saw(&w, Ev::Swing));
    assert!(w.prop(id).is_some() || w.floor.things[id].gone, "the crate takes the point");
    assert_eq!(w.mobs[0].hp, hp);
    assert_eq!(w.mobs[0].can(Can::Walk), 1.);
}

#[test]
fn a_sword_gone_blunt_is_a_poor_cutter_and_a_fair_hammer() {
    let (keen, blunt) = (at(Weapon::Sword, 0., 0.5), at(Weapon::Sword, 1., 0.5));
    println!("iron {:.2} and {:.2}, legs {:.2} and {:.2}", left(&keen, iron), left(&blunt, iron), legs(&keen), legs(&blunt));
    assert!(left(&blunt, iron) > left(&keen, iron) + 0.05);
    assert!(saw(&blunt, Ev::Crunch) && !saw(&keen, Ev::Crunch));
    let event = |kind| blunt.events.iter().find(|e| e.kind == kind).unwrap();
    let (ring, crunch) = (event(Ev::Clang), event(Ev::Crunch));
    assert_eq!((ring.x, ring.y, ring.h), (crunch.x, crunch.y, crunch.h));
    assert!(blunt.player.swing.bounces() && blunt.player.swing.back > keen.player.swing.back);
    assert!(blunt.mobs[0].hp >= keen.mobs[0].hp && legs(&blunt) >= legs(&keen), "a keen one is still the better");
}
#[test]
fn a_roof_is_a_hammer_too() {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (3.5, 10.5);
    let i = w.lab_pillar(8.5, 7.5);
    w.lab_guard(12.5, 7.5, true);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (12, 12);
    w.mobs[0].strip(&[]);
    // A bomb brings it down, and he is under the first of it.
    let b = w.floor.add_thing(gem_core::map::ThingKind::Bomb, 7.5, 7.5, 0);
    (b.on, b.t) = (true, 0.01);
    // The grains of it strike whoever they meet, and that may be a moment before the first of them is on the floor, or after.
    let (mut fell, mut crunched, mut left_to_go) = (false, false, 120);
    while !(fell && crunched) && left_to_go > 0 { w.mobs[0].set(Mode::Stagger); if let Some(f) = w.building.falls.iter().min_by(|a, b| a.at.total_cmp(&b.at)) { (w.mobs[0].x, w.mobs[0].y) = (f.x, f.y); } w.events.clear(); w.step(&Input::default()); w.audit().unwrap(); fell |= saw(&w, Ev::RoofFall); crunched |= saw(&w, Ev::Crunch); if fell { left_to_go -= 1; } }
    let n = |e: Ev| w.events.iter().find(|x| x.kind == e).map(|x| (x.n, x.cells));
    println!("clang {:?} crunch {:?}, iron {:.2}, head {:.2}, life {}", n(Ev::Clang), n(Ev::Crunch), left(&w, iron), left(&w, |s| s.zone == Zone::Head && !s.worn), w.mobs[0].hp);
    assert!(w.floor.things[i].gone && crunched && left(&w, iron) > 0.95);
}
