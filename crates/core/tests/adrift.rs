//! The room whose stone says which way is down: what falls, flies and walks there, what comes back, and what ends with the stone.

use gem_core::adrift::{Weight, weight_at};
use gem_core::ether::Mind;
use gem_core::made::Made;
use gem_core::map::*;
use gem_core::tuning::DT;
use gem_core::*;
use gem_matter::{Figure, Stuff};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const SEEDS: [u32; 8] = [5, 60, 200, 415, 777, 1234, 3021, 9001];
/// The room with nobody else in it, and no torch for a blade to knock down: out of ash nothing comes back.
fn room(seed: u32) -> World {
    static FOUND: std::sync::Mutex<std::collections::BTreeMap<u32, u32>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let start = FOUND.lock().unwrap().get(&seed).copied().unwrap_or(seed);
    let mut w = World::lab_room(start, Made::Adrift);
    FOUND.lock().unwrap().insert(seed, w.floor.seed);
    w.mobs.clear(); for t in &mut w.floor.things { if t.kind == ThingKind::Torch { t.gone = true; } } w }
fn stone(w: &World) -> usize { w.floor.things.iter().position(|t| t.kind == ThingKind::Lode).unwrap() }
fn place(w: &World, i: usize) -> (f32, f32) { (w.floor.things[i].x, w.floor.things[i].y) }
fn stand(w: &mut World, x: f32, y: f32) { let z = w.floor.ground_at(x, y); let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); (p.z, p.pz, p.vz, p.stood) = (z, z, 0., (x, y)); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
/// Until nothing is on its way down any more, and whoever it hit is over it.
fn lands(w: &mut World) { for _ in 0..20 { if w.lost.iter().all(|l| l.rests) { break; } wait(w, 0.5); } wait(w, 1.5); }
/// Floor to stand on that has no teeth.
fn open(w: &World, x: f32, y: f32) -> bool { let i = w.floor.idx(x, y); w.floor.tiles[i].open() && w.floor.flags[i] & SOLID == 0 && w.floor.door_at[i] < 0 && !w.floor.things.iter().any(|t| !t.gone && is_trap(t.kind) && w.floor.idx(t.x, t.y) == i) }
fn way(w: &World) -> (f32, f32) { let f = w.floor.things[stone(w)].face; (f.cos(), f.sin()) }
fn along(d: (f32, f32), v: (f32, f32)) -> f32 { d.0 * v.0 + d.1 * v.1 }
fn act(w: &mut World, weapon: Weapon, kick: bool, at: (f32, f32)) { act_at(w, weapon, kick, at, 0.); }
fn act_at(w: &mut World, weapon: Weapon, kick: bool, at: (f32, f32), pitch: f32) {
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    w.equip(weapon);
    (w.player.ready_at, w.player.kick_at, w.player.charges, w.player.lives) = (0., 0., 12, 9);
    let aim = Some((at.1 - w.player.y).atan2(at.0 - w.player.x));
    w.step(&Input { attack: !kick, kick, aim, pitch, ..Default::default() });
    for _ in 0..40 { w.step(&Input { aim, pitch, ..Default::default() }); }
    w.audit().unwrap();
}
/// Next to a thing, on the side from which a push goes that way, or the nearest side to it there is room on and no corner in between.
fn behind(w: &World, i: usize, a: f32) -> (f32, f32) { side(w, i, a).unwrap() }
fn side(w: &World, i: usize, a: f32) -> Option<(f32, f32)> {
    let (x, y) = place(w, i);
    let all: Vec<(f32, f32)> = (0..16).map(|k| a + PI + (if k % 2 == 0 { 1. } else { -1. }) * (k as f32 / 2.).ceil() * TAU / 16.).map(|b| (x + b.cos() * 1.15, y + b.sin() * 1.15)).filter(|p| open(w, p.0, p.1)).collect();
    // As wide as a blow is, and not only along the middle of it.
    let free = |p: &&(f32, f32)| [-0.25, 0., 0.25].iter().all(|o| { let (u, v) = ((y - p.1) / 1.15 * o, (p.0 - x) / 1.15 * o); nav::clear(&w.floor, p.0 + u, p.1 + v, x + u, y + v, false) });
    all.iter().find(free).or(all.first()).copied()
}
fn push(w: &mut World, a: f32) { let i = stone(w); let (p, to) = (behind(w, i, a), place(w, i)); stand(w, p.0, p.1); act(w, Weapon::Sword, true, to); wait(w, 1.); }
/// Out of the way of everything but in the room: against a wall far from there.
fn aside(w: &mut World, from: (f32, f32)) {
    let r = w.floor.room_of(from.0, from.1);
    let to = (0..w.floor.tiles.len()).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).filter(|p| w.floor.room_of(p.0, p.1) == r && open(w, p.0, p.1)).max_by(|a, b| (a.0 - from.0).hypot(a.1 - from.1).total_cmp(&(b.0 - from.0).hypot(b.1 - from.1))).unwrap();
    stand(w, to.0, to.1);
}
/// Looks at the middle of what is left of what is low. A level blow goes over a table, and over the foot of a crate.
fn chops(w: &mut World, i: usize) {
    let low = matches!(w.floor.things[i].kind, ThingKind::Crate | ThingKind::Barrel | ThingKind::Table);
    if !low { return act(w, Weapon::Axe, false, place(w, i)); }
    let (aim, pitch) = w.lab_sight(i);
    let to = (w.player.x + aim.cos(), w.player.y + aim.sin());
    act_at(w, Weapon::Axe, false, to, pitch);
}
/// Strikes it until it is gone. Says how many blows that took. Where the axe catches on what stands beside there, or goes through a hole
/// and bites on nothing, it is struck from another side.
fn fell(w: &mut World, i: usize) -> usize { let (mut n, mut a) = (0, 0.); for _ in 0..60 {
    let p = behind(w, i, a); stand(w, p.0, p.1); w.notice.clear(); let left = |w: &World| w.prop(i).map(|p| p.body.left); let had = left(w); chops(w, i);
    if w.floor.things[i].gone { return n + 1; }
    if w.notice == "There is no room for that swing." { a += TAU * 3. / 16.; } else { n += 1; if left(w) == had { a += TAU * 3. / 16.; } }
} let t = &w.floor.things[i]; panic!("{:?} stands for ever: n {} state {}, prop {:?}; you {} {} act {:?} phase {:?} lives {} weapon {:?}, seed {} depth {} time {}, it is at {} {}, about: {:?}, said {:?}", t.kind, t.n, t.state, w.prop(i).map(|p| (p.body.left, p.body.skin.len())), w.player.x, w.player.y, w.player.act, w.phase, w.player.lives, w.player.weapon, w.floor.seed, w.depth, w.time, t.x, t.y, w.floor.things.iter().filter(|o| (o.x - t.x).hypot(o.y - t.y) < 2.).map(|o| (o.kind, o.x, o.y, o.gone)).collect::<Vec<_>>(), w.events.iter().rev().take(30).map(|e| e.kind).collect::<Vec<_>>()) }
/// A run of clear floor with a stop within four seconds of sliding, even in a very wide room.
fn drops(w: &mut World, s: f32) -> ((f32, f32), (f32, f32)) {
    let (at, d) = (place(w, stone(w)), way(w));
    let lane = |k: f32, o: f32| (at.0 + d.0 * k - d.1 * o, at.1 + d.1 * k + d.0 * o);
    let from = [0., 1., -1., 2., -2.].into_iter().find_map(|o| {
        (-8..=8).map(|n| n as f32 * 0.5).find_map(|k| {
            let clear = [-0.2, 0.2].iter().all(|q| [-0.2, 0.8].iter().all(|a| { let p = lane(k + a, o + q); open(w, p.0, p.1) }));
            let stops = (2..=14).any(|n| {
                let p = lane(k + n as f32 * 0.5, o);
                weight_at(w, p.0, p.1) == Weight::PLAIN || w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID != 0
            });
            (clear && stops).then(|| lane(k, o))
        })
    }).unwrap();
    w.grains.retain(|g| g.mind != Mind::Fly);
    w.lab_pour(Stuff::Gold, from.0, from.1);
    wait(w, s);
    let g: Vec<_> = w.grains.iter().filter(|g| g.stuff == Stuff::Gold).map(|g| (g.x, g.y)).collect();
    assert!(g.len() > 6, "{} left", g.len());
    (from, g.iter().fold((0., 0.), |a, p| (a.0 + p.0 / g.len() as f32, a.1 + p.1 / g.len() as f32)))
}

