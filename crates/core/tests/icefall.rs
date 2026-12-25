//! Falling water in frost: it goes over from its ends, comes back by warmth, falls in pieces, and shuts nobody in.

use gem_core::sky::Weather;
use gem_core::*;
use gem_core::stream::Fall;
use gem_matter::Stuff;

const FROST: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: -12. };
const MILD: Weather = Weather { warm: 6., ..FROST };

fn land(sky: Weather) -> World { let mut w = World::lab_land(7); w.mobs.clear(); w.sky.fix(Some(sky)); w }
/// The great sheet, from one end to the other.
fn sheet(w: &World) -> Vec<Fall> { let mut s: Vec<Fall> = w.streams.falls.iter().filter(|l| l.drop() > 10. && l.x > 73.).copied().collect(); s.sort_by(|a, b| a.x.total_cmp(&b.x)); s }
fn wait(w: &mut World, secs: f32) -> Vec<Event> { let mut out = vec![]; for _ in 0..(secs * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); out.append(&mut w.events); } out }
fn put(w: &mut World, at: (f32, f32)) { let z = w.floor.ground_at(at.0, at.1); let p = &mut w.player; (p.x, p.y, p.px, p.py, p.z, p.pz, p.vx, p.vy, p.stood) = (at.0, at.1, at.0, at.1, z, z, 0., 0., at); }
/// Which tiles can be walked to from there, up and down as the ground is, with the statue out of the yard's gap that whoever leaves it pushes away.
fn reach(w: &World, from: (f32, f32)) -> Vec<bool> {
    let mut f = w.floor.clone();
    for (p, on) in w.streams.falls.iter().map(|l| (l.lands(), true)).filter(|(p, _)| w.lab_shut(w.floor.idx(p.0, p.1))).chain([(gem_core::land::STATUE, false)]) {
        let i = f.idx(p.0, p.1);
        if on { f.flags[i] |= gem_core::map::SOLID; } else { f.flags[i] = 0; }
    }
    f.steps(from).into_iter().map(|d| d < u16::MAX).collect()
}

#[test]
fn it_freezes_from_its_ends_inwards_and_falls_no_more() {
    let mut w = land(FROST);
    put(&mut w, (72.5, 23.5));
    assert!(sheet(&w).len() >= 6 && sheet(&w).iter().all(|l| l.ice == 0. && l.weighs() > 1.));
    let mut half = false;
    // The square of how thick it is grows evenly, so that the last of it takes longest.
    for _ in 0..900 {
        wait(&mut w, 1.);
        let s = sheet(&w);
        let (n, ends) = (s.len(), s[0].ice.min(s[s.len() - 1].ice));
        assert!(s[n / 2].ice <= ends + 0.02, "{:?}", s.iter().map(|l| l.ice).collect::<Vec<_>>());
        half |= ends > 0.1 && s[n / 2].ice < ends * 0.8;
        if s.iter().all(|l| l.frozen() == 1.) { break; }
    }
    let s = sheet(&w);
    assert!(half && s.iter().all(|l| l.frozen() == 1. && l.weighs() == 0.), "{s:?}");
    // The water before it runs on, and so does the river after it.
    assert!(w.streams.reaches.iter().any(|r| r.pool) && w.streams.arrives(&w.floor) > 0.);
    // When the water is looked for again the ice is still there.
    let rev = w.streams.rev;
    let r = *w.streams.reaches.iter().rev().find(|r| !r.top && !r.pool && r.to.is_some()).unwrap();
    w.floor.add_thing(gem_core::map::ThingKind::Statue, (r.at as i32 % w.floor.w) as f32 + 0.5, (r.at as i32 / w.floor.w) as f32 + 0.5, 0);
    wait(&mut w, 1.);
    assert!(w.streams.rev > rev && sheet(&w).iter().all(|l| l.frozen() == 1.));
}

#[test]
fn it_shuts_nobody_in_and_closes_on_nobody() {
    let hollow = (76.5, 13.5);
    let mut l = None;
    for seed in [1, 5, 7] {
        let mut w = World::lab_land(seed);
        w.mobs.clear();
        w.sky.fix(Some(FROST));
        put(&mut w, hollow);
        let ways = |w: &World| [reach(w, w.floor.start), reach(w, hollow)];
        w.lab_ice(0.);
        wait(&mut w, 0.1);
        let open = ways(&w);
        w.lab_ice(0.9);
        wait(&mut w, 0.1);
        let shut = ways(&w);
        let own: Vec<usize> = w.streams.falls.iter().map(|l| w.floor.idx(l.lands().0, l.lands().1)).filter(|i| w.lab_shut(*i)).collect();
        assert!(own.len() >= 6, "seed {seed}: one walks through it");
        assert!(shut[0][w.floor.idx(hollow.0, hollow.1)] && shut[1][w.floor.idx(w.floor.start.0, w.floor.start.1)], "seed {seed}: no way round it");
        for (was, is) in open.iter().zip(&shut) { assert!((0..was.len()).all(|i| !was[i] || is[i] || own.contains(&i)), "seed {seed}: it cuts something off"); }
        l = Some(sheet(&w)[3]);
    }
    let l = l.unwrap();
    // Somebody stands right under it.
    let mut w = land(FROST);
    let (x, y) = l.lands();
    for _ in 0..600 { put(&mut w, (x, y)); wait(&mut w, 1.); }
    assert!(!w.lab_shut(w.floor.idx(x, y)), "it closed on them");
    assert!(sheet(&w).iter().any(|l| l.frozen() == 1.));
}

