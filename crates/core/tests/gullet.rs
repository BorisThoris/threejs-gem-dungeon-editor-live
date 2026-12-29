//! A room that is alive: it closes, it holds its door, it hits back, and it can be let alone, fed, burnt or killed.

use gem_core::gullet::living;
use gem_core::made::Made;
use gem_core::map::*;
use gem_core::tuning::gullet::*;
use gem_core::*;
use gem_matter::Stuff;

/// Spore caps swell as well, but have no width to tell of.
fn spat(w: &World) -> bool { w.events.iter().any(|x| x.kind == Ev::Swell && x.n > 0.) }
const SEEDS: [u32; 6] = [5, 77, 1234, 9001, 31337, 424242];
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
/// The room with nobody else in it, nothing with teeth, and nothing alight for a blade to knock down, a moment after coming in.
fn room(seed: u32) -> World {
    // Remember the seed found by the lab, not a copy of the world's whole floor.
    static FOUND: std::sync::Mutex<std::collections::BTreeMap<u32, u32>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let start = FOUND.lock().unwrap().get(&seed).copied().unwrap_or(seed);
    let mut w = World::lab_room(start, Made::Gullet);
    FOUND.lock().unwrap().insert(seed, w.floor.seed);
    w.mobs.clear(); for t in &mut w.floor.things { if is_trap(t.kind) || t.kind == ThingKind::Torch { t.gone = true; } } go(&mut w, &still(0.), 1.6); w.events.clear(); w }
