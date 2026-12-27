//! Joists, beams and ribs in their true lengths: what each bears, and what comes down with it.
use gem_core::beams::*;
use gem_core::map::*;
use gem_core::{Ev, Input, World};
use gem_core::paving::{TILE, Way};
use gem_matter::Stuff;

fn rooms(way: Way) -> Vec<(Floor, Beams)> {
    gem_asked::seeds(60).flat_map(|s| { let f = Floor::generate(s, s % 3 + 1, Options::default()); (0..f.rooms.len()).filter(|r| f.roof_way(*r) == way).map(|r| Beams::of(&f, r)).filter(|b| !b.spars.is_empty()).map(|b| (f.clone(), b)).collect::<Vec<_>>() }).collect()
}

#[test]
fn a_roof_nobody_touched_stays_up() {
    for way in [Way::Joists, Way::Ribs, Way::Vault] {
        let all = rooms(way);
        println!("{way:?}: {} rooms, {} lengths", all.len(), all.iter().map(|b| b.1.spars.len()).sum::<usize>());
        assert!(!all.is_empty());
        if gem_asked::all("how many rooms there are of all the seeds") { assert!(all.len() > 10); }
        for (_, mut b) in all { assert_eq!(b.settles(), Vec::<usize>::new()); }
    }
}
/// Nothing hangs under two roofs of different heights, or half of it would be in the air.
#[test]
fn one_length_lies_under_one_roof() {
    let mut n = 0;
    for way in [Way::Joists, Way::Ribs, Way::Vault] { for (f, b) in rooms(way) { for s in &b.spars {
        let high = |u: i32| { let mut p = [0; 2]; (p[s.along], p[1 - s.along]) = (u.div_euclid(TILE), s.at.div_euclid(TILE)); f.ceil[(p[1] * f.w + p[0]) as usize] };
        assert!((s.from..s.to).step_by(TILE as usize).chain([s.to - 1]).all(|u| high(u) == high(s.from)), "{way:?} {s:?}");
        n += 1;
    } } }
    println!("{n} lengths");
}
#[test]
fn a_joist_burnt_through_lets_down_its_own_slabs_and_no_others() {
    let mut n = 0;
    for (f, b) in rooms(Way::Joists) { for k in (0..b.spars.len()).filter(|k| !b.spars[*k].bears.is_empty()) {
        // Charred by a fifth it holds, by half it does not.
        let mut c = b.clone();
        c.spars[k].left = 0.8;
        assert_eq!(c.settles(), Vec::<usize>::new());
        c.spars[k].left = 0.5;
        let fell = c.settles();
        assert!(b.spars[k].bears.iter().all(|t| fell.contains(t)));
        if b.spars.iter().any(|s| s.along != b.spars[k].along && s.thick < b.spars[k].thick) { continue; }
        assert_eq!(fell, b.spars[k].bears);
        for t in &fell { let x = [*t as i32 % f.w, *t as i32 / f.w][1 - b.spars[k].along]; assert!((x * TILE + TILE / 2 - b.spars[k].at).abs() <= 84, "{x} {:?}", b.spars[k]); }
        // Once down is down.
        assert_eq!(c.settles(), Vec::<usize>::new());
        n += 1;
    } }
    println!("{n} joists");
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 50); }
}
#[test]
fn without_the_beam_under_them_joists_reach_too_far() {
    let mut more = 0;
    for (_, b) in rooms(Way::Joists) { for k in 0..b.spars.len() {
        let mut c = b.clone();
        c.spars[k].left = 0.;
        c.settles();
        more += (c.spars.iter().filter(|s| s.gone).count() > 1) as i32;
    } }
    println!("{more} beams took joists along");
    assert!(more > 0);
    if gem_asked::all("how many there are of all the seeds") { assert!(more > 3); }
}
#[test]
fn a_rib_without_a_wedge_is_none() {
    // Vault ribs can also be bone. Exercise the stone wedge specifically.
    let (b, k, p) = rooms(Way::Vault).into_iter().find_map(|(_, b)| {
        let (k, p) = b.spars.iter().enumerate().find_map(|(k, s)| {
            if s.of != Stuff::Stone || s.bears.is_empty() { return None; }
            let mut p = [0; 2];
            (p[s.along], p[1 - s.along]) = (s.from + 1, s.at);
            // The first wedge must be uncovered by a crossing rib or kerb.
            let clear = b.spars.iter().enumerate().all(|(i, other)| i == k ||
                !(other.from..other.to).contains(&p[other.along]) ||
                (p[1 - other.along] - other.at).abs() > other.broad() / 2);
            clear.then_some((k, p))
        })?;
        Some((b, k, p))
    }).expect("an exposed load-bearing stone rib");
    assert_eq!(b.over(p[0], p[1]), Some((k, 1)));
    let mut c = b.clone();
    c.spars[k].left = 0.;
    assert_eq!(c.settles(), b.spars[k].bears);
    assert_eq!(c.over(p[0], p[1]), None);
}

