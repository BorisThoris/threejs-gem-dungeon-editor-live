//! Water that runs without end: a stream, a waterfall, a pool under it. It is a **spring** and a **course**. The spring is part of
//! the floor; the course is found by going downhill from there, as water would, over `Floor::ground` and the tops of rock. It
//! fills every hollow to the lowest place in its rim and goes on from that, until it comes to standing water or the edge of the
//! map, or into a hollow so deep that the ground drinks it. A save holds it as it runs: between two looks it goes by what lay in its way at the last.
//!
//! So it costs a walk over its own tiles now and then, and no awake cells. Whatever raises the ground, a crust of clinker, ice, a
//! crate, is a dam: the next look finds the water another way. What is dry by its number is dry to everybody, since all of them
//! ask `World::stream_deep` or `World::wades`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::{SKY, Soil};
use crate::map::*;
use crate::state::*;
use crate::tuning::stream::*;
use crate::building::SIDES;
use gem_matter::Stuff;

/// Where water comes out, and how many tiles wide it runs where its bed is as wide as that.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spring { pub x: i32, pub y: i32, pub wide: i32, /// Out of a hole in a wall, so high up.
    pub high: Option<f32>, /// How deep it runs over its bed.
    pub deep: f32 }
crate::pack::pack!(Spring { x, y, wide, high, deep });

/// One tile of running water.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reach { /// Which tile.
    pub at: u32, /// On the top of the rock there, and not on the ground under it.
    pub top: bool, /// What it runs on, and how high it stands.
    pub bed: f32, pub z: f32,
    /// Which way it goes, one tile long, and how fast, in tiles a second.
    pub dir: (f32, f32), pub speed: f32, /// The reach it runs into.
    pub to: Option<u32>, /// Part of a pool.
    pub pool: bool }
crate::pack::pack!(Reach { at, top, bed, z, dir, speed, to, pool });

/// One tile's width of water that falls.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fall { /// The middle of the edge it goes over, and which way it goes over it.
    pub x: f32, pub y: f32, pub dir: (f32, f32), /// How high the water stands above and below.
    pub lip: f32, pub foot: f32, /// How far out from the edge it lands.
    pub throw: f32, /// Tiles of water a second.
    pub much: f32, /// How thick the ice on it is, in tiles: see `icefall`.
    pub ice: f32, /// Where on it that is, row by row from the lip down, in steps of thickness: see `icefall`.
    pub cells: [u8; crate::tuning::icefall::CELLS] }
crate::pack::pack!(Fall { x, y, dir, lip, foot, throw, much, ice, cells });
impl Fall {
    /// How hard it comes down: how much of it still runs, and how far it falls.
    pub fn weighs(&self) -> f32 { self.runs() * self.drop() }
    pub fn drop(&self) -> f32 { self.lip - self.foot }
    /// Where it lands.
    pub fn lands(&self) -> (f32, f32) { (self.x + self.dir.0 * self.throw, self.y + self.dir.1 * self.throw) }
}