fn still(a: f32) -> Input { Input { aim: Some(a), ..Default::default() } }
fn go(w: &mut World, i: &Input, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(i); w.audit().unwrap(); } }
fn stand(w: &mut World, x: f32, y: f32) { let z = w.floor.ground_at(x, y); let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); (p.z, p.pz, p.vz, p.stood) = (z, z, 0., (x, y)); }
/// Whether there is room for a wide swing there: nothing solid within half a tile.
fn swings(w: &World, x: f32, y: f32) -> bool { [(-0.49, -0.49), (0.49, -0.49), (-0.49, 0.49), (0.49, 0.49)].iter().all(|o| { let i = w.floor.idx(x + o.0, y + o.1); w.floor.tiles[i].open() && w.floor.flags[i] & SOLID == 0 }) }
fn heart(w: &World) -> usize { w.floor.things.iter().position(|t| t.kind == ThingKind::Gland).unwrap() }
fn rinds(w: &World) -> Vec<usize> { (0..w.floor.things.len()).filter(|&i| w.floor.things[i].kind == ThingKind::Rind).collect() }
fn left(w: &World, i: usize) -> f32 { if w.floor.things[i].gone { 0. } else { w.prop(i).map_or(1., |p| p.body.left as f32 / p.body.skin.len() as f32) } }
/// In that room: others on the same floor have pools of their own.
fn cells(w: &World, s: Stuff) -> usize { let r = w.floor.things[heart(w)].room as i32; w.pools.cells.iter().filter(|c| c.stuff == s && { let (x, y) = w.pools.spot(c.at); w.floor.room_of(x, y) == r }).count() }
/// The same as so many full cells: on a floor that is not level a little of it lies in many.
fn full(w: &World, s: Stuff) -> usize { let r = w.floor.things[heart(w)].room as i32; (w.pools.cells.iter().filter(|c| c.stuff == s && { let (x, y) = w.pools.spot(c.at); w.floor.room_of(x, y) == r }).map(|c| c.deep).sum::<f32>() / s.row().flow.unwrap().stands).ceil() as usize }
/// Before a wall of it, in reach, looking at it.
fn before(w: &mut World, i: usize) -> f32 { let t = &w.floor.things[i]; let (o, x, y) = (t.out(), t.x, t.y); stand(w, x + o.0 * 1.05, y + o.1 * 1.05); (-o.1).atan2(-o.0) }
/// One with room to stand before it and to step aside, and too far from the door for that to be fed by what runs out of it.
fn a_rind(w: &World) -> usize {
    let r = w.floor.things[heart(w)].room as i32;
    let bare = |x: f32, y: f32| w.floor.room_of(x, y) == r && w.floor.flags[w.floor.idx(x, y)] & SOLID == 0;
    let (dx, dy) = w.floor.doors.iter().find(|d| living(&w.floor, d)).map_or((-9., -9.), |d| d.center());
    rinds(w).into_iter().find(|&i| (w.floor.things[i].x - dx).hypot(w.floor.things[i].y - dy) > 4. && { let t = &w.floor.things[i]; let o = t.out(); (1..5).all(|k| bare(t.x + o.0 * k as f32, t.y + o.1 * k as f32)) && t.n == 0 && t.state == 0 }).unwrap_or_else(|| rinds(w)[0])
}
/// One blow, and the time to get over it.
fn hit(w: &mut World, a: f32) { w.step(&Input { attack: true, ..still(a) }); go(w, &still(a), 0.7); }
/// The same at the middle of what is left of a thing: a level edge goes over the heart.
fn hit_at(w: &mut World, i: usize) { let (aim, pitch) = w.lab_sight(i); let look = Input { pitch, ..still(aim) }; w.step(&Input { attack: true, ..look }); go(w, &look, 0.7); }
/// Which door it is, and a place on each side: in the room, and out of it.
fn door(w: &World) -> (usize, (f32, f32), (f32, f32)) {
    let i = w.floor.doors.iter().position(|d| living(&w.floor, d)).unwrap();
    let (d, r) = (&w.floor.doors[i], w.floor.doors[i].room);
    let (x, y) = d.center();
    let side = |k: f32| if d.across { (x + k, y) } else { (x, y + k) };
    let of = [side(2.2), side(-2.2)];
    // A passage may be counted to the room as well: the middle of it says which side is in.
    let m = &w.floor.rooms[r];
    let far = |p: (f32, f32)| (p.0 - m.x as f32 - m.w as f32 / 2.).hypot(p.1 - m.y as f32 - m.h as f32 / 2.);
    if far(of[0]) < far(of[1]) { (i, of[0], of[1]) } else { (i, of[1], of[0]) }
}
/// Rooms where nothing stands in the way on either side of that door.
fn seeds() -> Vec<u32> {
    static CLEAR: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    CLEAR.get_or_init(clear_doors).clone()
}
fn clear_doors() -> Vec<u32> {
    let bare = |w: &World| { let (i, a, b) = door(w); let d = &w.floor.doors[i]; let (sx, sy) = if d.across { (0., 0.6) } else { (0.6, 0.) };
        // What lies there to eat would have it open at once.
        let c = d.center();
        let food = w.grains.iter().any(|g| matches!(g.stuff, Stuff::Flesh | Stuff::Bone) && (g.x - c.0).hypot(g.y - c.1) < 4.) || w.pools.cells.iter().any(|p| matches!(p.stuff, Stuff::Blood | Stuff::Tallow) && { let (x, y) = w.pools.spot(p.at); (x - c.0).hypot(y - c.1) < 4. });
        !food && (0..=8).all(|k| [-1., 0., 1.].iter().all(|j| { let k = k as f32 / 8.; let (x, y) = (a.0 + (b.0 - a.0) * k + sx * j, a.1 + (b.1 - a.1) * k + sy * j); w.floor.flags[w.floor.idx(x, y)] & SOLID == 0 })) };
    (0..60u32).map(|s| s * 101 + 5).filter(|&s| bare(&World::lab_room(s, Made::Gullet))).take(6).collect()
}
/// Walks straight there, and says how long it took.
fn walk(w: &mut World, to: (f32, f32), most: f32) -> Option<f32> {
    for n in 0..(most * 60.) as u32 {
        let (dx, dy) = (to.0 - w.player.x, to.1 - w.player.y);
        let d = dx.hypot(dy);
        if d < 0.3 { return Some(n as f32 / 60.); }
        w.step(&Input { mx: dx / d, my: dy / d, aim: Some(dy.atan2(dx)), ..Default::default() });
        w.audit().unwrap();
    }
    None
}
/// In by the door that is alive, and it has shut.
fn shut_in(seed: u32) -> (World, usize, (f32, f32), (f32, f32)) {
    let mut w = room(seed);
    let (i, inside, out) = door(&w);
    stand(&mut w, out.0, out.1);
    // Nobody has ever been in there.
    w.flesh = Default::default();
    let r = w.floor.doors[i].room;
    w.floor.rooms[r].visited = false;
    go(&mut w, &still(0.), 1.);
    walk(&mut w, inside, 6.).expect("it lets anybody in");
    go(&mut w, &still(0.), 1.5);
    assert!(w.floor.doors[i].open == 0. && w.flesh.holds(), "seed {seed}: it shuts behind you, and holds");
    (w, i, inside, out)
}

