//! The way sound goes. A noise sends out a fan of specks over the tiles. Each is thrown back by the faces it meets and loses
//! what their stuff swallows, loses to floor, roof and air as it goes, and gets in part through what is thin. In every tile
//! it crosses, the one that came with most of itself left says how far it has come, from where, and what it lost. Round an edge that
//! no speck went by, sound bends, and loses by that too. So one cast answers for every ear on the floor, and what it says is "as
//! far as so many tiles": over open stone that is how far it is. The specks carry facts, not sound: what is heard is made in
//! `gem_audio`. Nobody throws dice here: the same noise in the same place goes the same way. Furniture and bodies are not in the way.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::groan::mostly;
use crate::map::*;
use crate::places::Which;
use crate::state::World;
use crate::tuning::{soundway::*, wet::CELLS};
use gem_matter::Stuff;
use gem_matter::swallows::Bands;
use std::f32::consts::TAU;

/// What gets to a place.
#[derive(Clone, Copy, Debug)]
pub struct Heard { /// What faces and air have left of it. How it thins out with the way is not in this: `far` has both.
    pub left: Bands, /// As far off as so many tiles of open stone. Infinite if nothing gets there.
    pub far: f32, /// The bearing it first comes from, as `Mob::face` has them, and how many seconds after it was made.
    pub from: f32, pub late: f32, /// The bearing it set out by. To somebody who sent out the noise from their own ears it is where a sound there comes to
    /// them from, for what gets there one way gets back the same.
    pub by: f32 }
/// One of the first to come back. `left` is nothing in a place that is not filled.
#[derive(Clone, Copy, Debug, Default)]
pub struct Echo { /// Seconds after the sound itself.
    pub late: f32, pub from: f32, pub left: Bands }
/// What the place somebody stands in gives back of a sound made there.
#[derive(Clone, Copy, Debug)]
pub struct Answer { /// Seconds to fall by 60 dB.
    pub dies: Bands, /// How strong all that comes back is, against the sound itself a tile off.
    pub much: f32, /// The soonest first.
    pub first: [Echo; 6] }
/// A stretch of a speck's way, for whoever draws them: from, to, what was left of it, how often thrown back.
#[derive(Clone, Copy, Debug)]
pub struct Leg { pub a: (f32, f32), pub b: (f32, f32), pub left: f32, pub hits: u32 }

#[derive(Clone, Copy)]
struct Speck { x: f32, y: f32, dx: f32, dy: f32, /// What it has lost, as powers of e.
    lost: Bands, run: f32, hits: u32, id: u32, /// What it is getting through, if it is.
    in_it: bool, /// How it set out.
    out: (f32, f32) }
/// The best that came through a tile: `far` says which is.
#[derive(Clone, Copy)]
struct Mark { lost: Bands, run: f32, far: f32, dx: f32, dy: f32, out: (f32, f32) }
const NONE: Mark = Mark { lost: [0.; 3], run: 0., far: f32::INFINITY, dx: 0., dy: 0., out: (0., 0.) };

/// What is in the way in a tile that is shut: its stuff, how thick it is in tiles, and the share of it that is a hole.
#[derive(Clone, Copy, Debug)]
pub struct Stands { pub stuff: Stuff, pub thick: f32, pub hole: f32 }
impl World {
    /// What a wall or a shut door is to whatever wants to get through: sound, or a blast. Only for a tile that is `OPAQUE`.
    pub fn stands_at(&self, i: usize) -> Stands {
        let f = &self.floor;
        let wall = f.faced(i);
        let Some(k) = usize::try_from(f.door_at[i]).ok().filter(|_| f.tiles[i].open()) else { return Stands { stuff: wall, thick: 1., hole: 0. } };
        let d = &f.doors[k];
        if d.kind == DoorKind::Crack { return Stands { stuff: wall, thick: CRACKED, hole: 0. }; }
        // Where grains are gone from it, it is a hole.
        let hole = self.building.leaves.iter().find(|l| l.door == k && !l.body.skin.is_empty()).map_or(0., |l| 1. - l.body.left as f32 / l.body.skin.len() as f32);
        Stands { stuff: mostly(crate::doors::figure(f, d)), thick: LEAF, hole }
    }
}

/// What goes by numbers of its own: pools, growth, smoke, how many cells there are of the first two, and the blocks of the walls.
type Lies = (u32, u32, u32, usize, u32);

