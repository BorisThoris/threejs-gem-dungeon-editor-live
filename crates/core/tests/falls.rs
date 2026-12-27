//! What a falling creature can land on, and what happens when it leaves.

use gem_core::map::{MobKind, ThingKind};
use gem_core::state::{Ev, Input, Mob, Mode};
use gem_core::World;

fn room() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.floor.tall = true;
    w.floor.ceil.fill(8.);
    for t in &mut w.floor.things { t.gone = true; }
    w
}

fn stands(w: &mut World, kind: MobKind, x: f32, z: f32) -> u32 {
    let id = w.lab_beast(kind, x, 5.5);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.set(Mode::Stagger);
    (m.timer, m.z, m.pz, m.stood) = (9., z, z, (m.x, m.y));
    id
}

fn of(w: &World, id: u32) -> &Mob { w.mobs.iter().find(|m| m.id == id).expect("still there") }

#[test]
fn a_falling_rat_lands_on_a_guard_then_falls_when_the_guard_leaves() {
    for reverse in [false, true] {
        let mut w = room();
        let guard = stands(&mut w, MobKind::Bonehand, 9.5, 0.);
        let rat = stands(&mut w, MobKind::Rat, 9.5, 2.2);
        let clear = stands(&mut w, MobKind::Rat, 11., 2.2);
        if reverse { w.mobs.reverse(); }
        for _ in 0..45 { w.step(&Input::default()); }
        let (height, speed) = (of(&w, rat).z, of(&w, rat).vz);
        assert!(height > 0.6 && speed.abs() < 1e-4, "the rat should land above the floor, at {height} going {speed}");
        assert!(of(&w, clear).z.abs() < 1e-4, "the other rat has only the floor under it, at {}", of(&w, clear).z);
        for _ in 0..12 {
            w.events.clear();
            w.step(&Input::default());
            assert!(of(&w, rat).z > 0.6 && !w.events.iter().any(|e| e.kind == Ev::Land), "the rat rests while the guard moves in place");
        }
        let t = of(&w, rat).t;
        let m = w.mobs.iter_mut().find(|m| m.id == guard).unwrap();
        let by = 7. - m.x;
        if let Some(l) = &mut m.limp { for bone in &mut l.limbs { bone.at.0 += by; } }
        (m.x, m.px, m.stood) = (7., 7., (7., m.y));
        w.step(&Input::default());
        let m = of(&w, rat);
        assert!(m.vz < 0. && m.t == t, "the rat starts falling without time to act, going {} at {} from {t}", m.vz, m.t);
        for _ in 0..40 { w.step(&Input::default()); }
        let m = of(&w, rat);
        assert!(m.z.abs() < 1e-4 && m.vz.abs() < 1e-4, "the rat lands at {}, going {}", m.z, m.vz);
        w.audit().unwrap();
    }
}

#[test]
fn a_falling_rat_can_land_on_a_body_that_has_come_to_rest() {
    let mut w = room();
    let guard = stands(&mut w, MobKind::Golem, 9.5, 0.);
    w.mobs[0].hp = 1;
    for _ in 0..120 {
        let m = of(&w, guard);
        if m.mode == Mode::Dead { break; }
        let (x, y) = (m.x, m.y);
        w.lab_strikes((x, y + 1.2), (x, y), -0.2, false);
        w.step(&Input::default());
    }
    let body = w.lost.iter().find(|l| l.owner == guard && l.limp.is_some()).expect("the golem leaves its body").id;
    for _ in 0..300 {
        if w.lost.iter().any(|l| l.id == body && l.rests) { break; }
        w.step(&Input::default());
    }
    let l = w.lost.iter().find(|l| l.id == body && l.rests).expect("the body settled");
    let top = gem_matter::plan(l.figure).slots.iter().zip(&l.body.skin)
        .filter(|(s, g)| g.held && !s.thin && s.zone != gem_matter::Zone::Held)
        .map(|(s, _)| l.parts[s.part as usize].put(s.at))
        .max_by(|a, b| a.2.total_cmp(&b.2)).expect("the body has some breadth");
    let rat = stands(&mut w, MobKind::Rat, top.0, top.2 + 0.8);
    let m = w.mobs.iter_mut().find(|m| m.id == rat).unwrap();
    (m.y, m.py, m.stood) = (top.1, top.1, (m.x, top.1));
    for _ in 0..45 { w.step(&Input::default()); }
    let m = of(&w, rat);
    assert!(m.z > 0.08 && m.vz.abs() < 1e-4, "the rat lands at {}, going {}, on a body {} high", m.z, m.vz, top.2);
    w.lost.retain(|l| l.id != body);
    w.step(&Input::default());
    assert!(of(&w, rat).vz < 0. || of(&w, rat).z.abs() < 1e-4, "the rat falls as soon as the body is gone");
    for _ in 0..40 { w.step(&Input::default()); }
    assert!(of(&w, rat).z.abs() < 1e-4, "the floor is at the rat's feet, which are at {}", of(&w, rat).z);
    w.audit().unwrap();
}