#[test]
fn weight_is_other_in_its_room_and_nowhere_else() {
    for seed in SEEDS {
        let mut w = room(seed);
        let (at, d) = (place(&w, stone(&w)), way(&w));
        let r = w.floor.room_of(at.0, at.1);
        let mut n = 0;
        for i in 0..w.floor.tiles.len() {
            let (x, y) = ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5);
            let v = weight_at(&w, x, y);
            if v == Weight::PLAIN { continue; }
            n += 1;
            assert!(w.floor.room_of(x, y) == r && w.floor.door_at[i] < 0 && w.floor.tiles[i].open(), "seed {seed}: at {x} {y}");
            assert!(along(d, (v.x, v.y)) > 5. && v.down < 1. && v.down > 0.);
        }
        assert!(n > 20, "seed {seed}: {n} tiles");
        let i = stone(&w);
        let n = fell(&mut w, i);
        // It is stone, and comes apart like stone: not at once.
        assert!((2..8).contains(&n), "{n} blows with an axe");
        assert!((0..w.floor.tiles.len()).all(|i| weight_at(&w, (i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5) == Weight::PLAIN), "seed {seed}: it outlives the stone");
    }
    // A floor with none.
    let w = World::lab(5);
    assert!((0..w.floor.tiles.len()).all(|i| weight_at(&w, (i as i32 % w.floor.w) as f32, (i as i32 / w.floor.w) as f32) == Weight::PLAIN));
}

/// With the pull until something is in the way; the other way once the stone is turned; and straight down when it is gone.
#[test]
fn grains_fall_the_way_the_stone_says() {
    gem_asked::map(SEEDS, |seed| {
        let mut w = room(seed);
        let at = place(&w, stone(&w));
        aside(&mut w, at);
        let d = way(&w);
        let (from, to) = drops(&mut w, 4.);
        assert!(along(d, (to.0 - from.0, to.1 - from.1)) > 0.6, "seed {seed}: {from:?} {to:?} {d:?}");
        // At rest, all of them, against something.
        let still: Vec<_> = w.grains.iter().filter(|g| g.stuff == Stuff::Gold).map(|g| g.mind).collect();
        assert!(still.iter().all(|m| *m != Mind::Fly), "seed {seed}: {still:?}");
        let a = d.1.atan2(d.0) + PI;
        push(&mut w, a);
        aside(&mut w, at);
        let e = way(&w);
        assert!(along(d, e) < 0.8, "seed {seed}: it did not turn");
        w.grains.retain(|g| g.stuff != Stuff::Gold || g.mind == Mind::Lie);
        let Some(b) = [1.5f32, 2., 1.2, -1.5].into_iter().flat_map(|k| [0., 0.9, -0.9].map(|o| (at.0 - e.0 * k - e.1 * o, at.1 - e.1 * k + e.0 * o))).find(|p| [-0.2, 0.2].iter().all(|q| open(&w, p.0 + q, p.1 + q) && open(&w, p.0 + e.0, p.1 + e.1))) else { return };
        w.lab_pour(Stuff::Bone, b.0, b.1);
        wait(&mut w, 4.);
        let far: Vec<f32> = w.grains.iter().filter(|g| g.stuff == Stuff::Bone).map(|g| along(e, (g.x - b.0, g.y - b.1))).collect();
        assert!(far.iter().sum::<f32>() / far.len() as f32 > 0.3, "seed {seed}: {far:?}");
        let i = stone(&w);
        fell(&mut w, i);
        wait(&mut w, 2.);
        assert!(w.grains.iter().any(|g| g.stuff == Stuff::Stone) || w.lost.iter().any(|l| l.shard.is_some() && l.figure == Figure::Lode), "seed {seed}: nothing is left of it");
        w.grains.iter().filter(|g| g.mind == Mind::Fly).for_each(|g| assert!(g.vx.hypot(g.vy) < 4.));
    });
}

