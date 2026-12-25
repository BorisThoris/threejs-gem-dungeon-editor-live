//! Leaves on the ground: where they come from, how long they stay, and what wind, fire and feet do with them.
use gem_core::sky::Weather;
use gem_core::state::*;
use gem_core::{World, glade};

const FAIR: Weather = Weather { hour: 12., cloud: 0.2, rain: 0., snow: 0., mist: 0., wind: 0.5, warm: 9. };
const BLOWS: Weather = Weather { wind: 9., ..FAIR };
fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); w.audit().unwrap(); } }
fn total(w: &World) -> u64 { w.litter.cells.iter().map(|c| c.deep as u64).sum() }

#[test]
fn they_lie_from_autumn_until_spring_has_eaten_them() {
    let mut w = World::lab_land(7);
    let lie: Vec<(f32, u64)> = [1., 2., 2.5, 3., 3.5, 4., 4.5, 5.].iter().map(|y| { w.lab_year(*y); assert_eq!(total(&w), w.litter.all); (*y, w.litter.all) }).collect();
    println!("{lie:?}");
    let at = |y: f32| lie.iter().find(|l| l.0 == y).unwrap().1;
    assert!(at(3.) > at(2.) && at(3.) > 10_000, "bare trees stand in their leaves");
    assert!(at(3.5) > at(3.) / 2, "the cold keeps them");
    assert!(at(5.) < at(3.) / 5, "and a warm spring does not");
}
#[test]
fn wind_takes_them_and_a_wet_day_holds_them_down() {
    let go = |soaked: f32| {
        let mut w = World::lab_glade(3, BLOWS);
        let d = glade::DELL;
        for i in 0..8 { for j in 0..8 { w.lab_litter(d.0 + i as f32 * 0.25, d.1 + j as f32 * 0.25, 200, 1); } }
        w.sky.soaked = soaked;
        let was = w.litter.cells.clone();
        for _ in 0..40 { run(&mut w, 1.); w.sky.soaked = soaked; }
        assert_eq!(total(&w), w.litter.all);
        was.iter().zip(&w.litter.cells).filter(|(a, b)| a.deep == 0 && b.deep > 0).count()
    };
    let (dry, wet) = (go(0.), go(1.));
    println!("{dry} new cells dry, {wet} wet");
    assert!(dry > 20 && wet == 0);
}
/// Nobody told a fire what a leaf on the ground is, nor what is cut that it is one.
#[test]
fn fire_runs_through_dry_ones_and_leaves_none() {
    let left = |soaked: f32| {
        let mut w = World::lab_glade(3, FAIR);
        let d = glade::DELL;
        for t in &mut w.green.tufts { t.high = 0.; t.full = 0.; }
        for i in 0..24 { for j in 0..8 { w.lab_litter(d.0 + i as f32 * 0.25, d.1 + j as f32 * 0.25, 250, 1); } }
        (w.player.x, w.player.y) = (4., 40.);
        w.sky.soaked = soaked;
        let was = w.litter.all;
        w.lab_light_only(d.0 + 0.5, d.1 + 0.5);
        for _ in 0..40 { run(&mut w, 1.); w.sky.soaked = soaked; }
        w.litter.all as f32 / was as f32
    };
    let (dry, wet) = (left(0.), left(1.));
    println!("left: {dry} dry, {wet} wet");
    assert!(dry < 0.6 && wet > 0.8);
}
#[test]
fn a_foot_throws_them_up_and_they_lie_again() {
    let mut w = World::lab_glade(3, FAIR);
    w.sky.soaked = 0.;
    let (x, y) = (w.player.x, w.player.y);
    for i in -8..=8 { for j in -24..=8 { w.lab_litter(x + i as f32 * 0.25, y + j as f32 * 0.25, 200, 2); } }
    let (was, mut flew) = (w.litter.all, 0);
    for _ in 0..120 { w.step(&Input { mx: 0., my: -1., ..Default::default() }); w.audit().unwrap(); flew = flew.max(w.grains.iter().filter(|g| g.stuff == gem_matter::Stuff::Leaf).count()); }
    run(&mut w, 3.);
    println!("{flew} in the air, {was} and {}", w.litter.all);
    assert!(flew > 0 && w.litter.all <= was && w.litter.all as f32 > was as f32 * 0.97);
}
#[test]
fn below_there_are_none() {
    let mut w = World::new(7, gem_core::data::Delver::ALL[0]);
    run(&mut w, 2.);
    assert!(w.litter.cells.is_empty() && w.litter_at(w.player.x, w.player.y) == 0.);
}
/// Each leaf that flies has left a gap in a crown, and none does in still air.
#[test]
fn a_leaf_in_the_wind_is_one_its_tree_has_lost() {
    let go = |wind: f32| {
        let mut w = World::lab_grove(3, Weather { wind, warm: 16., ..FAIR });
        w.lab_year(1.);
        let t = w.floor.things.iter().find(|t| gem_core::green::is_tree(t.kind) && t.kind != gem_core::map::ThingKind::Pine).map(|t| (t.x, t.y)).expect("a tree with leaves");
        (w.player.x, w.player.y) = (t.0, t.1 + 1.2);
        for c in &mut w.litter.cells { *c = Default::default(); }
        w.litter.all = 0;
        run(&mut w, 60.);
        let lost: usize = w.props.iter().filter(|p| gem_core::green::is_tree(w.floor.things[p.thing].kind)).map(|p| p.body.skin.len() - p.body.left as usize).sum();
        (lost, total(&w))
    };
    let (still, blows) = (go(0.), go(6.));
    println!("still {still:?}, in the wind {blows:?}");
    assert!(still == (0, 0) && (10..400).contains(&blows.0) && blows.1 > 0);
}