/// A real room with a roof of that kind, and one of the lengths over it that has slabs on it and nothing across.
fn under(way: Way) -> (World, usize, usize) {
    (0..60).find_map(|s| {
        let mut w = World::lab_on(Floor::generate(s, s % 3 + 1, Options::default()));
        w.mobs.clear();
        let r = (0..w.floor.rooms.len()).find(|r| w.floor.roof_way(*r) == way && Beams::of(&w.floor, *r).spars.iter().any(|s| s.bears.len() > 2))?;
        let k = Beams::of(&w.floor, r).spars.iter().position(|s| s.bears.len() > 2)?;
        Some((w, r, k))
    }).expect("one such room")
}
/// Where it is, half way along it.
fn mid(s: &Spar) -> (f32, f32) { let mut p = [0.; 2]; (p[s.along], p[1 - s.along]) = ((s.from + s.to) as f32 / 2. / TILE as f32, s.at as f32 / TILE as f32); (p[0], p[1]) }

#[test]
fn a_joist_cut_through_drops_its_slabs_once_they_have_creaked() {
    let (mut w, r, k) = under(Way::Joists);
    let s = Beams::of(&w.floor, r).spars[k].clone();
    let (x, y) = mid(&s);
    assert!(w.beam_worn(x, y, 0.2));
    assert!(w.building.beams[0].spars.iter().all(|s| !s.gone), "a fifth is not enough");
    // It is kept as it was left.
    let (back, _) = World::save_unpack(&w.save_pack());
    assert_eq!(back.expect("a save").building.beams, w.building.beams);
    w.beam_worn(x, y, 1.);
    let gone: Vec<usize> = w.building.beams[0].spars.iter().filter(|s| s.gone).flat_map(|s| s.bears.clone()).collect();
    assert!(!gone.is_empty());
    let (mut said, mut fell) = (None, None);
    for n in 0..60 * 8 {
        w.player.lives = 9;
        w.events.clear();
        w.step(&Input::default());
        if w.events.iter().any(|e| e.kind == Ev::Creak) { said.get_or_insert(n); }
        if !w.building.fallen.is_empty() { fell.get_or_insert(n); }
    }
    println!("creaks at {said:?}, down at {fell:?}: {} of {} tiles", w.building.fallen.len(), gone.len());
    assert!(fell.unwrap() > said.unwrap() + 40);
    assert!(gone.iter().all(|t| w.building.fallen.contains(t)), "{gone:?} {:?}", w.building.fallen);
}
#[test]
fn too_much_on_a_roof_breaks_the_joists_under_it() {
    let (mut w, r, k) = under(Way::Joists);
    let tiles = Beams::of(&w.floor, r).spars[k].bears.clone();
    let lay = |w: &mut World, much: f32| for t in &tiles { w.roof_laden(*t, gem_core::frame::Lies::Other, gem_core::sum::units(much)); };
    let own = gem_core::tuning::frame::BAY_WEIGHS;
    lay(&mut w, own * 1.1);
    assert!(w.building.beams[0].spars.iter().all(|s| !s.gone), "twice what it was built with it bears");
    lay(&mut w, own * 2.);
    assert!(w.building.beams[0].spars.iter().any(|s| s.gone), "three times is too much");
}

#[test]
fn flames_eat_through_a_low_joist_and_not_a_rib_of_stone() {
    let burnt = |way| {
        let (mut w, r, k) = under(way);
        let s = Beams::of(&w.floor, r).spars[k].clone();
        let (x, y) = mid(&s);
        // So low that flames reach it.
        for i in 0..w.floor.tiles.len() { if w.floor.room_at[i] == r as i16 { w.floor.ceil[i] = w.floor.ground[i] + 2.; } }
        for n in 0..60 * 40 {
            if n % 60 == 0 { w.lab_light(x, y); }
            w.player.lives = 9;
            w.step(&Input::default());
        }
        w.building.beams.first().map_or(0, |b| b.spars.iter().filter(|s| s.gone).count())
    };
    assert!(burnt(Way::Joists) > 0);
    assert_eq!(burnt(Way::Ribs), 0);
}

