//! What the Warden does to somebody who does not know yet what it is.

use gem_core::nav::Field;
use gem_core::map::{MobKind, SOLID};
use gem_core::tuning::DT;
use gem_core::*;

/// Somebody who does nothing about it: when the Warden first had them, first hurt them and ended it, and when it was first in the start room.
#[derive(Clone, Debug, Default)]
struct Told { seen: Option<f32>, hurt: Option<f32>, dead: Option<f32>, home: Option<f32>, blows: usize, quickest: f32, off: f32, sent: bool, rooms: i32, over: Option<f32>, by: &'static str, bones: Option<Bones>, woke: usize, spikes: Option<Spiked>, /// How often loose pieces got up as a Husk.
    rose: usize, /// What the Warden was on its way to, or that it was only walking about, when it last found them.
    brought: String, /// Calls that were given, and how often one turned the Warden round.
    calls: usize, heeded: usize }

/// The first spikes that hurt them: when, for how long those had been in front of them and in the light by then, how far off they
/// first were, and whether they were backing off just then.
#[derive(Clone, Copy, Debug, Default)]
struct Spiked { at: f32, seen: f32, from: f32, backing: bool, /// A flagstone that fell, and not spikes that came up.
    flag: bool }

/// The first Bonehand that woke: when, how far off, on what of theirs, whether it had been in front of them asleep and for how
/// long, and in sight as it got up; the first blow after that, how many were up by then, and how near one came within 20 s.
#[derive(Clone, Copy, Debug, Default)]
struct Bones { at: f32, off: f32, steps: u16, step: bool, lain: f32, front: bool, clear: bool, blow: Option<f32>, up: usize, over: Option<f32>, /// What else was to be heard in that step and the one before.
    with: [Option<Ev>; 5] }

/// What somebody does who knows nothing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Does { Stands, /// From room to room at a stroll, whatever comes.
    Walks, /// The same, but back the way they came at a walk while a Bonehand they can hear or see is up.
    BacksOff, /// And goes round spikes and dart plates once they have been in front of it in the light for half a second.
    Minds, /// And keeps two steps off a Bonehand it has seen asleep, if there is a way.
    Tiptoes }

/// The way to `at` round what is shunned, or straight if there is none.
fn route(w: &World, to: &mut Field, at: (f32, f32), shun: &std::collections::BTreeSet<usize>) {
    let mut walk: Vec<bool> = w.floor.flags.iter().map(|g| g & SOLID != 0).collect();
    let plain = walk.clone();
    for &k in shun { walk[k] = true; }
    to.flood(at.0, at.1, &walk, u16::MAX - 1);
    if to.step(w.player.x, w.player.y, false).is_none() { to.flood(at.0, at.1, &plain, u16::MAX - 1); }
}

