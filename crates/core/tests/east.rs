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
        assert!(saved.floor.things.iter().all(|t| gem_core::east::adit_mark(t).is_none()),
            "an exact yard surveyed after it was drawn keeps its own caves");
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

fn without_lens(seed: u32) -> World {
    let home = gem_core::home::Home { road: true, ..Default::default() };
    World::above_as(seed, Delver::ALL[0], 7, home, Default::default())
}

/// A route may use the two original ends and the cut cells between them.
fn adit_path(base: &World, worked: &World) -> Vec<usize> {
    use gem_core::heights::Go;
    use gem_core::land::{SKY, Spot, cave_mouth};
    use gem_core::map::{SOLID, Tile};
    use std::collections::VecDeque;
    let f = &worked.floor;
    let old = &base.floor;
    let cut = |i| old.tiles[i] == Tile::Wall && f.tiles[i] == Tile::Floor && f.room_at[i] == Spot::Cave as i16;
    let near = |i| [i - 1, i + 1, i - f.w as usize, i + f.w as usize];
    let (mx, my) = cave_mouth(f.seed);
    let far = |i| {
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        (x - mx as i32).abs() + (y - my as i32).abs() >= gem_core::tuning::east_exit::MOUTH_CLEAR
    };
    let outs = (0..f.tiles.len()).filter(|&i| cut(i)).flat_map(near).filter(|&i| old.tiles[i] == Tile::Floor
        && old.flags[i] & SOLID == 0 && old.ceil[i] >= SKY && far(i));
    for out in outs {
        let mut prev = vec![usize::MAX; f.tiles.len()];
        let mut walk = VecDeque::from([out]);
        prev[out] = out;
        while let Some(i) = walk.pop_front() {
            for j in near(i) {
                if prev[j] != usize::MAX || f.feet(i, j) != Go::Walk || f.feet(j, i) != Go::Walk { continue; }
                if cut(j) {
                    prev[j] = i;
                    walk.push_back(j);
                } else if i != out && old.tiles[j] == Tile::Floor && old.flags[j] & SOLID == 0
                    && old.room_at[j] == Spot::Cave as i16 && old.ceil[j] < SKY
                {
                    let mut path = vec![j, i];
                    while *path.last().unwrap() != out { path.push(prev[*path.last().unwrap()]); }
                    path.reverse();
                    return path;
                }
            }
        }
    }
    panic!("no walk through the adit in seed {}", f.seed);
}

#[test]
fn the_second_cave_exit_keeps_the_native_roof_and_dry_grounds() {
    use gem_core::land::{SKY, Soil, cave_mouth};
    use gem_core::map::{ThingKind, Tile};
    for seed in gem_asked::seeds(24).chain([7, 19, 61, 93, u32::MAX]) {
        let mut old = without_lens(seed);
        let mut w = paid_yard(seed);
        let path = adit_path(&old, &w);
        let f = &w.floor;
        let mid = |i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
        let stair = f.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 1).unwrap();
        let original = cave_mouth(seed);
        let i = f.idx(original.0, original.1);
        assert_eq!((f.tiles[i], f.ground[i], f.ceil[i]), (old.floor.tiles[i], old.floor.ground[i], old.floor.ceil[i]), "seed {seed}: old mouth moved");
        let from_mouth = f.steps(original);
        assert!(from_mouth[f.idx(stair.x, stair.y)] < u16::MAX, "seed {seed}: the old stair is reachable");
        let outside = path[0];
        let inside = *path.last().unwrap();
        assert!(f.steps(mid(outside))[f.idx(stair.x, stair.y)] < u16::MAX, "seed {seed}: both mouths lead to the same stair");
        assert!(f.steps(f.start)[outside] < u16::MAX, "seed {seed}: the adit leads out to the foothills");
        assert!(f.steps(mid(inside))[i] < u16::MAX, "seed {seed}: the old entrance still connects");
        for j in 0..f.tiles.len() {
            if old.floor.tiles[j] == Tile::Wall && f.tiles[j] == Tile::Floor {
                assert_eq!(f.over[j], old.floor.ceil[j], "seed {seed}: the native rock top is unchanged");
                assert!(f.soil[j] == Soil::Rock && f.ceil[j] < SKY);
            }
            if old.floor.tiles[j] == Tile::Water {
                assert_eq!((f.tiles[j], f.ground[j], f.ceil[j], f.flags[j]),
                    (old.floor.tiles[j], old.floor.ground[j], old.floor.ceil[j], old.floor.flags[j]), "seed {seed}: water moved");
            }
        }
        old.finish_ahead();
        w.finish_ahead();
    }
}

