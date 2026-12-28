//! Where everything is: finds a plan for each room, stands them on the map and digs the passages.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::halls::{self, Measure};
use super::house;
use super::mission::{Lane, Link, Mission, Node};
use super::needs;
use super::shapes::{Grid, Slot, is_wall, is_wet, may_open};
use crate::map::{Door, DoorKind, Floor, Room, RoomKind, Tile, blank};
use crate::place::{Plan, Purpose, Site};
use crate::rng::Rng;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Tiles of rock between any two spaces, north to south.
const VEIL: i32 = 2;

/// A dug passage. `nooks` are the front tiles of alcoves, with room behind.
pub struct Way { pub a: usize, pub b: usize, pub hidden: bool, pub tiles: Vec<(i32, i32)>, /// How many of the tiles are the way itself, before anything was dug out of its sides.
    pub core: usize, pub nooks: Vec<(i32, i32)>,
    /// Short, broad and with nothing to shut it: more a thick wall with an opening in it than a passage.
    pub gate: bool, /// Hacked through by hand (`breach`), and not built.
    pub dug: bool }

pub struct Plot {
    pub f: Floor, pub grids: Vec<Grid>, pub nodes: Vec<Node>, pub ways: Vec<Way>,
    /// Passage per tile, or -1.
    way_at: Vec<i16>,
    /// How many open tiles forbid a two-wide passage from having its corner here.
    near: Vec<u16>, /// The search's own: which search and how dear, and the way it was facing the step before.
    best: Vec<(u16, u16)>, from: Vec<u8>, pass: u16,
}

pub fn build(seed: u32, depth: u32, m: Mission, ground: &crate::nature::Ground, rng: &mut Rng) -> Option<Plot> {
    let grids = choose(depth, &m, ground, rng)?;
    let mut spots = arrange(&m, &grids, rng);
    let extent = |spots: &[(i32, i32)]| (0..grids.len()).fold((0, 0), |(w, h), i| (w.larger(spots[i].0 + grids[i].w), h.larger(spots[i].1 + grids[i].h)));
    let (mut w, mut h) = extent(&spots);
    if w + EDGE > halls::MOST || h + EDGE > halls::MOST {
        compact(&m, &grids, &mut spots)?;
        (w, h) = extent(&spots);
    }
    let rooms = (0..grids.len()).map(|id| {
        let (n, g, s) = (&m.nodes[id], &grids[id], spots[id]);
        Room { id, kind: n.kind, cx: n.cx, cy: n.cy, x: s.0 + 1, y: s.1 + 1, w: g.w - 2, h: g.h - 2, dist: n.dist, biome: n.biome, links: vec![], name: g.name, visited: false, charted: false, marked: false, felt: false }
    }).collect();
    let mut f = blank(seed, depth, w + EDGE, h + EDGE, rooms);
    f.exit_room = m.exit;
    f.nature = ground.lay(f.w, f.h, &f.rooms);
    f.plan = Plan { house: m.house, wings: m.wings.clone(), sites: m.nodes.iter().zip(&grids).map(|(n, g)| Site { shape: g.shape, purpose: g.purpose, ..n.site }).collect(), tiles: vec![] };
    let n = f.tiles.len();
    let mut p = Plot { f, grids, nodes: m.nodes, ways: vec![], way_at: vec![-1; n], near: vec![0; n], best: vec![(0, 0); n * 4], from: vec![0; n * 4], pass: 0 };
    let mut open = vec![];
    for id in 0..p.grids.len() {
        let g = p.grids[id].clone();
        for y in 0..g.h { for x in 0..g.w {
            let c = g.at(x, y);
            if is_wall(c) { continue; }
            let (x, y) = (spots[id].0 + x, spots[id].1 + y);
            let i = p.at(x, y);
            p.f.tiles[i] = if is_wet(c) { Tile::Water } else { Tile::Floor };
            p.f.room_at[i] = id as i16;
            open.push(i);
        } }
    }
    p.mark_all(&open);
    // The nearest rooms have the fewest choices, so they choose first; what is only nice to have goes last.
    let mut links = m.links;
    let span = |l: &Link| { let (a, b) = (&p.f.rooms[l.a], &p.f.rooms[l.b]); (a.cx - b.cx).abs() + (a.cy - b.cy).abs() };
    links.sort_by_key(|l| (l.spare as i32 * 2 + l.hidden as i32, span(l)));
    let slots: Vec<Vec<Slot>> = p.grids.iter().map(Grid::slots).collect();
    for l in links { if !p.gate(l, rng) && !p.link(l, &slots, rng) && !l.spare { return None; } }
    for k in 0..p.ways.len() { p.shape(k, rng); }
    p.f.wall_up();
    Some(p)
}

