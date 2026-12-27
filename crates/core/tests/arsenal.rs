//! A carried load has exactly one owner, through the wind-up, flight, landing and resume.
use gem_core::*;
use gem_core::map::MobKind;
use gem_matter::Figure;
use Weapon::*;
const UP: f32 = -std::f32::consts::FRAC_PI_2;
fn bay(weapon: Weapon) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face, p.weapon, p.lamp_up, p.charges) = (9.5, 8.5, 9.5, 8.5, UP, weapon, false, 4);
    if !p.weapons.contains(&weapon) { p.weapons.push(weapon); }
    w
}
fn tick(w: &mut World, input: Input) {
    w.events.clear();
    w.step(&Input { aim: Some(UP), ..input });
    w.audit().unwrap();
}
fn wait(w: &mut World, n: usize) { for _ in 0..n { tick(w, Input::default()); } }
fn bench(w: &mut World, bench: u8) { tick(w, Input { bench, ..Default::default() }); }
fn again(w: &World) -> World {
    let bytes = w.save_pack();
    let copy = World::save_unpack(&bytes).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!(copy.player.arms, w.player.arms);
    copy
}
#[test]
fn the_bailiff_pays_when_the_chamber_closes() {
    let mut w = bay(Bailiff);
    bench(&mut w, 16);
    wait(&mut w, 30);
    assert!(w.player.arms.load > 0.);
    let mut other = again(&w);
    tick(&mut other, Input { kick: true, ..Default::default() });
    wait(&mut other, 80);
    assert_eq!((other.player.charges, other.player.arms.loaded), (4, 0));
    wait(&mut w, 45);
    assert_eq!((w.player.charges, w.player.arms.loaded), (3, 1));
    bench(&mut w, 16);
    wait(&mut w, 74);
    assert_eq!((w.player.charges, w.player.arms.loaded), (2, 2));
    for _ in 0..90 { tick(&mut w, Input { attack: true, ..Default::default() }); }
    assert_eq!((w.player.charges, w.player.arms.loaded), (2, 1));
}
#[test]
fn crossbow_loads_once_and_only_fires_on_a_new_press() {
    let mut w = bay(Crossbow);
    assert!(Crossbow.needs_both_hands());
    assert!(!w.player.can_parry());
    w.player.arms.arrows = 2;
    let press = Input { attack: true, ..Default::default() };
    tick(&mut w, press);
    wait(&mut w, 20);
    assert!(w.player.arms.load > 0.);
    let mut interrupted = again(&w);
    tick(&mut interrupted, Input { kick: true, ..Default::default() });
    wait(&mut interrupted, 120);
    assert!(!interrupted.player.crossbow_loaded());
    assert_eq!(interrupted.player.arms.arrows, 2);

    tick(&mut w, press); // A click during the loading stroke is ignored.
    for _ in 0..100 { tick(&mut w, press); }
    assert!(w.player.crossbow_loaded());
    assert_eq!(w.player.arms.arrows, 2);
    assert_eq!(w.player.charges, 4);
    assert!(w.shafts().is_empty());

    let mut loaded = again(&w);
    wait(&mut loaded, 1);
    tick(&mut loaded, press);
    for _ in 0..10 {
        if !loaded.shafts().is_empty() { break; }
        tick(&mut loaded, press);
    }
    assert_eq!(loaded.shafts().len(), 1);
    assert_eq!(loaded.shafts()[0].figure(), Figure::CrossbowBolt);
    let releases: Vec<_> = loaded.events.iter().filter_map(|e| e.shaft_release()).collect();
    assert_eq!(releases, [(0, Crossbow)]);
    assert!(loaded.events.iter().all(|e| e.bow_release().is_none()));
    assert_eq!(loaded.player.arms.arrows, 1);
    assert_eq!(loaded.player.charges, 4);
    assert!(!loaded.player.crossbow_loaded());
    assert_eq!(again(&loaded).shafts()[0].figure(), Figure::CrossbowBolt);
}

