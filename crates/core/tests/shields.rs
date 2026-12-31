//! What is held in front, and what breaks in the hand.

use gem_core::snaps::{Blade, Broke};
use gem_core::map::{Floor, MobKind, ThingKind};
use gem_core::*;
use gem_matter::{Figure, Stuff, Zone, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
const DOWN: f32 = -UP;

/// Open floor, and one guard on it who looks at the player from `d` away, with his shield up if he has one.
fn meet(clad: bool, shield: bool, d: f32) -> World {
    let mut w = World::lab(5);
    (w.floor.things, w.floor.made) = Default::default();
    w.mobs.clear();
    place(&mut w, 9.5, 6. + d);
    let id = w.lab_guard(9.5, 6., clad);
    w.player.safe_until = 0.;
    w.mobs[0].face = DOWN;
    (w.mobs[0].hp, w.mobs[0].max_hp) = (40, 40);
    if shield { w.lab_shield(Some(id)); }
    still(&mut w, 0.7);
    w.events.clear();
    w
}
fn place(w: &mut World, x: f32, y: f32) { (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y); }
fn step(w: &mut World, i: Input) { w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); w.audit().unwrap(); }
/// Time goes by and the first of them stays where he is, awake and doing nothing.
fn hold(w: &mut World, i: Input) {
    if let Some(m) = w.mobs.first_mut().filter(|m| m.mode != Mode::Dead) { (m.x, m.y) = (9.5, 6.); if m.mode != Mode::Idle || m.t > 2. { m.set(Mode::Idle); } }
    step(w, i);
}
fn still(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { hold(w, Input::default()); } }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
/// One blow from where the player is.
fn blow(w: &mut World) { let a = (6. - w.player.y).atan2(9.5 - w.player.x); for k in 0..90 { hold(w, Input { aim: Some(a), attack: k == 0, ..Default::default() }); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether + w.player.gear.worth() }
/// Whether a blow has got to him: to what he wears, or to him.
fn reached(w: &World) -> bool { let m = &w.mobs[0]; m.hp < 40 || m.clad && m.armour() < 1. }
fn boards(w: &World) -> u32 { w.mobs[0].shield.as_ref().map_or(0, |h| h.body.left) }
fn mine(w: &World) -> u32 { w.player.gear.shield.as_ref().map_or(0, |b| b.left) }
fn whole() -> u32 { plan(Figure::Shield).slots.len() as u32 }
fn on_floor(w: &World) -> Option<&lost::Lost> { w.lost.iter().find(|l| l.figure == Figure::Shield) }
/// He strikes the player once, from `a` round from where they look. Says whether it hurt.
fn struck(w: &mut World, a: f32) -> bool {
    w.mobs.clear();
    w.events.clear();
    (w.player.safe_until, w.player.lives) = (0., 9);
    let (x, y) = (w.player.x + (UP + a).cos(), w.player.y + (UP + a).sin());
    let id = w.lab_guard(x, y, false);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.face = (w.player.y - y).atan2(w.player.x - x);
    m.set(Mode::Windup);
    for _ in 0..50 { step(w, Input::default()); }
    w.mobs.clear();
    saw(w, Ev::Hurt)
}

#[test]
fn it_stops_a_blow_from_the_front_and_none_from_behind() {
    // Those in armour are who comes with one, and anybody may take one up.
    for (arm, clad) in [Weapon::Sword, Weapon::Spear, Weapon::Axe].into_iter().flat_map(|a| [(a, true), (a, false)]) {
        let mut w = meet(clad, true, 1.2);
        w.player.weapon = arm;
        blow(&mut w);
        assert!(saw(&w, Ev::Blocked) && !reached(&w), "{arm:?}: {}", w.mobs[0].hp);
        assert!(boards(&w) < whole(), "{arm:?} leaves its mark");
        let hit = w.events.iter().find(|e| e.kind == Ev::Hit).expect("the weapon met the shield");
        assert!(hit.shielded_impact());
        assert_eq!(hit.impact_seat(), Some(0));
        // Round behind him, and from the side.
        for (x, y) in [(9.5, 4.8), (10.7, 6.)] {
            let mut w = meet(clad, true, 1.2);
            w.player.weapon = arm;
            place(&mut w, x, y);
            blow(&mut w);
            assert!(reached(&w) && boards(&w) == whole(), "{arm:?} from {x} {y}: {}", w.mobs[0].hp);
            let hit = w.events.iter().find(|e| e.kind == Ev::Hit).expect("the weapon reached the body");
            assert!(!hit.shielded_impact());
            assert_eq!(hit.impact_seat(), Some(0));
        }
    }
}

#[test]
fn over_it_there_is_nothing() {
    for (pitch, clad) in [(0.35, false), (0.42, false), (0.35, true), (0.42, true)] {
        let mut w = meet(clad, true, 1.2);
        for k in 0..60 { hold(&mut w, Input { attack: k == 0, pitch, ..Default::default() }); }
        assert!(reached(&w) && boards(&w) == whole(), "{pitch}: {} {} of {}", w.mobs[0].hp, boards(&w), whole());
    }
}

#[test]
fn it_is_chopped_through_and_then_does_nothing() {
    for (arm, most, clad) in [(Weapon::Sword, 7), (Weapon::Axe, 5), (Weapon::Pistol, 5)].into_iter().flat_map(|(a, n)| [(a, n, true), (a, n, false)]) {
        let mut w = meet(clad, true, 1.2);
        w.equip(arm);
        w.player.charges = 24;
        still(&mut w, 1.);
        let mut n = 0;
        while !reached(&w) { n += 1; assert!(n < 20, "{arm:?} never gets through"); blow(&mut w); if arm == Weapon::Pistol { still(&mut w, 1.); } }
        println!("{arm:?} {clad}: through at blow {n}, {} of {} left", boards(&w), whole());
        assert!((2..=most).contains(&n), "{arm:?} took {n}");
    }
}

#[test]
fn a_kick_drives_it_aside() { for clad in [true, false] { kicked_aside(clad); } }
fn kicked_aside(clad: bool) {
    let mut w = meet(clad, true, 1.2);
    hold(&mut w, Input { kick: true, ..Default::default() });
    // Take the first opening, when both feet are back down.
    for _ in 0..60 {
        if w.player.act != Act::Kick { break; }
        hold(&mut w, Input::default());
    }
    assert_ne!(w.player.act, Act::Kick);
    assert!(!w.mobs[0].guards());
    w.player.ready_at = 0.;
    blow(&mut w);
    assert!(reached(&w) && boards(&w) == whole());
    still(&mut w, 1.5);
    assert!(w.mobs[0].guards(), "and he has it up again");
}

/// The arm goes with whoever straightens up after a kick, and no faster than an arm turns: the blade never leaps.
#[test]
fn a_blow_goes_with_whoever_straightens_up_no_faster_than_an_arm_turns() {
    use gem_matter::hands::{BLOW_LANDS, LIVE_SPAN};
    let most = gem_core::tuning::contact::LINE_TURNS * gem_core::tuning::DT;
    let mut goes = 0;
    for arm in [Weapon::Sword, Weapon::Axe, Weapon::Maul] { for clad in [true, false] { for later in [0, 6, 12, 20] {
        let mut w = meet(clad, true, 1.2);
        if !w.player.weapons.contains(&arm) { w.player.weapons.push(arm); }
        w.player.weapon = arm;
        hold(&mut w, Input { kick: true, ..Default::default() });
        for _ in 0..60 { if w.player.act != Act::Kick { break; } hold(&mut w, Input::default()); }
        for _ in 0..later { hold(&mut w, Input::default()); }
        w.player.ready_at = 0.;
        let mut line: Option<(f32, f32)> = None;
        for k in 0..60 {
            hold(&mut w, Input { attack: k == 0, ..Default::default() });
            let p = &w.player;
            if p.act != Act::Attack { if line.is_some() { break; } continue; }
            if p.act_t / p.swing_times().0 * BLOW_LANDS < LIVE_SPAN.0 { continue; }
            // The first one is the line as it was chosen, or one turn from there.
            if let Some(was) = line {
                let turned = (p.swing.lean.0 - was.0).hypot(p.swing.lean.1 - was.1);
                assert!(turned <= most + 1e-5, "{arm:?}, clad {clad}, {later} ticks later: the line turns {turned} in a tick, and an arm {most}");
                goes += (turned > 0.) as u32;
            }
            line = Some(p.swing.lean);
            // The tick it strikes in counts as well.
            if p.swing.met > 0. { break; }
        }
        assert!(line.is_some(), "{arm:?} never comes down");
    } } }
    assert!(goes > 0, "nobody was followed");
}

#[test]
fn a_kick_below_the_shield_leaves_it_raised() {
    use gem_core::tuning::{kick::{DROPS, HIGHEST, LOWEST, SOLE}, wall_pose::SKIN};

    let setup = meet(false, true, 1.2);
    let pitch = -1.2_f32;
    let guard = &setup.mobs[0];
    let mut parts = Vec::new();
    let mut spare = Default::default();
    guard.stand_shield(&setup, 1., &mut parts, &mut spare);
    let shield = plan(Figure::Shield);
    let boot = |at: gem_matter::V| {
        let d = (at.0 - setup.player.x).hypot(at.1 - setup.player.y);
        (setup.player.eyes() + pitch.tan() * d - DROPS).clamp(LOWEST, HIGHEST)
    };
    let clearance = shield.slots.iter().map(|slot| {
        let at = parts[slot.part as usize].put(slot.at);
        at.2 - shield.grain * slot.big * SKIN - boot(at) - SOLE
    }).fold(f32::INFINITY, f32::min);
    assert!(clearance > 0., "the low kick clears the held shield by {clearance}");
    guard.stand_in(&setup, 1., &mut parts, &mut spare);
    assert!(plan(guard.figure()).slots.iter().filter(|s| matches!(s.zone, Zone::LegL | Zone::LegR)).any(|slot| {
        let at = parts[slot.part as usize].put(slot.at);
        (at.0 - setup.player.x).hypot(at.2 - boot(at)) < SOLE
            && (at.0 - setup.player.x).hypot(at.1 - setup.player.y) < gem_core::tuning::kick::REACH
    }), "the same low boot can reach a leg behind the shield");

    kick_at_raised_guard(setup.clone(), pitch, false);
    kick_at_raised_guard(setup, 0., true);
}

#[test]
fn a_level_kick_can_pass_through_an_opening_in_a_raised_shield() {
    use gem_core::tuning::{kick::{DROPS, SOLE}, wall_pose::SKIN};

    let setup = meet(false, true, 1.2);
    let guard = &setup.mobs[0];
    let mut parts = Vec::new();
    guard.stand_shield(&setup, 1., &mut parts, &mut Default::default());
    let shape = plan(Figure::Shield);
    let boot = (setup.player.x, setup.player.eyes() - DROPS);
    let distance = |slot: &gem_matter::Slot| {
        let part = &parts[slot.part as usize];
        let at = part.put(slot.at);
        let scale = part.turn.0.len().max(part.turn.1.len()).max(part.turn.2.len());
        (at.0 - boot.0).hypot(at.2 - boot.1) - shape.grain * slot.big * scale * SKIN
    };
    assert!(shape.slots.iter().any(|slot| distance(slot) < SOLE), "the level path meets the intact shield");
    let mut cut = setup.clone();
    cut.lab_shield_lacks(guard.id, |i| distance(&shape.slots[i]) < SOLE + 0.1);
    let body = &cut.mobs[0].shield.as_ref().unwrap().body;
    assert!(body.left > whole() / 2 && body.left < whole(), "plenty of the frame and boards remain");
    assert!(shape.slots.iter().zip(&body.skin).all(|(slot, skin)| !skin.held || distance(slot) > SOLE));

    kick_at_raised_guard(cut, 0., false);
    kick_at_raised_guard(setup, 0., true);
}

#[test]
fn a_hard_kick_damages_the_surface_it_reaches() {
    let mut setup = meet(false, true, 1.2);
    setup.lab_limb(gem_core::limbs::Place::Legs, Stuff::Iron, 1.);
    assert!(setup.stamp().is_some_and(|harm| harm > 0));
    let (hp, held) = (setup.mobs[0].hp, boards(&setup));

    let shield = kick_at_raised_guard(setup.clone(), 0., true);
    assert!(saw(&shield, Ev::Blocked) && boards(&shield) < held,
        "the board contact damages the shield, leaving {} of {held} grains", boards(&shield));
    assert_eq!(shield.mobs[0].hp, hp, "the boards take the hard kick");

    let leg = kick_at_raised_guard(setup, -1.2, false);
    assert!(leg.mobs[0].hp < hp, "the hard kick reaches the leg below the boards");
    assert_eq!(boards(&leg), held);
}

#[test]
fn an_iron_boot_needs_closing_speed_to_break_the_boards() {
    let mut w = meet(false, true, 1.2);
    w.lab_limb(gem_core::limbs::Place::Legs, Stuff::Iron, 1.);
    let held = boards(&w);
    let from = (w.player.x, w.player.y);
    let at = (w.mobs[0].x, w.mobs[0].y);
    let hits = |vy: f32| {
        let mut w = w.clone();
        w.mobs[0].flung = (0., vy);
        w.lab_strikes(from, at, 0., true);
        let hit = w.events.iter().find(|e| e.kind == Ev::Kick).expect("the boot swung");
        let (x, y, h) = (hit.x, hit.y, hit.h);
        let met = gem_core::blow::Met::of(hit.cells).expect("the boot caught the boards");
        ((x, y, h, met.on), boards(&w))
    };
    let (brush, blow) = (hits(1. - gem_core::tuning::kick::LEG), hits(0.));
    assert_eq!(brush.0, blow.0);
    assert!(brush.1 == held && blow.1 < held, "the same iron boot reaches the same board: brush={brush:?}, blow={blow:?}, held={held}");
}

fn kick_at_raised_guard(mut w: World, pitch: f32, intercepted: bool) -> World {
    assert!(w.mobs[0].guards());
    for k in 0..30 {
        w.events.clear();
        hold(&mut w, Input { pitch, kick: k == 0, ..Default::default() });
        let Some(hit) = w.events.iter().find(|e| e.kind == Ev::Kick) else { continue };
        let contact = gem_core::blow::Met::of(hit.cells).expect("the boot makes contact");
        let guard = &w.mobs[0];
        let shield = guard.shield.as_ref().expect("the guard still carries the boards");
        assert!(guard.flung.1 < 0., "the boot launched the guard at pitch {pitch}");
        assert_eq!(shield.aside > w.time, intercepted, "contact with {:?} at pitch {pitch}", contact.on);
        assert_eq!(guard.guards(), !intercepted, "shield position after contact at pitch {pitch}");
        return w;
    }
    panic!("the kick at pitch {pitch} did not land");
}

#[test]
fn it_burns() {
    let mut w = meet(false, true, 1.2);
    w.lab_blade();
    blow(&mut w);
    assert!(w.mobs[0].shield.as_ref().unwrap().body.hot > 0 && !w.mobs[0].burning(), "it is what stopped the blade that burns");
    place(&mut w, 9.5, 11.);
    for _ in 0..40 * 60 { hold(&mut w, Input::default()); if boards(&w) == 0 { break; } }
    assert_eq!(boards(&w), 0, "to the end");
    assert!(saw(&w, Ev::Splits));
}

#[test]
fn it_falls_with_the_arm_and_goes_from_hand_to_hand() { for clad in [true, false] { handed_on(clad); } }
fn handed_on(clad: bool) {
    let mut w = meet(clad, true, 1.2);
    blow(&mut w);
    let (had, worth) = (boards(&w), all(&w));
    w.mobs[0].strip(&[Zone::ArmL]);
    let lost = worth - all(&w);
    still(&mut w, 1.);
    assert!(w.mobs[0].shield.is_none());
    let l = on_floor(&w).expect("it lies there");
    assert!(l.rests && l.body.left == had, "as it was");
    // Somebody else has a hand for it.
    let at = (l.at.0, l.at.1);
    w.player.ether = tuning::ether::ETHER_MAX;
    w.mobs.clear();
    place(&mut w, 9.5, 11.);
    let id = w.lab_guard(at.0 + 1., at.1 - 2., clad);
    w.mobs[0].set(Mode::Chase);
    w.mobs[0].timer = 30.;
    let mut n = 0;
    while w.mobs[0].shield.is_none() { step(&mut w, Input::default()); n += 1; assert!(n < 600, "{:?}", w.mobs[0].mode); }
    assert_eq!((boards(&w), w.mobs[0].id, on_floor(&w).is_none()), (had, id, true));
    println!("struck off, {lost} went with the arm");
}

/// The player over a shield on the floor.
fn found() -> World {
    let mut w = meet(false, true, 1.2);
    w.mobs[0].strip(&[Zone::ArmL]);
    still(&mut w, 1.);
    w.mobs.clear();
    let at = on_floor(&w).map(|l| (l.at.0, l.at.1)).unwrap();
    place(&mut w, at.0, at.1 + 0.7);
    step(&mut w, Input::default());
    w
}

#[test]
fn the_player_takes_it_up_and_it_is_in_front_while_the_lantern_is_down() {
    let mut w = found();
    let worth = all(&w);
    assert_eq!(w.prompt.as_ref().map(|p| p.text.as_str()), Some("Take up the shield"));
    step(&mut w, Input { use_: true, ..Default::default() });
    assert_eq!((mine(&w), on_floor(&w).is_none()), (whole(), true));
    assert!(w.player.lamp_up);
    wait(&mut w, 1.);
    assert!(struck(&mut w, 0.), "it hangs at the back");
    assert_eq!(mine(&w), whole());
    step(&mut w, Input { lamp: true, ..Default::default() });
    wait(&mut w, 0.5);
    assert!(!struck(&mut w, 0.) && saw(&w, Ev::Blocked), "and now it does not");
    let had = mine(&w);
    assert!(had < whole());
    let drawn = |w: &World| shields::hand(&w.player.gear, 0).left;
    let mut good = w.clone();
    good.lab_shield(None);
    assert!(drawn(&w) < drawn(&good), "the hole is in the one they see: {} of {}", drawn(&w), drawn(&good));
    for a in [1.7, -1.7, 3.1] { assert!(struck(&mut w, a), "from {a}"); }
    assert_eq!(mine(&w), had);
    // It does not last for ever.
    let mut n = 1;
    while !struck(&mut w, 0.) { n += 1; assert!(n < 30); }
    println!("a creature is through at blow {}", n + 1);
    assert!((3..12).contains(&n), "{n}");
    // Put down as the plates are, with its holes.
    let had = mine(&w);
    if had > 0 {
        step(&mut w, Input { drop_key: true, ..Default::default() });
        wait(&mut w, 1.);
        assert_eq!((mine(&w), on_floor(&w).map(|l| l.body.left)), (0, Some(had)));
    }
    assert!((all(&w) - worth).abs() < 0.05, "{worth} {}", all(&w));
}

#[test]
fn a_kick_with_it_up_is_a_harder_one() {
    #[derive(Debug)]
    struct Kick {
        launch_speed: f32,
        distance: f32,
        wall_speed: f32,
    }

    let kick = |x: f32, up: bool| {
        let mut floor = Floor::lab(5);
        floor.things.clear();
        floor.spawns.clear();
        floor.ground.fill(0.);
        for (tile, flags) in floor.tiles.iter().zip(&mut floor.flags) {
            if tile.open() { *flags = 0; }
        }
        let mut w = World::lab_on(floor);
        let y = 7.5;
        let aim = std::f32::consts::PI;
        place(&mut w, x + 1.2, y);
        w.player.face = aim;
        w.player.weapons = Weapon::MADE.to_vec();
        w.lab_shield(None);
        if !up { (w.player.lamp_up, w.player.gear.raise) = (true, 0.); }
        w.lab_guard(x, y, false);
        let guard = &mut w.mobs[0];
        guard.set(Mode::Idle);
        (guard.face, guard.since, guard.hp, guard.max_hp) = (0., 1., 40, 40);
        let mut result = Kick { launch_speed: 0., distance: 0., wall_speed: 0. };
        for k in 0..80 {
            w.events.clear();
            step(&mut w, Input { aim: Some(aim), kick: k == 0, ..Default::default() });
            let guard = &w.mobs[0];
            if saw(&w, Ev::Kick) {
                assert_eq!(w.player.guards(), up, "shield position on impact");
                result.launch_speed = -guard.flung.0;
            }
            result.distance = result.distance.max(x - guard.x);
            for hit in w.events.iter().filter(|e| e.kind == Ev::Land && (2. ..3.).contains(&e.x)) {
                result.wall_speed = result.wall_speed.max(hit.n);
            }
        }
        assert!(result.launch_speed > 0., "the boot launched the guard from {x}: {result:?}");
        (w.player.heft(w.delver), result)
    };

    let (mass_down, down) = kick(13.5, false);
    let (mass_up, up) = kick(13.5, true);
    assert_eq!(mass_up, mass_down, "both delvers carry the same shield");
    assert!(up.launch_speed > down.launch_speed, "open lane launch: {up:?} vs {down:?}");
    assert!(up.distance > down.distance + 0.5, "open lane travel: {up:?} vs {down:?}");
    assert_eq!((up.wall_speed, down.wall_speed), (0., 0.));

    let (_, short_down) = kick(4.5, false);
    let (_, short_up) = kick(4.5, true);
    assert!(short_up.launch_speed > short_down.launch_speed, "short lane launch: {short_up:?} vs {short_down:?}");
    assert!(short_up.wall_speed > short_down.wall_speed && short_down.wall_speed > 0.,
        "both guards hit the wall, with more speed from the harder kick: {short_up:?} vs {short_down:?}");
    assert!((short_up.distance - short_down.distance).abs() < 0.25,
        "the wall takes the extra speed with little difference in travel: {short_up:?} vs {short_down:?}");
}

/// Blows at a guard in iron until the blade goes, or not.
fn knocks(w: &mut World, n: usize) -> bool { for _ in 0..n { (w.mobs[0].hp, w.player.ready_at) = (40, 0.); blow(w); if saw(w, Ev::Snaps) { return true; } } false }

#[test]
fn a_worn_blade_snaps_on_iron_and_not_on_bone() {
    let mut bone = meet(false, false, 1.2);
    bone.mobs[0].strip(&[Zone::Held, Zone::Head]);
    bone.lab_worn_out();
    assert!(!knocks(&mut bone, 3), "bone is softer");
    // A good one does not, however hard the iron.
    let mut good = meet(true, false, 1.2);
    assert!(!knocks(&mut good, 2));

    // Nor does a head on a haft: that is thick, and has another way to go.
    for arm in [Weapon::Spear, Weapon::Axe] {
        let mut w = meet(true, false, 1.2);
        w.equip(arm);
        still(&mut w, 1.);
        w.lab_worn_out();
        assert!(!knocks(&mut w, 4), "{arm:?}");
    }

    let mut w = meet(true, false, 1.2);
    let (reach, force) = (Weapon::Sword.info().reach, w.wields());
    w.lab_worn_out();
    let (worth, tried) = (all(&w), w.fate.tries());
    assert!(knocks(&mut w, 6), "and iron is not");
    assert_eq!(w.player.gear.blades[0].broke, Broke::Snapped);
    assert!(w.wields().weight < force.weight * 0.8 && w.wields().edge < force.edge, "{:?} {force:?}", w.wields());
    // Its piece lies there whole, and is worth nothing to the purse.
    still(&mut w, 3.);
    let piece = w.lost.iter().find(|l| l.figure == Figure::WSword).expect("the rest of it");
    assert!(piece.rests && piece.body.left > 20);
    // Sparks off his plates are a find, and that is paid for.
    let paid = (w.fate.tries() - tried) as f32 * tuning::fate::PAYS;
    assert!((all(&w) - paid - worth).abs() < 0.05, "{worth} before, {} now and {paid} for what was found", all(&w));
    // Somebody with an empty hand has a use for the point of it.
    let mut other = w.clone();
    let at = (piece.at.0, piece.at.1);
    other.mobs.clear();
    place(&mut other, 9.5, 12.);
    other.lab_guard(at.0 + 0.8, at.1 - 1.5, false);
    step(&mut other, Input::default());
    other.mobs[0].strip(&[Zone::Held]);
    other.lost.retain(|l| l.figure == Figure::WSword);
    other.mobs[0].set(Mode::Chase);
    let mut n = 0;
    while other.lost.iter().any(|l| l.figure == Figure::WSword) { step(&mut other, Input::default()); n += 1; assert!(n < 600, "{:?}", other.mobs[0].mode); }
    assert!(!other.mobs[0].disarmed() && other.mobs[0].strikes().force.weight > 0.);
    // In the hand it is as short as it is.
    let sword = |w: &World| gear::hand(Figure::ArmSword, Some(Weapon::Sword), &w.player.gear, 0).left;
    let stump = sword(&w);
    // It reaches less far.
    let mut away = w.clone();
    place(&mut away, 9.5, 6. + 0.35 + reach - 0.1);
    away.events.clear();
    blow(&mut away);
    assert!(!saw(&away, Ev::Hit));
    // And still ends a fight.
    let mut n = 0;
    w.mobs[0].hp = 4;
    while w.mobs[0].mode != Mode::Dead { blow(&mut w); n += 1; assert!(n < 25); }
    println!("a stump kills in {n}");
    // Made whole over coals, for more than an edge costs.
    let cost = w.mending().unwrap().1;
    assert!(cost as f32 > tuning::gear::EDGE_ETHER + 5. && w.mend_price() > tuning::gear::MEND_PRICE, "{cost}");
    w.player.ether = 90.;
    let (x, y) = (w.player.x, w.player.y);
    let i = w.floor.add_thing(ThingKind::Brazier, x, y - 0.9, 0).id;
    w.floor.things[i].on = true;
    w.mobs.clear();
    w.lost.clear();
    wait(&mut w, 0.1);
    let text = w.prompt.clone().unwrap().text;
    assert!(text.starts_with("Mend your blade"), "{text}");
    step(&mut w, Input { use_: true, ..Default::default() });
    assert_eq!(*w.player.gear.blades, [Blade::default(); Weapon::ALL.len()]);
    assert!(sword(&w) > stump + 200, "{} {stump}", sword(&w));
}

/// What a bath made of it decides how many notches it bears; fire on it and water after that do nothing to the iron.
#[test]
fn hard_iron_snaps_sooner_and_tough_iron_does_not() {
    let with = |bath: Option<Stuff>, notches: u32| {
        let mut w = meet(true, false, 1.2);
        w.player.gear.irons.temper[0] = bath.map_or_else(Default::default, |b| gem_matter::temper::quenched(Stuff::Iron, 150, b).unwrap());
        w.player.gear.dull[0] = notches as f32 / tuning::gear::NICKS as f32;
        w
    };
    let bears = with(Some(Stuff::Water), 0).player.gear.bears(Weapon::Sword);
    assert!(bears < tuning::gear::NICKS);
    assert!(knocks(&mut with(Some(Stuff::Water), bears), 2), "hard");
    assert!(!knocks(&mut with(None, bears), 2), "as forged");
    assert!(!knocks(&mut with(Some(Stuff::Oil), tuning::gear::NICKS), 6), "tough");

    let mut w = meet(true, false, 1.2);
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 8.6); }
    w.lab_blade();
    for k in 0..60 { hold(&mut w, Input { aim: Some(DOWN), pitch: -0.75, attack: k == 0, ..Default::default() }); }
    assert!(!w.player.gear.temper(Weapon::Sword).any());
}

