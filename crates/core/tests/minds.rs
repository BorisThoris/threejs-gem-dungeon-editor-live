//! How creatures make do with what is left of them and with what lies about.

use gem_core::ether;
use gem_core::map::{ThingKind, Tile};
use gem_core::minds::Move;
use gem_core::map::MobKind;
use gem_core::*;
use gem_matter::{Can, Figure, Stuff, Zone, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;

#[test]
#[ignore = "a measurement"]
fn sizes() {
    for f in [Figure::Bonehand, Figure::Ironhand, Figure::Husk, Figure::Warden, Figure::Harrier] {
        let p = plan(f);
        let z: Vec<_> = Zone::ALL.iter().map(|z| (format!("{z:?}"), p.slots.iter().filter(|s| s.zone == *z).count())).collect();
        println!("{f:?} {} worn {} {z:?}", p.slots.len(), p.slots.iter().filter(|s| s.worn).count());
    }
    for f in [Figure::Table, Figure::Crate, Figure::Shelf, Figure::Barrel] {
        let p = plan(f);
        for k in 0..p.parts as u16 { let of: Vec<_> = p.slots.iter().filter(|s| s.part == k).collect(); if of.is_empty() { continue; }
            let w = |g: fn(&gem_matter::V) -> f32| { let (a, b) = of.iter().fold((f32::MAX, f32::MIN), |a, s| (a.0.min(g(&s.at)), a.1.max(g(&s.at)))); b - a };
            println!("{f:?} part {k}: {} {:?} {:.2} {:.2} {:.2}", of.len(), of[0].stuff, w(|v| v.0), w(|v| v.1), w(|v| v.2)); }
    }
}

/// How many blows of a sword a reeling Warden takes, and how many bites of the floor.
#[test]
#[ignore = "a measurement"]
fn the_warden_takes_so_many() {
    for weapon in [Weapon::Sword, Weapon::Spear, Weapon::Axe] {
        let mut took = vec![];
        for pitch in [-0.3, -0.1, 0., 0.15] { took.push(warden(weapon, pitch)); }
        println!("{weapon:?}: {took:?}");
    }
}
fn warden(weapon: Weapon, pitch: f32) -> (u32, i32) {
    let mut w = World::lab(5);
    w.lab_beast(MobKind::Warden, 9.5, 6.);
    w.mobs.retain(|m| m.kind == MobKind::Warden);
    w.equip(weapon);
    let mut n = 0;
    while w.mobs[0].mode != Mode::Dead && n < 60 {
        (w.player.x, w.player.y) = (9.5, 7.6);
        w.player.ready_at = 0.;
        n += 1;
        for k in 0..70 { w.player.lives = 9; (w.mobs[0].x, w.mobs[0].y) = (9.5, 6.); if w.mobs[0].mode != Mode::Dead { w.mobs[0].set(Mode::Stagger); w.mobs[0].t = 0.; w.mobs[0].timer = 9.; } w.step(&Input { aim: Some(UP), pitch, attack: k == 0, ..Default::default() }); w.audit().unwrap(); if w.mobs[0].mode == Mode::Dead { break; } }
    }
    (n, w.mobs[0].max_hp)
}

/// What a Husk that has just stood up is like.
#[test]
#[ignore = "a measurement"]
fn a_husk_as_it_rises() {
    for clad in [false, true] { for seed in 0..3 {
        let mut w = risen(clad, seed);
        for _ in 0..6 {
            if !w.mobs.iter().any(|m| m.kind == MobKind::Husk) { println!("none"); break }
            for _ in 0..60 { w.player.lives = 9; w.step(&Input { aim: Some(UP), ..Default::default() }); }
        }
    } }
}
/// A guard put down, and the player gone far off with their back to it until something stands up.
fn risen(clad: bool, seed: u32) -> World {
    let mut w = World::lab(5 + seed);
    w.mobs[0].clad = clad;
    (w.mobs[0].y, w.mobs[0].py) = (6., 6.);
    (w.player.x, w.player.y) = (9.5, 7.3);
    for _ in 0..12 { if w.mobs[0].mode == Mode::Dead { break; } for k in 0..60 { w.player.lives = 9; if w.mobs[0].mode != Mode::Dead { w.mobs[0].set(Mode::Stagger); } w.step(&Input { aim: Some(UP), attack: k == 0, ..Default::default() }); if w.mobs[0].mode == Mode::Dead { break; } } }
    (w.player.x, w.player.y, w.player.face) = (16.4, 11.4, 0.);
    (w.player.ether, w.player.safe_until) = (0., 0.);
    for _ in 0..60 * 40 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); if w.mobs.iter().any(|m| m.kind == MobKind::Husk && m.mode == Mode::Chase) { break; } }
    w
}
#[allow(dead_code)]
fn stuff_on(w: &World, s: Stuff) -> usize { w.grains.iter().filter(|g| g.stuff == s).count() }
#[test]
#[ignore = "a measurement"]
fn how_the_warden_opens() {
    for weapon in [Weapon::Sword, Weapon::Axe] {
        let mut w = World::lab(5);
        w.lab_beast(MobKind::Warden, 9.5, 6.);
        w.mobs.retain(|m| m.kind == MobKind::Warden);
        w.equip(weapon);
        for n in 0..9 {
            (w.player.x, w.player.y, w.player.ready_at) = (9.5, 7.6, 0.);
            for k in 0..70 { w.player.lives = 9; (w.mobs[0].x, w.mobs[0].y) = (9.5, 6.); if w.mobs[0].mode == Mode::Dead { break; } w.mobs[0].set(Mode::Stagger); w.mobs[0].timer = 9.; w.step(&Input { aim: Some(UP), attack: k == 0, ..Default::default() }); }
            let m = &w.mobs[0];
            println!("{weapon:?} {n}: {:?} hp {} armour {:.2} worn {}/{} left {} loose {}", m.mode, m.hp, m.armour(), m.body.worn, m.body.clad, m.body.left, w.grains.len());
        }
    }
}