#[test]
fn let_down_or_release_one_shaft() {
    let mut w = bay(Bow);
    w.player.arms.arrows = 2;
    for _ in 0..42 { tick(&mut w, Input { attack: true, ..Default::default() }); }
    assert!(w.player.arms.draw > 0.8);
    let mut other = again(&w);
    tick(&mut other, Input { kick: true, ..Default::default() });
    wait(&mut other, 60);
    assert_eq!((other.player.arms.arrows, other.shafts().len()), (2, 0));
    for _ in 0..30 { wait(&mut w, 1); if !w.shafts().is_empty() { break; } }
    assert_eq!((w.player.arms.arrows, w.shafts().len()), (1, 1));
    let mut copy = again(&w);
    for now in [&mut w, &mut copy] {
        wait(now, 100);
        assert!(now.shafts().is_empty());
        assert_eq!(now.lost.iter().filter(|l| l.figure == Figure::Arrow).count(), 1);
    }
    assert_eq!(w.save_differs(&copy), None);
}
#[test]
fn a_head_that_took_hold_turns_the_same_piece() {
    let mut w = bay(Maul);
    let id = w.lab_piece(Figure::Roundstone, 9.5, 7.1, 0.);
    for n in 0..120 { tick(&mut w, Input { heavy: n == 0, pitch: -0.75, ..Default::default() }); }
    assert!(w.player.arms.wedged);
    assert_eq!(w.player.arms.anchor, id);
    let mut copy = again(&w);
    for (now, push) in [(&mut w, true), (&mut copy, false)] {
        now.events.clear();
        tick(now, Input { attack: !push, kick: push, ..Default::default() });
        assert!(!now.player.arms.wedged);
        let lever = now.events.iter().find(|e| e.levered_piece()).expect("the tool levered its piece");
        assert_eq!(lever.swinging_seat(), Some(0));
        assert!(!lever.charged_swing());
        let l = now.lost.iter().find(|l| l.id == id).unwrap();
        assert!(if push { l.v.1 < -0.1 } else { l.v.2 > 0.1 }, "{:?}", l.v);
    }
}
#[test]
fn one_outfit_per_departure() {
    for kit in 20..=30 {
        let mut w = World::new(7, Delver::Vagrant);
        assert!(w.outfitter());
        bench(&mut w, kit);
        let mut w = again(&w);
        assert_eq!(w.player.arms.kit, kit);
        assert!(w.player.weapons.contains(&w.player.weapon));
        let before = w.player.weapons.clone();
        bench(&mut w, 20 + (kit - 19) % 11);
        assert_eq!(before, w.player.weapons);
        assert_eq!(w.player.arms.kit, kit);
    }
}
#[test]
fn a_bad_head_is_refused_before_any_picture_or_menu() {
    let mut w = bay(Bow);
    w.player.arms.head = 9;
    assert!(w.audit().is_err());
    assert!(World::save_unpack(&w.save_pack()).0.is_none());
}
#[test]
fn the_surveyor_loses_its_rest_with_the_table() {
    let mut w = bay(Surveyor);
    let id = w.floor.add_thing(gem_core::map::ThingKind::Table, 10.1, 7.7, 0).id;
    assert!(w.surveyor_rest());
    tick(&mut w, Input { attack: true, ..Default::default() });
    assert!(w.player.arms.steadied);
    w.floor.things[id].gone = true;
    wait(&mut w, 1);
    assert!(!w.player.arms.steadied);
    wait(&mut w, 55);
    assert_eq!(w.player.charges, 3);
}
#[test]
fn a_low_roof_checks_the_maul_before_it_can_take_hold() {
    let mut w = bay(Maul);
    w.lab_piece(Figure::Roundstone, 9.5, 7.1, 0.);
    let i = w.floor.idx(w.player.x, w.player.y);
    w.floor.ceil[i] = 1.9;
    for n in 0..55 { tick(&mut w, Input { heavy: n == 0, pitch: -0.75, ..Default::default() }); }
    assert!(w.notice.contains("ceiling"), "{}", w.notice);
    assert!(!w.player.arms.wedged);
}
#[test]
fn a_gun_never_spends_both_powder_and_ether() {
    for (powder, keep, after) in [(0, true, (0, 40.)), (0, false, (0, 32.)), (1, false, (0, 40.))] {
        let mut w = bay(Pistol);
        (w.player.charges, w.player.ether, w.player.arms.conserve) = (powder, 40., keep);
        tick(&mut w, Input { attack: true, ..Default::default() });
        wait(&mut w, 15);
        assert_eq!((w.player.charges, w.player.ether), after);
    }
}
#[test]
fn a_floor_remembers_consumed_loads_and_the_one_contract() {
    let mut w = World::new(91, Delver::Vagrant);
    bench(&mut w, 21);
    w.player.arms.arrows -= 1;
    w.player.arms.bulbs[0] = 0;
    let copy = World::resume(&w.checkpoint_now()).unwrap();
    let a = &copy.player.arms;
    assert_eq!((a.kit, a.arrows, a.bulbs[0], copy.player.weapon), (21, 5, 0, Bow));
    assert!(!copy.outfitter());
}
#[test]
fn the_high_bits_of_a_tape_are_independent() {
    for bench in [0, 1, 12, 21, 57, 78, 95, 255] {
        for (jump, low) in [(false, false), (true, false), (false, true), (true, true)] {
            let i = Input { bench, heavy: true, slot: 16, toss: true, power: true, jump, low, offhand_draw: !jump, ..Default::default() };
            let o = gem_core::tape::Given::from(&i).input();
            assert_eq!((o.bench, o.heavy, o.slot, o.toss, o.power, o.jump, o.low, o.offhand_draw), (bench, true, 16, true, true, jump, low, !jump));
        }
    }
}
#[test]
fn stand_a_shield_and_take_back_the_same_one() {
    let mut w = bay(Spear);
    w.player.kits = 1;
    w.lab_shield(None);
    let n = w.player.gear.shield.as_ref().unwrap().left;
    bench(&mut w, 31);
    assert_eq!(w.player.kits, 0);
    assert!(w.player.gear.shield.is_none());
    let mut copy = again(&w);
    wait(&mut copy, 25);
    assert!(copy.lost.iter().any(|l| l.figure == Figure::Shield && l.at.2 > 0.8 && l.rests));
    bench(&mut copy, 31);
    assert_eq!(copy.player.gear.shield.as_ref().unwrap().left, n);
    assert!(!copy.lost.iter().any(|l| l.figure == Figure::Shield));
}
#[test]
fn the_early_backstep_never_leaves_a_paid_hit() {
    let mut w = bay(Greatsword);
    tick(&mut w, Input { heavy: true, ..Default::default() });
    wait(&mut w, 4);
    tick(&mut w, Input { kick: true, ..Default::default() });
    assert!(w.player.ready_at > w.time);
    for _ in 0..60 {
        wait(&mut w, 1);
        assert!(w.events.iter().all(|e| !matches!(e.kind, Ev::Swing | Ev::Kick)));
    }
}
#[test]
fn a_bulb_is_spent_only_on_the_shot_it_travels_with() {
    let mut w = bay(Caster);
    w.player.arms.head = 3;
    tick(&mut w, Input { attack: true, ..Default::default() });
    wait(&mut w, 12);
    assert_eq!((w.player.charges, w.shafts().len()), (4, 0));
    w.player.arms.bulbs[0] = 1;
    tick(&mut w, Input { attack: true, ..Default::default() });
    wait(&mut w, 8);
    assert_eq!((w.player.charges, w.player.arms.bulbs[0], w.shafts().len()), (3, 0, 1));
    let mut copy = again(&w);
    for now in [&mut w, &mut copy] { wait(now, 60); assert!(now.shafts().is_empty()); }
    assert_eq!(w.save_differs(&copy), None);
}
#[test]
fn the_ram_moves_one_paid_load_out_of_the_hand() {
    let mut w = bay(Ram);
    w.player.arms.stone = true;
    tick(&mut w, Input { attack: true, ..Default::default() });
    wait(&mut w, 17);
    assert_eq!((w.player.charges, w.player.arms.stone), (3, false));
    let stones = w.lost.iter().filter(|l| l.figure == Figure::Roundstone).collect::<Vec<_>>();
    assert_eq!(stones.len(), 1);
    assert!(stones[0].v.1 < 0.);
}
#[test]
fn no_melee_follow_through_reaches_a_guard_through_a_crate() {
    use gem_core::map::ThingKind;
    let mut w = bay(Greatsword);
    w.floor.add_thing(ThingKind::Crate, 9.5, 7.5, 0);
    w.lab_guard(9.5, 6.8, false);
    let g = w.mobs.last_mut().unwrap();
    g.set(Mode::Stagger);
    g.timer = 40.;
    let hp = g.hp;
    tick(&mut w, Input { attack: true, ..Default::default() });
    wait(&mut w, 20);
    assert_eq!(w.mobs[0].hp, hp);
    assert!(w.player.ready_at > w.time);
}

