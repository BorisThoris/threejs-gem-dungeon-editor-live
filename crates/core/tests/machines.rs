//! A dart trap is a plate, a chain, a bow, a weight and darts, and does what each of them does.

use gem_core::machines::{DRAWS, READY, SLACK};
use gem_core::map::*;
use gem_core::traps::DEAD;
use gem_core::*;
use gem_matter::{Figure, Stuff};

/// Where the plate is. The bow hangs in the east wall.
const AT: (f32, f32) = (9.5, 7.5);
const DOWN: f32 = -0.8;

struct Rig { w: World, plate: usize, bow: usize }
fn rig() -> Rig {
    let mut w = World::lab(5);
    w.mobs.clear();
    let plate = w.floor.add_thing(ThingKind::Dart, AT.0, AT.1, 0).id;
    assert!(w.machine_for(plate));
    let bow = w.floor.things.iter().find(|t| t.kind == ThingKind::Wallbow).expect("a bow").id;
    let mut r = Rig { w, plate, bow };
    r.put(3.5, 10.5);
    r.w.player.safe_until = 0.;
    r
}
impl Rig {
    fn put(&mut self, x: f32, y: f32) { let p = &mut self.w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
    /// Time goes by with everybody kept where they are. How many darts were let go.
    fn wait(&mut self, secs: f32) -> usize {
        let at: Vec<_> = self.w.mobs.iter().map(|m| (m.id, m.x, m.y)).collect();
        let mut n = 0;
        for _ in 0..(secs * 60.) as u32 {
            for m in &mut self.w.mobs { if m.mode != Mode::Dead { m.set(Mode::Stagger); m.timer = 9.; if let Some(p) = at.iter().find(|p| p.0 == m.id) { (m.x, m.y) = (p.1, p.2); } } }
            n += self.step(Input::default());
        }
        n
    }
    fn step(&mut self, i: Input) -> usize {
        self.w.events.clear();
        self.w.player.lives = 9;
        let i = Input { aim: Some(i.aim.unwrap_or(self.w.player.face)), ..i };
        self.w.step(&i);
        self.w.audit().unwrap();
        self.w.events.iter().filter(|e| e.kind == Ev::Dart).count()
    }
    /// Somebody steps on the plate for a moment, and off again.
    fn tread(&mut self, secs: f32) -> usize {
        let g = self.w.lab_guard(AT.0, AT.1, false);
        let n = self.wait(0.1);
        self.w.mobs.retain(|m| m.id != g);
        n + self.wait(secs)
    }
    fn heap(&mut self, n: usize) { for k in 0..n { let mut g = self.w.grain_for_tools(Stuff::Stone); (g.x, g.y, g.h) = (AT.0 + (k % 8) as f32 * 0.09 - 0.31, AT.1 + (k / 8) as f32 * 0.09 - 0.31, 0.1); self.w.grains.push(g); } }
    fn guard(&mut self, x: f32) -> u32 { self.w.lab_guard(x, AT.1, false) }
    fn dead(&self, id: u32) -> bool { self.w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.gone || m.mode == Mode::Dead) }
    fn of(&self, i: usize) -> &Thing { &self.w.floor.things[i] }
    fn weight(&self) -> f32 { self.of(self.bow + 1).t }
    fn on_floor(&self) -> usize { self.w.lost.iter().filter(|l| l.figure == Figure::DartBolt).count() }
    /// The offer to whoever stands there and looks that way.
    fn offered(&mut self, x: f32, y: f32, face: f32, pitch: f32) -> Option<String> {
        self.put(x, y);
        self.step(Input { aim: Some(face), pitch, ..Default::default() });
        self.w.prompt.as_ref().map(|p| p.text.clone())
    }
    fn uses(&mut self, face: f32, pitch: f32) { self.step(Input { aim: Some(face), pitch, use_: true, ..Default::default() }); self.step(Input { aim: Some(face), pitch, ..Default::default() }); }
    /// Hard by the bow, which hangs to the east.
    fn at_bow(&self) -> (f32, f32) { (self.of(self.bow).x - 0.9, AT.1) }
}