#[test]
fn the_side_exit_can_be_walked_both_ways_and_keeps_its_shape() {
    let mut old = without_lens(7);
    let mut w = paid_yard(7);
    let path = adit_path(&old, &w);
    old.finish_ahead();
    let wide = w.floor.w;
    let mid = |i| ((i as i32 % wide) as f32 + 0.5, (i as i32 / wide) as f32 + 0.5);
    let outside = mid(path[0]);
    let inside = mid(*path.last().unwrap());
    w.lab_stand(outside.0, outside.1);
    let walk_to = |w: &mut World, (x, y): (f32, f32)| {
        for _ in 0..160 {
            let (dx, dy) = (x - w.player.x, y - w.player.y);
            let d = dx.hypotenuse(dy);
            if d < 0.09 { return; }
            let pace = (d * 4.).min(1.) / d;
            w.step(&Input { mx: dx * pace, my: dy * pace, aim: Some(dy.arctangent2(dx)), ..Default::default() });
        }
        panic!("walking to ({x},{y}) stopped at ({},{},{})", w.player.x, w.player.y, w.player.z);
    };
    for &tile in path.iter().skip(1) { walk_to(&mut w, mid(tile)); }
    assert_eq!(w.floor.room_of(w.player.x, w.player.y), gem_core::land::Spot::Cave as i32);
    assert!((w.player.x - inside.0).hypotenuse(w.player.y - inside.1) < 0.1);
    for &tile in path.iter().rev().skip(1) { walk_to(&mut w, mid(tile)); }
    assert!(w.floor.under_sky(w.player.x, w.player.y));
    assert!((w.player.x - outside.0).hypotenuse(w.player.y - outside.1) < 0.1);
    w.finish_ahead();

    let mut w = World::resume(&w.save_exact()).unwrap();
    assert_eq!(adit_path(&old, &w), path);
    w.lab_under_by(1);
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    w.lab_up();
    assert_eq!(adit_path(&old, &w), path, "the surveyed yard kept its adit while below");
    w.audit().unwrap();
    w.finish_ahead();
}

#[test]
fn the_live_towline_can_be_read_and_a_severed_one_explains_the_dry_detour() {
    use gem_core::map::ThingKind;
    let mut w = paid_yard(7);
    let [a, b] = w.shore_towline().unwrap();
    for (at, dx, bank) in [(a, -1., "the cave bank"), (b, 1., "the old shore")] {
        look(&mut w, (at.0 + dx, at.1), at);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Read how") && (p.x, p.y) == at), "{:?}", w.prompt);
        let pos = (w.player.x, w.player.y);
        use_it(&mut w);
        assert!(w.notice.contains("Jump forward beside the cord") && w.notice.contains(bank), "{}", w.notice);
        assert_eq!((w.player.x, w.player.y), pos);
    }
    let rope = w.floor.things.iter().find(|t| t.kind == ThingKind::Rope && t.on && !t.gone).unwrap().id;
    w.lab_break(rope);
    look(&mut w, (a.0 - 1., a.1), a);
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok && p.text.contains("cut loose") && p.text.contains("dry path")), "{:?}", w.prompt);
    w.finish_ahead();
}

fn adit_clues(w: &World) -> Vec<(gem_core::east::AditMark, f32, f32)> {
    w.floor.things.iter().filter_map(|t| Some((gem_core::east::adit_mark(t)?, t.x, t.y))).collect()
}

#[test]
fn the_side_passage_marks_can_be_read_from_each_approach() {
    use gem_core::east::AditMark;
    use gem_core::heights::Go;
    use gem_core::map::{SOLID, Tile};
    let mut w = paid_yard(7);
    let signs = adit_clues(&w);
    assert_eq!(signs.len(), 2, "{signs:?}");
    let side = |w: &World, (x, y)| w.floor.idx(x, y);
    let old = without_lens(7);
    for &(mark, x, y) in &signs {
        let i = side(&w, (x, y));
        assert_eq!(old.floor.tiles[i], Tile::Floor, "the mark occupies an original shoulder");
        assert_eq!(w.floor.flags[i] & SOLID, 0, "a marker does not close its shoulder");
        assert_eq!(w.floor.under_sky(x, y), mark == AditMark::Foothills);
        let from = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().map(|(a, b)| (x + a, y + b))
            .find(|&at| w.floor.feet(side(&w, at), i) == Go::Walk && w.floor.flags[side(&w, at)] & SOLID == 0).unwrap();
        look(&mut w, from, (x, y));
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Read") && (p.x, p.y) == (x, y)), "{:?}", w.prompt);
        use_it(&mut w);
        assert!(w.notice.contains("Follow the bend"), "{}", w.notice);
    }
    w.finish_ahead();
    let mut back = World::resume(&w.save_exact()).unwrap();
    assert_eq!(adit_clues(&back), signs);
    back.lab_under_by(1);
    back.lab_up();
    assert_eq!(adit_clues(&back), signs);
    back.finish_ahead();
}

#[test]
fn tight_adit_marks_leave_the_new_corridor_clear() {
    use gem_core::map::{SOLID, Tile};
    for seed in [11, 18, 19, 61, u32::MAX] {
        let mut old = without_lens(seed);
        let mut w = paid_yard(seed);
        let path = adit_path(&old, &w);
        let clues = adit_clues(&w);
        assert!(!clues.is_empty(), "seed {seed} should have at least one nearby shoulder");
        for (_, x, y) in clues {
            let i = w.floor.idx(x, y);
            assert_eq!(old.floor.tiles[i], Tile::Floor, "seed {seed}: the mark is outside the cut");
            assert_eq!(w.floor.flags[i] & SOLID, 0, "seed {seed}: an added sign blocks the route");
            assert!(path.iter().any(|&p| {
                let (a, b) = ((p as i32 % w.floor.w) as f32 + 0.5, (p as i32 / w.floor.w) as f32 + 0.5);
                (x - a).hypotenuse(y - b) <= 2.
            }), "seed {seed}: sign is away from the passage");
        }
        old.finish_ahead();
        w.finish_ahead();
    }
}
