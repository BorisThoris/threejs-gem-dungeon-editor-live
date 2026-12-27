//! What runs and lies on the floor, as the card sees it: a picture with a texel for every cell there could be, which the
//! floor's own shader (`level.wgsl`) reads and gives its ragged edge. Under the cells is one row that says what each stuff
//! looks like, straight from the bank. What the card has in blue is what has been left on the floor there: char, frost, damp. A frame sends only the corner of it that has changed, and mostly nothing has.

use crate::gpu::Gpu;
use crate::level::{MAP, solid};
use crate::lens;
use gem_core::World;
use gem_core::map::Floor;
use gem_core::wet::Cell;
use gem_core::inspect::Lens;
use gem_core::litter::Fallen;
use gem_core::places::Which;
use gem_core::snow::Flakes;
use gem_core::traces::Trace;
use gem_core::tuning::wet::CELLS;
use gem_matter::{Meet, Stuff, bank::{MEETINGS, MOST, carries, lumpy, sears, slick, stands_up}};

/// Cells across the picture, and down.
pub const WIDE: usize = MAP * CELLS as usize;
const POCKET_BYTES: usize = 6;
const POCKET_TAG: u8 = 128;
pub(crate) const POCKET_ROWS: usize = (gem_core::tuning::wet::POOLS_MAX * POCKET_BYTES).div_ceil(WIDE * 4);
const _: () = assert!(gem_core::paving::TILE / CELLS == 6 && Stuff::ALL.len() < 64);
/// Texels a stuff has in the row under the cells: colour and glow; gloss, pattern, whether it is frozen, and how coarse a heap of it is; its colour through the lens.
const ROW: usize = 3;
/// Where in that row the looks of what grows begin, two texels each: behind all the stuffs there may be. `level.wgsl` has it too.
const GROWERS: usize = ROW * MOST;
/// Depths told apart. Few, so that drying seldom crosses from one to the next.
const DEPTHS: f32 = 12.;
/// So many steps of wet there are between two of them. `level.wgsl` reads them back.
const WET: f32 = 15.;
/// Seconds between looks at how deep things are, while no cell comes or goes.
const LOOK: f32 = 0.25;
/// The same for snow and leaves, which are slow and lie everywhere at once, and how long one look at all of them takes: some rows in
/// each frame, for there are very many cells.
const SNOW_LOOK: f32 = 1.;
const PASS: f32 = 0.25;
/// How long a charge can be seen running through the wet.
pub const ARC: f32 = 0.32;
/// How much of what a pool of ice can be a tile's thickness of it looks like.
const CLEAR: f32 = 2.;
/// Light of its own from which a pool lights the room too, 0 to 255.
const SHINES: u8 = 128;

/// Corners of what changed, the far ones just past it.
type Patch = (usize, usize, usize, usize);
/// Cells across a square of the card that is sent by itself when all of it has been looked at: a leaf here and one there are not
/// worth all that lies between them.
const SQUARE: usize = 64;
const SQUARES: usize = WIDE / SQUARE;
fn takes_in(p: &mut Option<Patch>, x: usize, y: usize) { let q = p.unwrap_or((x, y, x + 1, y + 1)); *p = Some((q.0.min(x), q.1.min(y), q.2.max(x + 1), q.3.max(y + 1))); }

#[derive(Default)]
pub struct Pools {
    /// What the card has, and what it should have. r: one more than the stuff, g: how deep, or r and g are a tagged pocket index.
    /// b: `left_here`, and `CHARGED` if a
    /// charge runs through it, a: what grows over it, as `growing` packs it.
    card: Vec<[u8; 4]>, now: Vec<[u8; 4]>, wet: Vec<u32>, was: Vec<u32>,
    /// Cells at the foot of walls that stand in wet ground, and what is written of that. Once for a floor.
    feet: Vec<(u32, u8)>,
    /// Seconds until the snow is looked at again, what it was then, and which rows the look that is under way has still to go through.
    thaw: f32, flakes: u32, rows: std::ops::Range<usize>, /// Whether any lay while it went on.
    lay: bool, /// Whether snow or its melt may be in any cell of the card.
    pub lies: bool, /// What has to be sent.
    new: Vec<Patch>,
    /// What came off the walls, where nothing else lies, and how wet the feet of walls are; which cells have some, those that have to be looked at again for it, and which tiles it is on.
    base: Vec<[u8; 4]>, under: Vec<u32>, gone: Vec<u32>, on: Vec<u32>, crumbs: Option<(Which, u32, usize)>,
    rev: u32, floor: Option<Which>, wait: f32, lens: Option<Lens>,
    pockets: Vec<u8>, pockets_changed: bool,
    /// Cells a charge is in, where they are, and for how long it has been.
    struck: Vec<u32>, pub sparks: Vec<(f32, f32)>, pub since: f32,
    /// Pools that light the room: where, their colour, and how much of them there is, up to 1.
    pub lights: Vec<(f32, f32, [u8; 3], f32)>,
}

impl Pools {
    pub fn frame(&mut self, gpu: &Gpu, floor: &Floor, world: Option<&World>, lens: Lens, dt: f32) {
        if self.lens != Some(lens) { self.lens = Some(lens); gpu.send_ground(0, WIDE, bytemuck::cast_slice(&names(lens)), WIDE, (WIDE, 1)); }
        self.since += dt;
        self.crumbs(floor);
        self.follow(world, dt);
        if std::mem::take(&mut self.pockets_changed) && !self.pockets.is_empty() {
            let (rows, left) = (self.pockets.len() / (WIDE * 4), self.pockets.len() % (WIDE * 4));
            if rows > 0 { gpu.send_ground(0, crate::gpu::POCKETS, &self.pockets, WIDE, (WIDE, rows)); }
            if left > 0 { gpu.send_ground(0, crate::gpu::POCKETS + rows, &self.pockets[rows * WIDE * 4..], WIDE, (left / 4, 1)); }
        }
        for (x0, y0, x1, y1) in self.new.drain(..) { gpu.send_ground(x0, y0, bytemuck::cast_slice(&self.card[y0 * WIDE + x0..]), WIDE, (x1 - x0, y1 - y0)); }
    }

