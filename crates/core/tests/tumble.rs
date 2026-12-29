//! Whoever is struck down goes down as one body, from where they stood.

use gem_core::map::{Floor, MobKind, OPAQUE, SOLID, Tile};
use gem_core::state::{Input, Mode};
use gem_core::data::Weapon;
use gem_core::World;
use gem_core::tuning::DT;
use gem_matter::{Part, V, plan};

/// One of them alone in the lab, up and about, with nobody near.
fn alone(k: MobKind, clad: bool) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (4., 4.);
    if k == MobKind::Bonehand { w.lab_guard(9.5, 6., clad); } else { w.lab_beast(k, 9.5, 6.); }
    for n in 0..150 { if n == 0 { w.mobs[0].set(Mode::Rise); } w.step(&Input::default()); if n > 60 { still(&mut w); } }
    let p = plan(w.mobs[0].figure());
    let now = stands(&w);
    let high = p.slots.iter().map(|s| now[s.part as usize].put(s.at).2).fold(f32::MIN, f32::max);
    assert!(high > p.size.1 * 0.7, "{k:?} does not stand: {high} of {}", p.size.1);
    w
}
/// It stays where it is, and stands: never put back to the start of what it does, or it would stay in what it did before that.
fn still(w: &mut World) { for m in w.mobs.iter_mut().filter(|m| !matches!(m.mode, Mode::Dead | Mode::Rise) && (m.mode != Mode::Stagger || m.t > m.timer - 0.1)) { m.reel(1.); } }
fn stands(w: &World) -> Vec<Part> { let mut out = vec![]; w.mobs[0].stand(1., &mut out, &mut Default::default()); out }
/// Struck from there until it is dead, and where its parts were just before the last blow.
fn felled(w: &mut World, from: (f32, f32)) -> Vec<Part> {
    // One blow is all it takes, so that there is all of it to see.
    w.mobs[0].hp = 1;
    for _ in 0..200 {
        let was = stands(w);
        let (x, y) = (w.mobs[0].x, w.mobs[0].y);
        w.lab_strikes((x + from.0, y + from.1), (x, y), -0.2, false);
        if w.mobs[0].mode == Mode::Dead { return was; }
        w.step(&Input::default());
        still(w);
    }
    panic!("{:?} does not die: {} left, {} hp", w.mobs[0].kind, w.mobs[0].body.left, w.mobs[0].hp);
}
fn body(w: &World) -> Option<&gem_core::lost::Lost> { w.lost.iter().find(|l| l.limp.is_some()) }

const KINDS: [(MobKind, bool); 5] = [(MobKind::Bonehand, false), (MobKind::Bonehand, true), (MobKind::Golem, false), (MobKind::Stoat, false), (MobKind::Warden, false)];

#[test]
fn a_rat_stepping_back_pushes_a_free_rat_but_cannot_crush_a_pinned_one() {
    let (lane, driver, receiver) = (7.5, 9.25, 8.53);
    let trial = |wall: bool, shove: bool| {
        let mut floor = Floor::lab(5);
        floor.things.clear();
        floor.spawns.clear();
        if wall {
            let tile = floor.idx(7.5, lane);
            (floor.tiles[tile], floor.flags[tile]) = (Tile::Wall, OPAQUE | SOLID);
            floor.walls.plots = gem_core::bond::plots(&floor);
        }
        let mut w = World::lab_on(floor);
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py, p.stood) = (11.5, 9.5, 11.5, 9.5, (11.5, 9.5));
        for (x, face) in [(driver, std::f32::consts::PI), (receiver, 0.)] {
            w.lab_beast(MobKind::Rat, x, lane);
            let rat = w.mobs.last_mut().expect("there is a rat");
            rat.set(Mode::Stagger);
            (rat.face, rat.timer) = (face, 0.4);
        }
        if shove { w.mobs[0].slips = (-0.5, 0.); }
        let hp = [w.mobs[0].hp, w.mobs[1].hp];
        w.step(&Input::default());
        let (a, b) = (&w.mobs[0], &w.mobs[1]);
        assert_eq!([a.hp, b.hp], hp, "seed 5, step 1: a slow push deals no impact injury, wall={wall}");
        assert!(a.x - b.x > 0.6 && (a.y - lane).abs() < 0.02 && (b.y - lane).abs() < 0.02,
            "seed 5, step 1: both rats stay ordered on their lane, wall={wall}, x={}/{}, y={}/{}", a.x, b.x, a.y, b.y);
        (a.x, b.x)
    };
    for wall in [false, true] {
        let (a, b) = trial(wall, false);
        assert!((a - driver).abs() < 1e-5 && (b - receiver).abs() < 1e-5,
            "seed 5, step 1: without recoil neither rat takes a step, wall={wall}, x={a}/{b}");
    }
    let (open, pinned) = (trial(false, true), trial(true, true));
    assert!(open.0 < driver - 0.03 && open.1 < receiver - 0.005 && open.1 < pinned.1 - 0.005,
        "seed 5, step 1: the free rat takes the push, and the wall takes it instead when pinned, open={open:?}, pinned={pinned:?}");
    assert!(pinned.0 > open.0 + 0.005 && pinned.1 >= receiver - 0.006,
        "seed 5, step 1: the held receiver stops both rats, open={open:?}, pinned={pinned:?}");
}

