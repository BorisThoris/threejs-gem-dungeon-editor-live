//! What the Warden does to somebody who does not know yet what it is.

use gem_core::nav::Field;
use gem_core::map::{MobKind, SOLID};
use gem_core::tuning::DT;
use gem_core::*;

/// Somebody who does nothing about it: when the Warden first had them, first hurt them and ended it, and when it was first in the start room.
#[derive(Clone, Copy, Debug, Default)]
struct Told { seen: Option<f32>, hurt: Option<f32>, dead: Option<f32>, home: Option<f32>, blows: usize, quickest: f32, off: f32, sent: bool, rooms: i32, over: Option<f32>, by: &'static str }

/// Stands where the run begins, or goes slowly from room to room, the nearest first, and looks round in each.
fn newcomer(seed: u32, delver: Delver, walks: bool, seconds: f32) -> Told {
    let mut w = World::new(seed, delver);
    let warden = |w: &World| w.mobs.iter().find(|m| m.kind == MobKind::Warden && !m.gone && m.mode != Mode::Dead).map(|m| (m.x, m.y, m.mode));
    let mut told = Told { quickest: f32::MAX, ..Told::default() };
    let begin = w.floor.room_of(w.player.x, w.player.y);
    if let Some(m) = warden(&w) { told.off = w.floor.steps(w.floor.start)[w.floor.idx(m.0, m.1)] as f32; }
    let (mut to, mut goal, mut wait, mut been, mut last) = (Field::new(&w.floor), None, 3., vec![begin as usize], None::<f32>);
    let (mut since, mut before) = (0., Mode::Wander);
    while w.time < seconds && w.phase == Phase::Play {
        let mut i = Input::default();
        if walks {
            wait -= DT;
            since += DT;
            if goal.is_none() && wait < 0. {
                let from = w.floor.steps((w.player.x, w.player.y));
                let next = w.floor.rooms.iter().filter(|r| !been.contains(&r.id)).filter_map(|r| (0..w.floor.tiles.len()).filter(|&k| w.floor.room_at[k] == r.id as i16 && w.floor.flags[k] & SOLID == 0 && from[k] < u16::MAX).min_by_key(|&k| {
                    let (x, y) = ((k as i32) % w.floor.w, (k as i32) / w.floor.w);
                    (x - r.x - r.w / 2).abs() + (y - r.y - r.h / 2).abs() }).map(|k| (from[k], r.id, k))).min();
                match next {
                    Some((_, r, k)) => {
                        let at = ((k as i32 % w.floor.w) as f32 + 0.5, (k as i32 / w.floor.w) as f32 + 0.5);
                        let walk: Vec<bool> = w.floor.flags.iter().map(|g| g & SOLID != 0).collect();
                        to.flood(at.0, at.1, &walk, u16::MAX - 1);
                        been.push(r);
                        (goal, since) = (Some(at), 0.);
                    }
                    None => { been.clear(); wait = 1.; }
                }
            }
            if let Some(g) = goal {
                let p = &w.player;
                if (g.0 - p.x).hypot(g.1 - p.y) < 0.8 || since > 40. { (goal, wait) = (None, 3.); }
                else if let Some(n) = to.step(p.x, p.y, false) { let d = (n.0 - p.x).hypot(n.1 - p.y).max(0.01); (i.mx, i.my) = ((n.0 - p.x) / d * 0.6, (n.1 - p.y) / d * 0.6); }
            }
        }
        let lives = w.player.lives;
        w.step(&i);
        if let Some(m) = warden(&w) {
            if matches!(m.2, Mode::Chase | Mode::Windup) && told.seen.is_none() { (told.seen, told.sent) = (Some(w.time), before == Mode::Seek); }
            before = m.2;
            if w.floor.room_of(m.0, m.1) == begin && told.home.is_none() { told.home = Some(w.time); }
        }
        if w.events.iter().any(|e| e.kind == Ev::WardenSwing) && w.player.lives < lives {
            told.hurt.get_or_insert(w.time);
            told.blows += 1;
            if let Some(l) = last { told.quickest = told.quickest.min(w.time - l); }
            last = Some(w.time);
        }
        w.events.clear();
    }
    told.rooms = w.stats.rooms as i32;
    if w.phase == Phase::Lost { (told.over, told.by) = (Some(w.time), w.ended_by); }
    if w.phase == Phase::Lost && w.ended_by == "the Warden" { told.dead = Some(w.time); }
    told
}

/// Whoever stands still on the first floor, knowing nothing, has time to learn: it does not come early, and when it does it is not the end.
#[test]
fn the_first_floor_gives_a_newcomer_time() {
    for seed in (0..24u32).map(|k| if k == 0 { 39818 } else { k * 7919 + 5 }) {
        let told = newcomer(seed, Delver::ALL[0], false, 150.);
        assert!(told.home.is_none_or(|t| t > 90.), "seed {seed}: it is in the start room at {:?}", told.home);
        assert!(told.dead.is_none(), "seed {seed}: over at {:?}, first had at {:?}", told.dead, told.seen);
    }
}

/// Struck twice, or down to the last life, they see it turn away and are not struck again while it is gone. It does come back, and
/// further down it is what it always was.
#[test]
fn it_turns_away_on_the_first_floor_only() {
    for (delver, depth, cycle, turns) in [(Delver::ALL[0], 1, 0, true), (Delver::ALL[2], 1, 0, true), (Delver::ALL[4], 1, 0, true), (Delver::ALL[0], 2, 0, false), (Delver::ALL[0], 1, 1, false)] {
        let mut w = World::new(11, delver);
        (w.depth, w.cycle) = (depth, cycle);
        let begun = w.player.lives;
        let (x, y) = (w.player.x, w.player.y);
        w.mobs.retain(|m| m.kind == MobKind::Warden);
        let open = [(1.2, 0.), (-1.2, 0.), (0., 1.2), (0., -1.2)].into_iter().find(|d| w.floor.flags[w.floor.idx(x + d.0, y + d.1)] & SOLID == 0).unwrap();
        let beside = |w: &mut World| { let m = &mut w.mobs[0]; (m.x, m.y, m.px, m.py, m.face) = (x + open.0, y + open.1, x + open.0, y + open.1, (-open.1).atan2(-open.0)); };
        beside(&mut w);
        let (mut said, mut left) = (None, 0);
        for _ in 0..(20. / DT) as u32 {
            w.step(&Input::default());
            if said.is_none() && w.notice.starts_with("The Warden turns away") { (said, left) = (Some(w.time), w.player.lives); }
            if w.phase != Phase::Play { break; }
        }
        if turns {
            assert!(said.is_some() && left >= 1 && left < begun, "{delver:?}: {left} of {begun}");
            assert!(w.phase == Phase::Play && w.player.lives == left, "{delver:?}: struck again at once");
            // Met again later it strikes as it did.
            for _ in 0..(15. / DT) as u32 { w.step(&Input::default()); }
            beside(&mut w);
            for _ in 0..(10. / DT) as u32 { w.step(&Input::default()); if w.player.lives < left { break; } }
            assert!(w.player.lives < left, "{delver:?}: it never strikes again");
        } else { assert!(said.is_none() && w.phase == Phase::Lost, "floor {depth} lap {cycle}: it has gone soft"); }
    }
}

#[test]
#[ignore = "a count, to be read"]
fn how_soon_the_warden_comes() {
    for (what, walks) in [("stands still", false), ("walks slowly from room to room", true)] {
        let part: Vec<_> = (0..4u32).map(|t| std::thread::spawn(move || (t * 50..t * 50 + 50).map(|k| newcomer(if k == 0 { 39818 } else { k * 7919 + 5 }, Delver::ALL[0], walks, 300.)).collect::<Vec<Told>>())).collect();
        let all: Vec<Told> = part.into_iter().flat_map(|t| t.join().unwrap()).collect();
        println!("NEW {what}: 39818 {:?}", all[0]);
        for (name, f) in [("sees", (|t: &Told| t.seen) as fn(&Told) -> Option<f32>), ("hurts", |t| t.hurt), ("ends it", |t| t.dead), ("over, by anything", |t| t.over), ("in the start room", |t| t.home)] {
            let mut v: Vec<f32> = all.iter().filter_map(f).collect();
            v.sort_by(f32::total_cmp);
            let by = |s: f32| v.iter().filter(|t| **t <= s).count();
            println!("NEW   {name:<18} within 30 s {:>3}, 60 s {:>3}, 90 s {:>3}, 120 s {:>3}, 180 s {:>3}, 300 s {:>3} of 200; soonest {:.0} s, median of those {:.0} s", by(30.), by(60.), by(90.), by(120.), by(180.), by(300.), v.first().unwrap_or(&0.), v.get(v.len() / 2).unwrap_or(&0.));
        }
        println!("NEW   first had them after hearing something {}, walking about {}; rooms seen {:.1} on average", all.iter().filter(|t| t.seen.is_some() && t.sent).count(), all.iter().filter(|t| t.seen.is_some() && !t.sent).count(), all.iter().map(|t| t.rooms).sum::<i32>() as f32 / 200.);
        let mut by = std::collections::BTreeMap::new();
        for t in all.iter().filter(|t| t.over.is_some()) { *by.entry(t.by).or_insert(0) += 1; }
        println!("NEW   ended by {by:?}");
        let mut off: Vec<f32> = all.iter().map(|t| t.off).collect();
        off.sort_by(f32::total_cmp);
        println!("NEW   it begins {} to {} steps off, median {}; quickest two blows {:.1} s apart", off[0], off[199], off[100], all.iter().map(|t| t.quickest).fold(f32::MAX, f32::min));
    }
}
