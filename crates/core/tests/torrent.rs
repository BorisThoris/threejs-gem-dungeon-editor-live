//! What running water does to whatever is in it.
use gem_core::map::*;
use gem_core::{Input, Mode, World};
use gem_matter::Stuff;

fn wait(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); } }
/// Somewhere in the brook below the pool, well before its end, and the way it runs there.
fn brook(w: &World) -> (f32, f32) {
    let f = &w.floor;
    let r = w.streams.reaches.iter().filter(|r| !r.pool && !r.top).nth(2).expect("a brook");
    ((r.at as i32 % f.w) as f32 + 0.5, (r.at as i32 / f.w) as f32 + 0.5)
}

#[test]
fn what_is_light_goes_along_and_what_is_heavy_stays() {
    // Nobody walks: only the water moves them.
    let went = |kind: MobKind| {
        let mut w = World::lab_falls(1);
        let (x, y) = brook(&w);
        assert!(w.current(x, y).0.hypot(w.current(x, y).1) > 0.5);
        let id = w.lab_beast(kind, x, y);
        for _ in 0..60 { for m in &mut w.mobs { m.mode = Mode::Dead; } w.step(&Input::default()); }
        w.mobs.iter().find(|m| m.id == id).map(|m| (m.x - x).hypot(m.y - y)).expect("still there")
    };
    let (rat, golem) = (went(MobKind::Rat), went(MobKind::Golem));
    assert!(rat > 0.4 && golem < rat * 0.5, "{rat} and {golem}");
}

#[test]
fn loose_grains_drift_down_and_lie_still_on_the_bank() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    w.lab_pour(Stuff::Ash, x, y);
    w.lab_pour(Stuff::Ash, 8.5, 18.5);
    wait(&mut w, 1.);
    let from = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Ash && (g.x - 8.5).hypot(g.y - 18.5) < 1.5).count();
    let lay = from(&w);
    wait(&mut w, 2.);
    assert_eq!(from(&w), lay);
    assert!(w.grains.iter().filter(|g| g.stuff == Stuff::Ash && (g.x - x).hypot(g.y - y) > 1.).count() >= 6);
    w.audit().unwrap();
}

#[test]
fn fire_goes_out_in_it_and_will_not_take() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    w.lab_light(x, y);
    assert!(w.fires.is_empty(), "nothing burns on water");
}

#[test]
fn oil_on_it_burns_and_the_fire_goes_downstream() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    w.lab_pour(Stuff::Oil, x, y);
    assert!(w.pools.cells.is_empty() && w.streams.adrift.len() == 1);
    w.lab_light(x, y);
    assert_eq!(w.fires.len(), 1);
    let mut far = 0f32;
    for _ in 0..300 { w.step(&Input::default()); for f in &w.fires { far = far.max((f.x as f32 + 0.5 - x).hypot(f.y as f32 + 0.5 - y)); } }
    assert!(far >= 2., "it came {far} tiles");
    assert!(!w.fires.iter().any(|f| (f.x, f.y) == (x as i32, y as i32)), "and is gone where it began");
}

#[test]
fn blood_is_washed_away_and_oil_goes_further() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    w.lab_pour(Stuff::Blood, x, y);
    w.lab_pour(Stuff::Oil, x, y);
    wait(&mut w, 3.);
    let left = |w: &World, s: Stuff| w.streams.adrift.iter().filter(|a| a.stuff == s).map(|a| a.much).sum::<f32>();
    assert!(left(&w, Stuff::Blood) < left(&w, Stuff::Oil) * 0.8);
    wait(&mut w, 40.);
    assert!(w.streams.adrift.is_empty() && w.pools.cells.is_empty());
}

#[test]
fn slag_makes_a_dam_of_itself() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    let before = w.streams.reaches.clone();
    for _ in 0..4 { w.lab_pour(Stuff::Slag, x, y); }
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Clinker));
    wait(&mut w, 1.);
    assert_ne!(w.streams.reaches, before);
    w.audit().unwrap();
}