#[test]
fn nobody_jumps_or_turns_about_as_they_die() {
    for (k, clad) in KINDS { for from in [(0., 1.2), (-1.2, 0.), (1.2, 0.)] {
        let mut w = alone(k, clad);
        let was = felled(&mut w, from);
        let l = body(&w).unwrap_or_else(|| panic!("{k:?} leaves no body"));
        let p = plan(l.figure);
        let mut before: Vec<V> = was.iter().map(|q| q.at).collect();
        let ground = |w: &World, l: &gem_core::lost::Lost| V(0., 0., w.floor.ground_at(l.at.0, l.at.1));
        // The blow pushes it a little way before it dies of it.
        let far = |a: V, b: V| (a - b).len();
        let first = l.parts.iter().zip(&before).map(|(a, b)| far(a.at, *b)).fold(0f32, f32::max);
        assert!(first < 0.6, "{k:?} is {first} tiles from where it stood");
        before = l.parts.iter().map(|q| q.at + ground(&w, l)).collect();
        let mut turns: Vec<V> = l.parts.iter().map(|q| q.turn.0.norm()).collect();
        let id = l.id;
        for n in 0..200 {
            w.step(&Input::default());
            let Some(l) = w.lost.iter().find(|l| l.id == id && l.limp.is_some()) else { break };
            for (i, q) in l.parts.iter().enumerate().filter(|(i, _)| p.slots.iter().zip(&l.body.skin).any(|(s, g)| s.part as usize == *i && g.held)) {
                let (at, x) = (q.at + ground(&w, l), q.turn.0.norm());
                assert!(far(at, before[i]) < 0.45, "{k:?}: part {i} goes {} tiles in step {n}", far(at, before[i]));
                assert!(x.dot(turns[i]) > 0.9, "{k:?}: part {i} turns about in step {n}");
                (before[i], turns[i]) = (at, x);
            }
        }
    } }
}

#[test]
fn a_body_lies_on_the_floor_and_hangs_together() {
    for (k, clad) in KINDS {
        let mut w = alone(k, clad);
        felled(&mut w, (0., 1.2));
        let id = body(&w).expect("a body").id;
        let mut n = 0;
        while !w.lost.iter().find(|l| l.id == id).expect("it lies there").rests { w.step(&Input::default()); n += 1; assert!(n < 300, "{k:?} does not come to rest"); }
        let l = w.lost.iter().find(|l| l.id == id).unwrap();
        let p = plan(l.figure);
        let at: Vec<f32> = p.slots.iter().zip(&l.body.skin).filter(|(_, g)| g.held).map(|(s, _)| l.parts[s.part as usize].put(s.at).2).collect();
        let (low, high) = at.iter().fold((f32::MAX, f32::MIN), |a, z| (a.0.min(*z), a.1.max(*z)));
        let whole = plan(l.figure).size.1;
        println!("{k:?} clad {clad}: lies after {:.2} s, {low:.3} to {high:.2}, stood {whole:.2}", n as f32 * DT);
        let limp = l.limp.as_ref().unwrap();
        println!("    fastest at the end {:.2}", limp.limbs.iter().map(|l| l.v.len()).fold(0f32, f32::max));
        assert!(low > -0.12 && low < 0.1, "{k:?} lies at {low}");
        assert!(high < whole * 0.75, "{k:?} is still {high} high of {whole}");
        for (i, b) in l.limp.as_ref().unwrap().limbs.iter().enumerate() {
            let Some(j) = b.on else { continue };
            let a = l.limp.as_ref().unwrap().limbs[j as usize];
            if a.mass <= 0. || b.mass <= 0. { continue; }
            let gap = ((a.at + a.turn.go(b.there)) - (b.at + b.turn.go(b.here))).len();
            assert!(gap < 0.06, "{k:?}: bone {i} is {gap} off its joint");
        }
        w.audit().unwrap();
    }
}

