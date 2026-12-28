//! What hangs in the air: where it goes and where it cannot, what it does to whoever breathes it or looks through it, and
//! what happens when a flame gets to it.

use gem_core::made::Made;
use gem_core::map::*;
use gem_core::smoke::{HANGS, KINDS, breathes, kind_of};
use gem_core::tuning::gas::*;
use gem_core::*;
use gem_matter::{Figure, Meet, Stuff, bank::meet};

fn room() -> World { let mut w = World::lab(5); w.mobs.clear(); stand(&mut w, 9.5, 9.5); w }
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
/// The same with no flame in it but what the test brings.
fn dark(w: &mut World) { for t in w.floor.things.iter_mut().filter(|t| is_alight(t)) { if t.kind == ThingKind::Torch { t.gone = true; } else { t.on = false; } } }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn all(w: &World, s: Stuff) -> f32 { let k = kind_of(s).unwrap(); (0..w.floor.tiles.len()).map(|i| w.smoke.of_kind(k, i)).sum() }
fn over(w: &World, s: Stuff, x: f32, y: f32) -> f32 { w.smoke.of_kind(kind_of(s).unwrap(), w.floor.idx(x, y)) }
fn saw(w: &World, e: Ev) -> usize { w.events.iter().filter(|x| x.kind == e).count() }
fn put(w: &mut World, s: Stuff, x: f32, y: f32, much: f32, each: f32) { w.lab_gas(s, x, y, much, each); }
/// Every tile that air gets to from here, as the doors stand now.
fn reached(w: &World, x: f32, y: f32) -> Vec<bool> {
    let (f, airy) = (&w.floor, |i: usize| w.floor.tiles[i].open() && w.floor.flags[i] & OPAQUE == 0);
    let (mut seen, mut q) = (vec![false; f.tiles.len()], vec![f.idx(x, y)]);
    seen[q[0]] = true;
    while let Some(i) = q.pop() { for d in [1, -1, f.w, -f.w] { let n = (i as i32 + d) as usize; if !seen[n] && airy(n) { seen[n] = true; q.push(n); } } }
    seen
}
fn outside(w: &World, s: Stuff, inside: &[bool]) -> f32 { let k = kind_of(s).unwrap(); (0..inside.len()).filter(|i| !inside[*i]).map(|i| w.smoke.of_kind(k, i)).sum() }

/// The list is by hand, for the order of it. The bank has the last word.
#[test]
fn whatever_the_bank_lets_hang_in_the_air_is_in_the_field() {
    assert!(Stuff::ALL.iter().all(|s| s.row().airs.is_some() == HANGS.contains(s)));
    let lungs: Vec<Figure> = Figure::ALL.iter().copied().filter(|f| breathes(*f)).collect();
    println!("GAS breathes: {lungs:?}");
    assert!([Figure::Rat, Figure::Stoat, Figure::Cutpurse].iter().all(|f| lungs.contains(f)) && ![Figure::Bonehand, Figure::Ironhand, Figure::Warden, Figure::Husk, Figure::Pillar].iter().any(|f| lungs.contains(f)));
}

#[test]
fn a_scene_keeps_its_air_and_a_rubbed_out_place_has_none() {
    let mut w = room();
    for (s, x) in HANGS.into_iter().zip([4.5, 6.5, 8.5, 10.5, 12.5, 14.5]) { put(&mut w, s, x, 5.5, 4., 0.8); }
    let text = w.lab_text(5, scene::Place::Own);
    let (v, ..) = World::lab_read(&text).unwrap();
    v.audit().unwrap();
    for s in HANGS { assert!((all(&v, s) - all(&w, s)).abs() < 0.15, "{s:?}: {} and {}", all(&v, s), all(&w, s)); }
    assert_eq!(v.lab_text(5, scene::Place::Own), text);
    // Foul air that has gone off is not back again in a copy.
    let mut w = World::lab_room(100, Made::Sump);
    let (x, y, _) = lie(&w);
    w.lab_light(x, y);
    for _ in 0..240 { w.step(&Input::default()); }
    let (v, ..) = World::lab_read(&w.lab_text(100, scene::Place::Made(Made::Sump))).unwrap();
    assert!(all(&v, Stuff::Damp) <= all(&w, Stuff::Damp) + 0.1);
}

#[test]
fn what_others_put_in_and_take_out_is_in_the_books() {
    let mut w = room();
    assert!((w.air_add(Stuff::Water, 9.5, 6.5, 2.5) - 2.5).abs() < 1e-4 && w.air_add(Stuff::Iron, 9.5, 6.5, 1.) == 0.);
    assert!(w.air_of(Stuff::Water, 9.5, 6.5) == 1. && w.air_of_at(Stuff::Water, 9.5, 6.5, 0.7) == 1.);
    assert!((w.air_take(Stuff::Water, 9.5, 6.5, 0.4) - 0.4).abs() < 1e-5);
    // There is less of it now, and what is left keeps off the floor.
    assert!(w.air_of_at(Stuff::Water, 9.5, 6.5, 0.) < 0.1 && w.air_spent(9.5, 6.5) > 0.5);
    assert!((w.air_take(Stuff::Water, 9.5, 6.5, 5.) - 0.6).abs() < 1e-5 && w.air_take(Stuff::Water, 9.5, 6.5, 5.) == 0.);
    assert!((all(&w, Stuff::Water) - 1.5).abs() < 1e-4);
    w.audit().unwrap();
}

#[test]
fn a_shut_door_stops_it_and_an_open_one_does_not() {
    for s in HANGS {
        let mut w = World::lab_door(7, Biome::Timber);
        dark(&mut w);
        let (x, y) = (w.player.x, w.player.y);
        let i = (0..w.floor.doors.len()).min_by(|a, b| { let far = |i: usize| { let c = w.floor.doors[i].center(); (c.0 - x).hypot(c.1 - y) }; far(*a).total_cmp(&far(*b)) }).unwrap();
        // From a wall's thickness off, somebody would only have to walk up to it.
        let inside = reached(&w, x, y);
        for _ in 0..12 { put(&mut w, s, x, y, 12., 1.); wait(&mut w, 0.5); }
        assert!(w.floor.doors[i].open == 0. && outside(&w, s, &inside) == 0., "{s:?} through a shut door");
        let c = w.floor.doors[i].center();
        let k = 1.1 / (c.0 - x).hypot(c.1 - y);
        stand(&mut w, c.0 + (x - c.0) * k, c.1 + (y - c.1) * k);
        for _ in 0..12 { put(&mut w, s, x, y, 12., 1.); wait(&mut w, 0.5); }
        assert!(outside(&w, s, &inside) > 0.2, "{s:?} through an open door: {}", outside(&w, s, &inside));
        // It shuts again, and what was in the doorway does not stay there.
        stand(&mut w, x, y);
        wait(&mut w, 1.5);
        assert!(w.floor.doors[i].open == 0. && w.floor.doors[i].tiles().all(|t| over(&w, s, t.0 as f32 + 0.5, t.1 as f32 + 0.5) == 0.), "{s:?} in the doorway");
    }
}

