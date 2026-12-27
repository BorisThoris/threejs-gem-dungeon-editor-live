//! What a falling creature can land on, and what happens when it leaves.

use gem_core::map::MobKind;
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
        let m = w.mobs.iter_mut().find(|m| m.id == guard).unwrap();
        (m.x, m.px, m.stood) = (7., 7., (7., m.y));
        w.step(&Input::default());
        assert!(of(&w, rat).vz < 0., "the rat starts falling as soon as the guard has left");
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
