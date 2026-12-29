//! What a floor promises, beyond what `Floor::audit` already refuses to let past.
use gem_core::delve::{Metrics, attempt, floor, halls, measure, needs, shapes::{Grid, is_wall, stands}};
use gem_core::map::*;
use gem_core::rng::Rng;
use gem_core::tuning::FLOORS;
use std::time::Instant;

fn options(seed: u32) -> Options { Options { tally: seed % 3 == 0, hoard: seed % 5 == 0 } }
fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }

const BIOMES: [Biome; 6] = [Biome::Timber, Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone];

/// Rooms as a floor would ask for them, of every measure and make.
fn cuts(n: usize, eye: Option<bool>) -> Vec<(halls::Ask, Grid)> {
    let mut rng = Rng::new(11);
    (0..n).filter_map(|k| {
        let ask = halls::Ask { biome: BIOMES[k % 6], most: (rng.int(13, 34), rng.int(11, 28)), wet: k % 5 == 0, eye: eye.unwrap_or(k % 7 == 0), big: k % 11 == 0 };
        halls::cut(&mut rng, ask, &[]).map(|g| (ask, g))
    }).collect()
}
const HUNG: &str = "ibs?!@";

/// What each of the rooms is there for, asked of thousands that were made for cells of every measure; and that they differ.
fn needed(kind: RoomKind) {
    use std::collections::BTreeSet;
    let mut rng = Rng::new(17);
    let (mut made, mut plans, mut shapes, mut names) = (0, BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for k in 0..3000 {
        let ask = halls::Ask { biome: BIOMES[k % 6], most: (rng.int(13, 34), rng.int(11, 28)), wet: k % 4 == 0, eye: false, big: false };
        let Some(g) = needs::build(&mut rng, kind, ask, &[]) else { continue };
        made += 1;
        if k < 12 { println!("{} {:?} {:?}", g.name, g.shape, ask.biome); for r in g.c.chunks(g.w as usize) { println!("{}", String::from_utf8_lossy(r)); } }
        plans.insert(g.c.clone()); shapes.insert(format!("{:?}", g.shape)); names.insert(g.name);
        assert!(g.whole() && halls::doors(&g), "{}", g.name);
        let rim = (0..g.w).flat_map(|x| [(x, 0), (x, g.h - 1)]).chain((0..g.h).flat_map(|y| [(0, y), (g.w - 1, y)]));
        for (x, y) in rim { assert!("#X@".contains(g.at(x, y) as char), "{} is open at {x},{y}", g.name); }
        let find = |c: u8| -> Vec<(i32, i32)> { (0..g.c.len() as i32).filter(|i| g.c[*i as usize] == c).map(|i| (i % g.w, i / g.w)).collect() };
        let free = |(x, y): (i32, i32)| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|d| { let c = g.at(x + d.0, y + d.1); !is_wall(c) && !stands(c) }).count();
        if !matches!(kind, RoomKind::Treasure | RoomKind::Trap) { assert!(g.c.iter().all(|c| !b"EZtRMV^do".contains(c)), "{}: somebody, or something, waits in it", g.name); }
        if kind == RoomKind::Trap {
            let mut safe = g.clone();
            assert!(g.c.iter().filter(|c| b"^do".contains(c)).count() >= 3);
            for c in &mut safe.c { if b"^do~".contains(c) { *c = b'#'; } }
            assert!(safe.whole(), "{}: the safe way is cut in two", g.name);
        } else if kind == RoomKind::Start {
            let [(x, y)] = find(b'1')[..] else { panic!("{}: one way in", g.name) };
            assert!((-1..=1).all(|b| (-1..=1).all(|a| a == 0 && b == 0 || g.at(x + a, y + b) == b':')), "{}: no room to stand", g.name);
            assert!(g.hang.iter().filter(|c| **c == b'i').count() > 1, "{}: it is dark", g.name);
        } else if kind == RoomKind::Vault {
            assert!(find(b'c').len() >= 2 && find(b'$').len() >= 5, "{}: too little behind iron", g.name);
            assert!(find(b'c').iter().all(|&p| free(p) > 0), "{}: a chest nobody gets to", g.name);
        } else if kind == RoomKind::Shop {
            let [(x, y)] = find(b'&')[..] else { panic!("{}: one who trades", g.name) };
            assert!(free((x, y)) > 0 && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| is_wall(g.at(x + d.0, y + d.1))), "{}: no wall behind who trades", g.name);
            assert_eq!(find(b'G').len(), 6);
            assert!(find(b'G').iter().all(|&p| free(p) == 4), "{}: one cannot go round every stand", g.name);
        } else if kind == RoomKind::Treasure {
            assert!(find(b'c').len() == 1 && !find(b'$').is_empty() && free(find(b'c')[0]) > 0, "{}: nothing on show", g.name);
            assert!(find(b'^').len() < 6, "{}: whoever goes his rounds here is worn down by it", g.name);
            assert!(g.c.iter().filter(|c| b"^Z~".contains(c)).count() > 1, "{}: no reason not to", g.name);
        } else if kind == RoomKind::Secret {
            assert!(find(b'$').len() >= 2 && find(b'c').len() + find(b'H').len() == 1 && g.hang.contains(&b'?'), "{}: nothing to have looked for", g.name);
        } else if kind == RoomKind::Shrine {
            let [h] = find(b'H')[..] else { panic!("{}: one font", g.name) };
            assert_eq!(free(h), 4, "{}: one cannot go round the font", g.name);
        } else if matches!(kind, RoomKind::Memory | RoomKind::Ledger) {
            let [l] = find(b'L')[..] else { panic!("{}: one lectern", g.name) };
            let (p, apart) = (find(b'p'), if kind == RoomKind::Memory { 3 } else { 2 });
            assert_eq!(p.len(), if kind == RoomKind::Memory { 4 } else { 5 });
            assert!(free(l) > 0 && p.iter().all(|&p| free(p) > 1), "{}: something nobody gets to", g.name);
            for (k, a) in p.iter().enumerate() { for b in &p[..k] { assert!((a.0 - b.0).abs().max((a.1 - b.1).abs()) >= apart, "{}: a foot takes two plates", g.name); } }
        } else if kind == RoomKind::Arena {
            let [(x, y)] = find(b'O')[..] else { panic!("{}: one gem", g.name) };
            assert!((-3..=3).all(|b| (-3..=3).all(|a| a == 0 && b == 0 || g.at(x + a, y + b) == b'.')), "{}: no room to run", g.name);
        } else {
            let [(x, y)] = find(b'@')[..] else { panic!("{}: one stair", g.name) };
            let [(kx, ky)] = find(b'K')[..] else { panic!("{}: one Keeper", g.name) };
            assert_eq!(find(b'X').len(), 2);
            let (dx, dy) = if y == 0 { (0, 1) } else if y == g.h - 1 { (0, -1) } else if x == 0 { (1, 0) } else { (-1, 0) };
            assert!((kx - x).abs() + (ky - y).abs() < 5, "{}: the Keeper is not at the stair", g.name);
            assert!(find(b'F').len() > 0, "{}: no fire beside the stair", g.name);
            // Seen from the far wall, and three wide all the way.
            let long = if dx == 0 { g.h } else { g.w } - 1;
            assert!(long >= 10);
            for k in 1..long { for s in -1..=1 { let c = g.at(x + dx * k + dy * s, y + dy * k + dx * s); assert!(!is_wall(c) && !stands(c), "{}: {} stands in the way", g.name, c as char); } }
        }
    }
    println!("{kind:?}: {made} of 3000 at the first try, {} different, {shapes:?}", plans.len());
    assert!(made > 1800, "{kind:?}: only {made} of 3000 came to anything");
    assert!(plans.len() as f32 > made as f32 * 0.95 && shapes.len() > 3 && names.len() > 4, "{kind:?}: {} plans of {made}, {shapes:?}, {names:?}", plans.len());
}
#[test]
fn there_is_a_dry_way_past_the_traps() { needed(RoomKind::Trap); }
#[test]
fn one_comes_in_where_it_is_lit_and_clear() { needed(RoomKind::Start); }
#[test]
fn the_stair_is_seen_from_the_far_wall() { needed(RoomKind::Exit); }
#[test]
fn a_vault_is_worth_its_key() { needed(RoomKind::Vault); }
#[test]
fn one_can_go_round_every_stand_in_a_shop() { needed(RoomKind::Shop); }
#[test]
fn a_treasure_has_a_reason_not_to() { needed(RoomKind::Treasure); }
#[test]
fn a_secret_room_has_something_to_find() { needed(RoomKind::Secret); }
#[test]
fn one_can_go_all_round_a_font() { needed(RoomKind::Shrine); }
#[test]
fn a_tune_is_played_on_four_plates_well_apart() { needed(RoomKind::Memory); }
#[test]
fn five_weights_are_seen_from_the_ledger() { needed(RoomKind::Ledger); }
#[test]
fn there_is_room_to_run_in_an_arena() { needed(RoomKind::Arena); }

