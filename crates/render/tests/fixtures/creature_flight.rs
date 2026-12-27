use gem_core::doors::DoorPose;
use gem_core::map::{Floor, MobKind, OPAQUE, SOLID, TENDED, ThingKind, Tile};
use gem_core::tuning::DT;
use gem_core::{Ev, Input, Mode, View, World};
use gem_matter::{V, plan};

const LANE: f32 = 7.5;

pub fn stage(wall: bool) -> (World, View) {
    let mut floor = Floor::lab(5);
    floor.spawns.clear();
    floor.things.clear();
    if wall {
        let tile = floor.idx(7.5, LANE);
        (floor.tiles[tile], floor.flags[tile]) = (Tile::Wall, OPAQUE | SOLID);
        floor.walls.plots = gem_core::bond::plots(&floor);
    }
    let lamp = floor.add_thing(ThingKind::Brazier, 10.5, 6.0, 0);
    (lamp.on, lamp.state) = (true, TENDED);
    let mut world = World::lab_on(floor);
    let (receiver, driver, travel) = if wall { (8.7, 9.42, 1.2) } else { (8.53, 9.85, 1.) };
    for (x, face, speed) in [(receiver, 0., 0.), (driver, std::f32::consts::PI, -travel / DT)] {
        world.lab_beast(MobKind::Rat, x, LANE);
        let rat = world.mobs.last_mut().expect("the rat was placed");
        rat.set(Mode::Stagger);
        (rat.timer, rat.face, rat.flung, rat.hp, rat.max_hp) = (0.4, face, (speed, 0.), 480, 480);
    }
    let (x, y): (f32, f32) = (9.65, 9.15);
    let view = View { yaw: (LANE - y).atan2(8.9 - x), pitch: -0.65 };
    let p = &mut world.player;
    (p.x, p.y, p.px, p.py, p.face, p.stood) = (x, y, x, y, view.yaw, (x, y));
    (world, view)
}

pub struct Path { before: [V; 2], after: [V; 2], hit: f32 }

pub fn advance(world: &mut World, wall: bool) -> Path {
    let roots = |world: &World| [0, 1].map(|i| {
        let rat = &world.mobs[i];
        V(rat.x, rat.y, world.floor.ground_at(rat.x, rat.y))
    });
    let before = roots(world);
    let events = world.events.len();
    world.step(&Input::default());
    let after = roots(world);
    let lands: Vec<_> = world.events[events..].iter().filter(|e| e.kind == Ev::Land).collect();
    assert!(lands.len() >= 2 && (lands[0].x - before[0].0).abs() < 0.01 && lands[1].x > lands[0].x + 0.3,
        "seed 5, step 1: the receiver is hit first where it stands");
    assert!(after[0].0 < before[0].0 - 0.08 && before[1].0 > lands[1].x + 0.03,
        "seed 5, step 1: both rats move in the same tick, {before:?} to {after:?}");
    if wall {
        assert!(lands.get(2).is_some_and(|e| e.x < before[0].0 - 0.05 && e.x > 8.),
            "seed 5, step 1: the recipient hits the wall later");
    }
    Path { before, after, hit: lands[1].x }
}

pub fn check(world: &World, wall: bool, path: Path) -> [f32; 2] {
    for (alpha, expect) in [(0., path.before), (1., path.after)] {
        let roots = [0, 1].map(|i| world.drawn_mob_at(&world.mobs[i], alpha).at);
        assert!(roots.iter().zip(expect).all(|(&at, want)| (at - want).len() < 1e-4),
            "seed 5, step 1, alpha {alpha}: expected {expect:?}, drew {roots:?}");
    }
    let (mut approaching, mut rolling, mut waiting) = (None, None, None::<Vec<_>>);
    let (mut parts, mut spare) = (Vec::new(), Default::default());
    for k in 0..=512 {
        let alpha = k as f32 / 512.;
        let [receiver, driver] = [0, 1].map(|i| world.drawn_mob_at(&world.mobs[i], alpha));
        let doors = |i: usize| {
            let d = &world.floor.doors[i];
            let (x, y) = d.center();
            DoorPose { open: world.drawn_door_open(i, alpha), ground: world.floor.ground_at(x, y), grate: 0. }
        };
        let rat = &world.mobs[0];
        rat.stand_drawn(world, receiver, &doors, &mut parts, &mut spare);
        if driver.at.0 < path.before[1].0 - 0.01 && driver.at.0 > path.hit + 0.01 {
            assert!((receiver.at - path.before[0]).len() < 1e-4,
                "seed 5, step 1, alpha {alpha}: the incoming rat is at {:?} before the impact at {}, but the receiver has moved to {:?}",
                driver.at, path.hit, receiver.at);
            if let Some(waiting) = &waiting { assert_eq!(waiting, &parts, "seed 5, step 1, alpha {alpha}: the waiting rat's fitted pose holds"); }
            else { waiting = Some(parts.clone()); }
            approaching = Some(alpha);
        }
        if receiver.at.0 < path.before[0].0 - 0.025 && receiver.at.0 > path.after[0].0 + 0.025 {
            assert!(driver.at.0 <= path.hit + 0.01, "seed 5, step 1, alpha {alpha}: the push starts only after the impact");
            assert!(waiting.as_ref().is_some_and(|still| *still != parts),
                "seed 5, step 1, alpha {alpha}: the fitted body moves with the pushed rat");
            rolling.get_or_insert(alpha);
        }
        if wall {
            let hits = |rat: &gem_core::Mob, parts: &[gem_matter::Part]| {
                plan(rat.figure()).slots.iter().enumerate().any(|(i, s)| {
                    if s.thin || rat.body.skin.get(i).is_some_and(|g| !g.held) { return false; }
                    let at = parts[s.part as usize].put(s.at);
                    (7. ..8.).contains(&at.0) && (7. ..8.).contains(&at.1)
                })
            };
            assert!(!hits(rat, &parts), "seed 5, step 1, alpha {alpha}: a drawn grain of the pushed rat enters the wall");
            world.mobs[1].stand_drawn(world, driver, &doors, &mut parts, &mut spare);
            assert!(!hits(&world.mobs[1], &parts), "seed 5, step 1, alpha {alpha}: a drawn grain of the incoming rat enters the wall");
        }
    }
    [approaching.expect("the incoming rat travels before the collision"), rolling.expect("the pushed rat travels after the collision")]
}
