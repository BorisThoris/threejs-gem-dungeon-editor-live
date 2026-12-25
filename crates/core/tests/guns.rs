//! What a gun does, on a floor small enough to reason about.

use gem_core::map::{MobKind, ThingKind};
use gem_core::*;

/// A quiet run with one Bonehand standing `d` in front of the player.
fn range(d: f32) -> World {
    for seed in 0..200 {
        let mut w = World::new(seed, Delver::ALL[0]);
        let (x, y) = w.floor.start;
        let Some(a) = (0..16).map(|k| k as f32 * std::f32::consts::FRAC_PI_8).find(|a| nav::ray(&w.floor, x, y, *a, 9.) > d + 0.8) else { continue };
        let mut m = w.mobs.iter().find(|m| m.kind == MobKind::Bonehand).cloned().unwrap_or_else(|| panic!("seed {seed} has no Bonehand"));
        (m.x, m.y, m.px, m.py) = (x + a.cos() * d, y + a.sin() * d, x + a.cos() * d, y + a.sin() * d);
        m.set(Mode::Idle);
        w.mobs = vec![m];
        w.floor.things.retain(|t| !t.solid);
        for (i, t) in w.floor.things.iter_mut().enumerate() { t.id = i; }
        w.player.face = a;
        w.events.clear();
        return w;
    }
    panic!("no floor starts in the open")
}
fn pull(w: &mut World, weapon: Weapon, aim: f32) -> Vec<Ev> {
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    w.equip(weapon);
    w.player.ready_at = 0.;
    w.step(&Input { attack: true, aim: Some(aim), ..Default::default() });
    for _ in 0..8 { w.step(&Input { aim: Some(aim), ..Default::default() }); }
    w.events.iter().map(|e| e.kind).collect()
}

#[test]
fn a_ball_goes_where_it_is_pointed() {
    let mut w = range(4.);
    let a = w.player.face;
    let ev = pull(&mut w, Weapon::Pistol, a);
    assert!(ev.contains(&Ev::Shoot) && ev.contains(&Ev::Hit), "{ev:?}");
    assert_eq!(w.player.charges, tuning::CHARGES_START - 1);

    let mut w = range(4.);
    let a = w.player.face + 0.5;
    let ev = pull(&mut w, Weapon::Pistol, a);
    assert!(ev.contains(&Ev::Shoot) && !ev.contains(&Ev::Hit), "{ev:?}");
}

#[test]
fn an_empty_gun_clicks_and_gives_way_to_the_sword() {
    let mut w = range(4.);
    w.player.charges = 0;
    let a = w.player.face;
    let ev = pull(&mut w, Weapon::Pistol, a);
    assert!(ev.contains(&Ev::DryFire) && !ev.contains(&Ev::Shoot), "{ev:?}");
    assert_eq!(w.player.weapon, Weapon::Sword);
}

#[test]
fn the_warden_hears_a_shot_it_could_not_have_heard_as_a_step() {
    assert!(Weapon::Pistol.info().noise > 2. * tuning::noise::SPRINT);
}

#[test]
fn use_acts_on_what_is_looked_at() {
    let mut w = range(4.);
    w.mobs.clear();
    (w.floor.things, w.floor.made) = Default::default();
    let (x, y, a) = (w.player.x, w.player.y, w.player.face);
    let gem = w.floor.add_thing(ThingKind::Gem, x + a.cos(), y + a.sin(), 0).id;
    w.floor.add_thing(ThingKind::Key, x - a.cos() * 0.8, y - a.sin() * 0.8, 0);
    w.step(&Input { aim: Some(a), ..Default::default() });
    assert_eq!(w.prompt.as_ref().map(|p| p.text.as_str()), Some("Take the gem"));
    w.step(&Input { aim: Some(a), use_: true, ..Default::default() });
    assert!(w.floor.things[gem].gone && w.player.keys == 0);
    w.step(&Input { aim: Some(a), ..Default::default() });
    assert!(w.prompt.is_none(), "the key behind is not on offer: {:?}", w.prompt);
}
