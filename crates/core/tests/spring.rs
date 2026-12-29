//! Spring is what warmth and longer days do: buds open, the hawthorn flowers before its leaf is whole, and each petal that lets go is the
//! same grain in the air and on the ground.

use gem_core::map::ThingKind;
use gem_core::tuning::litter::PETALS;
use gem_core::*;
use gem_matter::{Figure, Stuff};

/// Marek stays: a yard that is opened without him gets him back.
fn land() -> World { let mut w = World::lab_land(7); w.mobs.retain(|m| m.kind == gem_core::map::MobKind::Outfitter); w }
/// How much of them lies about.
fn lying(w: &World) -> usize { w.litter.cells.iter().filter(|c| c.hue == PETALS).map(|c| c.deep as usize).sum() }
fn bushes(w: &World) -> Vec<usize> { (0..w.floor.things.len()).filter(|i| w.floor.things[*i].kind == ThingKind::Bush && !w.floor.things[*i].gone).collect() }
fn flowers(w: &World) -> usize { bushes(w).iter().map(|i| w.petals_on(*i)).sum() }

#[test]
fn a_hawthorn_flowers_in_spring_and_at_no_other_time_and_hardly_a_petal_is_left_in_summer() {
    let mut w = land();
    let year: Vec<(f32, usize, usize)> = (0..32).map(|k| { let at = k as f32 / 8.; w.lab_year(at); (at, flowers(&w), lying(&w)) }).collect();
    println!("{} bushes: {year:?}", bushes(&w).len());
    let spring = |at: f32| !(1. ..3.).contains(&at);
    assert!(year.iter().any(|y| y.1 > 1000) && year.iter().all(|y| y.1 == 0 || spring(y.0)));
    let most = year.iter().map(|y| y.2).max().unwrap();
    assert!(most > 1200 && year.iter().all(|y| spring(y.0) || y.2 * 20 < most && (y.0 < 1.6 || y.2 == 0)));
}

/// One bush in full flower, with the player beside it.
fn in_flower() -> (World, usize) {
    let mut w = land();
    let at = (0..60).map(|k| { let y = 3.4 + k as f32 / 100.; w.lab_year(y); (flowers(&w), y) }).fold((0, 0.), |a, b| if b.0 > a.0 { b } else { a }).1;
    w.lab_year(at);
    let i = bushes(&w).into_iter().max_by_key(|i| w.petals_on(*i)).unwrap();
    let t = &w.floor.things[i];
    let (x, y) = (t.x, t.y);
    let (x, y) = [(1.4, 0.), (-1.4, 0.), (0., 1.4), (0., -1.4)].into_iter().map(|d| (x + d.0, y + d.1)).find(|p| w.floor.tile(p.0, p.1).open() && !w.watery(p.0, p.1)).unwrap();
    w.lab_stand(x, y);
    (w, i)
}
/// Days go by in small steps. Gives back how many petals set out from one bush, and the most that were in the air at once.
fn days(w: &mut World, i: usize, days: f64) -> (usize, usize) {
    let (mut fell, mut flew) = (0, 0);
    for _ in 0..(days * 60.) as usize {
        let was = w.petals_on(i);
        w.sky.ahead += gem_core::tuning::sky::DAY / 60.;
        for _ in 0..w.leaves.all().count() * 4 + 4 { w.step(&Input::default()); flew = flew.max(w.grains.iter().filter(|g| g.stuff == Stuff::Petal).count()); }
        fell += was.saturating_sub(w.petals_on(i));
    }
    (fell, flew)
}

#[test]
fn every_petal_that_is_missing_from_the_bush_has_been_in_the_air() {
    let (mut w, i) = in_flower();
    let (on, was) = (w.petals_on(i), lying(&w));
    let (fell, flew) = days(&mut w, i, 0.6);
    println!("{on} on it, {fell} fell, {flew} in the air at once, {} on it now, {was} lay there, then {}", w.petals_on(i), lying(&w));
    assert!(on > 100 && fell > 30 && flew > 3 && lying(&w) > was + 60);
}

#[test]
fn what_was_struck_off_does_not_fall_a_second_time_and_a_bush_in_summer_sheds_no_petal() {
    let (mut w, i) = in_flower();
    // One blow of a sword: in flower it stands after that, and a second cuts it through.
    let hit = |w: &mut World| { let (t, p) = (&w.floor.things[i], &w.player); let a = (t.y - p.y).atan2(t.x - p.x); let mut n = 0; w.player.ready_at = 0.; w.step(&Input { attack: true, aim: Some(a), ..Default::default() }); for _ in 0..40 { w.step(&Input { aim: Some(a), ..Default::default() }); n = n.max(w.grains.iter().filter(|g| g.stuff == Stuff::Petal).count()); } n };
    let on = w.petals_on(i);
    hit(&mut w);
    let left = w.petals_on(i);
    assert!(w.prop(i).is_some() && left < on, "{on} then {left}");
    let (fell, _) = days(&mut w, i, 2.5);
    println!("{on}, {left} after the blow, {fell} fell by themselves, {} left", w.petals_on(i));
    assert!(fell <= left + gem_matter::tree::petals(Figure::Bush).len() - on && w.petals_on(i) == 0);
    let (mut w, _) = in_flower();
    let (x, y) = (w.player.x, w.player.y);
    w.lab_year(1.);
    w.lab_stand(x, y);
    assert_eq!(hit(&mut w), 0);
    assert!(w.prop(i).is_some() || w.floor.things[i].gone, "the blow met it");
}

#[test]
fn what_is_left_on_the_bush_and_on_the_ground_is_kept() {
    let (mut w, i) = in_flower();
    let on = w.petals_on(i);
    w.lab_lacks(i, |_| false);
    let gone = gem_matter::tree::petals(Figure::Bush).find(|j| w.prop(i).unwrap().body.skin[*j].held).unwrap();
    w.lab_lacks(i, |k| k == gone);
    assert_eq!(w.petals_on(i) + 1, on);
    let b = World::save_unpack(&w.save_pack()).0.expect("the same world");
    assert_eq!(w.save_differs(&b), None);
    assert_eq!(w.petals_on(i), b.petals_on(i));
    assert!(!b.prop(i).unwrap().body.skin[gone].held);
    assert_eq!(lying(&w), lying(&b));
}
