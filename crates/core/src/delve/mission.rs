//! What a floor is FOR, before where anything is. A floor is a ring of rooms with the way in on one side and the stair
//! on the other, so there are always two ways to go; every further branch is an ear that leaves the graph and comes
//! back to it. Only a room that asks a price (vault, hoard, arena, secret) may be a dead end.

use crate::map::{Biome, Options, RoomKind};
use crate::nature::{Ground, biome_wants, blend};
use crate::place::{House, Site, Wing};
use crate::rng::Rng;
use crate::tuning::mingle::{MOST, YIELDS};
use crate::tuning::nature::{BOARDED, BUILT};

/// Which side of the floor's central choice a room is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane { /// In, out, or where the rings meet.
    Hub, /// Fewer rooms, more light, more eyes.
    Short, /// More rooms, more dark.
    Long, /// A loop off to the side.
    Ear, /// A dead end with a price.
    Spur }

#[derive(Clone, Debug)]
pub struct Node { pub cx: i32, pub cy: i32, pub kind: RoomKind, pub lane: Lane, pub dist: i32, /// 0 a rest .. 1 the worst of it.
    pub heat: f32, pub biome: Biome, pub links: Vec<usize>,
    /// What is meant by it; `Floor::plan` keeps this.
    pub site: Site }
#[derive(Clone, Copy, Debug)]
pub struct Link { pub a: usize, pub b: usize, pub hidden: bool, /// Pleasant to have; dropped when no passage fits.
    pub spare: bool }

pub struct Mission { pub nodes: Vec<Node>, pub links: Vec<Link>, pub exit: usize, pub house: House, pub wings: Vec<Wing>, /// The great room, if this is anybody's house.
    pub heart: Option<usize>, cols: i32, rows: i32 }

const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
type Cell = (i32, i32);
fn apart(a: Cell, b: Cell) -> i32 { (a.0 - b.0).abs() + (a.1 - b.1).abs() }

/// Edges from `from` to every room, or -1.
pub fn distances(links: &[Vec<usize>], from: usize) -> Vec<i32> {
    let mut d = vec![-1; links.len()];
    d[from] = 0;
    let (mut q, mut k) = (vec![from], 0);
    while k < q.len() { for &n in &links[q[k]] { if d[n] < 0 { d[n] = d[q[k]] + 1; q.push(n); } } k += 1; }
    d
}

/// Cells across and down, a room to each at most.
pub fn grid(depth: u32) -> (i32, i32) { match depth { 1 => (4, 4), 2 => (5, 4), _ => (5, 5) } }