#[test]
fn the_last_bulb_flies_while_the_next_arrow_is_plain() {
    let mut w = bay(Bow);
    w.player.arms.arrows = 2;
    w.player.arms.bulbs[0] = 1;
    w.player.arms.head = 3;
    tick(&mut w, Input { attack: true, ..Default::default() });
    for _ in 0..30 { wait(&mut w, 1); if !w.shafts().is_empty() { break; } }
    assert_eq!((w.shafts()[0].head, w.player.arms.head, w.player.arms.bulbs[0]), (3, 0, 0));
}

/// A gun that is loaded goes off, into whoever is in the sights. One that is not clicks or loads, and says so.
#[test]
fn every_gun_fires_when_it_is_loaded_and_says_why_when_it_is_not() {
    let guard = |w: &mut World| { w.lab_guard(9.5, 4.5, false); let g = w.mobs.last_mut().unwrap(); g.set(Mode::Stagger); (g.timer, g.hp, g.max_hp) = (40., 40, 40); };
    let fires = |w: &mut World| { let (mut shot, mut hit) = (false, false); for n in 0..120 { tick(w, Input { attack: n == 0, ..Default::default() }); for e in &w.events { shot |= e.kind == Ev::Shoot; hit |= e.kind == Ev::Hit; } } (shot, hit) };
    for gun in [Bailiff, Surveyor, Ram, Caster, Pistol] {
        let mut w = bay(gun);
        guard(&mut w);
        let a = &mut w.player.arms;
        (a.loaded, a.stone, a.head, a.bulbs) = (2 * (gun == Bailiff) as u8, gun == Ram, 3 * (gun == Caster) as u8, [(gun == Caster) as u8, 0, 0]);
        if gun == Surveyor { w.floor.add_thing(gem_core::map::ThingKind::Table, 10.3, 7.9, 0); assert!(w.shot_strays() < 1.); }
        assert!(w.player.supplied(), "{gun:?}");
        assert_eq!(fires(&mut w), (true, true), "{gun:?}, loaded");
        // The same with powder in the purse and nothing in the gun, and with no powder at all.
        for powder in [4, 0] {
            let mut w = bay(gun);
            guard(&mut w);
            (w.player.charges, w.player.ether) = (powder, 0.);
            if w.player.supplied() { assert!(powder > 0 && matches!(gun, Surveyor | Pistol)); continue; }
            tick(&mut w, Input { attack: true, ..Default::default() });
            assert!(!w.notice.is_empty() && w.notice_at == w.time, "{gun:?} with {powder} says nothing");
            assert!(w.player.arms.load > 0. || w.events.iter().any(|e| e.kind == Ev::DryFire), "{gun:?} with {powder} is not heard");
            assert_eq!(w.player.weapon.info().balls == 0, powder == 0, "{gun:?}: without powder a blade comes to hand");
        }
    }
    // With no rest to lay it on the long gun goes wide, and the sights are told.
    assert!(bay(Surveyor).shot_strays() > 5.);
}

