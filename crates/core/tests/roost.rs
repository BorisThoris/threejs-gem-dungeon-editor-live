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
