use gem_core::map::{Floor, MobKind, OPAQUE, SOLID, TENDED, ThingKind, Tile};
use gem_core::stream::Spring;
use gem_core::tuning::{DT, stream::{CARRIES, STANDS}};
use gem_core::{Input, Mode, View, World};
use gem_matter::{V, plan};

const START: (f32, f32) = (9.55, 7.39);
const EAST: f32 = 10.37;

pub fn stage() -> (World, View) {
    let mut floor = Floor::lab(5);
    let wall = floor.idx(9.5, 6.5);
    (floor.tiles[wall], floor.flags[wall]) = (Tile::Wall, OPAQUE | SOLID);
    floor.walls.plots = gem_core::bond::plots(&floor);
    let lamp = floor.add_thing(ThingKind::Brazier, 10.5, 8.5, 0);
    (lamp.on, lamp.state) = (true, TENDED);
    floor.springs.push(Spring { x: 10, y: 7, wide: 1, high: None, deep: gem_core::tuning::torrent::STANDS });
    let mut world = World::lab_on(floor);
    world.mobs.clear();
    world.lab_beast(MobKind::Rat, START.0, START.1);
    let rat = &mut world.mobs[0];
    (rat.mode, rat.face, rat.stuck) = (Mode::Idle, -std::f32::consts::FRAC_PI_2, 1.);
    // A strong shove and fast current make both legs of a single tick visible at capture scale.
    rat.flung = ((EAST - START.0) / DT, 0.);
    let weight = plan(rat.figure()).slots.iter().map(|s| s.stuff.weighs()).sum::<f32>();
    let speed = 0.4 / (DT * (CARRIES / weight.max(1.)).min(1.));
    let tile = world.floor.idx(EAST, START.1) as u32;
    for r in &mut world.streams.reaches {
        if r.at == tile && !r.top {
            (r.dir, r.speed, r.z) = ((0., -1.), speed, r.bed + STANDS);
        } else {
            (r.speed, r.z) = (0., r.bed);
        }
    }
    world.floor.springs.clear();
    assert!(world.wades(EAST, START.1) && world.current(EAST, START.1).1 < 0.);

    let (x, y): (f32, f32) = (11.8, 8.9);
    let view = View { yaw: (7.2 - y).atan2(10. - x), pitch: -0.62 };
    let p = &mut world.player;
    (p.x, p.y, p.px, p.py, p.face, p.stood) = (x, y, x, y, view.yaw, (x, y));
    (world, view)
}

pub fn advance(world: &mut World) -> [V; 3] {
    let mut still_water = world.clone();
    for reach in &mut still_water.streams.reaches { reach.speed = 0.; }
    let now = world.time;
    still_water.step(&Input::default());
    world.step(&Input::default());
    assert!((world.time - now - DT).abs() < 1e-6, "seed 5, step 1: the fixture advances one tick");
    let elbow = &still_water.mobs[0];
    let rat = &world.mobs[0];
    let from = V(START.0, START.1, elbow.z);
    let middle = V(elbow.x, elbow.y, elbow.z);
    let to = V(rat.x, rat.y, rat.z);
    assert!((elbow.x - EAST).abs() < 1e-4 && (elbow.y - START.1).abs() < 1e-4, "seed 5, step 1: the shove alone reached {middle:?}");
    assert!((to.0 - middle.0).abs() < 1e-4 && middle.1 - to.1 > 0.27, "seed 5, step 1: the current adds a northward leg from {middle:?} to {to:?}");
    [from, middle, to]
}

pub fn check(world: &World, [from, elbow, to]: [V; 3]) {
    let rat = &world.mobs[0];
    let mut parts = vec![];
    rat.stand(1., &mut parts, &mut Default::default());
    let grains: Vec<_> = plan(rat.figure()).slots.iter().filter(|s| !s.thin)
        .map(|s| parts[s.part as usize].put(s.at) - V(to.0, to.1, 0.)).collect();
    let in_wall = |at: V| (9. ..10.).contains(&at.0) && (6. ..7.).contains(&at.1);
    let crosses_wall = |root: V| grains.iter().any(|offset| in_wall(root + *offset));
    let chord = from.lerp(to, 0.5);
    assert!(crosses_wall(chord), "seed 5, step 1: a grain at the old chord midpoint {chord:?} enters the wall");

    let mut east = false;
    let mut north = false;
    for k in 0..=32 {
        let alpha = k as f32 / 32.;
        let drawn = world.drawn_mob_at(rat, alpha);
        let at = drawn.at;
        let doors = |i: usize| {
            let d = &world.floor.doors[i];
            let (x, y) = d.center();
            gem_core::doors::DoorPose { open: world.drawn_door_open(i, alpha), ground: world.floor.ground_at(x, y), grate: 0. }
        };
        rat.stand_drawn(world, drawn, &doors, &mut parts, &mut Default::default());
        let lost = plan(rat.figure()).slots.iter().filter(|s| !s.thin).any(|s| in_wall(parts[s.part as usize].put(s.at)));
        assert!(!lost, "seed 5, step 1, alpha {alpha}: a drawn grain enters the wall at {at:?}");
        let on_east = (at.1 - from.1).abs() < 1e-4 && at.0 >= from.0 - 1e-4 && at.0 <= elbow.0 + 1e-4;
        let on_north = (at.0 - elbow.0).abs() < 1e-4 && at.1 <= elbow.1 + 1e-4 && at.1 >= to.1 - 1e-4;
        assert!(on_east || on_north, "seed 5, step 1, alpha {alpha}: {at:?} is off the accepted track");
        east |= on_east && at.0 > from.0 + 0.01 && at.0 < elbow.0 - 0.01;
        north |= on_north && at.1 < elbow.1 - 0.01 && at.1 > to.1 + 0.01;
    }
    assert!(east && north, "seed 5, step 1: both accepted legs have interior frame samples");
    for (alpha, want) in [(0., from), (0.5, elbow), (1., to)] {
        let at = world.drawn_mob_at(rat, alpha).at;
        assert!((at - want).len() < 1e-4, "seed 5, step 1, alpha {alpha}: expected {want:?}, drew {at:?}");
    }
}
