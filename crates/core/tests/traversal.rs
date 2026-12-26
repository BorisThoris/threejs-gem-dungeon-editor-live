use gem_core::{Input, World, Weapon};
use gem_core::map::ThingKind;
use gem_core::state::{Act, Ev};
use gem_core::wounds::Ail;

fn course() -> World {
    let mut w = World::lab_course(7);
    w.mobs.clear();
    w
}
fn steps(w: &mut World, n: usize, input: Input) {
    for _ in 0..n { w.step(&input); }
}
fn east() -> Input { Input { mx: 1., aim: Some(0.), ..Default::default() } }

#[test]
fn the_jump_carries_momentum_and_the_load_and_bad_leg_take_height() {
    fn jump(mut w: World) -> f32 {
        steps(&mut w, 10, east());
        w.step(&Input { jump: true, ..east() });
        let (x, mut high) = (w.player.x, w.player.z);
        for _ in 0..60 {
            w.step(&Input::default());
            high = high.max(w.player.z);
        }
        assert!(w.player.x > x + 0.25);
        assert_eq!((w.player.z, w.player.vz), (0., 0.));
        high
    }
    let light = course();
    let mut laden = light.clone();
    laden.lab_gear(0., true, false);
    laden.player.weapons.extend([Weapon::Maul, Weapon::Ram, Weapon::Greatsword]);
    let mut sore = light.clone();
    sore.lab_wound(Ail::Leg, 1.);
    let (a, b, c) = (jump(light), jump(laden), jump(sore));
    assert!(a > 0.55 && b < a - 0.08 && c < a - 0.08, "{a} {b} {c}");
}

#[test]
fn the_jump_lifts_during_a_swing_and_sounds_once_at_takeoff() {
    let mut w = World::lab(7);
    w.mobs.clear();
    w.step(&Input { attack: true, ..east() });
    assert_eq!(w.player.act, Act::Attack);
    w.events.clear();
    let ground = w.player.z;
    w.step(&Input { jump: true, ..east() });
    assert!(w.player.z > ground && w.player.vz > 0., "the swing swallowed a jump");
    steps(&mut w, 9, east());
    assert!(w.player.z > ground + 0.3);
    assert_eq!(w.events.iter().filter(|e| e.kind == Ev::Jump).count(), 1);
    steps(&mut w, 55, Input::default());
    assert_eq!((w.player.z, w.player.vz), (ground, 0.));
    assert!(w.events.iter().any(|e| e.kind == Ev::Land));
}

#[test]
fn the_jump_is_not_swallowed_by_a_riser_underfoot() {
    let mut w = course();
    w.lab_stand(4.99, 7.5);
    let at = w.floor.idx(5.5, 7.5);
    w.floor.ground[at] = 0.20;
    w.player.vx = 2.5;
    w.step(&Input { jump: true, ..east() });
    assert!(w.player.x > 5. && w.player.z > 0.20 && w.player.vz > 0.,
        "a shallow rise took the jump at ({}, {}), vertical speed {}", w.player.x, w.player.z, w.player.vz);
}

#[test]
fn the_low_passage_checks_clearance_and_the_slide_spends_speed() {
    let mut w = course();
    steps(&mut w, 49, Input { sprint: true, ..east() });
    assert!(w.player.x < 7., "stood through low roof at {}", w.player.x);
    w.lab_stand(4.2, 7.5);
    steps(&mut w, 16, Input { sprint: true, ..east() });
    let was = w.player.vx;
    w.step(&Input { low: true, sprint: true, ..east() });
    assert!(w.player.motion.slide && w.player.vx < was);
    for _ in 0..50 {
        if w.player.x > 7.25 { break; }
        w.step(&east());
    }
    assert!((7.25..8.).contains(&w.player.x), "low at {}", w.player.x);
    w.step(&Input { low: true, ..east() });
    steps(&mut w, 15, Input::default());
    assert!(w.player.motion.bend > 0.9, "stood under the roof");
    steps(&mut w, 100, east());
    assert!(w.player.x > 9.35 && w.player.motion.bend == 0.);
}

