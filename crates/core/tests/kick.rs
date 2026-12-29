//! A kick is a push and nothing else: who goes how far is a matter of weight, and what hurts is what they meet.

use gem_core::kick::{carries, shares, stopped};
use gem_core::map::*;
use gem_core::state::*;
use gem_core::tuning::{DT, kick};
use gem_core::{World, tape};
use gem_matter::{Stuff, plan};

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

const THROW_LANE: f32 = 7.5;

fn throwing_room(wall: bool) -> World {
    let mut floor = Floor::lab(5);
    floor.spawns.clear();
    floor.things.clear();
    if wall {
        let tile = floor.idx(7.5, THROW_LANE);
        (floor.tiles[tile], floor.flags[tile]) = (Tile::Wall, OPAQUE | SOLID);
        floor.walls.plots = gem_core::bond::plots(&floor);
    }
    let mut w = World::lab_on(floor);
    put(&mut w, 11.5, 9.5);
    w
}

#[test]
fn a_thrown_stoat_meets_the_wall_at_its_nose() {
    let mut w = throwing_room(true);
    let (from, travel) = (8.75, 0.36);
    let stoat = stands(&mut w, MobKind::Stoat, false, from, THROW_LANE);
    (w.mobs[0].face, w.mobs[0].flung) = (std::f32::consts::PI, (-travel / DT, 0.));
    let m = of(&w, stoat);
    let mut parts = vec![];
    m.stand_in(&w, 1., &mut parts, &mut Default::default());
    let nose = plan(m.figure()).slots.iter().filter(|s| !s.thin).map(|s| parts[s.part as usize].put(s.at).0)
        .fold(f32::INFINITY, f32::min);
    assert!(nose > 8. && nose - travel < 7.98 && from - travel > 8.3,
        "seed 5, step 1: the body crosses the wall along a clear root path, nose={nose}, root={}", from - travel);
    step(&mut w, Input::default());
    let x = of(&w, stoat).x;
    assert!(x < from - 0.05 && nose + x - from >= 7.999,
        "seed 5, step 1: the stoat travels to the wall with its nose still clear, x={x}, initial nose={nose}");
}

#[test]
fn a_thrown_stoat_keeps_sliding_along_the_wall_it_grazes() {
    let (from, across, along) = (8.75, 0.36, 0.16);
    let throw = |wall| {
        let mut w = throwing_room(wall);
        let id = stands(&mut w, MobKind::Stoat, false, from, THROW_LANE);
        let m = &mut w.mobs[0];
        (m.face, m.flung) = (std::f32::consts::PI, (-across / DT, along / DT));
        (m.hp, m.max_hp) = (240, 240);
        let before = w.events.len();
        step(&mut w, Input::default());
        let m = of(&w, id);
        let impact = w.events[before..].iter().find(|e| e.kind == Ev::Land).map(|e| e.n);
        if wall {
            let at = w.drawn_mob_at(m, 0.63).at;
            let later = w.drawn_mob_at(m, 0.70).at;
            assert!((at.0 - m.x).abs() < 0.001 && (later.0 - m.x).abs() < 0.001 && later.1 > at.1 + 0.01,
                "during the grazing tick both samples stay off the wall and advance along it: {at:?} -> {later:?}");
        }
        (m.x, m.y, m.flung, impact)
    };
    let (free, wall) = (throw(false), throw(true));
    assert!(free.3.is_none() && wall.3.is_some() && wall.0 > free.0 + 0.05 && wall.0 < from - 0.05,
        "seed 5, step 1: the stoat strikes the wall before its root gets there, open={free:?}, wall={wall:?}");
    assert!(wall.2.0.abs() < 0.1 && (wall.2.1 - free.2.1).abs() < 0.25 && (wall.1 - free.1).abs() < 0.01,
        "seed 5, step 1: the wall stops inward speed and leaves tangential travel, open={free:?}, wall={wall:?}");
}