#[test]
fn a_room_is_cut_to_any_measure() {
    use gem_core::place::Shape;
    let mut made: std::collections::BTreeMap<String, (u32, f32, f32)> = Default::default();
    let all = cuts(4000, None);
    assert!(all.len() > 3800, "only {} of 4000 came to anything", all.len());
    for (ask, g) in &all {
        let most = ask.most;
        assert!(g.whole() && g.w <= most.0.max(11) && g.h <= most.1.max(10), "{} is {}x{} of {most:?}", g.name, g.w, g.h);
        assert!((0..g.w).all(|x| g.at(x, 0) == b'#' && g.at(x, g.h - 1) == b'#') && (0..g.h).all(|y| g.at(0, y) == b'#' && g.at(g.w - 1, y) == b'#'), "{} has no outer wall", g.name);
        assert!(g.count(b'$') > 0, "nothing to come for in {}", g.name);
        // It may turn its back on one side, as there are plenty more to choose from.
        let shut: Vec<usize> = (0..4).filter(|&side| g.slots().iter().filter(|s| s.side == side).count() < 2).collect();
        assert!(shut.len() < 2, "no wall for a door in {} on these sides (0 east, 1 south, 2 west, 3 north): {shut:?}", g.name);
        // What hangs on a wall inside has floor before it.
        for y in 0..g.h { for x in 0..g.w { if HUNG.contains(g.at(x, y) as char) { assert!([(0, 1), (0, -1), (1, 0), (-1, 0)].iter().any(|d| !is_wall(g.at(x + d.0, y + d.1))), "{}: nothing before what hangs at {x},{y}", g.name); } } }
        let e = made.entry(format!("{:?}", g.shape)).or_insert((0, 999., 0.));
        let area = g.c.iter().filter(|c| **c != b'#').count() as f32;
        *e = (e.0 + 1, e.1.min(area), e.2.max(area));
    }
    println!("{made:?}");
    for s in [Shape::Chamber, Shape::Cell, Shape::Gallery, Shape::Hall, Shape::Court, Shape::Round, Shape::Cross, Shape::Ell, Shape::Nested, Shape::Cave] { assert!(made.contains_key(&format!("{s:?}")), "no {s:?} in {made:?}"); }
}

/// Everything that was ever done in a plain room is met, in walls of several kinds, and no two rooms of a work are laid alike.
#[test]
fn a_work_is_another_room_in_other_walls() {
    use gem_core::delve::works::{self, Work};
    let all = cuts(12000, None);
    for w in [Work::Columns, Work::Tombs, Work::Vaults, Work::Stores, Work::Kilns, Work::Tables, Work::Shelves, Work::Figures, Work::Tanks, Work::Barricades, Work::Digging, Work::Beds] {
        let of: Vec<&(halls::Ask, Grid)> = all.iter().filter(|a| works::names(w).contains(&a.1.name)).collect();
        let shapes: std::collections::BTreeSet<String> = of.iter().map(|a| format!("{:?}", a.1.shape)).collect();
        let alike: std::collections::BTreeSet<&Vec<u8>> = of.iter().map(|a| &a.1.c).collect();
        println!("{w:?}: {} in {shapes:?}", of.len());
        assert!(of.len() > 80 && shapes.len() >= 5 && alike.len() == of.len(), "{w:?}: {} in {shapes:?}, {} of them different", of.len(), alike.len());
        // Nobody dug a basin where it would not fill.
        assert!(w != Work::Tanks || of.iter().all(|a| a.0.wet));
    }
}

