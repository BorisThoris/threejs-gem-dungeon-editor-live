//! Finite water can bridge the corner, but only a completed hand stroke powers the old engine.
use gem_core::{*, made::Made, map::{Floor, Options, ThingKind}};
use gem_matter::Stuff;

fn parts(f: &Floor) -> (usize, usize, usize) {
    let room = f.made.iter().find(|m| m.what == Made::Machine).unwrap().room;
    let find = |kind| f.things.iter().find(|t| t.room == room && t.kind == kind).unwrap().id;
    (find(ThingKind::Lever), find(ThingKind::Pipe), find(ThingKind::Cage))
}
fn wait(w: &mut World, ticks: usize) {
    for _ in 0..ticks { w.step_party(&[Input::default(); 2]); }
}
fn saved(w: &World) -> World {
    let b = World::save_unpack(&w.save_pack()).0.expect("exact save opens");
    assert_eq!(w.save_differs(&b), None);
    b
}
fn use_at(w: &mut World, k: usize, i: usize) {
    let t = &w.floor.things[i];
    let (a, d) = (t.face + std::f32::consts::PI, t.out());
    let (x, y) = (t.x + d.0 * 0.9, t.y + d.1 * 0.9);
    w.by(k, |w| w.lab_stand(x, y));
    let mut inputs = [Input::default(); 2];
    inputs[k] = Input { aim: Some(a), use_: true, ..Default::default() };
    w.step_party(&inputs);
    wait(w, 1);
}
fn clear(f: &Floor, lever: usize, pipe: usize) {
    let ways = f.reachable(true);
    assert!(ways[f.idx(f.exit.0, f.exit.1)], "exit on seed {} depth {}", f.seed, f.depth);
    for i in [lever, pipe] {
        let t = &f.things[i];
        let d = t.out();
        assert!(ways[f.idx(t.x + d.0 * 0.9, t.y + d.1 * 0.9)], "{t:?}");
    }
}

#[test]
fn a_dry_stroke_is_spent_and_water_alone_does_not_run_it() {
    let mut w = World::lab_room(7, Made::Machine);
    w.mobs.clear();
    let (a, p, b) = parts(&w.floor);
    clear(&w.floor, a, p);
    let initial = w.floor.things[p].t;
    assert_eq!(initial, tuning::pipes::HOLDS);
    wait(&mut w, 120);
    assert_eq!(w.floor.things[p].t, initial);
    assert!(w.floor.things[b].solid);
    w.lab_uses(a);
    wait(&mut w, 40);
    assert_eq!(w.floor.things[a].t, 1.);
    assert!(w.floor.things[b].solid);
    assert_eq!(w.events.iter().filter(|e| e.kind == Ev::Arc).count(), 1);
    w.lab_uses(p);
    wait(&mut w, 80);
    assert!(w.floor.things[p].t < initial && w.floor.things[p].t > 0.);
    let mut w = saved(&w);
    wait(&mut w, 300);
    assert!(w.floor.things[b].solid);
    assert_eq!(w.floor.things[p].t, 0.);
    assert_eq!(w.floor.things[p].state, 0);
    clear(&w.floor, a, p);
}

#[test]
fn one_opens_the_valve_and_another_works_the_handle() {
    let mut w = World::lab_room(7, Made::Machine);
    w.mobs.clear();
    assert_eq!(w.joins(Delver::ALL[1]), Some(1));
    let (a, p, b) = parts(&w.floor);
    let gems = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem).count();
    let before = gems(&w);
    use_at(&mut w, 0, p);
    wait(&mut w, 32);
    assert!(!w.floor.things[p].on && w.floor.things[p].t < tuning::pipes::HOLDS && w.floor.things[b].solid);
    use_at(&mut w, 1, a);
    assert!(w.floor.things[a].t > 0. && w.floor.things[a].t < 1.);
    let mut w = saved(&w);
    wait(&mut w, 120);
    assert!(w.floor.things[b].on && !w.floor.things[b].solid);
    assert_eq!(gems(&w), before + 1);
    clear(&w.floor, a, p);
    let mut w = saved(&w);
    w.lab_uses(a);
    wait(&mut w, 30);
    w.lab_uses(a);
    wait(&mut w, 30);
    assert_eq!(gems(&w), before + 1);
}

#[test]
fn the_bent_strip_is_iron_and_both_controls_are_reachable() {
    let count: usize = gem_asked::map(gem_asked::seeds(400), |n| {
        let mut count = 0;
        for depth in 1..=tuning::FLOORS {
            let f = Floor::generate(n.wrapping_mul(0x9e37_79b1), depth, Options::default());
            if !f.made.iter().any(|m| m.what == Made::Machine) { continue; }
            let mut w = World::lab_on(f);
            w.mobs.clear();
            let (a, p, b) = parts(&w.floor);
            let f = &w.floor;
            clear(f, a, p);
            let (start, joint, end) = (&f.things[a], &f.things[p], &f.things[b]);
            let (x, y) = (joint.x as i32, joint.y as i32);
            let arm = |t: &gem_core::map::Thing| (t.x as i32 - x, t.y as i32 - y);
            let (u, v) = (arm(start), arm(end));
            assert_eq!(u.0 * v.0 + u.1 * v.1, 0);
            for (dx, dy) in [u, v] {
                let grains = f.flags_seen(x + dx.signum(), y + dy.signum());
                assert!(grains.iter().any(|g| g.of.is_some_and(|(_, s)| s == Stuff::Iron)), "seed {} depth {depth}, {dx},{dy}", f.seed);
            }
            let at = format!("seed {} depth {depth}", f.seed);
            w.lab_uses(a);
            wait(&mut w, 30);
            assert!(w.floor.things[b].solid && !w.floor.things[a].on, "{at}: dry");
            w.lab_uses(a);
            w.lab_uses(p);
            wait(&mut w, 45);
            assert!(w.floor.things[b].solid && !w.floor.things[a].on, "{at}: idle");
            w.lab_uses(a);
            wait(&mut w, 90);
            assert!(w.floor.things[b].on && w.floor.things[a].on, "{at}: wet");
            clear(&w.floor, a, p);
            count += 1;
        }
        count
    }).into_iter().sum();
    println!("{count} old engines");
    if gem_asked::full() { assert!(count >= 20); }
}
