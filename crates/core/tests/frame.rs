//! Roofs, and what they stand on: who bears what, and what happens when that is too much.

use gem_core::frame::Frame;
use gem_core::map::*;
use gem_core::support::Load;
use gem_core::*;
use gem_matter::{Stuff, breaks::Breaks};

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.step(&Input::default()); w.events.clear(); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); } }
fn worst(f: &Frame) -> f32 { f.bays.iter().map(|b| b.share()).fold(0., f32::max) }
fn hall() -> (World, [usize; 4]) { let mut w = lab(); let v = [(6.5, 5.5), (12.5, 5.5), (6.5, 9.5), (12.5, 9.5)].map(|p| w.lab_pillar(p.0, p.1)); (w.player.x, w.player.y) = (3.5, 11.5); (w, v) }

/// The case it is all for: one of four goes, and the rest groan; the next goes, and that side of the roof is down.
#[test]
fn one_pillar_is_borne_and_the_second_is_too_much() {
    let (mut w, v) = hall();
    w.lab_give(v[0]);
    wait(&mut w, 7.);
    let one = w.building.fallen.clone();
    let f = &w.building.frames[0];
    assert!(f.still && w.building.falls.is_empty(), "it has settled");
    assert!((1..=5).contains(&one.len()), "what lay on it is down, {} bays", one.len());
    assert!((0.5..=1.).contains(&worst(f)), "and the rest has more to bear: {}", worst(f));
    assert!(f.posts.len() == 3 && f.posts.iter().any(|p| f.bears(p) > 1.05), "the others too");
    assert!(w.worn_at(9.5, 5.5) > 0. || worst(f) > 0.3, "that can be heard");
    let had = one.len();
    w.lab_give(v[1]);
    wait(&mut w, 8.);
    let two: Vec<(i32, i32)> = w.building.fallen[had..].iter().map(|i| (*i as i32 % w.floor.w, *i as i32 / w.floor.w)).collect();
    println!("{had}, then {two:?}");
    assert!(two.len() > had, "{} after {had}", two.len());
    assert!(two.iter().all(|t| t.1 <= 8), "on that side: {two:?}");
    assert!(w.building.frames[0].posts.len() == 2 && [v[2], v[3]].iter().all(|i| !w.floor.things[*i].gone), "the other two stand");
    w.audit().unwrap();
}

/// Half cut through it bears less, and what it does not bear the others do.
#[test]
fn a_pillar_that_is_cut_leaves_its_load_to_the_others() {
    let (mut w, v) = hall();
    (w.player.x, w.player.y) = (5.3, 5.5);
    let mut asked = 0.;
    for k in 0..360 { w.player.lives = 9; w.step(&Input { aim: Some(0.), pitch: -0.4, attack: k % 60 == 0, ..Default::default() }); if w.floor.things[v[0]].gone { break; } if let Some(p) = w.prop(v[0]) { asked = p.strain; } }
    let f = &w.building.frames[0];
    let of = |i: usize| f.posts.iter().find(|p| p.thing == i).map(|p| (f.asked(p), f.bears(p)));
    println!("asked {asked}, {:?}", v.map(of));
    assert!(asked > 0.3 && w.worn_at(6.5, 5.5) > 0.3, "it groans: {asked}");
    assert!(of(v[1]).unwrap().1 >= 1.);
}

