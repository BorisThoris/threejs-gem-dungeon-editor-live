//! A room on paper: a drawing from the library, turned about, or one worked out from a rule.

use gem_matter::same::Alike;
use super::prefabs::Prefab;
use crate::map::Biome;
use crate::place::{Purpose, Shape};
use crate::rng::Rng;

/// Letters as in `prefabs`, outer wall included.
#[derive(Clone, Debug)]
pub struct Grid { pub name: &'static str, pub w: i32, pub h: i32, pub c: Vec<u8>, /// Things to hang wherever a wall turns out to have room.
    pub hang: Vec<u8>, pub shape: Shape, pub purpose: Purpose }

/// Somewhere a doorway fits: its north-west tile, which side of the room (0 east, 1 south, 2 west, 3 north), and how poor a choice it is.
#[derive(Clone, Copy, Debug)]
pub struct Slot { pub x: i32, pub y: i32, pub side: usize, pub cost: f32 }

pub fn is_wall(c: u8) -> bool { matches!(c, b'#' | b'X' | b'i' | b'b' | b's' | b'?' | b'!' | b'@') }
pub fn is_hung(c: u8) -> bool { is_wall(c) && !matches!(c, b'#' | b'X') }
pub fn is_wet(c: u8) -> bool { matches!(c, b'~' | b't' | b'Y') }
pub fn stands(c: u8) -> bool { matches!(c, b'P' | b'Y' | b'B' | b'C' | b'U' | b'S' | b'T' | b'F' | b'H' | b'L' | b'O' | b'G' | b'&' | b'c') }

