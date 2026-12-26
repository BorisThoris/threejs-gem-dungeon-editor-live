use gem_core::{Act, Delver, Ev, Input, Phase, Weapon, World, wield::Hand};

const UP: f32 = -std::f32::consts::FRAC_PI_2;

fn bare() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
    w.player.weapon = Weapon::Sword;
    w
}

fn step(w: &mut World, input: Input) {
    w.step(&Input { aim: input.aim.or(Some(UP)), ..input });
    w.audit().unwrap();
}

#[test]
fn either_hand_attacks_with_the_weapon_assigned_to_it() {
    let mut w = bare();
    assert!(w.equip_in(Hand::Left, Weapon::Knife).is_empty());
    step(&mut w, Input { attack: true, ..Default::default() });
    assert_eq!(w.player.weapon_hand(), Hand::Right);

    for _ in 0..50 {
        if w.player.act != Act::Attack { break; }
        step(&mut w, Input::default());
    }

    let right_ready = w.player.ready_at;
    assert!(right_ready > w.time, "there is still some right-hand recovery");
    step(&mut w, Input { offhand: true, ..Default::default() });
    assert_eq!((w.player.act, w.player.weapon_hand(), w.player.weapon), (Act::Attack, Hand::Left, Weapon::Knife));
    for _ in 0..40 { step(&mut w, Input::default()); }
    let swings: Vec<_> = w.events.iter().filter(|e| e.kind == Ev::Swing).map(|e| e.n as usize).collect();
    assert_eq!(swings, [Weapon::Sword as usize, Weapon::Knife as usize]);
    assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
    assert_eq!(w.player.weapon_in(Hand::Left), Some(Weapon::Knife));
}

#[test]
fn moving_a_weapon_to_an_empty_hand_does_not_make_another_copy() {
    let mut w = bare();
    assert!(w.equip_in(Hand::Left, Weapon::Sword).is_empty());
    assert_eq!(w.player.weapon_in(Hand::Right), None);
    assert_eq!(w.player.weapon_in(Hand::Left), Some(Weapon::Sword));
    step(&mut w, Input { attack: true, ..Default::default() });
    assert_ne!(w.player.act, Act::Attack);
    assert!(w.equip_in(Hand::Right, Weapon::Sword).is_empty());
    assert_eq!(w.player.weapon_in(Hand::Left), None);
    assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
}

#[test]
fn the_two_hands_are_kept_in_the_exact_save_and_checkpoint() {
    let mut w = World::new(7, Delver::ALL[0]);
    w.phase = Phase::Play;
    let primary = w.player.weapon;
    let secondary = if primary == Weapon::Knife { Weapon::Sword } else { Weapon::Knife };
    if !w.player.weapons.contains(&secondary) { w.player.weapons.push(secondary); }
    assert!(w.equip_in(Hand::Left, secondary).is_empty());
    let depth = w.depth;
    let stairs = w.floor.things.iter().find(|t| t.kind == gem_core::map::ThingKind::Stairs).unwrap();
    let (x, y) = (stairs.x, stairs.y);
    let out = stairs.out();
    w.player.gems = 99;
    w.mobs.clear();
    w.lab_stand(x + out.0 * 0.8, y + out.1 * 0.8);
    let aim = Some((-out.1).atan2(-out.0));
    for n in 0..6 { step(&mut w, Input { aim, use_: n == 5, ..Default::default() }); }
    assert_eq!(w.depth, depth + 1);
    let at = |w: &World| [w.player.weapon_in(Hand::Right), w.player.weapon_in(Hand::Left)];
    for text in [w.checkpoint().into(), w.save_exact()] {
        let saved = World::resume(&text).expect("a run with two weapons can be resumed");
        assert_eq!(at(&saved), [Some(primary), Some(secondary)]);
    }
}
