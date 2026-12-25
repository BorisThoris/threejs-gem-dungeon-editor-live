//! How good a finished floor is, in numbers: used to choose between candidates, and by the tests to hold a line.

use gem_matter::same::Alike;
use super::dress::{lit, plain};
use super::mission::distances;
use crate::map::{Floor, MobKind, Room, RoomKind, SOLID, ThingKind};
use crate::nav::clear;
use crate::tuning::SPARE_GEMS;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics {
    pub rooms: usize, /// Independent loops in the graph of rooms.
    pub loops: i32, /// Rooms from the way in to the stair, the short way and by a way that shares no passage with it (0 if none).
    pub short: i32, pub long: i32, /// Steps from the way in to the stair.
    pub walk: i32, /// Rooms with one door, the stair aside.
    pub dead_ends: i32, /// Rooms with two doors that a chase can be led round.
    pub looped: f32, /// Free gems on the short way, and the most any one room holds.
    pub sweep: i32, pub richest: i32, /// Rooms holding a free gem.
    pub branches: i32, /// Share of doorways from which something worth wanting can be seen.
    pub sight: f32, /// Things to hide behind, per hundred tiles of floor.
    pub cover: f32, /// Share of the floor that is lit; share of the darkest way to the stair that is.
    pub lit: f32, pub exposed: f32, /// Share of plain rooms with something in the middle to run round.
    pub orbit: f32, /// The longest stretch of passage without a bend, in tiles.
    pub drag: i32,
}

pub fn measure(f: &Floor) -> Metrics {
    use ThingKind::*;
    let n = f.rooms.len();
    let links: Vec<Vec<usize>> = f.rooms.iter().map(|r| r.links.clone()).collect();
    let from = distances(&links, 0);
    let known = (0..n).filter(|&r| from[r] >= 0).count() as i32;
    let edges = links.iter().map(Vec::len).sum::<usize>() as i32 / 2;

    // The other way round: cut every passage of one shortest way and see what is left. A stair with one door counts from the room before it.
    let end = if links[f.exit_room].len() == 1 { links[f.exit_room][0] } else { f.exit_room };
    let (mut cut, mut at, mut way) = (links.clone(), end, vec![end]);
    while at != 0 {
        let Some(&prev) = links[at].iter().find(|&&p| from[p] == from[at] - 1) else { break };
        cut[at].retain(|&x| x != prev);
        cut[prev].retain(|&x| x != at);
        at = prev;
        way.push(at);
    }
    let tail = (end != f.exit_room) as i32;
    let other = distances(&cut, 0)[end];
    let bridge = |a: usize, b: usize| { let mut l = links.clone(); l[a].retain(|&x| x != b); l[b].retain(|&x| x != a); distances(&l, a)[b] < 0 };
    let multi: Vec<usize> = (0..n).filter(|&r| links[r].len() > 1).collect();
    let looped = multi.iter().filter(|&&r| links[r].iter().filter(|&&o| !bridge(r, o)).count() > 1).count();

    let mut held = vec![0; n];
    for t in f.things.iter().filter(|t| t.kind == Gem && !matches!(f.rooms[t.room].kind, RoomKind::Vault | RoomKind::Secret)) { held[t.room] += 1; }

    let want: Vec<(f32, f32, usize)> = f.things.iter().filter(|t| matches!(t.kind, Gem | Chest | Key | Stairs | Font | Plinth | Lectern | Stand)).map(|t| (t.x + if t.kind == Stairs { t.out().0 * 0.4 } else { 0. }, t.y + if t.kind == Stairs { t.out().1 * 0.4 } else { 0. }, t.room)).collect();
    let doors: Vec<_> = f.doors.iter().filter(|d| plain(d.kind)).collect();
    let seen = doors.iter().filter(|d| {
        let (c, r) = (d.center(), &f.rooms[d.room]);
        let (dx, dy): (f32, f32) = if d.across { (if d.x < r.x { 1. } else { -1. }, 0.) } else { (0., if d.y < r.y { 1. } else { -1. }) };
        let eye = (c.0 + dx + dy.abs() * 0.4, c.1 + dy + dx.abs() * 0.4);
        want.iter().any(|w| w.2 == d.room && clear(f, eye.0, eye.1, w.0, w.1, true))
    }).count();

    let light = lit(f);
    let open = f.tiles.iter().filter(|t| t.open()).count().max(1) as f32;
    let cover = f.things.iter().filter(|t| matches!(t.kind, Pillar | Statue | Barrel | Crate)).count() as f32;
    // The darkest way to the stair, and how much of it is lit all the same.
    let w = f.w as usize;
    let reach = f.reachable(false);
    let mut cost = vec![(i32::MAX, i32::MAX); f.tiles.len()];
    let (s, e) = (f.idx(f.start.0, f.start.1), f.idx(f.exit.0, f.exit.1));
    cost[s] = (0, 0);
    let mut q = VecDeque::from([s]);
    while let Some(i) = q.pop_front() {
        for j in [i + 1, i - 1, i + w, i - w] {
            if !reach[j] { continue; }
            let c = (cost[i].0 + light[j] as i32, cost[i].1 + 1);
            if c < cost[j] && (c.0 < cost[j].0 || cost[j].0 == i32::MAX) { cost[j] = c; if light[j] { q.push_back(j) } else { q.push_front(j) } }
        }
    }
    let straight = |step: usize| {
        let mut run = vec![0i32; f.tiles.len()];
        for i in step..f.tiles.len() { if f.tiles[i].open() && f.room_at[i] < 0 { run[i] = run[i - step] + 1; } }
        run.into_iter().max().unwrap_or(0)
    };
    let drag = straight(1).larger(straight(w));
    let plain_rooms = || f.rooms.iter().filter(|r| matches!(r.kind, RoomKind::Normal | RoomKind::Treasure));
    let orbit = plain_rooms().filter(|r| island(f, r)).count() as f32 / plain_rooms().count().max(1) as f32;
    let walk = f.steps(f.start)[e] as i32;
    Metrics {
        rooms: n, loops: edges - known + 1, short: from[f.exit_room], long: if other < 0 { 0 } else { other + tail }, walk,
        dead_ends: (1..n).filter(|&r| links[r].len() == 1 && r != f.exit_room).count() as i32,
        looped: looped as f32 / multi.len().max(1) as f32,
        sweep: way.iter().map(|&r| held[r]).sum(), richest: held.iter().copied().max().unwrap_or(0), branches: held.iter().filter(|&&h| h > 0).count() as i32,
        sight: seen as f32 / doors.len().max(1) as f32, cover: cover * 100. / open, lit: light.iter().filter(|&&l| l).count() as f32 / open,
        exposed: cost[e].0 as f32 / cost[e].1.max(1) as f32, orbit, drag,
    }
}