impl Grid {
    fn new(name: &'static str, w: i32, h: i32, fill: u8) -> Grid {
        let mut g = Grid { name, w, h, c: vec![b'#'; (w * h) as usize], hang: vec![], shape: Shape::Chamber, purpose: Purpose::Any };
        for y in 1..h - 1 { for x in 1..w - 1 { g.put(x, y, fill); } }
        g
    }
    /// All rock, to be dug out.
    pub fn solid(name: &'static str, shape: Shape, w: i32, h: i32) -> Grid { Grid { name, w, h, c: vec![b'#'; (w * h) as usize], hang: vec![], shape, purpose: Purpose::Any } }
    /// Fills a rectangle: its corner, and how much each way. The outer wall stays whatever is asked.
    pub fn fill(&mut self, (x0, y0, w, h): (i32, i32, i32, i32), c: u8) { for y in y0.max(1)..(y0 + h).smaller(self.h - 1) { for x in x0.max(1)..(x0 + w).smaller(self.w - 1) { self.put(x, y, c); } } }
    pub fn dig(&mut self, r: (i32, i32, i32, i32)) { self.fill(r, b'.'); }
    /// Of ground in several pieces, only the biggest is kept.
    pub fn keep_largest(&mut self) {
        let mut piece = vec![0usize; self.c.len()];
        let mut sizes = vec![0];
        for i in 0..self.c.len() {
            if is_wall(self.c[i]) || piece[i] > 0 { continue; }
            let id = sizes.len();
            let mut q = vec![i];
            piece[i] = id;
            let mut n = 0;
            while let Some(i) = q.pop() { n += 1; for d in [1, -1, self.w, -self.w] { let j = (i as i32 + d) as usize; if !is_wall(self.c[j]) && piece[j] == 0 { piece[j] = id; q.push(j); } } }
            sizes.push(n);
        }
        let best = (1..sizes.len()).max_by_key(|&k| sizes[k]).unwrap_or(0);
        for i in 0..self.c.len() { if piece[i] != best { self.c[i] = b'#'; } }
    }
    pub fn read(p: &Prefab) -> Grid {
        let rows: Vec<&str> = p.art.trim_start_matches('\n').lines().collect();
        let (w, h) = (rows[0].len() as i32, rows.len() as i32);
        // Nobody wrote down what the drawings are, so it is told from their measure.
        let shape = if w.larger(h) >= w.smaller(h) * 2 { Shape::Gallery } else if w * h > 340 { Shape::Hall } else if w * h < 80 { Shape::Cell } else { Shape::Chamber };
        Grid { name: p.name, w, h, c: rows.concat().into_bytes(), hang: vec![], shape, purpose: Purpose::Any }
    }
    pub fn at(&self, x: i32, y: i32) -> u8 { if x < 0 || y < 0 || x >= self.w || y >= self.h { b'#' } else { self.c[(y * self.w + x) as usize] } }
    pub fn put(&mut self, x: i32, y: i32, c: u8) { let i = (y * self.w + x) as usize; self.c[i] = c; }
    pub fn count(&self, c: u8) -> usize { self.c.iter().filter(|&&k| k == c).count() }

    pub fn mirrored(mut self) -> Grid { for row in self.c.chunks_mut(self.w as usize) { row.reverse(); } self }
    fn flipped(mut self) -> Grid { self.c = self.c.chunks(self.w as usize).rev().flatten().copied().collect(); self }
    pub fn turned(mut self) -> Grid {
        self.c = (0..self.w).flat_map(|y| (0..self.h).map(move |x| (y, x))).map(|(y, x)| self.at(y, x)).collect();
        (self.w, self.h) = (self.h, self.w);
        self
    }
    pub fn varied(self, rng: &mut Rng) -> Grid {
        let mut g = if rng.chance(0.5) { self.mirrored() } else { self };
        if rng.chance(0.5) { g = g.flipped(); }
        if g.w < 18 && rng.chance(0.5) { g = g.turned(); }
        g
    }

    /// Every place a doorway may stand: two whole tiles of wall, and clear ground inside to see and step into.
    pub fn slots(&self) -> Vec<Slot> {
        let clear = |x, y| matches!(self.at(x, y), b'.' | b':' | b',' | b'w' | b'x' | b'm' | b'R' | b'~');
        let mut out = vec![];
        for (side, len) in [(0, self.h), (1, self.w), (2, self.h), (3, self.w)] {
            for k in 1..len - 2 {
                // `d` tiles into the room from the doorway's tile `s`.
                let tile = |s: i32, d: i32| match side { 0 => (self.w - 1 - d, k + s), 1 => (k + s, self.h - 1 - d), 2 => (d, k + s), _ => (k + s, d) };
                let get = |s, d| { let (x, y) = tile(s, d); self.at(x, y) };
                let ok = |s, d| { let (x, y) = tile(s, d); clear(x, y) };
                if (0..2).any(|s| !is_wall(get(s, 0)) || matches!(get(s, 0), b'X' | b'@')) || !ok(0, 1) || !ok(1, 1) || !(ok(0, 2) || ok(1, 2)) { continue; }
                let mut cost = ((2 * k + 2 - len) as f32).abs() * 0.15;
                if !(ok(0, 2) && ok(1, 2)) { cost += 5.; }
                for s in 0..2 {
                    if get(s, 1) == b'~' { cost += 3.; }
                    if get(s, 0) == b'i' { cost += 5.; } else if is_hung(get(s, 0)) { cost += 1.; }
                }
                // Something worth wanting, straight ahead.
                if (3..12).any(|d| (0..2).any(|s| matches!(get(s, d), b'$' | b'c' | b'@' | b'H'))) { cost -= 2.; }
                let (x, y) = tile(0, 0);
                out.push(Slot { x, y, side, cost });
            }
        }
        out
    }

    /// Can feet get from anywhere to anywhere?
    pub fn whole(&self) -> bool {
        let open = |i: usize| !is_wall(self.c[i]) && !stands(self.c[i]);
        let Some(first) = (0..self.c.len()).find(|&i| open(i)) else { return false };
        let mut seen = vec![false; self.c.len()];
        seen[first] = true;
        let mut q = vec![first];
        while let Some(i) = q.pop() { for d in [1, -1, self.w, -self.w] { let n = (i as i32 + d) as usize; if open(n) && !seen[n] { seen[n] = true; q.push(n); } } }
        (0..self.c.len()).all(|i| seen[i] || !open(i))
    }
}

// ---------------------------------------------------------------- rooms from rules

pub type Rule = fn(&mut Rng) -> Grid;
pub fn rules(b: Biome) -> &'static [Rule] {
    match b {
        Biome::Timber => &[stores, hall], Biome::Stone => &[hall, crypt, stores], Biome::Moss => &[grotto, tanks],
        Biome::Cistern => &[tanks, grotto, hall], Biome::Ember => &[kilns, hall], Biome::Bone => &[crypt, hall],
    }
}

/// Two rows of columns, wider apart in the middle: walk the open nave or slip along behind them.
fn hall(rng: &mut Rng) -> Grid {
    let (w, h) = (rng.int(8, 10) * 2 + 1, rng.int(11, 14));
    let mut g = Grid::new("The Colonnade", w, h, b'.');
    let step = rng.int(3, 4);
    let mut x = 3;
    while x < w / 2 - 1 { for x in [x, w - 1 - x] { g.put(x, 3, b'P'); g.put(x, h - 4, b'P'); } x += step; }
    if rng.chance(0.5) { for (x, y) in [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)] { g.put(x, y, b'#'); } }
    else { for x in [1, w - 2] { g.put(x, 1, b'U'); g.put(x, h - 2, b'S'); } }
    let y = h / 2;
    g.put(w - 3, y, b'$');
    g.put(w / 2, y, if rng.chance(0.5) { b'F' } else { b'c' });
    g.put(w - 3, y - 2, b'Z');
    g.put(w / 2 - 2, y + 2, b'Z');
    for (x, c) in [(3, b'i'), (w / 2, b'b'), (w - 4, b'i')] { g.put(x, 0, c); }
    if rng.chance(0.5) { g.mirrored() } else { g }
}

