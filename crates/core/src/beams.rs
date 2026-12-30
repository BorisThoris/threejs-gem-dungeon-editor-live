//! What lies under a roof's slabs, each in its true length: joists and beams of wood, and ribs of stone from boss to boss. `paving` says
//! where they are; here is what each of them bears, and which slabs come down when one is cut, burnt or knocked out.
//!
//! A slab lies on two of them, or on one and the wall, and needs both. A joist lies on the walls and on every beam under it: take a beam away, and
//! it has further to reach. Wood was cut to bear what it had to and some more; a rib is wedges leaning on each other, and stands while none is
//! missing. Pillars, and how the roof bends over them, are `frame`'s business: slabs that have lost what they lay on are told to it, and go its
//! way. Nothing is kept until somebody touches one.

use gem_matter::same::Alike;
use crate::map::{Floor, Tile};
use crate::paving::{Bed, Cut, TILE};
use crate::state::World;
use crate::tuning::DT;
use crate::tuning::beams::MARGIN;
use crate::tuning::masonry::{BURNS, BURNS_EVERY, FLAME};
use crate::tuning::paving::{BEAM, GREAT, JOIST, RIB};
use gem_matter::Stuff;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, PartialEq, Debug)]
pub struct Spar { /// Of which side of the plan it goes along, over which line, and from where to where, in grains of the floor.
    pub along: usize, pub at: i32, pub from: i32, pub to: i32, pub of: Stuff, pub thick: i32,
    /// How much of its thinnest place is left, 0 to 1, and how hot it is, as a body keeps it for a grain.
    pub left: f32, pub heat: u8, pub gone: bool, /// Where that place is, in grains from its beginning, and how much of what it lacks went up in flames.
    pub cut: i32, pub burnt: f32, /// Whether the wall is gone that its first end lay on, and its last.
    pub free: [bool; 2],
    /// What it lies on between its ends, by number, and where; and the tiles whose slabs lie on it.
    pub on: Vec<(usize, i32)>, pub bears: Vec<usize> }

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Beams { pub room: usize, pub spars: Vec<Spar>, /// Tiles whose slabs are down.
    down: Vec<usize> }

crate::pack::pack!(Spar { along, at, from, to, of, thick, left, heat, gone, cut, burnt, free, on, bears });
crate::pack::pack!(Beams { room, spars, down });

/// Wood still attached to a bearing wall after the spar breaks. Dimensions in grains.
/// Each two-grain strip has its own tip. The loose grains and the standing ends use the same section.
#[derive(Clone, Copy, Debug)]
pub struct Split { pub stub: i32, broad: i32, deep: i32, pull: i32 }
impl Split {
    /// Across the spar, how much further each pair of fibres reaches, and how deep it is.
    /// The outside has fewer neighbouring fibres tying it in than the heart.
    pub fn fibres(self) -> impl Iterator<Item = (i32, i32, i32)> {
        (0..self.broad).step_by(2).map(move |u| {
            let edge = (u + 1).smaller(self.broad - u - 1);
            let held = |n: i32| (2 * edge * n + self.broad - 1) / self.broad;
            (u, held(self.pull), held(self.deep))
        })
    }
}

impl Spar {
    /// One end can stand out half as far as a span on two bearings. Solve the bending
    /// limit in share_under for the surviving section, stopping short of the cut.
    pub fn split(&self, end: usize) -> Option<Split> {
        if self.of != Stuff::Wood || !self.gone || self.free[end] { return None; }
        let wall = [self.from, self.to][end];
        let room = (self.from + self.cut - wall).abs();
        let span = self.on.iter().map(|(_, u)| (u - wall).abs()).filter(|n| *n > 0).min().unwrap_or(self.to - self.from);
        let (pressed, pulled) = self.of.holds(self.heat, 0);
        let strength = self.left * (MARGIN * pulled / self.of.holds(0, 0).1).sqrt();
        let reach = ((span as f32 * strength * 0.5) as i32).smaller(room - 1);
        let deep = (self.thick as f32 * self.left).round() as i32;
        // A fibre that resists tension tears further along the timber before it breaks off.
        let pull = (self.thick as f32 * (pulled / pressed).sqrt()).ceil() as i32;
        let stub = reach - pull;
        (stub > 0 && deep > 0).then_some(Split { stub, broad: self.broad(), deep, pull })
    }
    pub(crate) fn stub_holds(&self, p: [i32; 3], stubs: [Option<Split>; 2]) -> bool {
        let u = p[self.along];
        let across = p[1 - self.along] - (self.at - self.broad() / 2);
        [u - self.from, self.to - 1 - u].into_iter().zip(stubs).any(|(at, stub)| {
            let Some(stub) = stub else { return false; };
            (0..stub.stub).contains(&at) || stub.fibres().any(|(from, reaches, deep)| {
                (from..from + 2).contains(&across) && (stub.stub..stub.stub + reaches).contains(&at) && p[2] >= -deep
            })
        })
    }

