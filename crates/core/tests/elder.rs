//! Elder trees stand on many tiles and are walked in among; fireflies come and go with the evening.
use gem_core::state::*;
use gem_core::{World, elder, flies, map::*, sky::Weather};
use gem_matter::{Figure, Stuff, plan};

fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); } w.audit().unwrap(); }
fn out(w: &World) -> f32 { w.flies.swarms.iter().map(|s| s.shines()).sum() }

#[test]
fn an_elder_is_one_body_that_fits_and_stands() {
    let p = plan(Figure::ElderBroad);
    println!("{} grains, {:?}", p.slots.len(), p.size);
    assert!((12_000..60_000).contains(&p.slots.len()), "{}", p.slots.len());
    assert!(p.slots.iter().filter(|s| s.stuff == Stuff::Glimmer).count() > 60);
    // No crumb of it hangs in the air by itself: nearly all of it is joined to its foot.
    let mut w = World::lab_elder(3);
    let n = w.floor.things.iter().filter(|t| elder::is_elder(t.kind) && !t.gone).count();
    run(&mut w, 2.);
    assert_eq!((n, w.floor.things.iter().filter(|t| elder::is_elder(t.kind) && !t.gone).count()), (1, 1));
}
#[test]
fn its_roots_are_walls_and_one_is_a_gate() {
    let w = World::lab_elder(3);
    let t = w.floor.things.iter().find(|t| elder::is_elder(t.kind)).unwrap();
    let covers = w.floor.elder_covers(t);
    println!("{} tiles", covers.len());
    assert!((8..70).contains(&covers.len()), "{}", covers.len());
    assert!(covers.iter().all(|i| w.floor.flags[*i] & SOLID != 0));
    // Under the root that goes over, wood is overhead and the ground is free.
    let p = plan(t_figure(t));
    let mut parts = vec![];
    gem_matter::pose(t_figure(t), gem_matter::Act::Idle, 0., &mut parts);
    let turn = gem_matter::yaw(t.face);
    let over = p.slots.iter().map(|s| turn.go(parts[s.part as usize].put(s.at))).filter(|q| q.2 > 1.7 && q.2 < 3.2 && q.0.hypot(q.1) > 1.9).map(|q| w.floor.idx(t.x + q.0, t.y + q.1)).filter(|i| !covers.contains(i)).count();
    assert!(over > 20, "{over} grains over open ground");
}
fn t_figure(t: &Thing) -> Figure { elder::figure(t) }

#[test]
fn fireflies_come_with_the_dusk_and_go_from_rain_and_fire() {
    let mut w = World::lab_elder(3);
    let dusk = out(&w);
    assert!(dusk > 60., "{dusk}");
    w.sky.fix(Some(Weather { rain: 0.7, cloud: 1., ..elder::DUSK }));
    run(&mut w, 15.);
    assert!(out(&w) < dusk * 0.1, "{} of {dusk} out in the rain", out(&w));
    w.sky.fix(Some(elder::DUSK));
    run(&mut w, 70.);
    assert!(out(&w) > dusk * 0.6, "{} of {dusk} back", out(&w));
    w.sky.fix(Some(Weather { hour: 12., ..elder::DUSK }));
    run(&mut w, 15.);
    assert!(out(&w) < 1.);
    assert!(flies::hour(12.) == 0. && flies::hour(20.) > 0.9 && flies::hour(5.8) == 0.);
}
#[test]
fn they_are_the_same_every_time_and_none_live_below() {
    let (mut a, mut b) = (World::lab_elder(5), World::lab_elder(5));
    run(&mut a, 3.); run(&mut b, 3.);
    assert_eq!(a.flies.swarms, b.flies.swarms);
    assert!(World::new(7, gem_core::data::Delver::ALL[0]).flies.swarms.is_empty());
}