#[test]
fn a_body_goes_back_to_grains_and_leaves_its_plates_as_they_lay() {
    let mut w = alone(MobKind::Bonehand, true);
    felled(&mut w, (0., 1.2));
    let (id, had) = (body(&w).expect("a body").id, w.lost.iter().find(|l| l.limp.is_some()).unwrap().body.worn);
    while body(&w).is_some_and(|l| !l.rests) { w.step(&Input::default()); }
    let lay = w.lost.iter().find(|l| l.id == id).unwrap().parts.clone();
    for _ in 0..600 { w.step(&Input::default()); }
    let l = w.lost.iter().find(|l| l.id == id).expect("the plates lie there");
    assert!(l.limp.is_none() && l.rests && l.suit.is_some() && l.parts == lay && l.body.worn == had && l.body.left == had);
    w.audit().unwrap();
}

/// `cargo test --release -p gem_core --test tumble twelve -- --nocapture`
#[test]
fn twelve_of_them_go_down_at_once_and_it_costs_little() {
    let run = |dies: bool, lies: bool, gone: bool| {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.player.x, w.player.y) = (3., 3.);
        for i in 0..12 { w.lab_guard(5.5 + (i % 6) as f32 * 1.4, 5. + (i / 6) as f32 * 2., true); }
        for m in &mut w.mobs { m.set(Mode::Rise); }
        for n in 0..150 { w.step(&Input::default()); if n > 60 { still(&mut w); } }
        if dies { for i in 0..12 { for _ in 0..30 { let (x, y) = (w.mobs[i].x, w.mobs[i].y); if w.mobs[i].mode == Mode::Dead { break; } w.lab_strikes((x, y + 0.9), (x, y), -0.2, false); } } }
        if gone { w.lost.clear(); }
        if lies { for l in &mut w.lost { l.rests = true; } }
        let bodies = w.lost.iter().filter(|l| l.limp.is_some()).count();
        let mut took: Vec<f64> = (0..60).map(|_| { let t = std::time::Instant::now(); w.step(&Input::default()); if !dies { still(&mut w); } t.elapsed().as_secs_f64() * 1e3 }).collect();
        took.sort_by(f64::total_cmp);
        (bodies, took[30], took[57])
    };
    let (up, down) = (run(false, false, false), run(true, false, false));
    // Nothing else goes on there: what is left between the two is the bodies.
    let lying = |there: bool| {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.player.x, w.player.y) = (3., 3.);
        for i in 0..12 { w.lab_guard(5.5 + (i % 6) as f32 * 1.4, 5. + (i / 6) as f32 * 2., true); }
        for m in &mut w.mobs { m.set(Mode::Rise); }
        for n in 0..150 { w.step(&Input::default()); if n > 60 { still(&mut w); } }
        for i in 0..12 { w.mobs[i].hp = 1; for _ in 0..30 { let (x, y) = (w.mobs[i].x, w.mobs[i].y); if w.mobs[i].mode == Mode::Dead { break; } w.lab_strikes((x, y + 0.9), (x, y), -0.2, false); } }
        for _ in 0..300 { w.step(&Input::default()); if w.lost.iter().all(|l| l.rests) { break; } }
        w.grains.clear();
        w.mobs.clear();
        w.lost.retain(|l| there && l.limp.is_some() && l.rests);
        let n = w.lost.len();
        let mut took: Vec<f64> = (0..60).map(|_| { w.grains.clear(); let t = std::time::Instant::now(); w.step(&Input::default()); t.elapsed().as_secs_f64() * 1e6 }).collect();
        took.sort_by(f64::total_cmp);
        (n, took[30])
    };
    let (with, none) = (lying(true), lying(false));
    println!("{} bodies at rest: {:.1} us a step, and {:.1} without them", with.0, with.1, none.1);
    // A twentieth of what they cost on their way down, however busy the machine is.
    assert!(with.0 >= 8 && with.1 - none.1 < 50., "{} bodies that lie still cost {:.1} us a step", with.0, with.1 - none.1);
    println!("the same with the bodies at rest: {:.3} ms", run(true, true, false).1);
    println!("what came off them, without the bodies: {:.3} ms", run(true, false, true).1);
    println!("twelve standing: {:.3} ms a step, at worst {:.3}; {} going down: {:.3}, at worst {:.3}", up.1, up.2, down.0, down.1, down.2);
    assert!(down.0 >= 8);
}

