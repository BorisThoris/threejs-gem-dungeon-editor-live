//! What runs in a creature is carried in it, and can be had whole.

use gem_core::map::*;
use gem_core::tuning::glands::LEAST;
use gem_core::*;
use gem_matter::{Figure, Stuff, gland, plan};

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.player.lives = 9; w }
fn go(w: &mut World, i: &Input, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(i); } }
fn full(w: &World, f: Figure) -> Option<u32> { w.lost.iter().find(|l| l.figure == f && l.body.skin.iter().enumerate().all(|(i, s)| s.held == gland(f).contains(&(i as u16)))).map(|l| l.id) }

/// Only what bleeds something and is not made of it has one, and it is enough to hold.
#[test]
fn who_has_one() {
    let has: Vec<Figure> = Figure::ALL.iter().copied().filter(|f| !gland(*f).is_empty()).collect();
    for f in &has { println!("{f:?}: {} of {}", gland(*f).len(), plan(*f).slots.len()); assert!(gland(*f).len() >= LEAST); }
    assert_eq!(has, [Figure::Harrier, Figure::Louse]);
}

/// Struck at every height and from every side: some blows go past it, and then all of it is there; some go through it, and
/// then none is and it has run out. Never both, never twice.
#[test]
fn clean_or_slit() {
    for (k, f, s) in [(MobKind::Harrier, Figure::Harrier, Stuff::Bile), (MobKind::Louse, Figure::Louse, Stuff::Venom)] {
        let (mut clean, mut slit) = (0, 0);
        for n in 0..48 {
            let mut w = lab();
            let id = w.lab_beast(k, 9.5, 6.5);
            let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
            let face = n as f32 * 0.8;
            (m.gone, m.h, m.face, m.hp) = (false, 0., face, 1);
            m.set(if k == MobKind::Harrier { Mode::Down } else { Mode::Wander });
            (w.player.x, w.player.y) = (8.6, 6.5);
            let i = Input { aim: Some(0.), pitch: -0.3 - (n % 8) as f32 * 0.1, ..Default::default() };
            // Left to itself a louse is turned the same way by the time the blade is there, whichever way it was put.
            let still = |w: &mut World| if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id && m.mode == Mode::Wander) { (m.x, m.y, m.face) = (9.5, 6.5, face); };
            still(&mut w);
            w.step(&Input { attack: true, ..i });
            let had = w.pools.all_of(s);
            for _ in 0..60 { still(&mut w); w.step(&i); }
            let dead = w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.mode == Mode::Dead);
            if !dead { continue; }
            // What runs in it runs out as it always did, and that is a good deal less.
            let (whole, ran) = (full(&w, f).is_some(), w.pools.all_of(s) > had + 0.6);
            assert!(whole != ran, "{f:?} {n}: whole {whole}, ran out {ran}");
            (clean, slit) = (clean + whole as u32, slit + ran as u32);
            w.audit().unwrap();
        }
        println!("{f:?}: {clean} clean, {slit} slit");
        assert!(clean > 5 && slit > 2, "{f:?}: {clean} clean, {slit} slit");
    }
}

/// Taken up, laid down as often as one likes, kept in a save; and thrown it is all over whoever it meets.
#[test]
fn carried_and_thrown() {
    for (f, s) in [(Figure::Harrier, Stuff::Bile), (Figure::Louse, Stuff::Venom)] {
        let mut w = lab();
        (w.player.x, w.player.y) = (6.5, 6.5);
        let i = Input { aim: Some(0.), pitch: -0.9, ..Default::default() };
        w.lab_gland(f, 7.2, 6.5);
        for _ in 0..3 {
            go(&mut w, &i, 1.);
            assert!(full(&w, f).is_some(), "{f:?} broke where it was laid");
            assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains("gland")), "{:?}", w.prompt.as_ref().map(|p| &p.text));
            w.step(&Input { use_: true, ..i });
            assert_eq!(w.player.found().and_then(|p| p.holds), Some(s));
            w.audit().unwrap();
            w.step(&Input { drop_key: true, ..i });
            assert!(w.player.found().is_none());
        }
        go(&mut w, &i, 1.);
        w.step(&Input { use_: true, ..i });
        let kept = World::save_unpack(&w.save_pack()).0.expect("a save");
        assert_eq!(kept.player.found().and_then(|p| p.holds), Some(s));
        assert_eq!(w.pools.all_of(s), 0.);
        let id = w.lab_beast(MobKind::Rat, 9.5, 6.5);
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        (m.hp, m.max_hp) = (9, 9);
        w.player.ready_at = 0.;
        let i = Input { aim: Some(0.), pitch: -0.25, ..Default::default() };
        w.step(&Input { attack: true, ..i });
        assert!(w.player.found().is_none() && w.player.weapon != Weapon::Found);
        go(&mut w, &i, 0.8);
        assert!(full(&w, f).is_none() && w.pools.all_of(s) > 0.2, "{f:?}: {}", w.pools.all_of(s));
        w.audit().unwrap();
    }
}