#[test]
fn it_is_laid_as_it_should_be() {
    let (n, only) = gem_asked::map(gem_asked::seeds(400), |s| {
        let (mut n, mut only) = (0, 0);
        for d in 1..=3 {
            let f = Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Options::default());
            let Some(m) = f.made.iter().find(|m| m.what == Made::Gullet) else { continue };
            n += 1;
            let of = |k| f.things.iter().filter(move |t| t.kind == k && t.room == m.room);
            assert!(of(ThingKind::Gland).count() == 1 && of(ThingKind::Rind).count() >= RINDS_LEAST && of(ThingKind::Rind).filter(|t| t.n > 0).count() == 1, "seed {s} depth {d}");
            let doors: Vec<_> = f.doors.iter().filter(|d| living(&f, d)).collect();
            let ways = f.doors.iter().filter(|o| (o.room == doors[0].other || o.other == doors[0].other) && o.kind == DoorKind::Door && !o.locked).count();
            only += (ways < 2) as i32;
            assert!(doors.len() == 1 && doors[0].kind == DoorKind::Door && !doors[0].locked, "seed {s} depth {d}");
        }
        (n, only)
    }).into_iter().fold((0, 0), |(a, b), (n, m)| (a + n, b + m));
    println!("built {n} times over {} seeds; {only} times the door is the only one to where it goes", gem_asked::seeds(400).count());
    if gem_asked::all("frequency over 400 seeds") { assert!(n >= 20, "{n}"); }
}

#[test]
fn what_is_cut_bleeds_and_closes_and_what_is_burnt_does_not() {
    gem_asked::map(SEEDS, |seed| {
        let mut w = room(seed);
        let i = a_rind(&w);
        let a = before(&mut w, i);
        hit(&mut w, a);
        let cut = left(&w, i);
        assert!(cut < 0.97, "seed {seed}: {cut}");
        assert!(saw(&w, Ev::Flinch));
        go(&mut w, &still(a), 1.);
        assert!(cells(&w, Stuff::Blood) > 0, "seed {seed}: it bleeds");
        go(&mut w, &still(a), 14.);
        assert!(left(&w, i) == 1., "seed {seed}: closed {} of {cut}", left(&w, i));
        // Right through, and it comes back out of the wall.
        w.player.lives = 9;
        for _ in 0..12 { if w.floor.things[i].gone { break; } before(&mut w, i); w.player.lives = 9; hit(&mut w, a); }
        assert!(w.floor.things[i].gone, "seed {seed}");
        stand_off(&mut w);
        go(&mut w, &still(a), 40.);
        assert!(left(&w, i) == 1., "seed {seed}: {}", left(&w, i));
        // Fire.
        let t = &w.floor.things[i]; let o = t.out(); let (x, y) = (t.x + o.0 * 0.3, t.y + o.1 * 0.3);
        w.lab_light(x, y);
        go(&mut w, &still(a), 40.);
        let burnt = left(&w, i);
        assert!(burnt < 0.95, "seed {seed}: {burnt}");
        go(&mut w, &still(a), 30.);
        assert!(left(&w, i) <= burnt && w.floor.things[i].state == 3, "seed {seed}");
    });
}
/// Out of reach of all of it, and still near.
fn stand_off(w: &mut World) { let (_, _, out) = door(w); stand(w, out.0, out.1); }

#[test]
fn the_door_holds_and_gives_to_everything() {
    gem_asked::map(seeds(), |seed| {
        // By itself, with nobody at it.
        let (mut w, i, inside, _) = shut_in(seed);
        go(&mut w, &still(0.), HOLDS);
        let c = w.floor.doors[i].center();
        let near = (c.0 + (inside.0 - c.0) * 0.5, c.1 + (inside.1 - c.1) * 0.5);
        walk(&mut w, near, 3.);
        go(&mut w, &still(0.), 0.4);
        assert!(w.floor.doors[i].open == 1., "seed {seed}: by itself");
        // Leant on.
        let (mut w, i, _, out) = shut_in(seed);
        let took = walk(&mut w, out, 8.).unwrap_or_else(|| panic!("seed {seed}: nobody is kept"));
        assert!((1.2..5.).contains(&took), "seed {seed}: {took}, and was it shut? {}", w.floor.doors[i].open);
        assert_eq!(w.player.lives, 9, "seed {seed}");
        // Cut.
        let (mut w, i, _, out) = shut_in(seed);
        let (x, y) = w.floor.doors[i].center();
        let a = (y - w.player.y).atan2(x - w.player.x);
        w.player.x += a.cos() * 0.55; w.player.y += a.sin() * 0.55;
        hit(&mut w, a);
        assert!(w.floor.doors[i].open > 0.9, "seed {seed}: to a bare blade, {}", w.floor.doors[i].open);
        assert!(walk(&mut w, out, 3.).is_some(), "seed {seed}");
        // Burnt.
        let (mut w, i, _, _) = shut_in(seed);
        let c = w.floor.doors[i].tiles().next().unwrap();
        w.lab_light(c.0 as f32 + 0.5, c.1 as f32 + 0.5);
        go(&mut w, &still(0.), 1.);
        assert!(w.floor.doors[i].open == 1., "seed {seed}: to fire");
        // Fed.
        let (mut w, i, inside, _) = shut_in(seed);
        let c = w.floor.doors[i].center();
        let at = (c.0 + (inside.0 - c.0) * 0.55, c.1 + (inside.1 - c.1) * 0.55);
        let had = cells(&w, Stuff::Tallow);
        for _ in 0..3 { w.lab_pour(Stuff::Tallow, at.0, at.1); }
        assert!(cells(&w, Stuff::Tallow) > had);
        go(&mut w, &still(0.), 1.5);
        assert!(w.floor.doors[i].open == 1., "seed {seed}: to food");
        go(&mut w, &still(0.), 8.);
        assert!(w.floor.doors[i].open == 1., "seed {seed}: and it is content for a while");
    });
}