    /// Brings `card` up to the world, and says which parts of it are not what they were.
    fn follow(&mut self, world: Option<&World>, dt: f32) -> Option<&[Patch]> {
        self.new.clear();
        let (rev, floor) = (world.map_or(0, |w| w.pools.rev.wrapping_add(w.growth.rev).wrapping_add(w.lake.rev).wrapping_add(w.floor.walls.rev)), world.map(|w| w.floor.which()));
        self.wait -= dt;
        let over = !self.struck.is_empty() && self.since > ARC;
        if over { self.struck.clear(); self.sparks.clear(); }
        let same = (rev, floor) == (self.rev, self.floor) && self.gone.is_empty();
        self.thaw -= dt;
        let flakes = world.map_or(0, |w| w.snow.rev.wrapping_add(w.litter.rev));
        let (other, high) = (floor != self.floor, high(world));
        let lies = world.is_some_and(|w| w.snow.lies());
        if self.rows.is_empty() && flakes != self.flakes && self.thaw <= 0. { (self.flakes, self.thaw, self.rows, self.lay) = (flakes, SNOW_LOOK, 0..high, false); }
        // Another floor is looked at whole, and at once.
        if other { (self.flakes, self.thaw, self.rows, self.lay) = (flakes, SNOW_LOOK, 0..0, lies); }
        self.lay |= lies;
        let from = self.rows.start;
        let to = self.rows.end.min(from + (high as f32 * dt / PASS).ceil() as usize);
        let ends = other || from < to && to == self.rows.end;
        // The card has the last of it a moment longer than the world.
        self.lies = lies || self.lies && !(ends && !self.lay);
        self.rows.start = to;
        if !same || over || self.wait <= 0. && !(self.wet.is_empty() && world.is_none_or(|w| w.traces.cells.is_empty())) {
            if other {
                self.base.resize(WIDE * WIDE, [0; 4]);
                let new = world.map_or(vec![], |w| feet(&w.floor));
                for (i, _) in std::mem::replace(&mut self.feet, new) { self.base[i as usize][2] = 0; self.gone.push(i); }
                for (i, k) in &self.feet { let own = &mut self.base[*i as usize][2]; *own = (*own).max(*k); self.gone.push(*i); }
            }
            (self.rev, self.floor, self.wait) = (rev, floor, LOOK);
            self.write(world, other);
        }
        if other { self.rows_look(world, 0..WIDE, WIDE); } else if from < to { self.rows_look(world, from..to, WIDE.min(world.map_or(0, |w| w.snow.w as usize))); }
        (!self.new.is_empty()).then_some(&self.new)
    }

    /// What came off the walls and nobody has touched is on the card as it will be when it is real: whatever else there is goes over it.
    fn crumbs(&mut self, f: &Floor) {
        let key = Some((f.which(), f.crumbs.rev, f.crumbs.lie.len()));
        if key == self.crumbs { return; }
        let fresh = self.crumbs.is_none_or(|k| k.0 != f.which());
        self.crumbs = key;
        self.base.resize(WIDE * WIDE, [0; 4]);
        if let Some(gone) = crate::heaps::went(&mut self.on, f, fresh) {
            // With the cells of the wall beside it.
            for t in gone { for y in -1..=CELLS { for x in -1..=CELLS {
                let (tx, ty) = (t as i32 % f.w, t as i32 / f.w);
                let (x, y) = (tx * CELLS + x, ty * CELLS + y);
                let own = (x.div_euclid(CELLS), y.div_euclid(CELLS));
                if x < 0 || y < 0 || x >= WIDE as i32 || y >= WIDE as i32 || own != (tx, ty) && !solid(f, own.0, own.1) { continue; }
                let i = y as usize * WIDE + x as usize;
                self.base[i][..2].fill(0);
                self.gone.push(i as u32);
            } } }
            return;
        }
        for i in &self.under { self.base[*i as usize][..2].fill(0); }
        self.gone.append(&mut self.under);
        let across = f.w * CELLS;
        let cells: Vec<Cell> = f.crumbs.lie.iter().flat_map(|s| s.cells(f)).collect();
        // The walls beside it first, as with all that lies.
        for walls in [true, false] { for c in &cells {
            let (x, y) = (c.at as i32 % across, c.at as i32 / across);
            let [stuff, deep] = lies(c);
            for (dx, dy) in if walls { &ROUND[..] } else { &[(0, 0)] } {
                let (x, y) = (x + dx, y + dy);
                if x < 0 || y < 0 || x >= WIDE as i32 || y >= WIDE as i32 || walls && !solid(f, x.div_euclid(CELLS), y.div_euclid(CELLS)) { continue; }
                let i = y as usize * WIDE + x as usize;
                (self.base[i][0], self.base[i][1]) = (stuff, deep);
                self.under.push(i as u32);
            }
        } }
        self.gone.extend(&self.under);
    }