    pub(crate) fn across(&self) -> std::ops::Range<i32> {
        let half = self.broad() / 2;
        self.at - half..self.at - half + self.broad()
    }
    fn end(&self, end: usize) -> i32 { [self.from, self.to - 1][end] }
    fn seated(&self, f: &Floor, end: usize, mut p: [i32; 3]) -> bool {
        if p[self.along] != self.end(end) { return false; }
        let tile = (p[1].div_euclid(TILE) * f.w + p[0].div_euclid(TILE)) as usize;
        p[self.along] += [-1, 1][end];
        p[2] += (f.roof_was(tile) / gem_matter::GRAIN).round() as i32;
        f.bearing_grain(p)
    }
    fn tiles(&self, along: std::ops::Range<i32>) -> impl Iterator<Item = (i32, i32)> + use<> {
        let east = self.along == 0;
        let cross = self.across();
        let other = cross.start.div_euclid(TILE)..=(cross.end - 1).div_euclid(TILE);
        let from = along.start.larger(self.from);
        let to = along.end.smaller(self.to);
        let runs = if from < to { from.div_euclid(TILE)..=(to - 1).div_euclid(TILE) } else { std::ops::RangeInclusive::new(0, -1) };
        runs.flat_map(move |a| other.clone().map(move |b| if east { (a, b) } else { (b, a) }))
    }
    /// How broad it is, in grains: all that are so deep are cut alike.
    pub fn broad(&self) -> i32 {
        let all = if self.of == Stuff::Wood { [JOIST, BEAM] } else { [RIB, GREAT] };
        all.iter().find(|s| s.1 == self.thick).unwrap_or(&all[1]).0
    }
}
impl Beams {
    pub(crate) fn sane(&self, tiles: usize, rooms: usize) -> bool {
        self.room < rooms && self.down.iter().all(|t| *t < tiles) && self.spars.iter().all(|s| s.along < 2 && (0..=s.to - s.from).contains(&s.cut) && s.on.iter().all(|o| o.0 < self.spars.len()) && s.bears.iter().all(|t| *t < tiles))
    }
    /// All there are over a room, as they were built. None where nobody laid a roof stone by stone.
    pub fn of(f: &Floor, room: usize) -> Beams {
        let own: Vec<(i32, i32)> = (0..f.w * f.h).filter(|i| f.room_at[*i as usize] == room as i16).map(|i| (i % f.w, i / f.w)).collect();
        let Some(lay) = own.iter().find_map(|p| f.laid(p.0, p.1, true)) else { return Beams { room, ..Default::default() } };
        let mut stones: BTreeMap<u32, Bed> = BTreeMap::new();
        for (x, y) in own { for b in lay.beds(x, y) { stones.insert(b.id, b); } }
        let mut spars: Vec<Spar> = vec![];
        for b in stones.values() {
            let Cut::Along(k) = b.cut else { continue };
            let k = k as usize;
            spars.push(Spar { along: k, at: (b.from[1 - k] + b.to[1 - k]) / 2, from: b.from[k], to: b.to[k], of: b.of, thick: b.thick, left: 1., heat: 0, gone: false, cut: 0, burnt: 0., free: [false; 2], on: vec![], bears: vec![] });
        }
        // How high the roof is over the grain of a line.
        let high = |along: usize, at: i32, u: i32| { let mut p = [0; 2]; (p[along], p[1 - along]) = (u.div_euclid(TILE), at.div_euclid(TILE)); f.ceil[(p[1] * f.w + p[0]) as usize] };
        // The wedges of a rib stand or fall together. Where the roof goes up or down one ends and the next begins.
        spars.sort_by_key(|s| (s.along, s.at, s.from));
        spars.dedup_by(|b, a| { let one = (a.along, a.at, a.to, a.of, a.thick) == (b.along, b.at, b.from, b.of, b.thick) && high(a.along, a.at, a.to - 1) == high(b.along, b.at, b.from); if one { a.to = b.to; } one });
        // What is deeper goes underneath and carries what crosses it.
        for i in 0..spars.len() {
            let s = &spars[i];
            let on = spars.iter().enumerate().filter(|(_, o)| o.along != s.along && o.thick > s.thick && o.at > s.from && o.at < s.to && s.at > o.from && s.at < o.to).map(|(k, o)| (k, o.at)).collect();
            spars[i].on = on;
        }
        let slabs = 1 - lay.across();
        for b in stones.values().filter(|b| b.cut == Cut::Flat) {
            let (lo, hi) = (b.from.map(|v| v.div_euclid(TILE)), b.to.map(|v| (v - 1).div_euclid(TILE)));
            for s in spars.iter_mut().filter(|s| s.along == slabs && (s.at == b.from[1 - slabs] || s.at == b.to[1 - slabs]) && s.from < b.to[slabs] && s.to > b.from[slabs]) {
                for y in lo[1]..=hi[1] { for x in lo[0]..=hi[0] { s.bears.push((y * f.w + x) as usize); } }
            }
        }
        for s in &mut spars { s.cut = (s.to - s.from) / 2; s.bears.sort_unstable(); s.bears.dedup(); }
        Beams { room, spars, down: vec![] }
    }
    /// Which one is over a place, the lowest first, with how far from its beginning that is.
    pub fn over(&self, u: i32, v: i32) -> Option<(usize, i32)> {
        let p = [u, v];
        self.spars.iter().enumerate().filter(|(_, s)| !s.gone
            && p[s.along] >= s.from && p[s.along] < s.to && (p[1 - s.along] - s.at).abs() <= BEAM.0 / 2)
            .max_by_key(|(_, s)| s.thick).map(|(k, s)| (k, p[s.along] - s.from))
    }
    /// How far it has to reach at the most from one thing it lies on to the next: as built, or now.
    /// An end that lies on nothing bends as one twice as long that lies on something at both. None: nothing holds it at all.
    fn reach(&self, k: usize, now: bool, joins: &impl Fn(usize, usize) -> bool) -> Option<i32> {
        let s = &self.spars[k];
        let free = if now { s.free } else { [false; 2] };
        let mut on: Vec<i32> = s.on.iter().filter(|o| !now || !self.spars[o.0].gone && joins(k, o.0)).map(|o| o.1).chain((!free[0]).then_some(s.from)).chain((!free[1]).then_some(s.to)).collect();
        on.sort_unstable();
        let (first, last) = (*on.first()?, *on.last()?);
        // It cannot stand out from one place alone, unless a wall has hold of it.
        if first == last && first != s.from && first != s.to { return None; }
        on.windows(2).map(|w| w[1] - w[0]).chain([2 * (first - s.from), 2 * (s.to - last)]).max()
    }
    /// How much of what it bears is asked of it. Over 1 it goes. What bends does so by the square of how far it reaches, and bears by the square of how
    /// thick it is.
    pub fn share(&self, k: usize) -> f32 { self.share_under(k, &|_| 1.) }
    /// The same where more lies on the roof than its own slabs: `load` says of a tile how many times as much it weighs there as it was built with.
    pub fn share_under(&self, k: usize, load: &dyn Fn(usize) -> f32) -> f32 {
        self.share_at(k, load, &|_, _| true)
    }