/// Pairs of doorways worth trying to join before giving up on two rooms.
const TRIES: usize = 14;
/// How often two rooms that face each other stand open to each other.
const OPEN: f32 = 0.9;
/// Letters in the drawing of a hall.
const BIG: usize = 340;
const EDGE: i32 = 8;
const GAP: (i32, i32) = (3, 4);
/// The most rock an open way goes through.
const GATE: i32 = 11;

/// A drawing for every room, none twice, each with wall enough on the sides its neighbours are on.
fn choose(depth: u32, m: &Mission, ground: &crate::nature::Ground, rng: &mut Rng) -> Option<Vec<Grid>> {
    let mut out: Vec<Option<Grid>> = vec![None; m.nodes.len()];
    let mut used: Vec<&'static str> = vec![];
    let measure = Measure::draw(depth, m, rng);
    let mut order: Vec<usize> = (0..m.nodes.len()).collect();
    rng.shuffle(&mut order);
    order.sort_by_key(|&i| (m.nodes[i].lane != Lane::Short) as i32);
    // Where three ways meet there is room for something big.
    let mut halls = match depth { 1 => rng.chance(0.4), 2 => rng.chance(0.75), _ => true } as usize + (depth > 2 && rng.chance(0.35)) as usize;
    // One room built for watching, sometimes two; any other sentry is posted in a room that was built for something else.
    let mut eyes = if depth < 2 { 0 } else { 1 + rng.chance(0.3) as usize };
    // A house stands on something, and where it leaves a plain room big enough it has broken through to it.
    let mut caves = 1 + ground.hill.lean().caves;
    for i in order {
        let n = &m.nodes[i];
        let mut sides = [0; 4];
        for l in m.links.iter().filter(|l| !l.spare && (l.a == i || l.b == i)) {
            let o = &m.nodes[if l.a == i { l.b } else { l.a }];
            sides[if o.cx > n.cx { 0 } else if o.cy > n.cy { 1 } else if o.cx < n.cx { 2 } else { 3 }] += 1;
        }
        let fits = |g: &Grid| { let s = g.slots(); (0..4).all(|k| sides[k] == 0 || s.iter().filter(|s| s.side == k).count() >= 2) };
        let watched = n.lane == Lane::Short && eyes > 0;
        let hall = halls > 0 && n.kind == RoomKind::Normal && !watched && (n.links.len() > 2 || n.lane == Lane::Hub);
        let most = measure.of(n.cx, n.cy);
        if n.kind == RoomKind::Start && let Some(g) = house::porch(rng, m.house, most).filter(&fits) { used.push(g.name); out[i] = Some(g); continue; }
        if n.kind == RoomKind::Normal && n.site.purpose != Purpose::Any {
            if let Some(g) = (0..6).find_map(|_| house::fit(rng, n.site.purpose, n.biome, most, watched, &used).filter(&fits)) {
                halls -= (hall && g.w * g.h > BIG as i32) as usize;
                eyes = eyes.saturating_sub(g.count(b'E'));
                used.push(g.name);
                out[i] = Some(g);
                continue;
            }
        }
        if caves > 0 && n.kind == RoomKind::Normal && !watched && let Some(g) = (0..4).find_map(|_| halls::hollow(rng, n.biome, most, &used).filter(&fits)) {
            caves -= 1;
            used.push(g.name);
            out[i] = Some(g);
            continue;
        }
        // Nobody dug a basin where it would not fill.
        let wet = ground.cell(n.cx, n.cy)[0] > crate::tuning::nature::BASINS[depth.clamp(1, 3) as usize - 1];
        if n.kind == RoomKind::Normal {
            let ask = halls::Ask { biome: n.biome, most, wet, eye: watched, big: hall };
            let g = (0..crate::tuning::works::TRIES).find_map(|_| halls::cut(rng, ask, &used).filter(&fits)).unwrap_or_else(|| halls::plain(rng, ask));
            halls -= (hall && g.w * g.h > BIG as i32) as usize;
            eyes = eyes.saturating_sub(g.count(b'E'));
            used.push(g.name);
            out[i] = Some(g);
            continue;
        }
        let ask = halls::Ask { biome: n.biome, most, wet, eye: false, big: false };
        let g = (0..crate::tuning::needs::TRIES).find_map(|_| needs::build(rng, n.kind, ask, &used).filter(&fits))?;
        used.push(g.name);
        out[i] = Some(g);
    }
    out.into_iter().collect()
}