#[test]
fn a_kick_is_gone_over_and_not_jumped() {
    for k in [MobKind::Bonehand, MobKind::Golem, MobKind::Warden] {
        let mut w = alone(k, false);
        println!("{k:?} weighs {:.0}", w.mobs[0].heft());
        let (x, y) = (w.mobs[0].x, w.mobs[0].y);
        w.lab_strikes((x, y + 1.2), (x, y), -0.2, true);
        let (mut most, mut was, mut parts) = (0f32, (x, y), stands(&w));
        for n in 0..120 {
            w.step(&Input::default());
            let m = &w.mobs[0];
            most = most.max((m.x - was.0).hypot(m.y - was.1));
            was = (m.x, m.y);
            let now = stands(&w);
            let jump = now.iter().zip(&parts).map(|(a, b)| (a.at - b.at).len()).fold(0f32, f32::max);
            assert!(jump < 0.4, "{k:?}: a part of it goes {jump} tiles in step {n}");
            parts = now;
            if n < 45 { still(&mut w); }
        }
        assert!(most < 0.3, "{k:?} goes {most} tiles in one step");
        let m = &w.mobs[0];
        assert!(m.limp.as_ref().is_none_or(|l| l.firm > 1. && l.holds >= 1.) && m.ground_support() >= 1., "{k:?} never finds its feet");
    }
}

#[test]
fn somebody_who_is_falling_is_saved_as_they_fall() {
    let mut w = alone(MobKind::Bonehand, true);
    felled(&mut w, (0., 1.2));
    for _ in 0..10 { w.step(&Input::default()); }
    let mut o = World::save_unpack(&w.save_pack()).0.expect("it can be read");
    for _ in 0..60 { w.step(&Input::default()); o.step(&Input::default()); }
    let (a, b) = (body(&w).expect("a body"), body(&o).expect("a body"));
    assert_eq!((a.at, &a.parts), (b.at, &b.parts));
}

#[test]
fn a_kicked_guard_keeps_its_feet_on_the_floor() {
    let mut w = alone(MobKind::Bonehand, true);
    let (x, y) = (w.mobs[0].x, w.mobs[0].y);
    w.lab_strikes((x, y + 1.2), (x, y), -0.2, true);
    let b = gem_matter::bones::frame(w.mobs[0].figure());
    let p = plan(w.mobs[0].figure());
    for n in 0..60 {
        w.step(&Input::default());
        let m = &w.mobs[0];
        let now = stands(&w);
        let lowest = p.slots.iter().map(|s| now[s.part as usize].put(s.at).2).fold(f32::MAX, f32::min);
        if n < 14 && let Some(l) = &m.limp {
            println!("{n}: lowest {lowest:.2} firm {:.2} holds {:.2} act {:?}", l.firm, l.holds, m.act());
            for (k, q) in l.limbs.iter().enumerate().filter(|(k, _)| *k == 0 || b.bones[*k].leg) { println!("    {k}: z {:.2} v {:.1} {:.1} {:.1} spin {:.1} down {:.2}", q.at.2, q.v.0, q.v.1, q.v.2, q.spin.len(), q.turn.2.2); }
        }
        assert!(lowest < 0.12, "its feet are {lowest} over the floor in step {n}");
    }
}