/// Somebody who is watched gets across from one thing to stand behind to the next. In the rooms that were drawn for it one had to go further
/// than `COVER` for it from 11 in a hundred tiles, and from 35 in the worst.
#[test]
fn a_room_that_is_watched_has_cover() {
    use gem_core::delve::works::bare;
    let all = cuts(2400, Some(true));
    let share = |g: &Grid| bare(g).len() as f32 / g.c.iter().filter(|c| !is_wall(**c) && !stands(**c)).count() as f32;
    let mut of: Vec<(f32, &str)> = all.iter().map(|a| (share(&a.1), a.1.name)).collect();
    assert!(all.iter().all(|a| a.1.count(b'E') == 1), "nobody was posted");
    of.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mean = of.iter().map(|a| a.0).sum::<f32>() / of.len() as f32;
    println!("{} rooms, {mean:.3} of the ground bare; the worst {:?}", of.len(), &of[..6]);
    assert!(mean < 0.11 && of[0].0 < 0.35, "{mean:.3}, the worst {:?}", of[0]);
}

/// Where nothing better will go there is still a room, whatever is asked.
#[test]
fn four_walls_always_go() {
    let mut rng = Rng::new(3);
    for w in 8..=36 { for h in 8..=30 { for eye in [false, true] {
        let g = halls::plain(&mut rng, halls::Ask { biome: Biome::Stone, most: (w, h), wet: false, eye, big: false });
        assert!(g.whole() && g.count(b'$') == 1 && (0..4).all(|side| g.slots().iter().filter(|s| s.side == side).count() >= 2), "{w}x{h}");
    } } }
}

/// Open ways are walked through, seen through and never have to shut; and floors are not all of one measure.
#[test]
fn rooms_stand_open_to_each_other() {
    let (mut arches, mut floors, mut shapes) = (0, 0, std::collections::BTreeSet::new());
    let (mut least, mut most) = (usize::MAX, 0);
    for k in gem_asked::seeds(60) { for d in 1..=FLOORS {
        let f = floor(seed(k), d, Options::default());
        assert!(f.w <= gem_core::delve::halls::MOST && f.h <= gem_core::delve::halls::MOST, "the renderer has no room for {}x{}", f.w, f.h);
        assert_eq!(f.plan.sites.len(), f.rooms.len());
        let walk = f.steps(f.start);
        let open: Vec<&Door> = f.doors.iter().filter(|d| d.kind == DoorKind::Arch).collect();
        arches += open.len() / 2;
        floors += 1;
        for a in &open {
            let (x, y) = a.center();
            assert!(walk[f.idx(x, y)] < u16::MAX, "seed {k} depth {d}: nobody gets to the arch at {x},{y}");
            let b = open.iter().find(|b| b.room == a.other && b.other == a.room).expect("an open way has two ends").center();
            assert!(gem_core::nav::clear(&f, x, y, b.0, b.1, false), "seed {k} depth {d}: it cannot be seen through");
        }
        // Whoever asks the doors is told of every way there is: no floor is next to another room's, or a passage's, but in a doorway.
        let mut door = vec![false; f.tiles.len()];
        for (x, y) in f.doors.iter().flat_map(|d| d.tiles()) { door[(y * f.w + x) as usize] = true; }
        assert_eq!(door.iter().filter(|d| **d).count(), f.door_at.iter().filter(|d| **d >= 0).count(), "seed {k} depth {d}");
        let hidden = |i: usize| f.room_at[i] >= 0 && f.rooms[f.room_at[i] as usize].kind == RoomKind::Secret;
        for i in 0..f.tiles.len() - f.w as usize { for j in [i + 1, i + f.w as usize] {
            assert!(!f.tiles[i].open() || !f.tiles[j].open() || f.room_at[i] == f.room_at[j] || door[i] || door[j] || hidden(i) || hidden(j), "seed {k} depth {d}: {},{} is open to the side", i as i32 % f.w, i as i32 / f.w);
        } }
        for r in f.rooms.iter().filter(|r| r.kind == RoomKind::Normal) {
            shapes.insert(format!("{:?}", f.site(r.id).shape));
            let n = f.room_at.iter().filter(|x| **x == r.id as i16).count();
            (least, most) = (least.min(n), most.max(n));
        }
    } }
    println!("{arches} open ways on {floors} floors, rooms of {least} to {most} tiles, {shapes:?}");
    if gem_asked::all("how many there are of all the seeds") { assert!(arches > floors * 2 && shapes.len() >= 9 && least < 50 && most > 350, "{arches} open ways on {floors} floors, rooms of {least} to {most} tiles, {shapes:?}"); }
}