// ---------------------------------------------------------------- behaviour
/// An empty room, one creature up and after the player, who stands so far below it with their back to nothing.
fn meet(kind: MobKind, clad: bool, d: f32) -> World {
    let mut w = World::lab(5);
    (w.floor.things, w.floor.made) = Default::default();
    w.mobs.clear();
    w.lab_beast(kind, 9.5, 5.);
    w.player.weapon = Weapon::Sword;
    let m = &mut w.mobs[0];
    // A Harrier put down in the lab is away until its time comes, and this one is here.
    m.gone = false;
    (m.clad, m.hp, m.max_hp, m.timer) = (clad, 9, 9, 60.);
    m.face = -UP;
    m.set(Mode::Chase);
    place(&mut w, 9.5, 5. + d);
    w
}
fn place(w: &mut World, x: f32, y: f32) { (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y); }
/// One step with the player looking the other way, so that nothing on the floor comes to them, and the books in order.
fn step(w: &mut World) { w.player.lives = 9; w.player.safe_until = 0.; if let Some(m) = w.mobs.first_mut().filter(|m| m.mode == Mode::Chase) { m.timer = m.timer.max(5.); } w.step(&Input { aim: Some(-UP), ..Default::default() }); w.audit().unwrap(); }
/// Until something is so. The seconds it took.
fn until(w: &mut World, s: f32, f: impl Fn(&World) -> bool) -> Option<f32> { let t = w.time; while w.time < t + s { step(w); if f(w) { return Some(w.time - t); } } None }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
fn far(w: &World) -> f32 { (w.mobs[0].x - w.player.x).hypot(w.mobs[0].y - w.player.y) }
fn lose(w: &mut World, zones: &[Zone]) { w.mobs[0].strip(zones); }
/// Only its plates: they are gone from the world.
fn bare(w: &mut World) { step(w); w.mobs[0].strip(&[Zone::Loose]); }

#[test]
fn every_blow_is_drawn_back_for() {
    // What is gone, what it does then, and whether all of it comes along.
    for (gone, by, comes) in [(&[][..], Move::Blow, false), (&[Zone::ArmL], Move::Blow, false), (&[Zone::Held], Move::Rake, false), (&[Zone::Held, Zone::ArmL, Zone::ArmR], Move::Ram, true), (&[Zone::LegL, Zone::LegR], Move::Lunge, true)] {
        let mut w = meet(MobKind::Bonehand, false, 2.4);
        lose(&mut w, gone);
        assert_eq!(w.mobs[0].best(), by, "without {gone:?}");
        until(&mut w, 12., |w| w.mobs[0].mode == Mode::Windup).unwrap_or_else(|| panic!("without {gone:?} it never strikes"));
        assert_eq!(saw(&w, Ev::Gather), comes);
        assert!(!saw(&w, Ev::Hurt));
        let t = until(&mut w, 3., |w| saw(w, Ev::Hurt)).unwrap_or_else(|| panic!("without {gone:?} it does not reach"));
        assert!(t > 0.49, "without {gone:?} it is there after {t}");
    }
}