#[test]
fn a_maul_throws_the_dead_further_than_a_sword_does() {
    let far = |arm: Weapon| {
        let mut w = alone(MobKind::Bonehand, false);
        if arm != Weapon::Sword {
            w.player.weapons.push(arm);
            assert!(w.equip(arm).is_empty());
        }
        let was = w.mobs[0].y;
        felled(&mut w, (0., 1.35));
        for _ in 0..90 { w.step(&Input::default()); }
        was - body(&w).expect("a body").at.1
    };
    let (sword, maul) = (far(Weapon::Sword), far(Weapon::Maul));
    println!("a sword sends them {sword:.2} tiles and a maul {maul:.2}");
    assert!(maul > sword + 0.3, "{maul} and {sword}");
}

/// One blow at a guard who stands at `y`, with somebody else further back if there is a place for them. How far each of the two gets from
/// where they stood, and how fast the first was ever thrown.
fn blow_at(arm: Weapon, drawn: bool, first: Option<(f32, bool)>, behind: Option<f32>) -> ([f32; 2], f32) {
    const UP: f32 = -std::f32::consts::FRAC_PI_2;
    let mut w = World::lab(5);
    (w.floor.things, w.floor.made) = Default::default();
    w.mobs.clear();
    let stands = [first, behind.map(|y| (y, false))];
    let who = stands.map(|s| s.map(|(y, clad)| {
        let id = w.lab_guard(9.5, y, clad);
        let m = w.mobs.last_mut().unwrap();
        m.set(Mode::Stagger);
        (m.timer, m.face, m.hp, m.max_hp) = (9., -UP, 40, 40);
        id
    }));
    let near = first.map_or(7., |f| f.0);
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face, p.weapon) = (9.5, near + 1.3, 9.5, near + 1.3, UP, arm);
    if !p.weapons.contains(&arm) { p.weapons.push(arm); }
    let look = Input { aim: Some(UP), pitch: -0.15, ..Input::default() };
    if drawn {
        let ticks = (w.player.charge_time() / DT).ceil() as usize + 2;
        for _ in 0..ticks { w.step(&Input { combat: true, attack: true, ..look }); }
        w.step(&look);
        assert!(w.player.arms.charged(), "{arm:?} was drawn back");
    }
    let (mut far, mut fast) = ([0f32; 2], 0f32);
    for n in 0..140 {
        w.step(&Input { attack: !drawn && n == 0, ..look });
        for (k, id) in who.iter().enumerate() {
            let Some(m) = id.and_then(|id| w.mobs.iter().find(|m| m.id == id)) else { continue };
            far[k] = far[k].max(stands[k].unwrap().0 - m.y);
            if k == 0 { fast = fast.max(m.flung.0.hypot(m.flung.1)); }
        }
        w.audit().unwrap();
    }
    (far, fast)
}

#[test]
fn a_guard_thrown_by_a_maul_shoves_the_one_behind() {
    let bare = Some((7., false));
    let (both, fast) = blow_at(Weapon::Maul, true, bare, Some(5.4));
    println!("a drawn maul sends the first {:.2} tiles at {fast:.1} a second, and that one the next {:.2}", both[0], both[1]);
    assert!(fast > 0. && both[1] > 0.1, "the first goes at {fast} and the next {} tiles", both[1]);
    // The maul does not reach the one behind, and an edge throws nobody into them.
    let alone = blow_at(Weapon::Maul, true, None, Some(5.4)).0[1];
    let (cut, sword) = blow_at(Weapon::Sword, true, bare, Some(5.4));
    assert!(alone < 0.05 && cut[1] < 0.05 && sword == 0., "with nobody before them {alone}, behind one who was cut {}, who went at {sword}", cut[1]);
}

