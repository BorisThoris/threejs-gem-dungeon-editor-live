//! The ground over a room: what of it stays up, what comes down, and that none of it is lost.

use gem_core::beds::{Bed, Beds, Ground::{self, *}, TILE};
use gem_core::map::{Floor, OPAQUE, Options, RoomKind, SOLID, ThingKind, holds_roof};
use gem_core::*;

const ALL: (i32, i32, i32, i32) = (3, 3, 13, 11);
const SMALL: (i32, i32, i32, i32) = (8, 5, 11, 8);

#[test]
fn picks_and_bombs_can_excavate_a_generated_cave_roof() {
    use gem_core::tuning::{EYE_H, FLOORS};
    use gem_matter::breaks::Breaks;
    let (mut w, x, y, tile, pitch) = (0..12).find_map(|seed| {
        let w = World::lab_on(Floor::generate(seed, FLOORS, Options::default()));
        let f = &w.floor;
        (0..f.tiles.len()).find_map(|i| {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            if x < 2 { return None; }
            let (tx, ty) = (x as f32 + 0.5, y as f32 + 0.5);
            let open = |x| {
                let i = (y * f.w + x) as usize;
                f.wild(x, y) && f.tiles[i].open() && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 && f.deck_over(i).is_none()
                    && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)
            };
            if !open(x) || !open(x - 1) || f.ceil_at(tx - 1., ty) < f.ceil[i] - 0.1 { return None; }
            let rise = f.ceil[i] - f.ground_at(tx - 1., ty) - EYE_H + 0.1;
            let of = f.rock_at(tx, ty, f.ceil[i] + 0.05);
            ((0.3..1.5).contains(&rise) && matches!(of.breaks(), Breaks::Blocks | Breaks::Shatters))
                .then_some((tx, ty, i, rise.atan()))
        }).map(|(x, y, i, pitch)| (w, x, y, i, pitch))
    }).expect("a reachable roof in a generated cave");
    w.mobs.clear();
    w.lab_stand(x - 1., y);
    w.lab_pick();
    let mut bombed = w.clone();
    let before = w.floor.ceil[tile];
    let p = [x, y, before + 0.005];
    assert!(w.floor.stands_at(p).is_some());
    let aim = Input { aim: Some(0.), pitch, ..Default::default() };
    w.step(&Input { attack: true, ..aim });
    for _ in 0..53 { w.step(&aim); }
    let after = w.floor.ceil[tile];
    assert!(after > before, "the pick should remove some of the cave roof: {} ({before} to {after})", w.notice);
    bombed.player.safe_until = f32::MAX;
    bombed.lab_bomb(x, y);
    for _ in 0..53 { bombed.step(&Input::default()); }
    assert!(bombed.floor.ceil[tile] > before, "the blast should cut the cave roof as well");
    for mut w in [w, bombed] {
        assert!(w.floor.stands_at(p).is_none(), "the cut is open");
        assert!(Ground::ALL.iter().any(|&of| w.floor.beds.books(of).0 > 0), "the material entered the beds' books");
        for of in Ground::ALL { let (cut, kept) = w.floor.beds.books(of); assert_eq!(cut, kept, "{of:?}"); }
        let mut back = World::resume(&w.save_exact()).expect("the excavated cave saves");
        assert_eq!(back.floor.ceil[tile], w.floor.ceil[tile]);
        assert!(back.floor.stands_at(p).is_none());
        for of in Ground::ALL { assert_eq!(back.floor.beds.books(of), w.floor.beds.books(of)); }
        for _ in 0..120 { w.step(&Input::default()); back.step(&Input::default()); }
        let received = |w: &World| Ground::ALL.map(|of| w.floor.beds.given(of));
        assert!(received(&w).iter().any(|&much| much > 0), "the excavated rock came down into the heaps");
        assert_eq!(received(&back), received(&w), "reloading preserves how the debris settles");
    }
}

