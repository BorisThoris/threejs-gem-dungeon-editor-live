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
        assert!(w.shore_towline().is_none());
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
            assert!(w.shore_towline().is_none());
            sign_the_road(&mut w);
        }
        let marks = w.east_marks().collect::<Vec<_>>();
        assert_eq!(marks.len(), 2);
        assert!(w.shore_towline().is_some());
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

#[test]
fn the_towline_gives_a_wet_way_to_the_cave_bank_and_leaves_the_dry_trail() {
    use gem_core::map::{ThingKind, Tile};
    let mut w = paid_yard(7);
    let ends = w.shore_towline().expect("a handline between the old shore and the cave bank");
    let dry = w.east_reading().dry.expect("the long trail goes there by land");
    println!("seed 7 towline from {:?} to {:?}, dry survey {dry}", ends[0], ends[1]);
    let travel = |w: &mut World, [from, to]: [(f32, f32); 2], jump_in: bool, cut: Option<usize>| {
        w.lab_stand(from.0, from.1);
        let full = (to.0 - from.0).hypotenuse(to.1 - from.1);
        let (mx, my) = ((to.0 - from.0) / full, (to.1 - from.1) / full);
        let mut wet = 0;
        for n in 1..=60 * 18 {
            let remaining = (to.0 - w.player.x).hypotenuse(to.1 - w.player.y);
            let jump = n % 23 == 0 && (jump_in && wet == 0 || remaining < 3.);
            w.step(&Input { mx, my, jump, aim: Some(my.arctangent2(mx)), ..Default::default() });
            if w.player.motion.swim {
                if wet == 0 && let Some(i) = cut { w.lab_break(i); }
                wet += 1;
            }
            let (x, y) = (w.player.x, w.player.y);
            if w.floor.tile(x, y) == Tile::Floor && (to.0 - x).hypotenuse(to.1 - y) < 0.6 {
                return Some((n, wet));
            }
        }
        assert_eq!(wet, 0, "a swimmer from {from:?} to {to:?} got stranded at ({}, {})", w.player.x, w.player.y);
        None
    };
    assert!(travel(&mut w, ends, false, None).is_none(), "ordinary wading stops at the drop");
    let (aided, wet) = travel(&mut w, ends, true, None).expect("a jump beside the intact line reaches the far bank");
    assert!(wet > 30, "the route includes real swimming");
    let (back, wet) = travel(&mut w, [ends[1], ends[0]], true, None).expect("the same line leads back to the old shore");
    assert!(wet > 30, "the return includes real swimming");
    println!("line travel both ways in {aided} and {back} steps");

    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    assert_eq!(w.shore_towline(), Some(ends));
    let rope = w.floor.things.iter().find(|t| t.kind == ThingKind::Rope && t.on && !t.gone).expect("a physical length of towline").id;
    let (unaided, _) = travel(&mut w, ends, true, Some(rope)).expect("cutting the line while swimming leaves a way to the bank");
    assert!(w.floor.things[rope].gone && w.shore_towline().is_none());
    assert_eq!(w.east_reading().dry, Some(dry));
    assert!(travel(&mut w, ends, true, None).is_none(), "jumping without the line leaves the ordinary limit in force");
    assert!(unaided > aided + 20, "severing the line ends its help; aided {aided}, cut {unaided}");
    println!("without the line a swimmer reached the foothill shore in {unaided} steps");
    w.audit().unwrap();
    w.lab_under();
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    w.lab_up();
    assert!(w.floor.things[rope].gone && w.shore_towline().is_none(), "the paid yard remembers the cut");
    assert_eq!(w.east_reading().dry, Some(dry));
    w.finish_ahead();
}

#[test]
fn the_towline_finds_sound_landings_below_the_seeded_cave() {
    use gem_core::map::Tile;
    for seed in gem_asked::seeds(24).chain([7, 61, 93, u32::MAX]) {
        let mut w = paid_yard(seed);
        let [a, b] = w.shore_towline().unwrap_or_else(|| panic!("no handline laid for seed {seed}"));
        let f = &w.floor;
        assert_eq!((f.tile(a.0, a.1), f.tile(b.0, b.1)), (Tile::Floor, Tile::Floor), "seed {seed}");
        assert!(w.east_reading().dry.is_some(), "seed {seed} lost the dry route");
        let mouth = gem_core::land::cave_mouth(seed);
        assert!(f.steps(b)[f.idx(mouth.0, mouth.1)] < u16::MAX, "seed {seed} has no route from the second bank to the cave");
        w.finish_ahead();
    }
}
