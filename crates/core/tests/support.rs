//! What stands on something comes down when that goes, and leaves a way.

use gem_core::map::*;
use gem_core::support::{Load, On};
use gem_core::*;
use gem_matter::Stuff;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { (w.player.lives, w.player.safe_until) = (9, 0.); w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn bare() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }

/// He stays where he is, whatever he hears.
fn keep(w: &mut World) { for m in &mut w.mobs { if m.mode != Mode::Dead { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = (9.5, 7.5); } } }

#[test]
fn a_cut_rope_lets_the_lamp_down_on_who_is_under_it() {
    let mut w = bare();
    let id = w.lab_guard(9.5, 7.5, false);
    w.mobs[0].set(Mode::Sleep);
    let (lamp, cleat) = w.lab_lamp((9.5, 7.5), (9.5, 2.02));
    (w.player.x, w.player.y) = (9.5, 2.9);
    let hp = w.mobs[0].hp;
    let had = all(&w);
    for k in 0..600 { w.player.lives = 9; keep(&mut w); w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), attack: k % 40 == 0, ..Default::default() }); if saw(&w, Ev::Creak) { break; } }
    assert!(w.floor.things[cleat].gone && !w.floor.things[lamp].gone && saw(&w, Ev::Creak), "it says so first");
    for _ in 0..42 { keep(&mut w); wait(&mut w, 1. / 60.); }
    assert!(w.floor.things[lamp].gone);
    assert!(w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp || m.mode == Mode::Dead), "it came down on him");
    wait(&mut w, 0.5);
    assert!(!w.fires.is_empty() && w.pools.all_of(Stuff::Oil) > 0., "and set the oil alight");
    assert!((all(&w) - had).abs() < 0.5, "{had} before, {} now", all(&w));
}

#[test]
fn a_lamp_that_is_out_spills_its_oil_and_sets_nothing_alight() {
    let mut w = bare();
    let (lamp, cleat) = w.lab_lamp((9.5, 7.5), (9.5, 2.02));
    w.floor.things[lamp].on = false;
    w.lab_break(cleat);
    wait(&mut w, 4.);
    assert!(w.floor.things[lamp].gone && w.fires.is_empty() && w.pools.all_of(Stuff::Oil) > 0.);
}

#[test]
fn a_burnt_rope_does_as_well_and_so_does_a_burnt_post() {
    let mut w = bare();
    let (lamp, _) = w.lab_lamp((9.5, 7.5), (9.5, 2.02));
    w.lab_light(9.5, 2.5);
    wait(&mut w, 14.);
    assert!(w.floor.things[lamp].gone, "the rope burnt through");
    let mut w = bare();
    let post = w.lab_rest(ThingKind::Post, 9.5, 7.5);
    w.lab_light(9.5, 7.5);
    for _ in 0..20 { wait(&mut w, 1.); if saw(&w, Ev::RoofFall) { break; }
        if w.fires.is_empty() { w.lab_light(9.5, 7.5); } }
    assert!(saw(&w, Ev::PillarGives) && saw(&w, Ev::RoofFall) && w.floor.things[post].gone);
    assert_eq!(w.floor.flags[w.floor.idx(9.5, 7.5)] & SOLID, 0, "and there is a way over it");
    let falls = w.events.iter().filter(|e| e.kind == Ev::RoofFall).count();
    wait(&mut w, 4.);
    assert_eq!(falls, w.events.iter().filter(|e| e.kind == Ev::RoofFall).count(), "once");
}

#[test]
fn boards_burn_and_what_was_on_them_is_in_the_hole() {
    let mut w = bare();
    w.lab_rest(ThingKind::Boards, 9.5, 7.5);
    w.floor.add_thing(ThingKind::Urn, 9.5, 7.5, 0);
    let urn = w.floor.things.len() - 1;
    let was = w.floor.ground_at(9.5, 7.5);
    w.lab_light(9.5, 7.5);
    wait(&mut w, 12.);
    assert!(w.floor.ground_at(9.5, 7.5) < was - 0.2 && w.floor.things[urn].gone && saw(&w, Ev::Creak));
    // And it is somewhere for things to run to.
    for _ in 0..2 { w.lab_pour(Stuff::Water, 8.2, 7.5); }
    wait(&mut w, 3.);
    assert!(w.pools.on(9, 7, |s| s == Stuff::Water) > 2., "{}", w.pools.on(9, 7, |s| s == Stuff::Water));
}