/// Only moving, as those who know nothing do: in and out by every door of it, and nothing lost, and nobody kept long.
#[test]
fn walking_through_costs_nothing() {
    let (through, alive) = gem_asked::map(0..40u32, |s| {
        let (mut through, mut alive) = (0, 0);
        let mut w = World::lab_room(s.wrapping_mul(977) + 3, Made::Gullet);
        w.mobs.clear();
        go(&mut w, &still(0.), 0.5);
        // The same rooms without any of it: whatever else is on the floor does what it does.
        let mut bare = w.clone();
        bare.floor.made.retain(|m| m.what != Made::Gullet);
        for t in bare.floor.things.iter_mut().filter(|t| matches!(t.kind, ThingKind::Gland | ThingKind::Rind)) { (t.gone, t.on) = (true, false); }
        let r = w.floor.things[heart(&w)].room;
        let doors: Vec<usize> = (0..w.floor.doors.len()).filter(|&i| { let d = &w.floor.doors[i]; (d.room == r || d.other == r) && d.kind == DoorKind::Door && !d.locked }).collect();
        for i in doors {
            let d = &w.floor.doors[i];
            let (x, y) = d.center();
            let side = |k: f32| if d.across { (x + k, y) } else { (x, y + k) };
            let (a, b) = if w.floor.room_of(side(1.6).0, side(1.6).1) == r as i32 { (side(1.6), side(-1.6)) } else { (side(-1.6), side(1.6)) };
            if [a, b].iter().any(|p| w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID != 0) { continue; }
            let mut lives = [0; 2];
            for (n, w) in [&mut w, &mut bare].into_iter().enumerate() {
                w.player.lives = 9;
                stand(w, b.0, b.1);
                go(w, &still(0.), 0.8);
                assert!(walk(w, a, 6.).is_some(), "seed {s} door {i}: in");
                go(w, &still(0.), 1.2);
                assert!(walk(w, b, 6.).is_some(), "seed {s} door {i}: out");
                lives[n] = w.player.lives;
            }
            assert!(lives[0] >= lives[1], "seed {s} door {i}: {lives:?}");
            through += 1;
            alive += living(&w.floor, &w.floor.doors[i]) as i32;
        }
        assert!(!spat(&w) && !saw(&w, Ev::Slack) && rinds(&w).into_iter().chain([heart(&w)]).all(|i| left(&w, i) == 1. && w.floor.things[i].state == 0), "seed {s}: it minds nobody who minds it not");
        (through, alive)
    }).into_iter().fold((0, 0), |(a, b), (n, m)| (a + n, b + m));
    println!("{through} doors walked, {alive} of them alive, in 40 rooms");
    assert!(alive >= 25 && through > alive, "{through} {alive}");
}