    fn share_at(&self, k: usize, load: &dyn Fn(usize) -> f32, joins: &impl Fn(usize, usize) -> bool) -> f32 {
        let s = &self.spars[k];
        if s.gone { return 0.; }
        if s.left <= 0. { return f32::INFINITY; }
        // On a beam lies what lies on the joists across it.
        let on = self.spars.iter().enumerate().filter(|(i, o)| !o.gone && o.on.iter().any(|b| b.0 == k && joins(*i, k))).flat_map(|(_, o)| &o.bears);
        let (sum, n) = s.bears.iter().chain(on).fold((0., 0), |a, t| (a.0 + load(*t), a.1 + 1));
        let more = if n == 0 { 1. } else { sum / n as f32 };
        let (hot, cold) = (s.of.holds(s.heat, 0), s.of.holds(0, 0));
        // Wedges are only pressed. Whoever takes one away has left nothing of the rib.
        if s.of != Stuff::Wood && s.free != [false; 2] { return f32::INFINITY; }
        if s.of != Stuff::Wood { return more * cold.0 / hot.0.larger(1e-3) / s.left / MARGIN; }
        let Some(now) = self.reach(k, true, joins) else { return f32::INFINITY };
        let further = now as f32 / self.reach(k, false, joins).unwrap_or(1).max(1) as f32;
        more * further * further / (s.left * s.left) * cold.1 / hot.1.larger(1e-3) / MARGIN
    }
    /// What is asked too much goes, and then whatever that was too much for. Says which tiles have lost what their slabs lay on, each once.
    pub fn settles(&mut self) -> Vec<usize> { self.settles_under(&|_| 1.) }
    pub fn settles_under(&mut self, load: &dyn Fn(usize) -> f32) -> Vec<usize> {
        self.settles_at(load, &|_, _| true)
    }

    fn settles_at(&mut self, load: &dyn Fn(usize) -> f32, joins: &impl Fn(usize, usize) -> bool) -> Vec<usize> {
        let mut falls = vec![];
        while let Some(k) = (0..self.spars.len()).find(|k| self.share_at(*k, load, joins) > 1.) {
            self.spars[k].gone = true;
            for t in &self.spars[k].bears { if !self.down.contains(t) { self.down.push(*t); falls.push(*t); } }
        }
        falls.sort_unstable();
        falls
    }
    /// The slabs over a tile are down as well now. A joist whose slabs are all down has come down among them, and a beam with the last joist that lay on it.
    fn bared(&mut self, tile: usize, fallen: &[usize]) {
        let bare: Vec<usize> = (0..self.spars.len()).filter(|k| { let s = &self.spars[*k]; !s.gone && s.bears.contains(&tile) && s.bears.iter().all(|t| fallen.contains(t)) }).collect();
        for k in &bare { let s = &mut self.spars[*k]; s.gone = true; for t in &s.bears { if !self.down.contains(t) { self.down.push(*t); } } }
        if bare.is_empty() { return; }
        for k in 0..self.spars.len() {
            let mut on = self.spars.iter().filter(|o| o.on.iter().any(|b| b.0 == k)).peekable();
            if self.spars[k].bears.is_empty() && on.peek().is_some() && on.all(|o| o.gone) { self.spars[k].gone = true; }
        }
    }
}

/// At a lap the deeper spar owns the overlap. Its sides carry the wood that
/// meets them, until a cut leaves air between the surviving grains.
fn crossing_cut(f: &Floor, s: &Spar, beam: &Spar) -> bool {
    let rim = |s: &Spar, other: &Spar| {
        let across = other.across();
        (across.start - 1).larger(s.from)..(across.end + 1).smaller(s.to)
    };
    let tiles = |s: &Spar, run| s.tiles(run).filter(|&(x, y)| f.inside(x, y));
    let tile = |x, y| (y * f.w + x) as usize;
    let changed = |(x, y)| {
        let i = tile(x, y);
        !f.walls.support_cut(i).is_empty() || !f.walls.roof_top_cut(i).is_empty()
    };
    let a = rim(s, beam);
    let b = rim(beam, s);
    if !tiles(s, a.clone()).chain(tiles(beam, b.clone())).any(changed) { return false; }

    let columns = |s: &Spar, run: std::ops::Range<i32>| {
        let mut all = BTreeMap::new();
        for (x, y) in tiles(s, run.clone()) {
            let high = (f.roof_was(tile(x, y)) * TILE as f32 * 4.).round() as i32;
            f.spar_columns(x, y, s, run.clone(), |p, was, left| { all.insert(p, (high, was, left)); });
        }
        all
    };
    let meets = |a: u32, b: u32, rise: i32| {
        let aligned = |shift: i32| if shift < 0 { b >> -shift } else { b << shift };
        let low = rise.div_euclid(4);
        let hi = low + i32::from(rise.rem_euclid(4) != 0);
        let near = |shift| (-31..32).contains(&shift) && a & aligned(shift) != 0;
        near(low) || near(hi)
    };
    let a = columns(s, a);
    let b = columns(beam, b);
    let mut seated = false;
    for ([x, y], (high, was, left)) in a {
        for q in [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]] {
            let Some(&(top, before, remains)) = b.get(&q) else { continue; };
            if meets(left, remains, high - top) { return false; }
            seated |= meets(was, before, high - top);
        }
    }
    seated
}