#[test]
fn a_creature_goes_on_with_a_stump() {
    let mut w = World::lab(5);
    (w.floor.things, w.floor.made) = Default::default();
    w.mobs.clear();
    w.lab_shield(None);
    wait(&mut w, 1.6);
    let worth = |w: &World| w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1;
    let id = w.lab_guard(9.5, 8.5, true);
    w.lab_brittle(id);
    let had = worth(&w);
    // Iron has to meet iron: the boss, for one.
    for _ in 0..8 {
        if saw(&w, Ev::Snaps) { break; }
        w.lab_shield(None);
        w.player.safe_until = 0.;
        w.lab_brittle(id);
        let m = &mut w.mobs[0];
        (m.x, m.y, m.face) = (9.5, 8.5, DOWN);
        m.set(Mode::Windup);
        for _ in 0..70 { step(&mut w, Input::default()); }
    }
    assert!(saw(&w, Ev::Snaps));
    let m = &w.mobs[0];
    assert!(!m.disarmed() && m.strikes().force.weight > 0., "he still has something to hit with");
    assert!((worth(&w) - had).abs() < 0.05, "{had} {}", worth(&w));
    assert!(w.lost.iter().any(|l| l.figure == Figure::Ironhand && l.suit.is_none()), "and the rest of it lies there");
}