#[test]
fn it_warns_and_then_it_spits() {
    gem_asked::map(SEEDS, |seed| {
        let mut w = room(seed);
        let i = a_rind(&w);
        let a = before(&mut w, i);
        hit(&mut w, a);
        go(&mut w, &still(a), 1.6);
        assert!(!spat(&w) && w.floor.things[i].state == 1 && w.player.lives == 9, "seed {seed}: once is a warning: {} {} {}", spat(&w), w.floor.things[i].state, w.player.lives);
        w.events.clear();
        w.step(&Input { attack: true, ..still(a) });
        let mut n = 0;
        while !spat(&w) { w.step(&still(a)); n += 1; assert!(n < 60, "seed {seed}: twice is not"); }
        // Stood in, it hurts, and not before it has had its time.
        let mut kept = w.clone();
        let mut t = 0.;
        while w.player.lives == 9 { w.step(&still(a)); t += 1. / 60.; assert!(t < 3., "seed {seed}: it lands"); }
        assert!(t > 1., "seed {seed}: {t}");
        go(&mut w, &still(a), 0.5);
        assert!(cells(&w, Stuff::Bile) > 0);
        // Stepped out of, it does not; and whoever is there instead has it.
        let (x, y) = (kept.player.x, kept.player.y);
        go(&mut kept, &still(a), 0.35);
        let o = kept.floor.things[i].out();
        walk(&mut kept, (x + o.0 * 2., y + o.1 * 2.), 0.9);
        // Nothing that lives would wait there for it.
        while kept.flesh.aims(kept.time).is_some_and(|a| a.2 < 0.97) { kept.step(&still(a)); }
        kept.lab_beast(MobKind::Rat, x, y);
        go(&mut kept, &still(a), 1.);
        assert_eq!(kept.player.lives, 9, "seed {seed}: it can be dodged");
        assert!(kept.mobs.iter().all(|m| m.mode == Mode::Dead) || kept.mobs.is_empty(), "seed {seed}: it is not choosy");
    });
}

#[test]
fn the_heart_stops_and_all_of_it_does() {
    gem_asked::map(SEEDS, |seed| {
        let mut w = room(seed);
        let h = heart(&w);
        go(&mut w, &still(0.), 2.);
        assert!(saw(&w, Ev::Throb), "seed {seed}: it is heard");
        let i = a_rind(&w);
        let a = before(&mut w, i);
        hit(&mut w, a);
        let was = w.lights.iter().filter(|l| l.kind == LightKind::Heart).count();
        let (x, y) = (w.floor.things[h].x, w.floor.things[h].y);
        // From whichever side there is room.
        let a = (0..16).map(|k| k as f32 * std::f32::consts::FRAC_PI_8).find(|a| { let (px, py) = (x - a.cos() * 1.25, y - a.sin() * 1.25); swings(&w, px, py) && gem_core::nav::clear(&w.floor, px, py, x - a.cos() * 0.8, y - a.sin() * 0.8, false) }).unwrap();
        let mut n = 0;
        while !w.floor.things[h].gone { stand(&mut w, x - a.cos() * 1.25, y - a.sin() * 1.25); w.player.lives = 9; hit_at(&mut w, h); n += 1; assert!(n < 25, "seed {seed}: {}", left(&w, h)); }
        assert!(n >= 4, "seed {seed}: {n} blows");
        go(&mut w, &still(a), 0.1);
        assert!(saw(&w, Ev::Slack), "seed {seed}");
        assert!(w.lights.iter().filter(|l| l.kind == LightKind::Heart).count() < was, "seed {seed}: the light goes");
        w.player.lives = 9;
        go(&mut w, &still(a), 3.);
        w.events.clear();
        let (d, _, _) = door(&w);
        assert!(w.floor.doors[d].open == 1. && rinds(&w).iter().all(|&i| w.floor.things[i].state == 2), "seed {seed}: the door hangs, and the walls");
        // And they look it: grey, all that is left of them.
        for &i in rinds(&w).iter().filter(|i| !w.floor.things[**i].gone) {
            let b = &w.prop(i).expect("it has a body now").body;
            let red = b.skin.iter().filter(|s| s.held).map(|s| s.rgb[0] as f32 - s.rgb[1] as f32).fold(0f32, f32::max);
            assert!(red < 25., "seed {seed}: {red}");
        }
        // Cut now, it stays cut, and nothing comes of it.
        let i = [i].into_iter().chain(rinds(&w)).find(|&i| { let t = &w.floor.things[i]; let o = t.out(); left(&w, i) > 0.2 && w.floor.flags[w.floor.idx(t.x + o.0 * 1.05, t.y + o.1 * 1.05)] & SOLID == 0 }).unwrap_or_else(|| panic!("seed {seed}: none is left"));
        let a = before(&mut w, i);
        let had = left(&w, i);
        hit(&mut w, a); hit(&mut w, a);
        let cut = left(&w, i);
        go(&mut w, &still(a), 20.);
        assert!(cut < had && left(&w, i) <= cut && !spat(&w) && !saw(&w, Ev::Throb) && w.player.lives == 9, "seed {seed}: {had} {cut} {} spat {} beat {} lives {}, at the feet {:?}, ill {}", left(&w, i), spat(&w), saw(&w, Ev::Throb), w.player.lives, w.pools.at(w.player.x, w.player.y), w.player.ill);
        assert!(w.floor.doors[d].open == 1. && w.floor.things.iter().any(|t| t.kind == ThingKind::Charges), "seed {seed}: open {}, {:?}", w.floor.doors[d].open, w.floor.things.iter().filter(|t| t.kind == ThingKind::Rind).map(|t| (t.n, t.gone)).collect::<Vec<_>>());
    });
}