#[test]
fn few_roofs_are_so_low_that_a_fire_on_the_floor_reaches_them() {
    let (mut all, mut low, mut least) = (0, 0, f32::MAX);
    for (f, b) in rooms(Way::Joists) {
        let deep = b.spars.iter().map(|s| s.thick).max().unwrap_or(0) as f32 / 96.;
        let up = (0..f.tiles.len()).filter(|i| f.room_at[*i] == b.room as i16 && f.tiles[*i].open()).map(|i| f.ceil[i] - f.ground[i]).fold(f32::MAX, f32::min);
        all += 1;
        low += (up - deep <= gem_core::tuning::masonry::FLAME) as usize;
        least = least.min(up - deep);
    }
    println!("{low} of {all} rooms with joists, the lowest at {least}");
    assert!(low * 4 < all);
}

#[test]
fn a_joist_breaks_where_it_was_hewn_and_one_without_slabs_is_down_with_them() {
    let (mut w, r, k) = under(Way::Joists);
    let s = Beams::of(&w.floor, r).spars[k].clone();
    let at = |cut: i32| { let mut p = [0.; 2]; (p[s.along], p[1 - s.along]) = ((s.from + cut) as f32 / TILE as f32 + 0.001, s.at as f32 / TILE as f32); (p[0], p[1]) };
    let (x, y) = at(TILE);
    assert!(w.beam_worn(x, y, 0.1));
    let is = |w: &World| w.building.beams[0].spars.iter().find(|o| (o.along, o.at, o.from) == (s.along, s.at, s.from)).unwrap().clone();
    assert_eq!((is(&w).cut, is(&w).burnt), (TILE, 0.));
    // All its slabs go, one after the other, and nobody has touched the joist.
    let (mut w, r, k) = under(Way::Joists);
    let bears = Beams::of(&w.floor, r).spars[k].bears.clone();
    for t in &bears { w.bay_unheld(*t); }
    for _ in 0..60 * 8 { w.player.lives = 9; w.step(&Input::default()); }
    assert!(bears.iter().all(|t| w.building.fallen.contains(t)), "{bears:?} {:?}", w.building.fallen);
    assert!(is(&w).gone);
    // The others are as long as they were built, though some of the roof is not there any more.
    let whole = Beams::of(&under(Way::Joists).0.floor, r);
    assert_eq!(w.building.beams[0].spars.iter().map(|s| (s.from, s.to)).collect::<Vec<_>>(), whole.spars.iter().map(|s| (s.from, s.to)).collect::<Vec<_>>());
}

/// A joist whose wall is gone stands out from the next thing it lies on, and if that is far it is too much for it. A rib leans on both or falls.
#[test]
fn a_joist_with_one_end_free_bears_less() {
    let (mut n, mut falls) = (0, 0);
    for way in [Way::Joists, Way::Ribs] { for (_, b) in rooms(way) { for k in 0..b.spars.len() {
        let mut c = b.clone();
        c.spars[k].free[0] = true;
        assert!(c.share(k) > b.share(k) * 1.5 || !b.spars[k].on.is_empty(), "{:?}", b.spars[k]);
        assert!(c.share(k) >= b.share(k));
        if b.spars[k].of != Stuff::Wood { assert!(c.share(k) > 1.); }
        c.spars[k].free = [true; 2];
        if b.spars[k].on.len() < 2 { assert!(c.share(k) > 1., "it hangs in the air"); }
        (n, falls) = (n + 1, falls + (c.share(k) > 1.) as i32);
    } } }
    println!("{n} lengths, {falls} come down with both ends free");
    assert!(n > 100);
}

