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
fn powder_passes_over_the_heap_but_hits_what_is_in_it() {
    use gem_matter::{V, Zone, plan};
    let mut scene = World::lab(5);
    let (x, y) = (scene.mobs[0].x, scene.mobs[0].y);
    scene.lab_stand(x, y + 1.6);
    assert!(scene.equip(Weapon::Pistol).is_empty());
    scene.mobs[0].since = 1.;
    let eye = scene.player.eyes() - 0.1;
    let m = &scene.mobs[0];
    let (mut parts, mut spare) = (vec![], [vec![], vec![]]);
    m.stand(1., &mut parts, &mut spare);
    let (sum, n) = plan(m.figure()).slots.iter().filter(|s| s.zone == Zone::Heart)
        .fold((V::default(), 0), |(sum, n), s| (sum + parts[s.part as usize].put(s.at), n + 1));
    assert!(n > 0);
    let chest = sum * (1. / n as f32);
    assert!(chest.2 < eye - 0.25, "heap chest at {}, eye at {eye}", chest.2);
    let from = (scene.player.x, scene.player.y);
    let at = (chest.0, chest.1);
    let pitch = (chest.2 - eye).atan2((at.0 - from.0).hypot(at.1 - from.1));

    let mut above = scene.clone();
    above.lab_strikes(from, (x, y), 0., false);
    assert!(above.events.iter().any(|e| e.kind == Ev::Shoot));
    assert!(!above.events.iter().any(|e| e.kind == Ev::Hit), "a level shot passed over the heap");
    scene.lab_strikes(from, at, pitch, false);
    assert!(scene.events.iter().any(|e| e.kind == Ev::Shoot));
    assert!(scene.events.iter().any(|e| e.kind == Ev::Hit), "aimed at {chest:?} from {from:?} at pitch {pitch}");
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

#[test]
fn powder_keeps_its_cover_to_the_side_of_the_sight() {
    use gem_core::wield::Hand;
    use gem_matter::V;
    let aim = -std::f32::consts::FRAC_PI_2;
    for (gun, hand, k) in [(Weapon::Pistol, Hand::Right, 1.), (Weapon::Pistol, Hand::Left, 1.), (Weapon::Blunderbuss, Hand::Right, 1.7)] {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_stand(9.5, 8.5);
        assert!(w.equip_in(hand, gun).is_empty());
        let still = Input { aim: Some(aim), ..Input::default() };
        for _ in 0..45 { w.step(&still); }
        while w.time < w.player.ready_at { w.step(&still); }
        w.step(&Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, ..still });
        for _ in 0..12 {
            if w.events.iter().any(|e| e.kind == Ev::Shoot) { break; }
            w.step(&still);
        }
        assert!(w.events.iter().any(|e| e.kind == Ev::Shoot), "{gun:?} in {hand:?}");
        let eye = V(w.player.x, w.player.y, w.player.z + w.player.eyes());
        let side = if hand == Hand::Right { 1. } else { -1. };
        let target = eye + V(0., -4., 0.);
        for frame in 0..40 {
            let clouds = w.billows();
            let depth: f32 = clouds.iter().map(|b| b.hides(eye, target)).sum();
            assert!(depth < 0.24, "{gun:?} in {hand:?} blocked the sight by {depth} after {frame} steps");
            assert!(clouds.iter().all(|b| (b.at.0 - eye.0) * side > 0.18));
            assert!((clouds.iter().map(|b| b.holds).sum::<f32>() - tuning::flakes::POWDER * k).abs() < 0.001);
            if frame == 10 {
                let b = clouds.iter().max_by(|a, b| a.holds.total_cmp(&b.holds)).unwrap();
                let (from, to) = (b.at + V(0., 2., 0.), b.at - V(0., 2., 0.));
                assert!(b.hides(from, to) > 0.4, "the smoke must still obscure a line through the cloud");
            }
            w.step(&still);
        }
        w.audit().unwrap();
    }

    // A downward shot beside a wall still puts its smoke into the room, including with the eyes lowered.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_stand(2.24, 6.3);
    w.floor.tall = true;
    assert!(w.equip_in(Hand::Left, Weapon::Pistol).is_empty());
    let aim = std::f32::consts::PI;
    let still = Input { aim: Some(aim), pitch: -0.85, low: true, ..Input::default() };
    for _ in 0..45 { w.step(&still); }
    w.step(&Input { offhand: true, ..still });
    for _ in 0..12 {
        if w.events.iter().any(|e| e.kind == Ev::Shoot) { break; }
        w.step(&still);
    }
    assert!(w.events.iter().any(|e| e.kind == Ev::Shoot));
    assert!((w.billows().iter().map(|b| b.holds).sum::<f32>() - tuning::flakes::POWDER).abs() < 0.001);
    for _ in 0..20 {
        for b in w.billows() {
            assert!(w.floor.tile(b.at.0, b.at.1).open(), "{:?}", b.at);
            assert!(b.at.2 >= w.floor.ground_at(b.at.0, b.at.1) && b.at.2 <= w.floor.ceil_at(b.at.0, b.at.1), "{:?}", b.at);
        }
        w.step(&still);
    }
}