#[test]
fn a_shaken_wall_lets_go_of_its_shelf() {
    let mut w = bare();
    let shelf = w.floor.add_thing(ThingKind::Shelf, 9.5, 2.02, 0).id;
    w.floor.things[shelf].face = std::f32::consts::FRAC_PI_2;
    w.building.rests = support::rests(&w.floor);
    assert!(matches!(w.building.rests[..], [.., support::Rest { load: Load::Hangs(_), on: On::Wall(..) }]));
    w.lab_bomb(11.2, 3.2);
    wait(&mut w, 4.);
    assert!(w.floor.things[shelf].gone);
}

/// Whoever is awake gets out from under it.
#[test]
fn nobody_who_sees_it_coming_stays() {
    let mut w = bare();
    w.lab_guard(9.5, 7.9, false);
    w.mobs[0].set(Mode::Chase);
    w.mobs[0].timer = 9.;
    let p = w.lab_rest(ThingKind::Post, 10.5, 7.5);
    w.smash_for_tools(p);
    // Until the roof has felt it.
    wait(&mut w, 0.6);
    let m = &w.mobs[0];
    assert!(w.dreads(m, 10.5, 7.9) && !w.dreads(m, 4.5, 4.5));
    // And he goes, though the shortest way to you is to stay on under it, and it comes down on nobody.
    let hp = m.hp;
    (w.player.x, w.player.y) = (15.5, 7.5);
    let mut out = false;
    for _ in 0..120 { if saw(&w, Ev::RoofFall) { break; } let m = &w.mobs[0]; out = !w.dreads(m, m.x, m.y); wait(&mut w, 1. / 60.); }
    assert!(saw(&w, Ev::RoofFall) && out && w.mobs[0].hp == hp, "{out}, {} of {hp}", w.mobs[0].hp);
}

/// Nothing that is put up is in the way, and with all of it down there is as much floor as before.
#[test]
fn what_is_put_up_never_shuts_a_way() {
    let mut n = [0; 4];
    for k in gem_asked::seeds(200) { for depth in 1..=tuning::FLOORS {
        let f = Floor::generate(seed(k), depth, Options { tally: k % 3 == 0, hoard: k % 5 == 0 });
        let mut g = f.clone();
        support::rig(&mut g);
        let at = format!("seed {} depth {depth}", seed(k));
        g.audit().unwrap_or_else(|e| panic!("{e}; {at}"));
        let (a, b) = (f.reachable(false), g.reachable(false));
        for i in 0..a.len() { assert!(a[i] == b[i] || g.flags[i] & SOLID != 0 && f.flags[i] & SOLID == 0, "{at}"); }
        let new = &g.things[f.things.len()..];
        for t in new { n[match t.kind { ThingKind::Post => 0, ThingKind::Lamp => 1, ThingKind::Cleat => 2, ThingKind::Boards => 3, _ => panic!("{:?}", t.kind) }] += 1; }
        assert!(new.iter().filter(|t| t.solid).all(|t| holds_roof(t.kind)));
        // The same every time.
        let mut h = f.clone();
        support::rig(&mut h);
        assert_eq!(new.len(), h.things.len() - f.things.len());
        assert!(new.iter().zip(&h.things[f.things.len()..]).all(|(a, b)| (a.x, a.y, a.kind) == (b.x, b.y, b.kind)));
        // And with every one of them down.
        for t in g.things.split_off(f.things.len()) { if t.kind == ThingKind::Boards { let i = g.idx(t.x, t.y); g.ground[i] -= tuning::support::HOLE; } else if t.solid { let i = g.idx(t.x, t.y); g.flags[i] &= !(SOLID | ROUND); } }
        g.audit().unwrap_or_else(|e| panic!("all down: {e}; {at}"));
    } }
    println!("posts, lamps, cleats, boards: {n:?} on 600 floors");
    assert_eq!(n[1], n[2], "{n:?}");
    if gem_asked::all("how many there are of all the seeds") { assert!(n[0] > 200 && n[1] > 200 && n[3] > 100, "{n:?}"); }
}