/// The faces of a floor as sound meets them, and what the last noise left. Kept from one noise to the next.
#[derive(Clone, Default)]
pub struct Soundway {
    of: (Which, i32, usize), lies: Lies,
    /// By tile: what a wall keeps of what it throws back and of what gets through, and what floor and roof take on a tile's length, bare and
    /// as it now is; all as powers of e.
    back: Vec<Bands>, thru: Vec<Bands>, bare: Vec<Bands>, takes: Vec<Bands>, /// What its own floor would take of whatever meets it.
    bed: Vec<Bands>, /// How much of a cell of floor counts for a tile of way there.
    low: Vec<f32>, /// How high its roof was then.
    high: Vec<f32>,
    marks: Vec<Mark>, been: Vec<u32>, more: Vec<Speck>, /// What the marks were made of, if they are `keeps`'s.
    kept: Option<Kept>,
    /// Sums over a cast for `answers`: way gone, what was lost on it, and what came back to where it was made.
    sums: bool, fan: u32, run: f32, lost: Bands, home: (f32, f32), came: f32, first: [Echo; 6],
    /// Set it, and every stretch is kept.
    pub drawn: Option<Vec<Leg>>,
}

/// All that a cast goes by, besides what `looks` sees for itself.
#[derive(Clone, PartialEq, Default)]
struct Kept { at: [u32; 4], of: (Which, i32, usize), lies: Lies, /// By tile: whether it is open, and whether it stops sight.
    tiles: Vec<u8>, /// What stands in each tile of a door.
    doors: Vec<(usize, u8, u32, u32)> }

/// What is left as a power of e, of a share that is taken.
fn power(share: f32) -> f32 { -(1. - share.smaller(0.95)).logarithm() }
/// The same for the same two numbers every time, -1 to 1.
fn askew(a: u32, b: u32) -> f32 { let h = (a ^ b.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0x9e37_79b1); (((h ^ h >> 15).wrapping_mul(0xc2b2_ae35) >> 8) as f32 / 8_388_608.) - 1. }
/// How much farther off something sounds that has lost so much: for finding the best way, where sums will do.
fn seems(lost: &Bands) -> f32 { TILES * (COUNTS[0] * lost[0] + COUNTS[1] * lost[1] + COUNTS[2] * lost[2]) }
fn left(lost: &Bands) -> Bands { lost.map(|l| (-l).exponential()) }
fn loud(left: &Bands) -> f32 { left.iter().zip(COUNTS).map(|(l, c)| l * c).sum() }
fn plus(a: &Bands, b: &Bands) -> Bands { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }

/// The specks sent for a noise that carries so far. What goes a long way is met by so many faces that half as many tell as much.
pub fn fan(reach: f32) -> u32 { if reach > LONG { SPECKS / 2 } else { SPECKS } }