#[test]
fn its_chain_goes_from_the_plate_to_the_bow_and_its_weight_hangs_beside() {
    let r = rig();
    let (bow, s) = (r.of(r.bow), r.of(r.bow + 1));
    assert!(bow.v == 4 && bow.state == READY && s.kind == ThingKind::Sinker && s.x == bow.x && ((s.y - bow.y).abs() - 0.42).abs() < 1e-4);
    let line: Vec<f32> = r.w.floor.things.iter().filter(|t| t.kind == ThingKind::Line).map(|t| t.x).collect();
    assert_eq!(line, (1..=line.len()).map(|k| AT.0 + k as f32).collect::<Vec<_>>());
    assert!((bow.x - line.last().unwrap() - 0.48).abs() < 0.01, "{} {line:?}", bow.x);
}
#[test]
fn it_goes_off_once_for_each_tread_until_its_darts_and_its_weight_are_spent() {
    let mut r = rig();
    for k in 1..=4 {
        assert_eq!(r.tread(3.), 1, "tread {k}");
        assert!((r.weight() - k as f32 / 4.).abs() < 0.01, "the weight has gone down a step: {}", r.weight());
        assert_eq!((r.of(r.bow).v, r.on_floor()), (4 - k, k as usize));
    }
    // It is drawn for the last time, with nothing in it. After that there is nothing to draw it.
    assert_eq!((r.of(r.bow).state, r.tread(3.)), (READY, 0));
    assert_eq!(r.of(r.bow).state, SLACK);
}
#[test]
fn whoever_stays_on_the_plate_is_shot_at_once_and_holds_it_down() {
    let mut r = rig();
    r.guard(AT.0);
    let g = r.w.lab_guard(AT.0, AT.1 - 0.3, false);
    assert_eq!(r.wait(8.), 1);
    // The one it has not hit stands on it still, or the one it has hit lies there.
    assert!(r.of(r.plate).state == 1 && r.of(r.bow).state == DRAWS && r.of(r.bow).on, "{g}");
    r.w.mobs.clear();
    r.w.lost.clear();
    r.wait(2.);
    assert_eq!((r.of(r.plate).state, r.of(r.bow).state), (0, READY), "it is set again by itself");
}
#[test]
fn stone_thrown_on_the_plate_sets_it_off_and_then_jams_it() {
    let mut r = rig();
    let g = r.guard(12.5);
    r.heap(4);
    assert_eq!(r.wait(2.), 0, "crumbs do nothing");
    r.heap(60);
    assert_eq!(r.wait(3.), 1);
    assert!(r.dead(g), "whoever was in the row has it");
    let g = r.guard(12.5);
    assert_eq!(r.tread(3.), 0, "a plate that is down already goes no further");
    assert!(!r.dead(g));
}
#[test]
fn a_cut_chain_pulls_nothing() {
    let mut r = rig();
    let k = r.w.floor.things.iter().find(|t| t.kind == ThingKind::Line && t.x == 11.5).unwrap().id;
    r.put(11.5, AT.1 + 1.2);
    r.w.player.weapon = Weapon::Axe;
    let face = -std::f32::consts::FRAC_PI_2;
    let mut n = 0;
    while r.of(k).state != DEAD && n < 30 { (r.w.player.ready_at, r.w.player.charges) = (0., 12); for k in 0..24 { r.step(Input { aim: Some(face), pitch: DOWN, attack: k == 0, ..Default::default() }); } n += 1; }
    println!("{n} blows, {:?}", r.w.prop(k).map(|p| (p.body.left, p.body.skin.len())));
    assert!((1..20).contains(&n));
    r.put(3.5, 10.5);
    assert_eq!(r.tread(3.), 0);
    assert_eq!(r.of(r.bow).state, READY, "the bow is as it was");
}
#[test]
fn without_its_weight_it_goes_off_once_more_and_never_again() {
    let mut r = rig();
    let s = r.bow + 1;
    r.w.floor.things[s].gone = true;
    assert_eq!((r.tread(3.), r.tread(3.)), (1, 0));
}
#[test]
fn it_can_be_emptied_and_filled_and_wound_up() {
    let mut r = rig();
    assert_eq!(r.tread(3.), 1);
    let (x, y) = r.at_bow();
    let s = r.of(r.bow + 1).y;
    assert_eq!(r.offered(x, s, 0., 0.).as_deref(), Some("Wind the weight up"));
    r.uses(0., 0.);
    assert_eq!(r.weight(), 0.);
    assert_eq!(r.offered(x, y, 0., 0.).as_deref(), Some("Take the darts out of it"));
    r.uses(0., 0.);
    r.wait(3.);
    assert_eq!((r.of(r.bow).v, r.on_floor()), (0, 4));
    r.put(3.5, 10.5);
    assert_eq!(r.tread(3.), 0, "it goes, with nothing in it");
    assert_eq!(r.offered(x, y, 0., 0.).as_deref(), Some("Lay a dart in it"));
    r.uses(0., 0.);
    assert_eq!((r.of(r.bow).v, r.on_floor()), (3, 1), "but for the one that has flown");
    r.put(3.5, 10.5);
    assert_eq!(r.tread(3.), 1);
}
#[test]
fn the_chain_can_be_pulled_by_hand_at_whoever_is_in_the_row() {
    let mut r = rig();
    let g = r.guard(12.5);
    let face = -std::f32::consts::FRAC_PI_2;
    assert_ne!(r.offered(10.5, AT.1 + 0.8, face, 0.).as_deref(), Some("Pull the chain"), "not to whoever only walks by");
    assert_eq!(r.offered(10.5, AT.1 + 0.8, face, -1.05).as_deref(), Some("Pull the chain"));
    r.uses(face, -1.05);
    assert_eq!(r.wait(1.), 1);
    assert!(r.dead(g));
}
#[test]
fn a_bow_that_comes_off_its_wall_leaves_its_darts() {
    let mut r = rig();
    let (x, y) = r.at_bow();
    r.put(x, y);
    (r.w.player.weapon, r.w.player.face) = (Weapon::Axe, 0.);
    let mut n = 0;
    while !r.of(r.bow).gone && n < 40 { r.w.player.ready_at = 0.; r.step(Input { aim: Some(0.), attack: true, ..Default::default() }); r.wait(0.5); n += 1; }
    println!("{n} blows");
    assert!(r.of(r.bow).gone);
    r.wait(2.);
    assert_eq!(r.on_floor(), 4);
    r.put(3.5, 10.5);
    assert_eq!(r.tread(3.), 0);
}
#[test]
fn it_is_the_same_after_it_was_saved() {
    let mut r = rig();
    r.tread(0.9);
    let mut o = World::save_unpack(&r.w.save_pack()).0.expect("a save");
    assert!(o.save_differs(&r.w).is_none());
    r.wait(4.);
    for _ in 0..240 { o.events.clear(); o.player.lives = 9; o.step(&Input { aim: Some(o.player.face), ..Default::default() }); }
    assert_eq!((r.weight(), r.of(r.bow).state, r.of(r.bow).t), { let (b, s) = (&o.floor.things[r.bow], &o.floor.things[r.bow + 1]); (s.t, b.state, b.t) });
}
/// Along its chain, from part to part.
fn pulls_a_bow(w: &World, mut i: usize) -> bool { for _ in 0..40 { let t = &w.floor.things[i]; if t.kind == ThingKind::Wallbow { return !t.gone; } if t.n < 2 { return false; } i = t.n as usize - 2; } false }
#[test]
fn two_plates_in_one_row_let_the_same_bow_go() {
    let mut r = rig();
    let b = r.w.floor.add_thing(ThingKind::Dart, 6.5, AT.1, 0).id;
    // The other wall is nearer to it, but for one thing in the way.
    r.w.lab_pillar(4.5, AT.1);
    assert!(r.w.machine_for(b));
    assert_eq!(r.w.floor.things.iter().filter(|t| t.kind == ThingKind::Wallbow).count(), 1);
    assert!(pulls_a_bow(&r.w, b) && pulls_a_bow(&r.w, r.plate));
    let g = r.guard(6.5);
    assert_eq!(r.wait(2.), 1);
    assert!(r.dead(g));
}
/// Most plates on real floors get their bow. What cannot have one is not there.
#[test]
fn every_plate_on_a_floor_has_a_bow_or_something_over_it_or_a_bell() {
    let (mut with, mut without, mut lamps, mut bells, mut blades, mut pipes) = (0, 0, 0, 0, 0, 0);
    let mut loads = [0; 3];
    for seed in gem_asked::seeds(40) { for depth in 1..=3 {
        let w = World::lab_on(Floor::generate(seed * 7919 + 5, depth, Options::default()));
        for t in w.floor.things.iter().filter(|t| casts::load(t).is_some()) {
            assert!(depth > 1);
            loads[(t.v - casts::POWDER) as usize] += 1;
        }
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Dart) {
            if t.gone { without += 1; continue; }
            match w.pull_ends(t.id).map(|e| w.floor.things[e].kind) {
                Some(ThingKind::Cleat) => { let c = &w.floor.things[w.pull_ends(t.id).unwrap()]; if w.floor.things[c.n as usize].kind == ThingKind::Lamp { lamps += 1; } else { blades += 1; } }
                Some(ThingKind::Chime) => bells += 1,
                Some(ThingKind::Pipe) => pipes += 1,
                _ => { with += 1; assert!(pulls_a_bow(&w, t.id), "seed {seed} depth {depth}"); }
            }
        }
    } }
    println!("{with} with a bow, {lamps} under a lamp, {bells} with a bell, {blades} under a blade, {pipes} with a pipe, {without} without, {loads:?} heavy loads");
    if gem_asked::all("how many there are of all the seeds") { assert!(with > without * 2 && lamps > 0 && bells > 0 && blades > 0 && pipes > 0 && loads.iter().all(|n| *n > 0), "{with}, {lamps}, {bells}, {blades}, {pipes}, {loads:?} and {without}"); }
}
/// What a dart, a sword, a guard's pouch and a stone weigh beside what sets a plate off.
#[test]
fn a_stone_sets_a_plate_off_and_a_dart_or_a_sword_does_not() {
    for f in [Figure::DartBolt, Figure::WSword, Figure::Charges, Figure::Rattle, Figure::Urn, Figure::Barrel] { println!("{f:?} {:.0}", World::lab_weighs(f)); }
    let mut r = rig();
    r.w.lab_piece(Figure::DartBolt, AT.0, AT.1, 0.1);
    assert_eq!(r.wait(2.), 0);
    r.w.lost.clear();
    r.w.lab_piece(Figure::WSword, AT.0, AT.1, 0.1);
    assert_eq!(r.wait(2.), 0);
    assert!(r.w.lost.iter().any(|l| l.figure == Figure::WSword && l.rests && (l.at.0.floor(), l.at.1.floor()) == (AT.0.floor(), AT.1.floor())), "it lies there");
    r.w.lost.clear();
    r.w.lab_piece(Figure::Urn, AT.0, AT.1, 0.6);
    assert_eq!(r.wait(3.), 1);
}