#[test]
fn fire_goes_from_room_to_room_and_says_so() {
    let (mut told, mut through) = (false, false);
    for k in gem_asked::seeds(30) {
        let mut w = World::new(seed(k), Delver::ALL[0]);
        w.mobs.clear();
        let Some(d) = w.floor.doors.iter().find(|d| d.kind == DoorKind::Door && !d.locked && !d.barred ).cloned() else { continue };
        let (x, y) = d.center();
        for (a, b) in [(0., 0.), (1., 0.), (2., 0.), (-1., 0.), (-2., 0.), (0., 1.), (0., 2.), (0., -1.), (0., -2.), (3., 0.), (-3., 0.), (0., 3.), (0., -3.)] { for _ in 0..3 { w.lab_pour(Stuff::Oil, x + a, y + b); } }
        for (a, b) in [(2., 0.), (0., 2.)] { w.lab_light(x + a, y + b); }
        for _ in 0..900 { (w.player.lives, w.player.safe_until) = (9, f32::MAX); (w.player.x, w.player.y) = (x, y); w.step(&Input::default()); told |= w.notice.starts_with("The door is alight"); }
        // On both sides of it.
        let sides: Vec<bool> = [1., -1.].iter().map(|s| w.events.iter().any(|e| e.kind == Ev::Ignite && if d.across { (e.x - x) * s > 0.6 } else { (e.y - y) * s > 0.6 })).collect();
        through |= sides[0] && sides[1];
        if told && through { break; }
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(told && through); }
}

fn ropes(w: &World) -> Vec<usize> { w.floor.things.iter().filter(|t| t.kind == ThingKind::Rope && !t.gone).map(|t| t.id).collect() }

#[test]
fn a_rope_goes_all_the_way_from_the_lamp_to_its_cleat_and_a_cut_anywhere_brings_it_down() {
    let n = { let mut w = bare(); w.lab_lamp((9.5, 7.5), (9.5, 2.02)); ropes(&w).len() };
    assert!(n >= 5, "{n} lengths for five tiles");
    for k in 0..n {
        let mut w = bare();
        let (lamp, cleat) = w.lab_lamp((9.5, 7.5), (9.5, 2.02));
        let all = ropes(&w);
        w.lab_break(all[k]);
        wait(&mut w, 2.);
        assert!(w.floor.things[lamp].gone, "cut at the {k}th length");
        assert!(ropes(&w).is_empty() && !w.floor.things[cleat].gone && w.floor.things[cleat].on, "and no rope is left in the air, nor on the cleat");
    }
}

#[test]
fn whoever_looks_up_at_a_rope_can_cut_it_and_nobody_else_touches_it() {
    for up in [true, false] {
        let mut w = bare();
        let (lamp, _) = w.lab_lamp((9.5, 7.5), (9.5, 2.02));
        (w.player.x, w.player.y) = (9.5, 5.4);
        for k in 0..400 { w.player.lives = 9; w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: if up { 1.2 } else { 0. }, attack: k % 40 == 0, ..Default::default() }); }
        assert_eq!(w.floor.things[lamp].gone, up, "looking {}", if up { "up" } else { "ahead" });
    }
}

#[test]
fn a_hand_lets_the_rope_go_and_the_cleat_is_bare_from_then_on() {
    let mut w = bare();
    let (lamp, cleat) = w.lab_lamp((9.5, 7.5), (9.5, 2.02));
    (w.player.x, w.player.y) = (9.5, 2.8);
    let north = |use_| Input { aim: Some(-std::f32::consts::FRAC_PI_2), use_, ..Default::default() };
    for _ in 0..5 { w.step(&north(false)); }
    assert_eq!(w.prompt.as_ref().map(|p| p.text.to_string()).as_deref(), Some("Let the rope go"));
    w.step(&north(true));
    assert!(w.floor.things[cleat].on && !w.floor.things[lamp].gone, "it says so first");
    for _ in 0..90 { w.step(&north(false)); }
    assert!(w.floor.things[lamp].gone && !w.floor.things[cleat].gone);
    assert!(w.prompt.as_ref().is_none_or(|p| p.text != "Let the rope go"), "there is none to let go");
}

