//! Ilse’s survey uses the generated shore, and reports what the current ice will carry.

use gem_core::east::{Post, post};
use gem_core::map::MobKind;
use gem_core::tuning::folk::GLASS_TAKES;
use gem_core::{Delver, Input, World};
use gem_matter::{Stuff, same::Same};

fn look(w: &mut World, from: (f32, f32), at: (f32, f32)) {
    w.lab_stand(from.0, from.1);
    w.player.face = (at.1 - from.1).arctangent2(at.0 - from.0);
    w.step(&Input { aim: Some(w.player.face), ..Default::default() });
}

fn use_it(w: &mut World) {
    w.step(&Input { aim: Some(w.player.face), use_: true, ..Default::default() });
    w.finish_ahead();
}

fn paid_yard(seed: u32) -> World {
    let mut home = gem_core::home::Home { road: true, ..Default::default() };
    let ilse = gem_core::folk::PEOPLE.iter().position(|p| p.kind == MobKind::Watcher).unwrap();
    home.folk[ilse].dealt = true;
    World::above_as(seed, Delver::ALL[0], 7, home, Default::default())
}

fn sign_the_road(w: &mut World) {
    w.lab_store(Stuff::Wood, gem_core::tuning::road::WOOD);
    let lamp = w.floor.things.iter().find(|t| t.kind == gem_core::map::ThingKind::Lamppost).unwrap();
    let (a, b) = lamp.out();
    let at = (lamp.x, lamp.y);
    look(w, (at.0 + a, at.1 + b), at);
    use_it(w);
    assert!(w.home.road);
}

#[test]
fn ilse_repairs_the_glass_and_marks_the_generated_shore_and_pass() {
    for signs_first in [false, true] {
        let mut w = World::above_with(7, Delver::ALL[0], 7);
        if signs_first { sign_the_road(&mut w); }
        assert_eq!(w.east_marks().count(), 0);
        w.player.gear.cracked = true;
        w.lab_store(Stuff::Gem, GLASS_TAKES);
        let at = w.mobs.iter().find(|m| m.kind == MobKind::Watcher).map(|m| (m.x, m.y)).unwrap();
        let next = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().map(|(a, b)| (at.0 + a, at.1 + b))
            .find(|&(x, y)| w.floor.tile(x, y).open() && gem_core::nav::clear(&w.floor, x, y, at.0, at.1, true)).unwrap();
        look(&mut w, next, at);
        use_it(&mut w);
        assert!(w.player.gear.cracked, "the first Use introduces Ilse");
        use_it(&mut w);
        assert!(!w.player.gear.cracked, "{:?}", w.prompt);
        assert_eq!(w.player.craft.store.of(Stuff::Gem), 0);
        if !signs_first {
            assert_eq!(w.east_marks().count(), 0, "glass alone creates no posts in an old yard");
            sign_the_road(&mut w);
        }
        let marks = w.east_marks().collect::<Vec<_>>();
        assert_eq!(marks.len(), 2);
        assert!(w.east_reading().dry.is_some());
        let saved = World::resume(&w.save_exact()).unwrap();
        assert_eq!(marks, saved.east_marks().collect::<Vec<_>>());
        assert_eq!(w.east_reading(), saved.east_reading());
        w.finish_ahead();
    }
}

#[test]
fn the_lake_post_reads_winter_ice_and_leaves_thin_ice_to_the_shore() {
    let mut w = paid_yard(7);
    let t = w.floor.things.iter().find(|t| post(t) == Some(Post::Shore)).expect("shore post").clone();
    let (a, b) = t.out();
    look(&mut w, (t.x + a, t.y + b), (t.x, t.y));
    let before = w.east_reading();
    assert!(before.dry.is_some() && before.ice.is_none(), "{before:?}");
    use_it(&mut w);
    assert!(w.notice.contains("no sound ice shortcut"), "{}", w.notice);
    w.lab_ice(0.8);
    let frozen = w.east_reading();
    assert!(frozen.ice.is_some_and(|n| n < frozen.dry.unwrap()), "{frozen:?}");
    use_it(&mut w);
    assert!(w.notice.contains("ice bears your load"), "{}", w.notice);
    w.lab_ice(0.08);
    assert_eq!(w.east_reading(), before);
    w.player.gear.cracked = true;
    w.step(&Input { aim: Some(w.player.face), ..Default::default() });
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("Ilse")), "{:?}", w.prompt);
}

#[test]
fn a_coat_can_make_the_same_lake_crossing_too_heavy() {
    let mut w = paid_yard(7);
    let (mut thin, mut thick) = (0.06, 0.8);
    for _ in 0..8 {
        let middle = (thin + thick) / 2.;
        w.lab_ice(middle);
        if w.east_reading().ice.is_some() { thick = middle; } else { thin = middle; }
    }
    w.lab_ice(thick);
    let bare = w.east_reading();
    assert!(bare.ice.is_some(), "bare at {thick}: {bare:?}");
    w.lab_gear(0., true, false);
    let dressed = w.east_reading();
    assert_eq!((dressed.dry, dressed.ice), (bare.dry, None), "dressed at {thick}: {dressed:?}");
    let (_, x, y) = w.east_marks().find(|(p, _, _)| *p == Post::Shore).unwrap();
    w.lab_stand(x, y);
    let carried = w.weight_on(x as i32, y as i32);
    let strongest = gem_core::tuning::lake::MOST;
    let limit = gem_core::lake::carries(strongest) * gem_core::tuning::lake::SINGS;
    w.lab_ice(strongest);
    assert_eq!(w.east_reading().ice.is_some(), carried < limit, "{carried} on ice that sings at {limit}");
    w.lab_gear(0., false, false);
    assert!(w.east_reading().ice.is_some(), "strong intact ice carries the bare traveller");
    for sheet in &mut w.lake.sheets { sheet.cracked = 0.8; }
    assert!(w.east_reading().ice.is_none(), "strong but cracked ice is unsafe");
    println!("seed 7, bare reading at {thick:.3} tiles: {bare:?}; armour and delver weigh {carried:.0}, strongest ice sings at {limit:.0}");
}

#[test]
fn the_east_posts_follow_the_cave_between_seeds() {
    let mut places = std::collections::BTreeSet::new();
    for s in [0, 7, 61, 93, u32::MAX] {
        let w = paid_yard(s);
        let marks = w.east_marks().collect::<Vec<_>>();
        assert_eq!(marks.len(), 2, "seed {s}");
        assert!(w.east_reading().dry.is_some(), "seed {s}");
        let at = |i: usize| (marks[i].1 as i32, marks[i].2 as i32);
        assert_ne!(at(0), at(1));
        places.insert((at(0), at(1)));
    }
    assert!(places.len() > 1, "the posts must follow the generated country");
}