#[test]
fn a_haft_burns_through_and_a_sword_does_not() {
    for (arm, burns) in [(Weapon::Sword, false), (Weapon::Spear, true), (Weapon::Axe, true)] {
        let mut w = meet(false, false, 4.);
        w.mobs.clear();
        w.equip(arm);
        wait(&mut w, 0.5);
        let mut told = false;
        for _ in 0..26 * 60 { if w.player.blade_lit_until <= w.time + 1. { w.lab_blade(); } step(&mut w, Input::default()); told |= w.notice.contains("charring"); if saw(&w, Ev::Snaps) { break; } }
        let b = w.player.gear.blades[arm as usize];
        assert_eq!((b.broke == Broke::Headless, told), (burns, burns), "{arm:?} {b:?}");
        if !burns { assert_eq!(b.char, 0.); continue; }
        wait(&mut w, 2.);
        assert!(w.lost.iter().any(|l| l.rests && l.body.skin.iter().any(|s| s.held && s.stuff == Stuff::Iron)), "the head is on the floor");
        // A stick is a poor thing, and it is something.
        let id = w.lab_guard(9.5, 6., false);
        let mut n = 0;
        place(&mut w, 9.5, 7.1);
        while w.mobs.iter().any(|m| m.id == id && m.mode != Mode::Dead) { n += 1; assert!(n < 25); blow(&mut w); }
    }
    // Put out in time it is only black.
    let mut w = meet(false, false, 4.);
    w.equip(Weapon::Axe);
    w.lab_blade();
    wait(&mut w, 15.);
    let b = w.player.gear.blades[Weapon::Axe as usize];
    assert!(b.broke == Broke::No && (0.2..0.8).contains(&b.char), "{b:?}");
}