/// A room under so much ground, and its roof gone from there to there.
fn under(beds: &[(Ground, f32)], hole: (i32, i32, i32, i32), props: &[(f32, f32)]) -> World { wet(beds, None, hole, props) }
fn wet(beds: &[(Ground, f32)], water: Option<(f32, f32)>, hole: (i32, i32, i32, i32), props: &[(f32, f32)]) -> World {
    let z = |t: f32| (t * TILE as f32) as i32;
    let mut w = World::lab_beds(5, &beds.iter().map(|b| (b.0, z(b.1))).collect::<Vec<_>>(), water.map(|w| (z(w.0), z(w.1))));
    for (x, y) in props { w.lab_rest(ThingKind::Post, *x, *y); }
    w.lab_unroof(hole.0, hole.1, hole.2, hole.3);
    w
}
/// What the pools of the room have in them of what fell is as much as fell, to the last grain. Nothing else is heaped there but
/// gravel of the laid roof, and of that no more than its slabs have lost.
fn adds_up(w: &World) {
    for (k, (lies, fell)) in heaped(w).into_iter().enumerate() {
        let s = HEAPS[k];
        assert_eq!(w.pools.over(s), 0., "{s:?}");
        if s != gem_matter::Stuff::Gravel { assert_eq!(lies, fell, "{s:?}"); continue; }
        let (more, lost) = (lies - fell, roof_lost(w));
        assert!((-0.01..=lost + 0.01).contains(&more), "{s:?}: {lies} lies, {fell} fell, and the roof lost {lost}");
    }
}
/// How much the slabs that came down have lost of all they can be made of, as it would lie in the pools.
fn roof_lost(w: &World) -> f32 {
    use gem_core::tuning::{heaps::HIGH, wet::CELLS};
    use gem_matter::{Figure, GRAIN, plan};
    let had = w.building.fallen.len() * plan(Figure::RoofTile).slots.len();
    let holds: usize = w.lost.iter().filter(|l| l.figure == Figure::RoofTile).map(|l| l.body.left as usize).sum();
    had.saturating_sub(holds) as f32 * GRAIN * GRAIN * GRAIN * (CELLS * CELLS) as f32 / HIGH
}
const HEAPS: [gem_matter::Stuff; 4] = { use gem_matter::Stuff::*; [Gravel, Clay, Earth, Sand] };
/// Of each of them how much lies in the pools, and how much fell.
fn heaped(w: &World) -> [(f32, f32); 4] {
    HEAPS.map(|s| (w.pools.all_of(s), Ground::ALL.iter().filter(|g| g.row().heaps == s).map(|g| w.floor.beds.given(*g)).sum::<i64>() as f32 / TILE as f32))
}
/// A real room can open onto standing water. Falling material must remain on the floor or
/// enter that water, and both the loss counter and the pools' accounting error must stay zero.
fn adds_to(w: &World, lay: [(f32, f32); 4]) {
    use gem_core::flow::Why;
    for (k, ((lies, fell), was)) in heaped(w).into_iter().zip(lay).enumerate() {
        let s = HEAPS[k];
        let sunk = w.pools.gone(s, Why::Sunk);
        assert!(lies + sunk - was.0 > fell - was.1 - 0.01, "{s:?}: {lies} lies, {} lay, {sunk} sank, {fell} fell", was.0);
        assert_eq!((w.pools.over(s), w.pools.gone(s, Why::Lost)), (0., 0.), "{s:?}");
    }
}
/// So many seconds of it with the books looked at all the way, and how many steps until nothing moved.
fn wait(w: &mut World, secs: u32) -> u32 { waits(w, secs, adds_up) }
fn waits(w: &mut World, secs: u32, adds_up: impl Fn(&World)) -> u32 {
    let has = |b: &Beds| Ground::ALL.map(|g| (b.books(g).0 + b.stays(g), b.books(g)));
    let had = has(&w.floor.beds);
    for k in 0..secs * 60 {
        w.player.lives = 9;
        w.step(&Input::default());
        if k % 30 == 0 { for ((g, was), is) in Ground::ALL.iter().zip(&had).zip(has(&w.floor.beds)) { assert!(is.0 == was.0 && is.1.0 == is.1.1, "{g:?} after {k} steps: {} there were, {} are; {} came out, {} lies", was.0, is.0, is.1.0, is.1.1); } adds_up(w); }
        if w.floor.beds.still { return k; }
    }
    secs * 60
}
/// Tiles of it that have come down, as they lay before.
fn down(w: &World, g: Ground) -> f32 { w.floor.beds.books(g).0 as f32 / (g.row().swells * TILE) as f32 }