#[test]
fn a_cold_light_over_it_lays_a_lid_on_it_and_it_runs_on_below() {
    let mut w = World::lab_falls(1);
    let (x, y) = brook(&w);
    let before = w.streams.reaches.clone();
    w.lab_wisp(x, y);
    for _ in 0..300 { for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = (x, y); } w.step(&Input::default()); }
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Ice) && !w.wades(x, y), "it bears a foot");
    assert_eq!(w.streams.reaches, before);
    w.audit().unwrap();
}

#[test]
fn a_shot_of_ether_into_it_reaches_who_stands_in_it() {
    let hit = |lid: bool| {
        let mut w = World::lab_falls(1);
        let (x, y) = brook(&w);
        if lid { for k in 0..16 { w.lab_pour(Stuff::Ice, x - 0.375 + (k % 4) as f32 * 0.25, y - 0.375 + (k / 4) as f32 * 0.25); } }
        let id = w.lab_guard(x, y, false);
        // From the bank, wherever there is one with a clear view.
        let (px, py) = (0..32).map(|k| { let a = k as f32 * std::f32::consts::TAU / 32.; (x + a.cos() * 3., y + a.sin() * 3.) })
            .find(|p| w.floor.tile(p.0, p.1).open() && w.stream_deep(p.0, p.1) == 0. && (w.floor.ground_at(p.0, p.1) - w.floor.ground_at(x, y)).abs() < 0.5 && gem_core::nav::clear(&w.floor, p.0, p.1, x, y, true)).expect("a bank");
        let aim = Some((y - py).atan2(x - px));
        (w.player.x, w.player.y, w.player.face, w.player.charges, w.player.ether) = (px, py, aim.unwrap(), 0, 90.);
        w.equip(gem_core::Weapon::Pistol);
        w.player.ready_at = 0.;
        w.events.clear();
        for k in 0..20 {
            for m in w.mobs.iter_mut().filter(|m| m.id == id) { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = (x, y); }
            w.step(&Input { attack: k == 0, aim, ..Default::default() });
        }
        w.events.iter().any(|e| e.kind == gem_core::Ev::Arc)
    };
    assert!(hit(false) && !hit(true), "through water, and not through ice");
}