#[test]
fn a_wall_stops_it_until_it_comes_down() {
    let mut w = World::lab_weak(3);
    let (x, y, a) = (w.player.x, w.player.y, w.player.face);
    let inside = reached(&w, x, y);
    for _ in 0..8 { put(&mut w, Stuff::Water, x, y, 9., 1.); wait(&mut w, 0.5); }
    let walls = w.floor.opened.len();
    assert_eq!(outside(&w, Stuff::Water, &inside), 0.);
    for _ in 0..6 { if w.floor.opened.len() == walls { w.lab_bomb(x + a.cos() * 0.4, y + a.sin() * 0.4); wait(&mut w, 1.5); } }
    assert!(w.floor.opened.len() > walls, "it came down");
    for _ in 0..8 { put(&mut w, Stuff::Water, x, y, 9., 1.); wait(&mut w, 0.5); }
    let gap = w.floor.opened[walls] as i32;
    assert!(over(&w, Stuff::Water, (gap % w.floor.w) as f32 + 0.5, (gap / w.floor.w) as f32 + 0.5) > 0.01, "it goes through the gap");
}

/// `World::audit` holds the books on every step of all the tests here. This is that they say something.
#[test]
fn what_came_is_there_or_is_gone_and_in_the_end_all_of_it_is_gone() {
    let mut w = room();
    for s in HANGS { put(&mut w, s, 9.5, 6.5, 5., 0.9); }
    let had = w.smoke.came;
    assert!(had.iter().all(|c| (c - 5.).abs() < 1e-3), "{had:?}");
    wait(&mut w, 5.);
    for k in 0..KINDS { assert!(w.smoke.lost[k] > 0. && w.smoke.lost[k] < 5., "{:?}", w.smoke.lost); }
    for _ in 0..12 { wait(&mut w, 60.); }
    assert!(!w.smoke.any && w.smoke.tiles().is_empty(), "{:?} of {:?}", w.smoke.lost, w.smoke.came);
}

#[test]
fn there_is_never_more_of_it_than_can_be_looked_after() {
    let f = Floor::generate(77, 3, Options::default());
    let mut w = World::lab_on(f);
    w.mobs.clear();
    let open: Vec<(f32, f32)> = (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i].open() && w.floor.flags[*i] & OPAQUE == 0).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).collect();
    assert!(open.len() > TILES_MAX);
    for (n, p) in open.iter().enumerate() { put(&mut w, Stuff::Ash, p.0, p.1, 0.2 + 0.7 * (n % 7) as f32 / 7., 1.); if n % 60 == 59 { w.step(&Input::default()); w.step(&Input::default()); w.step(&Input::default()); w.step(&Input::default()); w.step(&Input::default()); w.step(&Input::default()); } }
    wait(&mut w, 0.2);
    assert!(w.smoke.tiles().len() <= TILES_MAX && w.smoke.tiles().len() > TILES_MAX / 2, "{}", w.smoke.tiles().len());
}

/// Many pour at once, before the thinnest are cleared away.
#[test]
fn however_many_pour_at_once_there_is_never_more_than_that() {
    let mut w = World::lab_on(Floor::generate(77, 3, Options::default()));
    w.mobs.clear();
    let open: Vec<(f32, f32)> = (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i].open() && w.floor.flags[*i] & OPAQUE == 0).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).collect();
    assert!(open.len() > TILES_MAX + POURS_OVER);
    for p in &open { w.air_add(Stuff::Ash, p.0, p.1, 0.1); }
    assert_eq!(w.smoke.tiles().len(), TILES_MAX + POURS_OVER);
    w.audit().unwrap();
    // The thickest is what is kept.
    let last = open[open.len() - 1];
    w.air_add(Stuff::Water, last.0, last.1, 0.9);
    assert!(w.air_of(Stuff::Water, last.0, last.1) > 0.8);
    w.audit().unwrap();
}

/// Whether somebody across the room has seen the player yet, in so many seconds.
fn seen(w: &World) -> bool { !w.air_hides((w.player.x, w.player.y, w.player.z + 1.25), (9.5, 3.5, w.floor.ground_at(9.5, 3.5) + 1.2)) }
#[test]
fn steam_hides_and_then_it_does_not() {
    let mut w = room();
    assert!(seen(&w));
    // Three burning tiles between the two, and water on them.
    for x in [8.5, 9.5, 10.5] { for _ in 0..2 { w.lab_pour(Stuff::Oil, x, 6.5); } w.lab_light(x, 6.5); }
    wait(&mut w, 1.5);
    assert!(seen(&w), "over a fire they can see: {}", over(&w, Stuff::Ash, 9.5, 6.5));
    for x in [8.5, 9.5, 10.5] { for _ in 0..3 { w.lab_pour(Stuff::Water, x, 6.5); } }
    let mut hid = 0.;
    for _ in 0..120 { wait(&mut w, 0.1); if !seen(&w) { hid += 0.1; } }
    println!("GAS hidden for {hid} s");
    // Six tiles off, and the room is wide: by then three fifths of the light get through again, in the picture too.
    assert!(hid > 0.3 && hid < 10., "{hid}");
    assert!(seen(&w));
}
#[test]
fn a_guard_in_a_chase_loses_whoever_goes_into_the_steam() {
    let far = |steam: bool| {
        let mut w = room();
        stand(&mut w, 9.5, 11.);
        let g = w.lab_guard(9.5, 3.5, false);
        let m = w.mobs.iter_mut().find(|m| m.id == g).unwrap();
        m.set(Mode::Chase);
        m.timer = 0.4;
        if steam { put(&mut w, Stuff::Water, 9.5, 7.5, 40., 1.); }
        let mut lost = false;
        for _ in 0..60 { w.player.lives = 9; w.step(&Input::default()); lost |= w.mobs.iter().any(|m| !matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack)); }
        lost
    };
    assert!(!far(false) && far(true));
}

/// And smoke is under the ceiling: what runs about on the floor is below it.
#[test]
fn only_what_breathes_minds_it() {
    for s in [Stuff::Ash, Stuff::Fungus, Stuff::Damp] {
        let mut w = room();
        w.lab_guard(8.5, 6.5, false);
        w.lab_beast(MobKind::Cutpurse, 10.5, 6.5);
        w.lab_beast(MobKind::Stoat, 9.5, 5.5);
        for m in &mut w.mobs { m.gone = false; }
        let mut coughs = vec![];
        for _ in 0..6 {
            put(&mut w, s, 9.5, 6.5, 30., 1.);
            for (m, p) in w.mobs.iter_mut().zip([(8.5, 6.5), (10.5, 6.5), (9.5, 5.5)]) { (m.x, m.y) = p; m.gone = false; m.set(Mode::Idle); }
            wait(&mut w, 1.);
            coughs.extend(w.events.drain(..).filter(|e| e.kind == Ev::Cough).map(|e| e.mob));
        }
        assert!(coughs.contains(&Some(MobKind::Cutpurse)) && coughs.contains(&Some(MobKind::Stoat)) == (s != Stuff::Ash) && !coughs.contains(&Some(MobKind::Bonehand)), "{s:?}: {coughs:?}");
    }
}
/// The worst air there is, for half a minute: a cough now and then, and between two of them there is time to act.
#[test]
fn bad_air_slows_the_player_and_never_holds_them() {
    let mut w = room();
    let (mut coughs, mut mired) = (0, 0);
    for _ in 0..1800 {
        if w.time % 1. < 0.02 { put(&mut w, Stuff::Fungus, 9.5, 9.5, 20., 1.); }
        w.player.lives = 9;
        w.step(&Input::default());
        coughs += w.events.drain(..).filter(|e| e.kind == Ev::Cough && e.n == 1.).count();
        mired += (w.player.mire_until > w.time) as i32;
    }
    assert!((5..=11).contains(&coughs) && mired < 900, "{coughs} coughs, slowed for {mired} steps of 1800");
    assert!(w.player.lives == 9);
}
#[test]
fn thick_fresh_steam_scalds_and_thin_steam_does_not() {
    let hurt = |much: f32, on: bool| {
        let mut w = room();
        wait(&mut w, 1.6);
        for _ in 0..90 { if on { put(&mut w, Stuff::Water, 9.5, 9.5, much, 1.); } w.step(&Input::default()); }
        w.stats.lives_lost
    };
    assert!(hurt(9., true) > 0 && hurt(0.004, true) == 0);
    // One fire put out beside you is not that.
    let mut w = room();
    w.lab_pour(Stuff::Oil, 10.5, 9.5);
    w.lab_light(10.5, 9.5);
    wait(&mut w, 1.);
    let had = w.stats.lives_lost;
    w.lab_pour(Stuff::Water, 10.5, 9.5);
    for _ in 0..120 { w.step(&Input::default()); }
    assert_eq!(w.stats.lives_lost, had);
}