#[derive(Clone, Default)]
pub struct Streams { /// Goes up when the water has found another way.
    pub rev: u32, /// Downstream, one spring after the other.
    pub reaches: Vec<Reach>, pub falls: Vec<Fall>, /// The water that is in the air.
    pub spate: crate::spate::Spate, /// The surface of the water round the falls.
    pub swell: crate::swell::Swell, /// Where the rock about the falls is wet.
    pub drench: crate::drench::Drench,
    /// What has been poured in and goes along.
    pub adrift: Vec<crate::torrent::Adrift>,
    /// By tile: one more than the place in `reaches` of what runs on its ground. Empty where nothing runs.
    on: Vec<u16>, beat: u32,
}
crate::pack::pack!(Streams { reaches, falls, spate, adrift, on, beat } anew { rev: 0, swell: Default::default(), drench: Default::default() });
impl Streams {
    /// What runs on the ground there.
    pub fn at(&self, f: &Floor, x: f32, y: f32) -> Option<&Reach> { if self.on.is_empty() { return None; } self.on[f.idx(x, y)].checked_sub(1).map(|i| &self.reaches[i as usize]) }
    pub(crate) fn place(&self, f: &Floor, x: f32, y: f32) -> Option<u32> { if self.on.is_empty() { None } else { self.on[f.idx(x, y)].checked_sub(1).map(u32::from) } }
    pub(crate) fn beat(&self) -> u32 { self.beat }
    /// How much of it comes to standing water: tiles of water a second, a tile wide and a tile deep.
    pub fn arrives(&self, f: &Floor) -> f32 {
        let ends = |r: &&Reach| r.to.is_none() && r.dir != (0., 0.) && f.tiles[(r.at as i32 + r.dir.0 as i32 + r.dir.1 as i32 * f.w) as usize] == Tile::Water;
        self.reaches.iter().filter(ends).map(|r| (r.z - r.bed) * r.speed).sum()
    }
    /// Whether all it names is there, on a floor so wide and high, for a save.
    pub(crate) fn sane(&self, w: i32, h: i32) -> bool {
        let (n, many) = (w * h, self.reaches.len());
        let inside = |x: f32, y: f32| x >= 0. && y >= 0. && x < w as f32 && y < h as f32;
        self.reaches.iter().all(|r| (r.at as i64) < n as i64 && { let (x, y) = (r.at as i32 % w, r.at as i32 / w); let to = (x as f32 + r.dir.0, y as f32 + r.dir.1); r.dir.0.abs() + r.dir.1.abs() <= 1. && inside(to.0, to.1) } && r.to.is_none_or(|t| (t as usize) < many))
            && [0, n as usize].contains(&self.on.len()) && self.on.iter().all(|k| *k as usize <= many) && self.falls.iter().all(|l| inside(l.x, l.y) && l.ice_sane())
            && self.adrift.iter().all(|a| (a.on as usize) < many) && self.spate.sane(w, h)
    }
    /// How deep it is there. 0: nothing runs there.
    pub fn deep(&self, f: &Floor, x: f32, y: f32) -> f32 { self.at(f, x, y).map_or(0., |r| r.z - r.bed) }
}

/// A place water can be: a tile, and whether on top of the rock there.
type Spot = (usize, bool);
/// Where water that stands at `z` gets to in the next tile, and how high that is. None: into rock.
fn into(f: &Floor, dam: &[f32], i: usize, z: f32) -> Option<(Spot, f32)> {
    let sky = f.is_land();
    if !f.tiles[i].open() { return (sky && f.tiles[i] == Tile::Wall).then(|| ((i, true), f.ceil[i])); }
    if sky && f.ceil[i] < SKY && z >= f.ceil[i] { return Some(((i, true), f.over[i])); }
    dam[i].is_finite().then(|| ((i, false), f.ground[i] + dam[i]))
}
/// What takes whatever comes: standing water, and beyond the edge of the land. Below, there is only rock behind a wall.
fn drinks(f: &Floor, i: usize) -> bool { f.tiles[i] == Tile::Water || f.tiles[i] == Tile::Void && f.is_land() }

/// How things stand with the water of a spring.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Run { /// Something lies in its bed, or somebody has shut it.
    pub blocked: bool, /// What else goes along in it, the most of it, and how much there is of that.
    pub foul: Option<(Stuff, f32)> }

