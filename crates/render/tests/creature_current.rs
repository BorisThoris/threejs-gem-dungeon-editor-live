#[path = "fixtures/creature_current.rs"]
mod fixture;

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