/// Stands where the run begins, or goes slowly from room to room, the nearest first, and looks round in each.
fn newcomer(seed: u32, delver: Delver, does: Does, seconds: f32) -> Told {
    let (walks, backs, minds) = (does != Does::Stands, !matches!(does, Does::Stands | Does::Walks), matches!(does, Does::Minds | Does::Tiptoes));
    let mut w = World::new(seed, delver);
    let warden = |w: &World| w.mobs.iter().find(|m| m.kind == MobKind::Warden && !m.gone && m.mode != Mode::Dead).map(|m| (m.x, m.y, m.mode));
    let mut told = Told { quickest: f32::MAX, ..Told::default() };
    let begin = w.floor.room_of(w.player.x, w.player.y);
    if let Some(m) = warden(&w) { told.off = w.floor.steps(w.floor.start)[w.floor.idx(m.0, m.1)] as f32; }
    let (mut to, mut goal, mut wait, mut been, mut last) = (Field::new(&w.floor), None, 3., vec![begin as usize], None::<f32>);
    let (mut since, mut before) = (0., Mode::Wander);
    let (mut trail, mut quiet, mut lain) = (vec![(w.player.x, w.player.y)], f32::MAX, 0.);
    let mut heard: Vec<Ev> = vec![];
    // Where things happened in the step before, and what it was that the Warden is on its way to.
    let (mut places, mut lure, mut aim) = (Vec::<(Ev, f32, f32)>::new(), String::new(), (0f32, 0f32));
    // Tiles it would rather not tread on, by what it has seen.
    let mut shun = std::collections::BTreeSet::<usize>::new();
    let mut beds = std::collections::BTreeMap::<u32, f32>::new();
    let mut laid = std::collections::BTreeMap::<usize, (f32, f32)>::new();
    let awake = |m: &Mob| m.kind == MobKind::Bonehand && !m.gone && !matches!(m.mode, Mode::Sleep | Mode::Idle | Mode::Dead);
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
                        route(&w, &mut to, at, &shun);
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
        let at = (w.player.x, w.player.y);
        let near = |m: &Mob| (m.x - at.0).hypot(m.y - at.1);
        quiet += DT;
        if w.mobs.iter().any(|m| awake(m) && near(m) < 14.) { quiet = 0.; }
        if backs && quiet < 2. {
            while trail.len() > 1 && (trail[trail.len() - 1].0 - at.0).hypot(trail[trail.len() - 1].1 - at.1) < 0.4 { trail.pop(); }
            let to = trail[trail.len() - 1];
            let d = (to.0 - at.0).hypot(to.1 - at.1);
            (i.mx, i.my) = if d > 0.3 { ((to.0 - at.0) / d, (to.1 - at.1) / d) } else { (0., 0.) };
            // Afterwards they go on, to wherever is nearest then.
            (goal, wait) = (None, 1.);
        } else if trail.last().is_none_or(|l| (l.0 - at.0).hypot(l.1 - at.1) > 0.6) { trail.push(at); }
        let ahead = |w: &World, m: &Mob| { let gap = ((m.y - at.1).atan2(m.x - at.0) - w.player.face + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; gap.abs() < 0.8 };
        let open = |w: &World, m: &Mob| gem_core::nav::clear(&w.floor, at.0, at.1, m.x, m.y, false) && near(m) < w.player.sees;
        if told.bones.is_none() && w.mobs.iter().any(|m| m.kind == MobKind::Bonehand && m.mode == Mode::Sleep && open(&w, m) && ahead(&w, m)) { lain += DT; }
        let knew = shun.len();
        let front = |w: &World, x: f32, y: f32| { let d = (x - at.0).hypot(y - at.1); let gap = ((y - at.1).atan2(x - at.0) - w.player.face + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; (d < w.player.sees && gap.abs() < 0.8 && gem_core::nav::clear(&w.floor, at.0, at.1, x, y, false)).then_some(d) };
        for t in w.floor.things.iter().filter(|t| matches!(t.kind, gem_core::map::ThingKind::Spikes | gem_core::map::ThingKind::Dart) && !t.gone) {
            if let Some(d) = front(&w, t.x, t.y) { let l = laid.entry(t.id).or_insert((0., d)); l.0 += DT; if minds && l.0 > 0.5 { shun.insert(w.floor.idx(t.x, t.y)); } }
        }
        if does == Does::Tiptoes { for m in w.mobs.iter().filter(|m| m.kind == MobKind::Bonehand && m.mode == Mode::Sleep) { if front(&w, m.x, m.y).is_some() {
            let l = beds.entry(m.id).or_insert(0.);
            *l += DT;
            if *l > 0.5 && *l - DT <= 0.5 { let s = w.floor.steps((m.x, m.y)); shun.extend((0..s.len()).filter(|&k| s[k] < 2)); }
        } } }
        if shun.len() > knew && let Some(g) = goal { route(&w, &mut to, g, &shun); }
        let lives = w.player.lives;
        w.step(&i);
        if told.spikes.is_none() && w.player.lives < lives && matches!(w.floor.things.iter().filter(|t| gem_core::map::is_trap(t.kind) && t.state == 2).map(|t| ((t.x - at.0).hypot(t.y - at.1), t.kind)).min_by(|a, b| a.0.total_cmp(&b.0)), Some((d, gem_core::map::ThingKind::Spikes | gem_core::map::ThingKind::Flag)) if d < 0.9) && !w.events.iter().any(|e| matches!(e.kind, Ev::BoneSwing | Ev::WardenSwing)) {
            let flag = w.floor.things.iter().any(|t| t.kind == gem_core::map::ThingKind::Flag && t.state == 2 && (t.x - at.0).hypot(t.y - at.1) < 0.9);
            let by = w.floor.things.iter().filter(|t| t.kind == gem_core::map::ThingKind::Spikes).min_by(|a, b| (a.x - at.0).hypot(a.y - at.1).total_cmp(&(b.x - at.0).hypot(b.y - at.1))).map(|t| t.id);
            let (seen, from) = by.and_then(|id| laid.get(&id).copied()).unwrap_or_default();
            told.spikes = Some(Spiked { at: w.time, seen, from, backing: backs && quiet < 2., flag });
        }
        if w.mobs.len() > 300 {
            let last = w.mobs.last().unwrap();
            let there: Vec<_> = w.floor.things.iter().filter(|t| (t.x - last.x).hypot(t.y - last.y) < 1.5).map(|t| (t.kind, t.state, t.on, t.t)).collect();
            println!("CROWD seed {seed} {does:?} at {:.1} s: {} creatures, the last a {:?} at {:.1} {:.1}; there {there:?}; pools {:?}; {} grains; in this step {:?}", w.time, w.mobs.len(), last.kind, last.x, last.y, w.pools.at(last.x, last.y), w.grains.len(), w.events.iter().filter(|e| (e.x - last.x).hypot(e.y - last.y) < 2.).map(|e| e.kind).take(12).collect::<Vec<_>>());
            break;
        }
        told.calls += w.events.iter().filter(|e| format!("{:?}", e.kind) == "Calls" && e.n >= 1.).count();
        told.rose += w.events.iter().filter(|e| e.kind == Ev::HuskRise).count();
        told.woke += w.events.iter().filter(|e| e.kind == Ev::BoneRise).count();
        if told.bones.is_none() && let Some(e) = w.events.iter().find(|e| e.kind == Ev::BoneRise) {
            let steps = w.floor.steps(at)[w.floor.idx(e.x, e.y)];
            let mut with = [None; 5];
            let mut all = heard.clone();
            for e in &w.events { if e.kind != Ev::BoneRise && !all.contains(&e.kind) { all.push(e.kind); } }
            for (to, k) in with.iter_mut().zip(all) { *to = Some(k); }
            let step = w.events.iter().any(|e| matches!(e.kind, Ev::Step | Ev::Splash));
            let (off, clear, front) = w.mobs.iter().find(|m| m.kind == MobKind::Bonehand && m.x == e.x && m.y == e.y).map_or((0., false, false), |m| (near(m), open(&w, m), ahead(&w, m)));
            told.bones = Some(Bones { at: w.time, off, steps, step, lain, front, clear, with, ..Bones::default() });
        }
        if let Some(b) = &mut told.bones {
            if b.blow.is_none() { b.up = b.up.max(w.mobs.iter().filter(|m| awake(m)).count()); }
            if b.blow.is_none() && w.player.lives < lives && w.events.iter().any(|e| e.kind == Ev::BoneSwing) { b.blow = Some(w.time - b.at); }
            if w.phase == Phase::Lost && w.ended_by == "a Bonehand" { b.over = Some(w.time - b.at); }
        }
        if let Some(m) = w.mobs.iter().find(|m| m.kind == MobKind::Warden && !m.gone && m.mode != Mode::Dead) {
            if m.mode == Mode::Seek && (m.tx, m.ty) != aim {
                aim = (m.tx, m.ty);
                let by: std::collections::BTreeSet<String> = places.iter().copied().chain(w.events.iter().map(|e| (e.kind, e.x, e.y))).filter(|p| (p.1 - aim.0).hypot(p.2 - aim.1) < 0.3).map(|p| format!("{:?}", p.0)).collect();
                lure = if by.contains("Calls") { told.heeded += 1; "a call".into() } else if before == Mode::Chase { "where it had last had them".into() }
                    else if by.is_empty() && w.alarm >= gem_core::tuning::ALARM_HUNTS && (aim.0 - w.player.px).hypot(aim.1 - w.player.py) < 0.3 { "the alarm of the floor".into() } else if by.is_empty() { "something unnamed".into() } else { by.into_iter().collect::<Vec<_>>().join("+") };
            }
            if m.mode == Mode::Chase && before != Mode::Chase && !matches!(before, Mode::Windup | Mode::Attack | Mode::Stagger) { told.brought = if before == Mode::Seek { lure.clone() } else { "walking about".into() }; }
        }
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
        places = w.events.iter().map(|e| (e.kind, e.x, e.y)).collect();
        heard = w.events.drain(..).map(|e| e.kind).collect();
    }
    told.rooms = w.stats.rooms;
    if w.phase == Phase::Lost && w.ended_by == "the floor's own spikes" && w.floor.things.iter().any(|t| t.kind == gem_core::map::ThingKind::Flag && t.state == 2 && (t.x - w.player.x).hypot(t.y - w.player.y) < 0.9) { w.ended_by = "a fallen flagstone"; }
    if w.phase == Phase::Lost { (told.over, told.by) = (Some(w.time), w.ended_by); }
    if w.phase == Phase::Lost && w.ended_by == "the Warden" { told.dead = Some(w.time); }
    told
}

/// Whoever stands still on the first floor, knowing nothing, has time to learn: it does not come early, and when it does it is not the end.
#[test]
fn the_first_floor_gives_a_newcomer_time() {
    for seed in std::iter::once(39818).chain(gem_asked::among(1..24).map(|k| k * 7919 + 5)) {
        let told = newcomer(seed, Delver::ALL[0], Does::Stands, 150.);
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
    for (what, does) in [("stands still", Does::Stands), ("walks slowly from room to room", Does::Walks), ("the same, and backs off from a Bonehand", Does::BacksOff), ("and goes round traps it has seen", Does::Minds), ("and round Bonehands it has seen asleep", Does::Tiptoes)] {
        if std::env::var("DOES").is_ok_and(|d| !d.split(',').any(|d| d == format!("{does:?}"))) { continue; }
        let part: Vec<_> = (0..4u32).map(|t| std::thread::spawn(move || (t * 50..t * 50 + 50).map(|k| newcomer(if k == 0 { 39818 } else { k * 7919 + 5 }, Delver::ALL[0], does, 300.)).collect::<Vec<Told>>())).collect();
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
        let mut brought = std::collections::BTreeMap::new();
        for t in all.iter().filter(|t| t.by == "the Warden") { *brought.entry(t.brought.as_str()).or_insert(0) += 1; }
        println!("NEW   calls given {}, heeded by the Warden {}", all.iter().map(|t| t.calls).sum::<usize>(), all.iter().map(|t| t.heeded).sum::<usize>());
        println!("NEW   those the Warden ended, by what had brought it: {brought:?}");
        // How many are still there to be found: a longer life alone gives it more of them.
        let slices: Vec<String> = [(0., 60.), (60., 120.), (120., 180.), (180., 240.), (240., 300.)].iter().map(|&(a, b)| {
            let lived: f32 = all.iter().map(|t| (t.over.unwrap_or(300.).min(b) - a).max(0.)).sum::<f32>() / 60.;
            let ended = all.iter().filter(|t| t.by == "the Warden" && t.over.is_some_and(|o| o >= a && o < b)).count();
            format!("{a:.0}-{b:.0} s {ended} in {lived:.0} minutes lived ({:.2})", ended as f32 / lived.max(0.01))
        }).collect();
        println!("NEW   the Warden's, by time: {}", slices.join(", "));
        let bones: Vec<Bones> = all.iter().filter_map(|t| t.bones).collect();
        let n = |f: fn(&Bones) -> bool| bones.iter().filter(|b| f(b)).count();
        let mid = |f: fn(&Bones) -> Option<f32>| { let mut v: Vec<f32> = bones.iter().filter_map(f).collect(); v.sort_by(f32::total_cmp); (v.get(v.len() / 4).copied().unwrap_or(0.), v.get(v.len() / 2).copied().unwrap_or(0.), v.get(v.len() * 3 / 4).copied().unwrap_or(0.)) };
        println!("NEW   a Bonehand woke in {} runs, {} times in all; at {:?} s, {:?} off", bones.len(), all.iter().map(|t| t.woke).sum::<usize>(), mid(|b| Some(b.at)), mid(|b| Some(b.off)));
        println!("NEW     on a step of theirs {}; within 2 steps {}; had lain before them in the light {} (over 1 s {}); in sight as it rose {}, and in front {}", n(|b| b.step), n(|b| b.steps <= 2), n(|b| b.lain > 0.), n(|b| b.lain > 1.), n(|b| b.clear), n(|b| b.clear && b.front));
        let mut rose: Vec<usize> = all.iter().map(|t| t.rose).collect();
        rose.sort();
        println!("NEW     Husks got up {} times in all, in {} runs; the most in one {:?}", rose.iter().sum::<usize>(), rose.iter().filter(|n| **n > 0).count(), &rose[194..]);
        let spikes: Vec<Spiked> = all.iter().filter_map(|t| t.spikes).collect();
        let m = |f: fn(&Spiked) -> bool| spikes.iter().filter(|s| f(s)).count();
        println!("NEW     spikes hurt {} runs: had been in front of them in the light for no time {}, over 0.5 s {}, over 2 s {}; first seen from under 2 tiles {}; while backing off {}; on a fallen flagstone {}", spikes.len(), m(|s| s.seen == 0.), m(|s| s.seen > 0.5), m(|s| s.seen > 2.), m(|s| s.seen > 0. && s.from < 2.), m(|s| s.backing), m(|s| s.flag));
        let mut with = std::collections::BTreeMap::new();
        for b in &bones { *with.entry(format!("{:?}", b.with.iter().flatten().collect::<Vec<_>>())).or_insert(0) += 1; }
        println!("NEW     together with {with:?}");
        println!("NEW     struck within 2 s {}, 5 s {}, 10 s {}, 20 s {}, ever {}; quarters {:?} s; up by then {:?}; over within 10 s {}, 20 s {}, ever {}", n(|b| b.blow.is_some_and(|t| t < 2.)), n(|b| b.blow.is_some_and(|t| t < 5.)), n(|b| b.blow.is_some_and(|t| t < 10.)), n(|b| b.blow.is_some_and(|t| t < 20.)), n(|b| b.blow.is_some()), mid(|b| b.blow), mid(|b| Some(b.up as f32)), n(|b| b.over.is_some_and(|t| t < 10.)), n(|b| b.over.is_some_and(|t| t < 20.)), n(|b| b.over.is_some()));
        let mut off: Vec<f32> = all.iter().map(|t| t.off).collect();
        off.sort_by(f32::total_cmp);
        println!("NEW   it begins {} to {} steps off, median {}; quickest two blows {:.1} s apart", off[0], off[199], off[100], all.iter().map(|t| t.quickest).fold(f32::MAX, f32::min));
    }
}

/// How the first room they sleep in is laid out.
#[test]
#[ignore = "a count, to be read"]
fn where_the_first_bonehands_lie() {
    let (mut near, mut lots, mut door, mut size, mut way, mut seen) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    let (mut past, mut round, mut one, mut asked) = (0, 0, 0, 0);
    for k in 0..200u32 {
        let w = World::new(if k == 0 { 39818 } else { k * 7919 + 5 }, Delver::ALL[0]);
        let f = &w.floor;
        let from = f.steps(f.start);
        let beds: Vec<&Mob> = w.mobs.iter().filter(|m| m.kind == MobKind::Bonehand).collect();
        let Some(first) = beds.iter().min_by_key(|m| from[f.idx(m.x, m.y)]) else { continue };
        let room = f.room_of(first.x, first.y);
        near.push(from[f.idx(first.x, first.y)] as f32);
        lots.push(beds.iter().filter(|m| f.room_of(m.x, m.y) == room).count() as f32);
        size.push(f.room_at.iter().filter(|r| **r as i32 == room as i32).count() as f32);
        // Ways in and out: tiles of the room that can be walked on beside one that can be and is not of it.
        let ways: Vec<(f32, f32)> = (0..f.tiles.len()).filter(|&i| f.room_at[i] as i32 == room as i32 && f.flags[i] & SOLID == 0).filter(|&i| [1, -1, f.w, -f.w].iter().any(|d| { let j = (i as i32 + d) as usize; f.room_at[j] as i32 != room as i32 && from[j] < u16::MAX })).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).collect();
        let to_bed = |x: f32, y: f32| { let s = f.steps((x, y)); beds.iter().filter(|m| f.room_of(m.x, m.y) == room).map(|m| s[f.idx(m.x, m.y)]).min().unwrap() as f32 };
        if let Some(e) = ways.iter().min_by_key(|e| from[f.idx(e.0, e.1)]) { door.push(to_bed(e.0, e.1)); seen.push(beds.iter().any(|m| f.room_of(m.x, m.y) == room && gem_core::nav::clear(f, e.0, e.1, m.x, m.y, false)) as u8 as f32); }
        // The shortest way through, from every way in to every other: how near it goes by a bed.
        let mut least = f32::MAX;
        for a in &ways { let s = f.steps(*a); for b in &ways { let all = s[f.idx(b.0, b.1)]; if all < 3 || all == u16::MAX { continue; } let back = f.steps(*b); for i in 0..s.len() { if s[i] < u16::MAX && back[i] < u16::MAX && s[i] + back[i] == all { least = least.min(to_bed((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)); } } } }
        if least < f32::MAX { way.push(least); }
        // From the way in that is nearest the start to every other way out: whether one of the shortest ways, or one up to six
        // steps longer, keeps two steps or more off every bed, which is further than a walk is heard.
        if let Some(a) = ways.iter().min_by_key(|e| from[f.idx(e.0, e.1)]) {
            let off: Vec<_> = beds.iter().filter(|m| f.room_of(m.x, m.y) == room).map(|m| f.steps((m.x, m.y))).collect();
            let s = f.steps(*a);
            let mut clear = vec![u16::MAX; s.len()];
            let mut next = std::collections::VecDeque::from([f.idx(a.0, a.1)]);
            clear[next[0]] = 0;
            while let Some(i) = next.pop_front() { for d in [1, -1, f.w, -f.w] { let j = (i as i32 + d) as usize; if j < s.len() && s[j] < u16::MAX && clear[j] == u16::MAX && off.iter().all(|o| o[j] >= 2) { clear[j] = clear[i] + 1; next.push_back(j); } } }
            let outs: Vec<usize> = ways.iter().map(|b| f.idx(b.0, b.1)).filter(|&b| s[b] >= 3 && s[b] < u16::MAX).collect();
            if !outs.is_empty() {
                asked += 1;
                past += outs.iter().all(|&b| clear[b] == s[b]) as i32;
                one += outs.iter().any(|&b| clear[b] == s[b]) as i32;
                round += outs.iter().all(|&b| clear[b] != u16::MAX && clear[b] <= s[b] + 6) as i32;
            }
        }
    }
    println!("LIE of {asked} such rooms with a way through, a shortest way keeps off every bed: to every way out {past}, to one at least {one}; to every one by a way up to six steps longer {round}");
    for (what, mut v) in [("steps from the start to the nearest", near), ("in that room", lots), ("steps from the way in to the nearest", door), ("steps from a shortest way through", way), ("tiles in the room", size), ("one is in sight from the way in", seen)] {
        v.sort_by(f32::total_cmp);
        println!("LIE {what:<38} least {}, quarters {} {} {}, most {}; mean {:.2}; of {}", v[0], v[v.len() / 4], v[v.len() / 2], v[v.len() * 3 / 4], v[v.len() - 1], v.iter().sum::<f32>() / v.len() as f32, v.len());
    }
}

/// The alarm somebody raises about you is the Warden's to hear, and wakes nobody else.
#[test]
fn the_alarm_calls_the_warden_and_not_the_beds() {
    for depth in [1, 2] {
        let mut w = World::new(11, Delver::ALL[0]);
        w.depth = depth;
        let (from, room) = (w.floor.steps(w.floor.start), w.floor.room_of(w.player.x, w.player.y));
        let middle = |k: usize| ((k as i32 % w.floor.w) as f32 + 0.5, (k as i32 / w.floor.w) as f32 + 0.5);
        // In the same room, so that no shut door is between, with nothing in the way of whoever runs there, and as far off in it as can be.
        let p = &w.player;
        let straight = |at: (f32, f32)| (-1..=1).all(|k| { let (dx, dy) = (at.0 - p.x, at.1 - p.y); let o = k as f32 * tuning::PLAYER_R / dx.hypot(dy).max(0.1); nav::clear(&w.floor, p.x - dy * o, p.y + dx * o, at.0 - dy * o, at.1 + dx * o, true) });
        let (steps, at) = (0..from.len()).filter(|&k| from[k] < u16::MAX && w.floor.room_at[k] as i32 == room as i32 && straight(middle(k))).map(|k| (from[k], middle(k))).max_by_key(|k| k.0).unwrap();
        let mut bed = w.mobs.iter().find(|m| m.kind == MobKind::Bonehand).unwrap().clone();
        let mut moth = w.mobs.iter().find(|m| m.kind == MobKind::Moth).unwrap().clone();
        (bed.x, bed.y, bed.px, bed.py) = (at.0, at.1, at.0, at.1);
        (moth.x, moth.y, moth.px, moth.py) = (w.player.x + 0.6, w.player.y, w.player.x + 0.6, w.player.y);
        w.mobs.clear();
        w.mobs.extend([bed, moth]);
        let go = |w: &mut World, i: &Input, s: f32| { let (mut sat, mut woke) = (None, None); for _ in 0..(s / DT) as u32 { w.player.lives = 9; w.step(i); for e in &w.events { match e.kind { Ev::MothSettles => { sat.get_or_insert(w.time); } Ev::BoneRise => { woke.get_or_insert(w.time); } _ => {} } } w.events.clear(); } (sat, woke) };
        w.step(&Input { lamp: !w.player.lamp_up, ..Input::default() });
        let (sat, woke) = go(&mut w, &Input::default(), 20.);
        println!("ALARM floor {depth}: a bed {steps} steps off; the moth sat down at {sat:?}, the bed woke at {woke:?}");
        assert!(sat.is_some(), "the moth never came to the lamp");
        assert!(woke.is_none(), "floor {depth}: the alarm woke a bed at {woke:?}");
        // It is not deaf: somebody running about does wake it.
        let toward = ((at.0 - w.player.x) / 9., (at.1 - w.player.y) / 9.);
        let (_, woke) = go(&mut w, &Input { mx: toward.0.clamp(-1., 1.), my: toward.1.clamp(-1., 1.), sprint: true, ..Input::default() }, 4.);
        assert!(woke.is_some(), "floor {depth}: nothing wakes it");
    }
}