#[test]
fn rock_stays_up_and_clay_comes_down_until_it_is_a_dome() {
    let mut w = under(&[(Granite, 6.)], ALL, &[]);
    wait(&mut w, 20);
    assert!(w.floor.beds.still && down(&w, Granite) == 0., "{}", down(&w, Granite));
    let mut w = under(&[(Clay, 4.), (Granite, 4.)], SMALL, &[]);
    wait(&mut w, 20);
    assert!(w.floor.beds.still && down(&w, Clay) == 0., "three by three is narrow enough for clay: {}", down(&w, Clay));
    let mut w = under(&[(Clay, 4.), (Granite, 4.)], ALL, &[]);
    let t = wait(&mut w, 60);
    println!("clay: {:.0} tiles down in {:.1} s", down(&w, Clay), t as f32 / 60.);
    assert!(w.floor.beds.still && down(&w, Clay) > 40. && down(&w, Clay) < 120. && down(&w, Granite) == 0., "{}", down(&w, Clay));
    assert!(w.pools.all_of(gem_matter::Stuff::Clay) > 40. * 1.1, "it lies in the room, looser than it lay in the ground");
    // It steps in as it goes up: over the rim it hangs lower than over the middle.
    let low = |x, y| w.floor.beds.over(x, y)[0].lo;
    assert!(low(3, 3) < low(8, 7), "{} at the corner, {} in the middle", low(3, 3), low(8, 7));
}

#[test]
fn it_is_heard_before_it_comes() {
    let mut w = under(&[(Clay, 4.), (Granite, 4.)], ALL, &[]);
    let (mut warned, mut fell) = (None, None);
    for k in 0..1200 {
        w.player.lives = 9;
        w.step(&Input::default());
        if warned.is_none() && w.events.iter().any(|e| e.kind == Ev::Creak) { warned = Some(k); }
        if fell.is_none() && !w.floor.beds.lumps.is_empty() { fell = Some(k); }
        w.events.clear();
    }
    let (warned, fell) = (warned.unwrap(), fell.unwrap());
    assert!(fell >= warned + 90, "{warned} {fell}");
}

#[test]
fn props_keep_clay_up() {
    let mut fell = vec![];
    for props in [&[][..], &[(6.5, 7.5), (10.5, 7.5)], &[(5.5, 5.5), (8.5, 5.5), (11.5, 5.5), (5.5, 8.5), (8.5, 8.5), (11.5, 8.5)]] {
        let mut w = under(&[(Clay, 4.), (Granite, 4.)], ALL, props);
        let t = wait(&mut w, 60);
        println!("{} props: {:.0} tiles down in {:.1} s, {:?}", props.len(), down(&w, Clay), t as f32 / 60., w.floor.beds.props);
        assert_eq!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Post && !t.gone).count(), props.len(), "none of them gave way");
        fell.push(down(&w, Clay));
    }
    assert!(fell[1] < fell[0] * 0.7 && fell[2] < fell[1] * 0.6, "{fell:?}");
}

