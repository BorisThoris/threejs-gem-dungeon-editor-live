//! A kick is a push and nothing else: who goes how far is a matter of weight, and what hurts is what they meet.

use gem_core::kick::{carries, shares, stopped};
use gem_core::map::*;
use gem_core::state::*;
use gem_core::tuning::{DT, kick};
use gem_core::{World, tape};
use gem_matter::Stuff;

const UP: f32 = -std::f32::consts::FRAC_PI_2;

/// The lab with nobody in it, and the player where there are six tiles of floor before them.
fn room() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone |= is_breakable(t.kind); }
    put(&mut w, 9.5, 10.5);
    (w.player.face, w.player.safe_until, w.player.lives) = (UP, 0., 9);
    w
}
fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy, p.stood) = (x, y, x, y, 0., 0., (x, y)); }
fn step(w: &mut World, i: Input) { w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); }
fn go(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as u32 { step(w, Input::default()); } }
/// Somebody there who has nothing in mind yet.
fn stands(w: &mut World, k: MobKind, clad: bool, x: f32, y: f32) -> u32 {
    let id = if k == MobKind::Bonehand { w.lab_guard(x, y, clad) } else { w.lab_beast(k, x, y) };
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.set(Mode::Stagger);
    (m.timer, m.face) = (0.4, -UP);
    id
}
fn of(w: &World, id: u32) -> &Mob { w.mobs.iter().find(|m| m.id == id).expect("still there") }
fn kicked(w: &mut World) { step(w, Input { kick: true, ..Default::default() }); }
fn heard(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }

#[test]
fn the_two_share_a_kick_out_by_what_they_weigh() {
    let (a, b) = shares(10., 3000., 3000.);
    assert_eq!((a, b), (5., 5.));
    let (light, heavy) = (shares(10., 3000., 100.), shares(10., 3000., 30000.));
    assert!(light.0 > 9. && light.1 < 1. && heavy.0 < 1. && heavy.1 > 9.);
    assert_eq!(shares(10., 3000., f32::INFINITY), (0., 10.));
    assert!(carries(8.) > carries(4.) * 3.9);
}

#[test]
fn the_lighter_flies_and_the_heavier_sends_the_kicker_back() {
    let far = |k: MobKind, clad: bool| {
        let mut w = room();
        let id = stands(&mut w, k, clad, 9.5, 9.4);
        let (hp, heft) = (of(&w, id).hp, of(&w, id).heft());
        kicked(&mut w);
        let mut most = 0f32;
        let mut back = 0f32;
        for _ in 0..50 { step(&mut w, Input::default()); if let Some(m) = w.mobs.iter().find(|m| m.id == id) { most = most.max(9.4 - m.y); } back = back.max(w.player.y - 10.5); }
        println!("{k:?} {clad} of {heft:.0}: {most:.2} tiles, the kicker of {:.0} {back:.2}", w.player.heft(w.delver));
        // Six tiles of open floor: nothing to be hurt by but the boot.
        if most < 5. { assert_eq!(of(&w, id).hp, hp, "{k:?} is hurt by the boot itself"); }
        (heft, most, back)
    };
    let all = [far(MobKind::Rat, false), far(MobKind::Bonehand, false), far(MobKind::Bonehand, true), far(MobKind::Golem, false), far(MobKind::Warden, false)];
    for p in all.windows(2) { assert!(p[0].1 > p[1].1 && p[0].2 <= p[1].2 + 0.02, "{all:?}"); }
    assert!(all[0].1 > 3. && all[1].1 > 1.5 && all[3].1 < 0.8 && all[4].1 < 0.2, "{all:?}");
    assert!(all[1].2 < 0.15 && all[3].2 > 0.2 && all[4].2 > 0.2, "{all:?}");
}

#[test]
fn a_wall_hurts_whoever_is_kicked_against_it() {
    let harm = |gap: f32| {
        let mut w = room();
        // The north wall of the lab.
        let y = 2. + gap;
        put(&mut w, 9.5, y + 1.1);
        let id = stands(&mut w, MobKind::Bonehand, false, 9.5, y);
        let hp = of(&w, id).hp;
        kicked(&mut w);
        go(&mut w, 0.8);
        hp - w.mobs.iter().find(|m| m.id == id).map_or(0, |m| m.hp)
    };
    assert!(harm(0.7) > 0, "against it");
    assert_eq!(harm(5.), 0, "far from it");
    assert!(stopped(3.).1 == 0. && stopped(9.).1 > stopped(6.).1);
}