/// Nobody has touched it: no roof anywhere is asked for more than it bears, and nothing is worked out for it.
#[test]
fn no_floor_cracks_by_itself() {
    let (mut rooms, mut burnt) = (0, 0);
    for s in gem_asked::seeds(40) { for d in 1..=6 {
        let f = Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Options::default());
        let mut w = World::lab_on(f);
        w.mobs.clear();
        for r in 0..w.floor.rooms.len() {
            // A post that burnt before anybody came holds nothing: the roof it shored has long found its rest without it.
            if let Some(t) = w.floor.things.iter().find(|t| holds_roof(t.kind) && t.room == r && t.gone) {
                let most = w.roof_shares(t.x, t.y).iter().map(|b| b.1).fold(0., f32::max);
                assert!(most > 0. && most < 0.95, "seed {s} floor {d} room {r}, without its post: {most}");
                burnt += 1;
            }
            let Some(t) = w.floor.things.iter().find(|t| holds_roof(t.kind) && t.room == r && !t.gone) else { continue };
            // Somebody taps it, and that is all.
            let i = t.id;
            assert!(w.building.frames.iter().all(|f| f.room != r as i16));
            w.lab_frame(i);
            let f = w.building.frames.iter().find(|f| f.room == r as i16).unwrap_or_else(|| panic!("seed {s} floor {d} room {r}: nothing rests on what stands there"));
            assert!(worst(f) < 0.95 && f.posts.iter().all(|p| f.asked(p) < 0.5), "seed {s} floor {d} room {r}: {}", worst(f));
            rooms += 1;
        }
        wait(&mut w, 1.);
        assert!(w.building.fallen.is_empty() && !w.building.falls.iter().any(|f| matches!(f.load, Load::Bay(_))), "seed {s} floor {d}");
    } }
    println!("{rooms} rooms, {burnt} with a post that burnt");
    if gem_asked::all("how many there are of all the seeds") { assert!(rooms > 300 && burnt > 0, "{rooms}, {burnt}"); }
}

/// The same shape under the same load, struck the same: what becomes of it is up to what it is made of.
#[test]
fn five_stuffs_have_five_ends() {
    let end = |s: Stuff| {
        let mut w = lab();
        let i = w.lab_pillar(8.5, 7.5);
        w.lab_made_of(i, s);
        (w.player.x, w.player.y) = (7.35, 7.5);
        let mut n = 0;
        while n < 40 && !w.floor.things[i].gone { for t in 0..60 { w.player.lives = 9; w.step(&Input { aim: Some(0.), pitch: -0.5, attack: t == 0, ..Default::default() }); } n += 1; }
        (w.player.x, w.player.y) = (3.5, 11.5);
        wait(&mut w, 5.);
        let of: Vec<u32> = w.lost.iter().filter(|l| l.shard.as_ref().is_some_and(|q| q.of == s && !q.rooted)).map(|l| l.body.left).collect();
        (n, of.len(), of.iter().max().copied().unwrap_or(0))
    };
    let all = [Stuff::Stone, Stuff::Wood, Stuff::Iron, Stuff::Gem, Stuff::Cloth].map(|s| (s, end(s)));
    for (s, e) in &all { println!("{s:?} ({:?}): {} blows, {} pieces, the biggest of {}", s.breaks(), e.0, e.1, e.2); }
    let [stone, wood, iron, gem, cloth] = all.map(|a| a.1);
    assert!(all.iter().map(|a| a.0.breaks()).collect::<Vec<_>>().windows(2).all(|p| p[0] != p[1]) && all[4].0.breaks() == Breaks::Gives);
    assert!(iron.0 > stone.0 && stone.0 > wood.0.min(cloth.0), "iron stands longest");
    assert!(cloth.0 <= wood.0, "cloth holds up nothing");
    assert!(iron.0 == 40 || iron.2 > stone.2, "iron stays whole where stone breaks");
    assert!(gem.2 < stone.2 || gem.1 > stone.1, "crystal is slivers");
    let mut ends = [stone, wood, iron, gem, cloth].to_vec(); ends.sort_unstable(); ends.dedup();
    assert_eq!(ends.len(), 5);
}