#[test]
fn a_charge_goes_up_iron_and_not_up_wood() {
    let mut hurt = vec![];
    for arm in [Weapon::Sword, Weapon::Spear, Weapon::Axe] {
        let mut w = meet(false, false, 1.6);
        for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 5.6); }
        w.equip(arm);
        still(&mut w, 1.);
        assert!(!w.live(9.5, 6.));
        w.lab_arc(9.5, 6.);
        assert!(w.live(9.5, 6.) && !w.live(w.player.x, w.player.y));
        w.player.safe_until = 0.;
        let lives = w.player.lives;
        blow(&mut w);
        hurt.push(w.player.lives < lives);
        still(&mut w, 2.);
        assert!(!w.live(9.5, 6.), "it is gone in a moment");
    }
    assert_eq!(hurt, [true, false, false]);
    // Standing in one it comes twice to who has iron in the hand, and once to who has not; and to a gaoler who strikes them there.
    let stood = |arm: Weapon| {
        let mut w = meet(false, false, 4.);
        w.mobs.clear();
        for _ in 0..3 { w.lab_pour(Stuff::Water, w.player.x, w.player.y); }
        w.equip(arm);
        wait(&mut w, 1.);
        (w.player.lives, w.player.safe_until) = (9, 0.);
        w.lab_arc(w.player.x, w.player.y);
        wait(&mut w, 2.4);
        9 - w.player.lives
    };
    assert_eq!([Weapon::Sword, Weapon::Spear].map(stood), [2, 1]);
    let strikes = |clad: bool| {
        let mut w = meet(clad, false, 1.);
        for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 7.3); }
        w.equip(Weapon::Spear);
        still(&mut w, 1.);
        w.lab_arc(w.player.x, w.player.y);
        (w.mobs[0].hp, w.player.lives, w.player.safe_until) = (40, 9, 0.);
        assert!(w.live(w.player.x, w.player.y) && !w.live(9.5, 6.));
        w.mobs[0].set(Mode::Windup);
        for _ in 0..70 { step(&mut w, Input::default()); if w.mobs[0].hp < 40 { return true; } }
        false
    };
    assert_eq!((strikes(true), strikes(false)), (true, false));
    // The other way about: a sword of the gaoler's is iron, and a miner's pick is not to the hand.
    let one = |clad: bool| { let mut w = meet(clad, false, 3.); w.mobs[0].hand_leads() && { w.mobs[0].strip(&[Zone::Held]); !w.mobs[0].hand_leads() } };
    assert_eq!((one(true), one(false)), (true, false));
}