    /// Puts down what lies there, but for snow and leaves. `whole`: all of the card is looked at after this.
    fn write(&mut self, world: Option<&World>, whole: bool) {
        for of in [&mut self.card, &mut self.now, &mut self.base] { of.resize(WIDE * WIDE, [0; 4]); }
        std::mem::swap(&mut self.was, &mut self.wet);
        self.was.append(&mut self.gone);
        self.wet.clear();
        for i in &self.was { self.now[*i as usize] = self.base[*i as usize]; }
        self.lights.clear();
        let mut pockets = Vec::new();
        if let Some(w) = world {
            let across = w.pools.w.max(1);
            let place = |x: i32, y: i32| (x >= 0 && y >= 0 && x < WIDE as i32 && y < WIDE as i32).then_some(y as usize * WIDE + x as usize);
            let texel = |c: &Cell| { let [stuff, deep] = lies(c); [stuff, deep, left_here(w, c.at), 0] };
            // First what has been left there, so that whatever lies on it goes over it.
            for c in &w.traces.cells {
                let (x, y, left) = (*c as i32 % across, *c as i32 / across, left_here(w, *c));
                if left == 0 { continue; }
                if let Some(i) = place(x, y) { self.now[i][2] = over(self.now[i][2], left); self.wet.push(i as u32); }
                let edge = |v: i32| match v.rem_euclid(CELLS) { 0 => -1, k if k == CELLS - 1 => 1, _ => 0 };
                for (dx, dy) in [(edge(x), 0), (0, edge(y)), (edge(x), edge(y))] {
                    let (x, y) = (x + dx, y + dy);
                    if (dx, dy) == (0, 0) || !solid(&w.floor, x.div_euclid(CELLS), y.div_euclid(CELLS)) { continue; }
                    if let Some(i) = place(x, y) { self.now[i][2] = over(self.now[i][2], left); self.wet.push(i as u32); }
                }
            }
            // It lies right up to a wall, so the wall has it too: or the edge would be drawn where the wall begins. What was left there the wall has already.
            for c in &w.pools.cells {
                let (x, y) = (c.at as i32 % across, c.at as i32 / across);
                for (dx, dy) in ROUND {
                    let (x, y) = (x + dx, y + dy);
                    if !solid(&w.floor, x.div_euclid(CELLS), y.div_euclid(CELLS)) { continue; }
                    if let Some(i) = place(x, y) { let [stuff, deep] = lies(c); self.now[i] = [stuff, deep, self.now[i][2], 0]; self.wet.push(i as u32); }
                }
            }
            // The ice of a lake is ice like any other, and what lies on it goes over it.
            for (at, thick) in w.lake.cells(w.floor.w) {
                let stands = Stuff::Ice.row().flow.map_or(0.1, |f| f.stands);
                let c = Cell { at, stuff: Stuff::Ice, deep: stands * (thick * CLEAR).clamp(0.3, 1.), warm: 0., under: None, wet: 0., on: 0. };
                if let Some(i) = place(at as i32 % across, at as i32 / across) { let was = self.now[i][2]; self.now[i] = texel(&c); self.now[i][2] = over(was, self.now[i][2]); self.wet.push(i as u32); }
            }
            for c in &w.pools.cells {
                let (x, y) = (c.at as i32 % across, c.at as i32 / across);
                if let Some(i) = place(x, y) {
                    let was = self.now[i][2];
                    let mut cell = texel(c);
                    if let Some(mask) = w.pool_paving_mask(c) {
                        let k = pockets.len() / POCKET_BYTES;
                        pockets.extend(pocket(mask, [cell[0], cell[1]]));
                        (cell[0], cell[1]) = (POCKET_TAG | (k & 127) as u8, (k >> 7) as u8);
                    }
                    cell[2] = over(was, cell[2]);
                    self.now[i] = cell;
                    self.wet.push(i as u32);
                }
                let row = c.stuff.row();
                if let Some(f) = row.flow.filter(|_| row.glow >= SHINES) {
                    // Cells within a tile or so of each other are one light.
                    let ((x, y), much) = (w.pools.spot(c.at), c.deep / f.stands / 12.);
                    match self.lights.iter_mut().find(|l| (l.0 - x).hypot(l.1 - y) < 1.2) {
                        Some(l) => { let k = much / (l.3 + much); (l.0, l.1, l.3) = (l.0 + (x - l.0) * k, l.1 + (y - l.1) * k, l.3 + much); }
                        None => if self.lights.len() < 8 { self.lights.push((x, y, f.rgb, much)); },
                    }
                }
            }
            // What grows lies over all that, and against the walls as well.
            for pass in [true, false] { for c in &w.growth.cells {
                let (x, y) = (c.at as i32 % across, c.at as i32 / across);
                let mut put = |x: i32, y: i32| if let Some(i) = place(x, y) { self.now[i][3] = growing(c.stuff, c.deep); self.wet.push(i as u32); };
                if !pass { put(x, y); continue; }
                for (dx, dy) in ROUND { if solid(&w.floor, (x + dx).div_euclid(CELLS), (y + dy).div_euclid(CELLS)) { put(x + dx, y + dy); } }
            } }
            for l in &mut self.lights { l.3 = l.3.min(1.); }
            for c in &self.struck { if let Some(i) = place(*c as i32 % across, *c as i32 / across) { self.now[i][2] |= CHARGED; self.wet.push(i as u32); } }
        }
        pockets.resize(pockets.len().next_multiple_of(4), 0);
        if self.pockets != pockets { self.pockets = pockets; self.pockets_changed = true; }
        // Snow and leaves are where nothing else lies: the byte that says how deep is free there. See `on_open`.
        if whole { return; }
        let mut patch = None;
        for i in self.was.iter().chain(&self.wet).map(|i| *i as usize) { let (x, y) = (i % WIDE, i / WIDE); let (f, l) = open(world, x, y); if looks(&mut self.now[i], &mut self.card[i], self.base[i], f, l) { takes_in(&mut patch, x, y); } }
        self.new.extend(patch);
    }
    /// Goes through the first `across` cells of some rows for snow and leaves. Past the ground there is nothing that could change.
    fn rows_look(&mut self, world: Option<&World>, rows: std::ops::Range<usize>, across: usize) {
        if self.card.is_empty() { return; }
        let (wide, high) = (world.map_or(0, |w| (w.snow.w as usize).min(WIDE)), high(world));
        let mut squares = [None; SQUARES * SQUARES];
        for y in rows {
            let row = y * WIDE..y * WIDE + across;
            let (now, card) = (&mut self.now[row.clone()], &mut self.card[row]);
            let lies = world.filter(|w| y < high && w.snow.cells.len() == w.litter.cells.len() && !w.snow.cells.is_empty()).map_or((&[][..], &[][..]), |w| { let row = y * w.snow.w as usize..y * w.snow.w as usize + wide; (&w.snow.cells[row.clone()], &w.litter.cells[row]) });
            let n = lies.0.len();
            let base = &self.base[y * WIDE..][..WIDE];
            let mut look = |x: usize, now: &mut [u8; 4], card: &mut [u8; 4], f: Flakes, l: Fallen| if looks(now, card, base[x], f, l) { takes_in(&mut squares[y / SQUARE * SQUARES + x / SQUARE], x, y); };
            for (x, ((now, card), (f, l))) in now[..n].iter_mut().zip(&mut card[..n]).zip(lies.0.iter().zip(lies.1)).enumerate() { look(x, now, card, *f, *l); }
            for (x, (now, card)) in now[n..].iter_mut().zip(&mut card[n..]).enumerate() { let (f, l) = open(world, n + x, y); look(n + x, now, card, f, l); }
        }
        self.new.extend(squares.into_iter().flatten());
    }