/// What lies there when the stone is turned gets up and goes to the other side.
#[test]
fn turning_the_stone_moves_what_lies() {
    let mut moved = 0;
    for seed in SEEDS {
        let mut w = room(seed);
        // Dust falls where somebody is near enough to see it.
        let p = behind(&w, stone(&w), 0.);
        stand(&mut w, p.0, p.1);
        wait(&mut w, 5.);
        // Further off than it pulls, dust lies as it does anywhere.
        let lie = |w: &World| -> Vec<(f32, f32)> { w.grains.iter().filter(|g| g.mind == Mind::Lie && weight_at(w, g.x, g.y) != Weight::PLAIN).map(|g| (g.x, g.y)).collect() };
        let (was, d) = (lie(&w), way(&w));
        push(&mut w, d.1.atan2(d.0) + PI);
        let e = way(&w);
        wait(&mut w, 5.);
        let now = lie(&w);
        assert!(!was.is_empty() && !was.iter().any(|p| now.contains(p)), "seed {seed}: some of the {} that lay there lie there yet", was.len());
        let mean = |all: &[(f32, f32)]| all.iter().map(|p| along(e, *p)).sum::<f32>() / all.len() as f32;
        println!("seed {seed}: {} lay there and {} do, {:.2} further on", was.len(), now.len(), mean(&now) - mean(&was));
        moved += (mean(&now) - mean(&was) > 1.) as usize;
    }
    // Where hardly any lies within the pull, what comes out of the air meanwhile says more than what got up.
    assert!(moved + 2 >= SEEDS.len(), "{moved}");
}

/// A sword knocked out of a hand slides to the wall, and lies still when the stone is gone.
#[test]
fn what_is_dropped_slides() {
    let mut n = 0;
    for seed in SEEDS {
        for broken in [false, true] {
            let mut w = room(seed);
            let (i, at, d) = (stone(&w), place(&w, stone(&w)), way(&w));
            if broken { fell(&mut w, i); wait(&mut w, 1.); }
            let from = (at.0 - d.0 * 1.4 - d.1 * 1.1, at.1 - d.1 * 1.4 + d.0 * 1.1);
            if !open(&w, from.0, from.1) { continue; }
            aside(&mut w, at);
            w.adrift_lab_lost(Figure::Bonehand, from.0, from.1);
            wait(&mut w, 1.5);
            // The stone's own pieces lie there too.
            let l = w.lost.iter().find(|l| l.id == u32::MAX - 1).unwrap();
            let went = along(d, (l.at.0 - from.0, l.at.1 - from.1));
            if broken { assert!(went.abs() < 0.05, "seed {seed}: {went}"); } else { n += (went > 1.) as usize; }
            assert!(open(&w, l.at.0, l.at.1));
        }
    }
    assert!(n >= 5, "{n}");
}

/// Where shots end that are fired across the pull: aside with it. Straight again with the stone gone.
#[test]
fn a_shot_bends_with_the_pull() {
    let mut n = 0;
    for seed in SEEDS {
        let ends = |broken: bool, turned: bool| -> Option<f32> {
            let mut w = room(seed);
            let (i, at, d) = (stone(&w), place(&w, stone(&w)), way(&w));
            if turned { push(&mut w, d.1.atan2(d.0) + PI); if along(way(&w), d) > -0.9 { return None; } }
            if broken { fell(&mut w, i); }
            for t in &mut w.floor.things { if t.kind != ThingKind::Lode && matches!(t.kind, ThingKind::Crate | ThingKind::Barrel | ThingKind::Table) { t.gone = true; } }
            // Across, on the far side of the stone from down.
            let (cx, cy) = (-d.1, d.0);
            let a = cy.atan2(cx);
            let from = [1.2, 1.6].into_iter().map(|k| (at.0 - d.0 * k - cx * 2., at.1 - d.1 * k - cy * 2.)).find(|p| open(&w, p.0, p.1))?;
            if nav::ray(&w.floor, from.0, from.1, a, 9.) < 4. { return None; }
            stand(&mut w, from.0, from.1);
            w.events.clear();
            let mut sum = (0., 0.);
            for _ in 0..12 { w.events.clear(); act(&mut w, Weapon::Pistol, false, (from.0 + cx, from.1 + cy)); if let Some(e) = w.events.iter().find(|e| e.kind == Ev::Puff) { sum = (sum.0 + along(d, (e.x - from.0, e.y - from.1)), sum.1 + 1.); } }
            (sum.1 > 5.).then(|| sum.0 / sum.1)
        };
        let (Some(bent), Some(straight)) = (ends(false, false), ends(true, false)) else { continue };
        assert!(straight.abs() < 0.35, "seed {seed}: {straight}");
        assert!(bent > straight + 0.3, "seed {seed}: {bent}, else {straight}");
        if let Some(back) = ends(false, true) { assert!(back < straight - 0.3, "seed {seed}: turned, {back}"); }
        n += 1;
    }
    assert!(n >= 3, "{n} rooms to shoot in");
}