/// Whoever clicks on at the length of a spear strikes with every click, and not with every other one.
#[test]
fn a_spear_clicked_on_at_its_length_strikes_every_time() {
    let mut w = bay(Spear);
    w.lab_guard(9.5, 5.8, false);
    let mut hits = 0;
    for _ in 0..3 {
        let g = &mut w.mobs[0];
        g.set(Mode::Stagger);
        (g.x, g.y, g.px, g.py, g.timer, g.hp, g.max_hp) = (9.5, 5.8, 9.5, 5.8, 40., 40, 40);
        let mut met = false;
        for n in 0..90 { tick(&mut w, Input { attack: n == 0, ..Default::default() }); met |= w.events.iter().any(|e| e.kind == Ev::Hit); if n > 0 && w.time >= w.player.ready_at { break; } }
        hits += met as u8;
    }
    assert_eq!((hits, w.player.arms.beat), (3, 3));
}

#[test]
fn the_courtyard_fitting_requires_marek_and_survives_a_save() {
    let mut w = World::above(5, Delver::Vagrant);
    bench(&mut w, 25);
    assert_eq!(w.player.arms.kit, 0);
    let at = w.floor.fitting_stand();
    let counter = w.floor.fitting_counter();
    w.lab_stand(at.0 + 1.6, at.1);
    let yaw = (at.1 - w.player.y).atan2(at.0 - w.player.x);
    w.step(&Input { aim: Some(yaw), use_: true, ..Default::default() });
    w.audit().unwrap();
    assert!(w.notice.contains("Marek") && w.notice.contains("outfit"));
    assert!(w.looking_at_outfitter());
    assert_eq!(w.player.arms.kit, 0);
    bench(&mut w, 25);
    assert_eq!(w.player.weapon, Spear);
    assert!(w.player.gear.shield.is_some());
    assert!(w.events.iter().any(|e| e.kind == Ev::Outfit && (e.x, e.y) == counter));
    let mut w = again(&w);
    assert!(w.mobs.iter().any(|m| m.kind == MobKind::Outfitter));
    wait(&mut w, 125);
    assert!(w.fitting_near());
    bench(&mut w, 20);
    assert_eq!(w.player.arms.kit, 25);
    assert!(!w.events.iter().any(|e| e.kind == Ev::Outfit));
}