#[test]
fn nothing_that_came_off_a_wall_lies_over_a_chain() {
    let (mut all, mut crumbs) = (0, 0);
    for seed in gem_asked::seeds(12) {
        let w = World::lab_on(Floor::generate(seed * 7919 + 5, seed % 3 + 1, Options::default()));
        crumbs += w.floor.crumbs.lie.len();
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Line) { all += 1; assert!(w.floor.crumbs.on(w.floor.idx(t.x, t.y)).is_none(), "seed {seed}: {} {}", t.x, t.y); }
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(all > 0 && crumbs > all, "{all} tiles of chain, {crumbs} of crumbs"); }
}

/// A lab with a plate that is chained to a bell.
fn belled() -> (World, usize, usize) {
    let mut w = World::lab(5);
    w.mobs.clear();
    let plate = w.floor.add_thing(ThingKind::Dart, AT.0, AT.1, 0).id;
    assert!(w.chime_for(plate));
    let bell = w.pull_ends(plate).expect("a chain to it");
    assert_eq!(w.floor.things[bell].kind, ThingKind::Chime);
    (w, plate, bell)
}
fn rings(w: &World) -> usize { w.events.iter().filter(|e| e.kind == Ev::BowDraws && e.n == 5.).count() }
/// Somebody stands at a place for so long. How often the bell rang.
fn stands(w: &mut World, at: (f32, f32), secs: f32) -> usize {
    let mut n = 0;
    for _ in 0..(secs * 60.) as u32 { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.lives) = (at.0, at.1, at.0, at.1, 9); w.events.clear(); w.step(&Input { aim: Some(0.), ..Default::default() }); n += rings(w); }
    n
}

#[test]
fn a_plate_rings_its_bell_once_for_each_time_it_goes_down() {
    let (mut w, _, _) = belled();
    assert_eq!(stands(&mut w, (3.5, 10.5), 1.), 0);
    assert_eq!(stands(&mut w, AT, 3.), 1, "whoever stays on it holds it still");
    assert_eq!(stands(&mut w, (3.5, 10.5), 2.), 0);
    assert_eq!(stands(&mut w, AT, 1.), 1);
    let line = w.floor.things.iter().position(|t| t.kind == ThingKind::Line).unwrap();
    w.floor.things[line].state = DEAD;
    stands(&mut w, (3.5, 10.5), 2.);
    assert_eq!(stands(&mut w, AT, 1.), 0, "its chain is cut");
}

#[test]
fn a_bell_wakes_who_sleeps_across_the_room_and_without_its_clapper_it_only_knocks() {
    for dumb in [false, true] {
        let (mut w, plate, bell) = belled();
        let at = (w.floor.things[bell].x, w.floor.things[bell].y);
        // As far from the bell as the room goes, and off the plate.
        let far = [(2.5, 2.5), (16.5, 2.5), (2.5, 11.5), (16.5, 11.5)].into_iter().filter(|p| w.floor.tile(p.0, p.1) == Tile::Floor).max_by(|a: &(f32, f32), b| (a.0 - at.0).hypot(a.1 - at.1).total_cmp(&(b.0 - at.0).hypot(b.1 - at.1))).unwrap();
        w.lab_guard(far.0, far.1, false);
        w.mobs[0].set(Mode::Sleep);
        if dumb {
            // A blow that takes the clapper out of it.
            let f = Figure::Chime;
            let of = |k: usize| gem_matter::plan(f).slots[k].zone == gem_matter::Zone::Held;
            assert!((0..gem_matter::plan(f).slots.len()).any(of));
            w.lab_lacks(bell, of);
        }
        w.floor.things[plate].state = 1;
        w.step(&Input { aim: Some(0.), ..Default::default() });
        assert_eq!(rings(&w) == 1, !dumb);
        assert_eq!(w.mobs[0].mode != Mode::Sleep, !dumb, "{:.1} tiles off", (far.0 - at.0).hypot(far.1 - at.1));
    }
}