impl Mission {
    pub fn draft(depth: u32, opts: Options, ground: &Ground, rng: &mut Rng) -> Option<Mission> {
        let (cols, rows) = grid(depth);
        let mut m = Mission { nodes: vec![], links: vec![], exit: 0, house: House::Delve, wings: vec![], heart: None, cols, rows };
        let plan = rng.int(0, 9);
        match plan {
            // Two ways: one ring, the stair across from the way in.
            0..=4 => {
                let far = depth as i32 + 2;
                let (s, e) = m.pair(rng, far)?;
                let (s, e) = (m.add(s, Lane::Hub), m.add(e, Lane::Hub));
                m.ring(rng, s, e, far - 1, far + 1)?;
                m.exit = e;
            }
            // A figure of eight: everything passes through one hall in the middle.
            5..=7 => {
                let (near, far) = match depth { 1 => (2, 2), 2 => (2, 3), _ => (3, 3) };
                let (s, h) = m.pair(rng, near)?;
                let e = m.cells(rng).into_iter().find(|&c| apart(c, h) == far && apart(c, s) > near)?;
                let (s, h, e) = (m.add(s, Lane::Hub), m.add(h, Lane::Hub), m.add(e, Lane::Hub));
                m.ring(rng, s, h, near - 1, near + if depth == 3 { 1 } else { -1 })?;
                m.ring(rng, h, e, far - 1, far + if depth == 2 { -1 } else { 1 })?;
                m.exit = e;
            }
            // The gate: the ring closes on one last room, and the stair is behind it.
            _ => {
                let far = depth as i32 + 1;
                let (s, g) = m.pair(rng, far)?;
                let (s, g) = (m.add(s, Lane::Hub), m.add(g, Lane::Hub));
                m.ring(rng, s, g, far - 1, far + 1)?;
                let cell = m.beside(rng, g).into_iter().max_by_key(|&c| apart(c, m.cell(s)))?;
                m.exit = m.add(cell, Lane::Hub);
                m.join(g, m.exit, false);
            }
        }
        m.nodes[0].kind = RoomKind::Start;
        let exit = m.exit;
        m.nodes[exit].kind = RoomKind::Exit;

        // Ears: side loops, each at least two rooms round.
        let size = 6 + depth as usize * 3 + rng.int(0, 1) as usize - 1;
        for _ in 0..40 {
            if m.nodes.len() >= size { break; }
            let (a, b) = (rng.int(1, m.nodes.len() as i32 - 1) as usize, rng.int(1, m.nodes.len() as i32 - 1) as usize);
            if a == b || a == exit || b == exit || m.nodes[a].links.len() > 2 || m.nodes[b].links.len() > 2 || m.nodes[a].links.contains(&b) { continue; }
            let k = rng.int(1, 2);
            if let Some(path) = m.walk(rng, a, b, k) { m.thread(a, b, &path, Lane::Ear); }
        }
        if m.nodes.len() + 1 < size { return None; }

        // A passage or two across the grid where rooms happen to stand near each other.
        let mut spare = depth as i32 - rng.int(0, 1);
        for _ in 0..30 {
            if spare == 0 { break; }
            let a = rng.int(1, m.nodes.len() as i32 - 1) as usize;
            let (dx, dy) = *rng.pick(&DIRS);
            let reach = rng.int(1, 2);
            let c = (m.nodes[a].cx + dx * reach, m.nodes[a].cy + dy * reach);
            if reach == 2 && m.at((m.nodes[a].cx + dx, m.nodes[a].cy + dy)).is_some() { continue; }
            let Some(b) = m.at(c) else { continue };
            if b == 0 || a == exit || b == exit || m.nodes[a].links.contains(&b) || m.nodes[a].links.len() > 2 || m.nodes[b].links.len() > 2 { continue; }
            m.join(a, b, true);
            spare -= 1;
        }
        m.measure();
        if m.nodes[exit].dist < 2 + depth.min(2) as i32 { return None; }
        m.cast(depth, opts, rng)?;
        m.measure();
        m.settle(depth, ground, rng);
        super::house::raise(&mut m, rng);
        super::trades::appoint(&mut m, depth, rng);
        super::house::undermine(&mut m, rng);
        Some(m)
    }

    fn cell(&self, n: usize) -> Cell { (self.nodes[n].cx, self.nodes[n].cy) }
    fn at(&self, c: Cell) -> Option<usize> { self.nodes.iter().position(|n| (n.cx, n.cy) == c) }
    fn free(&self, c: Cell) -> bool { c.0 >= 0 && c.1 >= 0 && c.0 < self.cols && c.1 < self.rows && self.at(c).is_none() }
    fn cells(&self, rng: &mut Rng) -> Vec<Cell> {
        let mut all: Vec<Cell> = (0..self.rows).flat_map(|y| (0..self.cols).map(move |x| (x, y))).filter(|&c| self.free(c)).collect();
        rng.shuffle(&mut all);
        all
    }
    /// The way in, on the floor's edge, and a cell exactly `far` from it.
    fn pair(&self, rng: &mut Rng, far: i32) -> Option<(Cell, Cell)> {
        let all = self.cells(rng);
        let s = *all.iter().find(|c| c.0 == 0 || c.1 == 0 || c.0 == self.cols - 1 || c.1 == self.rows - 1)?;
        Some((s, *all.iter().find(|&&c| apart(s, c) == far)?))
    }
    fn beside(&self, rng: &mut Rng, n: usize) -> Vec<Cell> {
        let mut dirs = DIRS;
        rng.shuffle(&mut dirs);
        dirs.iter().map(|d| (self.nodes[n].cx + d.0, self.nodes[n].cy + d.1)).filter(|&c| self.free(c)).collect()
    }
    fn add(&mut self, c: Cell, lane: Lane) -> usize {
        self.nodes.push(Node { cx: c.0, cy: c.1, kind: RoomKind::Normal, lane, dist: 0, heat: 0., biome: Biome::Stone, links: vec![], site: Site::default() });
        self.nodes.len() - 1
    }
    fn join(&mut self, a: usize, b: usize, spare: bool) {
        self.links.push(Link { a, b, hidden: false, spare });
        self.nodes[a].links.push(b);
        self.nodes[b].links.push(a);
    }
    fn thread(&mut self, a: usize, b: usize, path: &[Cell], lane: Lane) {
        let mut last = a;
        for &c in path { let n = self.add(c, lane); self.join(last, n, false); last = n; }
        self.join(last, b, false);
    }
    fn ring(&mut self, rng: &mut Rng, a: usize, b: usize, short: i32, long: i32) -> Option<()> {
        let path = self.walk(rng, a, b, short)?;
        self.thread(a, b, &path, Lane::Short);
        let path = self.walk(rng, a, b, long)?;
        self.thread(a, b, &path, Lane::Long);
        Some(())
    }
    /// A path of exactly `k` empty cells between two rooms.
    fn walk(&self, rng: &mut Rng, a: usize, b: usize, k: i32) -> Option<Vec<Cell>> {
        fn go(m: &Mission, rng: &mut Rng, at: Cell, to: Cell, left: i32, path: &mut Vec<Cell>, fuel: &mut i32) -> bool {
            if left == 0 { return apart(at, to) == 1; }
            *fuel -= 1;
            if *fuel < 0 || apart(at, to) > left + 1 { return false; }
            let mut dirs = DIRS;
            rng.shuffle(&mut dirs);
            for d in dirs {
                let c = (at.0 + d.0, at.1 + d.1);
                if !m.free(c) || path.contains(&c) { continue; }
                path.push(c);
                if go(m, rng, c, to, left - 1, path, fuel) { return true; }
                path.pop();
            }
            false
        }
        let mut path = vec![];
        go(self, rng, self.cell(a), self.cell(b), k, &mut path, &mut 400).then_some(path)
    }
    fn measure(&mut self) {
        let links: Vec<Vec<usize>> = self.nodes.iter().map(|n| n.links.clone()).collect();
        for (n, d) in distances(&links, 0).into_iter().enumerate() { self.nodes[n].dist = d; }
    }