#[test]
fn a_save_brings_all_of_it_back() {
    let mut w = World::new(11, Delver::ALL[0]);
    let mut other = found();
    step(&mut other, Input { use_: true, ..Default::default() });
    step(&mut other, Input { lamp: true, ..Default::default() });
    wait(&mut other, 0.5);
    struck(&mut other, 0.);
    w.player.gear = other.player.gear.clone();
    assert!(mine(&w) > 0 && mine(&w) < whole());
    w.player.gear.blades[..3].copy_from_slice(&[Blade { broke: Broke::Snapped, ..Default::default() }, Blade { char: 0.4, ..Default::default() }, Blade { broke: Broke::Headless, ..Default::default() }]);
    w.player.gems = 99;
    let stairs = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).map(|t| (t.x, t.y)).unwrap();
    w.mobs.clear();
    place(&mut w, stairs.0, stairs.1 + 0.4);
    for _ in 0..5 { let a = (stairs.1 - w.player.y).atan2(stairs.0 - w.player.x); w.step(&Input { aim: Some(a), use_: w.prompt.as_ref().is_some_and(|p| p.text.starts_with("Pay")), ..Default::default() }); }
    assert_eq!(w.depth, 2);
    let text = w.checkpoint().to_string();
    let back = World::resume(&text).unwrap();
    back.audit().unwrap();
    let holes = |w: &World| w.player.gear.shield.as_ref().unwrap().skin.iter().map(|s| s.held).collect::<Vec<_>>();
    assert_eq!(holes(&back), holes(&w), "the same holes");
    assert_eq!(back.player.gear.blades, w.player.gear.blades);
    assert_eq!(back.checkpoint(), text);
    let old: String = text.split(' ').filter(|p| !["shield=", "blades="].iter().any(|k| p.starts_with(k))).collect::<Vec<_>>().join(" ");
    let old = World::resume(&old).expect("a save from before there was any of this");
    assert!(old.player.gear.shield.is_none() && *old.player.gear.blades == [Blade::default(); Weapon::ALL.len()]);
    for (from, to) in [("shield=", "shield=zz"), ("blades=1:0", "blades=9:NaN"), ("blades=1", "blades=2")] { assert!(text.contains(from)); World::resume(&text.replace(from, to)).unwrap().audit().unwrap(); }
}