impl World {
    /// The beams over a tile's room, made when somebody first asks. None where no roof was laid.
    fn beams_at(&mut self, tile: usize) -> Option<usize> {
        let room = usize::try_from(self.floor.room_at[tile]).ok()?;
        let all = &mut self.building.beams;
        let k = all.iter().position(|b| b.room == room).unwrap_or_else(|| { all.push(Beams::of(&self.floor, room)); all.len() - 1 });
        (!self.building.beams[k].spars.is_empty()).then_some(k)
    }
    /// What is overhead there, if it is a joist, a beam or a rib: of what, and how much of it is left.
    pub fn beam_over(&mut self, x: f32, y: f32) -> Option<(Stuff, f32)> {
        let (room, spar) = self.beam_hit(x, y, None)?;
        let s = &self.building.beams[room].spars[spar];
        Some((s.of, s.left))
    }

    fn beam_hit(&mut self, x: f32, y: f32, z: Option<f32>) -> Option<(usize, usize)> {
        let room = self.beams_at(self.floor.idx(x, y))?;
        let spar = self.floor.supporting_spar(x, y, z, &self.building.beams[room].spars)?;
        Some((room, spar))
    }

    /// Take grains from the struck underside, with less work farther along the span.
    pub fn beam_worn(&mut self, x: f32, y: f32, by: f32) -> bool { self.wear_bearer(x, y, None, by) }

    pub(crate) fn beam_worn_at(&mut self, [x, y, z]: [f32; 3], by: f32) -> bool { self.wear_bearer(x, y, Some(z), by) }

    fn wear_bearer(&mut self, x: f32, y: f32, z: Option<f32>, by: f32) -> bool {
        let Some((room, spar)) = self.beam_hit(x, y, z) else { return false; };
        if by <= 0. || self.floor.courtyard_ward(x, y) { return true; }
        let s = self.building.beams[room].spars[spar].clone();
        let (along, across) = (s.along, 1 - s.along);
        let pin = [x, y].map(|p| (p * TILE as f32).floor() as i32);
        let (centre, side) = (pin[along], pin[across]);
        let struck = z.map(|z| {
            let tile = self.floor.idx(x, y);
            ((z - self.floor.roof_was(tile)) / gem_matter::GRAIN).floor() as i32
        }).unwrap_or(-s.thick);
        let stubs = [s.split(0), s.split(1)];
        let reach = (2. + by.sqrt() * 3.).clamp(2., 8.) as i32;
        let mut sections: BTreeMap<i32, Vec<[i32; 3]>> = BTreeMap::new();
        for (x, y) in s.tiles(centre - reach..centre + reach + 1).filter(|&(a, b)| self.floor.inside(a, b) && !self.floor.courtyard_ward(a as f32, b as f32)) {
            for p in self.floor.spar_grains(x, y, &s).into_iter().filter(|p| {
                (p[along] - centre).abs() <= reach && (!s.gone || s.stub_holds(*p, stubs))
            }) {
                sections.entry(p[along]).or_default().push(p);
            }
        }
        let mut cuts: BTreeMap<usize, Vec<[i32; 3]>> = BTreeMap::new();
        for (u, mut section) in sections {
            let taper = 1. - (u - centre).abs() as f32 / reach as f32;
            let work = by * taper * taper;
            let count = (section.len() as f32 * work / (1. + work)).round() as usize;
            let count = if u == centre { count.max(1) } else { count };
            section.sort_by_key(|p| (4 * (p[2] - struck).abs() + (p[across] - side).abs(), p[2], p[across]));
            for p in section.into_iter().take(count) {
                let (x, y) = (p[0].div_euclid(TILE), p[1].div_euclid(TILE));
                cuts.entry((y * self.floor.w + x) as usize).or_default().push(p);
            }
        }
        if cuts.is_empty() { return false; }
        if !s.gone { self.building.beams[room].spars[spar].cut = centre - s.from; }
        for (&tile, grains) in &cuts {
            self.floor.walls.support_remove(tile, grains);
            self.bearer_falls(tile, s.of, grains);
        }
        self.sim.dirty = true;
        if s.gone { self.release_free_stubs(&s); }
        else { for tile in cuts.into_keys() { self.beams_notched(tile); } }
        true
    }

    /// The thinnest remaining section sets what a notched spar can bear. A spar that
    /// crosses a tile line still has the fibres on its other side.
    pub(crate) fn beams_notched(&mut self, tile: usize) {
        let Some(k) = self.beams_at(tile) else { return; };
        let f = &self.floor;
        let base = [tile as i32 % f.w, tile as i32 / f.w].map(|p| p * TILE);
        for s in self.building.beams[k].spars.iter_mut().filter(|s| !s.gone) {
            let from = s.from.larger(base[s.along]);
            let to = s.to.smaller(base[s.along] + TILE);
            let broad = s.broad();
            let cross = s.at - broad / 2;
            if from >= to || cross >= base[1 - s.along] + TILE || cross + broad <= base[1 - s.along] { continue; }
            let mut sections = vec![(0, 0); (to - from) as usize];
            for (x, y) in s.tiles(from..to).filter(|&(x, y)| f.inside(x, y)) {
                f.spar_columns(x, y, s, from..to, |p, was, left| {
                    let section = &mut sections[(p[s.along] - from) as usize];
                    section.0 += was.count_ones();
                    section.1 += left.count_ones();
                });
            }
            let hit = s.from + s.cut;
            let weakest = (from..to).zip(sections).filter(|&(_, (was, _))| was != 0)
                .min_by(|&(u, (was, left)), &(v, (had, remains))| {
                    (left * had).cmp(&(remains * was)).then_with(|| (u - hit).abs().cmp(&(v - hit).abs()))
                });
            if let Some((u, (was, left))) = weakest {
                let part = left as f32 / was as f32;
                if part < s.left {
                    (s.left, s.cut) = (part, u - s.from);
                }
            }
        }
        self.beams_settle(k);
    }