/// A stone can carry both sides of a joist where it crosses between two tiles.
#[test]
fn taking_out_the_stone_that_spans_both_halves_of_a_seat_frees_the_joist() {
    use gem_core::map::Biome;
    use gem_matter::GRAIN;
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let [a, b] = [4. - GRAIN * 0.5, 4. + GRAIN * 0.5].map(|x| [x, 2. - GRAIN * 0.5, 3. - GRAIN * 1.5]);
    let id = |w: &World, p| w.floor.stands_at(p).map(|p| p.0.id);
    assert_eq!(id(&w, a).unwrap(), id(&w, b).unwrap());
    w.lab_blocks_out(3, 1, -1., 9.);
    for _ in 0..360 { w.player.lives = 9; w.step(&Input::default()); }
    w.audit().unwrap();
    assert!(id(&w, a).is_none());
    assert!(id(&w, b).is_none());
    let free: Vec<_> = w.building.beams.iter().flat_map(|b| &b.spars).filter(|s| s.free != [false; 2])
        .map(|s| (s.along, s.at, s.from, s.free)).collect();
    assert_eq!(free, [(1, 4 * TILE, 2 * TILE, [true, false])]);
}

/// A wood fracture emits a grain from the loose side of each torn strip. It cannot
/// produce masonry or salvage, or leave fibres joined to a missing bearing.
#[test]
fn the_splinters_come_from_the_ends_of_the_broken_joist() {
    let (mut w, room, k) = under(Way::Joists);
    let s = Beams::of(&w.floor, room).spars[k].clone();
    let (x, y) = mid(&s);
    let before = w.grains.len();
    assert!(w.beam_worn(x, y, 1.4));
    let broken = &w.building.beams[0].spars[k];
    assert!(broken.gone);
    let chips = &w.grains[before..];
    let mut count = 0;
    for end in 0..2 {
        let split = broken.split(end).unwrap();
        for (u, more, _) in split.fibres() {
            let at = if end == 0 { s.from + split.stub + more } else { s.to - split.stub - more - 1 };
            assert!(chips.iter().any(|g| {
                let p = [g.x, g.y].map(|v| (v * TILE as f32).round() as i32);
                g.stuff == Stuff::Wood && g.worth == 0. && g.h > 0. &&
                    ([g.x, g.y][s.along] * TILE as f32 - at as f32 - 0.5).abs() < 0.001 &&
                    p[1 - s.along] == s.at - s.broad() / 2 + u + 1
            }), "no chip at {end}/{at} across {u} of {broken:?}");
            count += 1;
        }
    }
    assert!((1..=8).contains(&count));
    let mut unseated = broken.clone();
    unseated.free[0] = true;
    assert!(unseated.split(0).is_none() && unseated.split(1).is_some());
}

#[test]
fn detached_timber_and_ribs_keep_their_grains_as_falling_material() {
    use gem_matter::{Figure, GRAIN};

    for way in [Way::Joists, Way::Ribs] {
        let (mut w, room, k) = under(way);
        let s = Beams::of(&w.floor, room).spars[k].clone();
        let before = w.floor.clone();
        let (x, y) = mid(&s);
        let old_chips = w.grains.len();
        let old_bodies = w.lost.len();
        assert!(w.beam_worn(x, y, if way == Way::Joists { 1.4 } else { 3.0 }));
        assert!(w.building.beams[0].spars[k].gone);

        let removed = |f: &Floor| {
            f.support_cuts().flat_map(|(tile, cols)| {
                let roof = f.roof_was(tile);
                cols.iter().flat_map(move |&[u, v, mask]| {
                    (0..6).filter(move |&bit| mask & (1 << bit) != 0).map(move |bit| [
                        (u as f32 + 0.5) * GRAIN, (v as f32 + 0.5) * GRAIN, roof - (bit as f32 + 0.5) * GRAIN,
                    ])
                })
            }).collect::<Vec<_>>()
        };
        let holes = removed(&w.floor);
        assert!(holes.len() > TILE as usize, "a real length of the bearer leaves the roof");
        let bodies = &w.lost[old_bodies..];
        assert!(!bodies.is_empty() && bodies.iter().all(|l| l.figure == Figure::RoofTile));
        let mut was = [0; Stuff::ALL.len()];
        for &at in &holes {
            was[before.stands_at(at).expect("a detached grain used to stand here").0.of as usize] += 1;
            assert!(w.floor.stands_at(at).is_none());
        }
        let mut released = [0; Stuff::ALL.len()];
        for grain in bodies.iter().flat_map(|l| &l.body.skin).filter(|g| g.held) {
            released[grain.stuff as usize] += 1;
        }
        for g in &w.grains[old_chips..] { released[g.stuff as usize] += 1; }
        assert_eq!(released, was, "every removed grain becomes a flying grain or a body grain of that material");

        let tracks: Vec<_> = bodies.iter().map(|b| (b.id, b.at)).collect();
        let mut restored = World::resume(&w.save_exact()).expect("the room saves during a support's fall");
        assert_eq!(removed(&restored.floor), holes);
        assert!(holes.iter().all(|&at| restored.floor.stands_at(at).is_none()));
        assert!(tracks.iter().all(|&(i, at)| restored.lost.iter().any(|b| b.id == i && b.at == at)));
        for _ in 0..6 { restored.step(&Input::default()); }
        assert!(tracks.iter().any(|&(i, at)| restored.lost.iter().any(|b| b.id == i && b.at.2 < at.2)),
            "a released fragment continues falling after resume");
    }
}