#[test]
fn warmth_brings_it_back_and_what_comes_off_is_ice() {
    let mut w = land(FROST);
    put(&mut w, (72.5, 23.5));
    w.lab_ice(0.9);
    w.sky.fix(Some(MILD));
    let ice = |w: &World| w.lost.iter().filter(|l| l.shard.as_ref().is_some_and(|s| s.of == Stuff::Ice)).count();
    let (mut most, mut heard, mut lay) = (0, 0, 0);
    for _ in 0..900 {
        for _ in 0..60 { w.player.lives = 9; w.step(&Input::default()); most = most.max(ice(&w)); heard += w.events.drain(..).filter(|e| e.kind == Ev::Groan && e.n as usize == Stuff::Ice as usize).count(); }
        lay = lay.max(w.grains.iter().filter(|g| g.stuff == Stuff::Ice).count());
        if sheet(&w).iter().all(|l| l.ice == 0.) { break; }
    }
    assert!(sheet(&w).iter().all(|l| l.ice == 0. && l.weighs() > 1.), "{:?}", sheet(&w));
    println!("{most} icicles at once, {heard} heard, {lay} loose grains of ice at the most");
    assert!(most > 0 && heard > 3 && lay > 0);
    w.audit().unwrap();
    // A fire at its foot does it in the hardest frost, and only there.
    let mut w = land(FROST);
    w.lab_ice(0.9);
    let s = sheet(&w);
    let (x, _) = s[0].lands();
    for _ in 0..600 { w.lab_light(x, 14.4); wait(&mut w, 1.); }
    let now = sheet(&w);
    assert!(now[0].ice < 0.5 && now[now.len() - 1].ice > 0.8, "{:?}", now.iter().map(|l| l.ice).collect::<Vec<_>>());
}

#[test]
fn blows_bring_it_down() {
    let mut w = land(FROST);
    w.lab_ice(0.5);
    let l = sheet(&w)[2];
    let (x, y) = l.lands();
    put(&mut w, (x, y - 1.2));
    wait(&mut w, 0.1);
    assert!(w.lab_shut(w.floor.idx(x, y)));
    let lives = w.player.lives;
    let mut n = 0;
    while w.lab_shut(w.floor.idx(x, y)) { w.lab_strikes_ice(x, y, 0.5); w.step(&Input::default()); n += 1; assert!(n < 30, "it does not give"); }
    assert!(n > 1 && w.lost.iter().any(|l| l.shard.as_ref().is_some_and(|s| s.of == Stuff::Ice)));
    for _ in 0..180 { w.step(&Input::default()); }
    assert_eq!(w.player.lives, lives, "what one brings down oneself costs nothing");
}

/// The ice of one fall is cell by cell where water could freeze on to something; nothing of it hangs in the air, however it goes, and
/// as much of it is there as the fall says.
#[test]
fn it_grows_from_what_is_cold_and_nothing_hangs_on_nothing() {
    use gem_core::tuning::icefall::*;
    let sound = |w: &World, what: &str| for l in sheet(w) {
        let sum = l.cells.iter().map(|c| *c as f32).sum::<f32>() * LAYER / CELLS as f32;
        assert!((sum - l.ice).abs() < LAYER / CELLS as f32 + 1e-4, "{what}: {sum} in its cells, and it says {}", l.ice);
    };
    let show = |w: &World| { for r in 0..DOWN { println!("{}", sheet(w).iter().map(|l| l.cells[r * ACROSS..][..ACROSS].iter().map(|c| char::from(b"0123456789"[*c.min(&9) as usize])).collect::<String>()).collect::<Vec<_>>().join(" ")); } println!(); };
    let mut w = land(FROST);
    put(&mut w, (72.5, 23.5));
    let mut part = false;
    for k in 0..900 {
        wait(&mut w, 1.);
        sound(&w, "it freezes");
        let s = sheet(&w);
        if !part && s[2].ice > 0.15 { part = true; show(&w); assert!(s[2].cells.contains(&0) && s[2].cells[..ACROSS].iter().any(|c| *c > 0)); }
        if s.iter().all(|l| l.frozen() == 1.) { println!("after {k} s"); show(&w); assert!(s.iter().all(|l| !l.cells.contains(&0))); break; }
    }
    // Blows at the height of a body open a way there, and it still hangs above.
    let l = sheet(&w)[3];
    let (x, y) = l.lands();
    put(&mut w, (x, y - 1.2));
    let mut n = 0;
    while w.lab_shut(w.floor.idx(x, y)) { w.lab_strikes_ice(x, y, 0.5); w.step(&Input::default()); sound(&w, "it is struck"); n += 1; assert!(n < 30); }
    show(&w);
    let now = sheet(&w)[3];
    assert!(now.cells[..ACROSS * 6] == l.cells[..ACROSS * 6] && now.cells[CELLS - ACROSS..].iter().all(|c| *c < 3), "{n} blows");
    put(&mut w, (72.5, 23.5));
    w.sky.fix(Some(MILD));
    for k in 0..900 { wait(&mut w, 1.); sound(&w, "it melts"); if k == 120 { show(&w); } if sheet(&w).iter().all(|l| l.ice == 0.) { break; } }
    assert!(sheet(&w).iter().all(|l| l.cells == [0; CELLS]));
}