/// Two floors in three are somebody's house: a great room, and wings whose rooms hang together and were for something.
/// A lantern does not find the end of a great room, so something burns there, whichever way one comes in.
#[test]
fn a_great_room_has_a_fire_to_walk_towards() {
    use gem_core::delve::goal::{great, ways};
    let (mut looks, mut lit) = ([0; 3], [0; 3]);
    for k in gem_asked::seeds(80) { for d in 1..=FLOORS {
        let f = floor(seed(k), d, Options::default());
        for r in f.rooms.iter().filter(|r| great(&f, r.id)) { for w in ways(&f, r.id) {
            looks[d as usize - 1] += 1;
            lit[d as usize - 1] += w.lit(&f, r.id) as u32;
        } }
    } }
    println!("{lit:?} of {looks:?} ways into great rooms");
    if gem_asked::all("how many there are of all the seeds") { for d in 0..3 { assert!(looks[d] > 40 && lit[d] * 100 >= looks[d] * 95, "{lit:?} of {looks:?}"); } }
}
/// And it shows from there: the lights of the world itself are asked, standing in the way in.
#[test]
fn the_fire_at_the_far_end_is_seen_from_the_way_in() {
    use gem_core::{Input, LightKind, World, data::Delver, delve::goal::{great, ways}};
    let (mut looks, mut seen) = (0, 0);
    for k in gem_asked::seeds(36) {
        let mut w = World::new(seed(k), Delver::ALL[0]);
        w.mobs.clear();
        for r in (0..w.floor.rooms.len()).filter(|r| great(&w.floor, *r)).collect::<Vec<_>>() { for way in ways(&w.floor, r) {
            let ((x, y), (fx, fy)) = (way.at, way.face);
            let p = &mut w.player;
            (p.x, p.y, p.px, p.py, p.face, p.lives) = (x, y, x, y, fy.atan2(fx), 9);
            w.step(&Input { aim: Some(w.player.face), ..Default::default() });
            looks += 1;
            seen += w.lights.iter().any(|l| matches!(l.kind, LightKind::Torch | LightKind::Brazier) && (l.x - x) * fx + (l.y - y) * fy >= 6. && w.floor.room_of(l.x, l.y) == r as i32) as u32;
        } }
    }
    println!("{seen} of {looks} ways into great rooms show a fire");
    if gem_asked::all("how many there are of all the seeds") { assert!(looks > 60 && seen * 100 >= looks * 95, "{seen} of {looks}"); }
}
/// An arch is a way in for the room on either side of it: both know of it, nothing stands in it or right before it, and nothing
/// hangs where there is no wall.
#[test]
fn nothing_is_in_the_way_of_an_arch() {
    let (mut arches, mut lone, mut inside, mut before, mut hung, mut mouths) = (0, 0, vec![], vec![], vec![], vec![]);
    for k in gem_asked::seeds(20) { for d in 1..=FLOORS {
        let f = floor(seed(k), d, Options::default());
        for a in f.doors.iter().filter(|a| a.kind == DoorKind::Arch) {
            arches += 1;
            lone += !f.doors.iter().any(|b| b.kind == DoorKind::Arch && (b.room, b.other) == (a.other, a.room)) as u32;
            for (x, y) in a.tiles() {
                let by = |dx: i32, dy: i32| f.things.iter().filter(move |t| (t.x.floor() as i32, t.y.floor() as i32) == (x + dx, y + dy));
                inside.extend(by(0, 0).map(|t| (k, d, t.kind)));
                for (dx, dy) in if a.across { [(1, 0), (-1, 0)] } else { [(0, 1), (0, -1)] } { before.extend(by(dx, dy).filter(|t| t.solid).map(|t| (k, d, t.kind))); }
            }
        }
        // The one way in without a doorway: a den's own end of its passage.
        for t in f.things.iter().filter(|t| t.solid && f.rooms[t.room].kind == RoomKind::Secret) {
            if [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)].iter().any(|o| { let i = f.idx(t.x + o.0, t.y + o.1); f.tiles[i].open() && f.room_at[i] < 0 }) { mouths.push((k, d, t.kind)); }
        }
        for t in f.things.iter().filter(|t| matches!(t.kind, ThingKind::Torch | ThingKind::Banner | ThingKind::Shelf | ThingKind::Vein | ThingKind::Writing | ThingKind::Sluice | ThingKind::Cleat | ThingKind::Ore)) {
            let o = t.out();
            if f.tiles[f.idx(t.x - o.0 * 0.1, t.y - o.1 * 0.1)].open() { hung.push((k, d, t.kind)); }
        }
    } }
    println!("{arches} arches on 60 floors, {lone} known to one side only; in them {inside:?}; before them {before:?}; hung on nothing {hung:?}; in the mouth of a den {mouths:?}");
    assert!(lone == 0 && inside.is_empty() && before.is_empty() && hung.is_empty());
    if gem_asked::all("how many there are of all the seeds") { assert!(arches > 100); }
}
#[test]
fn houses_have_wings() {
    use gem_core::place::{House, Purpose};
    let (mut houses, mut kept, mut meant, mut short) = (0, 0, 0, 0);
    let mut kinds = std::collections::BTreeSet::new();
    for k in gem_asked::seeds(80) { for d in 1..=FLOORS {
        let f = floor(seed(k), d, Options::default());
        for x in f.doors.iter().filter(|x| x.kind == DoorKind::Crack && f.rooms[x.room].kind != RoomKind::Secret && f.rooms[x.other].kind != RoomKind::Secret) {
            short += 1;
            // One bomb is enough: the way behind it is walked to already from the other end.
            let (walk, (cx, cy)) = (f.steps(f.start), x.center());
            let ends = [1., -1.].map(|k| if x.across { (cx + k, cy - 0.5) } else { (cx - 0.5, cy + k) });
            assert!(ends.iter().all(|p| walk[f.idx(p.0, p.1)] < u16::MAX), "seed {k} depth {d}: more than one wall between {} and {}", x.room, x.other);
        }
        if f.plan.house == House::Delve { continue; }
        houses += 1;
        let rooms = f.rooms.iter().filter(|r| f.site(r.id).purpose != Purpose::Any).inspect(|r| { kinds.insert(format!("{:?}", f.site(r.id).purpose)); }).count();
        meant += rooms;
        kept += (rooms >= 3) as u32;
        for w in 1..f.plan.wings.len() {
            let of: Vec<usize> = (0..f.rooms.len()).filter(|r| f.site(*r).wing == w as u8).collect();
            assert!(!of.is_empty() && of.iter().all(|r| of.len() == 1 || f.rooms[*r].links.iter().any(|o| of.contains(o))), "seed {k} depth {d}: a wing in pieces, {of:?}");
        }
    } }
    println!("{houses} houses in 240 floors, {kept} with three rooms or more to them, {meant} rooms meant for something, {short} floors with a way through a wall: {kinds:?}");
    if gem_asked::all("how many there are of all the seeds") { assert!(houses > 150 && kept * 10 > houses * 7 && kinds.len() >= 9 && short > 20, "{houses} houses, {kept} kept, {short} ways through: {kinds:?}"); }
}