#[test]
fn a_light_tap_of_a_maul_throws_nobody_and_plates_hold_against_a_drawn_one() {
    let (tapped, fast) = blow_at(Weapon::Maul, false, Some((7., false)), None);
    let (bare, clad) = (blow_at(Weapon::Maul, true, Some((7., false)), None).0[0], blow_at(Weapon::Maul, true, Some((7., true)), None).0[0]);
    println!("tapped {:.2} tiles, drawn {bare:.2}, in plate {clad:.2}", tapped[0]);
    assert!(tapped[0] > 0. && fast == 0., "a tap lands, and throws them at {fast}");
    assert!(bare > tapped[0] + 0.3 && bare > clad + 0.1, "bare {bare}, in plate {clad}, tapped {}", tapped[0]);
}

#[test]
fn nobody_is_thrown_through_a_wall_by_a_maul() {
    // The floor ends at 2.
    let (far, fast) = blow_at(Weapon::Maul, true, Some((3., false)), None);
    assert!(fast > 0. && far[0] < 1., "thrown at {fast}, {} tiles from where they stood", far[0]);
}

#[test]
fn a_body_that_lies_there_is_moved_by_a_push_and_comes_to_rest_again() {
    let mut w = alone(MobKind::Bonehand, false);
    felled(&mut w, (0., 1.2));
    while body(&w).is_some_and(|l| !l.rests) { w.step(&Input::default()); }
    let l = body(&w).expect("a body");
    let (who, was) = (l.owner, l.at);
    let push = V(1., 0., 0.4) * (l.limp.as_ref().unwrap().mass() * 5.);
    assert!(w.body_pushed(who, V(was.0 - 0.3, was.1, w.floor.ground_at(was.0, was.1) + 0.1), push));
    for _ in 0..240 { w.step(&Input::default()); }
    let l = body(&w).expect("it is still a body");
    assert!(l.rests && l.at.0 > was.0 + 0.3, "it went from {was:?} to {:?}", l.at);
}

/// Struck again and again from one place, at any height, until long after it is dead.
#[test]
fn nobody_who_is_struck_down_goes_up() {
    for (k, clad) in KINDS { for from in [(0., -1.2), (1.2, 0.)] { for pitch in [0.1, 0., -0.1, -0.16, -0.3, -0.5] {
        let mut w = alone(k, clad);
        let tall = plan(w.mobs[0].figure()).size.1;
        let (x, y) = (w.mobs[0].x, w.mobs[0].y);
        (w.mobs[0].hp, w.mobs[0].max_hp) = (6, 6);
        for n in 0..240 {
            if n % 21 == 0 && n < 147 { w.lab_strikes((x + from.0, y + from.1), (x, y), pitch, false); }
            w.step(&Input::default());
            let living = w.mobs.iter().filter_map(|m| m.limp.as_ref().map(|l| {
                // A body back on its feet can still have active joints when it next raises a weapon.
                let mut expected = tall;
                if l.firm > 1. && l.holds >= 1. && matches!(m.mode, Mode::Windup | Mode::Attack) {
                    let mut raw = m.clone();
                    raw.limp = None;
                    let mut pose = vec![];
                    raw.stand(1., &mut pose, &mut Default::default());
                    expected = plan(m.figure()).slots.iter().zip(&m.body.skin).filter(|(_, g)| g.held)
                        .map(|(s, _)| pose[s.part as usize].put(s.at).2).fold(tall, f32::max);
                    assert!(l.limbs[0].at.2 < tall + 0.3, "{k:?}: the trunk goes up when it draws back");
                }
                (l, "alive", expected)
            }));
            for (l, what, expected) in living.chain(w.lost.iter().filter_map(|l| l.limp.as_ref()).map(|l| (l, "dead", tall))) {
                let high = l.limbs.iter().filter(|q| q.mass > 0.).map(|q| q.at.2).fold(f32::MIN, f32::max);
                assert!(high < expected + 0.3, "{k:?} clad {clad}, {what}, struck from {from:?} at {pitch}: {high} high in step {n}: {:?}", l.limbs.iter().filter(|q| q.mass > 0.).map(|q| (q.mass, q.at, q.v)).collect::<Vec<_>>());
            }
        }
    } } }
}