/// Is there something solid in here that touches no wall, with ground to run all the way round it?
fn island(f: &Floor, r: &Room) -> bool {
    let i = |x: i32, y: i32| (y * f.w + x) as usize;
    let free = |x: i32, y: i32| f.room_at[i(x, y)] == r.id as i16 && f.flags[i(x, y)] & SOLID == 0;
    let mut seen = vec![false; (r.w * r.h) as usize];
    for y0 in 0..r.h { for x0 in 0..r.w {
        if free(r.x + x0, r.y + y0) || seen[(y0 * r.w + x0) as usize] { continue; }
        seen[(y0 * r.w + x0) as usize] = true;
        let (mut q, mut loose) = (vec![(x0, y0)], true);
        while let Some((x, y)) = q.pop() { for dy in -1..=1 { for dx in -1..=1 {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= r.w || ny >= r.h { loose = false; continue; }
            let k = (ny * r.w + nx) as usize;
            if !seen[k] && !free(r.x + nx, r.y + ny) { seen[k] = true; q.push((nx, ny)); }
        } } }
        if loose { return true; }
    } }
    false
}

/// Not broken, but not worth playing either: what no floor is let out with, however it scores.
pub fn dull(f: &Floor, m: &Metrics) -> bool {
    let room = |k| f.things.iter().find(|t| t.kind == k).map(|t| t.room);
    let beside = f.rooms.iter().any(|r| r.kind == RoomKind::Vault && room(ThingKind::Key).is_some_and(|k| r.links.contains(&k)));
    let bones: Vec<usize> = f.spawns.iter().filter(|s| s.kind == MobKind::Bonehand).map(|s| s.room).collect();
    m.loops < 1 || m.looped < 0.99 || m.long < m.short || m.short < 3 || m.walk < 30 || m.dead_ends > 4 || m.drag > 40
        || m.sweep >= f.toll || beside && m.rooms >= 12
        || bones.len() < [4, 6, 9][f.depth.clamp(1, 3) as usize - 1] || bones.iter().any(|a| bones.iter().filter(|b| *b == a).count() < 2)
        || f.depth > 1 && !f.spawns.iter().any(|s| s.kind == MobKind::Sentry) || f.spawns.iter().any(|s| Some(s.room) == room(ThingKind::Shopkeeper))
        || !f.ground.iter().any(|&g| g > 0.) || !f.ground.iter().any(|&g| g < 0.)
}

/// Higher is better; a floor that does everything asked of it scores about 22.
pub fn rate(f: &Floor, m: &Metrics) -> f32 {
    let near = |v: f32, want: f32, slack: f32| (1. - (v - want).abs() / slack).larger(-1.);
    let d = f.depth.min(3) as usize - 1;
    let eyes = f.spawns.iter().filter(|s| s.kind == MobKind::Sentry).count() as f32;
    2.5 * (m.loops as f32).smaller(2. + d as f32) / (2. + d as f32)
        + 1.0 * (m.long - m.short).clamp(-2, 3) as f32
        + 3. * near(m.walk as f32, [75., 100., 130.][d], 60.)
        + 3. * m.sight + 2. * m.looped
        + 2. * near(m.cover, 5.5, 5.) + 3. * near(m.lit, [0.5, 0.4, 0.3][d], 0.25) + 2. * (1. - m.exposed)
        + 1.5 * m.branches as f32 / (f.toll + SPARE_GEMS) as f32
        - 9. * (m.sweep - f.toll + 1).max(0) as f32 - (m.dead_ends - 3).max(0) as f32 - (m.richest - 2).max(0) as f32
        + 2. * m.orbit - 0.2 * (m.drag - 12).max(0) as f32 + 0.4 * eyes.smaller(d as f32)
}