#[test]
fn receiving_the_bellbreaker_outfit_puts_both_hands_on_the_greatsword() {
    let mut w = World::above(5, Delver::Vagrant);
    let (x, y) = w.floor.fitting_stand();
    w.lab_stand(x + 1.6, y);
    w.player.lamp_up = true;
    bench(&mut w, 22);
    assert_eq!(w.player.weapon, Greatsword);
    assert!(w.player.has_two_handed_weapon() && !w.player.lamp_up && !w.player.rests_two_handed_weapon());
}

#[test]
fn an_old_courtyard_gains_one_outfitter_and_keeps_its_people() {
    let mut w = World::above(5, Delver::Vagrant);
    let counter = w.floor.fitting_counter();
    w.mobs.retain(|m| m.kind != MobKind::Outfitter);
    let residents: Vec<_> = w.mobs.iter().map(|m| (m.id, m.kind)).collect();
    let last = w.floor.things.iter().position(|t| (t.x, t.y) == counter).unwrap();
    for t in &w.floor.things[last..] {
        let i = w.floor.idx(t.x, t.y);
        w.floor.flags[i] &= !(gem_core::map::SOLID | gem_core::map::ROUND);
    }
    w.floor.things.truncate(last);
    // The old layout has no indices cached from the newer courtyard.
    w.snow = Default::default();
    w.leaves = Default::default();
    w.building = Default::default();
    w.icehouse = Default::default();
    w.drift = Default::default();
    let roof = w.floor.ceil_at(counter.0, counter.1);
    for i in 0..w.floor.tiles.len() {
        if w.floor.room_at[i] == gem_core::land::Spot::Yard as i16 && w.floor.ceil[i] == roof {
            w.floor.ceil[i] = gem_core::land::SKY;
            w.floor.over[i] = 0.;
        }
    }
    let w = again(&w);
    assert!(residents.iter().all(|&(id, kind)| w.mobs.iter().any(|m| (m.id, m.kind) == (id, kind))));
    assert_eq!(w.mobs.iter().filter(|m| m.kind == MobKind::Outfitter).count(), 1);
    assert_eq!(w.floor.fitting_counter(), counter);
    assert!(!w.floor.under_sky(counter.0, counter.1));
    assert_eq!(w.building.rests.iter().filter(|r| matches!(r.on, gem_core::support::On::Thing(i) if i >= last)).count(), 4);
    let w = again(&w);
    assert_eq!(w.mobs.iter().filter(|m| m.kind == MobKind::Outfitter).count(), 1);
    assert_eq!(w.floor.things.iter().filter(|t| (t.x, t.y) == counter).count(), 1);
}