/// Whoever has nothing to do has eyes for the roof.
#[test]
fn whoever_is_idle_steps_out_from_under_it() {
    let (mut w, v) = hall();
    let g = w.lab_guard(6.5, 6.6, false);
    let m = w.mobs.iter_mut().find(|m| m.id == g).unwrap();
    m.set(Mode::Idle);
    let hp = m.hp;
    // Out of its sight, or it would have better things to do.
    w.lab_give(v[0]);
    for _ in 0..600 { w.player.lives = 9; (w.player.x, w.player.y) = (16.5, 11.5); if let Some(m) = w.mobs.iter_mut().find(|m| m.id == g) && !matches!(m.mode, Mode::Idle | Mode::Dead) { m.set(Mode::Idle); } w.step(&Input::default()); }
    assert!(!w.building.fallen.is_empty());
    assert!(w.mobs.iter().any(|m| m.id == g && m.hp == hp), "it stood there");
}

/// A bomb breaks a thing once.
#[test]
fn there_is_no_more_of_it_after_a_bomb_than_there_was() {
    let left = |kind: ThingKind, bomb: bool| {
        let mut w = lab();
        // Alone with it: a bomb knocks a brazier apart too, and its pieces are none of this one's.
        for t in &mut w.floor.things { t.gone |= is_breakable(t.kind) || t.kind == ThingKind::Brazier; }
        w.floor.add_thing(kind, 8.5, 7.5, 0).n = 3;
        let i = w.floor.things.len() - 1;
        (w.player.x, w.player.y) = (3.5, 10.5);
        if bomb { w.lab_bomb(7.5, 7.5); } else { w.lab_break(i); }
        let mut most = 0;
        for _ in 0..200 { w.player.lives = 9; most = most.max(w.lost.iter().map(|l| l.body.left).sum::<u32>()); w.step(&Input::default()); }
        most
    };
    for kind in [ThingKind::Barrel, ThingKind::Crate, ThingKind::Table, ThingKind::Urn] { let (a, b) = (left(kind, false), left(kind, true)); assert!(b > 0 && b <= a, "{kind:?}: {b} under a bomb, {a} without"); }
}

/// Walking into what lies there, or kicking it, costs nobody a life.
#[test]
fn what_you_push_does_not_hurt_you() {
    let (mut tried, mut hurt) = (0, 0);
    for n in 0..3 {
        // Test contact with the pieces in a room with no lower floor to fall into.
        let mut floor = Floor::lab(5);
        floor.depth = tuning::FLOORS;
        let mut w = World::lab_on(floor);
        w.mobs.clear();
        w.lab_pillar(8.5, 7.5);
        w.lab_bomb(7.2 + n as f32 * 0.4, 7.);
        for _ in 0..900 { w.player.lives = 9; (w.player.x, w.player.y) = (3.5, 10.5); w.step(&Input::default()); }
        for id in w.lost.iter().filter(|l| l.shard.as_ref().is_some_and(|s| !s.rooted && s.mass > 300.)).map(|l| l.id).collect::<Vec<_>>() { for k in 0..12 { for kick in [false, true] {
            let mut v = w.clone();
            let at = v.lost.iter().find(|l| l.id == id).unwrap().at;
            let a = k as f32 * std::f32::consts::TAU / 12.;
            let (x, y) = (at.0 - a.cos() * 1.5, at.1 - a.sin() * 1.5);
            if !v.floor.tile(x, y).open() || v.floor.flags[v.floor.idx(x, y)] & SOLID != 0 { continue; }
            (v.player.x, v.player.y, v.player.px, v.player.py, v.player.face, v.player.safe_until) = (x, y, x, y, a, 0.);
            v.player.lives = 9;
            for _ in 0..25 { v.step(&Input { mx: a.cos(), my: a.sin(), aim: Some(a), ..Default::default() }); }
            for t in 0..60 { v.step(&Input { aim: Some(a), kick: kick && t == 0, ..Default::default() }); }
            (tried, hurt) = (tried + 1, hurt + (v.player.lives < 9) as u32);
        } } }
    }
    println!("{hurt} of {tried}");
    assert!(tried > 200 && hurt == 0, "{hurt} of {tried}");
}