#[test]
fn there_is_an_end_to_what_comes_out_of_it() {
    gem_asked::map(SEEDS, |seed| {
        let mut w = room(seed);
        let i = a_rind(&w);
        // Chips carry a -1 persistence marker, not a debt that can cancel newly created ether.
        let worth = |w: &World| w.grains.iter().map(|g| g.worth.max(0.)).sum::<f32>();
        let (had, mut most, mut grains) = (worth(&w), (0, 0), [0, 0]);
        for n in 0..215 {
            let a = before(&mut w, i);
            w.player.lives = 9;
            hit(&mut w, a);
            most = (most.0.max(full(&w, Stuff::Blood)), most.1.max(full(&w, Stuff::Bile)));
            grains[n / 108] = grains[n / 108].max(w.grains.len());
        }
        println!("seed {seed}: {} of bile to begin with, at most {most:?} full cells of blood and bile, {grains:?} grains, worth {} from {had}", cells(&room(seed), Stuff::Bile), worth(&w));
        assert!(grains[1] <= grains[0] + grains[0] / 4 && grains[1] < 2500, "seed {seed}: {grains:?}");
        assert!(most.0 + most.1 < 100 && worth(&w) <= had + 0.01, "seed {seed}: {most:?}");
    });
}

#[test]
fn the_same_blows_do_the_same() {
    let run = || { let mut w = room(5); let i = a_rind(&w); for _ in 0..8 { let a = before(&mut w, i); hit(&mut w, a); } (w.grains.len(), w.pools.cells.iter().map(|c| (c.at, c.deep.to_bits())).collect::<Vec<_>>(), w.player.lives) };
    assert_eq!(run(), run());
}

/// Nobody has the heart for nothing by standing before it, whatever they have in hand; and it can be reached and killed.
#[test]
fn the_heart_is_not_had_for_nothing() {
    for (what, from) in [(Weapon::Sword, 1.25), (Weapon::Axe, 1.25), (Weapon::Pistol, 5.)] { for seed in SEEDS {
        let mut w = room(seed);
        let h = heart(&w);
        let (x, y) = (w.floor.things[h].x, w.floor.things[h].y);
        let Some(a) = (0..32).map(|k| k as f32 * 0.19635).find(|a| (from > 2. || swings(&w, x - a.cos() * from, y - a.sin() * from)) && (2..=10).all(|j| { let d = from * j as f32 / 10.; d < 0.6 || w.floor.flags[w.floor.idx(x - a.cos() * d, y - a.sin() * d)] & SOLID == 0 })) else { continue };
        stand(&mut w, x - a.cos() * from, y - a.sin() * from);
        w.equip(what);
        go(&mut w, &still(a), 0.8);
        let (mut n, mut t) = (0, 0.);
        while !w.floor.things[h].gone && w.player.lives > 1 && t < 40. {
            w.player.charges = 12;
            let pitch = if from > 2. { -0.12 } else { w.lab_sight(h).1 };
            w.step(&Input { attack: true, pitch, ..still(a) });
            n += (w.events.drain(..).filter(|e| matches!(e.kind, Ev::Flinch)).count() > 0) as i32;
            t += 1. / 60.;
        }
        println!("{what:?} seed {seed}: {n} wounds in {t:.1} s, {} left of it, {} lives of 9", left(&w, h), w.player.lives);
        assert!(w.player.lives < 9, "{what:?} seed {seed}");
    } }
}

/// It goes for who is nearest, not for whoever is at the keys.
#[test]
fn it_does_not_blame_whoever_walks_by() {
    let mut tried = 0;
    for seed in SEEDS {
        let mut w = room(seed);
        let i = a_rind(&w);
        let a = before(&mut w, i);
        hit(&mut w, a);
        // The next wound is made with somebody else nearer to it. A blade stops in whoever stands in its way, and so it is a shot that goes past them.
        w.equip(Weapon::Pistol);
        w.player.charges = 12;
        go(&mut w, &still(a), 0.8);
        let t = &w.floor.things[i];
        let o = t.out();
        // By the wall, and a step aside from the line of the shot.
        let (x, y) = (t.x + o.0 * 0.45 - o.1 * 0.6, t.y + o.1 * 0.45 + o.0 * 0.6);
        let k = w.lab_guard(x, y, true);
        for m in w.mobs.iter_mut().filter(|m| m.id == k) { m.mode = Mode::Stagger; }
        w.step(&Input { attack: true, ..still(a) });
        let mut n = 0;
        while w.flesh.aims(w.time).is_none() && n < 40 { w.step(&still(a)); n += 1; }
        let Some((tx, ty, _)) = w.flesh.aims(w.time) else { continue };
        tried += 1;
        assert!((tx - w.player.x).hypot(ty - w.player.y) > 0.3, "seed {seed}: at {tx} {ty}, and the player at {} {}", w.player.x, w.player.y);
    }
    println!("somebody else was nearer {tried} times");
    assert!(tried >= 3, "{tried}");
}