fn check(f: &Floor, seed: u32) -> Metrics {
    let depth = f.depth;
    if let Err(e) = f.audit() { panic!("seed {seed} depth {depth}: {e}"); }
    // `audit` is asked of floors somebody has been on as well, where things are gone. Here nobody was.
    if let Some(t) = f.things.iter().find(|t| t.gone) { panic!("seed {seed} depth {depth}: a {:?} is gone before anybody came", t.kind); }
    let m = measure(f);
    let at = format!("seed {seed} depth {depth}: {m:?}");
    assert!(m.loops >= 1 && m.looped > 0.99, "a room with two doors that lead to the same dead end; {at}");
    assert!(m.long >= m.short, "no second way to the stair; {at}");
    assert!(m.short >= 3 && m.walk >= 30, "the stair is next to the way in; {at}");
    assert!(m.dead_ends <= 4, "{at}");
    assert!(m.sweep < f.toll, "one walk pays the door; {at}");
    assert!(m.drag <= 40, "a passage with no end; {at}");
    let bones: Vec<_> = f.spawns.iter().filter(|s| s.kind == MobKind::Bonehand).collect();
    assert!(bones.len() >= [4, 6, 9][depth as usize - 1] && bones.iter().all(|a| bones.iter().filter(|b| b.room == a.room).count() > 1), "a sleeper alone, or too few; {at}");
    // Seen from inside it a floor is not flat, and its rooms are taller than the ways between them.
    let tall = |r: &Room| (0..f.tiles.len()).filter(|&i| f.room_at[i] == r.id as i16).map(|i| f.ceil[i]).fold(0., f32::max);
    assert!(f.rooms.iter().all(|r| tall(r) >= DOOR_H + 0.4) && f.rooms.iter().any(|r| tall(r) > 4.), "{at}");
    assert!(f.ground.iter().any(|&g| g > 0.) && f.ground.iter().any(|&g| g < 0.), "{at}");
    for r in &f.rooms {
        assert!(!r.name.is_empty() && f.rooms[..r.id].iter().all(|o| o.name != r.name), "{} is here twice; {at}", r.name);
        let deg = r.links.len();
        if deg < 2 { assert!(matches!(r.kind, RoomKind::Exit | RoomKind::Vault | RoomKind::Arena | RoomKind::Treasure | RoomKind::Secret), "{:?} is a dead end that asks nothing; {at}", r.kind); }
    }
    // The key and the lock are not next to one another, and the shop is not a trap.
    let room = |k| f.things.iter().find(|t| t.kind == k).unwrap().room;
    let vault = f.rooms.iter().find(|r| r.kind == RoomKind::Vault).unwrap();
    assert!(!vault.links.contains(&room(ThingKind::Key)) || f.rooms.len() < 12, "the key hangs beside its lock; {at}");
    assert!(f.spawns.iter().all(|s| s.room != room(ThingKind::Shopkeeper)), "{at}");
    if depth > 1 { assert!(f.spawns.iter().any(|s| s.kind == MobKind::Sentry), "nobody is watching; {at}"); }
    m
}

/// Every promise over `n` seeds at one depth, and what the floors were like on the whole.
fn sweep(n: u32, depth: u32) -> String {
    let (mut s, mut times) = ([0f64; 18], vec![]);
    for k in 0..n {
        let t = Instant::now();
        let f = floor(seed(k), depth, options(seed(k)));
        let mut took = t.elapsed();
        // On a busy machine a slow one is usually somebody else's fault: ask again before believing it.
        for _ in 0..4 { if took.as_millis() < 30 { break; } let t = Instant::now(); floor(seed(k), depth, options(seed(k))); took = took.min(t.elapsed()); }
        times.push(took);
        let m = check(&f, seed(k));
        let solid = |t: &&Thing| t.solid;
        for (a, v) in s.iter_mut().zip([m.rooms as f32, m.loops as f32, m.short as f32, m.long as f32, m.walk as f32, m.dead_ends as f32, m.sweep as f32, f.free_gems as f32, m.branches as f32, m.sight, m.cover, m.lit, m.exposed, m.orbit, m.drag as f32, f.w as f32, f.h as f32, f.things.iter().filter(solid).count() as f32]) { *a += v as f64 / n as f64; }
    }
    times.sort();
    let names = ["rooms", "loops", "short", "long", "walk", "dead ends", "gems on short way", "free gems", "in rooms", "sight", "cover", "lit", "exposed", "orbit", "drag", "w", "h", "solids"];
    let mean = times.iter().sum::<std::time::Duration>() / n;
    format!("depth {depth}: {} | median {:?} mean {mean:?} p99 {:?} worst {:?}", names.iter().zip(s).map(|(n, v)| format!("{n} {v:.2}")).collect::<Vec<_>>().join(", "), times[times.len() / 2], times[times.len() * 99 / 100], times[times.len() - 1])
}
fn sweep_all(n: u32) {
    for line in gem_asked::map(1..=FLOORS, |d| sweep(n, d)) { println!("{line}"); }
}

#[test]
fn floors_keep_their_shape() {
    if gem_asked::full() { sweep_all(150); return; }
    // More than a few: with seven seeds a fault in one floor of ten was missed, and nothing else looks at a whole floor.
    for k in 0..if gem_asked::full() { 150 } else { 40 } { for d in 1..=FLOORS {
        let s = seed(k);
        check(&floor(s, d, options(s)), s);
    } }
}

#[test]
#[ignore = "minutes long: cargo test --release -p gem_core --test generation -- --ignored --nocapture"]
fn twenty_thousand_seeds() { sweep_all(20_000); }

