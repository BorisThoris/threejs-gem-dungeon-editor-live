//! Creatures and furniture as things made of parts: what comes off, what it costs them, and what runs out.

use gem_core::ether;
use gem_core::lab;
use gem_core::map::MobKind;
use gem_core::*;
use gem_matter::{Can, Stuff, V, Zone};

/// The lab, with the player `d` in front of the guard, who is awake and sees them.
fn meet(clad: bool, d: f32) -> World {
    let mut w = World::lab(5);
    let m = &mut w.mobs[0];
    (m.clad, m.y, m.py) = (clad, 6., 6.);
    m.set(Mode::Stagger);
    (w.player.x, w.player.y, w.player.px, w.player.py) = (m.x, 6. + d, m.x, 6. + d);
    // Long enough to be up off the floor.
    for _ in 0..40 { w.mobs[0].set(Mode::Stagger); w.step(&Input { aim: Some(UP), ..Default::default() }); }
    w.events.clear();
    w
}
const UP: f32 = -std::f32::consts::FRAC_PI_2;
/// After so many steps a guard who is held where he is stands as he did.
const BREATH: u32 = 21;
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(UP), ..Default::default() }); w.audit().unwrap(); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
/// One blow of the sword; the guard stands still for it.
fn blow(w: &mut World, pitch: f32) { for k in 0..60 { swing(w, pitch, k); } }
/// The `k`th step of it.
fn swing(w: &mut World, pitch: f32, k: u32) {
    w.player.lives = 9;
    if let Some(m) = w.mobs.iter_mut().find(|m| m.mode != Mode::Dead) { m.set(Mode::Stagger); }
    w.step(&Input { aim: Some(UP), pitch, attack: k == 0, ..Default::default() });
    w.audit().unwrap();
}

#[test]
fn armour_comes_off_before_the_bones_do() {
    let flesh = |w: &World| { let b = &w.mobs[0].body; let own = (b.skin.len() as u32 - b.clad) as f32; (b.left - b.worn) as f32 / own };
    // A guard breathes, and where the edge meets him depends on when it comes. So he is struck at every step of one breath.
    let (mut spared, mut open) = (0., 0.);
    for k in 0..BREATH {
        let (mut bare, mut clad) = (meet(false, 1.3), meet(true, 1.3));
        for w in [&mut bare, &mut clad] { for _ in 0..k { w.mobs[0].set(Mode::Stagger); w.step(&Input { aim: Some(UP), ..Default::default() }); } w.events.clear(); }
        let hp = clad.mobs[0].hp;
        assert_eq!(clad.mobs[0].armour(), 1.);
        blow(&mut bare, 0.);
        blow(&mut clad, 0.);
        assert!(saw(&clad, Ev::Clang), "iron rings");
        assert!(clad.mobs[0].armour() < 1., "and is cut away");
        assert!(clad.mobs[0].hp > bare.mobs[0].hp, "{} of {hp} in armour, {} without", clad.mobs[0].hp, bare.mobs[0].hp);
        (spared, open) = (spared + flesh(&clad) / BREATH as f32, open + flesh(&bare) / BREATH as f32);
    }
    println!("left of the flesh: {spared:.3} in armour, {open:.3} without");
    assert!(spared > open + 0.03, "what is under it is spared: {spared} in armour, {open} without");
}

#[test]
fn whoever_is_struck_out_of_its_hand_comes_back_for_it() {
    let mut w = meet(true, 1.3);
    let (had, tried) = (all(&w), w.fate.tries());
    // What runs out of him would catch from the sparks, and what has burnt is gone. So the floor is kept dry.
    let dry = w.pools.clone();
    for _ in 0..8 { if !w.lost.is_empty() { break; } w.mobs[0].hp = 9; for k in 0..60 { w.pools = dry.clone(); swing(&mut w, 0., k); } }
    assert!(saw(&w, Ev::Disarm) && w.lost.len() == 1, "a weapon is on the floor");
    assert!(w.mobs[0].disarmed());
    assert_eq!(w.mobs[0].body.share(Zone::Held), 0.);
    // Out of the way, and up on its feet with a hand to use.
    (w.player.x, w.player.y) = (15.5, 10.5);
    let grip = w.mobs[0].can(Can::Grip) > 0.;
    w.mobs[0].set(Mode::Chase);
    for _ in 0..30 { w.mobs[0].timer = 6.; for _ in 0..30 { w.pools = dry.clone(); wait(&mut w, 1. / 60.); } if saw(&w, Ev::Rearm) { break; } }
    assert_eq!(w.mobs[0].body.hot, 0, "he is not alight");
    if grip { assert!(saw(&w, Ev::Rearm) && !w.mobs[0].disarmed() && w.lost.is_empty(), "it is armed again"); }
    // Sparks off its plates are a find, and what is found for the first time is paid for.
    let paid = (w.fate.tries() - tried) as f32 * tuning::fate::PAYS;
    let has = all(&w) - paid;
    assert!((had - has).abs() < 0.5, "{had} before, {has} now and {paid} for what was found");
}