/// Columns as wide as their widest room, each stacked on its own: a grid nobody can see. Returns outer corners.
fn arrange(m: &Mission, grids: &[Grid], rng: &mut Rng) -> Vec<(i32, i32)> {
    let mut spots = vec![(0, 0); grids.len()];
    let mut rows = [EDGE; 6];
    for r in 0..5 {
        let here: Vec<i32> = (0..grids.len()).filter(|&i| m.nodes[i].cy == r as i32).map(|i| grids[i].h).collect();
        rows[r + 1] = rows[r] + if here.is_empty() { 0 } else { here.iter().sum::<i32>() / here.len() as i32 + 5 };
    }
    let mut x = EDGE;
    let odd = rng.int(0, 1);
    for c in 0..5 {
        let mut here: Vec<usize> = (0..grids.len()).filter(|&i| m.nodes[i].cx == c).collect();
        let Some(wide) = here.iter().map(|&i| grids[i].w).max() else { continue };
        here.sort_by_key(|&i| m.nodes[i].cy);
        // Every other column sinks, so the way between neighbours is seldom straight.
        let sink = if c % 2 == odd { rng.int(4, 9) } else { rng.int(0, 2) };
        let mut y = EDGE;
        for i in here {
            y = y.larger(rows[m.nodes[i].cy as usize] + sink + rng.int(-2, 2));
            let slack = wide - grids[i].w;
            // Up against a neighbour it is joined to, so that there is a wall between them and not a field of rock.
            let (mut east, mut west) = (false, false);
            for l in m.links.iter().filter(|l| l.a == i || l.b == i) { let o = &m.nodes[if l.a == i { l.b } else { l.a }]; east |= o.cx > c; west |= o.cx < c; }
            let at = if east != west && rng.chance(0.85) { if east { slack } else { 0 } } else { slack / 2 + rng.int(-3, 3) };
            spots[i] = (x + at.clamp(0, slack), y);
            y += grids[i].h + rng.int(GAP.1, 7);
        }
        x += wide + rng.int(GAP.0, 6);
    }
    spots
}

/// Only an overlong plan needs moving. Push back from the far edges, taking up
/// spare gaps until it fits or the first room would run into the outer margin.
fn compact(m: &Mission, grids: &[Grid], spots: &mut [(i32, i32)]) -> Option<()> {
    let mut right = halls::MOST - EDGE;
    for c in (0..5).rev() {
        let mut here: Vec<_> = (0..grids.len()).filter(|&i| m.nodes[i].cx == c).collect();
        let Some(last) = here.iter().map(|&i| spots[i].0 + grids[i].w).max() else { continue };
        let shift = (last - right).larger(0);
        here.sort_by_key(|&i| Reverse(m.nodes[i].cy));
        let mut bottom = halls::MOST - EDGE;
        for i in here {
            let (x, y) = &mut spots[i];
            *x -= shift;
            *y = (*y).smaller(bottom - grids[i].h);
            if *x < EDGE || *y < EDGE { return None; }
            bottom = *y - GAP.1;
            right = right.smaller(*x - GAP.0);
        }
    }
    Some(())
}

impl Plot {
    pub fn at(&self, x: i32, y: i32) -> usize { (y * self.f.w + x) as usize }
    fn is_open(&self, x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < self.f.w && y < self.f.h && self.f.tiles[self.at(x, y)].open() }