#[test]
fn a_stoat_hitting_stone_does_not_push_the_barrel_beside_it() {
    let (from, travel) = (8.75, 0.36);
    let beside = (8.36, 8.03);
    let throw = |wall, at: (f32, f32), direct| {
        let mut w = throwing_room(wall);
        let barrel = w.lab_rest(ThingKind::Barrel, at.0, at.1);
        w.floor.things[barrel].n = 3;
        let stoat = stands(&mut w, MobKind::Stoat, false, from, THROW_LANE);
        let speed = if direct {
            // Give the direct strike enough momentum to move the barrel at nose height.
            let (mine, its) = (w.mobs[0].heft(), w.lab_thing_weighs(barrel));
            (gem_core::tuning::bowled::GOES + 1.) * (mine + its) / mine
        } else { travel / DT };
        let m = &mut w.mobs[0];
        (m.face, m.flung) = (std::f32::consts::PI, (-speed, 0.));
        (m.hp, m.max_hp) = (10_000, 10_000);
        let before = w.events.len();
        step(&mut w, Input::default());
        let land = w.events[before..].iter().find(|e| e.kind == Ev::Land).map(|e| e.n);
        let barrel = &w.floor.things[barrel];
        let untouched = !barrel.gone && (barrel.x, barrel.y) == at && w.prop(barrel.id).is_none();
        (of(&w, stoat).x, land, untouched, barrel.gone)
    };
    let (free, wall) = (throw(false, beside, false), throw(true, beside, false));
    assert!((free.0 - (from - travel)).abs() < 0.005 && free.1.is_none() && free.2,
        "seed 5, step 1: the barrel is outside the unblocked path, open={free:?}");
    assert!(wall.0 > free.0 + 0.05 && wall.1.is_some_and(|speed| speed > 10.) && wall.2,
        "seed 5, step 1: the stone alone takes the impact, wall={wall:?}");
    let barrel = throw(false, (7.72, THROW_LANE), true);
    assert!(barrel.0 > free.0 + 0.05 && barrel.1.is_some() && barrel.3,
        "seed 5, step 1: a direct hit with sufficient momentum moves the barrel, barrel={barrel:?}");
}