    /// Gives every room its part. Traps, puzzles and rests go to rooms on a loop, so none of them can become a cage.
    fn cast(&mut self, depth: u32, opts: Options, rng: &mut Rng) -> Option<()> {
        use RoomKind::*;
        let exit = self.exit;
        /// The best plain room for a part, by a score of its own.
        fn give(m: &mut Mission, rng: &mut Rng, kind: RoomKind, score: impl Fn(&Node, bool) -> f32) -> bool {
            let door: Vec<usize> = m.nodes[m.exit].links.clone();
            let best = (0..m.nodes.len()).filter(|&i| m.nodes[i].kind == Normal)
                .map(|i| (i, score(&m.nodes[i], door.contains(&i)) + rng.unit())).max_by(|a, b| a.1.total_cmp(&b.1));
            match best { Some((i, s)) if s > -5. => { m.nodes[i].kind = kind; true } _ => false }
        }
        // Somewhere to breathe stands beside the stair, on the way round and never on the short way.
        let rest = |n: &Node, door: bool| if door { 6. } else { n.dist as f32 * 0.3 } - if n.lane == Lane::Short { 5. } else { 0. };
        let shrine_last = depth > 1 && rng.chance(0.5);
        if !give(self, rng, if shrine_last { Shrine } else { Shop }, rest) { return None; }
        // The other one is the reason to take a side loop.
        let side = |n: &Node, door: bool| if n.lane == Lane::Ear { 4. } else { 0. } + if n.dist > 1 { 1. } else { 0. } - if door { 4. } else { 0. };
        if depth > 1 && !give(self, rng, if shrine_last { Shop } else { Shrine }, side) { return None; }
        for _ in 0..depth.min(3) {
            // Never two running: a trap is only a trap if the last room was not.
            let near: Vec<usize> = self.nodes.iter().filter(|n| n.kind == Trap).flat_map(|n| n.links.clone()).collect();
            let near: Vec<(i32, i32)> = near.into_iter().map(|i| self.cell(i)).collect();
            give(self, rng, Trap, |n, _| if n.lane == Lane::Short { 3. } else { 0. } + if n.dist > 1 { 1. } else { -9. } - if near.contains(&(n.cx, n.cy)) { 4. } else { 0. });
        }
        let quiet = |n: &Node, _: bool| if n.lane == Lane::Short { -2. } else { 1. };
        let memory = rng.chance(0.5);
        give(self, rng, if memory { Memory } else { Ledger }, quiet);
        if depth > 2 { give(self, rng, if memory { Ledger } else { Memory }, quiet); }

        // Dead ends, each with a price on it.
        let mut hosts: Vec<usize> = (1..self.nodes.len()).filter(|&i| i != exit && !matches!(self.nodes[i].kind, Shop | Shrine) && self.nodes[i].links.len() < 4).collect();
        rng.shuffle(&mut hosts);
        hosts.sort_by_key(|&i| (self.nodes[i].links.len() > 2) as i32);
        let mut spurs = vec![Vault, Arena];
        for p in if opts.tally { [0.95, 0.8] } else { [0.35 + depth as f32 * 0.15, 0.] } { if rng.chance(p) { spurs.push(Treasure); } }
        for kind in spurs {
            let near = if kind == Arena { 2 } else { 1 };
            let on_loop = |n: &Node, _: bool| if n.links.len() == 2 && n.dist > 1 { 1. } else { -9. };
            // An arena stands on a loop as happily as at the end of one.
            if kind == Arena && rng.chance(0.45) && give(self, rng, Arena, |n, d| on_loop(n, d) - if n.lane == Lane::Short { 9. } else { 0. }) { continue; }
            if let Some(k) = hosts.iter().position(|&h| self.nodes[h].dist >= near && !self.beside(rng, h).is_empty()) {
                let h = hosts.remove(k);
                let c = self.beside(rng, h)[0];
                let n = self.add(c, Lane::Spur);
                self.join(h, n, false);
                self.nodes[n].kind = kind;
            } else if kind == Vault || !give(self, rng, kind, on_loop) { return None; }
        }

        // And the room the map does not show.
        let mut hosts: Vec<usize> = (1..self.nodes.len()).filter(|&i| !matches!(self.nodes[i].kind, Vault | Arena)).collect();
        rng.shuffle(&mut hosts);
        let (h, c) = hosts.into_iter().find_map(|h| self.beside(rng, h).first().map(|&c| (h, c)))?;
        let n = self.add(c, Lane::Spur);
        self.nodes[n].kind = Secret;
        self.links.push(Link { a: h, b: n, hidden: true, spare: false });
        Some(())
    }