    /// A charge comes down here: every cell it can run to from there, through standing water as well, as the rules have it.
    pub fn strike(&mut self, w: &World, x: f32, y: f32) {
        let (wide, high) = (w.pools.w, w.pools.h);
        if wide == 0 { return; }
        // Not through the ice on it, though.
        let mut runs = vec![None; (wide * high) as usize];
        for c in &w.pools.cells { runs[c.at as usize] = Some(carries(c.stuff) || c.under.is_some_and(|u| carries(u.0))); }
        let wet = |c: i32| runs[c as usize].unwrap_or_else(|| w.wades((c % wide) as f32 / CELLS as f32 + 0.1, (c / wide) as f32 / CELLS as f32 + 0.1));
        let (cx, cy) = ((x * CELLS as f32) as i32, (y * CELLS as f32) as i32);
        let near = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (cx + a, cy + b))).filter(|c| c.0 >= 0 && c.1 >= 0 && c.0 < wide && c.1 < high).map(|c| c.1 * wide + c.0).find(|c| wet(*c));
        let Some(first) = near else { return };
        let mut been = vec![false; runs.len()];
        been[first as usize] = true;
        self.struck.clear();
        self.struck.push(first as u32);
        let mut k = 0;
        while k < self.struck.len() && k < gem_core::tuning::wet::POOLS_MAX {
            let at = self.struck[k] as i32;
            k += 1;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (at % wide + dx, at / wide + dy);
                if nx < 0 || ny < 0 || nx >= wide || ny >= high { continue; }
                let n = ny * wide + nx;
                if !been[n as usize] && wet(n) { been[n as usize] = true; self.struck.push(n as u32); }
            }
        }
        self.sparks.clear();
        self.sparks.extend(self.struck.iter().map(|c| w.pools.spot(*c)));
        self.since = 0.;
        // Whatever `rev` says, this has to go up.
        self.rev = w.pools.rev.wrapping_sub(1);
    }
}

/// The cells about one.
const ROUND: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
/// The first 36 bits are its wet grains, then six bits for the material and four for its apparent depth.
fn pocket(mask: u64, [stuff, deep]: [u8; 2]) -> [u8; POCKET_BYTES] {
    let depth = (deep as f32 * DEPTHS / 255.).round() as u64;
    let bytes = (mask | (stuff as u64) << 36 | depth << 42).to_le_bytes();
    [bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]]
}

/// What lies in a cell, and how deep, as the card has it.
fn lies(c: &Cell) -> [u8; 2] {
    let stands = c.stuff.row().flow.map_or(1., |f| f.stands);
    // What lies thin on something else is as good as that deep.
    let below = c.under.map_or(0., |u| 0.7 * u.1 / u.0.row().flow.map_or(1., |f| f.stands));
    // How wet it is, if it heaps, is what is missing to the next depth.
    let wet = (gem_core::sands::full(c) * WET).round() as u8;
    [c.stuff as u8 + 1, (((c.deep / stands).max(below) * DEPTHS).ceil().clamp(1., DEPTHS) * 255. / DEPTHS) as u8 - wet]
}
/// Rows of the picture that have ground.
fn high(world: Option<&World>) -> usize { world.map_or(0, |w| (w.snow.h as usize).min(WIDE)) }
/// What snow and what leaves lie in a cell of the picture.
fn open(world: Option<&World>, x: usize, y: usize) -> (Flakes, Fallen) {
    let Some(w) = world.filter(|w| x < w.snow.w as usize && y < w.snow.h as usize) else { return Default::default() };
    let c = y * w.snow.w as usize + x;
    (w.snow.cells.get(c).copied().unwrap_or_default(), w.litter.cells.get(c).copied().unwrap_or_default())
}
/// What fire, cold and water have left in a cell, as `left` in the shader takes it apart: three bits of char, two of frost and
/// two of damp. The top bit is `CHARGED`.
fn left_here(w: &World, cell: u32) -> u8 { let k = |t| w.traces.level(t, cell); k(Trace::Char) >> 5 | k(Trace::Rime) >> 6 << 3 | k(Trace::Damp) >> 6 << 5 }
/// Two of them in one cell: of each kind as much as there is more of.
fn over(a: u8, b: u8) -> u8 { [7, 3 << 3, 3 << 5].into_iter().fold(0, |s, m| s | (a & m).max(b & m)) }
/// Every cell on either side of the line where a wall stands on open floor, and how wet the ground is there. Out in the country it
/// is as wet as the last rain has made it, and that the shader knows.
fn feet(f: &Floor) -> Vec<(u32, u8)> {
    if f.is_land() { return vec![]; }
    let mut out = vec![];
    for i in 0..f.tiles.len() {
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        if !solid(f, x, y) { continue; }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if solid(f, x + dx, y + dy) { continue; }
            let k = ((f.wet_ground(x, y) * 3.).round() as u8) << 5;
            if k == 0 { break; }
            let side = |d: i32, u: i32| match d { 1 => (CELLS - 1, CELLS), -1 => (0, -1), _ => (u, u) };
            for u in 0..CELLS {
                let ((ax, bx), (ay, by)) = (side(dx, u), side(dy, u));
                for (cx, cy) in [(ax, ay), (bx, by)] {
                    let (cx, cy) = (x * CELLS + cx, y * CELLS + cy);
                    if cx >= 0 && cy >= 0 && cx < WIDE as i32 && cy < WIDE as i32 { out.push((cy as u32 * WIDE as u32 + cx as u32, k)); }
                }
            }
        }
    }
    out
}
/// A charge runs through the cell, in the same byte.
const CHARGED: u8 = 128;