#[test]
fn a_full_draw_leaves_the_arrow_in_the_moving_body() {
    let mut w = bay(Bow);
    w.player.arms.arrows = 2;
    let id = w.lab_guard(9.5, 5.2, false);
    let freeze = |w: &mut World| {
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        m.set(Mode::Stagger);
        (m.hp, m.max_hp, m.timer) = (40, 40, 4.);
    };
    let pitch = 0.;
    for _ in 0..55 {
        freeze(&mut w);
        tick(&mut w, Input { attack: true, pitch, ..Default::default() });
    }
    assert!(w.player.arms.draw > 0.95);
    // Keep the guard’s pose, using a soft target to test embedding and movement.
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.body = gem_core::ether::Body::whole(m.figure());
    for s in &mut m.body.skin { s.stuff = gem_matter::Stuff::Flesh; }
    for _ in 0..10 {
        tick(&mut w, Input { pitch, ..Default::default() });
        if w.shafts().first().is_some() { break; }
    }
    assert!(w.shafts()[0].v.len() >= 33.);
    let mut hit = None;
    for _ in 0..14 {
        tick(&mut w, Input { pitch, ..Default::default() });
        hit = hit.or_else(|| w.events.iter().find(|e| e.kind == Ev::Hit).copied());
    }
    let hit = hit.expect("the arrow hit the guard");
    assert_eq!(hit.impact_seat(), Some(0));
    assert!(!hit.shielded_impact());
    let arrow = |w: &World| {
        let l = w.lost.iter().find(|l| l.figure == Figure::Arrow).expect("a shaft after the hit");
        assert!(l.rests && l.at.2 > 0.45, "the shaft stays lodged: {:?}", l.at);
        let m = w.mobs.iter().find(|m| m.id == id).unwrap();
        let mut parts = vec![];
        m.stand(1., &mut parts, &mut [vec![], vec![]]);
        let tip = l.parts[0].put(gem_matter::V(0., 0., gem_matter::hands::SHAFT));
        assert!(gem_matter::plan(m.figure()).slots.iter().zip(&m.body.skin).any(|(slot, s)| {
            s.held && (parts[slot.part as usize].put(slot.at) - tip).len() < 0.18
        }), "tip {tip:?} follows the moved pose");
        l.at
    };
    let before = arrow(&w);
    let mut resumed = again(&w);
    for _ in 0..8 {
        for w in [&mut w, &mut resumed] { tick(w, Input { pitch, ..Default::default() }); }
    }
    let after = arrow(&w);
    assert!((after - before).len() > 0.05);
    assert_eq!(after, arrow(&resumed));
}

#[test]
fn a_point_stays_in_timber_and_is_recovered_once() {
    let mut w = bay(Bow);
    w.player.arms.arrows = 2;
    let id = w.floor.add_thing(gem_core::map::ThingKind::Crate, 9.5, 6.5, 0).id;
    for _ in 0..24 { tick(&mut w, Input { attack: true, pitch: -0.3, ..Default::default() }); }
    for _ in 0..26 { tick(&mut w, Input { pitch: -0.3, ..Default::default() }); }
    assert!(!w.floor.things[id].gone);
    let arrow = w.lost.iter().find(|l| l.figure == Figure::Arrow).expect("a shaft in the wood");
    assert!(arrow.rests && arrow.at.2 > 0.25, "{:?}", arrow.at);
    (w.player.y, w.player.py) = (7.5, 7.5);
    for _ in 0..2 { tick(&mut w, Input { use_: true, pitch: -0.3, ..Default::default() }); }
    assert_eq!(w.player.arms.arrows, 2);
    assert!(!w.lost.iter().any(|l| l.figure == Figure::Arrow));
}