    /// More lies on the roof over a tile than before.
    pub(crate) fn beams_laden(&mut self, tile: usize) { if let Some(k) = self.beams_at(tile) { self.beams_settle(k); } }
    /// The slabs over a tile are about to come down: whoever asks later finds the beams as they were built.
    pub(crate) fn beams_before(&mut self, tile: usize) { self.beams_at(tile); }
    /// And now they are down.
    pub(crate) fn beams_bared(&mut self, tile: usize) {
        let Some(k) = self.beams_at(tile) else { return };
        let b = &mut self.building;
        let standing: Vec<bool> = b.beams[k].spars.iter().map(|s| !s.gone).collect();
        b.beams[k].bared(tile, &b.fallen);
        self.release_spars(k, standing, false);
    }
    /// A cut into a wall can clear the seat before the wall falls.
    pub(crate) fn beams_unseated(&mut self, wall: usize) {
        let rooms: Vec<_> = self.floor.beside(wall).filter(|&t| self.floor.tiles[t].open() && self.floor.room_at[t] >= 0).collect();
        let rooms: BTreeSet<_> = rooms.into_iter().filter_map(|t| self.beams_at(t)).collect();
        let at = [wall as i32 % self.floor.w, wall as i32 / self.floor.w];
        for k in rooms {
            let f = &self.floor;
            let mut freed = false;
            let mut stubs = Vec::new();
            for s in &mut self.building.beams[k].spars {
                let along = s.along;
                let across = s.across();
                let row = at[1 - along] * TILE;
                if across.start >= row + TILE || across.end <= row { continue; }
                for end in 0..2 {
                    if s.free[end] || s.gone && s.split(end).is_none() { continue; }
                    let u = s.end(end);
                    let past = u + [-1, 1][end];
                    if u.div_euclid(TILE) == at[along] || past.div_euclid(TILE) != at[along] { continue; }
                    let holds = s.tiles(u..u + 1).filter(|&(x, y)| f.inside(x, y))
                        .flat_map(|(x, y)| f.spar_grains_in(x, y, s, u..u + 1))
                        .any(|p| (!s.gone || s.stub_holds(p, [s.split(0), s.split(1)])) && s.seated(f, end, p));
                    if s.gone { stubs.push(s.clone()); }
                    // The old split is needed to find every grain of a detached end.
                    if !holds { s.free[end] = true; freed |= !s.gone; }
                }
            }
            for s in stubs { self.release_free_stubs(&s); }
            if freed { self.beams_settle(k); }
        }
    }
    /// What is too much for one takes it, and its slabs are the frame's from then on.
    fn beams_settle(&mut self, k: usize) {
        let room = self.building.beams[k].room as i16;
        let laden: BTreeMap<usize, f32> = self.building.frames.iter().filter(|f| f.room == room).flat_map(|f| &f.bays).map(|b| (b.tile, b.laden())).collect();
        let b = &mut self.building.beams[k];
        let mut gaps = BTreeSet::new();
        for (i, s) in b.spars.iter().enumerate().filter(|(_, s)| !s.gone) {
            for &(j, _) in &s.on {
                let beam = &b.spars[j];
                if !beam.gone && crossing_cut(&self.floor, s, beam) { gaps.insert((i, j)); }
            }
        }
        let standing: Vec<bool> = b.spars.iter().map(|s| !s.gone).collect();
        let falls = b.settles_at(&|t| laden.get(&t).copied().unwrap_or(1.), &|i, j| !gaps.contains(&(i, j)));
        self.release_spars(k, standing, true);
        for t in falls { self.bay_unheld(t); }
    }

    fn release_spars(&mut self, k: usize, standing: Vec<bool>, warn: bool) {
        let gone: Vec<_> = self.building.beams[k].spars.iter().zip(standing)
            .filter(|(s, standing)| s.gone && *standing).map(|(s, _)| s.clone()).collect();
        for s in gone {
            let mut p = [0.; 2];
            (p[s.along], p[1 - s.along]) = ((s.from + s.cut) as f32 / TILE as f32, s.at as f32 / TILE as f32);
            let i = self.floor.idx(p[0], p[1]);
            if warn && self.floor.tiles[i] != Tile::Wall {
                let h = self.floor.roof_was(i) - self.floor.ground[i];
                self.events.push(crate::state::Event { kind: crate::state::Ev::Groan, x: p[0], y: p[1], h, n: s.of as usize as f32 + 0.95, cells: 400, mob: None });
            }
            self.release_spar(&s);
        }
    }

    /// The standing volume and the moving fragments share the same grain addresses.
    fn release_spar(&mut self, s: &Spar) {
        use gem_matter::{GRAIN, lay};
        let across = s.across().start;
        let stubs = [s.split(0), s.split(1)];
        let mut torn = vec![];
        for end in 0..2 {
            let Some(split) = s.split(end) else { continue; };
            for (u, more, deep) in split.fibres().filter(|&(_, _, deep)| deep > 0) {
                let reach = split.stub + more;
                let mut p = [0, 0, -deep];
                p[s.along] = if end == 0 { s.from + reach } else { s.to - reach - 1 };
                p[1 - s.along] = across + u + 1;
                torn.push((p, (if end == 0 { 1. } else { -1. }) * more as f32 * GRAIN));
            }
        }
        let rgb = lay::seen(lay::Lies { of: lay::Of::Split, high: 0., tone: 0. }, |_, _| 0.).rgb;
        for (x, y) in s.tiles(s.from..s.to) {
            if !self.floor.inside(x, y) { continue; }
            let mut grains = self.floor.spar_grains(x, y, s);
            let before = grains.len();
            grains.retain(|&p| !s.stub_holds(p, stubs));
            let tile = (y * self.floor.w + x) as usize;
            if grains.is_empty() {
                if before != 0 { self.floor.walls.support_kept(tile); }
                continue;
            }
            self.floor.walls.support_remove(tile, &grains);
            self.sim.dirty = true;
            let roof = self.floor.roof_was(tile);
            grains.retain(|p| {
                let Some((_, speed)) = torn.iter().find(|&(g, _)| g == p) else { return true; };
                if self.splinter_room() == 0 { return true; }
                let mut at = [p[0] as f32 * GRAIN, p[1] as f32 * GRAIN];
                at[s.along] += GRAIN * 0.5;
                let h = roof - self.floor.ground_at(at[0], at[1]) + (p[2] as f32 + 0.5) * GRAIN;
                if h <= 0. { return true; }
                let mut v = [0.; 2];
                v[s.along] = *speed;
                self.free(crate::ether::Grain::dust(at[0], at[1], h, (v[0], v[1], 0.), s.of, rgb));
                false
            });
            self.bearer_falls(tile, s.of, &grains);
        }
    }