#[test]
fn a_few_of_those_in_armour_have_one() {
    let (mut guards, mut clad, mut held) = (0, 0, 0);
    for seed in gem_asked::seeds(60) {
        let mut w = World::new(seed, Delver::ALL[0]);
        for depth in 1..=tuning::FLOORS {
            if depth > 1 { let text = w.checkpoint().replace(&format!("depth={}", depth - 1), &format!("depth={depth}")); w = World::resume(&text).unwrap(); }
            for m in w.mobs.iter().filter(|m| m.kind == MobKind::Bonehand) { guards += 1; clad += m.clad as u32; held += m.shield.is_some() as u32; assert!(m.clad || m.shield.is_none()); }
        }
    }
    println!("{held} shields among {clad} in armour and {guards} guards");
    if gem_asked::all("how many there are of all the seeds") { assert!(held > 10 && held * 3 < clad, "{held} of {clad}"); }
}

#[test]
fn whoever_comes_too_late_for_one_gets_up_again() {
    let mut w = found();
    let at = on_floor(&w).map(|l| (l.at.0, l.at.1)).unwrap();
    place(&mut w, 9.5, 12.);
    let id = w.lab_guard(at.0, at.1 - 0.4, false);
    w.mobs[0].set(Mode::Kneel);
    // A sword somebody has lost, which he has no use for.
    let mut other = w.mobs[0].clone();
    other.strip(&[Zone::Loose]);
    let l = w.lost.iter_mut().find(|l| l.figure == Figure::Shield).unwrap();
    (l.figure, l.body, l.suit) = (Figure::Bonehand, other.body, None);
    for _ in 0..180 { step(&mut w, Input::default()); }
    assert!(w.mobs[0].id == id && w.mobs[0].mode != Mode::Kneel && w.lost.len() == 1);
}