/// The way water goes from a spring until it comes to where some runs already. `dam`: how much higher a tile is than its ground, for what is on it.
pub fn course(f: &Floor, s: &Spring, dam: &[f32]) -> Vec<Reach> { course_to(f, s, dam, &[], &[]) }
fn course_to(f: &Floor, s: &Spring, dam: &[f32], met: &[u16], outlets: &[usize]) -> Vec<Reach> {
    let drinks = |f: &Floor, i: usize| drinks(f, i) || met.get(i).is_some_and(|k| *k > 0);
    let outlet = |i| outlets.binary_search(&i).is_ok();
    let w = f.w as usize;
    let mut out: Vec<Reach> = vec![];
    let mut been = std::collections::BTreeMap::new();
    let start = (s.y * f.w + s.x) as usize;
    if start >= f.tiles.len() { return out; }
    let Some(mut from) = s.high.map(|h| ((start, true), h)).or_else(|| into(f, dam, start, SKY)) else { return out };
    // A brook fills no hollow that a river would.
    let most = if s.deep > STANDS { DEEPEST_OF_A_RIVER } else { (DEEPEST, POOL) };
    while out.len() < LONGEST {
        // One hollow, or one step down: everything from here that is level or has to be filled first.
        let first = out.len();
        let (mut level, low) = (from.1, from.1);
        let mut edge: Vec<(f32, Spot, usize, f32)> = vec![];
        let mut next = None;
        let mut new = from;
        let mut drunk = false;
        loop {
            let me = out.len();
            been.insert(new.0, me);
            out.push(Reach { at: new.0.0 as u32, top: new.0.1, bed: new.1, z: 0., dir: (0., 0.), speed: 0., to: None, pool: false });
            if !new.0.1 && outlet(new.0.0) { break; }
            let (x, y) = (new.0.0 % w, new.0.0 / w);
            for (d, (dx, dy)) in SIDES.iter().enumerate() {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= f.w || ny >= f.h { continue; }
                let n = (ny * f.w + nx) as usize;
                if drinks(f, n) { drunk = true; out[me].dir = (*dx as f32, *dy as f32); continue; }
                // Straight on rather than round a corner, where it is all the same.
                let on = me > 0 && out[me - 1].dir == (*dx as f32, *dy as f32);
                let Some((spot, h)) = into(f, dam, n, level) else { continue };
                let much = h + if on { 0. } else { 1e-4 * (d + 1) as f32 };
                // Where it has come from is as high as it stands there, and is drowned when this fills so far.
                match been.get(&spot) { None => edge.push((much, spot, me, h)), Some(&k) if k < first => edge.push((out[k].z - s.deep, spot, me, h)), _ => {} }
            }
            if drunk { break; }
            edge.retain(|e| been.get(&e.1).is_none_or(|k| *k < first));
            let Some(k) = (0..edge.len()).min_by(|a, b| edge[*a].0.against(&edge[*b].0)) else { break };
            let (h, spot, by, bed) = edge.swap_remove(k);
            if h < level - LEVEL && !been.contains_key(&spot) { next = Some((spot, bed, by)); break; }
            if h > low + most.0 || out.len() - first >= most.1 { break; }
            level = level.larger(h);
            new = (spot, bed);
        }
        let n = out.len() - first;
        // On the level it runs; it stands where it had to rise to get out.
        let pool = n > 3 && level - low > LEVEL;
        // Every tile of it runs towards where it gets out, by the shortest way.
        let last = next.map_or(out.len() - 1, |n| n.2);
        let mut far = vec![usize::MAX; n];
        far[last - first] = 0;
        let mut q = vec![last];
        let mut k = 0;
        while k < q.len() {
            let a = q[k];
            k += 1;
            for b in first..out.len() {
                if far[b - first] != usize::MAX { continue; }
                let (dx, dy) = apart(&out[b], &out[a], w);
                if dx.abs() + dy.abs() != 1 { continue; }
                (far[b - first], out[b].to, out[b].dir) = (far[a - first] + 1, Some(a as u32), (dx as f32, dy as f32));
                q.push(b);
            }
        }
        for r in &mut out[first..] { (r.z, r.pool, r.speed) = (level + s.deep, pool, if pool { IDLES } else { RUNS }); }
        // It stands over whatever lies lower than that round about it, as far as that is more than a film.
        let mut k = first;
        while pool && k < out.len() && out.len() - first < most.1 {
            let r = out[k];
            k += 1;
            // Where it goes down again it is no longer this one's.
            if r.bed < level - LEVEL { continue; }
            for (dx, dy) in SIDES {
                let (nx, ny) = (r.at as i32 % f.w + dx, r.at as i32 / f.w + dy);
                if nx < 0 || ny < 0 || nx >= f.w || ny >= f.h { continue; }
                let n = (ny * f.w + nx) as usize;
                let Some((spot, h)) = into(f, dam, n, r.z).filter(|_| !drinks(f, n)) else { continue };
                if h > r.z - STANDS - LEVEL || been.contains_key(&spot) || next.is_some_and(|n| n.0 == spot) { continue; }
                been.insert(spot, out.len());
                out.push(Reach { at: n as u32, top: spot.1, bed: h, dir: (-dx as f32, -dy as f32), to: Some(k as u32 - 1), ..r });
            }
        }
        let Some((spot, h, by)) = next else { break };
        // The next reach will only exist if the search can take another step.
        if out.len() >= LONGEST { break; }
        let at = out.len();
        let (a, b) = (out[by].at as usize, spot.0);
        (out[by].to, out[by].dir) = (Some(at as u32), ((b % w) as f32 - (a % w) as f32, (b / w) as f32 - (a / w) as f32));
        out[by].speed = (RUNS + STEEP * (level - h)).smaller(FASTEST);
        from = (spot, h);
    }
    // What has been drowned on the way is there twice, and only the last of them is true.
    let mut now = vec![u32::MAX; out.len()];
    let mut n = 0;
    for k in 0..out.len() { if been[&(out[k].at as usize, out[k].top)] == k { now[k] = n; n += 1; } }
    let of = |k: u32| now[been[&(out[k as usize].at as usize, out[k as usize].top)]];
    let mut out: Vec<Reach> = (0..out.len()).filter(|k| now[*k] != u32::MAX).map(|k| Reach { to: out[k].to.map(of), ..out[k] }).collect();
    let mut been = been.into_keys().collect();
    widen(f, s, dam, &|f, i| outlet(i) || drinks(f, i), &mut out, &mut been);
    evens(f, s, &mut out);
    // Each goes down where it is, and not first to the middle.
    let by = beside(&out);
    for k in 0..out.len() {
        let r = out[k];
        if r.pool || r.to.is_none() { continue; }
        let down = round(&by, f, r.at).filter(|b| out[*b].z < r.z - LEVEL * 0.5).min_by(|a, b| out[*a].z.against(&out[*b].z).then(a.cmp(b)));
        if let Some(b) = down { let (dx, dy) = apart(&r, &out[b], w); (out[k].to, out[k].dir) = (Some(b as u32), (dx as f32, dy as f32)); }
    }
    out
}
/// Which reach is where: a tile, and whether on top.
type Where = gem_matter::same::Found<(u32, bool), usize>;
fn beside(all: &[Reach]) -> Where { all.iter().enumerate().map(|(k, r)| ((r.at, r.top), k)).collect() }
/// Every reach in the four tiles beside one, on the ground and on top.
fn round<'a>(by: &'a Where, f: &Floor, at: u32) -> impl Iterator<Item = usize> + 'a {
    let (x, y, w, h) = (at as i32 % f.w, at as i32 / f.w, f.w, f.h);
    SIDES.into_iter().filter(move |(dx, dy)| x + dx >= 0 && y + dy >= 0 && x + dx < w && y + dy < h).flat_map(move |(dx, dy)| [false, true].into_iter().filter_map(move |top| by.get(&(((y + dy) * w + x + dx) as u32, top)).copied()))
}
fn apart(a: &Reach, b: &Reach, w: usize) -> (i32, i32) { let (a, b) = (a.at as i32, b.at as i32); let w = w as i32; (b % w - a % w, b / w - a / w) }