#[test]
fn a_weapon_nobody_comes_for_falls_to_grains() {
    // A blow goes in where one looks, and the hand with the weapon in it is below the eyes.
    const HAND: f32 = -0.2;
    let mut w = meet(true, 1.3);
    for _ in 0..8 { if !w.lost.is_empty() { break; } w.mobs[0].hp = 9; blow(&mut w, HAND); }
    let id = w.mobs[0].id;
    for _ in 0..12 { if w.mobs.iter().all(|m| m.id != id || m.mode == Mode::Dead) { break; } if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) { m.hp = 1; } blow(&mut w, HAND); }
    let weapon = w.lost.iter().find(|l| l.owner == id && l.limp.is_none() && l.body.share(Zone::Held) > 0.).expect("there is a dropped weapon to come apart");
    // See the fallen weapon within gathering range, wherever the blows sent it.
    w.lab_stand(weapon.at.0, weapon.at.1 + 0.65);
    wait(&mut w, 4.);
    let remaining: Vec<_> = w.lost.iter().map(|l| (l.figure, l.at, l.suit, l.t, l.owner)).collect();
    assert!(w.lost.iter().all(|l| l.suit.is_some()), "but for his armour, which somebody might: {remaining:?}");
}

#[test]
fn a_leg_less_is_a_limp_and_two_a_crawl() {
    let mut w = meet(false, 4.);
    let mut went = vec![];
    for gone in [&[][..], &[Zone::LegL], &[Zone::LegL, Zone::LegR]] {
        let mut m = w.mobs[0].clone();
        m.strip(gone);
        went.push((m.legs(), m.can(Can::Walk)));
    }
    assert!(went[0].0 == 1. && went[1].0 < 0.8 && went[2].0 < went[1].0 && went[2].0 > 0.3, "{went:?}");
    // And in the world: it still comes, only slower and lower.
    let far = |gone: &[Zone]| {
        let mut w = meet(false, 4.);
        w.mobs[0].strip(gone);
        w.mobs[0].set(Mode::Chase);
        let from = w.mobs[0].y;
        wait(&mut w, 0.8);
        w.mobs[0].y - from
    };
    let (whole, none) = (far(&[]), far(&[Zone::LegL, Zone::LegR]));
    assert!(none > 0.05 && none < whole * 0.7, "{whole} on two legs, {none} on none");
    let head = |m: &Mob| { let (mut p, mut s) = (vec![], Default::default()); m.stand(1., &mut p, &mut s); let q = gem_matter::plan(m.figure()); q.slots.iter().filter(|s| s.zone == Zone::Head).map(|s| p[s.part as usize].put(s.at).2).fold(0., f32::max) };
    let up = head(&w.mobs[0]);
    w.mobs[0].strip(&[Zone::LegL, Zone::LegR]);
    assert!(head(&w.mobs[0]) < up - 0.3);
}