#[test]
fn a_swing_gives_at_the_wall() {
    use gem_core::map::{OPAQUE, SOLID, Tile};
    use gem_matter::Zone;

    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_guard(9.55, 6.5, false);
    let m = &mut w.mobs[0];
    m.face = 0.;
    m.set(Mode::Attack);
    m.since = 1.;
    let plan = plan(m.figure());
    let mut out = vec![];
    let mut spare = Default::default();
    let reach = |out: &[Part]| plan.slots.iter().filter(|s| matches!(s.zone, Zone::ArmR | Zone::Held)).map(|s| out[s.part as usize].put(s.at).0).fold(f32::MIN, f32::max);
    m.stand_on(&w.floor, 1., &mut out, &mut spare);
    assert!(reach(&out) > 10., "the swing should reach the wall when free: {}", reach(&out));

    for y in 4..9 {
        let i = w.floor.idx(10.5, y as f32 + 0.5);
        (w.floor.tiles[i], w.floor.flags[i]) = (Tile::Wall, OPAQUE | SOLID);
    }
    let stopped = m.stand_on(&w.floor, 1., &mut out, &mut spare);
    assert!(stopped & ((1 << Zone::ArmR as u8) | (1 << Zone::Held as u8)) != 0);
    assert!(reach(&out) < 10., "the weapon ends inside the wall at {}", reach(&out));
}

#[test]
fn the_room_stops_a_limb_at_the_door_leaf_as_it_swings() {
    let mut w = World::lab(5);
    w.lab_leaf(9., 7.);
    let door = w.floor.doors.last_mut().unwrap();
    door.barred = false;
    let door = door.clone();
    let mut parts = vec![];
    let figure = gem_core::doors::hang_at(&w.floor, &door, 0., &mut parts);
    let at = gem_core::doors::placement(&w.floor, &door, 0.).0 + V(0., 0., 1.);
    let board = plan(figure).slots.iter().filter(|s| !s.thin).min_by(|a, b| {
        let far = |s: &gem_matter::Slot| (parts[s.part as usize].put(s.at) - at).len();
        far(a).total_cmp(&far(b))
    }).expect("the blade of the door is made of boards");
    let closed = parts[board.part as usize].put(board.at);
    assert!(w.floor.body_shut(closed, 0.02));
    w.floor.doors.last_mut().unwrap().open = 1.;
    gem_core::doors::hang_at(&w.floor, &door, 1., &mut parts);
    let open = parts[board.part as usize].put(board.at);
    assert!(!w.floor.body_shut(closed, 0.02), "the leaf has swung away from {closed:?}");
    assert!(w.floor.body_shut(open, 0.02), "the same board is at {open:?} now");
}

#[test]
fn the_room_holds_back_the_bones_of_a_living_guard() {
    use gem_core::map::{OPAQUE, SOLID, Tile};
    use gem_matter::Zone;

    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_guard(9.55, 6.5, false);
    (w.player.x, w.player.y) = (4., 4.);
    for y in 4..9 {
        let i = w.floor.idx(10.5, y as f32 + 0.5);
        (w.floor.tiles[i], w.floor.flags[i]) = (Tile::Wall, OPAQUE | SOLID);
    }
    let m = &mut w.mobs[0];
    m.face = 0.;
    m.set(Mode::Attack);
    m.since = 1.;
    let p = plan(m.figure());
    for step in 0..8 {
        w.step(&Input::default());
        let m = &w.mobs[0];
        let l = m.limp.as_ref().expect("the bones keep working against the wall");
        let at = stands(&w);
        for s in p.slots.iter().filter(|s| matches!(s.zone, Zone::ArmR | Zone::Held)) {
            let at = at[s.part as usize].put(s.at);
            assert!(at.0 < 10.02, "unfitted bone is inside the wall at {at:?} in step {step}");
        }
        for joint in l.limbs.iter().filter(|b| b.mass > 0.) {
            let Some(parent) = joint.on.map(|j| &l.limbs[j as usize]) else { continue };
            let gap = (joint.at + joint.turn.go(joint.here) - parent.at - parent.turn.go(joint.there)).len();
            assert!(gap < 0.09, "joint opens by {gap} in step {step}");
        }
    }
}