#[test]
fn a_plate_under_a_lamp_lets_it_down_on_whoever_treads_on_it_unless_its_chain_is_cut() {
    for cut in [false, true] {
        let mut w = bare();
        let (lamp, cleat) = w.lab_lamp((9.5, 7.5), (9.5, 2.02));
        let plate = w.floor.add_thing(ThingKind::Dart, 9.5, 7.5, 0).id;
        assert!(w.machine_for(plate) && w.pull_ends(plate) == Some(cleat), "it is chained to what holds the lamp, and not to a bow");
        assert!(!w.floor.things.iter().any(|t| t.kind == ThingKind::Wallbow));
        if cut { let l = w.floor.things.iter().position(|t| t.kind == ThingKind::Line).unwrap(); w.floor.things[l].state = 3; }
        wait(&mut w, 1.);
        assert!(!w.floor.things[lamp].gone, "nobody is on it");
        let id = w.lab_guard(9.5, 7.5, false);
        let hp = w.mobs[0].hp;
        for _ in 0..120 { keep(&mut w); wait(&mut w, 1. / 60.); }
        assert_eq!(w.floor.things[lamp].gone, !cut);
        if !cut { assert!(w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp || m.mode == Mode::Dead)); }
    }
}

#[test]
fn on_real_floors_every_lamp_hangs_by_a_whole_rope_under_the_roof() {
    let (mut lamps, mut plates) = (0, 0);
    for s in gem_asked::seeds(40) { for depth in 1..5 {
        let mut w = World::new(seed(s), Delver::ALL[0]);
        if depth > 1 { w.lab_goes(depth); }
        let f = &w.floor;
        for c in f.things.iter().filter(|t| t.kind == ThingKind::Cleat && !t.gone && !f.things[t.n as usize].gone) {
            let l = &f.things[c.n as usize];
            let along: Vec<&Thing> = f.things.iter().filter(|t| t.kind == ThingKind::Rope && t.n == l.id as i32 && t.v != 1).collect();
            // A blade is held by its edge.
            let from = if l.kind == ThingKind::Pendulum { let e = gem_core::pendulums::edge(l); (e.0, e.1) } else { (l.x, l.y) };
            let far = (from.0 - c.x).hypot(from.1 - c.y);
            assert!(!along.is_empty() && (along.len() as f32) + 0.1 >= far && along.iter().all(|r| f.tile(r.x, r.y).open()), "seed {s} depth {depth}: {} lengths for {far}", along.len());
            for r in along { assert!(r.t + f.ground_at(r.x, r.y) < f.ceil_at(r.x, r.y).max(c.t + f.ground_at(c.x, c.y) + 3.), "seed {s} depth {depth}"); }
            for t in f.things.iter().filter(|t| t.kind == ThingKind::Rope && t.n == l.id as i32) { assert!(w.building.rests.iter().any(|r| r.load == Load::Hangs(l.id) && r.on == On::Thing(t.id)), "seed {s} depth {depth}: nothing rests on it"); }
            lamps += (l.kind == ThingKind::Lamp) as i32;
        }
        plates += f.things.iter().filter(|t| t.kind == ThingKind::Dart && !t.gone && w.pull_ends(t.id).is_some_and(|e| f.things[e].kind == ThingKind::Cleat && f.things[f.things[e].n as usize].kind == ThingKind::Lamp)).count();
    } }
    println!("{lamps} lamps on 160 floors, {plates} of them over a plate");
    if gem_asked::all("how many lamps and plates there are on all the floors") { assert!(lamps > 40 && plates > 0); }
}