/// Brings one cell up to what lies on open ground there, if nothing else does, and says whether the card had something else.
#[inline]
fn looks(now: &mut [u8; 4], card: &mut [u8; 4], base: [u8; 4], f: Flakes, l: Fallen) -> bool {
    // Most ground is bare, and was.
    if f.deep | f.wet | l.deep == 0 && u32::from_ne_bytes(*now) | u32::from_ne_bytes(*card) == 0 { return false; }
    // Snow and leaves come down on what fell off the walls as well, and it is there again when they are gone.
    if base[0] != 0 && (now[0] == 0 || now[..2] == base[..2]) {
        if f.deep | l.deep != 0 { now[0] = 0; } else { (now[0], now[1]) = (base[0], base[1]); if now[3] < 8 { now[3] = 0; } }
    }
    if now[0] == 0 { let (lies, hue) = on_open(f, l); now[1] = lies; if now[3] < 8 { now[3] = hue; } }
    if card == now { return false; }
    *card = *now;
    true
}
/// Snow as `gem_core::snow::shown` has it; and where there is none, how thick leaves lie, 1 to 3, in the bits for how packed it is.
/// Then whose leaves they are, which is less than any number that `growing` gives.
fn on_open(f: Flakes, l: Fallen) -> (u8, u8) { let s = gem_core::snow::shown(f); if f.deep > 0 { (s, 0) } else { (s & 0b1100 | gem_core::litter::shown(l.deep), if l.deep > 0 { l.hue } else { 0 }) } }