    /// `mark` for a whole map at once: first along each row, then down.
    fn mark_all(&mut self, open: &[usize]) {
        let (w, n) = (self.f.w as usize, self.near.len());
        let mut wide = vec![0u16; n];
        for &i in open { for k in i - 2..=i + 1 { wide[k] += 1; } }
        for i in 0..n { if wide[i] > 0 { for k in 0..2 * VEIL as usize + 2 { self.near[i + k * w - (VEIL as usize + 1) * w] += wide[i]; } } }
    }
    fn mark(&mut self, x: i32, y: i32, by: i32) {
        for y in (y - VEIL - 1).max(0)..=(y + VEIL).smaller(self.f.h - 1) { for x in (x - 2).max(0)..=(x + 1).smaller(self.f.w - 1) { let i = self.at(x, y); self.near[i] = (self.near[i] as i32 + by) as u16; } }
    }
    pub(super) fn open(&mut self, x: i32, y: i32, t: Tile) { let i = self.at(x, y); if !self.f.tiles[i].open() { self.mark(x, y, 1); } self.f.tiles[i] = t; }
    fn close(&mut self, x: i32, y: i32) { let i = self.at(x, y); if self.f.tiles[i].open() { self.mark(x, y, -1); } self.f.tiles[i] = Tile::Void; self.way_at[i] = -1; }

    /// May a two-wide passage stand with its corner here, as far as anything but these two rooms is concerned?
    fn clear_but(&self, x: i32, y: i32, a: usize, b: usize) -> bool {
        (y - VEIL..=y + VEIL + 1).all(|y| (x - 1..=x + 2).all(|x| !self.is_open(x, y) || { let r = self.f.room_at[self.at(x, y)]; r == a as i16 || r == b as i16 }))
    }

