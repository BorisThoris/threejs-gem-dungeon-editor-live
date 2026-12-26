//! What is seen through a hole is what one comes to: the place below is one and the same, looked down into or stood in.

use gem_core::lie::{Stands, Whole};
use gem_core::map::*;
use gem_core::places::PlaceId;
use gem_core::tuning::lie::CELLS;
use gem_core::*;

/// All that is drawn of a place, each under its name.
fn drawn(w: &World) -> Vec<(&'static str, String)> {
    let f = &w.floor;
    let mut n = f.clone();
    let things = std::mem::take(&mut n.things);
    vec![
        ("the floor", format!("{n:?}")), ("its things", format!("{things:?}")), ("who is about", format!("{:?}", w.mobs)), ("what lies in it", format!("{:?}", w.pools.cells)),
        ("what is loose", format!("{:?}", w.lost.iter().map(|l| (l.id, l.at.0, l.at.1, l.at.2)).collect::<Vec<_>>())), ("fires", format!("{:?}", w.fires)), ("holes in the roof", format!("{:?}", w.roof_holes())),
    ]
}
/// The place somebody has fallen into against the same floor as it is drawn from its seed and hung in the world, which is all there was of it
/// before the ground broke: it lies where that one lies, and but for what was opened and what is beside that the world has the same in every cell of it.
fn as_drawn(w: &World) {
    let land = Floor::land(w.sky.seed);
    let (one, two) = (Floor::generate(w.seed, 1, Options::default()), Floor::generate(w.seed, 2, Options::default()));
    let mut drawn = Whole::new(w.seed, &land);
    let lies = [drawn.hang(&one), drawn.hang(&two)];
    let run = |id: PlaceId| w.links().lies.iter().find(|l| l.0 == id).expect("it lies somewhere").1;
    assert_eq!([run(one.place), run(two.place)], lies, "seed {}: the run and the world hang both floors alike", w.seed);
    // The survey fixes the offsets before dressing. Independently enter by the stair as well:
    // cages, for example, cut two extra tiles into solid rock when the room is furnished.
    let mut stairs = World::new(w.seed, w.delver).with_breaks();
    stairs.lab_goes(2);
    let two = stairs.floor;
    let mut drawn = Whole::new(w.seed, &land);
    drawn.puts(lies[0], &one);
    drawn.puts(lies[1], &two);
    let mut entered = Whole::new(w.seed, &land);
    entered.puts(run(one.place), &one);
    entered.puts(run(two.place), &w.floor);
    let holes = w.roof_holes();
    let (mut airy, mut firm, mut wrong) = (0, 0, vec![]);
    for i in 0..two.tiles.len() {
        let (x, y) = (i as i32 % two.w, i as i32 / two.w);
        // The walls beside a hole go up along it.
        if holes.iter().any(|h| (*h as i32 % two.w - x).abs() <= 1 && (*h as i32 / two.w - y).abs() <= 1) { continue; }
        // Rock behind which something is hidden gets a face when somebody comes (`secrets`), and is as firm as before.
        let is = |f: &Floor| (if f.tiles[i] == Tile::Void { Tile::Wall } else { f.tiles[i] }, f.ground[i], f.ceil[i]);
        if is(&w.floor) != is(&two) { wrong.push(format!("the tile {x}, {y}: {:?} and then {:?}", is(&two), is(&w.floor))); }
        let o = lies[1].over(x, y);
        for h in -4..24 {
            let c = (o.0 * CELLS + 1, o.1 * CELLS + 2, lies[1].nought + h);
            let (a, b) = (drawn.stands(c.0, c.1, c.2), entered.stands(c.0, c.1, c.2));
            if a != b { wrong.push(format!("{x}, {y}, {h} cells up: {a:?} and then {b:?}")); }
            if a == Stands::Air(two.place) { airy += 1; } else { firm += 1; }
        }
    }
    assert!(wrong.is_empty(), "seed {}: {} are another: {:#?}", w.seed, wrong.len(), &wrong[..wrong.len().min(12)]);
    assert!(!holes.is_empty() && airy > 1000 && firm > 1000, "{airy} cells of air, {firm} of what is not");
}
/// The step in which the eyes go through is made twice: once so, and once by somebody who is held a little higher and stays above.
/// Both have the same place below, to the last stone, one stands in it and the other looks down.
#[test]
fn looked_down_into_it_is_the_place_one_stands_in() {
    for seed in [0, 100] {
        let mut w = World::lab_breaks(seed);
        let (above, below) = (w.floor.place, PlaceId::of(2, 0));
        let hole = |w: &World| w.links().holes.iter().find(|h| h.over == above).map(|h| (h.x as f32 + 0.5, h.y as f32 + 0.5, 0.));
        let mut stays = None;
        for _ in 0..60 * 40 {
            w.events.clear();
            let p = w.player.clone();
            let slab = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab && !t.gone).map(|t| (t.x, t.y)).min_by(|a, b| (a.0 - p.x).hypot(a.1 - p.y).total_cmp(&(b.0 - p.x).hypot(b.1 - p.y)));
            let to = hole(&w).map(|h| { let q = w.links().lie(above).local_of([h.0, h.1, 0.]); (q[0], q[1]) }).or(slab).expect("something to walk to");
            let d = (to.0 - p.x, to.1 - p.y);
            let far = d.0.hypot(d.1).max(0.01);
            let go = if far < 0.15 { 0. } else { 0.3 / far };
            let i = Input { mx: d.0 * go, my: d.1 * go, ..Default::default() };
            let mut held = w.clone();
            (held.player.z, held.player.pz) = (p.z + 0.7, p.pz + 0.7);
            w.step(&i);
            if w.floor.place == below { held.step(&i); stays = Some(held); break; }
        }
        let mut stays = stays.unwrap_or_else(|| panic!("seed {seed}: nobody fell"));
        assert_eq!(stays.floor.place, above, "seed {seed}: that one is still up there");
        let down = stays.sights().into_iter().find(|s| s.to == below).expect("one looks down into it");
        let up = w.sights().into_iter().find(|s| s.to == above).expect("and up out of it");
        assert!(down.down && !up.down && (0..3).all(|k| (down.by[k] + up.by[k]).abs() < 1e-4), "{:?} there and {:?} back", down.by, up.by);
        // Where the hole is, seen from here and from there, is one place in the world.
        for (a, b) in down.open.iter().zip(&up.open) { assert!((a.0[0] + down.by[0] - b.0[0]).abs() < 1e-4 && (a.0[1] + down.by[1] - b.0[1]).abs() < 1e-4 && (a.1 + down.by[2] - b.1).abs() < 1e-4, "{a:?} and {b:?}"); }
        let (seen, stood) = (stays.place_within(below, |w| drawn(w)).expect("it is awake"), drawn(&w));
        for (a, b) in seen.iter().zip(&stood) {
            if a == b { continue; }
            let k = a.1.bytes().zip(b.1.bytes()).position(|(a, b)| a != b).unwrap_or(0);
            let near = |s: &str| s.chars().skip(k.saturating_sub(120)).take(240).collect::<String>();
            panic!("seed {seed}: {} is another:\nfrom above {}\nin it      {}", a.0, near(&a.1), near(&b.1));
        }
        as_drawn(&w);
        // The sky over a place that is looked into is a step behind, and nobody sees that.
        let late = w.hour() - stays.place_within(below, |w| w.hour()).unwrap();
        assert!((0. ..0.001).contains(&late), "seed {seed}: {late} hours");
        println!("seed {}: {} things, {} creatures, by {:?}", w.seed, w.floor.things.len(), w.mobs.len(), down.by);
    }
}
/// And where the world says that place is, there it is: every tile of the room under the hole, asked of the world as it was hung before anything
/// was dug, is open where one sees it open, and has ground where one lands.
#[test]
fn the_room_below_is_where_the_world_says() {
    for seed in [0, 100] {
        let w = World::lab_breaks(seed);
        let land = Floor::land(w.sky.seed);
        let (one, two) = (Floor::generate(w.seed, 1, Options::default()), Floor::generate(w.seed, 2, Options::default()));
        let mut whole = Whole::new(w.seed, &land);
        let (a, b) = (whole.hang(&one), whole.hang(&two));
        assert_eq!(w.links().lies.iter().find(|l| l.0 == one.place).map(|l| l.1), Some(a), "seed {seed}: the run and the world hang the first floor alike");
        assert!(w.links().lies.iter().find(|l| l.0 == two.place).is_none_or(|l| l.1 == b), "seed {seed}: and the second");
        // Where the ground is thin is found out from what lies under it, by the run.
        let mut rooms = 0;
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab) {
            let o = a.over(t.x as i32, t.y as i32);
            let q = b.under(o.0, o.1);
            if !two.inside(q.0, q.1) { continue; }
            let i = (q.1 * two.w + q.0) as usize;
            if !two.tiles[i].open() { continue; }
            rooms += 1;
            let at = |h: f32| whole.stands(o.0 * CELLS + 2, o.1 * CELLS + 2, b.nought + (h * CELLS as f32).floor() as i32);
            assert_eq!(at(two.ground[i] + 0.6), Stands::Air(two.place), "seed {seed}: under the thin ground at {}, {}", t.x, t.y);
            assert!(!at(two.ground[i] - 0.4).open(), "seed {seed}: one lands on something");
        }
        assert!(rooms > 0, "seed {seed}: thin ground has a room under it");
    }
}

