//! Ice on still water: what it bears, how it warns, and that nobody is held by it.

use gem_core::map::{MobKind, SOLID, Tile};
use gem_core::sky::Weather;
use gem_core::*;
use gem_core::lake::carries;

const FROST: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: -6. };
const MILD: Weather = Weather { warm: 9., ..FROST };
/// The middle of the glade's pond, and the island in the land's lake.
const POND: (f32, f32) = (31.5, 15.5);
const ISLE: (f32, f32) = (89., 43.);

fn put(w: &mut World, at: (f32, f32)) { let z = w.floor.ground_at(at.0, at.1); let p = &mut w.player; (p.x, p.y, p.px, p.py, p.z, p.pz, p.vx, p.vy, p.stood) = (at.0, at.1, at.0, at.1, z, z, 0., 0., at); }
fn mid(w: &World, tile: u32) -> (f32, f32) { ((tile as i32 % w.floor.w) as f32 + 0.5, (tile as i32 / w.floor.w) as f32 + 0.5) }
fn to(w: &World, at: (f32, f32)) -> Input { let (x, y) = (at.0 - w.player.x, at.1 - w.player.y); let d = x.hypot(y).max(0.01); Input { mx: x / d, my: y / d, ..Default::default() } }
fn land() -> World { let mut w = World::lab_land(7); w.mobs.clear(); w.sky.fix(Some(MILD)); w }
fn on_foot(w: &World) -> usize { w.floor.idx(w.player.x, w.player.y) }
/// Whether they are in the deep. Whatever is shut and no wall is round, so a foot may be on the corner of its tile.
fn is_deep(w: &World, i: usize) -> bool { let m = mid(w, i as u32); w.lake.sheets.iter().any(|s| s.tile as usize == i && s.deep) && (w.player.x - m.0).hypot(w.player.y - m.1) < tuning::PLAYER_R + 0.35 }

#[test]
fn thick_ice_bears_for_as_long_as_one_likes_and_thin_ice_says_so_before_it_goes() {
    let mut w = World::lab_glade(3, FROST);
    w.lab_ice(0.9);
    put(&mut w, POND);
    for _ in 0..1800 { w.step(&Input::default()); assert!(!w.events.drain(..).any(|e| matches!(e.kind, Ev::IceBreaks | Ev::Groan)), "it bears three of them"); }
    // It would not bear one.
    let mut thin = 0.9;
    while carries(thin) > 950. * 0.8 { thin -= 0.01; }
    let mut w = World::lab_glade(3, FROST);
    w.lab_ice(thin);
    put(&mut w, POND);
    w.player.lamp_up = true;
    let (mut heard, mut broke) = (vec![], None);
    for k in 0..600 { w.step(&Input::default()); for e in w.events.drain(..) { match e.kind { Ev::Groan => heard.push(k), Ev::IceBreaks => { broke = Some(k); } _ => {} } } if broke.is_some() { break; } }
    let broke = broke.expect("it goes");
    assert!(heard.len() >= 3 && broke - heard[0] > 60, "heard at {heard:?}, through at {broke}");
    assert!(!w.frozen_over(w.player.x, w.player.y) && w.wades(w.player.x, w.player.y) && !w.player.lamp_up && w.player.lives == 9);
    // And a runner is over it before that.
    let mut w = World::lab_glade(3, FROST);
    w.lab_ice(thin);
    put(&mut w, (POND.0 - 6., POND.1));
    for _ in 0..400 { let i = Input { sprint: true, ..to(&w, (POND.0 + 6., POND.1)) }; w.step(&i); assert!(!w.events.drain(..).any(|e| e.kind == Ev::IceBreaks), "at {:?}", (w.player.x, w.player.y)); if w.player.x > POND.0 + 5.5 { return; } }
    panic!("only as far as {:?}", (w.player.x, w.player.y));
}