/// A pit three tiles wide in the middle of the lab.
fn pit() -> World { let mut w = room(); for y in 5..8 { for x in 8..11 { let i = w.floor.idx(x as f32 + 0.5, y as f32 + 0.5); w.floor.ground[i] = -0.25; } } w }
#[test]
fn foul_air_lies_in_the_low() {
    let mut w = pit();
    put(&mut w, Stuff::Damp, 9.5, 6.5, 6., 0.7);
    let mut flat = room();
    put(&mut flat, Stuff::Damp, 9.5, 6.5, 6., 0.7);
    for w in [&mut w, &mut flat] { dark(w); wait(w, 25.); }
    // The bank says how long it lasts, and its edges do not eat it before.
    assert!(all(&flat, Stuff::Damp) > 4.5, "{}", all(&flat, Stuff::Damp));
    let share = |w: &World| (0..9).map(|k| over(w, Stuff::Damp, 8.5 + (k % 3) as f32, 5.5 + (k / 3) as f32)).sum::<f32>() / all(w, Stuff::Damp);
    println!("GAS in the pit {} on the flat {}", share(&w), share(&flat));
    assert!(share(&w) > share(&flat) * 1.5);
}

#[test]
fn it_goes_off_once_and_all_of_it() {
    let mut w = room();
    stand(&mut w, 3., 11.);
    put(&mut w, Stuff::Damp, 9.5, 6.5, 14., 0.8);
    let far: Vec<(f32, f32)> = (0..w.floor.tiles.len()).filter(|i| w.smoke.of_kind(4, *i) > 0.).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).collect();
    let n = far.len();
    w.lab_light(9.5, 6.5);
    let (mut when, mut most) = (vec![0; far.len()], 0);
    for k in 1..240 {
        w.step(&Input::default());
        w.audit().unwrap();
        most = most.max(w.fires.len());
        for (t, p) in when.iter_mut().zip(&far) { if *t == 0 && w.fires.iter().any(|f| (f.x, f.y) == (p.0 as i32, p.1 as i32)) { *t = k; } }
    }
    let flashes: Vec<f32> = w.events.iter().filter(|e| e.kind == Ev::Flash).map(|e| e.n).collect();
    assert_eq!(flashes.len(), 1, "{flashes:?}");
    assert!(flashes[0] >= n as f32 && flashes[0] < n as f32 * 2. + 4. && all(&w, Stuff::Damp) == 0.);
    let last = *when.iter().max().unwrap();
    println!("GAS {n} tiles, the last after {last} steps, {most} fires at once");
    assert!(last > 6 && last < 90, "a wave, and soon over: {when:?}");
    wait(&mut w, 5.);
    assert!(w.fires.is_empty(), "with nothing else to burn it is over");
    // Steam wets it down.
    let mut w = room();
    put(&mut w, Stuff::Damp, 9.5, 6.5, 3., 0.4);
    put(&mut w, Stuff::Water, 9.5, 6.5, 30., 1.);
    w.lab_light(9.5, 6.5);
    wait(&mut w, 0.5);
    assert_eq!(saw(&w, Ev::Flash), 0);
}
/// It lies there and is no fire, but it is as hot as one.
#[test]
fn a_hot_chip_sets_off_air_that_burns_and_a_cold_one_does_not() {
    for (heat, goes) in [(0.7, true), (0.2, false)] {
        let mut w = room();
        dark(&mut w);
        stand(&mut w, 3., 11.);
        put(&mut w, Stuff::Damp, 9.5, 6.5, 8., 0.8);
        let mut g = w.grain_for_tools(Stuff::Stone);
        (g.x, g.y, g.h, g.heat) = (9.5, 6.5, 0.1, heat);
        w.grains.push(g);
        wait(&mut w, 0.5);
        assert_eq!(saw(&w, Ev::Flash) > 0, goes, "a chip with {heat} of heat in it");
    }
}
#[test]
fn it_throws_and_burns_who_stands_in_it_and_is_learnt_by_seeing_it() {
    let mut w = room();
    w.lab_guard(10.5, 6.5, false);
    let hp = w.mobs[0].hp;
    w.mobs[0].set(Mode::Stagger);
    w.mobs[0].timer = 9.;
    let mut l = learn::Learnt::default();
    put(&mut w, Stuff::Damp, 9.5, 6.5, 8., 0.8);
    for _ in 0..30 { w.step(&Input::default()); l.watch(&w); }
    assert!(l.stuffs.contains(&Stuff::Damp) && l.met.is_empty());
    let x = w.mobs[0].x;
    w.lab_light(9.5, 6.5);
    for _ in 0..30 { w.step(&Input::default()); l.watch(&w); }
    assert!(w.mobs[0].hp < hp && w.mobs[0].x > x && w.mobs[0].body.hot > 0, "{} of {hp}, {} from {x}, {}", w.mobs[0].hp, w.mobs[0].x, w.mobs[0].body.hot);
    assert!(meet(Stuff::Damp, Stuff::Ember) == Some((Meet::Flash, true)) && l.met.contains(&(Stuff::Damp, Stuff::Ember)));
}
/// Whatever takes fire may go. What a floor cannot be finished without may not.
#[test]
fn it_never_takes_what_a_floor_needs() {
    for seed in gem_asked::seeds(12) {
        let mut w = World::lab_on(Floor::generate(seed * 91 + 4, 2, Options::default()));
        w.mobs.clear();
        w.player.safe_until = f32::MAX;
        let needs = |w: &World| w.floor.things.iter().filter(|t| !t.gone && matches!(t.kind, ThingKind::Gem | ThingKind::Key | ThingKind::Chest | ThingKind::Stairs | ThingKind::Plate | ThingKind::Plinth | ThingKind::Font | ThingKind::Shopkeeper)).count();
        let had = needs(&w);
        for i in 0..w.floor.things.len() { let t = &w.floor.things[i]; if matches!(t.kind, ThingKind::Gem | ThingKind::Key | ThingKind::Chest) { let (x, y) = (t.x, t.y); put(&mut w, Stuff::Damp, x, y, 6., 0.9); w.lab_light(x, y); } }
        for _ in 0..600 { w.step(&Input::default()); }
        assert!(saw(&w, Ev::Flash) > 0);
        assert_eq!(needs(&w), had, "seed {seed}");
    }
}