#[test]
fn sand_runs_out_no_faster_than_a_hole_lets_it_and_fills_the_room() {
    let mut w = under(&[(Sand, 4.), (Granite, 4.)], ALL, &[]);
    let mut had = 0.;
    for s in 0..10 { wait(&mut w, 1); let is = down(&w, Sand); assert!(is - had < 12.5, "{} in second {s}", is - had); had = is; }
    assert!(had > 60., "{had} in ten seconds");
    let t = wait(&mut w, 120);
    println!("sand: {:.0} tiles down, still after {:.1} s more", down(&w, Sand), t as f32 / 60.);
    assert!(w.floor.beds.still && down(&w, Granite) == 0.);
    // A small hole chokes on its own heap.
    let mut w = under(&[(Sand, 4.), (Granite, 4.)], SMALL, &[]);
    let t = wait(&mut w, 120);
    println!("small hole: {:.0} tiles down in {:.1} s", down(&w, Sand), t as f32 / 60.);
    assert!(w.floor.beds.still && down(&w, Sand) > 20.);
}

#[test]
fn a_roof_of_rock_bears_a_lake_if_it_is_thick_enough() {
    let mut thin = wet(&[(Granite, 1.), (Drowned, 3.), (Granite, 4.)], Some((1., 6.)), ALL, &[]);
    wait(&mut thin, 20);
    assert!(down(&thin, Granite) > 1. && down(&thin, Drowned) > 1., "{} {}", down(&thin, Granite), down(&thin, Drowned));
    let mut thick = wet(&[(Granite, 2.), (Drowned, 3.), (Granite, 4.)], Some((2., 7.)), ALL, &[]);
    wait(&mut thick, 20);
    assert!(thick.floor.beds.still && down(&thick, Granite) == 0., "{}", down(&thick, Granite));
}

#[test]
fn what_nobody_touches_costs_nothing_and_twice_the_same_is_the_same() {
    let mut w = World::lab_beds(5, &[(Clay, 128), (Sand, 128)], None);
    let was = format!("{:?}", w.floor.beds);
    for _ in 0..600 { w.step(&Input::default()); }
    assert_eq!(was, format!("{:?}", w.floor.beds));
    let run = || { let mut w = under(&[(Slate, 1.), (Sand, 1.5), (Earth, 1.5)], ALL, &[(8.5, 7.5)]); wait(&mut w, 15); w };
    assert_eq!(run().save_differs(&run()), None);
}

#[test]
fn no_room_there_is_comes_down_under_hard_rock_unless_a_lake_lies_on_it() {
    let rooms = gem_asked::map(0..600, |k| {
        let (seed, depth) = (1 + k / 3, 1 + k % 3);
        let mut all = (0, vec![], 0, 0);
        let f = Floor::generate(seed, depth, Options::default());
        for r in &f.rooms {
            let of = |i: usize| (i as i32 % f.w, i as i32 / f.w);
            let stands = |i: usize| f.things.iter().any(|t| !t.gone && holds_roof(t.kind) && f.idx(t.x, t.y) == i);
            let open: Vec<_> = (0..f.tiles.len()).filter(|&i| f.room_at[i] == r.id as i16 && f.tiles[i].open() && f.door_at[i] < 0 && !stands(i)).map(of).collect();
            if open.is_empty() { continue; }
            let (x0, x1) = (open.iter().map(|p| p.0).min().unwrap(), open.iter().map(|p| p.0).max().unwrap() + 1);
            let (y0, y1) = (open.iter().map(|p| p.1).min().unwrap(), open.iter().map(|p| p.1).max().unwrap() + 1);
            let mut g = f.clone(); g.beds = Default::default();
            g.ground_over((x0, y0, x1, y1), &[(Granite, 6 * TILE)], None);
            let worst = g.beds.would(&open);
            let mut lake = f.clone(); lake.beds = Default::default();
            lake.ground_over((x0, y0, x1, y1), &[(Granite, 6 * TILE)], Some((6 * TILE, 11 * TILE)));
            let wet = lake.beds.would(&open);
            all.3 += (wet > 100) as u32;
            all.0 += 1;
            all.2 = all.2.max(open.len());
            if worst > 100 { all.1.push((seed, depth, r.id, open.len(), worst)); }
        }
        all
    });
    let (mut n, mut bad, mut most, mut wet) = (0, vec![], 0, 0);
    for (count, failures, size, flooded) in rooms {
        n += count;
        bad.extend(failures);
        most = most.max(size);
        wet += flooded;
    }
    println!("{n} rooms, up to {most} tiles, {wet} come down under a lake");
    assert!(n > 8000 && bad.is_empty(), "{} of {n} come down: {:?}", bad.len(), &bad[..bad.len().min(5)]);
    assert!(wet > 400, "under water rock is no vault: {wet}");
}