#[test]
fn a_guard_loses_its_blow_when_the_deck_goes_and_treads_the_trap_only_after_landing() {
    let mut w = World::lab_levels(5);
    let x = 10.5;
    let y = 5.5;
    let tile = w.floor.idx(x, y);
    let deck = w.floor.deck_over(tile).expect("the north balcony");
    let top = w.floor.deck_faces(deck).1;
    let floor = w.floor.ground_at(x, y);
    let trap = w.floor.add_thing(ThingKind::Spikes, x, y, 0).id;
    let guard = stands(&mut w, MobKind::Bonehand, x, top + 0.8);
    for _ in 0..40 { w.step(&Input::default()); }
    let m = of(&w, guard);
    assert!(m.grounded() && (m.z - top).abs() < 1e-4, "the guard should land on the deck at {top}, at {} going {}", m.z, m.vz);
    assert_eq!(w.floor.things[trap].state, 0, "the floor trap is under the balcony");

    w.mobs.iter_mut().find(|m| m.id == guard).unwrap().set(Mode::Windup);
    w.lab_undeck(x, y);
    w.step(&Input::default());
    let m = of(&w, guard);
    assert!(m.vz < 0. && m.mode == Mode::Stagger, "the guard has lost its footing as well as its blow: {:?}, {}", m.mode, m.vz);
    assert!(!m.grounded());
    for _ in 0..60 {
        w.step(&Input::default());
        let m = of(&w, guard);
        assert_eq!(w.floor.things[trap].state, 0, "the trap armed before the guard had landed, at {} going {}", m.z, m.vz);
        if m.grounded() { break; }
    }
    let m = of(&w, guard);
    assert!(m.grounded() && (m.z - floor).abs() < 1e-4, "the guard lands on the floor, at {} going {}", m.z, m.vz);
    w.step(&Input::default());
    assert_eq!(w.floor.things[trap].state, 1, "the guard now stands on the trap");
    w.audit().unwrap();
}

#[test]
fn a_falling_rat_cannot_step_up_through_a_deck() {
    let mut w = World::lab_levels(5);
    let x = 10.5;
    let y = 5.5;
    let tile = w.floor.idx(x, y);
    let deck = w.floor.deck_over(tile).expect("the north balcony");
    let (under, top) = w.floor.deck_faces(deck);
    let start = top - gem_core::heights::CLIMB + 0.01;
    assert!(start < under);
    let rat = stands(&mut w, MobKind::Rat, x, start);
    w.mobs.iter_mut().find(|m| m.id == rat).unwrap().vz = -1.;
    w.step(&Input::default());
    let m = of(&w, rat);
    assert!(m.z < start && m.vz < 0., "the rat should fall from {start} under {under}, at {} going {}", m.z, m.vz);
    for _ in 0..45 { w.step(&Input::default()); }
    let m = of(&w, rat);
    assert!((m.z - w.floor.ground_at(x, y)).abs() < 1e-4 && m.grounded(), "it lands on the floor at {}, going {}", m.z, m.vz);
    w.audit().unwrap();
}
