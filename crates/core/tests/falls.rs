//! What a falling creature can land on, and what happens when it leaves.

use gem_core::map::{Biome, MobKind, ThingKind, DOOR_H};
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

fn put_delver(w: &mut World, seat: usize, x: f32, y: f32, z: f32) {
    w.by(seat, |w| {
        let p = &mut w.player;
        (p.x, p.y, p.z, p.px, p.py, p.pz, p.vx, p.vy, p.vz, p.stood) = (x, y, z, x, y, z, 0., 0., 0., (x, y));
    });
}

#[test]
fn a_falling_guard_lands_on_a_raised_leaf_until_it_is_removed() {
    let mut setup = room();
    setup.floor.rooms[0].biome = Biome::Cistern;
    setup.floor.ground.fill(0.);
    setup.floor.ceil.fill(5.);
    setup.lab_leaf(9., 7.);
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    put_delver(&mut w, 0, 7.5, 5.5, 0.);
    let door = &mut w.floor.doors[0];
    let (x, y) = door.center();
    (door.barred, door.locked, door.open) = (false, true, 0.7);

    let start = DOOR_H + 0.45;
    let guard = stands(&mut w, MobKind::Bonehand, x, start);
    let m = w.mobs.iter_mut().find(|m| m.id == guard).unwrap();
    (m.y, m.py, m.stood, m.vz) = (y, y, (x, y), -2.);
    (m.face, m.since, m.stuck) = (0., 1., 9.);

    let mut draws_landing = false;
    for _ in 0..24 {
        let m = of(&w, guard);
        let (from, falling) = (m.z, m.vz < 0.);
        w.step(&Input::default());
        let m = of(&w, guard);
        if falling && m.vz.abs() < 1e-4 && (DOOR_H - 0.15..from - 1e-4).contains(&m.z) {
            let [start, before, during, after, end] = [0., 0.125, 0.5, 0.875, 1.]
                .map(|alpha| w.drawn_mob_at(m, alpha).at.2);
            assert!((start - from).abs() < 1e-4 && (before - from).abs() < 1e-4,
                "the descent starts from {from}, drawn at {start} and {before}");
            assert!(during > m.z && during < from,
                "the descent is drawn between {from} and {}, at {during}", m.z);
            assert!((after - m.z).abs() < 1e-4 && (end - m.z).abs() < 1e-4,
                "the descent ends at {}, drawn at {after} and {end}", m.z);
            draws_landing = true;
        }
    }
    let m = of(&w, guard);
    let held = m.z;
    assert!((DOOR_H - 0.15..start - 0.12).contains(&held) && m.vz.abs() < 1e-4,
        "the leaf bears the guard at {held}, going {}", m.vz);
    assert!(draws_landing, "the tick that meets the leaf has fitted interior frames");
    for _ in 0..8 { w.step(&Input::default()); }
    let m = of(&w, guard);
    assert!((m.z - held).abs() < 0.035 && m.vz.abs() < 1e-4,
        "the guard stays on the leaf at {}, going {}", m.z, m.vz);

    w.floor.doors[0].locked = false;
    w.lab_off_hinges(0);
    w.step(&Input::default());
    assert!(of(&w, guard).vz < 0., "the guard falls when the leaf is gone");
    for _ in 0..45 { w.step(&Input::default()); }
    let m = of(&w, guard);
    assert!(m.z.abs() < 1e-4 && m.vz.abs() < 1e-4, "the guard lands on the floor at {}, going {}", m.z, m.vz);
    w.audit().unwrap();
}

#[test]
fn a_falling_rat_can_clear_a_cut_through_a_crate() {
    let mut w = room();
    put_delver(&mut w, 0, 7.5, 5.5, 0.);
    let (x, y) = (9.5, 5.5);
    let crate_id = w.lab_rest(ThingKind::Crate, x, y);
    let rat = stands(&mut w, MobKind::Rat, x, 1.2);
    let m = w.mobs.iter_mut().find(|m| m.id == rat).unwrap();
    (m.face, m.since, m.stuck) = (0., 1., 9.);
    let mut cut = w.clone();
    let mut parts = Vec::new();
    let figure = gem_core::props::stand(&cut.floor.things[crate_id], 0., &mut parts).unwrap();
    let plan = gem_matter::plan(figure);
    cut.lab_lacks(crate_id, |i| {
        let slot = &plan.slots[i];
        (parts[slot.part as usize].put(slot.at).1 - y).abs() < 0.24
    });
    let body = &cut.prop(crate_id).unwrap().body;
    assert!(body.left > 0 && (body.left as usize) < plan.slots.len());

    for _ in 0..45 {
        w.step(&Input::default());
        cut.step(&Input::default());
    }
    let whole = of(&w, rat);
    let lower = of(&cut, rat);
    assert!((0.55..0.95).contains(&whole.z) && whole.vz.abs() < 1e-4,
        "the whole crate bears the rat at {}, going {}", whole.z, whole.vz);
    assert!(lower.z.abs() < 1e-4 && lower.vz.abs() < 1e-4,
        "the rat reaches the floor through the cut at {}, going {}", lower.z, lower.vz);
    assert!(cut.floor.things[crate_id].solid && !cut.floor.things[crate_id].gone);
    w.audit().unwrap();
    cut.audit().unwrap();
}