    /// Two rooms that face each other across a little rock are joined by a broad opening, if there is a stretch where both have a
    /// straight wall and clear ground behind it.
    fn gate(&mut self, l: Link, rng: &mut Rng) -> bool {
        let (ka, kb) = (self.f.rooms[l.a].kind, self.f.rooms[l.b].kind);
        if l.hidden || !halls::opens(ka, kb) || !rng.chance(OPEN) { return false; }
        let (ra, rb) = (&self.f.rooms[l.a], &self.f.rooms[l.b]);
        // `across`: one is east of the other. Everything below is told in steps along the way through (`u`) and along the wall (`v`).
        let across = ra.cy == rb.cy;
        if !across && ra.cx != rb.cx { return false; }
        let first = if across { ra.cx < rb.cx } else { ra.cy < rb.cy };
        let (a, b) = if first { (l.a, l.b) } else { (l.b, l.a) };
        let (ra, rb) = (&self.f.rooms[a], &self.f.rooms[b]);
        let tile = |u: i32, v: i32| if across { (u, v) } else { (v, u) };
        let (v0, v1) = if across { (ra.y.larger(rb.y), (ra.y + ra.h).smaller(rb.y + rb.h)) } else { (ra.x.larger(rb.x), (ra.x + ra.w).smaller(rb.x + rb.w)) };
        let ((a0, a1), (b0, b1)) = if across { ((ra.x, ra.x + ra.w), (rb.x, rb.x + rb.w)) } else { ((ra.y, ra.y + ra.h), (rb.y, rb.y + rb.h)) };
        let bare = |r: usize, u: i32, v: i32| {
            let ((x, y), m) = (tile(u, v), &self.f.rooms[r]);
            self.f.room_at[self.at(x, y)] == r as i16 && matches!(self.grids[r].at(x - m.x + 1, y - m.y + 1), b'.' | b':' | b',' | b'm' | b'x' | b'w' | b'R')
        };
        // A broad arch has the same choice of wall as a narrow doorway, on both sides.
        let cut = |r: usize, u: i32, v: i32| {
            let ((x, y), m) = (tile(u, v), &self.f.rooms[r]);
            may_open(self.grids[r].at(x - m.x + 1, y - m.y + 1))
        };
        // Where the rock between them begins and ends, a row at a time, or nothing where something stands in the way.
        let row = |v: i32| -> Option<(i32, i32)> {
            let ea = (a0..a1).rev().find(|&u| { let (x, y) = tile(u, v); self.f.room_at[self.at(x, y)] == a as i16 })?;
            let eb = (b0..b1).find(|&u| { let (x, y) = tile(u, v); self.f.room_at[self.at(x, y)] == b as i16 })?;
            let rock = (ea + 1..eb).all(|u| { let (x, y) = tile(u, v); !self.is_open(x, y) });
            (rock && (2..=GATE).contains(&(eb - ea - 1)) && cut(a, ea + 1, v) && cut(b, eb - 1, v) && bare(a, ea, v) && bare(a, ea - 1, v) && bare(b, eb, v) && bare(b, eb + 1, v)).then_some((ea + 1, eb - 1))
        };
        let rows: Vec<Option<(i32, i32)>> = (v0..v1).map(row).collect();
        let want = rng.int(3, 7) as usize;
        let mut found = vec![];
        for wide in (3..=want).rev() {
            for k in 0..(rows.len() + 1).saturating_sub(wide) {
                let Some((p, q)) = rows[k] else { continue };
                if rows[k..k + wide].iter().any(|r| *r != Some((p, q))) { continue; }
                let v = v0 + k as i32;
                // Solid on both sides of it all the way through, two deep so that no wall is thin enough to see over, and no door near.
                let sound = [v - 2, v - 1, v + wide as i32, v + wide as i32 + 1].into_iter().enumerate().all(|(n, v)| (p..=q).all(|u| {
                    let (x, y) = tile(u, v);
                    let i = self.at(x, y);
                    (across || n == 1 || n == 2 || self.way_at[i] < 0) && (!self.is_open(x, y) || !across && n % 3 == 0)
                }));
                let doors = (v - 3..v + wide as i32 + 3).all(|v| [p - 1, p, q, q + 1].into_iter().all(|u| { let (x, y) = tile(u, v); x < 0 || y < 0 || x >= self.f.w || y >= self.f.h || self.f.door_at[self.at(x, y)] < 0 }));
                if sound && doors { found.push((v, wide as i32, p, q)); }
            }
            if !found.is_empty() { break; }
        }
        if found.is_empty() { return false; }
        let (v, wide, p, q) = *rng.pick(&found);
        let id = self.ways.len() as i16;
        let tiles: Vec<(i32, i32)> = (p..=q).flat_map(|u| (v..v + wide).map(move |v| (u, v))).map(|(u, v)| tile(u, v)).collect();
        for &(x, y) in &tiles { self.open(x, y, Tile::Floor); let i = self.at(x, y); self.way_at[i] = id; }
        for (r, o, u) in [(a, b, p), (b, a, q)] {
            for v in v..v + wide { let (x, y) = tile(u, v); let i = self.at(x, y); self.f.door_at[i] = self.f.doors.len() as i16; }
            let (x, y) = tile(u, v);
            self.f.doors.push(Door { kind: DoorKind::Arch, x, y, across, room: r, other: o, open: 1., locked: false, barred: false, grate_until: 0., jammed: false, seen: false, hits: 0, broken: true, wide, away: false });
        }
        self.f.rooms[l.a].links.push(l.b);
        self.f.rooms[l.b].links.push(l.a);
        self.ways.push(Way { a: l.a, b: l.b, hidden: false, core: tiles.len(), tiles, nooks: vec![], gate: true, dug: false });
        true
    }