#[test]
fn a_prop_that_is_cut_lets_down_what_it_held() {
    let props = [(5.5, 5.5), (8.5, 5.5), (11.5, 5.5), (5.5, 8.5), (8.5, 8.5), (11.5, 8.5)];
    let mut w = under(&[(Clay, 4.), (Granite, 4.)], ALL, &props);
    wait(&mut w, 60);
    let had = down(&w, Clay);
    wait(&mut w, 10);
    assert!(w.floor.beds.still && down(&w, Clay) == had, "it lies still until somebody does something");
    let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Post && (t.x, t.y) == (8.5, 5.5)).unwrap();
    w.lab_give(i);
    // The bit of roof that lay on it goes first, for it hangs by nothing else.
    for _ in 0..300 { w.player.lives = 9; w.step(&Input::default()); }
    wait(&mut w, 60);
    println!("{had:.0} tiles were down, and {:.0} are without the one", down(&w, Clay));
    assert!(down(&w, Clay) > had + 4., "{had} {}", down(&w, Clay));
}

#[test]
fn one_tile_of_earth_opens_to_the_sky_and_two_close_over_the_room() {
    let sky = |thick: f32| {
        let mut w = under(&[(Earth, thick)], ALL, &[]);
        wait(&mut w, 60);
        assert!(w.floor.beds.still);
        (3..13).flat_map(|x| (3..11).map(move |y| (x, y))).filter(|p| w.floor.beds.over(p.0, p.1).is_empty()).count()
    };
    let (thin, thick) = (sky(1.), sky(2.));
    assert!(thin > 10 && thick == 0, "{thin} tiles of sky under one, {thick} under two");
}

#[test]
fn a_prop_with_too_much_on_it_gives_way() {
    // Slate and clay with a lake on them, all of it on one post; and the same post under the clay alone.
    let stands = |w: &World| w.floor.things.iter().any(|t| t.kind == ThingKind::Post && !t.gone);
    let mut most = vec![];
    for (beds, water) in [(&[(Clay, 1.), (Drowned, 5.), (Granite, 4.)][..], Some((1., 10.))), (&[(Clay, 4.), (Granite, 4.)][..], None)] {
        let mut w = wet(beds, water, (6, 5, 11, 10), &[(8.5, 7.5)]);
        let (mut share, mut k) = (0, 0);
        while k < 1200 && stands(&w) { w.player.lives = 9; w.step(&Input::default()); share = share.max(w.floor.things.iter().filter(|t| t.kind == ThingKind::Post && !t.gone).map(|t| (w.roof_on(t.id) * 100.) as i64).max().unwrap_or(0)); k += 1; }
        println!("it bears {share} hundredths of what it was made for, stands {} after {k} steps", stands(&w));
        most.push((share, stands(&w)));
    }
    assert!(most[0].0 > 400 && !most[0].1, "under the lake: {most:?}");
    assert!(most[1].0 <= 400 && most[1].1, "under the clay: {most:?}");
}

