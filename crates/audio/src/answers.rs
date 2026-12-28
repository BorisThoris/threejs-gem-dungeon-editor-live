//! What a place gives back of a sound: how long each band of it lasts, how much there is of it, and the six faces that answer first.
//! Worked out from what the faces are made of and how large they are, with doors open or shut, by Sabine's rule in Eyring's form.
//!
//! `Answer` and `Echo` are as the way of sound (`gem_core::soundway`) will give them; until it does, `rooms` and `faces` stand in.

use crate::dsp::exp2;
use crate::scene::Room;
use gem_core::map::{Floor, OPAQUE, Thing, ThingKind, Tile};
use gem_core::nav::clear;
use gem_core::props::stance;
use gem_core::tuning::{soundway::LIES, wet::CELLS};
use gem_core::{World, doors, groan::mostly, land::SKY, tread};
use gem_matter::swallows::{Bands, OPEN};
use gem_matter::{Figure, Stuff, plan};

/// One echo. late: seconds after the sound itself. from: its bearing in the world, in radians; none for the floor and the roof. left: the share of its strength.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Echo { pub late: f32, pub from: f32, pub left: Bands }
/// dies: seconds to fall 60 dB. much: how strong the tail is against the sound itself, one tile off. first: the soonest first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Answer { pub dies: Bands, pub much: f32, pub first: [Echo; 6] }

/// A tile in metres, and how fast sound goes.
pub const METRE: f32 = 1.2;
const SPEED: f32 = 343.;
/// What air takes of each band to the metre.
const AIR: Bands = [0.0003, 0.0011, 0.007];
/// True halls ring for six seconds, and steps in them run together: nothing gets past this.
const LONGEST: f32 = 3.5;
/// How far a face is looked for, in tiles.
const FAR: i32 = 24;

fn runs_at(f: &Floor, i: usize) -> Stuff { if f.tiles[i] == Tile::Water { Stuff::Water } else { tread::laid(f.built_at(i)).0 } }
/// What stands on the edge between an open tile and `j`: nothing to speak of if that is of the same room.
fn beside(f: &Floor, i: usize, j: usize) -> Option<Bands> {
    if f.door_at[j] >= 0 {
        if f.flags[j] & OPAQUE == 0 { return Some(OPEN); }
        return Some(f.doors.get(f.door_at[j] as usize).map_or(Stuff::Wood, |d| mostly(doors::figure(f, d))).swallows());
    }
    if !f.tiles[j].open() { return Some(f.faced(i).swallows()); }
    (f.room_at[j] != f.room_at[i]).then_some(OPEN)
}

/// The room a tile counts for, if it does: a door is of neither side.
pub(crate) fn counts(f: &Floor, i: usize) -> Option<usize> { usize::try_from(f.room_at[i]).ok().filter(|r| *r < f.rooms.len() && f.tiles[i].open() && f.door_at[i] < 0) }
/// The tiles that can count: none on the rim of the floor.
pub(crate) fn within(f: &Floor) -> std::ops::Range<usize> { f.w as usize..f.tiles.len() - f.w as usize }
/// What lies and grows on the floor, tile by tile: how much of each tile it covers, and what it swallows of what meets it there. A hall
/// that is mossed over is a dull one, whatever it was built of.
#[derive(Default)]
pub(crate) struct Lain { of: Option<(gem_core::places::Which, u32, u32, usize)>, on: Vec<(f32, Bands)> }
impl Lain {
    pub fn looks(&mut self, w: &World) {
        let (f, of) = (&w.floor, Some((w.floor.which(), w.pools.rev, w.growth.rev, w.pools.cells.len() + w.growth.cells.len())));
        if self.of == of && self.on.len() == f.tiles.len() { return; }
        self.of = of;
        self.on.clear();
        self.on.resize(f.tiles.len(), (0., [0.; 3]));
        let each = 1. / (CELLS * CELLS) as f32;
        for p in [&w.pools, &w.growth] { for c in p.cells.iter().filter(|c| c.deep > LIES) {
            let i = (c.at as i32 / p.w / CELLS * f.w + c.at as i32 % p.w / CELLS) as usize;
            let (Some(on), a) = (self.on.get_mut(i), c.stuff.swallows()) else { continue };
            // Where something grows in a pool there are two of them.
            let much = each.min(1. - on.0);
            on.0 += much;
            for k in 0..3 { on.1[k] += a[k] * much; }
        } }
    }
    fn over(&self, i: usize, bare: Bands) -> Bands { let Some((much, a)) = self.on.get(i) else { return bare }; std::array::from_fn(|k| bare[k] * (1. - much) + a[k]) }
}
/// What a room swallows, its faces altogether and its air, in square and cubic metres, while it is being added up: its tiles in their
/// order, and then what stands in it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Sum { kept: Bands, area: f32, air: f32 }
impl Sum {
    fn face(&mut self, area: f32, a: Bands) { for k in 0..3 { self.kept[k] += area * a[k]; } self.area += area; }
    pub fn tile(&mut self, f: &Floor, lain: &Lain, i: usize) {
        let (w, tile) = (f.w as usize, METRE * METRE);
        let sky = f.is_land() && f.ceil[i] >= SKY;
        let high = if sky { 3. } else { (f.ceil[i] - f.ground[i]).max(0.5) };
        self.air += high * METRE * tile;
        self.face(tile, lain.over(i, runs_at(f, i).swallows()));
        self.face(tile, if sky { OPEN } else { f.faced(i).swallows() });
        for j in [i - 1, i + 1, i - w, i + w] { if let Some(a) = beside(f, i, j) { self.face(high * tile, a); } }
    }
    /// By what it is made of and how much of it there is to meet.
    pub fn thing(&mut self, t: &Thing) {
        // What only hangs on a wall is in nobody's way, and has no stance.
        let Some(fig) = stance(t).map(|s| s.0).or((t.kind == ThingKind::Banner).then_some(Figure::Banner)) else { return };
        let (wide, tall) = plan(fig).size;
        self.face(wide * tall * 3. * METRE * METRE, mostly(fig).swallows());
    }
    pub fn answer(self) -> Answer {
        let Sum { kept, area, air } = self;
        if area <= 0. || air <= 0. { return Answer { dies: [0.5; 3], much: 0.2, first: Default::default() }; }
        let dies = std::array::from_fn(|k| 0.161 * air / (-area * (1. - (kept[k] / area).min(0.95)).ln() + 4. * AIR[k] * air));
        // Four over what is swallowed is how strong what is everywhere stands against what comes straight, a metre off.
        Answer { dies, much: (4. * 4. * std::f32::consts::PI / kept[1].max(1.)).sqrt(), first: Default::default() }
    }
}