#[test]
fn one_is_kicked_and_takes_another_along() {
    let mut w = room();
    let near = stands(&mut w, MobKind::Bonehand, false, 9.5, 9.4);
    let behind = stands(&mut w, MobKind::Bonehand, false, 9.5, 8.4);
    let beside = stands(&mut w, MobKind::Bonehand, false, 10.7, 9.9);
    kicked(&mut w);
    go(&mut w, 0.5);
    assert!(of(&w, near).y < 9.1, "{}", of(&w, near).y);
    assert!(of(&w, behind).y < 8.1, "{}", of(&w, behind).y);
    assert!((of(&w, beside).x - 10.7).hypot(of(&w, beside).y - 9.9) < 0.3, "a boot meets one");
}

#[test]
fn on_ice_they_go_further_and_so_does_the_kicker() {
    let far = |ice: bool| {
        let mut w = room();
        if ice { for y in 4..13 { for x in 8..12 { for _ in 0..3 { w.lab_pour(Stuff::Ice, x as f32 + 0.5, y as f32 + 0.5); } } } }
        let id = stands(&mut w, MobKind::Bonehand, true, 9.5, 9.4);
        kicked(&mut w);
        for _ in 0..45 { step(&mut w, Input::default()); }
        (9.4 - of(&w, id).y, w.player.y - 10.5)
    };
    let (dry, ice) = (far(false), far(true));
    assert!(ice.0 > dry.0 + 0.2 && ice.1 > dry.1 + 0.1, "{dry:?} {ice:?}");
}

#[test]
fn it_is_slow_leaves_one_leg_to_stand_on_and_is_not_done_twice_at_once() {
    let mut w = room();
    kicked(&mut w);
    let mut struck = false;
    for k in 0..(kick::LASTS / DT) as u32 - 1 { step(&mut w, Input { attack: true, kick: true, ..Default::default() }); struck |= heard(&w, Ev::Swing); assert_eq!(w.player.act, Act::Kick, "step {k}"); }
    assert!(!struck);
    go(&mut w, 0.2);
    kicked(&mut w);
    assert_ne!(w.player.act, Act::Kick, "it takes a while");
    // Struck in the middle of one, they are thrown and stagger.
    let thrown = |on_one_leg: bool| {
        let mut w = room();
        if on_one_leg { kicked(&mut w); }
        let id = w.lab_guard(9.5, 9.5, false);
        { let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); (m.face, m.timer) = (-UP, 0.); m.set(Mode::Windup); m.t = 9.; }
        for _ in 0..40 { step(&mut w, Input::default()); if w.player.lives < 9 { break; } }
        assert!(w.player.lives < 9);
        w.mobs.clear();
        let from = w.player.y;
        go(&mut w, 0.6);
        w.player.y - from
    };
    assert!(thrown(true) > thrown(false) + 0.05, "{} {}", thrown(true), thrown(false));
}

#[test]
fn a_wall_kicks_back() {
    let mut w = room();
    put(&mut w, 9.5, 2.5);
    kicked(&mut w);
    go(&mut w, 0.5);
    assert!(w.player.y > 2.6, "{}", w.player.y);
}

#[test]
fn whoever_flies_is_saved_in_the_air_and_replayed_the_same() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, false, 9.5, 9.4);
    let mut same = w.clone();
    kicked(&mut w);
    kicked(&mut same);
    while of(&w, id).flung == (0., 0.) { step(&mut w, Input::default()); step(&mut same, Input::default()); }
    step(&mut w, Input::default());
    step(&mut same, Input::default());
    let mut o = World::save_unpack(&w.save_pack()).0.expect("it can be read");
    assert_eq!(of(&o, id).flung, of(&w, id).flung);
    for _ in 0..60 { for v in [&mut w, &mut o, &mut same] { step(v, Input::default()); } }
    assert_eq!(tape::sums(&w), tape::sums(&o));
    assert_eq!(tape::sums(&w), tape::sums(&same));
}