/// Where the bed is wider than one tile, more comes down it.
fn widen(f: &Floor, s: &Spring, dam: &[f32], drinks: &dyn Fn(&Floor, usize) -> bool, out: &mut Vec<Reach>, been: &mut std::collections::BTreeSet<Spot>) {
    let was = out.len();
    for k in 0..was {
        let r = out[k];
        if r.pool || r.dir == (0., 0.) { continue; }
        let (mut left, side) = (s.wide - 1, (r.dir.1 as i32, -r.dir.0 as i32));
        // To both sides at once, as far as each goes.
        // Past one stone that stands in it a river is still there, if it has come round that from further up.
        #[derive(Clone, Copy, PartialEq)]
        enum Goes { On, Past, Ended }
        let mut open = [Goes::On; 2];
        let up = (r.dir.1 as i32 * f.w + r.dir.0 as i32) as usize;
        for (far, way, sign) in (1..s.wide).flat_map(|far| [(far, 0, 1), (far, 1, -1)]) {
            if left <= 0 { break; }
            if open[way] == Goes::Ended { continue; }
            let past = open[way] == Goes::Past;
            open[way] = if s.deep > STANDS && !past { Goes::Past } else { Goes::Ended };
            let (x, y) = (r.at as i32 % f.w + side.0 * sign * far, r.at as i32 / f.w + side.1 * sign * far);
            if x < 0 || y < 0 || x >= f.w || y >= f.h { continue; }
            let i = (y * f.w + x) as usize;
            if drinks(f, i) || past && ![true, false].iter().any(|t| been.contains(&(i.wrapping_sub(up), *t))) { continue; }
            let Some((spot, h)) = into(f, dam, i, r.z) else { continue };
            // As far as a river stands over its bank there; a brook keeps to a bed as level as its own.
            if if s.deep > STANDS { h > r.z - LEVEL || h < r.bed - EASY } else { (h - r.bed).abs() > LEVEL * 1.5 } { continue; }
            open[way] = Goes::On;
            if been.insert(spot) { out.push(Reach { at: i as u32, top: spot.1, bed: h, z: if s.deep > STANDS { r.z.smaller(h + s.deep) } else { r.z }, to: Some(k as u32), ..r }); }
            left -= 1;
        }
    }
}