/// A lab with a blade over a plate. The plate, the blade and the cleat.
fn bladed() -> (World, usize, usize, usize) {
    let mut w = World::lab(5);
    w.mobs.clear();
    let plate = w.floor.add_thing(ThingKind::Dart, AT.0, AT.1, 0).id;
    assert!(w.blade_for(plate), "no roof for one");
    let cleat = w.pull_ends(plate).expect("a chain to the cleat");
    let blade = w.floor.things[cleat].n as usize;
    assert_eq!((w.floor.things[cleat].kind, w.floor.things[blade].kind), (ThingKind::Cleat, ThingKind::Pendulum));
    (w, plate, blade, cleat)
}

#[test]
fn a_blade_is_drawn_where_the_rules_have_its_edge() {
    let (w, _, blade, _) = bladed();
    let mut t = w.floor.things[blade].clone();
    t.face = 0.;
    for (state, secs) in [(0, 0.), (1, 0.4), (1, 0.8), (1, 1.5)] {
        (t.state, t.t) = (state, secs);
        let mut parts = vec![];
        gem_matter::pose(Figure::Pendulum, gem_matter::Act::Open, gem_core::pendulums::share(&t), &mut parts);
        let p = gem_matter::plan(Figure::Pendulum);
        let all: Vec<_> = p.slots.iter().filter(|s| s.zone == gem_matter::Zone::Held).map(|s| parts[s.part as usize].put(s.at)).collect();
        assert!(!all.is_empty());
        let mean = |f: fn(&gem_matter::V) -> f32| all.iter().map(f).sum::<f32>() / all.len() as f32;
        let (x, z, e) = (mean(|q| q.0), mean(|q| q.2), gem_core::pendulums::edge(&t));
        assert!((x - (e.0 - t.x)).abs() < 0.4 && (z - e.2).abs() < 0.4, "after {secs}: drawn at {x:.2}, {z:.2}, and it cuts at {:.2}, {:.2}", e.0 - t.x, e.2);
    }
}

#[test]
fn whoever_treads_under_a_blade_is_cut_and_whoever_goes_on_is_not() {
    for stays in [true, false] {
        let (mut w, _, blade, _) = bladed();
        w.player.safe_until = 0.;
        let lives = w.player.lives;
        let mut hurt = false;
        for k in 0..240 {
            let at = if k < 6 || stays { AT } else { (3.5, 10.5) };
            let p = &mut w.player; (p.x, p.y, p.px, p.py) = (at.0, at.1, at.0, at.1);
            w.step(&Input { aim: Some(0.), ..Default::default() });
            hurt |= w.player.lives < lives;
        }
        assert!(w.floor.things[blade].state != 0, "it was let go");
        assert_eq!(hurt, stays);
    }
}

#[test]
fn a_blade_swings_less_and_less_and_hangs_still_and_is_spent() {
    let (mut w, _, blade, cleat) = bladed();
    (w.player.x, w.player.y) = (3.5, 10.5);
    w.lab_uses(cleat);
    let (mut most, mut last) = (vec![], 0f32);
    for k in 0..60 * 14 {
        w.player.lives = 9;
        w.step(&Input { aim: Some(0.), ..Default::default() });
        if w.floor.things[blade].state == 1 { last = last.max(gem_core::pendulums::angle(&w.floor.things[blade]).0.abs()); }
        if k % 180 == 179 { most.push(std::mem::take(&mut last)); }
    }
    println!("{most:.2?}");
    assert!(most.windows(2).all(|p| p[1] < p[0] || p[1] == 0.) && most[0] > 0.8);
    let t = &w.floor.things[blade];
    assert!(t.state == 2 && gem_core::pendulums::angle(t).0 == 0.);
    assert!(!w.floor.things.iter().any(|t| t.kind == ThingKind::Rope && !t.gone), "its rope came down");
}

#[test]
fn a_guard_under_a_blade_falls_and_a_statue_stops_it() {
    for stone in [false, true] {
        let (mut w, _, blade, cleat) = bladed();
        (w.player.x, w.player.y) = (3.5, 10.5);
        if stone { w.lab_rest(ThingKind::Statue, AT.0, AT.1); } else { w.lab_guard(AT.0, AT.1, false); }
        w.lab_uses(cleat);
        for _ in 0..180 { w.player.lives = 9; for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead) { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = AT; } w.step(&Input { aim: Some(0.), ..Default::default() }); }
        if stone { assert_eq!(w.floor.things[blade].state, 2, "it is wedged"); } else { assert!(w.mobs.iter().all(|m| m.gone || m.mode == Mode::Dead)); }
    }
}

/// A lab with a pipe that a plate lets run.
fn piped(of: Stuff) -> (World, usize, usize) {
    let mut w = World::lab(5);
    w.mobs.clear();
    let plate = w.floor.add_thing(ThingKind::Dart, AT.0, AT.1, 0).id;
    assert!(w.pipe_for(plate, of));
    let pipe = w.pull_ends(plate).expect("a chain to it");
    (w, plate, pipe)
}