/// With the pull is faster than against it, and against it is still walking. Creatures the same.
#[test]
fn walkers_lean() {
    let mut n = 0;
    for seed in SEEDS {
        let mut w = room(seed);
        let (at, d) = (place(&w, stone(&w)), way(&w));
        // A clear run along the pull beside the stone. Once that is broken, what hung or stood by it comes down first, and hits nobody on the way.
        let Some(o) = [1.2f32, -1.2, 1.7, -1.7, 2.2, -2.2].into_iter().find(|o| (-10..=10).all(|k| { let k = k as f32 * 0.2; [-0.35, 0., 0.35].iter().all(|e| open(&w, at.0 + d.0 * k - d.1 * (o + e), at.1 + d.1 * k + d.0 * (o + e))) })) else { continue };
        let mid = (at.0 - d.1 * o, at.1 + d.0 * o);
        let mut run = |s: f32, broken: bool| { let i = stone(&w); if broken && !w.floor.things[i].gone { fell(&mut w, i); lands(&mut w); } stand(&mut w, mid.0 - d.0 * s * 1.2, mid.1 - d.1 * s * 1.2); w.player.vx = 0.; w.player.vy = 0.; let from = (w.player.x, w.player.y); for _ in 0..24 { w.step(&Input { mx: d.0 * s, my: d.1 * s, ..Default::default() }); } along(d, (w.player.x - from.0, w.player.y - from.1)) * s };
        let (with, against, plain) = (run(1., false), run(-1., false), run(1., true));
        assert!(with > plain * 1.12 && against < plain * 0.88 && against > plain * 0.6, "seed {seed}: {with} {against} {plain}");
        n += 1;
    }
    assert!(n >= 4, "{n}");
}

/// Through every door and to every other, against the pull or with it, whichever way the stone points.
#[test]
fn everybody_gets_through_every_door() {
    gem_asked::map(SEEDS, |seed| { for turn in 0..3 {
        let mut w = room(seed);
        let r = w.floor.room_of(place(&w, stone(&w)).0, place(&w, stone(&w)).1);
        push(&mut w, turn as f32 * FRAC_PI_2 + 0.1);
        let doors: Vec<(f32, f32)> = w.floor.doors.iter().filter(|d| d.kind != DoorKind::Crack && (d.room as i32 == r || d.other as i32 == r)).filter_map(|d| { let (x, y) = d.center(); [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().flat_map(|(a, b)| [(x + a - b * 0.5, y + b - a * 0.5), (x + a + b * 0.5, y + b + a * 0.5)]).map(|p| (p.0.floor() + 0.5, p.1.floor() + 0.5)).find(|p| open(&w, p.0, p.1) && w.floor.room_of(p.0, p.1) == r) }).collect();
        assert!(!doors.is_empty());
        let mut field = nav::Field::new(&w.floor);
        for a in &doors { for b in &doors {
            if a == b { continue; }
            let shut: Vec<bool> = w.floor.flags.iter().enumerate().map(|(i, g)| g & SOLID != 0 || w.floor.room_at[i] as i32 != r).collect();
            field.flood(b.0, b.1, &shut, 999);
            stand(&mut w, a.0, a.1);
            let mut left = 1200;
            while (w.player.x - b.0).hypot(w.player.y - b.1) > 0.45 {
                left -= 1;
                assert!(left > 0, "seed {seed} turn {turn}: stuck at {} {} on the way to {b:?}, {:?}, solid {:?}", w.player.x, w.player.y, weight_at(&w, w.player.x, w.player.y), w.floor.things.iter().filter(|t| t.solid && !t.gone && (t.x - w.player.x).hypot(t.y - w.player.y) < 2.).map(|t| (t.kind, t.x, t.y)).collect::<Vec<_>>());
                let to = field.step(w.player.x, w.player.y, false).unwrap_or(*b);
                let (dx, dy) = (to.0 - w.player.x, to.1 - w.player.y);
                let n = dx.hypot(dy).max(0.01);
                w.player.lives = 9;
                w.step(&Input { mx: dx / n, my: dy / n, ..Default::default() });
            }
        } }
    } });
}

/// A sleeper that has been woken gets to the player from the other end of the room, against the pull. Its traps are taken up first:
/// nobody but the Warden walks round spikes, here or anywhere.
#[test]
fn creatures_arrive() {
    gem_asked::map(SEEDS, |seed| {
        let mut w = room(seed);
        let (at, d) = (place(&w, stone(&w)), way(&w));
        let r = w.floor.room_of(at.0, at.1);
        for t in &mut w.floor.things { if is_trap(t.kind) { t.gone = true; } }
        let ends = |s: f32| (0..w.floor.tiles.len()).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).filter(|p| w.floor.room_of(p.0, p.1) == r && open(&w, p.0, p.1)).max_by(|a, b| (along(d, *a) * s).total_cmp(&(along(d, *b) * s))).unwrap();
        let (up, down) = (ends(-1.), ends(1.));
        stand(&mut w, up.0, up.1);
        let id = w.lab_guard(down.0, down.1, false);
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        (m.mode, m.timer) = (Mode::Chase, 30.);
        let mut near = f32::MAX;
        for _ in 0..900 { w.player.lives = 9; w.step(&Input::default()); let m = w.mobs.iter().find(|m| m.id == id).unwrap(); near = near.min((m.x - up.0).hypot(m.y - up.1)); if near < 1.6 { break; } }
        let m = w.mobs.iter().find(|m| m.id == id).unwrap();
        assert!(near < 1.6, "seed {seed}: {near}, from {down:?} to {up:?}, now {:?} at {} {}, about it {:?}", m.mode, m.x, m.y, w.floor.things.iter().filter(|t| !t.gone && (t.x - m.x).hypot(t.y - m.y) < 1.6).map(|t| (t.kind, t.x, t.y)).collect::<Vec<_>>());
    });
}