/// Water at rest beside water is as high: what `widen` has laid tile by tile is made even, but not over an edge.
fn evens(f: &Floor, s: &Spring, out: &mut [Reach]) {
    if s.deep <= STANDS { return; }
    for _ in 0..3 {
        let by = beside(out);
        for k in 0..out.len() {
            let r = out[k];
            if r.pool || r.top { continue; }
            let (n, sum) = round(&by, f, r.at).filter(|b| (out[*b].z - r.z).abs() < FALLS).fold((1., r.z), |(n, sum), b| (n + 1., sum + out[b].z));
            out[k].z = Alike::larger(sum / n, r.bed + STANDS);
        }
    }
}
/// How far out water lands that goes over an edge at a walk and falls this far.
fn throw(drop: f32) -> f32 { (0.22 + 0.27 * drop.larger(0.).sqrt()).smaller(FAR) }

/// Where nothing taller than grass takes root: in running water and hard by it, and further round where it comes down.
pub(crate) fn washed(f: &Floor) -> Vec<bool> {
    let dam = vec![0.; f.tiles.len()];
    let mut out = vec![false; f.tiles.len()];
    for s in &f.springs {
        let all = course(f, s, &dam);
        let down = falls(f, &all, &[]);
        for (i, wet) in out.iter_mut().enumerate() {
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            let near = |r: &Reach| { let at = r.at as i32; ((at % f.w) as f32 + 0.5 - x).abs().larger(((at / f.w) as f32 + 0.5 - y).abs()) < 1.1 };
            *wet |= all.iter().any(near) || down.iter().any(|l| { let (a, b) = l.lands(); l.drop() > VEILS && (a + l.dir.0 * 2. - x).hypotenuse(b + l.dir.1 * 2. - y) < 4.5 });
        }
    }
    out
}
/// Everywhere the course goes over an edge.
fn falls(f: &Floor, reaches: &[Reach], outlets: &[usize]) -> Vec<Fall> {
    let mut out = vec![];
    let by = beside(reaches);
    for r in reaches {
        if r.dir == (0., 0.) { continue; }
        let (x, y) = (r.at as i32 % f.w + r.dir.0 as i32, r.at as i32 / f.w + r.dir.1 as i32);
        let i = (y * f.w + x) as u32;
        let Some(b) = [false, true].iter().filter_map(|top| by.get(&(i, *top)).map(|k| &reaches[*k])).filter(|b| b.z < r.z - FALLS).max_by(|a, b| a.z.against(&b.z)) else { continue };
        // The shaft sends water to the floor below through the shared drop simulation.
        if !b.top && outlets.binary_search(&(i as usize)).is_ok() { continue; }
        let (cx, cy) = (r.at as i32 % f.w, r.at as i32 / f.w);
        let fall = Fall { x: cx as f32 + 0.5 + r.dir.0 * 0.5, y: cy as f32 + 0.5 + r.dir.1 * 0.5, dir: r.dir, lip: r.z, foot: b.z, throw: throw(r.z - b.z), much: (r.z - r.bed) * r.speed, ice: 0., cells: [0; crate::tuning::icefall::CELLS] };
        if !out.contains(&fall) { out.push(fall); }
    }
    out
}

