//! The cellar is optional. Its ether plate sends a pulse along the actual iron laid in the floor.
use gem_core::{*, made::Made, map::{Floor, Options, ThingKind, SOLID}};
use gem_matter::Stuff;

fn cellar() -> (World, usize, usize, (f32, f32)) {
    let mut w = World::lab_room(7, Made::Cellar);
    w.mobs.clear();
    let m = w.floor.made.iter().find(|m| m.what == Made::Cellar).unwrap();
    let at = (m.lies[0].x, m.lies[0].y);
    let find = |kind| w.floor.things.iter().find(|t| t.room == m.room && t.kind == kind).unwrap().id;
    let (a, b) = (find(ThingKind::Plate), find(ThingKind::Cage));
    (w, a, b, at)
}
fn clear(f: &Floor, plate: usize) {
    let a = &f.things[plate];
    let way = f.reachable(true);
    assert!(way[f.idx(a.x, a.y)] && way[f.idx(f.exit.0, f.exit.1)], "seed {} floor {}", f.seed, f.depth);
}
fn wait(w: &mut World, steps: usize) {
    for _ in 0..steps { w.step_party(&[Input::default(); 2]); }
}
fn thaw(w: &mut World, gap: (f32, f32)) {
    for _ in 0..24 {
        w.lab_light(gap.0, gap.1);
        wait(w, 30);
        if w.pools.at(gap.0, gap.1).is_some_and(|s| s.0 == Stuff::Water) { break; }
    }
    assert_eq!(w.pools.at(gap.0, gap.1).map(|p| p.0), Some(Stuff::Water), "seed {} depth {} at {:?}, {:?}, {:?}", w.floor.seed, w.floor.depth, gap, w.pools.at(gap.0, gap.1), w.time);
}
fn saved(w: &World) -> World {
    let b = World::save_unpack(&w.save_pack()).0.expect("exact save opens");
    assert_eq!(w.save_differs(&b), None);
    b
}

#[test]
fn the_iron_really_stops_at_the_ice_and_the_way_out_stays_open() {
    let (mut w, a, b, gap) = cellar();
    clear(&w.floor, a);
    let (plate, bars) = (&w.floor.things[a], &w.floor.things[b]);
    let (x, y) = (plate.x, plate.y);
    let (dx, dy) = ((bars.x - x) / tuning::made::STRIP as f32, (bars.y - y) / tuning::made::STRIP as f32);
    let iron = |x: f32, y: f32| w.floor.flags_seen(x as i32, y as i32).iter().filter(|g| g.of.is_some_and(|(_, s)| s == Stuff::Iron)).count();
    assert!(iron(x + dx, y + dy) > 0 && iron(bars.x - dx, bars.y - dy) > 0);
    assert!(iron(gap.0, gap.1) < iron(x + dx, y + dy));
    assert_eq!(w.pools.at(gap.0, gap.1).unwrap().0, Stuff::Ice);
    w.lab_arc(x, y);
    wait(&mut w, 90);
    assert!(!w.floor.things[a].on && w.floor.things[b].solid);
    clear(&w.floor, a);
}

#[test]
fn another_players_foot_over_meltwater_releases_a_single_saved_prize() {
    let (mut w, a, b, gap) = cellar();
    assert_eq!(w.joins(Delver::ALL[1]), Some(1));
    let gems = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem).count();
    let start = gems(&w);
    let (x, y) = (w.floor.things[a].x, w.floor.things[a].y);
    let mut w = saved(&w);
    thaw(&mut w, gap);
    w.by(1, |w| w.lab_stand(x, y));
    wait(&mut w, 1);
    assert!(w.floor.things[a].on);
    let mut w = saved(&w);
    wait(&mut w, 120);
    let t = &w.floor.things[b];
    assert!(t.on && !t.solid && w.floor.flags[w.floor.idx(t.x, t.y)] & SOLID == 0);
    assert_eq!(gems(&w), start + 1);
    let mut w = saved(&w);
    w.lab_arc(x, y);
    wait(&mut w, 90);
    assert_eq!(gems(&w), start + 1);
    clear(&w.floor, a);
}

#[test]
fn no_generated_cellar_needs_its_prize_to_get_out() {
    let count: usize = gem_asked::map(gem_asked::seeds(400), |n| {
        let mut count = 0;
        for depth in 1..=tuning::FLOORS {
            let f = Floor::generate(n.wrapping_mul(0x9e37_79b1), depth, Options::default());
            let Some(m) = f.made.iter().find(|m| m.what == Made::Cellar) else { continue };
            let gap = m.lies[0];
            let plate = f.things.iter().find(|t| t.room == m.room && t.kind == ThingKind::Plate).unwrap().id;
            let mut w = World::lab_on(f);
            w.mobs.clear();
            let f = &w.floor;
            clear(f, plate);
            let t = &f.things[plate];
            let (x, y) = (t.x, t.y);
            let at = format!("seed {} depth {depth}", f.seed);
            assert_eq!(w.pools.at(gap.x, gap.y).map(|p| p.0), Some(Stuff::Ice), "{at}");
            w.lab_arc(x, y);
            assert!(!w.floor.things[plate].on, "{at}");
            w.lab_strikes_ice(gap.x, gap.y, 1.5);
            // On a stream the blow exposes moving water. On dry stone a sliver of ice still insulates.
            w.lab_arc(x, y);
            let exposed = w.watery(gap.x, gap.y) && w.pools.at(gap.x, gap.y).is_none();
            assert_eq!(w.floor.things[plate].on, exposed, "{at}");
            if exposed { count += 1; continue; }
            w.lab_stand(x, y);
            // Once it thaws the water can run downhill. Pour fresh water into the empty channel.
            for _ in 0..24 {
                w.lab_light(gap.x, gap.y);
                wait(&mut w, 30);
                if w.pools.at(gap.x, gap.y).is_none_or(|p| p.0 != Stuff::Ice) { break; }
            }
            w.lab_pour(Stuff::Water, gap.x, gap.y);
            assert_eq!(w.pools.at(gap.x, gap.y).map(|p| p.0), Some(Stuff::Water), "{at}");
            w.lab_arc(x, y);
            assert!(w.floor.things[plate].on, "{at}");
            count += 1;
        }
        count
    }).into_iter().sum();
    println!("{count} cellars");
    if gem_asked::full() { assert!(count >= 20); }
}