#[test]
fn a_whole_lantern_is_safe_and_a_cracked_one_is_told_of_first() {
    for cracked in [false, true] {
        let mut w = room();
        dark(&mut w);
        w.lab_gear(0., false, cracked);
        w.player.lamp_up = true;
        let (mut told, mut went) = (None, None);
        for k in 0..900 {
            if k % 60 == 0 { put(&mut w, Stuff::Damp, 9.5, 9.5, 8., 0.8); }
            w.player.lives = 9;
            w.step(&Input::default());
            if w.notice.contains("glass is cracked. Lower") && told.is_none() { told = Some(k); }
            if saw(&w, Ev::Flash) > 0 { went = Some(k); break; }
        }
        if cracked { let (t, f) = (told.expect("it is said"), went.expect("and then it goes")); assert!(f - t >= (WARNED * 60.) as i32, "{t} {f}"); } else { assert!(went.is_none() && told.is_none()); }
    }
    // Lowered, it does nothing.
    let mut w = room();
    dark(&mut w);
    w.lab_gear(0., false, true);
    w.player.lamp_up = false;
    for _ in 0..10 { put(&mut w, Stuff::Damp, 9.5, 9.5, 8., 0.8); w.player.lamp_up = false; wait(&mut w, 0.5); }
    assert_eq!(saw(&w, Ev::Flash), 0);
}

#[test]
fn whoever_breathes_goes_round_it() {
    let mut w = room();
    w.lab_beast(MobKind::Stoat, 5.5, 6.5);
    w.lab_guard(5.5, 8.5, false);
    put(&mut w, Stuff::Fungus, 9.5, 6.5, 6., 0.9);
    let of = |w: &World, k: MobKind| w.dreads(w.mobs.iter().find(|m| m.kind == k).unwrap(), 9.5, 6.5);
    assert!(of(&w, MobKind::Stoat) && !of(&w, MobKind::Bonehand));
    assert!(!w.dreads(&w.mobs[0], 14.5, 10.5));
}

#[test]
fn burning_poison_gives_its_fumes_and_what_does_not_hang_gives_none() {
    let mut w = room();
    for _ in 0..3 { w.lab_pour(Stuff::Venom, 9.5, 6.5); }
    w.lab_light(9.5, 6.5);
    wait(&mut w, 2.);
    assert!(all(&w, Stuff::Venom) > 0.3 && all(&w, Stuff::Ash) > 0.3);
    let mut w = room();
    for _ in 0..3 { w.lab_pour(Stuff::Oil, 9.5, 6.5); }
    w.lab_light(9.5, 6.5);
    wait(&mut w, 2.);
    assert!(all(&w, Stuff::Venom) == 0. && all(&w, Stuff::Ash) > 0.3);
}

/// As ill as there is venom in that air, whoever has flesh, and nobody else.
#[test]
fn fumes_make_ill_by_how_much_there_is_of_them() {
    let ill = |much: f32| {
        let mut w = room();
        dark(&mut w);
        w.lab_beast(MobKind::Rat, 5.5, 6.5);
        w.lab_beast(MobKind::Bonehand, 13.5, 6.5);
        for _ in 0..30 {
            // Held where they are, in air that is kept as it was: this is about lungs and not about legs.
            for (m, x) in w.mobs.iter_mut().zip([5.5, 13.5]) { (m.x, m.y, m.hp) = (x, 6.5, m.max_hp); }
            stand(&mut w, 9.5, 9.5);
            for (x, y) in [(5.5, 6.5), (13.5, 6.5), (9.5, 9.5)] { let is = w.air_of(Stuff::Venom, x, y); w.air_take(Stuff::Venom, x, y, is); w.lab_gas(Stuff::Venom, x, y, much, much); }
            wait(&mut w, 0.1);
        }
        (w.player.ill, w.mobs[0].body.ill, w.mobs[1].body.ill)
    };
    let (none, thin, thick) = (ill(0.), ill(0.5), ill(1.));
    println!("GAS ill: {none:?} {thin:?} {thick:?}");
    assert_eq!(none, (0., 0., 0.));
    assert!(thin.0 > 0. && thin.1 > 0. && thick.0 > thin.0 * 1.3 && thick.1 > thin.1 * 1.3, "{thin:?} {thick:?}");
    assert!(thick.2 == 0., "bones breathe nothing");
}

/// All the poison there is, in cells: on the floor, on its way there, in the air and in bodies.
fn poison(w: &World) -> f32 {
    let floor: f32 = w.pools.cells.iter().map(|c| if c.stuff == Stuff::Venom { c.deep } else { 0. } + c.under.filter(|u| u.0 == Stuff::Venom).map_or(0., |u| u.1)).sum();
    let drops = w.grains.iter().filter(|g| g.stuff == Stuff::Venom).count() as f32 * tuning::wet::DROP;
    floor + drops + all(w, Stuff::Venom) * HOLDS + w.mobs.iter().map(|m| m.body.ill).sum::<f32>() + w.player.ill
}
/// Poison is never made: what goes up is gone from the floor, and what is breathed in is gone from the air.
#[test]
fn fumes_are_no_more_than_what_burnt_and_a_breath_takes_them_out() {
    let mut w = room();
    dark(&mut w);
    for (x, y) in [(9.5, 6.5), (8.5, 6.5), (10.5, 6.5), (9.5, 5.5)] { for _ in 0..3 { w.lab_pour(Stuff::Venom, x, y); } }
    let poured = poison(&w);
    assert!(poured > 3., "{poured}");
    // Rats: nothing that carries any of its own.
    for k in 0..12 { w.lab_beast(MobKind::Rat, 6.5 + (k % 6) as f32 * 1.2, if k < 6 { 4.5 } else { 8.5 }); }
    w.lab_light(9.5, 6.5);
    let (mut air, mut bodies, mut was) = (0f32, 0f32, poured);
    for k in 0..60 * 30 {
        for m in &mut w.mobs { m.hp = m.max_hp; }
        w.player.lives = 9;
        w.step(&Input::default());
        w.audit().unwrap();
        let now = poison(&w);
        assert!(now <= was + 2e-3, "step {k}: {was} and then {now}");
        (was, air, bodies) = (now, air.max(all(&w, Stuff::Venom)), bodies.max(w.mobs.iter().map(|m| m.body.ill).sum::<f32>()));
    }
    println!("GAS {poured} cells of poison burnt among twelve: at the most {air} tilefuls in the air and {bodies} cells in them, {was} left after 30 s");
    assert!(air > 0.5 && bodies > 0.5, "a cloud matters: {air} {bodies}");
}
/// One pair of lungs in a small shut room: seconds until half of what was in the air is gone.
#[test]
fn one_who_breathes_clears_a_small_room_in_minutes() {
    let half = |s: Stuff, breathes: bool| {
        let mut w = room();
        dark(&mut w);
        // Five tiles by five, and stone all round.
        for y in 3..=9 { for x in 6..=12 { if x == 6 || x == 12 || y == 3 || y == 9 { let i = w.floor.idx(x as f32 + 0.5, y as f32 + 0.5); (w.floor.tiles[i], w.floor.flags[i]) = (Tile::Wall, SOLID | OPAQUE); } } }
        stand(&mut w, 15.5, 10.5);
        if breathes { w.lab_beast(MobKind::Rat, 9.5, 6.5); }
        for y in 4..9 { for x in 7..12 { put(&mut w, s, x as f32 + 0.5, y as f32 + 0.5, 0.6, 0.6); } }
        let had = all(&w, s);
        assert!((had - 15.).abs() < 0.1, "{had}");
        for k in 1..60 * 400 {
            for m in &mut w.mobs { (m.x, m.y, m.hp) = (9.5, 6.5, m.max_hp); }
            w.player.lives = 9;
            w.step(&Input::default());
            if all(&w, s) <= had / 2. { return k as f32 / 60.; }
        }
        panic!("{s:?} never gets less");
    };
    for s in [Stuff::Venom, Stuff::Damp] {
        let (without, with) = (half(s, false), half(s, true));
        // What the breath alone would take, if there were no cracks.
        let alone = 1. / (1. / with - 1. / without);
        println!("GAS {s:?}: half of it is gone in {without} s, with one who breathes in {with} s; by the breath alone in {alone} s");
        assert!(with < without && (60. ..1800.).contains(&alone), "{s:?}: {without} {with} {alone}");
    }
}
/// What hangs in the air decides how a run goes on, so the tape has it: where it is, and not in what order it came there.
#[test]
fn the_tape_knows_what_is_in_the_air() {
    let sums = |w: &World| gem_core::tape::sums(w);
    let (a, mut b, mut c) = (room(), room(), room());
    assert!(sums(&a) == sums(&b));
    put(&mut b, Stuff::Damp, 9.5, 6.5, 0.4, 1.);
    let other: Vec<_> = sums(&a).into_iter().zip(sums(&b)).filter(|(a, b)| a != b).map(|(a, _)| a.0).collect();
    assert_eq!(other, ["air"]);
    put(&mut c, Stuff::Damp, 9.5, 6.5, 0.4, 1.);
    for w in [&mut b, &mut c] { put(w, Stuff::Venom, 5.5, 6.5, 2., 0.8); wait(w, 3.); }
    assert!(sums(&b) == sums(&c));
    // The order in which tiles got it is nothing to anybody.
    let (mut d, mut e) = (room(), room());
    for x in [5.5, 9.5] { put(&mut d, Stuff::Damp, x, 6.5, 0.4, 1.); }
    for x in [9.5, 5.5] { put(&mut e, Stuff::Damp, x, 6.5, 0.4, 1.); }
    assert!(sums(&d) == sums(&e));
}