    fn link(&mut self, l: Link, slots: &[Vec<Slot>], rng: &mut Rng) -> bool {
        let world = |f: &Floor, r: usize, s: &Slot| Slot { x: f.rooms[r].x - 1 + s.x, y: f.rooms[r].y - 1 + s.y, ..*s };
        let taken = |f: &Floor, r: usize, s: &Slot| f.doors.iter().any(|d| d.room == r && (0..d.wide - 1).any(|k| { let (x, y) = if d.across { (d.x, d.y + k) } else { (d.x + k, d.y) }; (x - s.x).abs().larger((y - s.y).abs()) < 4 }));
        let list = |r: usize| -> Vec<Slot> { slots[r].iter().map(|s| world(&self.f, r, s)).filter(|s| !taken(&self.f, r, s)).collect() };
        let (sa, sb) = (list(l.a), list(l.b));
        let (ra, rb) = (&self.f.rooms[l.a], &self.f.rooms[l.b]);
        // Which side of `r` looks at `o`: 0 for the one that does, more for the ones that do not.
        let faces = |r: &Room, o: &Room, side: usize| { let (dx, dy) = ((o.cx - r.cx).signum(), (o.cy - r.cy).signum()); match [dx, dy, -dx, -dy][side] { 1 => 0., 0 => 9., _ => 30. } };
        let mut pairs: Vec<(f32, Slot, Slot)> = vec![];
        for a in &sa { for b in &sb {
            let (dx, dy) = ((a.x - b.x).abs(), (a.y - b.y).abs());
            // Facing across too thin a gap to turn in: only a straight passage fits.
            if a.side % 2 == 1 && b.side != a.side && b.side % 2 == 1 && dx > 0 && dy < 2 * VEIL + 3 { continue; }
            pairs.push(((dx + dy) as f32 * 0.7 + a.cost + b.cost + faces(ra, rb, a.side) + faces(rb, ra, b.side) + rng.unit() * 6., *a, *b));
        } }
        pairs.sort_by(|a, b| a.0.against(&b.0));
        // Nearby doors often lead into the same obstruction. Before giving up a required link,
        // try the best remaining pair on each combination of walls.
        if l.spare { pairs.truncate(TRIES); }
        let mut dice = Rng::named(self.f.seed, &format!("hand{}:{}:{}", self.f.depth, l.a, l.b));
        let dug = super::breach::by_hand(&self.f, &l, &mut dice);
        // Whoever digs goes round what is hard, if there is room to; whoever builds goes straight.
        let hill = dug.then(|| dice.next());
        let tries = [hill, None];
        let mut walls = [false; 16];
        for (i, (_, a, b)) in pairs.into_iter().enumerate() {
            if i >= TRIES && std::mem::replace(&mut walls[4 * a.side + b.side], true) { continue; }
            for hard in &tries[!dug as usize..] {
                let Some(path) = self.route(&a, &b, l.a, l.b, *hard) else { continue };
                if self.dig(l, &a, &b, &path, dug) { return true; }
            }
        }
        false
    }

    /// The corners of a two-wide passage from one doorway to another. `hard`: which hill it is dug through by hand.
    fn route(&mut self, a: &Slot, b: &Slot, ra: usize, rb: usize, hard: Option<u32>) -> Option<Vec<(i32, i32)>> {
        if a.side % 2 == 1 && b.side % 2 == 1 && a.side != b.side && a.x == b.x && (hard.is_none() || (a.y - b.y).abs() < 2 * VEIL + 3) {
            let (from, to) = if a.side == 1 { (a.y + 1, b.y - 2) } else { (b.y + 1, a.y - 2) };
            let path: Vec<(i32, i32)> = (from..=to).map(|y| (a.x, y)).collect();
            return (!path.is_empty() && path.iter().all(|&(x, y)| self.clear_but(x, y, ra, rb))).then_some(path);
        }
        // Clear of the wall first, then free to turn.
        let stub = |s: &Slot| -> Vec<(i32, i32)> { match s.side {
            0 => vec![(s.x + 1, s.y)], 2 => vec![(s.x - 2, s.y)],
            1 => (1..=VEIL).map(|k| (s.x, s.y + k)).collect(), _ => (1..=VEIL).map(|k| (s.x, s.y - 1 - k)).collect(),
        } };
        let (mut path, end) = (stub(a), stub(b));
        if !path.iter().all(|&(x, y)| self.clear_but(x, y, ra, ra)) || !end.iter().all(|&(x, y)| self.clear_but(x, y, rb, rb)) { return None; }
        let (s, t) = (path.pop()?, *end.last()?);
        path.extend(self.search(s, t, a.side, hard)?);
        path.extend(end.iter().rev().skip(1));
        Some(path)
    }