/// What sleeps near there does not sleep through it.
#[test]
fn it_wakes_who_sleeps_there() {
    let mut woke = 0;
    for seed in SEEDS {
        let mut w = World::lab_room(seed, Made::Gullet);
        go(&mut w, &still(0.), 1.6);
        let i = a_rind(&w);
        let a = before(&mut w, i);
        for _ in 0..3 { w.player.lives = 9; hit(&mut w, a); }
        let asleep = |w: &World| w.mobs.iter().filter(|m| m.kind == MobKind::Bonehand && m.mode == Mode::Sleep).count();
        let was = asleep(&World::lab_room(seed, Made::Gullet));
        w.player.lives = 9;
        go(&mut w, &still(a), 1.6);
        woke += (asleep(&w) < was) as i32;
    }
    println!("woken in {woke} of {}", SEEDS.len());
    assert!(woke >= 4, "{woke}");
}

/// Whatever eats down here eats blood and dead flesh, and so does the door: it lets go for either, and nobody has touched it.
#[test]
fn the_door_is_fed_with_blood_and_with_what_is_dead() {
    let mut n = 0;
    for seed in seeds() {
        let (mut w, i, inside, _) = shut_in(seed);
        let c = w.floor.doors[i].center();
        let at = (c.0 + (inside.0 - c.0) * 0.55, c.1 + (inside.1 - c.1) * 0.55);
        for _ in 0..3 { w.lab_pour(Stuff::Blood, at.0, at.1); }
        // It runs out over more tiles meanwhile, so what counts is how much there is.
        let much = |w: &World| w.pools.cells.iter().filter(|p| p.stuff == Stuff::Blood && { let (x, y) = w.pools.spot(p.at); (x - c.0).hypot(y - c.1) < 5. }).map(|p| p.deep).sum::<f32>();
        let had = much(&w);
        go(&mut w, &still(0.), 1.5);
        assert!(w.floor.doors[i].open == 1. && much(&w) < had - 1., "seed {seed}: blood, {had} then {}, open {}", much(&w), w.floor.doors[i].open);
        // A rat before it, killed there with blows that go along the wall and not at the door.
        let (mut w, i, inside, _) = shut_in(seed);
        let (sx, sy) = if w.floor.doors[i].across { (0., 1.) } else { (1., 0.) };
        let Some(k) = [1f32, -1.].into_iter().find(|k| { let i = w.floor.idx(at.0 + sx * k * 0.95, at.1 + sy * k * 0.95); w.floor.flags[i] & SOLID == 0 && w.floor.tiles[i].open() }) else { continue };
        // Whoever is full takes nothing in, so it lies there.
        w.player.ether = gem_core::tuning::ether::ETHER_MAX - 0.02;
        let id = w.lab_beast(MobKind::Rat, at.0, at.1);
        let a = (-sy * k).atan2(-sx * k);
        for _ in 0..8 {
            if w.mobs.iter().all(|m| m.id != id || m.mode == Mode::Dead) { break; }
            if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) { (m.x, m.y) = at; }
            stand(&mut w, at.0 + sx * k * 0.95, at.1 + sy * k * 0.95);
            w.player.lives = 9;
            hit(&mut w, a);
        }
        assert!(w.building.leaves.iter().all(|l| l.door != i), "seed {seed}: the door was struck");
        stand(&mut w, inside.0, inside.1);
        w.player.lives = 9;
        let holds = w.flesh.holds();
        go(&mut w, &still(0.), 2.);
        assert!(w.floor.doors[i].open == 1. && !w.flesh.holds(), "seed {seed}: a dead rat, {} grains near it, held before {holds}", w.grains.iter().filter(|g| g.worth > 0. && (g.x - c.0).hypot(g.y - c.1) < 3.).count());
        n += 1;
    }
    assert!(n >= 3, "{n}");
}
/// The bank says it, by stuff: whatever is built of flesh burns, and one of damage takes so much of it and no more.
#[test]
fn flesh_burns_and_is_cut_as_flesh_wherever_it_stands() {
    for (k, f) in [(ThingKind::Rind, gem_matter::Figure::Rind), (ThingKind::Gland, gem_matter::Figure::Gland), (ThingKind::Sac, gem_matter::Figure::Sac)] {
        let p = gem_matter::plan(f);
        println!("{k:?}: {:?}, {} grains, {} of them flesh", gem_core::groan::mostly(f), p.slots.len(), p.slots.iter().filter(|s| s.stuff == Stuff::Flesh).count());
        assert!(p.slots.iter().filter(|s| s.stuff == Stuff::Flesh).count() * 2 > p.slots.len() && gem_core::groan::mostly(f) == Stuff::Flesh && gem_core::ether::flammable(k), "{k:?}");
    }
    assert!(!gem_core::ether::flammable(ThingKind::Bulge) && !gem_core::ether::flammable(ThingKind::Chest));
}