/// Dug by water: no straight walls, a pool where it went, and something small and shining at the far end.
fn grotto(rng: &mut Rng) -> Grid {
    for _ in 0..12 {
        let (w, h) = (rng.int(16, 21), rng.int(12, 15));
        let mut g = Grid::new("The Grotto", w, h, b'.');
        for y in 1..h - 1 { for x in 1..w - 1 {
            let (dx, dy) = ((2 * x + 1 - w).abs(), (2 * y + 1 - h).abs());
            if dx * 3 > w || dy * 3 > h { if rng.chance(0.46) { g.put(x, y, b'#'); } }
        } }
        for _ in 0..4 {
            let old = g.clone();
            for y in 1..h - 1 { for x in 1..w - 1 {
                let n = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).filter(|&(dx, dy)| old.at(x + dx, y + dy) == b'#').count();
                g.put(x, y, if n >= 5 { b'#' } else { b'.' });
            } }
        }
        g.shape = Shape::Cave;
        let g = g.trimmed();
        if !g.whole() || g.w < 13 || g.h < 10 || g.slots().len() < 14 || g.count(b'.') < 80 { continue; }
        let mut g = g;
        let (cx, cy) = (rng.int(g.w / 3, g.w * 2 / 3), rng.int(g.h / 3 + 1, g.h * 2 / 3));
        let (rx, ry) = (rng.int(2, 4), rng.int(1, 2));
        for y in cy - ry..=cy + ry { for x in cx - rx..=cx + rx {
            let (dx, dy) = ((x - cx) * ry, (y - cy) * rx);
            if g.at(x, y) == b'.' && dx * dx + dy * dy <= rx * rx * ry * ry + 1 { g.put(x, y, b'~'); }
        } }
        if g.at(cx, cy) == b'~' { g.put(cx, cy, b't'); }
        // Furthest from the pool: the prize, then the things that like it there.
        let mut dry: Vec<(i32, i32)> = (1..g.h - 1).flat_map(|y| (1..g.w - 1).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y) == b'.').collect();
        rng.shuffle(&mut dry);
        dry.sort_by_key(|&(x, y)| -((x - cx).abs() + (y - cy).abs()));
        for (k, c) in [(0, b'$'), (4, b'Z'), (12, b'R'), (dry.len() / 2, b'm'), (dry.len() / 3, b'c')] { let (x, y) = dry[k]; g.put(x, y, c); }
        if !g.whole() { continue; }
        g.hang = vec![b'i', b'!'];
        return g;
    }
    tanks(rng)
}

/// Water wall to wall: a dry causeway for the patient, and an island for whoever does not mind being heard.
fn tanks(rng: &mut Rng) -> Grid {
    let (w, h) = (rng.int(15, 19), rng.int(12, 14));
    let mut g = Grid::new("The Settling Tanks", w, h, b'.');
    for y in 2..h - 2 { for x in 2..w - 2 { g.put(x, y, b'~'); } }
    for x in (4..w - 3).step_by(4) { for y in [3, h - 4] { g.put(x, y, b'Y'); } }
    let (a, b, mid) = (rng.int(4, w / 2 - 2), rng.int(w / 2 + 1, w - 6), h / 2);
    for y in 1..h - 1 { let x = if y < mid { a } else { b }; for x in [x, x + 1] { g.put(x, y, b'.'); } }
    for x in a..=b + 1 { for y in [mid - 1, mid] { g.put(x, y, b'.'); } }
    // The island is off the causeway, whichever side has the room.
    let (ix, iy) = if rng.chance(0.5) { (w - 5, 3) } else { (3, h - 5) };
    for y in iy..iy + 2 { for x in ix..ix + 2 { g.put(x, y, b'.'); } }
    g.put(ix, iy, b'$');
    g.put(a + 1, mid, b'Z');
    for (x, y) in [(3, mid), (w - 4, mid)] { if g.at(x, y) == b'~' { g.put(x, y, b't'); } }
    g.put(1, 1, b'B');
    g.put(w - 2, h - 2, b'c');
    for (x, c) in [(3, b'i'), (w / 2, b'b'), (w - 4, b'i')] { g.put(x, 0, c); }
    if rng.chance(0.5) { g.mirrored() } else { g }
}