#[test]
fn a_crawling_guard_has_to_turn_before_it_can_lunge() {
    let mut w = meet(MobKind::Bonehand, false, 1.1);
    lose(&mut w, &[Zone::LegL, Zone::LegR]);
    w.mobs[0].face = UP;
    step(&mut w);
    let m = &w.mobs[0];
    let turned = gem_core::sim::angle_gap(m.face, UP);
    assert!(turned > 0. && turned <= tuning::footing::CRAWL_TURN * tuning::DT + 0.001, "turned {turned} rad in one step");
    assert_eq!(m.mode, Mode::Chase, "it must bring its body around first");
    for _ in 0..15 {
        step(&mut w);
        assert_eq!(w.mobs[0].mode, Mode::Chase, "it cannot come around halfway in a quarter second");
    }
    until(&mut w, 2., |w| w.mobs[0].mode == Mode::Windup).expect("it can lunge once it has turned");
    assert_eq!(w.mobs[0].wits.by, Move::Lunge);
}

#[test]
fn a_guard_cannot_finish_the_swing_of_a_hand_it_lost() {
    let mut w = meet(MobKind::Bonehand, false, 1.1);
    until(&mut w, 3., |w| w.mobs[0].mode == Mode::Windup).expect("a sword blow is drawn back");
    assert_eq!(w.mobs[0].wits.by, Move::Blow);
    lose(&mut w, &[Zone::ArmR, Zone::Held]);
    w.mobs[0].t = 2.;
    step(&mut w);
    assert_eq!(w.mobs[0].mode, Mode::Chase);
    assert!(!saw(&w, Ev::Hurt) && !saw(&w, Ev::BoneSwing));
    until(&mut w, 3., |w| w.mobs[0].mode == Mode::Windup).expect("it can still try with the other hand");
    assert_eq!(w.mobs[0].wits.by, Move::Rake);
}

#[test]
fn one_arm_is_slower_and_leaves_it_open() {
    let took = |gone: &[Zone]| { let mut w = meet(MobKind::Bonehand, false, 1.1); lose(&mut w, gone); until(&mut w, 3., |w| w.mobs[0].mode == Mode::Windup).unwrap(); (until(&mut w, 3., |w| w.mobs[0].mode == Mode::Attack).unwrap(), until(&mut w, 3., |w| w.mobs[0].mode == Mode::Chase).unwrap()) };
    let (whole, one) = (took(&[]), took(&[Zone::ArmL]));
    assert!(one.0 > whole.0 * 1.1 && one.1 > whole.1 * 1.3, "{whole:?} with two, {one:?} with one");
}

#[test]
fn what_throws_itself_can_be_stepped_out_of_the_way_of() {
    for gone in [&[Zone::Held, Zone::ArmL, Zone::ArmR][..], &[Zone::LegL, Zone::LegR]] {
        let mut w = meet(MobKind::Bonehand, false, 1.2);
        lose(&mut w, gone);
        until(&mut w, 3., |w| w.mobs[0].mode == Mode::Windup).unwrap();
        let (x, y) = (w.player.x, w.player.y);
        place(&mut w, x + 1.3, y);
        until(&mut w, 3., |w| w.mobs[0].mode == Mode::Attack).unwrap();
        let open = until(&mut w, 3., |w| w.mobs[0].mode == Mode::Chase).unwrap();
        assert!(!saw(&w, Ev::Hurt), "without {gone:?} it hits what is not there");
        assert!(open > 1., "and lies there for {open}");
    }
}

#[test]
fn the_blind_go_by_what_they_hear() {
    let mut w = meet(MobKind::Bonehand, false, 5.);
    lose(&mut w, &[Zone::Head]);
    // It feels its way, and that goes from where it faces.
    w.mobs[0].face = UP;
    for _ in 0..120 { step(&mut w); }
    assert!(w.mobs[0].wits.heard.is_none() && far(&w) > 4.5, "it does not know that somebody stands there: {}", far(&w));
    // It has gone some way meanwhile, and a swing carries five tiles.
    let (x, y) = (w.mobs[0].x, w.mobs[0].y);
    place(&mut w, x, y + 4.8);
    // A swing at nothing is heard.
    w.player.ready_at = 0.;
    w.step(&Input { aim: Some(-UP), attack: true, ..Default::default() });
    until(&mut w, 1., |w| w.mobs[0].wits.heard.is_some()).expect("it hears that");
    let at = w.mobs[0].wits.heard.unwrap();
    // They are gone from there when it comes, and it strikes at where they were.
    place(&mut w, 15.5, 10.5);
    until(&mut w, 8., |w| w.mobs[0].mode == Mode::Windup).expect("and goes there, and strikes");
    assert!((w.mobs[0].x - at.0).hypot(w.mobs[0].y - at.1) < 1.6);
    assert!(until(&mut w, 3., |w| saw(w, Ev::Hurt)).is_none());
}

