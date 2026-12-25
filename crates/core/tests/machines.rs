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
fn every_plate_on_a_floor_has_a_bow() {
    let mut loads = [0; 3];
    let (mut with, mut without) = (0, 0);
    for seed in 0..40 { for depth in 1..=3 {
        let w = World::lab_on(Floor::generate(seed * 7919 + 5, depth, Options::default()));
        for t in w.floor.things.iter().filter(|t| loads::load(t).is_some()) {
            assert!(depth > 1);
            loads[(t.v - loads::POWDER) as usize] += 1;
        }
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Dart) {
            if t.gone { without += 1; continue; }
            with += 1;
            assert!(pulls_a_bow(&w, t.id), "seed {seed} depth {depth}");
        }
    } }
    println!("{with} with a bow, {without} without, {loads:?} heavy loads");
    assert!(loads.iter().all(|n| *n > 0), "{loads:?}");
    assert!(with > without * 2, "{with} and {without}");
}
/// What a dart, a sword and a stone weigh beside what sets a plate off.
#[test]
fn a_stone_or_a_sword_sets_a_plate_off_and_a_dart_does_not() {
    for f in [Figure::DartBolt, Figure::ArmSword, Figure::Rattle, Figure::Urn, Figure::Barrel] { println!("{f:?} {:.0}", World::lab_weighs(f)); }
    let mut r = rig();
    r.w.lab_piece(Figure::DartBolt, AT.0, AT.1, 0.1);
    assert_eq!(r.wait(2.), 0);
    r.w.lab_piece(Figure::Urn, AT.0, AT.1, 0.6);
    assert_eq!(r.wait(3.), 1);
}

#[test]
fn nothing_that_came_off_a_wall_lies_over_a_chain() {
    let (mut all, mut crumbs) = (0, 0);
    for seed in 0..12u32 {
        let w = World::lab_on(Floor::generate(seed * 7919 + 5, seed % 3 + 1, Options::default()));
        crumbs += w.floor.crumbs.lie.len();
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Line) { all += 1; assert!(w.floor.crumbs.on(w.floor.idx(t.x, t.y)).is_none(), "seed {seed}: {} {}", t.x, t.y); }
    }
    assert!(all > 0 && crumbs > all, "{all} tiles of chain, {crumbs} of crumbs");
}

fn loaded(what: u8) -> Rig {
    let mut r = rig();
    r.w.floor.things[r.bow].v = what;
    r
}

#[test]
fn the_bomb_has_a_fuse_and_the_guard_can_set_it_off() {
    let mut r = loaded(loads::POWDER);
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
    let mut r = loaded(loads::BILE);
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
    let mut r = loaded(loads::STONE);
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
    for what in [loads::BILE, loads::POWDER] {
        let mut r = loaded(what);
        let f = loads::load(r.of(r.bow)).unwrap();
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
    let mut r = loaded(loads::POWDER);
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
    let mut r = loaded(loads::POWDER);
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
    let mut r = loaded(loads::STONE);
    r.w.lab_pillar(12.5, AT.1);
    let g = r.guard(AT.0);
    r.wait(1.5);
    assert_eq!(r.of(r.bow).v, 0);
    assert!(!r.dead(g));
    assert!(r.w.lost.iter().any(|l| l.figure == Figure::Roundstone && l.at.0 > 12.5));
}

#[test]
fn a_broken_chain_keeps_every_load_in_its_bow() {
    for what in [loads::BILE, loads::POWDER, loads::STONE] {
        let mut r = loaded(what);
        let link = r.of(r.plate).n as usize - 2;
        r.w.floor.things[link].gone = true;
        r.tread(1.);
        assert_eq!((r.of(r.bow).v, r.of(r.bow).state), (what, READY));
    }
}

#[test]
fn the_player_can_step_out_of_every_loaded_row() {
    for what in [loads::BILE, loads::POWDER, loads::STONE] {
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