/// A shaft is hung after both places have opened. Looking up the stone there must
/// give the same answer before the first save as it does when the places wake.
#[test]
fn the_rock_of_a_shaft_is_the_same_before_and_after_a_save() {
    fn check(f: &Floor, lie: gem_core::lie::Lie) {
        let hill = gem_core::layers::Layers::new(f.seed);
        for y in (0..f.h).step_by(7) { for x in (0..f.w).step_by(5) {
            let at = (x as f32 + 0.5, y as f32 + 0.5);
            let z = f.bed(f.idx(at.0, at.1)) - 0.5;
            let [a, b, c] = lie.world_of([at.0, at.1, z]).map(|v| (v * CELLS as f32).floor() as i32);
            assert_eq!(f.rock_at(at.0, at.1, z), hill.ground_of(a, b, c).bed.stuff(),
                "seed {}, depth {}, at {x},{y} ({a},{b},{c})", f.seed, f.depth);
        } }
    }
    let mut w = World::lab_shaft(3);
    let mut back = World::resume(&w.save_exact()).expect("the yard and the floor beneath it");
    for run in [&mut w, &mut back] {
        let hole = run.links().holes[0];
        for id in [hole.under, hole.over] {
            let lie = run.links().lie(id);
            run.place_within(id, |p| check(&p.floor, lie)).expect("open at both ends");
        }
    }
    check(&Floor::land(w.seed), gem_core::lie::Lie::LAND);
}