/// The main curtain has a hollow behind it. The side strand drops against solid rock.
fn curtain(w: &World) -> gem_core::stream::Fall {
    *w.streams.falls.iter().filter(|l| gem_core::country::behind(l.x as i32, l.y as i32 - 1))
        .max_by(|a, b| a.weighs().total_cmp(&b.weighs())).expect("the river falls over the hollow")
}
/// Follow the generated lake's northwestern shore west to dry, walkable ground.
fn bank(w: &World) -> usize {
    let f = &w.floor;
    let (_, y) = gem_core::country::stream(f.seed)[5];
    (1..=gem_core::country::SHELF.0).rev().find_map(|i| {
        let at = (i as f32 + 0.5, y.floor() + 0.5);
        let k = f.idx(at.0, at.1);
        (f.tiles[k].open() && !w.lab_shut(k) && !w.watery(at.0, at.1)).then_some(k)
    }).expect("dry bank west of the river mouth")
}
/// Under the great fall nobody stands: it beats them down under the water, throws them out in front, and from every place in its pool one walks out.
#[test]
fn under_a_river_that_falls_one_goes_under_and_comes_out() {
    let mut w = World::lab_land(5);
    w.mobs.clear();
    let l = curtain(&w);
    let (x, y) = l.lands();
    let put = |w: &mut World, x: f32, y: f32| { let z = w.floor.ground_at(x, y); let p = &mut w.player; (p.x, p.y, p.px, p.py, p.z, p.pz, p.stood) = (x, y, x, y, z, z, (x, y)); };
    put(&mut w, x, y);
    assert!(w.under_water(x, y, w.player.z + gem_core::tuning::EYE_H) > 0.2, "its hole is not deep enough at {x},{y}, fall {l:?}, ground {}, water {}", w.player.z, w.stream_deep(x, y));
    wait(&mut w, 3.);
    assert!(w.player.y > y + 1.5, "still at {},{}, it lands at {x},{y}", w.player.x, w.player.y);
    // From the bank over ground that can be walked both ways one gets to all of it, and so from all of it to the bank.
    let (f, r) = (&w.floor, w.floor.w as usize);
    let (mut seen, mut to) = (vec![false; f.tiles.len()], vec![bank(&w)]);
    while let Some(i) = to.pop() {
        if std::mem::replace(&mut seen[i], true) { continue; }
        for j in [i + 1, i - 1, i + r, i - r] { if f.tiles[j].open() && f.flags[j] & SOLID == 0 && (f.ground[j] - f.ground[i]).abs() <= gem_core::land::SLOPE + 0.002 { to.push(j); } }
    }
    for q in w.streams.reaches.iter().filter(|q| !q.top) { assert!(seen[q.at as usize], "no way out of the water from {},{}", q.at as usize % r, q.at as usize / r); }
}
/// On every land it is one great sheet with a strand beside it, where rock stands out of the water at the edge.
#[test]
fn rocks_part_the_great_fall() {
    for seed in [1, 5, 7, 23] {
        let w = World::lab_land(seed);
        let mut at: Vec<i32> = w.streams.falls.iter().filter(|l| l.drop() > 10.).map(|l| l.x as i32).collect();
        at.sort_unstable();
        let mut parts: Vec<usize> = vec![];
        for (k, x) in at.iter().enumerate() { if k > 0 && at[k - 1] + 1 == *x { *parts.last_mut().unwrap() += 1; } else { parts.push(1); } }
        assert!(parts.len() == 2 && parts[1] >= 6 && at.len() >= 8, "seed {seed}: {at:?}");
    }
}
/// In a hard frost it freezes from its banks, stays open in the middle, and thaws again.
#[test]
fn a_river_freezes_from_its_edges() {
    use gem_core::sky::Weather;
    let mut w = World::lab_land(5);
    w.mobs.clear();
    let cold = Weather { hour: 13., warm: -15., ..Default::default() };
    let ice = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Ice).map(|c| w.pools.spot(c.at)).filter(|p| w.stream_deep(p.0, p.1) > 0.).collect::<Vec<_>>();
    w.sky.fix(Some(cold));
    wait(&mut w, 240.);
    let has = ice(&w);
    assert!(has.len() > 60, "{} cells of ice", has.len());
    let near = |x: f32, y: f32| [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|(a, b)| w.stream_deep(x + a, y + b) == 0.);
    assert!(has.iter().all(|p| near(p.0, p.1)), "it grew far out");
    assert!(w.streams.arrives(&w.floor) > 0.1, "it still runs");
    w.sky.fix(Some(Weather { warm: 25., ..cold }));
    wait(&mut w, 200.);
    let left = ice(&w).len();
    assert!(left * 2 < has.len(), "{left} of {} after a thaw", has.len());
}
/// Wherever one can stand in it one can also walk against it, so nobody is kept from the other side.
#[test]
fn nobody_is_carried_off_against_their_will() {
    for mut w in [World::lab_falls(1), World::lab_land(5)] {
        w.mobs.clear();
        let mut fastest = 0f32;
        for r in w.streams.reaches.clone().iter().filter(|r| !r.top && r.speed > 0.) {
            let (x, y) = ((r.at as i32 % w.floor.w) as f32 + 0.5, (r.at as i32 / w.floor.w) as f32 + 0.5);
            if !w.wades(x, y) { continue; }
            // But for right where a river comes down on their head: from there it throws them out.
            if w.streams.falls.iter().any(|l| l.weighs() > gem_core::tuning::stream::BEATS && { let (a, b) = l.lands(); (a - x).abs() < 1.1 && (b - y).abs() < 1.6 }) { continue; }
            // At rest: what speed they had from the last place would carry them here.
            w.lab_stand(x, y);
            for _ in 0..20 { w.step(&Input { mx: -r.dir.0, my: -r.dir.1, ..Default::default() }); }
            let gone = (w.player.x - x) * r.dir.0 + (w.player.y - y) * r.dir.1;
            assert!(gone < 0.05, "{gone} down at {x},{y}, where it runs {}", r.speed);
            fastest = fastest.max(r.speed);
        }
        assert!(fastest > 1.2, "{fastest}");
    }
}
/// All that comes down the great fall is there already: the lake does not rise by it, no bank goes under, the mist of it scalds
/// nobody, and a save has all of it again.
#[test]
fn a_river_runs_for_ever_and_nothing_fills_up() {
    let mut w = World::lab_land(5);
    w.mobs.clear();
    let l = curtain(&w);
    // Where the spray is thickest and one can stand: behind it.
    let (x, y) = (l.x - l.dir.0 * 0.4, l.y - l.dir.1 * 0.4 - 0.4);
    let z = w.floor.ground_at(x, y);
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.z, p.pz, p.stood) = (x, y, x, y, z, z, (x, y));
    let look = |w: &World| (w.streams.reaches.iter().map(|r| (r.at, r.z)).collect::<Vec<_>>(), (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i] == Tile::Water).map(|i| w.floor.ground[i]).sum::<f32>());
    wait(&mut w, 5.);
    let (was, lives) = (look(&w), w.player.lives);
    let mut most = 0;
    for _ in 0..12 { wait(&mut w, 10.); most = most.max(w.pools.cells.len()); }
    assert!(look(&w) == was, "the water stands otherwise than it did");
    assert!(w.pools.cells.len() < 400 && most < 400, "{most} puddles from it");
    assert_eq!(w.player.lives, lives, "it hurts to stand behind it");
    // A lab has no beginning to go back to, so it is taken up without one.
    assert!(w.save_exact().is_empty());
    let again = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("a save of it can be read: {} at {},{}", w.save_why_not(), w.player.x, w.player.y));
    assert_eq!(again.streams.falls, w.streams.falls);
    assert!(look(&again) == was, "a save has it otherwise");
}
/// From anywhere in its pool, under it and behind it, whoever walks for the bank gets there, against all it does to them, and unhurt.
#[test]
fn whoever_wants_out_of_the_pool_walks_out() {
    let base = World::lab_land(5);
    let (f, r) = (&base.floor, base.floor.w as usize);
    let mid = |i: usize| ((i % r) as f32 + 0.5, (i / r) as f32 + 0.5);
    // How far every tile is from dry ground on the way to the lake's shore, over what feet can climb.
    let (mut far, mut to) = (vec![u32::MAX; f.tiles.len()], std::collections::VecDeque::from([(bank(&base), 0)]));
    while let Some((i, d)) = to.pop_front() {
        if far[i] != u32::MAX { continue; }
        far[i] = d;
        for j in [i + 1, i - 1, i + r, i - r] { if f.tiles[j].open() && f.flags[j] & SOLID == 0 && (f.ground[j] - f.ground[i]).abs() <= gem_core::land::SLOPE + 0.002 { to.push_back((j, d + 1)); } }
    }
    let wet = base.streams.reaches.iter().filter(|q| q.pool && !q.top).map(|q| q.at as usize);
    let behind = (13..=14).flat_map(|y| (73..=80).map(move |x| y * r + x));
    let (mut slowest, mut bad) = (0f32, vec![]);
    for i in wet.chain(behind).filter(|i| f.tiles[*i].open()) {
        let mut w = base.clone();
        w.mobs.clear();
        let ((x, y), z) = (mid(i), f.ground[i]);
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py, p.z, p.pz, p.stood) = (x, y, x, y, z, z, (x, y));
        let lives = w.player.lives;
        let out = |w: &World| { let k = w.floor.idx(w.player.x, w.player.y); w.stream_deep(w.player.x, w.player.y) == 0. && w.player.y > 17. && far[k] < u32::MAX };
        let mut t = 0;
        while !out(&w) && t < 60 * 40 {
            let k = w.floor.idx(w.player.x, w.player.y);
            let next = [k + 1, k - 1, k + r, k - r].into_iter().min_by_key(|j| far[*j]).expect("four");
            let (a, b) = mid(next);
            let (dx, dy) = (a - w.player.x, b - w.player.y);
            let n = dx.hypot(dy).max(1e-3);
            w.step(&Input { mx: dx / n, my: dy / n, ..Default::default() });
            w.events.clear();
            t += 1;
        }
        slowest = slowest.max(t as f32 / 60.);
        if !out(&w) || w.player.lives != lives { bad.push(format!("{x},{y} to {:.1},{:.1}, lives {} of {lives}", w.player.x, w.player.y, w.player.lives)); }
    }
    println!("the slowest took {slowest} s");
    assert!(bad.is_empty(), "{} do not get out: {bad:#?}", bad.len());
}