#[test]
fn a_rising_rat_meets_the_ceiling_with_its_head() {
    let mut w = room();
    put_delver(&mut w, 0, 7.5, 5.5, 0.);
    let (x, y, start, ceiling) = (9.5, 5.5, 0.8, 1.25);
    let rat = stands(&mut w, MobKind::Rat, x, start);
    let m = w.mobs.iter_mut().find(|m| m.id == rat).unwrap();
    (m.vz, m.since, m.stuck) = (5., 1., 9.);
    let mut clear = w.clone();
    let tile = w.floor.idx(x, y);
    w.floor.ceil[tile] = ceiling;

    let (mut met, mut peak, mut free) = (None, start, start);
    for _ in 0..30 {
        let rising = of(&w, rat).vz > 0.;
        w.step(&Input::default());
        clear.step(&Input::default());
        let m = of(&w, rat);
        if rising && m.vz.abs() < 1e-4 { met = Some(m.z); }
        peak = peak.max(m.z);
        free = free.max(of(&clear, rat).z);
    }
    let held = met.expect("the ceiling arrests the rising rat");
    assert!((0.9..ceiling - 0.05).contains(&held) && (peak - held).abs() < 1e-4,
        "the rat reaches {held} at the ceiling {ceiling}, with a peak of {peak}");
    assert!(free > ceiling + 0.25, "without a ceiling the same rise reaches {free}");
}

#[test]
fn a_delver_can_land_on_a_guard_then_leap_from_its_pose() {
    for (x, height, landings) in [(9.5, 2.4, 0), (9.5, 3.1, 1), (11., 2.4, 1)] {
        let mut w = room();
        let guard = stands(&mut w, MobKind::Bonehand, 9.5, 0.);
        put_delver(&mut w, 0, x, 5.5, height);
        let mut heard = Vec::new();
        for _ in 0..50 {
            w.events.clear();
            w.step(&Input::default());
            heard.extend(w.events.iter().filter(|e| e.kind == Ev::Land).map(|e| e.n));
        }
        assert_eq!(heard.len(), landings, "landing sounds from {height} at {x}: {heard:?}");
        assert!(heard.iter().all(|&felt| felt > 0.), "a cushioned catch is silent: {heard:?}");
        if x > 10. {
            assert!(w.player.z.abs() < 1e-4 && w.player.vz == 0., "the missed guard leaves the delver at {}", w.player.z);
            continue;
        }
        assert!(w.player.z > 0.7 && w.player.vz == 0., "the delver lands on the guard at {}, going {}", w.player.z, w.player.vz);
        if landings == 1 { continue; }
        let mut saved = World::save_unpack(&w.save_pack()).0.expect("a delver perched on a guard can be saved");
        saved.step(&Input::default());
        let from = saved.player.z;
        assert!(from > 0.7 && saved.player.vz == 0., "the support is found after the game is read");
        saved.step(&Input { jump: true, ..Default::default() });
        assert!(saved.player.z > from && saved.player.vz > 0., "the delver can push off the creature, at {} going {}", saved.player.z, saved.player.vz);

        let m = w.mobs.iter_mut().find(|m| m.id == guard).unwrap();
        let by = 7. - m.x;
        if let Some(l) = &mut m.limp { for bone in &mut l.limbs { bone.at.0 += by; } }
        (m.x, m.px, m.stood) = (7., 7., (7., m.y));
        w.step(&Input::default());
        assert!(w.player.vz < 0., "the delver loses support when the guard leaves");
        for _ in 0..45 { w.step(&Input::default()); }
        assert!(w.player.z.abs() < 1e-4 && w.player.vz == 0., "the delver now lands on the floor");
        w.audit().unwrap();
        saved.audit().unwrap();
    }
}

#[test]
fn a_rat_can_land_on_the_delver_beneath_it_in_a_party() {
    let mut w = room();
    assert_eq!(w.joins(gem_core::Delver::ALL[1]), Some(1));
    put_delver(&mut w, 0, 7.5, 8.5, 0.);
    put_delver(&mut w, 1, 9.5, 5.5, 0.);
    let rat = stands(&mut w, MobKind::Rat, 9.5, 2.4);
    for _ in 0..50 { w.step_party(&[Input::default(); 2]); }
    let m = of(&w, rat);
    assert!((m.z - w.seat(1).headroom()).abs() < 0.12 && m.vz == 0., "the rat lands at {}, going {}", m.z, m.vz);
    assert!(w.seat(0).z == 0. && w.seat(1).z == 0. && w.seated() == 0);
    put_delver(&mut w, 1, 12.5, 5.5, 0.);
    w.step_party(&[Input::default(); 2]);
    assert!(of(&w, rat).vz < 0., "only the delver beneath the rat had supported it");
    for _ in 0..40 { w.step_party(&[Input::default(); 2]); }
    assert!(of(&w, rat).z.abs() < 1e-4 && of(&w, rat).vz == 0.);
    w.audit().unwrap();
}

#[test]
fn a_deck_stops_a_delver_above_a_creature() {
    let mut w = World::lab_levels(5);
    let x = 10.5;
    let y = 5.5;
    let tile = w.floor.idx(x, y);
    let deck = w.floor.deck_over(tile).expect("the north balcony");
    let top = w.floor.deck_faces(deck).1;
    let ground = w.floor.ground_at(x, y);
    let rat = stands(&mut w, MobKind::Rat, x, ground);
    put_delver(&mut w, 0, x, y, top + 0.9);
    for _ in 0..45 { w.step(&Input::default()); }
    assert!((w.player.z - top).abs() < 1e-4 && w.player.vz == 0., "the delver lands on the deck at {}, going {}", w.player.z, w.player.vz);
    assert!((of(&w, rat).z - w.floor.ground_at(x, y)).abs() < 1e-4 && of(&w, rat).vz == 0.);
    w.audit().unwrap();
}