impl Soundway {
    /// Looks at what the floor is made of, if that has changed since.
    pub fn looks(&mut self, w: &World) {
        let f = &w.floor;
        let of = (f.which(), f.w, f.opened.len());
        if self.of != of || self.bare.len() != f.tiles.len() { self.of = of; self.builds(f); self.lies.3 = usize::MAX; }
        let lies = (w.pools.rev, w.growth.rev, w.smoke.rev, w.pools.cells.len() + w.growth.cells.len(), f.walls.rev);
        if self.lies == lies { return; }
        // Another block out of the wall over a gap, and the gap is higher.
        if self.lies.4 != lies.4 { for i in 0..f.tiles.len() { if self.high[i] != f.ceil[i] { self.builds_at(f, i); } } }
        self.lies = lies;
        self.takes.copy_from_slice(&self.bare);
        // What lies on the floor is what is met there, a cell at a time.
        let each: [Bands; Stuff::ALL.len()] = std::array::from_fn(|k| Stuff::ALL[k].swallows().map(power));
        for p in [&w.pools, &w.growth] { for c in p.cells.iter().filter(|c| c.deep > LIES) {
            let i = (c.at as i32 / p.w / CELLS * f.w + c.at as i32 % p.w / CELLS) as usize;
            let (now, was, low) = (&each[c.stuff as usize], &self.bed[i], self.low[i]);
            for b in 0..3 { self.takes[i][b] += (now[b] - was[b]) * low; }
        } }
        if w.smoke.any { for (t, thick) in self.takes.iter_mut().zip(&w.smoke.thick) { for b in 0..3 { t[b] += SMOKE[b] * thick; } } }
    }
    fn builds(&mut self, f: &Floor) {
        let n = f.tiles.len();
        for v in [&mut self.back, &mut self.thru, &mut self.bare, &mut self.takes, &mut self.bed] { v.clear(); v.resize(n, [0.; 3]); }
        (self.low, self.high) = (vec![0.; n], vec![0.; n]);
        self.marks = vec![NONE; n];
        self.been.clear();
        for i in 0..n { self.builds_at(f, i); }
    }
    fn builds_at(&mut self, f: &Floor, i: usize) {
        self.high[i] = f.ceil[i];
        let b = f.built_at(i);
        let wall = f.faced(i);
        if f.tiles[i].open() {
            let sky = f.ceil[i] >= crate::land::SKY;
            // Sound that goes every way meets the floor once in four times the height, and the roof as often.
            let low = 0.25 / (f.ceil[i] - f.ground[i]).clamp(LOW, 9.);
            let floor = if f.tiles[i] == Tile::Water { Stuff::Water } else { crate::tread::laid(b).0 }.swallows();
            let roof = wall.swallows();
            self.low[i] = low / (CELLS * CELLS) as f32;
            self.bed[i] = floor.map(power);
            for k in 0..3 { self.bare[i][k] = AIR[k] + power(floor[k]) * low + if sky { SKY } else { power(roof[k]) * low }; }
        }
        // A crack is thin wherever it stands; whatever else is a wall is a tile thick.
        (self.back[i], self.thru[i]) = (wall.swallows().map(|s| power(s) * LEVEL), wall.muffles());
    }
    /// What is lost of what a face throws back, and of what goes on through it.
    fn meets(&self, w: &World, i: usize) -> (Bands, Bands) {
        if w.floor.door_at[i] < 0 || !w.floor.tiles[i].open() { return (self.back[i], self.thru[i]); }
        let s = w.stands_at(i);
        let (lets, takes) = (s.stuff.lets(s.thick), s.stuff.swallows());
        let thru: Bands = std::array::from_fn(|b| s.hole + (1. - s.hole) * lets[b]);
        (std::array::from_fn(|b| power(takes[b]) * LEVEL + power(thru[b])), thru.map(|t| -t.larger(1e-9).logarithm()))
    }