/// Whatever has warned comes down or says that it holds: nobody is left to wonder. And what holds is kept with the set-up.
#[test]
fn what_warns_falls_or_is_seen_to_hold() {
    let (mut held, mut fell) = (0, 0);
    for gone in [&[0][..], &[1], &[0, 1], &[0, 3], &[0, 1, 2, 3]] {
        let (mut w, v) = hall();
        for i in gone { w.lab_give(v[*i]); }
        let (mut warned, mut said) = (std::collections::BTreeSet::new(), 0);
        for _ in 0..900 {
            w.player.lives = 9;
            w.step(&Input::default());
            warned.extend(w.building.falls.iter().filter_map(|f| if let Load::Bay(i) = f.load { Some(i) } else { None }));
            said += w.events.iter().filter(|e| e.kind == Ev::Holds).count();
            w.events.clear();
        }
        assert!(w.building.falls.is_empty(), "{gone:?}");
        assert_eq!(warned.is_empty(), w.building.fallen.is_empty(), "{gone:?}: a roof that warns comes down, if not all of it");
        for i in &warned { assert!(w.building.fallen.contains(i) || w.building.held.contains(i), "{gone:?}: nobody knows about {i}"); }
        assert_eq!(said > 0, !w.building.held.is_empty(), "{gone:?}");
        let text = w.lab_text(5, gem_core::scene::Place::Own);
        for i in &w.building.held { assert!(text.contains(&format!(" scar={i}")), "{text}"); }
        println!("{gone:?}: {} warned, {} down, held {:?}, said {said}", warned.len(), w.building.fallen.len(), w.building.held);
        (held, fell) = (held + w.building.held.len(), fell + w.building.fallen.len());
    }
    println!("{held} held, {fell} fell");
    assert!(fell > 0);
}

/// Noise brings down what is about to come down anyway, and nothing else.
#[test]
fn a_noise_fells_only_what_is_cut() {
    let (mut w, v) = hall();
    let shout = |w: &mut World, by: f32| { for i in 0..w.floor.tiles.len() { if w.floor.tiles[i].open() { w.shaken(i, by); } } wait(w, 5.); };
    for _ in 0..5 { shout(&mut w, 0.3); }
    assert!(w.building.fallen.is_empty() && v.iter().all(|i| !w.floor.things[*i].gone), "a sound hall stands in any noise there is");
    // Cut until it groans, and then somebody shouts. No further: from two thirds a single blow may fell it.
    (w.player.x, w.player.y) = (5.3, 5.5);
    let strain = |w: &World| w.prop(v[0]).map_or(0., |p| p.strain);
    for k in 0..1200 { if strain(&w) > 0.6 || w.floor.things[v[0]].gone { break; } w.player.lives = 9; w.step(&Input { aim: Some(0.), pitch: -0.4, attack: k % 60 == 0, ..Default::default() }); }
    assert!(!w.floor.things[v[0]].gone && strain(&w) > 0.5, "cut: {}", strain(&w));
    let by = 1.05 - strain(&w);
    (w.player.x, w.player.y) = (3.5, 11.5);
    shout(&mut w, by * 0.5);
    assert!(!w.floor.things[v[0]].gone, "half of that is not enough");
    shout(&mut w, by);
    assert!(w.floor.things[v[0]].gone && v[1..].iter().all(|i| !w.floor.things[*i].gone), "that one and no other");
}