#[test]
fn there_is_a_way_to_the_island_only_over_ice() {
    for (ice, comes) in [(0.9, true), (0., false)] {
        let mut w = land();
        w.lab_ice(ice);
        w.sky.fix(Some(FROST));
        if ice == 0. { w.sky.fix(Some(MILD)); }
        put(&mut w, (89., 58.));
        while w.wades(w.player.x, w.player.y) || w.frozen_over(w.player.x, w.player.y) { let y = w.player.y + 1.; put(&mut w, (89., y)); }
        let mut there = false;
        for _ in 0..1500 { let i = to(&w, ISLE); w.step(&i); assert!(ice > 0. || !is_deep(&w, on_foot(&w)), "nobody wades the deep"); there |= (w.player.x - ISLE.0).hypot(w.player.y - ISLE.1) < 1.5; if there { break; } }
        assert_eq!(there, comes, "ice {ice}: at {:?}", (w.player.x, w.player.y));
    }
}

/// Wherever on the lake somebody is when its ice goes, they come ashore, and then the deep is shut to them again.
#[test]
fn whoever_is_out_there_when_the_ice_goes_comes_ashore() {
    let mut w = land();
    let deep: Vec<u32> = w.lake.sheets.iter().filter(|s| s.deep).map(|s| s.tile).collect();
    assert!(deep.len() > 60, "{}", deep.len());
    let shores: Vec<(f32, f32)> = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0).map(|i| mid(&w, i as u32)).filter(|p| (p.0 - 86.).hypot(p.1 - 45.) < 18. && (p.0 - ISLE.0).hypot(p.1 - ISLE.1) > 4.).collect();
    for from in deep.iter().step_by(9).map(|t| mid(&w, *t)).chain([ISLE, (ISLE.0 + 1.9, ISLE.1), (ISLE.0, ISLE.1 - 1.9)]).collect::<Vec<_>>() {
        w.lab_ice(0.9);
        put(&mut w, from);
        for _ in 0..3 { w.step(&Input::default()); }
        w.lab_ice(0.);
        let mut by: Vec<_> = shores.clone();
        by.sort_by(|a, b| (a.0 - from.0).hypot(a.1 - from.1).total_cmp(&(b.0 - from.0).hypot(b.1 - from.1)));
        // Rocks and trees stand by some of them.
        let came = by.iter().step_by(7).take(6).any(|at| (0..900).any(|_| { let i = to(&w, *at); w.step(&i); w.events.clear(); !w.wades(w.player.x, w.player.y) && w.floor.tiles[on_foot(&w)] == Tile::Floor && (w.player.x - ISLE.0).hypot(w.player.y - ISLE.1) > 4. }));
        assert!(came && w.player.lives == 9, "from {from:?} only to {:?}", (w.player.x, w.player.y));
        for _ in 0..240 { let i = to(&w, (86., 45.)); w.step(&i); }
        assert!(!is_deep(&w, on_foot(&w)), "back in the deep at {:?}", (w.player.x, w.player.y));
    }
}

#[test]
fn creatures_go_through_it_too_and_come_out_again() {
    let mut w = land();
    w.lab_ice(0.3);
    let deep = w.lake.sheets.iter().filter(|s| s.deep).max_by_key(|s| s.far).map(|s| mid(&w, s.tile)).unwrap();
    put(&mut w, (86., 60.));
    let id = w.lab_beast(MobKind::Bonehand, deep.0, deep.1);
    let mut broke = false;
    for _ in 0..3600 {
        w.player.lives = 9;
        w.player.safe_until = w.time + 1.;
        w.step(&Input::default());
        broke |= w.events.drain(..).any(|e| e.kind == Ev::IceBreaks);
        let m = w.mobs.iter_mut().find(|m| m.id == id).expect("it is there");
        if matches!(m.mode, Mode::Sleep | Mode::Idle) { m.set(Mode::Chase); m.timer = 6.; }
        if broke && w.floor.tile(m.x, m.y) != Tile::Water { return; }
    }
    let m = w.mobs.iter().find(|m| m.id == id).unwrap();
    panic!("broke {broke}, still at {:?}", (m.x, m.y));
}

#[test]
fn ice_comes_from_the_shore_and_goes_with_the_thaw() {
    let mut w = World::lab_glade(3, FROST);
    let run = |w: &mut World, secs: usize| for _ in 0..secs * 60 { w.step(&Input::default()); w.events.clear(); };
    let by = |w: &World, inner: bool| { let far = w.lake.sheets.iter().map(|s| s.far).max().unwrap(); let all: Vec<f32> = w.lake.sheets.iter().filter(|s| if inner { s.far == far } else { s.far == 0 }).map(|s| s.thick).collect(); all.iter().sum::<f32>() / all.len() as f32 };
    run(&mut w, 60);
    assert!(by(&w, false) > by(&w, true) && by(&w, false) > 0.1, "{} by the shore, {} in the middle", by(&w, false), by(&w, true));
    run(&mut w, 240);
    assert!(carries(by(&w, true)) > 950., "five minutes of hard frost carry a man: {}", by(&w, true));
    w.sky.fix(Some(MILD));
    run(&mut w, 300);
    assert!(w.lake.sheets.iter().all(|s| s.thick == 0.), "{}", by(&w, true));
}