#[test]
fn a_thrown_rat_hits_the_rat_in_front_of_the_wall_first() {
    let (from, other, travel) = (9.42, 8.7, 1.2);
    let hit = |wall| {
        let mut w = throwing_room(wall);
        let receiver = stands(&mut w, MobKind::Rat, false, other, THROW_LANE);
        let driver = stands(&mut w, MobKind::Rat, false, from, THROW_LANE);
        for m in &mut w.mobs { (m.hp, m.max_hp) = (480, 480); }
        let m = w.mobs.iter_mut().find(|m| m.id == driver).unwrap();
        (m.face, m.flung) = (std::f32::consts::PI, (-travel / DT, 0.));
        w.mobs[0].face = 0.;
        let before = w.events.len();
        step(&mut w, Input::default());
        let (a, b) = (of(&w, driver), of(&w, receiver));
        assert!(a.x < from - 0.03 && a.x > b.x + 0.3,
            "seed 5, step 1: the rat meets its peer without passing through, wall={wall}, x={}/{}", a.x, b.x);
        let lands: Vec<_> = w.events[before..].iter().filter(|e| e.kind == Ev::Land).map(|e| (e.x, e.y, e.n)).collect();
        assert!(lands.len() >= 2 && (lands[0].0 - other).abs() < 0.01 && lands[1].0 > other + 0.3 && lands[0].2 > 4.,
            "seed 5, step 1: the recipient feels the first hit where it stood, wall={wall}, impacts={lands:?}");
        lands
    };
    let (open, against) = (hit(false), hit(true));
    for (a, b) in open[..2].iter().zip(&against[..2]) {
        assert!((a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001 && (a.2 - b.2).abs() < 0.001,
            "seed 5, step 1: the wall does not change the first contact or impulse, open={open:?}, wall={against:?}");
    }
    assert_eq!(open.len(), 2, "seed 5, step 1: the free lane has only the collision between the rats, impacts={open:?}");
    assert!(against.get(2).is_some_and(|e| e.0 < other - 0.05 && e.0 > 8. && e.2 > 4.),
        "seed 5, step 1: the recipient hits the wall afterward, impacts={against:?}");
}

#[test]
fn a_rat_struck_midstep_moves_only_for_the_time_left() {
    let receiver_at = 8.53;
    let struck = |from, reverse| {
        let mut w = throwing_room(false);
        let driver = stands(&mut w, MobKind::Rat, false, from, THROW_LANE);
        let receiver = stands(&mut w, MobKind::Rat, false, receiver_at, THROW_LANE);
        for m in &mut w.mobs { (m.hp, m.max_hp) = (240, 240); }
        (w.mobs[0].face, w.mobs[0].flung) = (std::f32::consts::PI, (-1. / DT, 0.));
        w.mobs[1].face = 0.;
        if reverse { w.mobs.reverse(); }
        step(&mut w, Input::default());
        let (a, b) = (of(&w, driver), of(&w, receiver));
        assert!(a.x > b.x + 0.3 && b.flung.0 < -4.,
            "seed 5, step 1: the rats remain in order and the recipient takes speed, x={}/{}, speed={:?}", a.x, b.x, b.flung);
        (a.x, b.x, b.flung.0, a.hp, b.hp)
    };
    let (early, late) = (struck(9.55, false), struck(9.85, false));
    assert_eq!(early, struck(9.55, true), "seed 5, step 1: swapping the rats in storage changes no motion or harm");
    assert_eq!(late, struck(9.85, true), "seed 5, step 1: swapping the rats in storage changes no motion or harm");
    assert!(early.1 < late.1 - 0.07 && receiver_at - late.1 > 0.08 && receiver_at - early.1 < 0.45,
        "seed 5, step 1: the earlier hit leaves more of the step to move, without spending a whole step, early={early:?}, late={late:?}");
}

#[test]
fn two_thrown_rats_meet_between_their_starting_places() {
    let (west, east, travel) = (8.75, 9.95, 0.36);
    let meet = |reverse| {
        let mut w = throwing_room(false);
        let left = stands(&mut w, MobKind::Rat, false, west, THROW_LANE);
        let right = stands(&mut w, MobKind::Rat, false, east, THROW_LANE);
        for m in &mut w.mobs { (m.hp, m.max_hp) = (240, 240); }
        (w.mobs[0].face, w.mobs[0].flung) = (0., (travel / DT, 0.));
        (w.mobs[1].face, w.mobs[1].flung) = (std::f32::consts::PI, (-travel / DT, 0.));
        if reverse { w.mobs.reverse(); }
        step(&mut w, Input::default());
        let (a, b) = (of(&w, left), of(&w, right));
        (a.x, b.x, a.flung.0, b.flung.0, a.hp, b.hp)
    };
    let at = meet(false);
    assert_eq!(at, meet(true), "seed 5, step 1: reversing storage does not change head-on contact");
    let (a, b, va, vb, a_hp, b_hp) = at;
    assert!(a > west + 0.15 && b < east - 0.15 && b - a > 0.3 && ((a + b) - (west + east)).abs() < 0.01,
        "seed 5, step 1: both rats reach the same contact time from opposite sides, x={a}/{b}");
    assert!(va.abs() < 1. && vb.abs() < 1. && a_hp < 240 && a_hp == b_hp,
        "seed 5, step 1: equal rats share the closing speed and hurt equally, speed={va}/{vb}, hp={a_hp}/{b_hp}");
}

#[test]
fn a_rushing_guard_pushes_the_rat_it_catches_up_to() {
    let mut w = room();
    let from = 6.35;
    let rat = stands(&mut w, MobKind::Rat, false, 9.5, from);
    let guard = stands(&mut w, MobKind::Bonehand, true, 9.5, 5.55);
    for m in &mut w.mobs {
        m.timer = 3.;
        if m.id == guard { m.set(Mode::Chase); }
    }
    for _ in 0..18 {
        step(&mut w, Input::default());
        let (g, r) = (of(&w, guard), of(&w, rat));
        assert!(r.y - g.y > 0.1, "the guard went through the rat at {} and {}", g.y, r.y);
    }
    let r = of(&w, rat);
    assert!(r.y > from + 0.2 && r.hp > 0, "the rat should be pushed out of the way, but stands at {} with {} hp", r.y, r.hp);
    assert_eq!(r.drive, (0., 0.), "the rat did not drive the movement it received from the guard");
    w.audit().unwrap();
}

#[test]
fn a_guard_pinned_at_the_wall_pushes_the_guard_in_front_back() {
    let (low, high) = gem_core::tuning::crowd::RADIUS;
    let radius = (gem_matter::plan(gem_matter::Figure::Bonehand).size.0 * 0.5).clamp(low, high);
    // The north wall of the lab is at y=2. Put their standing bodies in contact along the passage.
    let pinned_at = 2. + radius + 0.005;
    let front_at = pinned_at + 0.38;
    for reverse in [false, true] {
        let mut w = room();
        let (first, second) = if reverse { (front_at, pinned_at) } else { (pinned_at, front_at) };
        let first = stands(&mut w, MobKind::Bonehand, false, 9.5, first);
        let second = stands(&mut w, MobKind::Bonehand, false, 9.5, second);
        for m in &mut w.mobs {
            m.set(Mode::Idle);
            (m.face, m.since, m.t) = (-UP, 1., 1.);
        }
        let (pinned, front) = if reverse { (second, first) } else { (first, second) };
        step(&mut w, Input::default());
        let (p, f) = (of(&w, pinned), of(&w, front));
        assert!(p.y >= 2. + radius && p.y <= pinned_at + 0.001 && (p.x - 9.5).abs() < 0.001, "the pinned guard moved to {}, {}", p.x, p.y);
        assert!(f.y > front_at + 0.025, "the front guard should give up the pinned guard's share too, but moved only {}", f.y - front_at);
        assert_eq!((p.drive, f.drive), ((0., 0.), (0., 0.)), "neither standing guard drove the separation");
        w.audit().unwrap();
    }
}

#[test]
fn the_two_share_a_kick_out_by_what_they_weigh() {
    let (a, b) = shares(10., 3000., 3000.);
    assert_eq!((a, b), (5., 5.));
    let (light, heavy) = (shares(10., 3000., 100.), shares(10., 3000., 30000.));
    assert!(light.0 > 9. && light.1 < 1. && heavy.0 < 1. && heavy.1 > 9.);
    assert_eq!(shares(10., 3000., f32::INFINITY), (0., 10.));
    assert!(carries(8.) > carries(4.) * 3.9);
}

fn guard_on_deck(clad: bool) -> (World, u32, f32) {
    let mut w = World::lab_levels(5);
    w.mobs.clear();
    let (x, y) = (10.5, 5.5);
    let tile = w.floor.idx(x, y);
    let deck = w.floor.deck_over(tile).expect("the north balcony");
    let top = w.floor.deck_faces(deck).1;
    w.lab_stand(x + 1.1, y);
    (w.player.z, w.player.pz, w.player.face) = (top, top, std::f32::consts::PI);
    assert_eq!(w.floor.bears(w.player.x, w.player.y, top), top, "the kicker has their own deck tile");
    let guard = stands(&mut w, MobKind::Bonehand, clad, x, y);
    let m = &mut w.mobs[0];
    m.set(Mode::Idle);
    (m.z, m.pz, m.since, m.stood) = (top, top, 1., (x, y));
    (w, guard, top)
}

#[test]
fn the_same_guard_cannot_brace_with_the_deck_gone() {
    let (mut w, guard, top) = guard_on_deck(false);
    let m = of(&w, guard);
    let (x, y) = (m.x, m.y);
    let heft = m.heft();
    let free = carries(shares(kick::LEG, w.player.heft(w.delver), heft).0);
    let measure = |w: &World| {
        let m = of(w, guard);
        let hit = w.kick_meets();
        assert!(matches!(hit, gem_core::kick::Meets::Mob(i) if w.mobs[i].id == guard),
            "seed 5, before a gravity step: the same guard is in reach, hit={hit:?}");
        assert_eq!((m.x, m.y, m.z, m.vz, m.heft()), (x, y, top, 0., heft),
            "seed 5, before a gravity step: the guard and the kick are at the same place");
        w.kick_sends(m)
    };

    assert_eq!(w.floor.bears(x, y, top), top, "the guard stands on the deck");
    let supported = measure(&w);
    w.lab_undeck(x, y);
    assert!(w.floor.bears(x, y, top) < top - 0.5, "the deck is gone");
    let unsupported = measure(&w);
    assert!(supported + 0.05 < unsupported && (unsupported - free).abs() < 1e-4,
        "seed 5, before a gravity step: supported={supported}, unsupported={unsupported}, unbraced={free}");
}

#[test]
fn the_guard_spends_its_footing_without_changing_the_kickers_recoil() {
    let (mut w, guard, top) = guard_on_deck(true);
    let at = (of(&w, guard).x, of(&w, guard).y);
    let aim = Some(std::f32::consts::PI);
    step(&mut w, Input { aim, kick: true, ..Default::default() });
    for _ in 0..12 {
        if w.player.act_t + DT >= w.player.kick_windup() { break; }
        step(&mut w, Input { aim, ..Default::default() });
    }
    assert!(w.player.act == Act::Kick && w.player.act_t + DT >= w.player.kick_windup() && !heard(&w, Ev::Kick), "the kick is just about to land");
    // The kicker has lost their own footing in both runs, leaving the return easy to measure.
    (w.player.z, w.player.pz, w.player.vz) = (top + 0.1, top + 0.1, 0.2);

    let lands = |supported: bool| {
        let mut w = w.clone();
        if !supported { w.lab_undeck(at.0, at.1); }
        let m = of(&w, guard);
        assert!(m.z == top && m.vz == 0., "the deck changes without advancing the fall");
        assert!(matches!(w.kick_meets(), gem_core::kick::Meets::Mob(i) if w.mobs[i].id == guard));
        step(&mut w, Input { aim, ..Default::default() });
        let hit = w.events.iter().find(|e| e.kind == Ev::Kick).expect("the kick lands");
        assert!(gem_core::blow::Met::of(hit.cells).is_some(), "the boot meets the guard");
        (w.player.vx, of(&w, guard).x, of(&w, guard).flung.0)
    };

    let (planted, loose) = (lands(true), lands(false));
    assert!(loose.1 < planted.1 && loose.1 < at.0 - 0.05 && loose.2 + 0.4 < planted.2, "seed 5, contact step: the loose guard travels farther, planted={planted:?}, loose={loose:?}");
    assert!((planted.0 - loose.0).abs() < 1e-4 && loose.0 > 0.1, "seed 5, contact step: equal mass gives the same return to the kicker, planted={planted:?}, loose={loose:?}");
}

#[test]
fn a_kick_spends_only_the_speed_that_closes_on_its_target() {
    let (w, guard, top) = guard_on_deck(true);
    let from = (w.player.x, w.player.y);
    let m = of(&w, guard);
    let at = (m.x, m.y);
    let heft = m.heft();
    let kick = |target_x: f32, kicker_x: f32| {
        let mut w = w.clone();
        (w.player.z, w.player.pz, w.player.vz, w.player.vx) = (top + 0.1, top + 0.1, 0.2, kicker_x);
        w.mobs[0].flung = (target_x, 0.);
        assert_eq!(of(&w, guard).heft(), heft);
        assert!(matches!(w.kick_meets(), gem_core::kick::Meets::Mob(i) if w.mobs[i].id == guard));
        // Observe the actual kick before the next flight step can spend or slow either body's speed.
        w.lab_strikes(from, at, 0., true);
        let hit = w.events.iter().find(|e| e.kind == Ev::Kick).expect("the boot swung");
        (target_x - of(&w, guard).flung.0, w.player.vx - kicker_x, (hit.x, hit.y, hit.h), gem_core::blow::Met::of(hit.cells))
    };
    let (coming, leaving) = (kick(2., 0.), kick(-2., 0.));
    let (coming_met, leaving_met) = (coming.3.unwrap(), leaving.3.unwrap());
    assert_eq!((coming.2, coming_met.on), (leaving.2, leaving_met.on));
    assert!(coming.0 > leaving.0 + 0.5 && coming.1 > leaving.1 + 0.5,
        "seed 5, same contact: coming={coming:?}, leaving={leaving:?}");
    let backing = kick(-1., 1.);
    assert!((backing.0 - leaving.0).abs() < 1e-4 && (backing.1 - leaving.1).abs() < 1e-4,
        "equal closing speeds give equal changes: backing={backing:?}, leaving={leaving:?}");
    let quiet = kick(1.5 - kick::LEG, 0.).3.unwrap().force;
    let louder = kick(3. - kick::LEG, 0.).3.unwrap().force;
    assert!(louder > quiet + 0.025, "the sound uses the closing speed: quiet={quiet}, louder={louder}");
    let separated = kick(-2. * kick::LEG, 0.);
    assert!(separated.0 == 0. && separated.1 == 0. && separated.3.is_none(),
        "a boot slower than the retreat takes no impact: separated={separated:?}");
}

#[test]
fn the_foot_that_is_gone_cannot_brace_the_guard_to_that_side() {
    use gem_matter::Zone;

    let mut w = room();
    let (x, y) = (9.5, 6.5);
    let id = stands(&mut w, MobKind::Bonehand, false, x, y);
    let m = &mut w.mobs[0];
    m.set(Mode::Idle);
    (m.face, m.since) = (0., 1.);
    // The guard faces east. Its left sole is on the north side.
    let spent = |w: &mut World, from: f32| {
        put(w, x, y + from);
        let m = of(w, id);
        let free = shares(kick::LEG, w.player.heft(w.delver), m.heft()).0;
        let goes = (2. * kick::SLOWS * w.kick_sends(m)).sqrt();
        free - goes
    };
    let both_north = spent(&mut w, 1.1);
    let full = of(&w, id).heft();
    w.mobs[0].strip(&[Zone::LegL]);
    assert!(of(&w, id).heft() < full && of(&w, id).body.share(Zone::LegL) == 0.);
    let (one_north, one_south) = (spent(&mut w, 1.1), spent(&mut w, -1.1));
    assert!(both_north > one_north + 0.05 && (one_north - one_south).abs() > 0.05,
        "seed 5, idle guard: the missing sole cannot spend speed and the remaining support depends on direction, north={both_north}/{one_north}, south={one_south}");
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
    let rat = far(MobKind::Rat, false);
    let bare = far(MobKind::Bonehand, false);
    let clad = far(MobKind::Bonehand, true);
    let golem = far(MobKind::Golem, false);
    let warden = far(MobKind::Warden, false);
    // Compare the same guard with more mass. A different body's stance can spend a different share.
    assert!(clad.0 > bare.0 && bare.1 > clad.1 + 0.6 && clad.2 > bare.2 + 0.1, "bare={bare:?}, clad={clad:?}");
    assert!(rat.1 > 2. && rat.2 < 0.1 && warden.1 < 0.2 && warden.2 > 0.6, "rat={rat:?}, warden={warden:?}");
    assert!(golem.1 < bare.1 && golem.2 > bare.2 + 0.1, "bare={bare:?}, golem={golem:?}");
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
    let (first, next) = (of(&w, near).y, of(&w, behind).y);
    let mut free = room();
    let lone = stands(&mut free, MobKind::Bonehand, false, 9.5, 9.4);
    kicked(&mut free);
    go(&mut free, 0.5);
    let unopposed = of(&free, lone).y;
    assert!(first < 9.2 && first > unopposed + 0.3, "the first guard hits the second at {first}, and goes to {unopposed} when alone");
    assert!(next < 8.1, "the guard that took the collision goes from 8.4 to {next}");
    assert!((of(&w, beside).x - 10.7).hypot(of(&w, beside).y - 9.9) < 0.3, "a boot meets one");
}

#[test]
fn a_thrown_rat_can_pass_under_a_guard() {
    let passing = |height| {
        let mut w = room();
        let rat = stands(&mut w, MobKind::Rat, false, 9.5, 9.4);
        let guard = stands(&mut w, MobKind::Bonehand, false, 9.5, 8.65);
        for m in &mut w.mobs { m.timer = 3.; if m.id == guard { m.h = height; } else { m.flung = (0., -9.); } }
        go(&mut w, 0.24);
        (of(&w, rat).y, of(&w, guard).y)
    };
    let floor = passing(0.);
    let above = passing(0.6);
    assert!(floor.1 < 8.6, "on the ground the guard receives the collision: {floor:?}");
    assert!(above.0 < 8.1 && (above.1 - 8.65).abs() < 0.01, "above it the guard stays clear: {above:?}");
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
fn a_kick_cannot_pass_a_retreating_guard_and_hit_the_wall_behind() {
    let mut w = room();
    let from = (9.5, 2.75);
    let at = (9.5, 2.35);
    put(&mut w, from.0, from.1);
    let strike = |w: &mut World| {
        w.lab_strikes(from, at, 0., true);
        let hit = w.events.iter().find(|e| e.kind == Ev::Kick).expect("the boot swung");
        gem_core::blow::Met::of(hit.cells)
    };
    assert!(strike(&mut w.clone()).is_some(), "the bare wall is within the kick's reach");
    let mut backing = w.clone();
    backing.player.vy = 2. * kick::LEG;
    assert!(strike(&mut backing).is_none() && backing.player.vy == 2. * kick::LEG,
        "a kicker moving away faster than the boot never reaches the wall");
    let id = stands(&mut w, MobKind::Bonehand, false, at.0, at.1);
    w.mobs[0].flung.1 = -2. * kick::LEG;
    assert!(matches!(w.kick_meets(), gem_core::kick::Meets::Mob(i) if w.mobs[i].id == id));
    assert!(strike(&mut w).is_none() && w.player.vy == 0. && of(&w, id).flung.1 == -2. * kick::LEG,
        "the intervening guard sets the end of the boot's path");
}

#[test]
fn a_guard_running_into_the_boot_hits_harder_at_the_same_place() {
    let mut w = room();
    let id = stands(&mut w, MobKind::Bonehand, true, 9.5, 5.55);
    w.mobs[0].set(Mode::Chase);
    w.mobs[0].timer = 3.;
    for _ in 0..8 { step(&mut w, Input::default()); }
    let m = of(&w, id);
    let (at, drive) = ((m.x, m.y), m.drive);
    assert!(at.1 > 5.65 && drive.1 > 0.6 && m.flung == (0., 0.),
        "seed 5, step 8: the guard drives toward the delver, at={at:?}, drive={drive:?}");

    let from = (at.0, at.1 + 1.1);
    put(&mut w, from.0, from.1);
    // Leave the kicker's reaction free to measure in both trials.
    w.player.vz = 0.2;
    let mut placed = w.clone();
    placed.mobs[0].drive = (0., 0.);
    let mut resumed = World::save_unpack(&w.save_pack()).0.expect("the run can be read");
    assert_eq!(of(&resumed, id).drive, drive, "the last driven step is still there after loading");
    let strike = |w: &mut World| {
        assert!(matches!(w.kick_meets(), gem_core::kick::Meets::Mob(i) if w.mobs[i].id == id));
        w.lab_strikes(from, at, 0., true);
        let hit = w.events.iter().rev().find(|e| e.kind == Ev::Kick).expect("the boot swung");
        let met = gem_core::blow::Met::of(hit.cells).expect("the boot met the guard");
        ((hit.x, hit.y, hit.h), met, of(w, id).flung, w.player.vy)
    };
    let (running, still) = (strike(&mut w), strike(&mut placed));
    assert_eq!(running.0, still.0, "the same spot was struck in both runs");
    assert_eq!(running.1.on, still.1.on, "the same material was struck in both runs");
    assert!(running.2.1 + 0.2 < still.2.1 && running.3 > still.3 + 0.2,
        "seed 5, step 8: the moving guard adds closing speed and sends a larger reaction, running={running:?}, still={still:?}");
    assert_eq!(running, strike(&mut resumed), "loading gives the same contact and reaction");
    for _ in 0..4 { for v in [&mut w, &mut resumed] { step(v, Input::default()); } }
    assert_eq!(tape::sums(&w), tape::sums(&resumed));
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