#[test]
fn either_seat_can_lean_on_the_door_while_the_other_stays_by_the_heart() {
    let seed = seeds()[0];
    let mut w = room(seed);
    let (i, inside, outside) = door(&w);
    let h = &w.floor.things[heart(&w)];
    let c = w.floor.doors[i].center();
    let r = &w.floor.rooms[h.room];
    let mid = (r.x as f32 + r.w as f32 * 0.5, r.y as f32 + r.h as f32 * 0.5);
    let away = (0..w.floor.tiles.len()).filter(|&j| w.floor.room_at[j] == h.room as i16 && w.floor.tiles[j] == Tile::Floor && w.floor.flags[j] & SOLID == 0)
        .map(|j| ((j as i32 % w.floor.w) as f32 + 0.5, (j as i32 / w.floor.w) as f32 + 0.5))
        .min_by(|a, b| (a.0 - mid.0).hypot(a.1 - mid.1).total_cmp(&(b.0 - mid.0).hypot(b.1 - mid.1))).unwrap();
    assert_eq!(w.joins(Delver::ALL[0]), Some(1));
    for escaping in 0..2 {
        let mut v = w.clone();
        v.sit(1 - escaping);
        stand(&mut v, away.0, away.1);
        assert!((away.0 - c.0).hypot(away.1 - c.1) > LEANS_FROM);
        v.sit(escaping);
        stand(&mut v, outside.0, outside.1);
        v.sit(0);
        v.flesh = Default::default();
        for _ in 0..60 { v.step_party(&[Input::default(); 2]); }
        for to in [c, inside] {
            for _ in 0..120 {
                let p = v.seat(escaping);
                let d = (to.0 - p.x, to.1 - p.y);
                let far = d.0.hypot(d.1);
                if far < 0.2 { break; }
                let mut input = [Input::default(); 2];
                input[escaping] = Input { mx: d.0 / far, my: d.1 / far, ..still(d.1.atan2(d.0)) };
                v.step_party(&input);
            }
            let p = v.seat(escaping);
            assert!((to.0 - p.x).hypot(to.1 - p.y) < 0.2);
            for _ in 0..90 { v.step_party(&[Input::default(); 2]); }
            if to == c { assert!(!v.flesh.holds() && v.floor.doors[i].open == 1., "closed on seat {escaping}"); }
        }
        assert!(v.flesh.holds(), "missed seat {escaping} coming in");
        let mut reached = false;
        for _ in 0..300 {
            let p = v.seat(escaping);
            let d = (outside.0 - p.x, outside.1 - p.y);
            let far = d.0.hypot(d.1);
            if far < 0.3 { reached = true; break; }
            let mut input = [Input::default(); 2];
            input[escaping] = Input { mx: d.0 / far, my: d.1 / far, ..still(d.1.atan2(d.0)) };
            v.step_party(&input);
            v.audit().unwrap();
        }
        assert!(reached && !v.flesh.holds(), "seat {escaping} was kept in");
    }
}

#[test]
fn the_door_remembers_a_lean_when_loaded() {
    let (mut w, i, _, out) = shut_in(seeds()[0]);
    let c = w.floor.doors[i].center();
    assert!(!w.grate_for(i));
    for _ in 0..36 {
        let d = (c.0 - w.player.x, c.1 - w.player.y);
        let far = d.0.hypot(d.1);
        w.step(&Input { mx: d.0 / far, my: d.1 / far, ..still(d.1.atan2(d.0)) });
    }
    assert!(w.flesh.holds());
    let mut again = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert!(again.flesh.holds());
    let reached = walk(&mut w, out, 4.).unwrap();
    assert_eq!(walk(&mut again, out, 4.), Some(reached));
}