/// A roof comes down, and then the ground over it: its stones lie where they fell, under that, and are not carried up on it.
#[test]
fn what_falls_later_buries_the_stones_that_fell_before() {
    // A fractured roof keeps the pose of its original slab. Only the held slots tell where the surviving material lies.
    let drawn = |l: &gem_core::lost::Lost| {
        let p = gem_matter::plan(l.figure);
        p.slots.iter().zip(&l.body.skin).filter(|(_, s)| s.held)
            .map(|(slot, _)| l.parts[slot.part as usize].put(slot.at).2)
            .min_by(f32::total_cmp).expect("a retained stone has material")
    };
    for of in [Ground::Sand, Ground::Clay] {
        let mut w = World::lab_beds(5, &[(of, 256), (Ground::Granite, 256)], None);
        w.lab_unroof(3, 3, 13, 11);
        let mut before = vec![];
        for k in 0..60 * 25 {
            w.player.lives = 9;
            w.step(&Input::default());
            if k == 90 { before = w.lost.iter().map(|l| (l.id, w.floor.ground_at(l.at.0, l.at.1) + drawn(l))).collect(); }
        }
        let now: Vec<_> = w.lost.iter().filter_map(|l| { let b = before.iter().find(|b| b.0 == l.id)?; let g = w.floor.ground_at(l.at.0, l.at.1); Some((b.1, g + drawn(l), g)) }).collect();
        let (deep, up) = (now.iter().filter(|n| n.2 > n.1 + 0.2).count(), now.iter().filter(|n| n.1 > n.0 + 0.3).count());
        println!("{of:?}: {} stones, {deep} under it, {up} carried up; {now:.1?}", now.len());
        assert!(now.len() > 10 && up * 10 <= now.len());
        let floor = w.floor.ground[w.floor.idx(9.5, 7.5)];
        assert!(now.iter().all(|n| n.1 > floor - 0.1), "{of:?}: no stone should go through the floor at {floor}, lowest grain {:?}",
            now.iter().map(|n| n.1).min_by(f32::total_cmp));
        if of == Ground::Sand { assert!(deep * 3 > now.len() * 2); }
    }
}

/// Two rooms side by side have one ground: whoever is opened second finds what the first left of it, and what is between them is told once.
#[test]
fn the_ground_between_two_rooms_is_one() {
    let f = Floor::generate(7, 1, Options::default());
    let of = |r: usize| (0..f.tiles.len()).filter(|i| f.room_at[*i] == r as i16).collect::<Vec<_>>();
    let mut g = f.clone();
    let asked = std::cell::RefCell::new(vec![]);
    // It leans, as real ground does.
    let over = |i: usize| { asked.borrow_mut().push(i); let z = 256 + (i as i32 % f.w) * 2; gem_core::beds::Over { beds: vec![Bed { of: Clay, lo: z, hi: z + 128 }, Bed { of: Granite, lo: z + 128, hi: z + 640 }], top: z + 640, water: None, sky: true } };
    for r in [0, 1, 0] { g.ground_known(&of(r), over); }
    let n = of(0).len() + of(1).len();
    assert_eq!(asked.borrow().len(), n, "nobody is asked twice");
    for i in of(0).into_iter().chain(of(1)) { let (x, y) = (i as i32 % f.w, i as i32 / f.w); let c = g.beds.over(x, y); assert!(c.len() == 2 && c[0].lo == 256 + x * 2 && g.beds.top(x, y) == Some(c[1].hi), "{x} {y}: {c:?}"); }
    let out = (0..f.tiles.len()).find(|i| f.room_at[*i] > 1).unwrap() as i32;
    assert!(g.beds.over(out % f.w, out / f.w).is_empty() && g.beds.top(out % f.w, out / f.w).is_none());
}
/// Every bed of the country has a row here, and they are in the same order.
#[test]
fn every_bed_of_the_country_bears_or_runs() {
    for b in gem_core::layers::Bed::ALL { assert_eq!(format!("{b:?}"), format!("{:?}", Ground::of(b, 0))); assert_eq!(b.stuff(), Ground::of(b, 0).row().stuff); }
    assert_eq!((Ground::of(gem_core::layers::Bed::Sand, 255), Ground::of(gem_core::layers::Bed::Gravel, 255), Ground::of(gem_core::layers::Bed::Clay, 255)), (Drowned, Drowned, Clay));
}