    /// After a stub is cut, only fibres still joined to its bearing stay fixed.
    fn release_free_stubs(&mut self, s: &Spar) {
        let stubs = [s.split(0), s.split(1)];
        let tiles: BTreeSet<_> = stubs.into_iter().enumerate().filter_map(|(end, stub)| {
            let stub = stub?;
            let reach = stub.stub + stub.pull;
            Some(if end == 0 { s.from..s.from + reach } else { s.to - reach..s.to })
        }).flat_map(|run| s.tiles(run)).collect();
        let mut loose: BTreeSet<_> = tiles.into_iter().filter(|&(x, y)| self.floor.inside(x, y))
            .flat_map(|(x, y)| self.floor.spar_grains(x, y, s)).filter(|&p| s.stub_holds(p, stubs)).collect();
        let mut held: Vec<_> = loose.iter().copied().filter(|p| {
            (0..2).any(|end| stubs[end].is_some() && s.seated(&self.floor, end, *p))
        }).collect();
        for p in &held { loose.remove(p); }
        let mut next = 0;
        while next < held.len() {
            let p = held[next];
            next += 1;
            for k in 0..3 { for by in [-1, 1] {
                let mut q = p;
                q[k] += by;
                if loose.remove(&q) { held.push(q); }
            } }
        }
        let mut cuts: BTreeMap<usize, Vec<[i32; 3]>> = BTreeMap::new();
        for p in loose {
            let (x, y) = (p[0].div_euclid(TILE), p[1].div_euclid(TILE));
            cuts.entry((y * self.floor.w + x) as usize).or_default().push(p);
        }
        for (tile, grains) in cuts {
            self.floor.walls.support_remove(tile, &grains);
            self.bearer_falls(tile, s.of, &grains);
        }
    }