/// Nobody has seen the winter's nights, and the lake has had them all the same.
#[test]
fn the_lake_is_frozen_for_whoever_comes_up_in_winter() {
    let ice = |seed: u32, year: f32| { let mut w = World::lab_land(seed); w.sky.fix(None); w.lab_year(year); w.lab_land_again(); w.lake.sheets.iter().map(|s| s.thick).sum::<f32>() / w.lake.sheets.len() as f32 };
    let mut winter = vec![];
    for seed in 1..9 { for k in 0..4 { winter.push(ice(seed, 2.85 + 0.1 * k as f32)); } assert_eq!(ice(seed, 1.), 0., "in summer"); }
    let bears = winter.iter().filter(|t| carries(**t) > 950.).count();
    println!("{winter:.2?}");
    assert!(bears * 4 > winter.len(), "on {bears} of {} days in winter one can go over it: {winter:.2?}", winter.len());
}

#[test]
fn one_slides_on_ice_and_on_glaze_and_not_on_a_trodden_way() {
    let coasts = |packed: u8, ice: bool| {
        let mut w = World::lab_glade(3, FROST);
        w.lab_ice(if ice { 0.9 } else { 0. });
        let at = if ice { (POND.0 - 3., POND.1) } else { (20.5, 33.5) };
        for c in &mut w.snow.cells { (c.deep, c.packed) = (60, packed); }
        put(&mut w, at);
        for _ in 0..40 { w.step(&Input { mx: 1., sprint: true, ..Default::default() }); }
        let from = w.player.x;
        for _ in 0..60 { w.step(&Input::default()); }
        w.player.x - from
    };
    let (trodden, glaze, ice) = (coasts(170, false), coasts(255, false), coasts(0, true));
    assert!(glaze > trodden * 2.5 && ice > trodden * 2.5, "trodden {trodden}, glaze {glaze}, ice {ice}");
}

/// The bomb makes a hole at once, and a blade cuts one with some work.
#[test]
fn a_hole_can_be_cut() {
    let mut w = World::lab_glade(3, FROST);
    w.lab_ice(0.5);
    put(&mut w, (POND.0 - 6.5, POND.1));
    w.lab_bomb(POND.0, POND.1);
    // In such a frost a new skin is over it soon.
    assert!((0..240).any(|_| { w.step(&Input::default()); !w.frozen_over(POND.0, POND.1) }));
}

/// The short way round, which only looks at the lake, comes to what a look at everything comes to.
#[test]
fn the_ways_over_the_lake_are_those_of_the_whole_land() {
    let mut w = land();
    w.step(&Input::default());
    for (ice, at) in [(0.9, ISLE), (0., ISLE), (0.9, (86., 60.)), (0., (86., 60.))] {
        put(&mut w, at);
        w.lab_ice(ice);
        for _ in 0..3 { w.step(&Input::default()); }
        let short: Vec<bool> = w.lab_ways();
        w.lab_relaid();
        w.step(&Input::default());
        assert_eq!(short, w.lab_ways(), "ice {ice}, somebody at {at:?}");
    }
}

/// Whoever is about to go through sees it before them, and not only under their own feet.
#[test]
fn a_crack_runs_on_into_the_ice_round_it() {
    let mut w = land();
    put(&mut w, (86., 45.));
    w.lab_ice(0.46);
    let own = w.floor.idx(w.player.x, w.player.y);
    for _ in 0..60 { w.step(&Input::default()); }
    let at = |i: usize| w.lake.sheet(i).map_or(0., |s| s.cracked);
    assert!(at(own) > 0. && at(own + 1) > 0. && at(own + 1) < at(own), "{} and {}", at(own), at(own + 1));
    assert_eq!(at(own + 3), 0.);
}