#[test]
#[ignore = "a report on why candidates are refused"]
fn why_candidates_fail() {
    let mut why: std::collections::BTreeMap<String, u32> = Default::default();
    for k in 0..600 { for d in 1..=FLOORS {
        let e = match attempt(seed(k), d, options(k), 0) { None => "did not fit".into(), Some(f) => f.audit().err().unwrap_or("sound".into()) };
        *why.entry(format!("{d} {}", e.chars().filter(|c| c.is_alphabetic() || *c == ' ').collect::<String>())).or_default() += 1;
    } }
    for (e, n) in why { println!("{n:5} {e}"); }
}

#[test]
fn the_same_seed_is_the_same_floor_everywhere() {
    // Worked out once and written down: a change here is a change to every seed anyone has ever shared.
    let mut h = 2166136261u32;
    for s in 0..6 { for d in 1..=FLOORS {
        let f = floor(s, d, Options::default());
        let mut eat = |v: u32| h = (h ^ v).wrapping_mul(16777619);
        for t in &f.tiles { eat(*t as u32); }
        for (g, c) in f.ground.iter().zip(&f.ceil) { eat((g * 4.) as i32 as u32); eat((c * 100.) as u32); }
        for t in &f.things { eat(t.kind as u32); eat((t.x * 100.) as u32); eat((t.y * 100.) as u32); eat(t.n as u32 * 2 + t.on as u32); eat((t.face * 100.) as i32 as u32); }
        for m in &f.spawns { eat(m.kind as u32); eat((m.x * 100.) as u32); eat((m.y * 100.) as u32); }
        for s in &f.springs { eat(s.x as u32); eat(s.y as u32); }
        for m in &f.made { eat(m.what as u32); eat(m.room as u32); eat(m.smith.map_or(0, |i| i as u32 + 1)); for l in &m.lies { eat(l.stuff as u32); eat((l.x * 100.) as u32); eat((l.y * 100.) as u32); eat((l.much * 100.) as u32); } }
    } }
    // The fingerprint includes the Old Engine, the Crystal Cellar's paved conductor, the graded brook beds, and the lodestone
    // that says where a room adrift lies.
    assert_eq!(h, 0xb8a684d6, "{h:#010x}");
}

/// Somebody who comes back does not go the way they went: neither from one run to the next nor from one floor to the one below.
#[test]
fn a_floor_is_not_gone_through_like_the_last_one() {
    use gem_core::delve::{Route, said};
    for s in 0..200 { let r = [1, 2, 3].map(|d| said(seed(s), d, 0).route); assert!(r[0] != r[1] && r[1] != r[2] && r[0] != r[2], "seed {s}: {r:?}"); }
    for d in 1..=FLOORS {
        for r in Route::ALL { let n = (0..400).filter(|s| said(seed(*s), d, 0).route == r).count(); assert!(n > 20 || !r.fits(d), "{r:?} on {n} of 400 floors {d}"); }
        // What stands on the shortest way, room by room.
        let mut ways: std::collections::BTreeMap<String, u32> = Default::default();
        for s in 0..200 {
            let f = floor(seed(s), d, options(seed(s)));
            let (mut from, mut q, mut k) = (vec![usize::MAX; f.rooms.len()], vec![f.exit_room], 0);
            from[f.exit_room] = f.exit_room;
            while k < q.len() { for &o in &f.rooms[q[k]].links { if from[o] == usize::MAX { from[o] = q[k]; q.push(o); } } k += 1; }
            let (mut at, mut way) = (0, String::new());
            while at != f.exit_room { at = from[at]; way += &format!("{:?} ", f.rooms[at].kind); }
            *ways.entry(way).or_default() += 1;
        }
        let (way, most) = ways.iter().max_by_key(|w| w.1).unwrap();
        println!("depth {d}: {} ways through 200 floors, the commonest {most} times: {way}", ways.len());
        assert!(*most <= 70 && ways.len() >= 16, "depth {d}: {} ways, {most} times {way}", ways.len());
    }
}

/// What a run is dealt it gets: a way that can never be laid would be passed over in silence, and nobody would miss it.
#[test]
fn every_way_through_can_be_laid_on_every_floor_it_is_dealt_to() {
    use gem_core::delve::{Route, attempt, said};
    for d in 1..=FLOORS { for r in Route::ALL.into_iter().filter(|r| r.fits(d)) {
        let of: Vec<u32> = (0..).map(seed).filter(|s| said(*s, d, 0).route == r).take(30).collect();
        let n = of.iter().filter(|s| attempt(**s, d, Options::default(), 0).is_some()).count();
        println!("depth {d}: {r:?} {n} of 30");
        assert!(n >= 15, "depth {d}: {r:?} was laid {n} times in 30");
    } }
}

/// What a room was for says what is in it and not how its walls go: a mess may have a corner in it and a library be round.
#[test]
fn what_a_room_was_for_does_not_say_what_shape_it_is() {
    use gem_core::delve::house::fit;
    use gem_core::place::{Purpose::*, Shape};
    let mut rng = Rng::named(5, "walls");
    for p in [Barracks, Armoury, Refectory, Library, Chapel, Throne, Garden, Stores] {
        let (mut n, mut straight, mut shapes) = (0, 0, std::collections::BTreeMap::<String, u32>::new());
        for k in 0..300 {
            let Some(g) = fit(&mut rng, p, Biome::Stone, [(26, 19), (18, 24), (17, 15)][k % 3], false, &[]) else { continue };
            // Whatever its walls are, one gets everywhere in it.
            assert!(g.whole() && !g.slots().is_empty(), "{p:?} {:?}", g.shape);
            let corner = |x: i32, y: i32| g.at(x, y) == b'#';
            n += 1;
            straight += !(corner(1, 1) || corner(g.w - 2, 1) || corner(1, g.h - 2) || corner(g.w - 2, g.h - 2) || g.shape == Shape::Nested) as u32;
            *shapes.entry(format!("{:?}", g.shape)).or_default() += 1;
        }
        println!("{p:?}: {n} rooms, {straight} of four straight walls, {shapes:?}");
        assert!(straight * 2 < n && shapes.len() >= 3, "{p:?}: {straight} of {n} are boxes, {shapes:?}");
    }
}

