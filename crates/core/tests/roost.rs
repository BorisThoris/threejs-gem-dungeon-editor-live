//! Bats: every one that can be seen is somebody.

use gem_core::map::{MobKind, SOLID};
use gem_core::*;

fn bats(w: &World) -> Vec<&Mob> { w.mobs.iter().filter(|m| m.kind == MobKind::Bats).collect() }

#[test]
fn six_hang_together_and_none_of_them_in_a_wall() {
    let mut n = 0;
    for seed in 0..20 { for depth in 1..=3 {
        let mut w = World::new(seed * 7919 + 5, data::Delver::ALL[0]);
        w.lab_goes(depth);
        let all = bats(&w);
        let first = all.iter().filter(|m| !m.flag).count();
        assert_eq!(all.len(), first * 6, "seed {seed} floor {depth}");
        for m in all.iter().filter(|m| m.flag) {
            assert!(all.iter().any(|o| !o.flag && (o.x - m.x).hypot(o.y - m.y) < 0.6) && w.floor.flags[w.floor.idx(m.x, m.y)] & SOLID == 0, "seed {seed} floor {depth}");
        }
        n += first;
    } }
    println!("{n} roosts on 60 floors");
    assert!(n > 60);
}

/// A lamp under them: they go one after another and each its own way, and it is one noise.
#[test]
fn a_lamp_sends_them_off_each_its_own_way() {
    let mut w = World::new(5, data::Delver::ALL[0]);
    w.lab_goes(2);
    let (x, y) = { let b = bats(&w); (b[0].x, b[0].y) };
    w.mobs.retain(|m| m.kind == MobKind::Bats && (m.x - x).hypot(m.y - y) < 1.);
    (w.player.x, w.player.y, w.player.px, w.player.py, w.player.lamp_up) = (x, y, x, y, true);
    let (mut bursts, mut off, mut ways) = (0, vec![], vec![]);
    for k in 0..60 * 4 {
        w.events.clear();
        w.step(&Input::default());
        w.audit().unwrap();
        bursts += w.events.iter().filter(|e| e.kind == Ev::BatsBurst).count();
        for m in w.mobs.iter().filter(|m| m.v >= 1.) { if !off.iter().any(|(id, _)| *id == m.id) { off.push((m.id, k)); ways.push((m.face * 2.).round() as i32); } }
    }
    ways.sort();
    ways.dedup();
    let mut when: Vec<i32> = off.iter().map(|o| o.1).collect();
    when.dedup();
    println!("{off:?} {ways:?}");
    assert!(off.len() == 6 && bursts == 1 && ways.len() >= 4 && when.len() >= 4, "{off:?} {ways:?} {bursts}");
}

#[test]
fn the_same_bats_are_there_after_a_save_in_mid_flight() {
    use gem_matter::{Act, Figure};
    let mut w = World::new(5, data::Delver::ALL[0]);
    w.lab_goes(2);
    let ids: std::collections::BTreeSet<_> = bats(&w).iter().map(|m| m.id).collect();
    assert!(ids.len() >= 6);
    assert_eq!(ids.len(), bats(&w).len());
    for m in w.mobs.iter_mut().filter(|m| m.kind == MobKind::Bats) {
        assert_eq!((m.figure(), m.act().0), (Figure::Bat, Act::Idle));
        m.v = 0.01;
        assert_eq!(m.act().0, Act::Stir);
    }
    for _ in 0..85 { w.events.clear(); w.step(&Input::default()); }
    let flying = bats(&w).iter().filter(|m| m.act().0 == Act::Fly).count();
    assert!(flying > 0 && flying < ids.len());
    let mut back = World::save_unpack(&w.save_pack()).0.expect("roost reads back");
    assert_eq!(ids, bats(&back).iter().map(|m| m.id).collect());
    assert_eq!(w.save_differs(&back), None);
    for _ in 0..45 { w.events.clear(); back.events.clear(); w.step(&Input::default()); back.step(&Input::default()); }
    assert_eq!(w.save_differs(&back), None);
}

fn launched(w: &mut World, x: f32, y: f32, h: f32) {
    w.mobs.clear();
    w.lab_beast(MobKind::Bats, x, y);
    let b = &mut w.mobs[0];
    b.set(Mode::Flee);
    (b.v, b.face, b.h) = (1., 0., h);
}

#[test]
fn the_bat_turns_at_stone_and_only_fits_a_gap_at_its_height() {
    let cross = |hole: Option<(f32, f32)>| {
        let mut w = World::lab_walls(5, map::Biome::Stone, 1);
        if let Some((lo, hi)) = hole {
            w.lab_blocks_out(7, 8, lo, hi);
            for _ in 0..60 { w.step(&Input::default()); }
        }
        assert!(!w.floor.tile(7.5, 8.5).open());
        launched(&mut w, 6.7, 8.5, 1.15);
        let mut far = 0f32;
        for _ in 0..18 {
            w.step(&Input::default());
            far = far.max(w.mobs[0].x);
        }
        far
    };
    assert!(cross(None) <= 6.86);
    assert!(cross(Some((0., 0.5))) <= 6.86);
    let through = cross(Some((1., 2.)));
    assert!(through > 8., "across the opening: {through}");
}

#[test]
fn a_roof_or_deck_checks_the_climb_and_an_enclosed_bat_still_leaves() {
    for deck in [true, false] {
        let mut w = World::lab(7);
        let i = w.floor.idx(8.5, 8.5);
        let roof = if deck {
            let k = w.floor.lay_deck(i, 2.8, gem_matter::Stuff::Wood, 1);
            w.floor.deck_faces(k).0
        } else { w.floor.ceil[i] = 2.55; w.floor.ceil[i] };
        for j in [i - 1, i + 1, i - w.floor.w as usize, i + w.floor.w as usize] {
            w.floor.flags[j] = SOLID | map::OPAQUE;
        }
        // The deck must rest on a real wall, otherwise it falls and the bat is free to climb.
        w.floor.tiles[i - 1] = map::Tile::Wall;
        launched(&mut w, 8.5, 8.5, 2.);
        let mut ticks = 0;
        for _ in 0..240 {
            w.step(&Input::default());
            let Some(b) = w.mobs.first().filter(|b| !b.gone) else { break };
            assert_eq!(w.floor.deck_over(i).is_some(), deck);
            assert!(b.z + b.h + 0.5 <= roof + 1e-5);
            assert_eq!(w.floor.idx(b.x, b.y), i);
            ticks += 1;
        }
        assert!((209..=211).contains(&ticks), "flew {ticks} steps");
    }
}

#[test]
fn flying_over_a_step_does_not_push_the_bat_into_the_roof() {
    let mut w = World::lab(7);
    let i = w.floor.idx(8.5, 8.5);
    w.floor.tall = true;
    w.floor.ground[i] = 1.9;
    launched(&mut w, 7.7, 8.5, 2.);
    for _ in 0..6 { w.step(&Input::default()); }
    let b = &w.mobs[0];
    assert_eq!(w.floor.idx(b.x, b.y), i);
    assert_eq!(b.z, 1.9);
    assert_eq!(b.act().0, gem_matter::Act::Fly);
    assert!((b.z + b.h - 2.08).abs() < 1e-5);
}