/// Over a real room lies what the country has there: it is the same whoever asks, the next room knows the same of what is between them, and where
/// that is sand it comes in, comes to an end, and none of it is lost; clay holds over so small a hole.
#[test]
fn over_a_real_room_lies_what_the_country_has_there() {
    for of in [Sand, Clay] {
        let mut w = World::lab_beneath(if of == Sand { 133 } else { 1 }, of);
        let (x, y) = (w.player.x as i32, w.player.y as i32 - 3);
        for yy in y - 1..=y + 1 { for xx in x - 1..=x + 1 {
            let b = w.floor.beds.over(xx, yy).first().expect("a bed above each slab");
            assert!(b.of == of && b.hi - b.lo >= TILE, "expected {of:?} at {xx},{yy}, found {b:?}");
        } }
        let began = std::time::Instant::now();
        w.lab_unroof(x - 1, y - 1, x + 2, y + 2);
        let took = began.elapsed();
        let col = w.floor.beds.over(x, y).to_vec();
        println!("seed {} floor {}: {col:?} up to {:?}, sky {}, asked in {took:?}", w.seed, w.depth, w.floor.beds.top(x, y), w.floor.beds.sky(x, y));
        assert!(col.windows(2).all(|b| b[0].hi == b[1].lo && b[0].of != b[1].of) && Some(col.last().unwrap().hi) == w.floor.beds.top(x, y));
        let lay = heaped(&w);
        let (still, stays) = (waits(&mut w, 60, |w| adds_to(w, lay)), w.floor.beds.stays(of));
        println!("{of:?}: {:.1} tiles down, {:.1} still up there, still after {still} steps", down(&w, of), stays as f32 / (of.row().swells * TILE) as f32);
        // Three tiles across are too many for sand, and few enough for clay.
        assert!(w.floor.beds.still && (down(&w, of) > 1.) == of.loose() && (down(&w, of) == 0.) == !of.loose(), "{of:?}: {}", down(&w, of));
        assert!(w.audit().is_ok(), "{:?}", w.audit());
    }
}