#[test]
fn with_nothing_in_its_hand_it_breaks_a_leg_off_a_table() {
    let mut w = meet(MobKind::Bonehand, false, 5.5);
    w.floor.add_thing(ThingKind::Table, 7.5, 6.5, 0);
    lose(&mut w, &[Zone::Held]);
    let had = all(&w);
    until(&mut w, 8., |w| w.mobs[0].mode == Mode::Kneel).expect("it goes down to it");
    assert!(saw(&w, Ev::Gather), "and can be heard at it");
    until(&mut w, 3., |w| saw(w, Ev::Rearm)).expect("and has something in its hand");
    let m = &w.mobs[0];
    let of: Vec<_> = m.body.skin.iter().zip(&plan(m.figure()).slots).filter(|(s, k)| s.held && k.zone == Zone::Held).map(|(s, _)| s.stuff).collect();
    assert!(of.len() > 60 && of.iter().all(|s| *s == Stuff::Wood), "{} grains", of.len());
    assert!(!m.disarmed() && m.best() == Move::Blow);
    let t = w.props.first().expect("the table has been touched");
    assert!(t.body.left as usize + of.len() <= t.body.skin.len(), "and is short of what the other has");
    assert!((all(&w) - had).abs() < 0.5, "furniture is worth nothing to anybody, in a hand or out of it");
}

/// Somebody with a weapon dies at `x`, `y`, and what they had is left lying there.
fn dies(w: &mut World, x: f32, y: f32, clad: bool) {
    let id = w.lab_guard(x, y, clad);
    let was = (w.player.x, w.player.y);
    place(w, x, y + 1.3);
    for _ in 0..12 {
        if w.mobs.iter().all(|m| m.id != id || m.mode == Mode::Dead) { break; }
        w.player.ready_at = 0.;
        for k in 0..45 {
            for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead) { if m.id != id { m.set(Mode::Stagger); (m.timer, m.x, m.y) = (9., 3.5, 3.5); } else { m.set(Mode::Stagger); (m.hp, m.x, m.y) = (1, x, y); } }
            // A full purse: they take nothing off the floor.
            (w.player.lives, w.player.ether) = (9, tuning::ether::ETHER_MAX);
            w.step(&Input { aim: Some(if k < 30 { UP } else { -UP }), attack: k == 0, ..Default::default() });
            w.audit().unwrap();
        }
    }
    place(w, was.0, was.1);
}

/// Stay to watch the body come apart. A longer look gathers up the sword too.
fn watch(w: &mut World, x: f32, y: f32) {
    let was = (w.player.x, w.player.y);
    place(w, x, y + 1.3);
    for _ in 0..60 * 14 {
        if w.lost.iter().all(|l| l.limp.is_none()) { break; }
        for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead) { m.set(Mode::Stagger); (m.timer, m.x, m.y) = (9., 3.5, 3.5); }
        (w.player.lives, w.player.ether) = (9, tuning::ether::ETHER_MAX);
        // Looked at, it is grains as soon as it has been seen.
        w.step(&Input { aim: Some(UP), ..Default::default() });
    }
    place(w, was.0, was.1);
}

#[test]
fn the_unarmed_take_what_the_dead_have_dropped() {
    let mut w = meet(MobKind::Bonehand, false, 6.);
    dies(&mut w, 9.5, 6.5, true);
    watch(&mut w, 9.5, 6.5);
    // His plates lie there too, and are nobody's weapon.
    let weapons = |w: &World| w.lost.iter().filter(|l| l.suit.is_none()).count();
    assert_eq!(weapons(&w), 1, "a sword is left lying: {:?}", w.lost.iter().map(|l| (l.figure, l.suit, l.body.left, l.limp.is_some())).collect::<Vec<_>>());
    lose(&mut w, &[Zone::Held]);
    w.mobs[0].set(Mode::Chase);
    let had = all(&w);
    until(&mut w, 10., |w| !w.mobs[0].disarmed()).expect("and somebody has it now");
    assert_eq!(weapons(&w), 0);
    assert!((all(&w) - had).abs() < 0.5, "{had} before, {} now", all(&w));
}