/// Every room's own answer, by its place in `rooms`. `first` is left empty: that goes by where one stands.
pub fn rooms(f: &Floor) -> Vec<Answer> { rooms_with(f, &Lain::default()) }
/// The same with what lies on the floors.
pub(crate) fn rooms_with(f: &Floor, lain: &Lain) -> Vec<Answer> {
    let mut sums = vec![Sum::default(); f.rooms.len()];
    for i in within(f) { if let Some(r) = counts(f, i) { sums[r].tile(f, lain, i); } }
    for t in f.things.iter().filter(|t| !t.gone) { if let Some(r) = counts(f, f.idx(t.x, t.y)) { sums[r].thing(t); } }
    sums.into_iter().map(Sum::answer).collect()
}

/// Where the first face is from a point that way: the line it stands on, along x or y, the open tile before it and the shut one behind.
struct Face { at: f32, last: usize, next: usize }
const WAYS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
fn shut(f: &Floor, a: i32, b: i32) -> bool { a < 0 || b < 0 || a >= f.w || b >= f.h || { let j = (b * f.w + a) as usize; !f.tiles[j].open() || f.flags[j] & OPAQUE != 0 } }
fn face(f: &Floor, x: f32, y: f32, (dx, dy): (i32, i32)) -> Option<Face> {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let n = (1..FAR).find(|n| shut(f, cx + dx * n, cy + dy * n))?;
    let (ox, oy) = (cx + dx * n, cy + dy * n);
    let at = match (dx, dy) { (1, _) => ox, (-1, _) => ox + 1, (_, 1) => oy, _ => oy + 1 } as f32;
    Some(Face { at, last: ((oy - dy) * f.w + ox - dx) as usize, next: (oy.clamp(0, f.h - 1) * f.w + ox.clamp(0, f.w - 1)) as usize })
}