// ---------------------------------------------------------------- the room
fn sumps() -> Vec<World> { gem_asked::seeds(24).map(|s| World::lab_room(s * 100, Made::Sump)).collect() }
fn lie(w: &World) -> (f32, f32, usize) { let m = w.floor.made.iter().find(|m| m.what == Made::Sump).unwrap(); (m.lies[0].x, m.lies[0].y, m.room) }
/// Whether a wall that is only cracked is there. It is no way in, and tells nobody of what is behind it.
fn cracked(w: &World, i: usize) -> bool { w.floor.doors.get(w.floor.door_at[i] as usize).is_some_and(|d| d.kind == DoorKind::Crack) }
/// Free floor of the room `d` from its middle, in sight of it.
fn before(w: &World, d: f32) -> Option<(f32, f32)> { let (x, y, r) = lie(w); (0..64).map(|k| k as f32 * 0.0982).map(|a| (x + a.cos() * d, y + a.sin() * d)).find(|p| { let i = w.floor.idx(p.0, p.1); w.floor.room_at[i] == r as i16 && w.floor.flags[i] & SOLID == 0 && nav::clear(&w.floor, p.0, p.1, x, y, true) }) }

#[test]
fn the_sump_does_not_go_off_by_itself() {
    for (n, mut w) in sumps().into_iter().enumerate() {
        let (x, y, r) = lie(&w);
        let had = all(&w, Stuff::Damp);
        assert!((had - SUMP).abs() < 0.5, "{n}: {had}");
        assert!(w.floor.things.iter().any(|t| t.room == r && is_alight(t) && (t.x - x).hypot(t.y - y) < 8.), "{n}: a flame near enough to matter");
        w.mobs.clear();
        // Nobody has been: it lies as it was left.
        w.floor.rooms[r].visited = false;
        let away = w.floor.start;
        stand(&mut w, away.0, away.1);
        if w.floor.room_of(away.0, away.1) != r as i32 { wait(&mut w, 60.); assert!((all(&w, Stuff::Damp) - had).abs() < 1e-3 && over(&w, Stuff::Damp, x, y) > 0.5, "{n}"); }
        w.floor.rooms[r].visited = true;
        for _ in 0..12 { wait(&mut w, 5.); if let Some(e) = w.events.iter().find(|e| e.kind == Ev::Flash) { panic!("{n}, {} seconds in, at {} {}, the air is at {x} {y}, {:?}", w.time, e.x, e.y, w.floor.things.iter().filter(|t| is_alight(t) && (t.x - e.x).hypot(t.y - e.y) < 1.5).map(|t| (t.kind, t.x, t.y, t.room == r)).collect::<Vec<_>>()); } }
        assert!(w.fires.is_empty());
    }
}
/// Many of them: gone into and left alone, and then with somebody who brings a light, or shoots. `--ignored`, for whoever changes
/// the room or the air.
#[test]
#[ignore]
fn many_sumps_left_alone_and_not() {
    let (mut alone, mut lit, mut shot, mut shots, mut n) = (vec![], 0, 0, 0, 0);
    for k in 0..220u32 {
        let seed = k * 37 + 5;
        let mut w = World::lab_room(seed, Made::Sump);
        let (x, y, r) = lie(&w);
        n += 1;
        a_hollow_to_walk_out_of(&w, seed);
        w.floor.rooms[r].visited = true;
        w.mobs.clear();
        for _ in 0..30 * 60 { w.player.lives = 9; w.step(&Input::default()); }
        if let Some(e) = w.events.iter().find(|e| e.kind == Ev::Flash) { alone.push((seed, e.x, e.y)); continue; }
        // The same room, and somebody does something.
        let mut a = w.clone();
        a.lab_light(x, y);
        for _ in 0..60 { a.step(&Input::default()); }
        lit += (saw(&a, Ev::Flash) > 0) as i32;
        let Some(p) = [5.4, 5., 4.6, 4.2].into_iter().find_map(|d| before(&w, d)) else { continue };
        shots += 1;
        stand(&mut w, p.0, p.1);
        w.equip(Weapon::Pistol);
        w.player.ready_at = 0.;
        let aim = Some((y - p.1).atan2(x - p.0));
        for k in 0..90 { w.player.lives = 9; w.step(&Input { aim, attack: k == 0, ..Default::default() }); }
        shot += (saw(&w, Ev::Flash) > 0) as i32;
    }
    println!("GAS of {n} sumps left alone for 30 s {} went off: {alone:?}; of the same rooms {lit} of {} by a light in the air, {shot} of {shots} by a shot from before it", alone.len(), n - alone.len());
    assert!(alone.is_empty() && lit == n as i32 && shot * 10 >= shots * 8);
}
/// The hollow is stairs all round, every tile of it can be left, and nothing the floor needs lies in it.
fn a_hollow_to_walk_out_of(w: &World, seed: u32) {
    let ((x, y, r), wide) = (lie(w), w.floor.w);
    let (cx, cy, out) = (x as i32, y as i32, w.floor.reachable(false));
    let mut low = 0;
    for ty in cy - 3..=cy + 3 { for tx in cx - 3..=cx + 3 {
        let i = (ty * wide + tx) as usize;
        if w.floor.room_at[i] != r as i16 || !w.floor.tiles[i].open() { continue; }
        low += (w.floor.ground[i] < 0.) as i32;
        assert!(w.floor.flags[i] & SOLID != 0 || out[i], "{seed}: no way out of {tx} {ty}");
        for j in [i - 1, i + 1, i - wide as usize, i + wide as usize] { if w.floor.tiles[j].open() { assert!((w.floor.ground[i] - w.floor.ground[j]).abs() <= STEP + 1e-4, "{seed}: too high a step at {tx} {ty}"); } }
    } }
    assert!(low >= 9, "{seed}: a hollow of {low} tiles");
    let needs = |t: &&Thing| !t.gone && matches!(t.kind, ThingKind::Gem | ThingKind::Key | ThingKind::Chest | ThingKind::Vein | ThingKind::Stairs | ThingKind::Plinth | ThingKind::Nest);
    if let Some(t) = w.floor.things.iter().filter(needs).find(|t| (t.x as i32 - cx).abs().max((t.y as i32 - cy).abs()) <= 3 && t.room == r) { panic!("{seed}: a {:?} lies in it", t.kind); }
}
/// Whoever breathes, and has nothing else to do, does not stay in it: they find their way out by themselves.
#[test]
fn whoever_breathes_gets_out_of_it() {
    let (mut longest, mut coughs) = (0f32, 0);
    for (k, mut w) in sumps().into_iter().enumerate() { dark(&mut w); w.mobs.clear(); let (x, y, _) = lie(&w); for kind in [MobKind::Rat, MobKind::Cutpurse, MobKind::Stoat] {
        let mut w = w.clone();
        let id = w.lab_beast(kind, x, y);
        for m in &mut w.mobs { m.gone = false; m.set(Mode::Wander); }
        let mut out = None;
        for s in 0..60 * 15 {
            w.player.lives = 9;
            w.events.clear();
            w.step(&Input::default());
            coughs += w.events.iter().filter(|e| e.kind == Ev::Cough && e.mob.is_some()).count();
            let Some(m) = w.mobs.iter().find(|m| m.id == id) else { panic!("{k}: a {kind:?} is gone after {s} steps: {:?}", w.events.iter().map(|e| (e.kind, e.x, e.y, e.mob)).collect::<Vec<_>>()) };
            if !w.dreads(m, m.x, m.y) { out = Some(s as f32 / 60.); break; }
        }
        longest = longest.max(out.unwrap_or_else(|| { let m = &w.mobs[0]; panic!("{k}: a {kind:?} is still in it, {:?} at {} {} of {x} {y}", m.mode, m.x, m.y) }));
    } }
    println!("GAS whoever breathes is out of it after {longest} s at the most, and {coughs} coughs in all");
    assert!(longest < 8.);
}
/// Whoever is down there walks out of the door on their own feet, and so does a guard after them.
#[test]
fn the_hollow_is_walked_out_of() {
    for (k, mut w) in sumps().into_iter().enumerate() {
        a_hollow_to_walk_out_of(&w, k as u32 * 100);
        let (x, y, r) = lie(&w);
        dark(&mut w);
        w.mobs.clear();
        // Spikes on the way kill a guard, and that is another matter than the ground.
        for t in w.floor.things.iter_mut().filter(|t| is_trap(t.kind)) { t.gone = true; }
        // The way there, from the nearest door back.
        let at = |t: (i32, i32)| (t.1 * w.floor.w + t.0) as usize;
        let first = (x as i32, y as i32);
        let (mut back, mut next, mut door) = (std::collections::HashMap::from([(first, first)]), std::collections::VecDeque::from([first]), None);
        while let Some(t) = next.pop_front() {
            // Through a door near by and on, so that whoever comes after has to come out too.
            if w.floor.room_at[at(t)] != r as i16 { door = Some(t); let (mut n, mut b) = (0, t); while back[&b] != b { b = back[&b]; n += 1; } if n > 8 { break; } }
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] { let to = (t.0 + d.0, t.1 + d.1); if !back.contains_key(&to) && !cracked(&w, at(to)) && (w.floor.tiles[at(to)].open() && w.floor.flags[at(to)] & SOLID == 0 || w.floor.door_at[at(to)] >= 0) { back.insert(to, t); next.push_back(to); } }
        }
        let door = door.unwrap_or_else(|| panic!("{k}: no way to a door"));
        let mut way = vec![door];
        while let Some(&b) = back.get(way.last().unwrap()).filter(|b| *b != way.last().unwrap()) { way.push(b); }
        way.reverse();
        stand(&mut w, x, y);
        // Beside them, where nothing stands.
        let beside = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].map(|d| (x + d.0, y + d.1)).into_iter().find(|p| { let i = w.floor.idx(p.0, p.1); w.floor.tiles[i].open() && w.floor.flags[i] & SOLID == 0 }).unwrap();
        w.lab_guard(beside.0, beside.1, false);
        // It has seen them already: this asks for its feet, not its ears.
        w.mobs[0].set(Mode::Chase);
        let id = w.mobs[0].id;
        let (from, mut came) = ((x, y), 0f32);
        for t in &way {
            let to = (t.0 as f32 + 0.5, t.1 as f32 + 0.5);
            for _ in 0..120 {
                let (dx, dy) = (to.0 - w.player.x, to.1 - w.player.y);
                let far = dx.hypot(dy);
                if far < 0.3 { break; }
                w.player.lives = 9;
                w.step(&Input { mx: dx / far, my: dy / far, ..Default::default() });
                if let Some(m) = w.mobs.iter().find(|m| m.id == id) { came = came.max((m.x - from.0).hypot(m.y - from.1)); }
            }
            assert!((w.player.x - to.0).hypot(w.player.y - to.1) < 1.2, "{k}: stuck at {} {} on the way to {to:?}", w.player.x, w.player.y);
        }
        for _ in 0..180 { w.player.lives = 9; w.step(&Input::default()); if let Some(m) = w.mobs.iter().find(|m| m.id == id) { came = came.max((m.x - from.0).hypot(m.y - from.1)); } }
        assert!(came > 3.5, "{k}: the guard got {came} tiles out of it, {:?}", w.mobs.iter().map(|m| (m.mode, m.x, m.y)).collect::<Vec<_>>());
    }
}
/// It is heard, from the door unless that is very far off, and the lantern says it again before the air there could catch, on the straight way in.
#[test]
fn the_sump_tells_of_itself_long_before_it_can_catch() {
    let (mut least, mut n) = (f32::MAX, 0);
    for (k, mut w) in sumps().into_iter().enumerate() {
        w.mobs.clear();
        let (x, y, r) = lie(&w);
        let i = |t: (i32, i32)| (t.1 * w.floor.w + t.0) as usize;
        // From the bed to every tile that can be walked to.
        let first = (x as i32, y as i32);
        let mut back = std::collections::HashMap::from([(first, first)]);
        let mut next = std::collections::VecDeque::from([first]);
        let mut doors = vec![];
        while let Some(t) = next.pop_front() {
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let to = (t.0 + d.0, t.1 + d.1);
                if back.contains_key(&to) || !w.floor.tiles[i(to)].open() || cracked(&w, i(to)) { continue; }
                if w.floor.door_at[i(to)] >= 0 { back.insert(to, t); doors.push(to); continue; }
                if w.floor.room_at[i(to)] == r as i16 && w.floor.flags[i(to)] & SOLID == 0 { back.insert(to, t); next.push_back(to); }
            }
        }
        assert!(!doors.is_empty(), "{k}");
        for door in doors {
            let mut w = w.clone();
            let mid = |t: (i32, i32)| (t.0 as f32 + 0.5, t.1 as f32 + 0.5);
            // A cracked lantern is the first that could: any air near it that burns, at either of its heights.
            let catches = |w: &World, (x, y): (f32, f32)| [(0., 0.), (WARNS, 0.), (-WARNS, 0.), (0., WARNS), (0., -WARNS)].iter().any(|d| nav::clear(&w.floor, x, y, x + d.0, y + d.1, false) && [0.2, EYES - 0.1].iter().any(|h| w.air_of_at(Stuff::Damp, x + d.0, y + d.1, *h) > LIGHTS));
            // They come up to it from outside, where a door is still shut, and the way there may turn right before it.
            let mut out: Vec<(i32, i32)> = vec![];
            for _ in 0..2 {
                let from = *out.last().unwrap_or(&door);
                let on = |t: &(i32, i32)| *t != door && !out.contains(t) && w.floor.tiles[i(*t)].open() && w.floor.flags[i(*t)] & SOLID == 0 && w.floor.room_at[i(*t)] != r as i16 && w.floor.door_at[i(*t)] < 0;
                let Some(t) = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| (from.0 + d.0, from.1 + d.1)).into_iter().find(on) else { break };
                out.push(t);
            }
            let mut told = None;
            for (n, t) in out.iter().enumerate().rev() {
                stand(&mut w, mid(*t).0, mid(*t).1);
                for _ in 0..18 { w.player.lives = 9; w.step(&Input::default()); }
                assert!(!catches(&w, mid(*t)), "{k}: it could catch outside the door {door:?}");
                if told.is_none() && w.air_tells() > TELLS_SAID { told = Some(-(n as f32 + 1.)); }
            }
            // At the door it is heard and seen at once, and nothing can catch yet.
            stand(&mut w, mid(door).0, mid(door).1);
            w.events.clear();
            for _ in 0..90 { w.player.lives = 9; w.step(&Input::default()); }
            // In a great hall the door may be too far off; then it is heard on the way, and before the flame says anything.
            let near = (mid(door).0 - x).hypot(mid(door).1 - y) < BUBBLES_FAR - 2.;
            assert!(!near || saw(&w, Ev::Bubble) >= 2, "{k}: nothing is heard at the door {door:?}, the air is at {x} {y}");
            assert!(!catches(&w, mid(door)), "{k}: it could catch in the door {door:?}, the air is at {x} {y}");
            let (mut at, mut gone, mut told) = (door, 0., told.or((w.air_tells() > TELLS_SAID).then_some(0.)));
            while at != first {
                at = back[&at];
                gone += 1.;
                stand(&mut w, mid(at).0, mid(at).1);
                // As long as it takes to walk there.
                for _ in 0..18 { w.player.lives = 9; w.step(&Input::default()); }
                if told.is_none() && w.air_tells() > TELLS_SAID { told = Some(gone); assert!(saw(&w, Ev::Bubble) > 0, "{k}: seen before it was heard, from {door:?}"); }
                if catches(&w, mid(at)) { break; }
            }
            let told = told.unwrap_or_else(|| panic!("{k}: the flame never changed on the way from {door:?}"));
            assert!(gone - told >= 2., "{k}: the flame changed {} tiles before the air could catch, from {door:?}", gone - told);
            least = least.min(gone - told);
            n += 1;
        }
    }
    println!("GAS {n} ways in: the flame changes at least {least} tiles before the air could catch, and the bubbles are there from the door");
}
/// Clean air says nothing, and neither does air that only stinks.
#[test]
fn only_air_that_burns_tells_of_itself() {
    let mut w = room();
    put(&mut w, Stuff::Water, 9.5, 6.5, 12., 0.8);
    put(&mut w, Stuff::Venom, 9.5, 8.5, 6., 0.8);
    wait(&mut w, 2.);
    assert!(saw(&w, Ev::Bubble) == 0 && w.air_tells() == 0. && !w.notice.contains("blue"));
    put(&mut w, Stuff::Damp, 9.5, 5.5, 12., 0.8);
    wait(&mut w, 2.);
    assert!(saw(&w, Ev::Bubble) > 0 && w.air_tells() > 0.);
}
/// Whoever sleeps in it wakes and comes for the player, who stands at the door: nothing they do of themselves sets it off at once.
#[test]
fn coming_in_does_not_set_the_sump_off() {
    for (n, mut w) in sumps().into_iter().enumerate() {
        for _ in 0..4 { wait(&mut w, 1.); if let Some(e) = w.events.iter().find(|e| e.kind == Ev::Flash) { panic!("{n}, {} seconds in, at {} {}, fires {:?}, alight {:?}, flames {:?}", w.time, e.x, e.y, w.fires.len(), w.mobs.iter().filter(|m| m.burning()).map(|m| (m.kind, m.x, m.y)).collect::<Vec<_>>(), w.floor.things.iter().filter(|t| is_alight(t) && (t.x - e.x).hypot(t.y - e.y) < 3.).map(|t| (t.kind, t.x, t.y)).collect::<Vec<_>>()); } }
    }
}
#[test]
fn there_is_time_to_go_through_the_sump_and_to_take_what_lies_there() {
    for (n, mut w) in sumps().into_iter().enumerate() {
        w.mobs.clear();
        let (_, _, r) = lie(&w);
        // Two seconds on a tile, which is longer than it takes to take a thing: every ninth tile, and the one with what is worth having.
        let own = |x: f32, y: f32| w.floor.room_of(x, y) == r as i32;
        let mut tiles: Vec<(f32, f32)> = (0..w.floor.tiles.len()).filter(|&i| w.floor.room_at[i] == r as i16 && w.floor.flags[i] & SOLID == 0 && w.floor.tiles[i] == Tile::Floor).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).step_by(9).collect();
        tiles.extend(w.floor.things.iter().filter(|t| t.kind == ThingKind::Charges && own(t.x, t.y)).map(|t| (t.x, t.y)));
        // Slabs that give way under a foot and spikes, which anybody walks round, are another matter than the air.
        tiles.retain(|p| !w.floor.things.iter().any(|t| matches!(t.kind, ThingKind::Flag | ThingKind::Spikes) && (t.x - p.0).hypot(t.y - p.1) < 1.6));
        wait(&mut w, 1.6);
        for p in tiles {
            let mut w = w.clone();
            stand(&mut w, p.0, p.1);
            wait(&mut w, 2.);
            assert!(saw(&w, Ev::Flash) == 0 && w.stats.lives_lost == 0, "{n}, at {p:?}: {:?}, near {:?}, {:?}, fire {}", w.events.iter().map(|e| e.kind).collect::<Vec<_>>(), w.floor.things.iter().filter(|t| !t.gone && (t.x - p.0).hypot(t.y - p.1) < 1.5).map(|t| t.kind).collect::<Vec<_>>(), w.pools.at(p.0, p.1), w.fires.len());
        }
        assert!(w.floor.things.iter().any(|t| t.room == r && t.kind == ThingKind::Charges), "something worth having");
    }
}
/// One: a shot from where the air is good. Two: its own fire, pushed over. Three: a door left open.
#[test]
fn the_sump_is_beaten_more_than_one_way() {
    let (mut shot, mut hurt, mut aired, mut tried) = (0, 0, 0, 0);
    for mut w in sumps() {
        let (x, y, r) = lie(&w);
        let guards: Vec<(u32, i32)> = w.mobs.iter().filter(|m| m.kind == MobKind::Bonehand).map(|m| (m.id, m.hp)).collect();
        let Some(p) = [5.4, 5., 4.6, 4.2].into_iter().find_map(|d| before(&w, d)) else { continue };
        tried += 1;
        let mut air = w.clone();
        stand(&mut w, p.0, p.1);
        wait(&mut w, 1.6);
        w.equip(Weapon::Pistol);
        w.player.ready_at = 0.;
        let (mine, aim) = (w.stats.lives_lost, Some((y - p.1).atan2(x - p.0)));
        for k in 0..90 { w.step(&Input { aim, attack: k == 0, ..Default::default() }); }
        shot += (saw(&w, Ev::Flash) == 1) as i32;
        if guards.iter().any(|g| w.mobs.iter().find(|m| m.id == g.0).is_none_or(|m| m.hp < g.1)) { hurt += 1; }
        assert!(w.stats.lives_lost <= mine + 1, "whoever sets it off from there may be singed, and no more");
        // Every door of the room is off its hinges.
        air.mobs.clear();
        for d in 0..air.floor.doors.len() { let mut t = air.floor.doors[d].tiles(); if air.floor.doors[d].kind == DoorKind::Door && t.any(|t| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|o| air.floor.room_at[((t.1 + o.1) * air.floor.w + t.0 + o.0) as usize] == r as i16)) { air.lab_off_hinges(d); } }
        let was = all(&air, Stuff::Damp);
        for _ in 0..8 { wait(&mut air, 5.); }
        let there: f32 = (0..air.floor.tiles.len()).filter(|i| air.floor.room_at[*i] == r as i16).map(|i| air.smoke.of_kind(4, i)).sum();
        aired += (there < was * 0.7) as i32;
    }
    println!("GAS of {tried}: {shot} set off by a shot, {hurt} of them over a sleeper, {aired} aired in 40 s");
    if !gem_asked::all("shares of 24 sumps") { return; }
    assert!(tried >= 12 && shot * 10 >= tried * 8 && hurt * 10 >= tried * 7 && aired * 10 >= tried * 7);
}

