//! What anybody may expect of a fight: see `gem_core`'s `fair`.

use gem_core::map::{MobKind, RoomKind, SOLID};
use gem_core::tuning::{DT, fair::*};
use gem_core::*;

/// The first floor with nobody on it but as many Bonehands as asked for, all up, at a place with room on every side.
fn floor(depth: u32, n: usize) -> World {
    let mut w = World::new(39818, Delver::ALL[0]);
    w.depth = depth;
    let bed = w.mobs.iter().find(|m| m.kind == MobKind::Bonehand).unwrap().clone();
    w.mobs.clear();
    let f = &w.floor;
    let open = |x: i32, y: i32| (-3..=3).all(|a| (-3..=3).all(|b| { let (cx, cy) = (x + a, y + b); cx >= 0 && cy >= 0 && cx < f.w && cy < f.h && f.flags[(cy * f.w + cx) as usize] & SOLID == 0 }));
    let (x, y) = (0..f.w * f.h).map(|i| (i % f.w, i / f.w)).find(|p| open(p.0, p.1)).expect("a place with room round it");
    (w.player.x, w.player.y) = (x as f32 + 0.5, y as f32 + 0.5);
    (w.player.px, w.player.py) = (w.player.x, w.player.y);
    for k in 0..n {
        let mut m = bed.clone();
        m.id = 9000 + k as u32;
        put(&mut m, w.player.x - 2.4, w.player.y + k as f32 - (n as f32 - 1.) / 2.);
        m.set(Mode::Chase);
        m.timer = 6.;
        w.mobs.push(m);
    }
    w
}
fn put(m: &mut Mob, x: f32, y: f32) { (m.x, m.y, m.px, m.py) = (x, y, x, y); }
fn ahead() -> Input { Input { aim: Some(0.), ..Input::default() } }

#[test]
fn a_blow_from_behind_is_heard_before_it_falls() {
    for (depth, least) in [(1, 0.5 + GRACE), (2, 0.4)] {
        let mut w = floor(depth, 1);
        let (mut heard, mut hurt) = (None, None);
        for _ in 0..(6. / DT) as u32 {
            w.step(&ahead());
            for e in &w.events { match e.kind { Ev::Looms => { heard.get_or_insert(w.time); assert!(e.cells == 9000 && e.x < w.player.x); } Ev::Hurt => { hurt.get_or_insert(w.time); } _ => {} } }
            if hurt.is_some() { break; }
        }
        let (heard, hurt) = (heard.expect("nothing was heard"), hurt.expect("it never struck"));
        assert!(hurt - heard >= least - 0.05, "floor {depth}: {} s", hurt - heard);
    }
}

#[test]
fn whoever_is_looked_at_needs_no_warning() {
    let mut w = floor(1, 1);
    let back = Input { aim: Some(std::f32::consts::PI), ..Input::default() };
    let (mut heard, mut hurt) = (false, false);
    for _ in 0..(5. / DT) as u32 { w.step(&back); for e in &w.events { heard |= e.kind == Ev::Looms; hurt |= e.kind == Ev::Hurt; } }
    assert!(hurt && !heard);
}

#[test]
fn on_the_first_floor_they_strike_one_after_another() {
    for (depth, alone) in [(1, true), (2, false)] {
        let mut w = floor(depth, 3);
        let mut most = 0;
        for _ in 0..(12. / DT) as u32 { w.player.lives = 3; w.step(&ahead()); most = most.max(w.mobs.iter().filter(|m| m.mode == Mode::Windup).count()); }
        assert!(most > 0 && (most == 1) == alone, "floor {depth}: {most} at once");
    }
}

/// Down to the last life one is left alone for a while on the first floor, and further down not.
#[test]
fn the_last_life_is_spared_a_while() {
    for (depth, spared) in [(1, true), (2, false)] {
        let mut w = floor(depth, 2);
        w.player.lives = 2;
        let (mut last, mut end) = (None, None);
        for _ in 0..(20. / DT) as u32 { w.step(&ahead()); if w.player.lives == 1 { last.get_or_insert(w.time); } if w.phase != Phase::Play { end = Some(w.time); break; } }
        let took = end.expect("they never strike again") - last.expect("never struck");
        assert!((took >= SPARES) == spared, "floor {depth}: {took} s");
    }
}

#[test]
fn nobody_is_followed_into_the_shop() {
    let mut met = 0;
    for seed in gem_asked::seeds(12) {
        let mut w = World::new(seed * 7919 + 5, Delver::ALL[0]);
        let Some(shop) = w.floor.rooms.iter().find(|r| r.kind == RoomKind::Shop).map(|r| r.id) else { continue };
        let f = &w.floor;
        let mid = |i: usize| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
        let inside: Vec<usize> = (0..f.flags.len()).filter(|i| f.room_at[*i] as i32 == shop as i32 && f.flags[*i] & SOLID == 0).collect();
        let me = mid(inside[inside.len() / 2]);
        let steps = f.steps(me);
        let Some(from) = (0..f.flags.len()).filter(|i| f.room_at[*i] as i32 != shop as i32 && f.flags[*i] & SOLID == 0 && (4..9).contains(&steps[*i])).max_by_key(|i| steps[*i]).map(mid) else { continue };
        let mut m = w.mobs.iter().find(|m| m.kind == MobKind::Bonehand).unwrap().clone();
        put(&mut m, from.0, from.1);
        m.set(Mode::Chase);
        m.timer = 60.;
        w.mobs.clear();
        w.mobs.push(m);
        for _ in 0..(8. / DT) as u32 {
            (w.player.x, w.player.y, w.player.lives) = (me.0, me.1, 3);
            w.step(&Input::default());
            if let Some(m) = w.mobs.first() { assert!(w.floor.room_of(m.x, m.y) != shop as i32, "seed {seed}: it came in"); }
        }
        met += 1;
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(met >= 6, "only {met} shops looked at"); }
}

/// Neither when they come up to somebody, nor when somebody walks into them.
#[test]
fn nobody_stands_in_the_players_face() {
    for kind in [MobKind::Bonehand, MobKind::Warden, MobKind::Watcher] { for walks in [false, true] {
        let mut w = World::lab(5);
        w.lab_beast(kind, 9.5, 6.);
        w.mobs.retain(|m| m.kind == kind);
        (w.player.x, w.player.y) = (9.5, 7.6);
        put(&mut w.mobs[0], 9.5, 7.3);
        for k in 0..(3. / DT) as u32 {
            let m = &mut w.mobs[0];
            m.set(Mode::Stagger);
            m.timer = 9.;
            let a = (m.y - w.player.y).atan2(m.x - w.player.x);
            w.step(&if walks { Input { aim: Some(a), mx: a.cos(), my: a.sin(), ..Input::default() } } else { Input::default() });
            let d = (w.mobs[0].x - w.player.x).hypot(w.mobs[0].y - w.player.y);
            assert!(k < 40 || d > if walks { 0.45 } else { APART - 0.05 }, "{kind:?}, walked into {walks}: {d}");
        }
    } }
}
