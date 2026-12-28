//! Floors with more than one level: feet, sight, shots and falls.

use gem_core::falls::blow_of_fall;
use gem_core::heights::*;
use gem_core::levels::SUNK;
use gem_core::map::*;
use gem_core::nav;
use gem_core::state::*;
use gem_core::tuning::*;
use gem_core::World;
use std::f32::consts::{FRAC_PI_2, PI};

/// A place in the trial hall, from the inside corner of its walls.
fn at(x: f32, y: f32) -> (f32, f32) { (x + 2., y + 2.) }
fn hall() -> World { let mut w = World::lab_levels(7); w.player.safe_until = 0.; w }
fn stand(w: &mut World, p: (f32, f32)) { w.lab_stand(p.0, p.1); }
/// Awake and on its feet. Whoever sleeps lies lower than a level kick or a shot at their chest goes.
fn up(w: &mut World, id: u32) { let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); m.set(Mode::Chase); m.timer = 6.; }
/// Walks one way for so long.
fn walk(w: &mut World, angle: f32, secs: f32) { let i = Input { mx: angle.cos(), my: angle.sin(), aim: Some(angle), ..Default::default() }; for _ in 0..(secs / DT) as i32 { w.step(&i); } }
fn wait(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as i32 { w.step(&Input::default()); } }

#[test]
fn a_flight_is_climbed_and_a_ledge_is_not() {
    let mut w = hall();
    stand(&mut w, at(1., 16.5));
    let mut most = 0f32;
    for _ in 0..180 { let was = w.player.z; walk(&mut w, -FRAC_PI_2, DT * 1.5); most = most.max((w.player.z - was).abs()); }
    assert!((w.player.z - STOREY).abs() < 1e-3, "up on the gallery, not at {}", w.player.z);
    assert!(most <= RISER + 1e-3, "a step at a time, not {most}");
    stand(&mut w, at(10.5, 5.));
    walk(&mut w, -FRAC_PI_2, 2.);
    assert!(w.player.z == 0. && w.player.y > at(0., 3.).1 + PLAYER_R - 0.01, "the gallery's side is a wall from below: {} {}", w.player.y, w.player.z);
}

#[test]
fn off_the_gallery_is_a_fall_and_costs_what_it_should() {
    let (stagger, hearts) = blow_of_fall((2. * falls::FALLS * STOREY).sqrt());
    assert!(stagger > 0.3 && hearts < 0.5, "a storey staggers: {stagger} {hearts}");
    let two = blow_of_fall((4. * falls::FALLS * STOREY).sqrt()).1;
    assert!((1. ..2.).contains(&two), "two storeys take a heart: {two}");
    assert!(blow_of_fall((6. * falls::FALLS * STOREY).sqrt()).1 >= 3., "three kill");
    let (s, h) = blow_of_fall((2. * falls::FALLS * RISER).sqrt());
    assert!(s == 0. && h == 0., "a step costs nothing");
    let mut w = hall();
    stand(&mut w, at(14.5, 1.5));
    let lives = w.player.lives;
    walk(&mut w, FRAC_PI_2, 0.45);
    assert!(w.player.vz < 0. && w.player.z > 0.5, "in the air: {} {}", w.player.z, w.player.vz);
    wait(&mut w, 1.);
    assert_eq!((w.player.z, w.player.vz, w.player.lives), (0., 0., lives));
}

#[test]
fn nobody_hangs_on_an_edge() {
    for k in 0..80 {
        let mut w = hall();
        stand(&mut w, at(3.4 + (k % 10) as f32 * 0.37, 2.7));
        walk(&mut w, FRAC_PI_2 + (k as f32 / 80. - 0.5) * 2.8, 0.1 + k as f32 * 0.004);
        wait(&mut w, 1.5);
        let ground = w.floor.ground_at(w.player.x, w.player.y);
        assert!(w.player.vz == 0. && w.player.z == ground, "{k}: at {} over {ground}", w.player.z);
        let from = (w.player.x, w.player.y);
        let moved = (0..4).map(|d| { let mut v = w.clone(); walk(&mut v, d as f32 * FRAC_PI_2, 0.5); (v.player.x - from.0).hypot(v.player.y - from.1) }).fold(0., f32::max);
        assert!(moved > 0.8, "{k}: stuck at {from:?}");
    }
}