impl World {
    /// How deep running water is there. 0: none runs there.
    pub fn stream_deep(&self, x: f32, y: f32) -> f32 { self.streams.deep(&self.floor, x, y) }
    /// How far under running water a point `z` high in the world is. 0: not at all.
    pub fn under_water(&self, x: f32, y: f32, z: f32) -> f32 { self.streams.at(&self.floor, x, y).map_or(0., |r| (r.z - z).larger(0.)) }
    /// Between these two there is falling water, too thick to see through, and they are not in it together.
    pub fn veiled(&self, ax: f32, ay: f32, bx: f32, by: f32) -> bool {
        self.streams.falls.iter().filter(|f| f.drop() > VEILS).any(|f| {
            // On which side of the sheet each of them is, and where between the two it is crossed.
            let mid = f.throw * 0.6;
            let side = |x: f32, y: f32| (x - f.x) * f.dir.0 + (y - f.y) * f.dir.1 - mid;
            let (a, b) = (side(ax, ay), side(bx, by));
            if a * b >= 0. || (a - b).abs() < 1.2 { return false; }
            let k = a / (a - b);
            let (x, y) = (ax + (bx - ax) * k - f.x, ay + (by - ay) * k - f.y);
            (x * f.dir.1 - y * f.dir.0).abs() < 0.5
        })
    }
    pub(crate) fn stream_opens(&mut self) {
        self.streams = Streams { rev: self.streams.rev + 1, ..Default::default() };
        self.stream_look();
        self.stones();
        self.swell_lies();
    }
    /// Where a path goes through a stream somebody has put slabs of old slag in it, a foot apart. They lie on their own weight
    /// like any crust: the water goes round them, and what breaks a crust breaks them.
    fn stones(&mut self) {
        use crate::tuning::wet::CELLS;
        let on: Vec<(i32, i32)> = self.streams.reaches.iter().filter(|r| !r.top && self.floor.soil.get(r.at as usize) == Some(&crate::land::Soil::Path)).map(|r| (r.at as i32 % self.floor.w, r.at as i32 / self.floor.w)).collect();
        for (x, y) in on { for k in 0..CELLS * CELLS {
            let (a, b) = (k % CELLS, k / CELLS);
            // Every slab is three cells by two, and the next lies a little to the side of it.
            if a == CELLS - 1 || (b - (x + y) % 2) / 2 != 0 || b < (x + y) % 2 { continue; }
            let at = |t: i32, c: i32| t as f32 + (c as f32 + 0.5) / CELLS as f32;
            self.pools.skin_over(at(x, a), at(y, b), gem_matter::Stuff::Clinker);
        } }
    }
    /// Finds the way the water goes as things are now.
    pub(crate) fn stream_look(&mut self) {
        // One that has run dry leaves a bed to be emptied.
        if self.floor.springs.is_empty() && self.streams.reaches.is_empty() { return; }
        let dam = self.stream_dams();
        let outlets = self.stream_outlets();
        let f = &self.floor;
        let mut reaches: Vec<Reach> = vec![];
        let mut met = vec![0u16; f.tiles.len()];
        for s in &f.springs {
            let from = reaches.len();
            // Two that meet are one from there on.
            reaches.extend(course_to(f, s, &dam, &met, &outlets).into_iter().map(|r| {
                let next = (r.at as i32 + r.dir.0 as i32 + r.dir.1 as i32 * f.w) as usize;
                Reach { to: r.to.map(|t| t + from as u32).or_else(|| met[next].checked_sub(1).filter(|_| r.dir != (0., 0.)).map(u32::from)), ..r }
            }));
            for (k, r) in reaches.iter().enumerate().skip(from).filter(|(_, r)| !r.top) { met[r.at as usize] = k as u16 + 1; }
        }
        if reaches == self.streams.reaches { return; }
        let st = &mut self.streams;
        // What was adrift stays in the water if there still is any where it was.
        let now = beside(&reaches);
        let was = std::mem::take(&mut st.adrift);
        st.adrift = was.into_iter().filter_map(|a| { let r = &st.reaches[a.on as usize]; now.get(&(r.at, r.top)).map(|k| crate::torrent::Adrift { on: *k as u32, ..a }) }).collect();
        let was = std::mem::replace(&mut st.falls, falls(f, &reaches, &outlets));
        for l in &mut st.falls { if let Some(o) = was.iter().find(|o| (o.x, o.y, o.dir) == (l.x, l.y, l.dir)) { (l.ice, l.cells) = (o.ice, o.cells); } }
        st.on = vec![0; f.tiles.len()];
        for (k, r) in reaches.iter().enumerate().filter(|(_, r)| !r.top) { st.on[r.at as usize] = k as u16 + 1; }
        st.reaches = reaches;
        st.rev += 1;
    }
    fn stream_outlets(&self) -> Vec<usize> {
        let f = &self.floor;
        let lie = self.links().lie(f.place);
        let mut outlets: Vec<_> = self.links().holes.iter().filter(|h| h.over == f.place).flat_map(|h| h.tiles())
            .map(|(x, y)| lie.under(x, y)).filter(|&(x, y)| f.inside(x, y))
            .map(|(x, y)| (y * f.w + x) as usize).collect();
        outlets.sort_unstable();
        outlets
    }
    /// How much higher each tile is than its ground, for what is on it.
    fn stream_dams(&self) -> Vec<f32> {
        let f = &self.floor;
        let mut dam = vec![0f32; f.tiles.len()];
        for d in f.doors.iter().filter(|d| d.kind != DoorKind::Door && d.open == 0.) { for (x, y) in d.tiles() { dam[(y * f.w + x) as usize] = f32::INFINITY; } }
        for t in f.things.iter().filter(|t| t.solid && !t.gone) { dam[f.idx(t.x, t.y)] += STOOD; }
        // Ice is a lid, and it runs on under that.
        for c in self.pools.cells.iter().filter(|c| gem_matter::bank::runs(c.stuff) == 0. && c.stuff.row().flow.is_some() && !crate::wet::kin(c.stuff, gem_matter::Stuff::Water)) { let p = self.pools.spot(c.at); dam[f.idx(p.0, p.1)] += CRUST / 16.; }
        dam
    }
    /// How things stand with a spring of the floor: whether the bed it would run in is free, and what is in its water.
    pub fn spring_runs(&self, spring: usize) -> Option<Run> {
        let (s, dam) = (self.floor.springs.get(spring)?, self.stream_dams());
        let outlets = self.stream_outlets();
        let mut met = vec![0u16; dam.len()];
        for o in &self.floor.springs[..spring] { for r in course_to(&self.floor, o, &dam, &met, &outlets).iter().filter(|r| !r.top) { met[r.at as usize] = 1; } }
        let bed: Vec<u32> = course_to(&self.floor, s, &vec![0.; dam.len()], &met, &outlets).iter().filter(|r| !r.top).map(|r| r.at).collect();
        let foul = self.streams.adrift.iter().filter(|a| a.stuff != Stuff::Water && bed.contains(&self.streams.reaches[a.on as usize].at)).map(|a| (a.stuff, a.much)).max_by(|a, b| a.1.against(&b.1));
        Some(Run { blocked: bed.iter().any(|i| dam[*i as usize] > LEVEL), foul })
    }
    /// The channel behind the great fall runs from now on, or is dry again.
    pub fn hollow_runs(&mut self, on: bool) {
        if self.depth != 0 || !self.is_above() { return; }
        let s = crate::country::spout();
        self.floor.springs.retain(|o| (o.x, o.y) != (s.x, s.y));
        if on { self.floor.springs.push(s); }
        self.stream_look();
    }
    pub(crate) fn stream_step(&mut self) {
        if self.floor.springs.is_empty() && self.streams.reaches.is_empty() && self.streams.spate.lumps.is_empty() { return; }
        self.streams.beat = self.streams.beat.wrapping_add(1);
        if self.streams.beat.is_multiple_of(EVERY) { self.stream_look(); }
        // Whatever lies about where a little fall lands is wet. A great one wets what its drops come to: see `spate`.
        let n = self.streams.falls.len() as u32;
        if n > 0 && self.streams.beat % 60 < n { let l = self.streams.falls[(self.streams.beat % 60) as usize]; let (x, y) = l.lands(); if l.runs() > 0. && l.drop() <= VEILS { self.damps(x, y, SPRAY); } }
        self.stream_freezes();
        self.spate_step();
    }
    /// In hard frost ice grows out from the bank over running water, as long as nothing comes down there: out where it runs it stays open.
    fn stream_freezes(&mut self) {
        if !self.sky.on || self.sky.warm > crate::tuning::sky::FREEZES || !self.streams.beat.is_multiple_of(4) || self.streams.reaches.is_empty() { return; }
        // A river freezes as fast as a brook: the more of it, the more places at once.
        let (n, tries) = (self.streams.reaches.len(), 1 + self.streams.reaches.len() as u32 / FREEZES_AT_ONCE);
        for turn in (0..tries).map(|j| (self.streams.beat / 4).wrapping_mul(tries).wrapping_add(j)) {
            let r = self.streams.reaches[turn.wrapping_mul(101) as usize % n];
            if r.top { continue; }
            let (x, y) = ((r.at as i32 % self.floor.w) as f32, (r.at as i32 / self.floor.w) as f32);
            let k = (turn / n as u32).wrapping_mul(7) % 16;
            let (cx, cy) = (x + (k % 4) as f32 * 0.25 + 0.125, y + (k / 4) as f32 * 0.25 + 0.125);
            // Ground or ice to hold on to, and water that does not tear it away.
            let holds = SIDES.iter().any(|(dx, dy)| { let (a, b) = (cx + *dx as f32 * 0.25, cy + *dy as f32 * 0.25); self.streams.deep(&self.floor, a, b) <= 0. || self.pools.at(a, b).is_some_and(|p| p.0.row().warmth.melts.is_some()) });
            let bank = SIDES.iter().any(|(dx, dy)| self.streams.deep(&self.floor, cx + *dx as f32, cy + *dy as f32) <= 0.);
            let calm = !self.streams.falls.iter().any(|l| { let (a, b) = l.lands(); l.runs() > 0. && (a - cx).hypotenuse(b - cy) < 2.5 });
            if holds && bank && calm && self.pools.at(cx, cy).is_none() { self.pools.skin_over(cx, cy, gem_matter::Stuff::Ice); }
        }
    }