#[test]
fn the_air_kick_contacts_once_and_needs_no_second_ground_trace() {
    let mut w = course();
    let target = w.lab_guard(5.15, 7.5, false);
    let foe = w.mobs.iter_mut().find(|m| m.id == target).unwrap();
    foe.set(gem_core::state::Mode::Stagger);
    foe.timer = 1.;
    let start = foe.x;
    w.events.clear();
    w.step(&Input { jump: true, kick: true, ..east() });
    assert!(w.player.motion.air_kick && w.player.act == Act::Kick && w.player.vx > 5.);
    steps(&mut w, 44, Input::default());
    assert_eq!(w.events.iter().filter(|e| e.kind == Ev::Kick).count(), 1);
    assert!(w.mobs.iter().find(|m| m.id == target).unwrap().x > start + 0.3);
    assert_eq!(w.player.vz, 0.);
}

#[test]
fn the_rope_holds_across_segments_then_gives_way() {
    let mut w = course();
    w.lab_stand(5.0, 4.5);
    w.step(&Input { jump: true, ..east() });
    let first = w.player.motion.rope.expect("one hand holds");
    steps(&mut w, 56, east());
    let last = w.player.motion.rope.expect("hands still hold");
    assert_ne!(first, last);
    assert!(w.player.z > 1., "only rose {}", w.player.z);
    assert_eq!(w.floor.things[last].kind, ThingKind::Rope);
    w.floor.things[last].gone = true;
    w.step(&Input::default());
    assert!(!w.player.climbing() && w.player.vz < 0.);
    steps(&mut w, 90, Input::default());
    assert_eq!(w.player.z, 0.);
}

#[test]
fn a_reachable_edge_can_be_hauled_and_a_deep_basin_can_be_swum() {
    let mut w = course();
    assert_eq!(w.stream_deep(5.5, 7.5), 0.);
    w.lab_stand(10.3, 4.5);
    w.step(&Input { jump: true, ..east() });
    let mut hauled = false;
    for _ in 0..65 {
        w.step(&east());
        hauled |= w.player.motion.mantle.is_some();
    }
    assert!(hauled && w.player.x > 11., "hauled {hauled} at ({}, {})", w.player.x, w.player.z);
    w.lab_stand(13.5, 9.5);
    let deep = w.stream_deep(13.5, 9.5);
    steps(&mut w, 20, Input::default());
    assert!(w.player.motion.swim, "water depth {deep}");
    let x = w.player.x;
    steps(&mut w, 14, Input { mx: -1., ..Default::default() });
    assert!(w.player.motion.swim && w.player.x < x - 0.1);
    for k in 0..180 {
        if w.player.x < 10.8 { break; }
        w.step(&Input { mx: -1., jump: k % 20 == 0, ..Default::default() });
    }
    assert!(w.player.x < 10.8 && !w.player.motion.swim, "left the pool at ({}, {})", w.player.x, w.player.z);
}

#[test]
fn movement_in_flight_survives_an_exact_save() {
    let mut a = World::new(7, gem_core::Delver::Vagrant);
    a.step(&Input { jump: true, ..Default::default() });
    a.step(&Input { low: true, ..Default::default() });
    assert!(a.player.vz > 0. && a.player.motion.low && a.player.motion.bend > 0.);
    let (b, other) = World::save_unpack(&a.save_pack());
    assert!(!other);
    let mut b = b.expect("exact save");
    assert_eq!((a.player.motion, a.player.z, a.player.vz), (b.player.motion, b.player.z, b.player.vz));
    steps(&mut a, 55, Input::default());
    steps(&mut b, 55, Input::default());
    assert_eq!((a.player.motion, a.player.z, a.player.vz), (b.player.motion, b.player.z, b.player.vz));
}