#[test]
fn an_edge_hides_who_is_under_it() {
    let w = hall();
    let f = &w.floor;
    let eye = |p: (f32, f32), up: f32| (p.0, p.1, f.ground_at(p.0, p.1) + up);
    let (deep, under, open) = (at(1.5, 0.5), at(14.5, 3.5), at(14.5, 5.5));
    assert!(!nav::sees(f, eye(at(14.5, 0.5), 1.2), eye(under, 1.2), false), "from the back of the gallery the foot of its wall is out of sight");
    assert!(nav::sees(f, eye(at(14.5, 2.8), 1.2), eye(open, 1.2), false), "from its edge the floor is not");
    assert!(nav::sees(f, eye(open, 1.2), eye(at(14.5, 2.8), 1.2), false), "and the other way round alike");
    assert!(nav::sees(f, eye(deep, 1.2), eye(at(1.5, 9.5), 1.2), false), "along the gallery it is as on any floor");
    assert!(nav::flight(f, eye(at(14.5, 5.5), 1.2), -FRAC_PI_2, 0., 12.) < 2.6, "a level shot from below ends in the gallery's side");
    assert!(nav::flight(f, eye(at(14.5, 5.5), 1.2), -FRAC_PI_2, 0.9, 12.) > 5., "one aimed up goes over it");
}

#[test]
fn a_shot_down_from_the_gallery_finds_whom_it_is_aimed_at() {
    let shoot = |pitch: f32| {
        let mut w = hall();
        stand(&mut w, at(14.5, 2.5));
        let (x, y) = at(14.5, 5.);
        let id = w.lab_guard(x, y, false);
        up(&mut w, id);
        w.player.weapon = gem_core::data::Weapon::Pistol;
        let hp = w.mobs.iter().find(|m| m.id == id).unwrap().hp;
        w.step(&Input { aim: Some(FRAC_PI_2), pitch, attack: true, ..Default::default() });
        for _ in 0..60 { w.step(&Input { aim: Some(FRAC_PI_2), pitch, ..Default::default() }); }
        w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp || m.mode == Mode::Dead)
    };
    assert!(shoot(-0.85), "aimed at");
    assert!(!shoot(0.), "over its head");
}

#[test]
fn creatures_come_round_by_the_stairs_and_are_kicked_off() {
    let mut w = hall();
    stand(&mut w, at(6.5, 1.));
    let (x, y) = at(10.5, 5.);
    let id = w.lab_guard(x, y, false);
    let mut worst = 0f32;
    let mut came = false;
    let mut way = vec![];
    for k in 0..60 * 25 {
        w.player.lives = 9;
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        if matches!(m.mode, Mode::Sleep | Mode::Idle | Mode::Wander) { m.set(Mode::Chase); m.timer = 6.; }
        w.step(&Input::default());
        let m = w.mobs.iter().find(|m| m.id == id).unwrap();
        worst = worst.max(m.z - m.pz);
        if k % 60 == 0 { way.push(format!("{:.1},{:.1},{:.2} {:?}", m.x - 2., m.y - 2., m.z, m.mode)); }
        if m.z == STOREY && (m.x - w.player.x).hypot(m.y - w.player.y) < 2. { came = true; break; }
    }
    assert!(came, "it finds the way up: {way:?}");
    assert!(worst <= RISER + 1e-3, "and never climbs more than a step: {worst}");
    // Off the edge it goes, and is staggered at the bottom.
    let mut w = hall();
    stand(&mut w, at(10.5, 1.2));
    let (x, y) = at(10.5, 2.6);
    let id = w.lab_guard(x, y, false);
    up(&mut w, id);
    let mut low = false;
    w.step(&Input { aim: Some(FRAC_PI_2), kick: true, ..Default::default() });
    for _ in 0..110 { w.step(&Input { aim: Some(FRAC_PI_2), ..Default::default() }); let m = w.mobs.iter().find(|m| m.id == id).unwrap(); low |= m.z <= 0. && m.vz == 0. && m.mode == Mode::Stagger; }
    assert!(low, "kicked off: {:?}", w.mobs.iter().map(|m| (m.x, m.y, m.z, m.h, m.vz, m.mode, m.hp)).collect::<Vec<_>>());
}