/// Where there is one thread, a floor is drawn between other things, and whoever comes for it early finishes it.
#[test]
fn a_floor_drawn_in_pieces_is_the_same_floor() {
    use gem_core::delve::draw;
    use gem_matter::slow::Slow;
    for s in gem_asked::seeds(8) { for d in 1..=FLOORS {
        let whole = format!("{:?}", floor(seed(s), d, options(s)));
        let mut slow = Slow::new(draw(seed(s), d, options(s)));
        let (mut n, mut early) = (0, Slow::new(draw(seed(s), d, options(s))));
        let made = loop { n += 1; if let Some(f) = slow.step() { break f; } };
        assert!(n > 12, "drawn in only {n} pieces");
        assert!(format!("{made:?}") == whole, "seed {s} depth {d} is another floor in pieces");
        for _ in 0..n / 2 { assert!(early.step().is_none()); }
        assert!(format!("{:?}", early.finish()) == whole, "seed {s} depth {d} is another floor when it is wanted early");
    } }
}

/// All that is worked out of a floor before anybody is on it is the same whether that was done ahead of them, half of it, or not
/// at all: whoever goes down finds the same world.
#[test]
fn a_floor_made_ready_ahead_opens_as_the_same_world() {
    use gem_core::*;
    let (mut took, mut n, mut crumbs) = ([std::time::Duration::ZERO; 2], 0, 0);
    for s in gem_asked::seeds(12) { for d in 0..FLOORS {
        let mut one = World::new(seed(s), Delver::ALL[0]);
        if d > 0 { one.lab_goes(d); }
        let mut other = one.clone();
        one.lab_ahead(None, false);
        other.lab_ahead(Some(if s % 2 == 0 { usize::MAX } else { 3 + s as usize * 7 }), false);
        for (k, w) in [&mut one, &mut other].into_iter().enumerate() { let t = std::time::Instant::now(); w.lab_goes(d + 1); if s % 2 == 0 { took[k] += t.elapsed(); } }
        assert!(one.save_differs(&other).is_none(), "seed {s} depth {}: {:?}", d + 1, one.save_differs(&other));
        for _ in 0..60 { for w in [&mut one, &mut other] { w.step(&Input::default()); } }
        assert!(one.save_differs(&other).is_none(), "seed {s} depth {}, a second on: {:?}", d + 1, one.save_differs(&other));
        crumbs += one.floor.crumbs.lie.len();
        n += (s % 2 == 0) as u32;
    } }
    println!("{:?} to draw and open one, {:?} to open one that was ready", took[0] / n, took[1] / n);
    if gem_asked::all("how many there are of all the seeds") { assert!(crumbs > 0); }
}

/// It is made ready for the way somebody comes. Down the stair there is a landing, under the gate the foot of a stair, and after
/// a fall neither: on each of them the floor that was made ready is the one that opens, and nothing is worked out twice.
#[test]
fn every_way_down_finds_its_floor_ready() {
    use gem_core::*;
    let ways: [(&str, fn(&mut World)); 3] = [("the stair", |w| w.lab_descends()), ("a fall", |w| w.lab_goes(w.depth + 1)), ("the gate", |w| w.lab_under())];
    let mut chains = 0;
    for s in gem_asked::seeds(6) { for (k, (name, go)) in ways.into_iter().enumerate() { for d in if k == 2 { 0..1 } else { 1..FLOORS } {
        let mut one = if k == 2 { World::above(seed(s), Delver::ALL[0]) } else { World::new(seed(s), Delver::ALL[0]) };
        if d > 1 { one.lab_goes(d); }
        let mut other = one.clone();
        other.lab_ahead(Some(usize::MAX), k == 0);
        go(&mut one);
        let before = ahead::fitted();
        go(&mut other);
        assert_eq!((other.depth, ahead::fitted()), (d + 1, before + 1), "seed {s}: by {name} nobody uses what was made ready for depth {}", d + 1);
        assert!(one.save_differs(&other).is_none(), "seed {s} depth {} by {name}: {:?}", d + 1, one.save_differs(&other));
        // Where there is a chain in the floor they were laid twice, and the second time nobody asked the walls again.
        // Where anything else lies by then, heaped or run there, they are real and do not come again; and they lie untouched nowhere else.
        if other.floor.things.iter().any(|t| t.kind == map::ThingKind::Line) {
            chains += 1;
            let real: std::collections::HashSet<u32> = other.pools.cells.iter().map(|c| { let (x, y) = other.pools.spot(c.at); other.floor.idx(x, y) as u32 }).collect();
            // They fell off the walls as those were built. The old tears came after, and what lies before them is their own.
            let mut built = other.floor.clone();
            built.walls = Default::default();
            built.walls.may = masonry::may_open(&built);
            built.walls.plots = bond::plots(&built);
            let anew: Vec<_> = crumbs::Crumbs::of(&built).lie.into_iter().filter(|c| !real.contains(&c.tile)).collect();
            assert!(!anew.is_empty() && other.floor.crumbs.lie == anew, "seed {s} depth {}: {} lie, and anew it is {}", d + 1, other.floor.crumbs.lie.len(), anew.len());
        }
    } } }
    if gem_asked::all("how many there are of all the seeds") { assert!(chains > 0); }
}

