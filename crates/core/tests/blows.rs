//! What kind of blow it is, and what iron makes of each: an edge pays for it, a point looks for the way round, and weight goes
//! through to whatever is underneath.

use gem_core::*;
use gem_matter::bank::{brittle, soaks};
use gem_matter::{Can, Figure, Slot, Stuff, V, Zone, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
/// A guard in plate who cannot die of it, `d` in front of the player and facing them, kept where he is.
fn meet(arm: Weapon, dull: f32, d: f32) -> World {
    let mut w = World::lab(5);
    let m = &mut w.mobs[0];
    (m.clad, m.y, m.py, m.face, m.hp, m.max_hp) = (true, 6., 6., -UP, 90, 90);
    (w.player.weapon, w.player.gear.dull) = (arm, [dull; 5]);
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
fn to(h: f32, d: f32) -> f32 { ((h - (tuning::EYE_H - 0.1)) / d).atan() }
/// Where a part of him is now: the middle of what `of` picks.
fn mid(w: &World, of: impl Fn(&Slot) -> bool) -> V {
    let (mut pose, mut spare) = (vec![], Default::default());
    w.mobs[0].stand(1., &mut pose, &mut spare);
    let (sum, n) = slots().iter().filter(|s| of(s)).fold((V::default(), 0.), |a, s| (a.0 + pose[s.part as usize].put(s.at), a.1 + 1.));
    sum * (1. / n)
}

#[test]
fn survey() {
    for arm in [Weapon::Sword, Weapon::Spear, Weapon::Axe] { for dull in [0., 1.] { for h in [1.5, 1.3, 1.1, 0.9, 0.7, 0.5, 0.3, 0.15] {
        let mut w = meet(arm, dull, 1.2);
        blow(&mut w, UP, to(h, 1.2));
        let z = |z: Zone| left(&w, |s| s.zone == z && !s.worn);
        let n = |e: Ev| w.events.iter().find(|x| x.kind == e).map_or("-".into(), |x| format!("{:.2}/{}", x.n, x.cells));
        println!("{arm:?} {dull} at {h}: iron {:.2} pad {:.2} hp {} head {:.2} torso {:.2} arms {:.2} {:.2} legs {:.2} {:.2} walk {:.2} grip {:.2} clang {} crunch {} skids {}", left(&w, iron), left(&w, |s| s.worn && soaks(s.stuff) > 0.), w.mobs[0].hp - 90, z(Zone::Head), z(Zone::Torso), z(Zone::ArmL), z(Zone::ArmR), z(Zone::LegL), z(Zone::LegR), w.mobs[0].can(Can::Walk), w.mobs[0].can(Can::Grip), n(Ev::Clang), n(Ev::Crunch), n(Ev::Skids));
    } } }
    println!("slots {} worn {} pads {}", slots().len(), slots().iter().filter(|s| s.worn).count(), slots().iter().filter(|s| s.worn && !iron(s)).count());
    let w = meet(Weapon::Spear, 0., 1.2);
    println!("greaves {:?} head {:?} chest {:?} {:?}", mid(&w, |s| iron(s) && s.at.2 < 0.), mid(&w, |s| s.zone == Zone::Head), mid(&w, |s| s.zone == Zone::Heart), brittle(Stuff::Bone));
}