    /// A* over passage corners, with a price on every bend.
    fn search(&mut self, s: (i32, i32), t: (i32, i32), side: usize, hard: Option<u32>) -> Option<Vec<(i32, i32)>> {
        let w = self.f.w;
        let step = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        let (x0, x1) = ((s.0.smaller(t.0) - 16).larger(EDGE / 2), (s.0.larger(t.0) + 16).smaller(w - EDGE / 2 - 2));
        let (y0, y1) = ((s.1.smaller(t.1) - 16).larger(EDGE / 2), (s.1.larger(t.1) + 16).smaller(self.f.h - EDGE / 2 - 2));
        let id = |x: i32, y: i32, d: usize| ((y * w + x) * 4) as usize + d;
        if self.near[self.at(s.0, s.1)] > 0 || self.near[self.at(t.0, t.1)] > 0 { return None; }
        self.pass += 1;
        let guess = |x: i32, y: i32| ((x - t.0).abs() + (y - t.1).abs()) as u32;
        let mut heap = BinaryHeap::from([Reverse((guess(s.0, s.1), 0u16, id(s.0, s.1, side) as u32))]);
        self.best[id(s.0, s.1, side)] = (self.pass, 0);
        self.from[id(s.0, s.1, side)] = 9;
        while let Some(Reverse((_, g, i))) = heap.pop() {
            if self.best[i as usize] != (self.pass, g) { continue; }
            let (x, y, d) = (i as i32 / 4 % w, i as i32 / 4 / w, i as usize % 4);
            if (x, y) == t {
                let (mut out, mut at) = (vec![], (x, y, d));
                loop {
                    out.push((at.0, at.1));
                    let before = self.from[id(at.0, at.1, at.2)] as usize;
                    if before > 3 { break; }
                    at = (at.0 - step[at.2].0, at.1 - step[at.2].1, before);
                }
                out.reverse();
                return Some(out);
            }
            for (nd, (dx, dy)) in step.into_iter().enumerate() {
                let (nx, ny) = (x + dx, y + dy);
                if nd == (d + 2) % 4 || nx < x0 || ny < y0 || nx > x1 || ny > y1 || self.near[(ny * w + nx) as usize] > 0 { continue; }
                let (n, g) = (id(nx, ny, nd), g + 1 + hard.map_or(0, |h| super::breach::hard(h, nx, ny)) + if nd == d { 0 } else if hard.is_some() { 1 } else { 4 });
                if self.best[n].0 == self.pass && self.best[n].1 <= g { continue; }
                self.best[n] = (self.pass, g);
                self.from[n] = d as u8;
                heap.push(Reverse((g as u32 + guess(nx, ny), g, n as u32)));
            }
        }
        None
    }

    fn dig(&mut self, l: Link, a: &Slot, b: &Slot, path: &[(i32, i32)], dug: bool) -> bool {
        let id = self.ways.len() as i16;
        let two = |s: &Slot| if s.side % 2 == 0 { [(s.x, s.y), (s.x, s.y + 1)] } else { [(s.x, s.y), (s.x + 1, s.y)] };
        let mut tiles = vec![];
        for (x, y) in path.iter().flat_map(|&(x, y)| [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]).chain(two(a)).chain(two(b)) {
            if self.is_open(x, y) { continue; }
            self.open(x, y, Tile::Floor);
            let i = self.at(x, y);
            self.way_at[i] = id;
            tiles.push((x, y));
        }
        if !tiles.iter().all(|&(x, y)| self.sound(x, y)) {
            for (x, y) in tiles { self.close(x, y); }
            return false;
        }
        for (r, o, s) in [(l.a, l.b, a), (l.b, l.a, b)] {
            if self.f.rooms[r].kind == RoomKind::Secret { continue; } // One wall to break, and it is not on this side.
            // One wall to break here too: at the other end there is a door, and behind it a dark way that stops at a crack.
            let stops = l.hidden && r == l.a && self.f.rooms[o].kind != RoomKind::Secret;
            let kind = if l.hidden && !stops { DoorKind::Crack } else if self.f.rooms[r].kind == RoomKind::Vault { DoorKind::Vault } else { DoorKind::Door };
            for (x, y) in two(s) { let i = self.at(x, y); self.f.door_at[i] = self.f.doors.len() as i16; }
            self.f.doors.push(Door { kind, x: s.x, y: s.y, across: s.side % 2 == 0, room: r, other: o, open: 0., locked: kind == DoorKind::Vault, barred: false, grate_until: 0., jammed: false, seen: false, hits: 0, broken: false, wide: 2, away: false });
        }
        if !l.hidden { self.f.rooms[l.a].links.push(l.b); self.f.rooms[l.b].links.push(l.a); }
        self.ways.push(Way { a: l.a, b: l.b, hidden: l.hidden, core: tiles.len(), tiles, nooks: vec![], gate: false, dug });
        true
    }

