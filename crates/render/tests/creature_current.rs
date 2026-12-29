#[path = "fixtures/creature_current.rs"]
mod fixture;
#[path = "fixtures/creature_flight.rs"]
mod flight;
#[path = "fixtures/creature_recoil.rs"]
mod recoil;

#[test]
fn a_rat_rounds_the_wall_on_the_shove_and_current_paths() {
    let (mut world, _) = fixture::stage();
    let path = fixture::advance(&mut world);
    fixture::check(&world, path);
}

#[test]
fn the_current_track_is_clear_after_loading() {
    let (mut world, _) = fixture::stage();
    fixture::advance(&mut world);
    assert_eq!(world.before_current_alpha(0.5), 1.);
    let saved = gem_core::World::save_unpack(&world.save_pack()).0.expect("the scene reads back");
    assert_eq!(saved.before_current_alpha(0.5), 0.5);
}

#[test]
fn a_rat_waits_until_impact_then_draws_the_push() {
    let (mut world, _) = flight::stage(false);
    let path = flight::advance(&mut world, false);
    flight::check(&world, false, path);
}

#[test]
fn a_rat_draws_its_push_and_wall_stop_in_order() {
    let (mut world, _) = flight::stage(true);
    let path = flight::advance(&mut world, true);
    flight::check(&world, true, path);
}

#[test]
fn the_guard_draws_its_grounded_recoil_after_the_launch() {
    let (mut world, _) = recoil::stage();
    let path = recoil::advance(&mut world);
    recoil::check(&world, path);
}

#[test]
fn a_carried_shield_draws_the_same_flight_as_its_guard() {
    let (mut world, _) = flight::stage(false);
    world.mobs.clear();
    let id = world.lab_guard(9.5, 7.5, false);
    world.lab_shield(Some(id));
    let guard = &mut world.mobs[0];
    guard.set(gem_core::Mode::Stagger);
    (guard.timer, guard.face, guard.flung) = (0.4, 0., (18., 0.));
    world.step(&gem_core::Input::default());
    let guard = &world.mobs[0];
    let expected = 18. * gem_core::tuning::DT;
    let draw = |alpha| {
        let drawn = world.drawn_mob_at(guard, alpha);
        let mut shield = Vec::new();
        guard.stand_shield_drawn(&world, drawn, &|_| unreachable!("the guard is clear of any door"), &mut shield, &mut Default::default());
        (drawn.at.0, shield)
    };
    assert!(world.draws_solved_flight_room(0.5));
    let ((x0, start), (x, middle), (x1, end)) = (draw(0.25), draw(0.5), draw(0.749));
    assert!(!middle.is_empty() && (x - x0 - expected * 0.5).abs() < 1e-4 && x1 - x > expected * 0.49);
    for (a, (b, c)) in start.iter().zip(middle.iter().zip(&end)) {
        assert_eq!((a.turn, b.turn), (b.turn, c.turn));
        assert!(((b.at - a.at).0 - (x - x0)).abs() < 1e-5 && ((c.at - b.at).0 - (x1 - x)).abs() < 1e-5,
            "the shield parts follow the same accepted displacement as the guard");
    }
}

#[test]
fn the_flight_track_is_clear_after_loading_or_editing_the_room() {
    let (mut world, _) = flight::stage(false);
    flight::advance(&mut world, false);
    assert!(world.draws_solved_flight_room(0.5));
    let saved = gem_core::World::save_unpack(&world.save_pack()).0.expect("the scene reads back");
    assert!(!saved.draws_solved_flight_room(0.5));
    world.floor.walls.rev += 1;
    assert!(!world.draws_solved_flight_room(0.5));
    for m in &world.mobs { assert_eq!(world.drawn_mob_at(m, 0.5).at.0, m.x); }
}