/// Behind the great fall there is a dry channel. When it is let run it goes to the pool, and all else is as before; a stone in it stops
/// that and what is poured in fouls it, each only for as long as it is there.
#[test]
fn a_spring_behind_the_fall_runs_when_it_is_let_and_can_be_blocked_and_fouled() {
    use gem_core::country::RUN;
    for seed in [1, 5, 7] {
        let mut w = World::lab_land(seed);
        w.mobs.clear();
        let (x, y) = (RUN.0 as f32 + 0.5, RUN.1 as f32 + 0.5);
        let bed = [0., 1., 2.].map(|k| (x, y + k));
        // The slabs of the ford are laid after the river has found its way: it goes round them first.
        wait(&mut w, 1.);
        let river = w.streams.reaches.clone();
        assert!(bed.iter().all(|p| w.stream_deep(p.0, p.1) == 0.) && w.spring_runs(1).is_none(), "seed {seed}: it is dry");
        w.hollow_runs(true);
        assert!(bed.iter().all(|p| w.stream_deep(p.0, p.1) > 0.1), "seed {seed}: {:?}", bed.map(|p| w.stream_deep(p.0, p.1)));
        assert_eq!(w.streams.reaches[..river.len()], river[..], "seed {seed}: the river is another");
        let own = &w.streams.reaches[river.len()..];
        assert!(own.len() <= 5 && own.iter().any(|r| r.to.is_some_and(|t| (t as usize) < river.len() && river[t as usize].pool)), "seed {seed}: {own:?}");
        let clear = Some(gem_core::stream::Run { blocked: false, foul: None });
        assert_eq!(w.spring_runs(1), clear, "seed {seed}");
        let k = w.floor.things.len();
        w.floor.add_thing(ThingKind::Statue, bed[1].0, bed[1].1, 0);
        wait(&mut w, 1.);
        assert!(w.spring_runs(1).unwrap().blocked && w.stream_deep(bed[2].0, bed[2].1) == 0., "seed {seed}: the stone lies in it");
        w.floor.things[k].gone = true;
        wait(&mut w, 1.);
        assert_eq!(w.spring_runs(1), clear, "seed {seed}: the stone is gone");
        w.lab_pour(Stuff::Bile, x, y);
        wait(&mut w, 0.2);
        assert_eq!(w.spring_runs(1).unwrap().foul.map(|f| f.0), Some(Stuff::Bile), "seed {seed}");
        wait(&mut w, 30.);
        assert_eq!(w.spring_runs(1), clear, "seed {seed}: it washes itself clean");
        w.hollow_runs(false);
        assert_eq!(w.streams.reaches, river, "seed {seed}: dry again");
        w.audit().unwrap();
    }
}