#[test]
fn a_pipe_runs_while_its_plate_is_down_and_what_comes_out_is_what_was_in_it() {
    for of in [Stuff::Oil, Stuff::Water] {
        let (mut w, _, pipe) = piped(of);
        w.pools.cells.clear();
        let full = w.floor.things[pipe].t;
        stands(&mut w, (3.5, 10.5), 1.);
        assert_eq!(w.floor.things[pipe].t, full, "nobody is on it");
        stands(&mut w, AT, 1.5);
        let left = w.floor.things[pipe].t;
        assert!(left < full - 2. && left > 0.);
        let lies = w.pools.all_of(of);
        assert!((lies - (full - left)).abs() < 0.5, "{lies} of {of:?} lie there, {} came", full - left);
        stands(&mut w, (3.5, 10.5), 1.);
        let then = w.floor.things[pipe].t;
        stands(&mut w, (3.5, 10.5), 1.);
        assert_eq!(w.floor.things[pipe].t, then, "the plate is up");
        stands(&mut w, AT, 6.);
        assert_eq!(w.floor.things[pipe].t, 0., "and there is no more of it than there was");
    }
}

#[test]
fn a_valve_that_is_shut_lets_nothing_by_and_one_that_is_opened_needs_no_plate() {
    let (mut w, _, pipe) = piped(Stuff::Oil);
    let full = w.floor.things[pipe].t;
    w.lab_uses(pipe);
    stands(&mut w, AT, 2.);
    assert_eq!(w.floor.things[pipe].t, full, "it is shut");
    stands(&mut w, (3.5, 10.5), 1.);
    w.lab_uses(pipe);
    stands(&mut w, (3.5, 10.5), 2.);
    let left = w.floor.things[pipe].t;
    assert!(left < full - 4., "a hand has opened it");
    // Broken, it gives up the rest.
    let had = w.pools.all_of(Stuff::Oil);
    w.lab_break(pipe);
    assert!((w.pools.all_of(Stuff::Oil) - had - left).abs() < 0.5);
}

/// Uses what is offered until it says something else than this. How often that was.
fn uses(w: &mut World, says: &str) -> usize {
    let mut n = 0;
    while n < 9 {
        let a = Some(w.player.face);
        w.step(&Input { aim: a, ..Default::default() });
        if w.prompt.as_ref().is_none_or(|p| p.text != says) { break; }
        w.step(&Input { aim: a, use_: true, ..Default::default() });
        n += 1;
    }
    n
}

#[test]
fn a_bow_is_taken_down_and_hung_elsewhere_and_shoots_whoever_goes_through_its_wire() {
    let Rig { mut w, plate, bow } = rig();
    let weight = w.floor.things.iter().find(|t| t.kind == ThingKind::Sinker && t.n == bow as i32 + 2).unwrap().id;
    let before = |w: &mut World, i: usize| { let t = &w.floor.things[i]; let (o, x, y) = (t.out(), t.x, t.y); let p = &mut w.player; (p.x, p.y, p.face) = (x + o.0 * 0.8, y + o.1 * 0.8, (-o.1).atan2(-o.0)); (p.px, p.py) = (p.x, p.y); };
    // A notch in it comes along.
    w.lab_lacks(bow, |k| k % 9 == 0);
    let left = w.prop(bow).unwrap().body.left;
    before(&mut w, weight);
    assert_eq!(uses(&mut w, "Take it off the wall"), 1, "{:?}", w.prompt);
    assert!(w.floor.things[weight].gone && w.player.gear.piece.as_ref().is_some_and(|p| p.figure == Figure::Sinker));
    // The weight is laid by, and the bow let off, or it would still be drawn.
    before(&mut w, bow);
    assert_eq!(uses(&mut w, "Take it off the wall"), 0, "it is drawn");
    stands(&mut w, AT, 1.);
    assert_eq!(w.floor.things[bow].state, SLACK);
    // Its dart has only just hit, and a hand that is hurt takes nothing.
    w.lab_uses(bow);
    assert!(!w.floor.things[bow].gone);
    stands(&mut w, (AT.0, AT.1 + 2.), 1.);
    w.lab_uses(bow);
    assert!(w.floor.things[bow].gone && w.pull_ends(plate).is_none(), "nothing pulls at a bow that is not there");
    assert_eq!(w.player.gear.piece.as_ref().map(|p| (p.figure, p.body.left)), Some((Figure::Wallbow, left)));
    assert!(w.lost.iter().any(|l| l.figure == Figure::Sinker), "one hand holds one of them");
    let p = w.player.gear.piece.as_ref().unwrap();
    let mut parts = vec![];
    gem_matter::pose(p.figure, gem_matter::Act::Idle, 0., &mut parts);
    let all: Vec<_> = gem_matter::plan(p.figure).slots.iter().zip(&p.body.skin).filter(|(_, s)| s.held).map(|(k, _)| parts[k.part as usize].put(k.at)).collect();
    let mean = all.iter().fold(gem_matter::V::default(), |a, q| a + *q) * (1. / all.len() as f32);
    assert!((mean - p.grip.0).len() < 0.35, "it is carried by its middle, not {} off", (mean - p.grip.0).len());
    // Along the west wall, where nothing hung before.
    let home = (3.5, 8.5);
    w.floor.things.iter_mut().filter(|t| (t.y - home.1).abs() < 1.6 && !matches!(t.kind, ThingKind::Dart | ThingKind::Line)).for_each(|t| t.gone = true);
    for f in &mut w.floor.flags { *f &= !map::SOLID; }
    let wall = (0..9).map(|k| home.0 - k as f32).find(|x| w.floor.tiles[w.floor.idx(x - 1., home.1)] == Tile::Wall).unwrap();
    let p = &mut w.player; (p.x, p.y, p.px, p.py, p.face) = (wall + 0.2, home.1, wall + 0.2, home.1, std::f32::consts::PI);
    assert_eq!(uses(&mut w, "Hang the bow here"), 1, "{:?}", w.prompt);
    let bow = w.floor.things.iter().find(|t| t.kind == ThingKind::Wallbow && !t.gone).unwrap().id;
    assert_eq!(w.prop(bow).unwrap().body.left, left);
    for _ in 0..240 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
    assert!(w.floor.things[bow].state != READY, "nothing draws it");
    let id = w.lost.iter().find(|l| l.figure == Figure::Sinker).unwrap().id;
    w.lab_takes(id);
    w.player.face = std::f32::consts::PI;
    assert_eq!(uses(&mut w, "Hang the weight beside it"), 1, "{:?}", w.prompt);
    // Four darts out of what is in the pouch.
    for s in [Stuff::Wood, Stuff::Iron] { w.lab_store(s, 900); }
    w.lab_uses(bow);
    assert_eq!(w.floor.things[bow].v, 4);
    let p = &mut w.player; (p.x, p.y, p.px, p.py) = (wall + 5., home.1, wall + 5., home.1);
    p.items = vec![gem_core::data::Item::Snare];
    w.step(&Input { aim: Some(0.), slot: 1, ..Default::default() });
    for _ in 0..gem_core::tuning::item_use::SET.0 { w.step(&Input::default()); }
    let wire = w.floor.things.iter().find(|t| t.kind == ThingKind::Snare && !t.gone).expect("it is laid").id;
    assert_eq!(w.pull_ends(wire), Some(bow));
    let p = &mut w.player; (p.x, p.y, p.px, p.py) = (wall + 3., home.1 + 3., wall + 3., home.1 + 3.);
    for _ in 0..300 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); }
    assert!(w.floor.things[bow].state == READY && w.floor.things[bow].v == 4, "nobody was in it, state {} v {}", w.floor.things[bow].state, w.floor.things[bow].v);
    let g = w.lab_guard(wall + 5., home.1, false);
    for _ in 0..90 { w.player.lives = 9; for m in w.mobs.iter_mut().filter(|m| m.id == g && m.mode != Mode::Dead) { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = (wall + 5., home.1); } w.step(&Input { aim: Some(0.), ..Default::default() }); }
    assert!(w.mobs.iter().all(|m| m.id != g || m.gone || m.mode == Mode::Dead), "the dart has him");
    assert!(!w.floor.things[wire].gone && w.floor.things[bow].v < 4, "and the wire is there for the next");
}