#[test]
fn it_is_down_while_a_gun_is_loaded() {
    let mut w = World::lab(5);
    w.mobs.clear();
    wait(&mut w, 1.6);
    w.equip(Weapon::Pistol);
    w.lab_shield(None);
    wait(&mut w, 1.);
    assert!(w.player.guards());
    step(&mut w, Input { attack: true, ..Default::default() });
    let mut n = 0;
    while w.time < w.player.ready_at { assert!(n < 9 || !w.player.guards(), "both hands are at the gun"); step(&mut w, Input::default()); n += 1; }
    assert!(n > 40);
    wait(&mut w, 0.4);
    assert!(w.player.guards());
}

#[test]
fn each_hand_can_take_and_lose_its_own_shield() {
    use gem_core::wield::Hand::{Left, Right};
    let mut w = found();
    w.lab_shield(None);
    assert!(w.ready_shield_in(Right).is_empty());
    assert!(w.player.gear.shield_in(Left).is_none());
    assert_eq!(w.player.gear.shield_in(Right).unwrap().left, whole());
    assert!(w.ready_shield_in(Left).is_empty());
    step(&mut w, Input { use_: true, ..Default::default() });
    assert!(on_floor(&w).is_none());
    assert_eq!(w.player.gear.shield_in(Right).unwrap().left, whole());
    assert!(w.ready_shield_in(Right).is_empty());
    wait(&mut w, 0.6);
    assert!(w.player.guards_with(Left) && w.player.guards_with(Right));
    for (a, hand) in [(-0.15, Left), (0.15, Right)] {
        let had = w.player.gear.shield_in(hand).unwrap().left;
        let other = w.player.gear.shield_in(hand.other()).unwrap().left;
        assert!(!struck(&mut w, a) && saw(&w, Ev::Blocked));
        assert!(w.player.gear.shield_in(hand).unwrap().left < had);
        assert_eq!(w.player.gear.shield_in(hand.other()).unwrap().left, other);
    }
}