    /// Flames consume the exposed fibres they actually reach. Burnt volume becomes ash.
    pub(crate) fn beams_burn(&mut self) {
        use gem_matter::{GRAIN, same::Same};
        if !self.sim.beat.is_multiple_of(BURNS_EVERY) { return; }
        let salt = self.floor.seed ^ self.sim.beat.rotate_left(11);
        let fires: Vec<_> = self.fires.iter().filter(|f| f.heat > 0.).copied().collect();
        for f in fires {
            let i = (f.y * self.floor.w + f.x) as usize;
            let roof = self.floor.roof_was(i);
            let low = roof - crate::masonry::SUPPORT_DEPTH as f32 * GRAIN;
            if low > self.floor.ground[i] + FLAME + 0.25 { continue; }
            let Some(k) = self.beams_at(i) else { continue; };
            let recorded = self.floor.walls.has_support_record(i);
            let hot: Vec<_> = self.building.beams[k].spars.iter().enumerate()
                .filter(|(_, s)| (!s.gone || recorded) && s.of.row().tinder > 0. && s.tiles(s.from..s.to).any(|p| p == (f.x, f.y)))
                .map(|(n, s)| (n, s.clone())).collect();
            let mut gone = 0;
            for (n, s) in hot {
                let rate = f.heat * s.of.row().tinder * BURNS * BURNS_EVERY as f32 * DT / GRAIN;
                let mut grains = self.floor.spar_grains(f.x, f.y, &s);
                if s.gone {
                    let stubs = [s.split(0), s.split(1)];
                    grains.retain(|&p| s.stub_holds(p, stubs));
                }
                let mut eaten = vec![];
                for column in grains.chunk_by(|a, b| a[..2] == b[..2]) {
                    let [u, v, z] = column[0];
                    let x = (u as f32 + 0.5) * GRAIN;
                    let y = (v as f32 + 0.5) * GRAIN;
                    let top = self.floor.ground_at(x, y) + FLAME;
                    if roof + (z as f32 + 0.5) * GRAIN > top { continue; }
                    // If the fuel or contact is weak, consume a fraction of the surface.
                    let chance = crate::paving::hash(u, v, 33, salt) as f32 / u32::MAX as f32;
                    let count = rate.floor() as usize + usize::from(chance < rate.fract());
                    eaten.extend(column.iter().take(count).take_while(|p| roof + (p[2] as f32 + 0.5) * GRAIN <= top).copied());
                }
                if eaten.is_empty() { continue; }
                let remaining = &mut self.building.beams[k].spars[n];
                remaining.burnt += eaten.len() as f32 / (s.broad() * s.thick * TILE) as f32;
                self.floor.walls.support_remove(i, &eaten);
                gone += eaten.len();
                if s.gone { self.release_free_stubs(&s); }
            }
            if gone != 0 {
                self.sim.dirty = true;
                self.gas_lay(Stuff::Ash, i, gone as f32 * GRAIN.raised(3) / crate::tuning::gas::ROOM);
                self.beams_notched(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::masonry::SUPPORT_DEPTH;
    use crate::tuning::EYE_H;
    use gem_matter::{GRAIN, same::Same};

    #[test]
    fn a_joist_can_lose_its_crossing_while_the_beam_still_stands() {
        let (mut w, b, j, k) = (0..60).find_map(|seed| {
            let f = Floor::generate(seed, seed % 3 + 1, Default::default());
            for room in (0..f.rooms.len()).filter(|&r| f.roof_way(r) == crate::paving::Way::Joists) {
                let b = Beams::of(&f, room);
                for (j, s) in b.spars.iter().enumerate().filter(|(_, s)| !s.bears.is_empty()) {
                    for &(k, _) in &s.on {
                        if b.share_at(j, &|_| 1., &|i, q| (i, q) != (j, k)) > 1. {
                            let mut w = World::lab_on(f);
                            w.mobs.clear();
                            return Some((w, b, j, k));
                        }
                    }
                }
            }
            None
        }).expect("a generated joist that needs one crossing");
        let (s, beam) = (&b.spars[j], &b.spars[k]);
        let across = beam.across();
        let run = s.across();
        let lab = (w.floor.seed, w.floor.depth, b.room);
        let edge = |w: &World| {
            beam.tiles(run.clone()).filter(|&(x, y)| w.floor.inside(x, y)).map(|(x, y)| {
                let grains: Vec<_> = w.floor.spar_grains_in(x, y, beam, run.clone()).into_iter()
                    .filter(|p| [across.start, across.end - 1].contains(&p[s.along])).collect();
                ((y * w.floor.w + x) as usize, grains)
            }).filter(|(_, grains)| !grains.is_empty()).collect::<Vec<_>>()
        };
        let cut = |w: &mut World, here: Vec<(usize, Vec<[i32; 3]>)>| {
            for (i, grains) in &here {
                w.floor.walls.support_remove(*i, grains);
                w.bearer_falls(*i, beam.of, grains);
            }
            assert!(!here.is_empty(), "no beam edge at {lab:?}");
            for (i, _) in here { w.beams_notched(i); }
        };
        let (i, grains) = edge(&w).into_iter().next().expect("a seat with material");
        cut(&mut w, vec![(i, vec![grains[0]])]);
        assert!(!crossing_cut(&w.floor, s, beam), "the rest of the seat carries the joist at {lab:?}");
        assert!(!w.building.beams[0].spars[j].gone);
        let mut reloaded = World::resume(&w.save_exact()).expect("generated crossing resumes");
        for w in [&mut w, &mut reloaded] {
            cut(w, edge(w));
            let spans = &w.building.beams[0].spars;
            assert!(crossing_cut(&w.floor, s, beam), "both sides cut at {lab:?}");
            assert!(spans[j].gone, "the intact joist lost its seat at {lab:?}");
            assert!(!spans[k].gone, "the supporting beam still holds its own weight at {lab:?}");
            assert_eq!(spans[j].left, 1., "the removed wood belonged to the carrier");
        }
        assert_eq!(w.building.beams, reloaded.building.beams);
    }

    fn stub_point(f: &Floor, p: [i32; 3]) -> [f32; 3] {
        let [x, y, z] = p.map(|a| (a as f32 + 0.5) * GRAIN);
        [x, y, f.roof_was(f.idx(x, y)) + z]
    }

    fn two_stubs() -> (World, Spar, [i32; 3], [i32; 3]) {
        (0..60).find_map(|seed| {
            let f = Floor::generate(seed, seed % 3 + 1, Default::default());
            let s = (0..f.rooms.len()).filter(|&r| f.roof_way(r) == crate::paving::Way::Joists)
                .find_map(|r| Beams::of(&f, r).spars.into_iter().find(|s| s.bears.len() > 2))?;
            let mid = [0, 1].map(|k| (if k == s.along { (s.from + s.to) as f32 * 0.5 } else { s.at as f32 }) * GRAIN);
            let mut w = World::lab_on(f);
            w.mobs.clear();
            w.beam_worn(mid[0], mid[1], 1.4);
            let s = w.building.beams.iter().flat_map(|b| &b.spars).find(|s| s.gone && s.split(0).is_some_and(|p| p.stub > 8)
                && s.split(1).is_some())?.clone();
            let at = |u| {
                s.tiles(u..u + 1).filter(|&(x, y)| w.floor.inside(x, y)).flat_map(|(x, y)| w.floor.spar_grains(x, y, &s))
                    .find(|&p| p[s.along] == u && s.stub_holds(p, [s.split(0), s.split(1)])
                        && w.floor.stands_at(stub_point(&w.floor, p)).is_some())
            };
            let root = at(s.from)?;
            let other = at(s.to - 1)?;
            Some((w, s, root, other))
        }).expect("a generated timber beam with retained ends")
    }

    fn removed(f: &Floor) -> usize {
        f.support_cuts().flat_map(|(_, cuts)| cuts).map(|p| p[2].count_ones() as usize).sum()
    }

    /// The widest blast can take every beam of a room in one step, and what there is no room for as a piece is loose grains.
    #[test]
    fn a_room_that_loses_all_its_beams_at_once_keeps_to_the_pieces_there_may_be() {
        use crate::tuning::shards::MOST;
        let (f, room, n) = (0..20).flat_map(|seed| {
            let f = Floor::generate(seed, seed % 3 + 1, Default::default());
            let all: Vec<_> = (0..f.rooms.len()).filter(|&r| f.roof_way(r) == crate::paving::Way::Joists).map(|r| (r, Beams::of(&f, r).spars.len())).collect();
            all.into_iter().map(move |(r, n)| (f.clone(), r, n))
        }).max_by_key(|a| a.2).expect("a room with joists");
        let mut w = World::lab_on(f);
        w.mobs.clear();
        w.building.beams.push(Beams::of(&w.floor, room));
        let k = w.building.beams.len() - 1;
        for s in &mut w.building.beams[k].spars { s.gone = true; }
        w.release_spars(k, vec![true; n], false);
        let pieces = w.lost.iter().filter(|l| l.shard.is_some()).count();
        assert!((MOST / 2..=MOST).contains(&pieces), "{pieces} pieces of {n} beams");
        assert!(removed(&w.floor) > 0 && !w.grains.is_empty(), "the rest of the wood is down as well");
        for _ in 0..120 { w.step(&Default::default()); crate::play::check::room(&w).unwrap(); }
    }

    #[test]
    fn cutting_the_wall_seat_releases_the_timber_while_the_wall_still_stands() {
        let mut w = World::lab_walls(5, crate::map::Biome::Stone, 1);
        let beams = Beams::of(&w.floor, 0);
        let s = beams.spars.iter().find(|s| s.along == 1 && s.at == 4 * TILE && s.from == 2 * TILE).unwrap().clone();
        let root = [s.at, s.from, -2];
        let other = [s.at, s.to - 1, -2];
        assert!(w.beam_worn(4., 7., 1.4));
        assert!(w.floor.stands_at(stub_point(&w.floor, root)).is_some());
        let other = stub_point(&w.floor, other);
        let at = stub_point(&w.floor, root);
        let mut wall = [0; 2];
        wall[s.along] = (s.from - 1).div_euclid(TILE);
        wall[1 - s.along] = s.at.div_euclid(TILE);
        let wall_id = (wall[1] * w.floor.w + wall[0]) as usize;
        let mut below = wall.map(|a| a as f32 + 0.5);
        below[s.along] = (s.from as f32 - 0.5) * GRAIN;
        let high = w.floor.roof_was(w.floor.idx(at[0], at[1]));
        let cut = |w: &mut World, x, along, h, r| {
            let chip = crate::building::Chip { side: 1, along, h, r };
            w.wall_grains(x, wall[1], chip).into_iter().sum::<u32>()
        };
        assert!(cut(&mut w, wall[0], 0., high - 0.8, 0.08) > 0);
        assert!(w.floor.stands_at(at).is_some(), "a cut below the seat leaves the timber held");
        let seat = high - s.thick as f32 * GRAIN * 0.5;
        assert!(cut(&mut w, wall[0], 0., seat, GRAIN) > 0);
        assert!(w.floor.stands_at(at).is_some(), "the rest of the seat still holds the timber");

        let before = removed(&w.floor);
        let bodies = w.lost.len();
        let radius = (s.broad() + 1) as f32 * GRAIN;
        assert!(cut(&mut w, wall[0], 2.5 * GRAIN, seat, radius) > 0);
        cut(&mut w, wall[0] - 1, 1. - 1.5 * GRAIN, seat, radius);
        let seated = s.across().flat_map(|x| (-s.thick..0).map(move |z| [x, s.from, z]))
            .filter(|&p| s.seated(&w.floor, 0, p)).collect::<Vec<_>>();
        assert!(seated.is_empty(), "wall grains still touch the end at {seated:?}");
        assert_eq!(w.floor.tiles[wall_id], Tile::Wall);
        assert!(w.floor.stands_at([below[0], below[1], high - 0.55]).is_some(), "the wall still has solid material below the seat");
        assert!(w.floor.stands_at(at).is_none());
        assert!(w.floor.stands_at(other).is_some());
        assert!(removed(&w.floor) > before);
        assert!(w.lost[bodies..].iter().any(|b| b.body.skin.iter().any(|p| p.held && p.stuff == Stuff::Wood)));
    }

    #[test]
    fn a_pick_reaches_the_old_stub_below_an_open_roof_and_can_sever_it() {
        let (mut w, s, root, other) = two_stubs();
        let at = stub_point(&w.floor, root);
        let other = stub_point(&w.floor, other);
        let tile = w.floor.idx(at[0], at[1]);
        w.floor.unroof(tile);
        assert!(w.floor.stands_at(at).is_some(), "the stub stays after its covering roof is gone");
        w.lab_pick();
        let mut start = [at[0], at[1]];
        start[s.along] += 0.125;
        w.lab_stand(start[0], start[1]);
        // Place the eye below the chosen fibre and aim toward the wall along the stub.
        (w.player.z, w.player.pz) = (at[2] - 0.65 - EYE_H + 0.1, at[2] - 0.65 - EYE_H + 0.1);
        w.player.face = if s.along == 0 { std::f32::consts::PI } else { -std::f32::consts::FRAC_PI_2 };
        w.sim.pitch = (0.65f32 / 0.125).arctangent();
        let before = removed(&w.floor);
        assert!(w.roof_hewn(6, 2.), "the weapon finds a stub under the opening");
        assert!(removed(&w.floor) > before);
        assert!(w.floor.stands_at(other).is_some());

        let chips = removed(&w.floor);
        assert!(w.beam_worn(at[0], at[1], 256.));
        assert!(removed(&w.floor) > chips);
        let remains = (s.from..s.from + s.split(0).unwrap().stub).flat_map(|u| {
            s.tiles(u..u + 1).flat_map(|(x, y)| w.floor.spar_grains(x, y, &s))
        }).any(|p| p[s.along] < s.from + s.split(0).unwrap().stub);
        assert!(!remains, "cutting the base also releases the disconnected tip");
        assert!(w.floor.stands_at(other).is_some(), "the opposite end is still seated in its wall");

        let saved = World::resume(&w.save_exact()).unwrap();
        assert_eq!(removed(&saved.floor), removed(&w.floor));
        assert!(saved.floor.stands_at(at).is_none());
        assert!(saved.floor.stands_at(other).is_some());
    }

    #[test]
    fn fire_reaches_the_wood_left_in_the_wall() {
        let (mut w, _, root, other) = two_stubs();
        let [x, y, z] = stub_point(&w.floor, root);
        let tile = w.floor.idx(x, y);
        w.floor.ground[tile] = z - FLAME + SUPPORT_DEPTH as f32 * GRAIN;
        w.sim.beat = 0;
        w.fires.push(crate::state::Fire { x: x.floor() as i32, y: y.floor() as i32, heat: 4., fuel: 1. });
        let had = removed(&w.floor);
        let ash = w.air_of(Stuff::Ash, x, y);
        w.beams_burn();
        assert!(removed(&w.floor) > had);
        assert!(w.air_of(Stuff::Ash, x, y) > ash);
        assert!(w.floor.stands_at(stub_point(&w.floor, other)).is_some());
    }
}