    /// Pressure and stone: how hard each room leans on you, and what it is built of.
    fn settle(&mut self, depth: u32, ground: &Ground, rng: &mut Rng) {
        use RoomKind::*;
        if let Some(l) = self.links.iter().find(|l| l.hidden).copied() { self.nodes[l.b].dist = self.nodes[l.a].dist + 1; }
        let far = self.nodes.iter().map(|n| n.dist).max().unwrap_or(1).max(1) as f32;
        for n in &mut self.nodes {
            n.heat = match n.kind {
                Start | Shop | Shrine | Secret | Vault => 0.,
                _ => (n.dist as f32 / far * 0.7 + match n.lane { Lane::Short => 0.3, Lane::Spur => 0.2, _ => 0. } - if n.dist < 2 { 0.3 } else { 0. }).clamp(0.05, 1.),
            };
        }
        // Biomes spread through the doors from three rooms, so each is one neighbourhood.
        let mut palette = super::palette(depth);
        let mut links: Vec<Vec<usize>> = self.nodes.iter().map(|n| n.links.clone()).collect();
        for l in self.links.iter().filter(|l| l.hidden) { links[l.a].push(l.b); links[l.b].push(l.a); }
        if depth == 1 { let i = rng.int(1, 2) as usize; palette.swap(1, i); } else { rng.shuffle(&mut palette); }
        // Each starts where the ground is best for it, well away from the others, and where two come as near the ground decides too.
        // On the first floor somebody has boarded up the way in, and a good way beyond.
        let mut suits: Vec<[f32; 3]> = self.nodes.iter().map(|n| { let has = ground.cell(n.cx, n.cy); palette.map(|b| biome_wants(b).iter().zip(has).map(|(w, h)| w * h).sum::<f32>() * BUILT) }).collect();
        for k in 0..palette.len() {
            let mean = suits.iter().map(|s| s[k]).sum::<f32>() / suits.len() as f32 - if depth == 1 && k == 0 { BOARDED } else { 0. };
            for s in &mut suits { s[k] -= mean; }
        }
        // No floor is one thing: what has more than its share gives way at its edges until it has not.
        let mut yields = [0f32; 3];
        let mut near;
        let mut tries = 0;
        loop {
            near = vec![(3., 0); self.nodes.len()];
            for k in 0..palette.len() {
                let good = |i: usize| suits[i][k] + near[i].0;
                let seat = if depth == 1 && k == 0 { 0 } else { (1..near.len()).fold(0, |b, i| if good(i) > good(b) { i } else { b }) };
                for (i, d) in distances(&links, seat).into_iter().enumerate() { let d = d as f32 - suits[i][k] + yields[k]; if d < near[i].0 || k == 0 { near[i] = (d, k); } }
            }
            let of = |k: usize| near.iter().filter(|n| n.1 == k).count();
            let most = (0..palette.len()).fold(0, |b, k| if of(k) > of(b) { k } else { b });
            tries += 1;
            if of(most) as f32 <= near.len() as f32 * MOST || tries > 12 { break; }
            yields[most] += YIELDS;
        }
        for (n, near) in self.nodes.iter_mut().zip(near) { n.biome = palette[near.1]; n.site.blend = blend(ground.cell(n.cx, n.cy), n.biome, &palette); }
    }
}