    /// The dell, looking at the fall from the bank of its pool.
    pub fn lab_falls(seed: u32) -> World {
        let mut w = World::lab_on(Floor::dell(seed));
        // Whoever lives above has no house here.
        w.mobs.clear();
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py, p.face) = (12.4, 18.5, 12.4, 18.5, -std::f32::consts::FRAC_PI_2 + 0.1);
        (p.lives, p.max_lives, p.charges) = (9, 9, 12);
        p.weapons = crate::data::Weapon::MADE.to_vec();
        w.sim.checkpoint.clear();
        w
    }
}

impl Floor {
    /// Somewhere to try running water in: a dell under a cliff. A stream comes over it into a pool, there is a hollow behind the
    /// fall, and out of the pool it goes on between two banks and away.
    pub fn dell(seed: u32) -> Floor {
        let (w, h) = (28, 26);
        let room = Room { id: 0, kind: RoomKind::Start, cx: 13, cy: 14, x: 3, y: 7, w: 22, h: 16, dist: 0, biome: Biome::Moss, links: vec![], name: "The Falls", visited: true, charted: false, marked: false, felt: false };
        let mut f = blank(seed, 0, w, h, vec![room]);
        let n = f.tiles.len();
        (f.over, f.soil, f.toll) = (vec![0.; n], vec![Soil::Rock; n], 0);
        f.ceil.fill(SKY);
        let dice = |x: i32, y: i32| crate::wet::whim((y * 97 + x) as u32 ^ 0x51a7);
        let rough = |x: i32, y: i32| (dice(x / 2, y / 2) + dice(x, y) * 0.5) / 1.5;
        // Half-way between two tiles of the bed, further down it is lower.
        let bed: [(f32, f32); 6] = [(15., 14.), (17., 16.), (17.5, 18.), (20., 20.), (23., 20.5), (27., 21.5)];
        let bank = |x: i32, y: i32| -> Option<f32> {
            let mut along = 0.;
            let mut best = None;
            for p in bed.windows(2) {
                let (d, v) = ((p[1].0 - p[0].0, p[1].1 - p[0].1), (x as f32 - p[0].0, y as f32 - p[0].1));
                let len = d.0.hypotenuse(d.1);
                let k = ((v.0 * d.0 + v.1 * d.1) / (len * len)).clamp(0., 1.);
                let off = (v.0 - d.0 * k).hypotenuse(v.1 - d.1 * k);
                if off < 0.75 { best = Some(along + len * k); }
                along += len;
            }
            best
        };
        for y in 0..h { for x in 0..w {
            let i = (y * w + x) as usize;
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 { (f.tiles[i], f.flags[i], f.ground[i], f.ceil[i]) = (Tile::Void, SOLID, crate::land::SEA, crate::land::SEA); continue; }
            let pool = ((x as f32 - 12.5) / 3.6).hypotenuse((y as f32 - 12.4) / 2.7);
            let rim = (x.smaller(w - 1 - x) as f32 - 1.).smaller((h - 1 - y) as f32 - 1.);
            let brook = bank(x, y);
            let cliff = y < 10;
            if cliff || rim < 1.6 + 1.4 * rough(x, y) && brook.is_none() {
                let stream = cliff && (12..=13).contains(&x);
                let top = if stream { 3.45 + 0.05 * (9 - y) as f32 } else if cliff { 3.9 + 0.9 * rough(x, y) + 0.12 * (9 - y).max(0) as f32 } else { 1.5 + 2.4 * rough(x, y) };
                (f.tiles[i], f.flags[i], f.ceil[i]) = (Tile::Wall, SOLID | OPAQUE, (top * 20.).round() / 20.);
                // The hollow.
                if (y >= 8 && (11..=14).contains(&x)) || (y == 7 && stream) { (f.tiles[i], f.flags[i], f.over[i], f.ceil[i], f.ground[i], f.room_at[i]) = (Tile::Floor, 0, f.ceil[i], 2.35, 0.1, 0); }
                continue;
            }
            (f.tiles[i], f.room_at[i]) = (Tile::Floor, 0);
            let up = 0.06 + 0.045 * ((pool - 1.2).larger(0.) * 3.).smaller(4.) + 0.08 * rough(x, y);
            f.ground[i] = if pool < 1. { -0.35 - 0.3 * (1. - pool) } else if let Some(d) = brook { -0.1 - 0.045 * d } else { up };
            f.soil[i] = if pool < 1.35 || brook.is_some() { Soil::Shore } else { Soil::Meadow };
        } }
        f.springs.push(Spring { x: 12, y: 2, wide: 2, high: None, deep: STANDS });
        (f.start, f.exit) = ((12.5, 18.5), (12.5, 18.5));
        f.add_thing(ThingKind::Brazier, 14.4, 8.5, 0).on = true;
        f
    }
}