/// The turned rule: a kick brings them nearer, never into you; and it throws them back as ever when the stone is gone.
#[test]
fn whoever_is_struck_comes_towards_the_blow() {
    let mut n = 0;
    for seed in SEEDS { for broken in [false, true] {
        let mut w = room(seed);
        let (i, at, d) = (stone(&w), place(&w, stone(&w)), way(&w));
        if broken { fell(&mut w, i); }
        // Across the pull, so that it neither helps nor hinders.
        let (cx, cy) = (-d.1, d.0);
        // With room for a whole body beside that line: whoever is put half into the rock, or against a shelf on it, is held there by
        // their own limbs.
        let shelf = |x: f32, y: f32| w.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Shelf && (t.x - x).hypot(t.y - y) < 0.8);
        let Some(me) = [(1.5, -1.), (1.5, 0.), (-1.5, -1.), (-1.5, 0.), (-2., -2.), (2., -1.), (2., 0.), (-2., -1.), (-2., 0.)].into_iter().map(|(u, v)| (at.0 + d.0 * u + cx * v, at.1 + d.1 * u + cy * v)).find(|p| (0..=20).all(|k| [-0.4, 0., 0.4].iter().all(|o| { let k = k as f32 * 0.2; open(&w, p.0 + cx * k + d.0 * o, p.1 + cy * k + d.1 * o) }) && !shelf(p.0 + cx * k as f32 * 0.2, p.1 + cy * k as f32 * 0.2))) else { continue };
        stand(&mut w, me.0, me.1);
        let id = w.lab_guard(me.0 + cx * 1.9, me.1 + cy * 1.9, false);
        w.mobs[0].mode = Mode::Stagger; w.mobs[0].timer = 9.;
        let far = |w: &World| { let m = w.mobs.iter().find(|m| m.id == id).unwrap(); (m.x - w.player.x).hypot(m.y - w.player.y) };
        let was = far(&w);
        w.player.kick_at = 0.;
        let aim = Some(cy.atan2(cx));
        w.step(&Input { kick: true, aim, ..Default::default() });
        for _ in 0..20 { w.step(&Input { aim, ..Default::default() }); }
        let now = far(&w);
        if broken { assert!(now > was + 0.8, "seed {seed}: {was} then {now}"); } else { assert!(now < was - 0.4 && now > 0.6, "seed {seed}: {was} then {now}"); n += 1; }
    } }
    assert!(n >= 4, "{n}");
}

/// Loot and what runs, counted: what a piece of furniture can give.
fn riches(w: &World, at: (f32, f32)) -> (usize, f32) { (w.floor.things.iter().filter(|t| matches!(t.kind, ThingKind::Gem | ThingKind::Drop | ThingKind::Charges)).count(), w.pools.cells.iter().filter(|c| { let p = w.pools.spot(c.at); (p.0 - at.0).hypot(p.1 - at.1) < 2.5 && gem_matter::bank::rests(c.stuff).is_none() }).map(|c| c.deep).sum::<f32>()) }
#[test]
fn what_is_broken_comes_back_out_of_its_own_grains_and_gives_nothing_twice() {
    let n: usize = gem_asked::map(SEEDS, |seed| {
        let mut n = 0; for kind in [ThingKind::Crate, ThingKind::Barrel, ThingKind::Table] {
        let mut w = room(seed);
        let at = place(&w, stone(&w));
        let r = w.floor.room_of(at.0, at.1);
        let Some(i) = w.floor.things.iter().position(|t| t.kind == kind && w.floor.room_of(t.x, t.y) == r && !t.gone) else { continue };
        let (x, y) = place(&w, i);
        // Nothing else that a wide blow might open.
        for (k, t) in w.floor.things.iter_mut().enumerate() { if k != i && matches!(t.kind, ThingKind::Barrel | ThingKind::Crate | ThingKind::Urn | ThingKind::Tub | ThingKind::Cask) { t.gone = true; } }
        fell(&mut w, i);
        let loot = |w: &World| w.floor.things.iter().any(|t| !t.gone && t.kind != kind && w.floor.idx(t.x, t.y) == w.floor.idx(x, y));
        aside(&mut w, (x, y));
        if (w.player.x - x).hypot(w.player.y - y) < 2. { continue; }
        // Loose, and in the pieces that lie about.
        let wood = |w: &World| w.grains.iter().filter(|g| matches!(g.stuff, Stuff::Wood | Stuff::Iron)).count() + w.lost.iter().filter(|l| l.shard.is_some()).map(|l| l.body.left as usize).sum::<usize>();
        wait(&mut w, 3.);
        let had = wood(&w);
        assert!(w.floor.things[i].gone && had > 20, "seed {seed} {kind:?}: {had}");
        w.events.clear();
        for _ in 0..600 { w.player.lives = 9; w.step(&Input::default()); w.audit().unwrap(); }
        // The last of it may still be on its way.
        for _ in 0..300 { if w.prop(i).is_none() { break; } w.step(&Input::default()); }
        // What fell out of it lies in its place until somebody takes it.
        if loot(&w) { assert!(w.floor.things[i].gone, "seed {seed} {kind:?}: it shut something in"); continue; }
        assert!(!w.floor.things[i].gone && w.prop(i).is_none_or(|p| p.body.left as usize == p.body.skin.len()), "seed {seed} {kind:?} is not whole: gone {}, at {x} {y}, you {} {}, lost {:?}, wood {}, fires {}, prop {:?}, back {:?}", w.floor.things[i].gone, w.player.x, w.player.y, w.lost.iter().filter(|l| (l.at.0 - x).hypot(l.at.1 - y) < 1.5).map(|l| (l.figure, l.shard.is_some(), l.at.0, l.at.1)).collect::<Vec<_>>(), wood(&w), w.fires.len(), w.prop(i).map(|p| (p.body.left, p.body.skin.len(), p.holds, p.left, p.sunk)), w.events.iter().filter(|e| matches!(e.kind, Ev::Remade | Ev::Chip | Ev::Smash)).map(|e| (e.kind, e.x, e.y)).collect::<Vec<_>>());
        assert_eq!(w.floor.flags[w.floor.idx(x, y)] & SOLID != 0, w.floor.things[i].solid);
        assert!(w.events.iter().any(|e| e.kind == Ev::Remade));
        assert!(wood(&w) + 16 <= had, "seed {seed} {kind:?}: {had} grains, then {}", wood(&w));
        // Again and again, and it gives nothing.
        let was = riches(&w, (x, y));
        for _ in 0..3 {
            if w.floor.things[i].gone { break; }
            fell(&mut w, i);
            aside(&mut w, (x, y));
            wait(&mut w, 11.);
        }
        assert_eq!(riches(&w, (x, y)).0, was.0, "seed {seed} {kind:?}");
        assert!(riches(&w, (x, y)).1 <= was.1 + 0.01, "seed {seed} {kind:?}: something ran out of it: {was:?} {:?} {:?} {:?}", riches(&w, (x, y)), w.events.iter().filter(|e| matches!(e.kind, Ev::Pour | Ev::Smash | Ev::Chip)).map(|e| (e.kind, e.x, e.y, e.n, e.cells)).collect::<Vec<_>>(), w.floor.things.iter().filter(|t| (t.x - x).hypot(t.y - y) < 4.).map(|t| (t.kind, t.x - x, t.y - y, t.gone, t.n)).collect::<Vec<_>>());
        n += 1;
        }
        n
    }).into_iter().sum();
    assert!(n >= 6, "{n}");
}