    /// Solid ground above and below, or the same space.
    fn sound(&self, x: i32, y: i32) -> bool {
        [1, -1].iter().all(|d| self.is_open(x, y + d) || (2..=VEIL).all(|k| !self.is_open(x, y + d * k)))
    }
    fn can_dig(&self, x: i32, y: i32, way: i16) -> bool {
        x > 2 && y > VEIL && x < self.f.w - 3 && y < self.f.h - 3 && !self.is_open(x, y) && self.sound(x, y)
            && (y - 1..=y + 1).all(|y| (x - 1..=x + 1).all(|x| !self.is_open(x, y) || { let i = self.at(x, y); self.way_at[i] == way && self.f.door_at[i] < 0 }))
    }
    fn dig_all(&mut self, tiles: &[(i32, i32)], k: usize) -> bool {
        for n in 0..tiles.len() {
            let (x, y) = tiles[n];
            if !self.can_dig(x, y, k as i16) { for &(x, y) in &tiles[..n] { self.close(x, y); } return false; }
            self.open(x, y, Tile::Floor);
            let i = self.at(x, y);
            self.way_at[i] = k as i16;
        }
        self.ways[k].tiles.extend_from_slice(tiles);
        true
    }

    /// Character for a plain passage: a wider stretch, or an alcove to stand in while something goes by.
    fn shape(&mut self, k: usize, rng: &mut Rng) {
        if self.ways[k].gate { return; }
        let tiles = self.ways[k].tiles.clone();
        // Nobody squared the stone: it is as broad as the digging happened to make it.
        if self.ways[k].dug { for &(x, y) in &tiles { let (dx, dy) = *rng.pick(&[(1, 0), (0, 1), (-1, 0), (0, -1)]); if rng.chance(0.6) { self.dig_all(&[(x + dx, y + dy)], k); } } return; }
        if tiles.len() < 20 { return; }
        for _ in 0..12 {
            if self.ways[k].nooks.len() > tiles.len() / 60 { break; }
            let (x, y) = *rng.pick(&tiles);
            let (dx, dy): (i32, i32) = *rng.pick(&[(1, 0), (0, 1), (-1, 0), (0, -1)]);
            // Out from the passage's edge, two along and two deep; dug from the passage inwards.
            let nook: Vec<(i32, i32)> = (1..=2).flat_map(|d| (0..2).map(move |s| (x + dx * d + dy.abs() * s, y + dy * d + dx.abs() * s))).collect();
            if !tiles.contains(&(x + dy.abs(), y + dx.abs())) { continue; }
            if self.dig_all(&nook, k) { self.ways[k].nooks.push(nook[rng.int(0, 1) as usize]); }
        }
        // Most ways are broader than two abreast: a layer off one side, and for some of them off another.
        for _ in 0..*rng.pick(&[0, 1, 1, 2, 2]) {
            let (dx, dy): (i32, i32) = *rng.pick(&[(1, 0), (0, 1), (-1, 0), (0, -1)]);
            for (dx, dy) in [(dx, dy), (dy, dx)] {
                let side: Vec<(i32, i32)> = self.ways[k].tiles.iter().map(|&(x, y)| (x + dx, y + dy)).filter(|&(x, y)| self.can_dig(x, y, k as i16)).collect();
                // Only in stretches long enough to be meant.
                let (ax, ay) = (dy.abs(), dx.abs());
                let run = |&(x, y): &(i32, i32)| [1, -1].iter().map(|s| (1..5).take_while(|n| side.contains(&(x + ax * s * n, y + ay * s * n))).count()).sum::<usize>() >= 4;
                let whole: Vec<(i32, i32)> = side.iter().copied().filter(run).collect();
                for t in whole { self.dig_all(&[t], k); }
            }
        }
    }
}