#[test]
fn the_boot_winds_up_then_only_contacts_what_it_meets() {
    use gem_core::blow::Met;
    let impact = |mut w: World| {
        let start = w.time;
        kicked(&mut w);
        assert!(heard(&w, Ev::KickWindup) && !heard(&w, Ev::Kick));
        while !heard(&w, Ev::Kick) && w.time < start + kick::LASTS { step(&mut w, Input::default()); }
        let e = *w.events.iter().find(|e| e.kind == Ev::Kick).expect("the boot lands");
        assert!((w.time - start - kick::WINDUP).abs() <= 2. * DT);
        assert_eq!(e.impact_seat(), Some(0));
        (Met::of(e.cells), e.n)
    };
    assert_eq!(impact(room()), (None, 0.));

    let mut bone = room();
    stands(&mut bone, MobKind::Bonehand, false, 9.5, 9.4);
    let mut wall = room();
    put(&mut wall, 9.5, 2.7);
    let (b, buck) = impact(bone);
    let (s, back) = impact(wall);
    let (b, s) = (b.unwrap(), s.unwrap());
    assert_ne!(b.on, s.on);
    assert_eq!(b.by, Stuff::Cloth);
    assert!(s.force >= b.force && back > buck);
}

#[test]
fn someone_sent_flying_cannot_keep_winding_up_a_blow() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, false, 9.5, 9.4);
    kicked(&mut w);
    while w.player.act_t < kick::WINDUP - DT * 1.5 { step(&mut w, Input::default()); }
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.set(Mode::Windup);
    let hp = m.hp;
    for _ in 0..3 {
        step(&mut w, Input::default());
        if heard(&w, Ev::Kick) { break; }
    }
    let m = of(&w, id);
    assert!(heard(&w, Ev::Kick) && m.flung.1 < 0. && m.mode == Mode::Stagger);
    assert_eq!(m.hp, hp);
}

fn fist_room() -> (World, u32) {
    let mut w = room();
    assert!(w.go_unarmed().is_empty());
    (w.player.lamp_up, w.player.raise) = (false, 0.);
    let id = stands(&mut w, MobKind::Bonehand, false, 9.5, 9.55);
    w.mobs.iter_mut().find(|m| m.id == id).unwrap().timer = 3.;
    w.events.clear();
    (w, id)
}

#[test]
fn a_tap_punches_and_holding_then_releasing_powers_up_the_hit() {
    use gem_core::fists::Blow;
    let (mut quick, id) = fist_room();
    let mut power = quick.clone();
    let hit = Input { attack: true, combat: true, ..Default::default() };
    step(&mut quick, hit);
    go(&mut quick, 0.21);
    assert_eq!(quick.player.arms.hand_blow(), Some(Blow::Punch));
    let tapped = quick.events.iter().find(|e| e.kind == Ev::Hit && e.n > 0.).expect("a short tap lands");
    assert_eq!(tapped.n, 1.);

    for _ in 0..30 { step(&mut power, hit); }
    assert_eq!(power.player.act, Act::Charge);
    assert_eq!(power.player.fist_charge(), Some(1.));
    assert!(!heard(&power, Ev::Hit));
    let mut power = World::save_unpack(&power.save_pack()).0.expect("a drawn fist resumes");
    go(&mut power, 0.27);
    assert_eq!(power.player.arms.hand_blow(), Some(Blow::Power));
    let charged = power.events.iter().find(|e| e.kind == Ev::Hit && e.n > 0.).expect("a charged release lands");
    assert!(charged.n > tapped.n, "{} then {}", tapped.n, charged.n);
    assert!(of(&power, id).hp < of(&quick, id).hp);
}

#[test]
fn a_shove_moves_the_target_without_punching_and_a_held_guard_only_shoves_once() {
    use gem_core::fists::Blow;
    let (mut w, id) = fist_room();
    let hp = of(&w, id).hp;
    let y = of(&w, id).y;
    let shove = Input { combat: true, ..Default::default() };
    for _ in 0..13 { step(&mut w, shove); }
    assert_eq!(w.player.arms.hand_blow(), Some(Blow::Shove));
    assert_eq!(of(&w, id).hp, hp);
    assert!(of(&w, id).y < y || of(&w, id).flung.1 < 0.);
    assert_eq!(w.events.iter().filter(|e| e.kind == Ev::Hit && e.n == 0.).count(), 1);
    for _ in 0..40 { step(&mut w, shove); }
    let near = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    (near.y, near.flung) = (y, (0., 0.));
    w.events.clear();
    for _ in 0..20 { step(&mut w, shove); }
    assert!(!heard(&w, Ev::Hit));
}

