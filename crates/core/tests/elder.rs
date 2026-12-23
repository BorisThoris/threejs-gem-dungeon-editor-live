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

fn elder(w: &World) -> usize { w.floor.things.iter().position(|t| elder::is_elder(t.kind)).unwrap() }
fn stand_at(w: &mut World, x: f32, y: f32, to: (f32, f32), pitch: f32) -> Input {
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py) = (x, y, x, y);
    p.weapon = gem_core::Weapon::Axe;
    Input { aim: Some((to.1 - y).atan2(to.0 - x)), pitch, ..Default::default() }
}
#[test]
fn an_axe_goes_into_a_root_and_the_tree_stands() {
    let mut w = World::lab_elder(3);
    let i = elder(&w);
    // Next to a root, well out from the trunk, looking down at it.
    let f = &w.floor;
    let mid = |j: usize| ((j as i32 % f.w) as f32 + 0.5, (j as i32 / f.w) as f32 + 0.5);
    let (root, from) = f.elder_covers(&f.things[i]).into_iter().map(mid).filter(|r| (r.0 - elder::TREE.0).hypot(r.1 - elder::TREE.1) > 2.2)
        .find_map(|r| [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().map(|d| (r.0 + d.0, r.1 + d.1)).find(|q| f.flags[f.idx(q.0, q.1)] & SOLID == 0 && f.tile(q.0, q.1) == Tile::Floor).map(|q| (r, q))).unwrap();
    let look = stand_at(&mut w, from.0, from.1, root, -0.8);
    let all = plan(Figure::ElderBroad).slots.len() as u32;
    for _ in 0..12 { for k in 0..60 { w.step(&Input { attack: k < 4, ..look }); } }
    let p = w.prop(i).expect("a blow left a mark");
    println!("{} of {all} left after twelve blows", p.body.left);
    assert!(p.body.left + 200 < all && p.body.left as f32 > all as f32 * 0.9, "{} of {all}", p.body.left);
    assert!(!w.floor.things[i].gone);
    w.audit().unwrap();
}
#[test]
fn a_fire_at_its_foot_leaves_a_scar_and_goes_out() {
    let mut w = World::lab_elder(3);
    let i = elder(&w);
    let wood = |w: &World| w.prop(i).map_or(0, |p| p.body.skin.iter().filter(|s| s.held && s.stuff == Stuff::Wood).count());
    let covers = w.floor.elder_covers(&w.floor.things[i]);
    let mut lit = 0;
    for j in covers { if lit < 4 && w.floor.tiles[j] == Tile::Floor { w.lab_light((j as i32 % w.floor.w) as f32 + 0.5, (j as i32 / w.floor.w) as f32 + 0.5); lit += 1; } }
    run(&mut w, 6.);
    assert!(w.prop(i).is_some_and(|p| p.body.hot > 0), "it took");
    run(&mut w, 60.);
    let p = w.prop(i).unwrap();
    let all = plan(Figure::ElderBroad).slots.iter().filter(|s| s.stuff == Stuff::Wood).count();
    println!("{} of {all} wood left, {} alight", wood(&w), p.body.hot);
    assert!((0..p.body.skin.len()).filter(|k| p.body.skin[*k].held && p.body.stain(*k).char > 200).count() > 60, "a scar");
    assert!(p.body.hot == 0 && wood(&w) > all * 8 / 10);
}

#[test]
fn lightning_burns_the_top_of_it_and_leaves_the_rest() {
    let mut w = World::lab_elder(3);
    let i = elder(&w);
    let slots = &plan(Figure::ElderBroad).slots;
    let top = slots.iter().enumerate().filter(|s| s.1.stuff == Stuff::Leaf).count();
    w.lab_bolt(elder::TREE.0, elder::TREE.1);
    let left = |w: &World| w.prop(i).map_or(top, |p| slots.iter().zip(&p.body.skin).filter(|(s, k)| s.stuff == Stuff::Leaf && k.held).count());
    for s in 0..60 { run(&mut w, 1.); if s % 4 == 0 { println!("{s} s: {} of {top} leaves, {} alight", left(&w), w.prop(i).map_or(0, |p| p.body.hot)); } }
    let (left, all) = (left(&w) as f32, top as f32);
    assert!(left < all * 0.97 && left > all * 0.5, "{left} of {all}");
    let p = w.prop(i).unwrap();
    // Black or gone, by where it is: at the foot, where the ground burnt too, and over that, where only the strike came by.
    let mut pose = vec![];
    gem_matter::pose(Figure::ElderBroad, gem_matter::Act::Idle, 0., &mut pose);
    let (mut foot, mut up, mut wood) = (0, 0, 0);
    for (k, s) in slots.iter().enumerate().filter(|s| s.1.stuff == Stuff::Wood) {
        let high = pose[s.part as usize].put(s.at).2 > 2.2;
        wood += high as u32;
        if !p.body.skin[k].held || p.body.stain(k).char > 200 { if high { up += 1 } else { foot += 1 } }
    }
    println!("{up} of {wood} grains of wood black or gone over the foot, {foot} at it");
    assert!(p.body.hot == 0, "it goes out");
    assert!(up > 200 && up < wood / 5, "it runs down through the wood, and no further round it: {up} of {wood}");
}