/// A great hall loses one holder after another. It is a roof like any other, only more of it, and comes to rest like
/// one. What a step takes is printed, not judged: other jobs run beside this.
#[test]
fn a_great_hall_comes_down() {
    // The room with the most of them there is on a few hundred floors. Not the last floor: with nobody on it, that one is won.
    let holds = |f: &Floor, r: usize| -> Vec<usize> { f.things.iter().enumerate().filter(|(_, t)| !t.gone && holds_roof(t.kind) && f.room_at[f.idx(t.x, t.y)] == r as i16).map(|t| t.0).collect() };
    let (n, seed, depth, room) = (0..60u32).flat_map(|s| (1..gem_core::tuning::FLOORS).map(move |d| (s, d))).flat_map(|(s, d)| { let f = Floor::generate(s, d, Options::default()); (0..f.rooms.len()).map(|r| (holds(&f, r).len(), s, d, r)).collect::<Vec<_>>() }).max_by_key(|k| (k.0, std::cmp::Reverse((k.1, k.2)))).unwrap();
    let f = Floor::generate(seed, depth, Options::default());
    let (bays, site) = (f.room_at.iter().enumerate().filter(|(i, r)| **r == room as i16 && f.tiles[*i].open()).count(), f.site(room));
    println!("{n} in room {room} of floor {depth}, seed {seed}: {bays} tiles, {:?} {:?}", site.shape, site.purpose);
    let holders = holds(&f, room);
    let mut w = World::lab_on(f);
    w.mobs.clear();
    let (mut worst, mut most) = (0f64, 0);
    let mut all = vec![];
    for i in &holders {
        w.lab_give(*i);
        for _ in 0..240 {
            w.player.lives = 9;
            let from = std::time::Instant::now();
            w.step(&Input::default());
            let ms = from.elapsed().as_secs_f64() * 1000.;
            (worst, most) = (worst.max(ms), most.max(w.lost.iter().filter(|l| l.shard.is_some()).count()));
            all.push(ms);
        }
    }
    all.sort_by(f64::total_cmp);
    println!("{} holders, {} bays down, {} held; a step: median {:.2}, 99th {:.2}, worst {worst:.2} ms; {most} pieces at most", holders.len(), w.building.fallen.len(), w.building.held.len(), all[all.len() / 2], all[all.len() * 99 / 100]);
    assert!(holders.len() >= 4 && w.building.fallen.len() > holders.len());
    wait(&mut w, 8.);
    assert!(w.building.falls.is_empty(), "it comes to rest");
    w.audit().unwrap();
}

/// Wherever somebody lights a bomb by a pillar on a real floor: either nothing is said of the roof, or some of it comes down.
#[test]
fn a_bomb_by_a_pillar_never_cries_wolf() {
    let (mut said, mut quiet, mut wolf) = (0, 0, vec![]);
    let fuse_steps = ((gem_core::tuning::BOMB_FUSE - 0.3) / gem_core::tuning::DT).ceil() as usize;
    // In the first, a player saw one that cried and nothing came: in the shop, from between the pillar and the wall.
    for (seed, step) in [(829_854u32, 1), (7, 5)] {
        let f = Floor::generate(seed, 1, Options::default());
        let all: Vec<(f32, f32)> = f.things.iter().filter(|t| !t.gone && holds_roof(t.kind)).map(|t| (t.x, t.y)).step_by(step).collect();
        for (x, y) in all { for (dx, dy) in [(0.8, 0.), (-0.8, 0.), (0., 0.8), (0., -0.8), (1.5, 0.), (-1.5, 0.), (0., 1.5), (0., -1.5)] {
            if !f.tile(x + dx, y + dy).open() { continue; }
            let mut w = World::lab_on(f.clone());
            w.mobs.clear();
            let at = (x + dx, y + dy);
            w.lab_stand(at.0, at.1);
            w.player.items = vec![Item::Bomb];
            w.player.gaps = 0;
            w.step(&Input { slot: 1, ..Default::default() });
            // The hands are at it for a moment, and only then does the fuse burn.
            for _ in 0..gem_core::tuning::item_use::LIGHT.0 { w.step(&Input::default()); }
            let there = |e: &Event| (e.x - at.0).hypot(e.y - at.1) < 0.01;
            assert!(w.events.iter().any(|e| e.kind == Ev::BombLit && there(e)),
                "seed {seed}: the player did not light a bomb at {at:?}");
            w.lab_stand(f.start.0, f.start.1);
            let (mut warned, mut exploded) = (false, false);
            for _ in 0..480 + fuse_steps {
                w.player.lives = 9;
                w.events.clear();
                w.step(&Input::default());
                exploded |= w.events.iter().any(|e| e.kind == Ev::Boom && there(e));
                warned |= w.building.falls.iter().any(|f| matches!(f.load, Load::Bay(_)));
            }
            assert!(exploded, "seed {seed}: no detonation at {at:?}");
            match (warned, w.building.fallen.len()) { (true, 0) => wolf.push((seed, x, y, dx, dy)), (true, _) => said += 1, (false, n) => { quiet += 1; assert_eq!(n, 0); } }
        } }
    }
    println!("{said} warned and fell, {quiet} said nothing, for nothing: {} {:?}", wolf.len(), wolf.iter().take(8).collect::<Vec<_>>());
    assert!(said > 0 && wolf.is_empty());
}