#[test]
fn nothing_comes_back_without_the_stone_or_onto_somebody() {
    let mut n = 0;
    for seed in SEEDS {
        let mut w = room(seed);
        let s = stone(&w);
        let r = w.floor.room_of(place(&w, s).0, place(&w, s).1);
        let i = w.floor.things.iter().position(|t| matches!(t.kind, ThingKind::Crate | ThingKind::Table) && w.floor.room_of(t.x, t.y) == r && !t.gone).unwrap();
        let (x, y) = place(&w, i);
        fell(&mut w, i);
        let mut under = w.clone();
        // Somebody stands where it stood, for as long as they like.
        stand(&mut under, x, y);
        for _ in 0..720 { under.player.lives = 9; under.step(&Input::default()); }
        assert!(under.floor.things[i].gone, "seed {seed}: onto somebody");
        fell(&mut w, s);
        aside(&mut w, (x, y));
        wait(&mut w, 15.);
        assert!(w.floor.things[i].gone, "seed {seed}: it came back by itself");
        n += 1;
    }
    assert_eq!(n, SEEDS.len());
}

/// The stone breaks while something is half there: that falls apart, and is counted right.
#[test]
fn half_a_thing_is_nothing_when_the_stone_goes() {
    let mut n = 0;
    for seed in SEEDS {
        let mut w = room(seed);
        let s = stone(&w);
        let r = w.floor.room_of(place(&w, s).0, place(&w, s).1);
        let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Table && w.floor.room_of(t.x, t.y) == r && !t.gone);
        let Some(i) = i else { continue };
        let (x, y) = place(&w, i);
        fell(&mut w, i);
        aside(&mut w, (x, y));
        for _ in 0..900 { w.player.lives = 9; w.step(&Input::default()); if w.prop(i).is_some_and(|p| p.body.left > 100) { break; } }
        if w.prop(i).is_none() { continue; }
        w.lab_bomb(place(&w, s).0 + 1., place(&w, s).1);
        for _ in 0..30 { w.player.lives = 9; w.step(&Input::default()); w.audit().unwrap(); }
        assert!(w.floor.things[s].gone && w.floor.things[i].gone, "seed {seed}");
        assert!(w.floor.flags[w.floor.idx(x, y)] & SOLID == 0);
        n += 1;
    }
    assert!(n >= 3, "{n}");
}

/// One who only stands in it for a minute, and one who never goes in.
#[test]
fn it_comes_to_rest_and_stays_small() {
    gem_asked::map(SEEDS, |seed| {
        let mut w = room(seed);
        let at = place(&w, stone(&w));
        aside(&mut w, at);
        wait(&mut w, 60.);
        let flying = w.grains.iter().filter(|g| g.mind == Mind::Fly).count();
        assert!(w.grains.len() < 600 && flying < 90, "seed {seed}: {} grains, {flying} in the air", w.grains.len());
        assert!(w.fires.is_empty());
        let f = Floor::generate(w.floor.seed, w.floor.depth, Options::default());
        let mut w = World::lab_on(f);
        w.mobs.clear();
        for _ in 0..300 { w.step(&Input::default()); }
        // What drips from a roof is not its dust, nor what lay by a hearth from the start.
        assert!(!w.grains.iter().any(|g| g.stuff == Stuff::Ash && tuning::adrift::DUST.contains(&g.rgb) && w.floor.made_of(w.floor.room_of(g.x, g.y).max(0) as usize) == Some(Made::Adrift)), "seed {seed}: it runs with nobody there, {:?}", w.grains.iter().filter(|g| g.stuff == Stuff::Ash).map(|g| (g.x, g.y, g.h, g.mind, g.t)).take(5).collect::<Vec<_>>());
    });
}

