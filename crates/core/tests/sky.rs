//! What weather does to what lies, burns, stands and listens out of doors, and that it does nothing indoors.
use gem_core::sky::Weather;
use gem_core::state::*;
use gem_core::{World, glade};
use gem_matter::Stuff;

const FAIR: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: 14. };
const RAIN: Weather = Weather { cloud: 1., rain: 0.65, ..FAIR };
fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); w.audit().unwrap(); } }
fn wet(w: &World) -> usize { w.pools.cells.iter().filter(|c| c.stuff == Stuff::Water).count() }

#[test]
fn rain_stands_in_the_hollows_and_dries_again() {
    let mut w = World::lab_glade(3, RAIN);
    run(&mut w, 90.);
    let full = wet(&w);
    assert!((300..=gem_core::tuning::sky::PUDDLES).contains(&full), "{full}");
    // Lower than the rest, and none under the roof.
    let lies = w.pools.cells.iter().map(|c| { let p = w.pools.spot(c.at); assert!(w.floor.under_sky(p.0, p.1), "{p:?}"); (p.0 - glade::DELL.0).hypot(p.1 - glade::DELL.1) }).filter(|d| *d < 9.).count();
    assert!(lies as f32 > full as f32 * 0.3, "{lies} of {full} in the dell");
    w.sky.fix(Some(FAIR));
    run(&mut w, 330.);
    assert!(wet(&w) < full / 10, "{} left of {full}", wet(&w));
}
#[test]
fn rain_puts_out_what_burns_in_the_open_and_not_under_a_roof() {
    let burns = |weather, at: (f32, f32)| { let mut w = World::lab_glade(3, weather); w.player.x = 38.; w.player.y = 38.; for k in 0..3 { w.lab_light(at.0 + k as f32, at.1); } let mut t = 0.; while !w.fires.is_empty() { run(&mut w, 0.25); t += 0.25; } t };
    let (dry, rain) = (burns(FAIR, (20.5, 20.5)), burns(RAIN, (20.5, 20.5)));
    assert!(rain < dry * 0.7, "{rain} against {dry}");
    assert_eq!(burns(RAIN, (8.5, 10.5)), burns(FAIR, (8.5, 10.5)));
}
#[test]
fn frost_makes_ice_of_puddles_and_of_the_shore_and_the_thaw_takes_it_back() {
    let mut w = World::lab_glade(3, RAIN);
    run(&mut w, 40.);
    w.sky.fix(Some(Weather { rain: 0., snow: 1., warm: -8., ..RAIN }));
    run(&mut w, 100.);
    let ice = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Ice).count();
    let skin = w.pools.cells.iter().filter(|c| { let p = w.pools.spot(c.at); w.floor.tile(p.0, p.1) == gem_core::map::Tile::Water }).count();
    assert!(ice(&w) > 200 && skin > 60 && w.sky.lying > 0.9, "{} ice, {skin} of it on the pond, snow {}", ice(&w), w.sky.lying);
    w.sky.fix(Some(FAIR));
    run(&mut w, 240.);
    assert!(ice(&w) == 0 && w.sky.lying < 0.1, "{} ice left, snow {}", ice(&w), w.sky.lying);
}
#[test]
fn fire_goes_with_the_wind() {
    let mut down = 0;
    for seed in gem_asked::seeds(24) {
        let mut w = World::lab_glade(seed, Weather { wind: 6., ..FAIR });
        (w.player.x, w.player.y) = (38., 38.);
        for y in 0..5 { for x in 0..5 { w.lab_pour(Stuff::Oil, 18.5 + x as f32, 23.5 + y as f32); } }
        w.lab_light(20.5, 25.5);
        run(&mut w, 2.2);
        let b = w.sky.blows;
        down += w.fires.iter().map(|f| { let d = (f.x as f32 + 0.5 - 20.5) * b.0 + (f.y as f32 + 0.5 - 25.5) * b.1; if d > 0.4 { 1 } else if d < -0.4 { -1 } else { 0 } }).sum::<i32>();
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(down > 10, "{down}"); }
}
#[test]
fn lightning_runs_through_the_wet_and_spares_whoever_had_no_warning() {
    let mut w = World::lab_glade(3, RAIN);
    run(&mut w, 60.);
    let at = w.pools.cells.iter().find(|c| c.stuff == Stuff::Water).map(|c| w.pools.spot(c.at)).unwrap();
    (w.player.x, w.player.y, w.player.lives) = (at.0, at.1, 1);
    w.lab_bolt(at.0, at.1);
    assert!(w.events.iter().any(|e| e.kind == Ev::Arc), "it ran through the water");
    assert_eq!((w.phase == Phase::Lost, w.player.lives), (false, 1));
    assert!(w.events.iter().any(|e| e.kind == Ev::Thunder) && w.sky.flash == 1.);
}
#[test]
fn rime_comes_only_after_a_cold_still_night_and_warm_ground_is_where_it_was_said() {
    let at = |hour, warm, wind| World::lab_glade(3, Weather { hour, warm, wind, cloud: 0., rain: 0., snow: 0., mist: 0. });
    let rime = |hour, warm, wind| at(hour, warm, wind).sky.rime();
    assert!(rime(6., -2., 0.5) > 0.9 && rime(13., -2., 0.5) == 0. && rime(6., 9., 0.5) == 0. && rime(6., -2., 6.) == 0.);
    let mut w = at(6., -2., 0.5);
    w.sky_warms(20., 20., 2.);
    w.sky_warms(30., 20., 3.);
    assert!(w.sky.hearth(20., 20.) == 1. && w.sky.hearth(31., 20.) == 1. && w.sky.hearth(25., 20.) == 0.);
}
#[test]
fn below_there_is_no_weather_and_the_clock_goes_on() {
    // Beside the same floor without any: water that lies there may run and spread by itself.
    let [rain, none] = [Some(RAIN), None].map(|sky| {
        let mut w = World::new(7, gem_core::data::Delver::ALL[0]);
        assert!(!w.sky.on);
        w.sky.fix(sky);
        run(&mut w, 5.);
        assert_eq!(w.wind_at(w.player.x, w.player.y), (0., 0.));
        assert!(w.sky.clock > 4.9);
        w.pools.cells.clone()
    });
    assert_eq!(rain, none, "not a drop more");
}
#[test]
fn the_same_weather_twice() {
    let go = || { let mut w = World::lab_glade(5, RAIN); w.sky.fix(None); w.sky.clock = 5000.; run(&mut w, 30.); (w.sky.to_owned().hour, w.pools.cells.clone(), w.sky.soaked) };
    assert_eq!(go(), go());
}
/// What was hidden and told on the floor before is not looked for in the open.
#[test]
fn whoever_comes_up_from_any_floor_leaves_its_secrets_there() {
    for seed in gem_asked::seeds(12) {
        // It begins on the first floor, and goes up from there.
        run(&mut World::lab_glade(seed, FAIR), 1.);
    }
}
/// What falls was up there, and a place without a cloud over it stays dry.
#[test]
fn rain_comes_out_of_the_cloud_overhead() {
    let mut w = World::lab_glade(3, RAIN);
    run(&mut w, 20.);
    assert!(w.clouds.fell > 0 && w.clouds.shed > 0.);
    // Nothing up there, nothing down here, whatever the weather is for.
    w.clouds.pours.fill(false);
    let n = w.floor.tiles.len() as i32;
    assert!((0..n).all(|i| w.rains_on((i % w.floor.w) as f32 + 0.5, (i / w.floor.w) as f32 + 0.5) == 0.));
}
/// Whoever stands in the shed hears the shower on the roof and stays dry.
#[test]
fn a_shower_is_heard_under_a_roof_and_does_not_come_through() {
    let mut w = World::lab_glade(3, RAIN);
    (w.player.x, w.player.y) = glade::SHED;
    run(&mut w, 1.);
    assert!(w.clouds.falls_at(w.player.x, w.player.y) > 0.1 && w.sky.rain > 0.1 && w.rains_on(w.player.x, w.player.y) == 0., "{}", w.sky.rain);
    w.sky.fix(Some(FAIR));
    run(&mut w, 1.);
    assert_eq!(w.sky.rain, 0.);
}