#[test]
fn a_body_braces_on_the_grains_it_still_has() {
    let w = meet(false, 4.);
    let mut m = w.mobs[0].clone();
    m.set(Mode::Idle);
    m.face = 0.;
    m.since = 1.;
    let posed = |m: &Mob, zone: Zone| {
        let (mut parts, mut spare) = (vec![], Default::default());
        m.stand(1., &mut parts, &mut spare);
        gem_matter::plan(m.figure()).slots.iter().enumerate()
            .filter(|(i, s)| s.zone == zone && m.body.skin.get(*i).is_none_or(|s| s.held))
            .map(|(_, s)| parts[s.part as usize].put(s.at)).collect::<Vec<_>>()
    };
    let centre = |m: &Mob| {
        let head = posed(m, Zone::Head);
        head.iter().fold(V::default(), |a, p| a + *p) * (1. / head.len() as f32)
    };
    let up = centre(&m);
    let mut other = m.clone();
    m.strip(&[Zone::LegL]);
    other.strip(&[Zone::LegR]);
    let (right, left) = (centre(&m), centre(&other));
    assert!(left.1 < up.1 && up.1 < right.1, "Head leans towards the surviving leg: {left:?}, {up:?}, {right:?}");
    for (m, leg) in [(&m, Zone::LegR), (&other, Zone::LegL)] {
        let floor = posed(m, leg).iter().map(|p| p.2).fold(f32::INFINITY, f32::min);
        assert!((0. ..=gem_matter::GRAIN * 1.5).contains(&floor), "{leg:?} should rest at floor height: {floor}");
    }
    m.strip(&[Zone::LegR]);
    let low = centre(&m);
    assert!(low.2 < up.2 - 0.4 && low.2 > 0., "Head has come down with the weight: {up:?}, {low:?}");
    for z in [Zone::Heart, Zone::Torso, Zone::Head, Zone::ArmL, Zone::ArmR] {
        assert!(posed(&m, z).iter().all(|p| p.2 >= 0.), "{z:?} must be above the floor");
    }
}

#[test]
fn what_runs_in_it_runs_out_and_lies_there() {
    let mut w = meet(false, 1.3);
    blow(&mut w, 0.);
    for _ in 0..12 { w.mobs[0].set(Mode::Stagger); wait(&mut w, 0.25); }
    let of = |s| w.pools.cells.iter().filter(|c| c.stuff == s).count();
    assert!(of(Stuff::Tallow) > 0, "a Bonehand is full of tallow: {:?}", w.pools.cells);
    assert_eq!(of(Stuff::Blood), 0);
}

#[test]
fn furniture_comes_apart_where_it_is_hit_and_then_falls() {
    let mut w = meet(false, 1.3);
    w.mobs.clear();
    (w.player.x, w.player.y) = (lab::CRATE.0, lab::CRATE.1 + 1.);
    let i = w.floor.things.iter().position(|t| t.kind == map::ThingKind::Crate).unwrap();
    blow(&mut w, -0.9);
    assert!(saw(&w, Ev::Chip) && !w.floor.things[i].gone, "one blow does not fell it");
    let p = w.prop(i).expect("it has a body now");
    assert!(p.body.left < p.body.skin.len() as u32);
    // The side that was hit is the side that is gone.
    let slots = &gem_matter::plan(gem_matter::Figure::Crate).slots;
    let turn = gem_matter::yaw(props::askew(&w.floor.things[i]));
    let (sum, n) = p.body.skin.iter().zip(slots).filter(|(s, _)| !s.held).fold((0., 0.), |a, (_, s)| (a.0 + turn.go(s.at).1, a.1 + 1.));
    assert!(sum / n > 0., "the near side: {}", sum / n);
    // An edge goes in where it touches: the next ones are for the middle of what is left.
    for _ in 0..6 {
        if w.floor.things[i].gone { break; }
        let (aim, pitch) = w.lab_sight(i);
        for k in 0..60 { w.player.lives = 9; w.step(&Input { aim: Some(aim), pitch, attack: k == 0, ..Default::default() }); w.audit().unwrap(); }
    }
    assert!(w.floor.things[i].gone && w.prop(i).is_none());
    let (x, y) = lab::CRATE;
    assert!(w.floor.flags[w.floor.idx(x, y)] & map::SOLID == 0, "and one can walk there");
}

#[test]
fn a_holed_barrel_runs_out_where_the_hole_is() {
    let mut w = meet(false, 1.3);
    w.mobs.clear();
    (w.player.x, w.player.y) = (lab::OIL.0, lab::OIL.1 + 1.);
    blow(&mut w, -0.3);
    wait(&mut w, 2.);
    assert!(saw(&w, Ev::Pour));
    assert!(w.pools.on(lab::OIL.0 as i32, lab::OIL.1 as i32 + 1, |s| s == Stuff::Oil) > 0.5 || w.pools.on(lab::OIL.0 as i32, lab::OIL.1 as i32, |s| s == Stuff::Oil) > 0.5);
}