#[test]
fn a_husk_puts_on_what_lies_about() {
    // The same dead man twice: once in iron, once not.
    let rose = |clad: bool| {
        let mut w = World::lab(6);
        (w.floor.things, w.floor.made) = Default::default();
        w.mobs.clear();
        // Both on one spot. Further apart no tile may have enough of them for a Husk until their swords have come apart too.
        for _ in 0..2 { dies(&mut w, 9.5, 6., clad); }
        w.player.ether = 0.;
        place(&mut w, 15.5, 10.5);
        let had = all(&w);
        until(&mut w, 60., |w| w.mobs.iter().any(|m| m.kind == MobKind::Husk && m.mode == Mode::Chase)).expect("something gets up");
        // Where it gets up depends on how the dead fell. The way through the iron and on to the player is the same for all.
        { let m = w.mobs.iter_mut().find(|m| m.kind == MobKind::Husk).unwrap(); (m.x, m.y) = (9.5, 4.5); }
        // The iron from a fallen suit needs time to stir and climb onto it.
        for _ in 0..420 { w.mobs.iter_mut().find(|m| m.kind == MobKind::Husk).unwrap().set(Mode::Stagger); step(&mut w); }
        for _ in 0..600 { place(&mut w, 15.5, 10.5); step(&mut w); }
        // Getting up has its price, and nothing else has.
        let paid: f32 = w.events.iter().filter(|e| e.kind == Ev::HuskRise).map(|e| e.n).sum();
        assert!(paid > 0. && (all(&w) + paid - had).abs() < 0.5, "{had} before, {} now, {paid} paid", all(&w));
        let m = w.mobs.iter().find(|m| m.kind == MobKind::Husk).unwrap();
        (m.armour(), m.can(Can::Strike))
    };
    let (iron, bones) = (rose(true), rose(false));
    // The others had a hat and nails between them.
    assert!(iron.0 > 0.9 && bones.0 < iron.0 - 0.3, "{} of it in iron, {} out of bones", iron.0, bones.0);
    assert!(iron.1 > 0.5 && bones.1 > 0.5, "and each has a weapon");
}

#[test]
fn out_of_its_armour_it_keeps_its_distance() {
    let near = |shorn: bool| { let mut w = meet(MobKind::Bonehand, true, 4.); step(&mut w); if shorn { bare(&mut w); } let mut least = f32::MAX; for _ in 0..150 { step(&mut w); least = least.min(far(&w)); } (least, w) };
    let ((clad, _), (shorn, mut w)) = (near(false), near(true));
    assert!(clad < 1.3 && shorn > 1.8, "{clad} in armour, {shorn} out of it");
    until(&mut w, 8., |w| saw(w, Ev::Hurt)).expect("but it does come");
    // With somebody to run to, it does that first, and brings them.
    let mut w = meet(MobKind::Bonehand, true, 2.5);
    let friend = w.lab_guard(4.5, 3.5, false);
    step(&mut w);
    bare(&mut w);
    until(&mut w, 1., |w| w.mobs[0].mode == Mode::Flee).expect("it runs");
    until(&mut w, 6., |w| w.mobs[0].mode == Mode::Chase).expect("and gets there");
    assert!(w.mobs[0].x < 7.);
    until(&mut w, 1., |w| w.mobs.iter().any(|m| m.id == friend && m.mode != Mode::Sleep && m.mode != Mode::Idle)).expect("and wakes the other");
}

/// Across the way to the player, wall to wall but for the ends.
fn band(w: &World) -> Vec<(f32, f32)> { (6..13).map(|x| (x as f32 + 0.5, w.mobs[0].y.floor() + 2.5)).collect() }