#[test]
fn the_bow_waits_for_a_new_press_after_letting_down() {
    let mut w = bay(Bow);
    w.player.arms.arrows = 2;
    let pull = Input { attack: true, combat: true, ..Input::default() };
    for _ in 0..42 { tick(&mut w, pull); }
    assert!(w.player.arms.draw > 0.8);
    tick(&mut w, Input { kick: true, ..pull });
    w = again(&w);
    for _ in 0..30 { tick(&mut w, pull); }
    assert_eq!(w.player.arms.draw, 0., "the cancelled press is still down");
    wait(&mut w, 24);
    assert_eq!((w.player.arms.arrows, w.shafts().len()), (2, 0));
    for _ in 0..42 { tick(&mut w, pull); }
    let mut loose = None;
    for _ in 0..11 {
        tick(&mut w, Input::default());
        loose = loose.or_else(|| w.events.iter().find_map(|e| e.bow_release()));
    }
    assert_eq!((w.player.arms.arrows, w.shafts().len()), (1, 1));
    let (seat, draw) = loose.expect("the shot reports its draw");
    assert_eq!(seat, 0);
    assert!(draw > 0.8);
}

#[test]
fn the_arrow_can_fly_over_a_crate_and_still_strike_the_pillar_beyond_it() {
    use gem_core::map::ThingKind;
    let mut w = bay(Bow);
    for thing in &mut w.floor.things { thing.gone = true; }
    w.player.arms.arrows = 2;
    let low = w.floor.add_thing(ThingKind::Crate, 9.5, 6.5, 0).id;
    let behind = w.floor.add_thing(ThingKind::Pillar, 9.5, 4.5, 0).id;
    let shoot = |w: &mut World, pitch| {
        for _ in 0..55 { tick(w, Input { attack: true, pitch, ..Input::default() }); }
        for _ in 0..23 { tick(w, Input { pitch, ..Input::default() }); }
        assert!(w.shafts().is_empty());
    };
    shoot(&mut w, 0.14);
    assert!(w.prop(low).is_none() && !w.floor.things[low].gone, "the shaft cleared the top");
    assert!(w.prop(behind).is_some(), "the shaft kept going into the pillar");
    let arrow = w.lost.iter().find(|l| l.figure == Figure::Arrow).expect("a shaft after the pillar");
    assert!(!arrow.rests && arrow.v.1 > 0., "stone turns the shaft away: {:?}, resting {}", arrow.v, arrow.rests);
    wait(&mut w, 30);
    shoot(&mut w, -0.3);
    let crate_body = &w.prop(low).expect("lowering the shot hits the wood").body;
    assert!(!w.floor.things[low].gone && crate_body.left as usize * 10 >= gem_matter::plan(Figure::Crate).slots.len() * 9,
        "an arrow takes a small bite from the board");
    assert!(w.lost.iter().any(|l| l.figure == Figure::Arrow && l.rests && l.at.2 > 0.2 && l.at.1 > 6.5), "the shaft holds in the crate");
}

#[test]
fn an_empty_bow_needs_an_arrow_and_a_new_press() {
    let mut w = bay(Bow);
    w.player.arms.arrows = 0;
    let pull = Input { attack: true, ..Input::default() };
    tick(&mut w, pull);
    assert_eq!(w.player.arms.draw, 0., "the string stays at rest without a shaft");
    assert!(w.notice.contains("No shafts"));
    w.player.arms.arrows = 1;
    for _ in 0..45 { tick(&mut w, pull); }
    assert_eq!(w.player.arms.draw, 0., "finding a shaft does not resume the old press");
    wait(&mut w, 1);
    for _ in 0..45 { tick(&mut w, pull); }
    assert!(w.player.arms.draw > 0.8);
    wait(&mut w, 10);
    assert_eq!((w.player.arms.arrows, w.shafts().len()), (0, 1));
}