fn print(w: &World) -> u64 {
    let mut h = 0u64;
    let mut mix = |v: u32| h = (h.rotate_left(5) ^ v as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    for v in [w.player.x, w.player.y, w.time, w.player.ether] { mix(v.to_bits()); }
    for g in &w.grains { for v in [g.x, g.y, g.h, g.heat, g.worth] { mix(v.to_bits()); } }
    for m in &w.mobs { mix(m.x.to_bits()); mix(m.y.to_bits()); mix(m.hp as u32); mix(m.body.left); }
    for l in &w.lost { mix(l.at.0.to_bits()); mix(l.at.1.to_bits()); }
    for t in &w.floor.things { mix(t.face.to_bits()); mix(t.gone as u32); mix(t.n as u32); }
    h
}
/// A minute of blows, kicks and shots about the room, the same for the same seed.
#[test]
fn the_same_seed_plays_the_same() {
    gem_asked::map(SEEDS, |seed| {
        let play = || { let mut w = World::lab_room(seed, Made::Adrift); w.player.weapons = vec![Weapon::Sword, Weapon::Pistol]; for k in 0..1800u32 { w.player.lives = 9; let a = k as f32 * 0.013; w.step(&Input { mx: a.cos(), my: (a * 1.7).sin(), aim: Some(a * 2.), attack: k % 45 == 0, kick: k % 77 == 0, next: k % 300 == 0, ..Default::default() }); if k % 60 == 0 { w.audit().unwrap(); } } print(&w) };
        assert_eq!(play(), play(), "seed {seed}");
    });
}
/// On a floor that has one a long way off, everything is as on a floor without: play goes bit for bit the same.
#[test]
fn a_stone_far_away_changes_nothing() {
    gem_asked::map(1..5, |seed| {
        let play = |stone: bool| {
            let mut w = World::lab(seed);
            // Behind a wall there is no room, and so nowhere for it to rule.
            // Without it there is one that is gone: what comes after has the same place in the row, and so the same dice.
            { let t = w.floor.add_thing(ThingKind::Lode, 0.5, 0.5, 0); (t.solid, t.gone) = (false, !stone); }
            w.player.weapons = vec![Weapon::Sword, Weapon::Pistol];
            for k in 0..1500u32 { (w.player.lives, w.player.charges) = (9, 12); let a = k as f32 * 0.013; w.step(&Input { mx: a.cos(), my: (a * 1.7).sin(), aim: Some(a * 2.), attack: k % 45 == 0, kick: k % 77 == 0, next: k % 300 == 0, ..Default::default() }); }
            w.floor.things.retain(|t| t.kind != ThingKind::Lode);
            (print(&w), w.grains.len(), DT)
        };
        assert_eq!(play(true), play(false), "seed {seed}");
    });
}

/// What the room makes out of nothing is nobody's to keep: not its dust, and not what a thing that comes back has more than it was
/// broken into.
#[test]
fn nobody_gets_rich_there() {
    let kept = |w: &mut World| { let n = [Stuff::Wood, Stuff::Iron, Stuff::Stone].map(|s| w.player.craft.store.of(s) as usize); w.player.craft.store = Default::default(); n };
    let again: usize = gem_asked::map(SEEDS, |seed| {
        let mut again = 0;
        let mut w = room(seed);
        let at = place(&w, stone(&w));
        aside(&mut w, at);
        for k in 0..1200 { w.player.lives = 9; w.step(&Input { aim: Some(k as f32 * 0.02), ..Default::default() }); }
        assert_eq!(kept(&mut w), [0; 3], "seed {seed}: out of the air");
        let r = w.floor.room_of(at.0, at.1);
        let Some(i) = (0..w.floor.things.len()).find(|&i| { let t = &w.floor.things[i]; matches!(t.kind, ThingKind::Crate | ThingKind::Barrel) && w.floor.room_of(t.x, t.y) == r && !t.gone && side(&w, i, 0.).is_some() }) else { return 0 };
        let (x, y) = place(&w, i);
        let f = if w.floor.things[i].kind == ThingKind::Crate { Figure::Crate } else { Figure::Barrel };
        // Nothing else there that is made of anything.
        for (k, t) in w.floor.things.iter_mut().enumerate() { if k != i && t.kind != ThingKind::Lode && t.room as i32 == r { t.gone = true; } }
        let whole = gem_matter::plan(f).slots.iter().filter(|s| matches!(s.stuff, Stuff::Wood | Stuff::Iron)).count();
        let mut had = 0;
        for _ in 0..6 {
            if w.floor.things[i].gone { break; }
            fell(&mut w, i);
            let k = kept(&mut w);
            had += k[0] + k[1];
            aside(&mut w, (x, y));
            wait(&mut w, 14.);
            again += !w.floor.things[i].gone as usize;
        }
        let k = kept(&mut w);
        had += k[0] + k[1];
        assert!(had <= whole, "seed {seed}: {had} grains out of a {f:?} of {whole}");
        again
    }).into_iter().sum();
    assert!(again >= 4, "{again}");
}

#[test]
fn the_turn_and_the_grains_in_flight_survive_a_save() {
    let mut w = room(5);
    let at = place(&w, stone(&w));
    let d = way(&w);
    let p = behind(&w, stone(&w), d.1.atan2(d.0) + PI);
    stand(&mut w, p.0, p.1);
    let aim = Some((at.1 - p.1).atan2(at.0 - p.0));
    w.step(&Input { kick: true, aim, ..Default::default() });
    for _ in 0..35 {
        w.step(&Input { aim, ..Default::default() });
        if w.events.iter().any(|e| e.kind == Ev::Tilt) { break; }
    }
    assert!(w.events.iter().any(|e| e.kind == Ev::Tilt));
    aside(&mut w, p);
    w.lab_pour(Stuff::Gold, p.0, p.1);
    let mut again = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    for _ in 0..90 {
        assert_eq!(weight_at(&w, p.0, p.1), weight_at(&again, p.0, p.1));
        w.step(&Input::default());
        again.step(&Input::default());
    }
    assert!(along(way(&w), d) < 0.);
    let where_gold = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Gold).map(|g| (g.x, g.y, g.h, g.mind)).collect::<Vec<_>>();
    assert!(!where_gold(&w).is_empty());
    assert_eq!(where_gold(&w), where_gold(&again));
}

#[test]
fn either_seat_can_leave_the_pull_while_the_other_stays() {
    // The first of the rooms with a door that somebody can walk straight out of, as wide as they are.
    let (mut w, at, a, b) = SEEDS.into_iter().find_map(|seed| {
        let w = room(seed);
        let at = place(&w, stone(&w));
        let r = w.floor.things[stone(&w)].room;
        w.floor.doors.iter().filter(|d| d.kind == DoorKind::Door && !d.locked && (d.room == r || d.other == r)).find_map(|d| {
            let c = d.center();
            let side = |k: f32| if d.across { (c.0 + k, c.1) } else { (c.0, c.1 + k) };
            let (a, b) = (side(4.), side(-4.));
            let (a, b) = if w.floor.room_of(a.0, a.1) == r as i32 { (a, side(-1.5)) } else { (b, side(1.5)) };
            (weight_at(&w, a.0, a.1) != Weight::PLAIN && weight_at(&w, b.0, b.1) == Weight::PLAIN && (0..=22).all(|n| { let t = n as f32 / 22.; let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t); let i = w.floor.idx(p.0, p.1); w.floor.door_at[i] >= 0 || [-0.35, 0.35].iter().all(|o| if d.across { open(&w, p.0, p.1 + o) } else { open(&w, p.0 + o, p.1) }) })).then_some((a, b))
        }).map(|(a, b)| (w, at, a, b))
    }).expect("door with a clear approach");
    let still = behind(&w, stone(&w), 0.);
    assert_eq!(w.joins(Delver::ALL[0]), Some(1));
    for moving in 0..2 {
        let mut v = w.clone();
        v.sit(1 - moving);
        stand(&mut v, still.0, still.1);
        v.sit(moving);
        stand(&mut v, a.0, a.1);
        v.sit(0);
        let mut reached = false;
        for _ in 0..240 {
            let p = v.seat(moving);
            let d = (b.0 - p.x, b.1 - p.y);
            let far = d.0.hypot(d.1);
            if far < 0.3 { reached = true; break; }
            let mut input = [Input::default(); 2];
            input[moving] = Input { mx: d.0 / far, my: d.1 / far, ..Default::default() };
            v.step_party(&input);
            v.audit().unwrap();
        }
        assert!(reached, "seat {moving} trapped at {a:?}, stone {at:?}");
        let other = v.seat(1 - moving);
        assert!(weight_at(&v, other.x, other.y) != Weight::PLAIN);
    }
}