#[test]
fn a_pick_can_reopen_a_route_in_a_generated_cave_in() {
    use gem_core::heights::Go;
    use gem_core::tuning::EYE_H;

    let mut w = World::lab_beneath(133, Sand);
    let (x, y) = (w.player.x as i32, w.player.y as i32 - 3);
    let a = (x as f32 - 0.5, y as f32 - 1.5);
    let b = (a.0, a.1 + 1.);
    let (from, to) = (w.floor.idx(a.0, a.1), w.floor.idx(b.0, b.1));
    assert_eq!(w.floor.feet(from, to), Go::Walk);
    let ground = w.floor.ground[to];
    w.lab_unroof(x - 1, y - 1, x + 2, y + 2);
    assert!(w.floor.tall, "the former flat floor now has physical heights");
    let lay = heaped(&w);
    waits(&mut w, 60, |w| adds_to(w, lay));
    assert_eq!(w.floor.feet(from, to), Go::Shut, "the collapse blocked a walkable edge");
    assert!(w.heaped(b.0, b.1) > 0.3);

    w.floor.tall = false;
    let mut w = World::resume(&w.save_exact()).expect("an older save can hold a collapse on a formerly flat floor");
    assert!(w.floor.tall);
    assert_eq!(w.floor.feet(from, to), Go::Shut);
    w.lab_stand(a.0, a.1);
    w.lab_pick();
    w.player.safe_until = f32::MAX;
    let aim = Some(std::f32::consts::FRAC_PI_2);
    for _ in 0..32 {
        if w.floor.feet(from, to) == Go::Walk { break; }
        let pitch = (w.floor.ground_at(b.0, b.1) - w.player.z - EYE_H + 0.1).atan();
        w.player.ready_at = 0.;
        w.step(&Input { aim, pitch, attack: true, ..Default::default() });
        for _ in 0..42 { w.step(&Input { aim, pitch, ..Default::default() }); }
    }
    assert_eq!(w.floor.feet(from, to), Go::Walk, "the pick did not reopen the edge: {}", w.notice);
    assert_eq!(w.floor.ground[to], ground, "clearing a heap keeps the floor below it");
    assert!(w.floor.things.iter().all(|t| t.gone || !gem_core::ground::dug(t) || w.floor.idx(t.x, t.y) != to));
    adds_to(&w, lay);
    let mut back = World::resume(&w.save_exact()).expect("the reopened route can be saved");
    assert_eq!(back.floor.feet(from, to), Go::Walk);
    for _ in 0..90 {
        if back.floor.idx(back.player.x, back.player.y) == to { break; }
        back.step(&Input { aim, my: 0.4, ..Default::default() });
    }
    assert_eq!(back.floor.idx(back.player.x, back.player.y), to, "the player can cross the reopened edge");
    back.audit().unwrap();
}
/// Intact floors have open routes. Once a roof comes down the same soil can seal a walking route and stays in the material books.
#[test]
fn a_cave_in_can_seal_a_route_without_losing_soil() {
    let seeds = std::iter::once(0).chain(gem_asked::seeds(40).filter(|s| *s != 0));
    let blocked = gem_asked::map(seeds, |seed| {
        let mut cut_off = 0;
        for of in [Sand, Clay] {
            let depth = 1 + seed % 3;
            let mut f = Floor::generate(seed, depth, Options::default());
            assert!(f.audit().is_ok(), "intact seed {seed}, floor {depth}");
            f.tall = true;
            let room = f.rooms.iter().position(|r| r.kind == RoomKind::Normal).unwrap();
            let r = &f.rooms[room];
            let of_room = (r.x, r.y, r.x + r.w, r.y + r.h);
            f.ground_over(of_room, &[(of, 12 * TILE)], None);
            // Keep object IDs for all the made rooms, even where we clear furniture.
            for t in &mut f.things { t.gone |= t.solid; }
            for i in 0..f.tiles.len() { if f.tiles[i].open() { f.flags[i] &= !(SOLID | OPAQUE); } }
            f.spawns.clear();
            for d in &mut f.doors { (d.open, d.broken, d.locked, d.barred) = (1., true, false, false); }
            let mut w = World::lab_on(f);
            w.mobs.clear();
            w.lab_stand(w.floor.start.0, w.floor.start.1);
            let ways = w.floor.reachable(true);
            assert!(ways[w.floor.idx(w.floor.exit.0, w.floor.exit.1)], "seed {seed}: the exit was closed before damage");
            let lay = heaped(&w);
            for d in w.floor.doors.clone().iter().filter(|d| d.room == room || d.other == room) {
                let (x, y) = d.center();
                let (x, y) = (x as i32, y as i32);
                w.lab_unroof((x - 3).max(of_room.0), (y - 3).max(of_room.1), (x + 4).min(of_room.2), (y + 4).min(of_room.3));
            }
            waits(&mut w, 40, |w| adds_to(w, lay));
            let now = w.floor.reachable(true);
            let lost = ways.iter().zip(now).filter(|(before, after)| **before && !*after).count();
            if lost > 0 {
                assert!(down(&w, of) > 0., "seed {seed}, {of:?}: no ground came down");
                cut_off += lost;
            }
            assert!(w.audit().is_ok(), "seed {seed}, {of:?}: {:?}", w.audit());
        }
        cut_off
    });
    let count = blocked.into_iter().sum::<usize>();
    assert!(count > 0, "falling soil never sealed a walking route");
}