#[test]
fn the_other_hand_can_counter_after_a_block() {
    use gem_core::wield::Hand::{Left, Right};
    for shield in [Left, Right] {
        let mut w = meet(false, false, 1.2);
        w.mobs.clear();
        let other = shield.other();
        assert!(w.equip_in(shield, Weapon::Sword).is_empty());
        w.player.weapons.push(Weapon::Knife);
        assert!(w.equip_in(other, Weapon::Knife).is_empty());
        w.lab_shield(None);
        assert!(w.ready_shield_in(shield).is_empty());
        wait(&mut w, 0.6);
        let id = w.lab_guard(9.5, 6.2, false);
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        m.face = DOWN;
        m.set(Mode::Windup);
        for _ in 0..50 {
            step(&mut w, Input::default());
            if saw(&w, Ev::Blocked) { break; }
        }
        assert!(w.events.iter().any(|e| e.guarding_hand() == Some(shield)), "{shield:?} caught the blow");
        step(&mut w, Input { attack: other == Right, offhand: other == Left, ..Default::default() });
        assert_eq!((w.player.weapon_hand(), w.player.weapon, w.player.act), (other, Weapon::Knife, Act::Attack));
        assert!(w.player.arms.quick, "the attack after guarding with {shield:?} used the counter");
    }
}