/// Whatever has been built is at rest: a roof that is asked says the same a minute later, and a wall that is laid out in blocks bears
/// not a hair more than it was laid to.
#[test]
fn what_nobody_touches_does_not_move_at_all() {
    let (mut roofs, mut walls, mut most) = (0, 0, 0f32);
    for s in gem_asked::seeds(40) { for d in 1..=3 {
        let mut w = World::lab_on(Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Options::default()));
        w.mobs.clear();
        let holders: Vec<usize> = w.floor.things.iter().filter(|t| holds_roof(t.kind)).map(|t| t.id).collect();
        for i in holders { w.lab_frame(i); }
        // Every seventh wall that may be opened, with nothing taken out of it.
        let may: Vec<usize> = (0..w.floor.tiles.len()).filter(|i| w.floor.walls.may.get(*i).is_some_and(|m| m.is_some())).step_by(7).collect();
        for i in &may { w.lab_blocks_out(*i as i32 % w.floor.w, *i as i32 / w.floor.w, 0., 0.); }
        let shares = |w: &World| w.building.frames.iter().flat_map(|f| f.bays.iter().map(|b| b.share())).collect::<Vec<_>>();
        // A sound that shakes nothing wakes all of them.
        for i in 0..w.floor.tiles.len() { if w.floor.tiles[i].open() { w.shaken(i, 0.); } }
        let had = shares(&w);
        wait(&mut w, 2.);
        most = had.iter().zip(shares(&w)).fold(most, |m, (a, b)| m.max((a - b).abs()));
        assert!(w.building.falls.is_empty() && w.building.fallen.is_empty() && w.building.held.is_empty(), "seed {s} floor {d}");
        assert!(w.floor.walls.quiet() && w.floor.walls.of.iter().all(|b| b.leans() == 0), "seed {s} floor {d}: a wall leans");
        (roofs, walls) = (roofs + w.building.frames.len(), walls + may.len());
    } }
    println!("{roofs} roofs, {walls} walls; the bay that changed most, by {most} of what it bears");
    assert!(most < 0.01, "{roofs} {walls} {most}");
    if gem_asked::all("how many there are of all the seeds") { assert!(roofs > 150 && walls > 1000, "{roofs} {walls}"); }
}