#[test]
fn the_same_air_does_the_same() {
    let run = || {
        let mut w = World::lab_room(300, Made::Sump);
        for k in 0..900 { if k == 400 { let (x, y, _) = lie(&w); w.lab_light(x, y); } if k % 90 == 0 { let (x, y) = (w.player.x, w.player.y); put(&mut w, HANGS[k / 90 % KINDS], x, y, 4., 0.9); } w.step(&Input { aim: Some(k as f32 * 0.01), attack: k % 50 == 0, ..Default::default() }); }
        (w.smoke.thick.iter().map(|t| t.to_bits()).collect::<Vec<_>>(), w.mobs.iter().map(|m| (m.x.to_bits(), m.y.to_bits(), m.hp)).collect::<Vec<_>>(), w.events.len(), w.player.lives)
    };
    assert!(run() == run());
}

/// The meadow burns at one side of the land, or foul air is let out there: what gets to the edge does not come out on the other.
#[test]
fn air_ends_at_the_edge_of_the_land() {
    let land = World::lab_land(7);
    let wide = land.floor.w;
    let mut open: Vec<(i32, i32)> = (0..land.floor.tiles.len()).filter(|i| land.floor.tiles[*i].open()).map(|i| (i as i32 % wide, i as i32 / wide)).collect();
    open.sort_by_key(|p| std::cmp::Reverse(*p));
    let at = |p: (i32, i32)| (p.0 as f32 + 0.5, p.1 as f32 + 0.5);
    for foul in [false, true] {
        let mut w = land.clone();
        if !foul { for p in open.iter().take(40) { let (x, y) = at(*p); w.lab_light(x, y); } }
        // And as much again over the sea, a few steps short of the edge: only so many tiles have any of it, and what comes that far from the shore is the
        // thinnest, which makes way first.
        let (x, y) = at((wide - 5, open[0].1));
        put(&mut w, if foul { Stuff::Damp } else { Stuff::Ash }, x, y, 40., 1.);
        let (mut last, mut over) = (0, 0);
        for _ in 0..160 {
            wait(&mut w, 0.25);
            for i in w.smoke.tiles() { let x = *i as i32 % wide; last = last.max(x); over += (x < wide / 2) as u32; }
        }
        assert_eq!(last, wide - 1, "it never got to the edge, and this shows nothing");
        assert_eq!(over, 0, "it came out on the other side");
    }
}

