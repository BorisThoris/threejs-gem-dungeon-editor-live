//! What happens to what comes off. Each on a floor small enough to reason about.

use gem_core::map::{self, MobKind, RoomKind, ThingKind, Tile};
use gem_core::tuning::ether::*;
use gem_core::*;

/// Nobody else about, no furniture, and one Bonehand `d` in front of the player in a straight open line.
fn stage(d: f32) -> World {
    // At most three read-only starting positions per binary. Do not retain arbitrary distances.
    use std::sync::OnceLock;
    static COMMON: [OnceLock<World>; 3] = [const { OnceLock::new() }; 3];
    match [1.8, 4., 5.].iter().position(|&x| x == d) {
        Some(i) => COMMON[i].get_or_init(|| prepare(d)).clone(),
        None => prepare(d),
    }
}
fn prepare(d: f32) -> World {
    for seed in 0..300 {
        let mut w = World::new(seed, Delver::ALL[0]);
        (w.floor.things, w.floor.made) = Default::default();
        // Nor what `first` lays down there.
        w.lost.clear();
        let f = &w.floor;
        let Some(mut m) = w.mobs.iter().find(|m| m.kind == MobKind::Bonehand).cloned() else { continue };
        // Three rays side by side, so that a body fits down the line as well as a look.
        let open = |x: f32, y: f32, a: f32| [-0.45, 0., 0.45].iter().all(|s| nav::ray(f, x - a.sin() * s, y + a.cos() * s, a, 12.) > d + 1.5);
        let Some((x, y, a)) = f.rooms.iter().filter(|r| matches!(r.kind, RoomKind::Start | RoomKind::Normal)).flat_map(|r| (0..r.w * r.h).map(move |k| ((r.x + k % r.w) as f32 + 0.5, (r.y + k / r.w) as f32 + 0.5)))
            .filter(|(x, y)| f.tile(*x, *y) == Tile::Floor && f.flags[f.idx(*x, *y)] & map::SOLID == 0).flat_map(|(x, y)| (0..4).map(move |k| (x, y, k as f32 * std::f32::consts::FRAC_PI_2))).find(|(x, y, a)| open(*x, *y, *a)) else { continue };
        (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y);
        (m.x, m.y) = (x + a.cos() * d, y + a.sin() * d);
        (m.px, m.py) = (m.x, m.y);
        m.set(Mode::Idle);
        w.mobs = vec![m];
        w.player.face = a;
        w.player.lives = 1;
        w.player.lamp_up = false;
        w.step(&Input { aim: Some(a), ..Default::default() });
        w.events.clear();
        return w;
    }
    panic!("no floor starts in the open")
}
fn still(w: &mut World, s: f32) { let a = w.player.face; for _ in 0..(s * 60.) as u32 { w.step(&Input { aim: Some(a), ..Default::default() }); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
/// Looks the other way, so nothing comes.
fn turn_away(w: &mut World) { w.player.face += std::f32::consts::PI; }
/// Ether's worth of everything there is: on bodies, on the floor and in the purse.
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
/// Takes `share` of the Bonehand off with a blow, and leaves what came off where it fell.
fn cut(share: f32, d: f32) -> World {
    let mut w = stage(d);
    let m = &mut w.mobs[0];
    (m.max_hp, m.hp) = (100, (tuning::CUT_SHARE * Weapon::Pistol.info().damage as f32 / share) as i32);
    shoot(&mut w);
    // Close by, it would hit back, and that is another test.
    if d < 3. { w.mobs.clear(); }
    turn_away(&mut w);
    still(&mut w, 0.6);
    w
}
/// Which way and how high to aim. Whoever is whole is met by a level ball; whoever has lost something only where there is some of them left.
fn sights(w: &World) -> (f32, f32) {
    use gem_matter::{V, Zone, plan};
    let m = &w.mobs[0];
    if m.whole() { return (w.player.face, 0.); }
    let (mut parts, mut spare) = (vec![], [vec![], vec![]]);
    m.stand(1., &mut parts, &mut spare);
    let left: Vec<V> = plan(m.figure()).slots.iter().zip(&m.body.skin).filter(|(s, k)| k.held && !matches!(s.zone, Zone::Held | Zone::Loose)).map(|(s, _)| parts[s.part as usize].put(s.at)).collect();
    if left.is_empty() { return (w.player.face, 0.); }
    let middle = left.iter().fold(V::default(), |sum, v| sum + *v) * (1. / left.len() as f32);
    let at = *left.iter().min_by(|a, b| (**a - middle).len().total_cmp(&(**b - middle).len())).unwrap();
    let (dx, dy) = (at.0 - w.player.x, at.1 - w.player.y);
    let eye = w.floor.ground_at(w.player.x, w.player.y) + w.player.eyes() - 0.1;
    (dy.atan2(dx), (at.2 + m.z - eye).atan2(dx.hypot(dy)))
}
/// Pulls the trigger, and looks there until the ball is out.
fn fires(w: &mut World, s: f32) {
    let (a, pitch) = sights(w);
    w.step(&Input { attack: true, aim: Some(a), pitch, ..Default::default() });
    for _ in 0..(s * 60.) as u32 { w.step(&Input { aim: Some(a), pitch, ..Default::default() }); }
}
fn shoot(w: &mut World) {
    w.player.weapons.push(Weapon::Pistol);
    w.equip(Weapon::Pistol);
    w.player.ready_at = 0.;
    fires(w, 0.1);
}

#[test]
fn a_ball_takes_grains_off_and_nothing_goes_missing() {
    let mut w = stage(4.);
    let whole = all(&w);
    (w.mobs[0].max_hp, w.mobs[0].hp) = (40, 10);
    shoot(&mut w);
    assert!(saw(&w, Ev::Shed) && w.loose().0 > 50, "{:?}", w.loose());
    assert!(!w.mobs[0].whole());
    assert!((all(&w) - whole).abs() < 0.01, "{} {whole}", all(&w));
    turn_away(&mut w);
    still(&mut w, 3.);
    assert!((all(&w) - whole).abs() < 0.01, "and lying there changes nothing: {} {whole}", all(&w));
    assert!(w.grains.iter().filter(|g| g.mind == ether::Mind::Lie).count() > 50, "they come to rest");
}

#[test]
fn grains_that_are_looked_at_become_ether_and_those_behind_you_do_not() {
    let mut w = cut(0.5, 1.8);
    still(&mut w, 1.);
    let lying = w.loose().1;
    assert!(w.player.ether < 1. && lying > 2., "{} {lying}", w.player.ether);
    let had = w.player.ether + lying;
    turn_away(&mut w);
    still(&mut w, 3.);
    assert!(saw(&w, Ev::Unravel) && saw(&w, Ev::Grain));
    assert!(w.player.ether > had * 0.4 && w.player.ether + w.loose().1 - had < 0.01, "{} of {had}", w.player.ether);
}

#[test]
fn grains_left_alone_go_home() {
    let mut w = cut(0.3, 5.);
    let (left, hp) = (w.mobs[0].body.left, w.mobs[0].hp);
    let mut healed = false;
    for _ in 0..60 * 16 { let a = w.player.face; w.player.lives = 3; w.step(&Input { aim: Some(a), ..Default::default() }); healed |= saw(&w, Ev::Knit); }
    assert!(healed && w.mobs[0].body.left > left && w.mobs[0].hp >= hp, "{} from {left}", w.mobs[0].body.left);
}

#[test]
fn enough_grains_stand_up_and_light_stops_them() {
    for lit in [false, true] {
        let mut w = stage(4.);
        w.mobs[0].hp = 1;
        shoot(&mut w);
        assert_eq!(w.mobs[0].mode, Mode::Dead);
        assert!(w.loose().1 > HUSK_WORTH);
        // Too far to take, inside the beam.
        (w.player.lamp_up, w.player.oil) = (lit, 90.);
        let mut rose = false;
        for _ in 0..60 * 20 { let a = w.player.face; w.player.lives = 3; w.step(&Input { aim: Some(a), ..Default::default() }); rose |= w.mobs.iter().any(|m| m.kind == MobKind::Husk && m.body.left > 300); if rose { break; } }
        assert_eq!(rose, !lit, "lamp {lit}, {:?} loose", w.loose());
    }
}

#[test]
fn a_kicked_brazier_burns_what_is_beside_it() {
    let mut w = stage(5.);
    w.mobs.clear();
    let (x, y, a) = (w.player.x, w.player.y, w.player.face);
    let b = w.floor.add_thing(ThingKind::Brazier, x + a.cos() * 0.9, y + a.sin() * 0.9, 0).id;
    w.floor.things[b].on = true;
    let c = w.floor.add_thing(ThingKind::Crate, x + a.cos() * 1.9, y + a.sin() * 1.9, 0).id;
    w.step(&Input { kick: true, aim: Some(a), ..Default::default() });
    still(&mut w, 0.4);
    assert!(!w.floor.things[b].on && saw(&w, Ev::Ignite), "it fell and caught");
    w.player.lives = 9;
    still(&mut w, 14.);
    assert!(w.floor.things[c].gone, "the crate is ash");
    // It may have found a door by then, and nothing else: stone does not burn.
    let door = |w: &World, f: &Fire| w.floor.door_at[(f.y * w.floor.w + f.x) as usize] >= 0;
    assert!(w.fires.iter().all(|f| door(&w, f)), "{:?}", w.fires);
    still(&mut w, 16.);
    assert!(w.fires.is_empty(), "and the fire is over");
}

#[test]
fn fire_goes_from_grain_to_grain_and_ends_them() {
    let mut w = stage(5.);
    w.player.lives = 9;
    let (x, y) = (w.mobs[0].x, w.mobs[0].y);
    w.fires.push(Fire { x: x.floor() as i32, y: y.floor() as i32, heat: 1., fuel: 1.5 });
    still(&mut w, 0.3);
    let first = w.mobs[0].body.hot;
    assert!(first > 0);
    let mut most = 0;
    for _ in 0..60 * 12 { w.player.lives = 9; still(&mut w, 1. / 60.); most = most.max(w.mobs[0].body.hot); }
    assert!(most > first * 2, "it spreads: {first} to {most}");
    assert_eq!(w.mobs[0].mode, Mode::Dead, "{} of it left, {} alight", w.mobs[0].body.left, w.mobs[0].body.hot);
    assert!(all(&w) < 12. * 0.6, "burnt is gone: {}", all(&w));
}

#[test]
fn the_purse_loads_the_gun_and_fills_a_heart() {
    let mut w = stage(5.);
    w.mobs.clear();
    w.player.weapons.push(Weapon::Pistol);
    w.equip(Weapon::Pistol);
    (w.player.charges, w.player.ether, w.player.ready_at) = (0, 20., 0.);
    let a = w.player.face;
    w.step(&Input { attack: true, aim: Some(a), ..Default::default() });
    still(&mut w, 0.2);
    assert!(saw(&w, Ev::EtherShot) && saw(&w, Ev::Shoot));
    assert!((w.player.ether - (20. - ETHER_SHOT)).abs() < 0.01);

    w.player.ether = ETHER_MAX - 1.;
    let lives = w.player.lives;
    let mut w2 = cut(0.5, 1.8);
    w2.player.ether = ETHER_MAX - 1.;
    turn_away(&mut w2);
    still(&mut w2, 3.);
    assert_eq!((w2.player.lives, saw(&w2, Ev::Mend)), (lives + 1, true));
    assert!(w2.player.ether < 12.);
}

#[test]
fn the_warden_reaches_into_the_purse_and_gives_it_back_when_beaten() {
    let mut w = stage(5.);
    let (x, y, a) = (w.player.x, w.player.y, w.player.face);
    let m = &mut w.mobs[0];
    (m.kind, m.hp, m.max_hp, m.x, m.y) = (MobKind::Warden, 99, 99, x + a.cos() * 2.6, y + a.sin() * 2.6);
    // Its bones are set down with it: the feet of whoever stands go after the bones.
    m.limp = None;
    m.set(Mode::Chase);
    m.face = a + std::f32::consts::PI;
    w.player.lives = 9;
    w.player.ether = 50.;
    still(&mut w, 0.5);
    let left = w.player.ether;
    assert!(left < 48., "{left}");
    let m = &mut w.mobs[0];
    m.set(Mode::Stagger);
    m.timer = 2.;
    still(&mut w, 0.1);
    assert!((w.player.ether - 50.).abs() < 0.01, "{}", w.player.ether);
}

// ---------------------------------------------------------------- the books
fn sound(w: &World) { w.audit().unwrap(); }
/// Shoots until it is down, with its health put back in between so that it is the body that gives out.
fn wear_down(w: &mut World) { for _ in 0..12 { if w.mobs[0].mode == Mode::Dead { return; } w.mobs[0].hp = 5; w.player.lives = 9; shoot(w); still(w, 1.2); sound(w); } }

#[test]
fn a_full_floor_loses_nothing_of_worth() {
    let mut w = stage(4.);
    (w.mobs[0].max_hp, w.mobs[0].hp) = (40, 10);
    shoot(&mut w);
    turn_away(&mut w);
    still(&mut w, 0.4);
    // Every place on the floor taken, each by something worth a little.
    let mut g = w.grains[0];
    (g.worth, g.mind) = (0.001, ether::Mind::Fly);
    while w.grains.len() < GRAINS_MAX { w.grains.push(g); }
    let before = all(&w);
    turn_away(&mut w);
    (w.mobs[0].hp, w.player.ready_at) = (1, 0.);
    w.player.charges = 3;
    fires(&mut w, 0.08);
    assert_eq!(w.mobs[0].mode, Mode::Dead);
    assert!((all(&w) - before).abs() < 0.05, "{before} became {}", all(&w));
    assert!(w.grains.len() <= GRAINS_MAX);
}

#[test]
fn a_corpse_keeps_nothing() {
    let mut w = stage(4.);
    wear_down(&mut w);
    assert_eq!(w.mobs[0].mode, Mode::Dead);
    assert_eq!(ether::weight(&w.mobs[0]), 0., "worn down to nothing");

    let mut w = stage(4.);
    let (x, y, room) = (w.mobs[0].x, w.mobs[0].y, w.mobs[0].room.max(0) as usize);
    w.floor.add_thing(ThingKind::Spikes, x, y, room);
    let whole = all(&w);
    still(&mut w, 0.6);
    assert_eq!(w.mobs[0].mode, Mode::Dead, "the floor bit it");
    assert_eq!(ether::weight(&w.mobs[0]), 0., "bitten");
    assert!((all(&w) - whole).abs() < 0.05);
}

#[test]
fn nothing_climbs_onto_the_dead() {
    let mut w = cut(0.5, 5.);
    for _ in 0..60 * 20 { w.player.lives = 9; still(&mut w, 1. / 60.); if saw(&w, Ev::Knit) { break; } }
    assert!(saw(&w, Ev::Knit));
    // It may have just struck, and nobody shoots while they reel from that.
    for _ in 0..60 { w.mobs[0].set(Mode::Stagger); still(&mut w, 1. / 60.); }
    let a = (w.mobs[0].y - w.player.y).atan2(w.mobs[0].x - w.player.x);
    (w.player.face, w.mobs[0].hp, w.mobs[0].max_hp, w.player.charges) = (a, 1, 1, 3);
    shoot(&mut w);
    assert_eq!(w.mobs[0].mode, Mode::Dead);
    still(&mut w, 1.);
    assert_eq!(ether::weight(&w.mobs[0]), 0.);
    sound(&w);
}

#[test]
fn what_flies_overhead_is_not_climbed_from_the_floor() {
    let mut w = cut(0.3, 5.);
    for _ in 0..60 * 16 {
        w.player.lives = 9;
        let left = w.mobs[0].body.left;
        // Where the grains are, and out of their reach.
        w.mobs[0].h = 3.;
        still(&mut w, 1. / 60.);
        assert!(w.mobs[0].body.left <= left);
    }
}

#[test]
fn a_purse_that_runs_over_loses_nothing() {
    for lives_short in [0, 1] {
        let mut w = cut(0.5, 1.8);
        w.player.ether = ETHER_MAX - 1.;
        w.player.lives = w.player.max_lives - lives_short;
        let before = all(&w);
        turn_away(&mut w);
        still(&mut w, 3.);
        assert_eq!(saw(&w, Ev::Mend), lives_short == 1);
        let after = all(&w) + if lives_short == 1 { ETHER_MAX } else { 0. };
        assert!((after - before).abs() < 0.05, "{before} became {after}, {lives_short} short");
    }
}

#[test]
fn a_full_purse_mends_a_wound_that_comes_later() {
    let mut w = stage(5.);
    w.mobs.clear();
    (w.player.ether, w.player.lives) = (ETHER_MAX, w.player.max_lives - 1);
    still(&mut w, 0.5);
    assert_eq!((w.player.lives, w.player.ether), (w.player.max_lives, 0.));
}

#[test]
fn the_dead_are_not_mended() {
    let mut w = cut(0.5, 1.8);
    w.player.ether = ETHER_MAX - 0.6;
    turn_away(&mut w);
    let a = w.player.face;
    while !w.grains.iter().any(|g| g.mind == ether::Mind::Reel && g.t > 0.3) { w.step(&Input { aim: Some(a), ..Default::default() }); }
    let (x, y) = (w.player.x.floor() as i32, w.player.y.floor() as i32);
    (w.player.lives, w.player.safe_until) = (1, 0.);
    w.fires.push(Fire { x, y, heat: 1., fuel: 3. });
    still(&mut w, 1.);
    assert!(w.phase == Phase::Lost && w.player.lives == 0, "{:?} with {} lives", w.phase, w.player.lives);
}

#[test]
fn what_the_warden_took_is_not_left_behind_on_the_stairs() {
    let held = || {
        let mut w = stage(5.);
        let (x, y, a) = (w.player.x, w.player.y, w.player.face);
        let m = &mut w.mobs[0];
        (m.kind, m.hp, m.max_hp, m.x, m.y) = (MobKind::Warden, 99, 99, x + a.cos() * 2.6, y + a.sin() * 2.6);
        // Its bones are set down with it.
        m.limp = None;
        m.set(Mode::Chase);
        (w.player.lives, w.player.max_lives, w.player.ether) = (9, 9, 50.);
        still(&mut w, 0.5);
        assert!(w.player.ether < 48.);
        w.phase = Phase::Crossroads;
        w.continue_cycle();
        w.phase = Phase::Play;
        w
    };
    let w = held();
    for mut w in [World::resume(w.checkpoint()).unwrap(), w] {
        let m = w.mobs.iter_mut().find(|m| m.kind == MobKind::Warden).unwrap();
        m.set(Mode::Stagger);
        m.timer = 2.;
        still(&mut w, 0.1);
        assert!((w.player.ether - 50.).abs() < 0.01, "{}", w.player.ether);
    }
}

#[test]
fn a_shot_is_never_owed() {
    let mut w = stage(5.);
    w.mobs.clear();
    w.equip(Weapon::Pistol);
    (w.player.charges, w.player.ether, w.player.ready_at) = (0, ETHER_SHOT, 0.);
    let a = w.player.face;
    w.step(&Input { attack: true, aim: Some(a), ..Default::default() });
    // The Warden's hand in the purse, between the trigger and the powder.
    w.player.ether = 1.;
    still(&mut w, 0.3);
    assert!(w.player.ether >= 0. && !saw(&w, Ev::Shoot) && saw(&w, Ev::DryFire), "{}", w.player.ether);
}

#[test]
fn a_save_with_nonsense_in_the_purse_is_mended() {
    let w = stage(5.);
    let bad: String = w.checkpoint().split(' ').map(|p| if p.starts_with("ether=") { "ether=NaN" } else if p.starts_with("oil=") { "oil=NaN" } else { p }).collect::<Vec<_>>().join(" ");
    assert!(World::resume(&bad).is_none_or(|w| w.player.ether.is_finite() && w.player.oil.is_finite()));
}

// ---------------------------------------------------------------- where they end up
/// Somewhere a person could stand and look at it.
fn reachable(w: &World) {
    for g in w.grains.iter().filter(|g| matches!(g.mind, ether::Mind::Lie | ether::Mind::Creep)) {
        let i = w.floor.idx(g.x, g.y);
        assert!(w.floor.tiles[i].open() && w.floor.flags[i] & map::SOLID == 0, "at {},{}", g.x, g.y);
    }
    sound(w);
}

#[test]
fn what_is_cut_off_against_a_wall_falls_on_the_floor() {
    // Up against the wall, and hovering over it.
    for out in [0.35, -0.7, -40.] {
        let mut w = stage(5.);
        let f = &w.floor;
        let r = f.rooms[f.room_of(w.player.x, w.player.y) as usize].clone();
        let y = w.player.y;
        let m = &mut w.mobs[0];
        (m.x, m.y, m.hp) = (r.x as f32 + out, y, 1);
        if out < 0. { m.h = 1.4; }
        (m.px, m.py) = (m.x, m.y);
        let a = (m.y - w.player.y).atan2(m.x - w.player.x);
        w.player.x = r.x as f32 + 1.5;
        w.player.face = a;
        w.player.lives = 9;
        shoot(&mut w);
        assert!(w.loose().0 > 500 || out < 0., "{:?}", w.loose());
        still(&mut w, 4.);
        reachable(&w);
    }
}

#[test]
fn nothing_ends_up_inside_a_pillar() {
    let mut w = stage(4.);
    let (x, y, a) = (w.mobs[0].x, w.mobs[0].y, w.player.face);
    // Beside it and behind it.
    for (u, v) in [(0., 1.), (1., 0.)] { let (tx, ty) = (x + a.cos() * u - a.sin() * v, y + a.sin() * u + a.cos() * v); w.floor.add_thing(ThingKind::Pillar, tx.floor() + 0.5, ty.floor() + 0.5, 0); let i = w.floor.idx(tx, ty); w.floor.flags[i] |= map::SOLID | map::ROUND; }
    w.mobs[0].hp = 1;
    shoot(&mut w);
    turn_away(&mut w);
    still(&mut w, 4.);
    assert!(w.loose().0 > 500);
    reachable(&w);
}

#[test]
fn a_shut_door_stops_what_flies() {
    let mut w = cut(0.3, 5.);
    w.mobs.clear();
    let mut g = w.grains[0];
    (g.mind, g.t, g.h, g.vh) = (ether::Mind::Fly, 0., 1., 1.);
    let d = w.floor.doors.iter().find(|d| d.kind == map::DoorKind::Door && d.open == 0. && (d.center().0 - w.player.x).hypot(d.center().1 - w.player.y) > 4.).unwrap();
    let ((cx, cy), across) = (d.center(), d.across);
    let side = |x: f32, y: f32| if across { x - cx } else { y - cy };
    let o = if across { (1., 0.) } else { (0., 1.) };
    (g.x, g.y, g.vx, g.vy) = (cx - o.0 * 1.1, cy - o.1 * 1.1, o.0 * 5., o.1 * 5.);
    w.grains = vec![g; 40];
    still(&mut w, 2.);
    for g in &w.grains { assert!(side(g.x, g.y) < 0., "through the planks, by {}", side(g.x, g.y)); }
}

#[test]
fn a_husk_nobody_climbed_into_is_not_there() {
    let mut w = stage(4.);
    w.mobs[0].hp = 1;
    shoot(&mut w);
    for _ in 0..60 * 20 { still(&mut w, 1. / 60.); if saw(&w, Ev::HuskRise) { break; } }
    assert!(saw(&w, Ev::HuskRise));
    w.grains.clear();
    (w.player.lives, w.player.safe_until) = (9, 0.);
    for _ in 0..60 * 12 { still(&mut w, 1. / 60.); }
    assert_eq!(w.player.lives, 9, "hit by {} grains", w.mobs.iter().map(|m| m.body.left).sum::<u32>());
    assert!(w.mobs.iter().all(|m| m.mode == Mode::Dead), "and it does not stand about");
}

#[test]
fn a_brazier_against_a_wall_does_not_burn_inside_it() {
    let mut w = stage(5.);
    w.mobs.clear();
    let r = w.floor.rooms[w.floor.room_of(w.player.x, w.player.y) as usize].clone();
    let y = w.player.y;
    let b = w.floor.add_thing(ThingKind::Brazier, r.x as f32 + 0.5, y, 0).id;
    w.floor.things[b].on = true;
    (w.player.x, w.player.face, w.player.lives) = (r.x as f32 + 1.5, std::f32::consts::PI, 9);
    w.step(&Input { kick: true, aim: Some(std::f32::consts::PI), ..Default::default() });
    still(&mut w, 0.4);
    assert!(!w.fires.is_empty());
    for f in &w.fires { assert!(w.floor.tile(f.x as f32 + 0.5, f.y as f32 + 0.5).open(), "{f:?}"); }
}

// ---------------------------------------------------------------- bodies
#[test]
fn whatever_can_be_cut_can_be_finished() {
    for (kind, hp, within) in [(MobKind::Warden, tuning::WARDEN_HP, 14.), (MobKind::Bonehand, tuning::BONE_HP, 5.), (MobKind::Husk, HUSK_HP, 5.)] {
        let mut w = stage(1.4);
        let m = &mut w.mobs[0];
        (m.kind, m.hp, m.max_hp) = (kind, hp, hp);
        m.set(Mode::Chase);
        let mut t = 0.;
        while w.mobs[0].mode != Mode::Dead {
            // Follows it about, and swings as often as an iron sword can.
            let (dx, dy) = (w.mobs[0].x - w.player.x, w.mobs[0].y - w.player.y);
            let near = dx.hypot(dy) < 1.3;
            w.step(&Input { attack: true, aim: Some(dy.atan2(dx)), mx: if near { 0. } else { dx }, my: if near { 0. } else { dy }, ..Default::default() });
            w.player.lives = 9;
            sound(&w);
            t += tuning::DT;
            assert!(t < within, "{kind:?} still has {} of {hp} after {t:.1} s", w.mobs[0].hp);
        }
    }
}

/// How far the quickest grain of a body moves in one step, the walking of the whole left out, and its turning about as far as the
/// body went along with that: a wall can hold back somebody whose feet turn. And whoever wants to walk is not stuck fast in every bone.
#[test]
fn a_body_does_not_jump_from_one_pose_to_another() {
    let mut w = stage(5.);
    let m = &mut w.mobs[0];
    (m.kind, m.hp, m.max_hp) = (MobKind::Warden, 99, 99);
    m.set(Mode::Wander);
    let (x, y) = (m.x, m.y);
    turn_away(&mut w);
    let p = gem_matter::plan(gem_matter::Figure::Warden);
    let (mut was, mut now, mut spare) = (vec![], vec![], [vec![], vec![]]);
    let (mut worst, mut stops, mut faced, mut fast, mut longest) = (0f32, 0, 0f32, 0, 0);
    let mut bones: Vec<gem_matter::V> = vec![];
    for k in 0..60 * 90 {
        // Struck twice while reeling, to see it start again.
        if k % 900 == 200 || k % 900 == 215 { w.player.lives = 9; let m = &mut w.mobs[0]; m.reel(1.); }
        // Off to somewhere two tiles away, and back.
        if k % 180 == 0 && w.mobs[0].mode == Mode::Wander { let m = &mut w.mobs[0]; (m.tx, m.ty, m.timer) = (x + if k % 360 == 0 { 1. } else { -1. }, y, 9.); }
        if k % 900 == 890 { w.mobs[0].set(Mode::Wander); }
        let moving = w.mobs[0].moving;
        still(&mut w, 1. / 60.);
        w.player.lives = 9;
        stops += (moving && !w.mobs[0].moving) as u32;
        let m = &w.mobs[0];
        m.stand(1., &mut now, &mut spare);
        for q in &mut now { q.at = q.at - gem_matter::V(m.x, m.y, m.h); }
        if !was.is_empty() && m.mode != Mode::Attack && m.mode != Mode::Windup {
            let turned = (m.face - faced).sin().atan2((m.face - faced).cos());
            // All of the way its feet turned, some of it, or none.
            let far = (0..=10).map(|share| {
                let along = gem_matter::yaw(turned * share as f32 / 10.);
                p.slots.iter().step_by(37).map(|s| { let (a, b): (&gem_matter::Part, &gem_matter::Part) = (&was[s.part as usize], &now[s.part as usize]); (along.go(a.put(s.at)) - b.put(s.at)).len() }).fold(0f32, f32::max)
            }).fold(f32::MAX, f32::min);
            worst = worst.max(far);
        }
        faced = m.face;
        std::mem::swap(&mut was, &mut now);
        let at: Vec<gem_matter::V> = m.limp.iter().flat_map(|l| &l.limbs).map(|l| l.at).collect();
        let walks = matches!(m.mode, Mode::Wander | Mode::Seek | Mode::Chase | Mode::Flee);
        fast = if walks && !at.is_empty() && at.len() == bones.len() && at.iter().zip(&bones).all(|(a, b)| (*a - *b).len() < 0.001) { fast + 1 } else { 0 };
        longest = longest.max(fast);
        bones = at;
    }
    assert!(stops > 1, "{stops}");
    assert!(longest < 60 * 2, "it wants to walk, and no bone of it moved for {longest} steps");
    // The swiftest may cross two and a half tiles, at the end of a cleaver, in the time one pose has to become another.
    assert!(worst < 0.45, "{worst} in one step");
}

#[test]
fn the_same_blows_make_the_same_grains() {
    let play = || {
        let mut w = stage(4.);
        for k in 0..60 * 25 { let a = w.player.face; w.player.lives = 9; w.player.charges = 5; w.step(&Input { attack: k % 200 == 0, aim: Some(a), ..Default::default() }); if k % 30 == 0 { sound(&w); } }
        (w.grains.len(), w.grains.iter().fold(0u64, |h, g| (h ^ g.x.to_bits() as u64 ^ (g.y.to_bits() as u64) << 20 ^ (g.h.to_bits() as u64) << 32).wrapping_mul(0x100_0000_01b3)), w.player.ether.to_bits())
    };
    assert_eq!(play(), play());
}

// ---------------------------------------------------------------- how it feels
/// Places on the first creature, in the world: whether each is held.
fn body(w: &World) -> Vec<(gem_matter::V, bool)> {
    let m = &w.mobs[0];
    let (mut at, mut spare) = (vec![], [vec![], vec![]]);
    m.stand(1., &mut at, &mut spare);
    gem_matter::plan(ether::figure(m.kind)).slots.iter().enumerate().map(|(i, s)| (at[s.part as usize].put(s.at), m.whole() || m.body.skin[i].held)).collect()
}
/// Strikes with whatever is in hand, up to the step in which something comes off.
fn strike(w: &mut World) {
    let a = w.player.face;
    w.player.ready_at = 0.;
    for k in 0..60 { w.step(&Input { attack: k == 0, aim: Some(a), ..Default::default() }); if saw(w, Ev::Shed) { return; } }
    panic!("nothing came off");
}

#[test]
fn a_ball_goes_through_and_throws_one_piece() {
    let mut w = stage(4.);
    (w.mobs[0].kind, w.mobs[0].hp, w.mobs[0].max_hp) = (MobKind::Husk, 12, 12);
    // One that has found no iron to put on: that would stop it.
    w.mobs[0].strip(&[gem_matter::Zone::Loose]);
    w.equip(Weapon::Pistol);
    let (a, eye) = (w.player.face, gem_matter::V(w.player.x, w.player.y, tuning::EYE_H - 0.1));
    strike(&mut w);
    assert_ne!(w.mobs[0].mode, Mode::Dead);
    // A ball may stray by a fraction of a degree, and the body has been pushed straight back.
    let off = |p: gem_matter::V| { let d = p - eye; ((d.1 * a.cos() - d.0 * a.sin()).powi(2) + d.2.powi(2)).sqrt() };
    let hole = body(&w).iter().filter(|p| p.1).map(|p| off(p.0)).fold(f32::MAX, f32::min);
    assert!(hole > 0.08, "a hole {hole} across");
    let apart = |w: &World| {
    let n = w.grains.len() as f32;
    let mid = w.grains.iter().fold((0., 0., 0.), |m, g| (m.0 + g.x / n, m.1 + g.y / n, m.2 + g.h / n));
    (w.grains.iter().map(|g| (g.x - mid.0).powi(2) + (g.y - mid.1).powi(2) + (g.h - mid.2).powi(2)).sum::<f32>() / n).sqrt() };
    let (was, _) = (apart(&w), still(&mut w, 0.2));
    println!("hole {hole}, {} grains, {was} apart and then {}", w.grains.len(), apart(&w));
    assert!(apart(&w) < was * 1.25, "{was} apart became {}: a cloud, not a piece", apart(&w));
}

/// An edge opens a body where it goes in, along the way it goes, and what hung on that comes down with it. It used to take all there was on
/// one side of a line, wherever the blade was.
#[test]
fn a_sword_parts_a_body_along_its_swing() {
    let cut = |hp: i32| {
        let mut w = stage(1.4);
        (w.mobs[0].hp, w.mobs[0].max_hp) = (hp, hp);
        w.equip(Weapon::Sword);
        let (a, eye) = (w.player.face, gem_matter::V(w.player.x, w.player.y, tuning::EYE_H - 0.1));
        strike(&mut w);
        let t = w.events.iter().find(|e| e.kind == Ev::Shed).unwrap().n;
        // Over the cut, and along it: the way it went, as it is seen.
        let (over, along) = (gem_matter::V(-a.sin() * t.sin(), a.cos() * t.sin(), t.cos()), gem_matter::V(-a.sin() * t.cos(), a.cos() * t.cos(), -t.sin()));
        let gone: Vec<(f32, f32)> = body(&w).iter().filter(|p| !p.1).map(|p| ((p.0 - eye).dot(over), (p.0 - eye).dot(along))).collect();
        assert!(!gone.is_empty() && gone.len() < body(&w).len());
        gone
    };
    // Somebody with much life loses the gash and next to nothing else.
    let (gash, big) = (cut(40), cut(6));
    let wide = |of: &dyn Fn(&(f32, f32)) -> f32| { let m = gash.iter().map(of).sum::<f32>() / gash.len() as f32; (gash.iter().map(|p| (of(p) - m).powi(2)).sum::<f32>() / gash.len() as f32).sqrt() };
    let (thin, long) = (wide(&|p| p.0), wide(&|p| p.1));
    println!("a gash of {} is {thin:.3} by {long:.3}; a hard blow takes {}", gash.len(), big.len());
    assert!(thin * 1.3 < long, "{thin} by {long} is a hole and not a cut");
    assert!(big.len() > gash.len() * 2, "{} and {}", big.len(), gash.len());
}

/// Up to the step in which nobody lies there as a body any more: no longer than anybody would wait for it.
fn until_grains(w: &mut World) { for _ in 0..60 * 4 { if w.lost.iter().all(|l| l.limp.is_none()) { return; } still(w, 0.017); } panic!("it still lies there"); }
#[test]
fn what_you_look_at_starts_coming_in_half_a_second() {
    let mut w = stage(1.8);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (1, 1);
    w.equip(Weapon::Pistol);
    strike(&mut w);
    let all = w.loose().0;
    let reeling = |w: &World| w.grains.iter().filter(|g| g.mind == ether::Mind::Reel).count();
    still(&mut w, 0.3);
    assert!(reeling(&w) * 100 < all, "first it falls");
    // Whoever was struck down lies there to be seen, and then is grains.
    until_grains(&mut w);
    // As long after they came loose as ever. They used to in the moment of the blow, so the 0.3 s above were half of it; and none
    // comes that has been loose for less than 0.35 s in the air, or for 0.1 to 0.5 s on the floor.
    still(&mut w, 0.3);
    let half = reeling(&w);
    still(&mut w, 0.3);
    println!("{half} of {all} come 0.3 s after they are loose, {} after 0.6 s", reeling(&w));
    assert!(reeling(&w) * 20 > all, "{} of {all} after 0.6 s", reeling(&w));
    still(&mut w, 1.4);
    println!("{} of {all} left after 2 s", w.loose().0);
    assert!(w.loose().0 * 2 < all, "{} of {all} still there after 2 s", w.loose().0);
}

/// All there has ever been of a stuff on the floor.
fn came(w: &World, s: gem_matter::Stuff) -> f32 { use flow::Why::*; w.pools.owed(s) + [Dried, Used, Set, Turned, Sunk, Broken, Lost].into_iter().map(|why| w.pools.gone(s, why)).sum::<f32>() }
/// How many grains of it are in the air.
fn flying(w: &World, s: gem_matter::Stuff) -> usize { w.grains.iter().filter(|g| g.stuff == s && g.mind == ether::Mind::Fly).count() }

/// A full cell of what runs is a quarter of a tile each way, so a grain out of a body is so much of one and no more.
#[test]
fn what_runs_out_of_a_body_is_no_more_than_was_in_it() {
    let grain = gem_matter::GRAIN * gem_matter::GRAIN * gem_matter::GRAIN * 64.;
    for s in [gem_matter::Stuff::Water, gem_matter::Stuff::Blood] {
        let mut w = World::lab(5);
        w.mobs.clear();
        // With nothing in it, so that all there is comes out of its staves.
        let i = { let t = w.floor.add_thing(ThingKind::Barrel, 9.5, 7.5, 0); t.n = 3; t.id };
        w.lab_made_of(i, s);
        w.lab_chip(i);
        // Only the grains that are in the air by now are looked at.
        w.lost.clear();
        w.floor.things[i].gone = true;
        let (n, had) = (flying(&w, s), came(&w, s));
        assert!(n > 0, "nothing came off");
        for _ in 0..600 { if flying(&w, s) == 0 { break; } still(&mut w, 0.02); }
        assert_eq!(flying(&w, s), 0);
        let ran = came(&w, s) - had;
        assert!(ran > 0. && ran <= n as f32 * grain + 1e-3, "{n} grains of {s:?} are {ran} cells of it");
    }
}

/// What is knocked out of a pool goes by the drop, both ways.
#[test]
fn a_splash_out_of_a_pool_gives_back_what_it_took() {
    use gem_matter::Stuff::Ice;
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_pour(Ice, 9.5, 7.5);
    let had = came(&w, Ice);
    w.lab_strikes_ice(9.5, 7.5, 1.);
    let (n, took) = (flying(&w, Ice), had - w.pools.all_of(Ice));
    assert!(n > 3 && (took - n as f32 * tuning::wet::DROP).abs() < 1e-3, "{n} grains for {took}");
    for _ in 0..600 { if flying(&w, Ice) == 0 { break; } still(&mut w, 0.02); }
    let back = came(&w, Ice) - had;
    assert!((back - took).abs() < 1e-2, "{took} went and {back} came back");
}

#[test]
fn a_body_tells_what_changed() {
    let mut w = stage(4.);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (12, 12);
    shoot(&mut w);
    let (was, rev) = (w.mobs[0].body.skin.clone(), w.mobs[0].body.rev);
    assert_eq!(w.mobs[0].body.changed(rev).count(), 0);
    assert_eq!(w.mobs[0].body.changed(0).map(|r| r.len()).sum::<usize>(), was.len());
    w.mobs[0].hp = 12;
    still(&mut w, 0.4);
    shoot(&mut w);
    let b = &w.mobs[0].body;
    let told: Vec<_> = b.changed(rev).collect();
    let changed: Vec<usize> = (0..was.len()).filter(|i| b.skin[*i] != was[*i]).collect();
    assert!(!changed.is_empty() && changed.iter().all(|i| told.iter().any(|r| r.contains(i))));
}

#[test]
fn an_edit_to_a_fixture_cannot_reach_the_next_case() {
    let mut w = stage(4.);
    let original = tape::sums(&w);
    w.player.gems += 1;
    w.mobs.clear();
    assert_ne!(original, tape::sums(&w));
    assert_eq!(original, tape::sums(&stage(4.)));
    assert_eq!(original, tape::sums(&prepare(4.)));
}