#[test]
fn the_inspector_tells_what_is_there() {
    let w = meet(true, 2.);
    let l = w.look_from(-0.1).expect("a guard");
    assert!(matches!(l.what, inspect::What::Mob(_)) && l.zone.is_some() && l.able.len() >= 3 && l.armour == 1., "{l:?}");
    let mut w = w;
    w.mobs.clear();
    w.lab_pour(Stuff::Oil, 9.5, 6.5);
    let l = w.look(V(9.5, 8., 0.7), V(0., -0.9, -0.42), 9.).expect("a pool");
    assert!(l.what == inspect::What::Pool && l.stuff == Stuff::Oil, "{l:?}");
    assert!(w.look(V(9.5, 8., 0.7), V(1., 0., 0.), 2.).is_none());
}

/// Twelve minutes of standing still in the lab.
#[test]
fn nothing_hunts_in_the_lab() {
    let mut w = World::lab(5);
    w.mobs.clear();
    for k in 0..60 * 60 * 12 {
        w.step(&Input::default());
        assert!(!w.events.iter().any(|e| e.kind == Ev::ReaperComes), "the Reaper came after {} s", k / 60);
        w.events.clear();
    }
}

/// Only a build with overflow checks, `cargo test` without --release, would mind.
#[test]
fn any_seed_will_do() {
    let mut w = World::new(u32::MAX, Delver::ALL[0]);
    w.phase = Phase::Crossroads;
    let t = w.checkpoint().replace("depth=1", "depth=2");
    assert!(World::resume(&t).is_some());
}

/// Who comes apart, who takes fire and whom loose grains climb onto is said in the anatomy, and nowhere by name.
#[test]
fn whoever_came_apart_still_does() {
    use MobKind::*;
    let whole = [Moth, Bats, Sentry, Keeper, Reaper, Wisp];
    for k in tries::MOBS {
        let (a, apart) = (gem_matter::anatomy(ether::figure(k)), !whole.contains(&k));
        assert_eq!(ether::parts(k), apart, "{k:?} comes apart");
        assert_eq!(ether::burnable(k), apart && ![Warden, Crown, Golem, Cinder, Prism].contains(&k), "{k:?} takes fire");
        assert_eq!(a.sheds, k == Crown || folk::is(k), "{k:?} gets nothing back");
    }
}

#[test]
fn a_toad_loses_what_is_cut_off_it_and_dies_of_enough() {
    let mut w = World::lab(5);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone = true; }
    w.lab_beast(MobKind::Toad, 9.5, 6.);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (9, 9);
    w.lab_stand(10.8, 6.);
    let a = std::f32::consts::PI;
    (w.player.face, w.player.weapon) = (a, Weapon::Sword);
    // One blow, at one that has come up again and has all its health.
    let swing = |w: &mut World| for k in 0..60 { w.player.lives = 9; w.step(&Input { aim: Some(a), attack: k == 0, ..Default::default() }); };
    let (had, places) = (all(&w), gem_matter::plan(gem_matter::Figure::Toad).slots.len() as u32);
    swing(&mut w);
    w.audit().unwrap();
    let left = w.mobs[0].body.left;
    assert!(w.mobs[0].mode != Mode::Dead && w.mobs[0].hp < 9 && left > 0 && left < places, "{left} of {places} grains, {} of 9 health", w.mobs[0].hp);
    assert!((all(&w) - had).abs() < 0.5, "{had} before, {} now", all(&w));
    // Under water there is nothing of it to strike.
    let hp = w.mobs[0].hp;
    w.grains.clear();
    let back = |m: &mut Mob, v: f32| { (m.x, m.y, m.px, m.py, m.v, m.timer) = (9.5, 6., 9.5, 6., v, 9.); };
    back(&mut w.mobs[0], 1.);
    swing(&mut w);
    assert_eq!(w.mobs[0].hp, hp, "struck under water");
    for n in 0..40 {
        // What lies about does not climb back, and health is never what it dies of.
        w.grains.clear();
        let Some(m) = w.mobs.iter_mut().find(|m| m.kind == MobKind::Toad && m.mode != Mode::Dead) else { println!("{n} blows"); return };
        m.hp = 9;
        back(m, 0.);
        swing(&mut w);
    }
    panic!("it lives on with {} of {places} grains", w.mobs[0].body.left);
}