#[test]
fn it_goes_round_what_would_hurt_it_unless_there_is_no_round() {
    let mut w = meet(MobKind::Bonehand, false, 5.);
    for (x, y) in band(&w) { w.lab_light(x, y); }
    let mut hot = 0;
    for _ in 0..240 { step(&mut w); let m = &w.mobs[0]; let t = (m.x.floor() as i32, m.y.floor() as i32); if w.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == t) { hot += 1; } if far(&w) < 1.5 { break; } }
    assert!(hot == 0, "{hot} steps in the fire");
    // Water is nothing to it, until there is a gun full of ether at the other side.
    let wet = |ether: bool| {
        let mut w = meet(MobKind::Bonehand, false, 5.);
        for y in 7..9 { for x in 2..17 { let i = w.floor.idx(x as f32, y as f32); w.floor.tiles[i] = Tile::Water; } }
        w.player.weapon = Weapon::Pistol;
        (w.player.charges, w.player.ether) = (if ether { 0 } else { 6 }, 60.);
        assert_eq!(w.shows_ether(), ether);
        until(&mut w, 20., |w| w.floor.tile(w.mobs[0].x, w.mobs[0].y) == Tile::Water).expect("driven, it goes in all the same")
    };
    let (dry, shown) = (wet(false), wet(true));
    assert!(shown > dry + 1.5, "{dry} without, {shown} with");
}

#[test]
fn on_fire_it_runs_for_water() {
    let mut w = meet(MobKind::Bonehand, false, 5.);
    for x in 4..6 { let i = w.floor.idx(x as f32, 5.); w.floor.tiles[i] = Tile::Water; }
    step(&mut w);
    w.lab_light(9.5, 5.);
    until(&mut w, 4., |w| w.mobs[0].burning()).expect("it burns");
    until(&mut w, 5., |w| w.floor.tile(w.mobs[0].x, w.mobs[0].y) == Tile::Water).expect("and runs away from the player, into the water");
    until(&mut w, 2., |w| !w.mobs[0].burning()).expect("and is out");
}

#[test]
fn a_harrier_with_no_wings_fights_on_from_the_ground() {
    let mut w = meet(MobKind::Harrier, false, 3.);
    lose(&mut w, &[Zone::ArmL, Zone::ArmR]);
    w.mobs[0].set(Mode::Down);
    w.mobs[0].timer = 0.;
    until(&mut w, 14., |w| w.mobs[0].mode == Mode::Windup).expect("it comes over the floor");
    assert_eq!(w.mobs[0].wits.by, Move::Lunge);
    assert!(w.mobs[0].h < 0.1 && saw(&w, Ev::Gather));
}

#[test]
fn losing_the_wings_in_a_dive_turns_it_into_a_fall() {
    let mut w = meet(MobKind::Harrier, false, 0.65);
    let m = &mut w.mobs[0];
    m.gone = false;
    m.h = 2.;
    m.set(Mode::Attack);
    m.t = 0.31;
    m.py = m.y - 0.04;
    let from = m.y;
    lose(&mut w, &[Zone::ArmL, Zone::ArmR]);
    step(&mut w);
    let m = &w.mobs[0];
    assert_eq!(m.mode, Mode::Down);
    assert!(m.h > 0. && m.h < 2. && m.y > from, "the dive carries into the fall: height {}, y {}", m.h, m.y);
    until(&mut w, 2., |w| w.mobs[0].h == 0.).expect("it falls to the floor");
    assert!(!saw(&w, Ev::Hurt) && !saw(&w, Ev::HarrierDive), "the interrupted dive cannot land a blow");
}

#[test]
fn a_thief_with_no_hands_runs() {
    let mut w = meet(MobKind::Cutpurse, false, 4.);
    lose(&mut w, &[Zone::ArmR]);
    w.mobs[0].set(Mode::Seek);
    step(&mut w);
    assert_eq!(w.mobs[0].mode, Mode::Flee);
}

#[test]
fn the_wardens_plates_break_off_and_open_him() {
    // Close in, cutting at the breastplate rather than across the neck.
    let mut w = meet(MobKind::Warden, false, 1.);
    w.mobs[0].hp = 12; w.mobs[0].max_hp = 12;
    let (mut hurt, mut last, mut plates) = (vec![], 12, vec![]);
    for _ in 0..12 {
        w.player.ready_at = 0.;
        for k in 0..50 { w.player.lives = 9; let m = &mut w.mobs[0]; if m.mode == Mode::Dead { break; } m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = (9.5, 5.); w.step(&Input { aim: Some(UP), pitch: -0.3, attack: k == 0, ..Default::default() }); w.audit().unwrap(); }
        hurt.push(last - w.mobs[0].hp.max(0));
        last = w.mobs[0].hp;
        plates.push(w.mobs[0].armour());
        if w.mobs[0].mode == Mode::Dead { break; }
    }
    println!("{hurt:?} {plates:?}");
    // As many blows as before there was anything to break: six with a sword.
    assert!(w.mobs[0].mode == Mode::Dead && (4..=7).contains(&hurt.len()), "{hurt:?}");
    assert!(plates.windows(2).all(|p| p[1] <= p[0]) && plates[3] < 0.7, "they come off: {plates:?}");
    assert!(hurt[hurt.len() - 2] > hurt[0], "and what is under them feels it more: {hurt:?}");
}