#[test]
fn a_strike_notches_the_occupied_underside_before_the_span_fails() {
    use gem_matter::{Figure, GRAIN};

    let (mut w, r, k) = under(Way::Joists);
    let s = Beams::of(&w.floor, r).spars[k].clone();
    let (x, y) = mid(&s);
    let before = w.floor.clone();
    assert!(w.beam_worn(x, y, 0.2));
    let cut = &w.building.beams[0].spars[k];
    assert!(cut.left < 1. && !cut.gone);
    let mut missing = 0;
    let mut retained_above = false;
    for (i, cuts) in w.floor.support_cuts() {
        let roof = w.floor.roof_was(i);
        for &[u, v, mask] in cuts {
            missing += mask.count_ones() as usize;
            let (x, y) = ((u as f32 + 0.5) * GRAIN, (v as f32 + 0.5) * GRAIN);
            for z in 0..s.thick {
                let p = [x, y, roof - (z as f32 + 0.5) * GRAIN];
                assert_eq!(before.stands_at(p).unwrap().0.of, Stuff::Wood);
                if mask & (1 << z) != 0 { assert!(w.floor.stands_at(p).is_none()); }
                else { retained_above |= w.floor.stands_at(p).is_some(); }
            }
        }
    }
    assert!(retained_above && missing > 0);
    assert_eq!(w.lost.iter().filter(|l| l.figure == Figure::RoofTile).flat_map(|l| &l.body.skin)
        .filter(|g| g.held && g.stuff == Stuff::Wood).count(), missing);
    let saved = World::resume(&w.save_exact()).unwrap();
    assert!(saved.floor.support_cuts().eq(w.floor.support_cuts()));
    assert_eq!(saved.building.beams, w.building.beams);
}

#[test]
fn fire_consumes_fibres_and_makes_ash_only_where_it_can_reach() {
    let (mut low, room, k) = under(Way::Joists);
    let s = Beams::of(&low.floor, room).spars[k].clone();
    let (x, y) = mid(&s);
    let mut high = low.clone();
    for (i, &r) in low.floor.room_at.iter().enumerate() {
        if r == room as i16 {
            low.floor.ceil[i] = low.floor.ground[i] + 2.;
            high.floor.ceil[i] = high.floor.ground[i] + 4.;
        }
    }
    for w in [&mut low, &mut high] { w.lab_light(x, y); }
    for _ in 0..240 {
        for w in [&mut low, &mut high] {
            w.player.lives = 9;
            w.step(&Input::default());
        }
        if low.floor.support_cuts().next().is_some() { break; }
    }
    assert!(high.floor.support_cuts().next().is_none());
    assert!(low.floor.support_cuts().next().is_some());
    let ash = |w: &World| {
        (0..w.floor.tiles.len()).map(|i| w.air_of(Stuff::Ash, (i as i32 % w.floor.w) as f32 + 0.5,
            (i as i32 / w.floor.w) as f32 + 0.5)).sum::<f32>()
    };
    assert!(ash(&low) > ash(&high));
    let spans: Vec<_> = low.building.beams.iter().filter(|b| b.room == room).flat_map(|b| &b.spars)
        .filter(|s| s.burnt > 0.).collect();
    assert!(spans.iter().any(|s| s.left < 1. && !s.gone), "a reached span weakens before failure: {spans:?}");
    let saved = World::resume(&low.save_exact()).unwrap();
    assert!(saved.floor.support_cuts().eq(low.floor.support_cuts()));
    assert_eq!(ash(&saved), ash(&low));
}