/// Whoever is behind a wall as it comes down is not seen at once.
#[test]
fn a_wall_that_comes_down_hides_whoever_is_behind_it_for_a_while() {
    let faced = |w: &World| { let k = &w.building.weak[0]; w.floor.faced((k.y * w.floor.w + k.x) as usize) == Stuff::Stone };
    let mut w = (1..80).map(World::lab_weak).find(faced).expect("a cracked wall of stone");
    let (a, on) = (w.player.face, w.floor.ground_at(w.player.x, w.player.y));
    let far = |k: &building::Weak| (k.x as f32 + 0.5 - w.player.x).hypot(k.y as f32 + 0.5 - w.player.y);
    let k = *w.building.weak.iter().min_by(|p, q| far(p).total_cmp(&far(q))).unwrap();
    let (x, y) = (k.x as f32 + 0.5, k.y as f32 + 0.5);
    let hides = |w: &World| { let to = |d: f32, h: f32| (x + a.cos() * d, y + a.sin() * d, on + h); w.air_hides(to(-3., 1.25), to(3., 1.2)) };
    let open = |w: &World| w.floor.tile(x, y).open();
    assert!(!hides(&w));
    for _ in 0..40 {
        if open(&w) { break; }
        stand(&mut w, x - a.cos() * 1.1, y - a.sin() * 1.1);
        for j in 0..60 { if open(&w) { break; } w.player.lives = 9; w.step(&Input { attack: j == 0, aim: Some(a), ..Default::default() }); }
    }
    assert!(open(&w), "it came down");
    let mut hid = 0;
    for _ in 0..120 { hid += hides(&w) as u32; wait(&mut w, 1. / 60.); }
    println!("GAS dust hides for {hid} of 120 steps");
    assert!(hid > 30, "{hid}");
    wait(&mut w, 60.);
    assert!(!hides(&w), "it has come down");
}
#[test]
fn dust_comes_down_as_what_it_was() {
    let mut w = room();
    let had = w.pools.all_of(Stuff::Gravel);
    put(&mut w, Stuff::Stone, 9.5, 6.5, 4., 0.9);
    let came = all(&w, Stuff::Stone);
    assert!(came > 3.9);
    wait(&mut w, 90.);
    assert_eq!(all(&w, Stuff::Stone), 0.);
    // Grains in it, and how much of a cell one of them is.
    let want = came * DUST_GRAINS * gem_matter::GRAIN.powi(3) * tuning::wet::CELLS.pow(2) as f32 / tuning::heaps::HIGH;
    let lies = w.pools.all_of(Stuff::Gravel) - had;
    assert!((lies / want - 1.).abs() < 0.05, "{lies} lie there, of {want}");
}