#[test]
fn everything_in_the_hall_can_be_walked_to_and_back() {
    let f = Floor::lab_levels(7);
    let d = f.reachable(false);
    for i in 0..f.tiles.len() { if f.tiles[i].open() && f.flags[i] & SOLID == 0 { assert!(d[i], "{} {}", i as i32 % f.w, i as i32 / f.w); } }
    let _ = (SUNK, PI);
}

/// The running leap is no rule of its own: how far one gets before one is a step too low.
#[test]
fn a_gap_of_one_is_walked_over_and_a_gap_of_two_is_not_quite_run() {
    let over = |gap: i32, sprint: bool| {
        let mut w = hall();
        // A pit across the way in the gallery.
        for x in 9..9 + gap { for y in 0..3 { let i = w.floor.idx(x as f32 + 2.5, y as f32 + 2.5); w.floor.ground[i] = 0.; } }
        stand(&mut w, at(5.5, 1.5));
        let mut low = f32::MAX;
        for _ in 0..90 { w.step(&Input { mx: 1., aim: Some(0.), sprint, ..Default::default() }); low = low.min(w.player.z); if w.player.x > at((9 + gap) as f32 + 0.4, 0.).0 { break; } }
        low > STOREY - CLIMB
    };
    assert!(over(1, false), "one tile at a walk");
    assert!(over(1, true));
    assert!(!over(2, true), "two are just too far at a run");
    assert!(!over(2, false));
}

/// Wherever a flight and what it leads to fit into a great room of a real floor, one gets up it and nothing is cut off by it.
#[test]
fn a_flight_stands_in_the_great_halls_of_real_floors() {
    let (long, mut stood, mut halls) = ((STOREY / RISER) as i32 / gem_core::levels::STEPS_A_TILE as i32, 0, 0);
    for seed in gem_asked::seeds(12) { for depth in 1..=FLOORS {
        let mut w = World::lab_on(Floor::generate(seed, depth, Default::default()));
        let f = &w.floor;
        let Some(room) = f.rooms.iter().filter(|r| r.kind == RoomKind::Normal).map(|r| (f.room_at.iter().filter(|k| **k == r.id as i16).count(), r.id)).max().filter(|r| r.0 > 130) else { continue };
        halls += 1;
        let was = f.reachable(false);
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let clear = |x: i32, y: i32, g: f32| { let i = id(x, y); f.tiles[i] == Tile::Floor && f.room_at[i] == room.1 as i16 && f.ground[i] == g && f.door_at[i] < 0 && f.flags[i] & SOLID == 0 && !f.things.iter().any(|t| !t.gone && (t.x as i32, t.y as i32) == (x, y)) };
        // Two broad, with two tiles of gallery at its head, and a way round all of it.
        let Some((x, y)) = (2..f.h - 6).flat_map(|y| (2..f.w - long - 6).map(move |x| (x, y))).find(|&(x, y)| (-1..3).all(|b| (-1..long + 3).all(|a| clear(x + a, y + b, f.ground[id(x, y)])))) else { continue };
        let low = f.ground[id(x, y)];
        let f = &mut w.floor;
        f.lay_flight((x, y), 0, 2, low, low + STOREY);
        for b in 0..2 { for a in 0..long + 2 { let i = (((y + b) * f.w) + x + a) as usize; f.ceil[i] = f.ceil[i].max(low + STOREY + 2.); if a >= long { f.ground[i] = low + STOREY; } } }
        let now = f.reachable(false);
        assert!(was.iter().zip(&now).all(|(a, b)| !a || *b), "seed {seed} depth {depth}: cut off");
        w.mobs.clear();
        w.lab_relaid();
        stand(&mut w, (x as f32 - 0.5, y as f32 + 1.));
        for _ in 0..5 { walk(&mut w, 0., 0.5); if w.player.x > (x + long) as f32 + 0.5 { break; } }
        assert_eq!(w.player.z, low + STOREY, "seed {seed} depth {depth}: up at {} {}", w.player.x - x as f32, w.player.y - y as f32);
        stood += 1;
    } }
    println!("a flight stood in {stood} of {halls} halls");
    if gem_asked::all("how many there are of all the seeds") { assert!(stood > 0, "none stood in {halls} halls, so nothing was tried"); }
}