#[test]
fn a_loaf_of_grains_too_high_to_count_is_still_counted() {
    let mut w = World::lab(5);
    for _ in 0..400 { let mut g = w.grain_for_tools(Stuff::Bone); (g.x, g.y, g.h) = (12.51, 6.51, 0.05); w.grains.push(g); }
    for _ in 0..240 { step(&mut w); }
}

#[test]
fn a_noise_does_not_keep_the_blind_reeling() {
    let mut w = meet(MobKind::Bonehand, false, 5.);
    lose(&mut w, &[Zone::Head]);
    w.mobs[0].set(Mode::Stagger);
    w.mobs[0].timer = 0.4;
    w.player.ready_at = 0.;
    w.step(&Input { aim: Some(-UP), attack: true, ..Default::default() });
    until(&mut w, 1., |w| w.mobs[0].mode != Mode::Stagger).expect("it is on its feet again");
    assert!(w.mobs[0].wits.heard.is_some(), "and has heard that");
}

#[test]
fn whoever_has_no_room_for_them_does_not_keep_them_from_each_other() {
    let mut w = meet(MobKind::Bonehand, false, 5.);
    dies(&mut w, 9.5, 6., false);
    dies(&mut w, 9.9, 6.2, false);
    watch(&mut w, 9.9, 6.2);
    w.lost.clear();
    // One that has only lost its weapon, and stands by.
    w.mobs.retain(|m| m.mode != Mode::Dead);
    w.mobs[0].body = Default::default();
    lose(&mut w, &[Zone::Held]);
    w.player.ether = 0.;
    place(&mut w, 15.5, 10.5);
    for _ in 0..60 * 25 { let m = &mut w.mobs[0]; m.set(Mode::Stagger); (m.timer, m.x, m.y) = (9., 9.5, 5.); step(&mut w); if w.mobs.iter().any(|m| m.kind == MobKind::Husk) { return; } }
    panic!("they lie at the feet of somebody who cannot use them");
}

#[test]
fn the_warden_gets_his_cleaver_back() {
    let mut w = meet(MobKind::Warden, false, 6.);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (12, 12);
    // Stand to the side and aim at the cleaver in his right hand as he reels.
    let mut n = 0;
    while !w.mobs[0].disarmed() && n < 8 {
        n += 1;
        place(&mut w, 9., 6.6);
        w.player.ready_at = 0.;
        for k in 0..50 { w.player.lives = 9; let m = &mut w.mobs[0]; m.hp = 12; m.set(Mode::Stagger); (m.timer, m.x, m.y, m.face) = (9., 9.5, 5., -UP); w.step(&Input { aim: Some(UP - 0.3), pitch: 0., attack: k == 0, ..Default::default() }); }
    }
    assert!(w.mobs[0].disarmed(), "it can be taken from him");
    assert_eq!(w.mobs[0].body.share(Zone::Held), 0., "the cleaver itself came off");
    place(&mut w, 15.5, 10.5);
    let t = until(&mut w, 60., |w| { let m = &w.mobs[0]; !m.disarmed() }).expect("but not for good");
    println!("disarmed for {t:.1}");
}

#[test]
fn it_goes_round_slag_and_in_iron_round_bile() {
    let crossed = |stuff: Stuff, clad: bool| {
        let mut w = meet(MobKind::Bonehand, clad, 5.);
        for (x, y) in band(&w) { w.lab_pour(stuff, x, y); }
        for (_, y) in band(&w).into_iter().take(1) { assert!(w.pools.at(9.5, y).is_some_and(|p| p.0 == stuff), "{stuff:?} lies there"); }
        let mut n = 0;
        for _ in 0..240 { step(&mut w); let m = &w.mobs[0]; let over = w.pools.at(m.x, m.y).is_some_and(|(s, d)| s == stuff && d > 0.1); n += over as u32; if far(&w) < 1.5 { break; } }
        (n, w.mobs[0].armour())
    };
    assert_eq!(crossed(Stuff::Slag, false).0, 0, "bones and all burn");
    // A toe over the edge at most.
    let (n, iron) = crossed(Stuff::Bile, true);
    assert!(n <= 2 && iron > 0.99, "it eats iron: {n} steps, {iron} left");
    assert!(crossed(Stuff::Bile, false).0 > 5, "and nothing else");
}