/// Rows of the dead with aisles between, some of the places empty.
fn crypt(rng: &mut Rng) -> Grid {
    let (cols, rows) = (rng.int(3, 4), rng.int(3, 4));
    let (w, h) = (cols * 4 + 3, rows * 2 + 5);
    let mut g = Grid::new("The Long Crypt", w, h, b'.');
    let (mut sleepers, prize) = (3, (rng.int(0, cols - 1), rng.int(1, rows - 1)));
    for r in 0..rows { for c in 0..cols {
        let (x, y) = (2 + c * 4 + (c >= cols / 2) as i32, 2 + r * 2);
        if (c, r) == prize { g.put(x, y, b'$'); g.put(x + 1, y, b'x'); continue; }
        if rng.chance(0.22) { g.put(x, y, if sleepers > 0 { sleepers -= 1; b'Z' } else { b',' }); g.put(x + 1, y, b','); continue; }
        g.put(x, y, b'T');
        g.put(x + 1, y, b'T');
    } }
    g.put(1, h - 2, b'U');
    g.put(w - 2, h - 2, b'U');
    g.put(w / 2, h - 2, b'Z');
    for (x, c) in [(1, b'b'), (w / 2, b'i'), (w - 2, b'b')] { g.put(x, 0, c); }
    g
}

/// Stacks in staggered rows: no straight line of sight, no straight line of flight.
fn stores(rng: &mut Rng) -> Grid {
    let (w, h) = (rng.int(15, 19), rng.pick(&[10, 13]).to_owned());
    let mut g = Grid::new("The Stores", w, h, b'.');
    let mut pockets = vec![];
    for y in (2..h - 2).step_by(3) {
        let mut x = rng.int(2, 3);
        while x < w - 3 {
            let run = rng.int(2, 4).smaller(w - 2 - x);
            for k in 0..run { g.put(x + k, y, if rng.chance(0.7) { b'C' } else { b'B' }); }
            if rng.chance(0.4) { g.put(x, y + 1, b'B'); pockets.push((x + 1, y + 1)); }
            x += run + rng.int(1, 2);
        }
    }
    for (k, c) in b"$ZcR".iter().copied().enumerate() {
        let at = pockets.get(k).copied().unwrap_or((rng.int(2, w - 3), h - 3));
        if g.at(at.0, at.1) == b'.' { g.put(at.0, at.1, c); }
    }
    for x in (2..w - 2).step_by(4) { let c = *rng.pick(b"sib"); g.put(x, 0, c); }
    g
}

/// Fires in a ring and columns in their light: every shadow in here is somebody's shape.
fn kilns(rng: &mut Rng) -> Grid {
    let (w, h) = (rng.int(8, 9) * 2 + 1, rng.int(12, 13));
    let mut g = Grid::new("The Kilns", w, h, b'.');
    let turn = rng.int(0, 1);
    for (r, y) in [3, h / 2, h - 4].into_iter().enumerate() { for (c, x) in (3..w - 2).step_by(4).enumerate() {
        g.put(x, y, if (r + c) as i32 % 2 == turn { b'F' } else { b'P' });
    } }
    for (x, y) in [(1, 1), (w - 2, h - 2)] { g.put(x, y, b'C'); }
    for (x, y) in [(2, 1), (1, 2)] { g.put(x, y, b','); }
    g.put(w - 2, 1, b'$');
    g.put(1, h - 2, b'c');
    g.put(5, h / 2 - 1, b'Z');
    g.put(w - 6, h / 2 + 1, b'Z');
    for (x, c) in [(4, b'b'), (w - 5, b'b')] { g.put(x, 0, c); }
    g
}

impl Grid {
    /// Cut down to what is open, with one ring of wall.
    pub fn trimmed(self) -> Grid {
        let open: Vec<(i32, i32)> = (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))).filter(|&(x, y)| !is_wall(self.at(x, y))).collect();
        let (x0, x1) = (open.iter().map(|p| p.0).min().unwrap_or(1), open.iter().map(|p| p.0).max().unwrap_or(1));
        let (y0, y1) = (open.iter().map(|p| p.1).min().unwrap_or(1), open.iter().map(|p| p.1).max().unwrap_or(1));
        let mut g = Grid::new(self.name, x1 - x0 + 3, y1 - y0 + 3, b'.');
        (g.shape, g.purpose) = (self.shape, self.purpose);
        for y in 1..g.h - 1 { for x in 1..g.w - 1 { g.put(x, y, self.at(x0 + x - 1, y0 + y - 1)); } }
        g
    }
}