/// What lies on a roof is borne by what the roof stands on, the nearest most of all, and there can be too much of it.
#[test]
fn what_lies_on_a_roof_goes_down_by_what_holds_it() {
    let (mut w, v) = hall();
    w.lab_frame(v[0]);
    let bears = |w: &World| v.map(|i| w.roof_on(i));
    use gem_core::frame::Lies;
    // Of two kinds, half each: neither takes the other's place.
    let laid = |w: &mut World, tiles: f32| for y in 4..7 { for x in 5..8 { let i = (y * w.floor.w + x) as usize; let half = gem_core::sum::units(tiles * 6912.); w.roof_laden(i, Lies::Snow, half); w.roof_laden(i, Lies::Ground, half); } };
    let was = bears(&w);
    laid(&mut w, 0.25);
    wait(&mut w, 3.);
    let with = bears(&w);
    println!("{was:?}, then {with:?}");
    assert!(w.building.fallen.is_empty() && (0..4).all(|k| with[k] > was[k]) && (1..4).all(|k| with[k] - was[k] < (with[0] - was[0]) / 2.), "{was:?} {with:?}");
    // And off it again.
    laid(&mut w, 0.);
    wait(&mut w, 3.);
    assert!(bears(&w).iter().zip(was).all(|(a, b)| (a - b).abs() < 0.01), "{:?}", bears(&w));
    laid(&mut w, 4.);
    wait(&mut w, 8.);
    assert!(!w.building.fallen.is_empty(), "four tiles of rock are too much for it");
}

/// A joist goes, and the slabs that lay on it: they and no others, and not before they have said so.
#[test]
fn slabs_that_lie_on_nothing_come_down_and_say_so_first() {
    let (mut w, _) = hall();
    let lost: Vec<usize> = (8..11).map(|x| (7 * w.floor.w + x) as usize).collect();
    for i in &lost { w.bay_unheld(*i); }
    let (mut said, mut fell) = (None, None);
    for k in 0..480 {
        w.player.lives = 9;
        w.events.clear();
        w.step(&Input::default());
        if w.events.iter().any(|e| e.kind == Ev::Creak) { said.get_or_insert(k); }
        if !w.building.fallen.is_empty() { fell.get_or_insert(k); }
    }
    let mut down = w.building.fallen.clone();
    down.sort_unstable();
    println!("said at {said:?}, down at {fell:?}: {down:?}");
    assert_eq!(down, lost);
    assert!(fell.unwrap() >= said.unwrap() + 60, "a second to get out from under it: {said:?} {fell:?}");
    assert!(w.building.frames.iter().all(|f| f.still) && w.building.falls.is_empty());
    w.audit().unwrap();
}

/// A push at a roof, from below or from above, is felt by that one bay as a blow is, and passes. A sound roof stands it, however hard.
#[test]
fn a_push_at_a_roof_is_felt_there_and_passes() {
    use gem_core::sum::units;
    let (mut w, v) = hall();
    w.lab_frame(v[0]);
    let tile = 7 * w.floor.w as usize + 9;
    let share = |w: &World, t: usize| w.roof_shares(9.5, 7.5).into_iter().find(|b| b.0 == t).unwrap().1;
    let was = (share(&w, tile), share(&w, tile + 1));
    let own = gem_core::tuning::frame::BAY_WEIGHS;
    w.roof_pushed(tile, units(own));
    let down = share(&w, tile) - was.0;
    assert!(down > 0. && share(&w, tile + 1) == was.1, "{down}, and beside it {} was {}", share(&w, tile + 1), was.1);
    wait(&mut w, 5.);
    assert!((share(&w, tile) - was.0).abs() < 0.01, "it has passed: {} was {}", share(&w, tile), was.0);
    w.roof_pushed(tile, -units(own));
    assert!((share(&w, tile) - was.0 - down).abs() < 0.01, "up or down is one: {} and {down}", share(&w, tile) - was.0);
    w.roof_pushed(tile, units(own * 100.));
    wait(&mut w, 8.);
    assert!(w.building.fallen.is_empty() && w.building.falls.is_empty(), "{:?}", w.building.fallen);
    // One that has more on it than it bears for long is not saved by pushing, and nobody pushes at a hole.
    w.roof_laden(tile, gem_core::frame::Lies::Other, units(own * 40.));
    wait(&mut w, 8.);
    assert!(w.building.fallen.contains(&tile));
    w.roof_pushed(tile, units(own));
}