/// Which of the stuffs that grow it is, counted from 1 by themselves: there is room for 62 of those, however many others there are.
fn grower(s: Stuff) -> u8 {
    static ALL: std::sync::OnceLock<[u8; Stuff::ALL.len()]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| { let mut n = 0; Stuff::ALL.map(|s| { n += s.written().grows.is_some() as u8; n }) })[s as usize]
}
/// What grows in a cell, in one number: four thicknesses to a stuff. Codes below eight are for litter.
pub(crate) fn growing(s: Stuff, deep: f32) -> u8 { (grower(s) + 1) * 4 + (deep * 4.).ceil().clamp(1., 4.) as u8 - 1 }
/// The pattern a stuff goes by where colour is not enough, as `weave` in the shader numbers them. The bank says which.
fn weave(s: Stuff) -> u8 {
    let eats = MEETINGS.iter().any(|m| m.0 == s && m.2 == Meet::Eat);
    if sears(s) { 3 } else if slick(s) { if carries(s) { 7 } else { 1 } } else if eats { if carries(s) { 4 } else { 6 } } else if carries(s) { 2 } else { 5 }
}
/// How big the grains of what heaps are, by how hard they are: 0 for what does not, from there up in eighties, and 255 for lumps.
fn coarse(s: Stuff) -> u8 { if lumpy(s) { 255 } else if stands_up(s) { (s.row().edge / 2.).clamp(1., 3.) as u8 * 80 } else { 0 } }
/// The row under the cells, for one lens.
fn names(lens: Lens) -> Vec<[u8; 4]> {
    let (mut row, mut grown) = (vec![[0; 4]; WIDE], vec![]);
    for (s, to) in Stuff::ALL.iter().zip(row.as_chunks_mut::<ROW>().0) {
        let r = s.row();
        if let Some(g) = r.grows {
            let at = GROWERS + (grower(*s) as usize - 1) * 2;
            grown.push((at, [g.rgb[0], g.rgb[1], g.rgb[2], g.light]));
            if let Some(c) = lens::pool(lens, *s) { grown.push((at + 1, [c[0], c[1], c[2], 255])); }
        }
        let Some(rgb) = r.flow.map(|f| f.rgb).or(s.rgb().filter(|_| r.grows.is_none())) else { continue };
        // What something slaked to is powder that was wet, and darker than a lump of it.
        let rgb = if MEETINGS.iter().any(|m| m.2 == Meet::Slake(*s)) { rgb.map(|c| (c as f32 * 0.53) as u8) } else { rgb };
        to[0] = [rgb[0], rgb[1], rgb[2], r.glow];
        to[1] = [r.gloss * 17, weave(*s) * 36, r.warmth.melts.is_some() as u8 * 255, coarse(*s)];
        // Only a colour that stands for the stuff goes with its pattern.
        if let Some(c) = lens::pool(lens, *s) { to[2] = [c[0], c[1], c[2], if lens == Lens::Stuff { 255 } else { 190 }]; }
    }
    for (at, look) in grown { row[at] = look; }
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wet() -> World { let mut w = World::lab(5); w.lab_pour(Stuff::Water, 9.5, 7.); w }

    #[test]
    fn only_what_changed_goes_up() {
        let (mut w, mut p) = (wet(), Pools::default());
        assert!(p.follow(Some(&w), 1.).is_some());
        assert!(p.follow(Some(&w), 1.).is_none(), "nothing happened");
        // Dries by less than can be told apart: looked at, not sent.
        for c in &mut w.pools.cells { c.deep -= 1e-4; }
        assert!(p.follow(Some(&w), 1.).is_none());
        for c in &mut w.pools.cells { c.deep *= 0.5; }
        assert!(p.follow(Some(&w), 0.01).is_none(), "not looked at every frame");
        assert!(p.follow(Some(&w), 1.).is_some());
    }

    #[test]
    fn a_shallow_pool_sends_its_wet_grains_instead_of_a_solid_cell() {
        use gem_core::map::Options;
        use gem_core::tuning::EYE_H;
        let mut w = World::lab_on(Floor::generate(0, 1, Options::default()));
        let (x, y) = (41.5, 13.125);
        let from = (x - 0.44, y);
        w.lab_stand(from.0, from.1);
        w.lab_pick();
        w.lab_strikes(from, (x, y), -((EYE_H - 0.1) / 0.44_f32).atan(), false);
        let (wx, wy) = w.floor.paving_cuts().filter(|(_, roof, _)| !roof).flat_map(|(_, _, grains)| grains.iter()).find_map(|&[u, v, _]| {
            let (a, b) = (u.div_euclid(6) * 6, v.div_euclid(6) * 6);
            let only = w.floor.paving_cuts().flat_map(|(_, _, g)| g.iter()).filter(|&&[x, y, _]| (a..a + 6).contains(&x) && (b..b + 6).contains(&y)).count();
            (only < 36).then_some(((u as f32 + 0.5) * gem_matter::GRAIN, (v as f32 + 0.5) * gem_matter::GRAIN))
        }).expect("a cut meets unbroken grain within a pool cell");
        w.lab_strew(Stuff::Water, wx, wy, 0.003);
        let (at, mask) = w.pools.cells.iter().find_map(|c| w.pool_paving_mask(c).map(|mask| (c.at, mask))).expect("a partially wet cut");
        assert!(mask > 0 && mask.count_ones() < 36);
        let mut p = Pools::default();
        p.follow(Some(&w), 1.);
        let i = (at as usize / w.pools.w as usize) * WIDE + at as usize % w.pools.w as usize;
        let [tag, row, _, _] = p.card[i];
        assert_eq!(tag & POCKET_TAG, POCKET_TAG);
        let start = ((tag & 127) as usize + 128 * row as usize) * POCKET_BYTES;
        let mut raw = [0; 8];
        raw[..POCKET_BYTES].copy_from_slice(&p.pockets[start..start + POCKET_BYTES]);
        let raw = u64::from_le_bytes(raw);
        assert_eq!(raw & ((1 << 36) - 1), mask);
        assert_eq!(raw >> 36 & 63, Stuff::Water as u64 + 1);
        assert!(p.pockets_changed);
        w.lab_strew(Stuff::Water, wx, wy, 1.);
        assert!(p.follow(Some(&w), 1.).is_some());
        assert_eq!(p.card[i][0], Stuff::Water as u8 + 1);
        assert!(p.pockets.is_empty(), "the filled pool uses its ordinary cell again");
    }

    #[test]
    fn wet_grain_table_fits_the_ground_texture() {
        let shader = include_str!("shaders/level.wgsl");
        let row: usize = shader.split_once("const POCKET_AT: i32 = ").unwrap().1.split(';').next().unwrap().parse().unwrap();
        assert_eq!(row, crate::gpu::POCKETS);
        let grain = 1 << 35;
        assert_eq!(pocket(grain, [Stuff::Water as u8 + 1, 255]), [0, 0, 0, 0, 200, 48]);
    }

    /// The foot of a wall is as dark as the ground there is wet, and no wall is because it is a wall.
    #[test]
    fn a_wall_is_damp_where_its_ground_is() {
        let (mut wet, mut dry) = (0, 0);
        for seed in 1..5 {
            let w = World::new(seed, gem_core::data::Delver::ALL[0]);
            let at: std::collections::HashMap<u32, u8> = feet(&w.floor).into_iter().collect();
            for i in 0..w.floor.tiles.len() as i32 {
                let (x, y) = (i % w.floor.w, i / w.floor.w);
                if !solid(&w.floor, x, y) || solid(&w.floor, x + 1, y) || solid(&w.floor, x + 2, y) { continue; }
                let there = at.contains_key(&((y * CELLS + 1) as u32 * WIDE as u32 + ((x + 1) * CELLS) as u32));
                let is = w.floor.wet_ground(x, y) > 0.17;
                assert!(there || !is, "{seed} {x} {y}");
                if is { wet += 1; } else { dry += 1; }
            }
        }
        assert!(wet > 20 && dry > 20, "{wet} wet, {dry} dry");
        assert_eq!((over(3 << 5 | 2, 1 << 5 | 5), over(1 << 3, 2 << 3 | 1)), (3 << 5 | 5, 2 << 3 | 1));
        // Water that was spilt before one leaves it so as well, until that has dried.
        let mut w = World::lab(5);
        w.mobs.clear();
        assert!(feet(&w.floor).is_empty());
        w.lab_pour(Stuff::Water, 9.5, 2.3);
        for _ in 0..60 { w.step(&gem_core::Input::default()); }
        let mut p = Pools::default();
        p.follow(Some(&w), 1.);
        let c = p.card[(2 * CELLS) as usize * WIDE + (9 * CELLS + 1) as usize];
        assert!(c[2] >> 5 & 3 > 0, "{c:?}");
    }

    #[test]
    fn what_came_off_the_walls_is_on_the_card_as_it_is_once_it_is_real() {
        let mut w = World::lab_on(Floor::generate(7, 1, Default::default()));
        w.mobs.clear();
        let mut p = Pools::default();
        p.crumbs(&w.floor);
        assert!(p.follow(Some(&w), 1.).is_some());
        let was = p.card.clone();
        let s = w.floor.crumbs.lie[w.floor.crumbs.lie.len() / 2];
        let c = s.cells(&w.floor)[0].at as usize;
        let i = c / (w.floor.w * CELLS) as usize * WIDE + c % (w.floor.w * CELLS) as usize;
        assert_eq!(was[i][0], s.of as u8 + 1);
        // Snow lies on it, and when that is gone it is there again.
        let all = (w.floor.w * w.floor.h * CELLS * CELLS) as usize;
        (w.snow.w, w.snow.h, w.litter.w, w.litter.h) = (w.floor.w * CELLS, w.floor.h * CELLS, w.floor.w * CELLS, w.floor.h * CELLS);
        w.snow.cells.resize(all, Default::default());
        w.litter.cells.resize(all, Default::default());
        w.snow.cells[c].deep = 200;
        w.snow.rev += 1;
        p.follow(Some(&w), 2.);
        assert_eq!(p.card[i][0], 0);
        w.snow.cells[c].deep = 0;
        w.snow.rev += 1;
        p.follow(Some(&w), 2.);
        assert!(p.card == was);
        w.lab_crumbs((s.tile as i32 % w.floor.w) as f32 + 0.5, (s.tile as i32 / w.floor.w) as f32 + 0.5);
        p.crumbs(&w.floor);
        p.follow(Some(&w), 1.);
        assert!(p.card == was, "it lies there as it lay");
        // On a floor where nothing else lies nobody has to look again.
        let mut w = World::lab_on(Floor::generate(7, 1, Default::default()));
        (w.pools.cells, w.traces.cells, w.growth.cells) = Default::default();
        let mut p = Pools::default();
        p.crumbs(&w.floor);
        p.follow(Some(&w), 1.);
        assert!(p.wet.is_empty() && !p.under.is_empty());
        // The feet of its walls are as wet as they were for all that, and those of another floor are gone.
        let damp = feet(&w.floor);
        assert!(!damp.is_empty() && damp.iter().all(|(i, k)| p.card[*i as usize][2] >= *k));
        p.crumbs(&Floor::generate(5, 1, Default::default()));
        p.follow(None, 1.);
        assert!(damp.iter().all(|(i, _)| p.card[*i as usize][2] == 0));
    }

    /// By colour alone some would look alike, so whatever lies on a floor has a pattern too, and what does different things has another.
    #[test]
    fn colour_is_never_the_only_sign() {
        for a in Stuff::ALL.into_iter().filter(|s| s.row().flow.is_some()) {
            assert!(weave(a) > 0, "{a:?}");
            for b in Stuff::ALL.into_iter().filter(|s| s.row().flow.is_some()) { if weave(a) == weave(b) { assert_eq!((carries(a), slick(a), sears(a)), (carries(b), slick(b), sears(b)), "{a:?} and {b:?}"); } }
        }
    }

    /// On a dry morning a spill can leave its own damp patch. The weather changes independently
    /// of the patch, and neither the snow byte nor the leaf colour supplies that trace.
    #[test]
    fn rime_has_local_moisture_and_the_cold_of_the_morning() {
        use gem_core::{glade::DELL, sky::Weather};
        let fair = Weather { hour: 6., warm: 9., wind: 0.5, cloud: 0., ..Default::default() };
        let mut w = World::lab_glade(3, fair);
        w.lab_strew(Stuff::Water, DELL.0 + 5., DELL.1, 0.6);
        for _ in 0..1800 {
            w.step(&gem_core::Input::default());
            if w.pools.cells.is_empty() { break; }
        }
        let mut p = Pools::default();
        p.follow(Some(&w), 1.);
        assert!(w.traces.cells.iter().any(|&at| {
            let (x, y) = (at as usize % w.pools.w as usize, at as usize / w.pools.w as usize);
            let c = p.card[y * WIDE + x];
            c[0] == 0 && c[2] >> 5 & 3 != 0 && c[2] == left_here(&w, at)
        }), "{} pools, {} traces", w.pools.cells.len(), w.traces.cells.len());
        let sky = |w: &World| crate::grass::weather(Some(w), Lens::Off, false, false)[2];
        assert_eq!(sky(&w)[2], 0.);
        w.sky.fix(Some(Weather { warm: -2., ..fair }));
        assert!(sky(&w)[2] > 0.9 && sky(&w)[0] == 0.);
    }

    /// The smallest dusting has its own depth bit. A cleared print may have litter in the
    /// packing bits, but no depth, even when wet and surrounded by a bank.
    #[test]
    fn snow_contact_keeps_the_last_flake_and_a_bare_print_apart() {
        let leaves = Fallen { deep: 255, hue: 3 };
        let row = [255, 1, 0, 255].map(|deep| on_open(Flakes { deep, wet: 128, packed: 64 }, leaves));
        assert_eq!(row, [(0xf9, 0), (0x19, 0), (0x0b, 3), (0xf9, 0)]);
    }

    /// Snow is there to be seen where nothing else lies, and gives way to what does.
    #[test]
    fn snow_is_on_the_card_and_a_pool_goes_over_it() {
        assert_eq!(Stuff::Ice as usize, 17, "`ICE` in common.wgsl");
        assert_eq!(Stuff::Earth as usize + 1, 35, "`EARTH` in common.wgsl");
        let (mut w, mut p) = (World::lab_glade(3, gem_core::sky::Weather { warm: -5., hour: 12., ..Default::default() }), Pools::default());
        w.lab_snow(0., 0.8, 0.8);
        p.follow(Some(&w), 1.);
        let white = |p: &Pools| p.card.iter().filter(|t| t[0] == 0 && t[1] > 0).count();
        let all = white(&p);
        assert!(all > 10_000, "{all}");
        let (x, y) = (w.player.x + 1., w.player.y);
        w.lab_pour(Stuff::Oil, x, y);
        p.follow(Some(&w), 1.);
        assert!(white(&p) < all);
        w.lab_snow(0., 0., 0.);
        p.follow(Some(&w), 2.);
        assert_eq!(white(&p), 0);
    }

    /// Walls ask for snow only while the card may have some: from the first flake until the card has been told that the last is gone.
    #[test]
    fn it_is_known_whether_snow_lies_anywhere() {
        let mut w = World::lab_glade(3, gem_core::sky::Weather { warm: 4., ..Default::default() });
        let mut p = Pools::default();
        p.follow(Some(&w), 1.);
        assert!(!p.lies);
        w.lab_snow(0., 0.8, 0.8);
        p.follow(Some(&w), 0.);
        assert!(p.lies, "before the card has it");
        p.follow(Some(&w), 1.);
        w.lab_snow(0., 0., 0.);
        assert!(!w.snow.lies());
        p.follow(Some(&w), 0.);
        assert!(p.lies, "the card has it still");
        p.follow(Some(&w), 1.);
        assert!(!p.lies);
    }
    /// While leaves blow about, snow falls and thaws, rain falls and dries and somebody pours, a card that follows has what a new one has, and every open cell on it what the rules have there.
    #[test]
    fn a_card_that_follows_is_as_good_as_a_new_one() {
        use gem_core::{glade::DELL, sky::Weather, state::Input};
        let fair = Weather { hour: 12., warm: 9., ..Default::default() };
        let same = |w: &World, p: &mut Pools, what: &str| {
            let mut new = Pools::default();
            (p.follow(Some(w), 2.), new.follow(Some(w), 2.));
            assert!(p.card == new.card, "{what}");
            for (i, t) in p.card.iter().enumerate().filter(|(_, t)| t[0] == 0) {
                let (x, y) = ((i % WIDE) as i32, (i / WIDE) as i32);
                let (lies, hue) = if x < w.snow.w && y < w.snow.h { let c = (y * w.snow.w + x) as usize; on_open(w.snow.cells[c], w.litter.cells[c]) } else { (0, 0) };
                assert!(t[1] == lies && (t[3] >= 8 || t[3] == hue), "{what}: {t:?} at {x} {y}, and it should be {lies} {hue}");
            }
        };
        for (what, sky, lies) in [("leaves in the wind", Weather { wind: 9., ..fair }, 0.), ("snow coming down", Weather { cloud: 1., snow: 1., warm: -5., ..fair }, 0.), ("a thaw", Weather { warm: 14., ..fair }, 0.3), ("rain", Weather { cloud: 1., rain: 1., ..fair }, 0.)] {
            let (mut w, mut p) = (World::lab_glade(3, sky), Pools::default());
            for k in 0..256 { w.lab_litter(DELL.0 + (k % 16) as f32 * 0.25, DELL.1 + (k / 16) as f32 * 0.25, k as u8, 1 + (k % 3) as u8); }
            if lies > 0. { w.lab_snow(0., lies, lies); }
            same(&w, &mut p, what);
            let (was, mut others) = (p.card.clone(), 0);
            for k in 0..12 {
                if k == 6 && sky.rain > 0. { w.sky.fix(Some(Weather { warm: 25., ..fair })); }
                if k == 5 { w.lab_pour(Stuff::Oil, DELL.0 + 1., DELL.1 + 1.); }
                for _ in 0..150 { w.step(&Input::default()); p.follow(Some(&w), 1. / 60.); }
                same(&w, &mut p, what);
                others = others.max(p.card.iter().zip(&was).filter(|(a, b)| a != b).count());
            }
            // And when the pool is gone, what is open again.
            w.pools.cells.clear();
            w.pools.rev += 1;
            same(&w, &mut p, what);
            println!("{what}: {others} cells are others");
            assert!(others > 20, "{what}: {others}");
        }
    }

    /// Two leaves far apart are two small patches, and while a pool runs nobody looks through all the ground for them.
    #[test]
    fn a_leaf_is_sent_by_itself_and_waits_its_turn() {
        let (mut w, mut p) = (World::lab_glade(3, gem_core::sky::Weather { hour: 12., warm: 9., ..Default::default() }), Pools::default());
        for l in &mut w.litter.cells { *l = Fallen::default(); }
        p.follow(Some(&w), 2.);
        let ends = [(1., 1.), (w.floor.w as f32 - 1., w.floor.h as f32 - 1.)];
        for (x, y) in ends { w.lab_litter(x, y, 200, 1); }
        w.lab_pour(Stuff::Water, w.player.x, w.player.y);
        p.follow(Some(&w), 0.01);
        assert!(p.card.iter().any(|t| t[0] > 0) && p.card.iter().all(|t| t[0] > 0 || t[1] == 0), "the pool, and no leaf yet");
        let new = p.follow(Some(&w), 2.).unwrap();
        assert!(new.len() == 2 && new.iter().all(|n| (n.2 - n.0, n.3 - n.1) == (1, 1)), "{new:?}");
    }

    /// All the ground is gone through a few rows at a time, and what came down while that went on is there after the next time.
    #[test]
    fn snow_reaches_the_card_a_few_rows_a_frame() {
        let (mut w, mut p) = (World::lab_glade(3, gem_core::sky::Weather { warm: -4., ..Default::default() }), Pools::default());
        p.follow(Some(&w), 1.);
        let (high, dt) = (high(Some(&w)), 1. / 144.);
        w.lab_snow(0., 0.3, 0.3);
        let (mut frames, mut most, mut lay) = (0, 0, 0);
        for k in 0..340 {
            let was = p.rows.clone();
            // More of it in the middle of the first look.
            if frames == 20 && lay == 0 { lay = k; w.lab_snow(0., 0.9, 0.9); }
            p.follow(Some(&w), dt);
            let n = if p.rows.start >= was.start && was.end > 0 { p.rows.start - was.start } else { p.rows.start };
            if n > 0 { (frames, most) = (frames + 1, most.max(n)); }
        }
        assert!(lay > 0 && frames >= 60 && most <= high / 30, "{frames} frames had a share, at most {most} of {high} rows");
        let mut new = Pools::default();
        new.follow(Some(&w), 1.);
        assert!(p.card == new.card && new.card.iter().any(|t| t[1] > 0));
    }

    #[test]
    fn what_has_dried_is_gone_from_the_card() {
        let (mut w, mut p) = (wet(), Pools::default());
        p.follow(Some(&w), 1.);
        assert!(p.card.iter().any(|t| t[0] > 0));
        w.pools.cells.clear();
        w.pools.rev += 1;
        assert!(p.follow(Some(&w), 0.).is_some());
        assert!(p.card.iter().all(|t| *t == [0; 4]));
    }

    /// What grows over a pool and the pool are both there to be seen, and the shader can tell every stuff that grows.
    #[test]
    fn what_grows_shows_over_what_lies() {
        let (mut w, mut p) = (wet(), Pools::default());
        w.lab_pour(Stuff::Creeper, 9.5, 7.);
        p.follow(Some(&w), 1.);
        assert!(p.card.iter().any(|t| t[0] as usize == Stuff::Water as usize + 1 && t[3] / 4 == grower(Stuff::Creeper) + 1));
        let last = grower(Stuff::ALL[Stuff::ALL.len() - 1]) as usize;
        assert!((last + 1) * 4 + 3 < 256 && GROWERS + last * 2 <= WIDE);
        assert!(include_str!("shaders/level.wgsl").contains(&format!("const GROWERS: i32 = {GROWERS};")));
        w.growth.cells.clear();
        w.growth.rev += 1;
        p.follow(Some(&w), 0.);
        assert!(p.card.iter().all(|t| t[3] == 0) && p.card.iter().any(|t| t[0] > 0));
    }

    #[test]
    fn a_charge_runs_through_all_of_one_pool_and_goes_out() {
        let (mut w, mut p) = (wet(), Pools::default());
        let n = w.pools.cells.len();
        w.lab_pour(Stuff::Water, 4.5, 9.5);
        w.lab_pour(Stuff::Oil, 13.5, 8.);
        p.strike(&w, 9.5, 7.);
        assert_eq!(p.sparks.len(), n);
        p.follow(Some(&w), 0.);
        assert_eq!(p.card.iter().filter(|t| t[2] > 0).count(), n);
        p.since = ARC + 0.1;
        assert!(p.follow(Some(&w), 0.).is_some());
        assert!(p.card.iter().all(|t| t[2] == 0));
    }
}