#[test]
fn kicking_cancels_the_draw_without_releasing_the_punch() {
    let (mut w, _) = fist_room();
    let hit = Input { attack: true, combat: true, ..Default::default() };
    for _ in 0..30 { step(&mut w, hit); }
    assert_eq!(w.player.act, Act::Charge);
    step(&mut w, Input { kick: true, ..hit });
    assert_eq!(w.player.act, Act::Kick);
    go(&mut w, 0.25);
    assert!(heard(&w, Ev::Kick));
    assert!(!w.events.iter().any(|e| e.kind == Ev::Hit && e.n > 0.));
}

#[test]
fn the_left_button_draws_a_punch_and_the_release_survives_a_save() {
    use gem_core::fists::Blow;
    let (mut w, id) = fist_room();
    let left = Input { offhand: true, offhand_draw: true, ..Default::default() };
    let hp = of(&w, id).hp;
    for _ in 0..30 { step(&mut w, left); }
    assert_eq!(w.player.act, Act::Charge);
    assert_eq!(w.player.fist_charge(), Some(1.));
    assert_eq!(w.player.striking_fist(), Some(gem_core::wield::Hand::Left));
    assert_eq!(of(&w, id).hp, hp);
    let mut resumed = World::save_unpack(&w.save_pack()).0.expect("the left fist is still drawn");
    assert_eq!(resumed.player.striking_fist(), Some(gem_core::wield::Hand::Left));
    go(&mut resumed, 0.27);
    assert_eq!(resumed.player.arms.hand_blow(), Some(Blow::Power));
    assert!(of(&resumed, id).hp < hp);
}

#[test]
fn guarding_with_an_unarmed_shield_does_not_spend_a_shove() {
    use gem_core::wield::Hand;
    let (mut w, id) = fist_room();
    w.lab_shield(None);
    assert!(w.ready_shield_in(Hand::Left).is_empty());
    let begin = of(&w, id).y;
    for _ in 0..13 { step(&mut w, Input { combat: true, ..Default::default() }); }
    assert!(w.player.guards_with(Hand::Left));
    assert_eq!(w.player.arms.hand_blow(), None);
    assert_eq!(of(&w, id).y, begin);
}

#[test]
fn the_right_shield_uses_its_own_button_while_the_left_fist_can_land() {
    use gem_core::wield::Hand;
    let (mut w, id) = fist_room();
    w.lab_shield(None);
    assert!(w.ready_shield_in(Hand::Right).is_empty());
    step(&mut w, Input { attack: true, combat: true, ..Default::default() });
    assert!(w.player.shield_lowered(Hand::Right));
    assert_ne!(w.player.act, Act::Charge);
    step(&mut w, Input { combat: true, ..Default::default() });
    assert!(!w.player.shield_lowered(Hand::Right));

    let left = Input { offhand: true, offhand_draw: true, ..Default::default() };
    let hp = of(&w, id).hp;
    step(&mut w, left);
    assert_eq!(w.player.striking_fist(), Some(Hand::Left));
    go(&mut w, 0.21);
    assert_eq!(w.player.striking_fist(), Some(Hand::Left));
    assert!(of(&w, id).hp < hp);
    assert!(w.player.shield_selected(Hand::Right));
}

#[test]
fn the_other_button_does_not_change_the_fist_already_in_a_stroke() {
    use gem_core::wield::Hand;
    let (mut w, _) = fist_room();
    let right = Input { attack: true, combat: true, ..Default::default() };
    let left = Input { offhand: true, offhand_draw: true, ..Default::default() };
    step(&mut w, right);
    assert_eq!(w.player.striking_fist(), Some(Hand::Right));
    step(&mut w, Input::default());
    assert_eq!(w.player.act, Act::Attack);
    for _ in 0..7 { step(&mut w, left); }
    assert_eq!(w.player.striking_fist(), Some(Hand::Right));
    for _ in 0..32 { step(&mut w, left); }
    assert_ne!(w.player.act, Act::Charge, "a held second button was not a new press");
    step(&mut w, Input::default());
    step(&mut w, left);
    assert_eq!(w.player.act, Act::Charge);
    assert_eq!(w.player.striking_fist(), Some(Hand::Left));
}