#[test]
fn bats_turn_back_at_the_rim() {
    // Open the walls in this room so the bats can reach the outer rim.
    let f = World::lab(5).floor;
    let (w, h) = (f.w as f32, f.h as f32);
    let mut near = 0;
    for seed in gem_asked::seeds(12) { for (x, y) in [(2.5, h / 2.), (w - 2.5, h / 2.), (w / 2., 2.5), (w / 2., h - 2.5)] {
        let mut lab = World::lab(seed);
        lab.mobs.clear();
        for (i, t) in lab.floor.tiles.iter_mut().enumerate() {
            if !t.open() { *t = Tile::Floor; lab.floor.flags[i] = 0; lab.floor.ceil[i] = 3.; }
        }
        (lab.player.x, lab.player.y) = (w / 2., h / 2.);
        let id = lab.lab_beast(MobKind::Bats, x, y);
        lab.mobs[0].v = 0.99;
        for _ in 0..60 * 5 {
            lab.step(&Input::default());
            let Some(m) = lab.mobs.iter().find(|m| m.id == id) else { break };
            assert!(m.x > 0. && m.y > 0. && m.x < w && m.y < h, "seed {seed}: at {} {} of {w} {h}", m.x, m.y);
            near += (m.x < 1. || m.y < 1. || m.x > w - 1. || m.y > h - 1.) as u32;
        }
        assert!(lab.mobs.iter().all(|m| m.id != id || m.gone), "seed {seed}: they go, as before");
    } }
    if gem_asked::all("how many there are of all the seeds") { assert!(near > 0, "none of them ever got to the rim"); }
}

#[test]
fn the_guard_can_only_wound_where_its_pick_goes() {
    let blows = |side: f32, above: f32| {
        let mut w = meet(MobKind::Bonehand, false, 1.08);
        let x = w.player.x + side;
        let y = w.player.y - side * 0.3;
        place(&mut w, x, y);
        if above > 0. { (w.player.z, w.player.pz, w.player.vz, w.player.stood) = (above, above, -0.01, (x, y)); }
        let m = &mut w.mobs[0];
        m.set(Mode::Windup);
        (m.t, m.since) = (9., 9.);
        let mut blows = 0;
        for _ in 0..15 {
            w.events.clear();
            step(&mut w);
            assert!(above == 0. || w.player.z > 2.3, "the jump must still be above the pick");
            blows += w.events.iter().filter(|e| e.kind == Ev::Hurt).count();
        }
        blows
    };
    assert_eq!(blows(0., 0.), 1, "the pick makes one contact in front");
    assert_eq!(blows(1.02, 0.), 0, "the pick never reaches the player off the weapon's side");
    assert_eq!(blows(0., 3.2), 0, "the pick goes underneath an airborne player");
}

#[test]
fn another_body_can_stop_a_guard_pick_once() {
    let blow = |x: f32| {
        let mut w = meet(MobKind::Bonehand, false, 1.08);
        let id = w.lab_beast(MobKind::Rat, x, 6.04);
        let peer = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        // Keep the rat at the height of the pick for this one swing.
        peer.set(Mode::Stagger);
        (peer.timer, peer.face, peer.h, peer.stuck) = (9., UP, 1., 3.);
        let m = &mut w.mobs[0];
        m.set(Mode::Windup);
        (m.t, m.since) = (9., 9.);
        let (mut delver, mut creature) = (0, 0);
        for _ in 0..15 {
            w.events.clear();
            step(&mut w);
            delver += w.events.iter().filter(|e| e.kind == Ev::Hurt).count();
            let hits = w.events.iter().filter(|e| e.kind == Ev::Hit).count();
            if hits > 0 {
                let guard = &w.mobs[0];
                assert_eq!(guard.mode, Mode::Stagger, "the guard has to recover after striking the rat");
                let limp = guard.limp.as_ref().expect("the guard keeps the stopped arm in its active rig");
                let f = guard.figure();
                let bones = gem_matter::bones::frame(f);
                assert!(plan(f).slots.iter().any(|s| s.zone == Zone::Held && bones.of[s.part as usize] == limp.met),
                    "the stopped bone is one carrying the pick");
            }
            creature += hits;
        }
        (delver, creature)
    };
    assert_eq!(blow(9.1), (0, 1), "one hit on the body across the pick's path");
    assert_eq!(blow(10.52), (1, 0), "the delver is hit with the same swing when the peer is to the side");
}