#[test]
fn beside_a_bow_of_the_dungeon_a_snare_stays_a_snare() {
    let mut r = rig();
    r.put(AT.0 + 1.5, AT.1);
    r.w.player.items = vec![gem_core::data::Item::Snare];
    r.w.step(&Input { aim: Some(0.), slot: 1, ..Default::default() });
    for _ in 0..gem_core::tuning::item_use::SET.0 { r.w.step(&Input::default()); }
    let wire = r.w.floor.things.iter().find(|t| t.kind == ThingKind::Snare && !t.gone).expect("it is laid").id;
    assert!(r.w.pull_ends(wire).is_none());
}

fn loaded(what: u8) -> Rig {
    let mut r = rig();
    r.w.floor.things[r.bow].v = what;
    r
}

#[test]
fn the_bomb_has_a_fuse_and_the_guard_can_set_it_off() {
    let mut r = loaded(casts::POWDER);
    let g = r.guard(AT.0);
    assert_eq!(r.wait(1.), 1);
    let b = r.w.floor.things.iter().find(|t| t.kind == ThingKind::Bomb && t.on && !t.gone).expect("a lit bomb");
    assert!((b.x - AT.0).abs() < 0.1 && b.t > 1. && !r.dead(g));
    r.wait(3.);
    assert!(r.dead(g));
    assert_eq!((r.of(r.bow).v, r.on_floor()), (0, 0));
}

#[test]
fn the_bile_that_missed_a_guard_eats_the_chain_where_it_lands() {
    let mut r = loaded(casts::BILE);
    r.w.lab_pillar(11.5, AT.1);
    let g = r.guard(AT.0);
    r.wait(1.);
    assert!(!r.dead(g));
    assert!(r.w.pools.on(12, 7, |s| s == Stuff::Bile) > 0.);
    let chain = r.w.floor.things.iter().find(|t| t.kind == ThingKind::Line && t.x == 12.5).unwrap().id;
    r.wait(3.);
    assert!(r.w.prop(chain).is_some_and(|p| (p.body.left as usize) < p.body.skin.len()));
    assert_eq!(r.on_floor(), 0);
}

#[test]
fn the_stone_rolls_into_whoever_pressed_the_plate() {
    let mut r = loaded(casts::STONE);
    let g = r.guard(AT.0);
    r.wait(0.55);
    let stone = r.w.lost.iter().find(|l| l.figure == Figure::Roundstone).expect("a stone");
    assert!(stone.v.0 < -1.);
    for stuff in [Stuff::Stone, Stuff::Iron] { assert!(stone.body.skin.iter().any(|s| s.held && s.stuff == stuff)); }
    r.w = World::save_unpack(&r.w.save_pack()).0.expect("a rolling stone");
    r.wait(1.5);
    assert!(r.dead(g), "stone at {:?}", r.w.lost.iter().filter(|l| l.figure == Figure::Roundstone).map(|l| (l.at, l.v)).take(4).collect::<Vec<_>>());
    assert_eq!(r.of(r.bow).v, 0);
}

#[test]
fn a_load_in_flight_is_still_the_same_after_a_save() {
    for what in [casts::BILE, casts::POWDER] {
        let mut r = loaded(what);
        let f = casts::load(r.of(r.bow)).unwrap();
        r.guard(AT.0);
        r.wait(0.55);
        assert_eq!(r.w.darts()[0].figure(), f);
        r.w = World::save_unpack(&r.w.save_pack()).0.expect("a save");
        assert_eq!(r.w.darts()[0].figure(), f);
        r.wait(1.);
        assert!(r.w.darts().is_empty() && r.of(r.bow).v == 0);
    }
}

#[test]
fn a_bomb_taken_out_by_hand_is_safe_and_can_be_kept() {
    let mut r = loaded(casts::POWDER);
    let (x, y) = r.at_bow();
    assert_eq!(r.offered(x, y, 0., 0.).as_deref(), Some("Take the bomb out of the bow"));
    r.uses(0., 0.);
    assert_eq!(r.of(r.bow).v, 0);
    assert!(r.w.floor.things.iter().any(|t| t.kind == ThingKind::Drop && t.n == Item::Bomb as i32 && !t.gone) || r.w.player.items.contains(&Item::Bomb));
    r.put(3.5, 10.5);
    assert_eq!(r.tread(3.), 0);
}

#[test]
fn fire_in_the_row_burns_the_fuse_short() {
    let mut r = loaded(casts::POWDER);
    r.w.lab_light(13.5, AT.1);
    let g = r.guard(AT.0);
    r.wait(0.85);
    let b = r.w.floor.things.iter().find(|t| t.kind == ThingKind::Bomb && t.on && !t.gone).expect("a lit bomb");
    assert!(b.t <= tuning::traps::HOT_FUSE, "fuse {}", b.t);
    r.wait(0.5);
    assert!(r.dead(g));
}