/// A shaft already in flight accelerates sideways and loses height more slowly, until the source breaks.
#[test]
fn the_pull_lifts_a_flying_shaft() {
    let flight = |broken| {
        let mut w = room(5);
        let i = stone(&w);
        let (at, d) = (place(&w, i), way(&w));
        if broken { fell(&mut w, i); }
        let (x, y) = (at.0 - 2., at.1 - 1.5);
        assert!(open(&w, x, y));
        stand(&mut w, x, y);
        if !w.player.weapons.contains(&Weapon::Bow) { w.player.weapons.push(Weapon::Bow); }
        w.equip(Weapon::Bow);
        w.player.arms.arrows = 2;
        // It comes off the back before the string is drawn.
        while w.time < w.player.ready_at { w.step(&Input { aim: Some(0.), ..Default::default() }); }
        for k in 0..80 {
            w.step(&Input { aim: Some(0.), attack: k < 42, ..Default::default() });
            if !w.shafts().is_empty() { break; }
        }
        let before = w.shafts()[0].v;
        w.step(&Input { aim: Some(0.), ..Default::default() });
        let change = w.shafts()[0].v - before;
        (along(d, (change.0, change.1)), change.2)
    };
    let (bent, slow) = flight(false);
    let (plain, fast) = flight(true);
    assert!(bent > 5. * DT && plain.abs() < 0.001);
    assert!(fast < slow && slow < 0.);
}

/// A powder shot angled down crosses the floor five tiles on. A sideways pull moves that
/// contact one tile across. Only the false flag at the actual impact should give way.
#[test]
fn a_bent_ball_breaks_the_flag_it_lands_on() {
    for bent in [false, true] {
        let mut w = World::lab(5);
        w.mobs.clear();
        stand(&mut w, 6.5, 6.5);
        for t in &mut w.floor.things { if t.kind == ThingKind::Brazier { t.gone = true; } }
        if bent { w.floor.add_thing(ThingKind::Lode, 8.5, 4.5, 0).face = FRAC_PI_2; }
        let straight = w.floor.add_thing(ThingKind::Flag, 11.5, 6.5, 0).id;
        let aside = w.floor.add_thing(ThingKind::Flag, 11.5, 7.8, 0).id;
        w.player.weapon = Weapon::Pistol;
        w.player.charges = 1;
        for k in 0..45 {
            w.step(&Input { aim: Some(0.), pitch: -0.245, attack: k == 1, ..Default::default() });
            w.audit().unwrap();
        }
        assert_eq!(w.player.charges, 0);
        let hit = |i: usize| w.floor.things[i].state == 2;
        assert_eq!((hit(straight), hit(aside)), (!bent, bent), "bent={bent}");
    }
}

/// A lamp hangs on the far side of the sight line. Only a ball rising along the
/// curve reaches the rope between that lamp and the south wall.
#[test]
fn the_bent_shot_cuts_a_rope_above_the_far_end_of_the_curve() {
    for bent in [false, true] {
        let mut w = World::lab(5);
        w.mobs.clear();
        stand(&mut w, 6.5, 6.5);
        if bent { w.floor.add_thing(ThingKind::Lode, 8.5, 4.5, 0).face = FRAC_PI_2; }
        let (lamp, _) = w.lab_lamp((11.25, 7.15), (11.25, 11.98));
        let rope = w.floor.things.iter().find(|t| t.kind == ThingKind::Rope).unwrap();
        let pitch = ((rope.t - (tuning::EYE_H - 0.1)) / 5.).atan();
        w.player.weapon = Weapon::Pistol;
        w.player.charges = 1;
        for k in 0..45 {
            w.step(&Input { aim: Some(0.), pitch, attack: k == 1, ..Default::default() });
            w.audit().unwrap();
        }
        let bitten = w.floor.things.iter().filter(|t| t.kind == ThingKind::Rope).any(|t| w.prop(t.id).is_some_and(|p| p.body.left < p.body.skin.len() as u32));
        assert_eq!(w.player.charges, 0);
        assert_eq!(bitten || w.floor.things[lamp].gone, bent);
    }
}

/// A discharge follows the same curved sight line to the water. It spends one round.
#[test]
fn the_ether_round_lands_on_the_wet_part_of_the_curve() {
    let mut w = World::lab(5);
    w.mobs.clear();
    stand(&mut w, 6.5, 6.5);
    w.floor.add_thing(ThingKind::Lode, 8.5, 4.5, 0).face = FRAC_PI_2;
    w.player.weapon = Weapon::Pistol;
    (w.player.charges, w.player.ether) = (0, 90.);
    for _ in 0..3 { w.lab_pour(Stuff::Water, 11.25, 7.75); }
    for k in 0..40 {
        w.step(&Input { aim: Some(0.), pitch: -0.245, attack: k == 1, ..Default::default() });
        w.audit().unwrap();
    }
    let arcs: Vec<_> = w.events.iter().filter(|e| e.kind == Ev::Arc).collect();
    assert_eq!(arcs.len(), 1);
    assert!((arcs[0].x - 11.25).hypot(arcs[0].y - 7.75) < 0.4);
    assert_eq!(w.events.iter().filter(|e| e.kind == Ev::EtherShot).count(), 1);
}