    /// As `sends`, but if nothing the last cast went by has changed since, its marks stay as they are: they would come out the same. For
    /// whoever asks again and again from one place. Says whether anything was sent.
    pub fn keeps(&mut self, w: &World, x: f32, y: f32, reach: f32, specks: u32) -> bool {
        self.looks(w);
        let f = &w.floor;
        let mut now = Kept { at: [x.to_bits(), y.to_bits(), reach.to_bits(), specks], of: self.of, lies: self.lies, ..Default::default() };
        now.tiles.extend(f.tiles.iter().zip(&f.flags).map(|(t, g)| t.open() as u8 | (g & OPAQUE != 0) as u8 * 2));
        now.doors.extend((0..f.tiles.len()).filter(|i| f.door_at[*i] >= 0).map(|i| { let s = w.stands_at(i); (i, s.stuff as u8, s.thick.to_bits(), s.hole.to_bits()) }));
        if self.drawn.is_none() && self.kept.as_ref() == Some(&now) { return false; }
        self.sends(w, x, y, reach, specks);
        self.kept = Some(now);
        true
    }
    /// A noise at a point that is heard as far as `reach` tiles off over open stone. What it leaves can be asked for with `heard`.
    pub fn sends(&mut self, w: &World, x: f32, y: f32, reach: f32, specks: u32) {
        self.looks(w);
        self.kept = None;
        for i in self.been.drain(..) { self.marks[i as usize] = NONE; }
        if let Some(d) = &mut self.drawn { d.clear(); }
        (self.run, self.lost, self.home, self.came, self.first) = (0., [0.; 3], (x, y), 0., Default::default());
        let i = w.floor.idx(x, y);
        if !w.floor.tiles[i].open() { return; }
        for id in 0..specks {
            let (dy, dx) = ((id as f32 + 0.5) / specks as f32 * TAU).sine_cosine();
            let mut next = Some(Speck { x, y, dx, dy, lost: [0.; 3], run: 0., hits: 0, id, in_it: w.floor.flags[i] & OPAQUE != 0, out: (dx, dy) });
            while let Some(s) = next { self.goes(w, s, reach); next = self.more.pop(); }
        }
        self.bends(w, reach);
    }
    fn goes(&mut self, w: &World, mut s: Speck, reach: f32) {
        let f = &w.floor;
        let (mut x, mut y) = (s.x.floor() as i32, s.y.floor() as i32);
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return; }
        let each = |d: f32| if d.abs() > 1e-6 { 1. / d.abs() } else { f32::INFINITY };
        let first = |p: f32, t: i32, d: f32| if d.abs() <= 1e-6 { f32::INFINITY } else { (if d > 0. { t as f32 + 1. - p } else { p - t as f32 }).larger(0.) / d.abs() };
        loop {
            // From one face to the next.
            let (ix, iy, mut nx, mut ny) = (each(s.dx), each(s.dy), first(s.x, x, s.dx), first(s.y, y, s.dy));
            let (tx, ty) = (if s.dx > 0. { 1 } else { -1 }, if s.dy > 0. { 1 } else { -1 });
            let mut t = 0.;
            let begun = s.lost;
            // The face it meets, if it is not spent before, and which way that lies.
            let (face, side) = loop {
                let i = (y * f.w + x) as usize;
                let (out, side) = (nx.smaller(ny), nx < ny);
                let l = out - t;
                let took = self.takes[i];
                let run = s.run + t + l * 0.5;
                let mid = [s.lost[0] + took[0] * l * 0.5, s.lost[1] + took[1] * l * 0.5, s.lost[2] + took[2] * l * 0.5];
                let far = run + seems(&mid);
                let mark = &mut self.marks[i];
                if far < mark.far {
                    if mark.far == f32::INFINITY { self.been.push(i as u32); }
                    *mark = Mark { lost: mid, run, far, dx: -s.dx, dy: -s.dy, out: s.out };
                }
                if self.sums {
                    for b in 0..3 { self.lost[b] += took[b] * l; }
                    if s.hits > 0 && ((x as f32 + 0.5) - self.home.0).abs() < 1.5 && ((y as f32 + 0.5) - self.home.1).abs() < 1.5 { self.came += loud(&left(&mid)) * l; }
                }
                for b in 0..3 { s.lost[b] += took[b] * l; }
                t = out;
                if side { nx += ix; x += tx; } else { ny += iy; y += ty; }
                if far > reach || x < 0 || y < 0 || x >= f.w || y >= f.h { break (None, side); }
                let j = (y * f.w + x) as usize;
                if f.flags[j] & OPAQUE != 0 {
                    // Inside a door it goes on to the far side of it, and no further through whatever is thick.
                    if !s.in_it { break (Some(j), side); }
                    if f.door_at[j] < 0 || f.door_at[j] != f.door_at[i] { break (None, side); }
                } else { s.in_it = false; }
            };
            let at = (s.x + s.dx * t, s.y + s.dy * t);
            if let Some(d) = &mut self.drawn { d.push(Leg { a: (s.x, s.y), b: at, left: loud(&left(&begun)), hits: s.hits }); }
            s.run += t;
            self.run += t;
            let Some(face) = face else { return };
            let (back, thru) = self.meets(w, face);
            let on = plus(&s.lost, &thru);
            if s.run + seems(&on) < reach { self.more.push(Speck { x: at.0 + s.dx * 1e-3, y: at.1 + s.dy * 1e-3, lost: on, in_it: true, ..s }); }
            s.lost = plus(&s.lost, &back);
            if self.sums {
                self.lost = plus(&self.lost, &back);
                if s.hits == 0 { self.comes_back(&s); }
            }
            s.hits += 1;
            if s.hits > BOUNCES || s.run + seems(&s.lost) > reach { return; }
            // Thrown back, and a little askew, for no face is a mirror; but never along it or into it.
            if side { x -= tx; s.dx = -s.dx; } else { y -= ty; s.dy = -s.dy; }
            let k = askew(s.id, s.hits) * ROUGH;
            let (mut dx, mut dy) = (s.dx - s.dy * k, s.dy + s.dx * k);
            if side { dx = dx.abs().larger(0.05) * s.dx.signum(); } else { dy = dy.abs().larger(0.05) * s.dy.signum(); }
            let n = 1. / (dx * dx + dy * dy).sqrt();
            (s.x, s.y, s.dx, s.dy) = (at.0, at.1, dx * n, dy * n);
        }
    }
    /// Into every tile that no speck crossed, from those beside it, and on from there: round edges, and through what is thin.
    fn bends(&mut self, w: &World, reach: f32) {
        let f = &w.floor;
        let mut k = 0;
        while k < self.been.len() {
            let i = self.been[k] as usize;
            k += 1;
            let m = self.marks[i];
            let took = self.takes[i];
            let lost = [m.lost[0] + took[0] + BENDS[0], m.lost[1] + took[1] + BENDS[1], m.lost[2] + took[2] + BENDS[2]];
            let run = m.run + 1.;
            if run + seems(&lost) > reach { continue; }
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            for (x, y) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                // Over the land it goes on where nobody can walk, right up to the edge, and there is nothing beyond that.
                if x < 0 || y < 0 || x >= f.w || y >= f.h { continue; }
                let j = (y * f.w + x) as usize;
                // Of a wall a tile thick nothing is left that counts. A shut door takes its share where it is come to.
                if !f.tiles[j].open() { continue; }
                let lost = if f.flags[j] & OPAQUE != 0 && f.flags[i] & OPAQUE == 0 { plus(&lost, &self.meets(w, j).1) } else { lost };
                let far = run + seems(&lost);
                let was = self.marks[j].far;
                if far >= was || far > reach { continue; }
                self.marks[j] = Mark { lost, run, far, ..m };
                // Less than a tile's difference is not worth going on for.
                if far < was - 1. { self.been.push(j as u32); }
            }
        }
    }
    /// The first echo from each sixth of all round is the one from the nearest face there.
    fn comes_back(&mut self, s: &Speck) {
        let e = &mut self.first[(s.id as usize * 6 / self.fan as usize).min(5)];
        let late = 2. * s.run / FAST;
        if e.late > 0. && e.late <= late { return; }
        let wide = 1. / (2. * s.run).larger(1.);
        *e = Echo { late, from: s.dy.arctangent2(s.dx), left: left(&s.lost).map(|l| l * wide) };
    }

    /// What of the last noise gets to a point.
    pub fn heard(&self, f: &Floor, x: f32, y: f32) -> Heard {
        // Past the edge it is as at the edge.
        let (x, y) = f.within(x, y);
        let m = self.marks.get(f.idx(x, y)).copied().unwrap_or(NONE);
        if m.far == f32::INFINITY { return Heard { left: [0.; 3], far: f32::INFINITY, from: 0., late: f32::INFINITY, by: 0. }; }
        let left = left(&m.lost);
        Heard { left, far: m.run - TILES * loud(&left).larger(1e-9).logarithm(), from: m.dy.arctangent2(m.dx), late: m.run / FAST, by: m.out.1.arctangent2(m.out.0) }
    }
    /// The way the last noise set out by to each tile, if it got there, tile after tile.
    pub fn ways(&self) -> impl Iterator<Item = Option<(f32, f32)>> + '_ { self.marks.iter().map(|m| m.far.is_finite().then_some(m.out)) }
    /// What comes back to whoever stands there. It leaves its marks as a noise does, for all that is within `ANSWERS`.
    pub fn answers(&mut self, w: &World, x: f32, y: f32, specks: u32) -> Answer {
        (self.sums, self.fan) = (true, specks);
        self.sends(w, x, y, ANSWERS, specks);
        self.sums = false;
        let mut first = self.first;
        first.sort_by(|a, b| (a.late == 0.).cmp(&(b.late == 0.)).then(a.late.against(&b.late)));
        // What falls to a millionth is down by 60 dB.
        let dies = self.lost.map(|l| if l > 0. { 6. * std::f32::consts::LN_10 * self.run / (FAST * l) } else { 0. });
        Answer { dies, much: self.came * TAU / (9. * specks as f32), first }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Biome;

    fn after(w: &World, a: (f32, f32), b: (f32, f32)) -> Heard { let mut s = Soundway::default(); s.sends(w, a.0, a.1, 60., SPECKS); s.heard(&w.floor, b.0, b.1) }
    /// A real door with a place two tiles off on either side of it.
    fn door(open: bool) -> (World, (f32, f32), (f32, f32)) {
        let mut w = World::lab_door(3, Biome::Timber);
        let me = (w.player.x, w.player.y);
        let k = (0..w.floor.doors.len()).min_by(|a, b| { let far = |k: &usize| { let c = w.floor.doors[*k].center(); (c.0 - me.0).hypotenuse(c.1 - me.1) }; far(a).against(&far(b)) }).unwrap();
        let (c, d) = (w.floor.doors[k].center(), w.floor.doors[k].clone());
        if open { for (x, y) in d.tiles() { let i = (y * w.floor.w + x) as usize; w.floor.flags[i] &= !OPAQUE; } w.floor.doors[k].open = 1.; }
        let side = |k: f32| if d.across { (c.0 + k, c.1 - 0.5) } else { (c.0 - 0.5, c.1 + k) };
        (w, side(2.), side(-2.))
    }

    #[test]
    fn it_goes_the_same_way_every_time() {
        let w = World::lab(5);
        let all = |s: &mut Soundway| { s.sends(&w, 6.5, 6.5, 34., SPECKS); s.marks.iter().map(|m| (m.lost.map(f32::to_bits), m.run.to_bits(), m.far.to_bits())).collect::<Vec<_>>() };
        let mut s = Soundway::default();
        let one = all(&mut s);
        s.sends(&w, 12.5, 4.5, 34., SPECKS);
        assert!(one == all(&mut s) && one == all(&mut Soundway::default()), "what the last noise left is still there");
    }
    /// Whoever keeps what the last noise left hears to the bit what they would hear by a new one, whatever has changed; and where nothing has, nothing is sent.
    #[test]
    fn what_is_kept_is_what_a_new_noise_would_leave() {
        let (mut w, a, b) = door(false);
        let mut s = Soundway::default();
        let bits = |s: &Soundway| s.marks.iter().map(|m| (m.lost.map(f32::to_bits), m.run.to_bits(), m.far.to_bits(), m.dx.to_bits(), m.dy.to_bits(), m.out.0.to_bits(), m.out.1.to_bits())).collect::<Vec<_>>();
        // `counts`: whether it is something a noise from there goes by.
        let same = |s: &mut Soundway, w: &World, at: (f32, f32), what: &str, counts: bool| {
            let was = bits(s);
            assert_eq!(s.keeps(w, at.0, at.1, 60., SPECKS), counts, "{what}");
            let mut new = Soundway::default();
            new.sends(w, at.0, at.1, 60., SPECKS);
            assert!(bits(s) == bits(&new), "{what}");
            assert!(!counts || bits(s) != was, "{what}: it makes no difference");
        };
        same(&mut s, &w, a, "the first", true);
        same(&mut s, &w, a, "nothing happened", false);
        same(&mut s, &w, b, "from elsewhere", true);
        same(&mut s, &w, a, "and back", true);
        let k = (0..w.floor.doors.len()).min_by(|p, q| { let far = |k: &usize| { let c = w.floor.doors[*k].center(); (c.0 - a.0).hypotenuse(c.1 - a.1) }; far(p).against(&far(q)) }).unwrap();
        let mut leaf = w.leaf(k);
        leaf.body.left = leaf.body.skin.len() as u32 * 3 / 5;
        w.building.leaves.push(leaf);
        same(&mut s, &w, a, "a hole in the leaf", true);
        let i = w.floor.doors[k].tiles().map(|(x, y)| (y * w.floor.w + x) as usize).collect::<Vec<_>>();
        for i in &i { w.floor.flags[*i] &= !OPAQUE; }
        same(&mut s, &w, a, "the door opens", true);
        w.lab_pour(Stuff::Water, a.0, a.1);
        same(&mut s, &w, a, "something is spilt", true);
        w.smoke.thick[w.floor.idx(a.0, a.1)] = 0.8;
        (w.smoke.any, w.smoke.rev) = (true, w.smoke.rev + 1);
        same(&mut s, &w, a, "smoke", true);
        same(&mut s, &w, a, "nothing again", false);
        // Another noise, or an answer asked for, leaves marks of its own.
        s.sends(&w, b.0, b.1, 34., SPECKS);
        same(&mut s, &w, a, "after another noise", true);
        s.answers(&w, b.0, b.1, SPECKS);
        same(&mut s, &w, a, "after an answer", true);
    }
    /// Open land ends at each of its edges: a noise there goes no further, and does not come in again on the other side.
    #[test]
    fn a_noise_ends_at_the_edge_of_the_land() {
        let mut w = World::lab_land(7);
        for i in 0..w.floor.tiles.len() { (w.floor.tiles[i], w.floor.flags[i], w.floor.door_at[i]) = (Tile::Floor, 0, -1); }
        let (wide, high) = (w.floor.w as f32, w.floor.h as f32);
        for (x, y) in [(0.5, high / 2.), (wide - 0.5, high / 2.), (wide / 2., 0.5), (wide / 2., high - 0.5), (0.5, 0.5), (wide - 0.5, 0.5), (0.5, high - 0.5), (wide - 0.5, high - 0.5)] {
            // Few specks leave tiles between them for it to bend into.
            for specks in [6, SPECKS] {
                let mut s = Soundway::default();
                s.sends(&w, x, y, 20., specks);
                assert!(s.heard(&w.floor, x, y).far < 1.5, "{x} {y}");
                for i in (0..s.marks.len()).filter(|i| s.marks[*i].far.is_finite()) {
                    let at = ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5);
                    assert!((at.0 - x).hypotenuse(at.1 - y) < 21., "from {x} {y} it got to {at:?}");
                }
            }
        }
        // Beyond it is as on it, and not as at the other end of the next row.
        let mut s = Soundway::default();
        s.sends(&w, wide - 0.5, 9.5, 20., SPECKS);
        assert!(s.heard(&w.floor, wide + 0.5, 9.5).far < 1.5 && s.heard(&w.floor, -0.5, 10.5).far.is_infinite());
        // From off the land nothing goes anywhere.
        s.sends(&w, wide / 2., high + 2., 20., SPECKS);
        assert!(s.marks.iter().all(|m| m.far.is_infinite()));
    }
    /// And the land as it is, from all over it.
    #[test]
    fn a_noise_anywhere_on_the_land_comes_to_an_end() {
        let (mut s, mut edge) = (Soundway::default(), 0);
        for seed in [3, 7] {
            let w = World::lab_land(seed);
            let (f, wide, high) = (&w.floor, w.floor.w as usize, w.floor.h as usize);
            let rim = |i: usize| i % wide == 0 || i % wide == wide - 1 || i / wide == 0 || i / wide == high - 1;
            for i in (0..f.tiles.len()).filter(|i| f.tiles[*i].open() && (rim(*i) || i % wide % 6 == 3 && i / wide % 6 == 3)) {
                s.sends(&w, (i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5, 110., SPECKS);
                edge += (0..f.tiles.len()).any(|i| rim(i) && s.marks[i].far.is_finite()) as u32;
            }
        }
        assert!(edge > 10, "{edge} noises got to it");
    }
    /// A gap is higher when another block over it goes, and whoever has listened all the while hears it as whoever comes back to a save does.
    #[test]
    fn a_gap_that_widens_sounds_the_same_to_whoever_loads_it() {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        let (x, y, i) = (7, 8, w.floor.idx(7.5, 8.5));
        let falls = |w: &mut World, from: f32, to: f32| { w.lab_blocks_out(x, y, from, to); for _ in 0..90 { w.step(&crate::state::Input::default()); } };
        falls(&mut w, 0., 1.9);
        assert!(w.floor.tiles[i].open(), "a gap");
        let (mut s, mut kept) = (Soundway::default(), Soundway::default());
        let hears = |s: &Soundway| (s.takes.iter().map(|t| t.map(f32::to_bits)).collect::<Vec<_>>(), s.marks.iter().map(|m| (m.lost.map(f32::to_bits), m.far.to_bits())).collect::<Vec<_>>());
        s.sends(&w, 5.5, 8.5, 60., SPECKS);
        kept.keeps(&w, 5.5, 8.5, 60., SPECKS);
        let (high, opened, was) = (w.floor.ceil[i], w.floor.opened.len(), s.takes[i]);
        falls(&mut w, 1.9, high + 0.3);
        assert!(w.floor.ceil[i] > high && w.floor.opened.len() == opened, "it is higher and nothing else has opened: {high} {}", w.floor.ceil[i]);
        let back = World::save_unpack(&w.save_pack()).0.unwrap();
        let mut new = Soundway::default();
        new.sends(&back, 5.5, 8.5, 60., SPECKS);
        s.sends(&w, 5.5, 8.5, 60., SPECKS);
        kept.keeps(&w, 5.5, 8.5, 60., SPECKS);
        assert!(s.takes[i] != was && hears(&s) == hears(&new) && hears(&kept) == hears(&new));
    }
    #[test]
    fn what_gets_there_gets_back_the_same_way() {
        let (w, a, b) = door(true);
        let (there, back) = (after(&w, a, b), after(&w, b, a));
        assert!((there.far - back.far).abs() < 1.5 && (there.by - back.from).cosine() > 0.9 && (there.from - back.by).cosine() > 0.9, "{there:?} and back {back:?}");
    }
    #[test]
    fn a_shut_door_takes_most_of_it_and_the_high_first() {
        let ((w, a, b), (v, ..)) = (door(false), door(true));
        let (shut, open) = (after(&w, a, b), after(&v, a, b));
        assert!(open.far < shut.far && shut.far.is_finite(), "open {open:?}, shut {shut:?}");
        let share = |k: usize| shut.left[k] / open.left[k];
        assert!(share(0) > share(2) * 1.5 && share(0) < 0.9, "{shut:?} against {open:?}");
    }
    #[test]
    fn every_ear_that_has_an_open_way_hears_what_is_loud_enough() {
        for seed in 1..5 {
            let mut w = World::new(seed, crate::data::Delver::ALL[0]);
            let (wide, me) = (w.floor.w, (w.player.x, w.player.y));
            // Open the ordinary leaves so this checks sound along actual open routes.
            // Shut and damaged leaves have separate attenuation tests.
            for door in w.floor.doors.iter_mut().filter(|d| d.kind == DoorKind::Door) {
                door.open = 1.;
                for (x, y) in door.tiles() {
                    w.floor.flags[(y * wide + x) as usize] &= !(OPAQUE | SOLID);
                }
            }
            let f = &w.floor;
            let mut walk = crate::nav::Field::plain(f);
            let shut: Vec<bool> = f.tiles.iter().zip(&f.flags).map(|(t, g)| !t.open() || g & OPAQUE != 0).collect();
            walk.flood(me.0, me.1, &shut, 10);
            let mut s = Soundway::default();
            s.sends(&w, me.0, me.1, 60., SPECKS);
            for i in (0..shut.len()).filter(|i| walk.d[*i] <= 10) {
                let h = s.heard(f, (i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
                assert!(h.far < 40., "seed {seed}, {} steps off: {h:?}", walk.d[i]);
            }
        }
    }
    #[test]
    fn it_comes_from_where_it_was_made_when_nothing_is_between() {
        let w = World::lab(5);
        let h = after(&w, (4.5, 7.5), (12.5, 7.5));
        assert!(h.from.cosine() < -0.9 && (h.late - 8. / FAST).abs() < 0.6 / FAST && (8. ..9.).contains(&h.far), "over open stone it is as far as it is: {h:?}");
    }
    #[test]
    fn what_grows_on_the_floor_hushes_a_room_and_water_does_not() {
        let mut s = Soundway::default();
        let dies = |s: &mut Soundway, w: &World| s.answers(w, 9.5, 7., 256).dies;
        let (bare, mut wet, mut moss) = (World::lab(5), World::lab(5), World::lab(5));
        for y in 0..40 { for x in 0..60 { let p = (2.125 + x as f32 * 0.25, 2.125 + y as f32 * 0.25); wet.lab_pour(Stuff::Water, p.0, p.1); moss.lab_pour(Stuff::Creeper, p.0, p.1); } }
        let (b, a, m) = (dies(&mut s, &bare), dies(&mut s, &wet), dies(&mut s, &moss));
        assert!(m[2] < b[2] * 0.5 && m[1] < b[1] * 0.6 && m[0] > m[2], "bare {b:?}, grown over {m:?}");
        assert!(a[1] >= b[1] * 0.98, "bare {b:?}, under water {a:?}");
    }
    #[test]
    fn a_plain_room_dies_away_as_the_books_say() {
        // Eyring: volume over what all its faces swallow.
        let w = World::lab(5);
        let f = &w.floor;
        let (mut room, mut faces, mut took) = (0f32, 0f32, 0f32);
        let stone = f.faced(f.idx(9.5, 7.)).swallows()[1];
        for i in (0..f.tiles.len()).filter(|i| f.tiles[*i].open()) {
            let h = f.ceil[i] - f.ground[i];
            let walls = [i + 1, i - 1, i + f.w as usize, i - f.w as usize].iter().filter(|j| !f.tiles[**j].open()).count() as f32 * h;
            (room, faces, took) = (room + h, faces + 2. + walls, took + (walls + 1.) * stone + crate::tread::laid(f.built_at(i)).0.swallows()[1]);
        }
        let book = 24. * std::f32::consts::LN_10 * room / (FAST * faces * -(1. - took / faces).logarithm());
        let ours = Soundway::default().answers(&w, 7.5, 6.5, 256).dies[1];
        assert!((ours / book - 1.).abs() < 0.25, "ours {ours} s, the books {book} s");
    }
    #[test]
    fn the_first_to_come_back_is_off_the_nearest_wall() {
        let a = Soundway::default().answers(&World::lab(5), 3.5, 7., SPECKS);
        assert!((a.first[0].late - 3. / FAST).abs() < 0.6 / FAST && a.first[0].from.cosine() < -0.7, "{a:?}");
        assert!(a.first.windows(2).all(|p| p[1].late == 0. || p[0].late <= p[1].late), "{a:?}");
        assert!(a.first.iter().all(|e| e.left.iter().all(|l| *l <= 1.)));
    }
}