#[test]
fn a_pillar_stops_the_stone_before_the_plate() {
    let mut r = loaded(casts::STONE);
    r.w.lab_pillar(12.5, AT.1);
    let g = r.guard(AT.0);
    r.wait(1.5);
    assert_eq!(r.of(r.bow).v, 0);
    assert!(!r.dead(g));
    assert!(r.w.lost.iter().any(|l| l.figure == Figure::Roundstone && l.at.0 > 12.5));
}

/// However it comes to rest: even square in a doorway it is pushed on, or worn away, by whoever wants to pass.
#[test]
fn a_stone_in_a_doorway_shuts_nobody_in() {
    let mut w = World::lab_door(3, Biome::Timber);
    let (x, y, face) = (w.player.x, w.player.y, w.player.face);
    let (s, c) = face.sin_cos();
    let d = w.floor.doors.iter().position(|d| (d.center().0 - x).hypot(d.center().1 - y) < 2.6).expect("a door");
    w.lab_off_hinges(d);
    w.lost.clear();
    w.lab_stone(x + c * 2., y + s * 2.);
    let mut past = false;
    for _ in 0..60 * 20 {
        w.player.lives = 9;
        w.step(&Input { aim: Some(face), mx: c, my: s, ..Default::default() });
        w.audit().unwrap();
        past |= (w.player.x - x) * c + (w.player.y - y) * s > 3.;
        if past { break; }
    }
    assert!(past, "stands at {}, {} from {x}, {y}", w.player.x, w.player.y);
}

#[test]
fn a_broken_chain_keeps_every_load_in_its_bow() {
    for what in [casts::BILE, casts::POWDER, casts::STONE] {
        let mut r = loaded(what);
        let link = r.of(r.plate).n as usize - 2;
        r.w.floor.things[link].gone = true;
        r.tread(1.);
        assert_eq!((r.of(r.bow).v, r.of(r.bow).state), (what, READY));
    }
}

#[test]
fn the_player_can_step_out_of_every_loaded_row() {
    for what in [casts::BILE, casts::POWDER, casts::STONE] {
        let mut r = loaded(what);
        r.put(AT.0, AT.1);
        r.wait(0.1);
        assert_eq!(r.of(r.bow).state, machines::SLIPS);
        r.put(AT.0, AT.1 + 2.);
        r.wait(4.);
        assert_eq!(r.of(r.bow).v, 0);
        assert_eq!(r.w.player.safe_until, 0., "hit by load {what}");
    }
}

/// Found by `examples/fuzz.rs --mode break --seed 3 --steps 1200`: read back, a blade whose rope was cut was gone.
#[test]
fn a_blade_that_swings_without_its_rope_comes_back_swinging() {
    let at = gem_core::scene::Place::ALL[3];
    // The room is generated. Find a hanging blade before cutting its rope.
    let (seed, mut w, blade) = (5..65).find_map(|seed| {
        let w = World::lab_at(seed, at);
        let blade = w.floor.things.iter().position(|t| t.kind == ThingKind::Pendulum && !t.gone)?;
        w.floor.things.iter().any(|t| t.kind == ThingKind::Rope && !t.gone && t.n == blade as i32).then_some((seed, w, blade))
    }).expect("a blade hanging by a rope in a generated lab");
    for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Rope && t.n == blade as i32) { t.gone = true; }
    w.floor.things[blade].state = gem_core::pendulums::SWINGS;
    let text = w.lab_text(seed, at);
    let (r, ..) = World::lab_read(&text).unwrap();
    assert!(!r.floor.things[blade].gone && r.floor.things[blade].state == gem_core::pendulums::SWINGS);
    assert_eq!(r.lab_text(seed, at), text);
}

// ------------------------------------------------------------ what is let go
fn goes_on(w: &mut World, secs: f32, mut each: impl FnMut(&mut World)) { for _ in 0..(secs * 60.) as u32 { each(w); w.player.lives = 9; w.step(&Input { aim: Some(w.player.face), ..Default::default() }); w.audit().unwrap(); } }
fn sets(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }

#[test]
fn a_grate_comes_down_when_its_rope_goes_and_goes_up_again() {
    let (mut w, i) = World::lab_with(3, ThingKind::Grate);
    let door = w.floor.things[i].n as usize;
    goes_on(&mut w, 2., |_| {});
    assert!(w.floor.doors[door].grate_until <= w.time, "it hangs");
    let cleat = w.floor.things.iter().find(|t| t.kind == ThingKind::Cleat && t.n == i as i32 && !t.gone).expect("a cleat").id;
    assert_eq!(w.grate_at(cleat), Some(door));
    w.lab_use(cleat);
    goes_on(&mut w, 1.5, |_| {});
    assert!(w.floor.doors[door].grate_until > w.time && w.floor.things[i].gone, "it is down");
    let (cx, cy) = w.floor.doors[door].center();
    let mut before = w.clone();
    let said = [(1.2, 0.), (-1.2, 0.), (0., 1.2), (0., -1.2)].into_iter().find_map(|(x, y)| {
        sets(&mut before, cx + x, cy + y);
        before.step(&Input { aim: Some((-y).atan2(-x)), ..Default::default() });
        before.prompt.clone().filter(|p| p.text.contains("grate"))
    });
    assert!(said.as_ref().is_some_and(|p| !p.ok && p.text.contains("by itself")), "whoever stands before it is told how it opens: {said:?}");
    assert!(w.floor.things.iter().all(|t| t.kind != ThingKind::Rope || t.n != i as i32 || t.gone), "and its rope with it");
    goes_on(&mut w, tuning::GRATE_S + 0.5, |_| {});
    assert!(w.floor.doors[door].grate_until <= w.time, "nobody is shut in for long");
}
/// It strikes whoever is under it, once, and comes to rest only when he is out.
#[test]
fn a_grate_does_not_come_to_rest_on_anybody() {
    let (mut w, i) = World::lab_with(3, ThingKind::Grate);
    let door = w.floor.things[i].n as usize;
    let (x, y) = { let t = w.floor.doors[door].tiles().next().unwrap(); (t.0 as f32 + 0.5, t.1 as f32 + 0.5) };
    let (from, hearts) = ((w.player.x, w.player.y), w.stats.lives_lost);
    let cleat = w.floor.things.iter().find(|t| t.kind == ThingKind::Cleat && t.n == i as i32 && !t.gone).expect("a cleat").id;
    w.player.safe_until = 0.;
    w.lab_use(cleat);
    goes_on(&mut w, 3., |w| sets(w, x, y));
    assert_eq!(w.stats.lives_lost, hearts + 1);
    assert!(w.floor.doors[door].grate_until <= w.time, "it is held up");
    sets(&mut w, from.0, from.1);
    goes_on(&mut w, 0.5, |_| {});
    assert!(w.floor.doors[door].grate_until > w.time, "and now it is down");
}
#[test]
fn a_hatch_bears_whoever_walks_on_it_until_it_is_let_go() {
    let (mut w, i) = World::lab_with(3, ThingKind::Hatch);
    let (x, y, n) = { let t = &w.floor.things[i]; (t.x, t.y, t.n) };
    let of: Vec<usize> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Hatch && t.n == n).map(|t| t.id).collect();
    assert!(of.len() >= 4);
    let from = (w.player.x, w.player.y);
    goes_on(&mut w, 6., |w| sets(w, x, y));
    assert!(of.iter().all(|i| !w.floor.things[*i].gone), "it bears");
    sets(&mut w, from.0, from.1);
    let g = w.lab_guard(x, y, true);
    let lever = w.floor.things.iter().find(|t| t.kind == ThingKind::Lever && of.contains(&w.pull_ends(t.id).unwrap_or(usize::MAX))).expect("a lever").id;
    let depth = w.depth;
    w.lab_use(lever);
    goes_on(&mut w, 1.5, |_| {});
    assert!(of.iter().all(|i| w.floor.things[*i].gone), "all of it went");
    assert!(w.mobs.iter().all(|m| m.id != g || m.gone), "and he with it");
    assert_eq!(w.depth, depth, "whoever stood off it is where he was");
    sets(&mut w, x, y);
    goes_on(&mut w, 3., |_| {});
    assert_eq!(w.depth, depth + 1, "a way down for whoever steps in");
}
#[test]
fn a_cart_runs_down_its_slope_over_whoever_is_in_the_way() {
    let (mut w, i) = World::lab_with(1, ThingKind::Cart);
    let (x, y, (s, c)) = { let t = &w.floor.things[i]; (t.x, t.y, t.face.sin_cos()) };
    goes_on(&mut w, 3., |_| {});
    assert_eq!((w.floor.things[i].x, w.floor.things[i].y), (x, y), "the wedge holds it");
    let at = (x + c * 3., y + s * 3.);
    let g = w.lab_guard(at.0, at.1, false);
    let hp = w.mobs.iter().find(|m| m.id == g).unwrap().hp;
    w.lab_use(i);
    let mut hurt = false;
    goes_on(&mut w, 12., |w| { if let Some(m) = w.mobs.iter_mut().find(|m| m.id == g) { hurt |= m.hp < hp; if !hurt { (m.x, m.y) = at; } } else { hurt = true; } });
    let t = &w.floor.things[i];
    println!("{:.1} tiles", (t.x - x).hypot(t.y - y));
    assert!(hurt && (t.x - x).hypot(t.y - y) > 2.5 && (t.gone || t.state == carts::STANDS), "hurt {hurt}, from {x},{y} to {},{}", t.x, t.y);
}
/// Wherever one comes to rest on real floors, all that could be walked to can be walked to still, but for the tile it stands on.
#[test]
fn a_cart_that_has_run_bars_no_way() {
    let mut runs = 0;
    for seed in gem_asked::seeds(40) {
        let mut w = World::new(seed * 7919 + 5, data::Delver::ALL[0]);
        for depth in 1..=3 {
            if depth > 1 { w.lab_goes(depth); }
            let all: Vec<usize> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Cart && !t.gone).map(|t| t.id).collect();
            if all.is_empty() { continue; }
            w.mobs.clear();
            let was = w.floor.careful();
            for i in &all { w.lab_use(*i); }
            goes_on(&mut w, 14., |_| {});
            let now = w.floor.careful();
            let under: Vec<usize> = all.iter().filter(|i| !w.floor.things[**i].gone).map(|i| w.floor.idx(w.floor.things[*i].x, w.floor.things[*i].y)).collect();
            assert!(all.iter().all(|i| w.floor.things[*i].gone || w.floor.things[*i].state == carts::STANDS), "seed {seed} depth {depth}: it is at rest");
            for k in 0..was.len() { assert!(!was[k] || now[k] || under.contains(&k), "seed {seed} depth {depth}: tile {k} is cut off"); }
            runs += all.len();
        }
    }
    println!("{runs} carts have run");
}
/// How many there are, and that each of them can be used.
#[test]
fn grates_hatches_and_carts_are_on_real_floors() {
    let (mut grates, mut hatches, mut runs) = (0, 0, 0);
    for seed in gem_asked::seeds(40) {
        let mut w = World::new(seed * 7919 + 5, data::Delver::ALL[0]);
        for depth in 1..=3 {
            if depth > 1 { w.lab_goes(depth); }
            for t in w.floor.things.iter().filter(|t| !t.gone) {
                match t.kind {
                    ThingKind::Grate => { grates += 1; assert!(w.floor.things.iter().any(|c| c.kind == ThingKind::Cleat && w.grate_at(c.id) == Some(t.n as usize)), "seed {seed} depth {depth}"); }
                    ThingKind::Cart => runs += 1,
                    ThingKind::Lever => if w.pull_ends(t.id).is_some_and(|h| w.floor.things[h].kind == ThingKind::Hatch) { hatches += 1; },
                    _ => {}
                }
            }
        }
    }
    println!("{grates} grates, {hatches} hatches, {runs} carts");
    if gem_asked::all("how many there are on 120 floors") { assert!(grates > 20 && hatches > 8 && runs > 5, "{grates}, {hatches}, {runs}"); }
}