#[test]
fn the_crown_has_room_to_charge_in_many_different_vaults() {
    let mut plans = std::collections::BTreeSet::new();
    for s in 0..96 {
        let f = Floor::crown_chamber(seed(s));
        let d = f.steps(f.start);
        let boss = &f.spawns[0];
        assert!(d[f.idx(boss.x, boss.y)] < u16::MAX, "seed {s}");
        for (i, tile) in f.tiles.iter().enumerate() {
            if tile.open() && f.flags[i] & SOLID == 0 { assert_ne!(d[i], u16::MAX, "seed {s}, tile {i}"); }
        }
        for t in &f.things { assert!(f.tile(t.x, t.y).open(), "seed {s}: {:?} in rock", t.kind); }
        plans.insert(f.tiles.iter().map(|t| *t as u8).collect::<Vec<_>>());
    }
    assert!(plans.len() > 80, "only {} different vaults", plans.len());
}

/// A passage can move a torch along a wall. It must leave the stair and the stones that flank it alone.
#[test]
fn the_way_into_the_last_room_keeps_the_way_down() {
    let (mut arches, mut missing) = (0, vec![]);
    for k in 0..if gem_asked::full() { 600 } else { 60 } { for depth in 1..=FLOORS {
        let Some(f) = attempt(seed(k), depth, options(k), 0) else { continue };
        let arch = f.doors.iter().any(|d| d.room == f.exit_room && d.kind == DoorKind::Arch);
        arches += usize::from(arch);
        if f.things.iter().filter(|t| t.kind == ThingKind::Stairs).count() != 1 { missing.push((k, depth, arch)); }
    } }
    assert!(arches > 0 && missing.is_empty(), "{arches} exits with arches, missing stairs (seed, depth, arch): {missing:?}");
}

/// Whoever is near a way down finds it ready, whichever it is: by the cave and by the shaft, through the floor beside the stair, and into the
/// next dungeon. Nobody says so: it is seen from where they are.
#[test]
fn it_is_seen_from_where_somebody_is_which_way_they_will_go() {
    use gem_core::*;
    let by_stair = |k: i32| move |w: &mut World| { let t = w.floor.things.iter().find(|t| t.kind == map::ThingKind::Stairs && t.n == k).expect("a way down").clone(); (w.player.x, w.player.y) = (t.x + t.out().0 * 3., t.y + t.out().1 * 3.); };
    let exit = |w: &mut World| { let r = &w.floor.rooms[w.floor.exit_room]; let (x, y) = (0..r.w * r.h).map(|k| (r.x + k % r.w, r.y + k / r.w)).map(|p| (p.0 as f32 + 0.5, p.1 as f32 + 0.5)).find(|p| w.floor.tile(p.0, p.1) == map::Tile::Floor && w.floor.room_of(p.0, p.1) == r.id as i32 && w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0).expect("room to stand"); (w.player.x, w.player.y, w.player.room) = (x, y, r.id as i32); };
    let steps = |w: &mut World| for _ in 0..3 { w.player.lives = 9; w.step(&Input::default()); };
    let mut tried = 0;
    let mut goes = |name: &str, mut w: World, go: &dyn Fn(&mut World)| {
        // A copy has nothing made ready.
        let mut one = w.clone();
        let t = Instant::now();
        go(&mut one);
        let (without, before) = (t.elapsed(), ahead::fitted());
        // It is drawn beside the game, and here nobody waits for that but this.
        w.finish_ahead();
        let t = Instant::now();
        go(&mut w);
        println!("{name}: {without:.1?} to draw and open, {:.1?} to open what was ready", t.elapsed());
        assert_eq!(ahead::fitted(), before + 1, "{name}: nothing was ready for depth {}", w.depth);
        assert!(one.save_differs(&w).is_none(), "{name}: {:?}", one.save_differs(&w));
        tried += 1;
    };
    for s in 0..4 {
        for k in 0..3 {
            let mut w = World::above_with(seed(s), Delver::ALL[0], 7);
            by_stair(k)(&mut w);
            steps(&mut w);
            goes(["the gate", "the cave", "the shaft"][k as usize], w, &|w| w.lab_under_by(k as usize));
        }
        let mut w = World::new(seed(s), Delver::ALL[0]);
        exit(&mut w);
        steps(&mut w);
        let (x, y) = (w.player.x, w.player.y);
        // They were on their way to the stair, and the floor gives.
        w.finish_ahead();
        let t = w.floor.add_thing(map::ThingKind::Slab, x, y, w.floor.exit_room);
        (t.state, t.t) = (1, 0.8);
        steps(&mut w);
        goes("the floor beside the stair", w, &|w| { let d = w.depth + 1; w.lab_goes(d) });
        let mut w = World::new(seed(s), Delver::ALL[0]);
        w.lab_goes(FLOORS);
        exit(&mut w);
        steps(&mut w);
        w.lab_descends();
        assert!(w.phase == Phase::Crossroads);
        steps(&mut w);
        goes("another dungeon", w, &|w| w.continue_cycle());
    }
    assert_eq!(tried, 20);
}

/// What somebody put together lies there after all else is settled, so whatever is there has the place and the number it had without it.
#[test]
fn another_weapon_on_a_floor_moves_nothing_else() {
    use gem_core::*;
    let (mut floors, mut lie) = (0, 0);
    for s in gem_asked::seeds(160) { for d in 1..=FLOORS {
        let mut w = World::new(seed(s), Delver::ALL[0]);
        if d > 1 { w.lab_goes(d); }
        floors += 1;
        let made: Vec<usize> = (0..w.lost.len()).filter(|k| w.lost[*k].figure == gem_matter::Figure::Wrought).collect();
        assert!(made.len() <= 1, "seed {s} depth {d}: {} of them", made.len());
        let Some(&k) = made.first() else { continue };
        lie += 1;
        let l = &w.lost[k];
        assert!(k + 1 == w.lost.len() && w.lost[..k].iter().all(|o| o.id < l.id) && w.mobs.iter().all(|m| m.id < l.id), "seed {s} depth {d}: something came after it");
        let at = w.floor.idx(l.at.0, l.at.1);
        assert!(w.floor.tiles[at].open() && w.floor.flags[at] & SOLID == 0, "seed {s} depth {d}: it lies in something");
    } }
    assert!(lie > 0 && lie < floors, "on {lie} of {floors} floors");
}