/// What the faces round a noise give back of it to somebody who stands elsewhere: each is a mirror, and what it gives back comes
/// from behind it. `late` is how long after the noise itself that is, and `left` how much of it there is against the noise. `way` is how
/// many tiles it had come before it got to (x, y), if that is only the opening it came out of. Four walls, the roof, and
/// from side to side between the two that stand nearest to each other: that is what flutters in a passage.
pub fn thrown(f: &Floor, (x, y): (f32, f32), ear: (f32, f32), way: f32) -> [Echo; 6] {
    let mut out = [Echo::default(); 6];
    let straight = (way + (ear.0 - x).hypot(ear.1 - y)) * METRE;
    let give = |tiles: f32, from: f32, back: Bands| { let path = (way + tiles) * METRE; Echo { late: (path - straight).max(0.) / SPEED, from, left: back.map(|b| b * (1. + straight) / (1. + path)) } };
    let back = |a: Bands| a.map(|a| (1. - a).max(0.).sqrt());
    // By which line and how much of it, for each of the four.
    let mut walls: [Option<(f32, Bands)>; 4] = [None; 4];
    for (k, to) in WAYS.into_iter().enumerate() {
        let (across, sign) = (to.0 == 0, (to.0 + to.1) as f32);
        let turn = |p: (f32, f32)| if across { (p.1, p.0) } else { p };
        let ((s, along), (e, beside_ear)) = (turn((x, y)), turn(ear));
        // The wall the noise stands before, or the one that whoever listens does.
        for from in [(x, y), ear] {
            let Some(w) = face(f, from.0, from.1, to) else { continue };
            let (a, b) = ((w.at - s) * sign, (w.at - e) * sign);
            if a <= 0. || b <= 0. { continue; }
            // Where on it the mirror has to be: there has to be a wall there, and nothing before it.
            let m = along + (beside_ear - along) * a / (a + b);
            let (near, behind) = (turn((w.at - 0.02 * sign, m)), turn((w.at + 0.5 * sign, m)));
            let (i, j) = (f.idx(near.0, near.1), f.idx(behind.0, behind.1));
            if shut(f, near.0.floor() as i32, near.1.floor() as i32) || !shut(f, behind.0.floor() as i32, behind.1.floor() as i32) { continue; }
            if !clear(f, near.0, near.1, ear.0, ear.1, false) || !clear(f, near.0, near.1, x, y, false) { continue; }
            let kept = back(beside(f, i, j).unwrap_or_else(|| f.faced(i).swallows()));
            let (ix, iy) = turn((2. * w.at - s, along));
            out[k] = give((ix - ear.0).hypot(iy - ear.1), (iy - ear.1).atan2(ix - ear.0), kept);
            walls[k] = Some((w.at, kept));
            break;
        }
    }
    let i = f.idx(x, y);
    if !(f.is_land() && f.ceil[i] >= SKY) {
        // Between the height of a hand, where most of what makes a noise is, and that of an ear.
        let (d, up) = ((ear.0 - x).hypot(ear.1 - y), 2. * (f.ceil[i] - f.ground[i]) - gem_core::tuning::EYE_H - gem_core::nav::WAIST);
        out[4] = give(d.hypot(up.max(0.2)), if d < 0.3 { f32::NAN } else { (y - ear.1).atan2(x - ear.0) }, back(f.faced(i).swallows()));
    }
    let pair = |k: usize| Some((walls[k]?, walls[k + 2]?));
    let wide = |k: usize| pair(k).map_or(f32::MAX, |(a, b)| a.0 - b.0);
    let k = (wide(1) < wide(0)) as usize;
    if let Some((a, b)) = pair(k) {
        let (s, e) = if k == 0 { (x - ear.0, y - ear.1) } else { (y - ear.1, x - ear.0) };
        // It ends up as far off again as there and back between them, on the side that is nearer.
        let far = if s > 0. { s - 2. * (a.0 - b.0) } else { s + 2. * (a.0 - b.0) };
        let (ix, iy) = if k == 0 { (far, e) } else { (e, far) };
        out[5] = give(far.hypot(e), iy.atan2(ix), std::array::from_fn(|n| a.1[n] * b.1[n]));
    }
    out
}

/// The six faces round a point: how late each gives a sound made there back, from where, and how much of it.
pub fn faces(f: &Floor, x: f32, y: f32) -> [Echo; 6] {
    let i = f.idx(x, y);
    let give = |tiles: f32, from: f32, a: Bands| { let path = 2. * tiles * METRE; Echo { late: path / SPEED, from, left: a.map(|a| (1. - a).max(0.).sqrt() / (1. + path)) } };
    let mut out = [Echo::default(); 6];
    if !f.tiles[i].open() { return out; }
    for (k, (dx, dy)) in WAYS.into_iter().enumerate() {
        let Some(w) = face(f, x, y, (dx, dy)) else { continue };
        let off = (w.at - if dx == 0 { y } else { x }) * (dx + dy) as f32;
        out[k] = give(off.max(0.1), (dy as f32).atan2(dx as f32), beside(f, w.last, w.next).unwrap_or_else(|| f.faced(w.last).swallows()));
    }
    // At the height of an ear.
    let ear = gem_core::tuning::EYE_H;
    out[4] = give(ear, f32::NAN, runs_at(f, i).swallows());
    if !(f.is_land() && f.ceil[i] >= SKY) { out[5] = give((f.ceil[i] - f.ground[i] - ear).max(0.2), f32::NAN, f.faced(i).swallows()); }
    out.sort_by(|a, b| (a.left == [0.; 3]).cmp(&(b.left == [0.; 3])).then(a.late.total_cmp(&b.late)));
    out
}

/// As the hall behind the ears is tuned.
pub fn tuned(a: &Answer) -> Room {
    let [low, mid, high] = a.dies.map(|t| LONGEST * (1. - (-t.max(0.05) / LONGEST).exp()));
    Room { t60: mid, damp: corner(mid, high), wet: (0.3 * a.much).clamp(0.08, 0.8), low }
}
/// Where walls that let 1 kHz last `mid` seconds and 4 kHz `high` begin to damp, for a tail that goes round every 43 ms.
fn corner(mid: f32, high: f32) -> f32 {
    let more = (60. * 0.0426 * (1. / high - 1. / mid)).max(0.02);
    (4000. / (exp2(more * 0.33219) - 1.).sqrt()).clamp(700., 14000.)
}
